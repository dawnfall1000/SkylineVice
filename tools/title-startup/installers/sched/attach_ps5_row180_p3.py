"""Row-180 P3: guard the unlowered trailmapRender parameter binding.

The constructor, selector scans, transient planner and streaming resolver retain
stock execution (including existing owners). Only the selected semantic binding
arm of the native trailmapRender wrapper is stopped, not wrapper construction.
"""

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_row180_p3_trailmap_bind_guard",)
CUT = 0x00C7E78D
WINDOWS = {va: bytes.fromhex(raw) for va, raw in {
    0x00C7E6E0: "554889e5",  # live RBP is this tail-called routine's frame
    0x00C7E716: "81fe1c85733d746f",  # resolved member class selects this bind
    CUT: "488b05a41c130d",  # load stock global binding receiver
    0x03949741: "e99a4f33fd",  # tail after restoring wrapper constructor RBP
    0x03948ED5: "e846040000",  # return word 03948EDA
    0x0637E446: "e8e5a95cfd",  # outer return word 0637E44B
    0x0637E459: "410fb79ef80c0000",
    0x064D740A: "e8a169eaff",
    0x0637DE68: "e8932d3dfc",
    0x02750C40: "e80b010000",
    0x0386890D: "e86eb88600",
    0x02750F2B: "e830791101",
    0x02750FFC: "e85f781101",
    0x064D7DCE: "e8dd5ad9fb",
    0x0226D9C8: "e8537fcb04",
    0x06F25979: "e822bb2afb",
    0x021D1971: "6601c10f84c0000000",
    0x067512D8: "4889053907a105",
}.items()}


def install_row180_p3(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    for va, original in WINDOWS.items():
        if read_instructions(_pe(va), len(original)) != original:
            raise ValueError(f"Unexpected row180 P3 bytes at ELF {va:08X}")
    base, original = scene_code_rva + len(scene_code), WINDOWS[CUT].hex()
    t = _Thunk(base, _pe(CUT), original, {"guard": export_iat_rva(EXPORTS[0])})
    t.rel("488d05", _pe(0x03948EDA))
    t.emit("48394508")             # current binding frame return (constructor tail)
    t.rel("0f85", "stock")
    t.emit("488b5500")             # wrapper allocator's frame
    t.rel("488d05", _pe(0x0637E44B))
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
