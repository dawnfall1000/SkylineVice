# AB5: W5 output compositors PO-16 and PO-25 (implementation contract)

Static mapping, read-only. Tags: [R] read in pseudoc/code/doc, [I] inferred, [?] not established. Builds on `U3-job30-contract.md` §3/§6. Sources: `passlist_post_03837D00.tsv` (seq 90-98, 166-180), pseudoc `target/pseudoc/06/*`, `01/01FED3A0.c`, manifest `target/shader-cache/r380/in/manifest.tsv` + `reflect_probe`, `post-joins.md` Q6, `output-handoff.md`, worktree `G:/sv-wt/integ/.../post/native_post/{exposure_record,exposure_owner,output_select,frame_contract,compute}.rs`. Not re-derived here: technique/pass ordinals per call (taken at record time from `ResolveRetailTechniquePassAndRecipe`; see §6), constants byte layouts beyond sizes seen in the decompile. No W3 blur contract exists in `batch-live1/` yet, so W3 is referenced by callee name only.

## 0. Boundaries

- Policy today: `RefuseOutput` for both (table.rs:91 PO-16, :100 PO-25). Both are "first writers" before PO-26/27/28; PO-28 stays last writer.
- **Output identity is not proven** [R post-joins Q6, output-handoff]: PO-16/PO-25 composite calls take the *working* post image `[BF0E1D0]` and intermediates `[BF0F200]` / `[BF0F208]` (own key `11403427`, format 0x1A), not necessarily `E7BBB58[sel]`. Final write to the selected output is decided by the swap parity of the stage tuple (`+280/+298/+2B0`). Recorders must carry the tuple as per-frame state (`PostFrame` working targets), never assume the lease.
- Common per-draw pattern [R `06492830`, `06493D50`, `062BA480`, `062B0FD0`]: `SelectRenderPhaseColorTargets(ctx,1,&target,1)` + `SelectRenderPhaseDepthTarget(ctx,0,1,0)`; `BindRenderConfigurationToContext` (or `ResolveRetailTechniquePassAndRecipe`) with the effect object; clear stale dirty slots (`ctx+74192`, `ctx+0x123C0` block); `RendererDrawAuto(ctx,3,0)` = 3-vertex fullscreen triangle, 1 instance; source sampled targets published through `RecordResourceAccessBookkeeping(ctx,0,res,range,131)` (read access code 131; writes use 133).

## 1. Step table, PO-16 (ranges 152, 156, 157)

