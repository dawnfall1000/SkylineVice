# top-water-sky-particles (static, read-only; breadth pass, NOT complete)

## Structure found
- The three module ranges in ranges.tsv are largely **init/resource code, not passes**. Water/sky/particle *draws* run in generic phase jobs; the AGC calls live in grcore ctx primitives owned by other agents.
- **render.sky range 0315CB70/0633A1F0/03DF0FF0 is mislabeled**: 0315CB80 = lighting+weathering+waterTex frame phase (206 KB, 4 CbReleaseMem, 2 AcbWaitRegMem, 1 CbDispatch); 0633B210/B760 = weathering (tile bin/args compute, 4 variants DEFAULT/WET/UNDERWATER/DUST, indirect tiled draw, mirror triangle draw). Real sky = InitSkySystemAndSkyDomeEffects 03C56960 (effects sky_system, sky_dome; init only). No sky-dome draw function located yet.
- Weathering is called from MainViewRenderPhase_ExecuteJob 0369E590 (0369F58B, 0369F5BB). That function failed to decompile (16 KB-ish thunked body, 24 CbReleaseMem), so its pass list is NOT walked here.

## Water
- Init: RenderRow181WaterCallback 0650C910 (registered in RegisterRetailInitEntriesMode4 037D2DF0 / RegisterSkeletonInitEntriesMode8 037D30F0; also called 0699CB89). Order: effects water/water_clip_fx/waterTex(g_WaterTexEffect 0BF6D510)/river_fog/river_reflmap; states; BuildRetailWaterConfigFromSettings; WaterViewBank_InitSimulation 041CC8A0; Init* water effects; WaterSystem_InitResources 0386DBF0 (grid targets A/B via 062C8020, wave buffers 0386E5A0, CPU tiles); WaterSim_InitShallowWaterAndManager 041CC950 -> CreateShallowWaterSimTargets 06154860 (9 color backings, 15 keyed RTs, 3 typed grids, readback triple 025D35E0) -> PublishWaterRenderConfigurationRecipes 0299A240.
- Per-frame: phase type 17 job RenderPhaseType17_ExecuteJob 0249A640 (lea at 01916FC0 in RenderPhaseType17_BuildDrawList 01916F30): ShallowWaterV39V44DrawPass 02495790 (RendererDrawIndexed), PublishTransientShaderConstantRecord, RendererDrawAuto, ShallowWaterSimStagesDriver 0249DBE0 (UpdateShallowWaterSimParams/Origin, DispatchShallowWaterSimStages x2), one AcbWaitRegMem at 0249A9C1 (patched in cutcensus), foam effect water_interaction_foam 0B3EDC58.
- Sim passes: RenderShallowWaterSimulationPass 06158420 -> ShallowWaterV27DrawPass 06157570 x8 (rect pass: ApplyRetailRectanglePassAndDrawState + transient buffer view + WaterScalarRangeWriter 00920E20).
- Readback: CopyRetailWaterReadbackTripleToOwner 02846300 (ring rotate, CPU copy, then DispatchWaterHeightLookupResolve 02846894 through ctx vtable +0x90/+0x168 = the CS 1409 compute). Native: startup_ctx_water_readback.rs.
- Water sim variation/keyframe textures named `%s_Variation%d_KeyFrame%d_Sim%d`, `Texture_DisplacementXY_Sim%d`, `DeepOcean`.

## Particles / ptfx
- InitializeRetailParticleEffectsByMode 03C5E790 is the master init (callers RunRetailStartupJob35EAEE1E 081E7720; Modes16/32 and Mode8 tables): ~60 sub-inits (list in TSV/b.txt): InitPtfxSystemByMode 02F389C0 (draw list pool, GpuParticleSystem, depth states, update worker), InitVfxRenderStatesByMode 03C5A940, LoadPtfxAssetsByMode 03C686C0, Weather LUT build 03C64070 (`Weather_LUT_T%c_H%c`), Focus/Foam/Plane trails, SnowTracks 0274FF50, fire vbuffer 03C5BA00, vfx_decal_standard_new 03C6AAA0 (141 KB), triangle clip, vegetation, coronas, lightning, VBufferDrawRecipes 025235B0.
- Billboards: TranslateBillboardDrawRecord 063487D0 -> DrawRetailBillboardIndirectByItemMode 0650A540 (indirect draw flushes 71980/14620). Native: startup_row180_billboard_readers.rs / startup_row180_ph_g2.rs.
- GPU particle collision: BuildRetailSceneReconstructionRowPassBindings 08D2C4B0 (2 CbDispatch, 2 SetShRegisterRangeDirect) consumes g_GpuParticleCollisionEffect 0E7742C8; no native owner found by grep.
- g_WeatherparticleEffect 0D42B030: 11 sites in EmitRetailComputeDispatchStateFlush_14D220 (weather particle compute).
- No ptfx per-frame draw function was located in this pass (open).

## Coverage (grep of crates by address)
Native refs exist: 02846300/025D35E0 (water readback), 0633B760/0633AA60 (weathering), 0315CB80, 0650A540, 063487D0, 03C56960, 0386F520/01158EE0/0650C910/06154860 (water grid/river). **No refs**: 02495790, 0249A640, 06157570, 06158420, 03C5E790, 08D2C4B0.

## Open / unknown
- Callers of RenderShallowWaterSimulationPass 06158420 and the end of it; callers of CopyRetailWaterReadbackTripleToOwner.
- MainViewRenderPhase_ExecuteJob 0369E590 pass list (decompile failed).
- Sky-dome draw, ptfx draw, weatherparticle compute dispatchers, river draw pass, 0615xxxx remaining ~250 funcs (WaterDraws tables 0E389002/0E385E9A/0E384CFC, WaterDrawsCell_0B177690..) not walked.
- Row ends marked 'unknown' were not measured. Confidence in 'inferred' rows is low.
