"""r44 k1: offline decode-span sweep over extracted sgaProg stages (CPU only, no lowering).

Mirrors crates/sv-shader/src/decode.rs `decode_program_general` (classify + extra_words + optab/optab_ext lookup) and
cfg.rs reachability, so the first decode stop of every stage can be attributed to an exact (encoding, opcode) gap
or to a real control-flow property. The reference opcode table is AMD's machine-readable RDNA2 ISA as reduced in
external/AnyPS5/tools/rdna2_isa_forms.txt (MIT); it is read for identification only.

usage: py -3.12 -B decode_sweep.py --manifest M --report R --src crates/sv-shader/src --forms F --out DIR
"""
import argparse
import collections
import csv
import os
import re
import struct


def load_tab(path):
    pat = re.compile(r'\(Enc::(\w+),\s*(0x[0-9a-fA-F]+|\d+),\s*"(\w+)"\)')
    return {(m[0], int(m[1], 0)): m[2] for m in pat.findall(open(path, encoding="utf-8").read())}


def load_forms(path):
    """(Enc name used by decode.rs, opcode) -> set of lowercase names."""
    out = collections.defaultdict(set)
    for line in open(path, encoding="utf-8"):
        if line.startswith("#") or not line.strip():
            continue
        name, enc, form, op = line.split()[:4]
        op = int(op)
        if form == "base":
            e = enc
        elif form == "vop3":
            e = "VOP3"
        else:
            continue  # dpp/sdwa forms share the base opcode
        out[(e, op)].add(name.lower())
    return out


def extra(w0, w1, enc, op):
    s0 = w0 & 0x1FF
    if enc == "SOP1":
        return int(w0 & 0xFF == 255)
    if enc in ("SOPC", "SOP2"):
        return int(w0 & 0xFF == 255 or (w0 >> 8) & 0xFF == 255)
    if enc == "SOPK":
        return int(op == 0x14)
    if enc in ("VOP1", "VOPC"):
        return int(s0 in (255, 250, 249, 233, 234))
    if enc == "VOP2":
        return int(s0 in (255, 250, 249, 233, 234)) + int(op in (0x20, 0x21, 0x2C, 0x2D, 0x37, 0x38))  # madmk/madak, fmamk/fmaak f32, fmamk/fmaak f16
    if enc in ("VOP3", "VOP3P"):
        return int(any((w1 >> (9 * k)) & 0x1FF == 255 for k in range(3)))
    if enc == "MIMG":
        return (w0 >> 1) & 3
    return 0


def classify(w, w1):
    t9 = w >> 23
    if t9 == 0x17D:
        e, op = "SOP1", (w >> 8) & 0xFF
    elif t9 == 0x17E:
        e, op = "SOPC", (w >> 16) & 0x7F
    elif t9 == 0x17F:
        e, op = "SOPP", (w >> 16) & 0x7F
    elif w >> 28 == 0xB:
        e, op = "SOPK", (w >> 23) & 0x1F
    elif w >> 30 == 2:
        e, op = "SOP2", (w >> 23) & 0x7F
    elif w >> 31 == 0:
        if w >> 25 == 0x3F:
            e, op = "VOP1", (w >> 9) & 0xFF
        elif w >> 25 == 0x3E:
            e, op = "VOPC", (w >> 17) & 0xFF
        else:
            e, op = "VOP2", (w >> 25) & 0x3F
    else:
        m = {
            0x35: ("VOP3", (w >> 16) & 0x3FF),
            0x33: ("VOP3P", (w >> 16) & 0x7F),
            0x3D: ("SMEM", (w >> 18) & 0xFF),
            0x38: ("MUBUF", (w >> 18) & 0x7F),
            0x3A: ("MTBUF", (w >> 16) & 7),
            0x3C: ("MIMG", ((w >> 18) & 0x7F) | ((w & 1) << 7)),
            0x36: ("DS", (w >> 18) & 0xFF),
            0x37: ("FLAT", (w >> 18) & 0x7F),
            0x3E: ("EXP", 0),
            0x32: ("VINTRP", (w >> 16) & 3),
        }.get(w >> 26)
        if not m:
            return None
        e, op = m
    base = 2 if e in ("SMEM", "MUBUF", "MTBUF", "MIMG", "DS", "FLAT", "EXP", "VOP3", "VOP3P") else 1
    return e, op, base + extra(w, w1, e, op)


def code_of(path):
    b = open(path, "rb").read()
    hl, cl = struct.unpack_from("<II", b, 8)
    return b[16 + hl:16 + hl + cl]


