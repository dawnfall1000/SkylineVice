"""r422: the rotating-frame-constant-row family is cut at every entry to the native owner.

Checks on the combined attach of the baseline PE (independent ELF literals):
1. ELF and baseline-PE entry bytes of the seven cut functions (01207AB0, 012094F0, 01209740,
   01208090, 01209E40, 0120ACB0, 0249F9E0) are the stock prologue (no converter ``mov reg, fs:[0]`` shim in
   the 6-byte window) and no rel32 or rel8 branch in the ELF enters the window past its first byte.
2. Callers by ELF rel32 call/jmp scan: exact counts per entry. The only caller sites the staged PE
   changes are the two pinned RunInitialFrameSetup windows another installer already owns
   (0318D54F upload call NOP'd by the frame-constants bridge, 0318D557 select call inside the
   frame-roots bridge); every other site, including the formerly thunked 01140DDA / 01140E17, is
   byte-identical to the ELF and reaches the cut entry. No caller of a leaf reads rax/eax/al
   before overwriting it (capstone).
3. Each entry holds ``jmp thunk; nop``, including both callback arms of 01209E40. The thunk decodes to
   ``sub rsp,18h; mov rcx,rdx; mov rdx,rsi; mov rsi,rdi; lea rdi,[PE base]; mov r8,rsp;
   call [IAT export]; cmp eax,1; jb done; jne trap; [call sub_120A6B0]; done: mov rax,[rsp];
   add rsp,18h; ret; trap: ud2``; ``call sub_120A6B0`` only for 0120ACB0 / 0249F9E0.
4. Unicorn runs entry jmp -> thunk with a stub export for codes 0/1/2 and distinct argument
   sentinels: export sees rdi = image, rsi/rdx/rcx = caller rdi/rsi/rdx, r8 = its out slot, rsp
   8 mod 16 at entry; code 1 calls sub_120A6B0 (rsp 8 mod 16 at its entry) only where emitted; rax
   = the out value; callee-saved registers and rsp restored; code 2 stops at the ud2.

usage: py -3.12 tools/title-startup/tests/sched/test_ps5_rotating_rows_cut.py [--stock-pe PE] [--elf ELF]
       [--attach-arg ARG ...]
"""

import argparse
import os
import re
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

PE_DELTA = 0x10000
SUB_120A6B0 = 0x0120A6B0
WINDOW = bytes.fromhex("554889e54157")
# entry -> (export, stock prefix, caller count, emits sub_120A6B0)
CUTS = {
    0x01207AB0: (b"skylinevice_rotating_rows_upload", "554889e54157415641554154534883ec", 18, False),
    0x012094F0: (b"skylinevice_rotating_rows_small", "554889e54157415641554154534883ec", 16, False),
    0x01209740: (b"skylinevice_rotating_rows_select", "554889e54157415641545348833d8505", 24, False),
    0x01208090: (b"skylinevice_rotating_rows_bind_1208090", "554889e54157415641554154534883ec", 276, False),
    0x01209E40: (b"skylinevice_rotating_rows_bind_1209e40", "554889e541574156415541545350488b", 34, False),
    0x0120ACB0: (b"skylinevice_rotating_rows_bind_120acb0", "554889e5415741564155415453504189", 61, True),
    0x0249F9E0: (b"skylinevice_rotating_rows_bind_249f9e0", "554889e5415741564155415453504189", 13, True),
}
LEAVES = (0x01207AB0, 0x012094F0, 0x01209740)
# 01209E40 now has the same entry-cut policy as the other wrappers.
# Caller sites other installers own (existing arms keep precedence): site -> (entry, staged bytes).
PINNED = {
    0x0318D54F: (0x01207AB0, "9090909090"),  # RunInitialFrameSetup upload call, NOP'd (skylinevice_publish_frame_constants bridge)
    0x0318D557: (0x01209740, None),          # RunInitialFrameSetup select call, inside the skylinevice_bind_startup_frame_roots bridge
}
STOCK_AGAIN = (0x01140DDA, 0x01140E17)  # r420-era upload trap thunks removed by r422


def rel8_into(segments, lo, hi):
    """Short jcc/jmp (EB/7x) with a target in [lo, hi): raw byte scan around the window."""
    hits = []
    for base, blob in segments:
        if not base <= lo < base + len(blob):
            continue
        for p in range(max(0, lo - base - 130), min(len(blob) - 2, hi - base + 130)):
            if blob[p] == 0xEB or 0x70 <= blob[p] <= 0x7F:
                t = base + p + 2 + struct.unpack_from("<b", blob, p + 1)[0]
                if lo <= t < hi:
                    hits.append(base + p)
    return hits


