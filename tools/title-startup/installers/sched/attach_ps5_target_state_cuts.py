"""bc-targets: four shared primitive entry cuts, before ordered-UI call-window cuts.

No title context/TLS shim or BF18A50 mirror is created. Existing call-site arms retain
precedence. Entries are whole original instructions, never converter mov reg,fs:[0] shims.
Native exports return 0 or refusal 2; unlike unused stock returns, 2 traps in the thunk.
"""
from pathlib import Path
import sys
_START = next(p / "tools/title-startup" for p in Path(__file__).resolve().parents
              if (p / "tools/title-startup/installers").is_dir())
if str(_START) not in sys.path:
    sys.path.insert(0, str(_START))
from installers.symbols import sym
from installers.vkcore.attach_ps5_row181_mirror import _Thunk

EXPORTS = (
    b"skylinevice_select_render_phase_color_targets",
    b"skylinevice_select_render_phase_depth_target",
    b"skylinevice_push_renderer_state_stack",
    b"skylinevice_pop_renderer_state_stack",
)
# symbol, byte-checked whole-instruction prefix, export, image-argument LEA register.
CUTS = (
    ("NativeTargetSelectColorEntry", "554889e553", EXPORTS[0], "4c8d05"),  # r8 after cl
    ("NativeTargetSelectDepthEntry", "554889e54883ec20", EXPORTS[1], "4c8d05"),
    ("NativeTargetPushEntry", "8b8710210100", EXPORTS[2], "488d35"),  # rsi after ctx
    ("PopRendererStateStack", "554889e54157", EXPORTS[3], "488d35"),
)


def install_target_state_cuts(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    thunks = []
    for symbol, original, export, lea in CUTS:
        thunk = _Thunk(scene_code_rva + len(scene_code))
        thunk.rel(lea, 0)
        thunk.raw("4883ec08")  # SysV entry rsp%16=8 -> aligned for native call
        thunk.rel("ff15", export_iat_rva(export))
        thunk.raw("4883c40883f80275020f0bc3")  # restore rsp; cmp eax,2; jne ret; ud2; ret
        app_retarget(sym(symbol) + 0x10000, original, thunk.base, b"\xe9")
        scene_code.extend(thunk.code)
        thunks.append(thunk.base)
    return tuple(thunks)
