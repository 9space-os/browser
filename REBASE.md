# Moving the browser to a newer Servo nightly

This is the procedure to move the port (`patches/servo`, `patches/mozjs`,
`patches/crates`) from the Servo nightly in `sources.txt` to a newer one. It is written
so that it can be followed step by step, by a person or an agent, without knowing the
port. Do the steps in order. Do not skip a check. Where it says **STOP**, stop: an agent
asks the user; a person decides with the reasons the step gives, or asks whoever looks
after the browser. Do not guess.

## What this is about

9space's browser is Servo, built for Plan 9. Servo is not changed in place: its source
comes from an archive of one upstream commit (a *nightly*: a commit Servo's project
built and released on that day), and our changes are a **patch series**,
`patches/servo/NNNN-*.patch`, applied in order on that commit. The same holds for
SpiderMonkey (`mozjs`) and for stylo (Servo's CSS engine, a separate repository Servo
takes by git revision). Crates from crates.io that need Plan 9 changes are not here but
in the Rust toolchain (`toolchain/rust/patches/crates`); this directory only makes sure
Servo's `Cargo.lock` takes the versions the toolchain has patched.

Moving to a newer nightly means: fetch the new commit's archive, apply the series on it,
fix the patches upstream's changes broke, drop the patches upstream made unneeded, make
the lock anew, build, test, and compare speed with the old build. Why move at all:
upstream's security fixes and features; the move is deliberate, never automatic.

The pieces (all in `browser/`, with `../` the 9space directory):

