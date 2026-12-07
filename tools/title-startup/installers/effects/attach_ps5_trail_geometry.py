"""Original-call witnesses for the three TrailIntersect meshes."""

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

_PREPARE = b"skylinevice_prepare_startup_trail_geometry"
_RETIRE = b"skylinevice_retire_startup_trail_geometry"
_NATIVE = b"skylinevice_startup_trail_geometry_native"
EXPORTS = (_PREPARE, _RETIRE, _NATIVE)


def install_trail_intersect_geometry(scene_code, scene_code_rva, export_iat_rva,
                                     app_retarget, read_bytes):
    iats = {key: export_iat_rva(name) for key, name in
            (("prepare", _PREPARE), ("retire", _RETIRE), ("native", _NATIVE))}
    fragment = bytearray()
    patches = []
    base = scene_code_rva + len(scene_code)

    def verify(elf, original):
        if read_bytes(_pe(elf), len(original) // 2).hex() != original:
            raise ValueError(f"Unexpected TrailIntersect geometry bytes at ELF {elf:#x}")

    def begin(elf, original):
        verify(elf, original)
        target = base + len(fragment)
        patches.append((_pe(elf), original, target, b"\xe9"))
        return _Thunk(target, _pe(elf), original, iats)

    verify(sym("CreateRetailTrailIntersectGeometry"), "e81de9ceff")
    verify(sym("PrimMiscAnchorsAnchor24"), "0f8471010000")
    verify(sym("AssertRetailTrailIntersectBufferCreationFailed"), "cd410f0b")
    for elf, original, indexed in (
        (sym("CreateRetailFirstTrailIntersectVertexBuffer"), "e874050000", False),
        (sym("TrailGeometryTrailIntersectGeometryAnchor6"), "e8b0dbffff", True),
        (sym("TrailGeometryTrailIntersectGeometryAnchor7"), "e8eb030000", False),
        (sym("TrailGeometryTrailIntersectGeometryAnchor8"), "e829daffff", True),
        (sym("TrailGeometryTrailIntersectGeometryAnchor9"), "e867000000", False),
        (sym("TrailGeometryTrailIntersectGeometryAnchor10"), "e8a7d6ffff", True),
    ):
        t = begin(elf, original)
        # R8 is the source descriptor, ECX stride, EDX count, ESI ELF cut.
        t.emit("4989f0b902000000" if indexed else "4989d089f1")
        t.emit("89fabe" + struct.pack("<I", elf).hex())
        t.image()
        t.call("prepare")
        t.emit("85c0")
        t.rel("0f84", "stock")
        t.emit("83f801")
        t.rel("0f84", "publish")
        t.emit("83f803")
        t.rel("0f85", "reject")
        t.at("publish")
        t.emit("31c0")
        t.keep_result()
        t.restore()
        t.resume()
        t.at("stock")
        t.restore()
        t.replay(1, 5)
        fragment.extend(t.finish())

    # These are the first stock vertex descriptor loads of both draw arms.
    for elf, original in (
        (sym("GuardRetailTrailIntersectFirstDrawDescriptor"), "488b05af066d08"),
        (sym("TrailGeometryTrailIntersectGeometryAnchor12"), "488b0580056d08"),
        (sym("TrailGeometryTrailIntersectGeometryAnchor13"), "488b0545046d08"),
        (sym("TrailGeometryTrailIntersectGeometryAnchor14"), "488b05ca016d08"),
        (sym("TrailGeometryTrailIntersectGeometryAnchor15"), "488b059a006d08"),
        (sym("TrailGeometryTrailIntersectGeometryAnchor16"), "488b056aff6c08"),
    ):
        t = begin(elf, original)
        t.test_mask("native", 1)
        t.rel("0f85", "reject")
        t.restore()
        t.replay(3, 7)
        fragment.extend(t.finish())

    # The preceding 064B3352 load remains available to the heat retire hook.
    t = begin(sym("TrailGeometryTAnchor4"), "e812247efa")
    t.image()
    t.call("retire")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.replay(1, 5)
    fragment.extend(t.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
