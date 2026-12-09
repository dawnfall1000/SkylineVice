# top-ui-present: render.ui + render.present (read-only static walk)

Scope reality: module ranges for render.ui are ~25 scattered blocks (Scaleform AS3 VM etc., mostly CPU). Only 17 of the 217 AGC-touching functions sit in my modules. I walked the engine-facing spine and left the CPU Scaleform VM alone. 34 rows in top-ui-present.tsv. Row ends marked `?` were not verified.

## Present chain (observed in decompiles)
- Frame end: `FinishRetailRegularFrameAndRunCpuTail 01A1E520` (@01A1E599) / `RunRetailSchedulerFrameCallbackFirst 06F64750` (@06F65253) / `Third 06F705E0` (@06F70B41) -> `FinishRetailFrameEnd 01A1D7F0` -> tail `jmp` (01A1DD47) -> `FinalizeRetailPrimaryOutputFrame 08521F70`.
- `FrameMarkerWorkerThreadEntry 08BD10E0` has an alternate branch (sema poll success) that runs two raw `BeginRendererFrameRecording 019889D0` / `Finalize` pairs (08BD3759/5E, 08BD3763/68), bypassing the regular hook. No cutcensus or Rust owner for it; liveness on PC unknown.
- Finalize: ApplyRendererBackingOperation(output color target = RendererOutputColorTargetArray[RendererSelectedOutputIndex]+8, 0xFFFFFFFFFFFF, 150) -> sort+process deferred ops ctx+0x12408 (24-byte records grouped by bits 30+) -> `sceAgcDcbSetFlip(VideoOutHandle, outIndex, flipMode, pacingToken)` (secondary output: mode 8 on secondary, 9 on primary) -> RecordPacingTimestampRelease -> close DCB span ring and `SubmitRendererCommandSpan(ctx+74096)` -> flip-rate change arm (sceVideoOutSetFlipRate; sv-frame startup_frame_pacing.rs cites 0852221C..0852235A) -> sceAgcSuspendPoint -> render-config pending->shared cache promotion (native: abi/startup_frame_end_deferred.rs) -> clzero cache lines.
- Other VideoOut users: `BuildAndRegisterOutputSlotBanks 0851DEB0` (RegisterBuffers2/attributes; callers 08517CA0, 044A2E60), `RecreateRetailDisplayOutputSlotBanks 044A2E60` (blank flip SubmitFlip(-1), unregister, rebuild; only data-ref callers), `PopulateDisplayCapabilities 0417C020` (probe port), `VideoOutLatencyPredicate 0411B0F0` (pacing wait, mode 2 uses VideoOutLatency API), `RunRetailFlipEventPacingThread 0851E1F0` (instrumentation only), `StopAndReleaseLegacyAgcOutputs 08532030` (shutdown).
- Pacing/instrumentation (0411B0F0, 08521C10, 0851E1F0, GPU timestamp labels in 01A1D7F0) is gated by `RendererFrameInstrumentationEnable`/token != -1 and has no visual effect. Frame GPU-time floats go to RendererInitialFrameSetupObject+0x38/+0x3C.
- Native today: regular finish+present (`skylinevice_finish_and_present_regular_frame`, abi/startup_regular_finish_facade.rs; sv-frame startup_regular_finish.rs; startup_frame_output.rs swapchain; cutcensus 01A1E551/01A1E599/06F70B41 ud2). 06F65253 (First callback) has no cutcensus row: verify.

