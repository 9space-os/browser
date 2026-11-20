// SPDX-License-Identifier: MIT
//
// ipcbench: messages between two processes on 9space, for the design of ipc-channel's
// plan9 backend (Servo's multiprocess mode; browser NOTES.md).  Variants:
//   pipe    pipe(2), the end posted in /srv and opened by the peer (the baseline)
//   relay   9P: a file server between the two (client -> server -> client, two hops;
//           content process to content process)
//   direct  9P: the server itself is the peer (one hop; Servo's main process serving
//           its content processes)
//   hybrid  9P only to connect: the server hands out a fresh pipe by name (connects/s;
//           its messages are the pipe's)
// Each data test sends COUNT messages of SIZE bytes one way (then one "ok" back) or as
// round trips (each echoed), on 1 or 8 channels at once (a thread per channel in each
// process; the 9P server is one loop for all).
// usage: ipcbench [-n scale] [variant...]       (default: all four)
//        ipcbench peer PREFIX VARIANT NCH        (the second process, started by the first)
//        ipcbench srv PREFIX                     (the 9P server, started by the first)

#[path = "../../../webfs-rs/src/ninep.rs"]
mod ninep;

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Barrier};
use std::time::{Duration, Instant};

use ninep::{Qid, R, T, DMDIR, QTDIR};
use p9win::sys::{self, Fd};

const NCH: usize = 8;
const SIZES: [usize; 3] = [64, 1024, 32 * 1024];
const BIG: usize = 1024 * 1024;
const MSIZE: u32 = 128 * 1024 + 24;

fn die(what: &str, e: impl std::fmt::Display) -> ! {
    eprintln!("ipcbench: {what}: {e}");
    std::process::exit(1);
}

// ---- the peer's side of a channel (process B, and the server's direct files) ----

/// What one channel's peer does with what comes in: the test's setup line, then the
/// messages; out: what it sends back.
#[derive(Default)]
struct Peer {
    mode: Mode,
    acc: usize,
}

#[derive(Default)]
enum Mode {
    #[default]
    Idle,
    /// one way: bytes still to come, then "ok"
    Oneway(usize),
    /// round trips: message size, messages left
    Rt(usize, usize),
}

impl Peer {
    fn feed(&mut self, data: &[u8], out: &mut Vec<Vec<u8>>) {
        match self.mode {
            Mode::Idle => {
                // "oneway SIZE COUNT" or "rt SIZE COUNT"
                let s = String::from_utf8_lossy(data);
                let w: Vec<&str> = s.split_whitespace().collect();
                let num = |i: usize| w.get(i).and_then(|x| x.parse::<usize>().ok()).unwrap_or(0);
                self.acc = 0;
                self.mode = match w.first().copied() {
                    Some("oneway") => Mode::Oneway(num(1) * num(2)),
                    Some("rt") => Mode::Rt(num(1), num(2)),
                    _ => Mode::Idle,
                };
            }
            Mode::Oneway(left) => {
                let left = left.saturating_sub(data.len());
                self.mode = if left == 0 {
                    out.push(b"ok".to_vec());
                    Mode::Idle
                } else {
                    Mode::Oneway(left)
                };
            }
            Mode::Rt(size, left) => {
                // a message may come in pieces (1 MB through 9P's iounit, a pipe's blocks)
                self.acc += data.len();
                let mut left = left;
                while self.acc >= size && left > 0 {
                    self.acc -= size;
                    left -= 1;
                    out.push(vec![0x55; size]);
                }
                self.mode = if left == 0 { Mode::Idle } else { Mode::Rt(size, left) };
            }
        }
    }
}

/// a channel's two directions as seen by one side (one fd for a pipe and for direct)
struct Ch {
    rd: Fd,
    wr: Option<Fd>,
}

impl Ch {
    fn w(&self) -> &Fd {
        self.wr.as_ref().unwrap_or(&self.rd)
    }
    fn send(&self, b: &[u8]) {
        let mut o = 0;
        while o < b.len() {
            match self.w().write(&b[o..]) {
                Ok(n) if n > 0 => o += n,
                Ok(_) => die("write", "0"),
                Err(e) => die("write", e),
            }
        }
    }
    /// n bytes, in as many reads as they take
    fn recv(&self, n: usize, buf: &mut [u8]) {
        let mut got = 0;
        while got < n {
            let k = (n - got).min(buf.len());
            match self.rd.read(&mut buf[..k]) {
                Ok(0) => die("read", "end of file"),
                Ok(m) => got += m,
                Err(e) => die("read", e),
            }
        }
    }
}

