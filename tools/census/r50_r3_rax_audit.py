"""r50-r3: byte/static audit of installer thunks that can return to title code
with a wrong RAX.  GPU-free; reads files only, never executes title bytes.

Inputs
  --stock    stock PE (retail.exe, sha f0936493...)
  --patched  output of tools/title-startup/installers/abi/attach_ps5_arena.py <stock> <patched>
  --elf      _decomp/ps5-retail/eboot.elf (only for the consumer scan; optional, the
             stock PE .elf0 section holds the same bytes at ELF+0x10000)
Output
  TSV (census/r50-rax-audit.tsv by default): one row per patched site whose stock
  instruction is a CALL, with
    elf_site, stock_call, callee, kind, consumer, exits, verdict
  kind     = stock-callee class: void (RAX dead after the call: no read of RAX/EAX/AX/AL
             before a write, following both edges of up to --depth branches) or value
             (a read is reachable) or canary (callee epilogue leaves the stack canary in
             RAX, see note below).
  exits    = per thunk exit path (jmp back into title code): replay (stock call executed
             inside the thunk), kept (result stored into the saved-RAX slot
             [r11+0x40] by keep_result), set (explicit RAX write after _RESTORE),
             skipped (RAX is the pre-call value), reject (UD2).
  verdict  = OK | BAD (value consumer reachable and some non-reject exit is 'skipped')
             | SENTINEL-ONLY (callee returns no value; deadbeefcafebabe is the guest
             stack canary left in RAX by the callee, not an uninitialised value).

Note (canary): guest functions compiled with -fstack-protector load the canary into RAX
for the epilogue compare ("mov rax,[r12]; cmp rax,[rbp-x]"), so a void callee returns
with RAX = 0xdeadbeefcafebabe.  The r49 witness 'R25W g6 ... rax=deadbeefcafebabe' at
0650CF7B is exactly that: 062E5710 is void, nothing reads RAX after the call.
"""

import argparse
import collections
import struct
import sys
from pathlib import Path

import capstone
from capstone import x86

SHIFT = 0x10000  # ELF VA -> PE RVA
RAX = {x86.X86_REG_RAX, x86.X86_REG_EAX, x86.X86_REG_AX, x86.X86_REG_AL, x86.X86_REG_AH}
# _SAVE (installers/prim/attach_ps5_txd_views.py) stores the pre-alignment spill pointer at
# [rsp+0x200]; keep_result reloads it into r11 and writes RAX/AL at +0x40 (saved RAX slot).
KEEP_PREFIX = bytes.fromhex("4c8b9c2400020000")
KEEP_STORE = (bytes.fromhex("49894340"), bytes.fromhex("41884340"), bytes.fromhex("41894340"))

md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
md.detail = True


class Pe:
    def __init__(self, path):
        self.b = Path(path).read_bytes()
        pe, = struct.unpack_from("<I", self.b, 0x3C)
        n, = struct.unpack_from("<H", self.b, pe + 6)
        osz, = struct.unpack_from("<H", self.b, pe + 20)
        self.secs = []
        for i in range(n):
            o = pe + 24 + osz + i * 40
            name = self.b[o:o + 8].rstrip(b"\0").decode()
            vs, va, rs, ro = struct.unpack_from("<IIII", self.b, o + 8)
            self.secs.append((name, va, vs, ro, rs))

    def sec(self, rva):
        for name, va, vs, ro, rs in self.secs:
            if va <= rva < va + max(vs, rs):
                return name, va, ro, rs
        return None

    def read(self, rva, n):
        s = self.sec(rva)
        if not s:
            return b""
        _, va, ro, rs = s
        off = rva - va
        if off >= rs:
            return b"\0" * n
        return self.b[ro + off:ro + min(off + n, rs)]

    def name(self, rva):
        s = self.sec(rva)
        return s[0] if s else "?"


def diff_runs(stock, patched, lo, hi, gap=8):
    """Patched byte runs inside [lo,hi) RVAs of .elf0 (file offset == RVA - 0xE... via sec)."""
    name, va, ro, rs = stock.sec(lo)
    a = stock.b[ro:ro + rs]
    b = patched.b[ro:ro + rs]
    runs = []
    st = prev = None
    chunk = 1 << 16
    for o in range(0, rs, chunk):
        if a[o:o + chunk] == b[o:o + chunk]:
            continue
        for j in range(o, min(o + chunk, rs)):
            if a[j] != b[j]:
                if st is None:
                    st = prev = j
                elif j - prev <= gap:
                    prev = j
                else:
                    runs.append((va + st, va + prev + 1))
                    st = prev = j
    if st is not None:
        runs.append((va + st, va + prev + 1))
    return runs


