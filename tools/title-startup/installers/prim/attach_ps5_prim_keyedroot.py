"""Mid-function publication hook for the keyed arm of the 01BC6540 root factory.

ELF 01BC6540 (`push rbp; mov rbp,rsp; ...`) with a non-zero key (EDI at entry)
calls the planner `040D4180` at 01BC668C and builds only CPU state: tag-2 node,
backing, wrapper record, queued view request. Nothing in that arm makes a
Vulkan image, and `0386A690`'s owner never sees these calls. The hook sits on
the instruction pair right after the planner call (`add rsp,0x20; test byte
[rax+0x10],4`, eight position-independent bytes, no branch target inside) and
hands the stock backing (guest RAX) to the keyedtarget owner's shared publisher.
Stock always continues; the owner skips callers claimed by an existing arm.

Thunk ABI (SysV): RDI = image base, RSI = _SAVE spill pointer (guest RAX at
+0x40), RDX = guest RBX (the caller's existing wrapper, 0 for a fresh root),
RCX = guest RBP (the 01BC6540 frame; return word at [RBP+8]). Result ignored.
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

EXPORTS = (b"skylinevice_prim_keyedroot_publish",)
SITE = sym("RetailRootFactory_AfterPlannerCall_NativePublishHook")
WINDOW = "4883c420f6401004"  # add rsp,0x20 ; test byte ptr [rax+0x10],4
# Keyed-arm argument setup and the planner call (01BC666D..01BC6691) anchor the site;
# both the `je` at 01BC6588 and the `jmp` at 01BC6592 land inside it, never on the window.
ANCHOR_ELF = sym("PrimKeyedrootAnchorElf")
ANCHOR = "31c0c4c17810004c8d5dc0c4c17811034883ec0841b8020000005041524153e8efda5002"
assert len(ANCHOR) // 2 == SITE - ANCHOR_ELF


def keyedroot_thunk(base, iat):
    site = _pe(SITE)
    t = _Thunk(base, site, WINDOW, {"publish": iat})
    t.emit("488bb42400020000")  # RSI = spill pointer kept by _SAVE
    t.emit("4889da")            # RDX = guest RBX (prior wrapper)
    t.emit("4889e9")            # RCX = guest RBP (01BC6540 frame)
    t.image()                   # RDI = image base
    t.call("publish")
    t.restore()                 # result ignored: stock always continues
    t.replay()
    return t.finish()


def install_prim_keyedroot(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    expected = bytes.fromhex(ANCHOR + WINDOW)
    if read_bytes(_pe(ANCHOR_ELF), len(expected)) != expected:
        raise ValueError(f"Unexpected keyed-root bytes at ELF {ANCHOR_ELF:#010x}")
    address = scene_code_rva + len(scene_code)
    scene_code.extend(keyedroot_thunk(address, export_iat_rva(EXPORTS[0])))
    app_retarget(_pe(SITE), WINDOW, address, b"\xe9")
    return 1
