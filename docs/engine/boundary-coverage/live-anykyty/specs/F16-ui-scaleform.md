# F16-ui-scaleform: producer family spec (static map)

Binary id `8864ed04…679a`. Decompiles: `target/zword/ps5-retail/<VA>.c`, produced with the Zword CLI `tools/zword/retail.py decompile`. The Zword MCP tools were not exposed to this worker, so the CLI fallback was used. Wave-1 rows: `docs/engine/boundary-coverage/live-anykyty/backwalk/live-backwalk.tsv` (L37..L39 rows) and `live-edges.tsv`.
Status labels: **V** = read in the Zword decompile this session. **L** = wave-1 lead only, not re-verified. Runtime-only facts are in section 6.

## 0. Frame order (all V, from the 0113C130 tail, lines 930-1156 of the decompile)

Regular callback tail, in order:
1. Output target and depth selection (0113C130 decompile lines 930-1037).
2. `SelectRenderPhaseColorTargets` / `SelectRenderPhaseDepthTarget`, then `SetRetailImDrawModeAndInputs(…,0xf,…)`, then a 3-vertex transient triangle through `ReserveRetailTransientVertexStream(ctx,3,0x18)` and `DrawRetailRectangleAndReleaseTransientVertices`. Raster/blend state is mode 0x11 at ctx+0x1222d and recipe owner `RetailImRectangleVertexRecipeOwner` at ctx+0x121d0.
3. `RenderRetailOrderedUiOrMovie` 031B6BA0 (call at line 1107, return `0113D11D` area), then `RenderRegularUiOverlayTraversal`, then `PopRendererStateStack`.
4. `ActivateCameraForRendererWorker`.
5. Composite arm A (line 1127, call site `0113D213`): `CompositeRetailSelectedColorIntoOutput(selected, 0)` when `v38 != 0 && RendererConfiguredSecondaryOutputEnable == 0`.
6. Composite arm B (line 1143, call site **0113D9D4**, bytes `e8 e7 16 e2 01` -> 02F5F0C0): `CompositeRetailSelectedColorIntoOutput(sub_5308BB0(), cell)`. Taken when `v128 (colour target selected) && RendererConfiguredSecondaryOutputEnable != 0`. Then `RecordResourceAccessBookkeeping(…0x83)` and `sub_64FDA40(1,cell,0)`.
7. `FinishRetailRegularFrameAndRunCpuTail` 01A1E520 (call `0113D221`, 335 live), then ctx byte clear at `0xe76b1f8`.

Mode globals:
- `RetailTransientRendererMode` (mode 1 is the scaled/scene-target mode).
- `g_retailRegularRendererAdmissionState` (must be 4 for the depth-owner path).
- `RendererConfiguredSecondaryOutputEnable`.
- `g_retailHdrOutputEnable`.
- `g_orderedUiOutputPolicyB3` and `g_orderedUiSourceCell5C0`.
- `RendererAlternateOutputTargetArray[RendererSelectedOutputIndex]`, `RetailScalingMode`.
- `RetailRegularTailFirstDepthExtent` against `WorldBatchScissorScreenWidth`; picks depth cell 0xBF1A5C8 or 0xBF1A428.

Which arm ran live: wave-1 `live-edges` shows `0113C130 -> 02F5F0C0` at `0113D213` x1 live; `0113D9D4` has no live row. **L/open (6.1).**

## 1. Operations

### 1.1 Regular-callback composite (02F5F0C0, two arms) — render.scene
1. **Producer / site.** `CompositeRetailSelectedColorIntoOutput(rdi = colour source cell, rsi = optional explicit output target)`.
   - Arm A from `0113D213`. Arm B from `0113D9D4`.
   - Also from `018E4600` (`DrawOrderedUiRecordBanks`, the epilogue call with `v21`).
   - Also from `02DA4F70` at `02DA797B` (Phase30 job, 1 live sample).
   - No pass-list MV/PO id is attributed. The post chain is 03837D00.
