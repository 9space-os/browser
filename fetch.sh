#!/bin/bash
# SPDX-License-Identifier: MIT
# fetch.sh: everything the browser's build takes from the network, once; the build
# itself (build.sh) is offline.
#  1. the archives of sources.txt in DISTFILES (paths.env): checked against the
#     sha256 of the distribution's distfiles.list, fetched from GitHub if missing;
#  2. servo/ and mozjs/ made repositories of their own from their archives: one
#     commit (branch archive, the upstream commit's date), tag pristine; a
#     repository that is there is left as it is;
#  3. a check that the Rust toolchain's patched crates are there (RUST_DIR/crates:
#     the crates.io crates the browser changes are the toolchain's, as all of 9space's);
#  4. prepare.sh (the patches, crates/, the cargo configuration);
#  5. cargo vendor: every other crate of the two lockfiles (servo/, webfs-rs/) into
#     CACHE/browser/vendor, checked by cargo against the lockfiles' sha256.
# usage: ./fetch.sh
set -e
TOP=$(cd -P "$(dirname "$0")" && pwd -P)
. "$TOP/scripts/9space-paths.sh"	# DISTFILES, DIST, CACHE, RUST_DIR, ... (paths.env)
cd "$TOP"
LIST=$DIST/distfiles.list
mkdir -p "$DISTFILES"

# 1, 2
while IFS=$'\t' read -r name up commit date; do
	case $name in ''|\#*) continue ;; esac
	f=$name-$commit.tar.gz
	sum=$(awk -F'\t' -v f="$f" '$1 == f {print $2}' "$LIST")
	[ -n "$sum" ] || { echo "fetch: $f is not in $LIST" >&2; exit 1; }
	if [ ! -s "$DISTFILES/$f" ]; then
		curl -fsSL -o "$DISTFILES/$f.part" "https://github.com/$up/archive/$commit.tar.gz"
		mv "$DISTFILES/$f.part" "$DISTFILES/$f"
	fi
	echo "$sum  $DISTFILES/$f" | sha256sum -c --quiet ||
		{ echo "fetch: $f: not the sha256 of distfiles.list" >&2; exit 1; }
	[ "$name" = stylo ] && continue	# a crate source (prepare.sh: crates/)
	[ -d "$name" ] && { echo "fetch: $name/ is there, left as it is"; continue; }
	rm -rf "$name.tmp"
	mkdir "$name.tmp"
	tar -xzf "$DISTFILES/$f" -C "$name.tmp" --strip-components=1
	(cd "$name.tmp" && git init -q -b archive && git add -Af . &&
	 GIT_AUTHOR_DATE=$date GIT_COMMITTER_DATE=$date \
	 git -c user.name=archive -c user.email=archive@localhost commit -qm "$name $commit (the archive of $up)" &&
	 git tag pristine)
	mv "$name.tmp" "$name"
	echo "fetch: $name/: $up $commit"
done < sources.txt

# 3: every crate directory the toolchain's cargo-plan9.toml names
[ -f "$RUST_DIR/cargo-plan9.toml" ] ||
	{ echo "fetch: no $RUST_DIR/cargo-plan9.toml (the Rust toolchain's fetch.sh)" >&2; exit 1; }
for d in $(sed -n 's/.*path = "\([^"]*\)".*/\1/p' "$RUST_DIR/cargo-plan9.toml"); do
	[ -d "$d" ] || { echo "fetch: no $d (in $RUST_DIR: scripts/crates-patch.sh init)" >&2; exit 1; }
done

# 4
./prepare.sh

# 5 (with the build's [patch] sets: the vendored crates are those the build takes)
. scripts/cargo-env.sh
cargo "${CARGO_CONFIG[@]}" vendor --locked --versioned-dirs \
	--manifest-path servo/Cargo.toml "$CACHE/browser/vendor" > /dev/null
cargo "${WEBFS_CONFIG[@]}" vendor --locked --versioned-dirs --no-delete \
	--manifest-path webfs-rs/Cargo.toml "$CACHE/browser/vendor" > /dev/null
echo "fetch: $CACHE/browser/vendor: $(ls "$CACHE/browser/vendor" | wc -l) crates"
