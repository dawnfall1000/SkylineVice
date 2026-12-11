"""Row-180 C06-C09 open readers (ELF VAs). Check-only: emits no thunk, patch or export.

The analysis (target/handoff-row180-stops2.md) shows neither `0092E0D0` nor the T# index pack at
`02557FE4` faults on a native texfamily token, so nothing is hooked. This installer byte-checks
the windows the disposition relies on, in the buffer the arena attach has already patched, so a
later installer that starts patching them fails the attach instead of silently invalidating it.

Exception (t_38861195): `attach_ps5_slot_ref_continuations.py` installs after this check and
entry-cuts the 0092E0D0 prologue for the null-context case only; a live context replays these
exact bytes, so the live-context disposition above still holds (ordered by
`CHECKED_PROLOGUE_DEPENDENCIES` in attach_ps5_arena.py).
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
from installers.sched.attach_ps5_row188_189 import _pe

EXPORTS = ()
WINDOWS = {
    # 0092E0D0 prologue + `mov rax,[rdi+rsi*8+0E780h]; mov rbx,rdx; test rax,rax; jz; sub rax,[heap base]`
    sym("Row180C06c09ReadersWindowsSite1"): bytes.fromhex("554889e541574156415541545350488b84f780e700004889d34885c07429482b05"),
    # 0092E111: `dec dword [rcx+rax+20h]` block refcount release
    sym("Row180C06c09ReadersWindowsSite2"): bytes.fromhex("ff4c0120"),
    # 02557EBA load of cell 0B3F0508; 02557FDB..02557FF3: null guard, inline view, descriptor
    # word, heap-index arithmetic (`sub r14,[E7911F8]; shr r14,5`)
    sym("Row180C06c09ReadersWindowsSite3"): bytes.fromhex("488b054786e908"),
    sym("Row180C06c09ReadersWindowsSite4"): bytes.fromhex("4885c00f849e0c0000488b40284c8b70184c2b3505"),
    sym("Row180C06c09ReadersWindowsSite5"): bytes.fromhex("49c1ee05"),
    # the single dword store of the packed index (`mov [rax+rcx+7ECh], r14d`)
    sym("Row180C06c09ReadersWindowsSite6"): bytes.fromhex("4489b408ec070000"),
    # 062FED21 / 062FED3A: the two stores of cell 0B3F0508 (`mov [rip+d], rax`)
    sym("Row180C06c09ReadersWindowsSite7"): bytes.fromhex("488905e0170f05"),
    sym("Row180C06c09ReadersWindowsSite8"): bytes.fromhex("488905c7170f05"),
}


def install_row180_c06c09_readers(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    for elf, raw in WINDOWS.items():
        if read_instructions(_pe(elf), len(raw)) != raw:
            raise ValueError(f"Unexpected C06-C09 reader bytes at ELF {elf:#010x}")