2. **Inputs.**
   - rdi+8 holds the source resource record (u16 at +0x12 is the registry index, checked against `RendererResourceRegistryCapacity`). rdi+0x18/+0x1c hold the sub-range.
   - Output: `rsi`, else `RendererOutputColorTargetArray[RendererSelectedOutputIndex]`. When `g_retailHdrOutputEnable == 1 && RetailTransientRendererMode == 1`, and TLS `[fs:0]-0x418` is nonzero, the output is `g_retailSceneModeSelectedColorTarget`.
   - State ids published into ctx (`[fs:0]-0x28`): raster `StartupRasterPreset2StateId` at +0x1221c; depth-stencil `ClearDisabledDepthStencilStateId` at +0x1221e; blend `StartupBlendPreset6StateId` at +0x12228.
   - Camera: `ActivateCameraForRendererWorker(camera slot 0xe3d0370[...], 1)` re-activated on entry and restored on exit.
3. **GPU work.**
   - SDR (`g_retailHdrOutputEnable != 1`): texture slot `RetailEarlyImSemanticFirstId` is bound to the source image; `ResolveRetailTechniquePassAndRecipe(RetailEarlyImEffectOwner, ctx, [0xe3f5190 or 0xe7bb870])` selects technique/pass (byte read from one of two tables depending on whether the source is bound); one 3-vertex 0x18-byte transient triangle is drawn with `DrawRetailRectangleAndReleaseTransientVertices`.
   - HDR (`== 1`): `BuildRetailRegularContextConstantPayloads(ctx)`, `SetRetailImDrawModeAndInputs(…, 5, source+0x28)`, same triangle draw, then `sub_11ED530` cleanup. A guarded path on `g_bf0d610 == 1 && RetailFrameArrayTexture36529973 != 0` uses an unrecovered instruction sequence (`__opaque`); **do not claim**.
   - The FXDB technique/pass names and hashes are not recoverable statically. Open fact 6.2.
   - The dimension is 3 vertices, a CPU constant. The target extent is the output target.
4. **Outputs / consumers.** The output colour target is the primary or alternate output, read by present and by the next `FinishRetailFrameEnd` flip.
5. **Coverage.** `crates/skylinevice-arena-host/src/ui/startup_ui_composite.rs` (a message mentioning ordered-UI post composite at 018E4F80 is at :362) with `tools/title-startup/installers/ui/attach_ps5_ui_composite.py` and `tests/ui/test_ps5_ui_composite.py`. The alternate-output arm is in `startup_output/` and `ui/startup_alternate_output.rs:10` with `installers/ui/attach_ps5_alternate_output.py`. Existing cuts must be read at those sites to confirm which of 0113D213 or 0113D9D4 they cover (**not verified here**).
   - Native change: own the composite at the entry of 02F5F0C0 with the source record and the destination target as the typed request. Let the SDR/HDR state-setting stock CPU run except where it dereferences the console context (the `[fs:0]-0x28` ctx writes). Native pass = fullscreen triangle sampling the source, alpha state from `StartupBlendPreset6StateId` (blend preset 6) and no depth.
   - Arm B (0113D9D4): also route the `sub_5308BB0` source (read the callee; **not decompiled here**, **open fact 6.3**).
6. **Open facts.** See 6.1-6.3.

### 1.2 Ordered UI (031B6BA0 -> 018E4600 -> 018E4F80)
1. **Producer / site.** `RenderRetailOrderedUiOrMovie` 031B6BA0 is called at line 1107 of 0113C130 (`0113D11D` region). It first calls `DrawRetailQrCode`, sets `RetailFrameSchedulerEnableByte = 1` (guarded by one-time init byte `RetailFrameSchedulerOwnerOnceByte`), then branches on `g_menuSlideshowActiveByte`.
   - `!= 1` (normal gameplay): `DrawOrderedUiRecordBanks(1)` (018E4600), then tail call `sub_5251F00(1)`.
   - `== 1` (menu slideshow/timeline): priority <= 0x1387 records, then the timeline movie (`AdvanceAndSubmitRetailUiMovie(&g_af92a48, 0)` at line 642, `LoadAndPublishRetailUiMovieInstance`, `AdvanceRetailUiMovieControllerUpdate`), then priority 0x1388..0x2710 records, then `CompositeRetailOrderedUiHdrOutput` (018E4F80), then the rest. The gates are `g_RetailTimelinePlaylistSelection`, `g_RetailTimelineEventReady`, `g_af92ade/g_af92adf` and the `RetailSchedulerTimelineMovieControllerCell`.
   - Live: `031B6BA0 -> 08CF3E40 AdvanceAndSubmitRetailUiMovie` x1 and `031B77B7`. 018E4600 and 018E4F80 are "uncovered entries" in wave-1 (L38); 018E4F80 had 18 samples.
