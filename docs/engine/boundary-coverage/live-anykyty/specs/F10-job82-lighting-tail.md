# F10-job82-lighting-tail: job 82 `RenderFrameLightingAndWeatheringTail` 0315CB80 (thunk 0315CB70)

Method note: the `mcp__zword__*` tools were not exposed to this worker. All claims come from the Zword CLI export
(`py -3.12 -B tools/zword/retail.py decompile`, files `target/zword/ps5-retail/{0315CB80,06321410,01352640}.c`), Hex-Rays
`target/pseudoc/06/{065082A0,06508F40,06321410}.c`, wave-1 rows (`live-backwalk.tsv` L13/L18/L24/L37, `run5-console-sites.tsv`) and the
Rust sources. `0315CB80.c` is 4449 lines, `analysis=partial`, with many `__opaque` AVX/AGC sequences. Section line numbers refer to that export.
The instruction-byte `site` check was not run. Everything marked "static" is unverified against the bytes.

## 0. Job shape
- Job row: `sv-frame/src/frame_graph/job_table.rs:78`: type 82, `job_fn 0x0315CB80`, family `VISIBILITY-PHASE-2(types68-82)`, `agc_imports 7`, ranges 50,51,52, body 145392 B. Thunk `0315CB70` (`RenderJobPhase82_JobThunk`).
- The body begins with `BeginRetailEffectRenderPassJob(rdi, 0x52, 0)` (l.303) and ends with `EndRenderPhaseJob` (l.2290, mid-body) plus a long tail ending in a tail call to `RowPassBindBlockBuilder_08210420` (l.4367).
  So the function is several phases in sequence, not one pass. `rdi` is the job context. `[rdi+0x5e00]` is a u16 flag word. Per-thread ctx is `[fs:0]-0x28` (null in world).
- Pass-list position: job 82 is not in the MV pass list. Its callees MV-side (`0633AA60/B210/B760`) are MV-06 (seq 21/22, 24/25, range 68) and MV-16 (seq 268, range 82, `036B97EE`) rows in `native_mainview/passlist.rs:84-88,331`. The wave-1 note that job 82 runs the weathering trio is NOT supported: 0315CB80 never calls `0633AA60/B210/B760`. It calls the **post-drain weathering effect** itself (phase C below) and `TrackWeatheringTileResourceAccess` (l.1828).
- `06508F40` is reached only inside phase F. It calls `064ABF40`, `064ACBD0` (the MV-15/16 lighting-group helpers, `L24`) and `064AD440`.

## Phase table (in code order)

### A. Indirect probe / temporal grid compute (l.303-900)
1. Producer/call site: inline in 0315CB80 under `if (IndirectProbeComputeEnabled == 1)` (l.307). Callees: `CameraActivationContextOnlyEntry` (l.652), `BindRetailRotatingFrameConstantRows_1208090(ctx,0x2b)` (l.653), `PrepareTemporalGridBankResources 06321410(IndirectProbeResourceBankIndex)` (l.654), again with `1-bank` when `g_b3f2f51==1` (l.656-657). Live: console sites `06321DF8` (122 samples), `06321B19` (120), `063219CF` (2) in 06321410. `0315F053`/`031621CA` ACB waits and `031637DF` ReleaseMem live (120-121).
   - Gates (VA from the export symbol names; absolute VAs not rechecked): `IndirectProbeComputeEnabled`, `g_b3f2f50/51/55/56/57/58` (bytes), `g_a3e9c98` (weak cell, non-null routes through vtable `9d7b210` slot 0, a debug-scope hook). Live: the block ran (06321410 live, 120+ samples) so `IndirectProbeComputeEnabled==1`.
