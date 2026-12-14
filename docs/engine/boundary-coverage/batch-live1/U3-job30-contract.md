# U3: job 30 native owner contract (`02DA4F70` RecordRetailOrderedUiCompositePass_Phase30Job)

Static mapping, read-only. Sources: S-ingame-frame-end.md §1.3, `passlist_post_03837D00.tsv`, worktree `G:/sv-wt/integ` (`post/native_post/*`, `ui/startup_*`, `post/startup_composition.rs`), `native-firstframe-lightpost-contracts/post.md`, S5 spec §6. Tags: [R] read in code/doc, [I] inferred, [?] not established here. Callee/effect names below come from the tsv `callee` and `effect_cells` columns. Pass/technique ordinals and resource lists were NOT re-derived here; each recorder worker takes those from the S5 scan and the Hex-Rays body.

## 1. Body step by step (`02DA4F70`)

| # | Step | Native owner today | Needed |
|---|---|---|---|
| 1 | Frame-progress label `CbReleaseMem`; `BeginRenderPhaseJob(a1,30,1)` | frame-graph job scope | register job 30 in the dispatcher (thunk VA not in job table, S §4) |
| 2 | `[a1+5588]&1`: `BindRenderPhaseDefaultState(a1+3744)`; `CDC68D0[..]=TemporalReconstructionInputReference08`; `&2` -> `RenderFrameWithTemporalReconstruction(*(u32*)(a1+8))` at `02DA50E4` (ret `02DA50E9`) | none. `entry.rs` `claims()` only accepts `view==-1 && caller==0113D6E6`; `CALLER_UI_COMPOSITE` is defined but replays stock | job 30 must call `PostChain::run(view = *(u32*)(a1+8))`, and `claims()` must accept `(view_id, 02DA50E9)`. Flag bits come from `0163C060` (bit0 scheduler flag, bit1 = bit0 & `[BEFFF98]+1875^1`, bit2 one-shot countdown `C05D4EC`); they are CPU state, so let stock compute them |
| 3 | `SwitchRetailLegacyCommandRange(178)`, default state, push state stack | JobScope range plumbing (FD-UI, S5 §4 item 4); no job-30 body yet | range 178 scope |
| 4 | Output selection (colour: `RendererAlternateOutputTargetArray[sel]` if secondary enable==1; else `g_orderedUiSourceCell5C0` if `5B8==1` and not (`B3==1 && TransientMode!=1`); else `g_retailSceneModeSelectedColorTarget`; else `RendererOutputColorTargetArray[RendererSelectedOutputIndex]` = `E7BBB58[E7BB968]`; depth = `TemporalReconstructionInputReference08` or `g_retailSceneOptionalDisplayDepth`) | native cells are null; the native identity is the primary lease for `(output generation, slot=frame.output_slot)` (`startup_arena_regular_composition.rs:27`, `regular_primary_token()`); the ordered-UI source image is owned by `ui/startup_alternate_output.rs` / `startup_ui_composite.rs` [R] | one selector fn returning the native lease + view (see §4); no guest descriptors |
| 5 | `BuildRetailRegularContextConstantPayloads`; if bit2 `PrepareSelectedRenderTargets(ctx,15,0,0)` (one-shot UI prepass analogue) | none | CPU constants: let stock run; target prepare = scope's attachment bind |
| 6 | Range 183, only if `UiCompositePostBank` has work: `RecordPostFxLutBake` x2, `RecordPostFxCompositeCompute`, `sub_12DE6D0` x2 | none | recorder **U3-R183** (§3) |
| 7 | `MarkRetailOrderedUiRenderCallback(0)` true -> `CompositeRetailSelectedColorIntoOutput(v387,0)` = `02F5F0C0` (source = ordered-UI colour `v509`), three arms near `02DA797B` | `02F5F0C0` is natively owned for the regular frame by `post/startup_composition.rs` (samples non-null owner +0x28 view via semantic `4FA5D763`, pass 92 side record 27, 3-vertex triangle) and for the HDR separate-UI arm by `ui/startup_alternate_output.rs` K8a `05309677` (pass 28 `CS_BLIT_UI_SDR_TO_BACKBUFFER`) [R] | job-30 arm: reuse `startup_composition` with source = ordered-UI colour, destination = §4 target. Confirm which arm applies (`0E7BBBB4`) before wiring [?] |
| 8 | `sub_5251F00(0)`; `DrawRetailQrCode 0647F440`; `DrawOrderedUiRecordBanks(0) 018E4600`; `sub_5251F00(1)` | see §5 | see §5 |
| 9 | `SubmitAndRolloverRendererCommandSpanAlt`, `PopRendererStateStack`, `if (v387 && !secondary) 02F5F0C0(v387,0)`, `ActivateCameraForRendererWorker(0,1)`, `EndRenderPhaseJob` | scope end / submit by frame graph | second `02F5F0C0` call (tail): same composite as step 7, runs only when the v387 source exists and secondary output is off |

