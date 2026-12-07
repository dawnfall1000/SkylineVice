"""Shared tiled Weathering draw primitive `0006B7D0` (r53-g1; startup_weathering_tiled_draw.rs).

ELF VAs; PE RVA = VA + 0x10000. One entry cut on the shared non-indexed indirect draw
`0006B7D0(ctx, args_object, byte_offset)` with the same 8-byte prologue the reader-draw
entries use (`push rbp; mov rbp,rsp; push r15; push r14`).

Bridge `skylinevice_weathering_tiled_draw(image, op, ctx, a, b, c)`:
  0 -> replay the prologue and continue the stock body at entry+8 (any caller whose
       args object is not the C09 root: 0369F29F and the other engine users),
  1 -> recorded natively; return to the caller,
  else -> focused UD2 (registers restored).

Independent of `install_reader_draws` (disjoint entry); install after it so every byte
check of this file runs against the same prologues. The call site `0633D9EF` is
byte-checked, not patched: the entry cut serves every caller at the primitive.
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

PROLOGUE = "554889e541574156"
OP_DRAW_INDIRECT = sym("EmitRetailDrawIndirectStateFlush_6B7D0")
WINDOWS = ((OP_DRAW_INDIRECT, PROLOGUE),)
# Check-only anchors: the stock edges the native contract relies on.
ANCHORS = (
    (sym("WeatheringTiledDrawAnchorsAnchor2"), "c5f9db0506b0a409"),    # dirty merge, mask 09AB6820 (same as 0008DF6E)
    (sym("WeatheringTiledDrawAnchorsAnchor3"), "4d8b87a0210100"),      # ctx+121A0 draw callback
    (sym("WeatheringTiledDrawAnchorsAnchor4"), "41c6872421010001"),    # ctx+12124 = 1
    (sym("WeatheringTiledDrawAnchorsAnchor5"), "498b9768900400"),      # ctx+49068 draw modifier (E0000000 gate)
    (sym("WeatheringTiledDrawAnchorsAnchor6"), "554889e541574156"),    # tiled consumer prologue
    # 0633D99A (`mov rax,[0B3F4EB8]`) is the weathering3 reader window: it is byte-checked
    # and patched there, so it is deliberately not an anchor here (install-order independence).
    (sym("WeatheringTiledDrawAnchorsAnchor7"), "448d4c1140"),          # r9d = ecx + edx + 0x40
    (sym("WeatheringTiledDrawAnchorsAnchor8"), "40f6c601"),            # test sil,1 (bank half)
    (sym("WeatheringTiledDrawAnchorsAnchor9"), "450f44ce"),            # cmove r9d,r14d (half 0 -> slot = bin)
    # 0633D9DE (`mov rsi,[0B3F53B8]`, the C09 args object) is the G3 bank-reader window of
    # attach_ps5_row180_c07c08: patched there, so not an anchor here either.
    (sym("WeatheringTiledDrawAnchorsAnchor10"), "41c1e604"),            # r14d <<= 4 (command byte offset)
    (sym("WeatheringTiledDrawAnchorsAnchor11"), "4489f2"),              # edx = r14d
    (sym("DrawWeatheringVariantIndirect"), "e8dcddd2f9"),          # call 0006B7D0
)
SYMBOLS = {"draw": b"skylinevice_weathering_tiled_draw"}
EXPORTS = tuple(SYMBOLS.values())


def _mov_esi(value):
    return b"\xbe" + value.to_bytes(4, "little")


def entry_thunk(base, op, iats):
    t = _Thunk(base, _pe(op), PROLOGUE, iats)
    t.emit("4c8b9c2400020000")  # r11 = spill
    t.emit("498b5320")          # rdx = ctx (rdi)
    t.emit("498b4b28")          # rcx = a   (rsi, args object)
    t.emit("4d8b4330")          # r8  = b   (rdx, byte offset)
    t.emit("4d8b4b38")          # r9  = c   (rcx)
    t.emit(_mov_esi(op))
    t.image()
    t.call("draw")
    t.emit("83f801")
    t.rel("0f84", "native")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.replay()                  # 8-byte prologue, then jmp entry+8
    t.at("native")
    t.restore()
    t.emit("c3")                # recorded natively: return to the caller
    return t.finish()


def validate(read_bytes):
    for elf, original in WINDOWS + ANCHORS:
        expected = bytes.fromhex(original)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected tiled-draw bytes at ELF {elf:#010x}")


def install_weathering_tiled_draw(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """All byte checks precede any retarget. Returns the number of cuts."""
    validate(read_bytes)
    iats = {key: export_iat_rva(name) for key, name in SYMBOLS.items()}
    address = scene_code_rva + len(scene_code)
    code = entry_thunk(address, OP_DRAW_INDIRECT, iats)
    app_retarget(_pe(OP_DRAW_INDIRECT), PROLOGUE, address, b"\xe9")
    scene_code.extend(code)
    return 1
