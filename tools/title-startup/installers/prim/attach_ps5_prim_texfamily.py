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


from installers.symbols import sym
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
    (sym("CreateRetailColorTargetBacking"), 0, _HEAD, "", "render-target root (key==0 immediate arm)"),
    (sym("PrimTexfamilyEntriesSite3"), 1, _HEAD, "", "sampled texture view of a backing"),
    (sym("PrimTexfamilyEntriesSite4"), 2, _HEAD, "", "depth view of a backing"),
    (sym("AllocateRendererResourceRegistryEntry"), 3, _HEAD, "", "per-backing resource-state block"),
    (sym("BuildAuxiliaryColorTargetView"), 4, _HEAD, "", "auxiliary colour-target view"),
    (sym("PostgroupMapTexfamilyEntry8Anchor1"), 5, "4155415453", "415e415f5d", "texture backing constructor (entry+8)"),
    (sym("CreateColorTargetBacking"), 6, _HEAD, "", "colour-target backing constructor"),
    (sym("CreateRetailNormalizedTextureView"), 7, _HEAD, "", "normalized sampled view publication"),
    (sym("BuildColorTargetViewDescriptor"), 8, _HEAD, "", "standalone colour descriptor body"),
)

# The backing bridge reads the outer return at entry RSP+0x80. Verify the
# wrapper frame/stack setup and the original inner calls (not the G4 sites,
# which were already retargeted by the time this installer runs).
STANDALONE_ANCHORS = (
    (sym("PrimKeyedtargetTexture"), "554889e5415741564154534883ec30"),
    (sym("PrimTexfamilyStandaloneAnchorsAnchor12"), "4885db0f85760200004531e4410fb6c8440fb6f64889d64c8d5dc031ff4989c089cab9020000004154415241534156e888d635fe"),
    (sym("PrimTexfamilyStandaloneAnchorsAnchor13"), "e807ca35fe"),
    (sym("PrimTexfamilyStandaloneAnchorsAnchor14"), "e828009506"),
)

NORMALIZED_ANCHORS = (
    (sym("PrimTexfamilyNormalizedAnchorsAnchor15"), "498b5f28e88f4abcfe488943184885c0750fcd41"),
)

# Cfg interpretation depends on this producer, not on the generic configure helper.
INITIAL_DATA_ANCHORS = (
    (sym("PrimTexfamilyInitialDataAnchorsAnchor16"), "488d758a488d4d98488d45c0c5f857c031ff31d241b8080000004531c9"
                 "66c70610006644897e0241c1e70766c746040100c6460a01c74606010a0000"
                 "66c7460b0000488919c6460d00c5f811004c897908c5f811411048c7411d00000000"
                 "ff35483a7d0950e85238f7fd4883c410488905373a7d094885db74084889dfe80ac874fc"),
)

# WindNew: the volume description, source record, and exact immediate constructors consumed
# by the existing which=5 dispatcher. These are byte anchors, not additional detours.
WIND_VOLUME_ANCHORS = (
    (sym("PrimTexfamilyWindVolumeAnchorsAnchor17"), "66898d6affffff664489a56cffffff6689956effffffc68574ffffff01"
                 "c78570ffffff030aff0066c78575ffffff0000c68577ffffff00"),
    (sym("PrimTexfamilyWindVolumeAnchorsAnchor18"), "488d8578ffffff4c89ad40ffffffc5f857c04531f64c89284c897808"
                 "41b5014c8d7da0c5f811401048c7401d00000000"),
    (sym("PrimTexfamilyWindVolumeAnchorsAnchor19"), "e8887a92fe"), (sym("PrimTexfamilyWindVolumeAnchorsAnchor20"), "e8957992fe"), (sym("PrimTexfamilyWindVolumeAnchorsAnchor21"), "e8ab7892fe"),
    (sym("PrimTexfamilyWindVolumeAnchorsAnchor22"), "e8107792fe"), (sym("PrimTexfamilyWindVolumeAnchorsAnchor23"), "e84c7592fe"), (sym("PrimTexfamilyWindVolumeAnchorsAnchor24"), "e8737492fe"),
    (sym("PrimTexfamilyWindVolumeAnchorsAnchor25"), "e89f7392fe"), (sym("PrimTexfamilyWindVolumeAnchorsAnchor26"), "4d85ed74084c89efe8f20210fd"),
)

