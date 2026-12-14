# F09-job11-sky-scatter: render job type 11 `03256CB0`

Static map. Binary `8864ed04...679a`, text VA = file offset - 0x4000.

Method note: `mcp__zword__*` was not exposed to this worker. I used the Zword CLI (`tools/zword/retail.py decompile/lookup/site`, bodies in `target/zword/ps5-retail/<VA>.c`) and Hex-Rays `target/pseudoc/`. The CLI cannot decompile `019784F0`, `06427780`, `0642B830` or `06428460` because they are unnamed. `site 019784F0` shows valid prologue bytes (`554889e5...`). Those four are covered from Hex-Rays only. Verify them with MCP `decompile` and `assume_entry:true` when available.

## 0. What job 11 is

- **Name is wrong.** `03256CB0` is not a first-person weapon or red-dot pass. It is the **alternate-view (second-viewpoint) scene phase** that runs on the render thread.
  - `names.tsv` calls it `FirstPersonWeaponRedDotRenderPhase_ExecuteJob`, a name inherited from the enqueue vslot.
  - `01917080` is the vslot-14 `BuildDrawList`. It enqueues job type 11 on `RenderJobQueue` through thunk `03256CA0`. `sv-frame/job_table.rs:32` carries it as `FIRSTPERSON-WEAPON`, ranges 88, 90, 104, 107..111.
  - It shares its template with job 13 (`02E51B10`) and job 14 (`0120B340`). All three call `sub_120E540` (callers `0120B36A`, `02E51B3E`, `03256CDE`, `032599A9`). The name "RedDot" is only the vslot label.
- **Body.** Zword reports 4576 lines. It contains these stages in order:
  1. Stage 11: scattering proxy boxes, the alternate-view water/SR call, volume compute.
  2. Stage 12: particle prerender.
  3. A tail that holds the sky dome, volume compute passes (froxel-style), SR passes and SR denoise.
- **Entry sequence (`03256CB0`).**
  - It calls `sub_120E540(job, 0xB)`, the stage-11 begin. It later calls `sub_120E540(job, 0xC)` for stage 12.
  - Stage-stop gate: `*(g_afd68b0+0x18)==stage && (*(g_afd68b0+0x10)&0xFD)==1` calls `RenderPhaseContextEndAndPublishTicket(1)`. This is a debug phase stop. `g_afd68b0` is at AFD68B0.
  - A per-thread console context `[fs:0]-0x28` is read at the first line. In world it is null, so the whole body is unowned.
  - Progress marker at the entry: `sceAgcCbReleaseMem(ctx+0x12610, 0x28, ..., 0x2F3633CA)` at `03256EC8`. Live: 121 executions in run5, so the job runs once per frame.
- **Current coverage.** The job is skipped as Unowned.
  - `sv-frame/src/frame_graph/jobs.rs:149-153`: `REFUSED_JOBS` is empty. The comment names "first-person weapon 11/13/14" as renderer jobs without an owner.
  - The result is that no native object produces the volumetric scattering volume, the alternate-view water, the sky dome or the SR passes.
- **Tail compute inputs.** The tail's volume compute is also reached from `03837D00` post-frame and from MainView through `0369E590`. Compare with `L22.md`: `06427780` and `0642B830` use the same effect.
- **Single effect.** The volume passes in this job all use `g_ScatteringTransmittanceSystemEffect`, FXDB `scattering_transmittance_system`. Only the sky dome uses `g_SkyDomeEffect`.

## 1. Pass table

"Live" below means a run5 sample at that call site, from `backwalk/live-edges.tsv` and `run5-console-sites.tsv`. Many gates cannot be read statically.