## 2. Post chain entry `03837D00` from job 30

- `entry.rs`: status 0 stock / 1 native served / 2 named refusal; `SKYLINEVICE_NATIVE_POST` unset = stock thunk, `observe` = log gates only, `1` = native. [R]
- `PostChain::run(view)` walks the 214 tsv rows as segments in code order (`table.rs segments()`), applies each `PoDef.gate`, and calls the registered `PostRecorder` or the missing policy (`Skip` = log once; `RefuseOutput` = `OutputRefusal`, entry status 2). The preflight refuses before any recording. [R `chain.rs` 89-130, post.md]
- The view id is the only difference from the main-view call (`-1`). The ranges 137-174 are the same ones (S5 §6); job 30 therefore records the post chain a second time for the job-30 view, then ranges 178/183. Whether job-30 post runs per frame or only on the one-shot bit2 frames is decided by `[a1+5588]&2` (stock CPU) [R]. The ordering rule "no 137-174 recording while jobs below 137 still record" holds (S5 §6 threading).
- `PostFrame { view, temporal }` today carries no resource lease; `frame_contract.rs` defines the replacement non-Copy record (allocation + view + generation + lifetime from existing owners). `chain::PostFrame` has not been swapped for it yet [R `frame_contract.rs` header]. Recorders cannot be written until that swap lands.

## 3. PO-01..PO-28 status

**Registered native recorders: 0 of 28.** `RECORDERS = vec![None; 28]`; nothing outside tests calls `register_recorder` for a PO id (grep: only `chain.rs` and the tests). Every pass therefore hits its missing policy. The temporal/exposure/compute modules are **building blocks**, not registered recorders; the headers of `compute.rs` and `CURRENT-FRONTIER.md` say so explicitly ("does not register any PostRecorder", "not a released required post recorder"). Frontier `B-TEMPORAL-SCALAR-SOURCES` is open (camera-row / projection scalar sources for the TAA2 kernels).

Building blocks that exist (compiled; regressions authored but never run on GPU per CURRENT-FRONTIER):

| Module | Provides | Feeds |
|---|---|---|
| `compute.rs` (5.6k lines) | `ComputeProgram::prepare/record`: mounted-FXDB compute recipe -> native pipeline, typed bindings + dependency proofs | any compute recorder (PO-02, 05, 08, 13, 16, 17, 19, 20, 25, 27, 28) |
| `temporal_cpu.rs` | constant A 208B / B 208B / input176 producers, jitter, sampler policy | PO-13 (and PO-12/21/27 mode points) |
| `temporal_record.rs`, `temporal_blit.rs` | ordered TAA2 dispatches (recipes 6/0/8 on `062EAE60`), raster helper `062EA5B0` | PO-13 |
| `temporal.rs` | 9 inlined `GetSelectedTemporalReconstructionMode` copies, PSML->TAA2U force (18 `B3D212C` stores) | PO-12, 21, 27 |
| `exposure_owner.rs`, `exposure_record.rs` | 16B exposure pair, avgLuminance recipes 15/16/18 (not 17/PSSR) | PO-16 `RecordExposureAdaptationCompute`, PO-17 |
| `producer_state.rs`, `frame_contract.rs` | callback FD6B9B27 lifecycle, shared frame record | all |