| seq | call site | callee VA / name | effect / technique | work | inputs (producer) | outputs |
|---|---|---|---|---|---|---|
| 90 | 03847EDF | `PreparePostFxFrameConstants` | n/a | CPU frame constants, 3 range switches | stock CPU | constants ring (native constants owner) |
| 91 | 03847EF8 | `062BB670 RecordPostFxTonemapOverlay(a1,a2,rdx)` | none (CPU only) [R: no draw/dispatch/bind in 062BB670] | fills a 0x1C-byte-plus record `a2` (vec4 at +0, +0x10 vec3, easing curve from `g_retailStartupEasingCurveOwner[+24]`, optional HDR branch `g_retailHdrOutputEnable==1`, `sincosf`) | PO-01 exposure/tonemap constants, easing owner | record read later by composite (seq 95) |
| 92 | 03847F8C, 03847FC9 | `06479FE0 RecordPostFxPhaseComputePass(a1,a2,a3,a4,a5)` x2 | callback via `sub_6479FC0`, dispatched through `EmitRetailComputeDispatchStateFlush_AF2A0(ctx+1320..., 1,1, ...)`; compute item (effect `postfx` or `taa_utilities` family, pass not named in decomp) [I] | gate `gA3E9C98==0` (PO tsv). 1st dispatch targets `a2` (selected colour `*(a2)`); 2nd targets `RetailRow179C62DisplayRootBank+0x18` (`v95`) when set; both 1x? "compute" with `SelectRenderPhaseColorTargets(…,1,&v111,1)`; runs only if `RetailCameraJitterRecordArray[...+9665]==1` | `310 ?: 2E0` (tuple after PO-13..15, post-joins Q6 `03847F77-C9`); `[a1+12]` view | working colour (`a2`) and Row179 display root |
| 93 | 0384814C | `01FED3A0 RecordExposureAdaptationCompute` | effect `avgLuminanceCompute`, technique hash `b71584aa`, relative pass = recipe 15/16 (automatic) or 18 (explicit late/phase36) [R exposure_record.rs] | gate `gA3E9C98==0`; guarded by `D6FF3F0`. CPU adaptation math stays stock; GPU part publishes 2704-B and 124-B constants (`PublishTransientShaderConstantRecord`, 517/591), then `RecordScheduledItemComputeDispatch` (01FED3A0:698), and 3x `RecordEmbeddedPostFxLutBakeCompute(ctx+40232/39816/39400)` | scene colour/histogram via exposure inputs; `ExposureOwner` 16-B pair | exposure pair (persistent, `[a1+39392]=1`, `xmmword_CD260F8`); histogram/summary buffers |
| 94 | 03848176,03848194,038481B2,038481D0 ... 03848269 (x9) | `06492830 RecordPostFxLutBake(a1=postfx state, a2=layer record, a3=3D target or 0, a4=hdr flag, a5=extent)` | `postfx_lut` + `postfx_aces` (§2) | 9 LUT bakes, ranges 156, see §2 | ACES LUT (PO-02, `startup_postfx_aces*`), layer records `a2` (+2176 flag, +2180 count), exposure pair | 3D colour LUT images (`a3`) |
| 95 | 03848289 | `064939E0 RecordPostFxCompositeLayers(a1,2,a3,a4)` -> up to 3x `06493D50 RecordPostFxComposite(.., a1[4875..4877])` stored to `a1[4879..4881]` | `postfx` PS_Composite* (§3) | args `D6FF3F0, 1, [rsp+C0], BF0F200` | post colour tuple, LUTs (seq 94), tonemap overlay record (seq 91), bloom base (PO-14/15), exposure | `BF0F200` (separate 03FCFED0:947-977 target) / working image [R post-joins] |
| 96 | 038482AB | `062BADF0 RecordTurbulentDisplaceComposite(rdi)` | `TurbulentDisplace` (`ResolveRetailTechniquePassAndRecipe` at 062BAF88, draw 062BB0A3) | draws only if `[rdi+98]` or `[rdi+97]&1` and strength `[rdi+8]` != 0 | composite result, easing/displace noise slot | working image |
| 97 | 03848385 | `PreparePostFxFrameConstants` (range 157) | n/a | gate `gBF0D600==1 && gB3CF8F8==1 && gB3CF8F9==1` | CPU | constants |
| 98 | 03848397 | `062BB670 RecordPostFxTonemapOverlay` | CPU only | as seq 91 | | record |

## 2. `RecordPostFxLutBake` (06492830) — PO-16 x9 and PO-25 x2 (and job 30 step 6 x2)

Shape [R decompile]: `a3` non-null -> **compute arm** (`v163`): selects technique/pass from the per-state table `a1[v116+39096]` (index = `9*flag+10` base when `a3`, plus layer-variant `v114`); publishes a **2704-byte** constants record (`PublishTransientShaderConstantRecord(ctx, slot a1[+39202], v174, 2704)`), then `RecordScheduledItemComputeDispatch(ctx, x=(a5+7)>>3, y=(a5+7)>>3, a5)` so **groups = ceil(a5/8) x ceil(a5/8) x a5** with `a5` the LUT edge (3D image, per-slice z). `a3==0` -> **raster arm**: `SelectRenderPhaseColorTargets(…,0,…)` then one 3-vertex `RendererDrawAuto` with `BindRenderConfigurationToContext(effect[+3176/+3184], ctx, technique a1[v116+39216], …)`. Resource access: write 133 on `a3`, reads 131 on layer image slots (`a1[+39118...]`).

