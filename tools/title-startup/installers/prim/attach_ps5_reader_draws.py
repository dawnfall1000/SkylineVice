"""Lowered draw/copy readers (startup_reader_draws.rs, target/handoff-reader-draws.md).

ELF VAs; PE RVA = VA + 0x10000. One entry cut per engine operation, all with
the same 8-byte prologue `push rbp; mov rbp,rsp; push r15; push r14`:

  DRAW-INDEXED 0008DF30(ctx, index_count, first_index, vertex_offset)
  DRAW-AUTO    0006E830(ctx, vertex_count, first_vertex)
  COPY         0026A900(ctx, dst_region, src_region)

Bridge `skylinevice_reader_draw(image, op, ctx, a, b, c)`:
  0 -> replay the prologue and continue the stock body at entry+8,
  1 -> the operation was recorded natively; return to the caller,
  else -> focused UD2 (registers restored).

Run after install_reader_chokes (it byte-checks the reads inside these
bodies, not their prologues) and after any installer that byte-checks these
prologues. Call-site cuts (UI 01A21276, crenderer 06F6C49B) intercept before
the entry and keep precedence; when they replay the stock call they reach
this entry.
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


from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

PROLOGUE = "554889e541574156"
OP_DRAW_INDEXED, OP_DRAW_AUTO, OP_COPY = 0x0008DF30, 0x0006E830, 0x0026A900
# r27-t3: both mip-generation arms take (wrapper, first mip) like the draw ops' (ctx, a).
OP_MIPGEN_IM, OP_MIPGEN_LIB = 0x01987BE0, 0x08540930
ENTRIES = (OP_DRAW_INDEXED, OP_DRAW_AUTO, OP_COPY, OP_MIPGEN_IM, OP_MIPGEN_LIB)
WINDOWS = tuple((va, PROLOGUE) for va in ENTRIES)
# Check-only anchors: the stock edges the native contract relies on.
ANCHORS = (
    (0x0008DF4B, "89955cffffff89b558ffffff4189ce4989fc"),  # edx/esi spill, r14d=ecx, r12=ctx
    (0x0008DF6E, "c4e279594720c5f9db05a488a209c5f9eb87b0230100"),  # dirty merge, mask 09AB6820
    (0x0008DFA5, "4d8b8424a0210100"),        # ctx+121A0 callback
    (0x0008E063, "41c684242421010001"),      # ctx+12124 = 1
    (0x0008E090, "498b8c2468900400"),        # ctx+49068 draw modifier
    (0x0008E0A0, "418a942464900400"),        # ctx+49064 index shift
    (0x0008E0A8, "498b8424c8240100"),        # ctx+124C8 index object
    (0x0008E124, "4d8bac24d8210100"),        # ctx+121D8 linked pass
    (0x0008E406, "4d8b74d530"),              # stage table = [pass+30+8*stage]
    (0x0008E4A0, "498b44f440"),              # A slot ctx+40
    (0x0008E4E4, "450fb7bc4400620000"),      # A pending size ctx+6200
    (0x0008EA9A, "498b94ccc0390000"),        # C slot ctx+39C0
    (0x0008EB20, "498b94f440550000"),        # F slot ctx+5540
    (0x0008EB66, "450fb7bc5480700000"),      # F pending size ctx+7080
    (0x0006E870, "c5f9db05a87fa409"),        # DRAW-AUTO dirty mask 09AB6820
    (0x0006E967, "c6832421010001"),          # ctx+12124 = 1
    (0x0006E98E, "80bb2d22010013"),          # primitive 0x13 quad arm
    (0x0006EA12, "4d8ba6d8210100"),          # ctx+121D8 linked pass
    (0x0006EDB0, "498b44f640"),              # A slot ctx+40
    (0x0026A945, "8b9f90e60100"),            # COPY deferred ops ctx+1E690
    # 0026AA1C is byte-checked and patched earlier by the incumbent G2 installer.
    (0x0026AF6E, "4903442410"),              # CPU DMA destination byte offset
    (0x0026AF83, "e828e1cf08"),              # DMA producer
    (0x0026B06F, "81e1f0ffff00"),            # raw dispatch 16-byte/24-bit range
    (0x0026B0F6, "e835decf08"),              # raw dispatch
)
SYMBOLS = {"draw": b"skylinevice_reader_draw"}
EXPORTS = tuple(SYMBOLS.values())


def _mov_esi(value):
    return b"\xbe" + value.to_bytes(4, "little")


def entry_thunk(base, op, iats):
    t = _Thunk(base, _pe(op), PROLOGUE, iats)
    t.emit("4c8b9c2400020000")  # r11 = spill
    t.emit("498b5320")          # rdx = ctx (rdi)
    t.emit("498b4b28")          # rcx = a   (rsi)
    t.emit("4d8b4330")          # r8  = b   (rdx)
    if op == OP_COPY:
        t.emit("4d8b8bd0000000")  # r9 = original guest return word
    else:
        t.emit("4d8b4b38")        # r9 = c (rcx)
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


def install_reader_draws(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """All byte checks precede any retarget. Returns the number of cuts."""
    for elf, original in WINDOWS + ANCHORS:
        expected = bytes.fromhex(original)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected reader-draw bytes at ELF {elf:#010x}")
    iats = {key: export_iat_rva(name) for key, name in SYMBOLS.items()}
    code, patches = bytearray(), []
    for op in ENTRIES:
        address = scene_code_rva + len(scene_code) + len(code)
        code.extend(entry_thunk(address, op, iats))
        patches.append((_pe(op), PROLOGUE, address, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(code)
    return len(patches)
