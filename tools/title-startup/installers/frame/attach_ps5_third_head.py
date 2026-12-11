"""Renderer-context sites in the head of RunRetailSchedulerFrameCallbackThird 06F705E0 (job type 64).

ELF VAs; PE RVA = VA + 0x10000. Static evidence: original ELF bytes (llvm-objdump
06F705E0..06F70EDD) and r446a (body routed stock: AV at 06F707EE `mov byte [rbx+0x12124],1`,
rbx = [fs:0]-0x28 = 0 on the native job worker).

The head 06F705E0..06F70AC8 is the Row189 resources template rotation (epoch rotation of
`+0x50`, serial store, LockRetailDynamicRingSlotForCpu 0133CA50 + memcpy into the template
slot) for Row189ResourcesTemplateOwner 0E774B68, Row189ResourcesNestedTemplateOwner 0E77BB90
and the ring at [0D42B058]. All of that CPU work stays stock (0133CA50 and its tail 0133D230
read only [fs:0]-0xF0 thread flags, never the renderer context). The renderer-context uses are:

| site(s) | stock | native |
|---|---|---|
| 06F707A9 / 06F707E2 | `[ctx+12124]=1` then `call 0023F890(ctx,..)` | store skipped on a null ctx; the call stays stock and enters the context-free S1 declare cut (`attach_ps5_resource_access.py`, `skylinevice_declare_resource_access`) |
| 06F707EE | `[ctx+12124]=1` before RendererCopyRegion 06F70870 | store skipped on a null ctx; the copy enters the 0026A900 entry cut (`attach_ps5_reader_draws.py`), whose owner records a null-context copy on the thread's active native recording |
| 06F70DC8 / 06F70E39 / 06F70D4D / 06F70ECF | `[ctx+12124]=1; call 08534EA0(ctx)` when the ring's `+54 & 8` | null ctx: call 08534EE1, the stock `ctx+0xC != 1` arm of 08534EA0 (wait on the last issued stamp [0E3BED00] through WaitForRendererStamp 00255CC0, owned by `attach_ps5_frame_completion.py`), the same lowering as `attach_ps5_hair_transfer_cuts.py` for 03CF16F0 |

A live context replays every instruction. Calls leave with the exact stock return word (the
resume), as the r160 bookkeeping guards do. The `[fs:0]-0x28` loads (06F70626, 06F70A07,
06F70CE1) and the tail 06F70AC8.. (attach_ps5_third_finish.py) are untouched. No Rust export.

Install order: windows are disjoint from every other installer; the thunks only branch to the
0023F890 / 0026A900 / 08534EA0 entries, so they may run before or after the entry cuts.
"""

from pathlib import Path as _SV_Path
import struct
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
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = ()

CTX_BYTE = "c6832421010001"          # mov byte [rbx+0x12124], 1
DECLARE = sym("RecordResourceAccessBookkeeping")       # 0023F890
COPY = sym("CrendererInitTransferTarget")              # 0026A900 RendererCopyRegion
FLUSH = sym("FlushRendererContextOrWaitLastStamp")     # 08534EA0
FLUSH_NO_CHILD = sym("WaitLastIssuedRendererStampArm")  # 08534EE1

# (site, the stock instruction that follows the store and its expected callee)
MARKS = (
    (sym("ThirdHeadTemplateDeclareMark"), DECLARE),   # 06F707A9 -> call 0023F890 at 06F707B0
    (sym("ThirdHeadSourceDeclareMark"), DECLARE),     # 06F707E2 -> call 0023F890 at 06F707E9
    (sym("ThirdHeadCopyMark"), None),                 # 06F707EE -> movzx at 06F707F5
)
FLUSHES = (
    sym("ThirdHeadTemplateRingFlush"),       # 06F70DC8, resume 06F70DD4
    sym("ThirdHeadNestedRingFlush"),         # 06F70E39, resume 06F70E45
    sym("ThirdHeadViewRingFlush"),           # 06F70D4D, resume 06F70D59
    sym("ThirdHeadViewRingFlushProfiled"),   # 06F70ECF, resume 06F70EDB
)
COPY_CALL = (0x06F7086D, "4889dfe88ba02ff9")  # mov rdi,rbx ; call 0026A900 (check only)
# Stock 08534EA0 head: `cmp byte [rdi+0xC],1 ; jne 08534EE1` (the arm the null context takes).
FLUSH_HEAD = "807f0c01753b"
FLUSH_ARM = "488b3d189ee8054883ffff740abe0100"   # mov rdi,[0E3BED00] ; cmp rdi,-1 ; je ret ; mov esi,1