Programs (mounted effect archive, manifest ordinals) and reflection (reflect_probe) [R]:

| role | key | program | reflected bindings |
|---|---|---|---|
| bake LDR LUT | `335a73d82649dcd5` (946) | `postfx_lut:CS_BakeColorLUT_Custom` | SB0 `USER[2][0x28]`, SB1 `USER[2][0x20]`, **StorageImage D3 write** `USER[2]+0` |
| bake HDR LUT | `95a4cb6a471947f9` (947) | `CS_BakeHDRColorLUT_Custom` | same family [I, not probed] |
| bake HDR UI LUT | `a7336ca16a12e53e` (948) | `CS_BakeHDRUIColorLUT_Custom` | [I] |
| blend 4/8/16 | `c9f964be323776f1`, `0ef15792e86accdb`, `9769df9cfbd0a26f` (949-951) | `CS_LUT3DBlend4/8/16` | SB `USER[2][0x220]`, 4x SampledImage D3 (`+0x60,+0x0,+0xe0,+0x140`) with static linear sampler `[146,16773120,105906176,0]`, StorageImage D3 write `USER[2]+0x200` |
| blend + base layer | `d0e4a7dd…`, `8c36e0e0…`, `d53c8c47…` (952-954) | `…WithBaseLayer` | [I] |
| identity / single colour | `d184f4bca8799a65`, `df3f70f40ae1a336` (955-956) | `CS_LUT3DIdentity`, `CS_LUTSingleColor` | [I] |
| tonal adjustments | `0ce3613a…`, `b3e90f63…`, `1ce084af…` (957-959); grading adj `9ea5df63fce14c04` (960) | `…WithTonalAdjustments`, `CS_LUT3DBakeColorGradingAdjustments` | [I] |
| ACES bake (PO-02) | `postfx_aces` ordinals 936-945 | `CS_BakeCESLUT_*Shaper`, `CS_BakeACESWithGamutCompress*` | owned by PO-02, consumed here |
| raster fallbacks | `postfx_lut` PS 1921-1935 (`PS_LUT3DBlend4/8/16`, `PS_LUT3DIdentity`, `PS_LUTSingleColor`, `…WithTonalAdjustments`, `PS_VolumeLut*`) | draw arm | [I] |

Which ordinal each of the 9 PO-16 calls selects is **runtime data** (`a1[+39096..]` table, layer count `a2+2180`, flag `a2+2176`); the recorder must reproduce the engine's selection by running the stock CPU selection and only replacing publish/bind/dispatch, or by resolving the same `(technique hash, relative pass)` through `ResolveRetailTechniquePassAndRecipe` semantics [?]. Native owners: `ComputeProgram::prepare/record` (compute.rs) with a typed 3D `StorageImage` binding and `ComputeAccess::StorageWrite`; the LUT images are the engine's pooled 3D targets (`a3`, keyed volume cell per PO-02 note: format/extent from `startup_postfx_aces_volume.rs`), persistent across frames only where the engine keeps them.

