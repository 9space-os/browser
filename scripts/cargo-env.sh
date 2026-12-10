# SPDX-License-Identifier: MIT
# scripts/cargo-env.sh: cargo for the browser, sourced after scripts/9space-paths.sh
# (TOP = this repository).  CARGO_CONFIG: the toolchain's crate patches
# (RUST_DIR/cargo-plan9.toml, written by its fetch.sh: the crates.io crates, the
# browser's too) and the browser's own (cargo-browser.toml, prepare.sh: mozjs, stylo);
# cargo merges the [patch] tables of both.  WEBFS_CONFIG: webfs-rs (and the tests'
# ipcbench, procdump) need only the toolchain's (p9win) and the tree's 9P crate
# (sys/src/rust/plan9/ninep, its master in the tree: one entry, from TREE).
# cargo itself: the host's, as for the tree's Rust programs (dist's wiki,
# Host-requirements), at least the version servo/rust-toolchain.toml names; not pinned
# through rustup (that would fetch that exact version on a fresh host). The compiler is
# the toolchain's plan9 rustc (build.sh sets RUSTC).
[ -f "$RUST_DIR/cargo-plan9.toml" ] ||
	{ echo "no $RUST_DIR/cargo-plan9.toml (the Rust toolchain's fetch.sh writes it)" >&2; exit 1; }
[ -f "$TOP/cargo-browser.toml" ] || { echo "no $TOP/cargo-browser.toml (./prepare.sh)" >&2; exit 1; }
CARGO_CONFIG=(--config "$RUST_DIR/cargo-plan9.toml" --config "$TOP/cargo-browser.toml")
WEBFS_CONFIG=(--config "$RUST_DIR/cargo-plan9.toml"
	--config "patch.crates-io.ninep.path=\"$TREE/sys/src/rust/plan9/ninep\"")
want=$(sed -n 's/^channel *= *"\(.*\)"/\1/p' "$TOP/servo/rust-toolchain.toml")
have=$(cargo --version 2>/dev/null | awk '{print $2}')
[ -n "$have" ] || { echo "no cargo on the host (dist/wiki/Host-requirements.md)" >&2; exit 1; }
[ "$(printf '%s\n%s\n' "$want" "${have%%-*}" | sort -V | head -1)" = "$want" ] ||
	{ echo "the host's cargo is $have, Servo wants $want or newer" >&2; exit 1; }
unset want have