Per-pass table. Policy is `table.rs`; "what it records" is the tsv callee list. `R` = refuses the whole chain today.

| PO | rows | range | policy | what it dispatches/draws (tsv) | native pieces today | missing |
|---|---|---|---|---|---|---|
| 01 | 1-2 | 137 | Skip | `SelectPostFxFrameRecordingBank`, `UpdatePostFxExposureAndTonemapConstants` (no draw) | none | CPU constants only; stock CPU can run. No GPU recorder needed unless constants buffer is native-owned [?] |
| 02 | 3-7 | 137 | Skip | ACES LUT bake: `UploadAndBindTransientBufferViewDcb`, compute `RecordScheduledItemComputeDispatch` effect `postfx_aces` (B3CFAD0); gated `gB3CFB48==1, gB3CFB40==2` | `ComputeProgram` | recorder: LUT storage image + constants buffer |
| 03 | 8 | 137 | Skip (gate `BF0C5F1==1`) | `RecordRetailSrAttachmentAndComputePass` x2 (IM rectangle + compute item) | `ComputeProgram` | recorder, SR attachment target |
| 04 | 9-10 | 137 | Skip | `SelectPostFxHdrOutputParameters`; `RendererCopyRegion` (gate `gA3E9C98==0`) | none | copy recorder |
| 05 | 11-12, 16-18 | 137 | Skip | 5x compute `taa_utilities` (depth/motion prep); rows 16/17 gated `gB3D1808==1`; DOF block PO-06 sits between segments | `ComputeProgram` | recorder, two segments; I/O images unknown (post.md Q10) |
| 06 | 13-15 | 137 | Skip | `sub_13397C0`, `BindDepthOfFieldConstants` (effect `DOF_recv`), `RendererCopyRegion` | none | DOF constants + copy |
| 07 | 19-21 | 137 | Skip | 3x `RendererDrawAuto` effect `HeatHaze` | none | graphics recorder (raster pipeline via `sv-shader`) |
| 08 | 22-34 | 137 | Skip | `BindDepthOfFieldConstants` x2, `RecordDepthOfFieldComputeStage`, `RecordPostFxComputeStageA/B` x2, `CopyPostFxTarget` x3 | `ComputeProgram` | recorder (compute + copies) |
| 09 | 35-53 | 139 | Skip | `Row180InternAltImBind` x4, `RendererDrawAuto/Indexed` TrailIntersect + unnamed effects | none | graphics recorder |
| 10 | 54-57 | 143 | Skip | `PrepareBlurFiltersPyramidLevels` x2 -> `RecordBlurFiltersCopy/HdrCopy` (`DrawBlurFiltersQuad`) | none | blur pyramid recorder (shared with 18, 21-25, 28) |
| 11 | 58-61 | 145 | Skip | Bink footage IM rectangle draw; `RecordDepthOfField` 062A4030 (`DispatchDepthOfFieldIndirect` + `DrawDepthOfFieldComposite`) | none | DOF composite recorder |
| 12 | 62-66 | 145 | Skip | `RendererDrawAuto` TemporalAA/ScreenTrail, EntityMask ApplyFog; `QueryTemporalReconstructionCapabilityFlags` x6 | `temporal.rs` CPU | draw recorder; CPU already modelled |
| 13 | 67-76 | 145 | Skip | `DispatchNestedTaa2Compute`; TemporalAA compute x2 + `RendererDrawAuto` x2; IM rectangle 73-76 | temporal_cpu/record/blit | **registration + scalar sources (B-TEMPORAL-SCALAR-SOURCES)**; IM rectangle; chain wiring task t_5e1f6e10 |
| 14 | 77-87 | 147,148 | Skip | `PreparePostFxFrameConstants`, `RecordBloomPass` x2, `RecordMotionBlurTilePass` x2, `RecordMotionBlurPass` x4, `sub_12DE850` | none | bloom + motion blur recorder |
| 15 | 88-89 | 148 | Skip | `RecordBloomMipPass` x7 (lens flares + mips) | none | bloom-mip recorder |
| 16 | 90-98 | 152,156,157 | **R** | `PreparePostFxFrameConstants` x2, `RecordPostFxPhaseComputePass` x2, `RecordExposureAdaptationCompute`; tonemap overlay, 9x LUT bake, composite layers | exposure owner/record (recipes 15/16/18) | phase-compute + LUT bake + composite recorder; **writes post colour** |
| 17 | 99-100 | 157 | Skip | compute `BilateralGrid`; `RendererDrawAuto` `LocalExposure` | `ComputeProgram` | recorder |
| 18 | 101-106 | 157,163 | Skip | `RecordBlurFiltersPass` x2, `SelectPostFxHdrOutputParameters`, `RendererDrawAuto` | none | blur filter + HDR output recorder |
| 19 | 107-112 | 163,165 | Skip | `RecordPostFxCompositeCompute`, `sub_12DE5A0/850`, `RendererCopyRegion` | `ComputeProgram` | composite compute recorder (same as `UiCompositePostBank` step 6) |
| 20 | 113-122 | 165 | **R** | menu postfx: compute `postfx` (BF0E708), `sub_82129A0` x2, `sub_8167A30`, `Row180InternAltImBind`, copy | `ComputeProgram` | recorder; menu-only [I: runtime gate unknown] |
| 21 | 123-138 | 169,171 | Skip | legacy TAA resolve `RendererDrawAuto`, blur pyramid, copies x3, `RecordTurbulentDisplacePass`, `RecordMosaicPass` | `temporal.rs` CPU | draw + turbulent/mosaic recorders |
| 22 | 139-152 | 171 | Skip | `RendererDrawAuto` `BlurredEdges` x5, `RecordBlurFiltersPass` x3, IM rectangles x2 | none | draws |
| 23 | 153-159 | 171 | Skip | `RendererDrawAuto` `TelescopicSight` x4, `RecordBlurFiltersPass` | none | draws (scope sight only; [I] gated by gameplay state) |
| 24 | 160-165 | 171 | Skip | `RecordBlurFiltersPass`, `RecordBlurFiltersSeparablePass` x4, `DrawPostFxImRectangle` | none | blur recorder |
| 25 | 166-180 | 173,174 | **R** | `BuildRetailRegularContextConstantPayloads`, blur pyramid, `RecordBlurFiltersPass`, `RecordPostFxCompositeCompute`, `sub_12DE6D0`, `RecordTurbulentDisplacePass`, `RecordMosaicPass` | `ComputeProgram` | final composite/tonemap recorder; **writes output colour** |
| 26 | 181-193 | 174 | Skip | radar `ApplyRetailRectanglePassAndDrawState`, `DrawDrawableModelLod`, `DrawPostFxImRectangle`, `DrawRetailBinkMovieToSelectedTarget`, camera activations | none | radar/model/Bink draws |
| 27 | 194-197 | 174 | **R** | `BuildMenuPostfxConstantsAndBindings` (postfx), `sub_12DE6D0` x2, compute item (`postfx` relative recipe 26, 1x1x1 per `compute.rs` header) | `ComputeProgram`, `temporal.rs` | menu postfx recorder; **writes output colour** |
| 28 | 198-214 | 174 | Skip | HDR paper white (`BuildHdrPaperWhiteConstants`), IM rectangle, `RendererCopyRegion` x2, `RecordBlurFiltersPass` x2, compute item; 12 capability queries (CPU) | none | tail recorder; **last writer onto the output** |

