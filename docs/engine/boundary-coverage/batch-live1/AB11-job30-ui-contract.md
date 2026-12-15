# AB11: W11 job 30 UI side (implementation contract)

Static mapping, read-only, no code changed. Job `02DA4F70` RecordRetailOrderedUiCompositePass_Phase30Job, UI half. Builds on U3 (`U3-job30-contract.md` §1, §5, §6), AB5 (LUT bake / composite compute), AB6. Sources: `target/pseudoc/02/02DA4F70.c` (line numbers below), `05/05251F00.c`, `06/0647F440.c`, `02/02F5F0C0.c`, `01/018E4600.c`, `06/06492830.c`; worktree `G:/sv-wt/integ` (`post/native_post/{job30,output_select}.rs`, `ui/startup_sf_*`, `ui/startup_ui_composite.rs`, `ui/startup_alternate_output.rs`, `post/startup_composition.rs`); F16 spec. Tags: [R] read, [I] inferred, [?] not established.

## 0. Findings that change the U3 plan

1. **The step-6/7 gate is `v509`, not the bank alone.** `v509 = *cell` (`02DA7CBB` alt-output array cell if secondary enable == 1, else `g_orderedUiSourceCell5C0` if `5B8 == 1 && !(B3 == 1 && TransientMode != 1)`; pseudoc 349-362). `v509 == 0` jumps to `LABEL_389` (2246), which skips step 6, step 7 and the tail `02F5F0C0` (`v387 = 0`). On the retained single-output SDR menu path both flags are 0 [R `startup_ui_composite.rs` header], so there job 30 reaches **no `02F5F0C0` and no range 183**. Only steps 8 (QR, ordered banks, `sub_5251F00`) always run (2412-2430).
2. **`sub_5251F00(0)` is a no-op; `(1)` is the fade-draw wrapper.** Pseudoc 05251F00: with arg 0 it takes `LABEL_49` and returns; with arg 1 it draws `RetailFadeDraw 08C10070` (the full-screen fade rectangle) onto the targets from §4. It is the same fade owned by `ui/startup_ui_composite.rs` (`08C10070`, blend id `HIWORD(0AF0AD80)`). So `sub_5251F00(1)` after `DrawOrderedUiRecordBanks(0)` = fade over the UI. Its second half is the third caller at `031B6DDB` (menu path), already native there.
3. **The `02F5F0C0` arm job 30 takes is the HDR / scene-colour arm, never the regular pass-92 arm** [I from 1; [?] until a live row]. Source is `v509` (explicit, non-null), destination is null. Inside `02F5F0C0` the `0E7BBBB4 == 1` branch (`SetRetailImDrawModeAndInputs(.., 5, ..)`, pass 28 `CS_BLIT_UI_SDR_TO_BACKBUFFER`) is the arm that exists with `v509`; `v509` non-null with `0E7BBBB4 == 0` falls to the pass-92 `default_pos_cpv_tex` composite with a non-null source (still `startup_composition` semantics, but with source = `v509` image, not the regular-callback owner `+0x28`). F16 §0 lists `02DA797B` x1 live; the arm bytes (`0E7BBBB4`, `0E7BBAAC`, `5B8`, `B3`) at that sample are not recorded [?] (U3 §7 Q3 stays open).

## 1. Order of the UI half (stock) and native owner per step