## UI chain (from knowledge doc + code, static)
RenderRetailRegularCallback 0113C130 -> RenderRetailRegularUiPass 0113D118 -> RenderRetailOrderedUiOrMovie 031B6BA0 -> DrawOrderedUiRecordBanks 018E4600 (two priority passes, HDR composite 018E4F80 between) -> 018E48C0 -> SubmitRetailUiMovieCaptureToRenderer 018E4A50 -> RenderRetailTypeOneUiViewportContent 00512B40 (BeginDisplay 00514670, default target 0050E380/0050E700, ring 00513D50 or flush 005126D0, EndScene 00511EA0) -> DrawRetailUiPreparedPrimitiveBatches 01A1FFA0.
- 01A1FFA0 is the single UI draw primitive: HAL vslot +0x198, 7 direct callers (005128DD, 00513FC3, 01A1FE91, 08ED782A, 08ED79D1, 08ED7CE3, 08EF6EFE). Its only AGC import is 2x `CbSetShRegisterRangeDirect` (SH user-data range from pass tables +0x168/+0x178, decompile lines ~1668/1687); the rest (RendererDrawIndexed 0008DF30 @01A21276, PublishTransientShaderConstantRecord 00090520, RolloverRendererCommandContext) are grcore ctx primitives owned by bottom-up agents.
- Material chain: selector 0x1005/0x100D/0x100E -> g_uiMaterialEffectIndex 09EBBF90 -> g_uiMaterialTechniqueKeys 09EB9368 -> `scaleform_shaders_base`(row0)/`base2`(row2) technique 32/24/32, VS 0-54/0-102/0-106, PS 1-119/1-119/1-127 (knowledge doc, stock capture).
- The console half is `[HAL+0x9BA0]`/`[HAL+0x9EF8]` (copied from params+0x38 in 02F37A2D; re-published from TLS fs:-0x28 per movie submit at 018E4AAD/4B21/4B28). The CPU HAL state (state-id tables HAL+0x9F02/9F54/9F68, uniform block HAL+0x12B0, mesh cache HAL+0x9BA8) is engine meaning and stays stock.
- Native owners present in tree (grep of addresses): ui/startup_sf_hal_init.rs (InitHAL without console ctx), startup_sf_hal_draw.rs (ops 0..6 of 01A1FFA0), startup_sf_child_begin/viewport/material, startup_sf_default_target, startup_sf_surface_fill, startup_sf_end_flush, startup_sf_publish, startup_sf_null_texture, startup_ui_cache_mirror (mesh pages), startup_ui_texture/raw_image (texture lifecycle, 01A1AFD0 path), startup_ui_composite/regular_ui (composite 0113D213 via 02F5F0C0), Bink: startup_bink_ui_frame.rs (081A8A40), startup_bink_draw.rs, startup_bink_frames.rs, sv-prim startup_bink_planes.rs.

## Gaps / not covered (no cutcensus row, no Rust hit)
1. Callers of 01A1FFA0 other than 005128DD: only 005128DD has a cutcensus row; 00513FC3 is referenced in Rust (startup_sf_child_material); 08ED782A/08ED79D1/08ED7CE3/08EF6EFE (ReplayRetailOrderedRingItemChildren, DrawRetailOrderedRingPrimitiveItem, DrainRetailScaleformNestedRingItems, sub_8EF6EB0) show no coverage in cutcensus or grep: unknown whether they run on the menu path (stock observed 13 draws all via 0051544F/005164CB chain).
2. 01A1FDF0 complex-emit filter push/pop (02588A20/01A1DD50) read [HAL+0x9BA0]; stock menu kinds 4/9 skip them. Cut rows exist at 01A1FF3C/01A1FF60.
3. 06F65253 (First scheduler callback FinishRetailFrameEnd call) and 08BD375E/68 marker worker: coverage unverified.
4. `02BB3BA0 ProcessRetailDecorationSceneLists` (rmap module render.scene; AGC: 1x CbReleaseMem label write) is called from the regular callback and has only a prologue ud2 row: owner of its console half unknown.
5. 044A2E60 display reconfigure: rare; no owner.

## Surprises
- `VideoOutLatencyPredicate 0411B0F0` is a wait routine, not a predicate (name is misleading; inference).
- `FinishRetailFrameEnd` writes a GPU timestamp (DcbEventWrite 57 / CbReleaseMem 40) into the label bank when label slot bytes are set; GPU ms is stored but only feeds smoothed pacing floats E3F1F64/68/6C.
- The IDA name `RunSchedulerFrameCleanupTarget 01A1E5E0` is Scaleform HAL EndFrame (vslot 13, vtables 0A3E60E0/64A0/6860).
- vtable dump via v: shows relocation-only (zero) slots in .data.rel.ro (qpool v: reads file bytes; slot targets must come from RELA). HAL slot indexes in this note come from rmap sweep evidence, not from v:.

## Open questions
- Is the `FrameMarkerWorkerThreadEntry` alternate branch live on PC?
- Does any other regular-frame stage call `sceAgcDcbSetFlip` besides 08521F70 (callers list says only the two)? Unverified beyond the xref list.
- Bink direct arm (052113E6..05211574) vs offscreen arm (02D20AC0): which is taken for the intro movie?
- Which HAL vslot indices are actually used by the 7 callers (nested ring items 08ED77xx are only inferred).
