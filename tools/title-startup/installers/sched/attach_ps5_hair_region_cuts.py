"""t_4d7717fa (review batch 1 High 2, director decisions 1 and 2): null-context producer regions of
the hair callback RunHairKeyBankTransferCallback 06F684C0 (job type 62, the first job of every world
frame, routed STOCK in sv-frame jobs.rs) and the decal job 03180380.

Stock runs these regions against the renderer context ([fs:0]-0x28), which is null natively. Every
window below is byte-checked against the ELF bytes in the PE being patched (+0x10000), is whole
instructions, never sits on a converter TLS shim (`mov reg, fs:[0]`), and has no inbound branch
into its interior (checked offline over 06F684C0..06F705E0 / 03180380 / 08542A00 / 00933580 /
025FE830; only window starts are branch targets). A live context replays the exact stock bytes.

1. Null-context console bytes (`NULL_SKIP`): the "work pending" byte `mov byte [ctx+0x12124],1`
   of the 44 declaration arms in 06F684C0 that call the context-free S1 bridge 0023F890 next (the
   registered-backing arm 06F685D2 and its siblings), and the three `mov qword [ctx+0x125D8],0`
   clears (06F6EBAA, 06F6EE40, decal 03182CE7). Thunk: `test ctx,ctx; jz resume; <stock>; jmp
   resume`. Flags are dead after every site (the next flag consumer is preceded by a flag write or
   a call; checked per site). The declarations themselves stay with 0023F890's native bridge.
2. Stage selection (director decision 2 B; arena vkcore/startup_hair_select.rs). Two inline selects
   share the compute-state shadow:
     select A 06F6E5ED (effect r15, pass record +0x30): compare 06F6E603, equal -> 06F6EA6C,
              one-null and stage-diff -> rebind 06F6EA64/68 -> 06F6EA6C
     select B 06F6E933 (effect rbx, first pass):       compare 06F6E949, equal -> 06F6EB6C,
              one-null and stage-diff -> rebind 06F6EB64/68 -> 06F6EB6C
   `mov [rdi+0x12198],rax` -> skylinevice_hair_select_pass(rax), rejoin +7;
   `mov rcx,[rdi+0x10]; cmp rcx,rax` -> rcx = skylinevice_hair_bound_stage(); cmp rcx,rax, rejoin at
   the stock je (the 4-byte load alone cannot hold a jmp; the cmp is replayed after the call);
   `mov [rdi+0x10],rax; or [rdi+0x20],rdx` -> skylinevice_hair_bind_stage(rax, rdx, image), rejoin +8.
   The null arms save and restore every register and the flags around the call (`_SAVE`).
3. Dispatch tail 06F6EDC6: `mov byte [r14+0x12124],1` before `call 00920B80`, after which stock
   reads the context's command buffer (06F6EDD3 `mov rbx,[r14+0x12118]`, space check, rollover at
   06F6F0E7). Null: call 00920B80 (the native null-context dispatch entry, same registers and stack
   as the stock call) and resume at 06F6EE1E (past the console space check). Live: store, then
   continue at the stock call 06F6EDCE.
4. 025FEB2F (director decision 1, contract hair-025FE830-and-scaleform-mask-gaps.md A4): `movzx
   eax,word [E63A808]` -> null ctx (rdi): log once (skylinevice_hair_dirty_arm_skipped) and jump to
   025FE895; live: replay the load and continue at 025FEB36. The flag clear 025FEB2B stays stock.
5. 08542A00 entry (decal job call 03182D12 and every other direct caller):
   skylinevice_item_flag_declarations(item, mask, image), replaces the whole function.
6. 00933580 entry (installed by install_hair_cpu_array_bind AFTER install_terrain_cpu_binds, which
   byte-checks its first 8 bytes): skylinevice_item_bind_cpu_array(ctx, id, ptr, bytes, stride,
   image); 0 = live context: replay `test esi,esi; je 009335BC; push rbp` and continue at 00933585.

06F684EA (`call RunInitialFrameSetup 0318C870`, the world frame begin) is NOT cut here: the shared
body cut of 0318C870 (attach_ps5_arena.py, `inner_dispatch`) already begins a non-admitted frame
through skylinevice_begin_startup_frame for every caller other than the admitted regular callback
0113C923, exactly as for 05308C5F; the call bytes stay stock (checked).
"""
from pathlib import Path as _P
import struct
import sys as _sys
_START = next(p / "tools/title-startup" for p in _P(__file__).resolve().parents
              if (p / "tools/title-startup/installers").is_dir())
if str(_START) not in _sys.path:
    _sys.path.insert(0, str(_START))

from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe
from installers.sched.attach_ps5_hair_compute_items import light_thunk

