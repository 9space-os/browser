# browser: notes

The log of the browser part, newest section last. Before it: the feasibility study
in the lab (2026-11-16/17; its report and the plan are outside git), which ran Servo
v0.8.0 with 18 Servo commits, 5 mozjs commits and 11 patched crates.

## 2026-11-20: the part, on a Servo nightly (phase 0, step 0)

The user: Servo stays the 9space browser, updated first, to a nightly ("it contains
many bug fixes"), not a release.

### The pin

- Nightly 2026-11-19 (servo/servo-nightly-builds, published 2026-11-19T23:44:28Z):
  "Nightly build based on servo/servo@9f8bb566a78aa22f8fba9500f4eaff1de2324edc".
- servo/servo 9f8bb566a78aa22f8fba9500f4eaff1de2324edc, committed
  2026-11-19T14:36:15Z, 366 commits past v0.8.0 (v0.8.0 is on a release branch;
  merge base a19af13ee).
- `rust-toolchain.toml`: 1.99.1, as v0.8.0 (9space's rustc: 1.102): no Rust work.
- From its Cargo.lock:
  - mozjs 0.27.0 / mozjs_sys 153.7.0-0 = servo/mozjs tag mozjs-sys-v153.7.0-0,
    98b5cfe02dbe00f347aa85fe0cc6bb66791f6342 (2026-11-14, "Security bump
    SpiderMonkey to 153.7.0 (#846)"), 3 commits past the study's mozjs-sys-v153.6.0-1.
  - stylo 0.24.0 and its siblings from git: servo/stylo
    53f67a4d1486efcd742ec3a700fa3f89f45fec7a (2026-11-16); was 0.23.0 from crates.io.
    Patched under `[patch."https://github.com/servo/stylo"]`, every crate of its
    workspace from the one archive.
  - unchanged: dlib 0.5.3, imsz 0.4.1, inventory 0.3.25, ipc-channel 0.23.1,
    libsqlite3-sys 0.36.0, mozangle 0.7.1, rustls-platform-verifier 0.7.1,
    surfman 0.14.0, webdriver 0.54.0, wr_glyph_rasterizer 0.70.1; winit 0.30.13,
    libc 0.2.191 (the toolchain's patches).
  - cc 1.10.0 -> 1.11.1: the toolchain has a cc-1.11.1 patch; cargo takes it.
- Archives (GitHub's /archive/<commit>.tar.gz) in distfiles.list, sha256 from
  sha256sum: servo 28d3d68f8a3bae4218a40b1cf1629314cacb35b3274b1fe9d9d1d944c6200175,
  mozjs 31bb81d513b14eded1a05f3ae030f6db8b705c4c08d6d73d4517b2997c0e1838,
  stylo 901196985de923311bb940faec213ab3ce6a3811cd88738b051d6ffc75ea283a.
- An archive is not byte for byte the commit's tree: `git archive` converts line
  endings by .gitattributes and expands `export-subst`. Seen: servo
  `support/android/apk/gradlew.bat`, wpt's `attrs/.git_archival.txt`; mozjs two
  `build/pgo/certs/*.certspec`. None is built; the archive is the reference
  (`pristine`), the patches apply to it.

### Rebase decisions

Servo, 18 study commits -> 17 patches:
- `Cargo.lock` left out of every patch (`git am --exclude=Cargo.lock`): the study's
  lock hunks were cargo's output for the lab's [patch] set, not edits. One new last
  patch (0017) is the lock: upstream's, then `cargo update -p getrandom@0.4.1
  --precise 0.4.3` and `-p mio@1.2.4 --precise 1.2.1` with the plan9 [patch] set (the
  toolchain's patches are those versions). Against upstream's lock only getrandom
  0.4.1's wasm dependencies and mio 1.2.4 go; getrandom 0.4.3, mio 1.2.1, r-efi 6.0.0,
  p9win, servoshot come in; nothing else moves.
- Dropped, empty without the lock: "Cargo.lock" and "Cargo.lock with the study's
  patched dlib and inventory".
- All others apply cleanly except "servoshell builds" (now 0015), merged three-way in
  `panic_hook.rs`: upstream wrapped the hard-fail block in
  `should_panic_hook_suppress_termination()`; the plan9 `abort()` sits inside it.
- No patch became empty: upstream fixed none of the study's points.
- Read by hand: upstream's memmap2 users (shared/fonts' `font_identifier.rs`,
  fonts/freetype) are all behind the study's `not(plan9)`; servoshell's new memmap2
  dependency is OHOS-only.
- New platform-dependent crates: jiff 1.0 with jiff-tzdb-platform. plan9 is not
  `target_family = "unix"` for rustc, so jiff takes its "unsupported platform"
  branch: it builds, without a platform tz database (jiff-tzdb-platform is only for
  windows/wasm), and the system time zone is UTC. Servo's jiff users: devtools,
  directory listings, `document.lastModified`, media fragments; JS `Date` is
  SpiderMonkey's own. A bundled tzdb would not help (it does not know which zone is
  the local one). Chosen: UTC for now; the fix is a jiff `sys::get` for plan9 from
  `$timezone` (/adm/timezone's format), later, as a crate patch.
  Others to watch in the first build: multiversion/target-features, brotli 9.

mozjs, 5 commits: all apply cleanly on mozjs-sys-v153.7.0-0. 0003 (MOZJS_STUDY_PBL,
the study's Linux comparison builds) is kept while comparisons are made; it goes then.

Crates: the 10 at unchanged versions keep their patches, re-exported against the
crates.io `.crate` (without the study's stray `.orig` files; pristine + patch = the
lab's crate, checked with `diff -r`). stylo's patch applies unchanged to 53f67a4d.

### The part's shape

- `fetch.sh` is the only step with network: archives (checked against
  distfiles.list), `.crate` files (checked against the pristine Cargo.lock), then
  `prepare.sh`, then `cargo vendor` of both lockfiles into CACHE/browser/vendor (1053
  crates, 1.2 GB). Checked: both workspaces resolve with `--frozen`, the vendored
  source and an empty CARGO_HOME (no registry, no git cache).
- Two cargo configs beside the toolchain's `cargo-plan9.toml` (cargo merges the
  [patch] tables of several `--config` files; checked: `--locked` holds):
  `cargo-browser.toml` for Servo, `cargo-webfs.toml` (only p9win) for webfs-rs (both
  changed since: see "The crates.io crates into the Rust toolchain"). One
  shared set would tie webfs-rs' lockfile to Servo's: cargo writes the unused
  [patch] entries into it (`[[patch.unused]]`). Keys `name-version`, so no key of the
  toolchain's file is replaced.
- webfs-rs: `p9win = "0.1"`, patched to the tree's `sys/src/rust/plan9/p9win` (the
  lab named it by a relative path into the tree). Its lockfile lost the lab's unused
  [patch] notes; no package changed.
- servoshell is built with `js_jit` (the study's servoshell had no JIT; the study
  found the JIT mandatory: JS ~20x slower without). servoshot has it by default.
- The compat header (`compat/include`) is a workaround for APE's gaps (`memalign`,
  `<sys/syscall.h>`, `intptr_t` from `<unistd.h>`): the clean fix is in APE; then the
  header goes.
- Found on the way, not ours: the toolchain's generated `cargo-plan9.toml` (2026-11-12)
  has its paths under `nfront/`, a symlink of an old layout beside the umbrella
  pointing at it; it works through the symlink; rerunning its `scripts/cargo-config.sh`
  would write the current paths.

### The X1's "framing bug" of webfs-rs (2026-11-19): two builds of different days

On the X1, servoshot's requests through webfs-rs came out as one URL with the
other ctl messages in it (`…Hauptseiteredirect%20offcookies%20offrequest%20GET…`).
Read from the X1's webfs-rs log (-d, kept with the X1 notes):
- the client's ctl write arrives whole in one 9P Twrite, a line per message
  (`\n` between them): nothing ran together on the way;
- the log lines are `webfs: GET <url>` without the `+s` times: the format of
  webfs-rs before the lab's commit 06600b5 (2026-11-17 12:41), the commit that
  brought multi-line ctl writes. Before it a write was one message: `url` got the
  whole rest of the write as its argument, and `Url::parse` dropped the newlines
  (WHATWG) and encoded the spaces (`%20`): exactly the log.
- servoshot was built after Servo's commit "webfs requests bundled" (the same
  minute), which writes all messages at once.
So the X1 had a webfs-rs built before the extension and a servoshot built after
it. Today's webfs-rs splits the lines (main.rs, `write`): no fix in it for this.
The cause, programs of different states put together by hand, is gone with this
part: build.sh builds servoshot, servoshell and webfs-rs from one commit into
out/amd64.

Against a webfs without the extensions (9front's, an old webfs-rs) Servo's one ctl
write fetched a wrong URL, page by page. Now (to be tested in the first guest run):
- webfs-rs lists `head` in a client's directory from the clone on (empty until the
  response; before, only once the response was there): webfs-rs' mark, before the
  client's first write. 9front's webfs(4) has no file of that name. This is now part
  of webfs-rs' interface (README.md "webfs-rs beyond webfs(4)", main.rs' header): it
  marks all the extensions (multi-line ctl, redirect off, cookies off, N/status,
  N/headers, N/head); a client without it uses webfs(4) as it is or refuses. To go
  into webfs(4) with webfs-rs (phase 1).
- Servo's webfs client asks once per process for `N/head` after its first clone and,
  without it, refuses every request before writing ctl, with one error (stderr and
  the log): "the webfs at /mnt/web is not webfs-rs ...".
- tests/webfskind.rc: with webfs-rs, `head` at the clone and a page loads; with
  9front's webfs on /mnt/web, exactly one refusal line. Without the fix that line is
  missing (the negative check fails) and webfs fetched the wrong URL.

### The guest tests (tests/, from the lab's webtest)

- `lib.rc`: `gpu` starts aux/virtiogpu only if no driver serves (a `device` line in
  `/shr/gpu/N/status`, shr(3); the tree's tests do the same): the study's scripts
  started it unconditionally or tested the old `/dev/gpu/0/status`, so a second
  driver came up on the same device (the open "double sleep"). `web` unmounts
  whatever is on /mnt/web in the private name space and mounts webfs-rs of /tests:
  the X1's 9front webfs on /mnt/web made the study's `test -e /mnt/web/clone ||`
  skip webfs-rs.
- `guest.sh` (host): refuses while any QEMU runs; venus as the tree's gpu tests,
  hostmem 1G (the study: 256M too small for long pages); the CA roots of
  distfiles.list as /sys/lib/tls/ca.pem; through the Rust toolchain's tests/guest.sh.
- Not yet carried over: input, clipboard, net, multi-program, games, Speedometer
  (the benchmarks are downloads: to come as distfiles).

### The crates.io crates into the Rust toolchain (2026-11-20)

The user: "crates werden in toolchain/rust/crates verwaltet, das gilt auch für den
browser", and "nur die crates aus crates.io": the crates downloaded from crates.io live
in toolchain/rust, the crates Servo brings itself (its components, its git sources such as
stylo) stay here; mozjs (crates.io in Servo's lock) stays here too, the user's exception
(a whole engine from servo/mozjs' git archive). So the 10 crates.io crates (dlib, imsz,
inventory, ipc-channel, libsqlite3-sys 0.36.0, mozangle, rustls-platform-verifier
0.7.1, surfman, webdriver, wr_glyph_rasterizer) are the toolchain's now: its
patches/crates, crates/, cargo-plan9.toml (beside the versions it patched before, keys
of their own), and p9win for webfs-rs there too. Here stay what is no crates.io crate:
mozjs (mozjs/) and stylo's git source (patches/crates/stylo-<commit>.patch, crates/,
`[patch."https://github.com/servo/stylo"]`), in cargo-browser.toml.
- fetch.sh fetches no `.crate` any more; it checks that every crate directory of the
  toolchain's cargo-plan9.toml is there (else: its scripts/crates-patch.sh init).
- cargo-webfs.toml is gone: webfs-rs takes the toolchain's config alone. Its lockfile
  names the toolchain's unused [patch] entries (cargo's `[[patch.unused]]`), as every
  user of that config; no package changed.
- Checked before the toolchain's commit: Servo resolves `--locked` with the toolchain's
  new config and a cargo-browser.toml of mozjs and stylo; its Cargo.lock unchanged.

### The `production` profile for the CD (the user, 2026-11-20; done 2026-12-10, below)

The CD's build is to use Servo's `production` profile (servo/Cargo.toml: inherits
`release`, `lto = true`, `codegen-units = 1`, `opt-level = "s"`). Once servoshell works:
measure it against `release` (phase 0's profile): binary size, page-load times (the
realweb list), build time. build.sh then gets a profile switch.

### The first build's warnings in our plan9 branches (2026-11-20)

- clipboard (components/servo/clipboard_delegate.rs): the plan9 backend had no
  fallback without /dev/snarf (servoshot without a window system, a name space without
  wsys/rio): copy and paste were lost, and `fallback_clipboard` was dead code (5
  warnings). Now as the other backends: /dev/snarf, on its errors the in-process
  fallback.
- Upstream's, left: http_loader/fetch/resource_thread's devtools variables (used only
  with the `devtools` feature, which this build leaves out; the webfs path feeds
  devtools as hyper's does) and `create_sandbox` (only the multiprocess path).

### cargo: the host's, not pinned through rustup (2026-11-20)

scripts/cargo-env.sh pinned rustup to the version servo/rust-toolchain.toml names
(RUSTUP_TOOLCHAIN=1.99.1): on a fresh host rustup would fetch exactly that cargo while
building, or the build fails. Not needed: the compiler is the toolchain's stage1 rustc,
cargo only resolves and drives it. Now the host's cargo, as for the tree's Rust programs
(dist's wiki, Host-requirements: "cargo (rustup or the distribution's)"), with a check
that it is at least Servo's version (else a clear error). Left for the distribution as a
whole: cargo is a host tool that does not come from 9space's own sources (the tree's
Rust build and Rust's bootstrap share that); a cargo built by toolchain/rust for the host
would close it there.

### Planned: multiprocess (`--multiprocess`), after phase 0 (2026-11-20)

The user: "Mehrprozessbetrieb auch testen und bei Erfolg aktivieren". Read so far:
- ipc-channel 0.23.1 on plan9 is its in-process backend (our crate patch, as
  android/ios/wasi): nothing crosses a process. Servo's side is mostly there: plan9
  takes the unsandboxed spawn (`current_exe()` + Command with the one-shot server's
  name; our std has `current_exe()`), gaol is off.
- Plan: an ipc-channel backend for plan9 (a crate patch, so in toolchain/rust), the
  Windows backend's model (handles by name, not SCM_RIGHTS): channels as pipe(2)
  (write boundaries kept, atomic up to 32 KB, larger messages in fragments); a channel
  inside a message as a posted pipe end, by name; the one-shot server a posted entry;
  ReceiverSet as a reader proc per receiver into crossbeam; shared memory first copied
  (v1).
- From the review: the entries in a private srv of the main process (its own name
  space: #s bound privately, or shr(3)'s per-user tree), never the global /srv: the
  later sandbox (RFNOMNT) needs no redesign and leftovers go with the process group.
  v2 shared memory over shr(3)'s named segments (built for the GPU drivers' /shr/gpu;
  ORCLOSE and SG_LOST answer the lifetime). Measure the proc count under -M early (one
  page, many tabs). Acceptance: ipc-channel's own tests cross-compiled in the guest,
  before Servo.
- Then: servoshell/servoshot with -M on realweb pages (stability, memory, load time
  against single-process); the default only if stable and not slower; the sandbox per
  content process with name spaces is phase g.

### Found: webfs-rs takes a pipe read for a whole 9P message (2026-11-20)

webfs-rs' reader assumes "one 9P message a read (pipes keep the writes' boundaries)"
and negotiates msize 64 KiB + 24. A pipe keeps a write whole only up to qio's
Maxatomic, 64 KiB (sys/src/9/port/qio.c; pipe(3) says "typically 32768"): a Twrite of
a full iounit (65536 bytes of data and 23 of header) comes in two reads, and webfs-rs
would parse a cut message. The fix: messages assembled by their size field, not by
the read (tests/ipcbench's server does so too).
Correction, after the guest run: not reachable through mount(2). The kernel's mount
driver offers msize = IOHDRSZ+32768 (sys/src/9/port/devmnt.c, MAXRPC) and webfs-rs takes
the smaller one, so no message through a mount exceeds 32792 bytes, below Maxatomic:
the old webfs-rs passed tests/webfsbig.rc too (the check did not fire). Only a client
that speaks 9P to webfs-rs' /srv entry itself with msize > 64 KiB would cut a message.
The assembly stays as robustness (the tree's ninep crate brings it as Frames);
webfsbig.rc stays as a plain regression check (a 64 KiB write through the mount).

### The IPC measurement for ipc-channel's backend (tests/ipcbench, 2026-11-20)

The user asked whether the backend could be 9P (Servo's main process a file server,
a channel a file, the sandbox nearly free). tests/ipcbench measures, between two
processes: pipe (the baseline), relay (9P, client to server to client: content to
content), direct (9P with the server as the peer: main and content process, one hop),
hybrid (9P only to hand out pipes: connects/s). Each at 64 B, 1 KiB, 32 KiB (msg/s) and
1 MiB (MB/s), one way and round trip, 1 and 8 channels. Proposed rule: pure 9P if direct
reaches >= 50 % of the pipe at 1 KiB round trips and enough MB/s for a 60 fps page's
display lists; else the hybrid. The user decides with the numbers (QEMU, the X1).

### Done: one ninep crate (the user's rule "modular", dist 17e5c29; done 2026-12-10)

Code used in more than one place lives once. webfs-rs' `src/ninep.rs` is a copy of the
tree's ui (`sys/src/cmd/ui/src/ninep.rs`); tests/ipcbench takes webfs-rs' file by
`#[path]` (no third copy, but tied to webfs-rs). Once the tree has its crate
`sys/src/rust/plan9/ninep` (the ui session is making it): webfs-rs and ipcbench depend
on it by version and take it through a [patch] entry, as p9win; webfs-rs' copy goes.
The ipc-channel plan9 backend, if it speaks 9P, takes it too.

## 2026-11-20: the first guest runs on the nightly (QEMU)

Build (release, nice -n 19, JOBS=8, TMPDIR on disk): from scratch 21 min 32 s
(webfs-rs 46 s, servoshot 13 min 57 s with SpiderMonkey and the JIT, servoshell 6 min 47
s); incremental 48 s. out/amd64, md5sum: servoshell 01fc98d83d91cbd72052d642b42cdbe8
(155116688 B), servoshot 56c407dc021dabb9db71efc325b8df36 (147355024), webfs-rs
d5ce014db6a41717407856e4c9e90d63, ipcbench 7fe02f1942a77f2bdaea0f9bedb37980; for the
negative checks servoshot.before a6d17444cd600179f3cf9124e492d03c (the pref, no clipboard
fallback), webfs-rs.before 4148f2ef7dc3f830ca53036c7cb940fb (the first build).

Guest: QEMU/KVM, 4 vCPUs, 4 GB, venus hostmem 1G (tests/guest.sh). Two runs; the first
ended after 10 min: the toolchain's guest.sh has GUEST_TIMEOUT 600 s, ours now sets 5400.

### The checks

| test | now | the build before (negative check) |
|---|---|---|
| webfskind | 4/4: head at the clone, a page through webfs-rs, refused once under 9front's webfs | – |
| clipfallback | 2/2: readText gives back writeText's text without /dev/snarf | 1/2: `got ""` (fails, as it must) |
| webfsbig | 3/3 | 3/3: the check does not fire (see the correction above): a regression check only |
| shell (servoshell in wsys) | runs: "wsys has the buffers", ~10.5 ms a frame when idle | – |

Seen: the refusal comes twice in servoshot's output, from eprintln and from log::error
(servoshot has a logger; the comment saying otherwise is wrong). To do: the eprintln goes,
the check counts the log line. servoshell: "warning: process exceeds 100 file descriptors"
(the kernel's warning; harmless, to keep in mind).

### realweb (tests/realweb.rc, 5 runs a site, Complete in s, mean (min-max))

| site | QEMU now, webfs-rs | QEMU now, direct | X1 2026-11-19, direct | QEMU study 11-17, webfs-rs | Linux 4 cores |
|---|---|---|---|---|---|
| Wikipedia main page | 1.42 (0.64-2.57) | 1.91 (1.31-2.42) | 2.80 | 2.17 | 0.43 |
| Wikipedia article | 1.71 (0.73-2.27) | 1.39 (0.76-1.94) | 1.70 | 1.96 | 0.53 |
| tagesschau | 2.92 (1.50-3.97) | 3.68 (1.46-8.72) | 3.63 | 2.38 | 0.73 |
| heise | 3.51 (2.08-4.93) | 2.49 (2.11-2.97) | 2.71 | 2.36 | 0.48 |
| GitHub | 2.44 (1.13-4.12) | 3.76 (2.11-4.69) | 4.48 | 4.47 | 3.80 |
| MDN | 1.68 (0.62-2.51) | 1.30 (0.59-2.03) | 1.34 | 1.61 | 0.54 |

60/60 runs reached Complete, no panic. The nightly is not worse than the study's v0.8.0:
in the same spread, faster on the Wikipedia main page and GitHub, slower on heise via
webfs-rs (heise had 231-473 requests per run, up to twice as many). Again no consistent
difference between webfs-rs and Servo's own network stack. One hang: wp-plan9-5 (direct)
reached Complete at 1.95 s, and then nothing: the watchdog killed it after 150 s (once in
60; below, "The hang after Complete"). The X1 run of the nightly comes with phase 0's X1
tests.

### ipcbench and the decision on ipc-channel's backend

Between two processes, msg/s (µs a message), QEMU, guest 2 (one run each):

| | pipe | 9P direct (server is the peer) | direct/pipe | 9P relay (two hops) |
|---|---|---|---|---|
| one way 64 B, 1 ch | 1,611,745 (0.6) | 273,251 (3.7) | 17 % | 123,586 (8.1) |
| one way 1 KiB, 1 ch | 1,268,693 (0.8) | 260,325 (3.8) | 21 % | 124,784 (8.0) |
| one way 32 KiB, 1 ch | 525,891 (1.9) | 120,042 (8.3) | 23 % | hung (below) |
| round trip 64 B, 1 ch | 312,864 (3.2) | 120,561 (8.3) | 39 % | |
| round trip 1 KiB, 1 ch | 281,264 (3.6) | 125,846 (7.9) | 45 % | |
| round trip 32 KiB, 1 ch | 125,388 (8.0) | 71,909 (13.9) | 57 % | |
| round trip 1 KiB, 8 ch | 630,289 | 128,813 | 20 % | |
| round trip 1 MiB, 1 ch (MB/s) | 9,019 | 2,347 | 26 % | |

Hybrid (9P only to connect: open `new`, read a /srv name, open it): 3,441 connects/s
(291 µs); its messages are the pipe's. The pipe's 1 MiB numbers are cache-hot copies
(upper bounds).
- direct reaches 45 % of the pipe at 1 KiB round trips with one channel (the proposed rule
  asked for 50 %) and does not scale: with 8 channels the one server loop stays at ~129k
  round trips/s, where pipes grow to 630k. Bulk would be enough (2.3 GB/s against tens of
  MB/s of display lists at 60 fps).
- relay hung at 32 KiB one way in both runs (killed by the watchdog): most likely
  ipcbench's own server, which writes its replies blocking from its one loop, so both
  directions of the pipe can fill. Not pursued (the decision below), a measuring artifact.

The user's decision (2026-11-20): "servo soll seine interne Kommunikationsarchitektur
behalten, 9p nur da wo es sinn macht". ipc-channel keeps its model and interface; the
plan9 backend is native: pipes for the messages, a private srv for naming and connecting
(the hybrid's connect, 9P there if it keeps it simpler), shr(3)/segments for shared memory
later. 9P where it fits Plan 9: the file services (webfs-rs; perhaps /mnt/browser). Backend
v1 after phase 0.

### The hang after Complete (wp-plan9-5, 2026-11-20): what is known, how to catch it

Not an exit hang (as first written): the run's log has no "servoshot: OUT written" line,
so servoshot never left its loop. After Complete the loop waits SETTLE_MS (3000) and
breaks; its own timeout (120 s, "servoshot: timeout at") did not come either, and the loop
blocks only 50 ms a round in `waker.wait`. So the main thread stayed for >= 145 s inside
one call: `servo.spin_event_loop()`, `webview.paint()` (WebRender, the GPU) or, after the
loop, `read_to_image` (pixels back through Zink and venus). Which, and where the other
procs were, only a dump shows:
- tests/procdump (Rust, std only): for each proc of a name, the state (proc(3) status),
  pc and sp (regs: the user state at its system call), the kernel pc (kregs), stack words
  above sp. realweb.rc's watchdog runs it on servoshot before the kill (64 words a proc,
  "dump: " lines in the log).
- build.sh keeps every unstripped program in CACHE/browser/debug/MD5/ (MD5 of the
  stripped one): the dump is named with the build that ran. ~350 MB per build of
  servoshot and servoshell: to prune by hand (keep the builds whose logs matter).
- tests/symbolize.py (host): the dump's pc and the stack words in the text, by addr2line
  (function names; Servo's release profile has no line tables). Tried on a made-up dump.
Next guest: realweb with procdump; a hang then shows its threads. Until it recurs it
stays open (1 in 60; the study saw none in its 30 + 30 runs of this list).
- Possibly related (the other sessions, 2026-11-20): venus clients attached the whole
  hostmem BAR and wrote into each other's ring memory; the ui session's fix (a segment
  per blob) comes first. The hunt runs on that state, not to chase a bug fixed already.
- procdump is the means for now; when the tree's acid reads ELF symbols and unwinds by
  frame pointers (libmach, the stability session's work), acid's stk() on the hung procs
  replaces procdump and symbolize.py.

Also changed for the next build (not yet built): the refusal's eprintln goes (Servo's
logger prints errors to stderr: env_logger's default level; the line came twice);
webfskind counts the log line. clipfallback runs servoshot with RUST_LOG=warn: env_logger
prints only errors otherwise, so the fallback's warning never showed, and checks it.

### Phase 0 without laptops (the user, 2026-11-20)

The ThinkBook is out of testing. The X1 was out for a while and is back (2026-11-20, by
PXE; the system installed on its SSD stays untouched): phase 0's X1 tests (input, 2 h of
memory, ipcbench on hardware) are on again, on the coordinator's word. The QEMU versions
stay as well: input and memory in a guest (venus), once the RX 7600 is the host's again
(bound to vfio-pci now; tests/guest.sh refuses without a render node) and the ui session's
venus fix is in. Phase 0 is done after those runs and the hunt for the hang after
Complete.
- tests/input.rc: the study's input test with checks (loaded, focus, typed "plan9
  servo", wheel down and back, the link followed), the page from /tests.
- tests/memsoak.rc: servoshell 2 h in wsys, a real site of the list every 90 s through
  its address bar (Ctrl-L, the URL, Enter), a sample a minute (the system's user pages,
  servoshell's memory, procs, fds); at the end alive or not, first/peak/last.
- Keys by script: the tree's aux/kbdtype (kbdtype(8), tree c6fa66fc9; in every guest's
  root): `aux/kbdtype text` types the runes as kbd(3) c messages, -p/-r hex press and let
  go a key (Kctl f017, Enter 0a); lib.rc's type, ctl, enter, go. One tool for keys: it
  replaced tests/ui's uipeek -k/-p/-r (used here first, copied into /tests by guest.sh;
  that copy is gone) and, before that, a generator of message files in guest.sh.
- memsoak blocks the one guest for 2 h and more: it gets a late slot (unattended).
  tests/soak.sh OUTDIR runs it with the time it needs and leaves console.log, guest.log,
  the md5s and summary.txt in OUTDIR/memsoak-DATE-TIME/ (OUTDIR given on the command
  line: CACHE/browser, on disk and outside git, never /tmp, a tmpfs; the coordinator,
  2026-11-21).
- The X1 run (prepared): tests/x1-stage.sh copies the material into the PXE root's
  /tests/browser/ (CLI_DIR/pxe/ufsroot; marker .browser-tests; -r takes it out again);
  tests/x1-run.sh -H ADDR runs rc over the X1's 9front-mcp by the tree's
  scripts/guest/mcp.py (the address from the stability session's PXE setup, outside the
  repository; the token from PXE_DIR/mcptoken, never shown). The rc scripts take their
  directory from $0 ($tests). Order: the user confirms the X1 is free; stage (announced
  with the md5s); input, realweb, ipcbench, memsoak; the logs from out/; stage -r; the
  announced reboot (`fshalt -r` over MCP), then check that MCP answers again. mcp.py
  keeps a session id per server since tree 213dc8819 (it had one file, $CLI_DIR/mcp.sid,
  for all its users).

## 2026-11-21: the build with procdump, the hang caught (QEMU)

Build on tree fad378d1d (incremental): servoshot 4802ac167b6bdbb222346f44666149df,
servoshell 3db93d704500d6390292ec898025e7ba, webfs-rs d5ce014db6a41717407856e4c9e90d63
(unchanged), procdump 36c9dcf3081937a77a984b1ada7130f0 (md5sum of out/amd64; the
unstripped ones in CACHE/browser/debug/MD5/). procdump needed a Cargo.lock (build.sh
builds `--frozen`): `cargo generate-lockfile --offline` on the toolchain's config, only
procdump itself and the toolchain's `[[patch.unused]]`, as ipcbench's.

One guest (tests/guest.sh, venus, 4 vCPUs, 4 GB), ~9 min:
- webfskind 4/4; clipfallback 3/3 (the fallback's warning now a check: RUST_LOG=warn).
- input: stopped after "ok loaded" at "input.rc:59: token '=': syntax error": an
  apostrophe ("servoshell's") in a fail message opened an rc quote that ran on into the
  later lines. Fixed; every tests/*.rc now parses with plan9port's rc (each wrapped in a
  function body, the here-documents' bodies apart). To run again.
- realweb (rep5, webfs-rs): 29/30 reached Complete, no panic. Mean first Complete, s
  (min-max): wp-hauptseite 1.62 (0.68-2.28), wp-plan9 1.73 (0.89-2.24), tagesschau 2.24
  (1.38-3.90), heise 2.81 (1.53-4.27), github 2.81 (1.31-4.23), mdn 1.61 (0.55-2.63): in
  the spread of the first runs.

### The hang after Complete: Mesa threads on futexes, the queues idle

mdn-2 reached Complete at 2.11 s, then nothing; the watchdog dumped servoshot (46 procs,
all Semacquire) and killed it after 150 s. symbolize.py on the build's unstripped
servoshot (a stack scan without line tables, so some frames are stale):
- the main thread: WebRender's `Device::link_program` -> `_mesa_marshal_GetProgramiv` ->
  `_mesa_glthread_finish` -> a fence's `futex_wait`: waiting for glthread;
- glthread's worker: `zink_draw` -> `update_gfx_pipeline` ->
  `zink_gfx_program_update_optimal` -> `futex_wait`;
- one more: `st_link_shader` -> `zink_link_gfx_shader` -> `futex_wait`;
- Mesa's util_queue threads (zink's submit_queue, gfx_program_precompile_job) idle in
  `cnd_wait`: no job pending, yet three threads wait on futexes. Rust's and
  SpiderMonkey's threads all parked or idle.
A lost futex wakeup, and the tree's Mesa has one: `src/util/futex.c` for `__plan9__`
keeps one semaphore per hash bucket (256), and `futex_wake` releases min(waiters, count)
on the bucket, not to a waiter of the address. A wake of A can go to a waiter of B in the
same bucket (it finds its value unchanged and waits again, the permit used up) or to a
newcomer on B (9front's semacquire takes an available count without queueing): A's
waiter sleeps on. simple_mtx (`futex_wake(.., 1)`) and util_queue_fence both go through
it; rare, as the hang (2 in 90 runs). Rust's std for plan9 has the right shape already
(toolchain/rust, std's `sys/pal/plan9/proc.rs`): a queue of waiters per bucket, each
with its own semaphore, woken by address. The fix belongs in the tree's Mesa (the GPU
stack's owner); a stress test (two addresses of one bucket, wake 1) shows it first.
Strongest candidate, not yet proved: the hang stays open until the fix and runs
without it.

### The futex fix in the browser (tree 051282470, Mesa 0049), 2026-11-21

- build.sh relinks now: cargo has no fingerprint of the tree's static libraries
  (surfman's and wgpu-hal's `#[link(name = "vulkan")]`, APE's: found on the search
  path), so the first build after the new libvulkan.a gave byte-identical programs.
  A program older than one of `$TREE/amd64/lib.gcc/**/*.a` loses its `release/` copy
  and its `release/deps/NAME-HASH` (cargo copies that one back), as the tree's
  scripts/build/cargo.sh does. To go into one function both source
  (scripts/build/cargorelink.sh), with std's cargostd, in a later slot.
- servoshot f4e7d53d252caa3f1c6ddfc04a0f9dd9, servoshell 7a371540a9d004e6b5d5c8bdc1dbda0a
  (md5sum); the new futex is in: `futex_buckets` 0x800 -> 0x1000 bytes (nm -S of the
  unstripped servoshot, a lock and a head per bucket).
- realweb 3 x rep5 in one guest: 90/90 reached Complete. Mean first Complete, s
  (min-max): wp-hauptseite 2.17 (0.69-3.68), wp-plan9 2.06 (0.68-3.85), tagesschau 2.54
  (1.29-4.15), heise 3.20 (1.52-5.05), github 2.32 (1.09-4.41), mdn 1.78 (0.52-4.43).
- The hang after Complete with Mesa's threads in futex_wait (servoshot never wrote its
  picture): 0 in 90 (before: 2 in 90, wp-plan9-5 and mdn-2).
- Another hang, 2 in 90 (github-2, heise-3): after "OUT written", at the exit. The dump:
  the procs left are threads finishing (`__rust_plan9_threadstart` ->
  `free_thread_data` / `free`), all asleep in `plock` (malloc's pool lock); main is gone.
  std's `end_program` (toolchain/rust, sys/pal/plan9/proc.rs) kills the other threads
  one by one (proc(3) ctl kill): one killed inside malloc dies with the lock held; a
  thread that is finishing has taken itself off the list (`free_thread_data` unlinks
  before its `free`s), is not killed, and waits for that lock for ever; its procs hold
  servoshot's output pipe, realweb's watchdog fires. Not the futex; std's, to its owner
  (fix: unlink after the frees, under the list's lock, so end_program either kills the
  thread or finds it gone).

### std's exit fix in the browser, a whole-guest freeze once (2026-11-21)

- toolchain/rust b92d626 (rust.git cdb25d905e, patches/rust 0028): a program's end kills
  every proc that can hold malloc's lock (`EXITING`; a proc's start and end under
  `ALL_LOCK`); tests/exitrace there: 101 procs left of 500 runs before, none after.
- build.sh sources the tree's scripts/build/cargostd.sh and cargorelink.sh (tree
  be821f7e1, the one function of cargo.sh and this): a std of RUST_DIR built again empties
  the plan9 target (stamps `target/*.std`), a program older than the tree's archives is
  linked again. The first build after it: all of it again, ~50 min.
- servoshot 9060176c84f027b71ed4886c48799a90, servoshell e967f5f2d7eacc85877df4c0f76591e4,
  webfs-rs 9c838772a1fc7c9f5fe6da87616bbf75, procdump ef6e6c2a656d581d584496acb4002928
  (md5sum); in servoshot std's `end_thread`/`EXITING` and Mesa 0049's 0x1000-byte
  `futex_buckets` (nm).
- realweb 3 x rep5, first run: the whole guest silent at run 73 (tagesschau-3, after
  "rendering context"): no line for 79 min, not even realweb's watchdog (rc, 150 s);
  GUEST_TIMEOUT ended it, and toolchain/rust's tests/guest.sh said nothing and exited 0
  (fixed there, faee713: 124 and the console up to then). Host journal: nothing.
- The rerun with a QMP socket and a second rc on the guest's eia1 (tests/guest.sh
  `QEMU_DEBUG`; scripts/debug/qemu-ctl.py DIR ser/hmp; the kernel kept for gdb): 90/90
  Complete, 90 pictures written, no watchdog. Mean first Complete, s (min-max):
  wp-hauptseite 2.09 (0.63-2.88), wp-plan9 1.59 (0.51-2.28), tagesschau 2.81 (1.39-4.87),
  heise 3.49 (1.41-5.41), github 2.65 (1.16-5.44), mdn 1.73 (0.52-3.31).
- So with both fixes: the futex hang 0 in 180, the exit hang 0 in 162 (the first run
  ended at 73); the freeze 1 in 163 and not caught: open. The next realweb runs keep
  QEMU_DEBUG; on a freeze: ps -a and kstacks over the serial rc, then `info registers -a`
  two or three times, `info cpus`, gdbserver and `bt` per thread (9space-d1's list).
- How strong that is (2026-11-21): with Mesa 0049 in, 252 page loads without the futex hang
  (90, then 72 before the freeze, then 90; "180" above undercounts). At the rate before
  (2 in 90) that many clean loads would come by chance about 0.4 % of the time; one batch of
  90 alone about 1 in 7. The rate rests on two events, and that the hangs were this lost
  wakeup is an inference from one dump: proved is the futex.c defect (tests/gpu
  futexstress, 3/3 FAIL before, 3/3 ok after), likely its link to the browser hang. Keep
  counting futex-type hangs (Mesa threads in futex_wait, the picture not written) in
  every realweb run.

### input and servoshell on 6a's blob segments (tree 9883f4414), 2026-11-21

- tree 9883f4414 changed Mesa's venus renderer for plan9 (`vn_renderer_plan9.c`: a blob
  per #g segment, "map r seg va size info"), so libvulkan.a was newer than the programs:
  build.sh's cargorelink linked servoshot and servoshell again by itself (no hand
  removal): servoshot 9a0be31014a855e7023724261bba8916, servoshell
  e007f9858d33cc0539c589b90dfaaa0d (md5sum).
- One guest (QEMU_DEBUG): input 6/6 (loaded, focus, typed "plan9 servo", wheel down and
  back, the link followed: the input test's first full run, keys by aux/kbdtype);
  shell.rc: "wsi plan9: wsys has the buffers", the screen saved.
- servo 0d93a018bf (patches/servo 0021): the refusal's eprintln went (the change noted in
  "The hang after Complete", built since 2026-11-21's first build; webfskind counts the one
  log line, 4/4).

### memsoak: servoshell's memory grows with each page (2026-11-21)

servoshell 1bb52cf0edcd3bec44bc272f1411e72d (std with eprintln's one write), tree 0e50f1ba7,
QEMU 4 GB, venus; tests/soak.sh with QEMU_DEBUG (a second rc on eia1), the six sites of
realweb-rep5.list in turn every 90 s through the address bar (aux/kbdtype), a sample a
minute. Results in CACHE/browser/memsoak-20261121-1038/.
- servoshell 166 MB at the start, then ~57 MB more for every page visited, never
  levelling off: 864 MB at 9 min, 1.81 GB at 29, 2.57 GB at 44 (user pages 56365 ->
  665659 of 707571).
- Where: its malloc heap. /proc/328/segment at 1.8 GB: the brk Bss 0x98bd000-0x76a7c000
  (1.83 GB); its Phys (#g blob) segments a few MB, Shared ~37 MB (venus' window): not GPU
  memory. APE's pool malloc gives no brk memory back: this is what was live at the peak.
- At ~45 min the pager killed servoshell (all 33 of its procs, "Killed: Insufficient
  physical memory") and nothing else: wsys (nokill since tree 518c3fa67) stayed, memsoak's
  rc ended normally, the system came back. memsoak: FAIL servoshell ended.
- Open: per-visit retention or a steady leak, ours or upstream's: the probe in
  CACHE/browser/memprobe-plan.txt (memsoak.rc MODE idle | same | rotate, the heap and gpu
  KB in each sample; then the same sequence on the Linux host). browser(1)'s BUGS: memory
  grows with each page visited, restart after long sessions.
- On the way, memsoak's first real run: the script for wsys -i had no #!/bin/rc (wsys
  returned at once), Plan 9's grep has no -a, the end said "ok" without a single sample,
  its peak compared "user" as strings (56365/707571): all fixed. soak.sh broke after this
  run (I edited it while it ran): console.log and summary.txt copied by hand.

### The browser on the CD (dist/bin/mkcd -browser), 2026-11-21

- scripts/cd-files.sh DEST [OBJTYPE] puts the CD's browser files into a staged root and
  names them (tree scripts/guest/stage-dist.sh BROWSER=1 calls it): /$objtype/bin/servoshell
  and webfs-rs, /rc/bin/browser (plan9/browser.rc, browser(1)), /sys/lib/browser
  (LICENSES.md, the MPL's text, SOURCES: the MPL's source offer, generated from sources.txt
  and the distribution's distfiles.list with the commits of this part and the Rust
  toolchain; md5sum.txt). servoshot stays off (a test tool). It unsets DIST: stage-dist's
  own DIST (its sys/lib/dist, exported) left SOURCES without archives once; it now stops
  when an archive is missing.
- browser [url]: webfs-rs on /mnt/web in a private name space, then servoshell; its settings
  in $home/lib/servo, or /tmp/servo where the home cannot be written (the live CD:
  servoshell stops when it cannot make its directory, "Could not create config_dir").
- Needs the profile full: wsys and the fonts (ui) and a GPU driver (gpu: gpustart,
  aux/i915, amdgpu, virtiogpu); servoshell has Mesa linked in but no driver.
- Tested: tests/iso BROWSER=1 PROFILE=full 11/0 (the files on the CD, every boot to wsys);
  mkcd -mcp -browser full 3153924096 bytes, mkiso's 6 GB guest enough; installed onto a
  disk image (mkdisk.sh, the installer's steps): browser in wsys on venus loaded
  de.wikipedia over https, drawn (cache/browser/runs/inst-browser.png); the live CD
  (-ini monitor=virtiogpu): with d1's gpustart fix (tree c2c715655) the GPU desktop, and
  with the network configured (a live CD does not: ip/ipconfig, ndb/dns -r) the main page
  drawn (cache/browser/runs/cdboot/livecd-browser.png). Without a network Servo says "bad
  status """: browser(1) says so.
- Found on the way: gpustart's /sys/log probe ended the script on a read-only /sys/log (the
  live CD: no GPU driver at all with monitor=i915/amdgpu/virtiogpu); d1 fixed it.

### The memory probe: every page load keeps its memory (2026-11-21)

memsoak.rc MODE, 30 min each, servoshell 1bb52cf0 (as the 2 h soak), QEMU 4 GB, venus; a
sample a minute with servoshell's heap (brk segment) and gpu (Phys and Shared) in KB;
CACHE/browser/runs/memprobe/.
| mode | what | heap start -> 29 min | per load |
|---|---|---|---|
| idle | one page, no navigation | 115 -> 128 MB | (0.4 MB a minute) |
| same | Wikipedia's main page loaded again every 90 s | 114 -> 653 MB | ~28 MB |
| rotate | the six sites in turn | 115 -> 1723 MB | ~85 MB |
gpu flat in all three (355-378 MB: venus' window and blobs). So: not a leak while idle and
not a cache by URL: every load keeps memory sized by its page, the same URL too.
Candidates: servoshell's session history (each address-bar load is a new entry, its
document kept: bfcache) or a per-load leak (ours: mozjs' GC without mmap, ipc-channel
in-process, webfs net; or Servo's). Next: the same sequence on the Linux host with the same
nightly; then history's length (a pref, or back/forward cache off) on plan9.

### HiDPI, tabs and webfs-rs' processes (2026-11-26)

The user's report: at a scale above 1 servoshell's window is bigger than the desktop and
cannot be moved (it crashed on the X1), several tabs do not work, webfs-rs makes many
processes. tests/hidpi.rc (wsys -S 2, -g or -p, the 9space theme: classic has no title
bar), on the instance ~/9space-2 with venus; tests/webfsstart.rc.
- The size: servoshell asks for 1024x740 logical, at 2 `resize -dx 2064 -dy 1535`; wsys
  only moved a window too big onto its monitor's work area. Now it fits it in (the
  tree's wsys, wctl resize -dx/-dy: fitin), as a window manager on X11/Wayland does:
  1280x800 on a 1280x800 screen. The old wsys gave 2064x1535.
- Moving: by its title bar the window moves with the old and the new wsys, servoshell
  lives on (QEMU, venus, -g and -p); the crash on the X1 not reproduced in QEMU: open.
- Tabs: a new tab loads servo:newtab from servoshell's resources (resource_protocol),
  looked for beside the executable: none, so it panicked ("Can't find resources
  directory"). servo 0022: on plan9 /sys/lib/browser/resources ($servoresources:
  another); scripts/cd-files.sh installs them there. Ctrl-T then loads a page (tabs 2).
- webfs-rs' processes: tokio's defaults (a worker a CPU, up to 512 blocking threads:
  reqwest's getaddrinfo) and no end: it mounted itself in its caller's name space, which
  its own procs share, so the mount never went, and /rc/bin/browser's kill note reached
  only the main proc. Now 2 workers and 8 blocking threads (10 s keep-alive); `-s`
  alone only posts; browser.rc starts it in a name space of its own (`{rfork n; exec
  webfs-rs -s ...} &`: an @{} under the & left an rc waiting in browser.rc's name space,
  with the mount: webfs-rs never saw its end), mounts the post and removes it; at the 9P
  line's end webfs-rs exits (std's exit kills the other threads' procs). Measured: 4
  procs while loading, 0 once servoshell's window is deleted.
- Test traps found: one open of /dev/mousein for a whole drag (the kernel keeps the
  buttons per open); a window's wctl read once (dd -count 1: a second read waits for a
  change); `ls -p /proc`; an instance update without -dev lacks /sys/lib/tls/ca.pem
  (servoshell's ResourceManager panics without CA roots).

## 2026-12-01: the nightly of 2026-11-29 (SpiderMonkey 153.8.0)

### The pin

- Nightly 2026-11-29 (servo/servo-nightly-builds: "Nightly build based on
  servo/servo@cd363d44e7071b64e666e1fedecb4fc9336dadcf"), committed 2026-11-29T19:17:26Z,
  178 commits past 9f8bb566. Why now: "cargo: Update mozjs to include SpiderMonkey 153.8"
  (#50213, upstream's security bump), url 2.5.9 ("to fix vulnerability", #50138), cookie
  0.18.3, rustls-webpki 0.103.17.
- `rust-toolchain.toml` still 1.99.1.
- mozjs 0.28.0 / mozjs_sys 153.8.0-0 = servo/mozjs tag mozjs-sys-v153.8.0-0,
  a60148537b7e5726722918e1a2769578dd0e84b4 (2026-11-25, "Security bump SpiderMonkey to
  153.8.0 (#857)"); both crates published from that commit.
- stylo f1e7c6bb3cf4c4e68ce7f374a894057bb8f2f95a (2026-11-27); was 53f67a4d.
- Archives in distfiles.list, sha256 from sha256sum: servo
  d5503d4cda42ed2b5fa003e819f64d573e2537bebb716fa154a1ffad02bb6e24, mozjs
  2f025753cf0d3869de2b3ba48b2e0162121cfbeea022406b365cca7b61586650, stylo
  1cbdcde08248c5ed8a6944bab2dd064ce8804cd4f7c97f6715d898b5a2dc5513.
- The repositories made anew by fetch.sh from the archives; the old ones (with an
  uncommitted Cargo.lock of a cargo run without the plan9 [patch] set: cc 1.12.0 from
  crates.io; saved as a diff) in CACHE/browser/up/old until this nightly runs.

### Rebase decisions

- mozjs: the 5 patches apply unchanged.
- stylo: the patch (global_style_data.rs) applies unchanged; renamed to the new commit.
- Servo, 22 patches; four needed hands:
  - 0001 (ring instead of aws-lc): upstream made aws-lc-rs optional (#49693: servo's
    feature `aws-lc-rs`, default; net's `aws-lc-rs`) and SRI hashes with sha2. servoshell
    takes servo without default features, so net has no aws-lc: net's hunks
    (Cargo.toml, connector.rs, subresource_integrity.rs) are gone. Left: servoshell's own
    rustls by target (aws-lc-rs elsewhere, ring on plan9; before, net's plan9 section
    gave servoshell ring by feature unification), init_crypto, the allocator, servoshot.
  - 0009 (local fonts read, not mapped): upstream's FontData has a `MemoryMapped(Arc<Mmap>)`
    variant now, built from the mapping in new_from_local_font_identifier. On plan9 the
    file is read into a FontData (from_vec) and given to FreeType as
    FontBackingStore::Web (font data in memory); the LocalFontBytes alias is gone,
    FontBackingStore::Local is unused there (expect(dead_code)). font_identifier.rs
    reads with from_vec (no copy).
  - 0010: SERVO_FONT_TRACE's timing around that read.
  - 0015: egui-winit's plan9 line into 0001's plan9 section of servoshell's Cargo.toml
    (two `[target.'cfg(target_os = "plan9")'.dependencies]` tables: cargo's "duplicate key").
- The lock is now the series' last patch (0022), so that a rebase never meets it in the
  middle: upstream's lock, then `cargo update -p NAME --precise VERSION` with the plan9
  [patch] set for the crates the toolchain patches at another version than upstream now
  locks: getrandom 0.4.1 -> 0.4.3, mio 1.2.5 -> 1.2.1, cc 1.11.3 -> 1.11.1, filetime 0.2.30 ->
  0.2.29, libloading 0.9.1 -> 0.9.0, wgpu, wgpu-core, wgpu-hal 30.0.2 -> 30.0.1.
- url 2.5.9 is the security fix: not pinned back; toolchain/rust got
  patches/crates/url-2.5.9.patch (2.5.8's, applied with offsets only). webfs-rs' lock
  moved to url 2.5.9 too (with form_urlencoded 1.2.3, which 2.5.9 needs: cargo stayed on
  2.5.8 without it, "available: v2.5.9").
- The trap: the first build failed in servo-url (`Url::from_file_path` missing): url
  2.5.9 came from the registry unpatched, the toolchain's 2.5.8 patch sat in
  `[[patch.unused]]`. Comparing name/version pairs that only one lock has did not show it
  (url was in both, at other versions). The check now: every `[[patch.unused]]` entry
  whose crate the lock takes from the registry at another version. Left after the pins:
  jobserver 0.1.34 (registry 0.1.35, as in the old lock: a build dependency of cc, host only).
- The second build failure: upstream's fonts need a shaper feature now (`harfrust`, its
  default, or `harfbuzz`; "fonts: Add harfrust shaping backend" #38707, the "fast" shaper
  removed #50236); servoshot and servoshell build without servo's default features, so
  neither was on (`Shaper` unresolved). Both take harfrust (Rust, no HarfBuzz to build):
  servoshot's servo features in 0001/0008/0012, servoshell's in build.sh.
- scripts/lockcheck.py (build.sh runs it first): the check above, for servo's and
  webfs-rs' locks; a found crate stops the build.

### Built and tested (2026-12-01)

- servoshot eaf2ccdc212717c30a1db901088fa9e9, servoshell b0f4587a797a322c63dee011c1370bb0,
  webfs-rs cf5d5b2723e0a5dc0394d4e6b3ae6f21 (md5sum).
- One guest (tests/guest.sh, venus, 4 vCPUs, 4 GB; CACHE/browser/runs/up-20261201):
  webfskind 4/4, clipfallback 3/3, input 6/6, shell.rc "wsys has the buffers"; realweb
  3 x rep5: 90/90 reached Complete, 90 pictures, no panic, no watchdog.

### Open: the new nightly loads slower (2026-12-01)

realweb's times to the first Complete were higher than 2026-11-21's, so an A/B in one
guest (CACHE/browser/runs/ab-20261201): the old servoshot 9a0be31014a855e7023724261bba8916
(nightly 2026-11-19, built 2026-11-21) against the new eaf2ccdc, interleaved old/new three
times, each a rep5 (n=15 per site and arm). 180/180 Complete, no panic, no dump. Mean
(sd, min-max) in s:
| site | old 9a0be310 | new eaf2ccdc |
|---|---|---|
| wp-hauptseite | 1.58 (0.96, 0.49-4.05) | 3.47 (2.46, 0.97-10.81) |
| wp-plan9 | 1.38 (0.60, 0.56-1.98) | 3.04 (0.84, 2.10-5.08) |
| tagesschau | 2.45 (0.69, 1.25-3.45) | 4.64 (1.48, 3.09-8.79) |
| heise | 2.16 (1.52, 0.94-6.95) | 3.25 (0.87, 1.51-4.97) |
| github | 1.79 (0.91, 0.84-3.13) | 2.90 (1.27, 1.14-5.16) |
| mdn | 1.10 (0.88, 0.39-3.60) | 1.90 (0.90, 0.77-3.70) |
| all | 1.74 (median 1.74) | 3.20 (median 3.00) |
Not noise (wp-plan9's ranges do not overlap). The user keeps the new nightly (its security
fixes); the cause is open. Ruled out: the JIT (mozjs_sys "jit", servo "js_jit" on in the
new build) and the release profile (unchanged). Not yet separated: the toolchain (9a0be310
was built before rustc/LLVM's rebuild of 2026-11-27): the old nightly rebuilt with today's
toolchain (cache/browser-old: its own target, vendor and a cargo-plan9.toml
without url 2.5.9's line) for a three-arm A/B (as built / rebuilt / new). Then, if Servo:
upstream's new font path (a skrifa::Font per font, the system font LRU cache) against our
read-instead-of-mmap, and harfrust against HarfBuzz; upstream's own Linux nightlies of
both dates on the host would tell whether upstream is slower too (not run: running a
downloaded program on the host waits for the user).

### Font files read once (2026-12-01)

SERVO_FONT_TRACE over two pages: 38 font file reads, 0.59 s; FiraSans-Regular alone 32
times (every PlatformFont, one per font and size, read its whole file: no mmap on Plan 9).
patches/servo/0023 (read_font_file in servo-fonts-traits) keeps one copy per path while
any font holds it. A/B in one guest (CACHE/browser/runs/fontcache-20261201b), the new
b84693b43e940d6e86fd9fb53259df21 against eaf2ccdc, interleaved new/old three times, rep5
each: 240/240 Complete, no watchdog. Mean of runs 2-3 (run 1 is cold in both arms):
3.10 s (sd 1.54, n=80) against 3.35 s (sd 1.34, n=80); about the 0.3 s a page the trace
gave, within the spread. Kept for the memory as well. The gap to 2026-11-21's 1.74 s
stays: the toolchain and harfrust are next.

A first run of this A/B (CACHE/browser/runs/fontcache-20261201, serial-hang.log) stopped
in old run 1 at heise-5 (eaf2ccdc, after "process exceeds 700 file descriptors"): no
console output for an hour, QEMU idle, and realweb.rc's 150 s watchdog never fired, so
the guest's rc loop itself stood still (its `test -e /proc/$job/status` or sleep); ^T^Tp
on the serial line was echoed only. Not seen again in 240 loads; open.

### HarfBuzz against harfrust (2026-12-01)

9a0be310 shaped with HarfBuzz (shapers/harfbuzz.rs, hb_* in the binary), the new build
with harfrust. servoshot built once with servo's "harfbuzz" feature instead
(5a4b704d3e6d215f7de309a2b0d61f9d; harfbuzz-sys 0.8.0 bundled builds for plan9 as it
is), A/B against b84693b4 (CACHE/browser/runs/harfbuzz-20261201): 240/240 Complete, no
watchdog. Runs 2-3: HarfBuzz 2.96 s (sd 1.04, n=80), harfrust 3.03 s (sd 1.05, n=80).
The shaper is not the gap; harfrust stays. Next: the toolchain (the old nightly rebuilt
with today's, CACHE/bold).

### The cause: Mesa's shader cache, not the toolchain or Servo (2026-12-01/02)

Three arms in one guest (CACHE/browser/runs/toolchain-20261201e, 6 GB, the order rotated
per run, 360/360 Complete, no watchdog): 9a0be310 (nightly 2026-11-19 as built on
2026-11-21) 1.76 s (sd 0.93, n=120); the same sources rebuilt today (7a9e289f, CACHE/bold:
a worktree of 0ca9b08, the old archives and distfiles.list, the toolchain's cargo-plan9.toml
without url 2.5.9's line) 3.57 s (sd 1.49); the new b84693b4 3.00 s (sd 1.17). So not
the nightly (the new one is faster than the old on the same base). The binaries' Rust
code is nearly the same (20.36 M instructions each, the same calls to memcpy and
__emutls_get_address; memcpy, memmove, malloc, free identical): the difference is in what
the build links from the tree, changed since 2026-11-21. The phases: "rendering context"
0.04 s -> 0.38 s, HeadParsed 0.71 -> 1.33-1.59 s.

The tree's Mesa has its shader cache on since 2026-11-27 (785c8a0a1, patches 0048/0049:
$home/lib/mesa, the database kind). The new build with and without it
(MESA_SHADER_CACHE_DISABLE=true), interleaved (CACHE/browser/runs/shadercache-20261201,
240/240): without 1.77 s (sd 0.83, n=80, runs 2-3), with 3.23 s (sd 1.62): the whole gap.
The cache stored nothing: its 50 parts' mesa_cache.db and .idx stayed 20 bytes (headers
only) in the guest's $home (/usr/glenda/lib/mesa on the host's ufs over 9P), beside a
2 MB "index" and "marker". So every process pays for a cache that never hits. The
"rendering context" step stays 0.34 s either way (another, smaller cost; open).

Fixed in the tree (39b7d2889, Mesa patch 0050): the index wants a shared mapping of a file,
and Mesa's mmap on Plan 9 is a stub that fails, so every disk_cache_create disabled the cache,
after the database kind had checked its 50 parts (the 1.2 s). The index is now an APE shared
memory object (shm_open, a segment(3) segment) and the multi-file cache is the default again.
In the guest (CACHE/browser/runs/dctime-20261202, dctime2-20261202): an entry put by one
process is found by the next; create and destroy take about 3 ms, the first per boot
50-80 ms. servoshot 86a1923c with it (shadercache5-20261202, realweb, noisy): off 2.17 /
1.39 s, on 1.99 / 2.63 s; the spread is the network's (the creates are 3 ms). zink and
venus do not use the cache in the guest (hits = 0, misses = 0: venus compiles on the host);
its benefit is to be measured on real hardware (the X1). The "rendering context" step's
0.34 s stays open.

### Animated images decoded within a budget (2026-12-03)
github.com/mochow13/keen-code froze the browser on the X1: the kernel killed servoshell's
procs, "Insufficient physical memory". In the guest with the X1's 8 GB
(CACHE/browser/runs/keen-20261203) servoshot's heap grew by about 420 MB/s from 10 s on
until the same kill; the growing proc was in the image cache's GIF decoding. The README's
assets/demo.gif is 4.7 MB with 728 frames of 1856x1058: Servo's pixels crate decodes all
frames of an animated image at once (5.7 GB RGBA) and then copies them into one shared
region. Upstream Servo does the same; it only takes a machine with more memory.

Fixed in patch 0024 (servo aab8b43a4): frames past 256 MB (MAX_ANIMATED_IMAGE_BYTES) are
not decoded, so the animation runs over the first ones (32 here), and each frame goes
straight into the shared region. The page now completes at 7.4 s with servoshot at 484 MB.
A decoder that decodes frames on demand, as Firefox and Chromium do, would show the whole
animation; that is a larger change to the image cache.

### IntersectionObserver on by default (2026-12-03)
The realweb console errors (CACHE/browser/runs/keen-20261203): 45 of 70 were "IntersectionObserver
is not defined" (github.com, tagesschau.de), a script stopping half way. Upstream has it behind
its experimental switch (servoshell --enable-experimental-web-platform-features), which also
turns on WebGPU, IndexedDB and others; patch 0025 (servo 4a8c7f305) turns on this one alone, so
servoshell and servoshot both have it. realweb rep5 plus github keen-code: 31/31 complete, no
watchdog, and none of those errors left. Left in the console: `:has()` selectors refused as
invalid (tagesschau.de, heise.de) and one "ls is null" (a site's localStorage wrapper).

### Memory per page: the session history kept 20 whole pages (2026-12-03)
browser(1)'s "about 57 MB a page" (memsoak, 2026-11-21) measured again with the current
build (CACHE/browser/runs/memsoak-20261203, guest with 8 GB). The brk heap only grows
(Plan 9's pool does not give memory back), so the live bytes come from the pool itself:
libp9's sbrkmem (cursize, curfree) read from /proc/N/mem each minute.
- The same page every minute (Wikipedia's main page): live 90 → 457 MB in 19 visits, the
  pool nearly without free space: not fragmentation, the pages stay alive.
- Servo's session_history_max_length (20) keeps that many past pages alive per tab
  (document, script heap, layout), for back and forward without a reload. With 2 the live
  bytes went up and fell back with the script collector (245 → 171, 322 → 169 MB).
- The realweb sites in turn, 20 minutes: with 20, 1633 MB live and rising by every visit;
  with 3, between 320 and 720 MB.
Patch 0026 (servo f36f17969): 3. Older entries stay in the history and are loaded again
when reached. The pool's size still creeps (930 MB → 1 GB, its arenas fragmented); the
peaks come from single heavy pages (+255 MB at the first github visit).

### SubtleCrypto on; what app.element.io lacks (2026-12-03)
app.element.io's Modernizr check (CACHE/browser/runs/keen-20261203/element.log) names svg
(SVGSVGElement.createSVGRect), svgfilters (SVGFEColorMatrixElement), crypto (crypto.subtle) and
wasm (WebAssembly), and logs that navigator.serviceWorker is missing; then "Browser is missing
required features". A probe page (features.html in the guest): crypto.subtle was undefined
although dom_crypto_subtle_enabled is on: the cargo feature subtlecrypto was not built. It is
now (build.sh for servoshell, servoshot's Cargo.toml; RustCrypto, pure Rust); crypto.subtle is
an object. IndexedDB works with dom_indexeddb_enabled (upstream experimental; servoshot's new
SERVOSHOT_PREFS sets it). Missing still: WebAssembly (patch 0004 of mozjs turned it off: no
signal handlers on plan9, and APE's mmap has no protection for wasm's guard pages), the SVG DOM
(upstream has none), service workers (off upstream; Element runs without).

### WebAssembly (2026-12-03)
mozjs 6d7c671 (patch 0006): wasm on for plan9/amd64 (patch 0004 had turned it off). The trap
handler goes through APE's sigaction (SA_SIGINFO: the note's Ureg as the context); in
servoshot/servoshell, where Rust's std holds the notes, APE gets the trap notes through the
native atnotify (tree e0e618de9, _apetrapnote), and its trap note names for amd64 (tree
a7dcc79bb). No huge memory and no guard region (Plan 9 has no PROT_NONE): offsets are added and
checked in code; a memory is a segment (segattach "memory"); bounds checks against the length,
and every unshared memory moves when it grows. tests/wasm.rc (pages/wasm.html): 17 checks, all
ok in the guest (arithmetic, unreachable, out of bounds before and after a grow, a division by
zero, grow past the maximum, deep recursion, the module after the traps). Known deviation: an
access whose start is in bounds but whose end is past the length reads zeros instead of
trapping (the index alone is checked without custom page sizes; the bytes are the memory's own).
tests/features.rc (pages/features.html) lists what the web platform has (crypto, WebAssembly,
SVG DOM, service workers, IndexedDB, ...); SERVOSHOT_PREFS tries preferences.

### IndexedDB: compound key paths; what Element still lacks (2026-12-03)
With WebAssembly and SubtleCrypto, app.element.io (guest, dom_indexeddb_enabled) names only svg
and svgfilters as missing (the SVG DOM: createSVGRect, SVGFEColorMatrixElement; upstream has
none) and then failed to open its log database: DataError on add() to a store with keyPath
["id", "index"]. Servo built the compound key as a plain object, not an Array (patch 0028,
servo key.rs). tests/idb.rc (pages/idb.html, served over HTTP by tests/pageserve.rc: file: is
an opaque origin, IndexedDB refuses it): the compound add and get, a simple get, ok.
Upstream's IDBIndex has only openCursor/openKeyCursor: get, getKey, getAll, getAllKeys and
count are commented out of its IDL (the test's index get is a TypeError); Element's stores and
the Matrix SDK's crypto store use them.
IndexedDB indexes: patch 0029 (servo commit below) is upstream PR #50391 (not merged on
2026-12-03): index data in the sqlite backend and IDBIndex get/getKey/getAll/getAllKeys/count;
it applied to the 2026-11-29 nightly with three use lists merged by hand. tests/idb.rc 10/10.
Drop the patch when a nightly brings the PR (moving to a newer nightly alone would not: the PR
is open).
IndexedDB on by default (patch 0031); with it, realweb rep5 plus github keen-code 31/31, but
the IndexedDB manager panicked at the end of tagesschau.de's runs (Disconnected: a database
deleted after the client storage thread had gone); patch 0030 answers an error instead (5/5
tagesschau, no panic).

### app.element.io runs; overlay scrollbars (2026-12-04)
In ~/9space (venus) Element logs in, its Matrix crypto runs as wasm with its IndexedDB store,
and the device was verified (with the older Element app on the other device). Fixed on the way:
APE's mkdir (tree 1b45ae6c4: SQLITE_PERM under concurrent IndexedDB connections), webfs-rs's
timeout (8a6884c: /sync, a 30 s long poll, was cut at 10 s, "CORS check failed"), the instance's
clock (dist 0e2cc68: an hour slow, verification requests dropped).
Servo draws no scrollbars (servo#42252): patch 0032 (servo commit "paint: overlay scrollbars")
draws them in the painter's root display list above the page, positioned by property bindings
that the dynamic properties move at every scroll; a thumb drags, the track pages. Seen in a
guest picture (servoshot); dragging to be tried by hand.
Open with Element: no service workers (its authenticated media), the newest messages not at
the bottom on opening (the read marker; left as it is for now).

### Time zone and language (2026-12-04)
JavaScript's dates were UTC and navigator.language en-US whatever the system had.
- Time zone: SpiderMonkey's ICU has its own tz database and takes the zone from `$TZ`
  (an IANA name). Plan 9 has no name, only the table in `$timezone`: browser.rc finds the
  table of /adm/timezone that is the same (compared in rc with `$ifs` empty, not with cmp:
  an /env/timezone that an rc wrote back ends in a NUL) and maps its 9front name to an
  IANA name. A `$TZ` set already is kept. Servo's own dates (jiff: document.lastModified,
  directory listings) stay UTC (no tz database for jiff on plan9).
- Language: sys-locale (navigator.language, Accept-Language) knew nothing on plan9 (not
  `unix` for rustc): toolchain/rust crate patch 8bd6ba3 reads LANGUAGE/LC_ALL/LC_MESSAGES/
  LANG as on UNIX; ICU (Intl's default locale) reads LANG by itself. servo 0033: the lock.
- tests/locale.rc ZONE [LANG] (guest.sh brings the tree's /adm/timezone as
  /tests/timezone): CET + de_DE.UTF-8 → 14:00 MESZ, "Mitteleuropäische Sommerzeit",
  de-DE, 1.234.567,891; US_Pacific → America/Los_Angeles, PDT; GMT → UTC.

## 2026-12-09: the nightly of 2026-12-08

### The pin

- Nightly 2026-12-08 (servo/servo-nightly-builds: "Nightly build based on
  servo/servo@98196ad7b5e9643be0f9f51ac2921b8e4170096c"), committed 2026-12-08T20:48:15Z;
  the user: today's nightly. `rust-toolchain.toml` still 1.99.1; mozjs unchanged.
- stylo d363b07804a7a35a3daa0674d24447cbc1cd8ed4 (2026-12-08, 0.25.0); was f1e7c6bb.
- sha256: servo dd1f02c1ab53df6eed3c737ea42f7754a67d06dad1f44afa972ba6d14e9cc533, stylo
  cdd4cffb5a0e112bd2bce58fc2c49ae1ee0d9c407f22e5070d948088b12b7618.
- On the way a move to the nightly of 2026-12-06 (c5aa89a4) was made, tested and not
  committed; this move started from its series. Done by REBASE.md (new: the procedure),
  which the move corrected in eight places (nightly list, .rej files hidden by Servo's
  .gitignore, localized git messages, prepare.sh diff and stale crates/, lockdiff.py).

### Rebase decisions

- Gone: 0028 of 2026-12-04 (a compound key path evaluates to an Array): upstream's
  evaluate_key_path_on_value makes the Array itself (NewArrayObject1).
- Kept: the IndexedDB index patch (0030), upstream PR #50391: upstream's IDBIndex.webidl
  still has get/getKey/getAll/getAllKeys/count commented out.
- By hand: 0002, 0007, 0009, 0011, 0015 (prefs.rs' default_config_directory per target)
  on 2026-12-06; on 2026-12-08 0015 (upstream dropped `headers` from servoshell's
  desktop dependencies) and 0021 (std::env written in full).
- New, 0031: the web storage thread saved its origins only after it had answered Exit
  (WebStorageEnvironment's Drop); Servo then removed the temporary storage directory
  under the save: "localstorage save error ... disk I/O error" at the end of each
  servoshot run, since upstream keeps storage on disk always (a temporary DataDirectory
  when none is given). Now the environments are dropped before the answer. Upstream's
  bug, older than these nightlies.
- The lock (0032, last): upstream's with filetime 0.2.30->0.2.29, getrandom
  0.4.1->0.4.3, libloading 0.9.1->0.9.0, mio 1.2.5->1.2.1 (mio's advisories are fixed
  >= 0.8.11); upstream moved to wgpu-core/-hal 31.0.1, which the toolchain patches. The
  first 2026-12-06 attempt's lock also had accesskit and ahash moved without need: made
  anew by REBASE.md step 6; lockcheck.py now names only semver-compatible pairs and the
  pin command, lockdiff.py shows the lock against upstream's.
- tests/idb.rc waits for the page's last line (SERVOSHOT_DONE), not Complete + 2 s (a
  cold first servoshot gave 1/10); pages/idb.html deletes databases too (11 checks).

### Built and tested (2026-12-09)

- servoshot 89d609bcdf25d41b0632a6cf9ef81f1a, servoshell 26bc988f17aa788edf9d86e82eb2bac0,
  webfs-rs df6e9b3d23f626556009f0ba38e5e41f.
- Guest (CACHE/browser/runs/up-20261208): idb 11 ok, wasm 0 failed, locale 14:00 MESZ
  de-DE, features as before, webfskind 4/4, clipfallback 3/3, input 6/6, realweb 30/30
  Complete, no panic/watchdog/dump. "Failed to delete database" on Firebase sites (in the
  old nightly's build too; plain deletes pass): open.
- **Open: the nightly loads about 4x slower.** tests/ab.sh against 8021b7f5 (nightly
  2026-11-29), CACHE/browser/runs/ab-20261209-1129, rounds 2-3, mean s, new / old:
  wp-hauptseite 3.73 / 1.18, wp-plan9 3.95 / 1.15, tagesschau 7.02 / 2.77, heise 5.03 /
  1.85, github 6.68 / 2.58, mdn 14.83 / 1.05; all 6.87 / 1.76 (180/180 Complete). The
  2026-12-06 build: 6.54 / 2.05 (ab-20261209-0920). So it came between 2026-11-29 and
  2026-12-06. HeadParsed is 1-2 s later already (same webfs-rs, Servo's start no slower);
  mdn makes fewer requests (75 / 99). The user takes the nightly; a profile run is next.

### The slowdown: storage on disk (2026-12-09)

A profile run (tests/profile.rc: servoshot's new SERVOSHOT_PROFILE, servo 0032, Servo's
time profiler): on mdn (12.5 s to Complete, warm) layout, HTML parsing and painting take
under 0.5 s together; the time is waiting. tests/netlog.rc (webfs-rs -d's request times,
old 8021b7f5 against new): the answers come as fast in both; the new build is idle for
10 s after the first requests, then loads mdn's script chunks. SERVO_NET=direct (Servo's
own hyper) is as slow: not the webfs path. Backpressure, upstream's new fetch feature, is
off by default. tests/loadtime.rc (pages/lt-*.html: no iframe and each kind of iframe,
over HTTP): the new build pays about 1.2 s per document load, whatever the document
(about:blank iframe: 1.9 s against 0.17 s); with ramfs on /tmp both builds take
0.15-0.23 s (CACHE/browser/runs/profile-20261209/ramfs.log). The cause: since this
nightly Servo keeps its storage (web storage, client storage, cookies) on disk always, a
temporary directory when none is given (servoshot); before, servoshot had none and kept
it in memory. Each document load writes there (sqlite; WAL fails without shared memory
on Plan 9, so a journal per transaction), and that costs about a second on the guest's
disk. servoshell has kept a storage directory on disk all along ($home/.local/share).
What is written (tests/iotrace.rc: servoshot under iostats(4)): not per document but per
start and per web storage change. Each start makes two new registries (vedro, client
storage) in a new temporary directory: one transaction per schema statement, about 50
journal writes each (servo 0033 makes it one transaction: 2 journal writes; the rest of
the start cost is the registry's 17 page writes, at about 7 ms a write on the guest's
disk, and the dotfile locks). On mdn, the page's localStorage: 86 setItem, each one
transaction (webstorage.sqlite: journal made, 8 writes, removed; 870 writes, about 13 ms
each): the 10 s gap. Upstream asks for journal_mode=WAL (a commit is one append to the
WAL); our sqlite is built with SQLITE_OMIT_WAL (WAL's shared index is mmap, APE has
none), so on Plan 9 it falls back to a journal per transaction. Next: WAL without
shared memory, which sqlite allows with locking_mode=EXCLUSIVE (the index in the heap;
also no lock directory per transaction): libsqlite3-sys without SQLITE_OMIT_WAL, and
exclusive locking for Servo's storage databases (one connection each).

### WAL on Plan 9: libsqlite3-sys's own VFS (2026-12-09)

The localStorage cost above was sqlite's journal: Servo asks for `journal_mode = WAL`,
and our sqlite had none (SQLITE_OMIT_WAL; its shared index is mmap). toolchain/rust's
libsqlite3-sys now has a VFS of its own, "plan9" (sqlite3/plan9.c: the locks and the WAL
index in a segment of segment(3) per database; toolchain/rust NOTES.md 2026-12-09), and
WAL on; Servo needs no change. Its test found a kernel bug: with mount -C (the root, from
lib/namespace) a process read a stale copy of a file another process wrote (the tree's
port/cache.c, patch-upstream 0125; fixed in main eaa417589). servoshot 8339bdb8 on that
kernel (CACHE/browser/runs/wal-20261209): mdn's localStorage goes to webstorage.sqlite-wal
(211 writes, no journal made and removed per setItem; before 870 writes), Complete at
8.4 s (one run; 12-18 s before); idb 11/11. tests/loadtime.rc stays at about 1 s a start
against 0.17 s of 8021b7f5 (each start makes two new registries in a new temporary
directory: 17 page writes each). The guest's "disk" is the root's ufs over 9P through
QEMU's slirp, 7-13 ms a write: realweb's times there measure it, not a disk.

A/B (tests/ab.sh, realweb, 3 rounds, seconds per page, runs > 1; CACHE/browser/runs/
ab-20261209.txt before, ab-20261209-wal.txt after; old = 8021b7f5, the nightly of 11-29):

| page | 8021b7f5 | f7dc88e4 (nightly 12-08, journal) | 8339bdb8 (WAL, kernel eaa417589) |
|---|---|---|---|
| wp-hauptseite | 1.62 / 1.68 | 3.98 | 1.91 |
| wp-plan9 | 1.20 / 0.90 | 3.63 | 2.82 |
| tagesschau | 2.48 / 3.45 | 6.36 | 4.01 |
| heise | 2.64 / 2.39 | 3.37 | 3.09 |
| github | 3.10 / 2.96 | 7.03 | 5.10 |
| mdn | 1.25 / 1.17 | 14.88 | 4.11 |
| all (mean) | 2.05 / 2.09 | 6.54 | 3.51 |

(the old column: its two runs.) WAL takes the nightly from 3.2x to 1.7x the old one; mdn's
localStorage no longer dominates. What is left: each start's two new registries in a new
temporary directory (about 1 s, tests/loadtime.rc) and the storage's other writes; next
step a DataDirectory that outlives the run, or one on ramfs (/tmp in the guest is the
root's ufs over 9P).

### Preferences kept: servo:config writes prefs.json (2026-12-10)

servoshell has `servo:config` (every preference, as `about:config`) and `servo:preferences`,
but a change there held only for the running process (navigator.servo.set*Preference →
prefs::set); only `$home/lib/servo/prefs.json`, read at start, kept one. servo 0035: an
observer of the preferences (servo_config's add_observer, added after Servo is built, so
the start's own setting is not a change) writes each change into prefs.json: a value set
back to its default leaves the file, entries written by hand stay, the file is replaced
through prefs.json.new; a file that is not a JSON object is left alone (a warning).
Not written: servoshell's experimental-features switch (without_saving_user_prefs) and runs
under WebDriver (no file then). tests/prefsave.rc (guest, venus): servoshell twice on
servo:config with a userscript; run 1 reads the defaults (webgpu false, history 3) and sets
webgpu true and history 5, both in the file; run 2 starts with them (true, 5) and sets
webgpu false, which leaves the file; the hand-written dom_serviceworker_enabled stays.
browser(1) says so. The same build has the tree's plan9win.c fix (3515c9c56: a window wsys
moved showed its content wrong until resized; tree MEMORY.md 2026-12-10).

### "Failed to delete database" at the exit: the storage threads' order (2026-12-10)

The "Failed to delete database" lines on Firebase sites (realweb, tagesschau.de, 4 of 5 runs on
2026-12-08) came at servoshot's end: the pages closed at the exit abort IndexedDB's first
upgrades, and an aborted first upgrade deletes its placeholder database through the client
storage thread, which the constellation had told to exit first (patch 0030 made that an
error instead of a panic). servo 0036: the cache storage and IndexedDB threads exit first
and are waited for, then the client storage threads (the script threads are joined before
that, so their aborts are queued ahead of the exit). realweb with tagesschau.de 5 times:
no such line (CACHE/../exitorder-guest.log); tests/idb.rc 11/11.

### The "rendering context" step measured again: closed (2026-12-10)

The 0.34 s of servoshot's "rendering context" (open since 2026-12-01) is gone with the
shader cache fix of 2026-12-02 (tree 39b7d2889). servoshot on about:blank in the guest
(venus), servo 0036's build: the first start after boot 245 ms, then 63-66 ms; with
MESA_SHADER_CACHE_DISABLE=true 41-47 ms. So the cache costs about 20 ms a start (opening
its index and parts in $home/lib/mesa on the root's ufs over 9P), the rest is surfman's
EGL and zink on venus; 0.04 s was the figure of 2026-11-21.

### The overlay scrollbars dragged: tests/input.rc (2026-12-10)

Patch 0029's thumb dragging, open since 2026-12-04 ("to be tried by hand"), is now in
tests/input.rc: after the wheel, the thumb of pages/input.html's vertical bar (10 px at the
viewport's right edge, 117 of 686 px long for 4000 px) is dragged 300 px down by
/dev/mousein: scrollY 1749 (300 x (4000-686)/(686-117) = 1747), then back up: 0; the link
click after it works. input 8/8. A trap on the way: an apostrophe in the window script's
echo line ("scrollbar's") opened an rc quote, the script ended at a syntax error before the
drag, and every press after it was missing; the test now prints wsys' log (the steps and
the script's errors).

### webfs-rs and ipcbench on the tree's ninep crate (2026-12-10)

webfs-rs' `src/ninep.rs` (a copy of the ui's 9P code) is gone: webfs-rs and tests/ipcbench
depend on `ninep = "0.1"`, the tree's `sys/src/rust/plan9/ninep` (its master), by a [patch]
entry that scripts/cargo-env.sh passes to cargo as a --config value made from TREE (no
generated file). Both take whole messages by the crate's Frames instead of their own
assembly; a size out of bounds now ends webfs-rs (the line is out of step) instead of
handing the bytes on as a message. From the crate they also get the Rerror text cut to
ERRMAX and Twalks of more than MAXWELEM names refused. The locks: only ninep added
(webfs-rs; ipcbench's lock also had stale patch.unused entries, renewed). Guest: webfskind
4/4, webfsbig 3/3, webfsstart ok (alone: run after webfskind and webfsbig it counts their
webfs-rs procs too), idb 11/11, ipcbench direct/hybrid/pipe as before, relay hangs as
known (above, 2026-11-20).

### The CD's servoshell: Servo's `production` profile (2026-12-10)

The user's decision of 2026-11-20, once measured: build.sh's PROFILE (default release)
builds another cargo profile into out/amd64-PROFILE (logs/build-PKG-PROFILE.log);
`production` is servo/Cargo.toml's (release with fat LTO, one codegen unit, opt-level s).

| | release | production |
|---|---|---|
| servoshell (stripped) | 160.2 MB | 127.1 MB (-21 %) |
| servoshot (stripped) | 151.6 MB | 121.5 MB (-20 %) |
| build, both, from scratch | 21.5 min (2026-11-20) | 37 min (servoshell 19, servoshot 18: its own LTO) |
| realweb, 3 rounds A/B, mean s (median) | 3.52 (3.89) | 3.63 (3.82) |

(A/B: tests/ab.sh, CACHE/browser/runs/ab-20261210-1353; per page within each other's
spread, heise's production mean carries one 12.9 s load.) As fast, a fifth smaller: the CD
takes servoshell from out/amd64-production (scripts/cd-files.sh; it refuses one older than
out/amd64's, a stale build), webfs-rs stays release (its own workspace, 5 MB). Development
stays on release: production's LTO links each change for about 18 min. tests/guest.sh
takes PROFILE too: PROFILE=production prefsave and input (8/8) passed.

### W^X for SpiderMonkey's code: segprot (2026-12-11)
9space's kernel has rights of single pages now (segprot(2), tree 986cb6908), and APE's
mprotect sets them (PROT_NONE included, PROT_WRITE|PROT_EXEC refused). mozjs 0007: the
JIT's executable memory (memfd, mapped shared) is reserved PROT_NONE, committed RW or RX by
mprotect, decommitted by segfree and PROT_NONE again, and `writeProtectCode` is on as on
Linux: code is never writable and executable at once (before: one RWX segment through
segflush, writeProtectCode off). tests/wasm.rc 17/17 and features.rc as before in the guest.
Open: wasm memories still bounds-checked against their length; guard pages (PROT_NONE
past the memory) would allow SpiderMonkey's huge-memory mode (done the same day, below).
servo 0037: Cargo.lock lists the toolchain's plan9 patches of cranelift-jit, region and
target-lexicon (Newspeak's JIT) as unused; scripts/lockcheck.py knows target-lexicon as
host-only (cfg-expr pins =0.13.5 for build scripts).

### wasm memories with guard regions; huge memory on (2026-12-11)
The kernel's segprot over a whole segment sets the segment's own rights at no cost per page
(tree 3a7fe3bbf). mozjs 0008: a wasm memory is still a segment of its own (segattach
"memory"), now without access as a whole, its committed pages read and write of their own;
commit is segprot, memory.discard segfree (it went through mmap MAP_FIXED, which APE ignores).
Faults in the rest are the out-of-bounds traps (SIGSEGV with si_addr from the note). So
upstream's layout again: huge memory for 32-bit memories (4 GiB + 32 MiB reserved, no bounds
checks in code), the standard offset guard limit, memories with a maximum grow in place; the
plan9 changes of 0006 to bounds checks and moving grows are gone, and with them the known
deviation (a load reaching past the end read zeros). tests/wasm.rc 19/19 in the guest (new:
loads reaching past the end before and after a grow trap); features.rc as before. Speed not
measured. wasm stays amd64 only (no trap context for arm64 and riscv64 here yet; done the
same day, below).

### SpiderMonkey alone on arm64 and riscv64: the JIT and WebAssembly (2026-12-11)
Servo stays amd64's (no GPU stack on arm64 or riscv64), but SpiderMonkey needs none.
`tests/jsrun` (MIT): the mozjs crate alone, runs JavaScript files with print/console.log;
its Cargo.lock is Servo's, pruned (the same plan9-patched crates). `build.sh` takes objtype
(arm64, riscv64: jsrun only, out/$objtype; the pkgconfig files name the machine), and
`tests/guest.sh` with objtype boots that machine's guest (emulated, no GPU, 2 GiB: arm64's
virt has highmem=off) with jsrun, the rc scripts and the pages. The wasm checks moved from
pages/wasm.html into pages/wasm.js (the page loads it): `tests/jswasm.rc` runs them in jsrun.
mozjs 0009: the trap context from the note's Ureg on arm64 and riscv64; FlushICache by
segflush(2) on both; Rust's riscv64gc as autoconf's riscv64. The tree (b1133e460): the
arm64 kernel lets user mode read CTR_EL0 (vixl died of "illegal MSR/MRS access"), and APE
maps arm64's "sys: trap: unknown" (the undefined instruction of wasm's traps) to SIGILL.
The toolchain built riscv64's std for it (`./x build --stage 1 library --target` with every
target at once: with one alone bootstrap drops the others from the sysroot).
Results: jswasm.rc 19/19 on arm64, riscv64 and amd64 (guests, TCG for the first two);
tests/wasm.rc 19/19 with the page split. Speed not measured.


## 2026-12-16: an upstream cookie fix on the nightly of 2026-12-08

The newest nightly (2026-12-15, c59b53d) was looked at and not taken: 130 commits, mostly
features (vertical text, MathML, lazy loading, WebRTC), mozjs still 153.8.0-0 (153.9.0-0
is out, Servo does not take it yet), and 17 of our 37 patches touch files upstream
changed (0027 needs a rewrite: client storage became connections, #50778, IndexedDB is
to follow). The next move waits for Servo's lock to take mozjs 153.9 and for the
IndexedDB connections. Until then the one fix that matters here is carried as a patch:

- servo 0038: upstream 5996548 (#49279, author kept): the cookie Domain attribute in
  lower case before the public suffix check. Without it `Domain=CO.UK` from
  `example.co.uk` was stored and sent to every `*.co.uk` host. It goes when the move
  passes 5996548.
- Checked on the host (Linux, CACHE/browser/hosttest): `cargo test -p servo-net --test
  main cookie` 249 passed, `fn_cookie_constructor` with upstream's new case among them.
  It first failed in mio: toolchain/rust's patch had put the plan9 `bind` and `connect`
  between upstream's docs and their functions, and mio's `deny(missing_docs)` fails on
  Linux (plan9 builds were not affected); fixed there (9853ef8), the test ran with
  `RUSTFLAGS=--cap-lints warn` before that fix.
- servoshot 2c73eeea1a08f9c15e052660c612846c, servoshell f99635308593bfc40a3d54db0cbbad06.
  Guest (CACHE/browser/runs/cookie-20261216): idb 11 ok, wasm 0 failed, locale de-DE
  14:00 MESZ, features as before, webfskind 4/4, clipfallback 3/3, input 8/8, shell
  (servoshell in wsys) up, realweb 30/30 Complete, no panic/watchdog. Console errors as
  on 2026-12-09, and heise's new UpScore script with a selector missing its `]` (a
  SyntaxError in any browser).

## 2026-12-24: the nightly of 2026-12-23 (SpiderMonkey 153.9)

### The pin

- Nightly 2026-12-23: servo 2dad8461e431df82690751b9b186a009b6071150, 291 commits past
  98196ad7. Why now: Servo's lock takes SpiderMonkey 153.9 (a security update).
- stylo 231ee85f1069496d2f00133776692c2101f7fc7a (0.26.0); was d363b078.
- mozjs 0e3045b491a3ffbced60496875e97e8cf867e30b (tag mozjs-sys-v153.9.0-1, mozjs 0.29.2);
  was a6014853.
- The archives' sha256: servo 6700c4ce862d35c25200175a35e7547c1b974e6b6e3b2748190175f70f703480,
  stylo 82bed7291d4b8b738b10132a624239948975414085fe4c88f3f0fea4773e7a99,
  mozjs 919d0102374ebb4e804fbb231e18bc007165949dd4e2446bcfd0b6c00dcbb557.

### Rebase decisions

- Unchanged: the 9 mozjs patches, the stylo patch, all servo patches not named here.
- 0003 (fonts' Cargo.toml): merged three-way, the same intent.
- 0015: HarfBuzz is gone upstream (harfrust always), so the features harfrust/harfbuzz go
  from servoshell's, servoshot's Cargo.toml and build.sh. Upstream's new XR window code in
  desktop/headed_window.rs did not build without the feature webxr (ours is without): import,
  field, initialiser, handle_xr_window_event and impl XRWindow are behind it now.
- 0023: decoding.rs' code is default_image_codec.rs now; 0027: client_storage.rs is
  client_storage/mod.rs; the same changes there.
- 0029 (scrollbars): upstream splits the root transform into a HiDPI and a pinch zoom
  frame; the bars hang in the inner one. PaintHitTestResult has a touch_action: Auto.
- Gone: 0038 (cookie Domain; upstream #49279 is in). 0034 and 0037 (the lock) are one new
  patch, the last: 36 patches (0034 prefs.json, 0035 storage exit order, 0036 the lock).
- The lock's pins (to the toolchain's patched versions, or what these need): cc 1.13.0 ->
  1.12.0, filetime 0.2.30 -> 0.2.29, getrandom 0.4.1 -> 0.4.3, hyper-util 0.1.22 -> 0.1.21,
  ipc-channel 0.23.2 -> 0.23.1, libloading 0.9.1 -> 0.9.0, mio 1.2.5 -> 1.2.1, tar 0.4.47 ->
  0.4.46, tokio 1.54.2 -> 1.54.1. No open RustSec advisory for the pinned versions.
- tests/jsrun: mozjs =0.29.2, its lock started from Servo's (with the old version cargo took
  the registry's 153.8, without our patches, and said nothing).

### Built and tested

- md5: servoshot dff78d418c134fb48af2626304a22ab4, servoshell a2fde521a61b622fa031a5bdd18f6c1c,
  webfs-rs f41db68e7b136a1ef1141ee4f672efd8, jsrun bfda8a9970c94b66cd46b5f9a8f20447.
- Guest (CACHE/browser/runs/up-20261223): idb 11 ok, wasm and jswasm 0 failed, locale 14:00 MESZ
  and de-DE, features as on 2026-12-08, webfskind 4 ok, clipfallback 3 ok, input all ok
  with the scrollbar drags, realweb 30/30 complete and painted, no panic, no watchdog.
- A/B against the build of 2026-12-16 (runs/ab-20261224-1743, seconds to Complete, mean of 10):

  | site | new | old |
  |---|---|---|
  | wp-hauptseite | 2.49 | 1.97 |
  | wp-plan9 | 2.02 | 2.15 |
  | tagesschau | 4.24 | 5.08 |
  | heise | 10.27 | 4.81 |
  | github | 15.98 (one load of 114 s) | 4.62 |
  | mdn | 4.50 | 4.62 |
  | all | 6.58 (median 4.24) | 3.87 (median 4.03) |

  Above the 10 % limit, by two sites; without heise and the one 114 s load: 3.63 against
  3.69 (without heise).
- heise: "Complete" means something else now. Until this nightly script reported it when the
  document's readiness became complete, before the load event; now the constellation
  reports it when the load is finished, after the load event's handlers. heise's handlers run
  for seconds. Five loads each with tests/netlog.rc (runs/heise-20261223): the page's own requests
  come at the same time in both builds (consent dialog 4.8 / 5.2 s, mcp/ls.html after
  the load work 8.6 / 9.0 s, new / old), only the report moved. Times to Complete
  do not compare across this nightly on pages with long load handlers.
- github's 114 s: HeadParsed only at 114.13 s, two requests in all: the wait was for the first
  answer. One of the 180 loads, none in the earlier runs' logs; cause open
  (webfs-rs sets no limit on the wait for an answer).
