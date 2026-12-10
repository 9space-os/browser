#!/bin/bash
# SPDX-License-Identifier: MIT
# scripts/cd-files.sh DEST [OBJTYPE]: the browser's files for an install CD (the tree's
# sys/src/build/host/guest/stage-dist.sh, BROWSER=1; dist/bin/mkcd -browser) into DEST, its staged
# root; one line a file on stdout, its path below DEST, for stage-dist's dir.list:
#   /$objtype/bin/servoshell                           out/$objtype-production (PROFILE=production
#                                                      ./build.sh servoshell: LTO, 20 % smaller,
#                                                      as fast; NOTES.md 2026-12-10)
#   /$objtype/bin/webfs-rs                             out/$objtype (./build.sh webfs-rs)
#   /rc/bin/browser                                    plan9/browser.rc (browser(1))
#   /sys/lib/browser/LICENSES.md                       this part's licences
#   /sys/lib/browser/LICENSE.MPL-2.0                   Servo's LICENSE: the MPL's text
#   /sys/lib/browser/SOURCES                           the MPL's source offer (section 3.2)
#   /sys/lib/browser/md5sum.txt                        the programs' md5s
#   /sys/lib/browser/resources/resource_protocol/*     servoshell's pages (servo:newtab, a
#                                                      new tab's; servo:preferences, ...): Servo's
# servoshot (the headless embedder) is a test tool: not on the CD (the tests stage it).
# Refuses when a program is not built.
set -e
TOP=$(cd -P "$(dirname "$0")/.." && pwd -P)
# the distribution's DIST, not a caller's: stage-dist.sh has a DIST of its own (its
# sys/lib/dist), exported, and paths.env's values do not replace one that is set
unset DIST
. "$TOP/scripts/9space-paths.sh"	# DIST, RUST_DIR, ... (paths.env)
[ -f "$DIST/distfiles.list" ] || { echo "cd-files: no $DIST/distfiles.list" >&2; exit 1; }
D=${1:?usage: scripts/cd-files.sh DEST [OBJTYPE]}
A=${2:-amd64}
O=$TOP/out/$A
P=$TOP/out/$A-production
[ -x "$P/servoshell" ] || { echo "cd-files: no $P/servoshell (PROFILE=production ./build.sh servoshell)" >&2; exit 1; }
[ -x "$O/webfs-rs" ] || { echo "cd-files: no $O/webfs-rs (./build.sh webfs-rs)" >&2; exit 1; }
# a release servoshell built after the production one: the sources changed since, the
# production build is stale
[ ! "$O/servoshell" -nt "$P/servoshell" ] ||
	{ echo "cd-files: $P/servoshell is older than $O/servoshell: PROFILE=production ./build.sh servoshell" >&2; exit 1; }
mkdir -p "$D/$A/bin" "$D/rc/bin" "$D/sys/lib/browser"
install -m 775 "$P/servoshell" "$D/$A/bin/servoshell"
echo "/$A/bin/servoshell"
install -m 775 "$O/webfs-rs" "$D/$A/bin/webfs-rs"
echo "/$A/bin/webfs-rs"
install -m 775 "$TOP/plan9/browser.rc" "$D/rc/bin/browser"
echo /rc/bin/browser
L=$D/sys/lib/browser
install -m 664 "$TOP/LICENSES.md" "$L/LICENSES.md"
install -m 664 "$TOP/servo/LICENSE" "$L/LICENSE.MPL-2.0"
{ (cd "$P" && md5sum servoshell); (cd "$O" && md5sum webfs-rs); } > "$L/md5sum.txt"
# the source offer: the archives (sources.txt, their sha256 and URL from the distribution's
# distfiles.list), the commits of this part and the Rust toolchain (their patch series)
rev(){ git -C "$1" rev-parse HEAD 2>/dev/null || echo unknown; }
url(){ git -C "$1" remote get-url origin 2>/dev/null | sed 's#^git@github.com:#https://github.com/#' || echo unknown; }
{
	cat <<EOF
The browser's programs on this system, servoshell and webfs-rs (/$A/bin), are built
from Servo and SpiderMonkey (mozjs), under the Mozilla Public License 2.0
(LICENSE.MPL-2.0 here), with 9space's changes to them, and from 9space's own code
(MIT). LICENSES.md says which part is under which licence.

Their source code (MPL-2.0, section 3.2) is these upstream archives, each checked by
its sha256:

EOF
	awk '!/^#/ && NF { print $1, $3 }' "$TOP/sources.txt" | while read -r name commit; do
		l=$(grep -m1 "^$name-$commit\.tar\.gz" "$DIST/distfiles.list") ||
			{ echo "cd-files: $name-$commit.tar.gz not in $DIST/distfiles.list" >&2; exit 1; }
		echo "$l" | awk '{ printf "  %s\n    sha256 %s\n    %s\n", $1, $2, $3 }'
	done
	cat <<EOF

with 9space's changes as patch series (git format-patch) in the browser's repository,
$(url "$TOP") at commit $(rev "$TOP"):
patches/servo, patches/mozjs, patches/crates (stylo), applied by its prepare.sh;
and the crates from crates.io (named with their versions in Servo's Cargo.lock as
patches/servo leaves it), the patched ones' changes in the Rust
toolchain's repository, $(url "$RUST_DIR") at commit $(rev "$RUST_DIR"):
patches/crates.

The browser's build.sh builds the programs from them (README.md there).
EOF
} > "$L/SOURCES"
# every archive of sources.txt in it (the loop's exit is the pipeline's, not this script's)
[ "$(grep -c '^    sha256 ' "$L/SOURCES")" = "$(awk '!/^#/ && NF' "$TOP/sources.txt" | wc -l)" ] ||
	{ echo "cd-files: SOURCES lacks archives" >&2; exit 1; }
for f in LICENSES.md LICENSE.MPL-2.0 SOURCES md5sum.txt; do echo "/sys/lib/browser/$f"; done
# servoshell's resources (MPL-2.0, Servo's resources/resource_protocol): where its plan9
# patch looks (ports/servoshell/resources/mod.rs)
R=resources/resource_protocol
mkdir -p "$L/$R"
for f in "$TOP/servo/$R"/*; do
	install -m 664 "$f" "$L/$R/$(basename "$f")"
	echo "/sys/lib/browser/$R/$(basename "$f")"
done
