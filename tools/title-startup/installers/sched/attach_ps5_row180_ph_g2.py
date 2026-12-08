"""Row 180 post-hair geometry (G2), PE RVA = retail ELF VA + 0x10000.

Cut rework phase 2: every G2 producer, alias, retirement and reader fence is
gone; stock creates the records through the shared primitive owners (see
startup_row180_ph_g2.rs). What remains:

* class-4 readers that go on to a console call with the record they read: the
  two billboard draw calls (0650A540 / 002FE400), the six generated-geometry
  loads feeding 00300190 EmitRetailInstancedIndexedDraw, and the streaming
  feedback alias select 0134F8B4. The bridge takes (image, site ELF VA,
  original RBP, register spill, RBX, R15); status 0 replays stock, 1 takes the
  native continuation (0134F8B4 only), anything else traps by name.
* the two row-181 grid routes at 025D33DE / 025D34E9 inside 025D3360: they are
  attach_ps5_row181_rest's arm (it expects this installer to place them) and
  now replay stock for every other shell.
* console acceleration-structure producers (class 4, owned by native RT, never
  class 2): the two unit-geometry calls to 02C22A80
  WriteRetailTriangleGeometryBuildRow (-> 01364A80
  CreateRetailTriangleAccelerationStructureOwner) are skipped (status 1), and
  the BB32 ray-scene producer 06401496 decodes the native BLAS input from the
  shell's engine records, then stops by name before 064019E5 -> 01366FC0
  BuildRetailBlasConfigurationAndCompaction (status 0 only without a shell).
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

from installers.vkcore.attach_ps5_row181_mirror import _Thunk as _StockCall
from installers.sched.attach_ps5_row181_rest import GRID, GRID_EXPORT, emit_row181_grid_route
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_row180_ph_g2",)

# Generated-geometry lane loads (0BED1EE8 / 0BED1EF0) in front of 00300190.
READERS = (
    (sym("Row180PhG2ReadersAnchor69"), "488b05fcafa605"), (sym("Row180PhG2ReadersAnchor70"), "488b05a1afa605"),
    (sym("Row180PhG2ReadersAnchor71"), "488b0563afa605"), (sym("Row180PhG2ReadersAnchor72"), "488b05298fa605"),
    (sym("Row180PhG2ReadersAnchor73"), "488b05ce8ea605"), (sym("Row180PhG2ReadersAnchor74"), "488b05908ea605"),
)
# Streaming-feedback alias select; status 1 resumes at the native continuation.
INLINE = (
    (sym("Row180PhG2InlineAnchor109"), "4c8b7cd758", sym("Row180BillboardReadersBindAnchor3")),
)
# The billboard draws; nonzero status traps before the console draw.
BILLBOARD_CALLS = (
    (sym("EmitBillboardMaterialModePacket"), "e8a5021c00"),
    (sym("EmitBillboardMeshDraw"), "e85141fbf9"),
)

# 02C22A80 fills a triangle build row from the unit geometry's +0x68/+0x70
# records and calls 01364A80 (console BLAS owner), storing [a1+0x28]/[a1+0x18].
# Both callers return right after the call; status 1 skips it, those two fields
# stay null as before phase 2.
AS_ROWS = (
    (sym("Row180PhG2Void"), "e829000000"),  # trail/unit box geometry
    (sym("Row180PhG2Void5"), "e8c13483fc"),  # InitUnitQuadGeometry
)
# BB32 ray-scene BLAS input (06401496 -> 064019E5 call 01366FC0): status 0
# replays stock, anything else stops by name.
BLAS = (
    (sym("ReadBillboard32BlasGeometryChildren"), "488b4a08488b5210"),
)

# Parent ancestry anchors (checked but never overwritten).
ANCHORS = (
    (sym("Row180PhG2AnchorsAnchor122"), "e838e374fc"), (sym("call_initialize_unit_quad_geometry"), "e8d9adf1ff"),
    (sym("Row180PhG2AnchorsAnchor124"), "e80d7574fc"), (sym("Row180PhG2AnchorsAnchor125"), "e831a674fc"),
    (sym("Row180PhG2AnchorsAnchor126"), "e885bea5fc"), (sym("Row180PhG2AnchorsAnchor127"), "e8ccebceff"),
    (sym("Row180PhG2AnchorsAnchor128"), "e96d609300"), (sym("Row180PhG2AnchorsAnchor129"), "e8b4f102fd"),
    (sym("Row180PhG2AnchorsAnchor130"), "e86f3471ff"), (sym("Row180PhG2AnchorsAnchor131"), "e8e33771ff"),
    (sym("Row180PhG2AnchorsAnchor132"), "488b3da00dbe05"), (sym("Row180PhG2AnchorsAnchor133"), "488b3d860dbe05"),
    (sym("Row180PhG2AnchorsAnchor134"), "488b3d750dbe05"), (sym("Row180PhG2AnchorsAnchor135"), "488b3d5c0dbe05"),
    (sym("LoadBillboard32ShellForRayScene"), "488b15319cb205"),
    (sym("Row180PhG2AnchorsAnchor137"), "3905a8669b050f8368d6ffff"),  # budget exit -> 063FEAB2
)


def install_row180_ph_g2(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes, *, row181_grid=False):
    base, fragment, patches = scene_code_rva + len(scene_code), bytearray(), []
    iats = {"bridge": export_iat_rva(EXPORTS[0])}
    if row181_grid:
        iats["row181_grid"] = export_iat_rva(GRID_EXPORT)
    for site, raw in ANCHORS:
        if read_bytes(_pe(site), len(raw) // 2).hex() != raw:
            raise ValueError(f"Unexpected row 180 post-hair G2 caller at ELF {site:08x}")

    def begin(site, raw):
        expected = bytes.fromhex(raw)
        if read_bytes(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected row 180 post-hair G2 bytes at ELF {site:08x}")
        address = base + len(fragment)
        patches.append((_pe(site), raw, address, b"\xe9"))
        return _Thunk(address, _pe(site), raw, iats)

    def bridge(t, site):
        t.image()
        t.emit(b"\xbe" + struct.pack("<I", site))
        # RSI=site; RDX=RBP; RCX=_SAVE spill; R8=RBX; R9=R15.
        t.emit("4889ea488b8c24000200004989d84d89f9")
        t.call("bridge")
        t.emit("85c0")
        t.rel("0f84", "stock")

    for site, raw in READERS:
        t = begin(site, raw)
        bridge(t, site)
        t.rel("e9", "reject")
        t.at("stock")
        t.restore()
        t.replay(3, len(raw) // 2)
        fragment.extend(t.finish())

    for site, raw, resume in INLINE:
        t = begin(site, raw)
        bridge(t, site)
        t.emit("83f801")
        t.rel("0f85", "reject")
        t.restore()
        t.resume(resume)
        t.at("stock")
        t.restore()
        t.replay()
        fragment.extend(t.finish())

    for site, raw in BILLBOARD_CALLS:
        t = begin(site, raw)
        bridge(t, site)
        t.rel("e9", "reject")
        t.at("stock")
        t.restore()
        replay = _StockCall(t.base + len(t.code))
        replay.stock_call(site, t.original)
        t.emit(replay.code)
        fragment.extend(t.finish())

    for site, raw in AS_ROWS:
        t = begin(site, raw)
        bridge(t, site)
        t.emit("83f801")
        t.rel("0f85", "reject")
        t.restore()
        t.resume()
        t.at("stock")
        t.restore()
        replay = _StockCall(t.base + len(t.code))
        replay.stock_call(site, t.original)
        t.emit(replay.code)
        fragment.extend(t.finish())

    for site, raw in BLAS:
        t = begin(site, raw)
        bridge(t, site)
        t.rel("e9", "reject")
        t.at("stock")
        t.restore()
        t.replay()
        fragment.extend(t.finish())

    if row181_grid:
        # attach_ps5_row181_rest's two routes; any other shell replays stock.
        for site, raw, mode, rejoin in GRID:
            t = begin(site, raw)
            emit_row181_grid_route(t, mode, rejoin)
            t.restore()
            t.replay()
            fragment.extend(t.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
    return len(patches)
