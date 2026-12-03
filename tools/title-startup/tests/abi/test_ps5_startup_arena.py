"""0655AFE0 startup arena cut + arm wiring: stock bytes vs the ELF, emitted x64 on a
synthetic image, arm defaults. GPU-free, no boot."""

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

import os
import struct
import sys

import installers.abi.attach_ps5_startup_arena as arena
from installers.sched.attach_ps5_row188_189 import _pe
from tests.abi.test_ps5_heap_slab import elf_reader, SCENE, IAT


def run(read):
    scene, patches = bytearray(b"\x90" * 16), []
    arena.install_startup_arena(scene, SCENE, lambda symbol: IAT,
                                lambda *p: patches.append(p), read)
    assert len(patches) == 1
    site, stock, target, opcode = patches[0]
    assert site == _pe(0x0655B019) and opcode == b"\xe9" and target == SCENE + 16
    assert bytes.fromhex(stock) == read(site, 0x5C), "window is the stock triple"
    thunk = bytes(scene[16:])
    base = SCENE + 16
    targets = {base + at + 5 + struct.unpack_from("<i", thunk, at + 1)[0]
               for at in range(len(thunk) - 4) if thunk[at] == 0xE9}
    assert _pe(arena.ARENA_REJOIN) in targets, targets
    assert bytes.fromhex("488945e0e9") in thunk, "[rbp-0x20] = base then rejoin"
    assert bytes.fromhex("4885c00f84") in thunk, "zero result -> failure edge"
    assert bytes.fromhex("cd410f0b") in thunk, "stock fatal edge"
    window = (0x0655B019, 0x0655B019 + 0x5C)
    for anchor, hexbytes in arena.ARENA_ANCHORS:
        end = anchor + len(bytes.fromhex(hexbytes))
        assert end <= window[0] or anchor >= window[1], hex(anchor)
    return len(thunk)


def reject_changed_bytes(read):
    def bad(pe_rva, size):
        data = bytearray(read(pe_rva, size))
        if pe_rva == _pe(0x0655B019):
            data[3] ^= 1
        return bytes(data)
    try:
        arena.install_startup_arena(bytearray(), SCENE, lambda s: IAT, lambda *a: None, bad)
    except ValueError:
        return
    raise AssertionError("changed stock bytes accepted")


def arm_defaults(read):
    patches = []
    arena.install_memory_owners(bytearray(), SCENE, lambda s: IAT,
                                lambda *a: patches.append(a), read)
    assert patches == [], "unarmed install must leave stock bytes alone"
    assert arena.export_names() == ()
    assert arena.export_names(True) == (b"skylinevice_engine_heap_slab",)
    scene = bytearray()
    arena.install_memory_owners(scene, SCENE, lambda s: IAT, lambda *a: patches.append(a),
                                read, arm_startup_arena=True, arm_heap_slab=True)
    assert [p[0] for p in patches] == [_pe(0x0655B019), _pe(0x0847EC62)]
    assert patches[0][2] != patches[1][2]


if __name__ == "__main__":
    candidates = [_SV_ROOT, *(_SV_Path(p) for p in (os.environ.get("SV_MAIN_REPO"),) if p),
                  _SV_ROOT.parents[1] / "SkylineVice"]
    elf = next(c / "_decomp/ps5-retail/eboot.elf" for c in candidates
               if (c / "_decomp/ps5-retail/eboot.elf").is_file()).read_bytes()
    read = elf_reader(elf)
    print("thunk bytes", run(read))
    reject_changed_bytes(read)
    arm_defaults(read)
    print("OK")
    sys.exit(0)
