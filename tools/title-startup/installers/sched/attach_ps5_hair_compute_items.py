"""bc-hair: native owners of the scheduled compute items of the hair key-bank transfer callback.

Stock builds every item in the renderer context ([fs:0]-0x28, null natively) before
RecordScheduledItemComputeDispatch 00920B80. Each entry below is replaced whole by an arena
export that fills the lane's native compute-item record (arena vkcore/startup_compute_item.rs)
and dispatches through the generic owner (startup_compute_items.rs):

  08542770  item select + dispatch (08542A00 flag declarations)   skylinevice_item_select_dispatch
  082043C0  VFX triangle clip item                                skylinevice_item_triangle_clip
  085425C0  item bind block                                       skylinevice_item_bind_targets
  001537B0 / 00855100  CN-C scalar args (null ctx only)           skylinevice_item_scalar_args
  02499A20 @0249A05D  per-mip context half of the hair mip item   skylinevice_hair_mip_item_region

Entries 08542770/082043C0/085425C0 never touch the context argument (there is none): light
thunks (image in a free argument register, aligned SysV call, UD2 on status 2) like bc-targets.
The scalar writers take ctx in rdi: a live context replays the stock body, null runs native.
The 02499A20 region cut keeps the stock CPU prologue of each mip iteration and replaces the
context half (0249A05D..0249A433, resume 0249A434); r15 (the loaded ctx) != 0 replays stock.
No window sits on a converter TLS shim (mov reg, fs:[0]).

Logical runner scopes (t_9035cb1c): the item sequences the title runs directly, outside the
entries above, get their own runner scope (arena vkcore/startup_compute_item.rs
skylinevice_item_runner_enter / _exit: a new owner generation, Compute domain, inheriting the
caller's frame and bind owner) so their item state is neither orphaned nor the enclosing stock
job's:

  06F6D5CC..06F6D5ED  hair callback pair 085425C0 (06F6D5CF) -> 08542770 (06F6D5E8), rejoin 06F6D5ED
  06F6EBC7..06F6EBEB  hair callback pair 085425C0 (06F6EBCA) -> 08542770 (06F6EBE6), rejoin 06F6EBEB
  031840D0..031840D5  decal job call of UpdateProjDecalTrails 081571D0 (both of its 085425C0 /
                      08542770 pairs and its item dispatches run inside), rejoin 031840D5

Each window is whole instructions (byte-checked), has no inbound branch into its interior (only
to its start, which the jmp keeps), and sits at a call site (rsp 16-aligned, rax dead: the first
call clobbers it). The thunk saves everything, calls _enter(image, region) and keeps the token in
rax, pushes it twice (alignment kept) and replays the window with its rel32 calls relocated, so
the stock callees see the stock ABI and return words. After the last call it saves everything,
reloads the token from its stack slot and calls _exit(token) only when the token is nonzero,
restores, drops the slot and resumes at the rejoin.
"""
from pathlib import Path as _P
import sys as _sys
_START = next(p / "tools/title-startup" for p in _P(__file__).resolve().parents
              if (p / "tools/title-startup/installers").is_dir())
if str(_START) not in _sys.path:
    _sys.path.insert(0, str(_START))

import struct

from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe
from installers.vkcore.attach_ps5_row181_mirror import _Thunk as _Light
from installers.prim.attach_ps5_txd_views import _SAVE

EXPORTS = (
    b"skylinevice_item_select_dispatch",
    b"skylinevice_item_triangle_clip",
    b"skylinevice_item_bind_targets",
    b"skylinevice_item_scalar_args",
    b"skylinevice_hair_mip_item_region",
    b"skylinevice_item_publish_semantics",
)
SEMANTICS = 0x041C2B59
SEMANTICS_ORIGINAL = "8b15c93f1e0a"
ENTRY = "554889e54157"  # push rbp; mov rbp,rsp; push r15
# symbol, whole-instruction stock window, export, `lea <image reg>,[rip]` opcode.
LIGHT = (
    ("HairComputeItemSelectEntry", ENTRY, EXPORTS[0], "4c8d0d"),         # r9  (6th argument)
    ("HairComputeItemTriangleClipEntry", ENTRY, EXPORTS[1], "488d0d"),   # rcx (4th argument)
    ("HairComputeItemBindEntry", ENTRY, EXPORTS[2], "488d35"),           # rsi (2nd argument)
)
SCALAR = ("HairComputeScalarArgsEntry", "HairComputeAcbScalarArgsEntry")
REGION = "HairMipItemRegion"
REGION_ORIGINAL = "4b8b04f4488b5008"
REGION_END = "HairMipItemRegionEnd"
REGION_END_BYTES = "488b7b38448b4318"

