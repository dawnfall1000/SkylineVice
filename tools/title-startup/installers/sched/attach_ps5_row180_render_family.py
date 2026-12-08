"""Reader guards for the early 063EF5E0 renderer family (console continuations only)."""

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

_GUARD = b"skylinevice_guard_row180_render_family"
EXPORTS = (_GUARD,)

# Cut rework phase 2 (p2/phg45): the twelve 063EF5E0 factory calls (0135DB40,
# 014C9990, 0386BC10) and the twelve teardown loads run stock; the shared
# primitive owners serve them by arguments and key the native half by the
# engine record. Only the reader loads whose stock continuation reaches a
# console call (AGC import or the legacy context fs:[0]-0x28, static scan
# target/wk-p2-phg45/sites.tsv) keep a guard; it refuses only for a native
# record (no console half). (site, original bytes, cell index)
_READS = (
    (sym("Row180RenderFamilyReadsAnchor25"), "488b0d73ae480b", 0),
    (sym("Row180RenderFamilyReadsAnchor26"), "488b0dedac480b", 0),
    (sym("Row180RenderFamilyReadsAnchor27"), "488b053158b908", 5),
    (sym("Row180RenderFamilyReadsAnchor28"), "488b05e757b908", 2),
    (sym("Row180RenderFamilyReadsAnchor29"), "488b1500acb708", 0),
    (sym("Row180RenderFamilyReadsAnchor30"), "488b15c1aab708", 0),
    (sym("Row180RenderFamilyReadsAnchor31"), "488b153daab708", 0),
    (sym("Row180RenderFamilyReadsAnchor32"), "4e488b3580639d05", 2),
    (sym("Row180RenderFamilyReadsAnchor33"), "488b3570639d05", 5),
    (sym("Row180RenderFamilyReadsAnchor34"), "488b1523639d05", 3),
    (sym("Row180RenderFamilyReadsAnchor35"), "488b35bbb39b05", 8),
    (sym("Row180RenderFamilyReadsAnchor36"), "488b35b2b39b05", 10),
    (sym("Row180RenderFamilyReadsAnchor37"), "488b157db39b05", 9),
    (sym("Row180RenderFamilyReadsAnchor38"), "488b051cb39b05", 8),
    (sym("Row180RenderFamilyReadsAnchor39"), "488b15d7b29b05", 11),
    (sym("Row180RenderFamilyReadsAnchor90"), "488b0d6bc29905", 1),
    (sym("Row180RenderFamilyReadsAnchor91"), "488b057a399a05", 6),
    (sym("Row180RenderFamilyReadsAnchor92"), "488b0544399a05", 7),
)


def install_row180_render_family(
    scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes, *, bound_reads=()
):
    """An admitted native binding fragment may claim its exact original load sites."""
    iats = {"guard": export_iat_rva(_GUARD)}
    bound_reads = frozenset(bound_reads)
    if not bound_reads <= {site for site, _, _ in _READS}:
        raise ValueError("Unknown 063EF5E0 binding replacement")
    base = scene_code_rva + len(scene_code)
    fragment, patches = bytearray(), []

    def check(site, original):
        blob = bytes.fromhex(original)
        if read_bytes(_pe(site), len(blob)) != blob:
            raise ValueError(f"Unexpected renderer-family bytes at ELF {site:#x}")

    def begin(site, original, index):
        check(site, original)
        addr = base + len(fragment)
        patches.append((_pe(site), original, addr, b"\xe9"))
        thunk = _Thunk(addr, _pe(site), original, iats)
        thunk.emit(b"\xbe" + struct.pack("<I", index))
        return thunk

    for site, original, index in _READS:
        if site in bound_reads:
            check(site, original)
            continue
        thunk = begin(site, original, index)
        thunk.emit(b"\xba" + struct.pack("<I", site))
        thunk.image()
        thunk.call("guard")
        thunk.emit("84c0")
        thunk.rel("0f84", "reject")
        thunk.restore()
        size = len(bytes.fromhex(original))
        thunk.replay(size - 4, size)
        fragment.extend(thunk.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
