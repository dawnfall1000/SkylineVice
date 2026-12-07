"""w2-17: pin the installed owners that serve the wave-2 package w2-17 rows.

Usage: py -3.12 -B test_ps5_w2_17.py [retail ELF]
Read-only. Checks the installer tables (no title, no PE) and, with the ELF, that every
pinned site is still the original rel32 call/jmp into its sink. Not proof of a live branch.
Rust side: `w2_17_census` (startup_prim_texfamily.rs) and `w2_17_keyed` (keyedtarget).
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


import inspect
import struct
from pathlib import Path

import installers.sched.attach_ps5_row180_named_scopes as named
import installers.prim.attach_ps5_rawview_pool as rawview
import installers.prim.attach_ps5_prim_misc as misc
import installers.prim.attach_ps5_seeded_uniform as seeded
import installers.av.attach_ps5_row179_display_context as display
import installers.abi.attach_ps5_arena as arena

# w2-17: (site, sink, opcode) of the original instruction; 02F3695B is a tail JMP.
SITES = (
    (0x022EDB77, 0x0023F890, 0xE8), (0x02F322E2, 0x014C9990, 0xE8), (0x02F32327, 0x014C9990, 0xE8),
    (0x02F3695B, 0x02F38DC0, 0xE9), (0x03113EC7, 0x02C1F370, 0xE8), (0x03113FEB, 0x02C1F370, 0xE8),
    (0x03307868, 0x014C9990, 0xE8), (0x0386497A, 0x01BCA490, 0xE8), (0x038649C8, 0x01BCA490, 0xE8),
    (0x03864B53, 0x01BC9780, 0xE8), (0x03864B96, 0x01BC9780, 0xE8), (0x03864BD9, 0x01BC9780, 0xE8),
    (0x03864C1C, 0x01BC9780, 0xE8), (0x03864C5F, 0x01BC9780, 0xE8), (0x03864CA2, 0x01BC9780, 0xE8),
    (0x03864CE5, 0x01BC9780, 0xE8), (0x03864D31, 0x0386A650, 0xE8), (0x03869EA8, 0x0386A690, 0xE8),
    (0x03869EFB, 0x0386A690, 0xE8), (0x03869F44, 0x0386A690, 0xE8), (0x03869FB6, 0x0386A690, 0xE8),
    (0x0386A006, 0x0386A690, 0xE8), (0x0386A056, 0x0386A690, 0xE8), (0x0386F0AD, 0x01BC9780, 0xE8),
    (0x0386F149, 0x01BC9780, 0xE8), (0x0386F1F3, 0x01BC9780, 0xE8), (0x062C6102, 0x01BC9780, 0xE8),
    (0x084E33A7, 0x01356D80, 0xE8), (0x08D4E530, 0x040D4180, 0xE8), (0x08D4E5A7, 0x040D4180, 0xE8),
    (0x08D4E61B, 0x040D4180, 0xE8), (0x08D4E71B, 0x01BC9780, 0xE8),
)


def test_installer_owners():
    # 02F3695B: tail JMP, so the constructor's return word is 064D7EE7's (064D7EEC).
    assert (0x064D7EEC, 0xF87E20C3, 2, 1, None, None, 0, 0x0BEFBC68) in named._GRAPH
    # 084E33A7: direct 01356D80 caller listed with the array cut that serves every caller.
    assert (0x084E33A7, "e8d439e7f8") in rawview.ANCHORS and rawview.ARRAY == 0x0135712D
    # 014C9990 flag-8 rows: factory cut at the embedded-view call.
    assert misc._STRUCTURED_CALL == (0x014C9BB4, "e8b7060000")
    # 03113EC7: seeded uniform producer cut inside 02C1F370 and the exact call bytes.
    assert seeded.PRODUCE == 0x02C1F3B7
    assert any(va == 0x03113EAA and raw.endswith("e8a4b4b0ff4883c410") for va, raw in seeded.ANCHORS)
    # 03869E00 rows: native publication right after 03FD0D08 returns.
    assert "install(0x03FD0D0D" in inspect.getsource(display.install_row179_display_context)
    # Unconditional installs in the composer (no arm_* flag).
    src = inspect.getsource(arena)
    for call in ("install_row180_named_scopes(", "install_prim_misc(", "install_rawview_pool(",
                 "install_row179_display_context(", "install_prim_texfamily(", "install_prim_textureview(",
                 "install_prim_keyedtarget(", "install_seeded_uniform("):
        assert call in src, call
    assert "arm_c26=False" in src  # C26 planner off by default: 03864800 runs stock (see handoff)


def check_elf(elf: Path):
    data = elf.read_bytes()
    assert data[:6] == b"\x7fELF\x02\x01"
    phoff = struct.unpack_from("<Q", data, 0x20)[0]
    entsize, phnum = struct.unpack_from("<HH", data, 0x36)
    loads = []
    for i in range(phnum):
        kind, _, offset, va, _, size = struct.unpack_from("<IIQQQQ", data, phoff + entsize * i)
        if kind == 1:
            loads.append((va, size, offset))

    def stock(va, n):
        for lo, extent, offset in loads:
            if lo <= va and va + n <= lo + extent:
                return data[offset + va - lo:offset + va - lo + n]
        raise AssertionError(f"missing ELF VA {va:08X}")

    assert len(SITES) == 32 and len({s for s, _, _ in SITES}) == 32
    for site, sink, op in SITES:
        raw = stock(site, 5)
        assert raw[0] == op, f"{site:08X} opcode {raw[0]:02X}"
        assert site + 5 + struct.unpack_from("<i", raw, 1)[0] == sink, f"{site:08X} target"


if __name__ == "__main__":
    test_installer_owners()
    if len(_SV_sys.argv) > 1:
        check_elf(Path(_SV_sys.argv[1]))
    print("w2-17 ok")
