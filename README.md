# browser

Servo for 9space: the web engine (Servo, with SpiderMonkey as mozjs) built for
`x86_64-unknown-plan9`, statically linked against 9space's tree (APE, Mesa's Vulkan
through Zink, FreeType, fontconfig), with HTTP through `/mnt/web`.

- `servoshell`: Servo's browser shell in a wsys window (winit's plan9 backend, surfman's
  plan9 EGL window, the frames as wsys GPU buffers); clipboard through `/dev/snarf`.
- `servoshot`: a headless embedder: a page to a PNG, with timings (the tests).
- `webfs-rs`: webfs(4) in Rust (hyper/reqwest, rustls, HTTP/2), with the extensions
  Servo needs (`cookies off`, `redirect off`, multi-line ctl, the `head` file). It
  moves into the tree as webfs(4) later (phase 1 of the plan).

From the feasibility study (2026-11-16/17), now on a Servo nightly. Log of the work:
`NOTES.md`. Licences: `LICENSES.md` (Servo and mozjs are MPL-2.0: the exception to
9space's permissive-only rule; our own files MIT).

## Layout

- `sources.txt`: the upstream commits (Servo's nightly, mozjs' tag, stylo's rev); their
  archives are in DISTFILES with their sha256 in the distribution's `distfiles.list`.
- `servo/`, `mozjs/`: the sources, repositories of their own (not in git here): the
  archive as one commit, tagged `pristine`; the port on the branch `plan9`.
- `patches/servo`, `patches/mozjs`: the branches `plan9` as patch series
  (`git format-patch`; `BASE`: the upstream commit).
- `patches/crates`: the git sources' crates changed for plan9 (stylo), each against
  its archive; `crates/` is made from them. The crates.io crates the browser changes are
  the Rust toolchain's, as all of 9space's (`toolchain/rust`: `patches/crates`, `crates/`,
  its `cargo-plan9.toml`, which the build takes beside `cargo-browser.toml`).
- `webfs-rs/`: our own (MIT); 9P from the tree's crate `sys/src/rust/plan9/ninep`, pipes and
  mounts from p9win, both by [patch] entries (`scripts/cargo-env.sh`).
- `tests/`: the guest tests (`tests/guest.sh` on the host: QEMU with venus, one guest at a
  time; `lib.rc`: the GPU driver only if none serves, webfs-rs on `/mnt/web` in a private
  name space; `realweb.rc` the real sites, `shell.rc` servoshell in wsys, the checks
  `webfskind.rc`, `webfsbig.rc`, `clipfallback.rc`, `ipcbench.rc`) and `pages/`;
  `procdump/` (the procs' states at a hang, realweb's watchdog) with `symbolize.py` (its
  addresses named on the host), `ipcbench/` (messages between processes), `jsrun/`
  (SpiderMonkey alone, without Servo: `jswasm.rc` runs `pages/wasm.js`, the checks of
  `wasm.rc`, on amd64, arm64 and riscv64; `objtype=arm64 tests/guest.sh 'rc /tests/jswasm.rc'`).
- `compat/include`: what APE lacks for SpiderMonkey (`memalign`, `<sys/syscall.h>`,
  `intptr_t` from `<unistd.h>`), forced into C/C++ compiles; goes when APE has them.
- `pkgconfig/`: the tree's FreeType, fontconfig and zlib for the crates' pkg-config
  probes (`@TREE@` filled in by build.sh).
- Not in git: `CACHE/browser` (paths.env): `vendor/` (every other crate), `target/`
  (cargo's output); `out/amd64`: the programs.

## webfs-rs beyond webfs(4)

webfs-rs serves webfs(4)'s files and messages, and more; Servo needs all of it. This
goes into webfs(4) itself when webfs-rs becomes the tree's webfs.

- `N/head`, in every client's directory from the clone on: the mark of the
  extensions below. Empty until the response; then the status line and the headers
  as they came (one read for the whole head). A client that needs the extensions
  looks for it after its clone; without it the webfs is another (9front's webfs, a
  webfs-rs from before the extensions), and the client uses webfs(4) as it is, one
  message per write, or refuses. Servo refuses, once per process, before its first
  ctl write: "the webfs at /mnt/web is not webfs-rs". Otherwise its one write of
  several lines would be taken as one `url` message, and a wrong URL fetched.
- A ctl write of several lines: each line is one message (webfs(4): one per write;
  `headers` still takes the rest of its write as its lines).
- ctl `redirect off`: the client follows redirects itself.
- ctl `cookies off`: no cookie jar for this client; `Set-Cookie` stays in the headers.
- `N/status` (`200 OK`) and `N/headers` (the response's headers as they came).
- `timeout` (and `-T`, default 10000 ms) limits the connection, its connect and TLS
  handshake, not the wait for the answer: a long poll (Matrix's `/sync`, 30 s) or a slow
  server may answer late, as in a browser. webfs(4) also limits a GET's wait for its
  answer, which cut app.element.io's sync at 10 s ("CORS check failed" in its console).

## Building

    ./fetch.sh      # network, once: archives (checked), servo/ mozjs/, prepare.sh, cargo vendor
    ./build.sh      # offline: servoshot, servoshell, webfs-rs into out/amd64 (JOBS=8, nice -n 19)
    PROFILE=production ./build.sh servoshell   # the CD's: out/amd64-production (LTO)
    objtype=arm64 ./build.sh   # jsrun only (SpiderMonkey alone) into out/arm64; also riscv64

Needs the tree built for amd64 (`TREE`; for arm64 or riscv64 that machine's), the gcc cross compiler (`GCC_DIR`), and the
Rust toolchain (`RUST_DIR`: its stage1 rustc and `cargo-plan9.toml`); cargo itself is
rustup's, the version `servo/rust-toolchain.toml` names. A from-scratch build needs
some tens of GB under `CACHE/browser`.

## Changing the port

Work on the branches `plan9` of `servo/`, `mozjs/` (commits) or in `crates/` (stylo), then
`./prepare.sh diff` writes `patches/`; `./prepare.sh` makes everything from `patches/`
again (`-f` when a branch has commits the patches have not).

Moving to a newer Servo nightly is a deliberate step (`REBASE.md`, step by step): the nightly's commit
from servo/servo-nightly-builds, mozjs and stylo from its `Cargo.lock`, new archives in
`distfiles.list`, the series rebased patch by patch, each decision in `NOTES.md`, and the
results must not get worse than the last measurements.
