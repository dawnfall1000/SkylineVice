"""Offline checks for the solid surface fill cuts 08D05372 / 08D054C8 (startup_sf_surface_fill.rs).

Byte preflight on the original ELF, window disjointness against the other
ordered-UI windows, and the thunk shapes (stock replay, native rejoin, focused
stop). Does not launch retail.exe. Rust: cargo test sf_surface_fill.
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
import installers.ui.attach_ps5_sf_surface_fill as fill
import installers.ui.attach_ps5_ui_context as ui
from tests.ui.test_ps5_prim_menugaps import elf_reader

SHIFT = fill.SHIFT


def preflight():
    read = elf_reader()
    windows = list(fill.ANCHORS) + [site[:2] for site in fill.SITES]
    for va, sig in windows:
        raw = bytes.fromhex(sig)
        assert read(va, len(raw)) == raw, (hex(va), sig, read(va, len(raw)).hex())
    # Direct edges the Rust frame chain relies on.
    for call, callee in ((0x00514EC5, 0x08D05150), (0x08D0543B, 0x01A238B0),
                         (0x08D054C8, 0x009210C0), (0x08D05518, 0x01A1F3F0),
                         (0x00512E63, 0x00514670)):
        raw = read(call, 5)
        assert raw[0] == 0xE8 and call + 5 + struct.unpack_from("<i", raw, 1)[0] == callee, hex(call)
    # The skipped window is entered only by fall-through and ends exactly at the CPU tail.
    assert fill.DRAW_SITE[0] + 5 == 0x08D054CD < fill.DRAW_SITE[2] == 0x08D0551D == 0x08D05518 + 5
    print(f"surface fill preflight: {len(windows)} windows verified on the original ELF")


def disjoint():
    owned = [(va, sig) for va, sig, *_ in (*ui.CALLS, *ui.LEGACY_FRONTIERS, *ui.RING_FRONTIERS,
                                            ui.VIEWPORT_DRAW, *ui.CHILD_VIEWPORT_SITES,
                                            *ui.CHILD_BEGIN_SITES, ui.END_JOIN,
                                            ui.TEMP_ACQUIRE, ui.TEMP_BEGIN_SITE, ui.RESTORE_POP_SITE,
                                            ui.RESTORE_POSITION_SITE, ui.SURFACE_DRAW, ui.RETURN,
                                            *publish.SITES, material.SITE, *fill.SITES)]
    spans = sorted((va, va + len(bytes.fromhex(sig))) for va, sig in owned)
    assert all(end <= nxt for (_, end), (nxt, _) in zip(spans, spans[1:])), spans
    assert fill.SF_SURFACE_FILL not in ui.EXPORTS and fill.SF_SURFACE_FILL not in (material.SF_CHILD_MATERIAL,)
    print(f"surface fill windows disjoint from {len(spans) - 2} other windows")


def thunk_shape():
    base, iat = 0x0F00_0000, 0x0E00_0000
    for build, (va, sig, rejoin, op) in ((fill.build_clip, fill.CLIP_SITE), (fill.build_draw, fill.DRAW_SITE)):
        code = bytes(build(base, iat).finish())
        jumps = {base + i + 5 + struct.unpack_from("<i", code, i + 1)[0]
                 for i in range(len(code) - 4) if code[i] == 0xE9}
        assert rejoin + SHIFT in jumps, f"native rejoin {rejoin:08X}"
        assert va + SHIFT + len(bytes.fromhex(sig)) in jumps, "stock resume"
        assert bytes.fromhex("4883bba09b000000") in code, "live-context test on the console context [HAL+9BA0]"
        assert b"\xb9" + struct.pack("<I", op) in code, "op selector"
        assert code.endswith(b"\x0f\x0b"), "focused stop"
    clip = bytes(fill.build_clip(base, iat).finish())
    assert bytes.fromhex("4c8b9c240002000049894338") in clip, "saved RCX receives the scratch pointer"
    draw = bytes(fill.build_draw(base, iat).finish())
    assert b"\xe8" in draw and bytes.fromhex("4883f801") in draw, "exact status test and stock call replay"
    print("surface fill thunks: live-context replay, native rejoin and focused stop")


if __name__ == "__main__":
    preflight()
    disjoint()
    thunk_shape()
