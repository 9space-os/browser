#!/bin/bash
# SPDX-License-Identifier: MIT
# prepare.sh: the port on the pristine sources (offline; fetch.sh fetched them).
#   ./prepare.sh         servo/, mozjs/: branch plan9 = pristine + patches/<repo>/*.patch
#                        (git am); crates/: each crate of patches/crates as published
#                        (CACHE/browser/dl/crates, or stylo's archive) with its patch;
#                        cargo-browser.toml (Servo's [patch] set), cargo-webfs.toml
#                        (webfs-rs'), cargo-vendored.toml (the build's crate source)
#   ./prepare.sh -f      the same when a plan9 branch has commits the patches have not
#                        (they are lost)
#   ./prepare.sh diff    the other way: patches/servo, patches/mozjs from the plan9
#                        branches, patches/crates from crates/ (after changing them)
set -e
TOP=$(cd -P "$(dirname "$0")" && pwd -P)
. "$TOP/scripts/9space-paths.sh"	# DISTFILES, CACHE, TREE, ... (paths.env)
cd "$TOP"
DL=$CACHE/browser/dl/crates
REPOS="servo mozjs"
id=(-c user.name=browser -c user.email=browser@localhost)

# the published source of a crate (name-version or name-commit): a directory
published(){
	local c=$1 n=${1%-*} h=${1##*-} line
	line=$(awk -F'\t' -v n="$n" -v h="$h" '$1 == n && $3 == h' sources.txt)
	rm -rf "$CACHE/browser/pub/$c"
	mkdir -p "$CACHE/browser/pub/$c"
	if [ -n "$line" ]; then
		tar -xzf "$DISTFILES/$n-$h.tar.gz" -C "$CACHE/browser/pub/$c" --strip-components=1
	else
		[ -s "$DL/$c.crate" ] || { echo "prepare: no $DL/$c.crate (./fetch.sh)" >&2; return 1; }
		tar -xzf "$DL/$c.crate" -C "$CACHE/browser/pub/$c" --strip-components=1
	fi
	echo "$CACHE/browser/pub/$c"
}

case $1 in
diff)
	for r in $REPOS; do
		rm -f patches/$r/*.patch
		git -C $r format-patch -q --no-signature --zero-commit --full-index -o "$TOP/patches/$r" pristine..plan9
	done
	for d in crates/*/; do
		c=$(basename "$d")
		pub=$(published "$c")
		(cd "$pub" && diff -ruN -x target -x .cargo-ok -x .cargo_vcs_info.json . "$TOP/crates/$c" || true) |
			sed -E "s|^diff -ruN .* \./([^ ]*) $TOP/crates/$c/.*|diff -ruN a/\1 b/\1|;
				s|^--- \./([^\t]*).*|--- a/\1|; s|^\+\+\+ $TOP/crates/$c/([^\t]*).*|+++ b/\1|" > patches/crates/$c.patch
		[ -s patches/crates/$c.patch ] || rm patches/crates/$c.patch
	done
	git status --short patches
	exit 0
	;;
-f|'') ;;
*)	echo "usage: prepare.sh [-f | diff]" >&2; exit 2 ;;
esac

# the repositories: plan9 = pristine + the series
for r in $REPOS; do
	[ -d $r ] || { echo "prepare: no $r/ (./fetch.sh)" >&2; exit 1; }
	[ -z "$(git -C $r status --porcelain --untracked-files=no)" ] ||
		{ echo "prepare: $r/ has uncommitted changes" >&2; exit 1; }
	if git -C $r rev-parse -q --verify plan9 > /dev/null && [ "$1" != -f ]; then
		n=$(git -C $r rev-list --count pristine..plan9)
		[ "$n" = "$(ls patches/$r/*.patch | wc -l)" ] ||
			{ echo "prepare: $r's plan9 has $n commits, patches/$r another number (prepare.sh diff, or -f)" >&2; exit 1; }
	fi
	git -C $r checkout -q -B plan9 pristine
	git -C $r "${id[@]}" am -q --committer-date-is-author-date "$TOP"/patches/$r/*.patch
	echo "prepare: $r/ plan9 = pristine + $(git -C $r rev-list --count pristine..plan9) patches"
done

# crates/
rm -rf crates
mkdir crates
for p in patches/crates/*.patch; do
	c=$(basename "$p" .patch)
	pub=$(published "$c")
	cp -r "$pub" crates/$c
	patch -s -d crates/$c -p1 < "$p"
done
echo "prepare: crates/: $(ls crates | tr '\n' ' ')"

# cargo-browser.toml: Servo's [patch] set, the crates above and mozjs; keys of their own
# (name-version), so that no key of the toolchain's cargo-plan9.toml is replaced
{
	echo "# written by prepare.sh (not in git): Servo's [patch] set, beside the"
	echo "# toolchain's cargo-plan9.toml (scripts/cargo-env.sh)"
	echo "[patch.crates-io]"
	echo "mozjs = { path = \"$TOP/mozjs/mozjs\" }"
	echo "mozjs_sys = { path = \"$TOP/mozjs/mozjs-sys\" }"
	for d in crates/*/; do
		c=$(basename "$d") n=${c%-*}
		grep -q "^$n	" sources.txt && continue
		echo "$(echo "$c" | tr . _) = { package = \"$n\", path = \"$TOP/crates/$c\" }"
	done
	# an archive of a git source: each crate of its workspace from crates/
	while IFS=$'\t' read -r n up h date; do
		case $n in ''|\#*|servo|mozjs) continue ;; esac
		echo
		echo "[patch.\"https://github.com/$up\"]"
		for t in crates/$n-$h/*/Cargo.toml; do
			k=$(sed -n 's/^name = "\(.*\)"/\1/p' "$t" | head -1)
			[ -n "$k" ] && echo "$k = { path = \"$TOP/$(dirname "$t")\" }"
		done
	done < sources.txt
} > cargo-browser.toml
# cargo-webfs.toml: webfs-rs' own (its lockfile names the [patch] entries it does not
# use: Servo's set would tie it to Servo's)
cat > cargo-webfs.toml <<EOF
# written by prepare.sh (not in git): webfs-rs' [patch], beside cargo-plan9.toml
[patch.crates-io]
p9win = { path = "$TREE/sys/src/rust/plan9/p9win" }
EOF
cat > cargo-vendored.toml <<EOF
# written by prepare.sh (not in git): the crates fetch.sh vendored; the build is offline
[source.crates-io]
replace-with = "browser-vendor"
[source.browser-vendor]
directory = "$CACHE/browser/vendor"
[net]
offline = true
EOF
echo "prepare: cargo-browser.toml, cargo-webfs.toml, cargo-vendored.toml"
