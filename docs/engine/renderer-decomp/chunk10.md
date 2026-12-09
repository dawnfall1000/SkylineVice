# chunk10 narrative (grcore.context mesh/visibility draw + effect bind + batch close)

Functions: 2EBB00, 2F0E30, 2F7270, 2F9C70, 2FBCF0, 2FC2C0, 2FE400. Decompiles in target/rdecomp/fn.

## Structure
- Draw record family (shared by 2FE400 and 2F9C70, which are near-copies; 2F9C70 = phase fixed 0, RendererDrawIndexed/sub_2FBA00(rec+64,0)):
  +8 vertex block (+24 address, +8 stride, +12 u16 &0xFFF count), +16 index source (+8 index count), +32 shader-binding record (+8 slot list ptr, +280 slot bitmask table), +56 visibility geometry set, +64 indirect params ({+0 -> +40 buffer ptr, +8 &0x7FFF count}).
  Geometry set is found by hashing rec+56 (swiss-table, 784-byte groups of 16x48B) in a TLS-published table (fs:-0xA88.. = ctx -2680) when byte_E383C98==1; per sub-mesh index u16 -> 32-byte array at set+16.
- Per-thread visibility mode table E3D1D30[fs:-0x144 thread id] (initial all 0xFF; Rust startup_visibility_buffer.rs resets it to 0 via symbol VisibilityBufferResetTable1; written by SelectRetailVisibilityBufferTechnique 0411BC30; also set by BeginRetailVisibilityPhaseOne/Two 06339580/011FE0F0 which take its address):
  0 = direct draw (EmitRetailInstancedIndexedDraw / DrawRetailDirectIndexAuto / RendererDrawIndexed),
  1 = legacy compute emulation of visibility buffer: WriteComputeScalarArguments {ordinal, lane(AB1FA10[thread]), count&0x7FFF, 46} + RecordScheduledItemComputeDispatch(ceil(count/64),1,1) on effect RetailVisibilityBufferLegacyEffect E3D1D40 (technique via E3D1D48),
  2 = indirect: SetBaseIndirectArgs(ctx+75280, 0, roots[lane][+24]) then DrawIndirect(ctx+75280, 32*ordinal); roots = g_RetailVisibilityIndirectRootsByLane E3D1E10; ordinal = per-thread counter g_RetailVisibilityDrawOrdinalByThread E3D1D20 (post-incremented here).
  RetailVisibilityDrawStep 2FBCF0 returns (mode != 0): mode 0 -> false -> caller draws directly. NOTE initial -1 would return true and skip the draw: only safe because Rust zeroes the table.
