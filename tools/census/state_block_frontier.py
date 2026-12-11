#!/usr/bin/env python3
"""Console frontier under a set of root functions, for the native thread render state design
(docs/design/renderer-thread-state.md).

Walks direct calls and tail jumps from the roots through every function that is inert over a
zero-initialised engine state block, and stops at functions that touch console command state or
call an AGC/VideoOut import: those are the functions that need a native owner (or a proof that the
console part is unreachable on the taken path).

Inputs (context map of 2026-12-09, `target/wk-ctxmap`, and the import call-site scan):
  funcs_ext.tsv      start, end, name of every function range
  edges.tsv          from, to, kind (c = call, j = jump)
  ctxscan.jsonl      per function: context field offsets with [reads, writes]
  boundary.tsv       side classification per context-touching function
  fields.tsv         class per context offset range (engine / console-cmd / console-object / unknown)
  target/rdecomp/agc-callsites.tsv   site, import

Inert means: no import other than the user-data register write `sceAgcCbSetShRegisterRangeDirect`
(owned at the PLT), and no access to a console-class field other than the two idioms that do
nothing on a zeroed block: the post-draw credit check (reads +0x12118/+0x12138/+0x1213C/+0x12140)
and the old-record release (reads/writes +0x12178/+0x12180/+0x12188, taken only for a non-null
record in the per-slot record table, which native publishes never fill).

Usage: state_block_frontier.py [--repo D:/SkylineVice] [--tsv out.tsv] ROOT_VA [ROOT_VA ...]
"""
from __future__ import annotations

import argparse
import bisect
import collections
import csv
import json
import sys

INERT_READS = {0x12118, 0x12138, 0x1213C, 0x12140, 0x12178, 0x12180, 0x12188, 0x12610}
INERT_WRITES = {0x12180, 0x12188}
# CbReleaseMem (label write) already has a native owner at its PLT entry.
PLT_OWNED = {"sceAgcCbSetShRegisterRangeDirect", "sceAgcCbReleaseMem"}


def load(repo: str):
    ctx = f"{repo}/target/wk-ctxmap/"
    funcs = []
    for line in open(ctx + "funcs_ext.tsv", encoding="utf-8", errors="replace"):
        p = line.rstrip("\r\n").split("\t")
        try:
            funcs.append((int(p[0], 16), int(p[1], 16), p[2] if len(p) > 2 else ""))
        except ValueError:
            pass
    funcs.sort()
    starts = [f[0] for f in funcs]
    start_set = set(starts)

    def fn_of(a):
        i = bisect.bisect_right(starts, a) - 1
        return funcs[i][0] if i >= 0 and funcs[i][0] <= a < funcs[i][1] else None

    size = {f[0]: f[1] - f[0] for f in funcs}
    name = {f[0]: f[2] for f in funcs}
    side = {}
    for r in csv.DictReader(open(ctx + "boundary.tsv", encoding="utf-8", errors="replace"), delimiter="\t"):
        side[int(r["va"], 16)] = r
        name[int(r["va"], 16)] = r["name"]
    scan = {}
    for line in open(ctx + "ctxscan.jsonl", encoding="utf-8", errors="replace"):
        j = json.loads(line)
        scan[j["f"]] = j
    fields = []
    for r in csv.DictReader(open(ctx + "fields.tsv", encoding="utf-8", errors="replace"), delimiter="\t"):
        try:
            fields.append((int(r["offset_lo"], 16), int(r["offset_hi"], 16), r["class"]))
        except ValueError:
            pass

    def field_class(off):
        best = None
        for lo, hi, c in fields:
            if lo <= off < hi and (best is None or hi - lo < best[1] - best[0]):
                best = (lo, hi, c)
        return best[2] if best else "unmapped"

    out = collections.defaultdict(set)
    for line in open(ctx + "edges.tsv"):
        p = line.split("\t")
        try:
            a, b = int(p[0], 16), int(p[1], 16)
        except (ValueError, IndexError):
            continue
        k = p[2].strip()
        if k == "c":
            g = b if b in start_set else fn_of(b)
            if g is not None:
                out[a].add(g)
        elif k == "j" and b in start_set and b != a:
            out[a].add(b)
    imports = collections.defaultdict(collections.Counter)
    for r in csv.DictReader(open(f"{repo}/target/rdecomp/agc-callsites.tsv", encoding="utf-8", errors="replace"), delimiter="\t"):
        try:
            f = fn_of(int(r["site"], 16))
        except ValueError:
            continue
        imports[f][r["import"]] += 1
    return dict(out=out, side=side, scan=scan, field_class=field_class, imports=imports, name=name, size=size)


def classify(db, f):
    sc, b, imps = db["scan"].get(f), db["side"].get(f), db["imports"].get(f, {})
    if sc is None and b is None and not imps:
        return "clean", ""
    bad = []
    if sc:
        for off, (r, w) in sc["fields"].items():
            o = int(off)
            if db["field_class"](o) in ("console-cmd", "console-object"):
                if w and o not in INERT_WRITES:
                    bad.append(f"w{o:x}")
                if r and o not in INERT_READS:
                    bad.append(f"r{o:x}")
    foreign = {k: v for k, v in imps.items() if k not in PLT_OWNED}
    if foreign or bad:
        why = ",".join(sorted(bad)) + " | " + ",".join(f"{k.replace('sceAgc', '')}*{v}" for k, v in sorted(foreign.items()))
        return "console", why
    return ("clean" if sc is None and b is None else "inert"), ""


def walk(db, roots, through=()):
    seen, parent, stack = {}, {}, list(roots)
    while stack:
        f = stack.pop()
        if f in seen:
            continue
        seen[f] = classify(db, f)
        if seen[f][0] == "console" and f not in through:
            continue
        for g in db["out"].get(f, ()):
            if g not in seen:
                parent.setdefault(g, f)
                stack.append(g)
    return seen, parent


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--repo", default="D:/SkylineVice")
    ap.add_argument("--tsv")
    ap.add_argument("--through", default="", help="comma list of VAs walked through even when console (their console part is handled or proven unreachable)")
    ap.add_argument("roots", nargs="+")
    a = ap.parse_args()
    db = load(a.repo)
    through = {int(x, 16) for x in a.through.split(",") if x}
    seen, parent = walk(db, [int(r, 16) for r in a.roots], through)
    counts = collections.Counter(v[0] for v in seen.values())
    print(f"reached {len(seen)}: {dict(counts)}", file=sys.stderr)
    rows = []
    for f in sorted(f for f, v in seen.items() if v[0] == "console"):
        chain, g = [], f
        while g in parent and len(chain) < 6:
            g = parent[g]
            chain.append(f"{g:08X}")
        b = db["side"].get(f)
        mark = "through" if f in through else (b["side"] if b else "-")
        rows.append((f"{f:08X}", db["name"].get(f, ""), mark, str(db["size"].get(f, 0)), seen[f][1], ">".join(chain)))
    w = open(a.tsv, "w", encoding="utf-8", newline="\n") if a.tsv else sys.stdout
    w.write("va\tname\tside\tbytes\tconsole_access | imports\tcalled_through\n")
    for r in rows:
        w.write("\t".join(r) + "\n")


if __name__ == "__main__":
    main()
