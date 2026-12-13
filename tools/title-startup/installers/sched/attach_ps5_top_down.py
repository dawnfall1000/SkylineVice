"""0093C1CC top-down texture pair before the two CPU constant paths."""

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_top_down_pair",)
SITE = 0x0093C1CC
ORIGINAL = "4084cf0f852d0c0000"
DEFAULT = 0x0093CDEB
LIVE = 0x0093CE3A
ANCHORS = (
    (0x0093AA56, "e935170000"),
    (0x0093C1D5, "48833de3daaa0900"),
    (0x0093CE02, "488b700889df"),
    (DEFAULT, "c5e057dbe9f7f5ffff"),
    (LIVE, "48630daba1d70d"),
)


def top_down_thunk(base, iat):
    t = _Thunk(base, _pe(SITE), ORIGINAL, {"pair": iat})
    # Preserve the title's DIL/CL selection before loading the image in RDI.
    t.emit("31f64084cf480f45f0")  # xor esi,esi; test dil,cl; cmovne rsi,rax
    t.image()
    t.call("pair")
    t.emit("83f802")
    t.rel("0f87", "reject")
    t.rel("0f84", "live")
    t.emit("85c0")
    t.rel("0f85", "default")
    t.restore()
    t.replay(disp_offset=5, rip_end=9)
    t.at("default")
    t.restore()
    t.resume(DEFAULT)
    t.at("live")
    t.restore()
    t.resume(LIVE)
    return t.finish()


def install_top_down(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    for site, original in ((SITE, ORIGINAL), *ANCHORS):
        raw = bytes.fromhex(original)
        if read_bytes(_pe(site), len(raw)) != raw:
            raise ValueError(f"unexpected top-down instructions at ELF {site:#010x}")
    base = scene_code_rva + len(scene_code)
    scene_code.extend(top_down_thunk(base, export_iat_rva(EXPORTS[0])))
    app_retarget(_pe(SITE), ORIGINAL, base, b"\xe9")
    return 1
