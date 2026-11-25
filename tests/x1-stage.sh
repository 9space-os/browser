#!/bin/bash
# SPDX-License-Identifier: MIT
# tests/x1-stage.sh: the browser's test material into the X1's PXE root (the stability
# session's: CLI_DIR/pxe/ufsroot, served by ufs; tree/sys/src/build/host/hw/pxe.sh), in a directory
# of its own, /tests/browser, never over the root's own files; and out of it again after
# the run.
#   tests/x1-stage.sh [-n] [ROOT]   copy: out/amd64's programs, the rc scripts, lists and
#                                   pages; an empty out/ for the logs; prints the
#                                   md5 list (for the announcement); -n: only list
#   tests/x1-stage.sh -r [ROOT]     remove ROOT/tests/browser (only if it is ours: the
#                                   marker file .browser-tests)
# ROOT: default CLI_DIR/pxe/ufsroot (paths.env; PXE_DIR/ufsroot as tree/sys/src/build/host/hw's).
# On the X1: rc /tests/browser/X.rc (tests/x1-run.sh), logs to /tests/browser/out/ (the
# host reads them in ROOT).
set -e
TOP=$(cd -P "$(dirname "$0")/.." && pwd -P)
. "$TOP/scripts/9space-paths.sh"	# CLI_DIR, TREE (paths.env)
mode=copy dry=
case $1 in -r) mode=remove; shift ;; -n) dry=1; shift ;; esac
root=${1:-${PXE_DIR:-$CLI_DIR/pxe}/ufsroot}
[ -d "$root/amd64" ] || { echo "x1-stage: $root is no PXE root (no amd64/)" >&2; exit 1; }
d=$root/tests/browser
if [ $mode = remove ]; then
	[ -d "$d" ] || { echo "x1-stage: no $d"; exit 0; }
	[ -f "$d/.browser-tests" ] || { echo "x1-stage: $d is not ours (no .browser-tests): left alone" >&2; exit 1; }
	rm -rf "${d:?}"
	echo "x1-stage: $d removed"
	exit 0
fi
O=$TOP/out/amd64
files=()
for p in servoshell servoshot webfs-rs ipcbench procdump; do
	[ -x "$O/$p" ] && files+=("$O/$p")
done
[ -x "$O/servoshell" ] || { echo "x1-stage: no $O/servoshell (./build.sh)" >&2; exit 1; }
files+=("$TOP"/tests/*.rc "$TOP"/tests/*.list)
if [ -n "$dry" ]; then
	printf '%s\n' "${files[@]}" "$TOP/tests/pages/"
	exit 0
fi
[ ! -e "$d" ] || [ -f "$d/.browser-tests" ] || { echo "x1-stage: $d exists and is not ours: left alone" >&2; exit 1; }
mkdir -p "$d/out"
touch "$d/.browser-tests"
cp "${files[@]}" "$d/"
rm -rf "${d:?}/pages"
cp -r "$TOP/tests/pages" "$d/pages"
chmod +x "$d"/*.rc
(cd "$d" && md5sum $(ls -p | grep -v /) | grep -v '\.browser-tests')
echo "x1-stage: in $d (logs: $d/out)"
