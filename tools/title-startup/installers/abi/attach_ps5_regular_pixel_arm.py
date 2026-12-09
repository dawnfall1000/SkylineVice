"""r159: context-byte guards in the one-time pixel-table arm of RenderRetailRegularCallback 0113C130.

0113D27A..0113D576 runs once the store slot [0B9AB738] is loaded (00695730):
it fetches the texture by hash 0xC4A9C59F29BB24DD (00697B90) into [0B9AB740],
builds a CPU pixel accessor (03CF1670 -> 03CF1810) into [0B9AB748], marks the
legacy command context "work pending" and records the frame epoch in
[0A913B60]. Three frames later the second half (0113D2B9..) marks the context
again and reads every pixel through the accessor (01504CC0, CPU) into the
16-byte colour table 0B9AB750. The accessor and GetPixel are CPU code; the only
console-context use is the byte store `mov byte [ctx+0x12124], 1` with ctx =
[fs:0 - 0x28], which is null on the native build (AV writing 0x12124 at
0113D55F, boots r159a/r1592/r1593).

Each guard is cut on the 7-byte store itself (RAX = the loaded context there):
the opening `mov rax, fs:[0]` holds the converter's TLS shim in the baseline PE
and the following `mov rax, [rax-0x28]` (and, at the second site, the
`mov [rbp-0xA0], r15` store) stay stock. Null context -> skip only the store;
live context -> replay it. Both resumes overwrite the flags before reading
them (0113D566.. -> 0113D29A `sub rcx, rax`; 0113D2ED `cmp word [rdi+8], 0`).
No Rust export.

Other `[reg+0x12124]` stores in 0113C130..0113DC80 (ELF scan, r159):
  0113CC00 / 0113CC9E / 0113CCCD: inside 0113CB41..0113CCD9, skipped by the
    ReadRetailRegularPrimarySlotBeforeAttachmentOperations thunk (resume 0113CCD9).
  0113CF59: inside 0113CF1E..0113D10C, skipped by the RebindRetailRegularSelectedColor
    (phase 2) and BeginRegularUiPrepassState thunks.
  0113CD7C / 0113DA30: r160 bookkeeping guards below (byte store, `or rcx, rax`
    and `call 0023F890` skipped together when the context is null).

r160: RenderRetailRegularCallback, stock-guarded by `[frame object+8] != 0` and
`word [resource+0x12] - 1 < word [0E7BBC50]` (the resource has a console
registry entry), runs at 0113CD53.. (regular) and 0113DA07.. (alternate):
    mov rax, fs:[0]; mov rcx,[rbp-0xA0]; mov r8d,0x83; xor esi,esi;
    mov rdi,[rax-0x28]; mov eax,[rcx+0x18]; mov ecx,[rcx+0x1C]; shl rcx,0x20
    mov byte [rdi+0x12124], 1          <- cut (15 bytes to the resume)
    or rcx, rax
    call 0023F890                       ; RecordResourceAccessBookkeeping(ctx, 0,
                                        ; resource, range, 0x83): console-context
                                        ; bookkeeping, reads [ctx+0x1218C]; result unused
    resume 0113CD8B / 0113DA3F (both reload from memory first).
Null RDI -> resume directly; live RDI -> replay the store and the `or`, then
enter 0023F890 with the exact stock return word (the resume), like the
original call.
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

import struct

from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

TLS_READ = "64488b042500000000"
CTX_LOAD = "488b80d8ffffff"          # mov rax, [rax-0x28]
CTX_BYTE = "c6802421010001"          # mov byte [rax+0x12124], 1
CTX_BYTE_RDI = "c6872421010001"      # mov byte [rdi+0x12124], 1

# (TLS read, stock instructions between the read and the store, store cut, resume)
GUARDS = (
    (sym("RegularPixelArmMarkContext_tls"), CTX_LOAD,
     sym("RegularPixelArmMarkContextCut"), sym("RegularPixelArmMarkContextResume")),
    (sym("RegularPixelArmReadbackMarkContext_tls"), "4c89bd60ffffff" + CTX_LOAD,   # mov [rbp-0xA0], r15
     sym("RegularPixelArmReadbackMarkContextCut"), sym("RegularPixelArmReadbackMarkContextResume")),
)


ACCEL_ALLOC = sym("AllocRetailAccelerationBucketStorageCall")
ACCEL_ALLOCATOR = sym("AllocRetailRenderBucketAligned256Entry")
ACCEL_ALLOC_BYTES = "e8f8fe7701"
SMH_WARM = sym("WarmRetailSmhDrawRecipeTechniques")
SMH_MAP_COUNT = sym("RetailSmhDrawEffectMapCount")
SMH_WARM_PROLOGUE = "554889e54157"

BOOKKEEPING_CUT = "c6872421010001" "4809c1" "e8"   # store, or rcx,rax, call (rel32 checked separately)
BOOKKEEPING_BETWEEN = "488b8d60ffffff41b88300000031f6488bb8d8ffffff8b41188b491c48c1e120"
# (TLS read, cut, resume, callee)
BOOKKEEPING_GUARDS = (
    (sym("RegularResourceBookkeeping_tls"), sym("RegularResourceBookkeepingCut"),
     sym("RegularResourceBookkeepingResume"), sym("RecordResourceAccessBookkeeping")),
    (sym("AlternateResourceBookkeeping_tls"), sym("AlternateResourceBookkeepingCut"),
     sym("AlternateResourceBookkeepingResume"), sym("RecordResourceAccessBookkeeping")),
)


def bookkeeping_raw(cut, callee):
    return BOOKKEEPING_CUT + struct.pack("<i", callee - (cut + 15)).hex()


def bookkeeping_windows(read_instructions, read_va, cut, resume, callee):
    window = read_instructions(_pe(read_va), 9)
    if window != bytes.fromhex(TLS_READ) and not (window[0] == 0xE9 and window[5:] == b"\x90" * 4):
        raise ValueError(f"Unexpected regular bookkeeping TLS read at ELF {read_va:#010x}: {window.hex()}")
    n = len(BOOKKEEPING_BETWEEN) // 2
    if read_instructions(_pe(read_va + 9), n) != bytes.fromhex(BOOKKEEPING_BETWEEN) or cut != read_va + 9 + n:
        raise ValueError(f"Unexpected regular bookkeeping argument setup before ELF {cut:#010x}")
    if read_instructions(_pe(cut), 15) != bytes.fromhex(bookkeeping_raw(cut, callee)) or resume != cut + 15:
        raise ValueError(f"Unexpected regular bookkeeping store/call at ELF {cut:#010x}")


def build_bookkeeping_guard(entry, cut, resume, callee):
    t = _Thunk(entry, _pe(cut), bookkeeping_raw(cut, callee), {})
    t.code = bytearray()                 # only the flags change on the null arm
    t.emit("4885ff")                     # test rdi, rdi (the loaded legacy context)
    t.rel("0f84", _pe(resume))           # null: skip store, or, call
    t.emit(CTX_BYTE_RDI)                 # live: mov byte [rdi+0x12124], 1
    t.emit("4809c1")                     # or rcx, rax
    t.emit("50")                         # push rax
    t.rel("488d05", _pe(resume))         # lea rax, [resume]
    t.emit("48870424")                   # xchg [rsp], rax: exact stock return word
    t.rel("e9", _pe(callee))             # jmp 0023F890
    return t


def guard_windows(read_instructions, read_va, between, cut, resume):
    window = read_instructions(_pe(read_va), 9)
    if window != bytes.fromhex(TLS_READ) and not (window[0] == 0xE9 and window[5:] == b"\x90" * 4):
        raise ValueError(f"Unexpected regular pixel-arm TLS read at ELF {read_va:#010x}: {window.hex()}")
    n = len(between) // 2
    if read_instructions(_pe(read_va + 9), n) != bytes.fromhex(between) or cut != read_va + 9 + n:
        raise ValueError(f"Unexpected regular pixel-arm context load before ELF {cut:#010x}")
    if read_instructions(_pe(cut), 7) != bytes.fromhex(CTX_BYTE) or resume != cut + 7:
        raise ValueError(f"Unexpected regular pixel-arm context byte store at ELF {cut:#010x}")


def build_guard(entry, cut, resume):
    t = _Thunk(entry, _pe(cut), CTX_BYTE, {})
    t.code = bytearray()                 # only the flags change
    t.emit("4885c0")                     # test rax, rax (the loaded legacy context)
    t.rel("0f84", _pe(resume))           # null: skip the byte store only
    t.emit(CTX_BYTE)                     # live: replay it
    t.rel("e9", _pe(resume))
    return t


def install_regular_pixel_arm(scene_code, scene_code_rva, app_retarget, read_instructions):
    fragment = bytearray()
    patches = []
    for read_va, between, cut, resume in GUARDS:
        guard_windows(read_instructions, read_va, between, cut, resume)
        entry = scene_code_rva + len(scene_code) + len(fragment)
        fragment.extend(build_guard(entry, cut, resume).finish())
        patches.append((_pe(cut), CTX_BYTE, entry, b"\xe9"))
    for read_va, cut, resume, callee in BOOKKEEPING_GUARDS:
        bookkeeping_windows(read_instructions, read_va, cut, resume, callee)
        entry = scene_code_rva + len(scene_code) + len(fragment)
        fragment.extend(build_bookkeeping_guard(entry, cut, resume, callee).finish())
        patches.append((_pe(cut), bookkeeping_raw(cut, callee), entry, b"\xe9"))
    # r192: WarmRetailSmhDrawRecipeTechniques 025242C0 looks its smh_draw effect up in
    # g_retailSmhDrawEffectMap and dereferences the result unconditionally
    # (FindRetailSmhDrawEffectEntry 025244F0 returns 0 for an empty map; AV at 02524347,
    # boot r191a, from InitCableEffect). The map is filled by InitializeRetailSmhRegistry
    # 03947E20, which the native SMH registry owns cold, so the count is 0 here. The
    # function only interns console render configurations for the warm-up: with an
    # empty map it returns at entry (its callers read no result).
    if read_instructions(_pe(SMH_WARM), 6) != bytes.fromhex(SMH_WARM_PROLOGUE):
        raise ValueError("Unexpected smh_draw warm prologue at ELF 025242C0")
    entry = scene_code_rva + len(scene_code) + len(fragment)
    t = _Thunk(entry, _pe(SMH_WARM), SMH_WARM_PROLOGUE, {})
    t.code = bytearray()
    t.rel("8b05", _pe(SMH_MAP_COUNT))    # mov eax, [g_retailSmhDrawEffectMap+0x10] (rax is dead at entry)
    t.emit("85c0")                       # test eax, eax
    t.rel("0f85", "stock")
    t.emit("c3")                         # empty map: nothing to warm
    t.at("stock")
    t.emit(SMH_WARM_PROLOGUE)
    t.rel("e9", _pe(SMH_WARM + 6))
    fragment.extend(t.finish())
    patches.append((_pe(SMH_WARM), SMH_WARM_PROLOGUE, entry, b"\xe9"))
    # r234: ProvisionAccelerationBucketStorage 014A2AA0 sizes each lane's console acceleration
    # storage with 01375AE0; the size is 0 while PsrProgramsReady (0E7C217D, set only by
    # InitializeAgcDeviceState) is 0, and the allocator 02C22B80 asserts (INT 41) on size 0.
    # The console storage does not exist on this build: a zero size yields a null backing
    # (no allocation); a nonzero size runs stock. Map: target/wk-audit-rtmap/report.md.
    if read_instructions(_pe(ACCEL_ALLOC), 5) != bytes.fromhex(ACCEL_ALLOC_BYTES):
        raise ValueError("Unexpected acceleration bucket allocation call at ELF 014A2C83")
    entry = scene_code_rva + len(scene_code) + len(fragment)
    t = _Thunk(entry, _pe(ACCEL_ALLOC), ACCEL_ALLOC_BYTES, {})
    t.code = bytearray()
    t.emit("4885ff")                     # test rdi, rdi
    t.rel("0f85", "stock")
    t.emit("31c0")                       # no console storage: null backing
    t.rel("e9", _pe(ACCEL_ALLOC + 5))
    t.at("stock")
    t.rel("e8", _pe(ACCEL_ALLOCATOR))
    t.rel("e9", _pe(ACCEL_ALLOC + 5))
    fragment.extend(t.finish())
    patches.append((_pe(ACCEL_ALLOC), ACCEL_ALLOC_BYTES, entry, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
    return len(patches)
