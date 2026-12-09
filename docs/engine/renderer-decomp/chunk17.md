# chunk17 narrative (7 functions)

Layers: ctx 1 (0249FEF0), frame 1 (02083D80), pass 5 (0249A640, 024A0070, 024A0420, 0286E940, 02B90380). sdk 0, resource 0.

## Shared structure (observed)
- Engine render context (TLS): gfx ctx = fs:[0]-0x28 ; ACB ctx = fs:[0]-0x3F0. Inside ctx: ACB (CB struct) at +0x121B0 (74160), DCB at +0x12610 (75280), compute-enable byte at +0x1E240, ACB command window pointer at +0x12158/+74008, pending-deferred-ops count +123440 (ACB) / +124560 (DCB, records 24B at +75408).
- ACB gate (repeated verbatim 8+ times): byte_C08BB1E[HIDWORD(qword_E6B6FE8)]==1 && ((fs:-240 & 6) ? dword_BF6DD24&2 : (dword_BF6DD20&2 && RendererPostDeviceFlag)). True -> async-compute path on the ACB; false -> same work on gfx ctx DCB (inline compute).
- Frame-epoch label: CbReleaseMem(cb,40,0,1,0,addr=[job+0x50],1,RendererFrameEpoch(E7BB964),...) after a phase job; consumer is AcbWaitRegMem(cb,0,5,0,[job+0x50],epoch,0xFFFFFFFF,400) (>= epoch). Job record: +0x20 state (1 released, 2 waited), +0x30 owner ptr, +0x38/+0x40 link, +0x50 label addr, +0x158/+0x188 range, ctx lists +0x48C60 (waited) / +0x48C68 (released).
- Job lambda/closure records on stack: {ptr, sub_xxx, sub_836050, NullVirtual_ret}x2 passed to sub_21C310/sub_265D70 (command-range switch with copy/destroy thunks).

## Producer chain for scheduled compute
sub_14A7D20(phase, idx) is jumped to by phase Slot16 methods (ShadowMapRenderPhase_Slot16@014A7C50, TopDownCascadeRenderPhase_Slot16@014A7CE0, BillboardDepthRenderPhase_Slot16@014A7D10, ColorPickerRenderPhase_Slot16@014BEB90, 014A7CF0, 014A7D00, 064797F0). It enqueues RunScheduledComputeItemJob(@024A0070, a1=phase) on RenderJobQueue (job ring +0x50, count at +0x458). RunScheduledComputeItemJob calls BuildScheduledComputeItemBatches(owner=[a1+1888], worker=[a1+8]) with vtable slots +152/+160 around it.
BuildScheduledComputeItemBatches: batch descriptor [owner+344] is the same one decoded by sv-frame/startup_acb_stream.rs (desc+4 pipeline, +8 active, +0x30/0x38 base V#, +0x40 record count, +0x50/+0x60 dword array, +0x58 indirect triplet). ACB path calls 0634E710 (hooked); inline path calls 0634F130 + RecordScheduledItemComputeDispatch 00920B80 (patched). Its two direct sceAgcCbDispatch calls are on the ACB for the single-group init dispatches (groups = ceil(count/64)) and are NOT hooked.

## Water phase
RenderPhaseType17_ExecuteJob is a normal pass: BeginRenderPhaseJob(17), SwitchRetailLegacyCommandRange(ctx,4), ShallowWaterV39V44DrawPass, camera/target selects, foam effect B3EDC58 drawn with RendererDrawAuto(…,3,…), EndRenderPhaseJob. Its only AGC imports are the epoch wait/label; everything else is below the ctx primitive level. Entry from RenderPhaseType17_BuildDrawList@01916F30 (lea 01916FC0).

## PSR ray-tracing recorders (0286E940, 02B90380)
Both operate on the ACB embedded in ctx (rdi = ctx+0x121B0) via vtable slots of RetailGfxContextWrapperVtable: slot 93 (+0x2E8) RecordPsrComputeContextBuildBatch@0286E8C0 (optionally AcbWaitIdleAndInvalidateCaches(ACB,19) when RetailFxdbExtendedStageGate==1) and slot 95 (+0x2F8) FinalizePsrComputeContextHeaders@02B90360. No direct callers (indirect through vtable) so their engine-side callers were not resolved here (RT module walk). RecordPsrAcbBuildAndRefitBatch: a2 build-desc ptr array (count a5), a3 per-desc result ptr array, a4 aux, a6 scratch base; builds 56B working records, groups by kind ([desc+0x24]-2: three classic top-level kinds handled by BuildPsrClassicTopLevel with g_psrCpuWorkArena, bottom-levels by RecordPsrAcbBottomLevelBuild), then compute with registered shader ids 313 and 327 and PsrRegisteredShaderObjects[]. Output is console-format AS data: no PC meaning; replace the whole recorder with native Vulkan AS builds at the vtable-slot wrappers.

## Coverage
Patched: sync sites only (AcbWaitRegMem 0249A9C1, 024A01BA; 12 sites in 0286E940, 30 in 02B90380 = EventWrite/AcquireMem/DispatchIndirect twins), the ACB encoder 0634E710 and 00920B80. CbReleaseMem (4 sites: 02083D80, 0249A640, 0249FF86, 024A03xx) not in cutcensus. CbSetShRegisters*/CbDispatch inside PSR are unpatched, so with a console-less ctx the PSR recorders emit into whatever ACB buffer exists.

## Open questions
- Callers of vtable slots 93/95 (RT build seam); whether slot 68/69 AcbIf_ReleaseFrameEpochLabel is reached via RenderPhase ACB interface only.
- Exact semantic of ACB gate variable E6B6FE8/C08BB1E (per-thread context-kind table?) not decoded.
- 02083D80 (SchedulerRegistryLoop view 68/70/78/80) legacy else-branch (sub_123540/sub_8541D90) not walked.
- Shader ids 313/327 effect identity unverified.
