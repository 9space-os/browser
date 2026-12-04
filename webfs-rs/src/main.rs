// SPDX-License-Identifier: MIT
//
// webfs(4) in Rust, a prototype of the Servo study (S2): the file interface of
// 9front's webfs (sys/src/cmd/webfs, fs.c and http.c as the reference: names,
// what reads give, error strings), with a current HTTP stack under it:
// reqwest/hyper (HTTP/1.1, HTTP/2 by ALPN), rustls with ring and the
// certificates checked against /sys/lib/tls/ca.pem, gzip and brotli decoded
// when the caller asked for no encoding itself, cookies through webcookies(4).
//
// Beyond webfs(4) (the browser's README.md, "webfs-rs beyond webfs(4)"):
// - N/head, listed from the clone on: the mark of these extensions. Empty until
//   the response, then the status line and the headers as they came, one read
//   for the whole head. A client that needs the extensions looks for it after
//   its clone and, without it, uses webfs(4) as it is or refuses (Servo refuses).
// - a ctl write of several lines: each line one message (webfs(4): one message
//   per write; "headers" keeps the rest of its write as its lines)
// - ctl "redirect off": the caller follows redirects itself (Servo's fetch)
// - ctl "cookies off": no cookie jar for this client; Set-Cookie stays in the
//   headers (the caller keeps its own)
// - N/status ("200 OK") and N/headers (the response's headers as they came)
// - timeout (-T) limits the connection (connect, TLS), not the wait for the answer
//   (a long poll answers late): mkclients
//
// usage: webfs-rs [-dD] [-A useragent] [-T timeout] [-m mtpt] [-s service]
//   mounted on mtpt (default /mnt/web), and posted as /srv/service with -s; -s alone
//   only posts: the caller mounts it in its own name space and removes the post, and
//   the server ends with the last mount (/rc/bin/browser does that)

mod ninep;

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bytes::Bytes;
use futures_util::StreamExt;
use ninep::{Dir, Qid, T, R, DMDIR, QTDIR, IOHDRSZ};
use p9win::sys::{self, Fd};
use tokio::sync::{mpsc, watch, Notify};
use url::Url;

const MSIZE: u32 = 64 * 1024 + IOHDRSZ;

// counters for WEBFS_STATS=secs (the study's diagnosis of a hang): printed to stderr
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
static MSGIN: AtomicU64 = AtomicU64::new(0); // 9P requests read from the pipe
static HANDLED: AtomicU64 = AtomicU64::new(0); // taken by the server loop
static OUT: AtomicU64 = AtomicU64::new(0); // answers written
static OUTBYTES: AtomicU64 = AtomicU64::new(0);
static WRITING: AtomicU64 = AtomicU64::new(0); // answers in write() now
static LATER: AtomicU64 = AtomicU64::new(0); // waiting answers begun
static LATERDONE: AtomicU64 = AtomicU64::new(0);
/// -d's clock: seconds since start on each request line
static T0: std::sync::LazyLock<std::time::Instant> = std::sync::LazyLock::new(std::time::Instant::now);
fn ts() -> f64 {
    T0.elapsed().as_secs_f64()
}
static PUSHWAIT: AtomicU64 = AtomicU64::new(0); // fetches waiting for room now
static BUFFERED: AtomicU64 = AtomicU64::new(0); // body bytes buffered, all pipes
const PIPEMAX: usize = 1 << 20; // a body's bytes buffered before the fetch waits

// ---- a byte stream from the fetch to its readers (C webfs: buq.c) ----

#[derive(Default)]
struct PipeSt {
    buf: VecDeque<u8>,
    end: Option<Result<(), String>>, // Some(Ok): all there; Some(Err): broken off
}

#[derive(Default)]
struct Pipe {
    st: Mutex<PipeSt>,
    more: Notify, // data or the end came
    room: Notify, // a reader took some
}

impl Pipe {
    async fn push(&self, b: &[u8]) {
        loop {
            // registered before the look at the buffer: a reader's room.notify_waiters
            // between the look and the wait would be lost otherwise (the fetch hung,
            // four 8 MB bodies at once)
            let wait = self.room.notified();
            {
                let mut st = self.st.lock().unwrap();
                if st.end.is_some() {
                    return;
                }
                if st.buf.len() < PIPEMAX {
                    st.buf.extend(b);
                    BUFFERED.fetch_add(b.len() as u64, Relaxed);
                    break;
                }
            }
            PUSHWAIT.fetch_add(1, Relaxed);
            wait.await;
            PUSHWAIT.fetch_sub(1, Relaxed);
        }
        self.more.notify_waiters();
    }
    fn close(&self, r: Result<(), String>) {
        let mut st = self.st.lock().unwrap();
        if st.end.is_none() {
            st.end = Some(r);
        }
        drop(st);
        self.more.notify_waiters();
        self.room.notify_waiters();
    }
    /// up to n bytes, waiting for some; empty at the end
    async fn read(&self, n: usize) -> Result<Vec<u8>, String> {
        loop {
            let wait = self.more.notified();
            {
                let mut st = self.st.lock().unwrap();
                if !st.buf.is_empty() {
                    let k = n.min(st.buf.len());
                    let v: Vec<u8> = st.buf.drain(..k).collect();
                    BUFFERED.fetch_sub(k as u64, Relaxed);
                    drop(st);
                    self.room.notify_waiters();
                    return Ok(v);
                }
                match &st.end {
                    Some(Ok(())) => return Ok(Vec::new()),
                    Some(Err(e)) => return Err(e.clone()),
                    None => {}
                }
            }
            wait.await;
        }
    }
}

