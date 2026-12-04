"""Opt-in checked cut for deferred_tiled 1/3, not the enclosing job.

Do not arm until the earlier selected alias barriers and later users are
lowered. Stock CPU formatting at 062F9B7E is outside this cut. Native success
records the write and buffer dependency, then rejoins after the legacy
compute command/budget checks/console barrier (062F9DD1).
"""

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_dispatch_tiled_screen_bounds",)
SITE = 0x062F9B83
STOCK = "488b05fe5e0f05"
REJOIN = 0x062F9DD1
ANCHORS = (
    (0x062F9B54, "837b28004c8b6b080f842b0200004c8b7328"),
    (0x062F9B7E, "e8ddfe5dfa"),
    (0x062F9CF6, "488b8b08010000"),
    (0x062F9D39, "e8426e62fa"),
    (0x062F9DCC, "e8bf5af4f9"),
    (REJOIN, "448a3df55c0f05"),
)


def install_tiled_screen_bounds(scene_code, scene_code_rva, export_iat_rva,
                                app_retarget, read_bytes, *, enable=False):
    if not enable:
        return
    for site, hexbytes in ANCHORS:
        expected = bytes.fromhex(hexbytes)
        if read_bytes(_pe(site), len(expected)) != expected:
            raise ValueError(f"deferred tiled bounds anchor drift at ELF {site:#x}")
    base = scene_code_rva + len(scene_code)
    t = _Thunk(base, _pe(SITE), STOCK, {"dispatch": export_iat_rva(EXPORTS[0])})
    # SysV (image, job RBX, ctx R13, count R14D).
    t.emit("4889de4c89ea4489f1")
    t.image()
    t.call("dispatch")
    t.emit("83f801")
    t.rel("0f87", "reject")
    t.rel("0f82", "stock")
    t.restore()
    t.resume(REJOIN)
    t.at("stock")
    t.restore()
    t.replay(3, 7)
    code = t.finish()
    app_retarget(_pe(SITE), STOCK, base, b"\xe9")
    scene_code.extend(code)
