"""Lower row-180 billboard default texture recipes without console indices."""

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

EXPORTS = (b"skylinevice_apply_default_reader",)
RECORD = (sym("DefaultReadersRecordAnchor1"), "488b151342270b488b5228488b5218482b150482280b48c1ea0589511c895120895124")
ARRAYS = (sym("DefaultReadersArraysAnchor2"), "488b057637270b488b156f77280b488d356074a10831ff488b48284c8b41184929d049c1e805448904374883c7044881ff0050000075e431ff4c8b41184929d049c1e805448984be0050000048ffc74881ff0014000075e1")
REFRESH = (sym("DefaultReadersRefreshAnchor3"), "4c897a18e84c4907ff")
RETIRE = (sym("DefaultReadersRetireAnchor4"), "488b3d76c35805")
NONEMPTY = ((sym("DefaultReadersNonemptyAnchor5"), "488b05de045d08"), (sym("DefaultReadersNonemptyAnchor6"), "488b3586025d08"),
            (sym("DefaultReadersNonemptyAnchor7"), "c5f81005c768cf08"))
WINDOWS = (RECORD, ARRAYS, REFRESH, RETIRE, *NONEMPTY)
CHECKS = ((sym("DefaultReadersChecksAnchor8"), "4889057113a2084889057213a2084889153313a2084889056c13a208"),
          (sym("DefaultReadersChecksAnchor9"), "8b0d39e0d7054885c90f8436030000"))


def emit_reader(base, window, iat):
    site, original = window
    t = _Thunk(base, _pe(site), original, {"reader": iat})
    if window == RECORD:
        t.emit("4889ca89c1")  # record = RCX, ordinal = EAX
    else:
        t.emit("31d231c9")
    t.emit(b"\xbe" + struct.pack("<I", site))
    t.image()
    t.call("reader")
    t.emit("85c0")
    t.rel("0f84", "stock")
    t.emit("83f801")
    t.rel("0f85", "reject")
    if window in NONEMPTY:
        # The Rust reader refuses (2) every nonempty descriptor consumer and never returns 1
        # here; resuming would leave RAX/XMM0 without the stock load these windows replace
        # (r50-r3 rax audit). Make that contract explicit instead of resuming.
        t.rel("e9", "reject")
    t.restore()
    if window == ARRAYS:
        # Stock uses the original (here absent) object in RAX when later
        # copying three optional aliases. No guest handle is published.
        t.emit("b800000000")
    if window == REFRESH:
        t.emit("4c897a18")  # preserve CPU source-descriptor store
    t.resume()
    t.at("stock")
    t.restore()
    if window == REFRESH:
        t.emit("4c897a184153")  # replay store; temporarily save R11
        t.rel("4c8d1d", _pe(sym("DefaultReadersEmitReaderSite10")))
        t.emit("4c871c24")  # original guest return word, R11 restored
        t.rel("e9", _pe(sym("CrendererInitTransferTarget")))
    else:
        rip_offsets = {RECORD: (3, 18), ARRAYS: (3, 10, 17)}.get(window, (len(t.original) - 4,))
        start = 0
        for disp in rip_offsets:
            end = disp + 4
            (rel,) = struct.unpack_from("<i", t.original, disp)
            t.rel(t.original[start:disp], t.site + end + rel)
            start = end
        t.emit(t.original[start:])  # internal loop rel8s are unchanged
        t.resume()
    return t.finish()


def install_default_readers(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    for elf, original in (*WINDOWS, *CHECKS):
        expected = bytes.fromhex(original)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected default reader bytes at ELF {elf:#x}")
    iat = export_iat_rva(EXPORTS[0])
    for window in WINDOWS:
        elf, original = window
        base = scene_code_rva + len(scene_code)
        scene_code.extend(emit_reader(base, window, iat))
        app_retarget(_pe(elf), original, base, b"\xe9")
