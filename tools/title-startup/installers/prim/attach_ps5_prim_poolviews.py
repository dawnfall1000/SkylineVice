"""Native owner of the legacy descriptor-pool buffer-view encoders 025D1FC0 / 025D21D0
(ELF VAs; PE RVA = VA + 0x10000). Rust side: prim/startup_prim_poolviews.rs.

Two entry cuts, one per primitive, none per caller:

  025D1FC0  buffer view   (RDI view record, RSI root, RDX &{first, count, stride})
  025D21D0  typed/raw view (same arguments)

Both stock bodies start by popping a slot of the legacy pool 0E3BEC80 through 0011FFF0
(never initialised on PC: INT 41 at 00120072) and then write the V# words. The thunk passes
(image, view, root, recipe, return address) to the owner:

  0 stock   original 8-byte prologue replayed, stock body runs (unadmitted return words,
            the row-252 drain arms 08530979 / 085309DC, unbacked or foreign records)
  1 native  `xor eax, eax; ret` to the caller (both admitted callers ignore RAX); the
            record keeps a null +0x18, the alias lives in the raw-view / misc registry
  2 stop    UD2 with the original registers

No other installer byte-checks either prologue (scan of installers/, r41-h1).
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

BUFFER = sym("EncodeRetailRawBufferViewDescriptor")
TYPED = sym("EncodeRetailTypedBufferViewDescriptor")
PROLOGUE = "554889e541574156"  # push rbp; mov rbp,rsp; push r15; push r14
# Check-only anchors: the stock facts the Rust contract relies on.
ANCHORS = (
    (sym("PrimPoolviewsAnchorsAnchor3"), "e818e0b4fd"),            # 025D1FC0: call 0011FFF0 (pool pop)
    (sym("PrimPoolviewsAnchorsAnchor4"), "49894718"),              # [view+0x18] = slot
    (sym("PrimPoolviewsAnchorsAnchor5"), "89700889780c890889"),    # V# words through the slot (rax)
    (sym("PrimPoolviewsAnchorsAnchor6"), "e8f2ddb4fd"),            # 025D21D0: call 0011FFF0
    (sym("PrimPoolviewsAnchorsAnchor7"), "4989442418"),            # [view+0x18] = slot
    (sym("PrimPoolviewsAnchorsAnchor8"), "e82e000000"),            # 025D1EF0 -> call 025D1FC0 (return 025D1F92)
    (sym("PrimPoolviewsAnchorsAnchor9"), "e8de000000"),            # 025D2050 -> call 025D21D0 (return 025D20F2)
    (sym("AccelPointerSlotAnchorsAnchor9"), "cd41"),                  # stock pool exhaustion INT 41
)
# Offline-only facts (inside the row-252 drain, which another owner may patch): 08530979
# `e842160afa` call 025D1FC0 and 085309DC `e8ef170afa` call 025D21D0 (return words
# 0853097E / 085309E1 stay stock here; see PRECEDENCE in the Rust owner).
OFFLINE_ANCHORS = ((sym("PrimPoolviewsOfflineAnchorsAnchor11"), "e842160afa"), (sym("PrimPoolviewsOfflineAnchorsAnchor12"), "e8ef170afa"))
WINDOWS = ((BUFFER, PROLOGUE), (TYPED, PROLOGUE))
SYMBOLS = {
    "buffer": b"skylinevice_prim_poolview_buffer",
    "typed": b"skylinevice_prim_poolview_typed",
}
EXPORTS = tuple(SYMBOLS.values())


def entry_thunk(base, site, key, iats):
    t = _Thunk(base, _pe(site), PROLOGUE, iats)
    t.emit("4c8b9c2400020000")  # r11 = _SAVE spill block
    t.emit("498b7320")          # rsi = view   (guest rdi)
    t.emit("498b5328")          # rdx = root   (guest rsi)
    t.emit("498b4b30")          # rcx = recipe (guest rdx)
    t.emit("4d8b83d0000000")    # r8  = [entry rsp] = caller return address (spill + 0xD0)
    t.image()                   # rdi = image
    t.call(key)
    t.emit("83f801")
    t.rel("0f84", "served")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.replay()                  # 0: original prologue, stock body
    t.at("served")
    t.restore()
    t.emit("31c0c3")            # void return; both admitted callers ignore RAX
    return t.finish()


def install_prim_poolviews(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """All byte checks precede any retarget. Returns the number of cuts."""
    for elf, original in WINDOWS + ANCHORS:
        expected = bytes.fromhex(original)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected pool-view bytes at ELF {elf:#010x}")
    iats = {key: export_iat_rva(name) for key, name in SYMBOLS.items()}
    code, patches = bytearray(), []
    for site, key in ((BUFFER, "buffer"), (TYPED, "typed")):
        address = scene_code_rva + len(scene_code) + len(code)
        code.extend(entry_thunk(address, site, key, iats))
        patches.append((_pe(site), PROLOGUE, address, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(code)
    return len(patches)