2. **Inputs.**
   - Records bank: `RetailOrderedUiActiveBankIndex` indexes `[0xafaa0c0 + idx*8]` (first record ptr) and `[0xafaa0d8 + idx*4]` (count). The record stride is `[vtable[-3]]`, or 0x30 when `vtable[3] == 0x45751e0`.
   - Per record: u8 at +0x10 == 1 (enabled), u8 at +0x11 == 0 (not hidden), s32 priority at +8, vcall `vtable[6]` (offset +0x30) does the draw.
   - `018E4600` draws priority <= 0x270F, calls `CompositeRetailOrderedUiHdrOutput`, then draws priority >= 0x2710.
   - State: `MarkRetailOrderedUiRenderCallback`, `SetUpRetailOrderedUiOutput(flag, mark)` (pushes a renderer state stack, popped by `PopRendererStateStack`), `RendererConfiguredSecondaryOutputEnable`, `g_retailHdrOutputEnable`, `g_orderedUiSourceCell5B8`, `g_orderedUiOutputPolicyB3`, `g_orderedUiSourceCell5C0`, `RendererAlternateOutputTargetArray`.
3. **GPU work.** 018E4F80 (618 lines) is the ordered-UI post composite: `SwitchRetailLegacyCommandRange(ctx, 0xb8/0xb9)`, `PrepareBlurFiltersPyramidLevels`, `RecordBlurFiltersPyramid`, `RecordMosaicPass`, `RecordPostFxTonemapOverlay`, `RecordTurbulentDisplacePass`, `RecordPostFxComposite` (x2), `FlushRenderPhaseFrameConstants`, `RecordPostFxFullscreenDrawWithConstants`. These are existing PostFx recorders reused with the UI source. Dimensions are the output extent; none are GPU-indirect from what was read.
4. **Consumers.** The `018E4600` epilogue composites the selected colour into the output (`02F5F0C0`, source `v21` from the same globals) when `!arg && (SecondaryOutput | HdrOutput)`.
5. **Coverage.** `ui/startup_ui_composite.rs` and `startup_ui_context.rs`; `startup_output/scheduler.rs:38-42` carries a comment saying 031B6BA0 consults the same gates ("live Timeline draw in 031B6BA0"). Native change: native owner at the `018E4F80` entry to run blur/mosaic/tonemap-overlay/composite natively against the UI output chain (the PostFx recorders in `post/native_post/`), keep record bank iteration and the per-record vcalls stock.
6. **Open.** 6.4.

