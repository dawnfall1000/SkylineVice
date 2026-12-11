# Lighting contracts (legacy deferred + tiled + cascade shadows), static

> Recovery working notes, not the implementation authority. Read README.md and contracts.tsv first. Later ELF-checked corrections in lighting-worklist-cut.md, temporal-detail.md and output-handoff.md supersede conflicting statements here; do not dispatch from a stale row. Unknown selectors are data inputs, not permission to disable a pass.

Pins: runtime 984c0e8 (`native_lighting/{passes,select,title,decl}`, `startup_deferred_tiled*`), docs S5/S6/S6b. PseudoC under `target/pseudoc/<AA>/<ADDR>.c`. Static only; no gate values for SARC0001 first world are known (r350a is loading only).
Rows: `lighting.tsv` (14 fields). New names: `lighting-names.tsv` (inferred candidates only).

## Recovered facts
- Order in MainView (S5 passlist): seq20/23 `RunDeferredLightingFramePass` 019850A0 (range 68, gate cells gBF5F4DC/DE belong to the preceding access decl, not the pass: passes.rs:185-187); seq34 `RenderCascadeShadowPrepass` 0644F760 (69); seq86 `DeferredTiled_FrameLighting` 062F6D30 then seq87 `RunCascadeShadowTileClassification` 0644AFF0 (70); seq147 `RenderCascadeShadowComposite` 0644C9C0 (71); seq252-257 range-81 block; seq275 `DispatchShadowRevealTiles` 0643D350 (82). Existing native objects register all seven but only tile-mask reset is native (others `skip`/`off`).
- Legacy (019850A0): body runs only if `[[0D7000F0]+0x60] > 0` (NaN excluded, `jbe`). It packs settings +0x60/+0x64/+0x68/+0x6C/+0x70/+0x74/+0x7C into a 48-byte constant record and issues three `DrawDeferredLightingComposition` 019874A0 fullscreen draws (flag pairs 0/0, 1/0, 0/1) plus `GenerateTextureMips_ImCompute` 01987B40 twice. Technique is found by hash **0x3472EF9E** in the effect at `0B3EF9D0` (pseudoC 01/019850A0.c:231-285).
- Legacy outputs: the row-180 child's three targets (engine formats 0x31 1024^2 R8G8 mip6; 0x1c 512^2 RGBA8 mip6; 0x3d 1024^2 R8 mip1) already native (startup_deferred_lighting_targets.rs). Sampled by 0093FBD8-0093FC31 and 0633BB8E; no native writer exists.
- Tiled (062F6D30, 3958 lines pseudoC): effect `deferred_tiled` root 0B3EFA88; technique bytes 0B3EFA90 (TiledPixelTechnique hash 0x9d5ec887) and 0B3EFA91 (ComputeClassification hash 0x92dc077b); pass record = `[root+3184] + 24*variation`. Proxy var0..7 stage pairs fam0 153..160 / fam1 343|344; portal var 8 (161,345); compute var0..14 = fam5 275..289, var 8..11 need RT. Sub-step order recovered: CPU worklists (062FBA30) -> 3 RendererCopyRegion -> depth-prefix compute (root B9AAA10) -> laser (RT or var 7) -> mask reset (var 2) -> bounds reset (var 3) -> clusters -> shadow mask -> portal -> 4 proxy draws.
- Resource cells: copies dst D6FF2E8/B9AAB20/B9AAB28 (TransferDst); mask aliases AB00/AB08/AB10 (R32_UINT, compute write); cascade prepass colour BE85BD0/BD8, depth BE85BE0; composite inputs BF1A5E8, C042D08, BF1A470, D6663E0, BF1A460; reveal reads BF1A4A0 (decl.rs:54-92).
- CPU writes seen: zeroing of 256 B slot record in 01984EA0; legacy texture/constant slot refs; `[0B3EFA90/91]` selectors published by startup_deferred_tiled.rs:98-103; AB00/08/10 job fields.
- Reveal (0643D350): 18 indirect dispatches "Compute Shadow Reveal: %s Tiles", constants `i + 32*dword_BE846A0`, indirect buffer `BE7EF20` stride 64 B*parity.
- Gating selectors recovered in select.rs: laser arm (none/RT/fallback), cascade enable +0x49F8/+0x49F7, classification `[C167830]` + flags&1, resolve async `[0BE846A8]+0x108`, range-81 gates.

## Inferred (not proved)
- B9AAA10 / B9AAAF3 / AAA23C2 roles (candidate names in lighting-names.tsv). Tinted composite output feeds tiled lighting (S6b states it; not walked here). Tiled output MRT = legacy G-buffer accumulation target (unresolved cell).

## Unresolved inputs
- Light count `[job]` and worklists (no native producer: first missing join). Output MRT set of proxy draws. Effect names of B9AAA10 and classifier owner +8. Formats of cascade targets, selector literal values (BF0E730 etc.), FXDB stage ids for legacy composition and cascade passes, all SARC0001 gate values.

## Existing reuse vs missing joins
- Reuse: tile-mask reset, bounds owner, laser fallback, `TiledPipeline` lower/dispatch/proxy/portal, lighting targets, decl tables.
- Missing: worklist producer -> light count -> bounds/laser steps; G-buffer joins for clusters/proxy; legacy composition owner; cascade processing/rendering owners; reveal; im-record draws.

## Proposed disjoint owner (diagnosed only)
One file only: `post/native_lighting/passes.rs` ordering is already correct. The only diagnosed change is a native worklist/light-count producer for 062F6D30 (new file `post/native_lighting/worklists.rs` owning the CPU lists of `BuildDeferredTiledCpuWorkLists` 062FBA30 from `dword_B536D20[thread]`), after which `passes.rs` DeferredTiledFrameLighting may replace `skip("bounds reset")` and `laser` with the existing owners. Nothing else is proposed: other items lack evidence.
