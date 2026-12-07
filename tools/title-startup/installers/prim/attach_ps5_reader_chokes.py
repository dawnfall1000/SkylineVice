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
  READ-SLOT   r41-h1: the same pair in the other stock emitters (SLOT_READS, 96 sites in
              20 emitters incl. the SH bind builder table copy 085267F0 and the
              scheduled-compute flush 00B76890). Null [view+18] only -> bridge -> UD2.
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
# r41-h1 READ-SLOT: the slot-table descriptor copies of the remaining stock draw/dispatch
# emitters (ELF VA, original 8 bytes, view register spill offset 0x40 RAX / 0x30 RDX / 0x18 R8,
# emitter entry). Static scan of the ELF (tools/census/r41_h1/guard_sites.json); the
# view comes from the context slot tables ctx+0x40 / ctx+0x39C0 (085267F0: DCB-relative
# -0x125D0 / -0xEC50, the same tables). No direct branch targets the second instruction.
# The thunk tests [view+0x18] inline (flags preserved, red zone skipped) and calls
# skylinevice_reader_choke_read_slot only for a null slot, which stock would dereference.
SLOT_READS = (
    (0x00011AB8, "488b4018c5fa6f00", 0x40, 0x000115B0),
    (0x00012000, "488b5218c5fe6f02", 0x30, 0x000115B0),
    (0x00012050, "488b5218c5fa6f02", 0x30, 0x000115B0),
    (0x000120A0, "488b5218c5fe6f02", 0x30, 0x000115B0),
    (0x00014B17, "488b4018c5fa6f00", 0x40, 0x00014620),
    (0x00015060, "488b5218c5fe6f02", 0x30, 0x00014620),
    (0x000150B0, "488b5218c5fa6f02", 0x30, 0x00014620),
    (0x00015100, "488b5218c5fe6f02", 0x30, 0x00014620),
    (0x0001F797, "488b4018c5fa6f00", 0x40, 0x0001F280),
    (0x00020000, "488b5218c5fe6f02", 0x30, 0x0001F280),
    (0x00020050, "488b5218c5fa6f02", 0x30, 0x0001F280),
    (0x000200A0, "488b5218c5fe6f02", 0x30, 0x0001F280),
    (0x000526D7, "488b4018c5fa6f00", 0x40, 0x000500F0),
    (0x00052C40, "488b5218c5fe6f02", 0x30, 0x000500F0),
    (0x00052C90, "488b5218c5fa6f02", 0x30, 0x000500F0),
    (0x00052CE0, "488b5218c5fe6f02", 0x30, 0x000500F0),
    (0x0006BD08, "488b4018c5fa6f00", 0x40, 0x0006B7D0),
    (0x0006C250, "488b5218c5fe6f02", 0x30, 0x0006B7D0),
    (0x0006C2A0, "488b5218c5fa6f02", 0x30, 0x0006B7D0),
    (0x0006C2F0, "488b5218c5fe6f02", 0x30, 0x0006B7D0),
    (0x00071EB7, "488b4018c5fa6f00", 0x40, 0x00071980),
    (0x00072400, "488b5218c5fe6f02", 0x30, 0x00071980),
    (0x00072450, "488b5218c5fa6f02", 0x30, 0x00071980),
    (0x000724A0, "488b5218c5fe6f02", 0x30, 0x00071980),
    (0x00074FF7, "488b4018c5fa6f00", 0x40, 0x00074A50),
    (0x00075560, "488b5218c5fe6f02", 0x30, 0x00074A50),
    (0x000755B0, "488b5218c5fa6f02", 0x30, 0x00074A50),
    (0x00075600, "488b5218c5fe6f02", 0x30, 0x00074A50),
    (0x0009DAA7, "488b4018c5fa6f00", 0x40, 0x0009B250),
    (0x0009E062, "488b5218c5fe6f02", 0x30, 0x0009B250),
    (0x0009E0B1, "488b5218c5fa6f02", 0x30, 0x0009B250),
    (0x0009E105, "488b5218c5fe6f02", 0x30, 0x0009B250),
    (0x000A07E7, "488b4018c5fa6f00", 0x40, 0x0009B250),
    (0x000A0D90, "488b5218c5fe6f02", 0x30, 0x0009B250),
    (0x000A0DE0, "488b5218c5fa6f02", 0x30, 0x0009B250),
    (0x000A0E30, "488b5218c5fe6f02", 0x30, 0x0009B250),
    (0x000A2907, "488b4018c5fa6f00", 0x40, 0x0009B250),
    (0x000A2EC3, "488b5218c5fe6f02", 0x30, 0x0009B250),
    (0x000A2F12, "488b5218c5fa6f02", 0x30, 0x0009B250),
    (0x000A2F66, "488b5218c5fe6f02", 0x30, 0x0009B250),
    (0x000A3CE4, "488b4018c5fa6f00", 0x40, 0x0009B250),
    (0x000A4429, "488b5218c5fe6f02", 0x30, 0x0009B250),
    (0x000A4475, "488b5218c5fa6f02", 0x30, 0x0009B250),
    (0x000A44C1, "488b5218c5fe6f02", 0x30, 0x0009B250),
    (0x000B02E7, "488b4018c5fa6f00", 0x40, 0x000AF2A0),
    (0x000B0870, "488b5218c5fe6f02", 0x30, 0x000AF2A0),
    (0x000B08C0, "488b5218c5fa6f02", 0x30, 0x000AF2A0),
    (0x000B0910, "488b5218c5fe6f02", 0x30, 0x000AF2A0),
    (0x000B6247, "488b4018c5fa6f00", 0x40, 0x000B55E0),
    (0x000B67C0, "488b5218c5fe6f02", 0x30, 0x000B55E0),
    (0x000B6810, "488b5218c5fa6f02", 0x30, 0x000B55E0),
    (0x000B6860, "488b5218c5fe6f02", 0x30, 0x000B55E0),
    (0x000F49A7, "488b4018c5fa6f00", 0x40, 0x000F22A0),
    (0x000F4F20, "488b5218c5fe6f02", 0x30, 0x000F22A0),
    (0x000F4F70, "488b5218c5fa6f02", 0x30, 0x000F22A0),
    (0x000F4FC0, "488b5218c5fe6f02", 0x30, 0x000F22A0),
    (0x000F94D7, "488b4018c5fa6f00", 0x40, 0x000F22A0),
    (0x000F9D50, "488b5218c5fe6f02", 0x30, 0x000F22A0),
    (0x000F9DA0, "488b5218c5fa6f02", 0x30, 0x000F22A0),
    (0x000F9DF0, "488b5218c5fe6f02", 0x30, 0x000F22A0),
    (0x001240F7, "488b4018c5fa6f00", 0x40, 0x001236D0),
    (0x00124990, "488b5218c5fe6f02", 0x30, 0x001236D0),
    (0x001249E0, "488b5218c5fa6f02", 0x30, 0x001236D0),
    (0x00124A30, "488b5218c5fe6f02", 0x30, 0x001236D0),
    (0x00127EC7, "488b4018c5fa6f00", 0x40, 0x001279C0),
    (0x00128400, "488b5218c5fe6f02", 0x30, 0x001279C0),
    (0x00128450, "488b5218c5fa6f02", 0x30, 0x001279C0),
    (0x001284A0, "488b5218c5fe6f02", 0x30, 0x001279C0),
    (0x00134847, "488b4018c5fa6f00", 0x40, 0x0012B530),
    (0x00134DA0, "488b5218c5fe6f02", 0x30, 0x0012B530),
    (0x00134DF0, "488b5218c5fa6f02", 0x30, 0x0012B530),
    (0x00134E40, "488b5218c5fe6f02", 0x30, 0x0012B530),
    (0x00151147, "488b4018c5fa6f00", 0x40, 0x0014D220),
    (0x001516D0, "488b5218c5fe6f02", 0x30, 0x0014D220),
    (0x00151720, "488b5218c5fa6f02", 0x30, 0x0014D220),
    (0x00151770, "488b5218c5fe6f02", 0x30, 0x0014D220),
    (0x002E6927, "488b4018c5fa6f00", 0x40, 0x002E2040),
    (0x002E6EB0, "488b5218c5fe6f02", 0x30, 0x002E2040),
    (0x002E6F00, "488b5218c5fa6f02", 0x30, 0x002E2040),
    (0x002E6F50, "488b5218c5fe6f02", 0x30, 0x002E2040),
    (0x00303C47, "488b4018c5fa6f00", 0x40, 0x00301320),
    (0x003041B0, "488b5218c5fe6f02", 0x30, 0x00301320),
    (0x00304200, "488b5218c5fa6f02", 0x30, 0x00301320),
    (0x00304250, "488b5218c5fe6f02", 0x30, 0x00301320),
    (0x00B77083, "488b4018c5fa6f00", 0x40, 0x00B76890),
    (0x00B7742D, "488b5218c5fe6f02", 0x30, 0x00B76890),
    (0x00B77473, "488b5218c5fa6f02", 0x30, 0x00B76890),
    (0x00B774B9, "488b5218c5fe6f02", 0x30, 0x00B76890),
    (0x02E3454C, "488b4018c5fa6f00", 0x40, 0x02E33470),
    (0x02E347EE, "488b5218c5fe6f02", 0x30, 0x02E33470),
    (0x02E34838, "488b5218c5fa6f02", 0x30, 0x02E33470),
    (0x02E34882, "488b5218c5fe6f02", 0x30, 0x02E33470),
    (0x08526913, "488b4018c5f81000", 0x40, 0x085267F0),
    (0x08526969, "498b7818c5fc100f", 0x18, 0x085267F0),
    (0x085269BA, "498b7818c5f8100f", 0x18, 0x085267F0),
    (0x08526A0B, "498b7818c5fc100f", 0x18, 0x085267F0),
)
_SLOT_CMP = {0x40: "4883781800", 0x30: "48837a1800", 0x18: "4983781800"}  # cmp qword [reg+18h], 0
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
    + CLEAR_CALLS + tuple((va, raw) for va, raw, _ in READS) \
    + tuple((va, raw) for va, raw, _, _ in SLOT_READS)