Observations: (a) the four `RefuseOutput` passes (16/20/25/27) mean the chain stops with status 2 before any output write; (b) PO-28 is `Skip` in `table.rs` even though it is the last colour writer (S §1.3, post.md §1.3). If PO-28 is skipped while PO-16/25 run, `02F5F0C0` composites an incomplete image. Recommend PO-28 and PO-26 move to `RefuseOutput` once PO-25 has a recorder [I]; (c) which passes write the selected output vs working targets is still unproven (post.md Q6, needs a per-pass `SelectRenderPhaseColorTargets` argument trace).

## 4. Output target writes

Ordering [R S §1.3, post.md §1.3]: PO chain (…PO-25 -> PO-26 -> PO-27 -> **PO-28 last**) -> ordered-UI composite `02F5F0C0` (when source `v509` exists) -> Scaleform draws on the same target -> tail `02F5F0C0` -> presentation.

- Selected output = §1 step 4 result. In the common world case (no secondary, no ordered-UI source) it is `RendererOutputColorTargetArray[RendererSelectedOutputIndex]`, natively the swapchain-backed primary lease for `(output generation, title slot = frame.output_slot)`; the same image the presenter takes (S §1.4).
- PO-25 (ranges 173/174): composite + LUT + tonemap + mosaic produce the final scene colour; PO-27 (menu postfx compute + footage) and PO-28 (HDR paper white, IM rectangle, copies) finish it. Which of their targets are the selected output vs intermediates must come from the per-pass `SelectRenderPhaseColorTargets` trace [?]. Do not assume.
- Barrier contract for recorders: the output image is written by compute (storage) and raster (attachment) arms; each recorder states its access and layout via the existing resource owner (`ImageReadiness`/segment barrier), then `startup_composition` samples it. A retained Arc or CPU callback is not initialization (CURRENT-FRONTIER).
- `02F5F0C0` arms: regular frame (`0113D213`, pass 92, destination null -> typed primary acquisition) is `startup_composition.rs`; HDR separate UI (`05309677`, `0E7BBBB4==1`, pass 28 blit) is `startup_alternate_output.rs` K8a. Job 30 reaches `02F5F0C0` twice (steps 7 and 9).