def rax_consumed(pe, rva, depth=3, budget=64, start_partial=False):
    """Classify what follows rva for RAX: "read" (full read before a full write),
    "read-partial" (read after only AL/AX was rewritten: the upper bits are the
    callee's), "ret" / "unknown" (weak: flows to the function's return or leaves the
    modelled window) or False (RAX is dead / fully rewritten first)."""
    seen = set()
    best = False
    rank = {False: 0, "unknown": 1, "ret": 2, "read-partial": 3, "read": 4}
    stack = [(rva, depth, budget, start_partial)]
    while stack:
        pc, d, bud, partial = stack.pop()
        if (pc, d, partial) in seen:
            continue
        seen.add((pc, d, partial))
        res = False
        skip_until = 0
        insns = list(md.disasm(pe.read(pc, 256), pc))
        for idx, ins in enumerate(insns):
            if ins.address < skip_until:
                continue
            if bytes(ins.bytes) == b"\x50":
                # "push rax ... pop rax" with straight-line code between is a spill, not a use
                for later in insns[idx + 1:idx + 14]:
                    if bytes(later.bytes) == b"\x58":
                        skip_until = later.address + later.size
                        break
                    if x86.X86_GRP_JUMP in later.groups or x86.X86_GRP_CALL in later.groups or \
                            x86.X86_GRP_RET in later.groups:
                        break
                if skip_until > ins.address:
                    continue
            bud -= 1
            if bud < 0:
                res = "unknown"
                break
            r, w = ins.regs_access()
            op0 = ins.operands[0] if ins.operands else None
            dest = op0.reg if op0 is not None and op0.type == x86.X86_OP_REG else None
            if ins.mnemonic in ("xor", "sub") and len(ins.operands) == 2 and \
                    ins.operands[1].type == x86.X86_OP_REG and dest == ins.operands[1].reg and dest in RAX:
                break
            wide_reads = RAX.intersection(r) - {x86.X86_REG_AL}
            if partial:
                reads = bool(wide_reads)
            else:
                reads = bool(RAX.intersection(r))
            # "mov eax/rax, <not rax>" reads nothing of RAX
            if reads and ins.mnemonic.startswith("mov") and dest in (x86.X86_REG_RAX, x86.X86_REG_EAX) \
                    and not (RAX.intersection(r) - {dest}) and not _mem_uses_rax(ins):
                reads = False
            if reads:
                res = "read-partial" if partial else "read"
                break
            if dest in (x86.X86_REG_RAX, x86.X86_REG_EAX) and RAX.intersection(w):
                break
            if dest in (x86.X86_REG_AL, x86.X86_REG_AX) and RAX.intersection(w):
                partial = True
            g = set(ins.groups)
            if x86.X86_GRP_RET in g:
                res = "ret"
                break
            if x86.X86_GRP_CALL in g:
                break
            if x86.X86_GRP_JUMP in g:
                if op0.type == x86.X86_OP_IMM and d > 0:
                    stack.append((op0.imm, d - 1, bud, partial))
                    if ins.mnemonic != "jmp":
                        stack.append((ins.address + ins.size, d - 1, bud, partial))
                    break
                res = "unknown"
                break
        if rank[res] > rank[best]:
            best = res
    return best


def _mem_uses_rax(ins):
    for o in ins.operands:
        if o.type == x86.X86_OP_MEM and (o.mem.base in RAX or o.mem.index in RAX):
            return True
    return False


# --------------------------------------------------------------------------- thunks
XMM0 = {x86.X86_REG_XMM0, x86.X86_REG_YMM0, x86.X86_REG_ZMM0}
REGS = {"rax": RAX}


def import_names(pe):
    """IAT RVA -> export name for skylinevice_arena.dll (and others)."""
    base, = struct.unpack_from("<I", pe.b, 0x3C)
    imp, _ = struct.unpack_from("<II", pe.b, base + 24 + 120)
    out = {}
    o = imp
    while True:
        ot, _, _, nm, ft = struct.unpack("<IIIII", pe.read(o, 20))
        if not nm:
            break
        k = 0
        while True:
            ent, = struct.unpack("<Q", pe.read((ot or ft) + 8 * k, 8))
            if not ent:
                break
            if not ent >> 63:
                out[ft + 8 * k] = pe.read(ent + 2, 96).split(b"\0")[0].decode()
            k += 1
        o += 20
    return out