### 1.3 Scaleform HAL draw (01A1FFA0, 01A1FDF0, 02588A20/00, 01A1E140, 009210C0)
1. **Producers.**
   - 01A1FFA0 `DrawRetailUiPreparedPrimitiveBatches(a1 = HAL, a2 = batch, a3, a4)`. Live: `00513D50 ProcessRetailUiOrderedPrimitiveRing` at `00513FC3` x3, and `01A1FDF0` at `01A1FE91` x2.
   - 01A1FDF0 `DrawRetailScaleformComplexMeshRuns(rdi = run state {+0 active, +8 mesh list, +0x10 index, +0x18 mask state 0/1/2, +0x20/+0x28 cached item and value}, rsi = HAL, rdx = ring)` (V). It walks items `list[idx]` while `idx < end`, with end = `min(list.count at [+0x40], ring.field_28 + (…))`. For each item with kind `[item+0x54]` (s32):
     - `>= 0xC`:
       - `== 0xC` and mask state 0 and `list[+0x58] != 0` -> `ScaleformHalComplexEmitFilterPush(HAL, list[+0x58])`, state = 1.
       - `> 0xC` and state == 1 -> `EndScaleformMaskSubmissionAndRestoreState(HAL)`, state = 2.
     - Then the per-item buffer cache refresh at `[item+0x20..0x50]`, `DrawRetailUiPreparedPrimitiveBatches(HAL, item, cachedValue, value2)`, `idx++`.
     - After the loop: if the final mask state != 0, `ScaleformHalComplexEmitFilterPop(HAL)` (call at `01A1FF3C` region) and state = 0.
   - 02588A00 `EmitScaleformMaskFromRingItem` (V): `if ([rdx+0x30] != 0) return; tail ScaleformHalComplexEmitFilterPush(*rdx, rdi - 0x10)`. This is the ring-item thunk, called from 005126D0/00513D50 flush at `005129AA`.
   - 02588A20 `ScaleformHalComplexEmitFilterPush(HAL, item)` (V partial): returns if `(HAL[0x17] & 8) == 0` (mask-submission flag). Calls HAL vtable `+0x118` (flush pending items), reads the HAL render-target stack (`HAL+0x1a8` array of 0x340-byte entries, depth `HAL+0x1b0`), updates ctx (`HAL+0x9ba0`) byte `+0x1221c` from `HAL+0x9f68`, and uses `BindRetailRenderTargetBacking(HAL, view, 1, …)` on the mask target from the HAL's pool (`HAL+0x260`, vcall `+0x40`). Stencil/mask-capable formats are chosen by the format byte `[view+0x3f]`: 0x14 -> both flags set; 0x28/0x37 -> flag at entry-0xd; 0x76 -> both. The routine ends with `g_e7c1b18 = 1` on failure to bind (log-once flag).
   - 01A1E140 `EndScaleformMaskSubmissionAndRestoreState(HAL)` (V). Returns when `~HAL[0x17] & 0x48 != 0`. Otherwise calls vslot `+0x118`, clears flag 0x40, and restores the target entry from the previous stack entry (`PopRetailRenderTargetEntry` 00510D00 when `[entry+0x30] == 1`). Restores ctx state bytes (`+0x1221c`, `+0x1221e`, `+0x12228`) and the dirty mask at ctx `+0x123b0/+0x123b2`. Wave-1 lists the edge `01A1E140 -> 00510D00` x1 live.
   - 009210C0 `PackAndPublishUiStageConstantsAndRegisterDrawState(a1 = HAL+0x1248)` (V). Scans 0x24 slots (stride 0xa, flag at `a1+0x18+i`) over two tables (`a1+0x1320` bucket A, `a1+0x1328` bucket B); computes min/max constant register ranges per bucket; publishes each through `PublishTransientShaderConstantRecord(ctx = *(a1[0x263] + 0x9ba0), slot id from `a1+0x1338` u16[5]/u16[6], a1+0x68 + off*4, bytes)`, then `ReplaceLegacyConstantSlotRefAndRelease`; sets `ctx+0x121d0` from the `a1+0x1330` record when changed; finally `WaterScalarRangeWriter(ctx, a1+0x8908, …)` (00920E20, the console SH scalar tail) and clears `ctx+0x125d8`. Result is dead at all callers.
     - Callers per wave-1 L06: `01A1F0B0 DrawRetailScaleformRectGeometry`, `08D05900 EmitScaleformMeshCacheIndexedFills`, `08D091C0 DrawRetailTypedSurfaceQuad`, `08D05150`, `08D086D0`, `08D094D0`. It was reached live once, via 00920E20.
2. **Inputs.**
   - HAL object: `HAL+0x9ba0` = console context pointer, null in world.
   - `HAL+0x1a8/0x1b0` is the RT stack.
   - `HAL+0x5c` flags (`HAL[0x17]`: bit 3 = mask submission active, bit 6 = 0x40).
   - `HAL+0x1248` is the stage-constant block.
   - `HAL+0x1318 == HAL` is the child-material back pointer (comment in `startup_sf_child_material.rs`).
   - Batch records come from `00513D50`'s ring.
