"""r409: BeginRenderPhaseJob 011F6070 and EndRenderPhaseJob 011F61E0 are entry cuts to the shared native pair.

Checks on the combined attach of the baseline PE (independent ELF literals):
1. The ELF entry bytes of both functions and every rel32 call/jump to them (all callers, whole
   executable segments) are stock ELF bytes; the caller windows are not patched by the attach
   (the call sites and their return continuation are byte-identical to the baseline PE).
2. Each entry holds ``jmp thunk`` + nop padding; the thunk is ``lea rcx|rdi,[PE base]; jmp [IAT slot]``
   of the matching export; every other byte of both bodies equals the baseline PE.

usage: py -3.12 tools/title-startup/tests/sched/test_ps5_render_phase_cuts.py [--stock-pe PE] [--elf ELF] [--staged PE]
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
from test_ps5_decoration_scene_lists_cut import elf_bytes, import_slot, pe_bytes  # noqa: E402

PE_DELTA = 0x10000
ENTRY_BYTES = bytes.fromhex("554889e54157")
BEGIN, BEGIN_END = 0x011F6070, 0x011F61B3
END, END_END = 0x011F61E0, 0x011F6F5B
CUTS = (
    (BEGIN, BEGIN_END, b"skylinevice_begin_render_phase_job", bytes.fromhex("488d0d")),
    (END, END_END, b"skylinevice_end_render_phase_job", bytes.fromhex("488d3d")),
)
MIN_CALLERS = {BEGIN: 33, END: 58}


def exec_segments(elf):
    phoff, = struct.unpack_from("<Q", elf, 0x20)
    ent, num = struct.unpack_from("<HH", elf, 0x36)
    out = []
    for i in range(num):
        t, flags, off, v, _, fs, _, _ = struct.unpack_from("<IIQQQQQQ", elf, phoff + ent * i)
        if t == 1 and flags & 1:
            out.append((v, elf[off:off + fs]))
    return out


def callers(segments, target):
    """VAs of every `call/jmp rel32` to `target`."""
    found = []
    for base, blob in segments:
        for m in re.finditer(b"[\xe8\xe9]", blob):
            p = m.start()
            if p + 5 <= len(blob) and base + p + 5 + struct.unpack_from("<i", blob, p + 1)[0] == target:
                found.append(base + p)
    return found


def verify_phase_bind(elf, stock, staged):
    from test_ps5_hair_region_cuts import (
        BASE, SCRATCH, ZF, Emu, base_regs, check_window, jump_target, preserved)

    va, original = 0x00937EBE, "4a3944eb40"
    check_window(elf, stock, va, original)
    thunk = jump_target(staged, va, 5)
    live, done = PE_DELTA + 0x00937EC3, PE_DELTA + 0x00937F2E
    assert pe_bytes(staged, live, 2) == bytes.fromhex("7469")
    assert pe_bytes(staged, done, 8) == bytes.fromhex("48833d321eab0900")
    code = pe_bytes(staged, thunk, 0x800)
    reject = thunk + code.index(b"\x0f\x0b", code.index(bytes.fromhex(original)) + 10)
    export = b"skylinevice_phase_bind_texture"
    stops = {live, done, reject}
    for record in (0x10_1E42_7380, 0):
        regs = base_regs()
        regs.update(rbx=0, rax=record, r15=0xABCD07DC, r13=0x7DC >> 2)
        for answer in (1, 0, 2):
            emu = Emu(staged, thunk, {export: answer}, exports=(export,))
            assert emu.run(regs, stops) == (done if answer == 1 else reject)
            preserved(emu, regs)
            assert [c[:4] for c in emu.calls] == [(export, 0x7DC, record, BASE)]
            assert emu.calls[0][7] == 8
        regs["rbx"] = BASE + SCRATCH
        for old in (record, record ^ 8):
            emu = Emu(staged, thunk, exports=(export,))
            emu.mu.mem_write(regs["rbx"] + 0xFF8, struct.pack("<Q", old))
            assert emu.run(regs, stops) == live
            preserved(emu, regs)
            assert not emu.calls and bool(emu.flags() & ZF) == (old == record)


def verify_structured_binds(elf, stock, staged):
    from test_ps5_hair_region_cuts import (
        BASE, SCRATCH, Emu, base_regs, check_window, jump_target, preserved)

    export = b"skylinevice_phase_bind_structured"
    context, slot, ptr, count = BASE + SCRATCH, 0x31, 0x10_3210_8000, 0x1234
    for va, rejoin, stride in (
        (0x001A9774, 0x001A97A8, 64), (0x001A9832, 0x001A9866, 64),
        (0x001A9ED9, 0x001A9F08, 16), (0x001A9F91, 0x001A9FC0, 16),
        (0x001ADA25, 0x001ADA55, 4),
    ):
        regs = base_regs()
        regs.update(rax=0x11223344AB, rcx=slot * 32, r13=ptr)
        if stride == 64:
            original, dest = "488d940b40e80100", "rdx"
            regs.update(rbx=context, r14=slot, r10=0xABCD00000000 | count)
        elif stride == 4:
            original, dest = "498d8c0c40e80100", "rcx"
            regs.update(r12=context, rbx=0xABC000000000 | slot, r15=0xABCD00000000 | count)
        else:
            original, dest = "498d8c0e40e80100", "rcx"
            regs.update(r14=context, r15=slot, rdx=0xABCD00000000 | count)
        check_window(elf, stock, va, original)
        thunk = jump_target(staged, va, 8)
        replay, done = va + PE_DELTA + 8, rejoin + PE_DELTA
        assert pe_bytes(staged, replay, done - replay) == pe_bytes(stock, replay, done - replay)
        assert pe_bytes(staged, done, 10) == bytes.fromhex("b901000000c4e2f9f7c1")
        code = pe_bytes(staged, thunk, 0x800)
        reject = thunk + code.index(b"\x0f\x0b", code.index(bytes.fromhex(original)) + 13)
        for answer, expected in ((1, done), (0, replay), (2, reject)):
            emu = Emu(staged, thunk, {export: answer}, exports=(export,))
            assert emu.run(regs, {done, replay, reject}, flags=0x243) == expected
            preserved(emu, regs, (dest,) if answer == 0 else ())
            assert emu.flags() == 0x243
            if answer == 0:
                assert emu.reg(dest) == context + regs["rcx"] + 0x1E840
            assert [c[:6] for c in emu.calls] == [(export, context, slot, ptr, count, stride)]
            assert emu.calls[0][7] == 8


def verify_shared_structured_bind(elf, stock, staged):
    from test_ps5_hair_region_cuts import (
        BASE, SCRATCH, Emu, base_regs, check_window, jump_target, preserved)

    va = 0x009365CA
    original = "4189470841c7470c04520000"
    rest = "45893749c1ee20410fb7c609c141894f044585c0750841c7470c04520030"
    dirty = "80e303b801000000c4e2e1f7c048094720"
    check_window(elf, stock, va, original + rest + dirty)
    thunk = jump_target(staged, va, 12)
    replay, done = va + PE_DELTA + 12, 0x009365F4 + PE_DELTA
    assert pe_bytes(staged, replay, len(rest + dirty) // 2) == bytes.fromhex(rest + dirty)
    code = pe_bytes(staged, thunk, 0x800)
    reject = thunk + code.index(b"\x0f\x0b", code.index(bytes.fromhex(original)) + 17)
    export = b"skylinevice_phase_bind_structured"
    regs = base_regs()
    regs.update(rdi=BASE + SCRATCH, rbx=0xABC0000001C7, r14=0x10_3210_8000,
                rax=0xABCD00001234, r8=24)
    for answer, expected in ((1, done), (0, replay), (2, reject)):
        regs["r15"] = BASE + SCRATCH + 0x200 if answer == 0 else 0
        emu = Emu(staged, thunk, {export: answer}, exports=(export,))
        assert emu.run(regs, {done, replay, reject}, flags=0x243) == expected
        preserved(emu, regs)
        assert emu.flags() == 0x243
        assert [c[:6] for c in emu.calls] == [(export, regs["rdi"], 0x71, regs["r14"], 0x1234, 24)]
        assert emu.calls[0][7] == 8
        if answer == 0:
            assert emu.mem(SCRATCH + 0x208, 8) == struct.pack("<II", 0x1234, 0x5204)


def verify_synthesized_views(elf, stock, staged):
    from test_ps5_hair_region_cuts import (
        BASE, SCRATCH, Emu, base_regs, check_window, jump_target, preserved)

    mask = b"skylinevice_row180_synthesized_native_mask"
    export = b"skylinevice_row180_synthesized_view_record"
    mask_slot = BASE + import_slot(staged, mask)
    for va, member in (
        (0x001ADAFE, 1), (0x001ADBA7, 3), (0x0091D24B, 1), (0x0091D2E2, 3),
        (0x0091D374, 3), (0x0092F0A5, 1), (0x0092F13C, 3), (0x0092F22E, 3),
        (0x06340048, 1), (0x063400B5, 3), (0x0634A102, 1), (0x0634A1DB, 3),
        (0x0653AA63, 3), (0x0654027D, 3),
    ):
        dest = "rax" if va in (0x0634A1DB, 0x0654027D) else "rcx"
        load = "488b05" if dest == "rax" else "488b0d"
        cell = 0x0C08BAF8 if member == 1 else 0x0C08BB08
        check_window(elf, stock, va, load + struct.pack("<i", cell - va - 7).hex())
        thunk = jump_target(staged, va, 7)
        done = va + PE_DELTA + 7
        code = pe_bytes(staged, thunk, 0x800)
        end = bytes.fromhex("9d488da424800000000f0b")
        reject = thunk + code.index(end) + len(end) - 2
        regs = base_regs()
        record, original = 0x10_3210_8000, 0x10_5400_1000
        for native, answer in ((False, 0), (True, record), (True, 0)):
            emu = Emu(staged, thunk, {export: answer}, exports=(export,))
            emu.mu.mem_write(mask_slot, struct.pack("<Q", BASE + SCRATCH))
            bit = 1 << member
            emu.mu.mem_write(BASE + SCRATCH, bytes([bit if native else 0xFF ^ bit]))
            emu.mu.mem_write(BASE + PE_DELTA + cell, struct.pack("<Q", original))
            failed = native and not answer
            assert emu.run(regs, {done, reject}, flags=0x243) == (reject if failed else done)
            preserved(emu, regs, () if failed else (dest,))
            assert emu.flags() == 0x243
            if native:
                assert [c[:3] for c in emu.calls] == [(export, BASE, member)]
                assert emu.calls[0][7] == 8
            else:
                assert not emu.calls
            if not failed:
                assert emu.reg(dest) == (record if native else original)


def verify_proxy_draw_mode(elf, stock, staged):
    from test_ps5_hair_region_cuts import (
        BASE, CALLER_RET, ENTRY_SP, SCRATCH, Emu, base_regs, check_window,
        jump_target, preserved)
    from unicorn.x86_const import UC_X86_REG_GS_BASE, UC_X86_REG_RSP

    va = 0x002F4EF0
    original = "554889e54157415641554154534883e4e04881ece0010000"
    check_window(elf, stock, va, original)
    thunk = jump_target(staged, va, 24)
    replay = va + PE_DELTA + 24
    code = pe_bytes(staged, thunk, 0x800)
    reject = thunk + code.index(b"\x0f\x0b", code.index(bytes.fromhex(original)) + 29)
    export = b"skylinevice_proxy_draw_mode"
    regs = base_regs()
    regs["rdi"] = 0x10_3210_8000
    gs = BASE + SCRATCH
    slots, block = gs + 0x1000, gs + 0x2000
    for answer in (0, 1, 2, 3, 4, 0xFFFFFFFF):
        emu = Emu(staged, thunk, {export: answer}, exports=(export,))
        emu.mu.reg_write(UC_X86_REG_GS_BASE, gs)
        emu.mu.mem_write(gs + 0x58, struct.pack("<Q", slots))
        emu.mu.mem_write(BASE + 0x0F621028, struct.pack("<I", 7))
        emu.mu.mem_write(slots + 7 * 8, struct.pack("<Q", block))
        emu.mu.mem_write(BASE + ENTRY_SP, struct.pack("<Q", BASE + CALLER_RET))
        hit = emu.run(regs, {CALLER_RET, replay, reject}, rsp=ENTRY_SP, flags=0x243)
        assert [c[:4] for c in emu.calls] == [(export, BASE, regs["rdi"], block + 0x1340)]
        assert emu.calls[0][7] == 8
        if answer < 3:
            assert hit == CALLER_RET and emu.reg("rax") == answer
            preserved(emu, regs, ("rax",))
            assert emu.flags() == 0x243
        else:
            assert hit == (replay if answer == 3 else reject)
            expected = regs.copy()
            sp = BASE + ENTRY_SP
            if answer == 3:
                expected["rbp"] = sp - 8
                for i, name in enumerate(("rbp", "r15", "r14", "r13", "r12", "rbx"), 1):
                    assert emu.mem(ENTRY_SP - i * 8, 8) == struct.pack("<Q", regs[name])
                sp = ((sp - 48) & ~31) - 0x1E0
            else:
                assert emu.flags() == 0x243
            assert emu.mu.reg_read(UC_X86_REG_RSP) == sp
            assert all(emu.reg(name) == value for name, value in expected.items())


def verify_proxy_primary_draw(elf, stock, staged):
    from test_ps5_hair_region_cuts import (
        BASE, STACK, Emu, base_regs, check_window, jump_target, preserved)
    from installers.prim.attach_ps5_world_items import proxy_primary_thunk

    va = 0x001AE14C
    check_window(elf, stock, va, "8b4f50eb07")
    for address, original in (
        (0x001AE151, "85f674238b4f78"),  # alternate branch
        (0x001AE158, "4989fc2b0d2f0c210e"),
        (0x001AE171, "e8fa0e2406"),      # call 063EF070
        (0x001AE1E2, "e83964e6ff"),      # call 00014620
        (0x001AE23D, "48833d7bba230a00"),
        (0x001AE255, "4c8ba570ffffff"),
    ):
        check_window(elf, stock, address, original)
        assert pe_bytes(staged, address + PE_DELTA, len(original) // 2) == bytes.fromhex(original), hex(address)

    thunk = jump_target(staged, va, 5)
    export = b"skylinevice_proxy_primary_draw"
    expected = proxy_primary_thunk(thunk, import_slot(staged, export))
    assert pe_bytes(staged, thunk, len(expected)) == expected and expected[-2:] == b"\x0f\x0b"
    reject = thunk + len(expected) - 2
    replay, cleanup = 0x001AE158 + PE_DELTA, 0x001AE23D + PE_DELTA
    table, packet, geometry = 0x10A0046E090, 0x7EE59C3E0, 0x1085C043980
    regs = base_regs()
    regs.update(rdi=table, r15=packet, rbx=0xABCDEF0100000007, rsi=0x1234567800000003,
                rcx=0xFFFFEEEE11112222)
    for answer in (0, 1, 2, 0xFFFFFFFF):
        emu = Emu(staged, thunk, {export: answer}, exports=(export,))
        emu.mu.mem_write(regs["rbp"] - 0x38, struct.pack("<Q", geometry))
        if answer == 0:
            # Only stock can load the original table field.
            emu.mu.mem_map(table & ~0xFFF, 0x1000)
            emu.mu.mem_write(table + 0x50, struct.pack("<I", 0xFEED5678))
        hit = emu.run(regs, {replay, cleanup, reject}, flags=0x243)
        assert emu.calls == [(export, BASE, table, packet, geometry, 7, 3, 8)]
        assert hit == (replay if answer == 0 else cleanup if answer == 1 else reject)
        preserved(emu, {**regs, "rcx": 0xFEED5678} if answer == 0 else regs)
        assert emu.flags() == 0x243
        assert emu.mem(STACK + 0x100 - 0x38, 8) == struct.pack("<Q", geometry)


def verify_proxy_cleared_draw(elf, stock, staged):
    from unicorn import UC_HOOK_CODE
    from unicorn.x86_const import UC_X86_REG_RSP
    from test_ps5_hair_region_cuts import (
        BASE, REG, STACK, Emu, base_regs, check_window, jump_target, preserved)
    from installers.prim.attach_ps5_world_items import (
        proxy_clear_native_thunk, proxy_cleared_thunk)

    for address, original in (
        (0x063EF337, "4885c07423"),
        (0x063EF38E, "c4c17a7e84242ce70100"),
        (0x001AE180, "498b07f680a400000004750f"),
    ):
        check_window(elf, stock, address, original)
        assert pe_bytes(staged, address + PE_DELTA, len(original) // 2) == bytes.fromhex(original)

    def verify(va, original, build, export):
        check_window(elf, stock, va, original)
        thunk = jump_target(staged, va, len(original) // 2)
        code = build(thunk, import_slot(staged, export))
        assert pe_bytes(staged, thunk, len(code)) == code and code[-2:] == b"\x0f\x0b"
        return thunk, thunk + len(code) - 2

    native = b"skylinevice_proxy_clear_native"
    thunk, _ = verify(0x063EF330, "498b8568010000", proxy_clear_native_thunk, native)
    stock_pc, tail = 0x063EF337 + PE_DELTA, 0x063EF38E + PE_DELTA
    for answer in (0, 1):
        regs = base_regs()
        regs.update(r12=0x1010804560, r13=0x10A153C000)
        emu = Emu(staged, thunk, {native: answer}, exports=(native,))
        if not answer:  # no readable pass+168h on the native arm
            emu.mu.mem_map(regs["r13"], 0x1000)
            emu.mu.mem_write(regs["r13"] + 0x168, struct.pack("<Q", 0xF123456789))
        hit = emu.run(regs, {stock_pc, tail}, flags=0x243)
        assert hit == (tail if answer else stock_pc)
        assert len(emu.calls) == 1 and emu.calls[0][:2] == (native, regs["r12"])
        assert emu.calls[0][-1] == 8
        preserved(emu, regs if answer else {**regs, "rax": 0xF123456789})
        assert emu.flags() == 0x243

    export = b"skylinevice_proxy_cleared_draw"
    thunk, reject = verify(0x001AE178, "4989fce8e0102406", proxy_cleared_thunk, export)
    clear, replay, cleanup = 0x063EF260 + PE_DELTA, 0x001AE180 + PE_DELTA, 0x001AE23D + PE_DELTA
    table, packet, geometry = 0x10A0046E090, 0x7EE59C3E0, 0x1085C043980
    for answer in (0, 1, 2, 0xFFFFFFFF):
        regs = base_regs()
        regs.update(rdi=table, r15=packet, rbx=0xABCDEF0100000007)
        emu = Emu(staged, thunk, {export: answer}, exports=(export,))
        emu.mu.mem_write(regs["rbp"] - 0x38, struct.pack("<Q", geometry))
        emu.mu.mem_write(BASE + clear, b"\xc3")
        seen = []
        clobbers = {"rdi": 0x1234, "rax": 0x5678, "rsi": 0x9ABC, "rcx": 0x1234ABCD}

        def clear_call(mu, address, size, data):
            seen.append((emu.reg("r12"), emu.reg("rdi"), mu.reg_read(UC_X86_REG_RSP),
                         emu.mem(STACK - 8, 8), len(emu.calls)))
            for reg, value in clobbers.items():
                mu.reg_write(REG[reg], value)

        emu.mu.hook_add(UC_HOOK_CODE, clear_call, begin=BASE + clear, end=BASE + clear)
        hit = emu.run(regs, {replay, cleanup, reject}, flags=0x243)
        assert seen == [(table, table, BASE + STACK - 8, struct.pack("<Q", BASE + thunk + 8), 0)]
        assert len(emu.calls) == 1 and emu.calls[0][:6] == (export, BASE, table, packet, geometry, 7)
        assert emu.calls[0][-1] == 8
        assert hit == (replay if answer == 0 else cleanup if answer == 1 else reject)
        preserved(emu, {**regs, **clobbers, "r12": table})
        assert emu.flags() == 0x243


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--stock-pe", type=Path,
                    default=Path(os.environ.get("SKYLINEVICE_BASELINE_PE", "D:/SkylineVice/target/ps5-boot-current/retail.exe")))
    ap.add_argument("--elf", type=Path, default=Path("D:/SkylineVice/_decomp/ps5-retail/eboot.elf"))
    ap.add_argument("--staged", type=Path)
    args = ap.parse_args()
    elf, stock = args.elf.read_bytes(), args.stock_pe.read_bytes()
    segments = exec_segments(elf)
    if args.staged:
        staged = args.staged.read_bytes()
    else:
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "attached.exe"
            subprocess.run([sys.executable, str(ROOT / "tools/title-startup/installers/abi/attach_ps5_arena.py"),
                            str(args.stock_pe), str(out)], check=True, cwd=ROOT)
            staged = out.read_bytes()
    verify_phase_bind(elf, stock, staged)
    verify_structured_binds(elf, stock, staged)
    verify_shared_structured_bind(elf, stock, staged)
    verify_synthesized_views(elf, stock, staged)
    verify_proxy_draw_mode(elf, stock, staged)
    verify_proxy_primary_draw(elf, stock, staged)
    verify_proxy_cleared_draw(elf, stock, staged)
    for entry, end, export, lea in CUTS:
        assert elf_bytes(elf, entry, len(ENTRY_BYTES)) == ENTRY_BYTES, f"ELF entry {entry:#x}"
        assert pe_bytes(stock, entry + PE_DELTA, len(ENTRY_BYTES)) == ENTRY_BYTES, f"baseline entry {entry:#x}"
        sites = callers(segments, entry)
        assert len(sites) >= MIN_CALLERS[entry], f"{entry:#x}: only {len(sites)} callers"
        for site in sites:
            assert pe_bytes(staged, site + PE_DELTA, 5) == pe_bytes(stock, site + PE_DELTA, 5), f"caller {site:#x} patched"
        head = pe_bytes(staged, entry + PE_DELTA, len(ENTRY_BYTES))
        assert head[0] == 0xE9 and head[5:] == b"\x90" * (len(ENTRY_BYTES) - 5), head.hex()
        thunk = entry + PE_DELTA + 5 + struct.unpack_from("<i", head, 1)[0]
        body = pe_bytes(staged, thunk, 13)
        assert body[:3] == lea and thunk + 7 + struct.unpack_from("<i", body, 3)[0] == 0, "lea of the PE base"
        assert body[7:9] == b"\xff\x25", "tail jump through the IAT"
        slot = thunk + 13 + struct.unpack_from("<i", body, 9)[0]
        assert slot == import_slot(staged, export), f"IAT slot {slot:#x} for {export!r}"
        lo = entry + len(ENTRY_BYTES)
        got, want = pe_bytes(staged, lo + PE_DELTA, end - lo), pe_bytes(stock, lo + PE_DELTA, end - lo)
        patched = [lo + i for i, (a, b) in enumerate(zip(got, want)) if a != b]
        assert not patched, f"patched inside {entry:#x}: " + " ".join(f"{va:08X}" for va in patched[:16])
        print(f"{entry:08X} entry cut -> {export.decode()}; {len(sites)} callers stock; body {end - lo:#x} bytes stock")


if __name__ == "__main__":
    main()
