#!/bin/bash
# SPDX-License-Identifier: MIT
# fetch.sh: everything the browser's build takes from the network, once; the build
# itself (build.sh) is offline.
#  1. the archives of sources.txt in DISTFILES (paths.env): checked against the
#     sha256 of the distribution's distfiles.list, fetched from GitHub if missing;
#  2. servo/ and mozjs/ made repositories of their own from their archives: one
#     commit (branch archive, the upstream commit's date), tag pristine; a
#     repository that is there is left as it is;
#  3. the crates.io crates of patches/crates as .crate files into
#     CACHE/browser/dl/crates, checked against the sha256 of the pristine
#     servo/Cargo.lock;
#  4. prepare.sh (the patches, crates/, the cargo configuration);
#  5. cargo vendor: every other crate of the two lockfiles (servo/, webfs-rs/) into
#     CACHE/browser/vendor, checked by cargo against the lockfiles' sha256.
# usage: ./fetch.sh
set -e
TOP=$(cd -P "$(dirname "$0")" && pwd -P)
. "$TOP/scripts/9space-paths.sh"	# DISTFILES, DIST, CACHE, RUST_DIR, ... (paths.env)
cd "$TOP"
LIST=$DIST/distfiles.list
DL=$CACHE/browser/dl
mkdir -p "$DISTFILES" "$DL/crates"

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

# 3: name-version of each crates.io crate patch, its checksum from the pristine lock
lock=$(git -C servo show pristine:Cargo.lock)
for p in patches/crates/*.patch; do
	c=$(basename "$p" .patch)
	n=${c%-*} v=${c##*-}
	grep -q "^$n	" sources.txt && continue	# an archive (stylo)
	sum=$(printf '%s\n' "$lock" | awk -v n="$n" -v v="$v" '
		/^\[\[package\]\]/ {m = 0} $0 == "name = \"" n "\"" {m = 1}
		m && $0 == "version = \"" v "\"" {m = 2} m == 2 && /^checksum/ {gsub(/"/, "", $3); print $3; exit}')
	[ -n "$sum" ] || { echo "fetch: $c is not in servo's pristine Cargo.lock" >&2; exit 1; }
	f=$DL/crates/$c.crate
	[ -s "$f" ] || curl -fsSL -o "$f" "https://static.crates.io/crates/$n/$c.crate"
	echo "$sum  $f" | sha256sum -c --quiet ||
		{ echo "fetch: $c.crate: not the sha256 of Cargo.lock" >&2; rm -f "$f"; exit 1; }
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