EXPORTS = (
    b"skylinevice_hair_select_pass",
    b"skylinevice_hair_bound_stage",
    b"skylinevice_hair_bind_stage",
    b"skylinevice_hair_dirty_arm_skipped",
    b"skylinevice_item_flag_declarations",
    b"skylinevice_item_bind_cpu_array",
)

# `test reg, reg` per context register.
TEST = {"rdi": "4885ff", "rbx": "4885db", "r14": "4d85f6", "rax": "4885c0", "rcx": "4885c9"}
STORE_1 = {"rdi": "c6872421010001", "rbx": "c6832421010001", "r14": "41c6862421010001"}
CLEAR_125D8 = {"rax": "48c780d825010000000000", "rcx": "48c781d825010000000000"}

# 06F684C0 declaration arms: `mov byte [ctx+0x12124],1`, next call 0023F890 (ELF VA, register).
DECLARATION_ARMS = (
    (0x06F685D2, "rdi"), (0x06F68644, "rdi"), (0x06F686B6, "rdi"), (0x06F68719, "rdi"),
    (0x06F687A9, "rdi"), (0x06F68CEE, "rdi"), (0x06F68D49, "rdi"), (0x06F69D6C, "rdi"),
    (0x06F6A01A, "rbx"), (0x06F6A0A9, "rbx"), (0x06F6A0F6, "rbx"), (0x06F6A143, "rbx"),
    (0x06F6AD4C, "rbx"), (0x06F6AD92, "rbx"), (0x06F6ADD8, "rbx"), (0x06F6B1B5, "rbx"),
    (0x06F6B57F, "rbx"), (0x06F6B955, "rbx"), (0x06F6BA1F, "rbx"), (0x06F6BAC0, "r14"),
    (0x06F6C410, "rdi"), (0x06F6CA7C, "rdi"), (0x06F6CB2C, "rbx"), (0x06F6CBEF, "rbx"),
    (0x06F6CD88, "rdi"), (0x06F6CE7E, "r14"), (0x06F6D741, "rdi"), (0x06F6D84C, "rdi"),
    (0x06F6DAD7, "rbx"), (0x06F6DB32, "rdi"), (0x06F6E4EE, "rdi"), (0x06F6E77D, "rdi"),
    (0x06F6E7DD, "rdi"), (0x06F6F001, "rdi"), (0x06F6F1FF, "rbx"), (0x06F6F23B, "rbx"),
    (0x06F6F277, "rbx"), (0x06F6F319, "rbx"), (0x06F6F349, "rbx"), (0x06F6F7BE, "rdi"),
    (0x06F6F8A3, "rdi"), (0x06F6FE3E, "rdi"), (0x06F70479, "rbx"), (0x06F705A9, "rbx"),
)
CLEARS = ((0x06F6EBAA, "rax"), (0x06F6EE40, "rax"), (sym("DecalJobPendingStateClear"), "rcx"))


def null_skip_sites():
    """(ELF VA, stock hex, context register) of every single-instruction null-skip window."""
    out = [(va, STORE_1[reg], reg) for va, reg in DECLARATION_ARMS]
    out += [(va, CLEAR_125D8[reg], reg) for va, reg in CLEARS]
    return tuple(out)


SELECT_PASS = "48898798210100"       # mov [rdi+0x12198], rax
BOUND_CMP = "488b4f104839c1"         # mov rcx,[rdi+0x10]; cmp rcx,rax
BIND = "4889471048095720"            # mov [rdi+0x10],rax; or [rdi+0x20],rdx
SELECTS = (  # (pass store, compare window) of select A and B
    (sym("HairSelectAPassStore"), sym("HairSelectABoundCompare")),
    (sym("HairSelectBPassStore"), sym("HairSelectBBoundCompare")),
)
BINDS = (sym("HairStageRebindA"), sym("HairStageRebindB"))

DISPATCH_TAIL = sym("HairDispatchTailMark")            # mov byte [r14+0x12124],1
DISPATCH_CALL = sym("HairDispatchTailCall")            # e8 -> 00920B80
DISPATCH_CALL_BYTES = "e8ad1d9bf9"
DISPATCH_REJOIN = sym("HairDispatchTailRejoin")          # past the console command-space check
DISPATCH_TARGET = sym("RecordScheduledItemComputeDispatch")

DIRTY_ARM = sym("HairKeyBankDirtyArmSlotLoad")
DIRTY_ARM_BYTES = "0fb705d2bc030c"    # movzx eax, word [rip -> E63A808]
DIRTY_ARM_SLOT = 0x0E63A808
DIRTY_ARM_REJOIN = sym("HairKeyBankDirtyArmRejoin")
DIRTY_ARM_CONTINUE = DIRTY_ARM + 7  # 025FEB36

FLAG_DECLARATIONS = sym("ItemFlagDeclarationsEntry")
FLAG_DECLARATIONS_BYTES = "400a771c4088771c"  # or sil,[rdi+0x1C]; mov [rdi+0x1C],sil

