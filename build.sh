#!/bin/bash
# SPDX-License-Identifier: MIT
# build.sh: servoshell, servoshot and webfs-rs for 9space (amd64), offline (fetch.sh
# fetched and vendored everything), statically linked against the tree's libraries
# (APE, Mesa's libvulkan.a, FreeType, fontconfig, zlib).  cargo's output in
# CACHE/browser/target; the stripped programs in out/amd64.
# Needs: the tree built for amd64 (TREE), the gcc cross compiler (GCC_DIR/build), the
# Rust toolchain's stage1 rustc (RUST_DIR) and its cargo-plan9.toml.
# usage: ./build.sh [PACKAGE...]   (default: servoshot servoshell webfs-rs; also
#   ipcbench, tests/ipcbench: the IPC measurement for ipc-channel's plan9 backend;
#   procdump, tests/procdump: the procs' states at a hang; jsrun, tests/jsrun:
#   SpiderMonkey alone, its JIT and WebAssembly)
#   objtype (default amd64): arm64 or riscv64 build jsrun only (Servo is amd64's alone),
#   against the tree built for that machine, into out/$objtype
# The unstripped programs stay in CACHE/browser/debug/MD5/ (MD5 of the stripped one in
# out/amd64): a dump's addresses are named with the very build that ran
# (tests/symbolize.py).
#   JOBS (default 8): cargo's -j; the build runs under nice -n 19
#   PROFILE (default release): cargo's profile; another one (production: servo/Cargo.toml's,
#   LTO, one codegen unit, opt-level s) puts its programs in out/amd64-PROFILE and its
#   logs in logs/build-PKG-PROFILE.log, so that out/amd64 (the CD's) stays release's
set -e
TOP=$(cd -P "$(dirname "$0")" && pwd -P)
. "$TOP/scripts/9space-paths.sh"	# TREE, GCC_DIR, RUST_DIR, CACHE, ... (paths.env)
. "$TOP/scripts/cargo-env.sh"	# CARGO_CONFIG, RUSTUP_TOOLCHAIN
cd "$TOP"
[ -f cargo-vendored.toml ] && [ -d "$CACHE/browser/vendor" ] || { echo "build: ./fetch.sh first" >&2; exit 1; }
objtype=${objtype:-amd64}
case $objtype in
amd64)	T=x86_64-unknown-plan9 X=x86_64-pc-plan9 ;;
arm64)	T=aarch64-unknown-plan9 X=aarch64-pc-plan9 ;;
riscv64)	T=riscv64gc-unknown-plan9 X=riscv64-unknown-plan9 ;;
*)	echo "build: no objtype $objtype (amd64, arm64, riscv64)" >&2; exit 2 ;;
esac
if [ $objtype = amd64 ]; then
	pkgs=${*:-servoshot servoshell webfs-rs}
else
	pkgs=${*:-jsrun}
	for p in $pkgs; do
		[ $p = jsrun ] || { echo "build: $p is amd64's only (objtype=$objtype: jsrun)" >&2; exit 2; }
	done