// ---- a request under way ----

#[derive(Clone)]
struct Resp {
    status: String,      // "200 OK"
    ok: bool,            // its body goes to body, else to errorbody
    url: Url,            // where it ended, after redirects
    hdrs: Vec<(String, String)>,
    raw: String,         // the headers as they came: "Name: value\n" each (file headers)
}

struct Conn {
    resp: watch::Receiver<Option<Result<Resp, String>>>,
    body: Pipe,
    error: Pipe,
    task: Mutex<Option<tokio::task::AbortHandle>>,
}

// ---- the file tree ----

#[derive(Clone, Copy, PartialEq, Debug)]
enum UrlPart {
    Url, Scheme, User, Pass, Host, Port, Path, Query, Fragment,
}
const URLPARTS: [(&str, UrlPart); 9] = [
    ("url", UrlPart::Url), ("scheme", UrlPart::Scheme), ("user", UrlPart::User),
    ("pass", UrlPart::Pass), ("host", UrlPart::Host), ("port", UrlPart::Port),
    ("path", UrlPart::Path), ("query", UrlPart::Query), ("fragment", UrlPart::Fragment),
];

#[derive(Clone, PartialEq, Debug)]
enum Node {
    Root,
    Rctl,
    Clone,
    Client(usize),
    Ctl(usize),
    Body(usize),
    Post(usize),
    Error(usize),
    Status(usize),
    Headers(usize),
    Head(usize),
    Parsed(usize),
    Part(usize, UrlPart),
    Header(usize, String),
}

impl Node {
    fn client(&self) -> Option<usize> {
        match *self {
            Node::Root | Node::Rctl | Node::Clone => None,
            Node::Client(c) | Node::Ctl(c) | Node::Body(c) | Node::Post(c) | Node::Error(c)
            | Node::Status(c) | Node::Headers(c) | Node::Head(c) | Node::Parsed(c) | Node::Part(c, _) | Node::Header(c, _) => Some(c),
        }
    }
    fn isdir(&self) -> bool {
        matches!(self, Node::Root | Node::Client(_) | Node::Parsed(_))
    }
}

struct Client {
    refs: usize,
    url: Option<Url>, // set by ctl, taken by the request it starts
    baseurl: Option<Url>,
    request: String,
    hdrs: Vec<(String, String)>,
    redirect: bool,
    cookies: bool, // ctl cookies off: no jar, Set-Cookie left in headers (the client keeps its own)
    conn: Option<Arc<Conn>>,
    lasturl: Option<Url>, // what parsed shows once a request took url
    body_open: bool,
    body_closed: bool,
}

struct Fid {
    node: Node,
    open: bool,
    post: Option<mpsc::Sender<Bytes>>, // postbody: the request's body, ended at clunk
    reading: Option<Arc<Conn>>,        // body, errorbody: the conn opened
}

// ---- answering ----

#[derive(Clone)]
struct Out(Arc<Mutex<Fd>>);

impl Out {
    fn send(&self, m: Vec<u8>) {
        let fd = self.0.lock().unwrap();
        WRITING.fetch_add(1, Relaxed);
        let _ = fd.write(&m);
        WRITING.fetch_sub(1, Relaxed);
        OUT.fetch_add(1, Relaxed);
        OUTBYTES.fetch_add(m.len() as u64, Relaxed);
    }
}

fn hdrname(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_lowercase()).collect()
}

fn errstr(e: &reqwest::Error) -> String {
    let mut s = e.to_string();
    let mut src = std::error::Error::source(e);
    while let Some(x) = src {
        let t = x.to_string();
        if !s.contains(&t) {
            s.push_str(": ");
            s.push_str(&t);
        }
        src = x.source();
    }
    s
}

// ---- cookies: webcookies(4) at /mnt/webcookies/http, per request (and redirect) ----

struct Webcookies;

impl Webcookies {
    fn talk(u: &Url, setcookies: &[String]) -> Option<String> {
        let f = Fd::open("/mnt/webcookies/http", sys::ORDWR).ok()?;
        // only scheme, host and path count (as webfs' http.c gives them)
        let us = format!("{}://{}{}", u.scheme(), u.host_str().unwrap_or(""), u.path());
        f.write(us.as_bytes()).ok()?;
        if !setcookies.is_empty() {
            for c in setcookies {
                f.write(format!("Set-Cookie: {c}\n").as_bytes()).ok()?;
            }
            return None;
        }
        let mut out = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            match f.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => out.extend_from_slice(&buf[..n]),
            }
        }
        let s = String::from_utf8_lossy(&out);
        let v: Vec<&str> = s
            .lines()
            .filter_map(|l| l.trim_end_matches('\r').strip_prefix("Cookie: "))
            .collect();
        if v.is_empty() { None } else { Some(v.join("; ")) }
    }
}

impl reqwest::cookie::CookieStore for Webcookies {
    fn set_cookies(&self, hdrs: &mut dyn Iterator<Item = &reqwest::header::HeaderValue>, u: &Url) {
        let v: Vec<String> = hdrs.filter_map(|h| h.to_str().ok().map(str::to_string)).collect();
        if !v.is_empty() {
            Self::talk(u, &v);
        }
    }
    fn cookies(&self, u: &Url) -> Option<reqwest::header::HeaderValue> {
        Self::talk(u, &[]).and_then(|s| reqwest::header::HeaderValue::from_str(&s).ok())
    }
}

// ---- the server ----