CPU_ARRAY_BIND = sym("TerrainCpuBindsBinder")  # BindCpuStructuredBuffer 00933580
CPU_ARRAY_BIND_BYTES = "85f6743855"   # test esi,esi; je 009335BC; push rbp
CPU_ARRAY_BIND_RET = CPU_ARRAY_BIND + 4 + 0x38  # 009335BC (je rel8 of the window)
CPU_ARRAY_BIND_RESUME = CPU_ARRAY_BIND + 5  # 00933585 mov rbp,rsp

FRAME_BEGIN_CALL = sym("HairWorldFrameBeginCall")         # call RunInitialFrameSetup 0318C870 (stays stock)
FRAME_BEGIN_CALL_BYTES = "e8814322fc"

# r11 = _SAVE spill pointer; saved rax at +0x40, rcx at +0x38.
SPILL = "4c8b9c2400020000"
SAVED_RCX_FROM_RAX = "49894338"


def null_skip_thunk(base, va, original, reg):
    """test ctx,ctx; jz resume; <stock>; jmp resume (no save: flags are dead, nothing called)."""
    resume = _pe(va) + len(original) // 2
    code = bytearray(bytes.fromhex(TEST[reg]))
    code += b"\x0f\x84" + struct.pack("<i", resume - (base + len(code) + 6))
    code += bytes.fromhex(original)
    code += b"\xe9" + struct.pack("<i", resume - (base + len(code) + 5))
    return code


def select_pass_thunk(base, va, iats):
    t = _Thunk(base, _pe(va), SELECT_PASS, iats)
    t.code = bytearray()
    t.emit("4885ff")                 # test rdi,rdi (the loaded context)
    t.rel("0f85", "live")
    from installers.prim.attach_ps5_txd_views import _SAVE
    t.emit(_SAVE)
    t.emit("4889c7")                 # rdi = rax (the selected pass record)
    t.call("select_pass")
    t.restore()
    t.resume()
    t.at("live")
    t.emit(SELECT_PASS)
    t.resume()
    return t.finish()


def bound_cmp_thunk(base, va, iats):
    t = _Thunk(base, _pe(va), BOUND_CMP, iats)
    t.code = bytearray()
    t.emit("4885ff")
    t.rel("0f85", "live")
    from installers.prim.attach_ps5_txd_views import _SAVE
    t.emit(_SAVE)
    t.call("bound_stage")
    t.emit(SPILL + SAVED_RCX_FROM_RAX)  # saved rcx = the scope's bound stage
    t.restore()
    t.emit("4839c1")                 # cmp rcx, rax (the stock compare, flags for the je)
    t.resume()
    t.at("live")
    t.emit(BOUND_CMP)
    t.resume()
    return t.finish()


def bind_thunk(base, va, iats):
    t = _Thunk(base, _pe(va), BIND, iats)
    t.code = bytearray()
    t.emit("4885ff")
    t.rel("0f85", "live")
    from installers.prim.attach_ps5_txd_views import _SAVE
    t.emit(_SAVE)
    t.emit("4889c7")                 # rdi = rax (stage)
    t.emit("4889d6")                 # rsi = rdx (dirty bits)
    t.rel("488d15", 0)               # rdx = image
    t.call("bind_stage")
    t.restore()
    t.resume()
    t.at("live")
    t.emit(BIND)
    t.resume()
    return t.finish()


def dispatch_tail_thunk(base):
    original = STORE_1["r14"]
    t = _Thunk(base, _pe(DISPATCH_TAIL), original, {})
    t.code = bytearray()
    t.emit("4d85f6")                 # test r14,r14 (the loaded context; rdi == r14)
    t.rel("0f85", "live")
    t.rel("e8", _pe(DISPATCH_TARGET))  # stock call, stock registers and stack
    t.rel("e9", _pe(DISPATCH_REJOIN))
    t.at("live")
    t.emit(original)
    t.rel("e9", _pe(DISPATCH_CALL))
    return t.finish()


def dirty_arm_thunk(base, iats):
    t = _Thunk(base, _pe(DIRTY_ARM), DIRTY_ARM_BYTES, iats)
    t.code = bytearray()
    t.emit("4885ff")                 # test rdi,rdi (025FE830's a1 = the renderer context)
    t.rel("0f85", "live")
    from installers.prim.attach_ps5_txd_views import _SAVE
    t.emit(_SAVE)
    t.image()
    t.call("dirty_arm")
    t.restore()
    t.rel("e9", _pe(DIRTY_ARM_REJOIN))
    t.at("live")
    t.rel("0fb705", _pe(DIRTY_ARM_SLOT))
    t.rel("e9", _pe(DIRTY_ARM_CONTINUE))
    return t.finish()