fn peer_loop(ch: Ch) {
    let mut p = Peer::default();
    let mut buf = vec![0u8; BIG];
    let mut out = Vec::new();
    loop {
        let n = match ch.rd.read(&mut buf) {
            Ok(0) | Err(_) => return,
            Ok(n) => n,
        };
        if matches!(p.mode, Mode::Idle) && &buf[..n] == b"quit" {
            return;
        }
        p.feed(&buf[..n], &mut out);
        for m in out.drain(..) {
            ch.send(&m);
        }
    }
}

// ---- the 9P server ----

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Node {
    Root,
    /// channel k, A to B (written by A, read by B)
    Ab(usize),
    /// channel k, B to A
    Ba(usize),
    /// channel k with the server as the peer
    Direct(usize),
    /// a fresh pipe for this open (hybrid)
    New,
}

impl Node {
    fn name(&self) -> String {
        match self {
            Node::Root => ".".into(),
            Node::Ab(k) => format!("{k}ab"),
            Node::Ba(k) => format!("{k}ba"),
            Node::Direct(k) => format!("{k}direct"),
            Node::New => "new".into(),
        }
    }
    fn qid(&self) -> Qid {
        let (ty, path) = match self {
            Node::Root => (QTDIR, 0),
            Node::Ab(k) => (0, 1 + *k as u64 * 4),
            Node::Ba(k) => (0, 2 + *k as u64 * 4),
            Node::Direct(k) => (0, 3 + *k as u64 * 4),
            Node::New => (0, 1000),
        };
        Qid { ty, vers: 0, path }
    }
    fn all() -> Vec<Node> {
        let mut v = vec![Node::New];
        for k in 0..NCH {
            v.extend([Node::Ab(k), Node::Ba(k), Node::Direct(k)]);
        }
        v
    }
}

struct Fid {
    node: Node,
    /// hybrid: the pipe handed out (our end, the posted end's /srv entry) and its name
    pipe: Option<(Fd, Fd, String)>,
}

struct Srv {
    out: Fd,
    prefix: String,
    fids: HashMap<u32, Fid>,
    /// messages waiting for a reader, per file (Ab, Ba: as written; Direct: the peer's answers)
    queue: HashMap<Node, VecDeque<Vec<u8>>>,
    /// reads waiting for a message: tag, count
    waiting: HashMap<Node, VecDeque<(u16, u32)>>,
    peers: Vec<Peer>,
    pipes: u64,
}

