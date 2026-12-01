#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
# lockcheck.py LOCK...: the patched crates the build would not take.
# A [patch] entry of the toolchain's cargo-plan9.toml (or of cargo-browser.toml) whose
# version the lock does not take sits in [[patch.unused]]; when the lock takes the same
# crate from the registry at another version, that crate is built unpatched for plan9
# (url 2.5.9 after the nightly of 2026-11-29: NOTES.md). Then the lock needs
# `cargo update -p NAME@VERSION --precise PATCHED` or the toolchain a patch for that
# version. Exit 1 when one is found.
# Crates the plan9 build never compiles (host-only build dependencies) are listed below.
import sys
import tomllib

# name: why the registry's version is right
HOST_ONLY = {
    "jobserver": "a build dependency of cc: runs on the host",
}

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
        if n in registry and n not in HOST_ONLY:
            print(f"lockcheck: {lock}: {n} {v} is patched for plan9, the lock takes "
                  f"{', '.join(registry[n])} from the registry (unpatched)", file=sys.stderr)
            bad += 1
sys.exit(1 if bad else 0)