SLOT = None


def _brace_body(t, i):
    j = t.find("{", i)
    if j < 0:
        return ""
    k, depth = j + 1, 1
    while k < len(t) and depth:
        depth += (t[k] == "{") - (t[k] == "}")
        k += 1
    return t[j:k]


def rust_exports(root, max_depth=5):
    """export name -> (return type, rax_writer): rax_writer is the transitive call path
    (by identifier tokens, <= max_depth fns deep) to code that writes a saved-RAX slot
    (set_rax / frame::RAX / F_RAX / SPILL_RAX / spill.add(0x40/8)), else ''."""
    import re
    slot = re.compile(r"\bset_rax\b|\bframe::RAX\b|\bF_RAX\b|\bSPILL_RAX\b|\bset_result\b|"
                      r"\.add\(\s*0x40\s*/\s*8\s*\)|\bRAX\b")
    fnre = re.compile(r"\bfn\s+(\w+)\s*[<(]")
    bodies = collections.defaultdict(list)   # fn name -> [body]
    sig_ret = {}
    for p in sorted((root / "crates").rglob("*.rs")):
        t = p.read_text(encoding="utf-8", errors="ignore")
        for m in fnre.finditer(t):
            i, depth = t.find("(", m.start()), 0
            while i < len(t):
                depth += (t[i] == "(") - (t[i] == ")")
                i += 1
                if depth == 0:
                    break
            tail = t[i:i + 160].lstrip()
            r = re.match(r"->\s*([^\{;]+?)\s*(?:\{|where|;)", tail)
            body = _brace_body(t, i) if not t[i:i + 160].lstrip().startswith(";") else ""
            bodies[m.group(1)].append(body)
            pre = t[max(0, m.start() - 40):m.start()]
            if "sysv64" in pre and m.group(1).startswith(("skylinevice_", "sv_")):
                sig_ret.setdefault(m.group(1), r.group(1).strip() if r else "()")
    tok = re.compile(r"\b([A-Za-z_]\w*)\s*(?:::<[^>]*>)?\s*\(")
    out = {}
    for name, ret in sig_ret.items():
        found = ""
        frontier = [(name, name)]
        seen = {name}
        for _ in range(max_depth):
            nxt = []
            for fn, path in frontier:
                for body in bodies.get(fn, []):
                    if slot.search(body):
                        found = path
                        break
                    for m in tok.finditer(body):
                        n = m.group(1)
                        if n in bodies and n not in seen:
                            seen.add(n)
                            nxt.append((n, path + ">" + n))
                if found:
                    break
            if found or not nxt:
                break
            frontier = nxt
        out[name] = (ret, found)
    return out


ARGREGS = {x86.X86_REG_RDI, x86.X86_REG_RSI, x86.X86_REG_RDX, x86.X86_REG_RCX, x86.X86_REG_R8, x86.X86_REG_R9}