2. Inputs: bank index `IndirectProbeResourceBankIndex`; resource tables at `0B3F27D0[bank^1]` (accessed with flags 0x83, full range), `0B3F27E0[bank]` (0x85, subrange from `+0x12 u32`/`+0x16 u16`), sampled slot `g_b3f2c66` (u16, slot = value>>2, bank sub-slot = value&3), effect `g_IndirectLightProbesEffect` (`+c60` stage table, `+c68` technique word table indexed by `IndirectProbeTechniqueSelector`, `+c70` pass records of 24 B, pass pointer `+0x318`), grid sizes `g_c06GridDimensionsPacked^2*g_b3f05e4`, `g_b3f06c0^2*g_b3f06c4`, `g_a90e33c`, `g_b3f2f5c`, `g_a90e358/350/3c4/3c8/3dc/3e4`, `g_b3f0704`, `g_c06VolumeSliceCount`, `g_c06IndirectLightingVolumeRoot`, volume extents u16 `g_b3f2d1a` (legacy vertex/args id, access flags 0x99), `g_b3f2d08`.
3. GPU work: `g_IndirectLightProbesEffect` technique selector `IndirectProbeTechniqueSelector` (hash field `0x90f` bitfield extract of the technique word: pass index). Dispatch counts come from CPU values (`WriteComputeScalarArguments l.992`, `RecordScheduledItemComputeDispatch` l.742, `plt_sceAgcCbDispatch` l.1467 with `(v277&1)`). Dimensions are derived from the grid dimension globals above, not from a GPU args buffer (for the grid part). Unresolved: exact per-dispatch group counts (AVX `__opaque` at l.316-330, 480-583).
4. Outputs: temporal grid bank images (`0B3F27D0/27E0`), consumed by MV-02/08/10/11 indirect diffuse and probe passes in MV (`L13`), and next-frame bank flip.
5. Coverage: none for 06321410 or this block (`producers.tsv`: "No installer/crate hit"). Probe compute is claimed for MV passes only (`native_mainview`). Cut: owner at `0315CB80` phase A entry (inside the `IndirectProbeComputeEnabled` branch; `06321410` is the clean callee boundary, the 0x2b constant-row bind precedes it). Needs a native probe-grid owner that mirrors the MV-08..10 probe route. 06321410 itself only does access bookkeeping and slot binding (`L13`), so it must run stock CPU or be refused only when `[fs:0]-0x28` is null (it is, in world: per AGENTS.md rule (b) the bookkeeping calls `RecordResourceAccessBookkeeping` need the console ctx. Native replaces it with resource-state tracking).
6. Open: per-dispatch group counts; whether `g_b3f2f51==1` live (the bank^1 call). Probe: `name main:06321B19` and `main:06321DF8` second-call count per frame; read `[0xB3F2F51]`, `[0xB3F2F50]`, `[IndirectProbeResourceBankIndex]`.