## 5. Ordered UI / Scaleform

Chain: `DrawOrderedUiRecordBanks(0) 018E4600` -> per-record vcall -> Scaleform movie display -> `00513576 -> 00511EA0 -> 005126D0` ordered queue -> `00513D50 ProcessRetailUiOrderedPrimitiveRing` -> `01A1FFA0 DrawRetailUiPreparedPrimitiveBatches` (HAL `DrawProcessedPrimitive`).

Existing native owners (all `ui/`) [R headers]:
- `startup_sf_hal_init`, `startup_sf_default_target` (BeginDisplay `0050E380` default RT with null ctx: pushes the native target instead of `[ctx+124D0]` colour / `[ctx+12510]` depth), `startup_sf_child_begin/viewport/material` (material `01A2043B`; `00512F1B -> 00513D50` ring call), `startup_sf_publish` (constants span F slot), `startup_sf_hal_draw` (+tests: one Vulkan indexed draw per batch into the ordered UI target via `scaleform_shaders_base/base2` VS 102/106, PS 119/127), `startup_sf_mesh_fill`, `startup_sf_surface_fill`, `startup_sf_vertex_format`, `startup_sf_position`, `startup_sf_null_texture`, `startup_sf_keyed_plane`, `startup_sf_end_flush` (EndDisplay flush runs stock, each draw enters `01A1FFA0`), `startup_ui_composite` (TLS-0x28 absent context, fade `08C10070`, HDR composite `018E484E`), `startup_alternate_output` (second half of `DrawOrderedUiRecordBanks`, K7/K8a).
- They were built and verified for the **menu / loading** path. Draw target there = ordered UI target. For job 30 the draws land on the §4 selected output (or the ordered-UI source `v509` when present), so `startup_sf_default_target` must resolve the job-30 target selection (step 4) instead of the menu target [I].
- Not found in `ui/` or `post/` [R grep]: native owners for `DrawRetailQrCode 0647F440`, `sub_5251F00(0/1)`, `RecordPostFxLutBake`/`RecordPostFxCompositeCompute` for `UiCompositePostBank` (range 183). QR code is CPU/`01A1FFA0` batches in principle (stock CPU runs); `sub_5251F00` role is not recovered [?].
- Job-30 JobScope gives ranges 178 and 183; the Scaleform draws record in 178. Nothing in the scope plumbing exists yet (S5 §4 item 4).