struct Fs {
    out: Out,
    uid: String,
    agent: String,
    timeout: u64, // ms, 0: none
    debug: bool,
    debug9p: bool, // -D: each 9P message too (slow: a write per message)
    http: [reqwest::Client; 4], // by redirect*2 + cookies
    clients: Vec<Option<Client>>,
    fids: HashMap<u32, Fid>,
    msize: u32,
    pending: Arc<Mutex<HashMap<u16, tokio::task::AbortHandle>>>,
}

fn qpath(n: &Node) -> u64 {
    let (lvl, c, x): (u64, u64, u64) = match n {
        Node::Root => (0, 0, 0),
        Node::Rctl => (1, 0, 0),
        Node::Clone => (2, 0, 0),
        Node::Client(c) => (3, *c as u64, 0),
        Node::Ctl(c) => (4, *c as u64, 0),
        Node::Body(c) => (5, *c as u64, 0),
        Node::Post(c) => (6, *c as u64, 0),
        Node::Error(c) => (7, *c as u64, 0),
        Node::Parsed(c) => (8, *c as u64, 0),
        Node::Part(c, p) => (9, *c as u64, *p as u64),
        Node::Status(c) => (10, *c as u64, 0),
        Node::Headers(c) => (12, *c as u64, 0),
        Node::Head(c) => (13, *c as u64, 0),
        Node::Header(c, h) => {
            let mut x: u64 = 0;
            for b in h.bytes() {
                x = x.wrapping_mul(131).wrapping_add(b as u64);
            }
            (11, *c as u64, x & 0xffff_ffff)
        }
    };
    lvl << 56 | c << 32 | x
}

impl Fs {
    fn qid(&self, n: &Node) -> Qid {
        Qid { ty: if n.isdir() { QTDIR } else { 0 }, vers: 0, path: qpath(n) }
    }

    fn name(&self, n: &Node) -> String {
        match n {
            Node::Root => "/".into(),
            Node::Rctl | Node::Ctl(_) => "ctl".into(),
            Node::Clone => "clone".into(),
            Node::Client(c) => c.to_string(),
            Node::Body(_) => "body".into(),
            Node::Post(_) => "postbody".into(),
            Node::Error(_) => "errorbody".into(),
            Node::Status(_) => "status".into(),
            Node::Headers(_) => "headers".into(),
            Node::Head(_) => "head".into(),
            Node::Parsed(_) => "parsed".into(),
            Node::Part(_, p) => URLPARTS.iter().find(|x| x.1 == *p).unwrap().0.into(),
            Node::Header(_, h) => h.clone(),
        }
    }

    fn dir(&self, n: &Node) -> Dir {
        let mode = match n {
            Node::Root | Node::Client(_) | Node::Parsed(_) => DMDIR | 0o555,
            Node::Rctl | Node::Clone | Node::Ctl(_) => 0o666,
            Node::Post(_) => 0o222,
            _ => 0o444,
        };
        Dir { qid: self.qid(n), mode, length: 0, name: self.name(n), uid: self.uid.clone(), mtime: 0 }
    }

    fn cl(&self, c: usize) -> Option<&Client> {
        self.clients.get(c).and_then(|x| x.as_ref())
    }
    fn clm(&mut self, c: usize) -> Option<&mut Client> {
        self.clients.get_mut(c).and_then(|x| x.as_mut())
    }

    /// the response, if the client's request has its headers
    fn resp(&self, c: usize) -> Option<Resp> {
        let conn = self.cl(c)?.conn.as_ref()?;
        let r = conn.resp.borrow();
        match &*r {
            Some(Ok(r)) => Some(r.clone()),
            _ => None,
        }
    }

    fn headers(&self, c: usize) -> Vec<(String, String)> {
        let Some(r) = self.resp(c) else { return Vec::new() };
        let mut v: Vec<(String, String)> = Vec::new();
        for (k, val) in r.hdrs {
            let k = hdrname(&k);
            if k.is_empty() || ["ctl", "body", "postbody", "errorbody", "parsed", "status", "headers", "head"].contains(&k.as_str()) {
                continue;
            }
            match v.iter_mut().find(|x| x.0 == k) {
                Some(x) => {
                    x.1.push_str(", ");
                    x.1.push_str(&val);
                }
                None => v.push((k, val)),
            }
        }
        v
    }

    fn children(&self, n: &Node) -> Vec<Node> {
        match n {
            Node::Root => {
                let mut v = vec![Node::Rctl, Node::Clone];
                for (i, c) in self.clients.iter().enumerate() {
                    if c.is_some() {
                        v.push(Node::Client(i));
                    }
                }
                v
            }
            Node::Client(c) => {
                let c = *c;
                // head (beyond webfs(4)) always, empty until the response: its presence tells a
                // client (Servo) this is webfs-rs, before its first ctl write
                let mut v = vec![Node::Ctl(c), Node::Body(c), Node::Post(c), Node::Error(c), Node::Parsed(c), Node::Head(c)];
                if self.resp(c).is_some() {
                    v.push(Node::Status(c));
                    v.push(Node::Headers(c));
                    for (k, _) in self.headers(c) {
                        v.push(Node::Header(c, k));
                    }
                }
                v
            }
            Node::Parsed(c) => URLPARTS.iter().map(|p| Node::Part(*c, p.1)).collect(),
            _ => Vec::new(),
        }
    }

    fn walk1(&self, n: &Node, name: &str) -> Option<Node> {
        if name == ".." {
            return Some(match n {
                Node::Parsed(c) => Node::Client(*c),
                _ => Node::Root,
            });
        }
        if let Node::Root = n {
            if let Ok(i) = name.parse::<usize>() {
                return self.cl(i).map(|_| Node::Client(i));
            }
        }
        self.children(n).into_iter().find(|x| self.name(x) == name)
    }

