"""Detached row 180 initialized structured bank (ELF VAs)."""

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
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe
from installers.sched.attach_ps5_row180_hair_recipes import _original_call

EXPORTS = (b"skylinevice_row180_next4_create", b"skylinevice_row180_next4_access")
CREATE = sym("DispatchRetailRootFactoryWithOptionAndSelector")
OWNER_RETURN = sym("Row180Next4OwnerReturn")
RETIRE = sym("Row180Next4Retire")
WINDOWS = {
    CREATE: "e8affb5eff",
    sym("Row180Next4WindowsSite4"): "4c8b35438dcf0b",  # nonzero semantic gate reached, binder
    sym("Row180Next4WindowsSite5"): "488b3d3f684a09",  # refresh mapper, both instrumentation paths
    sym("Row180Next4WindowsSite6"): "488b1d1ec36b05",  # command access record
    sym("Row180Next4WindowsSite7"): "488b1d02b66b05",  # alternate incoming edge of same record
    RETIRE: "488b1dbea41406",       # before stock CPU destructor/free
}
ANCHORS = {
    sym("Row180Next4AnchorsSite8"): "e8a27347fd",
    sym("Row180Next4AnchorsSite9"): "e89d010000",
    sym("Row181FrameRecordRow181FrameRecordsAnchor5"): "4883c42084c0752a",
    sym("Row180Next4AnchorsSite11"): "cd41",
    sym("Row180Next4AnchorsSite12"): "e802381afc",
    sym("Row180Next4AnchorsSite13"): "48c7053c5d140600000000",
}


def install_row180_next4(scene_code, scene_code_rva, export_iat_rva,
                         app_retarget, read_bytes, *, enable=False):
    """Keep disabled until refresh/bind/access consumers use native leases."""
    for elf, raw in (*WINDOWS.items(), *ANCHORS.items()):
        expected = bytes.fromhex(raw)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected row 180 next4 window ELF {elf:#010x}")
    if not enable:
        return
    iats = dict((key, export_iat_rva(name)) for key, name in
                zip(("create", "access"), EXPORTS, strict=True))
    code, patches = bytearray(), []
    for site, raw in WINDOWS.items():
        base = scene_code_rva + len(scene_code) + len(code)
        t = _Thunk(base, _pe(site), raw, iats)
        if site == CREATE:
            t.rel("488d05", _pe(OWNER_RETURN))
            t.emit("48394508")                     # wrapper's original caller
            t.rel("0f85", "stock")
            t.emit("85f6")                         # shell mode must be 0
            t.rel("0f85", "reject")
            t.emit("4183f801")                     # factory attribute
            t.rel("0f85", "reject")
            t.emit("4c8b5d00498d43b84c39c8")       # R9 must be outer RBP - 0x48
            t.rel("0f85", "reject")
            t.emit("4c8b9c2400020000")             # spill immediately before align
            t.emit("4183bbd80000002d")             # original stack kind, +8
            t.rel("0f85", "reject")
            t.emit("4183bbe000000000")             # original stack variant, +0x10
            t.rel("0f85", "reject")
            t.emit("4889fe4d89c8458b8bd0000000")   # RSI shell; R8 desc; R9D flags
            t.image()
            t.call("create")
            t.emit("83f801")
            t.rel("0f84", "result")
            t.emit("83f803")
            t.rel("0f85", "reject")
            t.emit("31c0")                         # actual original false result
            t.at("result")
            t.keep_result(low_byte=True)
            t.restore()
            t.resume()                             # stack cleanup/test in stock wrapper
            t.at("stock")
            t.restore()
            _original_call(t, sym("CreateRetailRotatingSlotTableChildren"))
        else:
            t.emit("be01000000" if site == RETIRE else "31f6")
            t.image()
            t.call("access")
            t.emit("85c0")
            t.rel("0f85", "reject")
            t.restore()
            t.replay(3, 7)
        code.extend(t.finish())
        patches.append((_pe(site), raw, base, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(code)
