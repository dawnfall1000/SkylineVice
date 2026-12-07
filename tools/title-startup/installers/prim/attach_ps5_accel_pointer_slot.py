"""Native owner of the acceleration-bucket pointer slot at 0148C511 (ELF VAs; PE RVA = VA + 0x10000).
Rust side: prim/startup_accel_pointer_slot.rs (r54-p11).

One cut, on the single `call 0011FFF0` inside 0148C4D0 CreateRetailPointerSlotAuxRecord (its only
caller is 014A2C8E in 014A2AA0):

  0148C511  e8 da 3a c9 fe   call PopLegacyDescriptorPoolSlot      (empty pool on PC: INT 41 00120072)
  0148C516  49 89 46 18      mov [r14+18h], rax                   (aux slot)
  0148C51A  48 89 18         mov [rax], rbx                       (slot[0] = backing pointer)
  0148C51D  4c 89 78 08      mov [rax+8], r15                     (slot[1] = 0)

The thunk passes (image, R14 = aux, RBX = backing) to the owner. RBX/R14/R15 are callee-saved
under the SysV call, so they are still the guest values when the owner returns.

  nonzero  native: RAX = a 16-byte host cell, the stock stores at 0148C516.. fill it, resume 0148C516
  zero     stock: the original call is replayed (empty-pool INT 41 stays the original failure)

Install order: nothing else patches 0148C511 (scan of installers/ at r54-p11), so there is no
precedence; the byte check below must still run before any other installer that rewrites
0148C4D0..0148C52E.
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

SITE = sym("PublishRetailAccelerationPointerAuxSlot")
CALL = "e8da3ac9fe"  # call 0011FFF0
# Check-only anchors: the stock facts the Rust contract relies on.
ANCHORS = (
    (sym("AccelPointerSlotAnchorsAnchor2"), "4889fb"),                  # mov rbx, rdi   (backing)
    (sym("AccelPointerSlotAnchorsAnchor3"), "4989c6"),                  # mov r14, rax   (aux record)
    (sym("AccelPointerSlotAnchorsAnchor4"), "4531ff"),                  # xor r15d, r15d
    (sym("AccelPointerSlotAnchorsAnchor5"), "6641c74610c402"),          # mov word [r14+10h], 2C4h
    (sym("AccelPointerSlotAnchorsAnchor6"), "49894618"),                # mov [r14+18h], rax
    (sym("AccelPointerSlotAnchorsAnchor7"), "488918"),                  # mov [rax], rbx
    (sym("AccelPointerSlotAnchorsAnchor8"), "4c897808"),                # mov [rax+8], r15
    (sym("AccelPointerSlotAnchorsAnchor9"), "cd41"),                    # stock pool exhaustion INT 41
)
SYMBOLS = {"slot": b"skylinevice_accel_pointer_slot"}
EXPORTS = tuple(SYMBOLS.values())


def entry_thunk(base, iats):
    t = _Thunk(base, _pe(SITE), CALL, iats)
    t.emit("4c89f6")      # rsi = aux     (guest r14)
    t.emit("4889da")      # rdx = backing (guest rbx)
    t.image()             # rdi = image
    t.call("slot")
    t.emit("4885c0")      # test rax, rax
    t.rel("0f84", "stock")
    t.keep_result()       # saved RAX = host cell
    t.restore()
    t.resume()            # 0148C516
    t.at("stock")
    t.restore()
    t.replay(1, 5)        # original call rel32, then resume 0148C516
    return t.finish()


def install_accel_pointer_slot(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """All byte checks precede the retarget. Returns the number of cuts (1)."""
    for elf, original in ((SITE, CALL),) + ANCHORS:
        expected = bytes.fromhex(original)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected accel pointer slot bytes at ELF {elf:#010x}")
    iats = {key: export_iat_rva(name) for key, name in SYMBOLS.items()}
    address = scene_code_rva + len(scene_code)
    code = entry_thunk(address, iats)
    app_retarget(_pe(SITE), CALL, address, b"\xe9")
    scene_code.extend(code)
    return 1
