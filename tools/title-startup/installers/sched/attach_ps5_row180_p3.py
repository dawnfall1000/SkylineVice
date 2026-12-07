"""Row-180 P3: guard the unlowered trailmapRender parameter binding.

The constructor, selector scans, transient planner and streaming resolver retain
stock execution (including existing owners). Only the selected semantic binding
arm of the native trailmapRender wrapper is stopped, not wrapper construction.
"""

from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_row180_p3_trailmap_bind_guard",)
CUT = sym("Row180P3Cut")
WINDOWS = {va: bytes.fromhex(raw) for va, raw in {
    sym("Row180P3WindowsSite4"): "554889e5",  # live RBP is this tail-called routine's frame
    sym("Row180P3WindowsSite5"): "81fe1c85733d746f",  # resolved member class selects this bind
    CUT: "488b05a41c130d",  # load stock global binding receiver
    sym("Row180P3WindowsSite6"): "e99a4f33fd",  # tail after restoring wrapper constructor RBP
    sym("SurveyR141bSite"): "e846040000",  # return word 03948EDA
    sym("EffectParamsAnchorsAnchor12"): "e8e5a95cfd",  # outer return word 0637E44B
    sym("LoadTrailmapTechniqueCount"): "410fb79ef80c0000",
    sym("Row180PhG5AnchorsAnchor338"): "e8a169eaff",
    sym("Row180P3WindowsSite11"): "e8932d3dfc",
    sym("Row180P3WindowsSite12"): "e80b010000",
    sym("PrimKeyedextraAnchorsAnchor15"): "e86eb88600",
    sym("PrimKeyedextraAnchorsAnchor8"): "e830791101",
    sym("PrimKeyedextraAnchorsAnchor9"): "e85f781101",
    sym("Row180P3WindowsSite16"): "e8dd5ad9fb",
    sym("Row180P3WindowsSite17"): "e8537fcb04",
    sym("Row180P3WindowsSite18"): "e822bb2afb",
    sym("Row180DrainWindowsSite10"): "6601c10f84c0000000",
    sym("Row180P3WindowsSite20"): "4889053907a105",
}.items()}


def install_row180_p3(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    for va, original in WINDOWS.items():
        if read_instructions(_pe(va), len(original)) != original:
            raise ValueError(f"Unexpected row180 P3 bytes at ELF {va:08X}")
    base, original = scene_code_rva + len(scene_code), WINDOWS[CUT].hex()
    t = _Thunk(base, _pe(CUT), original, {"guard": export_iat_rva(EXPORTS[0])})
    t.rel("488d05", _pe(sym("Row180P3Row180P3Site2")))
    t.emit("48394508")             # current binding frame return (constructor tail)
    t.rel("0f85", "stock")
    t.emit("488b5500")             # wrapper allocator's frame
    t.rel("488d05", _pe(sym("SurveyR141bReturn")))
    t.emit("48394208")
    t.rel("0f85", "stock")
    t.emit("488b33")               # the existing CPU wrapper's effect, RBX unchanged
    t.image()
    t.call("guard")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.at("stock")
    t.restore()
    t.replay(3, 7)
    code = t.finish()
    app_retarget(_pe(CUT), original, base, b"\xe9")
    scene_code.extend(code)
