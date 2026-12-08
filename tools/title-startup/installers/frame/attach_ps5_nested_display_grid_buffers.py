"""Reader fences of the row 179 nested display grid (globals 0B3CF000).

Cut rework phase 2: the sixteen roots (025D58D0 at 025D4DAC..025D50E7), their full views
(0135DB40 at 025D5150..025D536D) and the teardown loads in 038656C0 run stock through the shared
grid-root and raw-view owners. Only the reader loads in 062AA570 / 062AAAC0 stay fenced: they bind
the cells into the console render context (0023B620 / 0023F890 on [fs:0-0x28]), a phase-3 reader.
The fence refuses only when the cell holds a record with a registered native half.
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


from installers.symbols import sym
import struct

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_CHECK = b"skylinevice_check_nested_display_grid_read"
EXPORTS = (_CHECK,)

# (ELF VA, original load, member index, view cell)
_READS = (
    (sym("NestedDisplayGridBuffersReadsAnchor1"), "488b15ba1c1205", 0, True),
    (sym("NestedDisplayGridBuffersReadsAnchor2"), "488b15d61a1205", 0, True),
    (sym("NestedDisplayGridBuffersReadsAnchor3"), "488b1525381205", 1, True),
    (sym("NestedDisplayGridBuffersReadsAnchor4"), "488b155e1c1205", 1, True),
    (sym("NestedDisplayGridBuffersReadsAnchor5"), "488b157a1a1205", 1, True),
    (sym("NestedDisplayGridBuffersReadsAnchor6"), "488b1576341205", 2, True),
    (sym("NestedDisplayGridBuffersReadsAnchor7"), "488b15d6301205", 2, True),
    (sym("NestedDisplayGridBuffersReadsAnchor8"), "488b15062c1205", 2, True),
    (sym("NestedDisplayGridBuffersReadsAnchor9"), "488b1547271205", 2, True),
    (sym("NestedDisplayGridBuffersReadsAnchor10"), "488b1575221205", 2, True),
    (sym("NestedDisplayGridBuffersReadsAnchor11"), "488b15d2fd1105", 2, True),
    (sym("NestedDisplayGridBuffersReadsAnchor12"), "488b1516301205", 3, True),
    (sym("NestedDisplayGridBuffersReadsAnchor13"), "488b15462b1205", 3, True),
    (sym("NestedDisplayGridBuffersReadsAnchor14"), "488b1587261205", 3, True),
    (sym("NestedDisplayGridBuffersReadsAnchor15"), "488b15b5211205", 3, True),
    (sym("NestedDisplayGridBuffersReadsAnchor16"), "488b156a1d1205", 3, True),
    (sym("NestedDisplayGridBuffersReadsAnchor17"), "488b15f6191205", 3, True),
    (sym("NestedDisplayGridBuffersReadsAnchor18"), "488b1556191205", 4, True),
    (sym("NestedDisplayGridBuffersReadsAnchor19"), "488b15fa181205", 5, True),
    (sym("NestedDisplayGridBuffersReadsAnchor20"), "488b159e181205", 6, True),
    (sym("NestedDisplayGridBuffersReadsAnchor21"), "4c8b2517111205", 6, False),
    (sym("NestedDisplayGridBuffersReadsAnchor22"), "488b15272d1205", 7, False),
    (sym("NestedDisplayGridBuffersReadsAnchor23"), "488b0d74281205", 7, False),
    (sym("NestedDisplayGridBuffersReadsAnchor24"), "488b15133c1205", 7, True),
    (sym("NestedDisplayGridBuffersReadsAnchor25"), "488b15922f1205", 7, True),
    (sym("NestedDisplayGridBuffersReadsAnchor26"), "488b15e8311205", 8, False),
    (sym("NestedDisplayGridBuffersReadsAnchor27"), "488b0d322d1205", 8, False),
    (sym("NestedDisplayGridBuffersReadsAnchor28"), "488b156f3c1205", 8, True),
    (sym("NestedDisplayGridBuffersReadsAnchor29"), "488b15ba341205", 8, True),
    (sym("NestedDisplayGridBuffersReadsAnchor30"), "488b1569281205", 9, False),
    (sym("NestedDisplayGridBuffersReadsAnchor31"), "488b0db8231205", 9, False),
    (sym("NestedDisplayGridBuffersReadsAnchor32"), "488b15b73b1205", 9, True),
    (sym("NestedDisplayGridBuffersReadsAnchor33"), "488b15ca2a1205", 9, True),
    (sym("NestedDisplayGridBuffersReadsAnchor34"), "488b15ad231205", 10, False),
    (sym("NestedDisplayGridBuffersReadsAnchor35"), "488b0d571f1205", 10, False),
    (sym("NestedDisplayGridBuffersReadsAnchor36"), "488b155b3b1205", 10, True),
    (sym("NestedDisplayGridBuffersReadsAnchor37"), "488b1513261205", 10, True),
    (sym("NestedDisplayGridBuffersReadsAnchor38"), "488b15891d1205", 11, False),
    (sym("NestedDisplayGridBuffersReadsAnchor39"), "488b0d731b1205", 11, False),
    (sym("NestedDisplayGridBuffersReadsAnchor40"), "488b15b33a1205", 11, True),
    (sym("NestedDisplayGridBuffersReadsAnchor41"), "488b158f1f1205", 11, True),
    (sym("NestedDisplayGridBuffersReadsAnchor42"), "488b150f3b1205", 12, True),
    (sym("NestedDisplayGridBuffersReadsAnchor43"), "488b1582301205", 12, True),
    (sym("NestedDisplayGridBuffersReadsAnchor44"), "488b15b22b1205", 12, True),
    (sym("NestedDisplayGridBuffersReadsAnchor45"), "488b15f3261205", 12, True),
    (sym("NestedDisplayGridBuffersReadsAnchor46"), "488b1521221205", 12, True),
    (sym("NestedDisplayGridBuffersReadsAnchor47"), "488b15231f1205", 12, True),
    (sym("NestedDisplayGridBuffersReadsAnchor48"), "488b150e1d1205", 12, True),
    (sym("NestedDisplayGridBuffersReadsAnchor49"), "488b159a191205", 12, True),
    (sym("NestedDisplayGridBuffersReadsAnchor50"), "488b157f3a1205", 13, True),
    (sym("NestedDisplayGridBuffersReadsAnchor51"), "488b1542181205", 13, True),
    (sym("NestedDisplayGridBuffersReadsAnchor52"), "4c8b35554f1205", 14, False),
    (sym("NestedDisplayGridBuffersReadsAnchor53"), "4c8b25bd091205", 14, False),
    (sym("NestedDisplayGridBuffersReadsAnchor54"), "488b15233a1205", 14, True),
    (sym("NestedDisplayGridBuffersReadsAnchor55"), "488b15e6171205", 14, True),
    (sym("NestedDisplayGridBuffersReadsAnchor56"), "4c8b254e101205", 15, False),
    (sym("NestedDisplayGridBuffersReadsAnchor57"), "488b15c7391205", 15, True),
    (sym("NestedDisplayGridBuffersReadsAnchor58"), "488b158a171205", 15, True),
)


def install_nested_display_grid_buffers(scene_code, scene_code_rva, export_iat_rva,
                                        app_retarget, read_bytes):
    iats = {"check": export_iat_rva(_CHECK)}
    fragment, patches = bytearray(), []
    base = scene_code_rva + len(scene_code)

    for site, original, index, explicit in _READS:
        blob = bytes.fromhex(original)
        if read_bytes(_pe(site), len(blob)) != blob:
            raise ValueError(f"Unexpected display grid instructions at ELF {site:#x}")
        addr = base + len(fragment)
        patches.append((_pe(site), original, addr, b"\xe9"))
        thunk = _Thunk(addr, _pe(site), original, iats)
        thunk.emit(b"\xbe" + struct.pack("<I", index))
        thunk.emit(b"\xba" + struct.pack("<I", explicit))
        thunk.emit(b"\xb9" + struct.pack("<I", site))
        thunk.image()
        thunk.call("check")
        thunk.emit("84c0")
        thunk.rel("0f84", "reject")
        thunk.restore()
        thunk.replay(3, 7)
        fragment.extend(thunk.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
