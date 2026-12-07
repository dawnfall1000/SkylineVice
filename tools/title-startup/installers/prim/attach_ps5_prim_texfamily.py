"""Entry hooks for the texfamily image-resource primitive owner.

One native owner serves the engine entries below. The normalized helper selects only
callers with a proved native publication slot. Eight prologues start `push rbp; mov rbp,rsp; push r15` (554889e54157,
six position-independent bytes), so the hook is a 5-byte JMP plus one NOP; the stock replay
re-executes the window and rejoins after it with the original live-ins.

Native status (EAX): 0 STOCK (replay original), 1 DONE (RAX already in the saved frame -> `ret`),
anything else REJECT (focused UD2).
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

EXPORT = b"skylinevice_prim_texfamily"
EXPORT_FREE = b"skylinevice_prim_texfamily_free"
EXPORTS = (EXPORT, EXPORT_FREE)

_HEAD = "554889e54157"

# (patch site ELF VA, `which` selector in startup_prim_texfamily.rs, stock window, unwind for
# `ret`, role). 01BCBCD0 is hooked at entry+8 (push r13/r12/rbx): the first eight bytes
# stay stock because attach_ps5_row180_ph_g5.py anchors them. There the frame holds the three
# pushes `push rbp; push r15; push r14`, which DONE pops before returning.
ENTRIES = (
    (0x01BC6540, 0, _HEAD, "", "render-target root (key==0 immediate arm)"),
    (0x01BCA490, 1, _HEAD, "", "sampled texture view of a backing"),
    (0x01BCA250, 2, _HEAD, "", "depth view of a backing"),
    (0x01BCB3A0, 3, _HEAD, "", "per-backing resource-state block"),
    (0x01BC71C0, 4, _HEAD, "", "auxiliary colour-target view"),
    (0x01BCBCD8, 5, "4155415453", "415e415f5d", "texture backing constructor (entry+8)"),
    (0x01BC7E10, 6, _HEAD, "", "colour-target backing constructor"),
    (0x01BCADB0, 7, _HEAD, "", "normalized sampled view publication"),
    (0x08517340, 8, _HEAD, "", "standalone colour descriptor body"),
)

# The backing bridge reads the outer return at entry RSP+0x80. Verify the
# wrapper frame/stack setup and the original inner calls (not the G4 sites,
# which were already retargeted by the time this installer runs).
STANDALONE_ANCHORS = (
    (0x0386A690, "554889e5415741564154534883ec30"),
    (0x0386A754, "4885db0f85760200004531e4410fb6c8440fb6f64889d64c8d5dc031ff4989c089cab9020000004154415241534156e888d635fe"),
    (0x0386A7B4, "e807ca35fe"),
    (0x01BC7313, "e828009506"),
)

NORMALIZED_ANCHORS = (
    (0x03006318, "498b5f28e88f4abcfe488943184885c0750fcd41"),
)

# Cfg interpretation depends on this producer, not on the generic configure helper.
INITIAL_DATA_ANCHORS = (
    (0x03C58414, "488d758a488d4d98488d45c0c5f857c031ff31d241b8080000004531c9"
                 "66c70610006644897e0241c1e70766c746040100c6460a01c74606010a0000"
                 "66c7460b0000488919c6460d00c5f811004c897908c5f811411048c7411d00000000"
                 "ff35483a7d0950e85238f7fd4883c410488905373a7d094885db74084889dfe80ac874fc"),
)

# WindNew: the volume description, source record, and exact immediate constructors consumed
# by the existing which=5 dispatcher. These are byte anchors, not additional detours.
WIND_VOLUME_ANCHORS = (
    (0x032A4090, "66898d6affffff664489a56cffffff6689956effffffc68574ffffff01"
                 "c78570ffffff030aff0066c78575ffffff0000c68577ffffff00"),
    (0x032A41BF, "488d8578ffffff4c89ad40ffffffc5f857c04531f64c89284c897808"
                 "41b5014c8d7da0c5f811401048c7401d00000000"),
    (0x032A4243, "e8887a92fe"), (0x032A4336, "e8957992fe"), (0x032A4420, "e8ab7892fe"),
    (0x032A45BB, "e8107792fe"), (0x032A477F, "e84c7592fe"), (0x032A4858, "e8737492fe"),
    (0x032A492C, "e89f7392fe"), (0x032A49A1, "4d85ed74084c89efe8f20210fd"),
)

# Shared constructor return addresses used to keep borrowed backing on the stock arm.
# Direct slab configuration and all five nested exits are cross-checks, not patch sites.
BORROWED_CFG_ANCHORS = (
    (0x0184DDFB, "415250e8cdde37004883c4104889c748897b404885ff745c"),
    (0x03005982, "488d8d70ffffff6a00488d45b050e83b63bcfe"),
    (0x03006259, "4180674ff0e87d62bcfe84c00f84c3000000"),
    (0x03FB04D3, "6a00488d45c050e8f1b7c1fd4883c41049894720"),
    (0x081A248E, "6a00488d8570ffffff50e83398a2f94883c4104989442420"),
    (0x08D4E9F5, "6a0050e8d3d2e7f8488b7d28488b4d304883c41049894618"),
    (0x064A0893, "e898e08a02"),
    (0x064A09F0, "e83bdf8a02"),
    (0x064A0B57, "e8d4dd8a02"),
    (0x064A0CBE, "e86ddc8a02"),
    (0x064A0E1D, "e80edb8a02"),
)

# Destructor retire cuts (static RELA/disassembly read of the original ELF; IDA-verified, not observed).
# Native `skylinevice_prim_texfamily_free(image, frame, which, ptr)` drops the native records/backing,
# then the stock window is replayed (stock frees memory). Every window is position independent and is
# only ever entered at its first byte (IDA: no xref lands inside any window).
#   which 0: sized frees reached through vtable slot 1 of root/view (003A4C90, 32 B), depth
#            (03645520, 168 B), colour (0306AA20, 1056 B) records; `mov esi,size` window, ptr=rdi.
#   which 1: backing retire, ptr=the backing (records, state block, backing). Cut at the ENTRY of the
#            shared backing destructor body 002F2630, which is what every route runs: the deleting
#            destructor 002F2490 (slot 1 of A398C50), the complete destructor slot 0 0854E9F0 (a bare
#            `jmp 2F2630`), the devirtualised `call 2F2630; mov esi,N; call 3A4CA0` frees
#            (08541FD0, 002EDA50, 00C87990, 084E4DA0, ...), the tail jumps of 0330C590 and every
#            direct caller of the body. (002F24B5, after the call inside 2F2490, is not usable: the
#            baseline PE already carries the generic `mov rax,fs:0` rewrite there.) The five INLINED
#            copies of the body (they store vtable A295CD0 themselves and never call 2F2630) are cut
#            at their `mov reg,[obj+28h]` load with the object register as ptr:
#            2EF1A0 (r14 at 2EF2FB, r15 at 2EF718), C8C3A0 (r15, devirtualised on slot1==2F2490),
#            C94A80 (r14, menu-path skeleton walk), 626C080 (rbx).
#   which 2: 01BCBAB0+0xA (the record descriptor release of the raw-view hook at the entry; the
#            first eight bytes stay stock for it). When `[record+0x18]` is a native token the pool
#            release (INT41 on a non-pool word) is skipped: DONE = `mov rbx,rdi; jmp 01BCBB6B`.
RETIRES = (
    (0x003A4C90, 0, "be20000000", "4889f9", "record free, 32 B (root/sampled view)", None),
    (0x03645520, 0, "bea8000000", "4889f9", "depth record free, 168 B", None),
    (0x0306AA20, 0, "be20040000", "4889f9", "colour record free, 1056 B", None),
    (0x002F2630, 1, "554889e54157", "4889f9", "shared backing destructor body entry (all routes)", None),
    (0x002EF2FB, 1, "4d8b7e284d85ff", "4c89f1", "inlined body copy in 002EF1A0 (r14)", None),
    (0x002EF718, 1, "4d8b67284c897db8", "4c89f9", "inlined body copy in 002EF1A0 (r15)", None),
    (0x00C8E5C8, 1, "498b57284885d2", "4c89f9", "inlined body copy in 00C8C3A0 (r15)", None),
    (0x00C94B85, 1, "4d8b6e284d85ed", "4c89f1", "inlined body copy in 00C94A80 (r14)", None),
    (0x0626D2B1, 1, "4c8b73284c89ada8fbffff", "4889d9", "inlined body copy in 0626C080 (rbx)", None),
    (0x01BCBABA, 2, "4c8b77184889fb4d85f6", "4889f9", "record descriptor release 01BCBAB0 (token skip)", ("4889fb", 0x01BCBB6B)),
)
# drainB: two inlined descriptor-word releases, not caller detours. The
# existing which=2 bridge handles texfamily-owned tokens only. These rejoins
# are the stock null-word paths (clear the word, then continue CPU teardown).
_DRAIN_B_RELEASES = (
    (0x00C890B5, 2, "4d8b7424184d85f6", "4c89e1", "inlined array descriptor release (r12)", ("4d8b742418", 0x00C8915A)),
    (0x00C94B92, 2, "4d8b7d184d85ff", "4c89e9", "inlined backing auxiliary descriptor release (r13)", ("4d8b7d18", 0x00C94C40)),
)
_DRAIN_B_RELEASE_ANCHORS = (
    (0x00C890BD, "0f8497000000"),
    (0x00C8915A, "488d05bffc700949c744241800000000"),
    (0x00C94B99, "0f84a1000000"),
    (0x00C94C40, "49c74518000000004d8b7e28"),
)
RETIRES += _DRAIN_B_RELEASES
RETIRE_BYTES = tuple((r[0], r[2]) for r in RETIRES)

# w2-10: lazy storage promotion 04166FA0 (`+0x0E |= 0x100`; `call 01BCB3A0` at 04167001, then
# `mov rax,[RendererResourceRegistry]` and a fill of every subresource state with 0x10000001).
# Cut at that RIP-relative read with which 3 of the existing `free` export (no new IAT ordinal),
# ptr = RBX (the backing, live in RBX since 04166FB6). 0 replays the relocated read and the
# stock fill; 1 = the native state block was filled, rejoin the epilogue 04167208; else UD2.
# (site ELF VA, which, window, ptr move, rel32 offset / instruction end, DONE rejoin ELF VA)
# First two instructions at 04166FA0, without the following relative JC.
STATE_PROMOTION_ENTRY = (0x04166FA0, "0fb7470e0fbae008")
STATE_PROMOTIONS = (
    (0x04167006, 3, "488b054b4c650a", "4889d9", (3, 7), 0x04167208),
)
STATE_PROMOTION_ANCHORS = (
    (0x04166FA0, "0fb7470e0fbae0080f8260020000554889e55350"),  # +0E bit 8 test, frame
    (0x04166FFB, "4889df0f45d0e89a43a6fd"),  # mov rdi,rbx; cmovnz; call 01BCB3A0
    (0x0416700D, "0fb74b12488b44c8f80fb74868"),  # [rbx+12h] index, registry slot, +0x68 count
    (0x04167208, "4883c4085b5dc3"),  # epilogue (rax is not consumed: 06525A2A)
    (0x06525A25, "e87615c4fd"),  # sole caller (065254A0)
)


def install_prim_texfamily(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    """Append thunks after verifying each entry window against the stock bytes."""
    for elf, window in NORMALIZED_ANCHORS + INITIAL_DATA_ANCHORS + WIND_VOLUME_ANCHORS + BORROWED_CFG_ANCHORS + STANDALONE_ANCHORS + _DRAIN_B_RELEASE_ANCHORS:
        expected = bytes.fromhex(window)
        if read_instructions(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected texfamily caller bytes at ELF {elf:#010x}")
    for elf, _, window, _, _ in ENTRIES:
        expected = bytes.fromhex(window)
        if read_instructions(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected texfamily entry bytes at ELF {elf:#010x}")
    for elf, _, window, _, _, _ in RETIRES:
        expected = bytes.fromhex(window)
        if read_instructions(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected texfamily retire bytes at ELF {elf:#010x}")
    # w2-10: state-promotion cut windows and anchors.
    for elf, window in tuple((p[0], p[2]) for p in STATE_PROMOTIONS) + STATE_PROMOTION_ANCHORS:
        expected = bytes.fromhex(window)
        if read_instructions(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected texfamily state-promotion bytes at ELF {elf:#010x}")
    iats = {"native": export_iat_rva(EXPORT), "free": export_iat_rva(EXPORT_FREE)}
    base = scene_code_rva + len(scene_code)
    fragment, patches = bytearray(), []
    for elf, which, window, unwind, _ in ENTRIES:
        site, entry = _pe(elf), base + len(fragment)
        thunk = _Thunk(entry, site, window, iats)
        patches.append((site, window, entry, b"\xe9"))
        thunk.image()                        # RDI = image base
        thunk.emit("488bb42400020000")       # RSI = saved-register frame (_SAVE spill pointer)
        thunk.emit(b"\xba" + which.to_bytes(4, "little"))  # EDX = selector
        thunk.call("native")
        thunk.emit("85c0")
        thunk.rel("0f84", "stock")           # 0 = STOCK
        thunk.emit("83f801")
        thunk.rel("0f85", "reject")          # 1 = DONE, anything else rejects
        thunk.restore()
        thunk.emit(unwind + "c3")            # DONE: RAX from the frame, stock return contract
        thunk.at("stock")
        thunk.restore()
        thunk.replay()                       # original six bytes, resume at entry+6
        fragment.extend(thunk.finish())
    for elf, which, window, ptr_move, _, done in RETIRES:
        site, entry = _pe(elf), base + len(fragment)
        thunk = _Thunk(entry, site, window, iats)
        patches.append((site, window, entry, b"\xe9"))
        thunk.emit(ptr_move)                 # RCX = freed pointer / backing (before RDI = image)
        thunk.image()
        thunk.emit("488bb42400020000")
        thunk.emit(b"\xba" + which.to_bytes(4, "little"))
        thunk.call("free")
        if done is not None:
            pre, target = done
            thunk.emit("85c0")
            thunk.rel("0f84", "stock")       # 0 = replay the stock window
            thunk.restore()
            thunk.emit(pre)                  # 1 = native token: stock tail without the pool release
            thunk.rel("e9", _pe(target))
            thunk.at("stock")
        thunk.restore()
        thunk.replay()
        fragment.extend(thunk.finish())
    # Native immediate backing: update the owned state block before any legacy registry access.
    elf, window = STATE_PROMOTION_ENTRY
    site, entry = _pe(elf), base + len(fragment)
    thunk = _Thunk(entry, site, window, iats)
    patches.append((site, window, entry, b"\xe9"))
    thunk.emit("4889f9")  # RCX = original SysV RDI (backing)
    thunk.image()
    thunk.emit("488bb42400020000ba04000000")
    thunk.call("free")
    thunk.emit("85c0")
    thunk.rel("0f84", "stock")
    thunk.emit("83f801")
    thunk.rel("0f85", "reject")
    thunk.restore()
    thunk.emit("c3")  # sole caller at 06525A25 discards RAX
    thunk.at("stock")
    thunk.restore()
    thunk.replay()
    fragment.extend(thunk.finish())
    # w2-10: 04166FA0 state promotion (which 3 of `free`).
    for elf, which, window, ptr_move, relocation, rejoin in STATE_PROMOTIONS:
        site, entry = _pe(elf), base + len(fragment)
        thunk = _Thunk(entry, site, window, iats)
        patches.append((site, window, entry, b"\xe9"))
        thunk.emit(ptr_move)                 # RCX = backing
        thunk.image()
        thunk.emit("488bb42400020000")
        thunk.emit(b"\xba" + which.to_bytes(4, "little"))
        thunk.call("free")
        thunk.emit("85c0")
        thunk.rel("0f84", "stock")           # 0 = stock registry read and fill
        thunk.emit("83f801")
        thunk.rel("0f85", "reject")          # 2 = native arm left no block: focused UD2
        thunk.restore()
        thunk.resume(rejoin)                 # 1 = native fill done: stock epilogue
        thunk.at("stock")
        thunk.restore()
        thunk.replay(*relocation)            # RIP-relative read, relocated
        fragment.extend(thunk.finish())
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
