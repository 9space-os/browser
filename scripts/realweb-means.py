#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
# realweb-means.py LOG [SKIP]: the mean time to the first "Complete at" per site of a
# guest log with tests/realweb.rc runs, in seconds: mean (sd, min-max) n.
# An A/B log (tests/ab.sh: "ABRUN ARM N" before each run) is split by arm; SKIP (default
# 0) leaves out each arm's first SKIP runs (the first is cold: caches, fonts).
# A run's site without Complete counts as missing ("missing" column), not as a time.
import collections
import re
import statistics
import sys

log, skip = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 0
times = collections.defaultdict(lambda: collections.defaultdict(list))
missing = collections.defaultdict(int)
arm, run, site = "all", 1, None
for line in open(log, errors="replace"):
    m = re.search(r"ABRUN (\S+) (\d+)", line)
    if m:  # the echo's command line and its output: both say the same
        arm, run = m.group(1), int(m.group(2))
        continue
    m = re.match(r"== (\S+)-\d+ ", line)
    if m:
        if site:
            missing[arm] += 1
        site = m.group(1) if run > skip else None
        continue
    m = re.search(r"Complete at ([\d.]+)(m?s)\b", line)
    if m and site:
        t = float(m.group(1)) / (1000 if m.group(2) == "ms" else 1)
        times[arm][site].append(t)
        site = None
for a, sites in times.items():
    allt = [t for v in sites.values() for t in v]
    print(f"[{a}] (runs > {skip})")
    for s, v in sites.items():
        sd = statistics.stdev(v) if len(v) > 1 else 0
        print(f"  {s:14} {statistics.mean(v):6.2f} ({sd:.2f}, {min(v):.2f}-{max(v):.2f}) n={len(v)}")
    print(f"  {'all':14} {statistics.mean(allt):6.2f} (median {statistics.median(allt):.2f}) "
          f"n={len(allt)} missing={missing[a]}")