| # | VA / site | Callee | Gate | Native owner today | W11 action |
|---|---|---|---|---|---|
| 5a | `02DA550F..02DA739D` (pseudoc 478-2236) | `BuildRetailRegularContextConstantPayloads` 478, then the ordered-UI bank passes below | always (478); bank block gated by `dword_CD27E70` (`07`: count > 0) | none (job30.rs omits by name) | see §2 |
| 5b | `02DA739D` (2243) | `PrepareSelectedRenderTargets(ctx, 15, 0, 0)` | `[a1+5588] & 4` | none | no GPU work (attachment select on console ctx); keep omitted, named |
| 6 | `02DA73FC`, `02DA74D7`, `02DA74F9`, `02DA7523..02DA766E` (2247-2336) | `SwitchRetailLegacyCommandRange(183)`; `RecordPostFxLutBake 06492830` x2; `RecordPostFxCompositeCompute 06495C20`; `sub_12DE6D0 012DE6D0` x2 | `v509 != 0 && (bank[34992] != 0 \|\| (i32)bank[34996] > 0)`, `bank = UiCompositePostBank 0CD4E270 + 73296 * HIDWORD(RetailUpdateThreadBufferIndex 0E6B6FE8)` | gate and range select exist (`job30.rs::ui_composite_post_bank_has_work`); recorders none | §3 |
| 7 | `02DA7683` / `02DA797B` (2339-2400) | `MarkRetailOrderedUiRenderCallback(0)`; `CompositeRetailSelectedColorIntoOutput 02F5F0C0 (v387, 0)` | callback returns true; arm by ctx `74284 == 1` (state push) | `startup_composition.rs` (pass 92) and `startup_alternate_output.rs` K7/K8a (`05309677`, pass 28) | §4 |
| 8a | `02DA7836` | `sub_5251F00(0)` | none | n/a (no-op) | nothing |
| 8b | `02DA783B` | `DrawRetailQrCode 0647F440` | `QrResourcesRequests[1966 * (1 - QrResourcesRequestSelectorRva)].byte == 1` (87-89) and the QR registry key `0x7FE3724A` found in the title dictionary (95-135) | none | §5 |
| 8c | `02DA784x` | scheduler once-byte (`RetailFrameSchedulerOwnerOnceByte`, `sub_3E53970`), `RetailFrameSchedulerEnableByte = 1` | CPU | stock CPU | none |
| 8d | `018E4600` (call `02DA7860`) | `DrawOrderedUiRecordBanks(0)` | none | `ui/startup_sf_*`, `startup_ui_composite.rs`, `startup_alternate_output.rs` (menu owners) | §6 |
| 8e | `02DA7876` | `sub_5251F00(1)` | `qword_E7688D8 != 0`, `(DC90BE0 == 0 \|\| [DC90BE0+20] == 0)`, `BYTE1(g_fadeBlendId)`, fade alpha nonzero (`AF0AD78+0xC`) | `startup_ui_composite.rs` fade (menu) | §6 |
| 9 | `02DA7907..02DA7A5E` | span submit, `PopRendererStateStack`, tail `02F5F0C0(v387, 0)` if `v387 && secondary==0` | `v387 != 0` | as step 7 | §4 |

(The ordering between 8a-8e matches pseudoc 2412-2430; `sub_5251F00` args 0 then 1.)

## 2. Step 5a: ordered-UI bank pass block `02DA550F..02DA739D`

Pseudoc 478-2236; **not mapped to any native owner** (job30.rs: "omitted by name"). Reconstructed sub-blocks, in order [R unless noted]:

| sub-block | pseudoc | Content | Native counterpart | W11 decision |
|---|---|---|---|---|
| constants | 478 | `BuildRetailRegularContextConstantPayloads(ctx)` | CPU, stock runs | none |
| turbulent-displace / `DeadEyeTargets` rectangle | 480-1480, gate `dword_CD27E70` (payload table `CD27530`, 1824 B copy, `CD27E92..E98` slot ids, `byte_CD27E90`) | `ActivateCameraForRendererWorker(v536,1)` 583; `ActivateViewportCameraConstants` 635; `PublishTransientShaderConstantRecord` 737; `BindTurbulentDisplaceConstants` 825; `ResolveRetailTechniquePassAndRecipe(g_DeadEyeTargetsEffect, ..)` 829; `ReserveRetailTransientVertexStream` 863 (36 B x N rectangles); `ApplyRetailRectanglePassAndDrawState` 1365; `RolloverRendererCommandContext` 1390 | partial: `RecordTurbulentDisplacePass` family is AB5 §4 (PO-16/25), the ordered-UI one is a **separate call site** reading `CD27530`; `startup_ui_menu_graphics::im_rects` for the rectangle submit | **[?] whether `CD27E70 > 0` ever in the first world** (a 1824-B payload copy under a count; looks like the Dead Eye / target-reticle effect list [I]). Decision: do not build a recorder first; log the count once (`observe_once`), and treat `> 0` as a named refusal of this sub-block only (U3 rule: draw wrong thing, so refuse, not guess). |
| UI movie capture submit | 1482-1600 | `BindRenderPhaseDefaultState`; semaphore waits 1499-1531; `SubmitRetailUiMovieCaptureToRenderer(v458, v536, 0, 0)` 1570/1578 | none; CPU queue + semaphore | gate `[BF032C0+416] != 0` (movie capture in flight). Stock CPU run; the capture submit enters the same ordered UI primitive ring (`ProcessRetailUiOrderedPrimitiveRing`), so draws land via `startup_sf_hal_draw` once §6 retarget exists. [I] |
| Bink / footage ordered blits | 1589-1975 | `FinishRenderPhaseComputePass` 1601, `sub_260E610(1/0)` 1603/1788, `sub_6E38DB0(C342E90,0,2)` 1696, `ReplaceLegacyTextureSlotRefAndRelease`, `sub_64FE920` colour-quad draws (alpha from `xmmword_BF6DF04`) 1858-1905, `PedSamplerStockReplayCall(E7BB800)`, `FrameEndDeferredMutationUnlock` | none | gates `byte_C342E3A == 1`, `BYTE13(xmmword_BF6DF04) == 1`; all menu/movie only [I]. Defer; refuse by name if a gate is true in the first world. |
| range 178 tail rectangle | 1986-2092 | `SwitchRetailLegacyCommandRange(178)`, `BindRetailRotatingFrameConstantRows_1208090(ctx,54)`, `RunImmediateRectangleFallbackBranches`, `FlushRenderPhaseFrameConstants`, `PopRendererStateStack` | `startup_ui_menu_graphics::im_rects` (menu) | same IM rectangle owner as the menu; target = §4. |
| 02DA7xxx defaults | 2124-2236 | `BindRenderPhaseDefaultState` x4, `sub_11EE4D0(0, 68/4/132/72/8/136)` x6 | console ctx state | omit by name |

W11 scope for 5a is **observation only**: log which sub-block gates are true (`CD27E70`, `BF032C0+416`, `C342E3A`, `BF6DF04+13`) once, join against the first-world boot, then pick recorders. Do not guard stock CPU; refuse only the GPU effect (named).

## 3. Step 6: range 183 `UiCompositePostBank`

Runs only if `v509 != 0` (finding 1). Sequence [R 2247-2336]:
1. `SwitchRetailLegacyCommandRange(183)`, `memset(v536, 0, 1392)`, clear ctx `74284` push byte.
2. `RecordPostFxLutBake(D6FF3F0, bank+32816, *(D6FF3F0+38968), 0, 33)` at `02DA74D7`; `RecordPostFxLutBake(D6FF3F0, bank+39440, *(D6FF3F0+38992), 1, 33)` at `02DA74F9`. Args per AB5 §2: a1 postfx state, a2 layer record, a3 3D LUT target, a4 hdr flag (0 then 1), a5 extent 33 (33^3 LUT). Same program family as PO-16 x9 / PO-25 x2 (`postfx_lut` + `postfx_aces`, compute).
3. `RecordPostFxCompositeCompute(D6FF3F0, 3, bank+10160, 0, 0)` (`06495C20`): per AB5 §6 a slot-rebinding body (13+ slots, `ReplaceLegacyTextureSlotRefAndRelease`), **no dispatch inside**; the consumer is the following `sub_12DE6D0`.
4. Select target `v404` (alt array cell, else `5C0` when ordered-UI source applies, else 0), then `sub_12DE6D0(v536, &v532, BF0F0F0, tex, 30, qword_B3D1508)` and `sub_12DE6D0(v536, &v532, v404, tex, 25, qword_B3D1510)` with `RecordResourceAccessBookkeeping(.., 131)` between (read access on the bookkeeping resource). `012DE6D0` is the compute dispatch (AB5 open Q1: identity not recovered here; use `target/pseudoc/01/012DE6D0.c`). Dispatch 1 reads the LUT/composite inputs into `BF0F0F0` (post working image, AB5 `[BF0F208]` family), dispatch 2 writes `BF0F0F0` into `v404` = the **ordered-UI source image** (`v509`).