class Thunk:
    """Path walk over a fragment: every exit with the provenance of RAX on that path.

    states: pre (not yet restored), stored/stored-byte (keep_result wrote the saved RAX
    slot), then after `pop rax` of _RESTORE: skipped (pre-call RAX comes back), kept,
    kept-byte; after a post-restore write: set; after a post-restore call: replay.
    Each exit also carries the export names called on the path and whether the spill
    pointer (frame) was passed to one of them (the export may rewrite the saved RAX)."""

    def __init__(self, pe, entry, names, callee_target=None, limit=6000):
        self.pe, self.entry, self.names, self.limit = pe, entry, names, limit
        self.callee_target = callee_target
        self.exits = []   # (kind, target, rax_state, calls, frame_passed)
        self.notes = set()
        self.walk()

    def walk(self):
        pe = self.pe
        fsec = pe.name(self.entry)
        # Some thunks execute the stock call themselves *before* _SAVE (lea rsp,[rsp-0x80]),
        # then hook the result: RAX is already the stock value on entry.
        pre = "pre"
        pc0 = self.entry
        for _ in range(8):
            ins0 = next(md.disasm(pe.read(pc0, 16), pc0), None)
            if ins0 is None or bytes(ins0.bytes) == bytes.fromhex("488d642480"):
                break
            if ins0.mnemonic == "call":
                pre = "replay"
            pc0 += ins0.size
        work = [(self.entry, (pre, False, (), False))]
        seen = set()
        steps = 0
        while work:
            pc, st = work.pop()
            if (pc, st) in seen:
                continue
            seen.add((pc, st))
            rax, restored, calls, fp = st
            while True:
                steps += 1
                if steps > self.limit:
                    self.notes.add("limit")
                    return

                def exit_(kind, target=0):
                    self.exits.append((kind, target, rax, calls, fp, pc))

                ins = next(md.disasm(pe.read(pc, 16), pc), None)
                if ins is None:
                    exit_("undecodable", pc)
                    break
                b = bytes(ins.bytes)
                nxt = pc + ins.size
                if ins.mnemonic == "ud2":
                    exit_("reject", pc)
                    break
                if b == b"\x58":  # pop rax: _RESTORE's rax slot
                    restored = True
                    rax = {"stored": "kept", "stored-byte": "kept-byte", "replay": "replay"}.get(rax, "skipped")
                    pc = nxt
                    continue
                ops = ins.operands
                if ins.mnemonic == "mov" and len(ops) == 2:
                    if ops[0].type == x86.X86_OP_MEM and ops[0].mem.base == x86.X86_REG_R11 and \
                            ops[0].mem.disp == 0x40 and ops[1].type == x86.X86_OP_REG:
                        # any source register: the stock load/result is written into the
                        # saved-RAX slot, which _RESTORE pops back into RAX
                        rax = "stored-byte" if ops[0].size == 1 else "stored"
                    elif ops[0].type == x86.X86_OP_REG and ops[0].reg in ARGREGS and not restored:
                        if (ops[1].type == x86.X86_OP_MEM and ops[1].mem.base == x86.X86_REG_RSP and
                                ops[1].mem.disp == 0x200) or (ops[1].type == x86.X86_OP_REG and ops[1].reg == x86.X86_REG_R11):
                            fp = True
                if ins.mnemonic == "lea" and len(ops) == 2 and ops[0].type == x86.X86_OP_REG and \
                        ops[0].reg in ARGREGS and not restored and ops[1].type == x86.X86_OP_MEM and \
                        ops[1].mem.base == x86.X86_REG_RSP:
                    fp = True  # raw stack/frame address handed to the export
                if ins.mnemonic == "call":
                    if restored:
                        rax = "replay"
                    elif ops[0].type == x86.X86_OP_MEM and ops[0].mem.base == x86.X86_REG_RIP:
                        iat = ins.address + ins.size + ops[0].mem.disp
                        calls = calls + (self.names.get(iat, f"iat{iat:#x}"),)
                    pc = nxt
                    continue
                if ins.mnemonic == "jmp" and ops[0].type == x86.X86_OP_IMM:
                    tgt = ops[0].imm
                    if pe.name(tgt) == fsec:
                        pc = tgt
                        continue
                    exit_("jmp", tgt)
                    break
                if ins.mnemonic == "jmp":
                    exit_("jmp-indirect")
                    break
                if ins.mnemonic == "ret":
                    exit_("ret")
                    break
                if x86.X86_GRP_JUMP in ins.groups and ops[0].type == x86.X86_OP_IMM:
                    tgt = ops[0].imm
                    if pe.name(tgt) == fsec:
                        work.append((tgt, (rax, restored, calls, fp)))
                    else:
                        exit_("jcc-out", tgt)
                    pc = nxt
                    continue
                if restored:
                    r, w = ins.regs_access()
                    if ops and ops[0].type == x86.X86_OP_REG and ops[0].reg in (x86.X86_REG_RAX, x86.X86_REG_EAX) \
                            and RAX.intersection(w):
                        rax = "set"
                    elif ops and ops[0].type == x86.X86_OP_REG and ops[0].reg in (x86.X86_REG_AL, x86.X86_REG_AX) \
                            and RAX.intersection(w) and rax in ("skipped", "set-byte"):
                        rax = "set-byte"
                pc = nxt


