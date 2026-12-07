"""CPU-only fixture for the armed deferred_tiled screen bounds cuts.

Usage: py -3.12 -B tools/title-startup/tests/post/test_ps5_deferred_tiled_bounds.py [--elf E]
Checks the original ELF windows, the four emitted thunks (call target, native
rejoin, stock replay continuation, trap) and that the mode-two and
deferred_tiled_cpu installers leave the owned sites to this owner. Rust side:
cargo test --offline --locked -p skylinevice-arena-host --lib
startup_deferred_tiled_bounds -- --test-threads=1
"""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
_SV_ROOT = _SV_START.parents[1]
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))


import argparse
import mmap
import struct
from pathlib import Path

import capstone as cs

import installers.post.attach_ps5_deferred_tiled_bounds as mod
import installers.post.attach_ps5_deferred_tiled_cpu as cpu
import installers.sched.attach_ps5_row180_mode2_buffers as mode2

SHIFT = 0x10000
BASE, IAT = 0x1000_1000, 0x0F9F_1000
# ELF cut -> (export, native rejoin or None for a replayed publication,
# stock replay continuation, relocated RIP load target or None).
EXPECT = {
    mod.ALIAS_SITE: (mod.PUBLISH, None, 0x062F89B8, 0x0B9AAB10),
    mod.FIRST_RANGE: (mod.RANGE, mod.FIRST_RANGE_REJOIN, 0x062F8A65, None),
    mod.SITE: (mod.DISPATCH, mod.REJOIN, 0x062F9B8A, 0x0B3EFA88),
    mod.TAIL: (mod.RANGE, mod.REJOIN, 0x062F9D94, None),
}


def elf_reader(data):
    p = struct.unpack_from("<Q", data, 0x20)[0]
    stride, count = struct.unpack_from("<HH", data, 0x36)
    segments = []
    for i in range(count):
        kind, _, pos, va, _, n = struct.unpack_from("<II4Q", data, p + stride * i)
        if kind == 1:
            segments.append((va, va + n, pos))

    def read(va, n):
        for start, end, pos in segments:
            if start <= va <= va + n <= end:
                return data[pos + va - start:pos + va - start + n]
        raise ValueError(f"not file-backed ELF: {va:#x}")
    return read


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--elf", type=Path, default=_SV_ROOT / "_decomp/ps5-retail/eboot.elf")
    elf = cli.parse_args().elf
    if not elf.exists():
        elf = Path("D:/SkylineVice/_decomp/ps5-retail/eboot.elf")
    with elf.open("rb") as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
        read_elf = elf_reader(data)
        read = lambda rva, n: read_elf(rva - SHIFT, n)  # noqa: E731
        iats = {name: IAT + 8 * i for i, name in enumerate(mod.EXPORTS)}
        buf, patches = bytearray(), []
        mod.install_tiled_screen_bounds(buf, BASE, iats.__getitem__, lambda *a: patches.append(a), read)
        assert not buf and not patches, "unarmed installer must not patch"
        mod.install_tiled_screen_bounds(buf, BASE, iats.__getitem__, lambda *a: patches.append(a), read,
                                        enable=True)
        assert [p[0] - SHIFT for p in patches] == list(mod.SITES)
        md = cs.Cs(cs.CS_ARCH_X86, cs.CS_MODE_64)
        md.detail = True
        ends = [p[2] for p in patches[1:]] + [BASE + len(buf)]
        for (site, _, start, opcode), end in zip(patches, ends):
            export, rejoin, replay, rip_load = EXPECT[site - SHIFT]
            assert opcode == b"\xe9"
            ins = list(md.disasm(bytes(buf[start - BASE:end - BASE]), start))
            assert sum(i.size for i in ins) == end - start, f"{site:#x}: undecodable thunk"
            call, = [i for i in ins if i.mnemonic == "call"]
            assert call.address + call.size + call.operands[0].mem.disp == iats[export]
            assert ins[-1].mnemonic == "ud2", "refusal must trap at the cut"
            jumps = [i.operands[0].imm - SHIFT for i in ins if i.mnemonic == "jmp"]
            assert replay in jumps and (rejoin is None or rejoin in jumps), (hex(site), jumps)
            if rip_load is not None:
                loads = [i.address + i.size + i.operands[1].mem.disp - SHIFT
                         for i in ins if i.mnemonic == "mov" and "[rip" in i.op_str]
                assert loads and set(loads) == {rip_load}, (hex(site), loads)
        for name, install, args in (("mode-two", mode2.install_row180_mode2_buffers, (read,)),
                                    ("deferred_tiled_cpu", cpu.install_deferred_tiled_cpu, ())):
            sites = []
            install(bytearray(), BASE, lambda _: IAT, lambda *a: sites.append(a[0] - SHIFT), *args,
                    exclude=mod.SITES)
            assert not set(sites) & set(mod.SITES), f"{name} still patches an owned site"
            full = []
            install(bytearray(), BASE, lambda _: IAT, lambda *a: full.append(a[0] - SHIFT), *args)
            assert set(full) - set(sites) <= set(mod.SITES) and set(full) & set(mod.SITES)
    print(f"{len(patches)} armed cuts, {len(buf)} thunk bytes; mode-two/cpu exclusions hold")


if __name__ == "__main__":
    main()