Native owner (AB5 W5 code, shared; one recorder per call-site role, no new compute program):
- `post/native_post/rec_ui_composite_post.rs` (new, disjoint) with `register_ui_post_bank(...)` called from job30 step 6 (not a PO id; job-30 scope hook).
- LUT bakes: reuse the AB5 `RecordPostFxLutBake` recorder with a1 = bank-relative state; no PO state machine. Two instances, ordered hdr flag 0 then 1, extent 33.
- `sub_12DE6D0` x2: reuse `compute::ComputeProgram` (typed bindings). Destination = lease for `v509` from `ui/startup_alternate_output.rs` (its ordered-UI colour / `[0BF1A5C0]`); source `BF0F0F0` from the post owner (AB5 post working image). Declare barriers via `ImageReadiness` (storage write for dispatch 2, sampled read in step 7).
- Missing lease for `v509` or `BF0F0F0` => named refusal of step 6 (not success), keep range 183 selected. Collect independent misses together.
- Gate: native step 6 stays dormant until `selection.ordered_ui_source` (output_select) **and** the arm in finding 3 is confirmed by a boot row.

## 4. Steps 7/9: `02F5F0C0` wiring and output target

- Step 7 (`02DA797B`, via arm `74284 == 1` push at 2352-2371 or not): `CompositeRetailSelectedColorIntoOutput(v387 = v509, rsi = 0)`. Step 9 tail (`02DA79xx`): same call, only when `v387 != 0 && secondary == 0`; for secondary == 1 the **regular callback's** arm B `0113D9D4` composites instead (so job 30 never composites alt-output twice).
- Destination null => inside `02F5F0C0` the fallback selects `E7BBB58[E7BB968]` (or `g_retailSceneModeSelectedColorTarget` when `0E7BBBB4 == 1 && TransientMode == 1 && fs:-0x418 != 0`). In `output_select.rs` terms: `ColorArm::SelectedOutput` (primary lease) or `ColorArm::SceneModeSelected`.
- Source = `v509`: `ColorArm::OrderedUiSource` / `AlternateOutput` color cell (the **source**, not the destination). Today `output_select.rs::select` conflates them: `selection.color` for `v509 != 0` is the *source arm*, and the destination is derived separately inside `02F5F0C0`. W11 must keep two fields: `source: Option<SourceLease>` and `destination: DestLease`.
- Native owner choice (existing owners first):
  1. `0E7BBBB4 == 1`: `startup_alternate_output.rs` K7 composite `regular_output(image, Some(colour), tls)` / `startup_ui_composite.rs` `018E484E` pass-28 blit [R]. It already takes `colour` explicitly; pass `v509`'s image.
  2. `0E7BBBB4 == 0` and source non-null: `post/startup_composition.rs`. Today it samples the regular owner `+0x28` view through `4FA5D763` with a null destination (primary lease). Extend `CompositionInput` with an explicit **source lease** (the K7 `colour`), keep pass 92 / side record 27, 3-vertex triangle, blend from `StartupBlendPreset6StateId`. Destination remains the typed primary acquisition (null `rsi`).
- Barrier: source is written by step 6 dispatch 2 and by Scaleform draws (§6) as an attachment; declare `COLOR_ATTACHMENT_WRITE -> SHADER_READ` on the source before the composite, then `COLOR_ATTACHMENT_WRITE` on the destination (existing `COLOR_STAGE`/`COLOR_WRITE` consts in `startup_composition.rs`).
- Boot confirmation (director): log `v509 != 0`, `0E7BBBB4`, `0E7BBAAC`, `5B8`, `B3`, `TransientMode` at the `02DA7683` entry once; this resolves finding 3 and U3 Q3.

## 5. `DrawRetailQrCode 0647F440` and `sub_5251F00`

**QR** [R pseudoc 87-389]: gate `QrResourcesRequestsRva[1966 * (1 - QrResourcesRequestSelectorRva)].byte == 1` (the request armed by `InitializeRetailQrCodeRenderResources`), then looks up the QR texture/effect entry (dictionary key `0x7FE3724A` in the frame dictionary chain), `SelectRetailQrDrawTarget` (label 197) which picks the target, `SelectRenderPhaseColorTargets(ctx, v28 != 0, v78, 1)` (251) and `SelectRenderPhaseDepthTarget(.., 0, 1, 0)`, `BindRenderConfigurationToContext` x2 (335/347), then **one** `RendererDrawAuto(3 vertices)` (389): a full-screen/viewport triangle sampling the QR image. Not in `ui/` or `post/`; it does not enter `01A1FFA0`, so it is not a Scaleform batch (U3 §5 guess corrected). Decision: gate normally false in the first world (QR is a platform/account request armed by the platform layer) [I]. W11 implementation:
- Log gate byte and `QrResourcesRequestSelectorRva` once. If 0: nothing to do.
- If 1: new `ui/startup_qr_code.rs`, one graphics pass via `sv-shader` (technique from `InitializeRetailQrCodeRenderResources`, to be read from `06/0647F3F0.c`), 3 vertices, target = the §4 selected output (alt output / `5C0` / primary), no depth. Until then refuse by name (never silent success).

