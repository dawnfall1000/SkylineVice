# top-phase: render.phase + render.scene walk (read-only static)

## Headline structure
The frame is NOT one function. There are three layers (all observed):
1. **Scheduler callback roots** (CPU worker records `{fn,0,0,thunk}`, run via `ApplyRetailQueuedRenderCallbackRecord` 08BD4040, 20 callers): `RenderRetailRegularCallback` 0113C130 (record built at 053081DE in `HandoffToRetailRegularRenderer` 05307AC0), `RenderRetailStartupCallback` 05309A50, `RunRetailSchedulerFrameCallbackFirst` 06F64750, `...Third` 06F705E0 (job type 0x40), `RunHairKeyBankTransferCallback` 06F684C0, `FinishRetailAlternateOutputRenderCallback` 05308C40. All call `RunInitialFrameSetup` 0318C870 first (5 callers) -> `SetupInitialFrameTargets` 01988680 -> `BeginRendererFrameRecording` 019889D0 (frame epoch, 3 label banks 0E3BEE18, DcbJump from first legacy range).
2. **RenderJobQueue phase jobs** (the real world render). Global `RenderJobQueue` [0E6B70A0]: record freelist (+1168, count +1152, cap 0x2F), ring (+80.., index +1104, count +1112, cap 128), serial +16. A job record is `{dep+0, fn+8, arg+16, (type<<32)+24, serial+32}`. Producers are phase-class vtable slots (`ViewObject_Slot70_EnqueueFrameJob` 01912260 is MainViewObject vtbl A1BAB80+0x70) or the helper `EnqueueRenderJob` 08BBCEA0 (only 3 direct callers: types 18, 10, 37). I found 51 enqueue sites by scanning the ELF for the inline record write (`movabs $type<<32`) near RenderJobQueue refs plus the 3 helper callers; the table below is **complete for sites using the immediate-type pattern**, type 10 (fn 647AAD0, via helper at 01917478) was not resolved to a job body. Each job body is wrapped in `BeginRenderPhaseJob` 011E6BB0 / `EndRenderPhaseJob` and starts with `SwitchRetailLegacyCommandRange` 011F5120 (command-range index = what the console DCB range is).
3. **Sinks** (bottom-up agents own them): `SwitchRetailLegacyCommandRange`, `PrepareSelectedRenderTargets` 01989580, `EmitRetailComputeDispatchStateFlush_AF2A0`, `RendererDrawAuto`, `RecordScheduledItemComputeDispatch` 00920B80, `RolloverRendererCommandContext` 011F7180, `RendererCopyRegion` 0026A900, `PublishTransientShaderConstantRecord` 00090520, `DcbWaitFrameEpochAndTicket`, `FlushDeferredOpsAndSignalTicketLabel`, `ProcessDeferredRendererOperations` 000227E0.

## Regular callback order (observed, decompile of 0113C130)
pacing spin (usleep 1 ms until TSC tick changes) -> lifecycle gate (mode 2..5 retire/teardown arm vs 1) -> admission CAS `g_retailRegularRendererAdmissionState` 0->4 -> `RunInitialFrameSetup` -> `RunRetailRegularPostAdmissionOwner` 000B55E0 -> decoration_blend (`ProcessRetailDecorationSceneLists`, byte lock at +1684) -> rotating constants -> `SwitchRetailLegacyCommandRange(ctx,187)` -> `BuildRetailRegularContextConstantPayloads` -> postfx spline bake `28710B0` -> (mode 5) `RenderFrameWithTemporalReconstruction(-1)` -> attachment select (transient mode `0E384158`: 1 = scene attachments 7/3 `[0BF1A5C0/0BF1A5C8]`, 0 = handoff pair `[0AFAEDF8/0AFAEE10]`) + `PrepareSelectedRenderTargets(255)` + `ClearRetailBoundRenderTargets` -> mode-15 rect-list prepass -> `RenderRetailOrderedUiOrMovie` -> `RenderRegularUiOverlayTraversal` -> `CompositeRetailSelectedColorIntoOutput` 02F5F0C0 -> `FinishRetailRegularFrameAndRunCpuTail`. State-2 arm: no encode/submit, `RetireFrameStampRing(-1)` and frees the handoff pair.