def rax_reads(elf, site):
    """First use of rax/eax/al after the call at `site`: True when it is a read."""
    import capstone
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    regs = ("rax", "eax", "ax", "al")
    for ins in md.disasm(elf_bytes(elf, site + 5, 96), site + 5):
        ops = [o.strip() for o in ins.op_str.split(",")] if ins.op_str else []
        named = [o for o in ops if any(re.search(rf"\b{r}\b", o) for r in regs)]
        if ins.mnemonic in ("call", "ret") or (ins.mnemonic == "jmp" and not named):
            return False  # clobbered by the call / not live
        if not named:
            continue
        dest_only = ops and ops[0] in regs and not any(re.search(rf"\b{r}\b", o) for o in ops[1:] for r in regs)
        if ins.mnemonic in ("mov", "movabs", "movzx", "movsxd", "lea", "pop") and dest_only:
            return False
        if ins.mnemonic == "xor" and len(ops) == 2 and ops[0] == ops[1]:
            return False
        return True
    return True


def decode_thunk(staged, thunk, phase_clear):
    code = pe_bytes(staged, thunk, 64)
    at = 0

    def take(hexbytes):
        nonlocal at
        want = bytes.fromhex(hexbytes)
        assert code[at:at + len(want)] == want, (hex(thunk), at, code[at:at + len(want)].hex(), hexbytes)
        at += len(want)

    def rel32(opcode):
        nonlocal at
        take(opcode)
        target = thunk + at + 4 + struct.unpack_from("<i", code, at)[0]
        at += 4
        return target

    take("4883ec18" "4889d1" "4889f2" "4889fe")
    assert rel32("488d3d") == 0, "lea rdi, PE base"
    take("4989e0")
    slot = rel32("ff15")
    take("83f801")
    done = rel32("0f82")
    trap = rel32("0f85")
    if phase_clear:
        assert rel32("e8") == SUB_120A6B0 + PE_DELTA, "call sub_120A6B0"
    assert thunk + at == done, "jb done"
    take("488b0424" "4883c418" "c3")
    assert thunk + at == trap, "jne trap"
    take("0f0b")
    return slot, trap


