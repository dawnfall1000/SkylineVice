"""Diagnostic frontier for trailmapRender's unlowered parameter-wrapper constructor.

This does not replace the constructor. It stops before the stock consumer reads
an owned pass-table shell as a fully constructed console effect. Other callers
and stock effects replay the original call, including its guest return word.
"""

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

EXPORTS = (b"skylinevice_row180_passtables_is_effect",)  # existing IAT ordinal
SITE = sym("SurveyR141bSite")
RETURN = sym("SurveyR141bReturn")
CTOR = sym("SurveyR141bCtor")
WINDOWS = (
    (SITE, "e846040000"),
    (sym("SurveyR141bWindowsAnchor4"), "4c89f74889de31d2"),  # wrapper, effect, mode=0
    (sym("EffectParamsAnchorsAnchor11"), "488d3d53578d03488905d2490a05e8e5a95cfd"),
    (sym("SurveyR141bWindowsAnchor6"), "747261696c6d617072656e64657200"),  # trailmaprender
    (sym("SurveyR141bWindowsAnchor7"), "488b1680b830f5ffff000fb74a06"),  # effect+0 -> header+6
)


def install_survey_r14_1b(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    for elf, stock in WINDOWS:
        raw = bytes.fromhex(stock)
        if read_instructions(_pe(elf), len(raw)) != raw:
            raise ValueError(f"Unexpected trailmapRender parameter wrapper bytes at ELF {elf:#010x}")
    base = scene_code_rva + len(scene_code)
    stock = WINDOWS[0][1]
    t = _Thunk(base, _pe(SITE), stock, {"owned": export_iat_rva(EXPORTS[0])})
    t.rel("488d05", _pe(RETURN))  # lea rax,[rip+expected wrapper caller return]
    t.emit("48394508")           # cmp [rbp+8],rax
    t.rel("0f85", "stock")       # other wrapper loads are not this diagnosis
    t.image()                     # rdi = image; rsi = original effect
    t.call("owned")
    t.emit("85c0")               # test eax,eax
    t.rel("0f85", "reject")
    t.at("stock")
    t.restore()
    t.emit("50")                 # push rax
    t.rel("488d05", _pe(SITE + 5))
    t.emit("48870424")           # xchg [rsp], rax: original return PC, original RAX
    t.rel("e9", _pe(CTOR))
    code = t.finish()
    app_retarget(_pe(SITE), stock, base, b"\xe9")
    scene_code.extend(code)