def flush_raw(site):
    return CTX_BYTE + "e8" + struct.pack("<i", FLUSH - (site + 12)).hex()


def windows():
    out = [(site, CTX_BYTE) for site, _ in MARKS]
    out += [(site, flush_raw(site)) for site in FLUSHES]
    return out


def _check(read_instructions, elf, raw, what):
    expected = bytes.fromhex(raw)
    got = read_instructions(_pe(elf), len(expected))
    if got != expected:
        raise ValueError(f"Unexpected third-head {what} bytes at ELF {elf:#010x}: {bytes(got).hex()}")


def check_windows(read_instructions):
    for site, callee in MARKS:
        _check(read_instructions, site, CTX_BYTE, "context byte")
        if callee is not None:
            _check(read_instructions, site + 7, "e8" + struct.pack("<i", callee - (site + 12)).hex(), "declare call")
    for site in FLUSHES:
        _check(read_instructions, site - 3, "4889df", "flush argument")
        _check(read_instructions, site, flush_raw(site), "flush store/call")
    _check(read_instructions, COPY_CALL[0], COPY_CALL[1], "copy call")
    if struct.unpack("<i", bytes.fromhex(COPY_CALL[1])[4:])[0] + COPY_CALL[0] + 8 != COPY:
        raise ValueError("third-head copy call does not reach 0026A900")
    # 08534EA0 and the arm may already carry another installer's entry patch; check the ELF view only
    # when the reader still serves stock bytes there.
    head = read_instructions(_pe(FLUSH), 6)
    if head[:1] != b"\xe9" and head != bytes.fromhex(FLUSH_HEAD):
        raise ValueError(f"Unexpected 08534EA0 head: {bytes(head).hex()}")
    if FLUSH + 6 + 0x3B != FLUSH_NO_CHILD:
        raise ValueError("08534EA0 jne target is not the last-issued-stamp arm")
    _check(read_instructions, FLUSH_NO_CHILD, FLUSH_ARM, "last-issued-stamp arm")


def build_mark(entry, site):
    t = _Thunk(entry, _pe(site), CTX_BYTE, {})
    t.code = bytearray()                 # only the flags change (the resumes overwrite them before use)
    t.emit("4885db")                     # test rbx, rbx (the loaded renderer context)
    t.rel("0f84", _pe(site + 7))         # null: skip the store only
    t.emit(CTX_BYTE)                     # live: replay it
    t.rel("e9", _pe(site + 7))
    return t


def build_flush(entry, site):
    resume = site + 12
    t = _Thunk(entry, _pe(site), flush_raw(site), {})
    t.code = bytearray()
    t.emit("4885ff")                     # test rdi, rdi (rdi = rbx = renderer context)
    t.rel("0f84", "null")
    t.emit(CTX_BYTE)                     # live: mov byte [rbx+0x12124], 1
    t.emit("50")                         # push rax
    t.rel("488d05", _pe(resume))         # lea rax, [resume]
    t.emit("48870424")                   # xchg [rsp], rax: exact stock return word
    t.rel("e9", _pe(FLUSH))              # jmp 08534EA0
    t.at("null")
    t.emit("50")
    t.rel("488d05", _pe(resume))
    t.emit("48870424")
    t.rel("e9", _pe(FLUSH_NO_CHILD))     # jmp 08534EE1: no context child, wait on the last issued stamp
    return t


def install_third_head(scene_code, scene_code_rva, app_retarget, read_instructions):
    """All byte checks precede any retarget. Returns the number of cuts."""
    check_windows(read_instructions)
    fragment, patches = bytearray(), []
    for site, _ in MARKS:
        entry = scene_code_rva + len(scene_code) + len(fragment)
        fragment.extend(build_mark(entry, site).finish())
        patches.append((_pe(site), CTX_BYTE, entry, b"\xe9"))
    for site in FLUSHES:
        entry = scene_code_rva + len(scene_code) + len(fragment)
        fragment.extend(build_flush(entry, site).finish())
        patches.append((_pe(site), flush_raw(site), entry, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
    return len(patches)
