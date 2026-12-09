# chunk06 narrative (4 functions: 2 ctx primitives, 1 ctx state applier, 1 pass)

## Console DCB writer layout (verified from 001399A0 / 0013AA30)
Console ctx (fs:[0]-0x28) contains the DCB sub-object at +75280 (0x12610):
+0 segStart, +8 segEnd, +16 write-begin cursor, +24 top-down *reserve* cursor, +32 (0x12630) overflow callback = DcbOutOfSpaceCallback, +40 callback arg (ctx), +48 dword reserved-for-jump, +72 jump-record fallback {addr,dwords}, +80 last jump packet, +88 flag byte, +96 CondExec predicate addr, +104 CondExec packet.
Related: ctx+74008 submission credit word (byte0 produced, byte1 limit, bit25 flag; waits on RendererWorkerSemaphoreHandles[tid] and RetiredConsoleSubmissionAccounting@0E6B6668), ctx+74104/+74112 segment in-use / release list tails, +74120 count, +75344 current segment record.
Segment records are 80 bytes at RendererLegacyStorageBase+1*... indexed by (addr-base)/CommandSegmentSize*80: +0/+8 list links, +16 base, +24 stamp (-1 free,-2 in use, else retire stamp tested by IsRendererStampComplete), +32 refcount, +64 owner ctx. Free list head CommandSegmentFreeListHead under CommandSegmentPoolLock.
Reserve idiom (inlined everywhere): p=(ctx[75304]-size)&~0xF; if p < ctx[75296]+4*ctx[75328] fall into rollover; else ctx[75304]=p. This is NOT an AGC packet: it allocates *legacy command records* (CPU-readable engine records, e.g. 48 B/8 B/12 B) from the top of the DCB segment, registers them per slot (ctx+8*id+21824 ptr table, ctx+64*id+29632 record headers, ctx+8*id+56000 previous record, refcount decrement releases the segment) and sets ctx+32 dirty bits (4096<<(id&3)). id = (word>>2), low 2 bits = bank. These records are consumed later by the flush (FlushRetailPendingDrawState & friends), i.e. the console-facing translation happens at the flush, not here.

## Findings
- DcbOutOfSpaceCallback (115 data refs = every pass that installs it; 19 direct callers) and RolloverDcbCommandSegment (sole caller RecordDoubleBufferedAggregateComputeBatch@01319F00) are the same sequence. Both are pure console command-buffer management with zero engine meaning; they must never run natively (a native recorder has no segment overflow). Do not hook per caller.
- sub_147360 (inlined rollover x2 + RolloverRendererCommandContext@011F7180 for release thresholds) has engine meaning: state-set object a1 + slot a4. It is an applier, called only from sub_2605850 (02605CF2) and sub_5C4D420 (05C4DE3F), neither among the 217. Row layout at a1[+1472]+slot*128: +48/+56/+64 tagged (bit63) handles (resolved through qword_E76F230 16-byte entries: +6 idx, +12 count, +14 gen) -> descriptor index (obj+40)->+24 minus ConsoleDescriptorHeapBase_T32 >>5; fallback RetailBlackArray6DefaultViewIndex. +8 handle (bit63) -> object->+40 pointer compared/stored in ctx+8*id+64.
- 0014D220 is a pass: RenderPhaseType40_ExecuteJob@01202680 (registered 01911B10) calls it after SwitchRetailLegacyCommandRange(60), BindRetailRotatingFrameConstantRows_1208090, BindRenderPhaseDefaultState. Effect global D42B030 (weatherparticle) per rmap; 7 RecordScheduledItemComputeDispatch + 2 DcbDispatchIndirectWithStateFlush + inlined flush. The inlined tail is the only place where AGC imports are called directly (SetShRegistersIndirect 00150D74, CbDispatch 001524F9), so a PLT-site patch there is needed, or hook RenderPhaseType40_ExecuteJob.
- sub_0 calls gated by qword_A3E9CC0/A3E9CD0/A3E9D68/A3E9DC0 are instrumentation (null target) -- ignore.

## Surprising
- None of the four is patched/covered (cutcensus and crates have no references).
- The dispatch-state dirty masks: 0x20000 = pipeline changed (re-issue SetShRegistersIndirect), 0x700002F0FF = all sh-user-data/binding groups, 0x8088 = descriptor-set change; ctx+16 holds current state, ctx+32 dirty.

## Open questions
- Names of record ids word_BF6DD30/B3F5C58/C02EFB0/C036AD8/CDA3F4E (which draw state each represents) -- need chunk of consumers (FlushRetailPendingDrawState chunk).
- Exact sub-pass identity of the 7 weather-particle dispatches (group counts v844, 4096, 1) not resolved.
- sub_2605850 / sub_5C4D420 identity (drawable state appliers) not analysed (out of chunk).