| # | Operation | Producer / call site | Position | Live |
|---|---|---|---|---|
| P0 | Phase begin, camera and RT select (`SelectRenderPhaseColorTargets`, `SelectRenderPhaseDepthTarget`, `PrepareRenderPhaseComputeInputs`) | `03256CB0` entry | stage 11 | yes (121) |
| P1 | Optional pre-state block, gated by `g_d827a04` | body, `0x5A` range switch, `ActivateCameraForRendererWorker` | stage 11 | unknown |
| P2 | Scattering/transmittance proxy box draw | `06424640` at `032579EF` | stage 11 | yes (9 samples; `q88lQ+GP5Yk` at `06424C25` x121) |
| P3 | Alternate-view water + SR block | `065153B0` at `03258012` | stage 11 | no edge seen |
| P4 | 1-D compute dispatch from the rotating-lane count | `RecordScheduledItemComputeDispatch` at `0325E24D` (74 of 121 frames) | stage 11 | yes |
| P5 | Indirect dispatch with `g_cdc6a60` | `DcbDispatchIndirectWithStateFlush` at `03258D2E` (`CtB+A9-VxO0`, x121) | stage 11 | yes |
| P6 | Water-gated block | zword 1292..1373 | stage 11 | unknown |
| P7 | SR-gated block | zword 1374..1459 | stage 11 | unknown |
| P8 | Volume compute A and B (`06427780` x2) | `0325979B`, `032597FE` | stage 11 | live edges inside (`0642834B`, `06427FB9`) |
| P9 | Phase end | `EndRenderPhaseJob` zword 1738 | stage 11 | yes |
| P10 | Stage 12 particle prep | `011FEE30` (`0325A5DB`, x7), `0814CC10` (`0325A601`, x3), `PrepareParticleComputeUsingPackedTable` | stage 12 | yes |
| P11 | Particle prerender light block | `BuildAndPublishParticlePrerenderLightViewBlock` (`00820AE0`) at `03258499` | out-of-line | yes (1) |
| P12 | Stage 12 end | `EndRenderPhaseJob` zword 2260, `0326004F` | stage 12 | yes (3) |
| P13 | SR chain + volume build `06428460` | `0325A9ED` / `0325A995` / `0325A9C9` | tail | SR yes (3) |
| P14 | Volume compute chain (11 passes + 32-slice loop) | zword 2396..3560 | tail | partly |
| P15 | Sky dome | `019784F0` at `0325BA3D` | tail | yes (15) |
| P16 | `063C7780` instanced draw (arg 1) | `0325C7EF` | tail | no |
| P17 | `2299C0`, `RecordRetailSrLightDependentCompute` | zword 3285 | tail | no |
| P18 | Other `0325F...` dispatches | `0325F64F` (x121), `0325F73C`, `0325F767` | tail | yes |
| P19 | `EndRenderPhaseJob` | zword 4260 | tail | yes |

### P2: scattering proxy boxes (`06424640`, 251 lines, Zword partial)

1. **Producer and site.** Called from `03256CB0` at `032579EF` (live x9), bracketed by `sub_11EC600` (`0325799C`, `032579E3`) and `PopRendererStateStack`.
   - Gate: none in the caller. The draw happens only when the box count is non-zero (`if (count != 0) EmitRetailInstancedIndexedDraw`).
2. **Inputs.**
   - Box table index: `idx = ((fs:-0xF0 & 6) == 0) ? WeatheringFrameTextureIndex : 1 - WeatheringFrameTextureIndex`. Table at `0xBDCAE80 + idx*0x368E0`.
   - Box count: u32 at `0xBDCB2A4 + idx*0x368E0`.
   - Active records start at `0xBDCB2B0` with stride 0x200. Byte 0 is the active flag.
   - Instance records on the stack: 0x88 bytes each. Index at +0x0, float 1.0 at +0x80 (`0x3f800000`).
   - Texture slot swaps: `g_be45428 <- g_be44d38`, `g_be4542a <- g_be456c0`, `g_be4542c <- g_be456b0`.
   - Constant view: `g_be45498 = UploadAndBindTransientBufferViewDcb(ctx, slot, recs, count*0x88, 0x88, 0)`.
