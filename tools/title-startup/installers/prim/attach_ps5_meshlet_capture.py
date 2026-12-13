"""00312A10 capture-side tessellation, after the engine reservation test."""

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_meshlet_capture",)
SETUP = (0x00312B1C, "48833d9c710d0a00", 0x0031308F)
BLOCK = (0x003130C2, "8d8300c4d344", 0x0031384E)
ANCHORS = (
    (0x00312A90, "0fb64c0118"),  # selector from the published effect
    (0x00312AC1, "80b82defffff00"),
    (0x00312B01, "e85a6cffff"),
    (0x00312B0F, "80b82cefffff00"),
    (0x00312F38, "49be100000004f130100"),
    (0x00313098, "448bb028efffff"),
    (0x003130B4, "448975b0"),
    (0x003133B2, "448b75b0"),
    (0x003130BB, "83e30f41c1e605"),
    (0x0031384E, "41ffc641ffc7443b7db4"),
)


def capture_thunk(base, iat, window):
    site, original, continuation = window
    t = _Thunk(base, _pe(site), original, {"capture": iat})
    if window == SETUP:
        t.emit("4889c6")  # rsi = guest TLS, still live from 00312B06
    else:
        t.emit("31f6")  # block, no TLS store
    t.emit("4889ea")  # rdx = guest frame
    t.emit("89d9")    # ecx = bin in the block loop
    t.emit("4589f0")  # r8d = first meshlet
    t.image()
    t.call("capture")
    t.emit("83f801")
    t.rel("0f87", "reject")
    t.rel("0f84", "native")
    t.restore()
    if window == SETUP:
        t.replay(disp_offset=3, rip_end=8)
    else:
        t.replay()
    t.at("native")
    t.restore()
    if window == BLOCK:
        # 003130B4 saves the full reservation cursor before R14D is
        # reused for the first meshlet. Restore as at 003133B2 before INC.
        t.emit("448b75b0")
    t.resume(continuation)
    return t.finish()


def install_meshlet_capture(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    for site, original, *_ in (SETUP, BLOCK, *ANCHORS):
        raw = bytes.fromhex(original)
        if read_bytes(_pe(site), len(raw)) != raw:
            raise ValueError(f"unexpected meshlet capture instructions at ELF {site:#010x}")
    iat = export_iat_rva(EXPORTS[0])
    for window in (SETUP, BLOCK):
        site, original, _ = window
        base = scene_code_rva + len(scene_code)
        scene_code.extend(capture_thunk(base, iat, window))
        app_retarget(_pe(site), original, base, b"\xe9")
    return 2
