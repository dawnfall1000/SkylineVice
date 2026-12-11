"""bc-hair: null-context guards in RolloverRetailCommandContextAndWaitForReceipt 03CF16F0.

Stock (03CF16F0, called by RunHairKeyBankTransferCallback 06F684C0 at 06F6DCEA and by the
03CF16B0 thunk) runs InitRetailTexturePixelAccessor (CPU), then marks the renderer context
"work pending" (`mov byte [ctx+0x12124], 1`), and, when `ctx+0xC == 1` (live ACB child),
rolls the context over and waits for the receipt; otherwise it waits on the last issued label
[0E3BED00]. WaitForRendererStamp 00255CC0 is already the native frame-completion reader
(attach_ps5_frame_completion.py). With ctx = [fs:0]-0x28 = null natively, the two byte stores
and the `ctx+0xC` test fault, nothing else touches the context.

Cuts (the `mov rax, fs:[0]` before each load stays stock: converter TLS shim in the baseline PE):
  1. 03CF171D..03CF172A  store, `cmp [rdi+0xC],1`, `jne 03CF1753` : null ctx -> `jmp 03CF1753`
     (the stock ctx+0xC != 1 arm: wait on the last issued label); live ctx replays the three
     instructions and both branch outcomes.
  2. 03CF177A  second store (shared guard of attach_ps5_regular_pixel_arm): null ctx skips it.
Everything else (receipt wait, the optional sub_3CF2900 CPU follow-up, the return) is stock.
No Rust export; no title-visible store is dropped (the byte is a console-context cell).
"""
from pathlib import Path as _P
import struct
import sys as _sys
_START = next(p / "tools/title-startup" for p in _P(__file__).resolve().parents
              if (p / "tools/title-startup/installers").is_dir())
if str(_START) not in _sys.path:
    _sys.path.insert(0, str(_START))

from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe
from installers.abi.attach_ps5_regular_pixel_arm import CTX_BYTE, CTX_LOAD, TLS_READ, build_guard, guard_windows

EXPORTS = ()
SITE1_TLS = sym("HairTransferRolloverCtx1_tls")
SITE1_BETWEEN = "488bb8d8ffffff"            # mov rdi, [rax-0x28]
SITE1_CUT = sym("HairTransferRolloverCtx1Cut")
SITE1_RAW = "c6872421010001" "807f0c01" "7529"  # store, cmp byte [rdi+0xC],1, jne +0x29
SITE1_RESUME = SITE1_CUT + 13
SITE1_ELSE = sym("HairTransferRolloverLastIssuedArm")
SITE2_TLS = sym("HairTransferRolloverCtx2_tls")
SITE2_CUT = sym("HairTransferRolloverCtx2Cut")
SITE2_RESUME = sym("HairTransferRolloverCtx2Resume")


def build_site1(entry):
    t = _Thunk(entry, _pe(SITE1_CUT), SITE1_RAW, {})
    t.code = bytearray()                 # only the flags change
    t.emit("4885ff")                     # test rdi, rdi (the loaded legacy context)
    t.rel("0f84", _pe(SITE1_ELSE))       # null: no context child, wait on the last issued label
    t.emit(CTX_BYTE.replace("c680", "c687"))  # live: mov byte [rdi+0x12124], 1
    t.emit("807f0c01")                   # cmp byte [rdi+0xC], 1
    t.rel("0f85", _pe(SITE1_ELSE))       # jne (stock rel8 target 03CF1753)
    t.rel("e9", _pe(SITE1_RESUME))
    return t


def install_hair_transfer_cuts(scene_code, scene_code_rva, app_retarget, read_instructions):
    for tls, between, cut, resume in ((SITE1_TLS, SITE1_BETWEEN, SITE1_CUT, SITE1_RESUME),
                                      (SITE2_TLS, CTX_LOAD, SITE2_CUT, SITE2_RESUME)):
        window = read_instructions(_pe(tls), 9)
        if window != bytes.fromhex(TLS_READ) and not (window[0] == 0xE9 and window[5:] == b"\x90" * 4):
            raise ValueError(f"Unexpected hair-transfer TLS read at ELF {tls:#010x}: {window.hex()}")
        n = len(between) // 2
        if read_instructions(_pe(tls + 9), n) != bytes.fromhex(between) or cut != tls + 9 + n:
            raise ValueError(f"Unexpected hair-transfer context load before ELF {cut:#010x}")
    if read_instructions(_pe(SITE1_CUT), 13) != bytes.fromhex(SITE1_RAW):
        raise ValueError(f"Unexpected hair-transfer store/test at ELF {SITE1_CUT:#010x}")
    if SITE1_CUT + 13 + 0x29 != SITE1_ELSE:
        raise ValueError("hair-transfer jne target mismatch")
    guard_windows(read_instructions, SITE2_TLS, CTX_LOAD, SITE2_CUT, SITE2_RESUME)
    fragment = bytearray()
    entry = scene_code_rva + len(scene_code)
    fragment.extend(build_site1(entry).finish())
    app_retarget(_pe(SITE1_CUT), SITE1_RAW, entry, b"\xe9")
    entry2 = scene_code_rva + len(scene_code) + len(fragment)
    fragment.extend(build_guard(entry2, SITE2_CUT, SITE2_RESUME).finish())
    app_retarget(_pe(SITE2_CUT), CTX_BYTE, entry2, b"\xe9")
    scene_code.extend(fragment)
    return 2