# t_9035cb1c: runner-scope exports. Separate tuple so the arena export list keeps its order
# (appended at its end).
RUNNER_EXPORTS = (
    b"skylinevice_item_runner_enter",
    b"skylinevice_item_runner_exit",
)
# symbol, whole-instruction stock window, offsets of its rel32 calls, rejoin symbol, region VA.
RUNNERS = (
    ("HairDirectItemRunnerA",
     "4889dfe8ec4f5d010fb653304889dfbe01000000b9020000004531c0e883515d01",
     (3, 28), "HairDirectItemRunnerARejoin", 0x06F6D5CF),
    ("HairDirectItemRunnerB",
     "4889dfe8f1395d010fb653304889dfbe01000000b90300000041b801000000e8853b5d01",
     (3, 31), "HairDirectItemRunnerBRejoin", 0x06F6EBCA),
    ("DecalTrailRunnerCall", "e8fb30fd04", (0,), "DecalTrailRunnerReturn", 0x081571D0),
)
# Callees the replayed calls must reach (receipt): bind block, select/dispatch, trail updater.
RUNNER_CALLEES = {
    "HairDirectItemRunnerA": (0x085425C0, 0x08542770),
    "HairDirectItemRunnerB": (0x085425C0, 0x08542770),
    "DecalTrailRunnerCall": (0x081571D0,),
}
# r11 = pre-alignment rsp of _SAVE (its spill pointer at [rsp+0x200]); the token pushed before
# the replay sits 0xD0 above it (0x80 red zone + flags + nine registers).
RUNNER_TOKEN_RELOAD = "4c8b9c2400020000" + "498bbbd0000000"  # mov r11,[rsp+200h]; mov rdi,[r11+0D0h]
RUNNER_DROP_SLOT = "488d642410"  # lea rsp,[rsp+10h] (flags untouched)


def call_targets(elf, original, offsets):
    """ELF targets of the window's rel32 calls (each offset is an e8 opcode)."""
    raw = bytes.fromhex(original)
    out = []
    for at in offsets:
        if raw[at] != 0xE8:
            raise ValueError(f"runner window {elf:#010x}+{at:#x} is not a rel32 call")
        out.append(elf + at + 5 + struct.unpack_from("<i", raw, at + 1)[0])
    return tuple(out)


def runner_thunk(base, runner, iats):
    symbol, original, offsets, rejoin, region = runner
    elf = sym(symbol)
    raw = bytes.fromhex(original)
    t = _Thunk(base, _pe(elf), original, iats)
    t.image()                                  # rdi = image
    t.emit("be" + struct.pack("<I", region).hex())  # esi = region VA
    t.call("runner_enter")
    t.keep_result()                            # saved rax = token (rax is dead at the window)
    t.restore()
    t.emit("5050")                             # push token twice: rsp stays 16-aligned
    at = 0
    for offset, target in zip(offsets, call_targets(elf, original, offsets)):
        t.emit(raw[at:offset])
        t.rel("e8", _pe(target))               # stock callee, stock return word into the thunk
        at = offset + 5
    t.emit(raw[at:])
    t.emit(_SAVE)
    t.emit(RUNNER_TOKEN_RELOAD)
    t.emit("4885ff")                           # test rdi,rdi: 0 = not entered
    t.rel("0f84", "no_scope")
    t.call("runner_exit")
    t.at("no_scope")
    t.restore()
    t.emit(RUNNER_DROP_SLOT)
    t.resume(sym(rejoin))
    return t.finish()


def light_thunk(base, lea, iat):
    t = _Light(base)
    t.rel(lea, 0)
    t.raw("4883ec08")  # SysV entry rsp%16 == 8 -> aligned for the call
    t.rel("ff15", iat)
    t.raw("4883c40883f80275020f0bc3")  # restore rsp; cmp eax,2; jne ret; ud2; ret
    return t.code


def scalar_thunk(base, entry, iat):
    t = _Thunk(base, _pe(entry), ENTRY, {"scalar": iat})
    t.rel("4c8d05", 0)               # r8 = image (ctx rdi, values rsi, count edx, base ecx intact)
    t.call("scalar")
    t.emit("83f801")
    t.rel("0f84", "native")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.replay()                       # live context: stock body
    t.at("native")
    t.emit("4c8b9c2400020000")       # r11 = spill block
    t.emit("49c7434000000000")       # saved rax = 0 (unused by every caller)
    t.restore()
    t.emit("c3")
    return t.finish()