### B. Weathering post-drain compute (l.900-1240; consumers `TrackWeatheringTileResourceAccess` l.1828)
1. Inline under no obvious gate (the code at l.920 is straight line after phase A). Selector `g_weatheringSelector0` indexes `g_postDrainWeatheringEffect` technique table (`+c68`), pass record at `+c70 + 24*bits[0x90f]`, stage `+c60[rec+0x7d]`, constant row pointer stored at ctx+0x12198-class field (`v98[0x2433]`).
2. Inputs: `g_weatheringIndirectArgsAlias`, `g_weatheringTileListAlias` (slot `g_b3f53e0`), `g_b3f53b0`, `g_b3f53c8`, `g_weatheringTileFlagsUavViewRecord` (+8 resource), `g_weatheringDepthTextureRoot`, tile counts `g_weatheringTileCountX/Y`, `g_weatheringAccumulateSourceObject`, `g_d6fabc8/abd0/abd8/abe8`, `g_b3efae0`. Resource accesses `sub_21e210/220e40/2205b0/2083e0/208620` (access-state helpers, flags 5, 3, 1).
3. GPU work: dispatch `((tileCountX+7)>>3, (tileCountY+7)>>3, 0x40)` via `RecordScheduledItemComputeDispatch(ctx, ..., 0x40)` (l.1000, CPU-derived, matches the MV stage-three generator formula in `startup_weathering_driver.rs:18-20`). Scalar constant: `((v95>>shift)>>1)+7` pushed with `WriteComputeScalarArguments` (4 B). After it: `ProcessDeferredRendererOperations` (l.1078), `SortRetailDeferredOperationRecords` (l.1064), `plt_sceKernelWaitEventFlag` (l.1119, wait on 0x21 mask), `plt_sceAgcAcbWaitRegMem` (l.1154, ACB barrier), `PublishTransientShaderConstantRecordAcb` (l.1234), `RetailAcbCondExecHelper_B76890` (l.1429), `SubmitAcbSpanAndReserveTicket` (l.1474), `PublishComputeCameraTransformAndProjection` (l.1395), second `CbReleaseMem` label (l.1536). Live: `0315EEC3` ReleaseMem and `0315DED9`/`0315D802` dispatch samples 120-121.
4. Outputs: tile flags/list/accumulate used by MV-06/MV-16 weathering frame driver `0633B760` (draw variants) and the lighting accumulate.
5. Coverage: MV-side weathering is native (`startup_weathering_driver.rs`, `startup_weathering_compute.rs`, `startup_row180_weathering*.rs`). Job-82 phase B has no owner; `startup_row180_c06c09.rs:92,110,122` lists `0315CB80` as a reader of the C06/C09 roots only (publication readers, not an owner).
6. Open: exact gate for the second (ACB, async) dispatch sequence (l.1119-1500, `__opaque`). Read `[g_weatheringTileCountX]`, `[g_weatheringTileCountY]` at `0315DED9`.

### C. Depth pyramid `BuildSceneDepthPyramid(0)` 01352640 (l.2191)
1. Call site `0315CB80` l.2191 (wave-1: site `03160113`), gate `((u16)[rdi+0x5e00] ^ 0xff) & 0x28 == 0`, i.e. bits 3 and 5 of the flags word both set. Live: yes (run5 sites `013530E0` x726, `01352B80` x363 = per-mip dispatches under `k3GhuSNmBLU`).
2. Inputs: `g_DepthPyramidEffect` (stage table `+c60`, technique table `+c68`, pass `+c70`), `DepthPyramidDefaultTechnique`, `DepthPyramidSampleInputSemantic`, `ScreenSizedMipViewTargetRoot+8` (screen-sized mip target), `TemporalReconstructionInputReference08+8` (+0x28 slot token), `DepthPyramidWholeView`, `DepthPyramidSampledMipViews`, `DepthPyramidStorageMipViews`, `g_b3efcb8/cc0/cc8`, `g_b3efdbe..dc4` (u16 slots). Calls `BindRetailRotatingFrameConstantRows_1208090(ctx,0x3c)`. Access flags 0x85 per mip view.
3. GPU: per-mip compute dispatch (726+363 samples / frames ~121), extent buffer bound, techniques selected via first-pass index by clamped per-axis reduction (`depth_pyramid.rs:115`). Writes the mip chain; reads scene depth.
4. Consumers: SSR/SR, depth processing (phase D), cascade work, volumetrics in MV.
5. Coverage: `sched/depth_pyramid.rs:1` (+`depth_pyramid_images.rs`) follows the recorded **job 65** depth lists only. Header: "This producer does not claim either scheduler job." The 0315CB80 call at l.2191 has no owner: wave-1 L18 "native" was about the job-65 path. Exact change: add the job-82 (`flags & 0x28 == 0x28`) route to `depth_pyramid.rs` `list_flags` (call-site `0315CB80:03160113`, cut at `01352640` entry as for job 65). Stock CPU of the engine's per-call setup runs; refuse only the AGC dispatches (rule b).
6. Open: whether job 82 list_flags reproduce the job-65 lists. Probe `name main:01352640 rdi=...` and read `[rdi_job+0x5e00]`.

