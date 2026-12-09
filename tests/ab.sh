#!/bin/bash
# SPDX-License-Identifier: MIT
# tests/ab.sh OLD_SERVOSHOT [ROUNDS]: realweb's load times of out/amd64/servoshot (new)
# against another servoshot (old: e.g. CACHE/browser/debug/MD5/servoshot, the unstripped
# copy build.sh keeps of each build) in one guest, interleaved new/old ROUNDS times
# (default 3), each a rep5 (tests/realweb-rep5.list). Both arms take the same webfs-rs
# (out/amd64's). One guest at a time, as tests/guest.sh.
# Log: CACHE/browser/runs/ab-DATE/guest.log; then the means per arm without each arm's
# cold first round (scripts/realweb-means.py LOG 1).
set -e
TOP=$(cd -P "$(dirname "$0")/.." && pwd -P)
. "$TOP/scripts/9space-paths.sh"	# CACHE, GCC_DIR, ... (paths.env)
[ $# -ge 1 ] && [ -f "$1" ] || { echo "usage: tests/ab.sh OLD_SERVOSHOT [ROUNDS]" >&2; exit 2; }
rounds=${2:-3}
O=$TOP/out/amd64
# the old servoshot goes into the guest as servoshot.before (guest.sh takes *.before)
"$GCC_DIR/build/amd64/cross/bin/x86_64-pc-plan9-strip" -o "$O/servoshot.before" "$1"
echo "ab: new $(md5sum < "$O/servoshot" | cut -c1-32), old $(md5sum < "$O/servoshot.before" | cut -c1-32)"
cmds=('mkdir -p /tmp/old; cp /tests/realweb.rc /tests/lib.rc /tests/realweb-rep5.list /tests/webfs-rs /tests/procdump /tmp/old; cp /tests/servoshot.before /tmp/old/servoshot')
for i in $(seq "$rounds"); do
	cmds+=("echo ABRUN new $i" 'rc /tests/realweb.rc /tests/realweb-rep5.list')
	cmds+=("echo ABRUN old $i" 'rc /tmp/old/realweb.rc /tmp/old/realweb-rep5.list')
done
D=$CACHE/browser/runs/ab-$(date +%Y%m%d-%H%M)
mkdir -p "$D"
echo "ab: $D/guest.log ($((rounds * 60)) page loads, about $((rounds * 25)) min)"
GUEST_TIMEOUT=$((rounds * 3000)) CMDWAIT=8000 "$TOP/tests/guest.sh" "${cmds[@]}" > "$D/guest.log" 2>&1 ||
	{ echo "ab: the guest failed (exit $?): $D/guest.log" >&2; rm -f "$O/servoshot.before"; exit 1; }
rm -f "$O/servoshot.before"
python3 -I "$TOP/scripts/realweb-means.py" "$D/guest.log" 1
