# technique-pass chunk (70 edges, 2 callees)

## Findings
- Edges: 011DE090 ResolveRetailTechniquePassAndRecipe x5 (05309A50 x2, 0633B760 x1, 064FE840 x2); 0633D990 BindWeatheringVariantRenderConfig x64 (all from 0633B760).
- **011DE090 writes only the renderer ctx** (+0x121D8 pass, +0x125D8 recipe ptr, dirty mask +74672, saved override cells). No title-visible store, return value ignored at all 5 sites. Existing design keeps it *stock*: startup_reader_pipelines.rs decodes ctx+121D8 as its output. 0 bytes patched. Census UNCOVERED is a byte-prefix artifact, not a missing cut.
- **0633D990 is covered inside**: two 7-byte windows (0633D99A, 0633D9DE) plus entry cuts on its three console callees (0197A7F0, 0006B7D0 shared tiled draw owner, 011F7180). One shared owner serves all 64 sites; no per-site arm needed. Census UNCOVERED because the callee entry is not patched.
- **Reached**: only 05309A50 (startup frame callback, stock-run, 0 patched bytes) reaches 011DE090 today. 0633B760 (and so all 64 edges) is reached only through MainView 0369E590 rows 22/25/268 (rows without a native owner are skipped, job.rs:420) and job type 82 (0315CB80, Unowned -> skip). 064FE840 is a water draw reached through indirect game-core edges inside skipped phase jobs; reach unproven.

## Tally (native_action)
existing-owner: 2, cpu-replay: 0, new-owner: 0 (conditional S2 PASS if the ctx is removed), skip-logonce: 0.

## Worker tasks (disjoint files)
None required for the current build. Conditional T1 (only when renderer-context removal lands): native PASS select for 011DE090 in sv-frame (new file, port 3-table pick, publish native pass identity to reader_pipelines), then retire the ctx+121D8 decode.

## Open questions (with the static fact that closes each)
1. Does 0633D990's tail loop `while((*ctx74008 & 0xE000000)!=0x2000000) WaitRendererWorkerSemaphoreOnce` terminate on our ctx? Close: decode WaitRendererWorkerSemaphoreOnce and the initial value/writers of ctx+74008 words; check native rollover owner (attach_ps5_cmd_recorders.py) publishes the 0x2000000 state.
2. Is [fs:0]-0x28 non-null when 05309A50 runs? Close: ctx constructor in target/wk-ctxmap and the startup thread TLS init; sites read it at 064FE9FE/064FEA26 and 05309A50:706.
3. Is 064FE840 reached in-world? Close: resolve vtable/dataref callers of 013444E0 (01343610, 062DDBF0) and 008D4BE0 up to a job body in job_table.rs.
4. Does the weathering driver 0633B760 run stock in the in-world path (the menu boot observed it once)? Close: confirm the dispatcher route for job 82 (0315CB80) and MainView row 268 stays Unowned.
