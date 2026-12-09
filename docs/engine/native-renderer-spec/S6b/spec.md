# S6b — phase-job pass catalogue: pass groups, counts, native coverage, first-world-frame minimum

Base: `docs/engine/native-renderer-spec/S6/{spec.md,entries.tsv}` (392 phase-job rows). Outputs here: `entries.tsv` (the 392 rows + 14 columns), `family-counts.tsv` (17 groups), `build_s6b.py` (re-runnable generator, read-only on the repo), `gates_initial.json`, `aux.json`. [R] = read from pseudo-C / TSV / source, [I] = inference. Read-only: no builds, tests or boots. S2b (camera constants) is the companion `target/wk-spec-S2b/spec.md`.

## 1. Closure

- **392/392 rows have a pass group** (S6 had 241 assigned by module/family and 151 UNRESOLVED). 17 groups G01..G17 (the requested ones + post, scene geometry, control, first-person).
- Confidence of the group label (`group_confidence`): `prior` 241 (S6 family, remapped), `med` 44 (strong keyword on name/effect global, or single-group caller vote), `low` 49 (mixed caller votes, weak keyword, callee vote), `weak` 58 (address neighbour <8 KB or default shared-helper). **Of the 151 former UNRESOLVED rows: 44 med, 49 low, 58 weak.** Low/weak rows are a grouping aid, not an identity claim: [I] none of them may be installed from the group label alone (S6-UNRESOLVED rule stands).
- Method: S6 family -> group; for UNRESOLVED: effect-global/name keyword >= 3 points, else caller votes over the pseudo-C call graph of all 392 rows + the S5 job roots (job family -> group, `job_table.tsv`), else weak keyword, callee vote, address neighbour. Roots: `rootg` in `build_s6b.py`. 37 rows have no pseudo-C file (`pseudoc_present=NO`): they carry labels but no counts.

## 2. Counts per group ([R] static call tokens in the 392 bodies, direct, not transitive, not execution counts)

Technique counting: FXDB technique names are **not recoverable statically**: techniques are selected by data (`ResolveRetailTechniquePassAndRecipe(effect, ctx, byte_BF0E730, variant)`: effect global + selector byte global + variant). I therefore give three honest numbers per group: *technique-select call sites* (`ResolveRetailTechniquePassAndRecipe`, `ApplyEffectTechniqueBindingsToContext`, `BindModelGeometryPassShaderAndResources`, `*TechniqueSelector*/*TechniqueIndex*`), *distinct FXDB effects referenced* by effect globals in the bodies (joined to `r55-n1-pass-slots.tsv`, 899 effects) with that effects' FXDB pass counts (graphics/compute) as the upper bound for the referenced effects, and the FXDB inventory of the group's effect families (upper bound for the whole group).

