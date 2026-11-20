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
