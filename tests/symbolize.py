#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""symbolize.py: a hang's proc dump (tests/procdump, in realweb.rc's watchdog: the
console's "dump: " lines) named on the host.  For each proc: its state, the pc, and the
stack words that lie in the binary's text (return addresses, and some stale ones: a scan,
not an unwinder), each as function and file:line by addr2line, in stack order; with -k
the kernel's pc by the kernel image.

usage: tests/symbolize.py [-k KERNEL] [-n FRAMES] BINARY LOG
  BINARY  the unstripped program that ran: CACHE/browser/debug/MD5/servoshot (build.sh
          keeps it; MD5 is the stripped one's, as the test log or md5sum gives it)
  LOG     a console log with the dump (cache/cli/console.log, a guest's log)
  -k      the kernel image (tree's amd64/9pc64, unstripped) for "kregs pc"
  -n      frames a proc at most (default 24)"""
import re, subprocess, sys

def text_range(binary):
    """the executable sections' address ranges (readelf -SW)"""
    out = subprocess.run(['readelf', '-SW', binary], capture_output=True, text=True, check=True).stdout
    rs = []
    for l in out.splitlines():
        m = re.match(r'\s*\[\s*\d+\]\s+(\S+)\s+\S+\s+([0-9a-f]+)\s+[0-9a-f]+\s+([0-9a-f]+)\s+\S+\s+(\S*X\S*)', l)
        if m:
            a, n = int(m.group(2), 16), int(m.group(3), 16)
            rs.append((a, a + n))
    return rs

def names(binary, addrs):
    """addr -> 'function file:line' (addr2line, one run)"""
    if not addrs:
        return {}
    out = subprocess.run(['addr2line', '-f', '-C', '-e', binary] + ['%#x' % a for a in addrs],
                         capture_output=True, text=True).stdout.splitlines()
    return {a: '%s %s' % (out[2 * i], out[2 * i + 1].rsplit('/', 1)[-1]) for i, a in enumerate(addrs) if 2 * i + 1 < len(out)}

def main():
    a = sys.argv[1:]
    kernel, frames = None, 24
    while a and a[0].startswith('-'):
        if a[0] == '-k':
            kernel = a[1]; a = a[2:]
        elif a[0] == '-n':
            frames = int(a[1]); a = a[2:]
        else:
            sys.exit(__doc__)
    if len(a) != 2:
        sys.exit(__doc__)
    binary, log = a
    text = text_range(binary)
    intext = lambda x: any(lo <= x < hi for lo, hi in text)
    procs, cur = [], None
    for l in open(log, errors='replace'):
        l = l.replace('\r', '').rstrip('\n')
        if not l.startswith('dump: '):
            continue
        l = l[len('dump: '):]
        if l.startswith('proc '):
            cur = {'head': l, 'pc': None, 'kpc': None, 'words': []}
            procs.append(cur)
        elif cur is None:
            continue
        elif l.startswith('regs pc='):
            cur['pc'] = int(re.search(r'pc=(0x[0-9a-f]+)', l).group(1), 16)
        elif l.startswith('kregs pc='):
            cur['kpc'] = int(l.split('=')[1], 16)
        elif l.startswith('stack '):
            cur['words'] += [int(w, 16) for w in l.split(':', 1)[1].split()]
    if not procs:
        sys.exit('symbolize: no "dump: " lines in %s' % log)
    want = set()
    for p in procs:
        if p['pc']:
            want.add(p['pc'])
        want.update(w for w in p['words'] if intext(w))
    nm = names(binary, sorted(want))
    knm = names(kernel, sorted({p['kpc'] for p in procs if p['kpc']})) if kernel else {}
    for p in procs:
        print(p['head'])
        if p['kpc'] is not None:
            print('  kernel %#x %s' % (p['kpc'], knm.get(p['kpc'], '')))
        if p['pc'] is not None:
            print('  pc     %#x %s' % (p['pc'], nm.get(p['pc'], '?')))
        seen, n = set(), 0
        for w in p['words']:
            if intext(w) and w not in seen and n < frames:
                seen.add(w)
                n += 1
                print('  stack  %#x %s' % (w, nm.get(w, '?')))

main()
