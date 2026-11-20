// SPDX-License-Identifier: MIT
//
// procdump: the procs of a program on 9space at one moment, for a hang (browser
// tests/realweb.rc's watchdog calls it before the kill).  For each proc whose name is
// NAME (proc(3): /proc/N/status), or each PID given:
//   proc PID STATE NAME      (status: the kernel's state, e.g. Rendez, Pread, Semacquire)
//   regs pc=0x.. sp=0x..     (regs: the user state, at the system call or the trap it
//                             waits in)
//   kregs pc=0x..            (kregs: where in the kernel)
//   stack 0x..: w w w w      (mem: the words above sp; return addresses among them)
// tests/symbolize.py on the host names the addresses with the unstripped binary.
// amd64's Ureg (amd64/include/ureg.h): 15 registers, ds es fs gs (u16 each), type,
// error, pc, cs, flags, sp, ss: pc at byte 144, sp at 168.
// usage: procdump [-w WORDS] NAME|PID...      (WORDS: stack words a proc, default 512)

use std::fs;
use std::io::{Read, Seek, SeekFrom};

const PC: usize = 144;
const SP: usize = 168;

fn u64at(b: &[u8], o: usize) -> Option<u64> {
    b.get(o..o + 8).map(|s| u64::from_le_bytes(s.try_into().unwrap()))
}

fn dump(pid: u32, words: usize) {
    let st = fs::read(format!("/proc/{pid}/status")).unwrap_or_default();
    // status (proc(3)): name and user (27 characters each), state (11), numbers; none
    // has a blank in it
    let st = String::from_utf8_lossy(&st).into_owned();
    let f: Vec<&str> = st.split_whitespace().collect();
    println!("proc {pid} {} {}", f.get(2).unwrap_or(&"?"), f.first().unwrap_or(&"?"));
    let regs = fs::read(format!("/proc/{pid}/regs")).unwrap_or_default();
    let (pc, sp) = (u64at(&regs, PC), u64at(&regs, SP));
    match (pc, sp) {
        (Some(pc), Some(sp)) => println!("regs pc={pc:#x} sp={sp:#x}"),
        _ => println!("regs unreadable ({} bytes)", regs.len()),
    }
    if let Some(kpc) = fs::read(format!("/proc/{pid}/kregs")).ok().and_then(|k| u64at(&k, PC)) {
        println!("kregs pc={kpc:#x}");
    }
    let Some(sp) = sp else { return };
    let Ok(mut mem) = fs::File::open(format!("/proc/{pid}/mem")) else {
        println!("mem unreadable");
        return;
    };
    let mut buf = vec![0u8; words * 8];
    if mem.seek(SeekFrom::Start(sp)).is_err() {
        println!("mem: no seek to sp");
        return;
    }
    // the stack may end before WORDS: as much as reads give
    let mut n = 0;
    while n < buf.len() {
        match mem.read(&mut buf[n..]) {
            Ok(0) | Err(_) => break,
            Ok(k) => n += k,
        }
    }
    for (i, c) in buf[..n - n % 8].chunks(8 * 4).enumerate() {
        let ws: Vec<String> = c.chunks(8).map(|w| format!("{:#x}", u64::from_le_bytes(w.try_into().unwrap()))).collect();
        println!("stack {:#x}: {}", sp + (i * 32) as u64, ws.join(" "));
    }
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut words = 512;
    if args.first().map(String::as_str) == Some("-w") && args.len() > 1 {
        words = args[1].parse().unwrap_or(512);
        args.drain(..2);
    }
    if args.is_empty() {
        eprintln!("usage: procdump [-w WORDS] NAME|PID...");
        std::process::exit(2);
    }
    for a in &args {
        if let Ok(pid) = a.parse::<u32>() {
            dump(pid, words);
            continue;
        }
        // a name: every proc whose status names it
        let mut pids: Vec<u32> = fs::read_dir("/proc")
            .map(|d| d.filter_map(|e| e.ok()?.file_name().to_str()?.parse().ok()).collect())
            .unwrap_or_default();
        pids.sort();
        let me = std::process::id();
        for pid in pids {
            if pid == me {
                continue;
            }
            let st = fs::read(format!("/proc/{pid}/status")).unwrap_or_default();
            let st = String::from_utf8_lossy(&st).into_owned();
            if st.split_whitespace().next() == Some(a.as_str()) {
                dump(pid, words);
            }
        }
    }
}
