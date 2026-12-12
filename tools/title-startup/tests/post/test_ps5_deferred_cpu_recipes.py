"""Check the staged deferred recipe, lookup group and particle clear continuations."""
import argparse
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "tools/title-startup/tests/sched"))
from test_ps5_hair_region_cuts import (
    BASE, SCRATCH, SHIFT, STACK, Emu, base_regs, check_window, elf_bytes, jump_target, pe_bytes, preserved,
)

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_RSP


ENTRY = 0x02530892
STOCK = 0x0253089C
NATIVE = 0x02530A08
COOKIE = 0x0A3E9FA8
EXPORT = b"skylinevice_prepare_deferred_cpu_recipes"


def verify_lookup_groups(elf, stock, staged):
    export = b"skylinevice_draw_deferred_lookup_group"
    bind = 0x01208090 + SHIFT
    assert pe_bytes(staged, bind, 1) == b"\xe9", "expected the rotating-row entry cut"
    for group, (site, flush) in enumerate((
        (0x06F6A433, 0x06F6AE0A), (0x06F6AE43, 0x06F6B1E7),
        (0x06F6B220, 0x06F6B5AD), (0x06F6B5E6, 0x06F6B987),
    )):
        check_window(elf, stock, site, "488b98d8ffffff")
        thunk = jump_target(staged, site, 7)
        for va, size in [(site - 5, 5), (site + 7, 8), (flush, 15)]:
            original = elf_bytes(elf, va, size)
            assert pe_bytes(stock, va + SHIFT, size) == pe_bytes(staged, va + SHIFT, size) == original
        assert elf_bytes(elf, site - 5, 5) == bytes.fromhex("be01000000")
        for va, target in [(site + 7, 0x01208090), (flush, 0x01202760)]:
            call = elf_bytes(elf, va, 8)
            assert call[:4] == bytes.fromhex("4889dfe8")
            assert va + 8 + struct.unpack("<i", call[4:])[0] == target
        assert elf_bytes(elf, flush + 8, 2) == b"\xc6\x05" and elf_bytes(elf, flush + 14, 1) == b"\x01"
        code = pe_bytes(staged, thunk, 0x800)
        failure = thunk + code.index(bytes.fromhex("4883c41083f8010f84")) + 13
        assert pe_bytes(staged, failure, 2) == b"\x0f\x0b"
        for primary, status in [(BASE + SCRATCH, 0), (0, 1), (0, 0), (0, 2)]:
            emu = Emu(staged, thunk, answers={export: status}, exports=(export,))
            regs = base_regs()
            tls = BASE + SCRATCH + 0x2000
            regs.update(rax=tls, rsi=1)
            emu.mu.mem_write(tls - 0x28, struct.pack("<Q", primary))
            # The installed bind entry is the call destination. In isolation
            # clobber RAX there to exercise TLS preservation in the caller.
            emu.mu.mem_write(BASE + bind, bytes.fromhex("b8efbeaddec3"))
            rows = []

            def observe(uc, address, size, data):
                if address == BASE + bind:
                    rows.append((emu.reg("rdi"), emu.reg("rsi"), uc.reg_read(UC_X86_REG_RSP), len(emu.calls)))

            emu.mu.hook_add(UC_HOOK_CODE, observe)
            stop = emu.run(regs, {site + 7 + SHIFT, flush + SHIFT, failure}, flags=0x247)
            assert emu.mu.reg_read(UC_X86_REG_RSP) == BASE + STACK
            assert emu.reg("rbx") == primary
            if primary:
                assert stop == site + 7 + SHIFT and not rows and not emu.calls
                preserved(emu, regs, except_=("rbx",))
                assert emu.flags() == 0x247
            else:
                assert rows == [(0, 1, BASE + STACK - 24, 0)]
                assert len(emu.calls) == 1 and emu.calls[0][:4] == (export, BASE, group, tls)
                assert emu.calls[0][7] == 8
                assert stop == (flush + SHIFT if status == 1 else failure)
    print("Deferred lookup groups verified live replay, null bind, native draws and failure stops")


