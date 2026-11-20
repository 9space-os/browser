#!/bin/bash
# SPDX-License-Identifier: MIT
# tests/soak.sh: the long servoshell run (tests/memsoak.rc) unattended, its results
# kept: a QEMU guest with the time it needs, then into OUTDIR/memsoak-DATE-TIME/ the
# guest's console log and output, the programs' md5s, and summary.txt (the memsoak lines).
# OUTDIR is given, not named here: on disk and outside git (CACHE/browser), never /tmp.
# usage: tests/soak.sh OUTDIR [SECONDS [PERIOD [SAMPLE]]]   (memsoak.rc's; 7200 90 60)
set -e
TOP=$(cd -P "$(dirname "$0")/.." && pwd -P)
. "$TOP/scripts/9space-paths.sh"	# CLI_DIR, ... (paths.env)
[ $# -ge 1 ] || { echo "usage: tests/soak.sh OUTDIR [SECONDS [PERIOD [SAMPLE]]]" >&2; exit 2; }
out=$1; shift
dur=${1:-7200} per=${2:-90} smp=${3:-60}
d=$out/memsoak-$(date +%Y%m%d-%H%M)
mkdir -p "$d"
md5sum "$TOP"/out/amd64/servoshell "$TOP"/out/amd64/webfs-rs | sed "s#$TOP/##" > "$d/md5sum.txt"
# the guest's time: the run, the boot and margin
t=$((dur + 1800))
echo "soak: $d, $dur s, start $(date +%T)"
st=0
GUEST_TIMEOUT=$t CMDWAIT=$((dur + 1200)) "$TOP/tests/guest.sh" "rc /tests/memsoak.rc $dur $per $smp" \
	> "$d/guest.log" 2>&1 || st=$?
cp "$CLI_DIR/console.log" "$d/console.log" 2>/dev/null || true
{
	echo "memsoak $dur s, a site every $per s, a sample every $smp s; guest.sh status $st; end $(date +%T)"
	tr -d '\r' < "$d/console.log" | grep -aE '^memsoak: |^soak: .*gone' || echo "no memsoak lines (see console.log, guest.log)"
} > "$d/summary.txt"
cat "$d/summary.txt"
exit $st