impl Srv {
    fn reply(&self, m: Vec<u8>) {
        if let Err(e) = self.out.write1(&m) {
            die("srv: reply", e);
        }
    }
    /// answer the reads waiting on n from its queue
    fn serve(&mut self, n: Node) {
        loop {
            let (Some(w), Some(q)) = (self.waiting.get_mut(&n), self.queue.get_mut(&n)) else { return };
            if w.is_empty() || q.is_empty() {
                return;
            }
            let (tag, count) = w.pop_front().unwrap();
            let mut m = q.pop_front().unwrap();
            if m.len() > count as usize {
                let rest = m.split_off(count as usize);
                q.push_front(rest);
            }
            let r = R::new(117, tag).u32(m.len() as u32).bytes(&m).done();
            self.reply(r);
        }
    }
    fn handle(&mut self, tag: u16, t: T) {
        let err = |s: &Srv, e: &str| s.reply(ninep::error(tag, e));
        match t {
            T::Version { msize, .. } => {
                let r = R::new(101, tag).u32(msize.min(MSIZE)).str("9P2000").done();
                self.reply(r)
            }
            T::Auth => err(self, "no auth"),
            T::Attach { fid, .. } => {
                self.fids.insert(fid, Fid { node: Node::Root, pipe: None });
                self.reply(R::new(105, tag).qid(Node::Root.qid()).done())
            }
            T::Flush { oldtag } => {
                for w in self.waiting.values_mut() {
                    w.retain(|x| x.0 != oldtag);
                }
                self.reply(R::new(109, tag).done())
            }
            T::Walk { fid, newfid, names } => {
                let Some(f) = self.fids.get(&fid) else { return err(self, "unknown fid") };
                let mut n = f.node;
                let mut qids = Vec::new();
                for name in &names {
                    match Node::all().into_iter().find(|x| n == Node::Root && x.name() == *name) {
                        Some(x) => {
                            n = x;
                            qids.push(x.qid());
                        }
                        None => break,
                    }
                }
                if !names.is_empty() && qids.is_empty() {
                    return err(self, "file does not exist");
                }
                if qids.len() == names.len() {
                    self.fids.insert(newfid, Fid { node: n, pipe: None });
                }
                let mut r = R::new(111, tag).u16(qids.len() as u16);
                for q in qids {
                    r = r.qid(q);
                }
                self.reply(r.done())
            }
            T::Open { fid, .. } => {
                let Some(f) = self.fids.get(&fid) else { return err(self, "unknown fid") };
                let n = f.node;
                if n == Node::New {
                    // a fresh pipe: one end ours, the other posted for the client to open
                    let (ours, theirs) = sys::pipe().unwrap_or_else(|e| die("srv: pipe", e));
                    self.pipes += 1;
                    let name = format!("{}.h{}", self.prefix, self.pipes);
                    let post = sys::post(&name, &theirs).unwrap_or_else(|e| die("srv: post", e));
                    drop(theirs);
                    self.fids.get_mut(&fid).unwrap().pipe = Some((ours, post, name));
                }
                self.reply(R::new(113, tag).qid(n.qid()).u32(0).done())
            }
            T::Read { fid, count, offset } => {
                let Some(f) = self.fids.get(&fid) else { return err(self, "unknown fid") };
                match f.node {
                    Node::Root => {
                        let mut v = Vec::new();
                        for n in Node::all() {
                            let d = ninep::Dir {
                                qid: n.qid(),
                                mode: 0o666,
                                length: 0,
                                name: n.name(),
                                uid: "ipcbench".into(),
                                mtime: 0,
                            };
                            v.extend(ninep::stat(&d));
                        }
                        let o = (offset as usize).min(v.len());
                        let e = (o + count as usize).min(v.len());
                        // only whole entries: offsets are the ends of earlier reads
                        self.reply(R::new(117, tag).u32((e - o) as u32).bytes(&v[o..e]).done())
                    }
                    Node::New => {
                        let s = f.pipe.as_ref().map(|p| p.2.clone()).unwrap_or_default();
                        let s = if offset == 0 { s } else { String::new() };
                        self.reply(R::new(117, tag).u32(s.len() as u32).bytes(s.as_bytes()).done())
                    }
                    n => {
                        self.waiting.entry(n).or_default().push_back((tag, count));
                        self.serve(n)
                    }
                }
            }
            T::Write { fid, data, .. } => {
                let Some(f) = self.fids.get(&fid) else { return err(self, "unknown fid") };
                let n = f.node;
                let len = data.len() as u32;
                match n {
                    Node::Ab(_) | Node::Ba(_) => self.queue.entry(n).or_default().push_back(data),
                    Node::Direct(k) => {
                        let mut out = Vec::new();
                        self.peers[k].feed(&data, &mut out);
                        self.queue.entry(n).or_default().extend(out);
                    }
                    _ => return err(self, "permission denied"),
                }
                self.reply(R::new(119, tag).u32(len).done());
                self.serve(n)
            }
            T::Clunk { fid } => {
                self.fids.remove(&fid);
                self.reply(R::new(121, tag).done())
            }
            T::Stat { fid } => {
                let Some(f) = self.fids.get(&fid) else { return err(self, "unknown fid") };
                let n = f.node;
                let d = ninep::Dir {
                    qid: n.qid(),
                    mode: if n == Node::Root { DMDIR | 0o777 } else { 0o666 },
                    length: 0,
                    name: n.name(),
                    uid: "ipcbench".into(),
                    mtime: 0,
                };
                let st = ninep::stat(&d);
                self.reply(R::new(125, tag).u16(st.len() as u16).bytes(&st).done())
            }
            T::Create | T::Remove { .. } | T::Wstat => err(self, "permission denied"),
        }
    }
}

