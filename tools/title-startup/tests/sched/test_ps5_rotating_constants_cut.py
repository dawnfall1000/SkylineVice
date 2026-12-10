"""r420: BindRegularFrameRotatingConstants 01140C00 is an entry cut to a native owner.

Checks on the combined attach of the baseline PE (independent ELF literals):
1. ELF and baseline-PE bytes of 01140C00..01140C18 (``cmp byte [BF04DAC],1; jne; prologue``) and
   of the tail 01140E1C..01140E31 are the stock bytes (no converter ``mov reg, fs:[0]`` shim at the
   cut; the entry ``cmp`` addresses byte_BF04DAC).
2. Exactly the two known rel32 callers exist (0113C99C, 05308C6C) and both are byte-identical in
   the staged PE (they reach the entry cut).
3. The entry holds ``jmp thunk`` + two nops. The thunk is the stock prologue, ``lea rdi,[PE base]``,
   ``call [IAT]`` of the export, ``cmp eax,1``, ``jb 01140E28``, ``je 01140E21``, ``jmp 01140E1C``.
4. Every other byte of the body 01140C07..01140E31 equals the baseline PE (r422: the in-body
   upload calls 01140DDA / 01140E17 are stock again and reach the native 01207AB0 cut).
5. The staged thunk and the stock tail run under unicorn for export codes 0/1/2 with stub export
   and stub ``sub_120A6B0``: ``rdi`` = image base and rsp 16-aligned at both calls; code 0 leaves
   byte_BF04DC0 untouched and skips sub_120A6B0, code 1 sets byte_BF04DC0 only, code 2 calls
   sub_120A6B0 first and then sets byte_BF04DC0; rbx/rbp/r12/r14/r15 and rsp are restored and the
   thunk returns to the caller.

usage: py -3.12 tools/title-startup/tests/sched/test_ps5_rotating_constants_cut.py [--stock-pe PE] [--elf ELF]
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
sys.path.insert(0, str(ROOT / "tools/title-startup/tests/post"))
sys.path.insert(0, str(ROOT / "tools/title-startup/tests/sched"))
from test_ps5_decoration_scene_lists_cut import elf_bytes, import_slot, pe_bytes  # noqa: E402
from test_ps5_renderer_context_cuts import callers, exec_segments  # noqa: E402

PE_DELTA = 0x10000
ENTRY, END = 0x01140C00, 0x01140E31
EXPORT = b"skylinevice_bind_regular_frame_rotating_constants"
HEAD = bytes.fromhex("803da541dc0a01" "0f8523020000" "554889e541574156415453")
TAIL_AT = 0x01140E1C
TAIL = bytes.fromhex("e88f980c00" "c605983fdc0a01" "5b415c415e415f5dc3")
CALLERS = {0x0113C99C, 0x05308C6C}
# In-body call sites another installer retargets (unreachable once the entry is cut): VA -> length.
# r422: none. The old 01140DDA / 01140E17 upload trap thunks are gone (01207AB0 is itself native).
BODY_RETARGETS = {}
PROLOGUE = bytes.fromhex("554889e541574156415453")
SUB_120A6B0 = 0x0120A6B0
FLAG_VA = 0x0BF04DC0


def emulate(staged, thunk, slot, export_code):
    """Runs entry jmp -> thunk -> stock tail; returns (events, flag, regs-restored)."""
    from unicorn import Uc, UC_ARCH_X86, UC_MODE_64, UC_HOOK_CODE
    from unicorn.x86_const import (UC_X86_REG_RAX, UC_X86_REG_RBP, UC_X86_REG_RBX, UC_X86_REG_RDI,
                                   UC_X86_REG_RIP, UC_X86_REG_RSP, UC_X86_REG_R12, UC_X86_REG_R14,
                                   UC_X86_REG_R15)
    base, page = 0x1_0000_0000, 0x1000
    uc = Uc(UC_ARCH_X86, UC_MODE_64)
    mapped = set()

    def load(rva, size):
        for p in range((rva // page) * page, rva + size, page):
            if p not in mapped:
                uc.mem_map(base + p, page)
                uc.mem_write(base + p, pe_bytes(staged, p, page))
                mapped.add(p)
    load(ENTRY + PE_DELTA, 16)
    load(thunk, 64)
    load(TAIL_AT + PE_DELTA, len(TAIL))
    load(slot, 8)
    load(FLAG_VA + PE_DELTA, 1)
    stubs, stack, ret = 0x2_0000_0000, 0x3_0000_0000, 0x4_0000_0000
    uc.mem_map(stubs, page)
    uc.mem_map(stack, 0x10000)
    uc.mem_map(ret, page)
    uc.mem_write(stubs, bytes.fromhex("b8") + struct.pack("<I", export_code) + b"\xc3")
    uc.mem_write(base + slot, struct.pack("<Q", stubs))
    load(SUB_120A6B0 + PE_DELTA, 1)
    uc.mem_write(base + SUB_120A6B0 + PE_DELTA, b"\xc3")
    uc.mem_write(base + FLAG_VA + PE_DELTA, b"\x00")
    events = []

    def hook(uc_, address, size, _):
        rsp = uc_.reg_read(UC_X86_REG_RSP)
        if address == stubs:
            events.append(("export", uc_.reg_read(UC_X86_REG_RDI) - base, rsp % 16))
        elif address == base + SUB_120A6B0 + PE_DELTA:
            flag = uc_.mem_read(base + FLAG_VA + PE_DELTA, 1)[0]
            events.append(("sub_120A6B0", flag, rsp % 16))
    uc.hook_add(UC_HOOK_CODE, hook)
    saved = {UC_X86_REG_RBX: 0x1111, UC_X86_REG_RBP: 0x2222, UC_X86_REG_R12: 0x3333,
             UC_X86_REG_R14: 0x4444, UC_X86_REG_R15: 0x5555}
    for reg, value in saved.items():
        uc.reg_write(reg, value)
    sp = stack + 0x8000 - 8  # caller pushed its return address: rsp = 8 mod 16 at entry
    uc.mem_write(sp, struct.pack("<Q", ret))
    uc.reg_write(UC_X86_REG_RSP, sp)
    uc.reg_write(UC_X86_REG_RAX, 0xDEAD)
    uc.emu_start(base + ENTRY + PE_DELTA, ret, count=200)
    assert uc.reg_read(UC_X86_REG_RIP) == ret, "thunk did not return to the caller"
    restored = all(uc.reg_read(r) == v for r, v in saved.items()) and uc.reg_read(UC_X86_REG_RSP) == sp + 8
    return events, uc.mem_read(base + FLAG_VA + PE_DELTA, 1)[0], restored


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--stock-pe", type=Path,
                    default=Path(os.environ.get("SKYLINEVICE_BASELINE_PE", "D:/SkylineVice/target/ps5-boot-current/retail.exe")))
    ap.add_argument("--elf", type=Path, default=Path("D:/SkylineVice/_decomp/ps5-retail/eboot.elf"))
    ap.add_argument("--attach-arg", action="append", default=[], help="extra attach_ps5_arena.py flag (repeatable)")
    args = ap.parse_args()
    elf, stock = args.elf.read_bytes(), args.stock_pe.read_bytes()
    assert elf_bytes(elf, ENTRY, len(HEAD)) == HEAD, "ELF entry bytes"
    assert pe_bytes(stock, ENTRY + PE_DELTA, len(HEAD)) == HEAD, "baseline entry bytes"
    assert elf_bytes(elf, TAIL_AT, len(TAIL)) == TAIL, "ELF tail bytes"
    assert pe_bytes(stock, TAIL_AT + PE_DELTA, len(TAIL)) == TAIL, "baseline tail bytes"
    # byte_BF04DAC operand of the entry cmp (rip-relative, imm8 follows).
    assert ENTRY + 7 + struct.unpack_from("<i", HEAD, 2)[0] == 0x0BF04DAC
    sites = set(callers(exec_segments(elf), ENTRY))
    assert sites == CALLERS, f"callers {sorted(f'{s:08X}' for s in sites)}"
    with tempfile.TemporaryDirectory() as tmp:
        out = Path(tmp) / "attached.exe"
        subprocess.run([sys.executable, str(ROOT / "tools/title-startup/installers/abi/attach_ps5_arena.py"),
                        str(args.stock_pe), str(out), *args.attach_arg], check=True, cwd=ROOT)
        staged = out.read_bytes()
    for site in CALLERS:
        assert pe_bytes(staged, site + PE_DELTA, 5) == pe_bytes(stock, site + PE_DELTA, 5), f"caller {site:#x} retargeted"
    head = pe_bytes(staged, ENTRY + PE_DELTA, 7)
    assert head[0] == 0xE9 and head[5:] == b"\x90\x90", head.hex()
    thunk = ENTRY + PE_DELTA + 5 + struct.unpack_from("<i", head, 1)[0]
    code = pe_bytes(staged, thunk, 11 + 7 + 6 + 3 + 6 + 6 + 5)
    at = 0
    assert code[at:at + 11] == PROLOGUE, "stock prologue"
    at += 11
    assert code[at:at + 3] == bytes.fromhex("488d3d") and thunk + at + 7 + struct.unpack_from("<i", code, at + 3)[0] == 0, "lea rdi, PE base"
    at += 7
    assert code[at:at + 2] == b"\xff\x15", "call [iat]"
    slot = thunk + at + 6 + struct.unpack_from("<i", code, at + 2)[0]
    assert slot == import_slot(staged, EXPORT), f"IAT slot {slot:#x}"
    at += 6
    assert code[at:at + 3] == bytes.fromhex("83f801"), "cmp eax,1"
    at += 3
    for opcode, target in ((b"\x0f\x82", 0x01140E28), (b"\x0f\x84", 0x01140E21)):
        assert code[at:at + 2] == opcode
        assert thunk + at + 6 + struct.unpack_from("<i", code, at + 2)[0] == target + PE_DELTA, f"{opcode.hex()} target"
        at += 6
    assert code[at] == 0xE9 and thunk + at + 5 + struct.unpack_from("<i", code, at + 1)[0] == TAIL_AT + PE_DELTA, "jmp tail"
    for export_code, want_events, want_flag in (
        (0, [("export", 0, 8)], 0),
        (1, [("export", 0, 8)], 1),
        (2, [("export", 0, 8), ("sub_120A6B0", 0, 8)], 1),
    ):
        events, flag, restored = emulate(staged, thunk, slot, export_code)
        assert events == want_events and flag == want_flag and restored, (export_code, events, flag, restored)
    print("thunk emulation: codes 0/1/2 continue in 01140E28 / 01140E21 / 01140E1C (sub_120A6B0 before byte_BF04DC0); "
          "rdi = image, rsp aligned at both calls, callee-saved registers restored")
    lo = ENTRY + 7
    got, want = pe_bytes(staged, lo + PE_DELTA, END - lo), pe_bytes(stock, lo + PE_DELTA, END - lo)
    allowed = {va + i for va, n in BODY_RETARGETS.items() for i in range(n)}
    patched = [lo + i for i, (a, b) in enumerate(zip(got, want)) if a != b and lo + i not in allowed]
    assert not patched, "patched inside 01140C00: " + " ".join(f"{va:08X}" for va in patched[:16])
    print(f"01140C00 entry cut -> {EXPORT.decode()}: callers {sorted(f'{s:08X}' for s in CALLERS)} reach the entry; "
          f"thunk {thunk:#x}; body {END - lo:#x} bytes stock except {sorted(f'{s:08X}' for s in BODY_RETARGETS)}")


if __name__ == "__main__":
    main()
