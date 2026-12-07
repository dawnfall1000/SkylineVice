"""Row 181 terrain grid ring readback (`0C36BA50` shell, retail ELF VAs; PE = VA + 0x10000).

Evidence (r51-s1, ELF disassembly; target/handoff-r51-s1.md):

* The per-frame terrain update `0354A0F0` reads the grid ring shell at `0354AFF0`/`0354B049` (R14), then
  `0354B07B..0354B0D2`: `call 0133CA50(shell, &out)` locks the ring slot whose stamp
  (`[shell+40h+4*i] = 2*serial+1`, written at `0354AFDB`/`0354B039`) is at least two serials old, tail-jumps into
  `0133D230`, which dereferences the selected root record `[shell+8*i]` (`0133D256`) and returns its CPU pointer
  `[root+18h]` in `[out]`; `0354B08E` reads count/stride from `[[shell]+8/+0Ch]`, and `0354B0BE memcpy(0C36BA68,
  [out], 0x800)` copies the GPU-written feedback grid back into the CPU grid that `06445EB0` (`0354B0D2`) consumes.
* The native grid owner (`startup_row181_rest.rs` `skylinevice_row181_rest_grid`, G2 arms `025D33DE`/`025D34E9`)
  skips the console roots, so without this owner the lock dereferences a null root (AV at `0133D256`).
  The grid owner now publishes engine-shaped root records whose `+18h` is the persistent coherent mapping of the
  native ring buffer (`startup_row181_grid_roots.rs`), so the stock lock, size read, memcpy and destroy run unchanged.

One thunk at the callsite `0354B085` (`e8 c619dffd`, call 0133CA50):
  pre  `skylinevice_row181_grid_readback(image, shell)`: 0 stock roots / 1 native records published -> run the
       stock lock; 2 -> focused ud2 (native ring without its records: the stock lock would fault).
  post `skylinevice_row181_grid_readback_locked(image, shell, [rbp-760h], al)`: returns the lock result AL, or 0
       when the selected native slot's GPU writer is still retained by an unretired recording (the stock
       "slot not ready" result; the stock lock already stored the same read cursor on both paths); 2 -> ud2.
Install after `install_row181_rest` (independent window).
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
from installers.prim.attach_ps5_txd_views import _SAVE

_PRE = b"skylinevice_row181_grid_readback"
_POST = b"skylinevice_row181_grid_readback_locked"
EXPORTS = (_PRE, _POST)

LOCK_SITE = (sym("TerrainGridReadbackLockCall"), "e8c619dffd")  # call 0133CA50 (rdi = r14 = grid shell, rsi = rbp-760h)
LOCK_TARGET = sym("LockRetailDynamicRingSlotForCpu")
CHECKS = (
    (sym("Row181GridReadbackChecksAnchor3"), "488db5a0f8ffff4c89f7"),  # lea rsi,[rbp-760h] ; mov rdi,r14
    (sym("Row181GridReadbackChecksAnchor4"), "84c07444498b06488d3dd009e208ba00080000"),  # test al,al ; je B0D2 ; mov rax,[r14] ; lea rdi,[0C36BA68] ; mov edx,800h
    (sym("Row181GridReadbackChecksAnchor5"), "488bb5a0f8ffffe87dc7a105"),  # mov rsi,[rbp-760h] ; call 08F67840 (memcpy)
    (sym("Row181GridReadbackChecksAnchor6"), "e9f5040000"),  # 0133CA50 success tail: jmp 0133D230
    (sym("Row181GridReadbackChecksAnchor7"), "4c8b6f30410fb7450c"),  # 0133D230: r13 = [out+30h] (root) ; movzx eax,[r13+0Ch]
)


def lock_thunk(base, iats):
    elf, original = LOCK_SITE
    t = _Thunk(base, _pe(elf), original, iats)
    t.emit("4c89f6")  # rsi = r14 (shell; the original call's rdi)
    t.image()
    t.call("pre")
    t.emit("83f801")
    t.rel("0f87", "reject")
    t.restore()
    t.rel("e8", _pe(LOCK_TARGET))  # the stock lock, unchanged
    t.emit(_SAVE)
    t.emit("0fb6c8")  # ecx = AL (lock result)
    t.emit("4c89f6")  # rsi = shell (callee-saved across the lock)
    t.emit("488b95a0f8ffff")  # rdx = [rbp-760h] (CPU pointer published by 0133D230)
    t.image()
    t.call("post")
    t.emit("83f801")
    t.rel("0f87", "reject")
    t.keep_result(low_byte=True)
    t.restore()
    t.resume()  # 0354B08A test al,al
    return t.finish()


def install_row181_grid_readback(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    for elf, raw in (LOCK_SITE,) + CHECKS:
        expected = bytes.fromhex(raw)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"unexpected row 181 grid readback bytes at ELF {elf:#010x}")
    iats = {"pre": export_iat_rva(_PRE), "post": export_iat_rva(_POST)}
    base = scene_code_rva + len(scene_code)
    scene_code.extend(lock_thunk(base, iats))
    app_retarget(_pe(LOCK_SITE[0]), LOCK_SITE[1], base, b"\xe9")
    return 1
