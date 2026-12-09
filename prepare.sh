#!/bin/bash
# SPDX-License-Identifier: MIT
# prepare.sh: the port on the pristine sources (offline; fetch.sh fetched them).
#   ./prepare.sh         servo/, mozjs/: branch plan9 = pristine + patches/<repo>/*.patch
#                        (git am); crates/: the git sources of sources.txt (stylo) from
#                        their archives with patches/crates/<name>-<commit>.patch;
#                        cargo-browser.toml (mozjs and those, beside the toolchain's
#                        cargo-plan9.toml), cargo-vendored.toml (the build's crate source)
# The crates.io crates the browser changes are the Rust toolchain's (RUST_DIR: its
# patches/crates, crates/, cargo-plan9.toml), as all of 9space's.
#   ./prepare.sh -f      the same when a plan9 branch has commits the patches have not
#                        (they are lost)
#   ./prepare.sh diff    the other way: patches/servo, patches/mozjs from the plan9
#                        branches, patches/crates from crates/ (after changing them)
set -e
TOP=$(cd -P "$(dirname "$0")" && pwd -P)
. "$TOP/scripts/9space-paths.sh"	# DISTFILES, CACHE, TREE, ... (paths.env)
cd "$TOP"
REPOS="servo mozjs"
id=(-c user.name=browser -c user.email=browser@localhost)

# the published source of a git source's crates (name-commit, an archive of sources.txt):
# a directory
published(){
	local c=$1 n=${1%-*} h=${1##*-}
	awk -F'\t' -v n="$n" -v h="$h" '$1 == n && $3 == h {f = 1} END {exit !f}' sources.txt ||
		{ echo "prepare: $c is no archive of sources.txt" >&2; return 1; }
	rm -rf "${CACHE:?}/browser/pub/$c"
	mkdir -p "$CACHE/browser/pub/$c"
	tar -xzf "$DISTFILES/$n-$h.tar.gz" -C "$CACHE/browser/pub/$c" --strip-components=1
	echo "$CACHE/browser/pub/$c"
}

case $1 in
diff)
	for r in $REPOS; do
		rm -f patches/$r/*.patch
		git -C $r format-patch -q --no-numbered --no-signature --zero-commit --full-index -o "$TOP/patches/$r" pristine..plan9
	done
	# the git sources of sources.txt that crates/ has; a crates/ directory of another
	# revision (left from before sources.txt moved to a new one) is no source of a patch
	for d in crates/*/; do
		[ -d "$d" ] || continue
		c=$(basename "$d") n=${c%-*} h=${c##*-}
		awk -F'\t' -v n="$n" -v h="$h" '$1 == n && $3 == h {f = 1} END {exit !f}' sources.txt ||
			{ echo "prepare: crates/$c: not the revision of sources.txt, left out"; continue; }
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
	# plan9 as the last prepare made it (refs/9space/applied), or every commit of it
	# in the series (an older series, before a pull brought new patches): no work of
	# its own there, so the series replaces it; else stop (diff first, or -f)
	if git -C $r rev-parse -q --verify plan9 > /dev/null && [ "$1" != -f ] &&
	   [ "$(git -C $r rev-parse plan9)" != "$(git -C $r rev-parse -q --verify refs/9space/applied)" ]; then
		have=$(git -C $r log -p --reverse pristine..plan9 | git patch-id --stable | awk '{print $1}' | sort -u)
		want=$(cat patches/$r/*.patch | git patch-id --stable | awk '{print $1}' | sort -u)
		[ -z "$(comm -23 <(echo "$have") <(echo "$want"))" ] ||
			{ echo "prepare: $r's plan9 has commits the series lacks (prepare.sh diff, or -f)" >&2; exit 1; }
	fi
	git -C $r checkout -q -B plan9 pristine
	git -C $r "${id[@]}" am -q --committer-date-is-author-date "$TOP"/patches/$r/*.patch
	git -C $r update-ref refs/9space/applied plan9
	echo "prepare: $r/ plan9 = pristine + $(git -C $r rev-list --count pristine..plan9) patches"
done

# crates/: the git sources' crates
rm -rf crates
mkdir crates
for p in patches/crates/*.patch; do
	c=$(basename "$p" .patch)
	pub=$(published "$c")
	cp -r "$pub" crates/$c
	patch -s -d crates/$c -p1 < "$p"
done
echo "prepare: crates/: $(ls crates | tr '\n' ' ')"

# cargo-browser.toml: what is the browser's own, beside the toolchain's cargo-plan9.toml
# (scripts/cargo-env.sh): mozjs (mozjs/) and the git sources (crates/)
{
	echo "# written by prepare.sh (not in git): the browser's own [patch] entries, beside"
	echo "# the toolchain's cargo-plan9.toml (scripts/cargo-env.sh)"
	echo "[patch.crates-io]"
	echo "mozjs = { path = \"$TOP/mozjs/mozjs\" }"
	echo "mozjs_sys = { path = \"$TOP/mozjs/mozjs-sys\" }"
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
cat > cargo-vendored.toml <<EOF
# written by prepare.sh (not in git): the crates fetch.sh vendored; the build is offline
[source.crates-io]
replace-with = "browser-vendor"
[source.browser-vendor]
directory = "$CACHE/browser/vendor"
[net]
offline = true
EOF
echo "prepare: cargo-browser.toml, cargo-vendored.toml"
