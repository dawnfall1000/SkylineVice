# chunk05: grcore context primitives (7 functions)

Structure (all offsets verified in decompile; ctx = renderer command context, thread-local fs:[-40]; DCB subobject = ctx+0x12610 (75280), the first arg of every Cb*/Dcb* call).

## Layering
- 000FC310 transient vertex allocator (primitive, 57 callers: UI/IM quads, postfx, lighting, terrain, shadow blit).
- 00129BB0 draw-state flush (primitive, ~25 callers) -> tail-jumps 002EC680 (SH bind builder) and uses 00129840 / 001299B0 (SH user-data emitters).
- 001279C0 indirect indexed draw (calls 00129BB0 only when render state is dirty, otherwise re-emits SH tables itself).
- 0012B530 mesh-batch draw pass (only caller sub_8D39F90 @08D39F90) -> 00129BB0 + DcbDrawIndex, or 001279C0.
- 001236D0 is not a flush: it is render phase job type 58 (BeginRenderPhaseJob(a1,58,1)..EndRenderPhaseJob, table ref 019167E0) with a compute dispatch (8,1,1) and a frame-epoch ReleaseMem label. Inherited name misleading.

## Context fields
- +0x20 pending dirty mask; +0x123B0 sticky mask; +74672/+74680 (0x12530/0x12538 area) re-dirty masks; +74008 submit counter word; +74112/+74120 legacy-storage free list tail/count (80-byte records, refcnt at +32, base RendererLegacyStorageBaseInput, segment size CommandSegmentSize).
- Transient vertex stream: +75048 header, +75056 capacity, +75060 u16 stride|flags, +75072 live page ptr, +75112 stride, +75116 next vertex; stream dirty = byte +74675 |= 0x20; +0x123C0 pending flag.
- DCB: +75280 start, +75288 end, +75296 cur, +75304 tail-reserve ptr, +75312/75320 overflow callback+arg (DcbOutOfSpaceCallback / CommandBufferOverflowDefaultCallback), +75328 reserved dwords, +75344 current segment record, +75352/75360 jump patch state, +75376/75384 CondExec state.
- SH shadow: DCB+0xC098 contiguous shadow (ctx+0x1E6A8), DCB+0xC118 emitted counts per stage (u32), DCB+0xC148 descriptor table slots (6185*8), DCB+0xC1A0 tail pointers per stage (ctx+0x1E7B0 area). Deferred op queue: ctx+75408.. (24-byte records), count ctx+124560.
- Dirty bit map of 00129BB0 (names inferred from the intern tables they read): see TSV.

## Console boundary seen
All AGC calls in these 7 functions are (a) leaf register/packet writers (Dcb/Cb Set*Register*, SetIndexSize, SetNumInstances, DrawIndex[Indirect], Dispatch, ReleaseMem), or (b) the DCB segment-rollover tail (NopGetSize/CondExec/Jump/JumpPatchSetTarget/CondExecPatchSetEnd/SetNop) inlined five times. None of them is an engine decision; the engine meaning is in the arguments of their callers.

## Surprises
- 001236D0 spans 0x1236D0..0x127669 (16 KB of code) as one phase; the 'ComputeDispatchStateFlush' label would mislead a native owner.
- 001279C0 duplicates a descriptor-table upload (memcpy of per-stage descriptor shadow into the DCB) before the indirect draw; 129BB0 does the same through 002EC680. These copies read console slot tables, so under a NativeEmitScope they must be skipped as well.
- 129840/1299B0 take the DCB subobject, not ctx (a1 = ctx+0x12610), contrary to some earlier descriptions.

## Open questions
- Who enumerates phase table 019167E0 and what are the other phase types (type 58 only seen here).
- Callers of 08D39F90 not walked (only the header caller list).
- Dispatch semantic of 001236D0 (effect xrefs suggest ped_standard_head_cs / smh_modify) not confirmed by call-chain.
- Bit-level semantics of the 129BB0 dirty bits beyond the register groups.
