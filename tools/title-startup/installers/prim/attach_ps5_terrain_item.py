"""Publish the selected terrain item's engine spans before descriptor packing."""

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_terrain_item_bind",)

# Semantic loads in 0091E8E0. The first pair straddles the optional profiler.
# Keep the F binding, profiling calls and companion context update in the title.
# (site, original, section, first stock instruction after this publication)
WINDOWS = (
    (0x0091E9D2, "0fb705c1d8a40b", 0, 0x0091EA9F),
    (0x0091EC77, "0fb7051cd6a40b", 0, 0x0091EAA4),
    (0x0091EAA4, "0fb705f1d7a40b", 1, 0x0091EB6A),
    (0x0091EBA2, "0fb705f5d6a40b", 2, 0x0091EC68),
)
ANCHORS = (
    (0x0091E8F6, "4889fb"),            # selected item in RBX
    (0x0091EA9F, "e85c156eff"),
    (0x0091EB6A, "48833df6b1ac0900"),
    (0x0091ED92, "e819650000"),        # preserve 009252B0 on the companion
    (0x0091EC68, "4883c4085b415c41"),
)


def item_thunk(base, iat, site, original, section, continuation):
    t = _Thunk(base, _pe(site), original, {"bind": iat})
    t.emit("4889de")  # rsi = selected item
    t.emit(b"\xba" + section.to_bytes(4, "little"))
    t.image()
    t.call("bind")
    t.emit("83f801")
    t.rel("0f87", "reject")
    t.rel("0f84", "native")
    t.restore()
    t.replay(disp_offset=3, rip_end=7)  # relocate movzx eax,word ptr [rip+...]
    t.at("native")
    t.restore()
    t.resume(continuation)
    return t.finish()


def install_terrain_item(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    for site, original, *_ in (*WINDOWS, *ANCHORS):
        raw = bytes.fromhex(original)
        if read_bytes(_pe(site), len(raw)) != raw:
            raise ValueError(f"unexpected terrain item instructions at ELF {site:#010x}")
    iat = export_iat_rva(EXPORTS[0])
    for window in WINDOWS:
        site, original, *_ = window
        base = scene_code_rva + len(scene_code)
        scene_code.extend(item_thunk(base, iat, *window))
        app_retarget(_pe(site), original, base, b"\xe9")
    return len(WINDOWS)
