"""r425: block cuts of UpdateTerrainVirtualTextureState 0354A0F0 (W / W tail / F / A / P+C / I+E).

Checks on the combined attach of the baseline PE (independent ELF literals):
1. ELF and baseline-PE bytes of the six windows and of the rejoin instructions are stock; no window
   is a converter TLS shim (the baseline already differs from the ELF exactly at those); no rel32
   call/jmp/jcc and no rel8 branch in the ELF enters a window past its first byte.
2. RunTerrainWarmup 03745390 is called only at 0354A300 and sub_6445EB0 only at 0354A323 (jmp) and
   0354B0D2 (inside F): both bodies, and the legacy row-181 arms inside them, are unreachable.
   Every legacy arm inside 0354A0F0 lies inside a cut block (between its entry and rejoin).
3. The staged PE holds `call/jmp thunk` (+ NOPs) at each window; every thunk decodes to the
   documented instruction sequence with the right IAT slot and continuation targets.
4. Unicorn runs each window -> thunk with stub exports for status 0 and 2: export sees rdi = image
   (rsi = [C36B91C] for P+C), rsp 8 mod 16 at every callee entry; status 0 reaches the documented
   continuation (A: 0354B59E with eax = count when count != 0, else 0354D2F4; I: rbx = [A3E9FA8],
   01208090 called with rdi = [TLS-28h], esi = 36h) with callee-saved registers intact; status 2
   stops at the thunk's ud2.

usage: py -3.12 tools/title-startup/tests/sched/test_ps5_terrain_vt_cut.py [--stock-pe PE] [--elf ELF]
       [--staged PE] [--attach-arg ARG ...]
"""

import argparse
import os
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "tools/title-startup/installers").is_dir())
sys.path.insert(0, str(ROOT / "tools/title-startup/tests/post"))
sys.path.insert(0, str(ROOT / "tools/title-startup/tests/sched"))
from test_ps5_decoration_scene_lists_cut import elf_bytes, import_slot, pe_bytes  # noqa: E402
from test_ps5_renderer_context_cuts import callers, exec_segments  # noqa: E402

PE = 0x10000
# site -> (stock bytes, export or None, kind)
SITES = {
    0x0354A300: ("e88bb01f00", b"skylinevice_terrain_vt_warmup", "call"),
    0x0354A323: ("e988bbef02", b"skylinevice_terrain_vt_clear_feedback", "tail"),
    0x0354A3AF: ("48833d09f9e90600", b"skylinevice_terrain_vt_feedback", "F"),
    0x0354B270: ("48833d48eae90600", None, "A"),
    0x0354BC2E: ("48833d8ae0e90600", b"skylinevice_terrain_vt_pages_refused", "PC"),
    0x0354D2FD: ("be36000000", b"skylinevice_terrain_vt_indirection", "I"),
}
REJOIN = {0x0354B0D7: "8b058711e208", 0x0354B59E: "8b0dfc3fe208", 0x0354E68B: "488b03483b45d0"}
F_REJOIN, A_PAGES, IND_ENTRY, I_REJOIN = 0x0354B0D7, 0x0354B59E, 0x0354D2F4, 0x0354E68B
COUNT, GUARD, ROWS_BIND = 0x0C36B91C, 0x0A3E9FA8, 0x01208090
WARMUP, CLEAR = 0x03745390, 0x06445EB0
# Legacy row-181 arms (staged retarget sites) and the cut block that makes them unreachable.
LEGACY = {
    "F": (0x0354A3AF, F_REJOIN, (0x0354A3C7, 0x0354A58A, 0x0354A982, 0x0354AC29, 0x0354AEFB, 0x0354AFF0,
                                0x0354B049, 0x0354B085)),
    "P+C": (0x0354BC2E, 0x0354D2EF, (0x0354BCC8, 0x0354BD02, 0x0354BD12, 0x0354CEE6, 0x0354D139)),
    "I+E": (0x0354D2FD, I_REJOIN, (0x0354D31B, 0x0354D6F4, 0x0354E126)),
}
LEGACY_IN_BODIES = {WARMUP: (0x03745536, 0x03745721, 0x03745CA4), CLEAR: (0x06445EC9, 0x06445F48, 0x06445F7E)}


