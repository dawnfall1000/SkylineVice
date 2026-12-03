"""Checked producer, retirement and first-use guards for the 063EF5E0 rotating banks."""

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

_PREPARE = b"skylinevice_prepare_row180_rotating_bank"
_RETIRE = b"skylinevice_retire_row180_rotating_bank"
_GUARD = b"skylinevice_guard_row180_rotating_bank"
EXPORTS = (_PREPARE, _RETIRE, _GUARD)

_FACTORIES = (
    (0x063EFC19, "e842ffb4fc4883c42084c0752e", 0),
    (0x063EFCD4, "e887feb4fc4883c42084c0752e", 1),
    (0x063EFD8F, "e8ccfdb4fc4883c42084c0752e", 2),
    (0x063EFE4A, "e811fdb4fc4883c42084c0752e", 3),
    (0x063EFF0C, "e84ffcb4fc4883c42084c0752e", 4),
    (0x063EFFCE, "e88dfbb4fc4883c42084c0752e", 5),
    (0x063F00B8, "e8a3fab4fc4883c42084c0752e", 6),
    (0x063F0297, "e8c4f8b4fc4883c42084c0752e", 7),
)

_RETIREMENT = (
    (0x04179A5B, "488b1d466bc307", 0),
    (0x04179A0B, "488b1d8e6bc307", 1),
    (0x04179A1B, "488b1d066cc307", 2),
    (0x04179A3B, "488b1df66bc307", 3),
    (0x04179A4B, "488b1dee6bc307", 4),
    (0x04179A7B, "488b1d26e4c307", 5),
    (0x04179A2B, "488b1dfe6bc307", 6),
    (0x04179A8B, "488b1d1ee4c307", 7),
)

_READS = (
    (0x0021B57B, "4c8b351e50b90b", 1),
    (0x0021B600, "4c8b352150b90b", 2),
    (0x00925663, "4c8b353eaf480b", 0),
    (0x009257F0, "4c8b35b1ad480b", 0),
    (0x00935E7B, "4c8b351ea7470b", 1),
    (0x00935F34, "4c8b35eda6470b", 2),
    (0x00935FEA, "4c8b3547a6470b", 3),
    (0x009360A0, "4c8b3589a5470b", 6),
    (0x00936156, "4c8b35e3a4470b", 4),
    (0x03232AE7, "488b1dc253b808", 7),
    (0x03232B3F, "488b1d5adab708", 1),
    (0x0323366B, "488b1d3648b808", 5),
    (0x03233899, "488b1d00cdb708", 1),
    (0x0323391F, "488b3d02cdb708", 2),
    (0x0323396C, "488b1db5ccb708", 2),
    (0x032339CF, "488b1d5accb708", 6),
    (0x03233C17, "488b1d12cab708", 6),
    (0x03233C65, "488b3dccc9b708", 3),
    (0x03233CAF, "488b1d82c9b708", 3),
    (0x03233CFD, "488b3d3cc9b708", 4),
    (0x03233D4B, "488b1deec8b708", 4),
    (0x03233ECD, "488b05d4c6b708", 0),
    (0x032359FE, "488b1da3abb708", 0),
    (0x03235A9A, "488b1d07abb708", 0),
    (0x063F45F4, "4c8b3dad389c05", 5),
    (0x063F5A9B, "4c8b3d0e249c05", 7),
    (0x063F5B09, "4c8b25a0239c05", 7),
    (0x0640585E, "4c8b3543ad9a05", 0),
    (0x06405D2A, "4c8b357f219b05", 7),
    (0x06405E73, "4c8b352e209b05", 5),
)


def install_row180_rotating_banks(
    scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes, *, bound_reads=()
):
    """Register only the eight callsites inside the verified top-level producer."""
    iats = {
        "prepare": export_iat_rva(_PREPARE),
        "retire": export_iat_rva(_RETIRE),
        "guard": export_iat_rva(_GUARD),
    }
    bound_reads = frozenset(bound_reads)
    if not bound_reads <= {site for site, _, _ in _READS}:
        raise ValueError("Unknown 063EF5E0 rotating-bank binding replacement")
    base = scene_code_rva + len(scene_code)
    fragment, patches = bytearray(), []

    def check(site, original):
        blob = bytes.fromhex(original)
        if read_bytes(_pe(site), len(blob)) != blob:
            raise ValueError(f"Unexpected rotating-bank instructions at ELF {site:#x}")

    def begin(site, original, index):
        check(site, original)
        addr = base + len(fragment)
        patches.append((_pe(site), original, addr, b"\xe9"))
        thunk = _Thunk(addr, _pe(site), original, iats)
        thunk.emit(b"\xbe" + struct.pack("<I", index))
        return thunk

    check(0x063EF5E0, "554889e541574156")
    check(0x02F3FB60, "554889e541574156")
    check(0x04179A00, "554889e55350")
    for site, window, index in _FACTORIES:
        check(site + 5, window[10:])
        thunk = begin(site, window[:10], index)
        thunk.emit("488b942400020000")  # RDX: original argument spill.
        thunk.image()
        thunk.call("prepare")
        thunk.emit("85c0")
        thunk.rel("0f84", "stock")
        thunk.emit("83f801")
        thunk.rel("0f84", "result")
        thunk.emit("83f803")
        thunk.rel("0f85", "reject")
        thunk.emit("31c0")  # Original caller retains its AL=false arm.
        thunk.at("result")
        thunk.keep_result(low_byte=True)
        thunk.restore()
        thunk.resume()
        thunk.at("stock")
        thunk.restore()
        thunk.replay(1, 5)
        fragment.extend(thunk.finish())

    for entries, key in ((_RETIREMENT, "retire"), (_READS, "guard")):
        for site, original, index in entries:
            if key == "guard" and site in bound_reads:
                check(site, original)
                continue
            thunk = begin(site, original, index)
            if key == "guard":
                thunk.emit(b"\xba" + struct.pack("<I", site))
            thunk.image()
            thunk.call(key)
            thunk.emit("84c0")
            thunk.rel("0f84", "reject")
            thunk.restore()
            size = len(bytes.fromhex(original))
            thunk.replay(size - 4, size)
            fragment.extend(thunk.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