| Group | rows | dispatch sites | draw sites | tech-select sites | effects referenced (FXDB pass g/c) | FXDB family inventory (effects, g, c passes) | main-view passlist rows |
|---|---:|---:|---:|---:|---|---|---:|
| G01 shadows/cascades | 27 | 55 | 2 | 12 | cascadeshadows_processing, _rendering (109/26) | 8 eff, 128 g, 114 c | 14 |
| G02 deferred/tiled lighting | 6 | 8 | 6 | 8 | deferred_lighting, deferred_tiled (22/21) | 8, 115, 28 | 11 |
| G03 indirect/SR/probes | 16 | 33 | 5 | 3 | indirect_light_probes, sr_tracing, sr_denoising, shader_binning_utils, deferred_tiled | 6, 10, 244 | 55 |
| G04 water | 12 | 3 | 10 | 3 | OceanWaveSim, ShallowWaterSim, water_shading, water_interaction_foam (16/68) | 51, 173, 258 | 2 |
| G05 sky/scattering | 2 | 0 | 0 | 0 | scattering_transmittance_system | 4, 12, 138 | 1 |
| G06 particles/weather | 47 | 4 | 4 | 3 | weatherParticle, sky_system, sky_scattering, trailmap, TemporalAA (37/152) | 78, 982, 184 | 15 |
| G07 decals/decoration | 8 | 22 | 2 | 17 | vfx_proj_decal_hit_detection, ped_skin_processing | 81, 2138, 28 | 1 |
| G08 terrain | 3 | 8 | 1 | 0 | terrain_indirection_texture | 15, 138, 41 | 0 |
| G09 hair/SMH | 10 | 3 | 6 | 0 | vehicle_deform, vfx_triangleClip | 103, 55, 199 | 1 |
| G10 vehicles 2-layer | 1 | 0 | 0 | 0 | (`standard_vehicle_2lyr_compute`, S5 C25) | 39, 3181, 143 | 0 |
| G11 RT scene | 9 | 2 | 0 | 0 | bvh_skinning, bvh_skinning_smh, billboard_nobump, instance_rotation_fixup | 9, 0, 319 | 10 |
| G12 UI/Scaleform | 9 | 1 | 0 | 0 | (HAL native, not FXDB-effect globals) | 9, 31, 10 | 0 |
| G13 mips/copies | 8 | 0 | 1 | 1 | none | 4, 37, 72 | 3 |
| G14 post | 57 | 33 | 46 | 9 | Bloom, TAA2, TemporalAA, MotionBlur, Mosaic, TurbulentDisplace, lens_flares, postfx, TelescopicSight (122/34) | 25, 205, 133 | 3 |
| G15 scene geometry | 128 | 79 | 31 | 7 | ContourMode, EntityMask, TemporalAA, trailmap, water_* | 459, 17252, 1925 | 36 |
| G16 control/state/helpers | 49 | 0 | 0 | 0 | none | - | 54 |
| G17 first-person/secondary | 0 | - | - | - | rows of types 11/13/14 sit in their own families | - | 1 |
| **Total** | **392** | **251** | **114** | **63** | | | **323 (322 + 1 unattributed `sub_651D300`)** |

Exact per-column values (incl. distinct callees, graphics/compute split, group confidence mix, native owner files) are in `family-counts.tsv`. Reading notes:
- [R] dispatch tokens: `EmitRetailComputeDispatchStateFlush_AF2A0` 90, `RecordScheduledItemComputeDispatch` 68, `DcbDispatchIndirectWithStateFlush` 22, `PrepareGeometryMeshletDispatch` 15, `DispatchPostFxComputeScheduled` 11; draw tokens: `RendererDrawAuto` 28, `DrawDrawableModelLod` 20, `DrawRetailRectangleAndReleaseTransientVertices` 8, `ShallowWaterV27DrawPass` 8. One token = one call site; loops/virtual cases multiply them (S6 spec: expand before sizing).
- G15's FXDB inventory (459 effects, 17252 graphics passes) is the material/vertex-format permutation space (`normal_*`, `prop_*`, `ped_*`, `grass_*`...); it is data-selected and must be handled by the native effect/technique lowering path (sv-effects/sv-shader on demand), not by per-pass code. [I]
- Groups with 0-3 rows (G05, G08, G10, G12) are small only in this row set: their draw work lives in S5 callbacks (water WMG, terrain callbacks/`UpdateTerrainVirtualTextureState`, C25 `000B55E0`, Scaleform HAL).
- Effect lists come from the effect globals referenced by the member bodies; low/weak members can pull an unrelated effect into a group (e.g. G07/G09 lists) — read the list as evidence per row (`effects_referenced`), not per group semantics.

## 3. Existing native coverage per group ([R] owner files in `D:/SkylineVice-wt/integ`, branch integ/r267, `*_vk.rs` etc.; "GPU tokens" = files containing `cmd_dispatch/cmd_draw/ComputeExecutable/GraphicsPipeline/cmd_begin_rendering/...`)

