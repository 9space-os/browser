#!/bin/bash
# SPDX-License-Identifier: MIT
# tests/soak.sh: the long servoshell run (tests/memsoak.rc) unattended, its results
# kept: a QEMU guest with the time it needs, then into OUTDIR/memsoak-DATE-TIME/ the
# guest's console log and output, the programs' md5s, and summary.txt (the memsoak lines).
# OUTDIR is given, not named here: on disk and outside git (CACHE/browser), never /tmp.
# usage: tests/soak.sh OUTDIR [SECONDS [PERIOD [SAMPLE [MODE]]]]   (memsoak.rc's; 7200 90 60 rotate)
#   QEMU_DEBUG: as tests/guest.sh's; then a second rc on the guest's eia1 as well
set -e
TOP=$(cd -P "$(dirname "$0")/.." && pwd -P)
. "$TOP/scripts/9space-paths.sh"	# CLI_DIR, ... (paths.env)
[ $# -ge 1 ] || { echo "usage: tests/soak.sh OUTDIR [SECONDS [PERIOD [SAMPLE]]]" >&2; exit 2; }
out=$1; shift
dur=${1:-7200} per=${2:-90} smp=${3:-60} mode=${4:-rotate}
d=$out/memsoak-$mode-$(date +%Y%m%d-%H%M)
mkdir -p "$d"
md5sum "$TOP"/out/amd64/servoshell "$TOP"/out/amd64/webfs-rs | sed "s#$TOP/##" > "$d/md5sum.txt"
# the guest's time: the run, the boot and margin
t=$((dur + 1800))
echo "soak: $d, $dur s, start $(date +%T)"
st=0
# QEMU_DEBUG (tests/guest.sh: a QMP socket and a second serial line): a second rc on that
# line first, so that a frozen guest can be looked at (sys/src/build/host/debug/qemu-ctl.py DIR ser)
pre=()
[ -z "${QEMU_DEBUG:-}" ] || pre=("rc -i <'#t/eia1' >'#t/eia1' >[2=1] &")
GUEST_TIMEOUT=$t CMDWAIT=$((dur + 1200)) "$TOP/tests/guest.sh" "${pre[@]}" "rc /tests/memsoak.rc $dur $per $smp $mode" \
	> "$d/guest.log" 2>&1 || st=$?
cp "$CLI_DIR/console.log" "$d/console.log" 2>/dev/null || true
{
	echo "memsoak $mode, $dur s, a site every $per s, a sample every $smp s; guest.sh status $st; end $(date +%T)"
	tr -d '\r' < "$d/console.log" | grep -aE '^memsoak: |^soak: .*gone' || echo "no memsoak lines (see console.log, guest.log)"
} > "$d/summary.txt"
cat "$d/summary.txt"
exit $st