def reachable_after_cuts(elf):
    """ELF CFG of 0354A0F0 (to 0354F4C0) from its entry with every cut window an edge to its rejoins.
    Returns (instruction VAs, set of fs-segment reads, set of direct call targets)."""
    import capstone
    from capstone import x86
    lo, hi = 0x0354A0F0, 0x0354F4C0
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    md.detail = True
    ins = {i.address: i for i in md.disasm(elf_bytes(elf, lo, hi - lo), lo)}
    order = sorted(ins)
    nxt = dict(zip(order, order[1:]))
    cut = {0x0354A300: [0x0354A305], 0x0354A323: [], 0x0354A3AF: [F_REJOIN], 0x0354B270: [A_PAGES, IND_ENTRY],
           0x0354BC2E: [IND_ENTRY], 0x0354D2FD: [I_REJOIN]}
    seen, work = set(), [lo]
    while work:
        a = work.pop()
        if a in seen or a not in ins:
            continue
        seen.add(a)
        if a in cut:
            work += cut[a]
            continue
        i = ins[a]
        op = i.operands[0] if i.operands else None
        imm = op.imm if op is not None and op.type == x86.X86_OP_IMM else None
        if i.mnemonic in ("ret", "ud2") or (i.mnemonic == "call" and imm == 0x08F68A00):
            continue
        if i.mnemonic == "jmp":
            work += [imm] if imm is not None else []
        elif i.mnemonic.startswith("j"):
            work += [imm, nxt.get(a)]
        else:
            work.append(nxt.get(a))
    fs = {a for a in seen if "fs:" in ins[a].op_str}
    calls = {ins[a].operands[0].imm for a in seen if ins[a].mnemonic == "call" and ins[a].operands[0].type == x86.X86_OP_IMM}
    return seen, fs, calls


def branch_into(segments, lo, hi):
    """rel8 jcc/jmp and rel32 jcc (0F 8x) with a target in [lo, hi)."""
    hits = []
    for base, blob in segments:
        if not base <= lo < base + len(blob):
            continue
        start, end = max(0, lo - base - 0x10000), min(len(blob) - 6, hi - base + 0x10000)
        for p in range(start, end):
            if blob[p] == 0xEB or 0x70 <= blob[p] <= 0x7F:
                t = base + p + 2 + struct.unpack_from("<b", blob, p + 1)[0]
                if lo <= t < hi:
                    hits.append(base + p)
            if blob[p] == 0x0F and 0x80 <= blob[p + 1] <= 0x8F:
                t = base + p + 6 + struct.unpack_from("<i", blob, p + 2)[0]
                if lo <= t < hi:
                    hits.append(base + p)
    return hits


class Decoder:
    def __init__(self, staged, thunk):
        self.code, self.thunk, self.at = pe_bytes(staged, thunk, 96), thunk, 0

    def take(self, hexbytes):
        want = bytes.fromhex(hexbytes)
        assert self.code[self.at:self.at + len(want)] == want, (hex(self.thunk), self.at, self.code[self.at:self.at + 16].hex(), hexbytes)
        self.at += len(want)

    def rel(self, opcode):
        self.take(opcode)
        target = self.thunk + self.at + 4 + struct.unpack_from("<i", self.code, self.at)[0]
        self.at += 4
        return target

    def here(self):
        return self.thunk + self.at


