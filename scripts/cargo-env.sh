# SPDX-License-Identifier: MIT
# scripts/cargo-env.sh: cargo for the browser, sourced after scripts/9space-paths.sh
# (TOP = this repository).  CARGO_CONFIG: the toolchain's crate patches
# (RUST_DIR/cargo-plan9.toml, written by its fetch.sh: the crates.io crates, the
# browser's too) and the browser's own (cargo-browser.toml, prepare.sh: mozjs, stylo);
# cargo merges the [patch] tables of both.  WEBFS_CONFIG: webfs-rs needs only the
# toolchain's (p9win).
# cargo itself: the version servo/rust-toolchain.toml names (rustup); the compiler
# is the toolchain's plan9 rustc (build.sh sets RUSTC).
[ -f "$RUST_DIR/cargo-plan9.toml" ] ||
	{ echo "no $RUST_DIR/cargo-plan9.toml (the Rust toolchain's fetch.sh writes it)" >&2; exit 1; }
[ -f "$TOP/cargo-browser.toml" ] || { echo "no $TOP/cargo-browser.toml (./prepare.sh)" >&2; exit 1; }
CARGO_CONFIG=(--config "$RUST_DIR/cargo-plan9.toml" --config "$TOP/cargo-browser.toml")
WEBFS_CONFIG=(--config "$RUST_DIR/cargo-plan9.toml")
RUSTUP_TOOLCHAIN=$(sed -n 's/^channel *= *"\(.*\)"/\1/p' "$TOP/servo/rust-toolchain.toml")
export RUSTUP_TOOLCHAIN
