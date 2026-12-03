"""Reader choke points of the empty and menu frame (target/census/readers.md).

ELF VAs; PE RVA = VA + 0x10000. Bridges are in startup_reader_chokes.rs and
return 0 stock, 1 native, anything else -> focused UD2 (registers restored).

  SELECT      01989580 entry (8-byte prologue): prepare native selected targets,
              then always continue the stock body (status 0).
  RT-COLOR    0012A4D5..0012A4EA  colour CX pack of 00129BB0 (dirty 0x400000):
              1 -> skip sceAgcDcbSetCxRegistersIndirect, rejoin 0012A4EA.
  RT-DEPTH    0012A541..0012A556  depth CX pack, same contract, rejoin 0012A556.
  MATERIALIZE 01989C88 / 0002DDBC call 001945B0: stock only; native -> UD2.
  READ        ten `mov reg,[reg+18h]; vmov load` pairs in 0006E830 (DRAW-AUTO),
              0008DF30 (DRAW-INDEXED) and 0026A900 (COPY): stock only;
              native/unresolved -> UD2 after the binding is recorded.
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

SELECT = 0x01989580
SELECT_PROLOGUE = "554889e541574156"
RT_COLOR, RT_COLOR_RESUME = 0x0012A4D5, 0x0012A4EA
RT_COLOR_BYTES = "488bbdc0feffff4b8d343eba10000000e8f6ebe308"
RT_DEPTH, RT_DEPTH_RESUME = 0x0012A541, 0x0012A556
RT_DEPTH_BYTES = "488bbdc0feffff488d7320ba11000000e88aebe308"
SET_CX_INDIRECT = 0x08F690E0
MATERIALIZE_FN = 0x001945B0
CLEAR_CALLS = (
    (0x01989C88, "e823a980fe"),  # PrepareSelectedRenderTargets
    (0x0002DDBC, "e8ef671600"),  # ProcessDeferredRendererOperations clear op
)
# (ELF VA, original 8 bytes, view register spill offset: 0x40 RAX, 0x30 RDX)
READS = (
    (0x0006EDC7, "488b4018c5fa6f00", 0x40),
    (0x0006F320, "488b5218c5fe6f02", 0x30),
    (0x0006F370, "488b5218c5fa6f02", 0x30),
    (0x0006F3C0, "488b5218c5fe6f02", 0x30),
    (0x0008E4B7, "488b4018c5fa6f00", 0x40),
    (0x0008EA20, "488b5218c5fe6f02", 0x30),
    (0x0008EA70, "488b5218c5fa6f02", 0x30),
    (0x0008EAC0, "488b5218c5fe6f02", 0x30),
    (0x0026B877, "488b4018c5fc1000", 0x40),
    (0x0026BA64, "488b4018c5fc1000", 0x40),
)
# Check-only anchors: the stock edges the contracts rely on.
ANCHORS = (
    (0x0012A4C8, "4d8bb4d9d0240100"),        # r14 = ctx+124D0[rbx]
    (0x0012A535, "498b9910250100"),          # rbx = ctx+12510 depth
    (0x01989C00, "4c8bb4d8d0240100"),        # materialize view = ctx+124D0[rbx]
    (0x01989C58, "4983c620"),                # rsi = view + 0x20
    (0x01989C0C, "817a5c00040000"),          # backing +5C metadata gate
    (0x019895DA, "8b871c250100"),            # colour count ctx+1251C
    (0x0002DDB0, "488db3600c0000"),          # deferred clear record rbx+C60
    (0x0026B85C, "488b4628"),                # COPY: view = backing+28
    (0x0026BA57, "498b4628"),                # COPY: view = backing+28
)
WINDOWS = ((SELECT, SELECT_PROLOGUE), (RT_COLOR, RT_COLOR_BYTES), (RT_DEPTH, RT_DEPTH_BYTES)) \
    + CLEAR_CALLS + tuple((va, raw) for va, raw, _ in READS)
SYMBOLS = {
    "select": b"skylinevice_reader_choke_select",
    "target": b"skylinevice_reader_choke_target",
    "materialize": b"skylinevice_reader_choke_materialize",
    "read": b"skylinevice_reader_choke_read",
}
EXPORTS = tuple(SYMBOLS.values())

SPILL_R11 = "4c8b9c2400020000"  # mov r11, [rsp+0x200]


def _mov_esi(value):
    return b"\xbe" + value.to_bytes(4, "little")


def select_thunk(base, iats):
    t = _Thunk(base, _pe(SELECT), SELECT_PROLOGUE, iats)
    t.emit(SPILL_R11)
    t.emit("498b7320")  # rsi = ctx (rdi)
    t.emit("498b5328")  # rdx = mask (rsi)
    t.emit("498b4b30")  # rcx = depth flag (rdx)
    t.image()
    t.call("select")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.replay()
    return t.finish()


def target_thunk(base, site, original, resume, depth, iats):
    t = _Thunk(base, _pe(site), original, iats)
    if depth:
        t.emit("4889da")      # rdx = view (rbx)
        t.emit("b9ff000000")  # ecx = 0xFF
    else:
        t.emit("4c89f2")      # rdx = view (r14)
        t.emit("4889d9")      # rcx = slot (rbx)
    t.emit(SPILL_R11)
    t.emit("4d8b4310")        # r8 = ctx (r9)
    t.emit(_mov_esi(site))
    t.image()
    t.call("target")
    t.emit("83f801")
    t.rel("0f84", "native")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.emit(bytes.fromhex(original)[:-5])
    t.rel("e8", _pe(SET_CX_INDIRECT))
    t.rel("e9", _pe(resume))
    t.at("native")
    t.restore()
    t.rel("e9", _pe(resume))
    return t.finish()


def clear_thunk(base, site, original, iats):
    t = _Thunk(base, _pe(site), original, iats)
    t.emit(SPILL_R11)
    t.emit("498b5328")  # rdx = register record (rsi)
    t.emit(_mov_esi(site))
    t.image()
    t.call("materialize")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    # Entered by JMP: the stack args sit exactly where the original CALL saw them.
    t.rel("e8", _pe(MATERIALIZE_FN))
    t.rel("e9", _pe(site) + 5)
    return t.finish()


def read_thunk(base, site, original, spill_offset, iats):
    t = _Thunk(base, _pe(site), original, iats)
    t.emit(SPILL_R11)
    t.emit("498b53" + f"{spill_offset:02x}")  # rdx = view register
    t.emit(_mov_esi(site))
    t.image()
    t.call("read")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.replay()
    return t.finish()


def install_reader_chokes(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """All byte checks precede any retarget. Returns the number of cuts."""
    for elf, original in WINDOWS + ANCHORS:
        expected = bytes.fromhex(original)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected reader-choke bytes at ELF {elf:#010x}")
    spans = sorted((elf, elf + len(raw) // 2) for elf, raw in WINDOWS)
    for (_, end), (start, _) in zip(spans, spans[1:]):
        if start < end:
            raise ValueError(f"overlapping reader-choke windows at ELF {start:#010x}")
    iats = {key: export_iat_rva(name) for key, name in SYMBOLS.items()}
    code, patches = bytearray(), []

    def add(site, original, build):
        address = scene_code_rva + len(scene_code) + len(code)
        code.extend(build(address))
        patches.append((_pe(site), original, address, b"\xe9"))

    add(SELECT, SELECT_PROLOGUE, lambda a: select_thunk(a, iats))
    add(RT_COLOR, RT_COLOR_BYTES,
        lambda a: target_thunk(a, RT_COLOR, RT_COLOR_BYTES, RT_COLOR_RESUME, False, iats))
    add(RT_DEPTH, RT_DEPTH_BYTES,
        lambda a: target_thunk(a, RT_DEPTH, RT_DEPTH_BYTES, RT_DEPTH_RESUME, True, iats))
    for site, original in CLEAR_CALLS:
        add(site, original, lambda a, s=site, o=original: clear_thunk(a, s, o, iats))
    for site, original, spill in READS:
        add(site, original, lambda a, s=site, o=original, r=spill: read_thunk(a, s, o, r, iats))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(code)
    return len(patches)
