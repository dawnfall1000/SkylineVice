"""Entry cuts: SwitchRetailLegacyCommandRange 011F5120, ResetCameraAndDefaultConstantBinding 011E0630
and UpdateCameraConstantBinding 0196D630 -> shared native functions.

r415: the three functions work on the renderer context ``[fs:0]-0x28``, which is null on PC in
every mode. Boot r414b (``SKYLINEVICE_NATIVE_JOBS=1``): the stock-run colour picker job (type 45,
01317B80) called ``SwitchRetailLegacyCommandRange(ctx=0, 12)`` and faulted at 011F5142
``mov eax,[rdi+8]``. The two camera functions were blanket UD2 stamps at their entries (stamp map
r383 item 4); they are now served instead. Each entry is replaced by a thunk that tail-calls

- ``skylinevice_switch_retail_legacy_command_range(ctx rdi, range esi, image rdx)``,
- ``skylinevice_reset_camera_and_default_constant_binding(image rdi)`` (no stock arguments),
- ``skylinevice_update_camera_constant_binding(camera rdi, image rsi)``

(``crates/skylinevice-arena-host/src/sched/native_renderer_context.rs``), which return to the caller.
No caller reads ``rax`` (the stock value is the stack-guard word or a context pointer). Call sites
another installer already retargets keep their arms and never reach the entry: for 011F5120 the
regular frame-mode select 0113C9EA, UI composite ranges B8/B9 018E5027 / 018E58EA, the finish-mode
selects 01A1E551 / 06F65207 / 06F70AF5 and (r436) the alternate-output frame-mode select 05308CE4
(7 of 174 rel32 sites); none for the two camera functions
(16 and 49 rel32 sites). The first instructions
(``push rbp; mov rbp,rsp; push r15``) are stock ELF bytes at all three entries (no converter
``mov reg, fs:[0]`` shim in the window). Install order: after every installer that byte-checks
these prologues (none does today) and before the legacy UD2 stamp pass (which no longer lists
them).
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


from installers.vkcore.attach_ps5_row181_mirror import _Thunk


RANGE_EXPORT = b"skylinevice_switch_retail_legacy_command_range"
RESET_EXPORT = b"skylinevice_reset_camera_and_default_constant_binding"
UPDATE_EXPORT = b"skylinevice_update_camera_constant_binding"
EXPORTS = (RANGE_EXPORT, RESET_EXPORT, UPDATE_EXPORT)
_PE = 0x10000
RANGE_SITE = 0x011F5120
RESET_SITE = 0x011E0630
UPDATE_SITE = 0x0196D630
# push rbp; mov rbp,rsp; push r15 (stock ELF bytes at all three entries).
ENTRY_BYTES = "554889e54157"
# lea <image register>, [PE base]: the register after the stock arguments.
CUTS = (
    (RANGE_SITE, RANGE_EXPORT, "488d15"),   # lea rdx (rdi = ctx, esi = range)
    (RESET_SITE, RESET_EXPORT, "488d3d"),   # lea rdi (no arguments)
    (UPDATE_SITE, UPDATE_EXPORT, "488d35"),  # lea rsi (rdi = camera)
)


def install_renderer_context_cuts(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    """Byte-checked entry jumps to tail-call thunks; the export returns to the stock caller."""
    thunks = []
    for site, export, lea in CUTS:
        thunk = _Thunk(scene_code_rva + len(scene_code))
        thunk.rel(lea, 0)
        thunk.rel("ff25", export_iat_rva(export))  # jmp [iat]
        app_retarget(site + _PE, ENTRY_BYTES, thunk.base, b"\xe9")
        scene_code.extend(thunk.code)
        thunks.append(thunk.base)
    return tuple(thunks)