3. **GPU work (01A1FFA0, 2015-line body).**
   - Selects the material via `ApplyRetailUiMaterialSelection`, binds textures through `BindRetailScaleformTexturePlanes` (two sites, 579 and 1170), publishes constants (`PublishTransientShaderConstantRecord` x2, line 1237/1249; wave-1 live at `01A20DB7`), writes SH user data with `sceAgcCbSetShRegisterRangeDirect(ctx+0x12610, …)` (lines 1348/1358, `01A20FEC` x31301), and draws with `RendererDrawIndexed` (line 1581).
   - Draw dimensions come from the per-batch index count (CPU values from the prepared batch, not GPU indirect).
   - The Scaleform effect/technique is chosen through `ApplyRetailUiMaterialSelection` with the material owner. Names/hashes: open (6.5).
   - Target: the current UI frame target. The mask pass uses stencil from `EmitFilterPush`.
4. **Consumers.** Output colour target of the regular callback, composited by 1.1/1.2.
5. **Coverage (exists).**
   - `ui/startup_sf_hal_draw.rs`: null-context cuts of 01A1FFA0 (:81, :973-1044, with "refused (focused stop)" at :1044).
   - `ui/startup_sf_end_flush.rs`: no longer routes `005128DD -> 01A1FFA0`; each draw enters 01A1FFA0 and its native cuts (bind primitive 01A22D20 op 15, submit op 5).
   - `ui/startup_sf_child_material.rs` and `startup_sf_child_begin.rs`: child materials and begin.
   - `ui/startup_sf_publish.rs`: byte-checked windows at :232, :531.
   - `ui/startup_sf_null_texture.rs`: null-texture bank (01A1FFA0 lines 1562-1637).
   - `ui/startup_ui_context.rs:81, :608`: records the selected 01A1FFA0 ordinary draw into the active regular pass.
   - `lib.rs:428` lists CN-E 009210C0 as a UI constants cut (`tools/title-startup/installers/ui/attach_ps5_boundary_ui_constants.py`; test `tests/frame/test_ps5_boundary_constants.py`).
   - Installers: `ui/attach_ps5_sf_hal_draw.py`, `attach_ps5_sf_material.py`, `attach_ps5_sf_surface_fill.py`, `attach_ps5_ui_context.py`.
   - **Gap (V).** 02588A20 and 01A1E140 touch `[HAL+9BA0]` and ctx dirty bits, so they must run native. I found no hit for either VA in `crates/` or `tools/title-startup` (grep over the VAs). Wave-1 says 02588A20 "executes; touches context +1221C", with no refusal.
   - **Native change.** Own `ScaleformHalComplexEmitFilterPush` / `Pop` / `EndScaleformMask…` (and the thunk 02588A00) as a mask scope on the active UI pass: push = begin a stencil-write sub-pass on the mask target (`[view+0x3f]` format selects 0x14, 0x28/0x37, 0x76 variants), end = restore the previous RT entry and the saved raster/depth/blend ids. Let `DrawRetailScaleformComplexMeshRuns` itself run stock CPU: it only walks the item list and mutates the run-state struct, so no refusal is justified. Refuse only the context dereference in 02588A20 (`HAL+0x9ba0` null) and in 01A1E140 (`v9[0x1221c]`).
6. **Open.** 6.5-6.6.

### 1.4 Scaleform texture shell (01A1AB30 -> 01A1AFD0)
1. **Producer.** `QueueScaleformTextureShell(HAL-ish rdi, tex rsi, flags rdx)` 01A1AB30 (V). It locks (`scePthreadMutexLock`) the texture manager and, when the queued state is current, calls vslots `+0xb8` and `+0xc0` then `MaterializeRetailScaleformTextureBacking(rsi)` 01A1AFD0. There is a second path for already-materialized textures that calls `UnlinkRetailScaleformTextureRegistration`. Also reached from `01A1AE40 EnsureRetailScaleformTextureMaterialized`, `08CF0E10`, `08CF7550`, and `01A18C20 CreateRetailScaleformHalRenderPlanes` (wave-1 L38, static).
2. **GPU work (01A1AFD0, V).**
   - Resolves the format with `RegisterRetailScaleformTextureFormat`.
   - Texture plane: `CreateRetailTextureBacking(0, desc, 1, 0, fmt, 1, …)` (line 266).
   - Render-target plane: `CreateColorTargetBacking(0, desc, 1, 2, 0, fmt, 1, …)` (line 272), then `BuildAuxiliaryColorTargetView`.
   - `sceAgcDcbAcquireMem(ctx+0x12610, 1, 0, 0x2c280, 0, 0, 0x190)` (line 279, `01A1B2B7`, 149 live) as the cache invalidate fence.
   - `ReleaseRetailScaleformTexturePlanes` on failure and `UpdateScaleformTextureFromImage` for the upload from the CPU image.
