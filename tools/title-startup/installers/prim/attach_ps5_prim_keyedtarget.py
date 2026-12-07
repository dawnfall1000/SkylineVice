"""Checked entry detours for the keyed render-target factory family.

ELF 0386A690 (keyed texture root + view, also reached through the 0386A650
wrapper at 0386A676) and ELF 0386BC10 (keyed transient buffer root). Every
caller reaches the Rust owner `skylinevice_prim_keyedtarget_entry`; it admits
only exact title return words that no existing per-callsite owner claims, and
otherwise answers 0 so the original prologue is replayed unchanged.

Thunk ABI (SysV): RDI = mapped image base, ESI = ELF entry, RDX = _SAVE spill
pointer (guest RAX at +0x40, guest [rsp] = return word at +0xD0, first stack
argument at +0xD8), RCX = stock trampoline (original prologue + JMP entry+8,
callable as the unhooked function), R8 = guest RBP.
Result: 0 replay stock, 1 handled (RAX taken from the spill block, RET to the
caller), anything else UD2.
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

EXPORTS = (b"skylinevice_prim_keyedtarget_entry",)
TEXTURE = sym("PrimKeyedtargetTexture")
BUFFER = sym("PrimKeyedtargetBuffer")
# push rbp; mov rbp,rsp; push r15; push r14 -- position independent.
PROLOGUE = "554889e541574156"
ENTRY_WINDOWS = ((TEXTURE, PROLOGUE), (BUFFER, PROLOGUE))


def entry_thunk(base, elf, iat, original=PROLOGUE):
    resume = _pe(elf)
    t = _Thunk(base, resume, original, {"entry": iat})
    t.emit("488b942400020000")  # RDX = spill pointer kept by _SAVE
    t.image()
    t.emit(b"\xbe" + elf.to_bytes(4, "little"))
    t.rel("488d0d", "trampoline")  # RCX = callable stock trampoline
    t.emit("4989e8")  # R8 = guest RBP (callee-saved; still the caller's)
    t.call("entry")
    t.emit("83f801")
    t.rel("0f87", "reject")
    t.rel("0f82", "stock")
    t.restore()  # restores RAX from the spill slot the owner wrote
    t.emit("c3")
    t.at("stock")
    t.restore()
    t.replay()
    t.at("trampoline")
    t.replay()
    return t.finish()


def install_prim_keyedtarget(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    iat = export_iat_rva(EXPORTS[0])
    for elf, original in ENTRY_WINDOWS:
        if read_bytes(_pe(elf), len(bytes.fromhex(original))) != bytes.fromhex(original):
            raise ValueError(f"Unexpected keyed-target entry instructions at ELF {elf:#010x}")
    code, patches = bytearray(), []
    for elf, original in ENTRY_WINDOWS:
        address = scene_code_rva + len(scene_code) + len(code)
        code.extend(entry_thunk(address, elf, iat, original))
        patches.append((_pe(elf), original, address, b"\xe9"))
    scene_code.extend(code)
    for patch in patches:
        app_retarget(*patch)
    return len(patches)