| what | where |
|---|---|
| upstream commits in use | `sources.txt`, `patches/servo/BASE` |
| the archives and their sha256 | `../distfiles/`, `../dist/distfiles.list` |
| our changes | `patches/servo`, `patches/mozjs` (git format-patch), `patches/crates` (stylo) |
| the working repositories | `servo/`, `mozjs/` (not in git here): branch `archive` and tag `pristine` = upstream, branch `plan9` = upstream + our series |
| the scripts | `fetch.sh` (archives, repositories, vendoring; network), `prepare.sh` (series <-> branch), `build.sh` (offline build), `scripts/lockcheck.py` (the lock check) |
| tests | `tests/guest.sh` (a 9front guest in QEMU), `tests/ab.sh` (old against new) |
| the record | `NOTES.md` (each move's decisions and results) |

`prepare.sh` goes both ways: `./prepare.sh` makes the branch `plan9` from `patches/`;
`./prepare.sh diff` writes `patches/` from the branch. During a move you work on the
branch with git and then write the series with `./prepare.sh diff`.

What it takes: a host on which the old nightly builds (`./build.sh`), the network
(steps 1-2, 6-7), about 4-6 hours of which most is waiting (build, guests), and the go
of whoever owns the test host for two guest runs (steps 9, 10).

## Rules for the whole procedure

1. **Every command block below is self-contained**: it starts with `cd` into
   `browser/` (the directory of this file; the commands assume 9space in
   `~/Devel/9space`) and, from step 1 on, sources the move's variables
   (`. ../cache/browser/rebase.env`). An agent's shell may not keep state between
   commands; a person can run the blocks as they are, too.
2. Never edit files in `servo/` or `mozjs/` except while resolving a patch (step 5).
   Never run `git am --abort`, `git reset --hard` (except where a step says so),
   `git stash`, `git push`, `./prepare.sh -f`, or `cargo update` without `-p`.
3. Never run `cargo vendor` by hand, and never let anything write into `browser/vendor/`
   or `browser/cache/`: the build's crates are in `../cache/browser/vendor` (fetch.sh).
4. Long commands (`./build.sh`: 30-60 min; tests: 15-80 min) run in the background with
   their output to a log; wait for them to end. Never two builds at once, never a build
   while a guest test runs.
5. A guest test (QEMU) uses the host's GPU and the shared guest cache: one guest at a
   time on the host, and only with the go of whoever uses that host (an agent: the
   user). Steps 9 and 10 say **STOP** for it.
6. Record what you decide as you go, in `../cache/browser/rebase-notes.txt` (one line
   per decision: patch, what, why). Step 11 turns it into `NOTES.md`.
7. Documentation is in English.

## Step 0: the starting state is clean

Why: the move replaces `servo/` and rewrites `patches/`; unfinished work there would be
lost, and the old build is the yardstick for step 10.

    cd ~/Devel/9space/browser && git status --short && git -C servo status --short && git -C mozjs status --short && ./prepare.sh diff

Expected: no output from the three `status` commands, and `./prepare.sh diff` prints no
changed patch (it prints `git status --short patches`: empty). Anything else: **STOP**
(someone has unfinished work here).

    cd ~/Devel/9space/browser && git -C servo branch && ls ../cache/browser/vendor | wc -l && ls out/amd64

Expected: the branches `archive` and `plan9` only (another branch: **STOP**); a vendor
directory with several hundred crates; `servoshot`, `servoshell`, `webfs-rs` in
`out/amd64` (the old nightly's build: step 10 compares against it).

Write down the old build's servoshot md5 (step 10 needs it):

    cd ~/Devel/9space/browser && md5sum out/amd64/servoshot && ls -d ../cache/browser/debug/$(md5sum < out/amd64/servoshot | cut -c1-32)

Expected: the md5, and a directory of that name (the unstripped copy). No such
directory: **STOP**.

## Step 1: choose the nightly and write the variables

Why: everything later names these commits; writing them once into a file keeps the
steps from mixing up hashes.

The nightlies (tag = date; the body names the commit):

    curl -fsSL 'https://api.github.com/repos/servo/servo-nightly-builds/releases?per_page=100' | python3 -I -c 'import json,sys
    n = [(r["tag_name"], (r["body"] or "").split("@")[1][:40]) for r in json.load(sys.stdin) if (r["body"] or "").startswith("Nightly build based on")]
    for t, c in sorted(n, reverse=True)[:5]: print(t, c)'

Expected: five lines `DATE COMMIT`, the newest first. (The list also holds version
releases, `v0.9.0-rc1`...: they are not nightlies. A nightly appears about 23:30 UTC of
its day.) Take the newest one unless another was asked for. Then its commit's date (UTC):

    curl -fsSL https://api.github.com/repos/servo/servo/commits/COMMIT | python3 -I -c 'import json,sys; print(json.load(sys.stdin)["commit"]["committer"]["date"])'

The stylo revision and the mozjs versions that commit uses:

    cd ~/Devel/9space/browser && for f in Cargo.toml Cargo.lock rust-toolchain.toml; do curl -fsSL -o ../cache/browser/new-$f https://raw.githubusercontent.com/servo/servo/COMMIT/$f; done && \
    grep -m1 'servo/stylo' ../cache/browser/new-Cargo.toml && \
    grep -A1 -E '^name = "mozjs(_sys)?"$' ../cache/browser/new-Cargo.lock && \
    grep channel ../cache/browser/new-rust-toolchain.toml servo/rust-toolchain.toml

- stylo: the `rev = "..."` of that line (40 hex digits). Its date:
  `curl -fsSL https://api.github.com/repos/servo/stylo/commits/REV | python3 -I -c 'import json,sys; print(json.load(sys.stdin)["commit"]["committer"]["date"])'`
- mozjs: compare `mozjs_sys`'s version with the comment above the `mozjs` line of
  `sources.txt`. The same: mozjs does not change. Different: the tag is
  `mozjs-sys-v<mozjs_sys version>`; its commit and date:
  `curl -fsSL https://api.github.com/repos/servo/mozjs/commits/mozjs-sys-vVERSION | python3 -I -c 'import json,sys; d=json.load(sys.stdin); print(d["sha"], d["commit"]["committer"]["date"])'`
- rust-toolchain.toml: its `channel` must be the one in the old `servo/rust-toolchain.toml`
  (`grep channel servo/rust-toolchain.toml`). Newer: **STOP** (the Rust toolchain must
  move first).

Write the variables (fill in the values you found; `OLD_*` from `sources.txt` and
`patches/servo/BASE`; `MOZJS_NEW` is `MOZJS_OLD` when mozjs does not change):

    cd ~/Devel/9space/browser && cat > ../cache/browser/rebase.env <<'EOF'
    NIGHTLY=2026-12-06
    NEW=20261206
    OLD=20261129
    OLD_NIGHTLY=2026-11-29
    SERVO_NEW=c5aa89a439bfdf10eeddd4bd344e1d608e9dcc57
    SERVO_NEW_DATE=2026-12-06T20:22:13Z
    SERVO_OLD=cd363d44e7071b64e666e1fedecb4fc9336dadcf
    STYLO_NEW=37a10b5fff6240ce28e0bb159ef1db62b0a8fb5b
    STYLO_NEW_DATE=2026-12-04T13:56:23Z
    STYLO_OLD=f1e7c6bb3cf4c4e68ce7f374a894057bb8f2f95a
    MOZJS_OLD=a60148537b7e5726722918e1a2769578dd0e84b4
    MOZJS_NEW=a60148537b7e5726722918e1a2769578dd0e84b4
    OLD_SERVOSHOT=../cache/browser/debug/MD5_FROM_STEP_0/servoshot
    EOF

(The values above are the move of 2026-12-09, as an example of the form.) Check:

    cd ~/Devel/9space/browser && . ../cache/browser/rebase.env && echo $SERVO_NEW $STYLO_NEW $MOZJS_NEW && ls -l $OLD_SERVOSHOT

Expected: three 40-digit hashes and the file. Also write into
`../cache/browser/rebase-notes.txt` why this nightly (the reason given, or "newest").

## Step 2: the archives and their checksums

Why: 9space builds only from archives whose sha256 is recorded in `distfiles.list`, so
that anyone can check that the source is the one we used.

    cd ~/Devel/9space/browser && . ../cache/browser/rebase.env && cd ../distfiles && \
    curl -fsSL -o servo-$SERVO_NEW.tar.gz https://github.com/servo/servo/archive/$SERVO_NEW.tar.gz && \
    curl -fsSL -o stylo-$STYLO_NEW.tar.gz https://github.com/servo/stylo/archive/$STYLO_NEW.tar.gz && \
    sha256sum servo-$SERVO_NEW.tar.gz stylo-$STYLO_NEW.tar.gz

When mozjs changes, the same for `mozjs-$MOZJS_NEW.tar.gz` from
`https://github.com/servo/mozjs/archive/$MOZJS_NEW.tar.gz`.

Add one line per archive to `../dist/distfiles.list`, right after the old one of the
same name, three fields separated by TABs: file name, the sha256 exactly as `sha256sum`
printed it (copy it, never type it), the URL. Keep the old lines (step 11 removes them).
Check:

    cd ~/Devel/9space/browser && . ../cache/browser/rebase.env && grep -P "^(servo-$SERVO_NEW|stylo-$STYLO_NEW)\.tar\.gz\t[0-9a-f]{64}\thttps://" ../dist/distfiles.list | wc -l

Expected: `2` (3 with mozjs).

## Step 3: sources.txt, BASE, the stylo patch's name

Why: `fetch.sh` and `prepare.sh` read the commits from `sources.txt`, and look for the
stylo patch under the revision's name.

In `sources.txt`, change the `servo` line (and `stylo`'s, and `mozjs`' when it changes):
the commit and the date, separated by TABs as before; and the comments above them (the
nightly's date and short commit, stylo's version). Then:

    cd ~/Devel/9space/browser && . ../cache/browser/rebase.env && \
    printf 'servo/servo %s (nightly %s)\n' $SERVO_NEW $NIGHTLY > patches/servo/BASE && \
    git mv patches/crates/stylo-$STYLO_OLD.patch patches/crates/stylo-$STYLO_NEW.patch && \
    awk -F'\t' '!/^#/ && NF && NF != 4 {print "bad line: " $0}' sources.txt && \
    grep -c -e "$SERVO_NEW" -e "$STYLO_NEW" sources.txt

Expected: no "bad line", and `2` (the count of lines with the new hashes; 3 with mozjs).
(When stylo does not change, `git mv` fails: skip it. When the old patch is not
committed yet, `git mv` fails too: use `mv`.)

## Step 4: fresh repositories

Why: the new commit gets a new repository of its own (one commit, from the archive);
the old one is kept aside for comparison until the move is done.

`fetch.sh` makes `servo/` from its archive only when there is no `servo/`. Move the old
repository and the old series aside:

    cd ~/Devel/9space/browser && . ../cache/browser/rebase.env && \
    mkdir -p ../cache/browser/up/old-$OLD && \
    cp -r patches ../cache/browser/up/old-$OLD/ && \
    mv servo ../cache/browser/up/old-$OLD/servo

(When mozjs changes: also `mv mozjs ../cache/browser/up/old-$OLD/mozjs`.) Then, in the
background with a log:

    cd ~/Devel/9space/browser && ./fetch.sh > ../cache/browser/rebase-fetch.log 2>&1; echo exit $?

`fetch.sh` checks the archives' sums, makes `servo/` (branch `archive`, tag
`pristine`) and runs `prepare.sh`, which applies the series with `git am`.

- `exit 0`: every patch applied (rare). Go to step 5's last part ("When git am is through"):
  the old lock patch applied too, and step 6 must still replace it.
- `fetch: ... not the sha256 of distfiles.list`: step 2 is wrong. **STOP**.
- A `git am` failure (`exit 128`; the last line names the patch: "Patch failed at NNNN
  ..." or, in a German system, "Anwendung des Patches fehlgeschlagen bei NNNN ..."; git
  speaks the system's language): step 5.

`fetch: ... cannot update the lock file .../webfs-rs/Cargo.lock` (step 7): the toolchain
has patches that lock does not list yet. Run `cargo "${WEBFS_CONFIG[@]}" metadata --offline
--manifest-path webfs-rs/Cargo.toml --format-version 1 > /dev/null` (with the two scripts
sourced as above), look that `git diff webfs-rs/Cargo.lock` only adds `[[patch.unused]]`
entries, and run `./fetch.sh` again.

## Step 5: the patch series

Why: this is the actual rebase. `git am` applies one patch after the other and stops at
the first that does not fit the new code; each such patch is either still needed (fix
it, rule C) or made unneeded by upstream (drop it, rule B). Each decision is recorded,
because the next move meets the same patches.

See where `git am` stopped:

    cd ~/Devel/9space/browser && git -C servo am --show-current-patch=diff | head -20; git -C servo status | head -5

The first line of the patch is its subject. Decide by the first rule that fits:

**A. The lock patch** (subject `plan9: Cargo.lock takes the toolchain's patch set`):

    cd ~/Devel/9space/browser && git -C servo am --skip

Note "lock: made anew (step 6)". Continue with the next failure or with "When git am is
through".

**B. Upstream does it already.** The code the patch adds is in upstream now (read the
files the patch touches in `servo/`: same effect, not just similar text; a patch whose
subject names an upstream PR, `PR #NNNNN`: the PR's change is in the file). Then:

    cd ~/Devel/9space/browser && git -C servo am --skip

Note the patch's subject and where upstream has it (file, function). When in doubt
whether upstream's code does the same: **STOP**.

**C. The patch is needed but does not apply** (upstream changed the code around it).
Apply what applies, and the rest by hand:

    cd ~/Devel/9space/browser && git -C servo am --show-current-patch=diff > ../cache/browser/current.patch && \
    cd servo && git apply --reject --whitespace=nowarn ../../cache/browser/current.patch; \
    find . \( -name '*.rej' -o -name '*.orig' \) -not -path './target/*' -exec sh -c 'echo "=== $1"; cat "$1"' _ {} \;

The hunks that applied are in the files now; each hunk that did not is in a `FILE.rej`
beside its file, printed by the `find` (Servo's `.gitignore` hides `*.rej`: `git status`
does not show them). For each `FILE.rej`: read it (the hunks that did not apply),
find the same place in `FILE` (upstream may have renamed or moved it: search for the
function or the lines around the hunk), and make the change there so that the patch's
intent holds, keeping its `9space` / `plan9` comments. When upstream changed an API the
patch uses, follow the new API. Then delete the `.rej` file. When you cannot tell what
the hunk must become: **STOP**.

When no `.rej` is left:

    cd ~/Devel/9space/browser/servo && find . \( -name '*.rej' -o -name '*.orig' \) -not -path './target/*'; \
    git add $(git am --show-current-patch=diff | sed -n 's|^+++ b/||p') && git am --continue

Expected: no `.rej`/`.orig` listed, and `git am` goes on to the next patch (or ends).
(A patch that deletes a file: `git rm FILE` before `git am --continue`.) Note what you
changed: "NNNN subject: upstream's X is Y now; the patch does Z".

A shorter way when the old repository is still in `up/old-$OLD`: lend its objects, so that
git can merge three ways, and most of these patches need no hand:

    cd ~/Devel/9space/browser && . ../cache/browser/rebase.env && \
    (cd ../cache/browser/up/old-$OLD/servo/.git/objects && pwd) > servo/.git/objects/info/alternates && \
    cd servo && git am --show-current-patch=diff > ../../cache/browser/current.patch && \
    git apply --3way --whitespace=nowarn ../../cache/browser/current.patch

A clean merge still needs a look (does the intent hold?); a conflict has the usual
markers. A file upstream moved is not found: apply the patch to its new path. When the
series is through, before `up/old-$OLD` goes: `git repack -a -d && rm
.git/objects/info/alternates` in `servo/`.

**D. "No changes -- Patch already applied"**: rule B.

Repeat until `git -C servo status` shows no `am` in progress. Then:

**When git am is through:**

    cd ~/Devel/9space/browser && git -C servo log --oneline pristine..plan9 | head -3

When the newest commit is the lock patch (it applied in step 4), take it off:
`cd ~/Devel/9space/browser && git -C servo reset --hard HEAD~1` (only then, only this).
Then write the series and prove that it alone gives the branch:

    cd ~/Devel/9space/browser && ./prepare.sh diff && ./prepare.sh

Expected: `prepare: servo/ plan9 = pristine + N patches`, `prepare: crates/: stylo-...`,
`prepare: cargo-browser.toml, cargo-vendored.toml`. A failure at `patch` (stylo's patch
no longer applies): copy what failed into `crates/stylo-$STYLO_NEW` by hand as in rule C
(the `.rej` files are there), delete the `.rej`/`.orig` files, `./prepare.sh diff`, then
`./prepare.sh` again. mozjs (only when it changed) is handled like servo, in `mozjs/`.

## Step 6: the lock

Why: Servo's `Cargo.lock` fixes every crate's version. Some crates need Plan 9 changes
that the Rust toolchain keeps for one exact version each; when upstream's lock asks for
another version, cargo would quietly build that crate unpatched (and the program fails
late or behaves wrong). So the lock is upstream's with exactly those crates pinned to the
patched versions, and the lock is always the series' last patch, so that the next move
meets it only at the end.

The series ends with one commit that holds `Cargo.lock`: upstream's lock with exactly
the pins the toolchain's crate patches need, nothing else. Make the lock and check it:

    cd ~/Devel/9space/browser && TOP=$PWD && . scripts/9space-paths.sh && . scripts/cargo-env.sh && \
    cd servo && git diff --quiet pristine -- Cargo.lock && echo "upstream's lock" && \
    cargo "${CARGO_CONFIG[@]}" metadata --format-version 1 > /dev/null && \
    cd .. && python3 -I scripts/lockcheck.py servo/Cargo.lock; echo exit $?

Expected: `upstream's lock`, then either `exit 0` or lines like

    lockcheck: servo/Cargo.lock: mio 1.2.1 is patched for plan9, the lock takes 1.2.5 from the registry (unpatched); pin: cargo update -p mio@1.2.5 --precise 1.2.1

For each such line, check first whether the newer version is a security fix:

    curl -fsS https://api.github.com/repos/rustsec/advisory-db/contents/crates/NAME

A 404 ("Not Found"): no advisory, pin. A list of advisories: show the versions each
one is fixed in:

    for a in $(curl -fsSL https://api.github.com/repos/rustsec/advisory-db/contents/crates/NAME | python3 -I -c 'import json,sys; [print(e["name"]) for e in json.load(sys.stdin)]'); do curl -fsSL https://raw.githubusercontent.com/rustsec/advisory-db/main/crates/NAME/$a | grep -E '^(id|patched) '; done

When every `patched = [">= X"]` is at or below the version you pin to (mio's
`>= 0.8.11` against 1.2.1: below), pin. When one is fixed in a version above the
patched one (the url 2.5.9 case of 2026-12-01): **STOP** (the toolchain's patch must be
ported to the new version first, in `toolchain/rust`). Otherwise run the line's command:

    cd ~/Devel/9space/browser && TOP=$PWD && . scripts/9space-paths.sh && . scripts/cargo-env.sh && \
    cd servo && cargo "${CARGO_CONFIG[@]}" update -p mio@1.2.5 --precise 1.2.1

Run `lockcheck.py` again after each pin, until it says nothing (`exit 0`). Then check
that only the pinned crates changed against upstream:

    cd ~/Devel/9space/browser && python3 -I scripts/lockdiff.py

Expected: one line per pinned crate (`mio: upstream 1.2.5 -> ours 1.2.1`), lines of
crates only upstream has or only we have (`upstream X -> ours -`, `upstream - -> ours
X`: the dependencies the pinned versions drop or add, e.g. getrandom 0.4.3 needs no
wasip3), and the port's own packages (`servoshot`, `p9win`). A crate at another version
on both sides that you did not pin (`accesskit: upstream 0.21.1 -> ours 0.21.2`):
**STOP** (cargo must not update anything else; start step 6 again from
`git -C servo checkout pristine -- Cargo.lock`). Then commit it as the last commit, with exactly this subject:

    cd ~/Devel/9space/browser/servo && git add Cargo.lock && git commit -q -m "plan9: Cargo.lock takes the toolchain's patch set" && \
    cd .. && ./prepare.sh diff && git -C servo update-ref refs/9space/applied plan9

Note the pins ("lock: mio 1.2.5 -> 1.2.1, ...").

When mozjs changed, SpiderMonkey's own test program follows: it names the mozjs version
exactly, and with the old one cargo quietly takes that from crates.io, without our
patches. In `tests/jsrun/Cargo.toml` set `mozjs = { version = "=X"` to `mozjs`' version in
`../cache/browser/new-Cargo.lock`, then start its lock from Servo's (only the crates of
Servo's and webfs-rs' locks are vendored: a version of its own fails in the offline build):

    cd ~/Devel/9space/browser && cp servo/Cargo.lock tests/jsrun/Cargo.lock && \
    TOP=$PWD && . scripts/9space-paths.sh && . scripts/cargo-env.sh && \
    cargo "${CARGO_CONFIG[@]}" metadata --manifest-path tests/jsrun/Cargo.toml --format-version 1 > /dev/null && \
    python3 -I scripts/lockcheck.py tests/jsrun/Cargo.lock; echo exit $?

Expected: `exit 0`.

## Step 7: vendor

Why: the build is offline; `fetch.sh` downloads every crate both locks name into the
cache once, checked against the locks' sums.

    cd ~/Devel/9space/browser && ./fetch.sh > ../cache/browser/rebase-fetch2.log 2>&1; echo exit $?; tail -2 ../cache/browser/rebase-fetch2.log

Expected: `exit 0`, the last line `fetch: .../cache/browser/vendor: N crates`.
(`servo/` is left as it is; `prepare.sh` finds the branch as it made it; then
`cargo vendor` takes the crates of both locks.)

## Step 8: build

Why: servoshot (headless, for the tests), servoshell (the browser) and webfs-rs, for
amd64, statically linked against the tree.

    cd ~/Devel/9space/browser && ./build.sh servoshot servoshell webfs-rs jsrun > ../cache/browser/rebase-build.log 2>&1; echo exit $?; tail -5 ../cache/browser/rebase-build.log

Expected: `exit 0`, and `ls -l` lines for `servoshot`, `servoshell`, `webfs-rs`, `jsrun`
(about 155, 162, 5 and 33 MB). Each package's own log is `logs/build-PACKAGE.log`.

A failure: read the error in `logs/build-PACKAGE.log` (search `error[` and `error:`).
- `lockcheck: ...`: step 6 is not done.
- An error in a crate of the toolchain's (`toolchain/rust/crates/...`) or in a crate
  that is not Servo's: **STOP** (the toolchain's crate patches are another part's).
- An error in Servo's code where a patch of ours is involved (a function a patch adds or
  changes): fix it in the patch's commit: make the change in `servo/`, then
  `git -C servo commit -q --fixup=COMMIT FILES` and
  `git -C servo -c sequence.editor=true rebase -q --autosquash pristine` (COMMIT: the
  hash of that patch's commit, `git -C servo log --oneline pristine..plan9`), then
  `./prepare.sh diff`, `git -C servo update-ref refs/9space/applied plan9`, and build
  again.
  (The rebase gives every file of the later patches a new time, and cargo builds their
  crates again. To avoid that, build first with the change uncommitted, then make the
  fixup and the rebase in a `git worktree` of `servo/`, and set `plan9` to its result.)
- Upstream changed what must be enabled (a cargo feature: servoshell's are in
  `build.sh`, servoshot's in `ports/servoshot/Cargo.toml` of the series): **STOP** and
  report what the error says.

Write down the new md5s: `cd ~/Devel/9space/browser && (cd out/amd64 && md5sum servoshot servoshell webfs-rs)`.

## Step 9: the tests

Why: the checks that the port's own features still work on the new code (IndexedDB,
WebAssembly, time zone and language, the webfs and clipboard paths, input) and that real
sites load.

**STOP: get the go to start a guest** (see rule 5). Only one QEMU at a time on the host
(`tests/guest.sh` refuses while one runs). With the go:

    cd ~/Devel/9space/browser && . ../cache/browser/rebase.env && mkdir -p ../cache/browser/runs/up-$NEW && \
    tests/guest.sh 'rc /tests/idb.rc' 'rc /tests/wasm.rc' 'rc /tests/locale.rc CET de_DE.UTF-8' \
      'rc /tests/features.rc' 'rc /tests/webfskind.rc' 'rc /tests/clipfallback.rc' 'rc /tests/input.rc' \
      'rc /tests/realweb.rc /tests/realweb-rep5.list' > ../cache/browser/runs/up-$NEW/guest.log 2>&1; echo exit $?

(About 15 minutes; the log is written at the end.) Then check each line of this table
in the log (`grep` the patterns):

| test | grep | expected |
|---|---|---|
| idb | `^idb` | 11 lines `idb ok ...`, then `idb done 0 failed` |
| wasm | `^wasm done` | `wasm done 0 failed` |
| locale | `locale Intl de:` | `Mittwoch, 1. Juli 2026 um 14:00:00 MESZ` |
| locale | `locale navigator.language` | `de-DE` |
| features | `feature ` | the same list as the last run (compare with the old log); a feature that became `undefined` is a regression |
| webfskind | `^webfskind:` | `4 ok, 0 failed` |
| clipfallback | `^clipfallback:` | `3 ok, 0 failed` |
| input | `^ok ` after `input.rc` | 6 lines (`loaded focus typed wheel-down wheel-up link`) |
| realweb | `sed -n '/rc .tests.realweb.rc/,$p' LOG \| grep -c 'Complete at'` (and the same with `png written`) | 30 each |
| all | `panic`, `watchdog`, `dump:` | nothing |
| all | ` ERROR ` | nothing new against the last run's log (`../cache/browser/runs/`) |

Then the load times:

    cd ~/Devel/9space/browser && . ../cache/browser/rebase.env && python3 -I scripts/realweb-means.py ../cache/browser/runs/up-$NEW/guest.log

Any expectation not met: note it with the log lines; **STOP** and report (do not
change tests to make them pass).

## Step 10: A/B against the old nightly

The load times must not get worse. A run alone does not tell (the network and the host
vary): compare in one guest, the old servoshot against the new, interleaved.
**STOP: get the go for this guest** (rule 5; about 75 minutes). Then:

    cd ~/Devel/9space/browser && . ../cache/browser/rebase.env && tests/ab.sh $OLD_SERVOSHOT > ../cache/browser/runs/ab-$NEW.txt 2>&1; echo exit $?; cat ../cache/browser/runs/ab-$NEW.txt

The end is a table per arm (`[new]`, `[old]`): the mean per site, and `all`.
- `missing=0` in both arms, and the `all` mean of `[new]` at most 10 % above `[old]`'s:
  passed. Note both tables.
- One site far slower, always: look whether the page or only the report is later
  (`tests/netlog.rc URL [SERVOSHOT]` for both builds: when the page's own requests come;
  2026-12-24: Servo reports Complete after the load event's handlers now).
- Otherwise: **STOP** and report both tables: whether a slower nightly is taken is a
  decision for whoever looks after the browser (2026-12-01: taken for its security
  fixes, the cause left open in NOTES.md).

## Step 11: documentation and commits

1. `NOTES.md`: append a section, after the last one, built from
   `../cache/browser/rebase-notes.txt` and the logs, in this form (see the section of
   2026-12-09 for an example):

       ## YYYY-MM-DD: the nightly of YYYY-MM-DD

       ### The pin
       (nightly, commit and date, why; stylo and mozjs; the archives' sha256)

       ### Rebase decisions
       (each patch of rule B and C with its reason; the lock's pins; the new numbering)

       ### Built and tested
       (the md5s of step 8; step 9's results; step 10's two tables)

2. `../dist/wiki/Features.md`: in the line that starts with `| **Browser**`, the
   nightly's date. Other wiki pages naming the old nightly:
   `cd ~/Devel/9space/browser && . ../cache/browser/rebase.env && grep -rn "$OLD_NIGHTLY" ../dist/wiki`:
   update them too.
3. `../dist/distfiles.list`: delete the old lines (`servo-$SERVO_OLD.tar.gz`,
   `stylo-$STYLO_OLD.tar.gz`, mozjs' when it changed).
4. Commit, each part with only these paths (other sessions may have other changes
   staged; `--only` commits just the paths named):

       cd ~/Devel/9space/browser && . ../cache/browser/rebase.env && \
       git add -A patches sources.txt NOTES.md webfs-rs/Cargo.lock && \
       git commit -q --only patches sources.txt NOTES.md webfs-rs/Cargo.lock -m "browser: Servo nightly $NIGHTLY"

       cd ~/Devel/9space/dist && . ../cache/browser/rebase.env && \
       git commit -q --only distfiles.list wiki/Features.md -m "distfiles.list: the browser's archives of the Servo nightly of $NIGHTLY; wiki Features: that nightly"

   (Add other wiki pages you changed to the second command's paths.) Never commit `dist/manifest.json`: the pin (`dist/bin/pin`), the
   wiki's publication (`dist/bin/wiki`) and the push are the maintainer's (for an agent:
   the user's).
5. Check that nothing is left behind:

       cd ~/Devel/9space/browser && git status --short && git -C servo branch && ls -d vendor cache 2>&1

   Expected: no output from `git status`; the branches `archive` and `plan9`;
   `ls: cannot access 'vendor'` and `... 'cache'`. Leave `../cache/browser/up/old-$OLD`
   (removed by hand once the move is committed and checked), `../cache/browser/rebase.env` and `rebase-notes.txt` until the
   result has been looked at.

6. Report (an agent: to the user; a person: in the commit message or to whoever looks
   after the browser): the nightly, the decisions (rule B/C patches, pins), the test
   table, the A/B tables, the commits' hashes, and every STOP you met.