3. **GPU work.**
   - Effect `g_ScatteringTransmittanceSystemEffect`. Technique `g_be45378`, pass 0x40 (decimal 64), via `sub_6424CC0`. The Rust side already pins this as selector 2, variation 64, VS (0, 2595), PS (1, 2903).
   - Fixed state: `StartupColorMaskAllStateId` (u16 at +0x12228), `g_a918b84`, `g_a918b86`, primitive type 4 (triangle list, +0x1222D), no vertex streams, index buffer `g_Row181IndexRoot36` at ctx+0x124C8.
   - Draw: `EmitRetailInstancedIndexedDraw(ctx, indexCount = g_be45c60, instances = boxCount, 0, 0)`.
4. **Outputs.** The attachments are those selected by the phase before the call. The writer target is the scattering transmittance volume. The consumers are the volume passes in P14 and the lighting passes.
5. **Coverage.** `sched/startup_row181_scattering.rs:1-70` builds the pipeline only. Its header says "No draw registration: the producer must supply the actual attachments, resource-path bindings, index/instance counts and ordered recording scope."
6. **Change.** Register the draw from the job-11 native owner. Supply attachments, `g_be45c60` and the box count from the table above. Cut at the `03256CB0` entry (whole job) rather than at `06424640`, because the attachments are chosen by the phase.
7. **Open.** `g_be45378` value (the Rust code assumes selector 2), `g_be45c60` value, box count per frame, attachment formats.

### P3: `065153B0` `RecordAlternateViewWaterAndSrPasses` (2257 lines, called once, from `03258012`)

- **Gates.**
  - Water block skipped when `MainViewWaterModeByte != 1 || (MainViewWaterEnableFlags & 1) == 0` (zword lines 221 and 1582).
  - SR passes under `g_retailSrMasterEnable == 1 && RetailSrRuntimeEnable == 1`.
  - Debug-flag branches use `g_bf6dd21`/`g_bf6dd25` bit 2 with `RendererPostDeviceFlag`.
- **GPU work.**
  - Water: `g_WaterMicroGeomRendererEffect`, `ResolveRetailTechniquePassAndRecipe`, `PublishWaterPatchGenerationConstants`, `WaterSurfaceDetailDrawPass(g_bf63db8)` x2, `sub_62C8CB0`, `sub_62CC870`, `sub_62CA910`, `sub_62C93B0`, `sub_62CBCD0`.
  - Async compute: ACB epoch wait `DcbWaitFrameEpochAndTicket` at `06517FB9`, `sceAgcAcbWaitRegMem(..., RendererFrameEpoch, 0xFFFFFFFF, 0x190)`, release at `06519757` with its own job pointer.
  - SR: `RecordRetailSrComputeSequence(2)`, then the full SR set (trace, conditional, light-dependent, scene-bound, post-trace, single, denoise, prepass).
  - Also `sub_63C7780(ctx, 2, x, g_b99c4f4+g_b99c504+g_b99c514)`.
- **Coverage.** Water has native paths for the main view (`prim/startup_water_draws.rs`, `native_mainview/water_raster_fixed.rs`). Nothing owns the alternate view.
- **Open.** Whether `MainViewWaterEnableFlags`/`MainViewWaterModeByte` are true in the live run. Whether the alternate view really renders a second viewpoint, or whether the water views are shared with main.

### P5 / P4: dispatches

- `0325E24D` (live 74 of 121): `RecordScheduledItemComputeDispatch(ctx, (n+63)>>6, 1, 1)`. `n` is the u32 at `g_RetailRowPassInputRoot + 0x29544 + idx*4`, idx from `*(g_e791228+1)`. Zero skips the dispatch. This is zword 1155. The VA association to that line is inferred from sample counts and run order, so confirm it with `site`.
- `03258D2E` (live 121): `DcbDispatchIndirectWithStateFlush(ctx, g_cdc6a60, 0)`. The indirect args buffer is `g_cdc6a60`. The producer of its contents was not found in this family.

### P8: `06427780` volume compute (725 lines Hex-Rays)

