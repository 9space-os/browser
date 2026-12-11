#!/bin/bash
# SPDX-License-Identifier: MIT
# tests/guest.sh: the browser's tests in the 9front guest (QEMU, venus on the host's
# GPU), through the Rust toolchain's tests/guest.sh (the tree's boot-cli.sh).
# /tests gets out/amd64's servoshot, servoshell, webfs-rs (and ipcbench and the kept
# earlier builds, *.before, for the negative checks, when there), the rc scripts and
# lists of tests/, the pages (tests/pages); /sys/lib/tls/ca.pem the CA roots of
# distfiles.list (the newest cacert-*.pem).  Refuses while another QEMU runs: one guest at a time
# on the host (they share CLI_DIR), and only after the coordinator's go.
# usage: tests/guest.sh 'rc /tests/realweb.rc /tests/realweb-rep5.list' ...
#   HOSTMEM (default 1G): venus' host-visible window (256M was too small for long pages)
#   MEM (default 4096, arm64 and riscv64 2048): the guest's memory in MB
#   QEMU_DEBUG: more QEMU options, e.g. a QMP socket and a second serial line for
#   sys/src/build/host/debug/qemu-ctl.py (the tree's "Debugging a hung guest")
#   PROFILE (default release): servoshot and servoshell from build.sh's out/amd64-PROFILE
#   (production: the CD's servoshell); webfs-rs and the rest from out/amd64
#   GUEST_TIMEOUT (default 5400): seconds for the whole guest (the toolchain's
#   guest.sh: 600 without it, too short for realweb; the log only comes at the end)
#   objtype (default amd64): arm64 or riscv64: a guest of that machine (emulated, no
#   GPU) with out/$objtype's jsrun, the rc scripts and the pages only (Servo is
#   amd64's alone): tests/guest.sh 'rc /tests/jswasm.rc'
set -e
TOP=$(cd -P "$(dirname "$0")/.." && pwd -P)
. "$TOP/scripts/9space-paths.sh"	# RUST_DIR, DIST, DISTFILES, ... (paths.env)
[ $# -gt 0 ] || { echo "usage: tests/guest.sh 'rc /tests/x.rc ...' ..." >&2; exit 2; }
# a QEMU process: its command line starts with qemu-system (a bare "pgrep -f
# qemu-system" also matches any shell whose command names it, e.g. the one running this)
if pgrep -f '^(/[^ ]*/)?qemu-system' > /dev/null; then
	echo "guest: a QEMU runs already (pgrep -f '^qemu-system'): not started" >&2
	exit 3
fi
if [ "${objtype:-amd64}" != amd64 ]; then
	[ -x "$TOP/out/$objtype/jsrun" ] || { echo "guest: no $TOP/out/$objtype/jsrun (objtype=$objtype ./build.sh)" >&2; exit 1; }
	# 2 GiB: arm64's guest (boot-cli.sh: virt with highmem=off) has no room for 4
	export SMP=${SMP:-4} MEM=${MEM:-2048} CMDWAIT=${CMDWAIT:-6000} GUEST_TIMEOUT=${GUEST_TIMEOUT:-5400}
	exec "$RUST_DIR/tests/guest.sh" -d "/tests/pages=$TOP/tests/pages" \
		"$TOP/out/$objtype/jsrun" "$TOP"/tests/*.rc -- "$@"
fi
# venus needs a GPU on the host (egl-headless renders there): none while the card is
# bound to vfio-pci for a passthrough guest
ls /dev/dri/renderD* > /dev/null 2>&1 ||
	{ echo "guest: no render node on the host (/dev/dri/renderD*): the GPU is elsewhere (vfio-pci?)" >&2; exit 3; }
O=$TOP/out/amd64
case ${PROFILE:-release} in release) S=$O ;; *) S=$O-$PROFILE ;; esac
for f in "$S/servoshot" "$S/servoshell" "$O/webfs-rs"; do
	[ -x "$f" ] || { echo "guest: no $f (./build.sh)" >&2; exit 1; }
done
ca=$(awk -F'\t' '$1 ~ /^cacert-.*\.pem$/ {print $1}' "$DIST/distfiles.list" | sort | tail -1)
[ -s "$DISTFILES/$ca" ] || { echo "guest: no $DISTFILES/$ca (dist/bin/fetch)" >&2; exit 1; }
mem=${MEM:-4096}
export SMP=${SMP:-4} MEM=$mem CMDWAIT=${CMDWAIT:-6000} GUEST_TIMEOUT=${GUEST_TIMEOUT:-5400}
export QEMU_EXTRA="-vga none -display egl-headless -device virtio-gpu-gl-pci,blob=true,venus=true,hostmem=${HOSTMEM:-1G} -object memory-backend-memfd,id=mem1,size=${mem}M,share=on -machine memory-backend=mem1 ${QEMU_DEBUG:-}"
# /tests/browser.rc: the CD's /rc/bin/browser (plan9/browser.rc); /tests/resources:
# servoshell's (the CD's /sys/lib/browser/resources, cd-files.sh), for $servoresources;
# /tests/timezone: the tree's /adm/timezone (the guest has only its local), for locale.rc
files=("$S/servoshot" "$S/servoshell" "$O/webfs-rs" "$TOP"/tests/*.rc "$TOP"/tests/*.list "$TOP/plan9/browser.rc")
[ -x "$O/ipcbench" ] && files+=("$O/ipcbench")	# ./build.sh ipcbench
[ -x "$O/procdump" ] && files+=("$O/procdump")	# ./build.sh procdump (realweb's watchdog)
[ -x "$O/jsrun" ] && files+=("$O/jsrun")	# ./build.sh jsrun (jswasm.rc)
# earlier builds kept for negative checks (programme.before): taken along when there
for f in "$O"/*.before; do [ -x "$f" ] && files+=("$f"); done
exec "$RUST_DIR/tests/guest.sh" -x "/sys/lib/tls/ca.pem=$DISTFILES/$ca" \
	-d "/tests/pages=$TOP/tests/pages" -d "/tests/resources=$TOP/servo/resources" \
	-d "/tests/timezone=$TREE/adm/timezone" "${files[@]}" -- "$@"
