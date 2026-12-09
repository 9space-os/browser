#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
# lockdiff.py [REV]: the packages servo/Cargo.lock has against the lock of the servo
# repository's REV (default: pristine, upstream's), [[package]] entries only (the
# [[patch.unused]] list is no package): one line per crate whose versions differ,
# "name: upstream VERSIONS -> ours VERSIONS". Run in browser/.
import collections
import subprocess
import sys
import tomllib

rev = sys.argv[1] if len(sys.argv) > 1 else "pristine"


def packages(text):
    d = collections.defaultdict(set)
    for p in tomllib.loads(text).get("package", []):
        d[p["name"]].add(p["version"])
    return d


up = packages(subprocess.run(["git", "-C", "servo", "show", f"{rev}:Cargo.lock"],
                             capture_output=True, text=True, check=True).stdout)
ours = packages(open("servo/Cargo.lock").read())
for n in sorted(set(up) | set(ours)):
    if up.get(n) != ours.get(n):
        a = ", ".join(sorted(up.get(n, ()))) or "-"
        b = ", ".join(sorted(ours.get(n, ()))) or "-"
        print(f"{n}: upstream {a} -> ours {b}")
