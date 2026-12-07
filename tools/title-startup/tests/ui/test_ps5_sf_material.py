"""Offline checks for the Scaleform material cut 01A23A60 (startup_sf_child_material.rs).

Byte preflight on the original ELF, window disjointness against the other
Scaleform publication and ordered-UI windows, and the thunk shape (stock
replay to 01A23A6E, native rejoin 01A23A99, focused stop). Does not launch
retail.exe. Rust: cargo test startup_sf_child.
"""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))

import struct

import installers.ui.attach_ps5_sf_material as material
import installers.ui.attach_ps5_sf_publish as publish
import installers.ui.attach_ps5_ui_context as ui
from tests.ui.test_ps5_prim_menugaps import elf_reader

SHIFT = material.SHIFT


def preflight():
    read = elf_reader()
    windows = list(material.ANCHORS) + [material.SITE[:2]]
    for va, sig in windows:
        raw = bytes.fromhex(sig)
        assert read(va, len(raw)) == raw, (hex(va), sig, read(va, len(raw)).hex())
    # Exact frame chain the bridge checks: 01A2043B, 00513FC3, 00512F1B, 018E4B7D.
    for call, callee in ((0x01A2043B, 0x01A238B0), (0x00513FC3, 0x01A1FFA0),
                         (0x00512F1B, 0x00513D50), (0x018E4B7D, 0x00512B40),
                         (0x03F78D7F, 0x03F79060)):
        raw = read(call, 5)
        assert raw[0] == 0xE8 and call + 5 + struct.unpack_from("<i", raw, 1)[0] == callee, hex(call)
    print(f"material preflight: {len(windows)} windows verified on the original ELF")


def disjoint():
    owned = [(va, sig) for va, sig, *_ in (*ui.CALLS, *ui.LEGACY_FRONTIERS, *ui.RING_FRONTIERS,
                                            ui.VIEWPORT_DRAW, *ui.CHILD_VIEWPORT_SITES,
                                            *ui.CHILD_BEGIN_SITES, ui.END_JOIN,
                                            ui.TEMP_ACQUIRE, ui.TEMP_BEGIN_SITE, ui.RESTORE_POP_SITE,
                                            ui.RESTORE_POSITION_SITE, ui.SURFACE_DRAW, ui.RETURN,
                                            *publish.SITES, material.SITE)]
    spans = sorted((va, va + len(bytes.fromhex(sig))) for va, sig in owned)
    assert all(end <= nxt for (_, end), (nxt, _) in zip(spans, spans[1:])), spans
    assert material.SF_CHILD_MATERIAL not in ui.EXPORTS
    print(f"material window disjoint from {len(spans) - 1} other windows")


def thunk_shape():
    base, iat = 0x0F00_0000, 0x0E00_0000
    va, sig, resume, rejoin = material.SITE
    code = bytes(material.build_sf_material(base, iat).finish())
    jumps = {base + i + 5 + struct.unpack_from("<i", code, i + 1)[0]
             for i in range(len(code) - 4) if code[i] == 0xE9}
    assert rejoin + SHIFT in jumps, "native rejoin 01A23A99"
    assert resume + SHIFT in jumps and resume == va + len(bytes.fromhex(sig)), "stock resume"
    assert bytes.fromhex(sig) + b"\xe9" in code, "stock replay"
    assert bytes.fromhex("4883b9a09b000000") in code, "live-context test on RCX"
    assert code.endswith(b"\x0f\x0b"), "focused stop"
    print("material thunk: live-context replay, native rejoin and focused stop")


if __name__ == "__main__":
    preflight()
    disjoint()
    thunk_shape()
