"""Offline checks for the nonempty Scaleform child begin (00514750 -> 0050E380).

Byte preflight on the original ELF, window disjointness against the other
ordered-UI windows, and the thunk shape (stock replay vs native rejoin).
Does not launch retail.exe. Rust: cargo test startup_sf_child.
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

import installers.ui.attach_ps5_ui_batches as batches
import installers.ui.attach_ps5_ui_context as ui
from tests.ui.test_ps5_prim_menugaps import elf_reader

SHIFT = ui.SHIFT


def preflight():
    read = elf_reader()
    windows = list(ui.CHILD_BEGIN_ANCHORS) + [(va, sig) for va, sig, _, _ in ui.CHILD_BEGIN_SITES]
    for va, sig in windows:
        raw = bytes.fromhex(sig)
        assert read(va, len(raw)) == raw, (hex(va), sig, read(va, len(raw)).hex())
    # The two direct calls that make the frame chain exact.
    for call, callee in ((0x00514750, 0x0050E380), (0x0050E49E, 0x0050DFB0)):
        raw = read(call, 5)
        assert raw[0] == 0xE8 and call + 5 + struct.unpack_from("<i", raw, 1)[0] == callee
    # Sites must not straddle a branch target: both original windows are one instruction.
    for va, sig, rejoin, caller in ui.CHILD_BEGIN_SITES:
        assert len(bytes.fromhex(sig)) == 7 and rejoin > va and caller in (0x0050E4A3, 0x00514755)
    print(f"child begin preflight: {len(windows)} windows verified on the original ELF")


def disjoint():
    owned = [(va, sig) for va, sig, *_ in (*ui.CALLS, *ui.LEGACY_FRONTIERS, *ui.RING_FRONTIERS,
                                            ui.VIEWPORT_DRAW, *ui.CHILD_VIEWPORT_SITES,
                                            *ui.CHILD_BEGIN_SITES, ui.END_JOIN,
                                            ui.TEMP_ACQUIRE, ui.TEMP_BEGIN_SITE, ui.RESTORE_POP_SITE,
                                            ui.RESTORE_POSITION_SITE, ui.SURFACE_DRAW, ui.RETURN)]
    spans = sorted((va, va + len(bytes.fromhex(sig))) for va, sig in owned)
    assert all(end <= nxt for (_, end), (nxt, _) in zip(spans, spans[1:])), spans
    assert ui.CHILD_BEGIN in ui.EXPORTS and ui.EXPORTS.count(ui.CHILD_BEGIN) == 1
    print(f"child begin windows disjoint from {len(spans) - 2} other ordered-UI windows")


def thunk_shape():
    base, iat = 0x0F00_0000, 0x0E00_0000
    for op, (va, sig, rejoin, caller) in enumerate(ui.CHILD_BEGIN_SITES):
        t = ui.build_child_begin(base, op, iat)
        code = bytes(t.finish())
        site = va + SHIFT
        # Every rel32 JMP target in the thunk.
        jumps = {base + i + 5 + struct.unpack_from("<i", code, i + 1)[0]
                 for i in range(len(code) - 4) if code[i] == 0xE9}
        assert rejoin + SHIFT in jumps, (op, hex(rejoin))
        assert site + 7 in jumps, (op, "stock resume")
        assert bytes.fromhex(sig) + b"\xe9" in code, (op, "stock replay")
        assert code.endswith(b"\x0f\x0b"), "focused stop"
        # The exact-frame check compares [RBP+8] with the caller's return.
        lea = code.find(bytes.fromhex("488d05"))
        assert lea >= 0
        target = base + lea + 7 + struct.unpack_from("<i", code, lea + 3)[0]
        assert target == caller + SHIFT, (op, hex(target))
        # op 1 sets AL=1 immediately before its rejoin JMP.
        rejoin_jmp = next(i for i in range(len(code) - 4) if code[i] == 0xE9
                          and base + i + 5 + struct.unpack_from("<i", code, i + 1)[0] == rejoin + SHIFT)
        assert (code[rejoin_jmp - 2:rejoin_jmp] == b"\xb0\x01") == (op == 1)
    print("child begin thunks: stock replay, exact frame check, native rejoins and focused stop")


if __name__ == "__main__":
    preflight()
    disjoint()
    thunk_shape()
