"""Offline byte check of the 03837D00 native post entry cut (no GPU, no title).

    py -3.12 -I tools/title-startup/tests/post/test_ps5_native_post.py --elf <eboot.elf>

Reads the retail ELF (PE RVA = ELF VA + 0x10000), installs the thunk into a
scratch buffer and checks: the entry jmp, the three arms (stock replay of the
6 prologue bytes + `jmp 03837D06`, native `ret`, reject UD2), the argument
setup (esi = edi view, rdx = caller return address, rdi = image), and that a
corrupted anchor is refused.
"""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next(p / "tools/title-startup" for p in _SV_Path(__file__).resolve().parents
                 if (p / "tools/title-startup/installers").is_dir())
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))

import argparse
import struct

from installers.post import attach_ps5_native_post as cut


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--elf", type=_SV_Path, default=_SV_Path("D:/SkylineVice/_decomp/ps5-retail/eboot.elf"))
    args = parser.parse_args()
    data = bytearray(args.elf.read_bytes())
    assert data[:4] == b"\x7fELF"
    phoff = struct.unpack_from("<Q", data, 0x20)[0]
    phentsize, phnum = struct.unpack_from("<HH", data, 0x36)
    loads = []
    for i in range(phnum):
        p_type, _, p_offset, p_vaddr, _, p_filesz = struct.unpack_from("<IIQQQQ", data, phoff + i * phentsize)
        if p_type == 1:
            loads.append((p_vaddr, p_filesz, p_offset))

    def file_offset(rva, size):
        va = rva - 0x10000
        for vaddr, filesz, offset in loads:
            if vaddr <= va and va + size <= vaddr + filesz:
                return offset + va - vaddr
        raise ValueError(f"no file-backed segment for PE {rva:#x}")

    def read_bytes(rva, size):
        at = file_offset(rva, size)
        return bytes(data[at:at + size])

    patches = []

    def app_retarget(site, original, target, opcode):
        expected = bytes.fromhex(original)
        at = file_offset(site, len(expected))
        assert data[at:at + len(expected)] == expected
        data[at:at + len(expected)] = (opcode + struct.pack("<i", target - site - 5)).ljust(len(expected), b"\x90")
        patches.append((site, target))

    scene_rva, iat = 0x20000000, 0x30000000
    scene = bytearray()
    assert cut.install_native_post(scene, scene_rva, lambda name: iat, app_retarget, read_bytes) == 1
    assert patches == [(cut.ENTRY + 0x10000, scene_rva)]
    entry = file_offset(cut.ENTRY + 0x10000, 6)
    assert data[entry] == 0xE9 and data[entry + 5] == 0x90
    # Argument setup precedes the export call (ff15 -> IAT).
    setup = bytes.fromhex("89fe498b93d0000000488d3d")
    assert setup in scene, "view/return-address/image setup missing"
    call = scene.index(b"\xff\x15")
    assert struct.unpack_from("<i", scene, call + 2)[0] + scene_rva + call + 6 == iat
    assert scene.index(setup) < call
    # Stock arm: the displaced prologue, then jmp 03837D06 (PE).
    stock = scene.index(bytes.fromhex(cut.ORIGINAL))
    assert scene[stock + 6] == 0xE9
    resume = scene_rva + stock + 11 + struct.unpack_from("<i", scene, stock + 7)[0]
    assert resume == cut.RESUME + 0x10000, hex(resume)
    # Native arm returns; reject arm ends in UD2.
    assert b"\xc3" in scene[call:stock]
    assert scene.endswith(b"\x0f\x0b")
    # Corrupt the caller anchor at 0113D6E1: the installer must refuse.
    at = file_offset(0x0113D6E1 + 0x10000, 1)
    data[at] ^= 0xFF
    try:
        cut.install_native_post(bytearray(), scene_rva, lambda name: iat, app_retarget, read_bytes)
    except ValueError:
        pass
    else:
        raise AssertionError("corrupted anchor accepted")
    print(f"ok: 03837D00 entry cut, fragment {len(scene)} bytes, stock resumes at {resume:#x}")


if __name__ == "__main__":
    main()