- Every console-facing AGC call here sits behind modes 1/2 or the SH user-data write; mode 0 is the only path expected on PC.
- User-data convention (2EBB00, inlined in 2FC2C0, 2F0E30): shadow array ctx+124584 (dwords) + dirty-min tracking at ctx+0x1E728/+0x1E72C/+124744; a slot value = 32-bit offset of the effect param block from RendererLegacyStorageBaseInput (per-effect record a1[6] +16*idx = {addr, epoch}); then CbSetShRegisterRangeDirect(ctx+75280, base = pipeline[+360 or +376].(+6 reg-byte,+8 dword) + slot, &shadow[slot], n). ctx+75280 is the DCB; pipeline[+360]/[+376] are two stage register-base descriptors (two stages, probably VS/PS or CS/other: unresolved).
- Effect instance (2EBB00 a1): a1[0]=effect def with per-thread technique selector dwords at +0xC68 (bits 15..23 = base technique), 24-byte state records +0xC70, pipeline ptr array +0xC78; a1[1] constant-block sources, a1[2] resource handles (negative handle = registry-indexed via qword_E76F230), a1[6] param-block records. State record bits (byte +10: &1 -> +6 byte, &2 -> +7 + 4*(&0x40), &8 -> +9, &4 -> +8 + 2*(&0xFFFFFF80)) select dirty-checked fixed-function state (ctx+74268, +74280, +74264, 1221E): context state diffed against shadow (+74380/+74382/+0x12288 = last-submitted) setting dirty bits 19/20/25 of ctx+74672.
- ctx dirty masks: ctx+32 (pending-set bits), ctx+74672 (diff bits), ctx+74680; flush via FlushRetailPendingDrawState(mask>0xFFFFFF8FFFFF0F00) else sub_2EC680. Bit 0x300000000000000 on pipeline[+56] tested before draw (INT 41h trap arms in decompile are Hex-Rays artefacts, not real traps).
- 2FC2C0: render list draw. list-variant a3 (<=3 else 0) from *(a1+8)+80+8*v; instance array at a1+336 count a1+352 bound as 128-byte-per-instance buffer in slot word_E383E9E (V# written as {addr lo, hi|0x1FFFFFD+3, count&0x1FFFFFF, 0x5204}); entries iterate pass mask; per-effect-instance bind then ProcessRetailMeshVisibilityIndirectByPhase for each record. Its direct parent sub_63BFBD0 is a virtual 'phase job' (vtable slot at 0EF2B6F0; calls PrepareDrawableRelatedRenderThreadState, TAA-dependent pass selection via RetailTaaEnabled / g_TemporalAAEffect, UpdateDrawableRenderThreadState).
- 2F0E30 is a vtable method (slot at 0F3EC358, class before RendererOuterOwnerVtable 0F3EC378). It uses globals D069C00/D069C08 = Row189VisibilityAttachmentCell/Row189VfxVbufferViewCell and counters ymmword_D069C40[5],[6]; pass classes {35,83,65..82} vs others pick which counter gives the element ordinal; ordinal must be < capacity at view+8 (buffer capacity 0x1000 per startup_row189_vfx_vbuffer.rs). Draws via RendererDrawAuto(count) where count = 3*(tri field of a3[8]) or *(a3[2]+8).
- 2F7270: TLS shared-batch close. Gate is TLS flags at fs:-0x1190 (&0x18==8) plus pending-release threshold; otherwise LABEL_273 exits without touching AGC. Details: sorts/groups deferred ops (24-byte records, key>>30) -> ProcessDeferredRendererOperations; writes end-of-pipe label (CbReleaseMem 40,782..., g_gpuLabelBase), DcbJump to next ring segment (DcbRewindPacketSize/DcbJumpPacketSize/DcbQueueEndOfPipeActionSize), JumpPatchSetTarget_0300 on previous jump, SubmitRendererCommandSpan, semaphore/stamp waits, AcquireDcbCommandSegment/AcquireAcbCommandSegment, then re-arms Dcb/AcbCondExec.

## Surprising / open
- 2F0E30 and sub_63BFBD0 have no static caller (vtable-only); owner class and call sites unresolved.
- Thunk sub_5C84440 does sub_920E20(ctx,&fs:-0x126C,1,0) (slot update, likely 'current effect' id) before jumping into 2F9C70; sub_920E20 not analysed.
- Mode -1 state (table initial value) returns true from 2FBCF0 and silently skips draws; relies on Rust reset.
- Two stage register bases pipeline[+360]/[+376]: stage identity unresolved.
- 'INT 41h' fragments in 2FBCF0/2FE400 are decompiler artefacts of a ud2/trap arm after the 0x300000000000000 pipeline-flag test: that arm triggers when pipeline[+56]&0x300000000000000!=0x300000000000000 (unbound/unready pipeline). Not analysed further.
- sub_2FBB60 (fallback pipeline getter, 2FE400 l.1039) and sub_2E0100/2E0200 (builds cached fallback pipeline E383ED0 when qword_A3E9CC0 set) not analysed.
- Not verified: that the TLS shared-batch flag (fs:-0x1190) is never set on PC.

## Native owners needed
1. Mesh-draw owner at the draw-record level (2FE400/2F9C70 shared): bind VB/IB/pipeline, draw/instanced draw (mode 0). Modes 1/2 only if Rust stops forcing mode 0.
2. VFX vbuffer draw owner (2F0E30) for row 189.
3. Effect-technique bind owner (user-data word = param-block offset) at CbSetShRegisterRangeDirect level; plus instance-array storage-buffer bind (2FC2C0).
4. Native flush/segment owner replacing 2F7270.
