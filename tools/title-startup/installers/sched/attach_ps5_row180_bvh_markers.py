"""Install the three post-BVH completion labels and their lifetime edges."""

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

_PREPARE = b"skylinevice_prepare_row180_bvh_marker"
_MASK = b"skylinevice_row180_bvh_marker_mask"
_RETIRE = b"skylinevice_retire_row180_bvh_marker"
EXPORTS = (_PREPARE, _MASK, _RETIRE)

_PUBLISH = (
    (sym("Row180BvhMarkersPublishAnchor1"), "e88e4ba6fc"),
    (sym("Row180BvhMarkersPublishAnchor2"), "e8734ba6fc"),
    (sym("Row180BvhMarkersPublishAnchor3"), "e8584ba6fc"),
)
_READS = (
    (sym("Row180BvhMarkersReadsAnchor4"), "488b1d491fb808", 0),
    (sym("Row180BvhMarkersReadsAnchor5"), "488b1dd614b808", 0),
    (sym("Row180BvhMarkersReadsAnchor6"), "4c8b258613b808", 1),
    (sym("Row180BvhMarkersReadsAnchor7"), "488b356212b808", 1),
    (sym("Row180BvhMarkersReadsAnchor8"), "488b3d1d439a05", 1),
    (sym("Row180BvhMarkersReadsAnchor9"), "4c8b257774ba03", 2),
)
_RETIREMENT = (
    (sym("Row180BvhMarkersRetirementAnchor10"), "488b3d30649c05", 1),
    (sym("Row180BvhMarkersRetirementAnchor11"), "488b3d11649c05", 0),
    (sym("Row180BvhMarkersRetirementAnchor12"), "488b3d11649c05", 2),
)


def install_row180_bvh_markers(scene_code, scene_code_rva, export_iat_rva,
                               app_retarget, read_bytes):
    base = scene_code_rva + len(scene_code)
    iats = {
        "prepare": export_iat_rva(_PREPARE),
        "mask": export_iat_rva(_MASK),
        "retire": export_iat_rva(_RETIRE),
    }
    fragment, patches = bytearray(), []

    def check(elf, original):
        blob = bytes.fromhex(original)
        if read_bytes(_pe(elf), len(blob)) != blob:
            raise ValueError(f"Unexpected row 180 BVH marker bytes at ELF {elf:#x}")

    def begin(elf, original):
        check(elf, original)
        addr = base + len(fragment)
        patches.append((_pe(elf), original, addr, b"\xe9"))
        return _Thunk(addr, _pe(elf), original, iats)

    check(sym("LoadRetailNamedRegistryRecordBacking"), "488b055a60480b")
    check(sym("ZeroRetailNamedRegistryRecordSlot"), "48c7041000000000")
    for (elf, original), next_bytes in zip(_PUBLISH, (
        "488d3dff388e05", "488d3dec388e05", "813d263c8e05ff170000",
    ), strict=True):
        check(elf + 5, next_bytes)
        thunk = begin(elf, original)
        thunk.emit("4189c889d189f24889fe")  # Shift cell, hash, kind and policy.
        thunk.image()
        thunk.call("prepare")
        thunk.emit("83f801")
        thunk.rel("0f87", "reject")
        thunk.rel("0f82", "stock")
        thunk.restore()
        thunk.resume()
        thunk.at("stock")
        thunk.restore()
        # Recreate CALL with the original title return PC and unchanged RAX.
        thunk.emit("50")
        thunk.rel("488d05", _pe(elf + 5))
        thunk.emit("48870424")
        thunk.rel("e9", _pe(sym("ConstructRetailNamedRecordRegistryShell")))
        fragment.extend(thunk.finish())

    for elf, original, index in _READS:
        thunk = begin(elf, original)
        thunk.test_mask("mask", 1 << index)
        thunk.rel("0f85", "reject")
        thunk.restore()
        thunk.replay(3, 7)
        fragment.extend(thunk.finish())

    for elf, original, index in _RETIREMENT:
        thunk = begin(elf, original)
        thunk.emit(b"\xbe" + struct.pack("<I", index))
        thunk.image()
        thunk.call("retire")
        thunk.emit("83f801")
        thunk.rel("0f87", "reject")
        thunk.restore()
        thunk.replay(3, 7)
        fragment.extend(thunk.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