def cpu_array_thunk(base, iats):
    t = _Thunk(base, _pe(CPU_ARRAY_BIND), CPU_ARRAY_BIND_BYTES, iats)  # starts with _SAVE
    t.rel("4c8d0d", 0)               # r9 = image (ctx rdi, id esi, ptr rdx, bytes ecx, stride r8d)
    t.call("cpu_array")
    t.emit("83f801")
    t.rel("0f84", "native")
    t.restore()
    t.emit("85f6")                   # live context: test esi,esi
    t.rel("0f84", _pe(CPU_ARRAY_BIND_RET))
    t.emit("55")                     # push rbp
    t.rel("e9", _pe(CPU_ARRAY_BIND_RESUME))
    t.at("native")
    t.restore()
    t.emit("c3")                     # null context: handled, return to the caller
    return t.finish()


def check(read_instructions, va, original):
    if read_instructions(_pe(va), len(original) // 2) != bytes.fromhex(original):
        raise ValueError(f"Unexpected hair/decal region bytes at ELF {va:#010x}")


def install_hair_region_cuts(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    iats = {
        "select_pass": export_iat_rva(EXPORTS[0]),
        "bound_stage": export_iat_rva(EXPORTS[1]),
        "bind_stage": export_iat_rva(EXPORTS[2]),
        "dirty_arm": export_iat_rva(EXPORTS[3]),
    }
    sites = null_skip_sites()
    for va, original, _ in sites:
        check(read_instructions, va, original)
    for store, compare in SELECTS:
        check(read_instructions, store, SELECT_PASS)
        check(read_instructions, compare, BOUND_CMP)
    for va in BINDS:
        check(read_instructions, va, BIND)
    check(read_instructions, DISPATCH_TAIL, STORE_1["r14"])
    check(read_instructions, DISPATCH_CALL, DISPATCH_CALL_BYTES)
    check(read_instructions, DIRTY_ARM, DIRTY_ARM_BYTES)
    check(read_instructions, FLAG_DECLARATIONS, FLAG_DECLARATIONS_BYTES)
    check(read_instructions, FRAME_BEGIN_CALL, FRAME_BEGIN_CALL_BYTES)
    if DISPATCH_CALL + 5 + struct.unpack("<i", bytes.fromhex(DISPATCH_CALL_BYTES)[1:])[0] != DISPATCH_TARGET:
        raise ValueError("06F6EDCE does not call 00920B80")
    if DIRTY_ARM + 7 + struct.unpack("<i", bytes.fromhex(DIRTY_ARM_BYTES)[3:])[0] != DIRTY_ARM_SLOT:
        raise ValueError("025FEB2F does not load E63A808")

    def place(va, original, code):
        base = scene_code_rva + len(scene_code)
        scene_code.extend(code(base))
        app_retarget(_pe(va), original, base, b"\xe9")

    count = 0
    for va, original, reg in sites:
        place(va, original, lambda base, va=va, original=original, reg=reg: null_skip_thunk(base, va, original, reg))
        count += 1
    for store, compare in SELECTS:
        place(store, SELECT_PASS, lambda base, va=store: select_pass_thunk(base, va, iats))
        place(compare, BOUND_CMP, lambda base, va=compare: bound_cmp_thunk(base, va, iats))
        count += 2
    for va in BINDS:
        place(va, BIND, lambda base, va=va: bind_thunk(base, va, iats))
        count += 1
    place(DISPATCH_TAIL, STORE_1["r14"], dispatch_tail_thunk)
    place(DIRTY_ARM, DIRTY_ARM_BYTES, lambda base: dirty_arm_thunk(base, iats))
    base = scene_code_rva + len(scene_code)
    scene_code.extend(light_thunk(base, "488d15", export_iat_rva(EXPORTS[4])))  # rdx = image
    app_retarget(_pe(FLAG_DECLARATIONS), FLAG_DECLARATIONS_BYTES, base, b"\xe9")
    return count + 3


def install_hair_cpu_array_bind(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    """00933580 entry cut; must run after install_terrain_cpu_binds (it byte-checks 00933580)."""
    check(read_instructions, CPU_ARRAY_BIND, CPU_ARRAY_BIND_BYTES)
    raw = bytes.fromhex(CPU_ARRAY_BIND_BYTES)
    if CPU_ARRAY_BIND + 4 + raw[3] != CPU_ARRAY_BIND_RET:
        raise ValueError("00933580 early return target mismatch")
    base = scene_code_rva + len(scene_code)
    scene_code.extend(cpu_array_thunk(base, {"cpu_array": export_iat_rva(EXPORTS[5])}))
    app_retarget(_pe(CPU_ARRAY_BIND), CPU_ARRAY_BIND_BYTES, base, b"\xe9")
    return 1