def decode(staged, kind, thunk):
    d = Decoder(staged, thunk)
    out = {}

    def export():
        assert d.rel("488d3d") == 0, "lea rdi, [PE base]"
        out["slot"] = d.rel("ff15")
        d.take("85c0")
        return d.rel("0f85")

    if kind in ("call", "tail"):
        d.take("4883ec08")
        trap = export()
        d.take("4883c408" "c3")
    elif kind == "F":
        trap = export()
        assert d.rel("e9") == F_REJOIN + PE
    elif kind == "A":
        assert d.rel("8b05") == COUNT + PE
        d.take("85c0")
        assert d.rel("0f85") == A_PAGES + PE
        assert d.rel("e9") == IND_ENTRY + PE
        return out
    elif kind == "PC":
        assert d.rel("488d3d") == 0
        assert d.rel("8b35") == COUNT + PE
        out["slot"] = d.rel("ff15")
        d.take("85c0")
        trap = d.rel("0f85")
        assert d.rel("e9") == IND_ENTRY + PE
    else:  # I
        d.take("488bb8d8ffffff" "be36000000")
        assert d.rel("e8") == ROWS_BIND + PE
        trap = export()
        assert d.rel("488b1d") == GUARD + PE
        assert d.rel("e9") == I_REJOIN + PE
    assert d.here() == trap, (kind, hex(d.here()), hex(trap))
    d.take("0f0b")
    out["trap"] = trap
    return out