/// the server: 9P on a pipe, its other end posted as /srv/PREFIX.9p; messages framed by
/// their size field (a pipe keeps a write whole only up to 64 KiB, qio's Maxatomic)
fn srv(prefix: &str) {
    let (ours, theirs) = sys::pipe().unwrap_or_else(|e| die("srv: pipe", e));
    let _post = sys::post(&format!("{prefix}.9p"), &theirs).unwrap_or_else(|e| die("srv: post", e));
    drop(theirs);
    let mut s = Srv {
        out: Fd::open(&format!("#d/{}", ours.0), sys::OWRITE).unwrap_or_else(|e| die("srv: dup", e)),
        prefix: prefix.into(),
        fids: HashMap::new(),
        queue: HashMap::new(),
        waiting: HashMap::new(),
        peers: (0..NCH).map(|_| Peer::default()).collect(),
        pipes: 0,
    };
    println!("ready");
    let mut buf: Vec<u8> = Vec::new();
    let mut rd = vec![0u8; MSIZE as usize + 64];
    loop {
        let n = match ours.read(&mut rd) {
            Ok(0) | Err(_) => return,
            Ok(n) => n,
        };
        buf.extend_from_slice(&rd[..n]);
        while buf.len() >= 4 {
            let size = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]) as usize;
            if size < 7 || buf.len() < size {
                break;
            }
            let m: Vec<u8> = buf.drain(..size).collect();
            match ninep::parse(&m) {
                Some((tag, t)) => s.handle(tag, t),
                None => die("srv", "bad 9P message"),
            }
        }
    }
}

// ---- the two sides ----

/// side A's or B's channel k for a variant (mnt: where the 9P server is mounted)
fn open_ch(variant: &str, prefix: &str, mnt: &str, k: usize, a: bool) -> Ch {
    let o = |p: &str, m| Fd::open(p, m).unwrap_or_else(|e| die(p, e));
    match variant {
        "pipe" => Ch { rd: o(&format!("/srv/{prefix}.p{k}"), sys::ORDWR), wr: None },
        "relay" => {
            let (r, w) = if a { ("ba", "ab") } else { ("ab", "ba") };
            Ch { rd: o(&format!("{mnt}/{k}{r}"), sys::OREAD), wr: Some(o(&format!("{mnt}/{k}{w}"), sys::OWRITE)) }
        }
        "direct" => Ch { rd: o(&format!("{mnt}/{k}direct"), sys::ORDWR), wr: None },
        _ => die("variant", variant),
    }
}

fn peer(prefix: &str, variant: &str, nch: usize) {
    let mnt = format!("/tmp/{prefix}");
    let hs: Vec<_> = (0..nch)
        .map(|k| {
            let ch = open_ch(variant, prefix, &mnt, k, false);
            std::thread::spawn(move || peer_loop(ch))
        })
        .collect();
    println!("ready");
    for h in hs {
        let _ = h.join();
    }
}

/// one test on nch channels at once: the time from the barrier to the last channel's end
fn run(chs: &[Arc<Ch>], mode: &str, size: usize, count: usize) -> Duration {
    let bar = Arc::new(Barrier::new(chs.len() + 1));
    let hs: Vec<_> = chs
        .iter()
        .map(|ch| {
            let (ch, bar, mode) = (ch.clone(), bar.clone(), mode.to_string());
            std::thread::spawn(move || {
                let msg = vec![0xaau8; size];
                let mut buf = vec![0u8; size.max(64)];
                bar.wait();
                ch.send(format!("{mode} {size} {count}").as_bytes());
                if mode == "oneway" {
                    for _ in 0..count {
                        ch.send(&msg);
                    }
                    ch.recv(2, &mut buf);
                } else {
                    for _ in 0..count {
                        ch.send(&msg);
                        ch.recv(size, &mut buf);
                    }
                }
            })
        })
        .collect();
    bar.wait();
    let t0 = Instant::now();
    for h in hs {
        let _ = h.join();
    }
    t0.elapsed()
}

fn spawn(args: &[&str]) -> std::process::Child {
    let exe = std::env::current_exe().unwrap_or_else(|e| die("current_exe", e));
    let mut c = std::process::Command::new(exe)
        .args(args)
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| die("spawn", e));
    // wait for its "ready"
    let mut out = c.stdout.take().unwrap();
    let mut b = [0u8; 16];
    let _ = std::io::Read::read(&mut out, &mut b);
    c
}