### D. `sub_1203ff0` + `EndRenderPhaseJob`/`BindRenderPhaseDefaultState` (l.2263-2292)
Gate `g_bf6df00==0 && g_bf6df11==1 && g_bf6df10==0xff` for the bookkeeping at l.2264. `FlushRenderPhaseFrameConstants` is called before each rollover check. Pure CPU phase bookkeeping, runs stock.

### E. Dispatch/draw group at l.2338-2530 (g_a3e9c98 tagged region): `sub_64a71b0` (l.2375/2426), `modff`, integer divide; chooses a tile subdivision from frame size. Unresolved; contains CPU dimension math and a legacy vertex/args id `g_postDrainWeatheringLegacyVertexId` (u16, validity test `(id-1) < RendererResourceRegistryCapacity`). `RendererCopyRegion` l.611 copies 0xb0 B (resource `0xb3f4f20`) into the weathering legacy buffer. Open: not decomposed here.

### F. Studio-shot / legacy command-range block (l.2557-2640, only if `g_bf1f6a0 == 2`)
1. Call sites of the helpers: `065082A0` from `03160B5B` and `03160C3A` (the two branches ThirdFinishWeakCell==0 / !=0), `06508F40` from `03160B6A` and `03160C49`. Chain per branch: `SwitchRetailLegacyCommandRange(ctx,0x32)`, `65054A0`, `6506980`, `6507840`, `6507D60`, `65082A0`, `RunWeatheringContext3DAliasAccess`, `6508B40`, `6508F40`, `6509020`, then `SwitchRetailLegacyCommandRange(ctx,0x33)`.
   Gate `g_bf1f6a0 == 2` (byte). Live: only 2 samples at `0650859C` (1 frame pair), so true rarely or only at the probe; `g_bf1f6a0` observed 2 in only those frames (sample count is the only evidence).
2. Inputs of 065082A0 (Hex-Rays, complete): `Row180NestedSubsurfaceThirdCell`, `g_DeferredStudioShotEffect` (`+0xc60..` tables at `+3168/3176/3184`, pass index from `byte_A91E9DC>>15 & 0x1ff`), resources `qword_BF1FB48` (read UAV, `+0x38/+0x3a` u16 = width/height at +56/+58), `qword_BF1FB50` (slot token `word_BF1FC04`), `qword_BF1FB58` (`word_BF1FC06`, 16-slot sampled), `qword_BF1FB60`, constant `ymmword_BF1E130` low float published through `PublishWorkerRenderDimensions` (x=y).
3. GPU work: one compute dispatch `RecordScheduledItemComputeDispatch(ctx, (w+15)>>4, (h+15)>>4, 1)` with extent from `[BF1FB48+8]` image record (u16 at +56,+58), CPU values; then `sub_64AB0F0` / `sub_64AB6C0(cell, img[+40], ((w>>mip)+3)>>2, ((h>>mip)+3)>>2)` (BC-block-size dims, mip from `(+18>>1)&0xF` of `qword_BF1FB58`), followed by `FlushRenderPhaseFrameConstants`. It is the deferred "studio shot" (photo) subsurface/lighting pass. 06508F40: `RecordResourceAccessBookkeeping(BF1FB80)`, `64ABF40(cell, img+40, 1)`, `64ACBD0(cell,1)`, `64AD440(3, cell, img+40, BF1FB78, BF1FB48)`, then `FlushRenderPhaseFrameConstants`.
4. Outputs: `BF1FB58` image consumed by `64AB6C0` and `06509020`; shared with MV-15/16 lighting-group helpers.
5. Coverage: none. `064ABF40/064ACBD0` are MV-owned (native_mainview). Because the gate is photo/studio mode and live evidence is 2 samples, give lowest priority: native route keyed on `g_bf1f6a0==2` at `0315CB80:03160B5B/03160C3A`; until then the stock CPU continuation is refused (rule b: needs console ctx).
6. Open: what sets `g_bf1f6a0==2` live (read `[g_bf1f6a0]` and `[0xBF1FB48]` image record at `0650859C`).

