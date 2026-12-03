"""Ordered static walk for the post-group map (run under idat on a PRIVATE copy of retail.i64).

    idat -A -S"ps5_postgroup_dfs.py <workdir> <census-dir>" private-copy.i64

Reads <workdir>/dfs_cfg.json {roots:[[name, entry, min_site, max_site]], skip:[func], maxdepth}.
Depth-first over direct calls and inter-function tail jumps in call-site address order (an
approximation of execution order, not a CFG schedule); indirect sites are followed only when
indirect-candidates.tsv has 1..2 high/medium candidates. A function is visited once per
(function, site window). Writes <workdir>/dfs_order.tsv; '#IND' rows are unresolved indirect
sites, '#EXT' import/outside targets, '#SKIP' functions deliberately not entered.
"""

import idaapi, idc, idautils, ida_funcs, ida_auto, ida_bytes, ida_nalt, json, csv, sys, collections
ida_auto.auto_wait()
W = idc.ARGV[1].rstrip("/\\") + "/"   # work dir holding dfs_cfg.json; dfs_order.tsv is written there
CEN = idc.ARGV[2].rstrip("/\\") + "/"   # target/census
cfg = json.load(open(W + "dfs_cfg.json"))
ROOTS = cfg["roots"]      # list of [name, entry_ea, min_site_ea or 0, max_site_ea or 0]
MAXDEPTH = cfg.get("maxdepth", 40)
# CHA resolved indirect sites (single or few high/medium)
CHA = {}
for r in csv.DictReader(open(CEN + "indirect-candidates.tsv", encoding="utf-8", errors="replace"), delimiter="\t"):
    cands = [c for c in r["candidates"].split(";") if c and not c.startswith("+")]
    n = int(r["n_candidates"] or 0)
    if 1 <= n <= 2 and r["confidence"] in ("high", "medium") and len(cands) == n:
        CHA[int(r["site"], 16)] = (cands, r["confidence"], r["method"])
EXTRA = {int(k, 16): [int(x, 16) for x in v] for k, v in cfg.get("extra_edges", {}).items()}
out = open(W + "dfs_order.tsv", "w", encoding="utf-8")
out.write("seq\troot\tdepth\tfunc\tname\tparent\tcallsite\tkind\tconf\n")
visited = {}
seq = [0]
def fstart(ea):
    f = ida_funcs.get_func(ea)
    return f.start_ea if f else None
def sites(f, lo, hi):
    """call/jmp-out sites of function f incl. chunks, address order"""
    res = []
    fe = ida_funcs.get_func(f)
    if not fe: return res
    it = ida_funcs.func_tail_iterator_t(fe)
    ok = it.main()
    ranges = []
    while ok:
        c = it.chunk(); ranges.append((c.start_ea, c.end_ea)); ok = it.next()
    for (a, b) in ranges:
        for h in idautils.Heads(a, b):
            m = idc.print_insn_mnem(h)
            if m not in ("call", "jmp"): continue
            if lo and h < lo: continue
            if hi and h >= hi: continue
            ot = idc.get_operand_type(h, 0)
            if ot in (idc.o_near, idc.o_far):
                t = idc.get_operand_value(h, 0)
                if m == "jmp" and fstart(t) == f: continue
                res.append((h, t, "tail" if m == "jmp" else "call", "direct"))
            else:
                if h in CHA:
                    for c in CHA[h][0]:
                        res.append((h, int(c, 16), ("tail-ind" if m == "jmp" else "call-ind"), "cha-" + CHA[h][1]))
                else:
                    if m == "call":
                        res.append((h, 0, "indirect", idc.print_operand(h, 0)))
    res.sort(key=lambda x: x[0])
    return res
SKIP = set(int(x,16) for x in cfg.get("skip", []))
def walk(root, f, depth, parent, site, kind, conf, lo, hi):
    key = (f, lo, hi)
    if depth > MAXDEPTH or key in visited: return
    if f in SKIP and depth > 0:
        out.write("#SKIP\t%s\t%d\t%08X\t%s\t%08X\t%08X\t%s\t%s\n" % (root, depth, f, idc.get_func_name(f), parent or 0, site or 0, kind, conf)); return
    visited[key] = seq[0]
    out.write("%d\t%s\t%d\t%08X\t%s\t%08X\t%08X\t%s\t%s\n" % (seq[0], root, depth, f, idc.get_func_name(f), parent or 0, site or 0, kind, conf))
    seq[0] += 1
    for (h, t, k, c) in sites(f, lo, hi):
        if t == 0:
            out.write("#IND\t%s\t%d\t%08X\t%s\t%08X\t%08X\t%s\t%s\n" % (root, depth, f, idc.get_func_name(f), f, h, k, c))
            continue
        tf = fstart(t)
        if tf is None or tf != t: 
            # import/plt or outside function: record as boundary
            out.write("#EXT\t%s\t%d\t%08X\t%s\t%08X\t%08X\t%s\t%s\n" % (root, depth + 1, t, idc.get_name(t), f, h, k, c))
            continue
        walk(root, t, depth + 1, f, h, k, c, 0, 0)
    for t in EXTRA.get(f, []):
        walk(root, t, depth + 1, f, 0, "registered", "static-registration", 0, 0)
for (name, ea, lo, hi) in ROOTS:
    ea = int(ea, 16) if isinstance(ea, str) else ea
    lo = int(lo, 16) if isinstance(lo, str) else lo
    hi = int(hi, 16) if isinstance(hi, str) else hi
    walk(name, ea, 0, 0, 0, "root", "-", lo, hi)
    # root restricted sites only apply to the root function
out.close()
idc.qexit(0)
