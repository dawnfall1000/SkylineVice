"""Checked entry detours for two engine producers beside the keyed target factory (r21 p5).

ELF 03868860 (keyed sampled/color texture creator; admitted callers: the decoration worker
0649AA30 only) and ELF 08514DC0 (InternShaderStageCombination; observation registry of every
interned combination). Both reuse the keyedtarget entry thunk ABI (RDI image, ESI ELF entry,
RDX _SAVE spill, RCX stock trampoline, R8 guest RBP; 0 replay stock, 1 handled, else UD2).
The Rust owner `skylinevice_prim_keyedextra_entry` admits by exact return word and otherwise
answers 0 so the original prologue is replayed unchanged.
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
from installers.prim.attach_ps5_prim_keyedtarget import entry_thunk
from installers.sched.attach_ps5_row188_189 import _pe

EXPORTS = (b"skylinevice_prim_keyedextra_entry",)
SAMPLED = sym("CreateKeyedSampledColorTexture")
INTERN = sym("InternShaderStageCombination")
# xor eax,eax; cmp word [rcx],0 (6 bytes, position independent) | push rbp; mov rbp,rsp; push r15
ENTRY_WINDOWS = ((SAMPLED, "31c066833900"), (INTERN, "554889e54157"))
# Check-only anchors: the calls this contract depends on.
ANCHORS = (
    (sym("PrimKeyedextraAnchorsAnchor3"), "e861dc3cfd"), (sym("PrimKeyedextraAnchorsAnchor4"), "e81bdc3cfd"), (sym("PrimKeyedextraAnchorsAnchor5"), "e8d4db3cfd"),
    (sym("PrimKeyedextraAnchorsAnchor6"), "e892db3cfd"), (sym("PrimKeyedextraAnchorsAnchor7"), "e84bdb3cfd"),   # 0649AA30 -> 03868860
    (sym("PrimKeyedextraAnchorsAnchor8"), "e830791101"), (sym("PrimKeyedextraAnchorsAnchor9"), "e85f781101"),   # 02750D50 -> 03868860 (r25 c4)
    (sym("PrimKeyedextraAnchorsAnchor10"), "e830b88600"),                               # 03868860 -> 040D4180
    (sym("call_sceAgcGetFusedShaderSize_0080_85154bb"), "e8303aa500"), (sym("call_sceAgcFuseShaderHalves_0200_851551a"), "e8e139a500"),
    (sym("call_sceAgcGetFusedShaderSize_0080_851556f"), "e87c39a500"), (sym("call_sceAgcFuseShaderHalves_0200_85155ce"), "e82d39a500"),   # console size/fuse imports
    # w2-18: the previous trail-map wrapper is a distinct, stock CPU planner arm.
    (sym("PrimKeyedextraAnchorsAnchor15"), "e86eb88600"),  # same 040D4180 primitive with non-null prior
)


def install_prim_keyedextra(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    iat = export_iat_rva(EXPORTS[0])
    for elf, original in (*ENTRY_WINDOWS, *ANCHORS):
        expected = bytes.fromhex(original)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected keyedextra bytes at ELF {elf:#010x}")
    code, patches = bytearray(), []
    for elf, original in ENTRY_WINDOWS:
        address = scene_code_rva + len(scene_code) + len(code)
        code.extend(entry_thunk(address, elf, iat, original))
        patches.append((_pe(elf), original, address, b"\xe9"))
    scene_code.extend(code)
    for patch in patches:
        app_retarget(*patch)
    return len(patches)
