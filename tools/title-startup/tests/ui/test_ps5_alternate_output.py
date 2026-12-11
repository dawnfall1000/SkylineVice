"""r436: S8 alternate-output callback 05308C40 cuts K0..K9 and selection probes.

Checks on the combined attach of the baseline PE (independent ELF literals):
1. Every cut and probe window holds the stated stock bytes in the ELF and the baseline PE, starts
   and ends on an instruction boundary of a linear capstone decode of 05308C40..05309720 (cuts),
   overlaps no converter TLS shim (``mov reg, fs:[0]``, 9 bytes) and no rel8/rel32 branch of the
   callback (or rel32 from anywhere in the ELF) enters a window past its first byte. Rejoins are
   instruction boundaries. The 21 shims of the callback are byte-identical in the staged PE.
2. The clear unpack constants used by ``unpack_clear_rgba8`` are the stock ones: shifts at
   09AC1900, byte mask at 09ABFCB0, scale f32 1/255 (0x3B808081) at 09C7CBC8, and the stock
   default clear 0xFF000000 maps to (0,0,0,1).
3. Each window holds ``jmp thunk`` + NOPs; everything else in 05308C40..05309720 is stock.
4. Unicorn runs every cut thunk with a stub export (codes 1 / 0): arguments (rdi = image,
   esi = op / mode, rdx/rcx/r8 = stock operands, K5/K7 rdx = TLS + 0x1340 through gs:[58h] and the
   title TLS index), rsp 8 mod 16 at the export, callee-saved registers kept, the rejoin reached on
   success and the thunk's ud2 on a refusal. K2a stores the token at [rbp-0x40] and returns
   rax = rbp-0x40 at 05308F26.
5. Unicorn runs every probe thunk: the stub sees (image, site, rax) and an aligned stack; every
   GPR, rflags and xmm0..15 survive; the stock instruction is replayed (entry: push rbp; mov
   rbp,rsp; push r15 / queue: lea r12|r14, 05308C40) and control reaches site + length.
6. The ordered-UI walk 053092F7..05309373 is stock in the staged PE and, emulated over a fake
   bank (base-stride and overriding vtables), calls ``[vt+0x30]`` exactly for the records with
   ``+0x10 == 1``, ``+0x11 == 0`` and ``int +8 >= 10000`` (the native record draws see the same
   selection as the second half of 018E4600).

usage: py -3.12 tools/title-startup/tests/ui/test_ps5_alternate_output.py [--stock-pe PE] [--elf ELF]
       [--attach-arg ARG ...]
"""

import argparse
import os
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "tools/title-startup/installers").is_dir())
sys.path.insert(0, str(ROOT / "tools/title-startup"))
sys.path.insert(0, str(ROOT / "tools/title-startup/tests/post"))
sys.path.insert(0, str(ROOT / "tools/title-startup/tests/sched"))
from test_ps5_decoration_scene_lists_cut import elf_bytes, import_slot, pe_bytes  # noqa: E402
from test_ps5_renderer_context_cuts import callers, exec_segments  # noqa: E402
from installers.ui import attach_ps5_alternate_output as alt  # noqa: E402
from installers.symbols import ANYPS5_TLS_INDEX_RVA  # noqa: E402

PE_DELTA = 0x10000
FUNC, FUNC_END = 0x05308C40, 0x05309720
SHIM = (bytes.fromhex("64488b"), bytes.fromhex("2500000000"))
WALK, WALK_END = 0x053092F7, 0x05309373
BASE_STRIDE = 0x045751E0
COUNTS, BANK_INDEX, RECORDS = 0x0AFAA0D8, 0x0AFAA0E4, 0x0AFAA0C0
# Windows of other installers inside the callback (pinned): ELF VA -> length.
OTHER_OWNERS = {
    0x05308EDA: 7,  # ArenaAttachAnchor1309 legacy UD2 stamp (block L, AFAEDF0 == 4 && E384158 == 0 arm)
}


def decode(elf, lo, hi):
    import capstone
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    md.detail = True
    return list(md.disasm(elf_bytes(elf, lo, hi - lo), lo))


def shims(elf):
    blob = elf_bytes(elf, FUNC, FUNC_END - FUNC)
    return [FUNC + i for i in range(len(blob) - 8)
            if blob[i:i + 3] == SHIM[0] and blob[i + 4:i + 9] == SHIM[1] and blob[i + 3] in (0x04, 0x0C, 0x14, 0x1C)]