def verify_particle_append_clear(elf, stock, staged):
    site, rejoin = 0x06F6D282, 0x06F6D3D8
    export = b"skylinevice_dispatch_particle_append_clear"
    check_window(elf, stock, site, "448bb010210100")
    thunk = jump_target(staged, site, 7)
    for va, raw in (
        (site + 7, "4b8b1cf74885db0f847f1e0000"),
        (0x06F6D3C0, "4889dfbe08000000ba01000000b901000000ff9068010000"),
        (rejoin, "48833de0c8470300488b1da188e705"),
    ):
        check_window(elf, stock, va, raw)
        assert pe_bytes(staged, va + SHIFT, len(raw) // 2) == bytes.fromhex(raw)
    code = pe_bytes(staged, thunk, 0x800)
    # Locate the failure target from the status branch, not from arbitrary
    # displacement bytes that might contain the same opcode.
    branch_end = code.index(bytes.fromhex("83f8010f85")) + 9
    reject = branch_end + struct.unpack_from("<i", code, branch_end - 4)[0]
    trap = bytes.fromhex("9d488da424800000000f0b")
    failure = thunk + code.index(trap, reject) + len(trap) - 2
    for ctx, result in [(BASE + SCRATCH, 0), (0, 1), (0, 0), (0, 2), (0, 0x101)]:
        emu = Emu(staged, thunk, answers={export: result}, exports=(export,))
        regs = base_regs()
        regs.update(rax=ctx, r14=0xfeedface_01234567)
        if ctx:
            emu.mu.mem_write(ctx + 0x12110, struct.pack("<I", 0x89abcdef))
        stop = emu.run(regs, {site + 7 + SHIFT, rejoin + SHIFT, failure}, flags=0x247)
        if ctx:
            assert stop == site + 7 + SHIFT and not emu.calls
            regs["r14"] = 0x89abcdef  # mov r14d zero-extends the live dword
        else:
            assert len(emu.calls) == 1 and emu.calls[0][:2] == (export, BASE)
            assert emu.calls[0][7] == 8
            assert stop == (rejoin + SHIFT if result == 1 else failure)
        preserved(emu, regs)
        assert emu.flags() == 0x247
    print("Particle append clear verified live replay, native dispatch and failure stops")


def verify(elf, stock, staged):
    check_window(elf, stock, ENTRY, "8a40138843174c897b18")
    thunk = jump_target(staged, ENTRY, STOCK - ENTRY)
    # Both the fixed-state prefix and old hook site are stock. The native
    # continuation executes the original cookie check.
    for site, count in [(ENTRY - 24, 24), (STOCK, 16), (NATIVE, 8)]:
        raw = elf_bytes(elf, site, count)
        assert raw == pe_bytes(stock, site + SHIFT, count) == pe_bytes(staged, site + SHIFT, count)
    for result in (0, 1):
        emu = Emu(staged, thunk, answers={EXPORT: result}, exports=(EXPORT,))
        regs = base_regs()
        packet = BASE + SCRATCH
        # The native arm must not even attempt the [rax+13h] load.
        regs.update(rbx=packet, rax=1 if result else packet + 0x200, r15=0)
        emu.mu.mem_write(packet + 0x17, bytes([0xcd]) * 9)
        emu.mu.mem_write(BASE + COOKIE + SHIFT, struct.pack("<Q", 0x778899))
        if not result:
            emu.mu.mem_write(regs["rax"] + 0x13, bytes([0x0a]))
        rejoin = emu.run(regs, {STOCK + SHIFT, NATIVE + SHIFT})
        assert len(emu.calls) == 1
        assert emu.calls[0][:5] == (EXPORT, BASE, 0, regs["rdx"], packet)
        if result:
            assert rejoin == NATIVE + SHIFT
            assert emu.mem(SCRATCH + 0x17, 9) == bytes([0xcd]) * 9
            regs["rcx"] = 0x778899
        else:
            assert rejoin == STOCK + SHIFT
            assert emu.mem(SCRATCH + 0x17, 9) == bytes([0x0a]) + bytes(8)
            regs["rax"] = (regs["rax"] & ~0xff) | 0x0a
        preserved(emu, regs)
    print("Deferred lighting stage zero verified stock replay and native rejoin")
    verify_lookup_groups(elf, stock, staged)
    verify_particle_append_clear(elf, stock, staged)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--staged", type=Path, required=True)
    parser.add_argument("--stock-pe", type=Path, default=ROOT / "target/ps5-boot-current/retail.exe")
    parser.add_argument("--elf", type=Path, default=ROOT / "_decomp/ps5-retail/eboot.elf")
    args = parser.parse_args()
    verify(args.elf.read_bytes(), args.stock_pe.read_bytes(), args.staged.read_bytes())