fi
t=${T//-/_}	# T in the names of cc-rs' and cargo's variables
tu=${t^^}
# a crate the toolchain patches for plan9 but the lock takes unpatched (another version):
# a build that fails late, or runs wrong (NOTES.md, 2026-12-01)
python3 -I scripts/lockcheck.py servo/Cargo.lock webfs-rs/Cargo.lock || exit 1

export objtype T X
export PLAN9=$TREE
export PATH=$GCC_DIR/build/$objtype/cross/bin:$PATH
export RUSTC=$RUST_DIR/rust/build/host/stage1/bin/rustc
export CARGO_TARGET_DIR=$CACHE/browser/target
# temporary files of rustc, cc and the C builds on disk: /tmp is a RAM disk shared with
# the other sessions (it ran full once while builds wrote to it)
export TMPDIR=$CACHE/browser/tmp
mkdir -p "$TMPDIR"
export CARGO_TARGET_${tu}_LINKER=$X-gcc
export CC_$t=$X-gcc CXX_$t=$X-g++ AR_$t=$X-ar
# SpiderMonkey from these sources (mozjs/), never a prebuilt archive
export MOZJS_FROM_SOURCE=1
# APE's gaps for SpiderMonkey (compat/include, README.md): only -I in CPPFLAGS (mozjs_sys
# hands them to configure, whose preprocessing of the self-hosted JS must not see a
# forced C header); the forced header in CFLAGS/CXXFLAGS (cc-rs)
export CPPFLAGS_$t="-I$TOP/compat/include"
ci="-I$TOP/compat/include -include $TOP/compat/include/plan9compat.h"
export CFLAGS_$t="$ci" CXXFLAGS_$t="$ci"
# SpiderMonkey's configure takes CC for the host compiler too without these
export HOST_CC=gcc HOST_CXX=g++
# bindgen (libclang): the cross g++'s include list (libstdc++, APE), clang's resource
# headers in place of gcc's, gcc's predefined __plan9__/unix
bg=-nostdinc
while read -r d; do
	d=$(readlink -f "$d")
	case $d in */lib/gcc/*/include) d=$(clang -print-resource-dir)/include ;; esac
	bg="$bg -isystem $d"
done < <(echo | $X-g++ -x c++ -E -v - 2>&1 | sed -n '/#include <...> search starts here/,/End of search list/{/^ /p}')
export BINDGEN_EXTRA_CLANG_ARGS_$t="$bg -D__plan9__=1 -D__unix__=1 -D__unix=1 -Dunix=1 -D_POSIX_SOURCE"
# pkg-config for plan9: the tree's FreeType, fontconfig, zlib (pkgconfig/*.pc.in), never
# the host's
pc=$CACHE/browser/pkgconfig
mkdir -p "$pc"
for f in pkgconfig/*.pc.in; do
	sed "s#@TREE@#$TREE#g; s#@OBJTYPE@#$objtype#g" "$f" > "$pc/$(basename "$f" .in)"
done
export PKG_CONFIG_ALLOW_CROSS=1 PKG_CONFIG_LIBDIR_$t=$pc PKG_CONFIG_PATH_$t=

# a std of RUST_DIR built again by the same rustc (a fix in std): what cargo built with the
# other goes (the tree's sys/src/build/step/cargostd.sh, as its cargo.sh; cargo looks at
# rustc's version only); the C libraries of the tree: cargorelink below
. "$TREE/sys/src/build/step/cargostd.sh"
. "$TREE/sys/src/build/step/cargorelink.sh"
cargostd "$CARGO_TARGET_DIR" $T
vendored=(--config "$TOP/cargo-vendored.toml")
prof=${PROFILE:-release}
case $prof in release) sfx= ;; *) sfx=-$prof ;; esac
build=(build --profile "$prof" --frozen --target $T -j "${JOBS:-8}")
O=out/$objtype$sfx
mkdir -p $O logs
for p in $pkgs; do
	case $p in
	servoshot)	cfg=("${CARGO_CONFIG[@]}") args=(--manifest-path servo/Cargo.toml -p servoshot) ;;
	# the study's servoshell features, the JIT (without it JS is ~20x slower) and a
	# shaper (upstream's default harfrust: Rust, no HarfBuzz to build)
	# and SubtleCrypto (crypto.subtle: RustCrypto, pure Rust; app.element.io needs it)
	servoshell)	cfg=("${CARGO_CONFIG[@]}") args=(--manifest-path servo/Cargo.toml -p servoshell --no-default-features
			--features baked-in-resources,webgl,max_log_level,js_jit,harfrust,subtlecrypto) ;;
	webfs-rs)	cfg=("${WEBFS_CONFIG[@]}") args=(--manifest-path webfs-rs/Cargo.toml) ;;
	ipcbench)	cfg=("${WEBFS_CONFIG[@]}") args=(--manifest-path tests/ipcbench/Cargo.toml) ;;
	procdump)	cfg=("${WEBFS_CONFIG[@]}") args=(--manifest-path tests/procdump/Cargo.toml) ;;
	jsrun)	cfg=("${CARGO_CONFIG[@]}") args=(--manifest-path tests/jsrun/Cargo.toml) ;;
	*)	echo "build: unknown package $p" >&2; exit 2 ;;
	esac
	# cargo has no fingerprint of the tree's static libraries (surfman's and wgpu-hal's
	# #[link(name = "vulkan")], APE's): a program older than one of them is linked again
	# (the tree's sys/src/build/step/cargorelink.sh, as its cargo.sh)
	cargorelink "$CARGO_TARGET_DIR/$T/$prof" "$TREE/$objtype/lib.gcc" "$p"
	echo "build: $p, profile $prof (logs/build-$p$sfx.log)"
	nice -n 19 cargo "${cfg[@]}" "${vendored[@]}" "${build[@]}" "${args[@]}" > logs/build-$p$sfx.log 2>&1 ||
		{ tail -30 logs/build-$p$sfx.log; echo "build: $p failed" >&2; exit 1; }
	$X-strip -o $O/$p "$CARGO_TARGET_DIR/$T/$prof/$p"
	sum=$(md5sum < $O/$p | cut -d' ' -f1)
	mkdir -p "$CACHE/browser/debug/$sum"
	cp "$CARGO_TARGET_DIR/$T/$prof/$p" "$CACHE/browser/debug/$sum/$p"
	ls -l $O/$p
done