def branch_targets(insns):
    import capstone
    out = []
    for ins in insns:
        if ins.group(capstone.CS_GRP_JUMP) or ins.group(capstone.CS_GRP_CALL):
            for o in ins.operands:
                if o.type == capstone.x86.X86_OP_IMM:
                    out.append((ins.address, o.imm))
    return out


def check_static(elf, stock):
    insns = decode(elf, FUNC, FUNC_END)
    starts = {i.address for i in insns} | {FUNC_END}
    shim_sites = shims(elf)
    assert len(shim_sites) == 21, [hex(s) for s in shim_sites]
    targets = branch_targets(insns)
    segments = exec_segments(elf)
    windows = [(name, site, bytes.fromhex(raw), rejoin) for name, (site, raw, rejoin, *_r) in alt.CUTS.items()]
    windows += [(f"probe {site:08X}", site, bytes.fromhex(raw), None) for site, (raw, _) in alt.PROBES.items()]
    for name, site, raw, rejoin in windows:
        assert elf_bytes(elf, site, len(raw)) == raw, f"ELF {name}"
        assert pe_bytes(stock, site + PE_DELTA, len(raw)) == raw, f"baseline {name}"
        end = site + len(raw)
        for shim in shim_sites:
            assert shim + 9 <= site or end <= shim, f"{name} overlaps shim {shim:08X}"
        if FUNC <= site < FUNC_END:
            assert site in starts and end in starts, f"{name} not on instruction boundaries"
            inner = [(a, t) for a, t in targets if site < t < end]
            assert not inner, f"branch into {name}: {inner}"
        if rejoin is not None:
            assert rejoin in starts, f"{name} rejoin {rejoin:08X}"
        rel32 = [s for k in range(1, len(raw)) for s in callers(segments, site + k)]
        assert not rel32, f"rel32 into {name}: {rel32}"
    # K2a: the colour load is the inlined SDR arm of 064AA3C0 over the E7BBB58 table.
    import capstone
    k2a = [i for i in insns if alt.CUTS["K2a"][0] <= i.address <= 0x05308F2E]
    rip = {i.address + i.size + o.mem.disp for i in k2a for o in i.operands
           if o.type == capstone.x86.X86_OP_MEM and o.mem.base == capstone.x86.X86_REG_RIP}
    text = " ; ".join(f"{i.mnemonic} {i.op_str}" for i in k2a)
    assert {0x0E7BB968, 0x0E7BBB58} <= rip and k2a[-1].address == 0x05308F2E \
        and k2a[-1].mnemonic == "mov" and k2a[-1].op_str == "r15, qword ptr [rax]", text
    print(f"static: {len(windows)} windows stock, on boundaries, no shim/branch overlap; 21 shims")
    return shim_sites


def check_constants(elf):
    shifts = struct.unpack("<4I", elf_bytes(elf, 0x09AC1900, 16))
    mask = struct.unpack("<4I", elf_bytes(elf, 0x09ABFCB0, 16))
    scale, = struct.unpack("<I", elf_bytes(elf, 0x09C7CBC8, 4))
    # xmm0 = [c, c>>8, c>>s0, c>>s1] & mask, * scale.
    assert shifts[:2] == (16, 24) and mask == (0xFF,) * 4 and scale == 0x3B808081, (shifts, mask, hex(scale))
    print("clear unpack constants: lanes c, c>>8, c>>16, c>>24, mask 0xFF, scale 0x3B808081 (1/255)")