## 6. Implementation fan-out

Prerequisite (one owner, serial, first): **W0** frame record: swap `chain::PostFrame` for `frame_contract` (leases for selected output, post working targets), register job 30 with the job-scope (ranges 178/183, view id from `a1+8`), extend `entry.rs claims()` to `(view, 02DA50E9)`, and add the §1 step 4 output selector. Also close `B-TEMPORAL-SCALAR-SOURCES` (existing tasks t_10700cc2, t_e0ac3219) for PO-13.

Then one worker per independent recorder (disjoint new files under `post/native_post/rec_*.rs`, one `register_recorder("PO-xx", ..)` each):

| W | scope | depends on |
|---|---|---|
| W1 | PO-02 + PO-05 + PO-17 (compute recipes: `postfx_aces`, `taa_utilities`, `BilateralGrid`; HeatHaze/LocalExposure draws separate below) | W0 |
| W2 | PO-13 + PO-12 + PO-21 temporal parts (wire existing building blocks) | W0, scalar sources |
| W3 | blur family: PO-10, 18, 22(blur), 23(blur), 24, 25(blur), 28(blur): one shared `RecordBlurFilters*` / `PrepareBlurFiltersPyramidLevels` recorder | W0 |
| W4 | bloom + motion blur: PO-14, PO-15 | W0 |
| W5 | **output compositors: PO-16, PO-25** (phase compute, LUT bake x9, composite compute, turbulent displace, mosaic, exposure adaptation via `exposure_record`) | W0, W3 |
| W6 | **menu postfx PO-20, PO-27** | W0 |
| W7 | **PO-28 tail** + PO-26 (radar, drawable model overlay, Bink) | W0, W5 |
| W8 | graphics draw effects: PO-07 HeatHaze, PO-09 TrailIntersect, PO-22 BlurredEdges, PO-23 TelescopicSight (shared raster path via `sv-shader`) | W0 |
| W9 | DOF: PO-06, PO-08, PO-11 | W0 |
| W10 | PO-03 SR attachment, PO-04 HDR output parameters/copy, PO-01 constants | W0 |
| W11 | job 30 UI side: step 6 range-183 `UiCompositePostBank` (LUT bake x2 + composite compute, shares W5 code), step 7/9 `02F5F0C0` wiring through `startup_composition`, `startup_sf_default_target` retarget, `DrawRetailQrCode`/`sub_5251F00` check | W0, W5 |

Order for a first visible result: W0 -> W5 + W7 (output writers) + W11; the rest are Skip-safe once PO-16/20/25/27 stop refusing, apart from the `RefuseOutput` promotion for PO-28/26 noted in §3. Verification per worker: `cargo check --release -p skylinevice-arena-host --tests` exit code; the director boots once per batch and checks the actual consumer (output image content and `02F5F0C0` sample), not recording alone.

## 7. Open questions [?]

1. Which PO targets are the selected output (needs `SelectRenderPhaseColorTargets` trace).
2. Whether the job-30 `03837D00` call records every frame or only on the bit1 frames, and what view id it receives.
3. `sub_5251F00` role; `0E7BBBB4` arm taken at the job-30 `02F5F0C0` calls.
4. Whether PO-23/PO-20/PO-27 are reachable in the first world (gameplay vs menu gates).
