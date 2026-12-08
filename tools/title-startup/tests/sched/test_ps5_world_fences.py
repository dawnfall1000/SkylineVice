"""GPU-free check of the phase-2 'world' fences (row-181 terrain/PED, depth pyramid).

usage: py -3.12 -B tools/title-startup/tests/sched/test_ps5_world_fences.py [ELF]

* every class-4 reader still holds its stock bytes in the ELF and gets exactly one fence;
* each RIP-relative fence loads the cell the stock instruction addresses (mov rsi,[cell])
  and calls the world predicate import;
* the former creation arms and retire hooks (deleted in phase 2) are not patched.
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

import struct

from installers.prim.attach_ps5_txd_views import _SAVE
from installers.sched import attach_ps5_row181_terrain_ped as world
from installers.vkcore import attach_ps5_depth_pyramid_companion as pyramid

ELF = _SV_sys.argv[1] if len(_SV_sys.argv) > 1 else "D:/SkylineVice/_decomp/ps5-retail/eboot.elf"
PE_SHIFT = 0x10000
IAT = 0x2000_0000          # fake import slot of skylinevice_world_record_native
BASE = 0x1800_0000         # fake scene-code RVA

# Deleted in phase 2: terrain/PED creation calls and retire loads, the depth-pyramid
# root call and its retire load (ELF VAs).
DELETED = (
    0x0643D7C2, 0x0643D84C, 0x0643DA2A, 0x0643DA99, 0x05B9913C, 0x05B99165, 0x05B991EB, 0x05B99207,
    0x02996272, 0x029962A4, 0x029962D8, 0x029962FD,
    0x0643EC06, 0x0643EC22, 0x0643E7E5, 0x0643E843, 0x05B9C018, 0x05B9C07F, 0x05B9C092, 0x05B9C0EE,
    0x0643E8DF, 0x0643E93B, 0x0643E94E, 0x0643E9AA,
    0x032E7060, 0x0643E35D, 0x013533F4, 0x01353420, 0x01353897, 0x013538C3, 0x01353FB3, 0x01353FCB,
    0x013540FD, 0x01354111,
    0x01BC7B33, 0x064DE2A3, 0x0021C5CA, 0x0021CC0A, 0x06448A2B,
)


def elf_reader(path):
    data = open(path, "rb").read()
    phoff, = struct.unpack_from("<Q", data, 0x20)
    size, count = struct.unpack_from("<HH", data, 0x36)
    segments = []
    for i in range(count):
        kind, _, offset, va, _, filesz, _, _ = struct.unpack_from("<IIQQQQQQ", data, phoff + i * size)
        if kind == 1:
            segments.append((va, filesz, offset))

    def read(pe_rva, length):
        va = pe_rva - PE_SHIFT
        for start, filesz, offset in segments:
            if start <= va and va + length <= start + filesz:
                return data[offset + va - start:offset + va - start + length]
        raise ValueError(f"ELF {va:#x} unmapped")
    return read


def main():
    read = elf_reader(ELF)
    code, patches = bytearray(), []

    def retarget(pe_rva, original, target, op):
        assert read(pe_rva, len(bytes.fromhex(original))) == bytes.fromhex(original), hex(pe_rva)
        patches.append((pe_rva - PE_SHIFT, original, target - BASE))

    exports = {world.EXPORTS[0]: IAT}
    n = world.install_row181_terrain_ped(code, BASE, exports.__getitem__, retarget, read)
    assert n == len(world.READS) == 30, n
    pyramid.install_depth_pyramid_companion(code, BASE, exports.__getitem__, retarget)
    assert len(patches) == 30 + len(pyramid.READS) + len(pyramid.INDIRECT) == 41, len(patches)
    sites = [site for site, _, _ in patches]
    assert len(set(sites)) == len(sites), "one fence per reader"
    assert not set(sites) & set(DELETED), sorted(set(sites) & set(DELETED))

    rip_reads = dict(world.READS) | dict(pyramid.READS)
    for site, original, offset in patches:
        if site not in rip_reads:
            continue
        cell, _ = world.rip_cell(site, original)
        at = offset + len(_SAVE)
        assert code[at:at + 3] == bytes.fromhex("488b35"), (hex(site), code[at:at + 3].hex())
        loaded = BASE + at + 7 + struct.unpack_from("<i", code, at + 3)[0]
        assert loaded == cell + PE_SHIFT, (hex(site), hex(loaded), hex(cell))
        assert struct.unpack_from("<I", code, at + 8)[0] == site  # mov edx, site
        call = code.find(b"\xff\x15", at)
        assert BASE + call + 6 + struct.unpack_from("<i", code, call + 2)[0] == IAT, hex(site)
    print(f"world fences: {len(patches)} readers fenced ({len(rip_reads)} RIP-relative cells checked), "
          f"{len(DELETED)} former arms/retire loads stock")


if __name__ == "__main__":
    main()