- Called twice (`0325979B`, `032597FE`) with `BindRetailInterfaceRotatingFrameConstantRows(ctx, 0xB)` first.
- Technique `byte_BE45378`. Resources: `qword_BE45568`, `qword_BE45560` (dispatch size from this image's dimensions >> mip), `qword_BE45558`. Slot ids `word_BE4546A`, `word_BE45488`.
- It dispatches via `RecordScheduledItemComputeDispatch`. The group count is `(((w >> mip) == 0) + (w >> mip) + 3) >> 2` in z. Six dispatch sites; live edges at `0642834B`, `06427FB9`.

### P14: volume compute chain (zword 2396..3560)

All through `g_ScatteringTransmittanceSystemEffect`: pass index = `(effect+0xC68)[name_byte] >> 15 & 0x1FF` selects the technique. The record is 24 bytes (`+0xC70`). The pass object is `(effect+0xC60)[record.byte5]`.

- Technique name bytes: `g_be45378` (BE45378), `g_be45379`, `g_be4537a`.
- Pass ordinals relative to `g_be45378`, computed from the code offsets (`(off-5)/24`):

| Ordinal | Zword line | Ordinal | Zword line |
|---|---|---|---|
| 56 | 2441 | 29 | 3386 |
| 13 | 2485 | 61 | 3445 |
| 14 | 2507 | 40 | 3486 |
| 60 | 2733 | 41 | 3501 |
| 59 | 3189 | 62 | 3224 |
| 28 | 3380 | 0x40 (64) | P2 draw |

- Slice loop at 2769: technique `g_be4537a`, ordinals 31..0. The inner call is vtable +0x68 (bind pass) and +0x170 with `g_volumeGridRoot_06418001`, stride 0x20. It runs only when `g_b536d20[g_e6b6fec] != 0`.
- Dispatch dims at 2735 (vtable +0x168): `((w+3)>>2, (h+3)>>2, (dim==3) ? (d+3)>>2 : 1)`, from the image record `qword_BE454E0[g_be45b74*...][1]`, fields +0x38/+0x3A/+0x3C, dimension byte +0x3E.
- Volume images: `g_volumeGridAlias_06418001`, `g_volumeGridAlias_0641817D`, `g_volumeGridRoot_0641817D`, `g_bf03170`, `g_be45898`, `g_be457f8`, `g_be45528/538/548`.
- Every slot id is a u16 (`g_be4546a`, `g_be4546c`, `g_be453f6`, `g_be453f8`, ... `g_be454b2`) bound with vtable +0x98/+0xD8/+0x198/+0x1B0/+0x298/+0x2B8.
- Gate at 2832: `[fs:-0xF0 & 6]==0 ? 0xBF0BFB8 : 0xBF0BFC0 != 1 && g_a912c54 != 0`.

### P15: sky dome `019784F0` (1795 lines Hex-Rays, entry `019784F0..0197A7E3`)

- **Call.** `03256CB0` calls it as `sub_19784F0(0, 0x1000100)` at `0325BA3D`, live x15. Other callers: `02D744A6` (`02D73FC0` ambient classifier phase 18), `06473D79`, `0647737C`. It runs stock CPU.
- **Gates.** `v16 <= 0xFFFFFF && !qword_D51BD60` skips the draw. With flags 0x1000100 it does not skip. Mode 0 with flag bit 0 adds a second draw through `qword_D51BCD8` and `sub_197AB70`.
- **GPU work.**
  - Effect `g_SkyDomeEffect`, technique byte `byte_D51BC38`. The pass object comes from `(effect+3168)[(effect+3184)[tech>>15 & 0x1FF]+...]`.
  - `BindRenderConfigurationToContext(0197A7F0)`, then `SubmitDrawableGeometryVariants(qword_D51BD60, ..., 65281, 0)`.
  - Constants through `PublishTransientShaderConstantRecord` (`00090520`, 29 live) and `BindRetailRotatingFrameConstantRows_1208090`.
  - Slot swaps use `word_D51BD1C..D51BD48` and `RetailSceneColorWritableCompanion`.
- **Output.** Written into the scene colour (`RetailSceneColorAttachment`).
- **Coverage.**
  - `0197A7F0` already has a native owner: `prim/startup_config_bind.rs:246` (`skylinevice_render_config_bind`). Run5 lists it as partial-entry.
  - `00090520` and `00920B80` have native callees.
  - The sky drawable goes through the native geometry path.
- **Change.** Keep `019784F0` running stock inside the new job-11 owner, with the native config bind and geometry callees. This is stock CPU that does not touch the console context directly. Refuse nothing here.
- **Open.** Mode argument range, `qword_D51BD60` (sky drawable) value in world, and whether the drawn sky reaches the main view target.

### P16, P17: `063C7780` and `2299C0`

- `063C7780` is the MV-15 instanced draw (`passlist.rs:305`, seq 242, x16). Here the job calls it once with argument 1 at `0325C7EF`, behind `v745 != 0` and the `g_bf6df00==0 && g_bf6df11==1 && g_bf6df10==0xFF` gate.
- `sub_2299C0` followed by `RecordRetailSrLightDependentCompute` has no live samples. The laser light manager gate is probably off.

## 2. Outputs and consumers

- Scattering volume textures (`g_volumeGridRoot_*`): read by the lighting passes in MainView (MV-xx) and by the volumetric composite.
- Sky: scene colour of the alternate view.
- Water: the water surface targets `g_bf63db8` and the SR inputs.
- SR outputs: read by the SR denoise in the same job and by the next frame (`g_b3f4640`).
- Phase tickets: `RenderPhaseContextEndAndPublishTicket`, `EndRenderPhaseJob` (`011F61E0`, live x3) and the `053C3D40` ticket (backwalk L39 says uncovered).
- A native owner must publish the same tickets and CbReleaseMem labels or later waits stall.

## 3. Native plan

- **Owner.** Add one native job owner for `03256CB0` in `sv-frame/src/frame_graph/jobs.rs`, replacing the Unowned route. Order of work: P2 draw, P8 compute, P14 chain, P10 particle prep, P13/P15/P16 tail.
- **Why one owner.** The attachments, rotating-lane constants and range switches are chosen by the job. Hooking `06424640` alone leaves the attachments unknown.
- **Stock CPU.** `019784F0`, `sub_11EC600`, `PopRendererStateStack`, `FlushRenderPhaseFrameConstants` only touch engine state. Let them run once the context is non-null.
- **Refusals.** None proposed. The job is a RENDERER job with no CPU-visible output besides the tickets.
- **Shared with F-families.** `06427780` and `0642B830` share the effect with `03837D00` (F08). SR calls (`0632D750`, `06335820`, `06332F60`) belong to F03. `053C3D40` belongs to F07.

## 4. Open facts (runtime reads)

Use `svtrace` probe lines of the form `name main:VA field=...`.

1. `g_be45378`, `g_be45379`, `g_be4537a`: read bytes at BE45378..BE4537A.
2. Box count: u32 at `0xBDCB2A4 + idx*0x368E0` at `032579EF`. Index count `g_be45c60`.
3. Water and SR gates: bytes `MainViewWaterEnableFlags`, `MainViewWaterModeByte`, `g_retailSrMasterEnable`, `RetailSrRuntimeEnable`, `g_b3f3e91`. At `03258012` and `0325F64F`.
4. `g_d827a04` and `g_d827a00` at job entry (`03256CB0`).
5. `g_cdc6a60`: indirect buffer contents at `03258D2E`.
6. `g_b536d20[g_e6b6fec]`: slice-loop gate. `g_a912c54`: gate at zword 2832.
7. Sky: `qword_D51BD60` and `byte_D51BC38` at `0325BA3D`. Arguments `rdi`, `rsi`.
8. Whether alternate view results are visible, i.e. which target the job renders into.
9. Which VA the zword line 1155 dispatch belongs to (`0325E24D` vs `03258D2E`).