def emulate(staged, entry, thunk, slot, trap, code_value):
    from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_64, UC_HOOK_CODE
    from unicorn.x86_const import (UC_X86_REG_RAX, UC_X86_REG_RBP, UC_X86_REG_RBX, UC_X86_REG_RCX, UC_X86_REG_RDI,
                                   UC_X86_REG_RDX, UC_X86_REG_RIP, UC_X86_REG_RSI, UC_X86_REG_RSP, UC_X86_REG_R8,
                                   UC_X86_REG_R12, UC_X86_REG_R13, UC_X86_REG_R14, UC_X86_REG_R15)
    base, page = 0x1_0000_0000, 0x1000
    uc = Uc(UC_ARCH_X86, UC_MODE_64)
    mapped = set()

    def load(rva, size):
        for p in range((rva // page) * page, rva + size, page):
            if p not in mapped:
                uc.mem_map(base + p, page)
                uc.mem_write(base + p, pe_bytes(staged, p, page))
                mapped.add(p)
    load(entry + PE_DELTA, 16)
    load(thunk, 64)
    load(slot, 8)
    load(SUB_120A6B0 + PE_DELTA, 1)
    uc.mem_write(base + SUB_120A6B0 + PE_DELTA, b"\xc3")
    stubs, stack, ret = 0x2_0000_0000, 0x3_0000_0000, 0x4_0000_0000
    uc.mem_map(stubs, page)
    uc.mem_map(stack, 0x10000)
    uc.mem_map(ret, page)
    out_value = 0x1122_3344_5566_7700 + code_value
    stub = b"\x48\xb8" + struct.pack("<Q", out_value) + bytes.fromhex("498900") + b"\xb8" + struct.pack("<I", code_value) + b"\xc3"
    uc.mem_write(stubs, stub)
    uc.mem_write(base + slot, struct.pack("<Q", stubs))
    events = []

    def hook(uc_, address, size, _):
        rsp = uc_.reg_read(UC_X86_REG_RSP)
        if address == stubs:
            events.append(("export", uc_.reg_read(UC_X86_REG_RDI) - base, uc_.reg_read(UC_X86_REG_RSI),
                           uc_.reg_read(UC_X86_REG_RDX), uc_.reg_read(UC_X86_REG_RCX),
                           uc_.reg_read(UC_X86_REG_R8) - rsp, rsp % 16))
        elif address == base + SUB_120A6B0 + PE_DELTA:
            events.append(("sub_120A6B0", rsp % 16))
    uc.hook_add(UC_HOOK_CODE, hook)
    saved = {UC_X86_REG_RBX: 0x1111, UC_X86_REG_RBP: 0x2222, UC_X86_REG_R12: 0x3333,
             UC_X86_REG_R13: 0x6666, UC_X86_REG_R14: 0x4444, UC_X86_REG_R15: 0x5555}
    for reg, value in saved.items():
        uc.reg_write(reg, value)
    sp = stack + 0x8000 - 8  # caller pushed its return address: rsp = 8 mod 16 at entry
    uc.mem_write(sp, struct.pack("<Q", ret))
    uc.reg_write(UC_X86_REG_RSP, sp)
    uc.reg_write(UC_X86_REG_RDI, 0xA1A1)
    uc.reg_write(UC_X86_REG_RSI, 0xA2A2)
    uc.reg_write(UC_X86_REG_RDX, 0xA3A3)
    trapped = False
    try:
        uc.emu_start(base + entry + PE_DELTA, ret, count=200)
    except UcError:
        trapped = uc.reg_read(UC_X86_REG_RIP) == base + trap
        if not trapped:
            raise
    restored = all(uc.reg_read(r) == v for r, v in saved.items())
    finished = uc.reg_read(UC_X86_REG_RIP) == ret and uc.reg_read(UC_X86_REG_RSP) == sp + 8
    return events, trapped, finished and restored, uc.reg_read(UC_X86_REG_RAX) == out_value


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--stock-pe", type=Path,
                    default=Path(os.environ.get("SKYLINEVICE_BASELINE_PE", "D:/SkylineVice/target/ps5-boot-current/retail.exe")))
    ap.add_argument("--elf", type=Path, default=Path("D:/SkylineVice/_decomp/ps5-retail/eboot.elf"))
    ap.add_argument("--attach-arg", action="append", default=[], help="extra attach_ps5_arena.py flag (repeatable)")
    args = ap.parse_args()
    elf, stock = args.elf.read_bytes(), args.stock_pe.read_bytes()
    segments = exec_segments(elf)
    sites = {}
    for entry, (_, prefix, count, _) in CUTS.items():
        want = bytes.fromhex(prefix)
        assert elf_bytes(elf, entry, len(want)) == want, f"ELF entry {entry:08X}"
        assert pe_bytes(stock, entry + PE_DELTA, len(want)) == want, f"baseline entry {entry:08X}"
        inner = [s for k in range(1, len(WINDOW)) for s in callers(segments, entry + k)]
        assert not inner, f"rel32 into the {entry:08X} window: {inner}"
        assert not rel8_into(segments, entry + 1, entry + len(WINDOW)), f"rel8 into the {entry:08X} window"
        sites[entry] = sorted(callers(segments, entry))
        assert len(sites[entry]) == count, f"{entry:08X}: {len(sites[entry])} callers"
    for site, (entry, _) in PINNED.items():
        assert site in sites[entry], f"pinned {site:08X}"
    leaf_reads = [s for e in LEAVES for s in sites[e] if elf_bytes(elf, s, 1) == b"\xe8" and rax_reads(elf, s)]
    assert not leaf_reads, "leaf callers read rax: " + " ".join(f"{s:08X}" for s in leaf_reads)
    print("leaf callers: none reads rax after the call; tail-jump wrapper callers get the stock return value")
    with tempfile.TemporaryDirectory() as tmp:
        out = Path(tmp) / "attached.exe"
        subprocess.run([sys.executable, str(ROOT / "tools/title-startup/installers/abi/attach_ps5_arena.py"),
                        str(args.stock_pe), str(out), *args.attach_arg], check=True, cwd=ROOT)
        staged = out.read_bytes()
    # All four wrappers are entry-cut; no original callback branch can execute.
    for site in STOCK_AGAIN:
        assert pe_bytes(staged, site + PE_DELTA, 5) == elf_bytes(elf, site, 5), f"{site:08X} stock call"
    reached = 0
    for entry, entry_sites in sites.items():
        for site in entry_sites:
            got = pe_bytes(staged, site + PE_DELTA, 5)
            if site in PINNED:
                want = PINNED[site][1]
                assert got != elf_bytes(elf, site, 5) and (want is None or got == bytes.fromhex(want)), f"pinned {site:08X} {got.hex()}"
                continue
            assert got == elf_bytes(elf, site, 5), f"caller {site:08X} of {entry:08X} retargeted: {got.hex()}"
            reached += 1
    print(f"callers: {sum(len(v) for v in sites.values())} by ELF scan, {reached} reach the cut entries, "
          f"pinned {sorted(f'{s:08X}' for s in PINNED)} owned by the RunInitialFrameSetup bridges")
    for entry, (export, _, _, phase_clear) in CUTS.items():
        head = pe_bytes(staged, entry + PE_DELTA, 6)
        assert head[0] == 0xE9 and head[5] == 0x90, f"{entry:08X} entry {head.hex()}"
        thunk = entry + PE_DELTA + 5 + struct.unpack_from("<i", head, 1)[0]
        slot, trap = decode_thunk(staged, thunk, phase_clear)
        assert slot == import_slot(staged, export), f"{entry:08X} IAT slot"
        for code_value in (0, 1, 2):
            events, trapped, clean, rax_ok = emulate(staged, entry, thunk, slot, trap, code_value)
            assert events[0] == ("export", 0, 0xA1A1, 0xA2A2, 0xA3A3, 8, 8), (hex(entry), events)
            if code_value == 2:
                assert trapped and len(events) == 1, (hex(entry), code_value, events)
                continue
            want = [("sub_120A6B0", 8)] if code_value == 1 and phase_clear else []
            assert events[1:] == want and clean and rax_ok and not trapped, (hex(entry), code_value, events, clean, rax_ok)
        print(f"{entry:08X} -> {export.decode()}: thunk {thunk:#x}, codes 0/1/2 ok"
              + (" (code 1 calls sub_120A6B0)" if phase_clear else ""))


if __name__ == "__main__":
    main()