    fn clienturl(&self, c: usize) -> Option<Url> {
        if let Some(r) = self.resp(c) {
            return Some(r.url);
        }
        let cl = self.cl(c)?;
        cl.url.clone().or_else(|| cl.lasturl.clone())
    }

    fn content(&self, n: &Node) -> String {
        match n {
            Node::Rctl => format!("useragent {}\ntimeout {}\n", self.agent, self.timeout),
            Node::Ctl(c) => format!("{c}\n"),
            Node::Status(c) => self.resp(*c).map(|r| r.status).unwrap_or_default(),
            Node::Headers(c) => self.resp(*c).map(|r| r.raw).unwrap_or_default(),
            // beyond webfs(4): the status line, then the headers: a client's one read for the head
            Node::Head(c) => self.resp(*c).map(|r| format!("{}\n{}", r.status, r.raw)).unwrap_or_default(),
            Node::Header(c, h) => {
                self.headers(*c).into_iter().find(|x| &x.0 == h).map(|x| x.1).unwrap_or_default()
            }
            Node::Part(c, p) => {
                let Some(u) = self.clienturl(*c) else { return String::new() };
                match p {
                    UrlPart::Url => u.to_string(),
                    UrlPart::Scheme => u.scheme().into(),
                    UrlPart::User => u.username().into(),
                    UrlPart::Pass => u.password().unwrap_or("").into(),
                    UrlPart::Host => u.host_str().unwrap_or("").trim_matches(['[', ']']).into(),
                    UrlPart::Port => u.port().map(|p| p.to_string()).unwrap_or_default(),
                    UrlPart::Path => u.path().into(),
                    UrlPart::Query => u.query().unwrap_or("").into(),
                    UrlPart::Fragment => u.fragment().unwrap_or("").into(),
                }
            }
            _ => String::new(),
        }
    }

    fn newclient(&mut self) -> usize {
        let c = Client {
            refs: 0,
            url: None,
            baseurl: None,
            request: String::new(),
            hdrs: Vec::new(),
            redirect: true,
            cookies: true,
            conn: None,
            lasturl: None,
            body_open: false,
            body_closed: false,
        };
        match self.clients.iter().position(|x| x.is_none()) {
            Some(i) => {
                self.clients[i] = Some(c);
                i
            }
            None => {
                self.clients.push(Some(c));
                self.clients.len() - 1
            }
        }
    }

    fn incref(&mut self, n: &Node) {
        if let Some(c) = n.client() {
            if let Some(cl) = self.clm(c) {
                cl.refs += 1;
            }
        }
    }

    fn decref(&mut self, n: &Node) {
        let Some(c) = n.client() else { return };
        let gone = match self.clm(c) {
            Some(cl) => {
                cl.refs -= 1;
                cl.refs == 0
            }
            None => false,
        };
        if gone {
            if let Some(cl) = self.clients[c].take() {
                if let Some(conn) = cl.conn {
                    if let Some(t) = conn.task.lock().unwrap().take() {
                        t.abort();
                    }
                }
            }
        }
    }

    fn rootctl(&mut self, cmd: &str, arg: &str) -> Result<(), String> {
        match cmd {
            "useragent" => self.agent = arg.into(),
            "timeout" => {
                self.timeout = arg.parse().unwrap_or(0);
                self.http = mkclients(self.timeout);
            },
            "flushauth" | "preauth" => return Err("not in this prototype".into()),
            _ => return Err("bad ctl message".into()),
        }
        Ok(())
    }

    fn clientctl(&mut self, c: usize, cmd: &str, arg: &str) -> Result<(), String> {
        let cl = self.clm(c).ok_or("no client")?;
        match cmd {
            "url" => {
                let u = match &cl.baseurl {
                    Some(b) => b.join(arg),
                    None => Url::parse(arg),
                }
                .map_err(|_| "bad url")?;
                if !matches!(u.scheme(), "http" | "https") {
                    return Err("bad url".into());
                }
                cl.url = Some(u);
            }
            "baseurl" => cl.baseurl = Some(Url::parse(arg).map_err(|_| "bad baseurl")?),
            "request" => {
                cl.request = arg.chars().take_while(|c| c.is_ascii_alphabetic()).collect::<String>().to_ascii_uppercase();
            }
            "headers" => {
                for l in arg.split('\n') {
                    if let Some((k, v)) = l.trim().split_once(':') {
                        cl.hdrs.insert(0, (k.trim().to_string(), v.trim().to_string()));
                    }
                }
            }
            "useragent" | "contenttype" => {
                let k = if cmd == "useragent" { "User-Agent" } else { "Content-Type" };
                cl.hdrs.retain(|x| !x.0.eq_ignore_ascii_case(k));
                if !arg.is_empty() {
                    cl.hdrs.push((k.into(), arg.into()));
                }
            }
            // beyond webfs(4)
            "redirect" => cl.redirect = arg != "off",
            "cookies" => cl.cookies = arg != "off",
            _ => return Err("bad ctl message".into()),
        }
        Ok(())
    }

