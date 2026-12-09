# chunk00 narrative (4 functions)

Scope: InitAgcToolkitProgramBank@00001340, EmitRetailDrawIndirectStateFlush_115B0, _14620, DrawRetailDirectIndexAuto@0001F280. Read-only; decompiles from fn/*.c plus qpool decompiles of sub_2E0580/300380/1AD5D0/650A540/2FBA00 (out/c00_q1.txt).

## Key structural finding: three clones of one inlined state flush
115B0, 14620, 1F280 are ~2430-line clones of the same body: (1) merge ctx+0x20 pending dirty into ctx+0x123B0; (2) if dirty & 0x30000000000 call ctx callback ctx[9268] (refcount-held on ctx[9251]); (3) if dirty & 0xFFFFFF8FFFFF0F00 call FlushRetailPendingDrawState@00129BB0 (other chunk); (4) else an INLINED fast path (the low-bit subset) that rebuilds per-stage descriptor/user-data tables; (5) tail: draw. They differ ONLY in the tail:
- 115B0(ctx, rec, off): ctx+74020=1 set by callers; SetBaseIndirectArgs(dcb,0,*(rec+24)); if (ctx+0x49098 & 0xE0000000) DrawIndirect(dcb, off); ctx+0x4905C=0 (invalidates cached NumInstances). All 16 observed callers pass rec=RetailMeshletTessellationIndirect4Root, off=32*index.
- 14620(ctx, va): SetBaseIndirectArgs(dcb,0,va); DrawIndirect(dcb,0). va = base+16*index computed by callers.
- 1F280(ctx, n): if ctx+0x4905C != 1 {=1; SetNumInstances(dcb,1)}; if draw-enable DrawIndexAuto(dcb,n).
dcb = ctx+0x24B10 (ctx[9410]); ctx+0x24A?: DCB state ptr ctx[9251] (=ctx+74008).

## Inlined fast path (the actual 'descriptor table build'), layout recovered
ctx[9275] (= ctx+74200) is the bound program-set:
- +0x50..0x53 : per-stage (4 stages) SH user-data slot id byte, 255 = stage unused. Dirty test per stage: (dirty>>stage)&0x1011.
- +0x58/+0x59, +0x5A/+0x5B : (first slot, count) of two ranges of 8-byte pointer slots at ctx[15581+] (legacy storage refs).
- +0x158 (v21[43]) and +0x160 (v21[44]): SH register blocks: +2 flags (bit0 'reg list direct', bit1 qword entries), +3 count, +8 first register, +12.. u32 entries (bits>>6 & 0x7FFF index, &0x3F offset into ctx[15595+]) -> CbSetShRegisterRangeDirect.
- +0x30+8*stage : pointer to per-stage layout record: +8 u16 = bytes of table, +10 nA 16B descriptors from ctx[8+slot] table (V# buffer/16B), +11 nB 32B descriptors same table (T#), +12 nC 16B and +13 nD 32B from ctx[1848+slot], +15 nE 8-byte entries from ctx[2728+slot] (fallback NullResourceFallbackBacking), entries at +24 as u32 [low 11 bits = source slot, high 10 bits = destination qword offset].
- Destination table is allocated from the DCB tail (ctx[9413] decremented, 8-/16-byte aligned); when a slot's per-slot dirty u16 (ctx+0x6200 / +0x7080 arrays) is set, the source descriptor is memcpy'd into a fresh storage block and referenced (entry+24 -> descriptor words). The table pointer is stored to ctx[15573+(slot>>1)] and published with CbSetShRegisterRangeDirect (regs 258/130 etc).
- Every refcount decrement pattern '80*((p-RendererLegacyStorageBaseInput)/CommandSegmentSize)+... -- == 1 then free-list push' is legacy command-segment storage retire (ctx[9264] free list).
- When the tail runs out of room: inlined DcbOutOfSpaceCallback body (CondExecPatchSetEnd or SetNop, DcbJump, JumpPatchSetTarget, wait RetiredConsoleSubmissionAccounting / semaphore, pull a segment from CommandSegmentFreeList, re-arm CondExec). This is pure console DCB management; it must not run natively.
So all three functions' bodies are console half (descriptor words -> user-data tables in a DCB), with engine meaning only in: bound program-set, descriptor slot tables, the args record and counts.

## Callers / engine meaning
- 115B0 is the meshlet indirect draw: callers (9B250, 2E2040, 301320, sub_2E0580 loop, sub_300380) all pass global RetailMeshletTessellationIndirect4Root with 32*index stride; sub_2E0580 first uploads 4 constant words ((6*k)|(j<<21)) with sub_920E20 and sets ctx+74020. Meshlet naming is inferred from the global's name and sibling DrawIndexAuto(ceil(n/32)).
- 1F280 count = ((hdr+8 & 0x7FFF)+31)>>5 in 2E2040/301320/2FBA00: 32-wide groups => group-count draw (inferred mesh-task style).
- sub_2FBA00 (inferred tier dispatcher, a1 = meshlet batch header): ctx+75219>=0xC -> sub_2E0580 (indirect loop through 115B0); else if *(oword*)(ctx[74200]+32)==0 -> sub_300380; else DrawRetailDirectIndexAuto(ceil(n/32)).
- 14620 callers: DrawRetailBillboardIndirectByItemMode@0650A540 (2 sites) and sub_1AD5D0 (1 site; also calls 1F280 at 001ADE24). 14620's a2 is a computed guest VA, 16B stride.
- 1340: called lazily before toolkit consumers (9 sites in ProcessDeferredRendererOperations@000227E0, MaterializeColorTargetClear, PrepareSelectedRenderTargets depth arm 01989CDA, DrawAgcToolkitPrimitivePass); 62 programs (names in chunk00.tsv). Not a draw/dispatch itself.

## Coverage today
- Only prologue cut in cutcensus for this chunk: 0001F280 (menu emitters DIRECT_AUTO -> sv-prim startup_reader_draws.rs direct_auto_entry).
- Reader chokes patch descriptor reads INSIDE 115B0 (11AB8, 12000...) and 14620 (14B17, 15060...); symbol f_table_slot_descriptor_read_00012114 / _00015164 / _00020104 label the stock continuation. The draw tail (SetBaseIndirectArgs/DrawIndirect) and the table build/rollover are NOT lowered: native-stage indirect draws would currently fall into console code.
- 1340: only the depth arm 01989CBF is cut (resumes at 01989EDA) so 01989CDA never runs for native depth; the other 8 callers are unpatched.

## Surprises / opens
- Hex-Rays shows '(unsigned __int8)&AgcToolkitComputeGpuCode00' guards: decompiler artefact of a null-address check; not verified. Error constant returned 2322333698 = 0x8A6C0002 (observed) when the check trips.
- 115B0 and 14620 differ in how a2 is interpreted (record+24 vs raw VA): the native owner must take both.
- Open: exact format of RetailMeshletTessellationIndirect4Root's +24 buffer (arg layout 32B stride: DrawIndirect args vs mesh-task args) not verified; whether DrawIndirect(off) uses 16 or 32 bytes of the entry; semantics of ctx[9268] callback (dirty 0x30000000000); register ids 258/130 (SH user-data base for which stage) not mapped.
- Open: ctx+0x49098 & 0xE0000000 draw-enable gate semantics are shared with GateImmediateGraphicsDraw (74C00 area) - same gate.