def export_result_uses(pe, names, rets):
    """Second audit: every `call [iat export]` in the appended thunk code and how the thunk
    reads the result before the next control transfer.  A unit-returning Rust export leaves
    garbage in RAX; a bool/u8 export defines only AL; a u32 export defines only EAX."""
    wide = {"al": {x86.X86_REG_AL}, "ax": {x86.X86_REG_AX},
            "eax": {x86.X86_REG_EAX}, "rax": {x86.X86_REG_RAX}}
    rows = []
    for name, va, vs, ro, rs in pe.secs:
        if name not in (".svtext", ".svboot"):
            continue
        data = pe.b[ro:ro + rs]
        pos = 0
        while pos < len(data):
            ins = next(md.disasm(data[pos:pos + 16], va + pos), None)
            if ins is None:
                pos += 1
                continue
            pos += ins.size
            if ins.mnemonic != "call" or not ins.operands or ins.operands[0].type != x86.X86_OP_MEM \
                    or ins.operands[0].mem.base != x86.X86_REG_RIP:
                continue
            iat = ins.address + ins.size + ins.operands[0].mem.disp
            export = names.get(iat)
            if not export or not export.startswith(("skylinevice_", "sv_")):
                continue
            ret = rets.get(export, (None, ""))[0]
            use, width = "none", ""
            look = md.disasm(data[pos:pos + 64], va + pos)
            for n, nxt in enumerate(look):
                if n >= 6 or x86.X86_GRP_CALL in nxt.groups or x86.X86_GRP_RET in nxt.groups or nxt.mnemonic == "jmp":
                    break
                r_, w_ = nxt.regs_access()
                rd = set(r_)
                hit = [k for k, v in wide.items() if rd & v]
                if hit and not (nxt.mnemonic == "mov" and nxt.operands[0].type == x86.X86_OP_MEM and False):
                    use, width = "read", hit[0] if "rax" not in hit else "rax"
                    break
                if RAX & set(w_) and nxt.operands and nxt.operands[0].type == x86.X86_OP_REG and \
                        nxt.operands[0].reg in (x86.X86_REG_RAX, x86.X86_REG_EAX):
                    break
            verdict = "OK"
            if use == "read":
                if ret is None:
                    verdict = "UNKNOWN-RET"
                elif ret == "()":
                    verdict = "BAD-unit-result-read"
                elif ret in ("bool", "u8", "i8") and width in ("eax", "rax"):
                    verdict = "BAD-wide-read-of-byte-result"
                elif ret in ("u16", "i16") and width in ("eax", "rax"):
                    verdict = "BAD-wide-read-of-word-result"
                elif ret in ("u32", "i32", "f32") and width == "rax":
                    verdict = "REVIEW-rax-read-of-dword-result"
            rows.append((ins.address, export, ret or "?", use, width, verdict))
    return rows


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--stock", default="D:/SkylineVice/target/ps5-boot-current/retail.exe")
    ap.add_argument("--patched", required=True)
    ap.add_argument("--out", default="census/r50-rax-audit.tsv")
    ap.add_argument("--root", default=str(Path(__file__).resolve().parents[2]))
    ap.add_argument("--depth", type=int, default=3)
    a = ap.parse_args()
    root = Path(a.root)
    stock, patched = Pe(a.stock), Pe(a.patched)
    names = import_names(patched)
    rets = rust_exports(root)
    elf0 = next(s for s in stock.secs if s[0] == ".elf0")
    runs = diff_runs(stock, patched, elf0[1], elf0[1] + elf0[4])
    rows = []
    stats = collections.Counter()
    for lo, hi in runs:
        stats["runs"] += 1
        pb = patched.read(lo, 16)
        sb = stock.read(lo, 32)
        first = pb[0]
        if first != 0xE9:
            rows.append((lo, "patch-" + hex(first), "", "", "", "", "", "NOT-JMP-THUNK"))
            stats["not-jmp"] += 1
            continue
        tgt = lo + 5 + struct.unpack_from("<i", pb, 1)[0]
        sec = patched.name(tgt)
        if sec == ".elf0":
            stats["jmp-into-elf0"] += 1
            continue
        # stock span = whole instructions covering the run (>=5 bytes)
        span_all = list(md.disasm(sb, lo))
        span, wrote, called = [], {k: False for k in REGS}, None
        end = lo
        need = max(5, hi - lo)
        for ins in md.disasm(sb, lo):
            span.append(ins)
            end = ins.address + ins.size
            r, w = ins.regs_access()
            for k, rs in REGS.items():
                if rs.intersection(w):
                    wrote[k] = True
            if x86.X86_GRP_CALL in ins.groups:
                called = ins
                wrote["rax"] = wrote["xmm0"] = True
            if end - lo >= need:
                break
        callee_target = None
        if called is not None and called.mnemonic == "call" and called.operands[0].type == x86.X86_OP_IMM:
            callee_target = called.operands[0].imm
        th = Thunk(patched, tgt, names, callee_target)
        stat_exit = collections.Counter()
        bad, review = [], []
        for kind, target, state, calls, fp, xpc in th.exits:
            if kind == "reject":
                continue
            # Which stock instructions did this exit actually skip?  Up to the resume
            # point when it lands inside the stock span window, else the whole span.
            wrote_here = wrote["rax"]
            if kind in ("jmp", "jcc-out") and lo < target <= lo + 40 and patched.name(target) == ".elf0":
                wrote_here = False
                for ins in span_all:
                    if ins.address >= target:
                        break
                    r_, w_ = ins.regs_access()
                    if RAX.intersection(w_) or x86.X86_GRP_CALL in ins.groups:
                        wrote_here = True
            if not wrote_here:
                continue
            if kind in ("jmp", "jcc-out") and callee_target is not None and target == callee_target:
                state = "replay"
            stat_exit[f"rax:{state}"] += 1
            if state not in ("skipped", "kept-byte", "set-byte"):
                continue
            dest = target if kind in ("jmp", "jcc-out") and patched.name(target) == ".elf0" else None
            if dest is None:
                review.append(f"{state}->{kind}")
                continue
            c = rax_consumed(stock, dest, a.depth, start_partial=state in ("kept-byte", "set-byte"))
            if not c:
                continue
            label = f"{state}:{c}->{dest - SHIFT:#x}@{xpc:#x}"
            writers = [(n, rets.get(n)) for n in calls if n in rets]
            if fp and any(r and r[1] for _, r in writers):
                stat_exit["rax:frame-rax(rust writes slot)"] += 1
                continue
            if c == "read" and state == "skipped":
                bad.append(label + (" frame-passed" if fp else "") + ":" + ",".join(calls))
            else:
                review.append(label)
        callee = ""
        if called is not None:
            op = called.operands[0]
            callee = f"{called.address - SHIFT:#x} {called.mnemonic} {called.op_str}"
        verdict = "BAD" if bad else ("REVIEW" if review else "OK")
        rows.append((lo, callee or ";".join(i.mnemonic for i in span[:3]), "".join(
            f"{k}={v} " for k, v in sorted(stat_exit.items())), sec, ";".join(bad), ";".join(review),
            ",".join(sorted(th.notes)), verdict))
        stats[verdict] += 1
    out = Path(a.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    with out.open("w", encoding="utf-8") as f:
        f.write("elf_site\tstock\texit_states\tthunk_sec\tbad_exits\treview_exits\tnotes\tverdict\n")
        for r in rows:
            f.write(f"{r[0] - SHIFT:#010x}\t" + "\t".join(str(x) for x in r[1:]) + "\n")
    print(dict(stats))
    uses = export_result_uses(patched, names, rets)
    ucount = collections.Counter(u[5] for u in uses)
    uout = out.with_name(out.stem.replace("audit", "export-uses") + ".tsv")
    with uout.open("w", encoding="utf-8") as f:
        f.write("thunk_rva\texport\trust_ret\tuse\twidth\tverdict\n")
        for u in uses:
            f.write(f"{u[0]:#x}\t" + "\t".join(u[1:]) + "\n")
    print("export result uses:", dict(ucount))
    return 1 if stats["BAD"] or any(v.startswith("BAD") for v in ucount) else 0


def xmm_consumed(pe, rva, depth):
    seen = set()
    stack = [(rva, depth)]
    while stack:
        pc, d = stack.pop()
        if (pc, d) in seen:
            continue
        seen.add((pc, d))
        for n, ins in enumerate(md.disasm(pe.read(pc, 256), pc)):
            if n > 48:
                break
            r, w = ins.regs_access()
            if XMM0.intersection(r):
                return "read"
            if XMM0.intersection(w) and ins.operands and ins.operands[0].type == x86.X86_OP_REG and ins.operands[0].reg in XMM0:
                break
            g = set(ins.groups)
            if x86.X86_GRP_CALL in g:
                break
            if x86.X86_GRP_RET in g:
                return "ret"
            if x86.X86_GRP_JUMP in g:
                if ins.operands[0].type == x86.X86_OP_IMM and d > 0:
                    stack.append((ins.operands[0].imm, d - 1))
                    if ins.mnemonic != "jmp":
                        stack.append((ins.address + ins.size, d - 1))
                    break
                return "unknown"
    return False


if __name__ == "__main__":
    sys.exit(main())
