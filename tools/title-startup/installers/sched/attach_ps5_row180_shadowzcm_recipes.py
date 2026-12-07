"""Native owner of the two row-180 shadowZCM recipe walks in 0642E6F0.

Each block runs the stock group lookup 00329E30 (F3136C1C at 0642E80A,
090317E9 = ld_draw at 0642E8C6), then loops 20 slots calling
08541150(rows, effect, selector, class, 0, 1) and 08540FA0(rows, n, &attach,
&state). With the registry-served native shadowZCM effect the 08541150 entry
guard is a UD2. The cut sits on the first instruction after the lookup, so
the lookup (and the opt-in wrapper diagnostic at 0642E807/0642E8C3) stays
stock. Admitted (exact row-180 return 064D89AB, owned effect): the Rust owner
retains the CPU recipes and the thunk rejoins at the original post-loop label
with the zeroed temporary vector, so stock 08540FA0 sees count 0 (08540FC9) and
the null free is skipped. Status 0 replays the original instructions.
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
import struct

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_row180_shadowzcm_prepare",)
OWNER_RETURN = sym("Row180P5ShadowzcmOwnerReturn")
# site -> (original bytes, post-loop rejoin)
WINDOWS = {
    sym("Row180ShadowzcmRecipesWindowsSite2"): ("0fb6c0b9b0000b00", sym("Row180ShadowzcmRecipesAnchorsSite8")),  # movzx eax,al ; mov ecx,0B00B0h
    sym("Row180ShadowzcmRecipesWindowsSite3"): ("0fb6c0b9b0000b00", sym("Row180ShadowzcmRecipesAnchorsSite12")),
}
ANCHORS = {
    sym("Row180P5ShadowzcmAnchorsSite5"): "e8455df5ff",                      # call 0642E6F0 (row 180)
    sym("Row180ShadowzcmRecipesAnchorsSite5"): "c4c17811",                        # vmovups [r15],xmm0: zero rows (block 1)
    sym("Row180ShadowzcmRecipesAnchorsSite6"): "e821b6eff9",                      # call 00329E30 (F3136C1C)
    sym("Row180ShadowzcmRecipesAnchorsSite7"): "e8f0281102",                      # call 08541150
    sym("Row180ShadowzcmRecipesAnchorsSite8"): "4c8b75b8488bbd78ffffff8b75b4",    # r14=[rbp-48h] rows, rdi, esi=[rbp-4Ch]
    sym("Row180ShadowzcmRecipesAnchorsSite9"): "e803271102",                      # call 08540FA0
    sym("Row180ShadowzcmRecipesAnchorsSite10"): "c4c17811074c8b30e865b5eff9",      # zero rows (block 2), load, call 00329E30
    sym("Row180ShadowzcmRecipesAnchorsSite11"): "e834281102",                      # call 08541150
    sym("Row180ShadowzcmRecipesAnchorsSite12"): "4c8b75b88b75b4",                  # r14=[rbp-48h], esi=[rbp-4Ch]
    sym("Row180ShadowzcmRecipesAnchorsSite13"): "e84a261102",                      # call 08540FA0
    sym("Row180ShadowzcmRecipesAnchorsSite14"): "85f60f845a010000",                # test esi,esi ; je epilogue
}


def install_row180_shadowzcm_recipes(scene_code, scene_code_rva, export_iat_rva,
                                     app_retarget, read_instructions):
    for elf, raw in ({k: v[0] for k, v in WINDOWS.items()} | ANCHORS).items():
        expected = bytes.fromhex(raw)
        if read_instructions(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected row180 shadowZCM recipe bytes at ELF {elf:#010x}")
    iats = {"prepare": export_iat_rva(EXPORTS[0])}
    pending, blob = [], bytearray()
    for elf, (raw, rejoin) in WINDOWS.items():
        base = scene_code_rva + len(scene_code) + len(blob)
        t = _Thunk(base, _pe(elf), raw, iats)
        t.rel("4c8d15", _pe(OWNER_RETURN))       # r10 = exact row-180 return PC
        t.emit("4c395508")                       # cmp [rbp+8], r10
        t.rel("0f85", "stock")
        t.emit(b"\xbe" + struct.pack("<I", elf))  # esi = site
        t.emit("4c89f2")                         # rdx = r14 (wrapper +0 effect)
        t.emit("0fb6c8")                         # ecx = al (lookup group)
        t.emit("4c8b4588")                       # r8 = [rbp-78h] attachment row
        t.emit("4c8b8d78ffffff")                 # r9 = [rbp-88h] state row
        t.image()
        t.call("prepare")
        t.emit("83f801")
        t.rel("0f82", "stock")
        t.rel("0f87", "reject")
        t.restore()
        t.resume(rejoin)                         # zeroed rows: 08540FA0 count 0
        t.at("stock")
        t.restore()
        t.replay()
        blob.extend(t.finish())
        pending.append((_pe(elf), raw, base, b"\xe9"))
    for patch in pending:
        app_retarget(*patch)
    scene_code.extend(blob)