## Job table (type = job-record type; encl = enqueue function (nearest prologue, static); slot = vtable cell holding it)
| type | encl | slot | job fn (thunk resolved) |
|---|---|---|---|
| 1 (0x1) | 1912260 | A1BABF0 | vtbl slot | 369E590 Row180C08ReaderFunction5 |
| 6 (0x6) | 1911910 | A1BB8D0 | vtbl slot | 11F7C30 sub_11F7C30 |
| 7 (0x7) | 1911630 | A1BB9A0 | vtbl slot | 11ED730 sub_11ED730 |
| 8 (0x8) | 19117A0 | A1BBA70 | vtbl slot | 11F4F10 sub_11F4F10 |
| 11 (0xB) | 1917080 | A1BBB40 | vtbl slot | 3256CB0 Row180C08ReadersGuards |
| 13 (0xD) | 1917080 | A1BBB40 | vtbl slot | 2E51B10 sub_2E51B10 |
| 14 (0xE) | 1917080 | A1BBB40 | vtbl slot | 120B340 sub_120B340 |
| 15 (0xF) | 1911FC0 | A1BB3A0 | vtbl slot | 11F5B30 sub_11F5B30 |
| 16 (0x10) | 1911D20 | A1BBC20 | vtbl slot | 11F5720 sub_11F5720 |
| 17 (0x11) | 1916F30 | A1BBEB0 | vtbl slot | 249A640 sub_249A640 |
| 18 (0x12) | 19113C0 | A1BB650 | vtbl slot | 2D73FC0 sub_2D73FC0 |
| 19 (0x13) | 1916370 | A1BAF50 | vtbl slot | 136AA0 sub_136AA0 |
| 20 (0x14) | 6456E50 | A1BACC0 | vtbl slot | 12D0 NullVirtual_ret |
| 21 (0x15) | 1915C20 | A1BB1F0 | vtbl slot | 11F8700 sub_11F8700 |
| 27 (0x1B) | 1915DA0 | A1BA950 | vtbl slot | 11F3450 sub_11F3450 |
| 28 (0x1C) | 1915DA0 | A1BA950 | vtbl slot | 11D8740 sub_11D8740 |
| 30 (0x1E) | 1916C90 | A1BB800 | vtbl slot | 2DA4F70 sub_2DA4F70 |
| 32 (0x20) | 627DEC5 | - | direct enqueue | 11F50E0 sub_11F50E0 |
| 33 (0x21) | 1911BD0 | A1BBDE0 | vtbl slot | 11F5060 sub_11F5060 |
| 36 (0x24) | 1912110 | A1BB2D8 | vtbl slot | 2BB3B70 sub_2BB3B70 |
| 36 (0x24) | 19169F0 | A1BB2D0 | vtbl slot | 3180380 WitnessR51S11ProbesG1DecalHitGateEntry52 |
| 40 (0x28) | 1911A80 | A1BBF80 | vtbl slot | 1202680 sub_1202680 |
| 41 (0x29) | 37E7400 | A1BAD90 | vtbl slot | 198D4A0 sub_198D4A0 |
| 42 (0x2A) | 1916600 | A1BA870 | vtbl slot | 11F3EE0 sub_11F3EE0 |
| 43 (0x2B) | 6459700 | A1BB030 | vtbl slot | 6459850 sub_6459850 |
| 44 (0x2C) | 1916DE0 | A1BBCF0 | vtbl slot | 1361760 sub_1361760 |
| 45 (0x2D) | 19168A0 | A1BAE70 | vtbl slot | 1317B80 RasterizeAndReduceQueuedColorPickerRequests |
| 46 (0x2E) | 1916B40 | A1BB470 | vtbl slot | 11F6050 sub_11F6050 |
| 47 (0x2F) | 1911E70 | A1BB560 | vtbl slot | 11F61C0 sub_11F61C0 |
| 48 (0x30) | 1915DA0 | A1BA950 | vtbl slot | 11E5B70 sub_11E5B70 |
| 58 (0x3A) | 1916750 | A1BAA30 | vtbl slot | 1236D0 EmitRetailComputeDispatchStateFlush_1236D0 |
| 60 (0x3C) | 6469A90 | A1BB110 | vtbl slot | 645D930 sub_645D930 |
| 64 (0x40) | 64FE420 | A3B7FD0 | vtbl slot | 6F705E0 RunRetailSchedulerFrameCallbackThird |
| 65 (0x41) | 64564B0 | - | direct enqueue | 2E33470 ReaderChokesSlotReadsSite180 |
| 66 (0x42) | 19174A0 | A1BAB00 | vtbl slot | 134EF90 WitnessR51S3WitnessU4FrameJobEntry1 |
| 66 (0x42) | 6454820 | A1BAB50 | vtbl slot | 6454CF0 sub_6454CF0 |
| 68 (0x44) | 1917610 | A1BAB58 | vtbl slot | 12031A0 sub_12031A0 |
| 69 (0x45) | 1917610 | A1BAB58 | vtbl slot | 11FD3C0 sub_11FD3C0 |
| 70 (0x46) | 1917610 | A1BAB58 | vtbl slot | 1200FF0 sub_1200FF0 |
| 71 (0x47) | 1917610 | A1BAB58 | vtbl slot | 11FC350 sub_11FC350 |
| 72 (0x48) | 1917610 | A1BAB58 | vtbl slot | 91F4A0 sub_91F4A0 |
| 73 (0x49) | 1917610 | A1BAB58 | vtbl slot | 1201E90 sub_1201E90 |
| 74 (0x4A) | 1917610 | A1BAB58 | vtbl slot | 12059F0 sub_12059F0 |
| 75 (0x4B) | 1917610 | A1BAB58 | vtbl slot | 11FCAF0 sub_11FCAF0 |
| 76 (0x4C) | 1917610 | A1BAB58 | vtbl slot | 11FDA10 sub_11FDA10 |
| 77 (0x4D) | 1917610 | A1BAB58 | vtbl slot | 11FE4A0 sub_11FE4A0 |
| 79 (0x4F) | 1917610 | A1BAB58 | vtbl slot | 11E9820 sub_11E9820 |
| 80 (0x50) | 1917610 | A1BAB58 | vtbl slot | 26A4070 sub_26A4070 |
| 81 (0x51) | 1917610 | A1BAB58 | vtbl slot | 11DB0C0 sub_11DB0C0 |
| 82 (0x52) | 1917610 | A1BAB58 | vtbl slot | 315CB80 sub_315CB80 |
| 90 (0x5A) | 627E12A | - | direct enqueue | 2083D80 sub_2083D80 |