    /// the client's request, begun: GET (or its request), POST with the body from post
    fn start(&mut self, c: usize, post: Option<mpsc::Receiver<Bytes>>) -> Result<Arc<Conn>, String> {
        let agent = self.agent.clone();
        let debug = self.debug;
        let cl = self.clm(c).ok_or("no client")?;
        let u = cl.url.take().ok_or("no url set")?;
        cl.lasturl = Some(u.clone());
        let mut method = if post.is_some() { "POST".to_string() } else { "GET".to_string() };
        if !cl.request.is_empty() {
            method = std::mem::take(&mut cl.request);
        }
        let mut hdrs = std::mem::take(&mut cl.hdrs);
        let has = |h: &Vec<(String, String)>, k: &str| h.iter().any(|x| x.0.eq_ignore_ascii_case(k));
        if post.is_some() && !has(&hdrs, "Content-Type") {
            hdrs.push(("Content-Type".into(), "application/x-www-form-urlencoded".into()));
        }
        if !has(&hdrs, "Accept") {
            hdrs.push(("Accept".into(), "*/*".into())); // some sites give 403 without
        }
        if !has(&hdrs, "User-Agent") && !agent.is_empty() {
            hdrs.push(("User-Agent".into(), agent));
        }
        hdrs.retain(|x| !x.0.eq_ignore_ascii_case("Connection")); // HTTP/2 has none
        let redir = cl.redirect;
        let jar = cl.cookies;
        let http = self.http[redir as usize * 2 + jar as usize].clone();

        let (tx, rx) = watch::channel(None);
        let conn = Arc::new(Conn { resp: rx, body: Pipe::default(), error: Pipe::default(), task: Mutex::new(None) });
        let cl = self.clm(c).unwrap();
        cl.conn = Some(conn.clone());
        cl.body_closed = false;
        let k = conn.clone();
        let task = tokio::spawn(async move {
            let m = reqwest::Method::from_bytes(method.as_bytes()).unwrap_or(reqwest::Method::GET);
            let mut rq = http.request(m, u.clone());
            for (k, v) in &hdrs {
                rq = rq.header(k.as_str(), v.as_str());
            }
            if let Some(rx) = post {
                let s = futures_util::stream::unfold(rx, |mut rx| async move {
                    rx.recv().await.map(|b| (Ok::<Bytes, std::io::Error>(b), rx))
                });
                rq = rq.body(reqwest::Body::wrap_stream(s));
            }
            if debug {
                eprintln!("webfs: {} {u} +{:.3}", method, ts());
            }
            // no limit on the wait for the answer: the timeout is the connection's
            // (mkclients): a long poll (Matrix's /sync, 30 s) or a slow server answers late
            let r = rq.send().await.map_err(|e| errstr(&e));
            let resp = match r {
                Ok(r) => r,
                Err(e) => {
                    if debug {
                        eprintln!("webfs: {u}: {e} +{:.3}", ts());
                    }
                    k.body.close(Err(e.clone()));
                    k.error.close(Ok(()));
                    let _ = tx.send(Some(Err(e)));
                    return;
                }
            };
            let st = resp.status();
            let status = format!("{} {}", st.as_u16(), st.canonical_reason().unwrap_or(""));
            // with redirect off a redirection is the answer; followed, one left is an error
            let ok = st.is_success() || (st.is_redirection() && !redir && st != reqwest::StatusCode::NOT_MODIFIED);
            let hdrs: Vec<(String, String)> = resp
                .headers()
                .iter()
                .filter(|(k, _)| !jar || !k.as_str().eq_ignore_ascii_case("set-cookie"))
                .map(|(k, v)| (k.as_str().to_string(), String::from_utf8_lossy(v.as_bytes()).into_owned()))
                .collect();
            let raw: String = hdrs.iter().map(|(k, v)| format!("{k}: {v}\n")).collect();
            let info = Resp { status: status.clone(), ok, url: resp.url().clone(), hdrs, raw };
            let _ = tx.send(Some(Ok(info)));
            let (to, other) = if ok { (&k.body, &k.error) } else { (&k.error, &k.body) };
            if !ok {
                other.close(Err(status.clone())); // opening body fails with the status
            } else {
                other.close(Ok(())); // no error
            }
            let t1 = ts();
            if debug {
                eprintln!("webfs: head {} {u} +{t1:.3}", st.as_u16());
            }
            let mut nbytes = 0usize;
            let mut s = resp.bytes_stream();
            while let Some(b) = s.next().await {
                match b {
                    Ok(b) => {
                        nbytes += b.len();
                        to.push(&b).await
                    }
                    Err(e) => {
                        to.close(Err(format!("{status} {}", errstr(&e))));
                        return;
                    }
                }
            }
            if debug {
                eprintln!("webfs: done {u} {nbytes} B +{:.3}", ts());
            }
            to.close(Ok(()));
        });
        *conn.task.lock().unwrap() = Some(task.abort_handle());
        Ok(conn)
    }

    /// an answer that has to wait: run as a task of its own, flushable
    fn later<F>(&self, tag: u16, f: F)
    where
        F: std::future::Future<Output = Vec<u8>> + Send + 'static,
    {
        let out = self.out.clone();
        let p2 = self.pending.clone();
        // held while spawning: the task's answer waits until its handle is in
        let mut pending = self.pending.lock().unwrap();
        LATER.fetch_add(1, Relaxed);
        let h = tokio::spawn(async move {
            let m = f.await;
            LATERDONE.fetch_add(1, Relaxed);
            if p2.lock().unwrap().remove(&tag).is_some() {
                out.send(m);
            }
        });
        pending.insert(tag, h.abort_handle());
    }

    fn handle(&mut self, tag: u16, t: T) {
        let r = self.handle1(tag, t);
        if let Some(m) = r {
            self.out.send(m);
        }
    }