def emulate(staged, site, kind, slot, status, count=0):
    from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_64, UC_HOOK_CODE, UC_HOOK_MEM_UNMAPPED
    from unicorn.x86_const import (UC_X86_REG_RAX, UC_X86_REG_RBP, UC_X86_REG_RBX, UC_X86_REG_RDI, UC_X86_REG_RIP,
                                   UC_X86_REG_RSI, UC_X86_REG_RSP, UC_X86_REG_R12, UC_X86_REG_R13, UC_X86_REG_R14,
                                   UC_X86_REG_R15)
    base, page = 0x1_0000_0000, 0x1000
    uc = Uc(UC_ARCH_X86, UC_MODE_64)
    mapped = set()

    def load(rva):
        p = (rva // page) * page
        if p not in mapped:
            uc.mem_map(base + p, page)
            uc.mem_write(base + p, pe_bytes(staged, p, page))
            mapped.add(p)

    def fault(uc_, access, address, size, value, _):
        if base <= address < base + 0x2000_0000:
            load(address - base)
            return True
        return False
    uc.hook_add(UC_HOOK_MEM_UNMAPPED, fault)
    stubs, stack, sentinel, tls = 0x2_0000_0000, 0x3_0000_0000, 0x4_0000_0000, 0x5_0000_0000
    uc.mem_map(stubs, page)
    uc.mem_map(stack, 0x10000)
    uc.mem_map(sentinel, page)
    uc.mem_map(tls - page, 2 * page)
    uc.mem_write(stubs, b"\xb8" + struct.pack("<I", status) + b"\xc3")  # mov eax, status; ret
    events = []
    if slot is not None:
        load(slot)
        uc.mem_write(base + slot, struct.pack("<Q", stubs))
    load(COUNT + PE)
    uc.mem_write(base + COUNT + PE, struct.pack("<I", count))
    load(GUARD + PE)
    uc.mem_write(base + GUARD + PE, struct.pack("<Q", 0xFEED_0000))
    load(ROWS_BIND + PE)
    uc.mem_write(base + ROWS_BIND + PE, b"\xc3")
    uc.mem_write(tls - 0x28, struct.pack("<Q", 0xC7C7))

    def hook(uc_, address, size, _):
        rsp = uc_.reg_read(UC_X86_REG_RSP)
        if address == stubs:
            events.append(("export", uc_.reg_read(UC_X86_REG_RDI) - base, uc_.reg_read(UC_X86_REG_RSI) & 0xFFFFFFFF, rsp % 16))
        elif address == base + ROWS_BIND + PE:
            events.append(("rows", uc_.reg_read(UC_X86_REG_RDI), uc_.reg_read(UC_X86_REG_RSI) & 0xFFFFFFFF, rsp % 16))
    uc.hook_add(UC_HOOK_CODE, hook)
    saved = {UC_X86_REG_RBP: 0x2222, UC_X86_REG_R12: 0x3333, UC_X86_REG_R13: 0x6666, UC_X86_REG_R14: 0x4444,
             UC_X86_REG_R15: 0x5555}
    if kind != "I":
        saved[UC_X86_REG_RBX] = 0x1111
    for reg, value in saved.items():
        uc.reg_write(reg, value)
    if kind == "tail":
        sp = stack + 0x8000 - 8  # function-entry stack: return address on top
        uc.mem_write(sp, struct.pack("<Q", sentinel))
        stops = {sentinel: "ret"}
    else:
        sp = stack + 0x8000      # 0354A0F0 body: rsp 16-aligned
        stops = {base + 0x0354A305 + PE: "W ret", base + F_REJOIN + PE: "F", base + A_PAGES + PE: "pages",
                 base + IND_ENTRY + PE: "indirection", base + I_REJOIN + PE: "I"}
    uc.reg_write(UC_X86_REG_RSP, sp)
    uc.reg_write(UC_X86_REG_RAX, tls)
    end = {"done": None}

    def stop(uc_, address, size, _):
        if address in stops:
            end["done"] = stops[address]
            uc_.emu_stop()
    uc.hook_add(UC_HOOK_CODE, stop)
    trapped = False
    try:
        uc.emu_start(base + site + PE, 0, count=400)
    except UcError:
        trapped = True
    rip = uc.reg_read(UC_X86_REG_RIP)
    clean = all(uc.reg_read(r) == v for r, v in saved.items())
    rsp_after = uc.reg_read(UC_X86_REG_RSP)
    want_sp = sp + 8 if kind == "tail" else sp
    return {"events": events, "done": end["done"], "trapped": trapped, "rip": rip - base, "clean": clean,
            "rsp_ok": rsp_after == want_sp, "eax": uc.reg_read(UC_X86_REG_RAX) & 0xFFFFFFFF,
            "rbx": uc.reg_read(UC_X86_REG_RBX)}


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--stock-pe", type=Path,
                    default=Path(os.environ.get("SKYLINEVICE_BASELINE_PE", "D:/SkylineVice/target/ps5-boot-current/retail.exe")))
    ap.add_argument("--elf", type=Path, default=Path("D:/SkylineVice/_decomp/ps5-retail/eboot.elf"))
    ap.add_argument("--staged", type=Path, help="already attached PE (skips the attach)")
    ap.add_argument("--attach-arg", action="append", default=[], help="extra attach_ps5_arena.py flag (repeatable)")
    args = ap.parse_args()
    elf, stock = args.elf.read_bytes(), args.stock_pe.read_bytes()
    segments = exec_segments(elf)
    for site, (original, _, _) in SITES.items():
        want = bytes.fromhex(original)
        assert elf_bytes(elf, site, len(want)) == want, f"ELF window {site:08X}"
        assert pe_bytes(stock, site + PE, len(want)) == want, f"baseline window {site:08X} (converter shim?)"
        assert want[:1] != b"\x64", f"{site:08X} is an fs: read"
        inner = [s for k in range(1, len(want)) for s in callers(segments, site + k)]
        assert not inner, f"rel32 call/jmp into {site:08X}: {inner}"
        assert not branch_into(segments, site + 1, site + len(want)), f"branch into {site:08X}"
    for site, original in REJOIN.items():
        want = bytes.fromhex(original)
        assert elf_bytes(elf, site, len(want)) == want and pe_bytes(stock, site + PE, len(want)) == want, f"rejoin {site:08X}"
    print("windows: stock in ELF and baseline, no inner branch targets; rejoin instructions stock")
    assert sorted(callers(segments, WARMUP)) == [0x0354A300], [hex(c) for c in callers(segments, WARMUP)]
    assert sorted(callers(segments, CLEAR)) == [0x0354A323, 0x0354B0D2], [hex(c) for c in callers(segments, CLEAR)]
    print("callers: 03745390 only at 0354A300 (W); 06445EB0 only at 0354A323 (W tail) and 0354B0D2 (inside F)")
    for block, (lo, hi, arms) in LEGACY.items():
        assert all(lo < a < hi for a in arms), block
    seen, fs, calls = reachable_after_cuts(elf)
    legacy = [a for _, _, arms in LEGACY.values() for a in arms] + [0x0354B0D2]
    assert not [a for a in legacy if a in seen], [hex(a) for a in legacy if a in seen]
    # Only the TLS shim of the indirection entry remains (its continuation 0354D2FD is the I cut).
    assert fs == {IND_ENTRY}, sorted(hex(a) for a in fs)
    game_core = {0x02970F00, 0x029712A0, 0x02CDF0E0, 0x0435EAA0, 0x06443D60, 0x06443FE0, 0x06445350, 0x06445CD0,
                 0x08F67830, 0x08F689D0, 0x08F68A00, 0x00920CA0, 0}
    assert calls - {WARMUP} <= game_core, sorted(hex(c) for c in calls - game_core)
    print(f"CFG after cuts: {len(seen)} reachable instructions of 0354A0F0, no legacy arm, fs reads only at "
          f"{IND_ENTRY:08X}, direct calls only game-core: {' '.join(f'{c:08X}' for c in sorted(calls - {0, WARMUP}))}")
    print("legacy arms: " + "; ".join(f"{b} {len(a)} inside {lo:08X}..{hi:08X}" for b, (lo, hi, a) in LEGACY.items())
          + "; 03745390/06445EB0 bodies: " + " ".join(f"{a:08X}" for v in LEGACY_IN_BODIES.values() for a in v))
    if args.staged:
        staged = args.staged.read_bytes()
    else:
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "attached.exe"
            subprocess.run([sys.executable, str(ROOT / "tools/title-startup/installers/abi/attach_ps5_arena.py"),
                            str(args.stock_pe), str(out), *args.attach_arg], check=True, cwd=ROOT)
            staged = out.read_bytes()
    for site, (original, export, kind) in SITES.items():
        n = len(original) // 2
        head = pe_bytes(staged, site + PE, n)
        opcode = 0xE8 if kind == "call" else 0xE9
        assert head[0] == opcode and head[5:] == b"\x90" * (n - 5), f"{site:08X} staged {head.hex()}"
        thunk = site + PE + 5 + struct.unpack_from("<i", head, 1)[0]
        info = decode(staged, kind, thunk)
        slot = info.get("slot")
        if export is not None:
            assert slot == import_slot(staged, export), f"{site:08X} IAT slot"
        results = []
        for status in ((0,) if kind == "A" else (0, 2)):
            for count in ((0, 3) if kind == "A" else (5,) if kind == "PC" else (0,)):
                r = emulate(staged, site, kind, slot, status, count)
                if status == 2:
                    assert r["trapped"] and r["rip"] == info["trap"] and len([e for e in r["events"] if e[0] == "export"]) == 1, (hex(site), r)
                    results.append("2:ud2")
                    continue
                assert not r["trapped"] and r["clean"] and r["rsp_ok"], (hex(site), kind, r)
                exports = [e for e in r["events"] if e[0] == "export"]
                if kind == "A":
                    assert not exports and r["done"] == ("pages" if count else "indirection"), r
                    assert not count or r["eax"] == count, r
                    results.append(f"count {count}:{r['done']}")
                    continue
                want_rsi = 5 if kind == "PC" else None
                assert len(exports) == 1 and exports[0][1] == 0 and exports[0][3] == 8, (hex(site), r["events"])
                assert want_rsi is None or exports[0][2] == want_rsi, r["events"]
                want_done = {"call": "W ret", "tail": "ret", "F": "F", "PC": "indirection", "I": "I"}[kind]
                assert r["done"] == want_done, (hex(site), r)
                if kind == "I":
                    rows = [e for e in r["events"] if e[0] == "rows"]
                    assert rows == [("rows", 0xC7C7, 0x36, 8)], rows
                    assert r["rbx"] == 0xFEED_0000, hex(r["rbx"])
                results.append(f"0:{want_done}")
        print(f"{site:08X} {kind:>4} -> thunk {thunk:#x} {export.decode() if export else '(no export)'}: {', '.join(results)}")


if __name__ == "__main__":
    main()