| Group | Existing owners | Executes GPU work today [R tokens] | Gap |
|---|---|---|---|
| G01 | `sched/startup_shadow_blit_{draw,readers,shader}`, `sched/startup_shadow_depth_copy`, `sched/startup_row180_p5_shadowzcm` | depth copy/blit only | all cascade depth draws, classify/minmax/dilate, composite (S6-SHADOW) |
| G02 | `post/startup_deferred_tiled_vk`, `_tiled_bounds/_masks/_laser_fallback`, `deferred_lighting_buffers/targets`, `lod_lights_*` | `deferred_tiled_vk` (6 tokens): lower/build/dispatch/portal/proxy per S6-LIGHT | legacy `deferred_lighting` pass, tiled job from G-buffer end-to-end, bank/pass-record walk |
| G03 | `post/startup_ambient_compute` (21), `_ambient_sky` (9), `_ambient_prebuild`, `startup_indirect_lighting*` (prep only), `prim/startup_terrain_indirection` | ambient map ClassifyClear etc.; SR trace/filter **none** | ray bins, screen probes, final gather, bent-cone, SR trace/denoise/upscale |
| G04 | `prim/startup_water_draws`, `sched/startup_row181_river`, `prim/startup_ctx_water_readback` | water draw recipes (reader draws) | shallow-water sim ping-pong, ocean wave, foam/reflection consumers (S6-WATER) |
| G05 | `sched/startup_row181_scattering` (init only) | none | sky dome/scattering draws, ambient images from the actual producer |
| G06 | `sched/startup_weathering_compute`, `prim/startup_weathering_tiled_{draw,pipeline}`, `effects/startup_weathering*`, `prim/startup_fire_volumes_stencil`, `sched/startup_row180_billboard_{blas,readers}` | weathering compute+tiled draw, fire volumes | ptfx draw path (not located), billboard draw, GpuParticle chain, collision |
| G07 | `post/startup_decoration_{effect,configs,resources}` | none (prep only) | decal projection draw, hit detection compute, trail update |
| G08 | `sched/startup_row181_terrain_{compute,consumers,copy,feedback,indirection,ped}`, `prim/startup_terrain_{pass,raster,bank}` | terrain compute/copy/feedback/raster owners | draw ordering with VT residency in the main view, page request receipt |
| G09 | `sched/startup_row180_hair_{graph,key_banks,recipes,...}`, `row180_rope` | key-bank init only | smh_sim/pose/gen/draw, `hair_draw`, InterpolateStrands |
| G10 | `sched/startup_c25_post_admission`, `row180_vehicle_effects` | admission only | `standard_vehicle_2lyr_compute` dispatches, vehicle draw consumers |
| G11 | `sched/startup_row180_{billboard_blas,bvh_callbacks,bvh_markers}`, `startup_bvh_skinning` | named BLAS path only | engine-instance TLAS, PSR families, RT shadow/GI consumers |
| G12 | `src/ui/*` (58 files; Scaleform HAL, bink draw, UI composite, ordered viewport), `post/startup_display_direct` | HAL draws, Bink | ordered-output composite for all HDR variants, capture receipt |
| G13 | `sv-prim/startup_{mipgen,copy_transfer,toolkit_ops,texture_compression_dispatch}`, `sv-frame/startup_{regular_blit,clear}` | mipgen, copies, blits, clears | `08540390` mip parameters bridge, overlapping copy semantics |
| G14 | `post/startup_{composition (10),postfx_spline_bake (6),upscale,bloom,taa2,motion_blur,mosaic,lens_flares,postfx_lut,...}` | composition, spline bake, upscale; others startup/prep | per-view source/history chain, DOF, blur filters, motion, temporal reconstruction runtime |
| G15 | `prim/startup_reader_{first_init,draws,pipelines,chokes}`, `sv_binder`, `effects/startup_{meshlet_*,visibility_buffer,ped_skinning}`, `sched/startup_{instance_culling,geometry_*}` | reader draws / binder / first-init pipelines | meshlet cull+tessellation+draw tiers, visibility phases, model draw lanes, G-buffer fill compute |
| G16 | `sv-frame/{renderer_context,startup_lane_tickets,startup_sync_owner,startup_callback_render,startup_frame_*}`, `sched/startup_color_picker_*` | callback render, sync, color picker | job queue + command-range ordering (S5), BindTables/constant ring (S3) feeding all of the above |

[I] Coverage is keyword-mapped from file names; a file with 0 GPU tokens is "prepares/declares" evidence, not proof of absence of execution through a shared executor.