Barrier order per bake: previous consumer of `a3` (composite sample, 131) -> compute write; then compute write -> next layer blend read (SampledImage D3) -> final compute write -> fragment read by composite (seq 95/179). Layer chain is sequential (each blend reads the previous bake's output); do not reorder.

## 3. `RecordPostFxComposite` (06493D50, 60 KB) and layers (064939E0)

[R] Fullscreen-triangle raster composite: `SelectRenderPhaseColorTargets(…,1,v448,1)` target = argument (`a4`/`a5`, working image) or resolved `rect` target when the rect argument present (06493D50:333-340, only that branch); `PrepareSelectedRenderTargets(ctx,255,0,0)` at :342; constants published via `PublishTransientShaderConstantRecord(…,448)` (**448 bytes**, :941); `sub_64959B0` helper for layers; `BindRenderConfigurationToContext`, `RendererDrawAuto(ctx,3,0)` at :1227. `RecordPostFxCompositeLayers` calls it 1-3 times (`a1[4875..4877]` records -> `a1[4879..4881]` results), chained: each result is the source of the next.

Programs: effect `postfx`, VS `VS_PassthroughComposite` (`34715b79f376d880`, ord 1814), PS family `PS_Composite{,NMB,Noise,NMBNoise,DM,NMBDM,NoiseDM,NMBNoiseDM}` (keys `3d77ffa5…`, `2264b3f9…`, `e4fc43a2…`, `23e8f4f6…`, `6b94c913…`, `e398bb8d…`, `550003ee…`, `0c208b3d…`; ord 1889-1896) and `…MaskedLUTs` (ord 1897-1900, key `74a75e4d…` etc.). Variant = bits (NMB = normal-motion-blur, Noise, DM = displacement/dirt mask, MaskedLUTs) set from the layer record [I]. Reflection of `PS_Composite` (`3d77ffa58da2d33d`): 25 resources: SB `USER[2][0x4d0]` (constants), SampledImage D2 `+0x480,+0x40,+0x440,+0xc0,+0x360,+0x4a0,+0x3c0,+0x420,+0x3e0`, D1 LUT-like `+0x180,+0x280,+0x60`, D3 LUTs `+0x460,+0x200,+0x2c0,+0x80,+0x3a0`, D2-array `USER[0]+0x200`, TexelBuffer `USER[2]+0x0` and `+0x10` (stride), SBs `USER[0]+0x40,+0x60`, `USER[2][0x4c8]`, `USER[2]+0x30`, `USER[2][0x4c0]`; samplers static (linear clamp variants). Binding order for typed binder: use reflected set exactly; do not guess slot semantics (the semantic of each D2 slot — scene colour, bloom, motion-blur, dirt, depth, exposure — comes from the stock slot writes in 06493D50 and is [?] until the recorder worker maps `ctx+25088/28800` slot tables).

Outputs: working post image tuple element (`BF0F200`/`BF0F208`/`BF0E1D0` by call site); render target format is the destination's own (0x1A for `BF0F208`, key `11403427`).

## 4. PO-16 turbulent displace composite / PO-25 turbulent displace

- `062BADF0 RecordTurbulentDisplaceComposite` (seq 96, 168, 174): conditional (see seq 96). Raster, `ResolveRetailTechniquePassAndRecipe` + `RendererDrawAuto`. [R]
- `062BA480 RecordTurbulentDisplacePass` (seq 178, `038534E4`): `RecordResourceAccessBookkeeping(131)` on source; `SelectRenderPhaseColorTargets(&v62)`; `Row180InternAltImBind(ctx, CD27EA0[2*[R15+100]+246])`; `ResolveRetailTechniquePassAndRecipe(g_TurbulentDisplaceEffect, ctx, pass = byte CD27EA0[234+[R15+100]], 0)`; blend-mode byte `ctx+74285=4`; draw 3 vertices. Effect `TurbulentDisplace`, 14+ variants `PS_TurbulentDisplace{Normal,Dissolve,Darken,Multiply,ColorBurn,LinearBurn,DarkerColor,Lighten,Screen,ColorDodge,LinearDodge,LighterColor,Overlay,SoftLight,…}` (keys `6bce03b8a370afa4` Normal ord 6712 … `b9351ebbe464a779` SoftLight ord 6725). Reflection (Normal): SB `USER[2][0x50]` constants, SB `USER[2]+0` (stride, per-pass table), SampledImage D2 `USER[2]+0x30` (scene), D2 `USER[2]+0x10` (noise/displace), static sampler. Blend mode selects the pass; target = selected colour arg; two inputs: previous composite result + displace texture from `RetailImOptionalContextImage` slot / `CD28264` slot pair (defaults `RetailDefaultBlackOpaque2dSlot`). Needs the same target the preceding composite wrote (read-modify-write via ping-pong: source and target must be distinct images, `BF0E1D0` <-> `BF0F208`) [I].

## 5. PO-25 steps (ranges 173, 174)

| seq | site | callee | effect | dispatch/draw | notes |
|---|---|---|---|---|---|
| 166 | 03852A20 | `BuildRetailRegularContextConstantPayloads` | CPU | | stock CPU; 2 range switches |
| 167 | 03852B7E | `06493D50 RecordPostFxComposite` | `postfx` | 3-vertex draw | arg4 `[BF0E1D0]`, arg5 `[BF0F208]` [R post-joins]; helper `sub_64959B0` |
| 168 | 03852E35 | `062BADF0 TurbulentDisplaceComposite` | `TurbulentDisplace` | conditional draw | |
| 169 | 03852F11 | `PrepareBlurFiltersPyramidLevels` | BlurFilters | **W3** | uses W3 pyramid prepare |
| 170 | 03852F7F | `RecordBlurFiltersPyramid` | BlurFilters | **W3** | PS `PS_GaussianPyramidAnalysisWithTonemapping` (`6ee14a76…`, ord 40) is the tonemapping variant [I], `PS_PassthroughCopyWithTonemapping` (`42911c70…`, ord 33) |
| 171 | 03853104 | `RecordBlurFiltersPass` | BlurFilters | **W3** | `plt_memcpy_8f67840` between; consumes pyramid, produces blurred image sampled by seq 173/176/180 |
| 172 | 03853183, 038531A4 | `06492830 RecordPostFxLutBake` x2 | §2 | compute (3D) | range 174; 1 range switch |
| 173 | 038531C4 | `064939E0 CompositeLayers` | §3 | draws | arg `[BF0F208]` (composite-layers ordinal 2) [R] |
| 174 | 038531DA | `062BADF0` | TurbulentDisplace | conditional | |
| 175 | 038531F1 | `062BB670 TonemapOverlay` | CPU | | record for seq 176/179 |
| 176 | 0385336F | `06495C20 RecordPostFxCompositeCompute` | see §6 | **no dispatch inside** | |
| 177 | 03853463 | `sub_12DE6D0` | [?] | | followed by `RecordResourceAccessBookkeeping` |
| 178 | 038534E4 | `062BA480 RecordTurbulentDisplacePass` | §4 | draw | |
| 179 | 03853532 | `06493D50 RecordPostFxComposite` | `postfx` | draw | supplies `[BF0F208]` and selected local `rcx` (fallback `rsp+280`) [R] -> **this is the candidate final write onto the selected output**; parity of the stage tuple decides |
| 180 | 0385356D | `062B0FD0 RecordMosaicPass(a1,a2,a3)` | `Mosaic` | draw | §7 |

Blur calls from W3: PO-25 uses `PrepareBlurFiltersPyramidLevels`, `RecordBlurFiltersPyramid`, `RecordBlurFiltersPass` once each (seq 169-171). PO-16 uses **no** blur. LUT-bake/composite/turbulent/mosaic/exposure are not part of W3.

## 6. `RecordPostFxCompositeCompute` (06495C20) [R, partial]

Not a dispatch recorder: the 29 KB body is texture/constant slot rebinding. It writes `ReplaceLegacyTextureSlotRefAndRelease` for ~13+ slots (`a1+38792..39188` slot-id table; slot value = `*(*(res+8)+40)` backing, default `RetailDefaultTransparentBlack2dSlot`), accumulates a **276-byte** constants block (`v195`, loop stride 20 bytes x 14 entries: min/max/scale pairs, lines ~840-880) and uploads it via `UploadAndBindTransientBufferViewDcb(ctx, slot a1[+39188], v195, 276, 276, 0)`. No `RecordScheduledItemComputeDispatch` or `RendererDrawAuto` inside; the consumer is the following draw/dispatch in the caller or `sub_12DE6D0`/`sub_12DE5A0` (seq 177). Contract: the native recorder publishes the 276-B buffer and updates the slot table state in the native binder; the GPU work is attributed to seq 177 and the next composite. Program/effect for the consumer: [?] — manifest has no `postfx` compute composite (only `postfx:CS_DepthUpscale` ord 935, key `db0928cbb39a1194`); `sub_12DE6D0` must be decompiled to name it. This is the open dependency of W5 (also needed by job-30 step 6 and PO-19).

## 7. `RecordMosaicPass` (062B0FD0) [R]

- Effect `g_MosaicEffect` (`BF0EFE0`): programs `PS_MosaicSimple` (`9f8f7aa16deda0be`, ord 635) and `PS_MosaicSmooth` (`9fd11ee37a0aac1e`, ord 636). Technique index = `g_MosaicEffect[3*(a1+4 != 0) + 2 + v21]`, `v21` = 2 if target format byte `a3+19==26`, 1 if 28 else 0.
- Reflection (Simple): SB `USER[2][0x20]` constants, SampledImage D2 `USER[2]+0` (source colour), static sampler linear clamp. Constants **16 bytes**: `{ a1[8] (f32), a1[?]/ (aspect = float(width)/float(height) of dword_BF0EFEA hi/lo), a1[0xC], 0 }` published through `PublishTransientShaderConstantRecord(…,16)` only when slot `HIWORD(BF0EFEA)` non-zero.
- Draw: `SelectRenderPhaseColorTargets(1,&a3)`, `SelectRenderPhaseDepthTarget(0,1,0)`, source = `a2` (read access 131, full range), `RendererDrawAuto(3,0)`, afterwards unbind (`SelectRenderPhaseColorTargets(0,0,0)`) and recompute inverse extent cells `ctx+0x12574/7C` from the tracked depth target. `a2` (source) != `a3` (destination): two distinct images; PO-25 order puts it last, so `a3` is the selected-output candidate with `a2` the composite result.
- Also called from job-30-side HDR UI composite (018E5815/018E587F) and PO-21 (0384D903).

## 8. Exposure (seq 93) native mapping

Existing: `exposure_owner.rs` (16-B exposure pair, `snapshot/bound_read/encoded_access`), `exposure_record.rs::record_exposure(frame, owner, rec, selected, view_210, event)` with `ExposureWriteEvent::{Late, Phase36{raw_bed2284}}`, recipe from `producer_state::exposure_branch(view_210, native_mode, phase36)` (automatic recipe 15/16, explicit 18, never 17/PSSR; mode5 automatic refused). Program identity check: effect `avgLuminanceCompute`, `technique_hash == 0xb71584aa`, `relative_pass == recipe`, dispatch groups `[1,1,1]`. Destination storage buffer is write-only in shader but admitted RMW with Initial16B fill. Reflected example (recipe class, `16de548a207d026b` ord 47 `ComputeAverageLuminanceFromHistogramCS`): SampledImage D2 `USER[2]+0` (scene), SB `USER[2][0x70]`, TexelBuffer `USER[2]+0x40` (stride), StorageImage D2 write `USER[2]+0x50`, StorageTexelBuffer write `USER[2]+0x30` [R; exact recipe-to-ordinal mapping is resolved by the recorder via `selected.program.identity()`]. W5 work: (a) wire `record_exposure` as step 93 with the CPU adaptation stores kept; (b) the 3 `RecordEmbeddedPostFxLutBakeCompute` calls inside 01FED3A0 are LUT bakes too and use the §2 path; (c) 01FED3A0 is also called from the regular callback `0113CA3B` (guarded `D6FF3F0`): one native implementation, two callers [R plumbing-b-2 T2].

## 9. Native owner map and order

Order inside PO-16: constants(90) -> overlay record(91) -> phase compute x2(92) -> exposure(93) -> LUT bake x9(94, serial chain) -> composite layers(95) -> turbulent(96) -> constants(97) -> overlay(98). Within PO-25: payload constants(166) -> composite(167) -> turbulent composite(168) -> W3 blur(169-171) -> LUT bake x2(172) -> layers(173) -> turbulent composite(174) -> overlay(175) -> composite-compute slots(176) -> `sub_12DE6D0`(177) -> turbulent pass(178) -> composite(179) -> mosaic(180).

| engine thing | native owner |
|---|---|
| compute items (LUT bake, exposure, phase compute) | `compute.rs ComputeProgram::prepare/record`, typed bindings, `ComputeAccess::{StorageWrite,StorageReadWrite}` |
| raster composites/turbulent/mosaic | `sv-shader` raster pipeline via the W8 shared raster path (fullscreen triangle, VS `VS_PassthroughComposite` ord 1814 for postfx; Mosaic/TurbulentDisplace PS with their own VS [?]) |
| constants (2704 B LUT, 448 B composite, 276 B composite-compute, 16 B mosaic, `TurbulentDisplace` SB `USER[2][0x50]`) | native constants publish; bytes must come from stock CPU records (the decompile fills them from engine floats; do not invent) |
| exposure | `ExposureOwner` + `exposure_record` |
| targets | `PostFrame` working targets (BF0E1D0, BF0F200, BF0F208) + selected output lease from `output_select::post_frame(view, lease)`; non-primary arms return named refusal (W11) |
| LUT images | pooled 3D targets from `startup_postfx_aces_volume` / per-layer `a3` |

Barriers (all through the existing access tracker, no private image barriers): every sampled source declared 131 before the draw; every colour target 133; compute storage writes followed by sampled reads need `COMPUTE -> FRAGMENT` image barrier with layout `SHADER_READ_ONLY`; ping-pong between BF0E1D0 and BF0F208 requires `COLOR_ATTACHMENT_WRITE -> FRAGMENT_SHADER_READ` between consecutive composites; exposure buffer `COMPUTE write -> FRAGMENT/COMPUTE read` before seq 95/167/179 sample it (and persistent for the next frame: GPU last use retires with the frame timeline).

## 10. Failure policy and verification

- Collect independent failures (missing LUT slot, missing program ordinal, unmapped slot) and report together; a skipped composite/mosaic must not be reported as success. Keep `RefuseOutput` for PO-16/PO-25 until seq 94, 95, 167, 179, 180 all record; PO-28/PO-26 promotion to `RefuseOutput` per U3 §3(b).
- Verification: `cargo check --release -p skylinevice-arena-host --tests` (exit code); focused normal boot checks the actual consumer: output image content after seq 179/180 and `02F5F0C0` sample; log per call (seq, technique, groups, constants size).

## 11. Open items

1. `sub_12DE6D0` / `sub_12DE5A0` identity and the compute consumer of `RecordPostFxCompositeCompute` (seq 176/177). Needed for W5 and U3 step 6.
2. Per-call selection of the 9 LUT bake techniques (state table `a1[+39096]`); probe or decompile `RecordEmbeddedPostFxLutBakeCompute`.
3. Slot semantics of `PS_Composite` resources (map `ctx+25088/28800` slot ids to reflected `USER[2]` offsets).
4. Which of seq 167/179/180 writes the selected output vs `BF0F208` (tuple swap parity; U3 Q1).
5. Phase compute (seq 92) pass/effect not named by the decompile; resolve through `PrepareRenderPhaseComputeInputs` item at `sub_6479FC0`.
6. Unprobed keys marked [I] above need `reflect_probe` before binders are authored.
