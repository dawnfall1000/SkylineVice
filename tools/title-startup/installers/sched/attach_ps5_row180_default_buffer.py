"""Install the checked row 180 default structured-buffer producer."""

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


import struct

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_PREPARE = b"skylinevice_prepare_row180_default_buffer"
_RETIRE = b"skylinevice_retire_row180_default_buffer"
_CHECK = b"skylinevice_check_row180_default_buffer_edge"
EXPORTS = (_PREPARE, _RETIRE, _CHECK)


def install_row180_default_buffer(scene_code, scene_code_rva, export_iat_rva,
                                  app_retarget, read_bytes):
    base = scene_code_rva + len(scene_code)
    iats = {
        "prepare": export_iat_rva(_PREPARE),
        "retire": export_iat_rva(_RETIRE),
        "check": export_iat_rva(_CHECK),
    }
    fragment, patches = bytearray(), []

    def check(site, original):
        blob = bytes.fromhex(original)
        if read_bytes(_pe(site), len(blob)) != blob:
            raise ValueError(f"Unexpected row 180 default buffer bytes at ELF {site:#x}")

    def begin(site, original):
        check(site, original)
        addr = base + len(fragment)
        patches.append((_pe(site), original, addr, b"\xe9"))
        return _Thunk(addr, _pe(site), original, iats)

    check(0x03DF11FB, "ffd04c8d156ce41908")
    check(0x064D2E4A, "e871e291fd")
    check(0x038D7890, "4883c420c5f8100574b01e064889056d777508")
    check(0x05B9BF3D, "e89e4c75fa48c705c330490600000000")

    thunk = begin(0x038D788B, "e80021bffd")
    thunk.emit("488bb424000200004889ea")  # RSI = saved args, RDX = original RBP.
    thunk.image()
    thunk.call("prepare")
    thunk.emit("85c0")
    thunk.rel("0f84", "stock")
    thunk.emit("83f801")
    thunk.rel("0f84", "sidecar")
    thunk.emit("83f803")
    thunk.rel("0f85", "reject")
    thunk.at("sidecar")
    thunk.emit("31c0")
    thunk.keep_result()
    thunk.restore()
    thunk.resume()
    thunk.at("stock")
    thunk.restore()
    thunk.replay(1, 5)
    fragment.extend(thunk.finish())

    # Retire before the original null test. The binder and reset cuts replay
    # the original instruction whenever that slot has no native owner.
    for site, original, symbol in (
        (0x05B9BF26, "488b3de3304906", "retire"),
        (0x00147BBF, "488b154a74ee0b", "check"),
        (0x0092F1A2, "488b1567fe6f0b", "check"),
        (0x0653C6AA, "488b155f29af05", "check"),
        (0x0652B81A, "4c8935ef37b005", "check"),
    ):
        thunk = begin(site, original)
        if symbol == "check":
            thunk.emit(b"\xbe" + struct.pack("<I", site))
        thunk.image()
        thunk.call(symbol)
        thunk.emit("84c0")
        thunk.rel("0f84", "reject")
        thunk.restore()
        thunk.replay(3, 7)
        fragment.extend(thunk.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