## 4. Minimum pass set for the first rendered world frame

Source: `S5/passlist_mainview_0369E590.tsv` (323 ordered call sites of `MainViewRenderPhase_ExecuteJob 0369E590` by command range 62..83). Group of each pass-list row in the table below is computed in `build_s6b.py` (S6 row group for `sub_*` callees that are rows, pseudo-C keyword scoring, then in-range sequence neighbour for 1 weak row). Runtime gate values are **not static**: all 55 gate globals of the pass list read 0 in the ELF image (bss/initialised at runtime; `gates_initial.json`: the one exception `gA912C54=1`), so ENABLED/DISABLED of SR, probes, RT and tiled-vs-legacy cannot be decided from static data. Rule from S6: never skip an enabled dependency; gate on the real title value.

Pass-list weight by group: G16 54 rows, G03 55, G15 36, G01 14, G06 15, G02 11, G11 10, G14 3, G13 3, G04 2, G05 1, G07 1, G09 1, G17 1, 1 unattributed. Command ranges (S5): 62 default state; 63 SR camera constants + indirect-diffuse frame setup; 64 target subpasses; 66 conditional auxiliary; 67 deferred operation sort/process (geometry); 68 deferred lighting frame pass, weathering; 69 cascade shadow prepass, RT scene resource access, default camera reset; 70 SR/probe setup, cascade tile classification, tiled frame lighting; 71 cascade composite, probe chains; 72-73 RT scene prep/aux; 74 indirect final gather, bent-cone tail; 75 SR denoise/upscale; 78 water, frame wait, draw indirect; 79-82 camera updates, deferred lighting fullscreen helper, weathering driver, shadow reveal, fire volumes, `draw_row181_sphere_record0`; 83 tail.

### Tiers (what "geometry with lighting" needs)

| Tier | Groups / passes | Main-view ranges | Condition |
|---|---|---|---|
| **T0 frame skeleton** (ungated) | G16: `BeginRenderPhaseJob`, `BindRenderPhaseDefaultState` x4, `RecordMainViewTargetSubpasses`, camera activation (`UpdateCameraConstantBinding` x5, `ActivateViewportCameraConstants` x3, `ActivateViewportForRender_195B800`, `ResetCameraAndDefaultConstantBinding`, `ActivateCameraForRendererWorker`) with the S2b T/P/K blocks; S3 bind tables + constant ring; S5 queue and command-range order | 62, 64, 66, 68-69, 81 | always |
| **T1 geometry** | G15: `ProcessDeferredRendererOperations` x2 / `SortRetailDeferredOperationRecords` (range 67) -> `DrawDrawableModelLod`/`DrawModelGeometryByMaterialSelection`/meshlet cull + tier draws (`RunRetailPassDrawIndirectAndDispatch_9B250/_301320`, `DrawMeshlet*`), G-buffer fill compute (type 74 `RunDeferredGbufferFillComputeJob`), `RendererDrawAuto` x5 / `EmitRetailDrawIndirectStateFlush_6B7D0`/`EmitRetailInstancedIndexedDraw` x2 (70/78); visibility phase jobs (types 68-82) that feed them; G08 terrain raster + VT indirection/feedback if the first job record selects terrain (type 33 gate) | 67, 70, 78 | always for geometry; terrain per job record |
| **T2 lighting** | G02: one of `DeferredTiled_FrameLighting` (70) or `RunDeferredLightingFramePass` x2 (68, gates `gBF5F4DC/gBF5F4DE`) + `PrepareDeferredLightingContextWork`/`SubmitDeferredLightingFullscreenHelper` (81); G01 when cascades are enabled: `RenderCascadeShadowPrepass` (69), `RunCascadeShadowTileClassification` (70), `RenderCascadeShadowComposite` (71), `DispatchShadowRevealTiles` (82); G05 ambient/sky images the lighting reads (`sub_64241B0` range 71 [I]) | 68, 69-71, 81-82 | lighting always; shadows per config |
| **T3 gated GI** | G03: `IndirectProbeComputeEnabled@B3F2F53`, `g_retailSrMasterEnable@B3F3DD4`, `gB3EFE0C/gB3EFEC0` gates: ray bins, screen probes, final gather, bent-cone, SR trace/denoise (63, 70-75, 82); G11 RT scene prep (69-73), only when RT lighting is enabled. When disabled, S6-LIGHT's RT-disabled fallback (`CS_LaserLightShadowRaytracingFallback` variant 7) is the stock path | 63, 70-75 | only if the title enables them in the frame |
| **T4 world content** | G04 water (78: `WaterScalarRangeWriter`, type 17), G06 weathering driver (82), particles/billboards, G07 decals (82), G09 hair (82), G10 vehicle two-layer compute (C25 `000B55E0`, S5) | 78, 82 | after T1/T2; each gated by scene content |
| **T5 output** | G14 post/TAA/composition (`RenderFrameWithTemporalReconstruction` via S5 post list), G12 UI + display; existing owners already produce UI-only frames | post list `passlist_post_03837D00.tsv` | independent of T1-T3 for a UI frame |