def check_staged(stock, staged, shim_sites):
    """Compared with the baseline PE: the converter already rewrote the TLS shims there."""
    windows = {site: len(raw) // 2 for site, raw, *_r in alt.CUTS.values()}
    for shim in shim_sites:
        assert pe_bytes(staged, shim + PE_DELTA, 9) == pe_bytes(stock, shim + PE_DELTA, 9), f"shim {shim:08X} patched"
    at = FUNC
    while at < FUNC_END:
        if at in windows or at == FUNC:
            size = windows.get(at, 6)
            head = pe_bytes(staged, at + PE_DELTA, size)
            assert head[0] == 0xE9 and head[5:] == b"\x90" * (size - 5), f"{at:08X} {head.hex()}"
            at += size
            continue
        if at in OTHER_OWNERS:
            size = OTHER_OWNERS[at]
            assert pe_bytes(staged, at + PE_DELTA, size) != pe_bytes(stock, at + PE_DELTA, size), f"{at:08X} owner gone"
            at += size
            continue
        assert pe_bytes(staged, at + PE_DELTA, 1) == pe_bytes(stock, at + PE_DELTA, 1), f"stock byte {at:08X} changed"
        at += 1
    print("staged: only the cut and entry windows differ from the baseline PE inside 05308C40..05309720 (shims untouched)")


def thunk_of(staged, site):
    head = pe_bytes(staged, site + PE_DELTA, 5)
    assert head[0] == 0xE9
    return site + PE_DELTA + 5 + struct.unpack_from("<i", head, 1)[0]


class Emu:
    BASE, STUB, STACK, GS, TLSB = 0x1_0000_0000, 0x2_0000_0000, 0x3_0000_0000, 0x5_0000_0000, 0x6_0000_0000

    def __init__(self, staged):
        from unicorn import Uc, UC_ARCH_X86, UC_MODE_64
        self.uc = Uc(UC_ARCH_X86, UC_MODE_64)
        self.staged = staged
        self.mapped = set()
        for region, size in ((self.STUB, 0x1000), (self.STACK, 0x10000), (self.GS, 0x1000), (self.TLSB, 0x4000)):
            self.uc.mem_map(region, size)

    def load(self, rva, size):
        for p in range((rva // 0x1000) * 0x1000, rva + size, 0x1000):
            if p not in self.mapped:
                self.uc.mem_map(self.BASE + p, 0x1000)
                try:
                    self.uc.mem_write(self.BASE + p, pe_bytes(self.staged, p, 0x1000))
                except ValueError:
                    pass
                self.mapped.add(p)


def run_cut(staged, name, code_value, export_slots):
    from unicorn import UcError, UC_HOOK_CODE
    from unicorn import x86_const as X
    site, _, rejoin, kind, operation = alt.CUTS[name]
    thunk = thunk_of(staged, site)
    e = Emu(staged)
    uc = e.uc
    e.load(site + PE_DELTA, 32)
    e.load(thunk, 256)
    e.load(rejoin + PE_DELTA, 1)
    e.load(ANYPS5_TLS_INDEX_RVA, 8)
    token = 0x7777_0000_1234
    stub = (b"\x48\xb8" + struct.pack("<Q", token) if kind == "color_token" else b"\xb8" + struct.pack("<I", code_value)) + b"\xc3"
    uc.mem_write(e.STUB, stub)
    for slot in export_slots:
        e.load(slot, 8)
        uc.mem_write(e.BASE + slot, struct.pack("<Q", e.STUB))
    # gs:[58h] -> TLS array, [index] -> TLS block; the thunk adds 0x1340.
    uc.msr_write(0xC0000101, e.GS)
    uc.mem_write(e.GS + 0x58, struct.pack("<Q", e.TLSB))
    uc.mem_write(e.BASE + ANYPS5_TLS_INDEX_RVA, struct.pack("<I", 3))
    uc.mem_write(e.TLSB + 3 * 8, struct.pack("<Q", e.TLSB + 0x800))
    events = []

    def hook(uc_, address, size, _):
        if address == e.STUB:
            rsp = uc_.reg_read(X.UC_X86_REG_RSP)
            events.append(dict(rdi=uc_.reg_read(X.UC_X86_REG_RDI) - e.BASE, rsi=uc_.reg_read(X.UC_X86_REG_RSI),
                               edx=uc_.reg_read(X.UC_X86_REG_RDX), rcx=uc_.reg_read(X.UC_X86_REG_RCX),
                               r8=uc_.reg_read(X.UC_X86_REG_R8), align=rsp % 16))
    uc.hook_add(UC_HOOK_CODE, hook)
    saved = {X.UC_X86_REG_RBX: 0xB0B0, X.UC_X86_REG_R12: 0x1234_56C1, X.UC_X86_REG_R13: 0x1313,
             X.UC_X86_REG_R14: 0x1414, X.UC_X86_REG_R15: 0x1515_1515}
    for reg, value in saved.items():
        uc.reg_write(reg, value)
    rbp = e.STACK + 0x8000
    rsp = rbp - 0x50  # body: rbp = entry rsp - 8 (16-aligned); 5 pushes + sub rsp,0x28
    assert rsp % 16 == 0
    uc.reg_write(X.UC_X86_REG_RBP, rbp)
    uc.reg_write(X.UC_X86_REG_RSP, rsp)
    uc.reg_write(X.UC_X86_REG_RDI, 0xC0C0)   # ctx (K0) / ui source (K8a)
    uc.reg_write(X.UC_X86_REG_RSI, 0xBB if name == "K0" else 0x5150)
    trap = None
    try:
        uc.emu_start(e.BASE + thunk, e.BASE + rejoin + PE_DELTA, count=200)
    except UcError:
        rip = uc.reg_read(X.UC_X86_REG_RIP)
        trap = rip - e.BASE
        assert pe_bytes(staged, trap, 2) == b"\x0f\x0b", f"{name}: fault outside a ud2 at {trap:#x}"
    finished = uc.reg_read(X.UC_X86_REG_RIP) == e.BASE + rejoin + PE_DELTA
    kept = all(uc.reg_read(r) == v for r, v in saved.items()) and uc.reg_read(X.UC_X86_REG_RBP) == rbp \
        and uc.reg_read(X.UC_X86_REG_RSP) == rsp
    extra = dict(rax=uc.reg_read(X.UC_X86_REG_RAX), slot=struct.unpack("<Q", uc.mem_read(rbp - 0x40, 8))[0], token=token,
                 tls=e.TLSB + 0x800 + 0x1340, rbp=rbp)
    return events, trap, finished, kept, extra


def check_cuts(staged):
    slots = {
        "frame_mode": import_slot(staged, alt.FRAME_MODE_EXPORT),
        "color_token": import_slot(staged, alt.COLOR_TOKEN_EXPORT),
        "op": import_slot(staged, alt.EXPORT),
    }
    for name, (site, _, rejoin, kind, operation) in alt.CUTS.items():
        for code_value in ((1,) if kind == "color_token" else (1, 0)):
            events, trap, finished, kept, x = run_cut(staged, name, code_value, [slots[kind]])
            assert len(events) == 1 and events[0]["rdi"] == 0 and events[0]["align"] == 8, (name, events)
            ev = events[0]
            if kind == "frame_mode":
                assert (ev["rsi"], ev["edx"] & 0xFFFFFFFF) == (0xC0C0, 0xBB), (name, ev)
            elif kind == "op":
                assert ev["rsi"] & 0xFFFFFFFF == operation, (name, ev)
                if name == "K2":
                    assert (ev["edx"], ev["rcx"], ev["r8"]) == (0x1515_1515, 0xB0B0, 0xC1), (name, ev)
                if name == "K8a":
                    assert (ev["edx"], ev["rcx"]) == (0xC0C0, 0x5150), (name, ev)
                if name == "K8b":
                    assert ev["rcx"] == 0x5150, (name, ev)
                if name in ("K5", "K7"):
                    assert ev["edx"] == x["tls"], (name, hex(ev["edx"]), hex(x["tls"]))
            if code_value == 0:
                assert trap is not None and not finished, (name, "refusal must stop at the thunk ud2")
                continue
            assert finished and kept and trap is None, (name, finished, kept, trap)
            if kind == "color_token":
                assert x["slot"] == x["token"] and x["rax"] == x["rbp"] - 0x40, (name, x)
        print(f"{name} {site:08X} -> {kind if operation is None else f'op {operation}'}: rejoin {rejoin:08X}, "
              f"{'refusal traps, ' if kind != 'color_token' else ''}registers kept")


def run_probe(staged, site, raw, kind, slot):
    from unicorn import UC_HOOK_CODE
    from unicorn import x86_const as X
    thunk = thunk_of(staged, site)
    e = Emu(staged)
    uc = e.uc
    e.load(site + PE_DELTA, 16)
    e.load(thunk, 512)
    e.load(slot, 8)
    e.load(alt.CALLBACK + PE_DELTA, 1)
    # The stub clobbers every volatile register, flags and xmm0..15, then returns 1.
    stub = bytearray()
    for reg in ("48c7c0", "48c7c1", "48c7c2", "48c7c6", "48c7c7", "49c7c0", "49c7c1", "49c7c2", "49c7c3"):
        stub += bytes.fromhex(reg) + struct.pack("<i", -1)
    for x in range(16):
        stub += bytes.fromhex(("66450fefc0" if x >= 8 else "660fefc0").replace("c0", f"{0xC0 | (x & 7) << 3 | (x & 7):02x}"))
    stub += bytes.fromhex("31c0" "ffc0" "c3")  # xor eax,eax (flags) ; inc eax ; ret
    uc.mem_write(e.STUB, bytes(stub))
    uc.mem_write(e.BASE + slot, struct.pack("<Q", e.STUB))
    seen = []

    def hook(uc_, address, size, _):
        if address == e.STUB:
            seen.append((uc_.reg_read(X.UC_X86_REG_RDI) - e.BASE, uc_.reg_read(X.UC_X86_REG_RSI),
                         uc_.reg_read(X.UC_X86_REG_RDX), uc_.reg_read(X.UC_X86_REG_RSP) % 16))
    uc.hook_add(UC_HOOK_CODE, hook)
    regs = [X.UC_X86_REG_RAX, X.UC_X86_REG_RCX, X.UC_X86_REG_RDX, X.UC_X86_REG_RSI, X.UC_X86_REG_RDI,
            X.UC_X86_REG_R8, X.UC_X86_REG_R9, X.UC_X86_REG_R10, X.UC_X86_REG_R11, X.UC_X86_REG_RBX,
            X.UC_X86_REG_R13, X.UC_X86_REG_R15]
    values = {r: 0x1000 + i * 0x111 for i, r in enumerate(regs)}
    for r, v in values.items():
        uc.reg_write(r, v)
    xmm = {i: (0x0102030405060708 * (i + 1)) & ((1 << 128) - 1) for i in range(16)}
    for i, v in xmm.items():
        uc.reg_write(getattr(X, f"UC_X86_REG_XMM{i}"), v)
    rbp0, r12_0, r14_0 = 0xDEAD_0000, 0x1212, 0x1414
    uc.reg_write(X.UC_X86_REG_RBP, rbp0)
    uc.reg_write(X.UC_X86_REG_R12, r12_0)
    uc.reg_write(X.UC_X86_REG_R14, r14_0)
    sp = e.STACK + 0x8000 - (8 if kind == "entry" else 0)
    uc.reg_write(X.UC_X86_REG_RSP, sp)
    flags = 0x8C3  # CF|bit1|SF... (arbitrary, kept)
    uc.reg_write(X.UC_X86_REG_EFLAGS, flags)
    end = site + PE_DELTA + len(raw) // 2
    uc.emu_start(e.BASE + thunk, e.BASE + end, count=400)
    assert uc.reg_read(X.UC_X86_REG_RIP) == e.BASE + end, hex(uc.reg_read(X.UC_X86_REG_RIP))
    assert seen == [(0, site, values[X.UC_X86_REG_RAX], 8)], (hex(site), seen)
    assert all(uc.reg_read(r) == v for r, v in values.items()), hex(site)
    assert all(uc.reg_read(getattr(X, f"UC_X86_REG_XMM{i}")) == v for i, v in xmm.items()), hex(site)
    assert uc.reg_read(X.UC_X86_REG_EFLAGS) & 0x8D5 == flags & 0x8D5, hex(site)
    target = e.BASE + alt.CALLBACK + PE_DELTA
    if kind == "entry":
        assert uc.reg_read(X.UC_X86_REG_RSP) == sp - 16 and uc.reg_read(X.UC_X86_REG_RBP) == sp - 8
        assert struct.unpack("<QQ", uc.mem_read(sp - 16, 16)) == (values[X.UC_X86_REG_R15], rbp0)
    elif kind == "lea_r12":
        assert uc.reg_read(X.UC_X86_REG_R12) == target and uc.reg_read(X.UC_X86_REG_RSP) == sp
    else:
        assert uc.reg_read(X.UC_X86_REG_R14) == target and uc.reg_read(X.UC_X86_REG_RSP) == sp


def check_probes(staged):
    slot = import_slot(staged, alt.PROBE_EXPORT)
    for site, (raw, kind) in alt.PROBES.items():
        run_probe(staged, site, raw, kind, slot)
        print(f"probe {site:08X} ({kind}): stub sees (image, site, rax), aligned; GPRs/flags/xmm kept; stock replayed")


def check_walk(elf, staged):
    from unicorn import UC_HOOK_CODE
    from unicorn import x86_const as X
    assert pe_bytes(staged, 0x053092B3 + PE_DELTA, WALK_END - 0x053092B3) == elf_bytes(elf, 0x053092B3, WALK_END - 0x053092B3), \
        "053092B3..05309373 (scheduler once-guard + ordered-UI walk) is not stock"
    e = Emu(staged)
    uc = e.uc
    e.load(WALK + PE_DELTA, WALK_END - WALK + 16)
    for va in (COUNTS, BANK_INDEX, RECORDS):
        e.load(va + PE_DELTA, 16)
    heap = 0x7_0000_0000
    uc.mem_map(heap, 0x10000)
    draw = e.STUB
    uc.mem_write(draw, b"\xc3")
    # vtable A: +0x18 == base stride function (stride 0x30); vtable B overrides (stride [vt-0x18] = 0x40).
    vt_a, vt_b = heap + 0x100, heap + 0x300
    for vt in (vt_a, vt_b):
        uc.mem_write(vt + 0x30, struct.pack("<Q", draw))
    uc.mem_write(vt_a + 0x18, struct.pack("<Q", e.BASE + BASE_STRIDE + PE_DELTA))
    uc.mem_write(vt_b + 0x18, struct.pack("<Q", heap + 0xFFF))
    uc.mem_write(vt_b - 0x18, struct.pack("<Q", 0x40))
    cases = [(vt_a, 1, 0, 10000), (vt_a, 1, 0, 9999), (vt_b, 1, 0, 25000), (vt_b, 1, 1, 30000),
             (vt_a, 0, 0, 12000), (vt_a, 2, 0, 12000), (vt_b, 1, 0, -5), (vt_a, 1, 0, 0x7FFFFFFF)]
    records = heap + 0x1000
    at, expected = records, []
    for vt, enabled, hidden, order in cases:
        uc.mem_write(at, struct.pack("<QiI", vt, order, 0) + bytes([enabled, hidden]))
        if enabled == 1 and hidden == 0 and order >= 10000:
            expected.append(at)
        at += 0x30 if vt == vt_a else 0x40
    bank = 1
    uc.mem_write(e.BASE + BANK_INDEX + PE_DELTA, struct.pack("<I", bank))
    uc.mem_write(e.BASE + COUNTS + PE_DELTA + 4 * bank, struct.pack("<i", len(cases)))
    uc.mem_write(e.BASE + RECORDS + PE_DELTA + 8 * bank, struct.pack("<Q", records))
    calls = []

    def hook(uc_, address, size, _):
        if address == draw:
            calls.append(uc_.reg_read(X.UC_X86_REG_RDI))
    uc.hook_add(UC_HOOK_CODE, hook)
    uc.reg_write(X.UC_X86_REG_RSP, e.STACK + 0x8000)
    uc.emu_start(e.BASE + WALK + PE_DELTA, e.BASE + WALK_END + PE_DELTA, count=2000)
    assert calls == expected, ([hex(c) for c in calls], [hex(c) for c in expected])
    print(f"ordered-UI walk 053092F7: stock bytes; {len(calls)}/{len(cases)} records drawn = order >= 10000, "
          "enabled, not hidden (base and overriding strides)")


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--stock-pe", type=Path,
                    default=Path(os.environ.get("SKYLINEVICE_BASELINE_PE", "D:/SkylineVice/target/ps5-boot-current/retail.exe")))
    ap.add_argument("--elf", type=Path, default=Path("D:/SkylineVice/_decomp/ps5-retail/eboot.elf"))
    ap.add_argument("--attach-arg", action="append", default=[], help="extra attach_ps5_arena.py flag (repeatable)")
    args = ap.parse_args()
    elf, stock = args.elf.read_bytes(), args.stock_pe.read_bytes()
    shim_sites = check_static(elf, stock)
    check_constants(elf)
    with tempfile.TemporaryDirectory() as tmp:
        out = Path(tmp) / "attached.exe"
        subprocess.run([sys.executable, str(ROOT / "tools/title-startup/installers/abi/attach_ps5_arena.py"),
                        str(args.stock_pe), str(out), *args.attach_arg], check=True, cwd=ROOT)
        staged = out.read_bytes()
    check_staged(stock, staged, shim_sites)
    check_cuts(staged)
    check_probes(staged)
    check_walk(elf, staged)
    print("alternate output: all checks passed")


if __name__ == "__main__":
    main()