3. **Consumers.** The batch texture binds in 01A1FFA0 (`BindRetailScaleformTexturePlanes`) and the null-texture bank.
4. **City171 staged coverage.** Both callers (01A1ABCF, 01A1AEDC) retain the original AL result, callbacks and registration. The format and plane records stay on the CPU. The normal texture and color paths at 01A1B2F9 and 01A1B271 require the full 01BCBCD0 and 01BC7E10 rules plus the auxiliary view at 01A1B334. Failure releases through 01A1B3A8 to the native retire owner. The 01A1B475 update can use the raw image bridge at 01A1BE06 or the decode path through 01A1C5B2 and 01A1C6FB. Unmap goes through 0050A590 and abort through 01A1C7D4 or 01A1C4AC.
5. **Conditional sync.** The 01A1B2B7 thunk passes kind 1 and the original site to skylinevice_sync_site. Native success resumes at 01A1B2BC. The normal stage redirects 0854399C via 0417C103 to skylinevice_initialize_device_stage, bypassing 08517CA0 and the GPU label store at 0851A121. The zero-filled 0E3BF118 therefore does not select packet replay on this route. Discovery configurations that supply synthetic labels are excluded.
6. **Limits.** tools/census/scaleform_materialization.py pins both PE images and eleven native detours. test_caller_block_review.py checks the imported functions and withdrawal on mutation. These are static isolation checks. Visual correctness, successful synchronization and completion of each upload require runtime evidence.

### 1.5 Frame end chain (01A1E520 -> 01A1D7F0 -> 08521F70)
1. `FinishRetailRegularFrameAndRunCpuTail` 01A1E520 (V): `sub_1203FF0` (`01203FF0`, billboard-depth weak-cell phase work), `SelectAndActivateIndexedCamera`, `SwitchRetailLegacyCommandRange(ctx, 0xc0)`, once-init, `RetailFrameSchedulerEnableByte = 1`, optional `RunSchedulerFrameCleanupTarget` x2 when `RetailFrameSchedulerCleanupRoot+0x5c & 1`, `FinishRetailFrameEnd(RendererStartupOwner)` (call at `01A1E599`), then tail call `ProcessRetailDeferredStreamingReleases(0)`. Live: 2663 calls to 01A1D7F0; 335 from 0113C130.
2. `FinishRetailFrameEnd` 01A1D7F0 (V partial): frame-interval filter on TSC, restores state (`0xff` guards), writes primary-ring GPU timestamp end (`DcbEventWrite 0x39` when timing mode 1, `CbReleaseMem(…0x28…)` when 2), `CbReleaseMem` at `01A1DAB9` (3158 live), then tail jump to `FinalizeRetailPrimaryOutputFrame` 08521F70. Live 19067 calls from 06F705E0 and 2663 from 01A1E520.
3. `FinalizeRetailPrimaryOutputFrame` 08521F70 (wave-1 L26 plus partial read): `RecordPacingTimestampRelease` 08521C10 (`CbReleaseMem` @08521D23/08521DD3), `RetireFrameStampRing` 02DE7C10 (`0852235D`), `FinalizeRendererContextPendingWork` 002546E0 (`08522177`), `sceAgcDcbSetFlip` (`0852213B`, x3161), `sceVideoOutSetFlipRate` (x2), `sceAgcSuspendPoint` (`08522362`). Gates are the globals `RendererFrameRecordingReadyByte`, `RendererConfiguredSecondaryOutputEnable`, `RendererFrameInstrumentationEnable`, `RetailFramePacingPolicyMode`, `RetailModeTwoPacingActive`.
4. **Coverage.** `crates/sv-frame/src/frame_graph/frame.rs:7` names 01A1D7F0 as the owner whose submission/present stays with the frame; `startup_alternate_output.rs:10-11` documents the shared frame end (finish mode `01A1E551`, finish and present `01A1E599`). `installers/frame/attach_ps5_third_finish.py` covers the third finish. Native change: present is the native owner; keep CPU pacing and `ProcessRetailDeferredStreamingReleases` stock; the `DcbSetFlip`/`SuspendPoint` imports are replaced by the native present with a named refusal only for the absent console context.
5. **Open.** 6.8.

