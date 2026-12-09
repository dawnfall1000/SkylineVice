# chunk13 notes (4 functions; all ACB/DCB compute-dispatch plumbing)

## Structure
- Renderer context (ctx, `_RDI`/a1 in these functions) fields verified in decompiles:
  - +0x10 current compute pipeline record; +0x20 pending dirty mask (bit 0x20000 = pipeline just changed, 0x700000F0FF = all user-data groups, 0x30000000000 = needs pre-dispatch callback)
  - +0x121A0 optional pre-dispatch callback (+0x121A8 arg); refcount `*(ctx+0x12118)` bracketed with +/-0x4000000 around it
  - ACB cursor block at +0x121B0 (=74160): begin, cursor +74176, end +74184, +74192 AcbOutOfSpaceCallback, +74208 reserved dwords, +74224 segment, +74256/74264 CondExec guard/packet
  - DCB cursor block at +0x12610 (=75280); recording-enabled flag: ctx+0x1E640 bit0 (DCB) / ctx+0x1E240 bit0 (ACB)
  - +0x1E2C8.. per-slot dirty-min counters; descriptor shadow tables at +123464/+123872/+59264/+25088; pointer tables for slot ids at +123640
- Pipeline record: +208..232 per-stage shader/resource ptrs, bytes +240..243 slot ids, +244 ownership byte, +264 SH range table ([+2] flags bit0 ranged / bit1 64-bit, [+3] count, [+8] base SH reg, [+12..] slot ids).
- ACB interface wrapper = RetailGfxContextWrapper vtable 0A3DC2C8 (a1[0]=vptr, a1[1]=ctx). Observed slots: +104 SetRendererComputeStageAndUpdateDirtyGroups, +120 AcbIf_SetShUserDataDwordPair, +280 AcbIf_PublishTransientBufferView / ..ConstantRecord (+0xB8 slot 23 is the ConstantRecord twin), +368 AcbIf_DispatchIndirect@08550420 (slot 46).
- B724D0 and B7DE20 are compiler-inlined copies of those vtable methods: the code compares the slot to the known method address (`if (slot == AcbIf_DispatchIndirect)`) and inlines the body, else calls through the vtable. So the same console operation exists in three places (vtable slot method + inlined copies); native coverage must handle both or hook above.
- B76890 is the ACB analogue of sub_2E08E0 (DCB flush). Both only run dirty-state flush before a dispatch.

## Surprising / notes
- The big functions are mostly segment-rollover plumbing (CbNopGetSize/AcbCondExec/AcbJump/JumpPatchSetTarget/AsyncCondExecPatchSetEnd/SetNop, RolloverRendererCommandContext) repeated per publish; none of it has a Vulkan meaning.
- B7DE20 contains null-checked profiler/marker hook calls (qword_A3E9C98/CC0/CD0/CD8/D68, thread-local fs:-324/-1016/-40/-1008) interleaved everywhere (decompiler shows `sub_0`).
- 00923CB0: 112 direct callers (primitive); callers: MainViewRenderPhase_ExecuteJob@0369E590 x19, sub_631A4D0 x11, sub_1367FE0 x6, sub_631E720 x5, SrTrace/SrPostTrace x5 each, SrPrepass x4, SrDenoise x4, sub_31D86A0 x4, RenderProjDecalVbuffer x4, others <=3.
- ACB sites in these functions are already byte-patched (attach_ps5_acb_sites.py) but replay stock until `acb_native()`; K_ACB_DISPATCH_RAW currently `refuse_raw("AcbDispatchIndirect")` (startup_sync_acb.rs:141), so B734F1/B8023B are refusals not native dispatches.
- DcbDispatchIndirectWithStateFlush has NO patch: any title path reaching a DCB indirect dispatch hits the raw AGC import with a non-initialised console context.

## Open
- a3 of 00923CB0 (passed straight to DcbDispatchIndirect): modifier/initiator, meaning unverified.
- Meaning of the 48-byte records published by B724D0 (inferred buffer views) and of a3 in sub_B724D0 (15x32B state frames) unverified.
- Callee names for sub_B77B70, B6B620, B6AA30, 930790, 8D22890/8D229B0/8D22AD0, 820A310, 820AE20, B85860 not resolved (not in the name list).
- 08210420 purpose (ptx_prerender phase) inferred from g_PtxPrerenderEffect use only.