    fn handle1(&mut self, tag: u16, t: T) -> Option<Vec<u8>> {
        let err = |e: &str| Some(ninep::error(tag, e));
        if self.debug9p {
            eprintln!("webfs: <- {tag} {t:?}");
        }
        match t {
            T::Version { msize, version } => {
                self.msize = msize.min(MSIZE);
                let v = if version.starts_with("9P2000") { "9P2000" } else { "unknown" };
                Some(R::new(101, tag).u32(self.msize).str(v).done())
            }
            T::Auth => err("no authentication required"),
            T::Attach { fid, .. } => {
                self.fids.insert(fid, Fid { node: Node::Root, open: false, post: None, reading: None });
                Some(R::new(105, tag).qid(self.qid(&Node::Root)).done())
            }
            T::Flush { oldtag } => {
                if let Some(h) = self.pending.lock().unwrap().remove(&oldtag) {
                    h.abort();
                }
                Some(R::new(109, tag).done())
            }
            T::Walk { fid, newfid, names } => {
                let Some(f) = self.fids.get(&fid) else { return err("unknown fid") };
                if f.open && fid != newfid {
                    // allowed to clone an open fid? webfs' lib9p refuses walks of open fids
                    return err("walk of open fid");
                }
                let mut n = f.node.clone();
                let mut qids = Vec::new();
                for name in &names {
                    if !n.isdir() {
                        break;
                    }
                    match self.walk1(&n, name) {
                        Some(x) => {
                            qids.push(self.qid(&x));
                            n = x;
                        }
                        None => break,
                    }
                }
                if qids.len() < names.len() {
                    if qids.is_empty() {
                        return err("file does not exist");
                    }
                } else {
                    let old = self.fids.get(&fid).unwrap().node.clone();
                    self.incref(&n);
                    if fid == newfid {
                        self.decref(&old);
                    }
                    self.fids.insert(newfid, Fid { node: n, open: false, post: None, reading: None });
                }
                let mut r = R::new(111, tag).u16(qids.len() as u16);
                for q in qids {
                    r = r.qid(q);
                }
                Some(r.done())
            }
            T::Open { fid, mode } => self.open(tag, fid, mode),
            T::Create => err("create prohibited"),
            T::Read { fid, offset, count } => self.read(tag, fid, offset, count),
            T::Write { fid, offset: _, data } => self.write(tag, fid, data),
            T::Clunk { fid } => {
                if let Some(f) = self.fids.remove(&fid) {
                    if let (Node::Body(c), true) = (&f.node, f.open) {
                        if let Some(cl) = self.clm(*c) {
                            cl.body_open = false;
                            cl.body_closed = true;
                        }
                    }
                    drop(f.post); // the request's body ends
                    self.decref(&f.node);
                }
                Some(R::new(121, tag).done())
            }
            T::Remove { fid } => {
                self.handle1(tag, T::Clunk { fid });
                err("remove prohibited")
            }
            T::Stat { fid } => {
                let Some(f) = self.fids.get(&fid) else { return err("unknown fid") };
                let st = ninep::stat(&self.dir(&f.node));
                Some(R::new(125, tag).u16(st.len() as u16).bytes(&st).done())
            }
            T::Wstat => err("wstat prohibited"),
        }
    }

    fn open(&mut self, tag: u16, fid: u32, mode: u8) -> Option<Vec<u8>> {
        let err = |e: &str| Some(ninep::error(tag, e));
        let Some(f) = self.fids.get(&fid) else { return err("unknown fid") };
        if f.open {
            return err("already open");
        }
        let mut node = f.node.clone();
        let wr = mode & 3 != 0;
        match node.clone() {
            Node::Clone => {
                let c = self.newclient();
                node = Node::Ctl(c);
                self.clm(c).unwrap().refs += 1;
                let f = self.fids.get_mut(&fid).unwrap();
                f.node = node.clone();
            }
            Node::Post(c) => {
                if !wr {
                    return err("permission denied");
                }
                let busy = self.cl(c).map(|cl| cl.conn.is_some() && !cl.body_closed).unwrap_or(true);
                if busy {
                    return err("client in use");
                }
                let (tx, rx) = mpsc::channel(16);
                if let Err(e) = self.start(c, Some(rx)) {
                    return err(&e);
                }
                self.fids.get_mut(&fid).unwrap().post = Some(tx);
            }
            Node::Body(c) => {
                if wr {
                    return err("permission denied");
                }
                let Some(cl) = self.cl(c) else { return err("no client") };
                if cl.body_open {
                    return err("client in use");
                }
                let have = if cl.body_closed { None } else { cl.conn.clone() };
                let conn = match have {
                    Some(k) => k,
                    None => match self.start(c, None) {
                        Ok(k) => k,
                        Err(e) => return err(&e),
                    },
                };
                let cl = self.clm(c).unwrap();
                cl.body_open = true;
                let f = self.fids.get_mut(&fid).unwrap();
                f.open = true;
                f.reading = Some(conn.clone());
                let q = self.qid(&node);
                // the answer when the response's headers are there
                self.later(tag, async move {
                    let mut rx = conn.resp.clone();
                    let r = match rx.wait_for(|v| v.is_some()).await {
                        Ok(v) => (*v).clone(),
                        Err(_) => None,
                    };
                    match r {
                        Some(Ok(r)) if r.ok => R::new(113, tag).qid(q).u32(0).done(),
                        Some(Ok(r)) => ninep::error(tag, &r.status),
                        Some(Err(e)) => ninep::error(tag, &e),
                        None => ninep::error(tag, "request gone"),
                    }
                });
                return None;
            }
            Node::Error(c) => {
                let Some(conn) = self.cl(c).and_then(|cl| cl.conn.clone()) else {
                    return err("request not started");
                };
                self.fids.get_mut(&fid).unwrap().reading = Some(conn);
            }
            n if n.isdir() && wr => return err("is a directory"),
            Node::Status(_) | Node::Headers(_) | Node::Head(_) | Node::Header(..) | Node::Part(..) if wr => return err("permission denied"),
            _ => {}
        }
        self.fids.get_mut(&fid).unwrap().open = true;
        Some(R::new(113, tag).qid(self.qid(&node)).u32(0).done())
    }