**`sub_5251F00`**: see finding 2. Native: no new owner; `startup_ui_composite.rs` fade `08C10070` must be invoked from this site with target from §6 (same target expression as step 8 `v37/v45/v53/v54`: alt output cell, else `5C0` under `5B8 == 1 && (B3 != 1 || TransientMode == 1)`, else **null = keep current target**). Gate is CPU data; the fade is drawn only when the title requests it.

## 6. Scaleform HUD draws onto the selected output, `startup_sf_default_target` retarget

Chain (U3 §5 [R]): `DrawOrderedUiRecordBanks(0) 018E4600` -> record vcalls -> Scaleform `Display` -> `BeginDisplay 00514670 -> 0050E380` default RT -> ordered primitive queue -> `00513D50 ProcessRetailUiOrderedPrimitiveRing` -> `01A1FFA0 DrawRetailUiPreparedPrimitiveBatches` (HAL `DrawProcessedPrimitive`, `startup_sf_hal_draw`).

Facts:
- The record banks drawn at step 8d are **the pre/post-HDR banks with order < 10000** (the `>= 10000` ones belong to the alternate-output callback `05308C40`, F16/startup_alternate_output). `018E4600(0)` epilogue composites again via `02F5F0C0` when `!arg && (Secondary \| HdrOutput)` (`018E484E`; with arg 0 it is the HDR/second-output composite; this is the job-30 composite for the `v509 == 0` frame, so **step 7 and `018E4600(0)` never both composite onto the same source**: step 7 requires `v509 != 0`, the epilogue runs the `CompositeRetailOrderedUiHdrOutput` arm [R 018E4600 71-88]).
- `startup_sf_default_target.rs` (cut at `0050E3BE`) currently asks "the selected regular pass's colour and depth records" and hands them to stock `0050E700`. In job 30 those must be **the job-30 step-4 targets**:
  - `v509 != 0`: the `v509` source image (K2 attachments of `startup_alternate_output.rs` already bind such an offscreen colour (+depth) for the HDR route).
  - `v509 == 0`: the primary output (`ColorArm::SelectedOutput`, lease `(output generation, slot)`) + depth `TemporalInput08` / `OptionalDisplayDepth` per `DepthArm`.
- Retarget design: add a thread/job-scoped override cell (`JOB30_UI_TARGET`) set by `job30.rs` after step 4 (`Option<{colour record, depth record, lease}>`) and cleared at `end_job`. `startup_sf_default_target` reads it first; if set, builds the RT holder from those records, else falls back to the regular pass. Record identity for the regular callback is a keyed factory record (`0A398CF8` colour / `0A398D78` depth over backing `0A398C50`); for job 30 the equivalent is an engine view record adopted for the selected output lease (use `skylinevice_adopt_regular_target`-style adoption on the primary lease; **[?] whether a keyed view record already exists for the primary** — the primary is not a factory-made regular target, so this adoption is the main new work).
- The `01A1FFA0` batches then draw into the ordered UI target; the only difference is the attachment, which already goes through `rendering_attachment` / `reuse_attachment` in `startup_ui_composite.rs`. Keep the same `scaleform_shaders_base/base2` programs (VS 102/106, PS 119/127), blend and viewport; none change.
- Load op: on the primary the UI must **load** (not clear) the world image; on `v509` follow the K2 clear of `startup_alternate_output.rs`.
- End of range 178: Scaleform draws are in range 178 (`SwitchRetailLegacyCommandRange(178)` at 1987/2029, `02DA5123`); `ctx.select_range(RANGE_UI)` exists in job30.rs. The ordered-bank draws (8d) and the fade (8e) are recorded in whatever range `018E4600`'s internal switch leaves; no 183 involvement.

