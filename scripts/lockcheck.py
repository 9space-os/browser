#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
# lockcheck.py LOCK...: the patched crates the build would not take.
# A [patch] entry of the toolchain's cargo-plan9.toml (or of cargo-browser.toml) whose
# version the lock does not take sits in [[patch.unused]]; when the lock takes the same
# crate from the registry at another version, that crate is built unpatched for plan9
# (url 2.5.9 after the nightly of 2026-11-29: NOTES.md). Then the lock needs
# `cargo update -p NAME@VERSION --precise PATCHED` or the toolchain a patch for that
# version. Exit 1 when one is found; each finding names the command for the pin.
# Only semver-compatible pairs are findings (getrandom 0.4.3 patched, 0.4.1 locked: yes;
# getrandom 0.3.3 patched, 0.4.1 locked: no, that patch serves another lock or a crate
# that asks 0.3): cargo can pin only to a version that meets the same requirement.
# Crates the plan9 build never compiles (host-only build dependencies) are listed below.
import sys
import tomllib

# name: why the registry's version is right
HOST_ONLY = {
    "jobserver": "a build dependency of cc: runs on the host",
    "target-lexicon": "cfg-expr's (=0.13.5), of system-deps: build scripts, run on the host",
}


def compatible(a, b):
    """cargo's caret rule: same major, or same 0.minor, or same 0.0.patch"""
    x = [int(n) for n in a.split("+")[0].split("-")[0].split(".")[:3]]
    y = [int(n) for n in b.split("+")[0].split("-")[0].split(".")[:3]]
    if x[0] or y[0]:
        return x[0] == y[0]
    if x[1] or y[1]:
        return x[1] == y[1]
    return x[2] == y[2]


bad = 0
for lock in sys.argv[1:]:
    with open(lock, "rb") as f:
        d = tomllib.load(f)
    registry = {}
    for p in d.get("package", []):
        if "registry" in p.get("source", ""):
            registry.setdefault(p["name"], []).append(p["version"])
    for u in d.get("patch", {}).get("unused", []):
        n, v = u["name"], u["version"]
        if n in HOST_ONLY:
            continue
        for r in registry.get(n, []):
            if r != v and compatible(r, v):
                print(f"lockcheck: {lock}: {n} {v} is patched for plan9, the lock takes {r} "
                      f"from the registry (unpatched); pin: cargo update -p {n}@{r} --precise {v}",
                      file=sys.stderr)
                bad += 1
sys.exit(1 if bad else 0)
