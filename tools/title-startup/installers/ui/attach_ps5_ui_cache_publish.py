"""UI mesh-cache page mirror taps (ELF VAs; r23-p5). Both always replay stock.

Op 7 at 00515644 runs after the stock miss producer 02FE2440 returned and
mirrors the finished cache entry ([batch+20], batch = preserved R15) into the
native page buffers. Op 8 at 02979DE0 (RDI = entry) withdraws a retired entry.
Both ride the existing `skylinevice_sf_publish` export (no new export). Install
after attach_ps5_ui_batches' byte check: those anchors cover 00515675 and
02979DE0 and are unchanged by these windows.
"""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORT = b"skylinevice_sf_publish"
OP_PUBLISH = 7
OP_RETIRE = 8
# (ELF VA, original bytes, op, RCX argument, relocate=(disp_offset, rip_end) or None)
SITES = (
    # test al,al ; je 005156F9 -- R15 (callee-saved, untouched by the save block) = batch.
    (0x00515644, "84c00f84ad000000", OP_PUBLISH, "4c89f9", (4, 8)),
    # push rbp; mov rbp,rsp; push r15; push r14; push r13; push r12 -- position independent.
    (0x02979DE0, "554889e54157415641554154", OP_RETIRE, "31c9", None),
)


def install_ui_cache_publish(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    for va, raw, *_ in SITES:
        if read_instructions(_pe(va), len(raw) // 2) != bytes.fromhex(raw):
            raise ValueError(f"Unexpected UI cache publication window at ELF {va:#010x}")
    iats = {"bridge": export_iat_rva(EXPORT)}
    fragment = bytearray()
    patches = []
    for va, raw, op, rcx, relocate in SITES:
        entry = scene_code_rva + len(scene_code) + len(fragment)
        t = _Thunk(entry, _pe(va), raw, iats)
        t.image()                                    # RDI = image
        t.emit(b"\xbe" + op.to_bytes(4, "little"))   # ESI = operation
        t.emit("488b942400020000" + rcx)             # RDX = saved regs; RCX = per-site argument
        t.call("bridge")
        t.restore()
        t.replay(*(relocate or ()))
        fragment.extend(t.finish())
        patches.append((_pe(va), raw, entry, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
    return len(patches)
