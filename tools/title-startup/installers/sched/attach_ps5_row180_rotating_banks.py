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


from installers.symbols import sym
import struct

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_PREPARE = b"skylinevice_prepare_row180_rotating_bank"
_RETIRE = b"skylinevice_retire_row180_rotating_bank"
_GUARD = b"skylinevice_guard_row180_rotating_bank"
EXPORTS = (_PREPARE, _RETIRE, _GUARD)

_FACTORIES = (
    (sym("Row180RotatingBanksFactoriesAnchor1"), "e842ffb4fc4883c42084c0752e", 0),
    (sym("Row180RotatingBanksFactoriesAnchor2"), "e887feb4fc4883c42084c0752e", 1),
    (sym("Row180RotatingBanksFactoriesAnchor3"), "e8ccfdb4fc4883c42084c0752e", 2),
    (sym("Row180RotatingBanksFactoriesAnchor4"), "e811fdb4fc4883c42084c0752e", 3),
    (sym("Row180RotatingBanksFactoriesAnchor5"), "e84ffcb4fc4883c42084c0752e", 4),
    (sym("Row180RotatingBanksFactoriesAnchor6"), "e88dfbb4fc4883c42084c0752e", 5),
    (sym("Row180RotatingBanksFactoriesAnchor7"), "e8a3fab4fc4883c42084c0752e", 6),
    (sym("Row180RotatingBanksFactoriesAnchor8"), "e8c4f8b4fc4883c42084c0752e", 7),
)

_RETIREMENT = (
    (sym("Row180RotatingBanksRetirementAnchor9"), "488b1d466bc307", 0),
    (sym("Row180RotatingBanksRetirementAnchor10"), "488b1d8e6bc307", 1),
    (sym("Row180RotatingBanksRetirementAnchor11"), "488b1d066cc307", 2),
    (sym("Row180RotatingBanksRetirementAnchor12"), "488b1df66bc307", 3),
    (sym("Row180RotatingBanksRetirementAnchor13"), "488b1dee6bc307", 4),
    (sym("Row180RotatingBanksRetirementAnchor14"), "488b1d26e4c307", 5),
    (sym("Row180RotatingBanksRetirementAnchor15"), "488b1dfe6bc307", 6),
    (sym("Row180RotatingBanksRetirementAnchor16"), "488b1d1ee4c307", 7),
)

_READS = (
    (sym("Row180RotatingBanksReadsAnchor17"), "4c8b351e50b90b", 1),
    (sym("Row180RotatingBanksReadsAnchor18"), "4c8b352150b90b", 2),
    (sym("Row180RotatingBanksReadsAnchor19"), "4c8b353eaf480b", 0),
    (sym("Row180RotatingBanksReadsAnchor20"), "4c8b35b1ad480b", 0),
    (sym("Row180RotatingBanksReadsAnchor21"), "4c8b351ea7470b", 1),
    (sym("Row180RotatingBanksReadsAnchor22"), "4c8b35eda6470b", 2),
    (sym("Row180RotatingBanksReadsAnchor23"), "4c8b3547a6470b", 3),
    (sym("Row180RotatingBanksReadsAnchor24"), "4c8b3589a5470b", 6),
    (sym("Row180RotatingBanksReadsAnchor25"), "4c8b35e3a4470b", 4),
    (sym("Row180RotatingBanksReadsAnchor26"), "488b1dc253b808", 7),
    (sym("Row180RotatingBanksReadsAnchor27"), "488b1d5adab708", 1),
    (sym("Row180RotatingBanksReadsAnchor28"), "488b1d3648b808", 5),
    (sym("Row180RotatingBanksReadsAnchor29"), "488b1d00cdb708", 1),
    (sym("Row180RotatingBanksReadsAnchor30"), "488b3d02cdb708", 2),
    (sym("Row180RotatingBanksReadsAnchor31"), "488b1db5ccb708", 2),
    (sym("Row180RotatingBanksReadsAnchor32"), "488b1d5accb708", 6),
    (sym("Row180RotatingBanksReadsAnchor33"), "488b1d12cab708", 6),
    (sym("Row180RotatingBanksReadsAnchor34"), "488b3dccc9b708", 3),
    (sym("Row180RotatingBanksReadsAnchor35"), "488b1d82c9b708", 3),
    (sym("Row180RotatingBanksReadsAnchor36"), "488b3d3cc9b708", 4),
    (sym("Row180RotatingBanksReadsAnchor37"), "488b1deec8b708", 4),
    (sym("Row180RotatingBanksReadsAnchor38"), "488b05d4c6b708", 0),
    (sym("Row180RotatingBanksReadsAnchor39"), "488b1da3abb708", 0),
    (sym("Row180RotatingBanksReadsAnchor40"), "488b1d07abb708", 0),
    (sym("Row180RotatingBanksReadsAnchor41"), "4c8b3dad389c05", 5),
    (sym("Row180RotatingBanksReadsAnchor42"), "4c8b3d0e249c05", 7),
    (sym("Row180RotatingBanksReadsAnchor43"), "4c8b25a0239c05", 7),
    (sym("Row180RotatingBanksReadsAnchor44"), "4c8b3543ad9a05", 0),
    (sym("Row180RotatingBanksReadsAnchor45"), "4c8b357f219b05", 7),
    (sym("Row180RotatingBanksReadsAnchor46"), "4c8b352e209b05", 5),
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

    check(sym("Row180RenderFamilyRow180RenderFamilyAnchor94"), "554889e541574156")
    check(sym("CreateRetailRotatingSlotTableChildren"), "554889e541574156")
    check(sym("Row180RotatingBanksRow180RotatingBanksAnchor49"), "554889e55350")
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