fn bench(scale: f64, variants: &[String]) {
    let prefix = format!("ipcbench.{}", std::process::id());
    let mnt = format!("/tmp/{prefix}");
    let _ = std::fs::create_dir(&mnt);
    let mut server = spawn(&["srv", &prefix]);
    let fd = Fd::open(&format!("/srv/{prefix}.9p"), sys::ORDWR).unwrap_or_else(|e| die("open 9p", e));
    sys::mount(fd, &mnt, sys::MREPL, "").unwrap_or_else(|e| die("mount", e));
    println!("variant\tmode\tsize\tch\tcount\tmsg/s\tMB/s\tus/msg");
    for v in variants {
        if v == "hybrid" {
            let n = (2000.0 * scale) as usize;
            let t0 = Instant::now();
            for _ in 0..n {
                let f = Fd::open(&format!("{mnt}/new"), sys::OREAD).unwrap_or_else(|e| die("new", e));
                let mut b = [0u8; 128];
                let k = f.read(&mut b).unwrap_or_else(|e| die("new: read", e));
                let name = String::from_utf8_lossy(&b[..k]).into_owned();
                let p = Fd::open(&format!("/srv/{name}"), sys::ORDWR).unwrap_or_else(|e| die(&name, e));
                drop((p, f));
            }
            let t = t0.elapsed().as_secs_f64();
            println!("hybrid\tconnect\t-\t1\t{n}\t{:.0}\t-\t{:.1}", n as f64 / t, t * 1e6 / n as f64);
            continue;
        }
        for nch in [1usize, NCH] {
            // pipe: the pipes are ours, their other ends posted for the peer
            let mut posts = Vec::new();
            let mut chs = Vec::new();
            for k in 0..nch {
                if v == "pipe" {
                    let (a, b) = sys::pipe().unwrap_or_else(|e| die("pipe", e));
                    posts.push(sys::post(&format!("{prefix}.p{k}"), &b).unwrap_or_else(|e| die("post", e)));
                    drop(b);
                    chs.push(Arc::new(Ch { rd: a, wr: None }));
                } else {
                    chs.push(Arc::new(open_ch(v, &prefix, &mnt, k, true)));
                }
            }
            let mut p = if v == "direct" { None } else { Some(spawn(&["peer", &prefix, v, &nch.to_string()])) };
            for (mode, base) in [("oneway", 20000.0), ("rt", 5000.0)] {
                for size in SIZES.iter().copied().chain([BIG]) {
                    let count = ((base * scale) / (size as f64 / 1024.0).max(1.0)).max(20.0) as usize;
                    let t = run(&chs, mode, size, count).as_secs_f64();
                    let msgs = (count * nch) as f64;
                    let bytes = msgs * size as f64 * if mode == "rt" { 2.0 } else { 1.0 };
                    println!(
                        "{v}\t{mode}\t{size}\t{nch}\t{count}\t{:.0}\t{:.1}\t{:.1}",
                        msgs / t,
                        bytes / t / 1e6,
                        t * 1e6 / count as f64
                    );
                }
            }
            for ch in &chs {
                ch.send(b"quit");
            }
            drop(chs);
            if let Some(p) = p.as_mut() {
                let _ = p.wait();
            }
            drop(posts);
        }
    }
    let _ = sys::unmount_all(&mnt);
    let _ = server.kill();
    let _ = std::fs::remove_dir(&mnt);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("srv") => srv(&args[1]),
        Some("peer") => peer(&args[1], &args[2], args[3].parse().unwrap_or(1)),
        _ => {
            let mut scale = 1.0;
            let mut vs = Vec::new();
            let mut i = 0;
            while i < args.len() {
                if args[i] == "-n" {
                    scale = args.get(i + 1).and_then(|x| x.parse().ok()).unwrap_or(1.0);
                    i += 2;
                    continue;
                }
                vs.push(args[i].clone());
                i += 1;
            }
            if vs.is_empty() {
                vs = ["pipe", "relay", "direct", "hybrid"].iter().map(|s| s.to_string()).collect();
            }
            bench(scale, &vs);
        }
    }
}
