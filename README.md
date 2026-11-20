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
- `webfs-rs/`: our own (MIT).
- `compat/include`: what APE lacks for SpiderMonkey (`memalign`, `<sys/syscall.h>`,
  `intptr_t` from `<unistd.h>`), forced into C/C++ compiles; goes when APE has them.
- `pkgconfig/`: the tree's FreeType, fontconfig and zlib for the crates' pkg-config
  probes (`@TREE@` filled in by build.sh).
- Not in git: `CACHE/browser` (paths.env): `vendor/` (every other crate), `target/`
  (cargo's output); `out/amd64`: the programs.

## Building

    ./fetch.sh      # network, once: archives (checked), servo/ mozjs/, prepare.sh, cargo vendor
    ./build.sh      # offline: servoshot, servoshell, webfs-rs into out/amd64 (JOBS=8, nice -n 19)

Needs the tree built for amd64 (`TREE`), the gcc cross compiler (`GCC_DIR`), and the
Rust toolchain (`RUST_DIR`: its stage1 rustc and `cargo-plan9.toml`); cargo itself is
rustup's, the version `servo/rust-toolchain.toml` names. A from-scratch build needs
some tens of GB under `CACHE/browser`.

## Changing the port

Work on the branches `plan9` of `servo/`, `mozjs/` (commits) or in `crates/` (stylo), then
`./prepare.sh diff` writes `patches/`; `./prepare.sh` makes everything from `patches/`
again (`-f` when a branch has commits the patches have not).

Moving to a newer Servo nightly is a deliberate step (`NOTES.md`): the nightly's commit
from servo/servo-nightly-builds, mozjs and stylo from its `Cargo.lock`, new archives in
`distfiles.list`, the series rebased patch by patch, each decision in `NOTES.md`, and the
results must not get worse than the last measurements.