### G. Water epoch sources (l.3474-4270)
Gate `g_bf5f4e3==0 && MainViewWaterModeByte==1 && (MainViewWaterEnableFlags&1)`; helpers `VisitWaterEpochSourcePairs` (l.3491), `VisitWaterEpochInputs` (l.4243), `FlushDeferredOpsAndSignalTicketLabel` (l.3494), ACB wait (l.3514), `CbReleaseMem` (l.4264). This is the wet/water update that `water_jobs::wet_update` implements (`native_mainview/water_jobs.rs:330`, wired at `startup_frame_graph_jobs_facade.rs:301`, only when the dispatcher returns `SkippedUnowned`). Not re-mapped here (separate family).

### H. Tail: RT scene resource prep + row-pass bind block (l.4290-4367)
Gates: `g_cdc79e0==1`, then `[fs:0]-0xf0 & 6` selects `g_bf6dd20&4 && RendererPostDeviceFlag==1` (non-stereo?) or `g_bf6dd24&4`; `g_bdb7ab2==1`; `g_laserLightManager_candidate` state (`[+0x2b]|[+0x27]`, `[+0xd8][+0x45]==0`). If neither condition set, `PrepareRetailRtSceneResourceAccess` runs; then tail call `RowPassBindBlockBuilder_08210420(g_bdb7ab2 gated)`. `RowPassBindBlockBuilder` is wave-1 L30, live 13 samples, owned in `native_mainview`.

## Also in job 82 wet_update today
`water_jobs.rs:330-350` runs `depth_processing::record` (job-82 depth processing: nine output slots `0B3EFAB0, FAA4, FAA8, FAB2, FAA6, FAAE ...`), then `water_wet_record::record`, then `native_lighting::cascade_route::record_queued`. These are not the same as phases A-C above. Depth processing is a distinct pass (`depth_processing.rs:1`).

## Weathering trio (MainView side, for reference)
- `0633AA60` Dispatch... (MV-06 seq21/24, live 121 via `0633B0F3`), `0633B210` (`0633B2D1` ReleaseMem), driver `0633B760` (bin/args generation `0633CA6A`, classifier `0633C15A`, indirect draw `0633D9EF` DrawWeatheringVariantIndirect). Owned by `startup_weathering_*` (driver header doc l.1-20). Many uncovered callee sites (`run5-uncovered-sites.tsv` 0633B7F7..0633BDED `ReplaceLegacyTextureSlotRefAndRelease`, 0633B807 `DeclareConditionalPhaseSampledInputs`, 0633B812 `06519E20`). Not part of job 82.

## Recommended native change order
1. Depth pyramid job-82 route (phase C): smallest, existing owner, evidence live.
2. Probe grid temporal bank (phase A): largest GPU effect, 06321410 bookkeeping must be replaced by native state tracking.
3. Weathering post-drain compute (phase B) reusing `startup_weathering_compute.rs` pass data.
4. Phase F (studio) last.
Wet update (G) stays native. Keep `wet_update`'s `SkippedUnowned` gate and add routes in the same function (`water_jobs.rs:330`).

## Open facts for a runtime read
- `[rdi+0x5e00]` for job 82 at `0315CB80` entry (gates phase C).
- `[0xB3F2F50..58]`, `[IndirectProbeResourceBankIndex]` and `[g_a3e9c98]` (phase A, 06321410 calls).
- `[g_weatheringTileCountX/Y]`, `[g_weatheringSelector0]` at `0315DED9` (phase B).
- `[g_bf1f6a0]`, `[0xBF1FB48]+8` image record at `03160B5B` (phase F).
- Probe lines: `name main:06321410`, `name main:01352640`, `name main:065082A0`, `name main:06508F40` with `rdi` and `[rdi+0x5e00]`.