# Shared constructor return addresses used to keep borrowed backing on the stock arm.
# Direct slab configuration and all five nested exits are cross-checks, not patch sites.
BORROWED_CFG_ANCHORS = (
    (sym("PostgroupSitesWindowsAnchor111"), "415250e8cdde37004883c4104889c748897b404885ff745c"),
    (sym("PrimTexfamilyBorrowedCfgAnchorsAnchor28"), "488d8d70ffffff6a00488d45b050e83b63bcfe"),
    (sym("PrimTexfamilyBorrowedCfgAnchorsAnchor29"), "4180674ff0e87d62bcfe84c00f84c3000000"),
    (sym("PrimTexfamilyBorrowedCfgAnchorsAnchor30"), "6a00488d45c050e8f1b7c1fd4883c41049894720"),
    (sym("PrimTexfamilyBorrowedCfgAnchorsAnchor31"), "6a00488d8570ffffff50e83398a2f94883c4104989442420"),
    (sym("PrimTexfamilyBorrowedCfgAnchorsAnchor32"), "6a0050e8d3d2e7f8488b7d28488b4d304883c41049894618"),
    (sym("PrimTexfamilyBorrowedCfgAnchorsAnchor33"), "e898e08a02"),
    (sym("PrimTexfamilyBorrowedCfgAnchorsAnchor34"), "e83bdf8a02"),
    (sym("PrimTexfamilyBorrowedCfgAnchorsAnchor35"), "e8d4dd8a02"),
    (sym("PrimTexfamilyBorrowedCfgAnchorsAnchor36"), "e86ddc8a02"),
    (sym("PrimTexfamilyBorrowedCfgAnchorsAnchor37"), "e80edb8a02"),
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
    (sym("PrimTexfamilyRetiresSite38"), 0, "be20000000", "4889f9", "record free, 32 B (root/sampled view)", None),
    (sym("PrimTexfamilyRetiresSite39"), 0, "bea8000000", "4889f9", "depth record free, 168 B", None),
    (sym("PrimTexfamilyRetiresSite40"), 0, "be20040000", "4889f9", "colour record free, 1056 B", None),
    (sym("PrimTexfamilyRetiresSite41"), 1, "554889e54157", "4889f9", "shared backing destructor body entry (all routes)", None),
    (sym("PrimTexfamilyRetiresSite42"), 1, "4d8b7e284d85ff", "4c89f1", "inlined body copy in 002EF1A0 (r14)", None),
    (sym("PrimTexfamilyRetiresSite43"), 1, "4d8b67284c897db8", "4c89f9", "inlined body copy in 002EF1A0 (r15)", None),
    (sym("PrimTexfamilyRetiresSite44"), 1, "498b57284885d2", "4c89f9", "inlined body copy in 00C8C3A0 (r15)", None),
    (sym("PrimTexfamilyRetiresSite45"), 1, "4d8b6e284d85ed", "4c89f1", "inlined body copy in 00C94A80 (r14)", None),
    (sym("PrimTexfamilyRetiresSite46"), 1, "4c8b73284c89ada8fbffff", "4889d9", "inlined body copy in 0626C080 (rbx)", None),
    (sym("PrimTexfamilyRetiresSite47"), 2, "4c8b77184889fb4d85f6", "4889f9", "record descriptor release 01BCBAB0 (token skip)", ("4889fb", sym("PrimTexfamilyRetiresSite61"))),
)
# drainB: two inlined descriptor-word releases, not caller detours. The
# existing which=2 bridge handles texfamily-owned tokens only. These rejoins
# are the stock null-word paths (clear the word, then continue CPU teardown).
_DRAIN_B_RELEASES = (
    (sym("PrimTexfamilyDrainBReleasesSite48"), 2, "4d8b7424184d85f6", "4c89e1", "inlined array descriptor release (r12)", ("4d8b742418", sym("PrimTexfamilyDrainBReleaseAnchorsAnchor51"))),
    (sym("PrimTexfamilyDrainBReleasesSite49"), 2, "4d8b7d184d85ff", "4c89e9", "inlined backing auxiliary descriptor release (r13)", ("4d8b7d18", sym("PrimTexfamilyDrainBReleaseAnchorsAnchor53"))),
)
_DRAIN_B_RELEASE_ANCHORS = (
    (sym("PrimTexfamilyDrainBReleaseAnchorsAnchor50"), "0f8497000000"),
    (sym("PrimTexfamilyDrainBReleaseAnchorsAnchor51"), "488d05bffc700949c744241800000000"),
    (sym("PrimTexfamilyDrainBReleaseAnchorsAnchor52"), "0f84a1000000"),
    (sym("PrimTexfamilyDrainBReleaseAnchorsAnchor53"), "49c74518000000004d8b7e28"),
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
STATE_PROMOTION_ENTRY = (sym("PrimTexfamilyStatePromotionAnchorsAnchor56"), "0fb7470e0fbae008")
STATE_PROMOTIONS = (
    (sym("PrimTexfamilyStatePromotionsSite54"), 3, "488b054b4c650a", "4889d9", (3, 7), sym("PrimTexfamilyStatePromotionAnchorsAnchor59")),
)
STATE_PROMOTION_ANCHORS = (
    (sym("PrimTexfamilyStatePromotionAnchorsAnchor56"), "0fb7470e0fbae0080f8260020000554889e55350"),  # +0E bit 8 test, frame
    (sym("PrimTexfamilyStatePromotionAnchorsAnchor57"), "4889df0f45d0e89a43a6fd"),  # mov rdi,rbx; cmovnz; call 01BCB3A0
    (sym("PrimTexfamilyStatePromotionAnchorsAnchor58"), "0fb74b12488b44c8f80fb74868"),  # [rbx+12h] index, registry slot, +0x68 count
    (sym("PrimTexfamilyStatePromotionAnchorsAnchor59"), "4883c4085b5dc3"),  # epilogue (rax is not consumed: 06525A2A)
    (sym("PrimTexfamilyStatePromotionAnchorsAnchor60"), "e87615c4fd"),  # sole caller (065254A0)
)


# r225: CPU-lockable textures. The texture arm of the shared rotating lock
# SelectRotatingRootChildByLiveSerial (0133E600) is entered only at 0133E6E3 (`0133E6AA je`, the
# `[lane+0x10] & 0x1F80 == 0x980` test); every caller of the arm passes here with r13 = the
# selected lane, before stock reads [r13+0x18] (0133EC4F, or 0133ED46 on the depth-format path).
# The window `movzx r15d, byte [r13+3Fh]` is position independent and no branch lands inside it.
# `which 5` of the existing `free` export (no new IAT ordinal): RCX = r13. The native owner stages
# a host span at [r13+0x18] for a texfamily image and always answers 0; the window is replayed.
# (site ELF VA, which, window, ptr move, role)
CPU_LOCKS = (
    (sym("SelectRotatingRootChildTextureArm"), 5, "450fb67d3f", "4c89e9", "0133E600 texture arm: CPU lock of the selected lane (r13)"),
)
# Stock bytes the hook relies on: the arm test and its branch, the [r13+0x18] reads.
CPU_LOCK_ANCHORS = (
    (sym("SelectRotatingRootChildTextureArm") - 0x48, "410fb7451025801f00003d800900007437"),  # 0133E69B..0133E6AA
    (sym("SelectRotatingRootChildTextureArm") + 0x5, "48b80000100000018000"),  # 0133E6E8 movabs (resume)
    (sym("SelectRotatingRootChildTextureArm") + 0x564, "480faf9da0f9ffff4d0375184c037118"),  # 0133EC47 imul; add r14,[r13+18h]
)

# S1 1.3.5: console storage branches of the release functions (named refusals, AGENTS rule b).
# `ReleaseCameraConstantResourceRecordBacking 0330C590`,
# the typed-grid default destructor at 002F0BE0,
# `ReleaseRetailBufferRoot 00C95770`, `ReleaseTextureBackingReference 00C87990` and
# `DestroyRetailBufferWithOwnedVertexLayout 002F20C0` reach these cuts only with
# `[obj+0x10] & 4` and `[obj+0x18] != 0`.
# The window `mov rax,rsi; sub rax,[RendererLegacyStorageBaseInput]` (RIP-relative read relocated on
# replay) leads to the command-segment arm (owner context release list `[[rec+64]+0x12180]`) or the
# `RenderConfigurationBucketAllocator` vtable-slot-2 free. `which 6/7/8/13` of the existing `free` export
# (no new IAT ordinal), RCX = RBX (the object): 0 replays the window, 1 rejoins after both console
# arms (native object: its storage is the native owner's), 2 = focused UD2 (pool-range storage, or a
# null bucket allocator cell). Rejoin targets: `mov rdi,rbx; call 2F2630` / `mov rax,[rbx]` (slot-1
# dispatch). The constructor copies use which 9/10; the owned-layout destructor uses which 8.
# (site ELF VA, which, window, ptr move, rel32 offset / instruction end, rejoin ELF VA)
CONSOLE_STORAGE_BRANCHES = (
    (sym("ReleaseRetailBufferRootConsoleStorageBranch"), 6, "4889f0482b058c95720d", "4889d9", (6, 10),
     sym("ReleaseRetailBufferRootRegistrationRejoin")),
    (sym("ReleaseTextureBackingReferenceConsoleStorageBranch"), 7, "4889f0482b056f73730d", "4889d9", (6, 10),
     sym("ReleaseTextureBackingReferenceSlotDispatchRejoin")),
    (sym("DestroyBufferWithVertexLayoutConsoleStorageBranch"), 8, "4889f0482b0522cc0c0e", "4889d9", (6, 10),
     sym("DestroyBufferWithVertexLayoutRegistrationRejoin")),
    (sym("CreateTextureBackingConsoleStorageBranch"), 9, "4889f0482b0519307f0c", "4889d9", (6, 10),
     sym("CreateTextureBackingStorageRejoin")),
    (sym("InitTransientTextureBackingConsoleStorageBranch"), 10, "4889f0482b052cab2e0a", "4c89e1", (6, 10),
     sym("InitTransientTextureBackingStorageRejoin")),
    # RDI is still the record. Only the later CPU allocator arm copies it to RBX.
    (sym("ReleaseCameraConstantConsoleStorageBranch"), 11, "4889f0482b05cc270b0b", "4889f9", (6, 10),
     sym("ReleaseCameraConstantStorageUnwind")),
    # 0386BC4E copied the prior to RBX before _SAVE borrows R11. Replay
    # loads RSI from the prior, leaving both RIP-relative reads in place.
    (sym("KeyedBufferPriorStorageBranch"), 12, "498b73184889f0", "4889d9", (),
     sym("KeyedBufferPriorStorageRejoin")),
    (sym("TypedGridDefaultConsoleStorageBranch"), 13, "4889f0482b056ae10c0e", "4889d9", (6, 10),
     sym("TypedGridDefaultRegistrationRejoin")),
)
# Stock bytes the cut relies on: the branch conditions, both console arms, and the rejoin points.
CONSOLE_STORAGE_ANCHORS = (
    # 00C957E3..00C957F8: test cl,4 / mov [rbx],vt / sete / mov rsi,[rbx+18h] / test / sete / or / jne 00C9582C
    (sym("ReleaseRetailBufferRootConsoleStorageBranch") - 0x17, "f6c104488913" "0f94c0488b73184885f60f94c208c27532"),
    # 00C95804: cmp rax,[RendererLegacyStorageOffsetInput]; jb 00C959F0 (segment arm)
    (sym("ReleaseRetailBufferRootConsoleStorageBranch") + 0xA, "483b059d95720d0f82df010000"),
    # 00C95826: mov rax,[rdi]; call [rax+10h] (bucket allocator free)
    (sym("ReleaseRetailBufferRootConsoleStorageBranch") + 0x2C, "488b07ff5010"),
    (sym("ReleaseRetailBufferRootRegistrationRejoin"), "4889dfe8fccd65ff"),
    # 00C87A09..00C87A15: test rsi,rsi; je; movzx ecx,[rbx+10h]; test cl,4; je 00C87A49
    (sym("ReleaseTextureBackingReferenceConsoleStorageBranch") - 0xE, "4885f6743b0fb74b10f6c1047432"),
    (sym("ReleaseTextureBackingReferenceConsoleStorageBranch") + 0xA, "483b05807373 0d0f82e9010000".replace(" ", "")),
    (sym("ReleaseTextureBackingReferenceConsoleStorageBranch") + 0x2C, "488b07ff5010"),
    (sym("ReleaseTextureBackingReferenceSlotDispatchRejoin"), "488b03488d0d3daa66ff"),
    # 002F20C0: same flags/storage gate and console arms; preserve owned-layout CPU teardown.
    (sym("DestroyBufferWithVertexLayoutConsoleStorageBranch") - 0x12, "488b73184885f6743b0fb74b10f6c1047432"),
    (sym("DestroyBufferWithVertexLayoutConsoleStorageBranch") + 0xA, "483b0533cc0c0e0f82b5020000"),
    (sym("DestroyBufferWithVertexLayoutConsoleStorageBranch") + 0x2C, "488b07ff5010"),
    (sym("DestroyBufferWithVertexLayoutRegistrationRejoin"), "4889dfe892040000"),
    # Existing-object constructor arms: RBX in 01BCBCD0, R12 in 040D4180.
    (sym("CreateTextureBackingConsoleStorageBranch") - 0x16, "4885f60f84730200000fb74b10f6c1040f8466020000"),
    (sym("CreateTextureBackingConsoleStorageBranch") + 0xA, "483b052a307f0c0f824c050000"),
    (sym("CreateTextureBackingStorageRejoin"), "0fb74312ffc8663b0570fcbe0c732d48"),
    (sym("InitTransientTextureBackingConsoleStorageBranch") - 0x18, "4885f60f84d7020000410fb74c2410f6c1040f84c8020000"),
    (sym("InitTransientTextureBackingConsoleStorageBranch") + 0xA, "483b053dab2e0a0f824c060000"),
    (sym("InitTransientTextureBackingStorageRejoin"), "450fb77c2446410fb74424124189feff"),
    # 0330C590 replays the seeded-uniform entry. Keep both direct tails for null
    # or unowned storage, the ownership frame, the pool test and bucket dispatch.
    (sym("ReleaseCameraConstantConsoleStorageBranch") - 0x20,
     "488b77184885f60f848960fefc0fb74f10f6c1040f847c60fefc554889e55350"),
    (sym("ReleaseCameraConstantConsoleStorageBranch") + 0xA,
     "483b05dd270b0b722c4889fbf6c1027509488b3de44b480beb07488b3dcb4b480b488b07ff50104889df"),
    (sym("ReleaseCameraConstantStorageUnwind"), "4883c4085b5de93760fefc"),
    # 0386BC10: non-null prior, movzx edx,[r11+10h], mov rbx,r11, test dl,4.
    (sym("KeyedBufferPriorStorageBranch") - 0x1A,
     "4d85db0f8482000000410fb753104c89dbf6c2040f8449010000"),
    # Unsigned pool test, split bucket loads and common allocator call.
    (sym("KeyedBufferPriorStorageBranch") + 7,
     "482b052831b50a483b053931b50a0f82810300004c89db44894dd4f6c2020f85f5000000"
     "4885f60f8415010000488b3d2b55f20ae9ec000000"),
    (sym("KeyedBufferPriorStorageRejoin") - 0x29,
     "4885f67424488b3d2a54f20a488b074489c34189cfff50104c8b5d10448b4dd44189d84489f94c89db"),
    (sym("KeyedBufferPriorStorageRejoin"), "b800f0ffff23430c"),
    # 002F0BFD saves the record in RBX. The storage load still uses RDI,
    # then both stock gates skip to the registration release at 002F0C4E.
    (sym("TypedGridDefaultConsoleStorageBranch") - 0x1F, "4889fb"),
    (sym("TypedGridDefaultConsoleStorageBranch") - 0x12, "488b77184885f6743b0fb74b10f6c1047432"),
    (sym("TypedGridDefaultConsoleStorageBranch") + 0xA, "483b057be10c0e0f829e010000"),
    (sym("TypedGridDefaultConsoleStorageBranch") + 0x2C, "488b07ff5010"),
    (sym("TypedGridDefaultRegistrationRejoin"), "4889dfe8da190000"),
)

# Append selectors 14 and 15 in order after the established scene code
# so that none of the earlier .svtext RVAs move.
COLOR_BACKING_PRIOR = (
    sym("ColorBackingPriorStorageBranch"), 14, "4889f0482b05886e7f0c", "4889d9", (6, 10),
    sym("ColorBackingPriorStorageRejoin"),
)
COLOR_BACKING_ANCHORS = (
    # 01BC7EE4 loads RSI from RBX+18. Null storage and a clear ownership
    # bit both jump directly to the registration gate at 01BC811E.
    (COLOR_BACKING_PRIOR[0] - 0x1A, "488b73184885f60f842d0200000fb74b10f6c1040f8420020000"),
    # Unsigned pool comparison, test cl,2, first bucket and jump to 01BC8118.
    (COLOR_BACKING_PRIOR[0] + 10, "483b05996e7f0c0f82f4040000f6c1020f85f3010000488b3d9b92bc0ce9ee010000"),
    # Other bucket and shared vtable call at 01BC811B.
    (COLOR_BACKING_PRIOR[5] - 13, "488b3d9890bc0c488b07ff5010"),
    (COLOR_BACKING_PRIOR[5], "0fb74312ffc8663b05253bbf0c732d"),
    # 01BC8409 segment arm decrements the reference and can append to
    # owner+12180/12188 before resuming the same registration gate.
    (COLOR_BACKING_PRIOR[5] + 0x2EB,
     "8b0d95697f0c31d248f7f1488b0d7d697f0c89c0488d148048c1e204488b441140ff4c11200f85eafcffff"
     "4801d148c7414000000000488b908021010048890a4883c13848898880210100ff8088210100e9bffcffff"),
)


UNLINKED_BACKING = (
    sym("UnlinkedBackingStorageBranch"), 15, "4889f0482b05c4b7520a", "4889f9", (6, 10),
    sym("UnlinkedBackingStorageReturn"),
)
UNLINKED_BACKING_ANCHORS = (
    # 03E935AF: RSI = [RDI+18h]. Null storage or a clear ownership
    # bit returns at 03E935C1. RDI still identifies the backing.
    (UNLINKED_BACKING[5] - 0x12, "488b77184885f674090fb74f10f6c1047501"),
    (UNLINKED_BACKING[5], "c3"),
    # 03E935CC: unsigned pool test, split buckets, tail jmp rax.
    (UNLINKED_BACKING[0] + 10,
     "483b05d5b7520a721ef6c1027509488b3ddfdb8f0aeb07488b3dc6db8f0a488b07488b4010ffe0"),
    # 03E935F3: decrement, return on remaining references, otherwise
    # append to the owner's +12180/12188 release list.
    (UNLINKED_BACKING[0] + 0x31,
     "8b0dabb7520a31d248f7f1488b0d93b7520a89c0488d148048c1e204488b441140ff4c112075a7"
     "4801d148c7414000000000488b908021010048890a4883c13848898880210100ff8088210100c3"),
)


def _storage_thunk(branch, entry, iats):
    elf, which, window, ptr_move, relocation, rejoin = branch
    thunk = _Thunk(entry, _pe(elf), window, iats)
    thunk.emit(ptr_move)                 # RCX = object before image() overwrites RDI
    thunk.image()
    thunk.emit("488bb42400020000")
    thunk.emit(b"\xba" + which.to_bytes(4, "little"))
    thunk.call("free")
    thunk.emit("85c0")
    thunk.rel("0f84", "stock")           # 0 = replay the console branch
    thunk.emit("83f801")
    thunk.rel("0f85", "reject")          # 2 = named refusal: focused UD2
    thunk.restore()
    thunk.resume(rejoin)                 # 1 = native object: skip both console arms
    thunk.at("stock")
    thunk.restore()
    thunk.replay(*relocation)
    return thunk.finish()


def install_color_backing_prior_storage(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    """Validate both storage cuts before appending either bridge."""
    cuts = (
        (COLOR_BACKING_PRIOR, COLOR_BACKING_ANCHORS, "color backing prior"),
        (UNLINKED_BACKING, UNLINKED_BACKING_ANCHORS, "unlinked backing"),
    )
    for branch, anchors, name in cuts:
        for elf, stock in ((branch[0], branch[2]), *anchors):
            expected = bytes.fromhex(stock)
            if read_instructions(_pe(elf), len(expected)) != expected:
                raise ValueError(f"Unexpected {name} storage bytes at ELF {elf:#010x}")
    iats = {"free": export_iat_rva(EXPORT_FREE)}
    for branch, _, _ in cuts:
        entry = scene_code_rva + len(scene_code)
        fragment = _storage_thunk(branch, entry, iats)
        app_retarget(_pe(branch[0]), branch[2], entry, b"\xe9")
        scene_code.extend(fragment)


# All five pixel planes go through the same Bink-specific CPU mapping contract.
BINK_PLANE_MAPS = (
    (sym("RetailBinkMapLumaPlane"), "e8c364e400"),
    (sym("RetailBinkMapChroma0Plane"), "e86c64e400"),
    (sym("RetailBinkMapChroma1Plane"), "e80f64e400"),
    (sym("RetailBinkMapAlphaPlane"), "e8b263e400"),
    (sym("RetailBinkMapHdrPlane"), "e85563e400"),
)

def install_prim_texfamily(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    """Append thunks after verifying each entry window against the stock bytes."""
    for elf, window in BINK_PLANE_MAPS:
        if read_instructions(_pe(elf), 5) != bytes.fromhex(window):
            raise ValueError(f"Unexpected Bink plane CPU mapper call at ELF {elf:#010x}")
    for elf, window in (NORMALIZED_ANCHORS + INITIAL_DATA_ANCHORS + WIND_VOLUME_ANCHORS + BORROWED_CFG_ANCHORS
                        + STANDALONE_ANCHORS + _DRAIN_B_RELEASE_ANCHORS + CPU_LOCK_ANCHORS
                        + tuple((c[0], c[2]) for c in CPU_LOCKS)):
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
    for elf, window in CONSOLE_STORAGE_ANCHORS + tuple((c[0], c[2]) for c in CONSOLE_STORAGE_BRANCHES):
        expected = bytes.fromhex(window)
        if read_instructions(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected release console-storage bytes at ELF {elf:#010x}")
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
    for plane, (elf, window) in enumerate(BINK_PLANE_MAPS):
        site, entry = _pe(elf), base + len(fragment)
        t = _Thunk(entry, site, window, iats)
        patches.append((site, window, entry, b"\xe8"))
        # At the five CALLs: RDI=map, RBX=movie, R14=ring set. Use the existing
        # SysV export; its fourth and fifth arguments are RCX and R8.
        t.emit("4889d94d89f0")
        t.image()
        t.emit("488bb42400020000")
        t.emit(b"\xba" + (9 + plane).to_bytes(4, "little"))
        t.call("native")
        t.emit("85c0")
        t.rel("0f84", "stock")
        t.emit("83f801")
        t.rel("0f85", "reject")
        t.restore()  # native AL from the saved frame
        t.emit("c3")
        t.at("stock")
        t.restore()
        # Tail-call stock with the original CALL's return word still on the stack.
        t.rel("e9", _pe(sym("UiTextureMapTarget")))
        fragment.extend(t.finish())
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
    # S1 1.3.5: shared console storage bridge (which 6..13 of `free`).
    for branch in CONSOLE_STORAGE_BRANCHES:
        entry = base + len(fragment)
        patches.append((_pe(branch[0]), branch[2], entry, b"\xe9"))
        fragment.extend(_storage_thunk(branch, entry, iats))
    # r225: CPU lock at the 0133E600 texture arm (which 5 of `free`, always replays stock).
    for elf, which, window, ptr_move, _ in CPU_LOCKS:
        site, entry = _pe(elf), base + len(fragment)
        thunk = _Thunk(entry, site, window, iats)
        patches.append((site, window, entry, b"\xe9"))
        thunk.emit(ptr_move)                 # RCX = r13, the selected lane
        thunk.image()
        thunk.emit("488bb42400020000")
        thunk.emit(b"\xba" + which.to_bytes(4, "little"))
        thunk.call("free")
        thunk.restore()
        thunk.replay()                       # movzx r15d,[r13+3Fh]; resume at 0133E6E8
        fragment.extend(thunk.finish())
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
