"""Entry cut: ProcessRetailDecorationSceneLists 02BB3BA0 -> native owner (S7 phase 1).

r393: the whole stock body is replaced at its entry by
``skylinevice_decoration_scene_lists(image, manager)``
(``crates/skylinevice-arena-host/src/post/startup_decoration_scene_lists.rs``), which performs
every game-visible CPU decision and write of the pass and returns to the caller. The three
callers keep their stock lock/gate and unlock: RenderRetailRegularCallback 0113C964,
RenderPhaseType36_PreBuildDrawListJob 02BB3B8F and FinishRetailAlternateOutputRenderCallback
05308CA5; none reads rax after the call (S7 section 4).

The former frontier guards inside 02BB3BA0 (02BB3BCF, 02BB3BE7, 02BB3C82, 02BB3CB4, 02BB3EFA,
02BB3F73, 02BB7901, 02BB793F, 02BB799C), the mode bridges (02BB3CD4, 02BB791B) and the other
installers' sites inside the body cannot run behind this cut and are no longer installed.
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
from installers.vkcore.attach_ps5_row181_mirror import _Thunk


EXPORT = b"skylinevice_decoration_scene_lists"
EXPORTS = (EXPORT,)
_PE = 0x10000
# push rbp; mov rbp,rsp; push r15..r12; push rbx; sub rsp,0A08h (02BB3BA0..02BB3BB4).
ENTRY_BYTES = "554889e54157415641554154534881ec080a0000"


def entry_site():
    return sym("ProcessRetailDecorationSceneLists")


def install_decoration_scene_lists(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    """Byte-checked entry jump to a tail-call thunk: rsi = manager, rdi = image, jmp [iat]."""
    site = entry_site()
    thunk = _Thunk(scene_code_rva + len(scene_code))
    thunk.raw("4889fe")            # mov rsi, rdi (the caller's manager)
    thunk.rel("488d3d", 0)         # lea rdi, [mapped PE base]
    thunk.rel("ff25", export_iat_rva(EXPORT))  # jmp [iat]: the owner returns to the caller
    app_retarget(site + _PE, ENTRY_BYTES, thunk.base, b"\xe9")
    scene_code.extend(thunk.code)
    return thunk.base