Minimum for the *first* world frame (geometry visibly lit): **T0 + T1 + T2 (lighting; shadows only when the title's cascade enable is set) + T5 composition/display.** That is G16 (54 pass-list rows), G15 geometry (36), G02 (11), G01 (14, when enabled), G13 clears/copies the frame needs (3), G14 composition (3). T3 is promoted into the minimum the moment its gate is observed enabled in the first job record (S6 step 4 rule); T4 follows.

### Order of implementation
1. **T0** (S1/S2b/S3/S5 prerequisites): per-lane context, camera T/P/K blocks (S2b section 2), BindTables + constant ring, command-range order, job queue boundary. Without it no pass can bind a camera.
2. **T1 geometry**: G-buffer/depth attachments and the draw lane (`reader_draws`/binder exist), then meshlet cull/tier draws and G-buffer fill compute; terrain raster using the existing terrain owners.
3. **T2 lighting**: tiled lighting job (existing `deferred_tiled_vk` pieces joined to G-buffer, light records, banks) with legacy `deferred_lighting` as separate path; then cascade shadow depth + classify + composite (S6-SHADOW) because tiled lighting samples the composite output when enabled; ambient/sky images from G03/G05 producers already partly native (`ambient_compute`, `ambient_sky`).
4. **T5**: composition (exists) + temporal/post chain + display; keep UI path running as now.
5. **T3** indirect/SR/RT in dependency order: RT scene producer (engine instances -> BLAS/TLAS) -> probe/ray bin classify -> screen probes -> final gather/bent-cone -> SR trace -> denoise/upscale. Promote earlier if the first world job has the gates enabled.
6. **T4** water -> weathering/particles/billboards -> decals -> hair -> vehicles (C25 first: S5 owns the driver).
7. Residual groups (alternate cameras/first-person/secondary view, color picker), post variants not in the witnessed path.

### Gates to resolve before the minimum is final
- G-S6b-1: runtime values of the 55 gate globals (`gates_initial.json` lists addresses and the pass-list sequence ids that depend on them). One normal boot witness at the first job record resolves T3.
- G-S6b-2: per-row FXDB technique names need selector literal/global values (`byte_BF0E730`, `DeferredTiledPixelTechniqueSelector`, `g_weatheringSelector0`, ...): add them to the S6 census, then join effect+selector+variant to FXDB stage ids (S6 spec method).
- G-S6b-3: 37 rows have no pseudo-C and 58 rows are weak-labelled; re-label with IDA containing-range and xrefs before use.

## Runtime gate values (boot r350a, 2026-12-09)

Sampled 8 times from RenderRetailRegularCallback (every 150th frame) on the integrated build; samples 6-8 are after world init. 23 of 55 gate globals are nonzero, e.g. g_retailSrMasterEnable 0B3F3DD4 = 0x10101 (SR tier enabled), BF6DD20/BF6DD24 = 0xde4f (async compute bits), 0A912C54 = 1, BE4602C = 1. Full values: gates_runtime_r350a.json. Closes gate G-S6b-1 for the loading phase; in-world values may still change.