def region_thunk(base, iat):
    t = _Thunk(base, _pe(sym(REGION)), REGION_ORIGINAL, {"region": iat})
    t.emit("4d85ff")                 # test r15, r15 (ctx loaded at 0249A031)
    t.rel("0f85", "stock")
    t.emit("4889df")                 # rdi = rbx (the stock frame)
    t.emit("4c89f6")                 # rsi = r14 (mip index)
    t.rel("488d15", 0)               # rdx = image
    t.call("region")
    t.emit("85c0")
    t.rel("0f85", "reject")
    t.restore()
    t.rel("e9", _pe(sym(REGION_END)))
    t.at("stock")
    t.restore()
    t.replay()
    return t.finish()


def install_hair_compute_items(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    if read_instructions(_pe(SEMANTICS), 6) != bytes.fromhex(SEMANTICS_ORIGINAL):
        raise ValueError(f"Unexpected item semantic lookup bytes at ELF {SEMANTICS:#010x}")
    for symbol, original, _, _ in LIGHT:
        va = sym(symbol)
        if read_instructions(_pe(va), len(original) // 2) != bytes.fromhex(original):
            raise ValueError(f"Unexpected hair compute-item entry bytes at ELF {va:#010x}")
    for symbol in SCALAR:
        va = sym(symbol)
        if read_instructions(_pe(va), 6) != bytes.fromhex(ENTRY):
            raise ValueError(f"Unexpected scalar-args entry bytes at ELF {va:#010x}")
    for symbol, original in ((REGION, REGION_ORIGINAL), (REGION_END, REGION_END_BYTES)):
        va = sym(symbol)
        if read_instructions(_pe(va), len(original) // 2) != bytes.fromhex(original):
            raise ValueError(f"Unexpected hair mip-item bytes at ELF {va:#010x}")
    for symbol, original, offsets, rejoin, _ in RUNNERS:
        va = sym(symbol)
        if read_instructions(_pe(va), len(original) // 2) != bytes.fromhex(original):
            raise ValueError(f"Unexpected compute-item runner window bytes at ELF {va:#010x}")
        if va + len(original) // 2 != sym(rejoin):
            raise ValueError(f"runner window {va:#010x} does not end at its rejoin {sym(rejoin):#010x}")
        if call_targets(va, original, offsets) != RUNNER_CALLEES[symbol]:
            raise ValueError(f"runner window {va:#010x} calls {call_targets(va, original, offsets)}")
    count = 0
    for symbol, original, export, lea in LIGHT:
        code = light_thunk(scene_code_rva + len(scene_code), lea, export_iat_rva(export))
        app_retarget(_pe(sym(symbol)), original, scene_code_rva + len(scene_code), b"\xe9")
        scene_code.extend(code)
        count += 1
    for symbol in SCALAR:
        base = scene_code_rva + len(scene_code)
        code = scalar_thunk(base, sym(symbol), export_iat_rva(EXPORTS[3]))
        app_retarget(_pe(sym(symbol)), ENTRY, base, b"\xe9")
        scene_code.extend(code)
        count += 1
    base = scene_code_rva + len(scene_code)
    code = region_thunk(base, export_iat_rva(EXPORTS[4]))
    app_retarget(_pe(sym(REGION)), REGION_ORIGINAL, base, b"\xe9")
    scene_code.extend(code)
    count += 1
    runner_iats = {"runner_enter": export_iat_rva(RUNNER_EXPORTS[0]), "runner_exit": export_iat_rva(RUNNER_EXPORTS[1])}
    for runner in RUNNERS:
        base = scene_code_rva + len(scene_code)
        code = runner_thunk(base, runner, runner_iats)
        app_retarget(_pe(sym(runner[0])), runner[1], base, b"\xe9")
        scene_code.extend(code)
        count += 1
    # Stock leaf has stored the technique and still holds the item in RDI.
    # Replace only the inline semantic lookups, leaving the null-source RET intact.
    base = scene_code_rva + len(scene_code)
    t = _Light(base)
    t.rel("488d35", 0)  # RSI = image
    t.rel("ff25", export_iat_rva(EXPORTS[5]))  # void tail call, original return address
    app_retarget(_pe(SEMANTICS), SEMANTICS_ORIGINAL, base, b"\xe9")
    scene_code.extend(t.code)
    return count + 1