    fn read(&mut self, tag: u16, fid: u32, offset: u64, count: u32) -> Option<Vec<u8>> {
        let err = |e: &str| Some(ninep::error(tag, e));
        let Some(f) = self.fids.get(&fid) else { return err("unknown fid") };
        let count = count.min(self.msize - IOHDRSZ) as usize;
        let node = f.node.clone();
        if node.isdir() {
            let mut all = Vec::new();
            for n in self.children(&node) {
                all.push(ninep::stat(&self.dir(&n)));
            }
            // whole entries from offset on
            let (mut pos, mut out) = (0u64, Vec::new());
            for e in all {
                if pos >= offset {
                    if out.len() + e.len() > count {
                        break;
                    }
                    out.extend_from_slice(&e);
                }
                pos += e.len() as u64;
            }
            return Some(R::new(117, tag).u32(out.len() as u32).bytes(&out).done());
        }
        match node {
            Node::Body(_) | Node::Error(_) => {
                let Some(conn) = f.reading.clone() else { return err("not open") };
                let isbody = matches!(node, Node::Body(_));
                self.later(tag, async move {
                    let p = if isbody { &conn.body } else { &conn.error };
                    match p.read(count).await {
                        Ok(v) => R::new(117, tag).u32(v.len() as u32).bytes(&v).done(),
                        Err(e) => ninep::error(tag, &e),
                    }
                });
                None
            }
            Node::Post(_) => err("permission denied"),
            n => {
                let s = self.content(&n).into_bytes();
                let o = (offset as usize).min(s.len());
                let e = (o + count).min(s.len());
                Some(R::new(117, tag).u32((e - o) as u32).bytes(&s[o..e]).done())
            }
        }
    }

    fn write(&mut self, tag: u16, fid: u32, data: Vec<u8>) -> Option<Vec<u8>> {
        let err = |e: &str| Some(ninep::error(tag, e));
        let Some(f) = self.fids.get(&fid) else { return err("unknown fid") };
        let n = data.len() as u32;
        match f.node.clone() {
            node @ (Node::Rctl | Node::Ctl(_)) => {
                let s = String::from_utf8_lossy(&data);
                let s = s.trim_end_matches(['\r', '\n']);
                let split = |l: &str| -> (String, String) {
                    match l.find([' ', '\t']) {
                        Some(i) => (l[..i].to_string(), l[i..].trim_start().to_string()),
                        None => (l.to_string(), String::new()),
                    }
                };
                // webfs(4): one message per write, "headers" with the rest of the write as
                // its lines. Beyond: a write of several lines, each a message (fewer round
                // trips for a client that sets url, headers and the rest at once).
                let (cmd0, _) = split(s.lines().next().unwrap_or(""));
                let msgs: Vec<(String, String)> = if cmd0 == "headers" || !s.contains('\n') {
                    vec![split(s)]
                } else {
                    s.lines().filter(|l| !l.trim().is_empty()).map(split).collect()
                };
                let mut r = Ok(());
                for (cmd, arg) in &msgs {
                    r = match node {
                        Node::Ctl(c) => self.clientctl(c, cmd, arg),
                        _ => self.rootctl(cmd, arg),
                    };
                    if r.is_err() {
                        break;
                    }
                }
                match r {
                    Ok(()) => Some(R::new(119, tag).u32(n).done()),
                    Err(e) => err(&e),
                }
            }
            Node::Post(_) => {
                let Some(tx) = f.post.clone() else { return err("not open") };
                self.later(tag, async move {
                    match tx.send(Bytes::from(data)).await {
                        Ok(()) => R::new(119, tag).u32(n).done(),
                        Err(_) => ninep::error(tag, "request gone"),
                    }
                });
                None
            }
            _ => err("permission denied"),
        }
    }
}

fn usage() -> ! {
    eprintln!("usage: webfs-rs [-dD] [-A useragent] [-T timeout] [-m mtpt] [-s service]");
    eprintln!("  (-s alone: only posted; -m mtpt: mounted there too; neither: on /mnt/web)");
    std::process::exit(1);
}

/// The four HTTP clients (by redirect and cookies). timeout (ms, 0: none) limits the
/// connection, its TCP connect and TLS handshake, not the request: a browser's request may
/// wait long for its answer (a long poll), as in a browser; 9front's webfs(4) also limits the
/// wait for a GET's answer, which cut Matrix's /sync (app.element.io) at 10 s.
fn mkclients(timeout: u64) -> [reqwest::Client; 4] {
    let mk = |redir: bool, jar: bool| {
        let b = reqwest::Client::builder();
        let b = if jar { b.cookie_provider(Arc::new(Webcookies)) } else { b };
        let b = if timeout > 0 { b.connect_timeout(Duration::from_millis(timeout)) } else { b };
        b.redirect(if redir { reqwest::redirect::Policy::limited(10) } else { reqwest::redirect::Policy::none() })
            .use_rustls_tls()
            .build()
            .expect("webfs-rs: http client")
    };
    [mk(false, false), mk(false, true), mk(true, false), mk(true, true)]
}