## 7. Non-primary `output_select.rs` arms

| Arm | Cell | Native lease | Used by | W11 action |
|---|---|---|---|---|
| `AlternateOutput { index }` | `[0E7BBB68] + 8*index`, `0E7BBAAC == 1` | none | secondary output (`0E7BBAAC == 1`) | named refusal until a second swapchain/alt target exists in `startup_alternate_output.rs`; `step 6/7/9` are all skipped (refuse) and the regular-callback arm B `0113D9D4` also refuses [R F16 §0] |
| `OrderedUiSource` | `[0BF1A5C0]`, `5B8 == 1` | `startup_alternate_output.rs` K2 offscreen colour (+depth) in transient mode 1 ("published scene colour `[0BF1A5C0]`", mode 0: regular target of `05307B86/05307ECE`) | job-30 steps 6, 7, 9; Scaleform target | expose `fn ordered_ui_source_lease() -> Result<SourceLease>` from `startup_alternate_output.rs` (it already owns the image); register it in `output_select::frame_record` instead of `Err` |
| `SceneModeSelected` | `[0BF1A5B0]`, `0E7BBBB4 == 1 && TransientMode == 1 && fs:-0x418 != 0` | the scene target of the HDR route | destination of `02F5F0C0` null-dest fallback | same lease as K2 mode 1 colour; map `SceneModeSelected` to it |
| `Unresolved` | needs guest TLS `fs:-0x418` | n/a | job thread without guest TLS | keep named refusal; fix by reading `guest_tls()` for the job thread |
| depth `OptionalDisplayDepth` | `[0BF1A5C8]` | scene depth of the scaled route | any non-full-res / scaling mode / secondary | map to the native scene depth lease; `TemporalInput08` already via post owner |

Implementation in `output_select.rs`: split `OutputSelection` into `{ destination: ColorArm, source: Option<ColorArm>, depth }` as in §4, keep the `select()` decision table unchanged (it matches `02DA5231..02DA5390`), and make `frame_record` return a lease for `SelectedOutput`, `SceneModeSelected` and `OrderedUiSource` only through the `startup_alternate_output.rs` lease accessor.

## 8. Implementation order (single W11 owner, serial)

1. **Observe** (log-once, no behaviour): at `02DA7683` log `v509`, `0E7BBBB4/BAAC`, `5B8`, `B3`, `TransientMode`; at `02DA550F` log `CD27E70`, `BF032C0+416`, `C342E3A`, `BF6DF04+13`; at QR entry log gate byte. Boot once; this decides whether steps 6/7 and the QR are live at all.
2. Scaleform retarget: `JOB30_UI_TARGET` cell + `startup_sf_default_target` read; set for `v509 == 0` first (primary + depth); verify the HUD appears on the primary (consumer: presented image).
3. `sub_5251F00(1)` fade site and `DrawOrderedUiRecordBanks(0)` invocation from job30.rs through the existing menu owners (step 8 in stock order: QR, banks, fade).
4. If step 1 shows `v509 != 0`: `OrderedUiSource` lease, `startup_composition` explicit source, step 6 recorders (needs AB5 W5 `RecordPostFxLutBake` recorder + `012DE6D0` identity), then steps 7/9.
5. QR pass only if its gate is true.

Verification per step (director boots once per batch): `cargo check --release -p skylinevice-arena-host --tests`; HUD visible on the presented frame (step 2); fade pixel on a fade title (3); `02F5F0C0` source sample non-black on the composite destination (4).

## 9. Open items [?]

1. Live bytes for `5B8`, `B3`, `0E7BBBB4`, `0E7BBAAC` at `02DA7683` (finding 3).
2. `012DE6D0` identity/shape (AB5 Q1), `CD27E70` first-world value, `CD27530` payload meaning.
3. Whether a keyed engine view record exists for the primary output (needed by `startup_sf_default_target`).
4. QR gate in the first world; QR technique (read `0647F3F0`, `InitializeRetailQrCodeRenderResources`).
5. Fade `sub_5251F00` float gate (`vucomiss` on `AF0AD78+0xC` lost in pseudoc; take from `site 05251F00` bytes before coding).