## 2. Gate truth in the live run (from wave-1 rows)

| Operation | Live status |
|---|---|
| 01A1FFA0 | live (3 from 00513FC3, 2 from 01A1FDF0; x31301 SH writes) |
| 01A1FDF0 | live edge to 01A1FFA0 only; the mask paths 02588A20/01A1E140 not sampled except 01A1E140 -> 00510D00 x1 |
| 02588A20 | wave-1 says "executes, touches ctx+1221C"; per-VA counts unknown |
| 009210C0 | 1 live sample |
| 031B6BA0 | live (08CF3E40 x1) |
| 018E4600 / 018E4F80 | uncovered entries, 018E4F80 18 samples |
| 02F5F0C0 | 0113D213 x1; 02DA797B x1; no live row for 0113D9D4 |
| 01A1E520/01A1D7F0/08521F70 | live (see 1.5) |

## 6. Open facts that only a runtime read can settle

1. **Arm choice at the regular callback tail.** Read `RendererConfiguredSecondaryOutputEnable` and the colour-target-selected byte (`rsp-0x99`) at `0113D1F0..0113D213` and `0113D9D4`. Probe `name main:0113D9D4 rdi=*,rsi=*`; if no hit, arm A.
2. **FXDB names and hashes** for the SDR composite: read `RetailEarlyImEffectOwner` and the bytes at `0xe3f5190` / `0xe7bb870` at the `ResolveRetailTechniquePassAndRecipe` call inside 02F5F0C0.
3. **`sub_5308BB0`** (source for arm B). It was not decompiled this session (`zword` rejected the bare VA with "unknown name or VA"). Decompile it with the proper name, then read its result at `0113D9D4`.
4. **Ordered-UI record layout.** Read the record vtable (`vtable[6]` slot at +0x30) of the first record in bank `[0xafaa0c0 + RetailOrderedUiActiveBankIndex*8]`, and the flags at 018E4F80 line 75 `MarkRetailOrderedUiRenderCallback`. Probe fields: bank index, `[0xafaa0d8+idx*4]`, `g_menuSlideshowActiveByte`.
5. **Scaleform effect/technique** chosen in `ApplyRetailUiMaterialSelection` (called at 01A1FFA0 line 536): read its return and the pass byte (`[pass+0x56]`).
6. **Mask target format.** At 02588A20, `[view+0x3f]` value (0x14, 0x28, 0x37, 0x76) and `HAL[0x17]` flags, to pick the native mask target format.
7. **Texture plane descriptor** at `01A1B2B7`: `rsp-0x58` format record and `rsp-0x78` desc.
8. **Frame-end gate bytes**: `RendererFrameRecordingReadyByte`, `RetailFramePacingPolicyMode` at `08521F70` entry; whether `DcbSetFlip` (`0852213B`) runs for the secondary output frame.

## 7. Method caveat

Section 1.3 mixed bullets use direct decompile reads for 02588A00/20, 01A1FDF0, 01A1E140, 009210C0, 018E4600, 01A1E520, 02F5F0C0, 0113C130, 031B6BA0 (head), 01A1AB30, 01A1AFD0, 01A1D7F0 and 018E4F80 (call list only). 01A1FFA0 was inspected by call list only (2015 lines); its internal ordering and constant layout are not fully mapped. 08521F70 gate details are from the wave-1 row plus the Zword header, not read in full. The `site` check on `0113D9D4` and `0113D11D` was done (bytes in the 1.1 entry). Hex-Rays cross-check against `target/pseudoc` was not done.