SYMBOLS = {
    "select": b"skylinevice_reader_choke_select",
    "target": b"skylinevice_reader_choke_target",
    "materialize": b"skylinevice_reader_choke_materialize",
    "read": b"skylinevice_reader_choke_read",
    "read_slot": b"skylinevice_reader_choke_read_slot",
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


def slot_thunk(base, site, original, spill_offset, iats):
    """Inline null-slot test, then the READ-SLOT bridge only for a null [view+0x18]."""
    restore_rsp = "488da42480000000"  # lea rsp,[rsp+0x80]
    head = bytearray.fromhex("488d642480" "9c" + _SLOT_CMP[spill_offset])  # lea rsp,-0x80; pushfq; cmp
    fast = bytearray.fromhex("9d" + restore_rsp + original)
    head += b"\x74" + bytes((len(fast) + 5,))  # je slow
    head += fast
    head += b"\xe9" + (_pe(site) + len(original) // 2 - (base + len(head) + 5)).to_bytes(4, "little", signed=True)
    head += bytes.fromhex("9d" + restore_rsp)  # slow: flags and rsp back to the site state
    t = _Thunk(base + len(head), _pe(site), original, iats)
    t.emit(SPILL_R11)
    t.emit("498b53" + f"{spill_offset:02x}")  # rdx = view register
    t.emit(_mov_esi(site))
    t.image()
    t.call("read_slot")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.replay()
    return bytes(head) + t.finish()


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
    for site, original, spill, _emitter in SLOT_READS:
        add(site, original, lambda a, s=site, o=original, r=spill: slot_thunk(a, s, o, r, iats))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(code)
    return len(patches)