Job class groupings: A1BB2D0/A1BB2D8 (type 36 x2: decoration lists 02BB3B70 and decal hit 03180380); A1BA950 (types 27,28,48 one slot); A1BAB58 BillboardDepthRenderPhase_Slot25 (types 68-82 from ONE function 01917610 = 15 jobs, mostly 'BeginRetailVisibilityPhaseTwo' compute jobs, gated by per-frame counts `D4B61A8[338*frame+132+6*idx]`); 1917080 enqueues 11, 13, 14 together; types 32 (0627E0CD) and 90 (0627E1CC) are enqueued from the row-181 world callback region, not a vtable slot; type 66 has two producers (134EF90 billboards class A1BAB00, 6454CF0 thin job class A1BAB50).
Execution/ordering key: the type number appears to be the job-ordering/priority key (queue ring is filled in phase-walker order), **inferred**; the dependency token at record+0 (camera/pipeline slot `view+1888+32`) is observed.

## MainViewRenderPhase_ExecuteJob 0369E590 (type 1)
130 KB, Hex-Rays fails, 1347 direct calls. I could only read its call sequence (llvm-objdump). Effects are NOT looked up by name inside it (zero literal strings; techniques are selected by hash via `ResolveRetailTechniquePassAndRecipe` and semantic ids via `LookupClassedFxdbSemanticId`). Sections in code order: begin/ctx range 62 -> deferred ops -> prep targets -> **deferred lighting** (019850A0 x2, with weathering compute 369F586..369F5BB) -> camera reset/activate + rect pass -> RT/SR/probe compute (RtTraceRecorder sites, row-180 reader windows) -> **deferred tiled** `DeferredTiled_FrameLighting` 062F6D30 (called 36A512C via CallRetailDeferredTiledFrameJob 36A5CAD) -> SR (`RecordRetailSr*` x5), indirect-diffuse screen-probe passes, bent-cone dilate, RT register batches -> instanced/indirect draws (water scalar writer + `EmitRetailInstancedIndexedDraw` 36B4E59/36B7871), `RendererDrawIndexed` 36B83D9, unlit proxy boxes (`UnlitProxyRestoreBoundState`, `unlitProxyBoxCountGate1`), `draw_row181_sphere_record0`, `RunRetailWeatheringFrameDriver_Candidate` 36B97EE, `RendererDrawAuto` x4 -> mode-2 buffers / hair global buffers / fences (36BE590..36BFECC) -> final `UpdateCameraConstantBinding`. 57 context rollovers and 354 resource-access bookkeeping calls show that it is ONE giant command-context sequence; sub-pass boundaries are the callee names above. Rust only references 0369E590 as a 'reader' address in the row-180 reader-window modules (witnesses), not as an owner.