def sweep(code, table):
    W = struct.unpack("<%dI" % (len(code) // 4), code[: len(code) // 4 * 4])
    at, ins = 0, []
    while at < len(W):
        w0 = W[at]
        w1 = W[at + 1] if at + 1 < len(W) else 0
        c = classify(w0, w1)
        if not c:
            return ins, at, ("noenc", None, w0)
        e, op, nw = c
        if e == "MUBUF":
            op = (w0 >> 18) & 0xFF
        if e == "MTBUF":
            op |= ((w1 >> 21) & 1) << 3
        n = table.get((e, op))
        if not n:
            return ins, at, (e, op, w0)
        if at + nw > len(W):
            return ins, at, ("trunc", None, w0)
        ins.append((at * 4, e, op, n, W[at:at + nw]))
        at += nw
    return ins, at, None


def target(pc, w0):
    s = w0 & 0xFFFF
    if s & 0x8000:
        s -= 0x10000
    return pc + 4 + 4 * s


def reach(ins):
    """cfg.rs reachability: returns (None, last_pc) or (error string, pc)."""
    idx = {x[0]: k for k, x in enumerate(ins)}
    seen = set()
    work = [0]
    while work:
        i = work.pop()
        if i in seen:
            continue
        seen.add(i)
        pc, e, op, n, w = ins[i]
        if e == "SOP1" and n == "s_swappc_b64" and (w[0] >> 16) & 0x7F == 125:
            return "indirect jump s_swappc_b64 null at %#x" % pc, pc
        if e == "SOPP" and (n == "s_branch" or (n.startswith("s_cbranch") and not n.startswith("s_cbranch_cdbg"))):
            t = target(pc, w[0])
            if t not in idx:
                return "branch target %#x at %#x is not an instruction" % (t, pc), pc
            work.append(idx[t])
            if n == "s_branch":
                continue
        if e == "SOPP" and n in ("s_endpgm", "s_trap"):
            continue
        if e == "SOP1" and n == "s_setpc_b64":
            continue
        if i + 1 >= len(ins):
            return "reachable code falls off the decoded span after %#x (%s)" % (pc, n), pc
        work.append(i + 1)
    return None, None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--manifest", required=True)
    ap.add_argument("--report", required=True)
    ap.add_argument("--src", required=True)
    ap.add_argument("--forms", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--all", action="store_true", help="sweep every manifest stage, not only CFG refusals")
    a = ap.parse_args()
    table = dict(load_tab(os.path.join(a.src, "optab_ext.inc")))
    table.update(load_tab(os.path.join(a.src, "optab.inc")))
    forms = load_forms(a.forms)
    ind = os.path.dirname(a.manifest)
    man = {r["key"]: r for r in csv.DictReader(open(a.manifest, encoding="utf-8"), delimiter="\t")}
    rep = {r["key"]: r for r in csv.DictReader(open(a.report, encoding="utf-8"), delimiter="\t")}
    keys = [k for k in man if a.all or ("is not an instruction" in rep.get(k, {}).get("lower", "")
                                         or "falls off the decoded span" in rep.get(k, {}).get("lower", ""))]
    os.makedirs(a.out, exist_ok=True)
    gaps = collections.defaultdict(list)
    res = collections.Counter()
    with open(os.path.join(a.out, "sweep.tsv"), "w", encoding="utf-8", newline="") as f:
        wr = csv.writer(f, delimiter="\t", lineterminator="\n")
        wr.writerow(["key", "stage", "program", "code_len", "stop_pc", "stop", "ref_name", "cfg"])
        for k in keys:
            m = man[k]
            code = code_of(os.path.join(ind, m["blob"]))
            ins, at, stop = sweep(code, table)
            err, epc = reach(ins) if ins else ("empty", 0)
            refn = ""
            if stop and stop[0] not in ("noenc", "trunc"):
                refn = "/".join(sorted(forms.get((stop[0], stop[1]), {"?"})))
            # A stop is a decode gap only when the reachable walk runs into it.
            gap = err is not None and stop is not None
            if gap and not err.startswith("indirect") and stop[0] not in ("noenc", "trunc"):
                gaps[(stop[0], stop[1], refn)].append((m["family"] + "-" + m["ordinal"], at * 4, stop[2]))
            cls = "ok" if err is None else ("gap" if gap and not err.startswith("indirect") else "cfg")
            res[cls] += 1
            wr.writerow([k, m["family"] + "-" + m["ordinal"], m["program"], len(code), hex(at * 4),
                         "" if not stop else "%s:%s:%08x" % (stop[0], stop[1], stop[2] or 0), refn,
                         err or "ok"])
    with open(os.path.join(a.out, "gaps.tsv"), "w", encoding="utf-8", newline="") as f:
        wr = csv.writer(f, delimiter="\t", lineterminator="\n")
        wr.writerow(["enc", "op", "ref_name", "stages", "first_stage", "first_pc", "first_word"])
        for (e, op, n), v in sorted(gaps.items(), key=lambda kv: -len(kv[1])):
            wr.writerow([e, hex(op), n, len(v), v[0][0], hex(v[0][1]), "%08x" % v[0][2]])
    print(dict(res), "distinct gaps", len(gaps))


if __name__ == "__main__":
    main()
