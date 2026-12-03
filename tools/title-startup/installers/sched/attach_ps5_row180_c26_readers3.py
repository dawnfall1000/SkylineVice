"""Offline-checked C26 reader follow-up. Never arms the owner by default."""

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

from installers.vkcore.attach_ps5_row181_mirror import _Thunk as _StockCall
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_row180_c26_reader3",)
LUT = 0x0D6FF3F8
BIND = 0x06491FAC
ACCESS = (
    (0x02D74551, "488b15a0ae980a", 0x02D745C4, "488bb8d8ffffff"),
    (0x064768ED, "488b157c53a805", 0x0647695C, "4189c5"),
)
REPLACED_GUARDS = frozenset((BIND, *(site for site, *_ in ACCESS)))


def install_row180_c26_readers3(scene_code, scene_rva, export_iat_rva, app_retarget, read_bytes, *, enable=False):
    if not enable:
        return 0
    iat = {"bridge": export_iat_rva(EXPORTS[0])}
    patches, code = [], bytearray()

    def check(site, original):
        expected = bytes.fromhex(original)
        if read_bytes(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected C26 readers3 bytes at ELF {site:08X}")

    for site, original in (
        (0x00929C60, "554889e541574156415541545350"),
        (0x00929CA2, "4f397cec40743089d8b9010000004f897cec40"),
        (0x00929D30, "4f397cf440742f80e303b8010000004f897cf440"),
        (0x02D7458C, "6639f17333"),
        (0x02D745A1, "6639f1731e"),
        (0x02D745BF, "e8ccb24cfd"),
        (0x02D745C4, "48833dfc56670700"),
        (0x06476921, "6639f17336"),
        (0x06476936, "6639f17321"),
        (0x06476957, "e8348fdcf9"),
        (0x0647695C, "8b8dfcfdffff410fb7c5"),
    ):
        check(site, original)

    def begin(site, original):
        check(site, original)
        entry = scene_rva + len(scene_code) + len(code)
        patches.append((_pe(site), original, entry, b"\xe9"))
        t = _Thunk(entry, _pe(site), original, iat)
        t.emit(b"\xbe" + struct.pack("<I", site))
        t.image()
        t.call("bridge")
        t.emit("4885c0")
        t.rel("0f84", "stock")
        t.emit("4883f801")
        t.rel("0f84", "reject")
        return t

    def call_at(t, site, target):
        stock = _StockCall(t.base + len(t.code))
        stock.stock_call(site, b"\xe8" + struct.pack("<i", target - site - 5))
        t.emit(stock.code)

    # 0092A310 unwraps backing+28 then performs the same primary and secondary
    # slot update as 00929C60. The latter takes the already selected operand.
    t = begin(BIND, "488b0545d426070fb73d7290a805488b7008e84d8349fa")
    t.emit("4c8b9c240002000049894328")  # replace saved RSI with opaque identity
    t.restore()
    t.rel("0fb73d", _pe(0x0BF1B02C))
    call_at(t, BIND + 18, 0x00929C60)
    t.at("stock")
    t.restore()
    t.rel("488b05", _pe(LUT))
    t.rel("0fb73d", _pe(0x0BF1B02C))
    t.emit("488b7008")
    call_at(t, BIND + 18, 0x0092A310)
    code.extend(t.finish())

    for site, original, rejoin, live_in in ACCESS:
        t = begin(site, original)
        t.emit("4883f802")
        t.rel("0f85", "reject")
        t.restore()
        t.emit(live_in)
        t.resume(rejoin)
        t.at("stock")
        t.restore()
        t.replay(3, 7)
        code.extend(t.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(code)
    return len(patches)