fn main() {
    let _ = ts(); // -d's clock starts here
    let mut agent = "Mozilla/5.0 (compatible; hjdicks)".to_string();
    let mut timeout = 10000u64;
    let mut mtpt: Option<String> = None;
    let mut service: Option<String> = None;
    let mut debug = false;
    let mut debug9p = false;
    let args: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < args.len() {
        let a = args[i].as_str();
        let mut val = || {
            i += 1;
            args.get(i).cloned().unwrap_or_else(|| usage())
        };
        match a {
            "-d" => debug = true,
            "-D" => {
                debug = true;
                debug9p = true
            }
            "-A" => agent = val(),
            "-T" => timeout = val().parse().unwrap_or(0),
            "-m" => mtpt = Some(val()),
            "-s" => service = Some(val()),
            _ => usage(),
        }
        i += 1;
    }
    let uid = std::fs::read_to_string("/dev/user").unwrap_or_else(|_| "none".into());

    // -s alone: posted only, for a caller that mounts it in its own name space and keeps
    // none of it in ours (the browser's /rc/bin/browser, as 9front's postmountsrv): the
    // mount ends with its last user, so does this server. Else mounted (default /mnt/web)
    // from here, in the caller's name space, which this server's procs share.
    let mtpt = match (&mtpt, &service) {
        (None, Some(_)) => None,
        (None, None) => Some("/mnt/web".to_string()),
        (Some(m), _) => Some(m.clone()),
    };
    // each thread a proc on Plan 9: a few workers (the 9P server and the transfers are
    // tasks), and a few for blocking work (reqwest's name lookups, getaddrinfo), which
    // end after a pause (tokio's keep-alive)
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .max_blocking_threads(8)
        .thread_keep_alive(Duration::from_secs(10))
        .enable_all()
        .build()
        .expect("tokio");
    let (ours, theirs) = sys::pipe().unwrap_or_else(|e| {
        eprintln!("webfs-rs: pipe: {e}");
        std::process::exit(1)
    });
    let _posted = service.map(|s| {
        sys::post(&s, &theirs).unwrap_or_else(|e| {
            eprintln!("webfs-rs: /srv/{s}: {e}");
            std::process::exit(1)
        })
    });
    let input = Fd::open(&format!("#d/{}", ours.0), sys::OREAD).expect("webfs-rs: our end");
    let out = Out(Arc::new(Mutex::new(ours)));

    let fs = Fs {
        out,
        uid: uid.trim().to_string(),
        agent,
        timeout,
        debug,
        debug9p,
        http: rt.block_on(async { mkclients(timeout) }),
        clients: Vec::new(),
        fids: HashMap::new(),
        msize: MSIZE,
        pending: Arc::new(Mutex::new(HashMap::new())),
    };

    // the reader: 9P messages assembled by their size field. A pipe keeps a write whole
    // only up to 64 KiB (qio's Maxatomic), and a Twrite of a full iounit is bigger: it
    // comes in two reads.
    let (tx, mut rx) = mpsc::unbounded_channel::<Vec<u8>>();
    std::thread::spawn(move || {
        let mut buf = vec![0u8; MSIZE as usize + 64];
        let mut acc: Vec<u8> = Vec::new();
        'read: loop {
            match input.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    acc.extend_from_slice(&buf[..n]);
                    while acc.len() >= 4 {
                        let size = u32::from_le_bytes([acc[0], acc[1], acc[2], acc[3]]) as usize;
                        if size < 7 || size > MSIZE as usize {
                            // not 9P: hand it on as it is (the server says "bad 9P message")
                            let m = std::mem::take(&mut acc);
                            MSGIN.fetch_add(1, Relaxed);
                            if tx.send(m).is_err() {
                                break 'read;
                            }
                            break;
                        }
                        if acc.len() < size {
                            break;
                        }
                        let m: Vec<u8> = acc.drain(..size).collect();
                        MSGIN.fetch_add(1, Relaxed);
                        if tx.send(m).is_err() {
                            break 'read;
                        }
                    }
                }
            }
        }
    });
    let server = rt.spawn(async move {
        let mut fs = fs;
        while let Some(m) = rx.recv().await {
            HANDLED.fetch_add(1, Relaxed);
            match ninep::parse(&m) {
                Some((tag, t)) => fs.handle(tag, t),
                None => eprintln!("webfs-rs: bad 9P message ({} bytes)", m.len()),
            }
        }
    });
    if let Some(secs) = std::env::var("WEBFS_STATS").ok().and_then(|v| v.parse::<u64>().ok()) {
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_secs(secs));
            eprintln!(
                "webfs-rs stats: in {} handled {} out {} ({} KB) writing {} later {}/{} pushwait {} buffered {} KB",
                MSGIN.load(Relaxed), HANDLED.load(Relaxed), OUT.load(Relaxed), OUTBYTES.load(Relaxed) / 1024,
                WRITING.load(Relaxed), LATERDONE.load(Relaxed), LATER.load(Relaxed), PUSHWAIT.load(Relaxed),
                BUFFERED.load(Relaxed) / 1024
            );
        });
    }
    // mount from here, the caller's name space; the server answers the attach meanwhile.
    // Posted only: our end of it goes, the post and its mounts hold the pipe
    match mtpt {
        Some(m) => {
            if let Err(e) = sys::mount(theirs, &m, 0, "") {
                eprintln!("webfs-rs: mount {m}: {e}");
                std::process::exit(1);
            }
        }
        None => drop(theirs),
    }
    let _ = rt.block_on(server);
    // the 9P line closed (the last mount gone): the program ends, every thread with it
    // (std's exit on Plan 9 kills the procs of the other threads; tokio's would stay)
    std::process::exit(0);
}
