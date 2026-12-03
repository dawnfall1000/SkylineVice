"""Heap slab installer checks: stock bytes vs the ELF, emitted x64 on a
synthetic image. No boot."""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
_SV_ROOT = _SV_START.parents[1]
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))

import struct
import sys

import installers.abi.attach_ps5_heap_slab as edge

ROOT = _SV_ROOT
SCENE, IAT = 0x10010000, 0x10020000


def elf_reader(elf):
    phoff, = struct.unpack_from("<Q", elf, 32)
    entsize, count = struct.unpack_from("<HH", elf, 54)
    loads = [struct.unpack_from("<IIQQQQ", elf, phoff + entsize * i) for i in range(count)]

    def read(pe_rva, size):
        va = pe_rva - 0x10000
        for kind, _, offset, start, _, filesz in loads:
            if kind == 1 and start <= va and va + size <= start + filesz:
                return elf[offset + va - start:offset + va - start + size]
        raise ValueError(f"not file-backed: {va:#x}")
    return read


def run(read):
    scene, patches = bytearray(b"\x90" * 16), []
    edge.install_heap_slab(
        scene, SCENE, lambda symbol: IAT,
        lambda *patch: patches.append(patch), read)
    base = SCENE + 16
    assert len(patches) == 1
    site, stock, target, opcode = patches[0]
    assert site == edge._pe(0x0847EC62) and opcode == b"\xe9" and target == base
    assert bytes.fromhex(stock) == read(site, 0x69), "window is the stock triple"
    thunk = bytes(scene[16:])
    # rel32 call to the slab export IAT and both rejoins decode inside the stock function
    targets = set()
    for at in range(len(thunk) - 4):
        if thunk[at] == 0xE9:
            targets.add(base + at + 5 + struct.unpack_from("<i", thunk, at + 1)[0])
    assert edge._pe(edge.SUCCESS) in targets and edge._pe(edge.FAILURE) in targets, targets
    assert thunk.count(bytes.fromhex("4889df4489f6")) == 1, "ABI: RDI=RBX ESI=R14D"
    assert bytes.fromhex("488d4dd8") in thunk, "RCX = &[rbp-28]"
    assert bytes.fromhex("cd4131c0") in thunk, "stock failure edge"
    # The window must not swallow any anchor or a jump target used from outside.
    window = (0x0847EC62, 0x0847EC62 + 0x69)
    for anchor, stock in edge.ANCHORS:
        end = anchor + len(bytes.fromhex(stock))
        assert end <= window[0] or anchor >= window[1], hex(anchor)
    return len(thunk)


def reject_changed_bytes(read):
    def bad(pe_rva, size):
        data = bytearray(read(pe_rva, size))
        if pe_rva == edge._pe(0x0847EC62):
            data[0] ^= 1
        return bytes(data)
    try:
        edge.install_heap_slab(bytearray(), SCENE, lambda s: IAT, lambda *a: None, bad)
    except ValueError:
        return
    raise AssertionError("changed stock bytes accepted")


if __name__ == "__main__":
    import os
    candidates = [ROOT, *(_SV_Path(p) for p in (os.environ.get("SV_MAIN_REPO"),) if p),
                  ROOT.parents[1] / "SkylineVice"]
    elf = next(c / "_decomp/ps5-retail/eboot.elf" for c in candidates
               if (c / "_decomp/ps5-retail/eboot.elf").is_file()).read_bytes()
    read = elf_reader(elf)
    print("thunk bytes", run(read))
    reject_changed_bytes(read)
    print("OK")
    sys.exit(0)
