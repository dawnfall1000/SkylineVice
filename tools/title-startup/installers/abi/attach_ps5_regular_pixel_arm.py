"""r159: context-byte guards in the one-time pixel-table arm of RenderRetailRegularCallback 0113C130.

0113D27A..0113D576 runs once the store slot [0B9AB738] is loaded (00695730):
it fetches the texture by hash 0xC4A9C59F29BB24DD (00697B90) into [0B9AB740],
builds a CPU pixel accessor (03CF1670 -> 03CF1810) into [0B9AB748], marks the
legacy command context "work pending" and records the frame epoch in
[0A913B60]. Three frames later the second half (0113D2B9..) marks the context
again and reads every pixel through the accessor (01504CC0, CPU) into the
16-byte colour table 0B9AB750. The accessor and GetPixel are CPU code; the only
console-context use is the byte store `mov byte [ctx+0x12124], 1` with ctx =
[fs:0 - 0x28], which is null on the native build (AV writing 0x12124 at
0113D55F, boots r159a/r1592/r1593).

Each guard is cut on the 7-byte store itself (RAX = the loaded context there):
the opening `mov rax, fs:[0]` holds the converter's TLS shim in the baseline PE
and the following `mov rax, [rax-0x28]` (and, at the second site, the
`mov [rbp-0xA0], r15` store) stay stock. Null context -> skip only the store;
live context -> replay it. Both resumes overwrite the flags before reading
them (0113D566.. -> 0113D29A `sub rcx, rax`; 0113D2ED `cmp word [rdi+8], 0`).
No Rust export.

Other `[reg+0x12124]` stores in 0113C130..0113DC80 (ELF scan, r159):
  0113CC00 / 0113CC9E / 0113CCCD: inside 0113CB41..0113CCD9, skipped by the
    ReadRetailRegularPrimarySlotBeforeAttachmentOperations thunk (resume 0113CCD9).
  0113CF59: inside 0113CF1E..0113D10C, skipped by the RebindRetailRegularSelectedColor
    (phase 2) and BeginRegularUiPrepassState thunks.
  0113CD7C / 0113DA30: NOT covered here. Each is followed by
    `call 0023F890` (resource access bookkeeping, reads [rdi+0x1218C]) with the
    same null context, so skipping the byte alone would move the AV one call
    later; reported to the orchestrator instead.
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

from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

TLS_READ = "64488b042500000000"
CTX_LOAD = "488b80d8ffffff"          # mov rax, [rax-0x28]
CTX_BYTE = "c6802421010001"          # mov byte [rax+0x12124], 1

# (TLS read, stock instructions between the read and the store, store cut, resume)
GUARDS = (
    (sym("RegularPixelArmMarkContext_tls"), CTX_LOAD,
     sym("RegularPixelArmMarkContextCut"), sym("RegularPixelArmMarkContextResume")),
    (sym("RegularPixelArmReadbackMarkContext_tls"), "4c89bd60ffffff" + CTX_LOAD,   # mov [rbp-0xA0], r15
     sym("RegularPixelArmReadbackMarkContextCut"), sym("RegularPixelArmReadbackMarkContextResume")),
)


def guard_windows(read_instructions, read_va, between, cut, resume):
    window = read_instructions(_pe(read_va), 9)
    if window != bytes.fromhex(TLS_READ) and not (window[0] == 0xE9 and window[5:] == b"\x90" * 4):
        raise ValueError(f"Unexpected regular pixel-arm TLS read at ELF {read_va:#010x}: {window.hex()}")
    n = len(between) // 2
    if read_instructions(_pe(read_va + 9), n) != bytes.fromhex(between) or cut != read_va + 9 + n:
        raise ValueError(f"Unexpected regular pixel-arm context load before ELF {cut:#010x}")
    if read_instructions(_pe(cut), 7) != bytes.fromhex(CTX_BYTE) or resume != cut + 7:
        raise ValueError(f"Unexpected regular pixel-arm context byte store at ELF {cut:#010x}")


def build_guard(entry, cut, resume):
    t = _Thunk(entry, _pe(cut), CTX_BYTE, {})
    t.code = bytearray()                 # only the flags change
    t.emit("4885c0")                     # test rax, rax (the loaded legacy context)
    t.rel("0f84", _pe(resume))           # null: skip the byte store only
    t.emit(CTX_BYTE)                     # live: replay it
    t.rel("e9", _pe(resume))
    return t


def install_regular_pixel_arm(scene_code, scene_code_rva, app_retarget, read_instructions):
    fragment = bytearray()
    patches = []
    for read_va, between, cut, resume in GUARDS:
        guard_windows(read_instructions, read_va, between, cut, resume)
        entry = scene_code_rva + len(scene_code) + len(fragment)
        fragment.extend(build_guard(entry, cut, resume).finish())
        patches.append((_pe(cut), CTX_BYTE, entry, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
    return len(patches)