## RT frame (032325E0, job type 37)
`RunRetailFrameRendererJob` 011E6B30 (type 37 or 78) -> `RunRetailRendererFrameWithRtUpdate`: UpdateRetailRtSceneInstances -> CreateRetailTriangleAccelerationStructureOwner -> RegisterRetailRtGeometrySet -> Prepare...SourceRecords/BackingReferences -> 3 rotating-root upload lanes (176B / 24B / 48B / 4B / 20B records via RendererCopyRegion) -> RecordRendererAccelerationStructureBuilds x2 -> BindRetailRtSceneResources x2 -> deferred-op replay -> PublishRetailRtSceneForSelectedCamera. Only AGC-level sinks: RendererCopyRegion and ProcessDeferredRendererOperations. A native RT owner hooks at the scene-instance/geometry-set rows (before console AS descriptors).

## Surprises / notes
- `EmitRetailComputeDispatchStateFlush_1236D0`, `...91F4A0`, `sub_2E33470` etc. are named after their sink callee but are full phase jobs (types 58, 72, 65).
- Types 46, 47 are empty jobs; 8 is a pure command-range barrier; 19 is camera reset only. These still matter: they order command ranges.
- `ShutdownRetailCRenderer` 064DAA70 is the whole-renderer teardown (49 KB), not a per-frame function.
- Coverage: no phase job (except through reader-witness mentions) has a native owner; the Rust side owns data (row-180 readers, sched modules), startup targets, composition, mipgen. cutcensus shows ripload/cell patches inside the jobs but not job-level cuts.

## Open questions
- Job ordering/priority: how `RenderJobQueue` sorts/dependency-chains types (consumer is on the render-job worker; not read). `RunRetailSchedulerFrameCallbackSecond` not located.
- Type 10 job body (enqueue at 01917478 via helper; fn 647AAD0) and the callers of vtable slots that enqueue (the phase walker `BuildDrawList` family) were not enumerated.
- MainView internals below call-sequence level (which draw is which effect) require reading its 130 KB body in chunks; pass names there are from callee names only.
- Job record `+24` low dword (flags) meaning; `dep+0` semantics beyond 'camera/pipeline slot'.
