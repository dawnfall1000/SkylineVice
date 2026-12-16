# SkylineVice progress

> **Audio provenance note (December 10, 2026):** the dated r188 “with audio” observations below predate removal of the Kyty audio layer; they do not certify playback through the current native `sv-audio` / SDL3 owner. The dated status/patch counts are historical. See [current audio architecture](docs/engine/audio-native/README.md) and [consolidated verification](docs/engine/audio-native/verification.md) for measured coverage and unresolved acceptance gates.

Format: status header (at most 15 lines), open items, then a dated log, newest first, one entry of at most 6 lines. Long write-ups go to a handoff or a doc and are linked. Evidence that exists only under `target/` is named as such; nothing may live only there (see [AGENTS.md](AGENTS.md)). Older log: [docs/history/progress-until-2026-12-06.md](docs/history/progress-until-2026-12-06.md).

## Status (2026-12-16)

- **Goal:** in-game 3D rendering through normal title startup in a visible Windows window, native Rust/Vulkan renderer at the engine boundary, title audio, SDL3 input.
- **Base:** KytyPS5 (`third_party/KytyPS5`, pinned `d3e3251`, patches `tools/kyty/patches/`). Batch live1 (`integ/live1`) is merged into `main` (`7d57cd46f`); all worker branches/worktrees were merged and removed on 2026-12-15, only `main` remains. Briefs and maps: [batch-live1](docs/engine/boundary-coverage/batch-live1/).
- **Canonical IDA** [Composite selection](tools/ida/batches/composite180/README.md) verified nine names and comments, eight query copies and two pseudo-C bodies with one header-only fallback. Zword revision 132.
- **Latest native boot** City182 selected VS1814 and PS1889 for the scene composite and consumed terrain page A1028 on the same worker. Job 15 stopped at 03853104 with two uninitialized image reads. No world presentation.
- **Boot:** `cd /d/SkylineVice && CARGO_TARGET_DIR=G:/sv-target-workers BOOT_SECS=900 SHOT_AT=420 SKYLINEVICE_NATIVE_POST=1 SKYLINEVICE_DIAG_SKIP_CASTER_STAGES=1-6423 SKYLINEVICE_GPU_BREADCRUMBS=1 bash tools/boot/integrate-boot.sh <prefix> "" ""`. The caster skip is diagnostic only (wind-tree caster hang, brief AJ).
- **Coverage** 3,763/5,116 (73.55%) on City182, 1,353 open. Access 747/747, lifetime 1,612/1,612, state/targets 301/371, render jobs 121/370, draws 17/351, bindings 67/199 and techniques 2/155. The 34 new binding credits prove null-context guards. The Flow Map contains 111,754 graphics and video calls from City125-stock.
- **AnyKyty city** [dispatcher census](docs/engine/boundary-coverage/live-anykyty/dispatcher.md) reconciles 954 sites and briefs all 155 executing entries (66 open, 76 partial). City-ref31 showed the alternate save in 3D at 0.995 FPS over presents 5310-5359, then lost the Vulkan device at 5539. [Capture modes](tools/anykyty/README.md#reference-performance-and-capture-modes) separate gameplay, measurement and tracing.
- **Next** Recover the 96 and 1392 byte composite records and sampled images for scene 17. Trace the prior scene 18 writer before the blended blur. The terrain miss branch remains unverified live.
- **Further work** [AU](docs/engine/boundary-coverage/batch-live1/AU-post-outer-records-native.md) outer records, PO-27 row 196 exposure, RT kinds 9/12/19 and the AJ wind-tree caster hang.
- **Kanban:** board `native-renderer` (idle during batch live1).

## Open items

- Left open on purpose (2026-12-15): Codex's uncommitted `community-site/*` edits in the main tree (not ours to commit); the old stash `stash@{0}` (r77/movieframe, pre-dates this batch); an empty directory `G:/sv-wt/integ` that Windows still held open (delete it when no shell has it as cwd).

- World draws now record streamed bindings. Sampling and pixels remain unverified. Engine format `0x0B` is unmapped.
- The frame runs at about 27 fps on the loading screen.
- The pinned Kyty runner can hit the frame watchdog. The AnyKyTy conversion has a watchdog patch and reaches the city with a working save. Compare matching saves before attributing differences.
- Streaming-thread RPF9 mount vptr corruption seen once, not reproduced in r77a-g (`target/wk-r77-stream/handoff.md`; [notes](docs/history/ps5-kyty-r77-stream-faults.md)).
- Two Storage-role `0x76` depth-plane requests are lowered as read-only views (unproven).
- Stock PE regeneration still needs AnyPS5 (`target/ps5-boot-current/retail.exe` is the attach input); a Kyty-native ELF-to-plan path does not exist yet.
- AnyPS5-era witness/cdb tooling is still in the tree until the deletion pass.

## Log

### 2026-12-16 — City182 [Terrain page and composite mount](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city182-terrain-page-and-composite-mount)
The stock +80h callback selected the terrain page at 028ACE28. The native caster now carries it into the draw. PO19 resolves its shader pair through row 179.

### 2026-12-16 — City180 [Scene composite and coverage documentation](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city180-scene-composite)
The first composite selection reached relative pass 0. The effect registry lacked postfx. A separate cascade job failed on A1028.
Every covered tile now links to its operation and original target.

### 2026-12-16 — City179 [Water texture bindings](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city179-water-texture-bindings)
Fourteen additional bindings verified at 02349720. All other boundary statuses were unchanged. Job 15 still lacks both scene images.

### 2026-12-16 — City178 [Terrain and scene color](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city178-terrain-and-scene-color)
A selected item supplied all three terrain sections. CS2319 and the VS5146 shadow tail recorded. Job 15 still lacks both scene images.

### 2026-12-16 — City177 [Terrain capture](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city177-terrain-capture)
The native device setup review closed two lifecycle sites. The live map now reports 3,715/5,116. CS2319 still lacks a current terrain item.

### 2026-12-16 — City176 [Pedestrian cutout](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city176-pedestrian-cutout)
Pass 54 selected VS1392 and PS908. The next slice exposed animal mesh, billboard and terrain inputs.

### 2026-12-16 — City175 [Dirt shadow](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city175-dirt-shadow)
Both dirt variants reached alpha selection. PO25 exposed uninitialized scene 17 and 18 inputs during slow loading.

### 2026-12-16 — City174 [Weathering and slice 2](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city174-weathering-and-slice-2)
All 64 selected recipe pairs resolved. A separate caster binding conflict prevented the complete shadow atlas.
The live map gained 66 documented anchors. The coverage numerator stayed at 3,713.

### 2026-12-16 — City173 [Late fade read](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city173-late-fade-read)
Eight captures through slow loading. The spinner persisted and the title exited 321 at epoch 3451.
Scene 17 lacked a sampled-read receipt during the first private blur seed.

### 2026-12-16 — City174 [Fade write-back copy](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city174-fade-write-back-copy)
City173 selected configurations 5, 15, 15, 19, 19. The new path admits the initial source-only copy and keeps publication after the last synthesis pass. 142 tests passed.

### 2026-12-16 — City173 [Fade blur and RSF source draws](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city173-fade-blur-and-rsf-source-draws)
City172 also refused PO-25 row 171 at positive fade. City173 implements unmasked pyramid analysis and synthesis. View 15 at epoch 1248 matched three recorded attachments. No RSF dispatch yet.

### 2026-12-16 — City172 [Long loading verification](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city172-long-loading-verification)
The 30-minute diagnostic boot completed the previously failing particle selection and continued to epoch 3617. The last sampled lane-zero completion was 3575. All eight captures after the artwork still showed the spinner.

### 2026-12-16 — City172 [UI blend mode](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city172-ui-blend-mode)
Two Scaleform sites use the stock blend cache with a verified null-context exit. State and targets reached 301/371. Ten more Engine Map sites have reviewed usage notes.

### 2026-12-16 — City172 [Particle device contention](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city172-particle-device-contention)
City171 recorded two loading captures before a named type 82 stop at 08211626. Required device reads now wait for the renderer pool. The contention regression and 98 focused host tests passed.

### 2026-12-16 — City171 [Native rollover](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city171-native-rollover)
Device setup excludes stock span replay on this build. 176 previously open calls now have a pinned isolation proof. All 293 census tests passed. No change to rollover execution.

### 2026-12-16 — City171 [Scaleform lifetime](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city171-scaleform-lifetime)
The two materialization calls share the reviewed image factories, sync, upload and retire routes. All 292 census tests passed. The site build documents 1,631/1,631 installed hooks.

### 2026-12-16 — City170 [Joined worker retirement](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city170-worker-retirement)
Replaced the post-join companion and primary destruction with native worker retirement, then resumed at the original record clear. Water +F0 now has both startup writers verified.
Four worker tests, seven thread-state tests and 291 census tests passed. City169 resolved state but could not find the retained blur program in the row-180 registry.

### 2026-12-16 — City169 [Job 15 renderer scope](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city169-job-15-state)
The native job now installs the worker render-state block and restores the original TLS slot, including error paths. 92 focused tests passed.
Staging passed, 995 imports resolved. The pre-boot census found 1,585 uncovered on the City168 PE.

### 2026-12-16 — City168 [Shared lifetime calls and private copy stop](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city168-lifetime)
Reinstated two AA backing calls and camera teardown through their existing owners. Verified 12 more computed buffer keys. 290 census and four installer tests passed.
City167 reached config 48 after about 18 minutes. The first copy lacks an active job state block.

### 2026-12-16 — City167 [Forwarded pass keys](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city167-forwarded-pass-keys)
Water, hair and tiled lighting account for five additional verified lifetime edges. 289 census tests passed.
The published renderer bundle matched the local build after deployment.

### 2026-12-16 — City167 [Private blur and staging](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city167-private-blur)
PO-25 row 170 now records the mode-two private seed, raw pass zero and HDR resolve against the staging tuple.
City167 passed staging and started with 1,605 uncovered. All 85 focused tests passed after restoring the combined missing-job report.

### 2026-12-16 — City166 [Unlinked storage and teardown](docs/design/renderer-coverage.md#city166-unlinked-storage)
Selector 15 isolates the owned storage after a transient lease drops. Verified the two wider row 180 teardown detours. The ELF installer checks, loader gate, 49 primitive tests and 288 census tests passed. No new boot since City162.

### 2026-12-16 — City165 [Prior color storage and fade](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city165-prior-color-storage-and-fade)
The longer City162 run reached an active fade after six captures. Mode 2 selected layer zero with a private copy.
City165 adds the prior color storage handler. 64 calls gained verified isolation, two explicit traps remain.

### 2026-12-16 — City164 [Keyed transient buffer proof](docs/engine/boundary-coverage/live-anykyty/buffer-replay.md)
The original and staged caller graphs establish nonzero keys at 84 sites. The scan requires the installed prior storage, registry and keyed entry bridges. The 18 dynamic sites stay open. All 286 census tests passed. The executable is unchanged.

### 2026-12-16 — City163 [MainView RT access](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city163-mainview-rt-access)
City162 passed the City161 cascade stop and recorded all four slices. Tiled lighting later lost the current shadow depth.
City163 redirects 0369F89D to the shared RT consumer. The paired census gained one call. Guest branch execution remains unverified.

### 2026-12-16 — City161 [Weathering access](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city161-weathering-access)
Shared 062FDC60 entry now declares and binds both views. The 55 focused Rust tests and 283 census tests passed.
MV-06 recorded all three weathering stages. A range 54 embedded draw held up CS131 at frame 1332.

### 2026-12-16 — City158 [Water strip and City159–160 coverage](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city158-water-strip)
Water strip recorded at 2380. Eight identical late captures through 3753. The 1,800 s timeout stopped Kyty after lighting recorded frame 3796.
Verified 38 additional CPU paths on the same pair, now 3,358/5,116 (65.64%). [Coverage checks](docs/design/renderer-coverage.md).

### 2026-12-16 — City157 [Water descriptor layout](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city157-water-descriptor-layout)
The optional scene draw passed resource acquisition and stopped in the shared binder at 2441.
The mounted pass 13 shader pair uses a fragment-only image bank and a nonzero first row.

### 2026-12-16 — City156 [Optional water strip](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city156-optional-water-strip)
At 2400 the main view recorded a model draw and 12 water dispatches before exit 321. The optional strip requested one instance starting at 127.
The first 300 MV-08 frames produced 205 MV-14 omission lines (429,307 bytes) compared with 27,191 (115,207,843 bytes) in City155.

### 2026-12-16 — City155 [Late loading and first tiled draws](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city155-late-loading-and-first-tiled-draws)
Ambient first use enabled the first 139/180 tiled lighting draws. Six identical spinner captures preceded a model material stop at 3806.
583 host and 10 resource tests passed. The stable omission message patch postdates the live run.

### 2026-12-16 — City154 [Streamed light textures](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city154-streamed-light-textures)
The light array now defers streamed mip validation to the upload owner. 582 focused tests passed.
PS6175 reached general input transitions and reported one missing seven-layer image.

### 2026-12-16 — City153 [Scene initialization](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city153-scene-initialization)
Both tiled color attachments passed the first LOAD checks. PS6175 reached light texture 0, mips 3–7.
581 focused tests passed including first-use clear values and ranges.

### 2026-12-16 — City152 [First tiled attachment use](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city152-first-tiled-attachment-use)
PS6175 reached attachment validation with 91 textures in 128 slots. Scene color had no initialized base subresource.
580 focused tests passed. The separate mounted shader test passed both CS2705 variants and CS2706.

### 2026-12-16 — City151 [Sustained loading](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city151-sustained-loading)
The bounded cold pipeline budget got past the City150 watchdog. Four identical captures preceded the black spinner.
Late CS2705 binding 7 rejects the sampled view at epoch 1476 and MV-14 loses its mask arguments.

### 2026-12-16 — City150 [Cold graphics pipelines](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city150-cold-graphics)
City149 and City150 ended at the game watchdog within the 900-second allowance. City150 compiled 64 pipelines in 14.36 seconds before the last progress marker.
530 tests passed and 11 were ignored. Neither run reached the first screenshot.

### 2026-12-16 — City147 [Reveal and mask dispatches](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city147-reveal-and-mask-dispatches)
All 18 reveal passes prepared in 8.75 seconds. CS137–154 and CS2707/2708 recorded. Generation 1272 presented. The capture showed loading art.
The 155-second timer ended the run while private proxy work was still advancing. All 180 tiled draws were omitted.

### 2026-12-16 — City146 [Comparison default and tiled lighting inputs](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city146-tiled-inputs)
At 1264 the selected white default received a D32 clear. CS144 passed. The watchdog fired during reveal preparation after the slot 14 variant.
520 tests passed, 11 ignored. PE isolation held at 3,320 of 5,116. The Engine Map gained 14 reviewed entries.

### 2026-12-16 — City144 [Depth comparison sampling](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city144-comparison-samplers)
CS137 passed the previous comparison refusal. CS144 failed its depth view check on the 36D8D85F input. The watchdog fired at 08BD3A40.
511 tests passed, 10 ignored. No world image captured.

### 2026-12-16 — City143 [Job 79 hair tile clear](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city143-hair-tile-publication)
The 160×90 clear recorded at 1206. D9865C25 selected transparent black. All six classifier stages recorded after 558 caster draws.
CS137 passed the type and stride checks and stopped at comparison sampling. 507 tests passed, 10 ignored. The separate device lifetime test passed.

### 2026-12-16 — City142 [Eye flag type and buffer strides](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city142-classifier-image-arm)
- Added unsigned lowering for linked A490 and byte strides 4 and 32. 496 focused tests passed, 9 ignored. Staged gate passed. No change to PE isolation.
- The active D9865C25 branch lacked its wrapper. CS137 was not reached. Epoch 1321 recorded the eye clear and reported sampled presentation. The screenshot still showed loading art. Private proxy work reached 1346.
- Verified live Engine Map index and renderer hashes against the local build. 244 reviewed entries and no missing anchors or slot mismatches.

### 2026-12-16 — City140–141 [Embedded pose order and reveal packet](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city140-and-city141-transform-order)
- Corrected B261 and sampled skin lookup. City140 missed two embedded views. Added pre-pose decoding for the two verified transform methods. 495 tests passed, 9 ignored.
- City141 recorded 679 caster draws and six classifier dispatches. Reveal resolved all inputs but rejected CS137 numeric type and strides. Sampled present at 1323 still showed loading art.
- Three canonical sites and community use records added. 14,792 entries, 244 reviewed, 3,320/5,116 isolated. Caster exclusions 1–6423 enabled.

### 2026-12-16 — City138–139 [Reveal inputs](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city138-reveal-inputs)
- Corrected the CS2702 program-key mismatch after City138. City139 recorded a 460,800-byte Job 74 clear in frame 1259. The sampled world route presented that generation. Visible gameplay remains unverified.
- Reveal reported two outstanding inputs, the B261 cascade semantic and the sampled skin record. No reveal dispatch or PO-13 evaluation claimed. Caster exclusions 1–6423 remained enabled.
- 486 tests passed, 9 ignored. Seven canonical comments, four named sites, 14,789 Engine Map entries, 241 reviewed. Isolation unchanged at 3,320/5,116.

### 2026-12-16 — City137 [Embedded shadows and classifier](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city137-embedded-blocks)
- Both compound blocks now select resources and poses, scope state and record supported draws. 443 focused tests passed, 9 ignored. No live embedded draw marker.
- All four range 54 lists complete, 675 draws recorded. World-route presentation logged, visible gameplay unverified. MV-09 reveal and PO-13 skipped.
- Seven guarded calls raised isolation to 3,320/5,116. Eight caller reviews, community refresh and build passed.

### 2026-12-16 — City135–136 [Compound shadows and image preflight](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city135-compound-and-direct-tree-routes)
- City135 recorded 664 draws across four complete range 54 lists after direct wind and default compound support. The active mask passed scene checks. No world submission proven.
- City136 preserves whole-upload mip coverage before the first barrier. A different embedded caster prevented live verification. CS123 missed 814466D0 mips 1–7.
- Stage gates passed. 46 tracker and 410 host tests passed, 9 ignored. Eight caller reviews passed. Five more guarded calls bring PE isolation to 3,313/5,116. Community refresh and build passed.

### 2026-12-16 — City134 [Carried casters](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city134-carried-casters) and [configured extent](docs/design/renderer-coverage.md#city134-configured-dimensions)
- Direct VS6680 wind inputs and scoped kind 3 state landed. The new list population reached trees_standard_wind pass 22. Compound 063540A0 appeared on slices 0 and 3. Classifier scene preflight isolated one incomplete eight-level mask.
- 365 host and 42 census tests passed. Stage gates passed. Four verified CPU calls raised isolation to 3,308/5,116. Public renderer and index hashes matched the rebuilt site at 77135c1e0.

### 2026-12-16 — City133 [Density recording](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city131-density-shadow-mips) and [viewport guards](docs/design/renderer-coverage.md#city133-viewport-guards)
- Enabled optional linear compute derivatives. Job 36 recorded CS1288 and CS1291 twice at epoch 1156. Six classifier stages prepared. Next stop at USER[0]+3C0, semantic 814466D0, mip 1 layer 0.
- 15 device and 41 census tests passed. Stage gates passed. Eight verified CPU viewport paths raised PE isolation to 3,304/5,116. Live renderer and index hashes matched the rebuilt site at 6707312dc.

### 2026-12-16 — City131–132 [Density shadow mips](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city131-density-shadow-mips)
- Job 36 now prepares CS1288 and two CS1291 dispatches for range 26. City131 missed the 03180370 thunk. City132 handles the thunk and direct entry. CS1288 reached pipeline validation and was omitted on capability 5350. CS123 still stopped on C6F8AAEE mip 1.
- 338 focused host tests and 16 scheduler tests passed. Both stage gates passed. The PE pair is unchanged at 3,296 isolated sites. The live Engine Map gained 17 anchors and both public JavaScript hashes matched.

### 2026-12-16 — City129–130 [Light type selection and ambient bank](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city130-classification-and-volume-bank)
- CS124 selected ten views across 99 sorted lights. All 13 cube rows were outside the texture branch. AAB0CCB1 resolved to the D32S8 stencil sibling. Six classifier stages prepared and zero recorded before the missing mip stopped MainView.
- Verified 333 host tests, original CS124 shader variants, ten stencil tests, 43 census tests, 16 AnyKyTy profile tests and stage gates. The public index and renderer hashes matched the 3,296/5,116 rebuild after four scene-target redirects were verified.

### 2026-12-16 — City126–128 [Paired reference capture and native classifier](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city127-paired-classifier-captures)
- AnyKyTy reached the balcony. Launch-time CDB confirmed 56 empty records over eight dispatches in three contexts. The same build assigned different IDs, so the reader checks hashes and owner words.
- Native CS123 prepared. CS124 has four cube mismatches left after seven descriptor errors and two stride errors cleared across the pair. Row 99 stayed incomplete. The capture showed loading art.
- Verified temporary camera activation and restoration plus embedded atlas upload. PE isolation rose three to 3,292/5,116. The public index and renderer hashes matched the refreshed build. Passed 328 host tests, 42 census tests, nine capture tests and stage gates.

### 2026-12-16 — City125 [caller coverage](docs/design/renderer-coverage.md#city125-review-of-existing-caller-blocks) and [scene tail](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city125-scene-tail-order)
- Verified 17 more isolated calls in the same staged image. Coverage reached 64.29%. All 53 focused census tests and seven probe reader tests passed.
- Both classifier probes installed in stock Kyty. Neither fired before the 100-second timeout. City124 remains the latest native result.
- Published 17 new reviewed Engine Map entries. Both public bundle hashes matched the build, with 14,759 anchors and 1,620 documented installed hooks.

### 2026-12-16 — City124 [classifier samples](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city124-classifier-samples)
- Added gated scene 19 depth, the full cascade mask and the clear pass's explicit empty D122. Passed 362 focused tests with eight ignored.
- CS123 binding failures fell from five to two and CS124 from twelve to eleven. Neither dispatched. The same 145 draw identities still had 122 complete pixel tables.
- PE isolation stayed at 3,272/5,116 for the fifteenth boot. Published 20 reviewed entries and verified both live bundles against the local build.

### 2026-12-16 — [City123 classifier order](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city123-runtime-check)
- Kept the early CPU capture and moved row 99 after CS2706. The full material mask and scene 19 depth passed CS124 binding checks. Errors dropped from 14 to 12. Classification did not record.
- Corrected the City122 interpretation of projection and lights. Both lookups succeeded. The missing shadow reveal prevents the CS2707/2708 mask pair. MV-14 still has 122 complete input tables across 145 inspected draws.
- Passed 302 release tests with eight ignored. Verified both public bundles for 14,722 anchored entries and 1,620 documented installed hooks.

### 2026-12-16 — [City121 and City122 tiled inputs](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city121-and-city122-verification)
- Published persistent F9 scatter updates and preserved disabled water slots. The first 145 matching draw tables had 66 missing bindings across 11 slots, down from 386 across 14.
- City121 stopped inside the heartbeat dump. City122 passed that point with the witness off. Added a report-only option after the run. The CS2708 mask was missing on all 145 inspected draws.
- Release tests passed 283 with seven ignored. All 11 parser tests passed. Rebuilt coverage and the Engine Map with 21 additional documented entries.

### 2026-12-16 — City120 [water and packed shadows](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city120-water-and-packed-shadows)
- Passed 275 focused tests including the packed Vulkan fixture with staged symbols. Three mounted combinations linked 199/240 shader pairs each. Staged 994 imports and 1,071 exports, zero unresolved. Static isolation stayed at 3,272/5,116.
- On 145 matched MV-14 draws B202 resolved 145 times, B469 52 and B492 73. Missing bindings fell from 656 to 386 across 14 slots with no regressions (local target/city120-bindings.json).
- B495 and B496 were null on every matched draw. The first MV-14 batch at epoch 1258 produced no pass receipt. MV-08 recorded 22 times. No device loss observed.

### 2026-12-16 — City119 [history reads](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city119-history-reads)
- 271 focused host and three keyed image tests passed. Six mounted variants each linked 199/240 pairs. Staged 994 imports and 1,071 exports, zero unresolved. Static isolation stayed at 3,272/5,116.
- On 145 matched MV-14 draws B423 and B425 resolved 145 times each, B426 78 and B427 139. Missing bindings fell from 1,163 to 656 across 17 slots with no regressions (local target/city119-bindings.json).
- CS124 now reports incompatible cube elements 8, 9, 11 and 13 independently. MV-08 recorded 22 times but the first MV-14 batch issued no pass receipt. No device loss observed.

### 2026-12-16 — City118 [tiled lighting](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city118-tiled-lighting)
- Passed 250 focused release tests and four mounted checks including both B780 variants. Staged 994 imports and 1,071 exports with zero unresolved. The PE census held at 3,272/5,116.
- City118 recorded CS273 21 times. Against City117 on 145 matched draws, B780 resolved 145 times and A1588 eight. Missing bindings fell from 1,316 to 1,163 across 21 slots with no regressions (local target/city118-bindings.json).
- CS124 rejected a streamed cube at N1 upload. The follow-up moves shape validation to individual array elements and still refuses incompatible views. Follow-up release tests passed 257 with five ignored. Runtime confirmation pending.

### 2026-12-16 — City117 [tiled light volume](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city117-tiled-light-volume)
- Bound the keyed 13-slice R32_UINT volume to the fragment and CS124 paths. The first comparable batch dropped from 24 to 23 missing slots and 1,461 to 1,316 misses. B628 resolved 145 times without a binding regression.
- Passed 38 keyed tests, 230 focused host tests and all three mounted checks. The graphics audit linked 199 of 240 pairs. Staging resolved all 994 imports and the PE scan remained at 63.96%.
- Lighting recorded 21 times through epoch 1256 without a reported watchdog fatal or device loss. Four classifier stages prepared. Writer completion and scene output remain unverified. Engine Map checks passed with 111 reviewed entries.


### 2026-12-16 — City114–116 [frame watchdog](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city114-and-city115-frame-watchdog)
- City114 showed the prior frame released. City115 live stacks caught recursive renderer pool locking during classifier sample packing at epoch 1225. Pass the owner's queue family through both paths and preserve watchdog behavior.
- Passed 20 frame tests, 222 focused release tests and two mounted checks. Staging resolved all 994 imports. City116 kept the same PE coverage and the Engine Map check passed with zero slot mismatches.
- City116 presented and finished CPU release at 1225. Lighting recorded 38 times through 1255. The first MV-14 batch omitted all 180 draws, with 1,461 misses across 24 slots in the repeated 145 draws.


### 2026-12-16 — City113 [unsigned indexed views](docs/engine/boundary-coverage/live-anykyty/city103-tiled.md#city113-unsigned-indexed-views)
- B493 and B494 resolved on all 145 diagnosed draws. 1,461 misses remain across 24 slots. The 180 omitted draws still produced no tiled pass receipt.
- 210 release tests and three mounted tests passed. 199/240 lighting pairs linked. Only the two intended image component declarations changed across 11,888 bindings. Gate 994 imports and 1,071 exports, none unresolved. Same staged PE, 1,844 uncovered.
- The watchdog fired at 08BD3A40 again without concurrent IDA or site builds. Lighting recorded through generation 452, no saved screenshot. The delay source is unresolved.


### 2026-12-16 — City112 [table 1 fragment reads](docs/engine/boundary-coverage/live-anykyty/city103-tiled.md#city112-table-1-fragment-reads)
- B889 resolved on 145 draws. 1,751 misses remain on 26 slots. B628 reaches the same unregistered record as CS124. The carried caster accepts the ambient and bit-zero row sizes. CS131 still lacks a complete depth receipt.
- 208 release tests and three mounted tests passed. 199/240 lighting pairs linked, both table 1 samples fragment-only. Gate 994 imports and 1,071 exports, none unresolved. Same staged PE, 1,844 uncovered.
- All 180 draws omitted. Lighting recorded through generation 406 before the frame watchdog fired at 08BD3A40. No screenshot or confirmed visible gameplay.


### 2026-12-16 — City111 [scene samples](docs/engine/boundary-coverage/live-anykyty/city103-tiled.md#city111-scene-samples) and [cascade dependencies](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city111-classifier-volume-and-cascade-dependency)
- B212 removed three misses. 1,896 remain on 27 slots. B493/B494 have unsigned views against float declarations. CS124 found the B628 record but no native owner. The tiled resolver incorrectly assumed table 1 meant vertex visibility.
- 190 release tests and two mounted tests passed. Gate 994 imports and 1,071 exports, none unresolved. Same staged PE, 1,844 uncovered. Engine Map 14,624 anchors, 102 reviewed.
- All 180 draws omitted. Normal startup reached generation 445 before the known watchdog wrote 4D8BD421 to address zero. Fault bytes match the original ELF. Delay source unresolved.


### 2026-12-16 — City110 [water samples](docs/engine/boundary-coverage/live-anykyty/city103-tiled.md#city110-water-samples) and [classifier selections](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city110-shared-classifier-samples)
- B201 and B203 removed 197 missing inputs across the same 145 draws. 1,899 remain across 28 slots. CS123 accepted B484, leaving five blockers. CS124 still has nine. Four classifier stages prepared.
- 160 focused release tests and two mounted tests passed. Gate 994 imports and 1,071 exports, none unresolved. Same staged PE as City109, 1,844 uncovered. Engine Map 14,617 anchored entries, 95 reviewed.
- Sampled present at epoch 1244, loading artwork at 105 s. Lighting recorded through generation 417. No device loss reported in 140 s. Visible native gameplay remains unverified.


### 2026-12-16 — City109 [storage texel and light grid](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city109-storage-texel-and-light-grid)
- CS130 prepared with the C126 float texel view. CS124 accepted A178 and its stride. Four stages prepared. CS123 and CS124 still missing six and nine bindings respectively, so no classifier dispatch.
- 150 release tests plus both mounted tests and 257 census tests passed. Gate 994 imports, 1,071 exports, none unresolved. Verified 0113D4BE brings isolation to 3,272/5,116.
- Sampled present logged at 1254. Loading art at 105 s with the caster skip. The same 145 draws lack 30 tiled inputs, 180 omitted total. See target/ps5-kyty-city109.log.err and target/city109-bindings.json.

### 2026-12-16 — City108 [feedback and constants](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city108-feedback-and-constants)
- Stock 0643AA30 selected cursor 2 and published the constructor value 1.0. CS123 accepted the 240-byte class-3 aux row. Mounted CS130 required a writable float texel descriptor.
- 148 release and two mounted tests passed. Gate 994 imports, 1,071 exports, none unresolved. Census 3,271/5,116. Diagnostic caster skip, loading art at 105 s. See target/ps5-kyty-city108.log.err.

### 2026-12-16 — City107 [shared classifier inputs](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city107-shared-classifier-inputs)
- CS124 and CS130 joined A153, B154 and B182. CS130 still needs the C126 completion receipt. Row 88 awaits a completed writer. Three stages prepared, no classifier dispatch.
- 75 release and 256 census tests passed. Gate 994 imports, 1,071 exports, none unresolved. [Three verified block edges](docs/design/renderer-coverage.md#regular-resource-access-and-startup-curves) bring isolation to 3,271/5,116.
- Normal startup with diagnostic caster exclusion reached lighting generation 432. Sampled present logged, loading art at 105 s. MV-14 still omitted 180 draws. Local evidence in target/ps5-kyty-city107.log.err and target/city107-bindings.json.

### 2026-12-16 — City106 [live classifier acquisition](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#city106-live-acquisition)
- Stage gate 994 imports and 1,071 exports, none unresolved. Same PE as City105. Lane 2 read root and lane 0 write root resolved to distinct buffers. Raw view matched the four-byte writer.
- CS130 still needs B182, A153, B154 and a completion record for C126. CS123 and CS124 remain incomplete. No readback or shadow reveal. Same 2,096 missing input occurrences across 145 draws.

### 2026-12-16 — [Classifier feedback ring](docs/engine/boundary-coverage/batch-live1/R-classifier-light-inputs.md#native-scalar-ring-acquisition)
- City105 selected read lane 2 and write lane 0. Added native lease acquisition for the four-byte roots and raw view. 56 focused release tests passed. CPU visibility and GPU write retirement remain open.
- Seven new canonical sites and Engine Map descriptions cover the feedback constructor and four empty scene branches.

### 2026-12-16 — City105 [empty scene views](docs/engine/boundary-coverage/live-anykyty/city103-tiled.md#city105-empty-scene-views)
- 95 release tests passed. 199/240 mounted pairs linked. Stage gate 994 imports and 1,071 exports, none unresolved. Same staged image as City104.
- Generation 426 confirmed the empty selection for B192/194 on 145 draws each and B193/198 on 19 each. Missing bindings fell from 2,424 to 2,096 across 30 slots.
- CS289 recorded. MV-09 lacked the range 70 classifier. CS123 lacked F937ECB3 and CS130 lacked the typed buffer triple at owner +B0h. CS2707 lacked the shadow reveal. No MV-14 pass receipt.

### 2026-12-16 — City104 [camera coverage](docs/design/renderer-coverage.md#camera-transform-publication)
- On the City103 pair, 23 calls to 002EB080 and one each to 036640F0 and 0198C9D0 now have verified internal cuts. 3,268/5,116, up 25. City103 logged 002EB38C.
- Eleven census tests and ten emulated ABI cases passed. Canonical export added two functions. Three camera entries now document inputs, outputs and use.

### 2026-12-16 — City103 [tiled lighting inputs](docs/engine/boundary-coverage/live-anykyty/city103-tiled.md)
- 64 release and 11 census tests passed. Mounted links 199/240. Stage gate 994 imports, 1,071 exports, none unresolved. Same PE isolation as City100.
- Same 145 draws, 39 to 34 missing slots, 3,149 to 2,424 missing occurrences. A148, A153, B173, B195 and B428 resolved. B192/193/194/198 still null.
- Sampled present logged, visible world unconfirmed. PO-25 still lacks the general blur pyramid and 64-byte 39C1323B record at 03853104.

### 2026-12-15 — VS5146 after City100
- Corrected BC851C9B reflection and the consumer's required type on the pinned shadow stage. Reused the selected fixed texture resolver for B248 through B250, with exact record identity and B248 override checks.
- 37 release tests passed including mounted pass 23 and B248 replacement. Binding 11 now reflects Uint. Local evidence in target/city101-final.log. No integrated boot of these follow-up changes yet. Verify both selected images and the actual VS5146 draw in the next batch.

### 2026-12-15 — City100 [paired trunk completion](docs/engine/boundary-coverage/batch-live1/AJ-tree-caster-hang.md#city100-paired-completion)
- 150 focused host tests passed, 994 imports resolved. All five compared coverage files matched City97 reviewed. The refreshed site reports 3,243/5,116 isolated calls and 14,582 anchored entries.
- Both completion words arrived for the five and six group draws. Neither lane buffer changed. Do not infer a production fix. VS5146 still refused B199, B248 and B249. The 39 distinct MV-14 input gaps remained across the same 145 draws as City97.
- Local evidence in target/ps5-kyty-city100.log.err, target/city100-frame.png, target/city100-groups.txt and target/city100-bindings.json.

### 2026-12-15 — City99 [selected ripple records](docs/engine/boundary-coverage/batch-live1/AJ-tree-caster-hang.md#city99-selected-ripple-records)
- 146 mesh tests including the mounted archive, two Vulkan diagnostic tests and 14 reader tests passed. 994 imports resolved, 1,873 uncovered. The scan enumerated 1,253 init passes and 28,659 main passes.
- No retired wind reports. B228 through B231 remained Stock on pass 37. The selected records require the mounted texture lookup used for the empty-slot case. No new PE sites.
- Local evidence in target/ps5-kyty-city99.log.err, target/city99-frame.png and crates/skylinevice-arena-host/target/archive-census/main/bindings.tsv.

### 2026-12-15 — City98 [six wind groups](docs/engine/boundary-coverage/batch-live1/AJ-tree-caster-hang.md#per-draw-checks-for-0-6682)
- 384 host tests, two shader tests and 13 reader tests passed. 994 imports resolved. All five compared coverage files matched City97 reviewed, 1,873 uncovered.
- Four retired draw-0 samples at generation 450 had 2,496 exit observations. All 1,923 observed low bytes matched, max bound 1. No paired sample. The probes alter timing and shader code. No fix inferred from the absence of a device loss.
- Local evidence in target/ps5-kyty-city98.log.err, target/city98-frame.png and target/city98-groups.txt.

### 2026-12-15 — City97 [frame and hair coverage](docs/design/renderer-coverage.md#frame-publication-and-hair-compute)
- 383 release tests passed, 994 imports resolved. The preboot census had 1,886 uncovered. Review of the same installed blocks verified nine frame calls and four hair calls. 48 census tests passed. Community refresh, contract checks and build passed.
- Six workers prepared 144/144 remaining pairs in 4.98 s. Still 39 distinct missing inputs across 145 draws and 180 omissions. CS123 light type and CS280 backing errors cleared, three classifier stages prepared. PO-17 still lacks a full post write.
- Generation 467 logged a sampled present then device loss before the 90 s capture. [AJ](docs/engine/boundary-coverage/batch-live1/AJ-tree-caster-hang.md) records the first missing marker. Local evidence in target/ps5-kyty-city97.log.err, target/city97-bindings.json and target/city97-reviewed-coverage.

### 2026-12-15 — City96d classifier and tiled lighting
- 379 release tests passed. All 994 imports resolved. The staged PE census held at 3,230/5,116. The last MV-14 input audit preceded the deliberate null write at 08BD3A40. Timing alone does not establish which work triggered the watchdog.
- Three classifier stages prepared. CS123, CS124 and CS130 refused. The feedback ring selected cursor 2, read root 101859EFE0 and write view 10185A9460. No GPU completion receipt. CS289 and CS2705/2706 recorded, CS2707 still needs shadow reveal.
- The 598EAD6B geometry buffer and four water textures dropped out of the missing reports. Local evidence in target/ps5-kyty-city96d.log.err and target/city96d-gate.txt.

### 2026-12-15 — [Zero-size classifier and reveal uploads](tools/ida/batches/planezero/README.md)
- Verified both call sites and the three empty-upload branches. A zero semantic word keeps the previous slot. With a selected word and no quads, the engine clears the slot.
- Refreshed the canonical export, eight query copies, three pseudo-C bodies and Engine Map. Five new entries have parent anchors and documented inputs and outputs.

### 2026-12-15 — [City95 tiled lighting](docs/design/ps5-upscaler-boundary.md#city95-tiled-lighting-inputs)
- 330 release tests and seven comparator tests passed. Stage gate resolved 994 imports. Same diagnostic skip as City94. Last logged generation 436 versus 463 in City94, with no speedup established.
- First report matched all 145 draws with binding errors. Eleven more inputs resolved, 50 to 39 missing slots and 3,805 to 3,149 missing occurrences. All 180 draws still omitted. CS289 and CS2705/2706 recorded, shadow classifier incomplete, PO-17 missing full post write.
- Local evidence in target/ps5-kyty-city95.log.err, target/city95-bindings.json and target/city95-frame.png. The 212-second capture still shows loading art.

### 2026-12-15 — [City95 terrain isolation](docs/design/renderer-coverage.md#terrain-indirection-block)
- Preboot census had 1,904 uncovered. Review of the same PE pair verified 18 terrain calls behind the native indirection cut, leaving 1,886. The page refusal and feedback rollovers remain open.
- 35 boundary tests and five terrain tests passed. Community refresh, contract checks and build passed. Local comparison in target/city95-reviewed-coverage against target/city95-coverage.

### 2026-12-15 — [Directional visibility feedback](docs/design/ps5-upscaler-boundary.md#directional-visibility-feedback)
- Implemented the row 88 lane and store decisions from 0643AA30. Confirmed the single-component CS130 store at +1D4 in mounted stage df1237b913100fbe. All 23 focused tests passed. Live ring creation, producer, completion and CPU publication remain open.
- City94 logged the reveal refusal before row 212. CS130 and the zero-quad plane owner remain unresolved. PO-17 still lacked a full write. Local artifacts target/city94-frame.png, target/city94-cs130.asm and target/city94-feedback.log.

### 2026-12-15 — [City93 and City94 tiled lighting](docs/design/ps5-upscaler-boundary.md#shadow-input-before-tiled-lighting)
- City93 reached frame 441 with loading art at 212s. City94 frame 446 resolved three more frame textures after correcting the indexed semantic lookup. The first 145 draws reporting input errors went from 64 distinct missing slots in City91 to 53 and then 50. Both runs still omitted all 180 draws.
- City94 passed 322 focused tests. Staged PE isolation remains 3,212/5,116. The Engine Map now has 14,577 anchors and 1,619 documented installed hooks, including the deferred-target guard at 0092A4CD. Local logs target/ps5-kyty-city{91,93,94}.log.err.

### 2026-12-15 — [Shadow resolve control flow](docs/design/ps5-upscaler-boundary.md#shadow-input-before-tiled-lighting)
- 036BAFA0 and 036BAFAD return the out-of-line shadow reveal to 036ABC5F. Moved row 275 to the range 71 branch with row 147. Retained the reveal requirement for the tiled reads. Added sampled-view, geometry and frame input joins. All 321 focused tests passed.
- [Four canonical sites](tools/ida/batches/shadowjoin/README.md) have Engine Map input, output and role notes. City93 census 3,212/5,116, unchanged. Map checks passed with 14,574 anchors and no slot mismatches.

### 2026-12-15 — [Bloom routing](docs/design/ps5-upscaler-boundary.md#bloom-dependency-of-local-exposure)
- Implemented the row 80 and 86 planner for all eight compute-to-graphics transitions and the all-compute path. The 253 focused tests passed, including three planner tests. No live PO-14 recording or new coverage credit.

### 2026-12-15 — [City91 scoped render state](docs/engine/boundary-coverage/chunks/phase-job-1.md)
- Stage 276761eb passed 994 imports and 1,071 exports. Frame 433 recorded CS289 at 160×90×1 and CS2705/2706. No independent proof of mask completion. MV-13 lacked the shadow reveal for CS2707. MV-14 lacked CS2708 and pixel bindings. PO-17 lacked a full write. No RSF call.
- After boot, reviewed 002CDFE0 and the converted TLS helper against both PEs. Exactly 63 direct sites changed to stock-ok. Boundary coverage rose from 3,149 to 3,212/5,116 (62.78%), leaving 1,904 uncovered. All 31 census tests passed. Engine Map rebuilt with 14,570 anchors.
- Local evidence in target/ps5-kyty-city91.log.err, target/city91-frame.png and target/city91-reviewed/edges.tsv. The pre-boot census and ledger preserve the original 1,967 uncovered sites.

### 2026-12-15 — [Water and bloom publication](tools/ida/batches/opticalrows/README.md)
- Six instruction sites verified after reopening. Four function bodies refreshed. MainView remains a header-only fallback. Engine Map regenerated from City90 with 14,570 anchors, all 1,618 installed contracts documented and zero link-slot mismatches.


### 2026-12-15 — [City90 mask dispatch](docs/design/ps5-upscaler-boundary.md#scene-mask-storage-and-dispatch)
- Staged gate passed with 994 imports and 1,071 exports. PE count unchanged. Normal run with caster 1-6423 omitted lost the device during the 0-6682 batch. The rotation refusal followed the loss. No screenshot. See target/ps5-kyty-city90.log.err.
- Implemented F12 and F14 snapshots, B395 water lookup and unsigned B12/B395 loads. Corrected the missing 036A16BC/16BF halves. The mounted CS289 and City90 grid regressions passed in 250 focused tests. No later boot.
- Added [all-packet tree diagnostics](docs/howto/boot-howto.md#inspect-a-tree-caster-batch) to capture both materials within a batch. PO-14 bloom remains unrecorded.


### 2026-12-15 — [Scene 26 canonical update](tools/ida/batches/scene26/README.md)
- Verified the gate, companion binding and dispatch on canonical reopen. The three names and comments match the text export. MainView 0369E590 remains a Hex-Rays header-only fallback.
- Updated the Engine Map to 14,564 anchored entries. The three sites have input, role and output notes. Contract check and build passed. City89 PE coverage remains 3,149/5,116.

### 2026-12-15 — [City89 producer dependencies](docs/design/ps5-upscaler-boundary.md#city89-producer-dependencies)
- Staged PE unchanged. Normal run with wind-tree caster skip and RSF diagnostics reached epoch 1316 before timeout. Local target/ps5-kyty-city89.log.err and target/city89-frame.png. Both previous lookup failures cleared.
- Row 53 CS289 is the candidate writer for the scene 26 mask. Check typed storage and upstream inputs. PO-17 needs VIEW_F168 and three grid inputs. [Three sites queued for IDA](docs/engine/boundary-coverage/live-anykyty/scene26-names.tsv), not applied.
- The captured camera pair now passes with a per-axis rotation error bound. Seven camera tests passed after the boot. No runtime RSF dispatch claim.

### 2026-12-15 — [City88 material and exposure follow-up](docs/design/ps5-upscaler-boundary.md#city88-world-frames)
- City88 advanced through epoch 1818 before timeout. Camera index 1 passed. Index 0 failed the view and basis check. The diagnostic now reports both matrices without changing acceptance.
- Registered the existing keyed buffer lease for typed views. PO-17 now follows the opaque black backing to its +0x28 record. All 232 focused host tests passed including mounted lighting, generation and camera checks. No new PE entry cuts.
- Verified that the public Engine Map bundle matched the local build byte for byte.

### 2026-12-15 City88 — [typed grid retirement](docs/engine/boundary-coverage/live-anykyty/grid-retire.md)
- Isolated 25 additional calls through 002F0BE0. The staged comparison against City87 changed only those calls. Six lifetime tests, 29 census tests, release branch checks and the loader gate passed.
- Normal startup with the wind-tree caster skip and RSF diagnostics reached epoch 1338. PO-13 published scene 26, depth and motion. CS2705 USER[2]+0x50 failed texel capability lookup and PO-17 could not resolve 0E769EF0. Local evidence in target/ps5-kyty-city88.log.err and target/city88-frame.png.
- Refreshed canonical export and community data. All 1,618 installed contracts documented, 14,561 anchored entries. Site checks and build passed.

### 2026-12-15 - Mode-6 jitter and the PS6302 scalar copy

City87 verifies [nonzero jitter](docs/design/ps5-upscaler-boundary.md#mode-6-projection-jitter) against the owner, camera dimensions, normalized offset and projection before computing the centered inverse. PO-13 reports independent scalar failures. Live jitter, motion convention and accepted history remain open.
199 of 240 lighting pairs link. All 398 modules passed Vulkan validation. 229 focused host tests and 378 shader tests passed with four shader tests ignored. No title run.

### 2026-12-15 - MV-14 lane reuse and shared recipe census

City86 links [198/240 pairs](docs/design/ps5-upscaler-boundary.md#range-80-recording). The standard gate admits 144 and the alternate 142 before live resource checks. Remaining first refusals cover 20 scalar joins, 14 reduction lifetimes and eight code-table bounds.
378 shader tests passed with four ignored. All 396 modules passed Vulkan validation, both hashes and both pixel outputs matched for every linked pair and 207 host tests passed. No title run.
Community refresh and build passed against the unchanged City38 PE. Only the scan label changed. No new ELF sites.

### 2026-12-15 - MV-14 quad loops and first linked global glints

City82 links [188/240 lighting pairs](docs/design/ps5-upscaler-boundary.md#range-80-recording), including 47 glints. The standard and alternate gates admit 141 and 132 recipes before resource checks. The Wave32 planner keeps quad neighbours together through reduction-controlled loops and preserves scalar values across the parity gather and ELSE reload.
371 shader tests passed with four ignored. All 376 modules passed Vulkan 1.3 validation, all 188 output pairs passed inspection and 207 focused host tests passed. No title run or live draw claim.

### 2026-12-15 - Five more tiled lighting pairs, offline

City79 links 120/240 [mounted recipes](docs/design/ps5-upscaler-boundary.md#range-80-recording), admitting 120 or 72 of 180 draws before resource checks. PS6196 and four siblings now pass the Wave32 scalar join checks. The remaining 69 quad exchange failures still lack convergence.
207 focused host and 363 shader tests passed with four shader tests ignored. Two offline scans agreed on every module hash and all 240 modules passed Vulkan validation. No title run.

### 2026-12-15 - MV-14 sibling lighting draws, offline

City75 visits all 180 selected commands and checks the [sorted readers](docs/design/ps5-upscaler-boundary.md#range-80-recording) for 115 linked recipes. The two plans admit 115 or 70 draws before resource checks. Row uploads and renderer-owned pipeline reuse are wired. 207 focused checks passed. No live draw or performance claim.

### 2026-12-15 - MV-14 first indirect light draw, offline

City73 wires the [standard tile-zero draw](docs/design/ps5-upscaler-boundary.md#range-80-recording) with a raw unsigned second output. The alternate path and 179 siblings still lack verified readers. No title run or complete lighting receipt.
204 focused host checks and 11 shader I/O checks passed. All 230 linked modules passed Vulkan validation. The new attachment check rejected City72 and passed all 115 linked City73 pixel programs.

### 2026-12-15 - MV-14 pixel inputs, offline

City72 corrected four unsigned pixel slots and joined PS6175 to the frame's scene, shadow, projection and inherited bindings. All 203 focused checks passed. The [pair census](docs/design/ps5-upscaler-boundary.md#sorted-light-inputs-for-ps6175) still links 115/240. All 230 modules passed Vulkan 1.3 validation. No title run.

### 2026-12-15 - MV-13 auxiliary mask pair, offline

Row 212 now prepares and records [CS2707/2708](docs/design/ps5-upscaler-boundary.md#auxiliary-tile-mask) when its writer receipts and inputs are available. The range-80 reader requires the retained reduced output.
City71 passed 201 checks including both mounted programs and the ragged R8_UNORM GPU reduction. No title run or live dispatch claim.

### 2026-12-15 - MV-14 rectangle expansion and mask inputs, offline

Both source modes use [six native vertices](docs/design/ps5-upscaler-boundary.md#tiled-lighting-before-exposure) per tile. The indirect buffer and VS6348 projection agree. CS2706 retains its two mask writers for the range-80 sampled views.
City70 passed 195 checks including both GPU reset modes and the mounted semantic joins. MV-13 supplies the third mask. No title run.

### 2026-12-15 - MV-08 to MV-14 material constants, offline

MV-08 now captures the [VS6348/PS6175 projection](docs/design/ps5-upscaler-boundary.md#tiled-lighting-before-exposure) with the reset grid. The packet builder uses a single F11 upload and six-vertex recipe state. A second reset invalidates the first snapshot.
City69 passed 188 focused host checks including mounted pairs and offscreen Vulkan tests. Three-vertex expansion, remaining bindings and the live MV-14 recorder are open. No title run.

### 2026-12-15 - MV-14 sparse lighting descriptors and Wave32 masks, offline

PS6175 now prepares paired 2D and cube arrays, private sorted records and a shared count against the linked pipeline layout. Host checks passed 175/175. Draw recording remains open.
The [City66 census](crates/sv-shader/evidence/tiled-lighting/city66.tsv) links 115/240 pairs. Vulkan 1.3 validation passed all 230 modules. Shader tests passed 358 with four ignored. No title run.

### 2026-12-15 - MV-14 sorted light records, offline
- [PS6175](docs/design/ps5-upscaler-boundary.md#sorted-light-inputs-for-ps6175) uses a private projection of the pending MV-08 batch. The diagnostic checks the active frame, numeric fields and typed sampled leases. Descriptor allocation and lighting commands remain open.
- [City60 census](crates/sv-shader/evidence/tiled-lighting/city60.tsv) now links 113/240 pairs. Standard 44, wetness 28, underwater 41, glints 0. All 226 modules passed Vulkan 1.3 spirv-val.
- City60 shader library tests passed 356 with four ignored. City62 passed 170 focused host tests including all mounted pair checks. No new game run or staged PE.

### 2026-12-15 - MV-14 register ranges and scalar joins, offline
- [City58](docs/design/ps5-upscaler-boundary.md#tiled-lighting-before-exposure) linked 92/240 pairs, up from 67. Standard 43, wetness 10, underwater 39, glints 0. All 184 modules passed Vulkan 1.3 spirv-val.
- 55 wave and 156 host tests passed. The mounted test now requires all 92 pairs and their four bank slots. No title launch, live bank acquisition or lighting submission.

### 2026-12-15 - MV-14 mounted graphics pairs, offline
- [Tiled lighting](docs/design/ps5-upscaler-boundary.md#tiled-lighting-before-exposure) now checks the selected recipe and indirect range, projects the vertex constants, links typed stages and locates both image arrays and counts.
- 67/240 pairs linked, up from 60. Standard 34, wetness 7, underwater 26, glints 0. All 134 linked modules passed spirv-val for Vulkan 1.3. Local city55 logs show 156 host and 61 shader tests passed.
- Five instruction sites verified after IDA reopen and published to the Engine Map. 14,521 anchors. No new PE or title boot. Live banks, pixel F11, rectangle handling and command recording remain open.

### 2026-12-15 - Range 157 exposure recorders, offline
- [PO-17](docs/design/ps5-upscaler-boundary.md#exposure-dependencies) now binds CS57 and VS523/PS608 independently. PO-18 checks the current draw and both allocation generations.
- 148 focused tests passed in target/city46-gpu.log including mounted linking and lowering. The four sampled source paths still need producer evidence. No title boot or PO-17 GPU completion claimed.
- Engine Map rebuilt with 14,516 anchored entries, 1,617 documented installed hooks and ten new static site contracts. PE isolation remains 3,124/5,116 on City38.

### 2026-12-15 - Material dispatch and luminance bindings, offline
- [MV-08 and PO-18](docs/design/ps5-upscaler-boundary.md#material-dispatch-and-exposure-after-city38) now record the paired classification and reduction when inputs are ready and acquire native luminance and tap leases for separable blur.
- 84 focused tests passed (target/city43-gpu.log). The mounted CS2706 GPU readback matched both images and 480 indirect dwords. CS2705 was lowered and its descriptors checked. No in-game claim.
- Keep title launches on hold until the known gaps are implemented. The indirect consumer, exposure writer, temporal handoff and omitted post rows still need work.

### 2026-12-15 - City36 to City38 material inputs
- [MV-08 input owners](docs/design/ps5-upscaler-boundary.md#city36-through-city38-material-inputs) advanced from 13 to 16 to 18 of 19. City38 B456 read 0x29. Replaced the guest wrapper walk with scene 26 primary acquisition after this run.
- Local target/ps5-kyty-city38.log.err and target/city38-frame.png show loading art with diagnostic caster omissions, no outstanding RT receipts and PO-13 skipped. No proof of a deadlock or native world presentation.
- Staging passed and the PE digest stayed d821ecf6. City38 passed 52 focused tests. The scene 26 follow-up passed 54 tests without a boot. Engine Map rebuilt with 14,506 anchored entries. [Canonical batch](tools/ida/batches/tilebind/README.md) verified 11 entries.

### 2026-12-15 - City35 diffuse arguments
- [MV-02 CS518](docs/design/ps5-upscaler-boundary.md#city35-diffuse-argument-reset) reset both indirect triples on the same 64-byte allocation resolved by the CS2705 audit. The preceding constant upload and downstream shader consumption are still open.
- Stage and census passed, 26 focused tests passed including GPU readback. Local target/ps5-kyty-city35.log.err and target/city35-frame.png show 31 RT retirements and loading art with diagnostic caster omissions.
- Matched inherited B10 and B169 to engine wrappers and four CPU rows to their published semantic IDs. The PE digest and isolation count are unchanged.

### 2026-12-15 - City34 depth and inherited state
- [Depth copy and 19 inherited inputs](docs/design/ps5-upscaler-boundary.md#city34-depth-and-inherited-state). The diagnostic copied depth from a cleared attachment. Ten slots were null and two views unresolved. No live writeback.
- Allocation test and 25 focused host tests passed including physical depth and stencil readback. Staging and census passed. Local target/ps5-kyty-city34.log.err and target/city34-frame.png show 44 RT retirements and loading art with diagnostic caster omissions.
- [Ten canonical entries](tools/ida/batches/tiledepth/README.md) verified on reopen. Engine Map rebuilt with 14,495 anchors and 932 entries with observed import traffic.

### 2026-12-15 - City33 material tile outputs
- [All 29 shader bindings](docs/design/ps5-upscaler-boundary.md#city33-initial-material-bindings) joined to the mounted pass and static sampler. Five storage images and two independent buffer leases verified. Depth alias, inherited inputs and actual dispatch remain open.
- Stage and census passed, 18 focused tests passed. Local target/ps5-kyty-city33.log.err and target/city33-frame.png show 36 RT retirements and loading art with diagnostic caster omissions.
- [Thirteen canonical entries](tools/ida/batches/tileoutputs/README.md) verified on reopen. Engine Map rebuilt with 14,485 anchored entries. PE isolation unchanged.

### 2026-12-15 - City32b material tile reset and alternate save
- [Native reset and reference failure](docs/design/ps5-upscaler-boundary.md#city32b-material-tile-arguments). City32 mistook dynamic rendering capability for an active scope. City32b fixed that check and sampled wrapper resolution. Staging and census passed, 15 focused tests passed including GPU readback.
- Native epoch 1239 recorded 120 commands of 720 vertices with zero instances. The 175-second boot ended on its timer. Local evidence in target/ps5-kyty-city32b.log.err and target/city32b-frame.png.
- [Reset](tools/ida/batches/tilereset/README.md) and [views](tools/ida/batches/tileviews/README.md) verified in canonical IDA. Engine Map rebuilt with 14,472 anchors and 1,617 documented installed hooks.

### 2026-12-15 - City31 tiled lighting and Engine Map
[Input audit and fresh reference](docs/design/ps5-upscaler-boundary.md#city31-tiled-scene-inputs-and-reference-comparison). Eight tests passed. City31 hit the frame watchdog at epoch 1319. City31b retired 70/70 RT submissions through 1353. City30late showed eight black scene conversions through 2401.
AnyKyTy city-ref31 reached visible 3D on an alternate save. Presents 5310–5359 averaged 0.995 FPS. Matched gate, selectors and argument alias. Native lighting draws remain skipped.
Engine Map 88cfd3dab verified live. All 1,617 installed hooks have behavior, inputs, outputs and source paths. All 1,576 intercepted renderer edges link to their hooks. PE coverage remains 3,124/5,116.

### 2026-12-15 - City30 raw scene check
[Scene diagnostic](docs/design/ps5-upscaler-boundary.md#city30-scene-diagnostic) blitted the PO-13 A image to the primary. Five PNGs from 1397 through 1434 were black. Ordered UI fade and PO-25 blur fade sampled separately. No proof of fade completion or normal composition.
62/62 RT submissions retired through 1443 in 225 seconds. Six focused tests passed. Community data built with 14,101 anchors. Local evidence in target/ps5-kyty-city30.log.err and target/city30-frame*.png.

### 2026-12-15 - City29 post scene publications
[Native scene pairs](docs/design/ps5-upscaler-boundary.md#city29-scene-colour) resolved at rows 9 and 54. PO-13 selected A, 2560×1440 RGBA16F. Motion and colour still had attachment layouts. No RSF evaluation. Camera inverse check failed at 1405.
The initial log missed the first 20 RT submissions during disk pressure. City29b retired 64/64 RT submissions through 1467 in 220 seconds. Four captures showed identical artwork. See target/ps5-kyty-city29b.log.err.
272 tests passed including same-output scene replacement on Vulkan. Community build validated 14,101 anchors with no errors and 1,992 uncovered PE sites.

### 2026-12-15 - City28 RSF sampling and camera validation
[View 15](docs/design/ps5-upscaler-boundary.md#city28-camera-and-sampling) reported 2560×1440 render and reconstruction, 0.83645 rad vertical FOV, forward projection at 1335. The inverse check failed at 1337. Selected colour remains unpublished. No SR evaluation. The 360-second run retired 106/106 scene 0 RT submissions through 1440.
266 post tests passed. RSF Rust 8eb08fc1 adds active sampling and GAMEPLAY support. 488 library tests, GPU depth and DLL checks passed. Community build validated 14,093 anchors without errors.
City27 retired 1,873/1,873 RT submissions through 2435 and stopped on standard_clearcoat_glints_dirt pass 20, prebuilt scalar 1. All four captures after the artwork were black.

### 2026-12-15 - City27 native reconstruction inputs and RSF Rust runtime
[View 15 at epoch 1309](docs/design/ps5-upscaler-boundary.md#city27-native-input-observation) had mode 6, phase 0, RGBA16F scene seed, D32S8 depth and RG16F motion at 2560×1440. Selected G/A colour is missing. No RSF call ran. PO-25 row 171 now resolves both scene colours and camera, leaving the general pyramid and its 64-byte record.
All 261 native post tests passed. RSF cea5c73c exports the host ABI and passed a D32S8 to R32F GPU check. The site built with 14,093 pinned locations. Evidence in target/ps5-kyty-city27.log.err and target/city27-frame*.png.
City26 eventually stopped on water secondary draw 062CFC70, count 1 first 140, after 1,813 matching RT retirements through 2420.

### 2026-12-15 - City26 loading artwork and black output
Captures at 1318, 1353 and 1397 show artwork. Both 3840×2160 images at 1591 and 1593 have maximum RGB channel zero. Both RT scenes retired on those exact frames. Through 1636, 245 submissions matched retirements including 79 two-scene frames.
Job 15 view 15 selected the [reduced TAA2 path](tools/ida/batches/postextent/README.md) at 2560×1440. PO-27 row 194 skipped the unresolved output operation. PO-25 row 171 now reports missing colour publications and the general blur pyramid before recording and lets independent work continue. Neither omission proves the cause of the black output.
244 native post tests passed. Local evidence in target/ps5-kyty-city26.log.err and target/city26-frame*.png. The site built with 14,083 pinned locations.

### 2026-12-15 - City25 recorded the LUT batch
At epoch 1271 job 15 recorded [nine LUT dispatches](docs/engine/boundary-coverage/live-anykyty/lut-dispatch.md) and reached row 97. PO-27 row 194 omitted the output chain because the active TAA2 extent was unknown.
At epoch 1288 PO-25 row 171 stopped on missing blur inputs. All 17 scene 0 RT submissions through 1287 retired. No City25 PNG was captured. Local evidence in target/ps5-kyty-city25.log.err.

### 2026-12-15 - City24 crop verification and City25 LUT integration
At epoch 2129 the job 65 crop selected 2560×1440. CS639 and CS621 recorded on the same frame and both scenes retired. Through epoch 2724 all 2,689 RT submissions retired, including 1,285 two-scene frames. All four PNGs after loading artwork were black. City24 was manually stopped after capture for City25.
City25 connects the [nine LUT calls](docs/engine/boundary-coverage/live-anykyty/lut-dispatch.md) to native compute. 240 post tests and 14 tracker and texture tests passed. Live dispatch and downstream output still require verification.

### 2026-12-15 - City24 depth scissor
Job 65 now uses the explicit screen crop at 02E36387 when selected and otherwise requires the matching worker frame. Six depth raster tests and staging passed. Epoch 1255 recorded 941 depth draws without omissions. The explicit branch ran at epoch 2129.
The rebuilt Engine Map has 14,078 anchored entries, zero validation errors and 1,279 verified hooks. All 5,116 classifications match City23 (3,124 covered).

### 2026-12-15 - City23 final receipts and City24 LUT record preparation
All 1,499 RT submissions matched retirements with 690 two-scene frames. Epochs 1636, 1781, 2171 and 2202 had all-zero RGB. Epoch 1300 showed artwork. No shifted pass 24 record was observed.
At epoch 2203 all 40 depth sets failed with unknown scissor. CS619 lacked a job 65 pyramid and 001AE14C refused unfinalized rows. See target/ps5-kyty-city23.log.err.
The LUT F134 publication helper checks the active ring page and carries its lease and host write history. Two ring tests and 29 LUT tests passed. Integration with the nine dispatches is pending.

### 2026-12-15 - City23 black output after loading artwork
At epoch 1808 all 711 RT submissions matched retirements including 296 two-scene frames. Both target/city23-frame.2.png and .3.png have maximum RGB byte zero. Job 15 at 011F5D7D omitted 03837D00 at PO-16 row 94.
The epoch 1285 pass 24 record was a cleared draw, word zero. It does not prove the [shifted path](docs/engine/boundary-coverage/live-anykyty/shifted-lod.md). The next build distinguishes branch selections and recorded commands. 139 tests passed, 12 ignored.

### 2026-12-15 - City23 shifted shared mesh selection
[Direct row read](docs/engine/boundary-coverage/live-anykyty/shifted-lod.md) for prop_batch_lod pass 24 keeps the packed USER10 word and checks the GPU selection range. Cached program failures retain the distinction between omitted draws and fatal errors.
Staging gates passed. The community build validated 14,073 anchors and zero errors. All 5,116 site classifications match City22. 138 mesh tests passed, 12 ignored. The first capture shows loading artwork with caster stages 1–6423 omitted. The shifted draw is still unverified.
The first City23 PO-16 row 94 observation resolved five sampled slots to one mounted TXD and nine storage targets to postfx bank IDs 47h–4Eh and 51h. All 14 views have 33³ RGBA16F metadata. Nine 2,704-byte records joined. No dispatch completion is claimed.

### 2026-12-15 - City22 passed the mixed particle job
Job 82 recorded CS1125 ×17, CS1126 ×5, CS1127 view 1 ×5 and CS1128 view 0 ×5. All 409 RT submissions matched retirements including 145 two-scene frames. Both PNGs showed the same black screen with spinner after the artwork cleared. Epoch 1778 refused the primary mesh draw at 001AE14C with no proven mesh list selector (segment 1, shift 4, Shared(30a), word 9800030a).
Local evidence in target/ps5-kyty-city22.log.err, target/city22-frame.2.png and target/svtrace/city22/cap-002-flip1630. RT receipts do not certify particle output.
After staging, PO-16 row 94 gained per-slot LUT owner diagnostics for the next build. All 27 filtered lut_bake tests passed. The nine compute calls still require recording and image dependencies.

### 2026-12-15 - City22 particle viewport grid lease
City21b recorded 17 sprites and five trails but all ten viewport requests lacked USER[0]+20h. [Grid ownership checks](docs/engine/boundary-coverage/live-anykyty/particle-viewport-bindings.md#city21b-sampled-input) now pair the embedded sampled view with the primary writer.
27 focused particle tests and staging gates passed. City22 retired scene 0 serial 17 at epoch 1327. The subsequent mixed viewport result is above.
The community build passed with 14,073 anchors. Four comparison tests passed and the City21b to City22 comparison showed no transitions across 5,116 sites.

### 2026-12-15 - AnyKyTy external label waits
[0013 and measurement notes](tools/anykyty/README.md#external-label-polling-on-windows) separate host polling from notification waits. Windows build passed and 36 Python tests passed.
The opt-in timer reduced median isolated timeout duration from 15.043 to 0.521 ms. Matched gameplay FPS is unverified. City21b still covers 3,124 of 5,116 boundary sites.

### 2026-12-15 - City21b particle integration
[Emitter order](docs/engine/boundary-coverage/live-anykyty/particle-order.md), [trails](docs/engine/boundary-coverage/live-anykyty/trail-bindings.md) and [viewports](docs/engine/boundary-coverage/live-anykyty/particle-viewport-bindings.md). F4BEF167 is the CPU manager table. The output bank is independent.
City21 was staged only. City21b separates the ranked component from TLS in the viewport CPU adapter. Both installer tests passed. The staged PE contains the corrected load. All 25 particle tests passed. The first live batch logged 22 CS1125 pairs with no viewport work. Trail and viewport execution remain unverified.
All 5,116 site classifications match City20. Community build passed with 14,073 anchored entries and zero map errors.

### 2026-12-15 - City20 particle stop and storage verification
Job 82 selected 17 sprites and five trails. CS1126, CS1127 and CS1128 built without dispatch. No two-scene retirement on this route.
Through scene 0 serial 20, full 8192-call upload windows totaled 505,872,840 bytes vs City18b 35,064,341,224. First reuse was a 960,000-byte input. Workloads differ and these counters exclude partial windows.
The keyed prior release now preserves bucket callbacks and refuses legacy pool writes. The Vulkan lease alone cannot prove storage ownership. No new coverage claimed. Seven branch windows and 18 focused Rust tests passed.

### 2026-12-15 - City20 retirement and ocean simulation
[Camera retirement](docs/engine/boundary-coverage/live-anykyty/camera-retire.md) gained 78 inside cuts. The changed teardown call 084E585E remains open. [Rollover](docs/engine/boundary-coverage/live-anykyty/rollover-replay.md) and [keyed buffers](docs/engine/boundary-coverage/live-anykyty/buffer-replay.md) still replay stock.
Job 17 prepares the ocean primary then CS1447 Extra, retaining the R16 writer for wetupdate. Runtime verification pending.
224 focused Rust tests passed, one ignored. All 28 census tests, six release windows, CPU texfamily fixture, stage and site build passed. The fixture now supplies a readable request for stock pool selection.

### 2026-12-15 - City19 coverage audit
City14 and City15 added 244 and 6 site cuts to 0092E0D0. All 5,116 site classifications match from City15 through City19, leaving 2,070 open.
City19 passed staging only. City18b retired all 1,497 scene submissions. Its interpolation error came from passing ClearExtra to the interpolation recorder.
Community build passed with 14,057 anchored entries and zero map errors.

### 2026-12-15 - City18b sustained world frames and City19 upload reuse

- Job 62 waited on 1416 before beginning 1417. At epoch 2092 the report matched 1,309 submissions to retirements, 595 frames with both scenes and zero incomplete records. Job 30 pass 92 supplied the presented image at 1542 and 1744. The window was obscured. The acquired PNG at 1502 showed only a spinner. Job 15 still omits post at PO-16 row 94 despite the resolved LUT input images.
- By scene 0 serial 100 the City18b profile counted 2,435 type 3 blocks and 180,184,548,324 bytes across 378 complete upload windows. These are cumulative, not live. City19 shares a large structured inline upload only after shader read-only proof, matching frame and source, exact fresh bytes and successful original lease upgrade. No writable sharing. Tests passed for three cache checks and 26 mesh/cascade checks.
- [Numbered PNG requests](docs/howto/boot-howto.md#numbered-primary-captures) allow later frames to be checked in the same process. Five PNG tests passed. Verify the reuse diagnostic and late output on the next boot.

### 2026-12-15 - City18 fabric bank and world image provenance

- City17 stopped after epoch 1395 on standard_2lyr_fabric_anisotropy pass 4. The remapper produced 1/11/1 images for the 13-word layout. The writer now accepts the 11 flat fragment views in bank 1 for three banks. Stage pairs 2752/3054 and 2753/3055 retain the 0x560 record offset. 28 material and binder tests passed.
- City18b ran the City18 plan after its export completed. [World write tracing](docs/howto/kyty-trace.md#which-image-reached-world-presentation) matched job30.pass92 to three sampled presentations at epochs 1300–1302 using the same 3840 × 2160 source. This does not verify its pixel contents. 24 renderer and 20 trace tests passed.
- SKYLINEVICE_DIAG_UPLOAD_SITES=1 reports the five largest sites per thread every 8192 successful uploads. Large storage snapshots at startup_ctx_inline_buffer.rs:564 accounted for 686984000/690360140 and 614692736/617540120 bytes in two windows. Check the original producer and writable bindings before sharing any slices. Two profiler tests passed. Staged census and community build passed with all 5116 edges unchanged.

### 2026-12-15 - City17 mandatory frame setup

- City16 logged zero block allocation refusals. After both scenes retired at epoch 1545, one submission remained pending and a second log line was interrupted at the 06F686BD refusal. No post-RT PNG was saved.
- The non-admitted frame begin now waits on the exact verified predecessor when pending. Optional jobs and admitted callbacks still poll. The declaration keeps its six-mip ordering requirement. Look for "required frame predecessor wait" on the next boot. GPU breadcrumbs are disabled for this run, with wind diagnostics and the diagnostic caster skip retained.
- Nine focused Rust tests and seven RT report tests passed. Staging and site build passed with all 5,116 site records unchanged. Live verification pending.

### 2026-12-15 - City15 multi-scene receipts and City16 placement

- [RT receipts](docs/howto/boot-howto.md#verifying-multi-scene-rt-submissions) matched 122 complete submissions to retirements. Two interrupted records at the stop remain unresolved. All 8,294,400 pixels of the epoch 1444 capture had zero RGB. No image verifies the two later multi-scene frames.
- Job 62 calls RunInitialFrameSetup at 06F684EA and continues without testing its result. At 06F686BD the existing child 10175AD2E0 needed whole-chain ordering with no active primary. The previous frame had submission messages and no retirement yet. Confirm the pending predecessor with the required-begin diagnostic.
- At scene 0 serial 52, cumulative type 4 block allocations were 13,248 MiB on City15 and 128 MiB on City16. City16 used 9,600 MiB through host type 3. These are allocation totals across different workloads, not peak residency.

### 2026-12-15 - City16 host upload placement

- Equally coherent HOST_VISIBLE buffers prefer system memory when allowed. Hair upload shadows retry distinct compatible heaps only on device-memory exhaustion. Each bank generation reuses only exclusively owned snapshots. Replacing the bank drops its pool while submitted leases remain owned by the completion ledger.
- Nine focused allocation and buffer tests passed. The isolated Vulkan test exercised 128, 150 and 320 rows, checked separate outstanding copies, reuse, mapping and recreation, then confirmed release after fence completion and the normal ledger refresh. The initial test omitted that refresh and failed its final weak-reference check.
- Staging resolved all armed imports. The community build passed with all 5,116 site records unchanged. City15 submitted and retired scene 0 through epoch 1389. Multi-scene retirement and City16 title allocation behavior remain unverified.

### 2026-12-15 - City14 memory pressure and AnyKyTy profiling

- City14 stopped at RecordHairKeyBank128Transfer (06F6A04E, RDI 90E676480) while allocating a 32 KiB upload snapshot. The allocator had logged 433 failed block requests. At first refusal 12,122 MiB was live in the shared allocator, including 7,596 MiB of texture-family images and 783 MiB of OwnedBuffers. This snapshot does not establish a leak.
- On the RTX 5080, coherent visible types 2 and 3 use heap 1. Type 4 shares heap 0 with device-local images. The old tie-break selected the last coherent type. City15 was staged before changing this selection.
- [AnyKyTy heap counters](tools/anykyty/README.md#image-heap-phase-measurement) split image rebinding into three phases. Windows build and 35 Python tests passed. No measured speedup yet.

### 2026-12-15 - City15 multi-scene RT recording

- City13 reached MV07 rows 29–31 at epoch 1572. Scene 0 recorded 304 BLAS and scene 1 recorded 22. Neither batch deferred geometry. The single-primary selector prevented either TLAS from recording. Fifteen rejected placements remain outside the selected geometry.
- The 064137D0 resource walk covers each scene in producer order. Keep independent scene owners and retain every selected TLAS lease through range 41. Require a complete ordered set in the active generation before publishing the ordering dependency. This does not provide a combined trace view.
- Eight focused host tests and three C0 installer tests passed. The staged census verified six more [C0 continuations](docs/engine/boundary-coverage/slot-ref-continuations.md#city15-split-continuations) with unchanged site identities. Community build passed with 2,070 uncovered sites and zero missing anchors. Enable SKYLINEVICE_DIAG_RT_RECEIPTS=1 to distinguish submission and retirement by scene. Live multi-scene verification pending.

### 2026-12-15 - City14 direct C0 clears

- [C0 handoff](docs/engine/boundary-coverage/slot-ref-continuations.md#direct-c0-clears-on-the-native-thread-block) moved 244 of the 256 remaining texture-slot release sites to native pending clears on verified empty references. All 5,116 site identities remained stable. Exactly 244 switched from uncovered to site-arm, including 125 main-view and 81 post calls. No census rules changed.
- Ten Rust tests and two Python tests passed, including Unicorn branch checks. Staging resolved all armed imports. Community build passed with 1,279 installed hooks and 14,057 anchored entries. Live C0 execution pending.
- City12 stopped at the same camera activation as City11, epoch 1403. City13 observed both A4 queued selections with current index opposite the selected one. Camera restore and gameplay remain under verification.

### 2026-12-15 - City12 sampled textures and alternate camera

- [City12](docs/engine/boundary-coverage/batch-live1/city12-camera.md) recovered B168, B249 and B26. Both A4 publications still failed. City11 had stopped at 019593C4 on the alternate K7 route.
- [Wind readback](docs/engine/boundary-coverage/batch-live1/AJ-tree-caster-hang.md#city12-retired-probe-results) observed 832 exit rows in four draws. The 680 observed bounds were at most two.
- City13 preserves the saved camera on restore and follows explicitly selected A4 records to either verified leased row. Fifteen camera, exposure and binder tests passed. Staged PE and community build passed. Live verification pending.

### 2026-12-15 - City11 selected mesh records

- The corrected boot report found seven model omissions in the early world frames. Both A4 records matched MV-15 exposure roots (ring 1 generation 18 and ring 0 generation 17). The empty block had obscured the selected job or context record. B168, B249 and B26 still need selected-record evidence.
- City12 will try the existing leased root only for the current inline exposure view and mounted sampled textures only on exact record matches. The draw remains omitted when a required view cannot resolve. Wind diagnostics now report up to four changed draws at retirement.
- Passed 27 reader, 125 mesh, five Vulkan diagnostic and six report tests. Twelve mesh tests were ignored. The integrated release check passed.

### 2026-12-15 - City11 wind lane instrumentation

- [AJ](docs/engine/boundary-coverage/batch-live1/AJ-tree-caster-hang.md#wind-lane-probe) documents the opt-in shader probe. City11 used `SKYLINEVICE_DIAG_WIND_LANES=1` with the same 1-6423 diagnostic omission. Five vk_diag and three decoder tests passed.
- Sampled generation 1210. Acquired output at epoch 1227, frame generation 408, shows dark loading artwork (local `target/city11-frame.png`, 3840×2160, SHA-256 94a85e907cf943f275601708681036a61beb1b7b93a0cb0c8707d38ffa240e74). No evidence of gameplay from this capture.
- Staged coverage unchanged. Community build passed with 14,057 anchored entries, 1,275 verified hooks and 927 entries with observed import traffic.

### 2026-12-15 - City10 trunk wind completion

- [AJ](docs/engine/boundary-coverage/batch-live1/AJ-tree-caster-hang.md#city10-result) records the third device loss with 0-6682 as the last registered indirect copy. City10 saw 71 group and 488 packet rows copied, zero of 103 completion markers. Binding 18 counts at 0 and 11Ch were both 2. The per-lane fetch at PC 19B0h remains unresolved.
- Four vk_diag tests and four caster_readbacks tests passed. Staged census unchanged. Community build passed with 14,057 anchors and zero errors.

### 2026-12-15 - City9 and per-event PSVI caller verification

- City9 recorded MV-15 CS340 for 857 lights and 14 groups, reached P10 at 2560x1440 after the FIFO receipt, and presented the sampled route at generation 1280. No horizon batch discard. Device loss followed with zero queue checkpoints. Completion of the cull and draw remains unproven.
- The diagnostic now separates tree packet words from indirect dispatch maxima and bounds partial reads. Four focused tests passed. The old generation 425 maxima mix packet words with groups and cannot identify the failed draw.
- [City-span1](docs/engine/boundary-coverage/live-anykyty/spanjoin.md#per-event-verification) matched 16,967 forwarded events to their callers. 34 AnyKyty Python tests and launcher checks passed. Compute submissions remain unverified in this capture.

### 2026-12-15 - PSVI observer and City8

- [Flo PSVI](tools/anykyty/README.md#flo-psvi-observer) ABI 8 runs behind --psvi. [City-flo4](docs/engine/boundary-coverage/live-anykyty/spanjoin.md) drained 36,748 events with zero drops. Rewind releases bypass fresh DCB submission. Tail mismatches remain. City-force2 frames 1219-1258 averaged 0.925 FPS, 137 host and 65 rewind forced flushes per frame.
- City8 reported device loss with no queue checkpoints at readback generation 529. The host then faulted outside the staged PE. Leave the optional fault query off next run. Tree readback words are mixed into group maxima. No culprit identified.
- The horizon F17 projection and cull recording receipt passed 28 tests. Live verification pending. Community refresh built 14,057 anchored entries and 1,279 installed hooks.

### 2026-12-15 - City6 stop and horizon light inputs

- City6 repeated the City5 fabric refusal at epoch 1325. It also discarded 118 compute batches at 036BAC12 on A150. City7 staged the fabric fix and presentation logs. City8 presented the sampled route at generation 1588 and advanced past A150 to a stock F17 view at stage 1 dword 8. The batch still discards before dispatch.
- MV-15 selected 857 lights and 14 groups. [CS340](docs/engine/boundary-coverage/live-anykyty/horizon340-names.tsv) reads the selected owner or fallback frame at +114h. The dispatch snapshots eight bytes before address narrowing and rebases s7 on a private binding. All 26 focused tests passed.
- [AnyKyty](tools/anykyty/README.md#forced-flush-measurement) averaged 0.92 and 1.73 FPS in two busy windows. The execute thread coalesced zero flushes. Both windows overlapped compilation.

### 2026-12-15 - Two-layer fabric material

- City5 stopped at 0009B250 on standard_2lyr_fabric_anisotropy pass 4. Mounted main effect 446 passes 4 and 5 use mesh stages 2752/2753 and pixel stages 3054/3055. The 52-byte record at USER[2]+560 has a mesh D1 texture at word 1, a pixel array at word 3 and eleven pixel D2 textures including offset 0x30.
- Expanded the material remap to 13 words. All 59 focused tests and the mounted archive test for both pairs passed. Live draw and completion remain pending.

### 2026-12-15 - city6 visible loading output

- Boot 4d79ecf49, same diagnostic caster skip and GPU fault info, SHOT_AT=150. City6 coverage 2,796/5,116. Site refreshed to 14,055 anchored locations. [Camera and composition sites](tools/ida/batches/tailcam/README.md).
- Job 30 step 9 recorded pass 92 for slots 0 and 1 at epochs 1207 and 1208. The acquired output readback at 1222 shows dark loading artwork with a car and a mechanic. Local `target/city6-frame.png` SHA-256 4d0d74241e9693f88972bfe4bb08b019e3b275d602d581040934aab1bae537ef. This does not verify a rendered world.
- PO-16 recorded one completed TXD upload receipt for the sampled bindings. Dispatch pending. 47 Vulkan core, 232 native post and 24 focused job 30 / composition tests passed before boot.

### 2026-12-15 - city5 material stop

- Boot 8f51a7a36 joined all nine LUT descriptor lists. Scene 7 and primary leases matched from epoch 1264. Frame 1329 matched the previous black capture. K7 was not verified. The last logged clear-only present was epoch 1381.
- `target/ps5-kyty-city5.log.err` stopped at model 0009B250 phase 0, standard_2lyr_fabric_anisotropy pass 4, scalar 1 at prebuilt[1]. The existing twelve-word two-layer material cannot cover PS3054 offset 0x30.
- AnyKyty patch 0008 rebuilt with five [flush counters](tools/anykyty/README.md#guest-flush-attribution). Twelve analyzer tests passed. No measured speedup yet.

### 2026-12-15 - city4 native post and alternate UI

- Boot ca78c7a34 with the status flags plus GPU fault info. Census 2,796/5,116. In `target/ps5-kyty-city4.log.err`, PO-16 prepared CS952 x1, CS955 x7 and CS957 x1, 16 bound images per call. [Slot map](tools/ida/batches/lutslots/README.md) and last-write join added afterward. No dispatch.
- Job 30 resolved scene 7 at epochs 1398/1399 for outputs 0/1. No pass 92 write. Black 3840x2160 capture at 1466 matches city3. Epoch 1516 presented the job 62 clear. Alternate callback 05308C40 reached Scaleform technique 5 then refused at K7 before 053093D5. Its 05308D65 camera selection depends on prior TLS activity.
- Post-boot tests passed for LUT bindings (24), job 30 (21), cascade proxy state (4), map probe planning and first hits (13). Refreshed site with 14,051 anchored entries. [AnyKyty](tools/anykyty/README.md) now reports per-thread stage times for settled intervals.

### 2026-12-15 - AnyKyty startup logging

Normal [run2.sh](tools/anykyty/README.md) launches now select play. Use --log-imports for all traced libraries with counts and first integer register samples per site. Launcher dry runs passed with stale trace settings and conflicting modes. Standalone Kyty probe tests passed. No new gameplay timing measured.

### 2026-12-15 - city-import1 and native handoffs
AnyKyty city-import1 exited normally. Its last complete snapshot contained 169,390,113 calls across 42 libraries. The [local join](tools/anykyty/README.md) decoded 21,456 distinct title call sites. The map shows counts on 927 entries. Local register samples are excluded.
City-ab2 standard polling yielded 1.75 and 1.77 FPS versus 1.70 and 1.67 with 100 µs polling. Keep the 1 ms default. Stamp failures were dominated by depth and zero image epoch.
Native storage generations, bank identities and the job 30 tail selection passed 40 focused tests. Neither the LUT dispatch nor pass 92 has recorded through these new handoffs.

### 2026-12-15 - city3 cascade stop and pinned locations
City3 stopped at MV-07 row 34, cascade 0 mode 3 list index 3 count 3, proxy 1035F6CE30 slot 6 063540A0 vtable 0A38C768 job [1,0,0,0]. Job 30 selected the ordered UI source 10055D1530 with secondary and HDR bytes zero.
Engine Map verified 14,047 pinned locations including all 14,023 imports. The stock ELF has 114 direct jumps and 168 indirect jump slots among these entries. The AnyKyty argument tracer object compiled. Runtime verification pending.

### 2026-12-15 - city3 world checkpoint
Staged b27536ec0 with diagnostic caster skip and fault reporting. PO-16 row 94 resolved banks 47–4E and 51 hex with 16 layer bindings each. CS952 and CS955 selection succeeded. No LUT dispatch. See target/ps5-kyty-city3.log.err.
The epoch 1290 primary PNG matches city1 byte for byte. World present reports no terminal write. Census and map regenerated in target/city3-coverage.
AnyKyty phase join verified all ten wall totals. The last two phases had closely matched workloads at 1.235 and 1.333 FPS. See tools/anykyty/README.md.

### 2026-12-15 - dictionary fallback and replay comparison
0274E5B5 searches hash 2AB4354C, 0274E641 publishes O+20. The startup primary at O+9EC8 is separate. b27536ec0 joins the texture, record and token to a mounted 3D view. 18 focused tests passed. Live validation pending.
AnyKyty city-ab1 ran five 30 s phases per arm with 6 s settling. GPU page read replay on averaged 0.87 FPS, off 1.07. Longest frames were 35.20 s and 6.77 s. Unmatched draw counts and stalls preclude a speedup claim. Default unchanged.
Engine Map now checks original ELF windows against installer records. 2,592 anchored entries of 14,047, including 1,279 installed hooks. Production build passed.

### 2026-12-15 - city2 and pinned-build Engine Map
Staged 7597f882c with diagnostic caster skip. 450 movie frames, 429 effects. MV-15 horizon P10 recorded. Device loss reported at geometry rotation with zero queue checkpoints. Enable SKYLINEVICE_GPU_FAULT_INFO=1 for the next diagnosis. See target/ps5-kyty-city2.log.err.
PO-16 row 94 resolves pass 21 CS952, but O+20 fallback 10a160f3a90 view 10a160f3af0 lacks reader, texfamily and transient ownership. Row leases now held through the report (14 tests). Dispatch still pending.
Independent PE disassembly matched all 1,217 jumps and 58 calls into .svtext. Site refresh validates 14,044 entries, 1,525 anchored, 11,528 edges. Installation does not establish runtime execution.

### 2026-12-15 - city1 terminal stop and reference baseline
City1 stopped at MV08 row 36 (062FB4BA). Portal VS161/PS345 hit reformat 0xe4 at VS load 0x7c during reflection before fetch preparation. The shader regression reproduces the raw failure and passes after preparation.
59 focused host tests passed including exposure, mounted LUT selection and uploaded layer reads. Live draw completion and LUT dispatch remain unverified.
AnyKyty city-measure1 frames 1900–1999 with tracing off averaged 1.296 FPS, p90 865 ms, 3269.57 draws and 2836.9 dispatches per frame, zero compiles. Image heap averaged 124.75 ms and guest label waits 658.47 ms on separate timelines. See target/city-measure1-world.json.

### 2026-12-15 - city1, reference profiling and site refresh
Staged 7ef921534 with live3o diagnostic caster skip. The census in target/city1-coverage matches the previous PE. At 857 lights, P9 accepts typed strides. The draw misses A4 record 10173AB380, also seen in the mesh path on backing 10173AB340.
Post selects CS952 at 03848176. The 3840x2160 title PNG at epoch 1386 has only opaque black pixels. Evidence in target/ps5-kyty-city1.log.err and target/city1-frame.png.
Community build validated 13,444 entries and 10,667 edges. AnyKyty libc rebuilt with bounded sampling. Frame-window tests and launcher settings passed. Gameplay speedup remains unmeasured.

### 2026-12-15 - AnyKyty and dispatcher census
Rechecked live3o staged PE, byte-identical uncovered output with the overlay enabled. 39 focused tests passed.
Static routes include 238 omissions, 31 refusals, 18 registrations and one off-main-line site. See [limits and next reviews](docs/engine/boundary-coverage/live-anykyty/dispatcher.md).
No new boot or GPU claims. Existing canonical names verified for the two largest unlisted callees.

### 2026-12-15 - Batch live1 closed with no coverage movement
- Census rerun: 54.65% (2,320 uncovered sites, 416 entries), identical to December 14. Cause: boot-stop-fix drift instead of working the live-anykyty list; plus the census does not see dispatcher-owned jobs (954 sites inside 0369E590 / 03837D00 counted uncovered, split unmeasured).
- Handoff to Codex: census fix, join of the 155 executing entries against owners, one fan-out from specs F01-F16, then one verification boot. See Status.

### 2026-12-15 - In-game frames stable, post chain wired up to the LUT bakes (boots live2z..live3o)
- GPU memory: model-build BLAS evicted after 2 idle frames (cross-frame key reuse reverted: live3c lost the device). RT primary: culled/zero-selection scenes are empty, rejected models / raster errors / kinds 9,12,19 omitted by name. Weathering lowered by bound-view component signature (AM).
- Post: job 15 `011F5B30` owns the in-game post chain (AN; job 30 runs it only while rendering is suspended). Live recording env (AL2), PO-16/20/25/27 row sites with stock gates (AP1-3), shared LUT-bake owner with the bit-exact 2704 B record (AS2), HUD composite body 018E4F80 (AI2; readback client 0647FD90 ported as its state machine).
- MV-08 portal draws native (AQ/AR); VS161 audited fetch case (AS1). Maps AO1-AO4, AQ, AT in batch-live1. Names: `docs/engine/boundary-coverage/live1-names.tsv` (134 rows) applied as IDA batch `live1names`.

### 2026-12-14 - First in-game world frame presented (boot live1s)
- integ/live1: U1 (job thunks -> body VA), U2 (world-frame finish/present owners on 06F705E0, primary lease at job 62), O3/V (60 MV-15 im draws recorded into native SCENE_COLOR), MV-08 refused steps omitted by name. Job 36 (03180380) moved from stock to unowned-skip (null-context C bind 031805C6, contract Y pending); post-primary camera activation takes the stock arm on world frames.
- live1s: world frame epoch 1225 presented (clear colour: job 30 post chain/HUD not native yet, logged by name). Next frame stops at the geometry replica rotation (brief Z). Post chain fan-out starts with W0 (contract U3).

### 2026-12-14 - First in-game MainView job completes natively (boot live1l)
- integ/live1 (after d26fdae3f + billboard null-owner fix): 0369E590 runs to its end for the first time: MV-08 (CS131/121/132-134/136), MV-15 (gate fixed; horizon lights and 58 im records omitted by name pending O3), MV-16 (reveal omitted by name: classifier CS123-130 and ~30 reveal bindings not native, contracts N/Q/R). Billboard casters bind the null descriptor where stock stores a null V# (063487D0).
- Stop: in-game frame end through RunRetailSchedulerFrameCallbackThird 06F705E0 -> skylinevice_set_regular_finish_mode refuses ("missing regular UI state": the menu's regular UI route did not run this frame). Contract S (in-game frame end / presentation) in progress. PO-01..PO-28 emitted nothing.

### 2026-12-14 - MV-08 records end to end (boots live1b..live1i)
- integ/live1 (be226e88a): range 54 slice 2 completes (instance rows A28/A38/A30, 002C7580 model pre-call as a frame-context store, 07D15DC0 member predicate, structural alpha casters, 0032B052 special member route); MV-08 records CS131 min/max (gather-extended enabled, partial-dmask stores as channel-preserving RMW), CS121 classifier init (inputs joined by hash, tail buffer from native SCENE_STORAGE), CS132/133/134 x4 and CS136; job 82 depth pyramid uses the CS316 layout.
- live1i stop: MV-15 (range 81, row 235) DeferredLightingContextBlock diverted arm 036BAC12 not mapped (contract K in [batch-live1](docs/engine/boundary-coverage/batch-live1/)). Open: row 69 DefaultStateStackCamera skipped; reveal CPU payloads 0BE846A0/0BE7EF20 for MV-16.

### 2026-12-14 - Live-reference batch live1 (boot live1a)
- Stock reference: AnyKyty runs the title in the city with the user save ([setup](tools/anykyty/README.md), [live paths](docs/engine/boundary-coverage/live-anykyty/README.md), 16 producer-family specs, backwalk of 372 live functions).
- live1a (integ/live1 88db3813d): job 82 depth pyramid wired (refused on CS316 descriptors), alternate proxies now selected but 6 slice-2 proxies pending on the TLS-A28 instance array, CS131 recorded path blocked by that receipt; classifier init and per-cascade processing (CS132..136) unowned. Next round: [batch-live1](docs/engine/boundary-coverage/batch-live1/) A4, B3, B4.

### 2026-12-14 - Paused renderer checkpoint and PS5 IDA closeout
- [December 14 handoff](docs/engine/boundary-coverage/world62.md#december-14-closeout) records 54.65% static coverage and the incomplete slice 2 depth receipt. No new boot during closeout.
- Verified 23 PS5 annotations after reopening, refreshed eight replicas and synced Zword revision 102. Hex-Rays regenerated 19 bodies and two header-only fallbacks.

### 2026-12-14 - Renderer entry audit and alternate transforms
- [world72zwide](docs/engine/boundary-coverage/world62.md#alternate-transforms-and-renderer-entry-audit) covered 2,796/5,116 sites (54.65%), with 2,320 remaining. The 80-site increase comes from seven verified existing native entries on the world72zmember PE. Same-image archive audit and contract receipt passed.
- The normal boot reached MV-08 row 36 without a complete cascade writer receipt. Six ordinary pairs selected. Parent and inline child conversion followed in the static batch. 227 focused Rust tests and 38 Python tests passed. The old observer fixture was unavailable.

### 2026-12-14 - Alternate shadow model ranges
- [world72zaltmodel](docs/engine/boundary-coverage/world62.md#alternate-shadow-model-ranges) selected 18 ranges and 32 candidate geometries across five slice 2 proxies. Member transforms and callback state remain pending. MV-08 row 36 still requires complete cascade depth.
- 197 focused tests passed. The staged census covered 2,716 of 5,116 sites. Strict archive accounting and the contract receipt passed across 245 logs under %TEMP%/sv-world72zaltmodel-1214.

### 2026-12-14 - Seven carried shadow draws recorded
- [world72ztagb](docs/engine/boundary-coverage/world62.md#vs30-carried-draws-recorded) recorded 189/103/508/247, including all seven list 5 carried casters. Five alternate proxies at 0638A010 on list D still blocked MV-08 row 36 before CS131 and world submission. Loading art in target/world72ztagb-frame.png.
- 185 focused host, ten range and vertex, one offscreen Vulkan and three mounted checks passed. Verified 244-log receipt under %TEMP%/sv-world72ztag-1214 with prior mounted catalogs. Static coverage 2,716/5,116. Tagged VS30 reads remain unverified.

### 2026-12-14 - Mode 7 sparse uploads reached A609
- [world72zpack](docs/engine/boundary-coverage/world62.md#mode-7-writes-reaching-native-memory) reached both map and successful pack. Selected A609 child generation 27 tracked two spans totaling 1,353 bytes. Seven carried and four alternate casters pending before MV-08 row 36. No world submission.
- 185 host, seven owner and buffer, two disassembly, three installer and three mounted checks passed. Verified 242-log strict receipt in %TEMP%/sv-world72zpack-verified-1214 using prior mounted catalog inputs. Staged census still 2,400 uncovered.

### 2026-12-14 - Carried shadow selection and A609 upload gap
- [world72zcolumnsd](docs/engine/boundary-coverage/world62.md#profile-changes-and-the-first-missing-upload) recorded 191/105/509/240 draws. Staging, 185 focused tests, three mounted checks and the strict 241-log receipt passed using the world72zrotate mounted catalogs. Static coverage remains 2,716/5,116.
- Seven carried proxies selected VS30 but A609 had zero native initialized bytes. Six alternate proxies also pending. MV-08 row 36 stopped before CS131 and world submission. Loading artwork in target/world72zcolumnsd-frame.png.

### 2026-12-14 - VS5146 indirect shadow draws recorded
- [world72zshadow6c](docs/engine/boundary-coverage/world62.md#vs5146-six-view-bank-and-live-indirect-recording) recorded 11 ordinary and three indirect draws on list 7. Staging, 154 focused and eight mounted tests passed. Census retained 2,400 uncovered.
- Five alternate and seven carried proxies pending in target/ps5-kyty-world72zshadow6c.log.err. MV-08 stopped before CS131 and world submission. Loading artwork in target/world72zshadow6c-frame.png.

### 2026-12-14 - Alternate caster residency and bias
- [r54member](docs/engine/boundary-coverage/world62.md#alternate-member-residency-and-cascade-bias) passed staging, 149 focused and two mounted tests. Census retained 2,400 uncovered. Job 25 selected predicate 07D1B230.
- Loading artwork in target/r54member-frame.png. List 7 recorded 11 ordinary draws and skipped three indirect draws on binding 9. CS131 still pending in target/ps5-kyty-r54member.log.err.

### 2026-12-14 - VS5146 indirect shadow recorder
- [r54draw](docs/engine/boundary-coverage/world62.md#vs5146-indirect-shadow-recording) passed staging, 131 focused and two mounted tests. Static census retained 2,400 uncovered sites.
- Eight normal boots through r54drawh skipped list 7. Live indirect recording remains unverified. Loading artwork in target/r54draw-frame.png. Alternate caster 0638A010 pending before MV-08 row 36 CS131 in target/ps5-kyty-r54draw.log.err.

### 2026-12-14 - All VS5146 cascade inputs resolved
- [r54rowse](docs/engine/boundary-coverage/world62.md#vs5146-complete-resource-selection) selected list 7 after four boots without it. All three bins had 24 writes and two immutable samplers. Staging, 123 focused tests and two mounted tests passed. Each census retained 2,400 uncovered sites.
- Recorded 185, 101, 512 and 239 draws. Loading artwork in target/r54rowse-frame.png. The indirect tail remained pending. MV-08 stopped before CS131 and world submission in target/ps5-kyty-r54rowse.log.err.

### 2026-12-14 - VS5146 material bank, selected geometry and bin pushes
- [Range 54 list 7](docs/engine/boundary-coverage/world62.md#vs5146-material-and-geometry-inputs) reached all three bins in r54input. Each resolved 13 writes and one push payload. Eleven bindings remain open. Staging, 109 focused tests and two mounted tests passed. Census retained 2,400 uncovered sites.
- Range 54 recorded 189, 105, 519 and 239 draws. Loading artwork in target/r54input-frame.png. MV-08 row 36 stopped before CS131 and world submission. See target/ps5-kyty-r54input.log.err.

### 2026-12-14 - VS5146 fixed samplers
- Linked the [pass 23 sampler requests](docs/engine/boundary-coverage/world62.md#alternate-cascade-child-selection) to the mesh registry. Restore all claims on publication failure. Staging, 99 focused tests and both mounted tessellation tests passed. Zword revision 99 follows six regenerated functions and eight refreshed query slots.
- r54sam through r54samd retained 2,400 uncovered sites. Slice 2 recorded 508, 508, 509 and 505 draws. No list 7 selection, so live sampler writes remain unverified. Loading artwork in target/r54samd-frame.png. MV-08 stopped before CS131 and world submission in target/ps5-kyty-r54samd.log.err.

### 2026-12-14 - Alternate shadow child selection
- [Range 54](docs/engine/boundary-coverage/world62.md#alternate-cascade-child-selection) now preserves individual children and selected model lists. Staging and 95 focused tests passed. Seven sites verified in canonical IDA. Both censuses retained 2,400 uncovered sites.
- r54alt hit the frame watchdog at 08BD3A40. r54altb reached the positive-radius and ordinary member paths and resolved six VS5146 bindings per bin. See target/ps5-kyty-r54altb.log.err. Loading stars visible. Alternate draws remain pending and MV-08 stopped before CS131 and world submission.

### 2026-12-14 - Shadow indirect bin packing and pass 23 inputs
- [VS5146 shadow bins](docs/engine/boundary-coverage/world62.md#vs5146-shadow-bins) correct the local index shift to 21 and link retained material visits to the CS674 bank. Four canonical sites verified on reopen. Zword synced at revision 98.
- r54vs1 passed staging, 88 focused tests and two mounted tests. All three censuses retained 2,400 uncovered sites. Normal boots r54vs1, r54vs1b and r54vs1c recorded 504, 502 and 506 slice 2 draws. None exercised the new list 7 handoff.
- Loading artwork in target/r54vs1-frame.png. All three stopped at MV-08 row 36 before CS131 and world submission. See target/ps5-kyty-r54vs1c.log.err. Alternate children at 0638A010 remain pending.

### 2026-12-14 - Ordinary shadow meshlet capture
- [r54bins through r54binsc](docs/engine/boundary-coverage/world62.md#range-54-split-meshlet-lists) separated Prepare from Execute. The third boot recorded CS2319 and flushed three bins. The 11 mode 0 draws recorded once. VS5146 pass 23 indirect draws still need their per-material handoff.
- Stage checks, 70 focused release tests and the mounted tessellation family passed. Each census retained 2,400 uncovered sites. Six IDA sites verified, two pseudo-C bodies and eight query slots refreshed, Zword synced.
- Loading artwork visible in target/r54binsc-frame.png. MV-08 row 36 stopped before CS131 and world submission. See target/ps5-kyty-r54binsc.log.err.

### 2026-12-14 - Preserve ready shadow materials
- [r54prefix](docs/engine/boundary-coverage/world62.md#range-54-ordered-shadow-materials) recorded 11 previously discarded mode 0 draws on slice 2, list 7. Three mode 4 setups remain pending. Pending proxies now withhold the slice receipt.
- Stage r54receipt passed, 63 focused release tests passed and the census held at 2,400 uncovered. Normal startup recorded 1,067 shadow draws and stopped at MV-08 row 36 before CS131. No world submission verified. Logs under target/r54prefix* and target/ps5-kyty-r54prefix.log.err.

### 2026-12-14 - Main-view phase job guard coverage
- Rechecked world72zfc on world72zfb-stage (SHA-256 3346fa4c…c111). Only 13 of 5,116 edges changed, all to stock-guard. 2,400 remain uncovered across 425 entries. See target/world72zfc-guards and [rules](docs/engine/boundary-coverage/covered.tsv).
- Zword 0.2.1 revision 98 was partial. ELF checks at 0260EEA0, 02611150 and 02611960 found 8, 2 and 66 dirty writes respectively. Both TLS slots (-0x28 and -0x3F0) have null bypasses. 02613D46 branches back to the write at 02613BAC, with the null path jumping past it. 02611180 selects configured extent at 026114A0 on null.
- The rules require zero weak cells and unchanged guard spans in both PEs. All 27 boundary tests passed including per-span mutations. Static isolation only. No runtime change or new boot.

### 2026-12-14 - Resumable draw omissions and MV-08
- [world72zez through zfc](docs/engine/boundary-coverage/world62.md#independent-world-draw-submission) passed jobs 25 and 26. Verified [step and continue](docs/howto/boot-howto.md#pause-on-skipped-world-draws) on separate normal boots. Both reached the same CS131 stop.
- Staged checks passed, 1,103 focused tests passed and 18 were ignored. Verified 29 canonical entries in three batches and refreshed pseudo-C and Zword.

### 2026-12-14 - Alternate and spatial shadow selection
- [world72zey](docs/engine/boundary-coverage/world62.md#carried-shadow-models) added the tag 41 spatial test and near geometry callback, and resolved alternate child LOD and owner selection. Staged checks passed, 1,094 focused tests passed and 18 were ignored. The mounted direct shader test also passed separately. The spatial branch was covered by tests. This run did not confirm its live selection.

### 2026-12-14 - Carried model shadows
- [world72zet through zex](docs/engine/boundary-coverage/world62.md#carried-shadow-models) connected 0634FFD0 to Vulkan. Verified mounted shader 0-1849, the direct branch over both queue loads, row 180 leases and one-record instance streams. The shared-table branch recorded four pairs of draws. No gameplay image yet.

### 2026-12-14 - Transient grass shadows
- [world72zeo through zes](docs/engine/boundary-coverage/world62.md#transient-shadow-array-handoff) connected 063509E0 to Vulkan through 001A8C70. Resolved the grass stream, texel view, LOD frame and image bindings. Verified eight canonical sites, ten pseudo-C bodies and Zword revision 96. Staged checks passed, 1,063 focused tests passed and 17 were ignored.

### 2026-12-14 - Third shadow slice
- [world72zem and zen](docs/engine/boundary-coverage/world62.md#third-shadow-slice) added billboard technique 22, ordinary kind 0, tree pass 26 and trunk pass 33. Staged checks passed, 1,055 focused tests passed and 17 were ignored. Nine proxy calls remain on the latest run.

### 2026-12-14 - Instanced shadow models
- [world72zek through zel2](docs/engine/boundary-coverage/world62.md#instanced-shadow-recording) applied seven canonical findings and recorded four semantic 1009h rows in one draw. Staged checks passed, 1,054 tests passed and 17 were ignored. The first boot hit billboard technique 22, replay reached job 25.

### 2026-12-14 — Instanced particle manager state
- [world72zej](docs/engine/boundary-coverage/world62.md#instanced-model-draw-contract) published the thread's list kind and view mask during the original predicate. Staged checks passed, 1,049 tests passed and 17 were ignored.
- Job 23 still needs the Vulkan instanced draw. The timed screenshot was black. Movie playback and world scheduling followed.
- Verified six sites on IDA reopen, regenerated 13 named pseudo-C bodies, refreshed eight query copies and checked DrawInstancedDrawableModels in Zword revision 94.

### 2026-12-14 — Second shadow slice and instanced particle records
- [world72zee through world72zei2](docs/engine/boundary-coverage/world62.md#second-shadow-slice) reached job 24. Prop pass 39 cleared. Tree pass 22 lowered and linked. Its final ripple binding awaits a live replay.
- The latest boots selected an instanced particle model on job 23. The engine produced three and four rows. Vulkan draw and world submission remain pending.
- Staged checks passed, 1,048 focused tests passed and 17 were ignored. Updated canonical IDA and named pseudo-C, then synchronized Zword revision 93.

### 2026-12-14 — Ordinary model shadows and particle selection
- [world72zdv through world72zed](docs/engine/boundary-coverage/world62.md#model-selection-and-recording) recorded both model routes with the mounted PS5 programs and native transforms, resources and pipelines.
- The original 08D1A750 predicate accepted one emitter in world72zed. Its bit 29 module is pending at 08D37E60. No world submission or gameplay verified.
- Staged checks passed and 1,046 focused tests passed with 17 ignored. Updated canonical IDA, named pseudo-C and Zword.

### 2026-12-14 — Component and billboard shadow draws
- [world72zdk through world72zdu](docs/engine/boundary-coverage/world62.md#world72zdk-component-and-billboard-shadow-casters) resolved the missing head component and linked VS17 with PS20. Verified four mounted shader pairs and the live 28 descriptor writes.
- Job 23 recorded 18 billboard draws from native culling rows. Two callback families remain on slice zero. No world submission or visible gameplay yet.
- Verified 24 canonical IDA sites across three batches and refreshed 331 pseudo-C bodies. 06DF5100 retains a header only. Zword revision 88.
- Focused release tests across five crates passed 1,010 with 17 ignored.

### 2026-12-14 — Wind shadow casters
- [world72zdg through world72zdj](docs/engine/boundary-coverage/world62.md#world72zdg-wind-caster-resources) connected trunk and paired tree passes to the wind maps, ripple bank and GPU selection. Fixed first-use clears before rendering.
- Epoch 1293 recorded 137 draws. The remaining queue includes 18 alternate arrays, 11 ordinary model callbacks, 3 billboard pool callbacks and one head component. No world submission verified.
- Focused release tests passed 989 with 17 ignored. Reopened canonical IDA to verify eight named sites and regenerated 16 pseudo-C bodies.

### 2026-12-14 — Component ripple rendering
- [world72zdd and world72zde](docs/engine/boundary-coverage/world62.md#world72zde-component-ripple-rendering) connected the shared water surfaces, volume views and rotating ripple rows to pass 67. The three detailed component models now record.
- Epoch 1059 still stopped before submission. One component model and the ordinary, billboard and array callbacks remain pending.
- Focused release tests passed 971 with 17 ignored. Canonical reopen verified seven sites and regenerated the 00938B10 pseudo-C body.

### 2026-12-14 — Component shadow rendering
- [world72zda through world72zdc](docs/engine/boundary-coverage/world62.md#world72zdc-component-shadow-draws) connected 003E85D0 to the shadow recorder and resolved the A87 component pool for mesh-only pass 67.
- Normal boot world72zdc epoch 1275 recorded 11 component draws. Four component models and other callbacks remain pending at 011EEE70. No world submission was verified.
- Focused release tests passed 958 with 17 ignored. Canonical reopen verified 20 sites across two batches. All 19 affected pseudo-C bodies regenerated.

### 2026-12-14 — Phase 22 and Vulkan shadow casters
- [world72zct through world72zcz](docs/engine/boundary-coverage/world62.md#world72zct-through-world72zcz-shadow-array-draws) added zero-capacity shadow culling, GPU indirect commands, visibility streams and the alpha-tested prop material. The last staged PE passed the boundary and depth checks.
- Normal boot world72zcz epoch 1199 recorded 8,371 phase 22 argument rows and 72 shadow draws. Job 23 stopped at 011EEE70 before the first slice could finish. Capture and log are local under target.
- Focused release tests passed 952 with 17 ignored. Two canonical batches verified 16 labels and comments and regenerated 10 pseudo-C bodies.

### 2026-12-14 — Main shadow atlas and prop shaders
- 9b2449745 installed the 011EEE70 writer, depth-only D16 target, range 54 selection and prop shader lowering. [Evidence and remaining work](docs/engine/boundary-coverage/world62.md#world72zcm-main-cascade-depth).
- world72zcs reached epoch 1241. All ten sampled array packets linked, zero completed pipelines. No world submission.
- Staged PE checks passed. Focused release tests passed 815 with 16 ignored. Four shader tests passed including mounted ISA. Canonical IDA, exports, pseudo-C and Zword refreshed.

### 2026-12-14 — world72zby through world72zcl, engine tiled lighting
- Renderer commit 0d37f3241 reached the end of the selected 062F6D30 recording. The new stop is 036A518B, cascade shadow tile classification.
- Epoch 1311 recorded 945 depth draws, a 478-instance TLAS, seven tiled dispatches and three indexed light draws. No world frame submitted.
- Four canonical batches added 34 names and refreshed pseudo-C and the Zword store through revision 82. The release tests passed 791 with 16 ignored. [Evidence and remaining work](docs/engine/boundary-coverage/world62.md#world72zcl-reaches-cascade-tile-classification).

### 2026-12-14 world72zbv through world72zbx

* Connected the live light gather, title sort, numeric kernel, depth bins, masks and proxy records. The latest boot prepared 54 lights and 4,098 bin bytes. [Evidence and remaining work](docs/engine/boundary-coverage/world62.md#world72zbx-live-light-worklists).
* The selected scene 1 slot lacks a matching acceleration lease. Scene 0 recorded 395 instances. No tiled lighting dispatch or world presentation yet.
* Build, attach, staged census, depth and mip checks passed. Focused release tests passed 711 with 16 ignored. Seven canonical sites, 40 pseudo-C functions, exports, query copies and Zword refreshed.

### 2026-12-14 world72zbr through world72zbu

* The alternate cascade now calls the registered phase predicate and checks the selected lane. The last boot reached MV-08 after all 33 particle handles were filtered. Live particle draws remain open. [Evidence](docs/engine/boundary-coverage/world62.md#world72zbu-deferred-lighting-entry).
* Handle fully culled RT groups independently from missing inputs. Preserve terminal owner errors across guest stops. Build, attach, staged census, depth and mip checks passed. Focused release tests passed 546 with 11 ignored.
* Eleven canonical sites verified across two batches. Pseudo-C, text exports, all eight query copies and Zword refreshed.

### 2026-12-14 world72zbf through world72zbq

* Both pass 57 models now bind the actual skin workspaces, sampler and image arrays, typed view and mesh strides. The shared binder carries the full raster state. [Normal boot evidence](docs/engine/boundary-coverage/world62.md#world72zbq-primary-cascade-draws).
* The normal boot recorded two cascade draws and a primary TLAS with 388 instances. Four alternate cameras selected the particle route. No submission of this frame yet.
* Build, attach, staged census, depth and mip checks passed. Focused release tests passed 528 with 11 ignored. Refreshed canonical names, pseudo-C, exports, query copies and Zword.

### 2026-12-14 world72zbb through world72zbe

* The first boot lost its last log message. Synchronous reporting exposed selector 3 with skinned models. The next boot selected profile 12, column 9, technique 43 and pass 57 for both components. The final boot prepared and linked both draws. Material bindings remain incomplete.
* Extracted main FXDB stages 0-1482 and 1-1418. Both SPIR-V modules passed Vulkan 1.3 validation. [Evidence and remaining inputs](docs/engine/boundary-coverage/world62.md#world72zbe-cascade-mesh-and-pixel-program).
* Build, attach, staged census and depth checks passed. Focused tests passed 373 with one ignored, plus 24 shader tests. Eight canonical sites verified across two batches, with affected pseudo-C, exports, query copies and Zword refreshed.

### 2026-12-14 world72zay through world72zba

* The first boot found three lists with 1, 2 and 2 entries and hit the console constant guard in the composite proxy. The second resolved the matching row 180 uniform through the native owner and collected all five proxy requests.
* World72zba selected two LOD 0 drawables from 22 components, with a separate range mask of 00038000h. The remaining four entries had no selected instance array. The list stopped before the outstanding Vulkan draws. The primary TLAS recorded 459 instances and 389 BLAS builds.
* Build, attach, staged census and depth checks passed. Focused tests passed 320 with one ignored. Twelve IDA sites were verified across three batches. See [the cascade handoff](docs/engine/boundary-coverage/world62.md#world72zay-cascade-prepass-and-shared-bindings).

### 2026-12-14 world72zau through world72zax

* Job 82 now uses the engine camera and both sprite constant rows. The mounted CS1125 bindings include the same eight-byte particle bank for reads and writes. The native recorder combines access only for the verified matching windows.
* Normal startup world72zax selected 12 primary CS1125 pairs and recorded the update and indirect argument passes. The generation 432 particle receipt reached range 69. The first failure moved to shared resources before three cascade lists. No world submission or presentation proven.
* Build, attach, staged census, depth checks and 8,672-byte relocated helper comparison passed. Focused Rust tests passed 294 with one ignored. Four Python tests passed. Fourteen IDA sites verified across three batches with refreshed pseudo-C and Zword.

### 2026-12-14 world72zaq through world72zat
- Normal boots moved through water tint after binding the four actual scene views, two rows and both banks. CS1123 recorded eight groups. [Renderer evidence](docs/engine/boundary-coverage/world62.md#world72zaq-particle-tint-and-emitter-selection)
- Added emitter selection, device cache prewarm and CS1137/1138 recording for the empty list branch. The observed positive list still needs CS1125 bindings. No new GPU completion or gameplay frame.
- Build, attach, staged coverage and depth/mip checks ran before each boot. The timed world72zat capture shows intro stars. The preceding two show loading artwork.
- Focused mounted and renderer tests passed 287 with one ignored. The final hint cleanup produced identical SPIR-V and descriptors for CS1125 through CS1129.

### 2026-12-14 world72zan–zap
- Connected the job 82 tail, fixed particle selector publication and bound the mounted CS1124 shader, including its 512-bit emitter mask and seven buffers. [Producer evidence](docs/engine/boundary-coverage/world62.md#world72zan-queued-particle-prerender)
- Two normal boots recorded both operations at epochs 1243 and 1265. The queued job now stops before the water tint dispatch, ahead of the previous cascade wait. No ticket, world submission or presentation is claimed.
- Reopened five canonical sites, refreshed named pseudo-C, the text export, query copies and Zword.

### 2026-12-14 world72zam
- Joined primary scene instances to Vulkan BLAS and retained the TLAS through the frame owner. Corrected the scratch declaration at 064139F7. [Boot evidence](docs/engine/boundary-coverage/world62.md#world72zam-range-41-and-the-cascade-wait)
- Passed 276 focused tests and a separate four-frame RTX 5080 fixture. Verified five additional canonical sites and regenerated the affected pseudo-C.
- The title still shows loading art. The row 34 cascade wait selected a null ticket. No world frame submission or GPU completion was observed.

### 2026-12-14 world72zaj
- Applied the engine rotation and visibility bitmap to tagged placements. Four groups took the tagged path, none requested expansion. [Evidence](docs/engine/boundary-coverage/world62.md#world72zaj-tagged-placements)
- Passed 254 focused tests and a separate RTX 5080 fixture. Verified eight canonical labels, refreshed text and pseudo-C and synchronized Zword.

### 2026-12-14 world72zai
- Added placement fade selection with the original CPU helper at 0634D940. Epoch 1244 recorded 417 BLAS with 1,649,892 triangles, zero deferred and zero rejected model occurrences. [Evidence](docs/engine/boundary-coverage/world62.md#world72zai-placement-fade)
- Normal boot and staged PE census completed through the MV-07 stop. The screenshot still shows loading art. 249 focused tests passed. The RTX 5080 query fixture passed separately.

### 2026-12-13 world72zag and world72zah
- Connected resident level 3 geometry to the existing Vulkan builder. Normal boot world72zah at epoch 1268 recorded 427 BLAS for 472 model bindings and 2,032,372 triangles. Zero deferred or rejected. [Evidence](docs/engine/boundary-coverage/world62.md#world72zag-level-geometry)
- Staged PE census and depth/mip checks ran. 247 focused tests passed. The separately run RTX 5080 scene fixture passed. The game remained on loading art with no world TLAS.

### 2026-12-13 world72zae and world72zaf
- Placement culling now controls BLAS preparation. Decoded both mounted triangle callbacks and implemented flag 4 winding. [Evidence](docs/engine/boundary-coverage/world62.md#world72zaf-meshlet-winding)
- Normal boot recorded eight reversed rows, 255 bindings and 1,088,638 triangles. No deferred builds. Loading art remained visible. Staged census ran and focused tests passed (240 passed, one ignored).

### 2026-12-13 world72zac and world72zad
- Added radial and angular placement selection at job 78. Normal boot world72zad retained 32 of 12,660 candidates before remaining visibility tests. The model builder still prepared every occurrence.
- Staged PE census and focused checks passed. 236 tests passed and one was ignored. Ten IDA sites verified across two batches. [Evidence](docs/engine/boundary-coverage/world62.md#world72zac-placement-visibility)

- 2026-12-13 [world72zw through world72zab](docs/engine/boundary-coverage/world62.md#scaleform-indexed-fills-during-loading) added Vulkan indexed UI fills, RT layer inputs and the level child predicate.
  Normal repeat on world72zaa-stage decoded 1,959 banks. MV-07 recorded 1,395,995 triangles in BLAS builds. 92 model occurrences were rejected. The dispatcher deliberately stopped on the incomplete scene.
  233 targeted tests passed, one ignored. The installer fixture passed. The new UI route still needs live proof. Canonical sites verified and pseudo-C refreshed, Zword revision 67.

- 2026-12-13 [world72zs through world72zv](docs/engine/boundary-coverage/world62.md#world72zs-to-world72zw-vulkan-model-builds) moved job 78 from observation to frame-owned model snapshots and Vulkan BLAS recording.
  All 1,341 live banks decoded at epoch 1254. One model still required flag 4 handling. MV-07 refused the incomplete scene.
  Split BLAS/TLAS recording and ray hits passed separately on RTX 5080 with synchronization validation. Canonical geometry and pose batches reopened, pseudo-C refreshed, Zword revision 66.

- 2026-12-13 [world72zp-zr](docs/engine/boundary-coverage/world62.md#world72zq-rt-material-masks-and-placements) - Added primary geometry masks, proxy placement lists and layer inputs. Verified eight canonical sites, regenerated 12 pseudo-C bodies and synced Zword revision 65. All 165 focused tests passed. Scene capture remains diagnostic.

- 2026-12-13 [world72zk-zo](docs/engine/boundary-coverage/world62.md#world72zo-rt-materials-and-transforms) - Joined live vertex and meshlet banks to model materials, verified triangle order and decoded proxy transforms. Removed the dependency on unpublished guest effect rows. Thirteen canonical sites verified across two batches. No world submission.

- 2026-12-13 [world72zi-zj](docs/engine/boundary-coverage/world62.md#world72zj-weathering-generator-publication) - Fixed all seven CS3146 bindings and recorded the tile generator against the same reset and frame. 140 focused tests passed. Six canonical sites verified, 16 pseudo-C bodies and five RT callees refreshed, Zword revision 64. No world frame submitted.

- 2026-12-13 [world72zc-zh](docs/engine/boundary-coverage/world62.md#world72zh-mainview-weathering-and-rt-scene-handoff) - Connected MV-06 accumulation, classification and generator recording, RT selection and scene lease consumption. Fixed the water prewarm lock. Verified 16 canonical sites and refreshed pseudo-C and Zword. 132 focused tests passed before the classifier format changes.

- 2026-12-13 [coverage-zb](docs/design/renderer-coverage.md#reproducing-the-world72zb-audit) — Replayed world72zb with 74 logs, 8,292 MainView branch edges, a native Rust failure inventory and per-stage byte partitions. Extracted weathering, ripple and init shader samples locally. 191 census tests passed. No new boot or GPU credit.

- 2026-12-13 [world72zb](docs/engine/boundary-coverage/world62.md#world72zb-mainview-particle-and-rt-selection) — Restored MainView rows 29–31 selection and shared the particle mode reset. Live branch selects RT scene access first. Seven canonical sites verified, 97 tests and 74-boot audit passed.

- 2026-12-13 [world72z and world72za](docs/engine/boundary-coverage/world62.md#world72za-cascade-dependency-enumeration) — Added keyed depth lookup and CPU dependency enumeration. Removed stale 001FD28E trap after verifying both stock wrapper producers. Seven canonical entries verified, 92 tests passed.

- 2026-12-13 [world72y](docs/engine/boundary-coverage/world62.md#world72y-cascade-target-acquisition) — Replaced the unconditional cascade plan refusal with target acquisition and an ordered wait boundary. Normal boot exposed two independent requirements. All 88 targeted tests passed with staged symbols.

- 2026-12-13 [world72x coverage review](docs/design/renderer-coverage.md#world72x-review) — Strict replay over the existing boot window passed with 180 census tests. Added original ELF comparison across 1,971 roots and whole-body MainView inventory. Both converted walks missed the lighting and weathering call sites. Inspected local init and cascade shader extracts. The last normal boot remains world72x.

### 2026-12-13 (world72u through world72x)
- [world72x](docs/engine/boundary-coverage/world62.md#world72x-ripple-draws-recorded-before-cascades) Integrated five mounted ripple pairs, native deferred recipes and the dictionary lease. World72w timed out. Its identical repeat reached cascade shadows. 79 focused release tests and 173 census tests passed. Strict 70-boot audit reconciled 442 main-view calls in 323 rows. Canonical reopen verified 19 sites.

### 2026-12-13 (world72t)
- [world72t](docs/engine/boundary-coverage/world62.md#world72t-native-ripple-bank-and-border-geometry) Native bank and border geometry. 73 release tests passed including Vulkan retirement. Strict 66-boot audit verified. Six sites verified after canonical reopen, one pseudo-C refresh, eight pool copies refreshed, Zword revision 61.

### 2026-12-13 (world72s)
- [world72s](docs/engine/boundary-coverage/world62.md#world72s-lighting-ripple-producers) 65 focused release tests and 170 census tests passed. Strict receipt verified. Canonical reopen verified 13 names, 17 pseudo-C exports refreshed and Zword synced to revision 61.

### 2026-12-13 (world72r)
- [world72r](docs/engine/boundary-coverage/world62.md#world72r-water-grid-draw-recorded) Census and normal startup, 51 targeted release tests and 160 census tests. Strict archive checks passed. Both water draws recorded in the same command buffer.

### 2026-12-13 (world72q)
- [world72q](docs/engine/boundary-coverage/world62.md#world72q-orthographic-water-stage-linkage) Normal census and boot, 50 targeted release tests. The paired shader test records four known unresolved variants. No completion or presentation proof.

### 2026-12-13 (world72p)
- [world72p](docs/engine/boundary-coverage/world62.md#world72p-water-viewport-activation) Staged census, mip publication test and 33 targeted release tests. Normal boot reached the mode 9 list after pass 12. No 3D presentation proof.

### 2026-12-13 (world72o)
- [world72o](docs/engine/boundary-coverage/world62.md#world72o-depth-dispatch-and-water-raster) Normal boot after census, 25 targeted release tests and the staged mip test passed their respective checks through water recording. Row 19 remains open.

### 2026-12-13 (world72n)
- [world72n](docs/engine/boundary-coverage/world62.md#world72n-worker-projection-and-writable-mip-publication) Verified the mip-one fix, camera and mounted weathering input. Strict receipt covered 60 boots.

### 2026-12-13 (world72m)
- [world72m](docs/engine/boundary-coverage/world62.md#world72m-reset-and-frame-resources) Recovered three more CS280 inputs, verified the archive receipt and refreshed the canonical database and pseudo-C.

### 2026-12-13 (world72l)
- [world72l](docs/engine/boundary-coverage/world62.md#world72l-depth-inputs-and-coverage-windows) Added depth acquisition and mip leases. The coverage scan checks boot windows, event offsets and every mounted descriptor obligation. Six historical logs were missing from the prior scan.

### 2026-12-13 (world72k)
- [world72k](docs/engine/boundary-coverage/world62.md#world72k-water-pipeline-and-depth-writer) World72j and world72k booted normally through the intro. Twenty host tests, one device feature test and 147 census tests passed. The post-boot secondary cleanup is unit tested only.

### 2026-12-13 (world72i-rescan)
- [Coverage design](docs/design/renderer-coverage.md). Fresh mounted probes and the existing world72i PE and logs reconciled 18,272 stages, 17,549 distinct payloads, 29,912 passes and 52,747 references. Seven Rust tests and 146 census tests passed. Receipt verified under `target/world72i-rescan`.
- 1,971 roots now include the canonical main-view thunk 0369E580. No reported job entry fell outside the walk. 2,414 direct edges remain uncovered and 17,203 staged transfer sites unresolved. No new boot or GPU completion claim.
- The largest generic reflection refusal affects 7,738 passes at USER[0]{0x20} +0, PC 0xB8. The proxy route lacks a proven mesh list selector for 19,338 passes. These overlap and do not count live failures.

### 2026-12-13 (world72i)
- [world72i](docs/engine/boundary-coverage/world62.md#world72i-water-raster-resource-acquisition) World72g/h/i ran normal startup. Resource errors went from 18 to one to zero. No water draw submitted. Nine focused host tests passed.

### 2026-12-13 (world72f)
- [world72f](docs/engine/boundary-coverage/world62.md#world72f-selected-water-raster-pass) Normal boot reached water raster variation 1. All 14 water SPIR-V modules validated. 339 shader tests and 590 integrated tests passed. The post-boot coverage receipt verified.

### 2026-12-13 (world73scan)
- Re-audited the world72c stage, archive probes and logs. [Coverage workflow](docs/howto/shader-coverage.md#finding-the-next-missing-operation) now follows direct callees recursively, ranks 25,148 technique families across 29,912 passes and surfaces reflection and native ownership gaps. 115 synthetic checks passed. No new boot.
- Of 3,424 previously blank gap lists, 1,271 had reflection refusals and 2,127 more lacked descriptor ownership evidence. The 26 remaining blank lists still have unknown GPU lifecycle. Staged direct traversal retains 7,752 indirect calls and 999 indirect jumps.
- Local world72d extracts match all 11 water program byte ranges. Seven fragment and five vertex outputs pass Vulkan 1.3 SPIR-V validation. VS6763/6764 still refuse Wave64 waterfall live-out in the development compiler. The water draw has no submission proof.

### 2026-12-13 (world72c)
- [world72c](docs/engine/boundary-coverage/world62.md#world72c-water-scene-attachments-and-raster-selection) Normal boot reached 065143DD after the two attachment clears. Both queues were empty and 516 patches selected technique 4. No draw or completion claimed.

### 2026-12-13 (world72a)
- [world72a](docs/engine/boundary-coverage/world62.md#world72a-water-atlas-samples-and-cull-recording) Normal boot reached the post-cull attachment boundary. Mounted TXD samples resolved and CS2909 recorded. Canonical names, pseudo-C, pool and Zword refreshed.

### 2026-12-13 (world72scan)
- [Coverage contract](docs/howto/shader-coverage.md#coverage-contract-for-each-batch) verified against the mounted RPF and retained world71w PE, route reports and boot logs. No new boot. Both members contain 29,912 passes with 52,747 stage references. Generic reflection refused 28,202 references, including 14,840 on one runtime-indexed V# requirement.
- The new reports expose the 02499A20 skip at line 12632 and match CS2909 failures at 13063 to sampled bindings 6 and 8, generations 6135 and 6140. Writer identity remains open. See local `target/world72scan/archive/{operation_gaps,writer_gaps,binding_coverage}.tsv`.
- Mounted census, strict receipt, 125 census tests and focused immutable compute image test passed. TXD retention still needs a live producer and normal boot verification.

### 2026-12-13 (world71w)
- [world71w](docs/engine/boundary-coverage/world62.md#world71w-water-cull-dispatch-and-sampled-image-producers) Implemented the cull handoff and independent image checks. Verified both cull pipelines, 577 integrated tests, 116 census tests, seven canonical sites and the postboot receipt.

### 2026-12-13 (world71s)
- [world71s](docs/engine/boundary-coverage/world62.md#world71s-water-patch-generation-and-indirect-recording) Resolved the dedicated grid allocation for indirect dispatch, added the patch chain audit and refreshed six canonical sites. 576 integrated tests and the mounted Vulkan fixture passed.

### 2026-12-13 (world71p)
- [world71p](docs/engine/boundary-coverage/world62.md#world71p-water-output-views-and-vector-shifts) Six writer sites refreshed in IDA. Shift lowering covered 2,840 sites. Three more particle pixel passes lowered. Normal boot reached both typed endpoints.

### 2026-12-13 (world71n)
- [world71n](docs/engine/boundary-coverage/world62.md#world71n-patch-inputs-and-instruction-coverage) Mounted unsigned-image and border sampler fixes passed. The audit retains all 3,548 unclaimed instruction sites. Eight canonical names and comments and four pseudo-C functions refreshed. No world completion.

### 2026-12-13 (world71l)
- [world71l](docs/engine/boundary-coverage/world62.md#world71l-water-patch-texture-bank) 572 integrated tests, mounted Vulkan fixture and strict archive receipt passed. The full semantic lookup joined all four storage views and both transient constant slices.

### 2026-12-13 (world71k)
- [world71k](docs/engine/boundary-coverage/world62.md#world71k-water-patch-cameras-and-constants) 569 tests and the mounted Vulkan fixture passed. Ten canonical sites verified, thirteen pseudo-C bodies refreshed, Zword revision 51.

### 2026-12-13 (world71j)
- [world71j](docs/engine/boundary-coverage/world62.md#world71j-water-patch-reset-recording) 561 integrated tests and the mounted Vulkan fixture passed. The staged boundary scan retained 011DE090 as pending. Normal startup reached the reset on epoch 1175.

### 2026-12-13 (world71i)
- [world71i](docs/engine/boundary-coverage/world62.md#world71i-water-patch-buffer-ownership) 561 integrated tests and the mounted Vulkan fixture passed. Verified eight IDA names and comments, two regenerated pseudo-C bodies and the refreshed pool. Zword revision 50.

### 2026-12-13 (world71h)
- [Archive rescan](docs/howto/shader-coverage.md#file-and-instruction-coverage) verified the whole file layout, 18,272 stage records and 29,912 passes. All eight extracted CS2900–2907 hashes matched. 103 census tests passed. The rescan used the same boot logs.
- [world71h](docs/engine/boundary-coverage/world62.md#world71h-water-patch-vulkan-pipelines) 560 integrated tests, two focused shader tests, seven mounted patch pipeline creations and 100 census tests passed. Six IDA entries verified and five pseudo-C bodies refreshed. Zword revision 50.

### 2026-12-13 (world71g)
- [world71g](docs/engine/boundary-coverage/world62.md#world71g-wet-batch-consumed-by-main-view) 560 integrated tests, mounted Vulkan fixture, eight staged checks, 100 census tests and strict receipt passed. Census covered 1,969 roots with 2,414 uncovered edges. Five IDA entries verified and five pseudo-C bodies refreshed.

### 2026-12-13 (world71f)
- [world71f](docs/engine/boundary-coverage/world62.md#world71f-wet-dispatch-dimensions) 559 integrated tests, 34 reader tests, mounted Vulkan fixture and staged checks passed. Six canonical entries verified and three pseudo-C bodies refreshed.

### 2026-12-13 (world71e)
- [world71e](docs/engine/boundary-coverage/world62.md#world71e-surface-waves-reach-wet-input-six) 556 integrated tests, mounted Vulkan fixture, staged checks, boundary census and strict archive receipt passed. Five canonical sites verified and two pseudo-C bodies refreshed.

### 2026-12-13 (world71d)
- [world71d](docs/engine/boundary-coverage/world62.md#world71d-surface-input-provenance-and-scan-coverage) 554 release tests, mounted Vulkan fixture, 94 census tests and strict archive receipt passed. The [coverage scan](docs/howto/shader-coverage.md) now ranks failures without pass identities separately.

### 2026-12-13 (world71c)
- [world71c](docs/engine/boundary-coverage/world62.md#world71c-ordinary-terrain-material-pairs) 553 integrated tests and mounted Vulkan test passed. Both staged boots stopped at the water wait.

### 2026-12-13 (world70zz)
- [world70zz](docs/engine/boundary-coverage/world62.md#world70zz-locked-surface-disturbance-publication) 552 integrated tests plus mounted Vulkan test passed. The staged census still lists 2,414 uncovered sites.

### 2026-12-13 (world70zy)
- [world70zy](docs/engine/boundary-coverage/world62.md#world70zy-surface-wave-frame-array-and-scene-selection) 549 integrated tests and mounted Vulkan test passed. Staged census counted 2,414 uncovered sites. T0 stopped after 15 declarations.

### 2026-12-13 (world70zx)
- [world70zx](docs/engine/boundary-coverage/world62.md#world70zx-surface-wave-structured-inputs) 548 integrated tests and mounted Vulkan test passed. Both staged censuses retained 2,414 uncovered sites.

### 2026-12-13 (world70zw)
- [world70zw](docs/engine/boundary-coverage/world62.md#world70zw-surface-wave-descriptor-preparation) 547 integrated tests and mounted Vulkan test passed. Normal boot stopped at 065125D1.

### 2026-12-13 (world70zv coverage recheck)
- [Archive scan](docs/howto/shader-coverage.md#water-input-coverage) reran on 18 boot logs. Verified 32 reports, 18,272 stages and 29,912 passes. All 91 census tests passed.
- The latest type 82 preflight has two source errors, one missing writer and four outstanding barriers. Same 065125D1 stop. Offline audit only.

### 2026-12-13 (world70zv)
- [world70zv](docs/engine/boundary-coverage/world62.md#world70zv-tessellated-scene-and-frame-bindings) 545 integrated tests plus mounted Vulkan test, staged checks and 74 census tests passed. 2,414 uncovered sites. Both boots stopped at 065125D1.

### 2026-12-13 (world70zu)
- [world70zu](docs/engine/boundary-coverage/world62.md#world70zu-water-queue-selection-and-terrain-inputs) 543 integrated tests, mounted water Vulkan test, staged checks and archive audit passed. Both water branches selected active simulation. Tier 12 assembly reached five unresolved inputs.

### 2026-12-13 (world70zt)
- [world70zt](docs/engine/boundary-coverage/world62.md#world70zt-tier-12-gpu-command-export) 537 integrated tests, mounted water Vulkan test, two shader export tests, two bank tests and the pinned hash test passed. PE census 1,969 roots, 2,414 uncovered sites. Both boots reached T0 water.

### 2026-12-13 (world70zs)
- [world70zs](docs/engine/boundary-coverage/world62.md#world70zs-tessellated-material-selection) 532 release tests, mounted Vulkan test, eight staged checks, census 1,969 roots and 2,414 uncovered edges. Strict archive reconciliation passed. Terrain phase 0 advanced to phase 2. The [dependency scan](docs/howto/shader-coverage.md#tessellated-mesh-dependencies) paired 73/73 setups and draws and ranked one candidate. All 73 census tests passed.

### 2026-12-13 (world70zr)
- [world70zr](docs/engine/boundary-coverage/world62.md#world70zr-coverage-and-alternate-entries) 529 integrated tests, mounted device test, 71 scan tests, two alternate-entry tests and eight preflights passed. Strict postboot audit reconciled all 29,912 passes.

### 2026-12-13 (world70zq)
- [world70zq](docs/engine/boundary-coverage/world62.md#world70zq-surface-wave-reset) 527 integrated tests, mounted device test, alias test, 53 scan checks and eight staged checks passed. Census found 2,414 uncovered sites.

### 2026-12-13 (world70zp)
- [world70zp](docs/engine/boundary-coverage/world62.md#world70zp-surface-wave-filter-handoff) Verified CS1432 through CS1434 binding plans and the shared wet source backing. Dispatch remains open.

### 2026-12-13 (world70zo)
- [world70zo](docs/engine/boundary-coverage/world62.md#world70zo-vehicle-water-depth-clear) Added the D16 clear and empty tile continuation. This boot stopped earlier at terrain pass 9.

### 2026-12-13 (world70zn)
- [world70zn](docs/engine/boundary-coverage/world62.md#world70zn-per-pass-shader-evidence) Verified all 41 shallow receipts against the mounted archive. The pass report retains independent gaps and separate current boot results.

### 2026-12-13 (world70zm)
- [world70zm](docs/engine/boundary-coverage/world62.md#world70zm-shallow-water-pipeline-prewarm) 40 shallow and 26 ocean pipelines built. Four wet records resolved their inputs.

### 2026-12-13 (world70zl)
- [world70zl](docs/engine/boundary-coverage/world62.md#world70zl-outer-ocean-grid-and-wet-outputs) 515 focused tests, Vulkan probe, 45 scan tests and 8 preflight checks passed. 2414 unresolved staged sites.

### 2026-12-13 (world70zk)
- [world70zk](docs/engine/boundary-coverage/world62.md#world70zk-wetupdate-writer-receipts) 513 focused tests, Vulkan probe, 45 scan tests and 8 preflight checks passed. 2414 unresolved staged sites. Seven IDA entries reopened and verified.

### 2026-12-13 (world70zj)
- [world70zj](docs/engine/boundary-coverage/world62.md#world70zj-ocean-keyframes-and-interpolation) 506 focused tests, Vulkan probe, 45 scan tests and 8 preflight checks passed. 2414 unresolved staged sites. Keyframe and interpolation sites use the verified world70zi IDA batch.

### 2026-12-13 (world70zi coverage)
- [Archive and boundary audit](docs/howto/shader-coverage.md#world70zi-scan) checked 18,272 stages and 84,239 Scarlett requests. Three missing handlers affect 851 stages. Another 288 fail CFG construction. The last boot remains world70zi at the water wait.

### 2026-12-13 (world70zi)
- [world70zi](docs/engine/boundary-coverage/world62.md#world70zi-masked-ocean-recording) 501 focused tests, Vulkan probe, alias regression, 38 scan tests and 8 preflight checks passed. 2414 unresolved sites. IDA 6 entries verified on reopen, two pseudo-C refreshes, eight pool copies and Zword revision 42 synced.

### 2026-12-13 (world70zh)
- [world70zh](docs/engine/boundary-coverage/world62.md#world70zh-three-complete-ocean-descriptor-chains) 499 focused tests, isolated Vulkan water and 38 scan tests passed. No completed world frame.

### 2026-12-13 (world70zg)
- [world70zg](docs/engine/boundary-coverage/world62.md#world70zg-ocean-descriptor-preparation) 498 focused tests and isolated Vulkan water passed. Two complete candidate cascades prepared, no GPU dispatch.

### 2026-12-13 (world70zf)
- [world70zf](docs/engine/boundary-coverage/world62.md#world70zf-ocean-transform-view-leases) 494 focused tests, isolated Vulkan water and 38 census tests passed. Normal boot reached the T0 wait.

### 2026-12-13 (world70ze coverage recheck)
- [Expanded scan](docs/howto/shader-coverage.md#world70ze-recheck) verified the staged PE, raw shader hashes and two saved boots. 40 distinct jobs skipped, 13 outside S5. 2,414 direct sites unresolved. All 38 scan tests passed. No renderer change or new boot.

### 2026-12-13 (world70ze)
- [world70ze](docs/engine/boundary-coverage/world62.md#world70ze-ocean-image-ownership-at-job-entry) 493 focused tests and the isolated water fixture passed. 15 model and 12 proxy pairs recorded. The three ocean grids have storage views at job entry.

### 2026-12-13 (world70zd)
- [world70zd](docs/engine/boundary-coverage/world62.md#world70zd-mesh-shared-memory-and-ocean-texture-identity) All six mesh and six typed pixel modules validated. 492 focused tests plus the isolated water fixture passed. 13 model and 12 proxy pairs recorded.

### 2026-12-13 (world70zc)
- [world70zc](docs/engine/boundary-coverage/world62.md#world70zc-masked-ocean-outputs-and-terrain-gradients) 492 focused tests and the Vulkan water fixture passed. Nine typed terrain pixel probes passed. T0 stopped at the water wait.

### 2026-12-13 (world70zb)
- [world70zb](docs/engine/boundary-coverage/world62.md#world70zb-complete-shader-archive-accounting) 489 focused tests, isolated Vulkan water fixture, 316 shader tests and 11 audit tests passed. Both routes cover 20,749 fast-launch passes. No missing unambiguous Scarlett mesh mappings.

### 2026-12-13 (world70za)
- [world70za](docs/engine/boundary-coverage/world62.md#world70za-terrain-draw-and-ocean-simulation-selection) 488 integrated checks and isolated 26-pipeline fixture passed. Staged checks and boundary census ran, 011DE090 pending. Normal boot played 450 movie frames, 24 model and 12 proxy pairs recorded.

### 2026-12-13 (world70y)
- [world70y](docs/engine/boundary-coverage/world62.md#world70y-shared-ripple-inputs-and-water-dependency-check) 481 integrated tests and isolated 18-pipeline fixture passed. Two censuses and normal boots, 450 intro frames each. Both stopped at 065125D1. No gameplay presentation.

### 2026-12-13 (world70w)
- [world70w](docs/engine/boundary-coverage/world62.md#world70w-named-array-and-water-source-leases) 478 integrated checks and isolated water fixture passed, staged checks and census ran. 450 movie frames, 19 model and 12 proxy pass pairs recorded. No completed four-layer draw.

### 2026-12-13 (world70v)
- [world70v](docs/engine/boundary-coverage/world62.md#world70v-terrain-item-texture-ownership) 475 integrated checks, isolated water fixture and structured owner rebinding passed. Staged checks and census ran with 011DE090 pending. Normal startup played 450 movie frames before the array refusal.

### 2026-12-13 (world70t)
- [world70t](docs/engine/boundary-coverage/world62.md#world70t-explicit-terrain-writes-and-mip-plans) 471 integrated checks, isolated water fixture, two terrain tests, staged checks and census ran. 011DE090 pending. Normal boot played 450 movie frames before the terrain lookup failed.

### 2026-12-13 (world70s)
- [world70s](docs/engine/boundary-coverage/world62.md#world70s-live-water-prewarm-and-model-binding-order) 471 integrated tests plus separate Vulkan pipeline test. Staged checks and boundary census ran. 450 movie frames, 19 model and 12 proxy pairs recorded. No world submission.

### 2026-12-13 (world70r)
- [world70r](docs/engine/boundary-coverage/world62.md#world70r-water-image-generations-and-fast-mips) 471 integrated tests and a separate Vulkan test passed for 18 pipelines. Census and staged checks ran. 450 movie frames, 14 model and 12 proxy pairs recorded. No world submission.

### 2026-12-13 (world70p)
- [world70p](docs/engine/boundary-coverage/world62.md#world70p-water-compute-and-epoch-dependency) 467 integrated tests passed. Staged checks and boundary census ran. 450 movie frames, 15 model and 12 proxy pairs recorded. IDA verified 10 names, 12 comments and five pseudo-C bodies. Pool refreshed and Zword synced to revision 35.

### 2026-12-13 (world70o)
- [world70o](docs/engine/boundary-coverage/world62.md#world70o-water-view-dispatch-and-producer-dependency) 456 integrated tests passed. Staged checks and boundary census ran. 450 movie frames, 14 model and 12 proxy pairs recorded. IDA verified 10 names, 12 comments and 15 pseudo-C bodies, pool refreshed and Zword synced to revision 34.

### 2026-12-13 (world70n)
- [world70n](docs/engine/boundary-coverage/world62.md#world70n-water-row-completion-and-frame-record-tickets) 452 host checks and three owner tests passed. The row completed and selected the zero view-count arm.

### 2026-12-13 (world70m)
- [world70m](docs/engine/boundary-coverage/world62.md#world70m-sampled-lighting-and-temporal-inputs) 449 host checks passed including Vulkan view retirement. Two normal runs selected different water paths.

### 2026-12-13 (world70k)
- [world70k](docs/engine/boundary-coverage/world62.md#world70k-row-22-scene-and-history-publications) 440 host checks passed. The first 02349720 returned. The frame writer needs native deferred-lighting images.

### 2026-12-13 (world70j)
- [world70j](docs/engine/boundary-coverage/world62.md#world70j-four-layer-terrain-materials) 430 checks passed. Added 16 offline model pairs. Normal boot stopped before the row 22 shared resource bindings.

### 2026-12-13 (world70h)
- [world70h](docs/engine/boundary-coverage/world62.md#world70h-deferred-tessellation-and-water-inputs) 412 tests passed. Normal boots g and h verified CS2312 and then partial CS674 recording. Deferred phase 0 exposed the four-layer material.

### 2026-12-13 (world70f)
- [world70f](docs/engine/boundary-coverage/world62.md#world70f-streamed-compute-reads-and-top-down-views) 382 integrated tests and 56 primitive reader tests passed. Staged top-down branches and the original replay passed disassembly checks.

### 2026-12-13 (world70a)
- [world70a](docs/engine/boundary-coverage/world62.md#world70a-geometry-callbacks-and-reservation-cursor) 373 integrated checks plus the phase texture fixture passed. Both boots ran after census.

### 2026-12-13 (world69z)
- [world69z](docs/engine/boundary-coverage/world62.md#world69z-tessellation-material-preparation) 363 integrated tests and 46 bind table tests passed. Refreshed canonical world69u exports and Zword revision 27.

### 2026-12-13 (world69v)
- [world69v](docs/engine/boundary-coverage/world62.md#world69v-four-layer-capture-material) 360 tests passed. The two boots reached different producers and identified a relative scalar index and native depth token.

### 2026-12-13 (world69s)
- [world69s](docs/engine/boundary-coverage/world62.md#world69s-shared-rdp-water-bindings) 352 tests passed. Normal boot stopped at CS2312 before the new water bindings. No completed world frame.

### 2026-12-13 (world69r)
- [world69r](docs/engine/boundary-coverage/world62.md#world69r-typed-tessellation-pipelines) 346 tests passed, including 73 typed setup occurrences. Normal boot reached the same seven-group block and built the flush pipeline. Canonical batch world69q verified.

### 2026-12-13 (world69o and world69p)
- [world69o and world69p](docs/engine/boundary-coverage/world62.md#world69o and world69p-row-22-cpu-constants-and-instance-leases) passed 45 binding and 346 integrated tests. World69o recorded 19 model and 12 proxy pairs. World69p verified the CPU constant publishers. Neither established a completed world image.

### 2026-12-13 (world69n)
- [world69n](docs/engine/boundary-coverage/world62.md#world69n-fragment-facing-and-double-sided-draws) passed 304 shader and 342 integrated checks. Normal startup recorded 18 model and 12 proxy pairs and one active water declaration.

### 2026-12-13 (world69m)
- [world69m](docs/engine/boundary-coverage/world62.md#world69m-active-water-publications) passed 342 checks. Normal startup recorded 18 model and 12 proxy pairs. Active water remains unverified.

### 2026-12-13 (world69l)
- [world69l](docs/engine/boundary-coverage/world62.md#world69l-direct-ground-and-material-families) expanded mounted direct coverage from 12 to 66 pairs. Normal startup recorded MS2844, then stopped at active water. No completed world image yet.

### 2026-12-13 (world69j)
- [world69j](docs/engine/boundary-coverage/world62.md#world69j-eight-word-grass-records) passed 336 integrated checks and recorded 17 model and 12 proxy pairs. World submission and presentation remain unverified.

### 2026-12-13 (world69h)
- [world69h](docs/engine/boundary-coverage/world62.md#world69h-two-layer-ground-materials) added 22 exact pairs and passed 335 integrated checks. Normal startup recorded 16 model and 12 proxy pairs. No completed world image yet.

### 2026-12-13 (world69g)
- [Solid texture views](docs/engine/boundary-coverage/world62.md#world69g-dimension-independent-solid-textures) passed 27 focused texture tests and 335 integrated checks. Normal boot selected the native BC3 cube companion, recorded 15 model and 12 proxy pairs, then refused the next phase 0 prebuilt scalar.

### 2026-12-13 (world69f)
- [Interior gradient views](docs/engine/boundary-coverage/world62.md#world69f-interior-gradient-views) passed the previous phase 2 blocker with a prewarmed native cube variant. All nine mixed-view pairs passed external validation. 303 shader and 335 integrated checks passed.
- Normal boot recorded 14 model and 12 proxy pairs before standard_interior/20 needed one BC3 texture as both cube and 2D. No world completion yet.

### 2026-12-13 (world69e)
- [Loop and interpolation proofs](docs/engine/boundary-coverage/world62.md#world69e-complete-loop-coverage-and-interpolation) added 12 externally validated direct pairs with no losses. The offline union covers 14,247 Scarlett keys. All 301 shader tests and 332 integrated tests passed.
- Normal boot recorded 13 model and 12 proxy pairs and stopped on the same phase 2 material.

### 2026-12-13 (world69d)
- [Material offset and relative source reads](docs/engine/boundary-coverage/world62.md#world69d-material-offset-and-relative-source-reads) changed 129 direct diagnostics. No new complete pairs. All 299 shader tests and 332 integrated tests passed.
- Normal boot after the staged checks and census played 450 intro frames. The material refusal remains in phase 2 before world submission.

### 2026-12-13 (world69c)
- [Packed input selectors and cube content](docs/engine/boundary-coverage/world62.md#world69c-packed-input-selectors-and-cube-content) added 82 direct pairs. All 416 gains since t passed external validation. 295 shader, 22 streamed texture and 332 integrated tests passed.
- The cube's first face differed bytewise from each other face at every resident mip. No face override was applied. The last normal boot stopped before world submission.

### 2026-12-13 (world68y-69b)
- [Dictionary and view rebuild](docs/engine/boundary-coverage/world62.md#world68y-mounted-drawable-chain) confirmed the cube and no explicit face selection. Three canonical sites and the rebuild pseudo-C refreshed. Normal boot recorded standard_emissive_layer_dirt/20.
- [Array samples and correlated interpolation](docs/engine/boundary-coverage/world62.md#world69b-correlated-shader-branches) brought offline coverage to 14,000 Scarlett keys. 334 additional direct pairs passed spirv-val since t. Gameplay remains unverified.

### 2026-12-13 (world68v-x)
- [Pinned dictionary](docs/engine/boundary-coverage/world62.md#world68v-w-dictionary-input-and-relocation) and placement agree on the key, type-5 link and parameter tuple. Four canonical sites and the placement pseudo-C body refreshed.
- [Low-half outputs and image result coverage](docs/engine/boundary-coverage/world62.md#world68x-low-half-varying-and-image-results) added 181 validated direct pairs. 293 shader tests, 13 ingress tests and 332 integrated tests passed. Normal startup still stopped on the cube after 450 intro frames.

### 2026-12-13 (world68u)
- [Incoming drawable parameter](docs/engine/boundary-coverage/world62.md#world68u-incoming-drawable-parameter) already selects the cube before lookup. 450 intro frames, 24 recorded pairs, no completed 3D frame.
- Added 16 mounted material pairs. All 32 stage outputs passed spirv-val and 332 integrated tests passed. The new emissive dirt path awaits a live selection.

### 2026-12-13 (world68t)
- [Scoped lookup and uniform sampling](docs/engine/boundary-coverage/world62.md#world68t-scoped-lookup-and-uniform-sampling) added eight offline stage sets. 287 shader tests and 331 integrated tests passed. Six canonical sites verified.
- Normal startup recorded 12 model and 12 proxy pairs and stopped on standard_emissive_layer_dirt/20. The same cube key was assigned to two different semantics.

### 2026-12-13 (world68s)
- Six new anisotropic material pairs, seven-flat-image support and Wave32 coverage changes. 331 integrated tests passed. Plain anisotropy was absent on this boot.
- [The first placement store](docs/engine/boundary-coverage/world62.md#world68s-anisotropy-and-the-first-texture-store) selected the exact cube that failed in the consumer. The mounted shader expects a D2 sample.

### 2026-12-13 (world68o-r)
- [Live texture comparison and placement](docs/engine/boundary-coverage/world62.md#world68o-r-tagged-texture-placement) confirmed the cube already exists at publication. The r trace stopped earlier on the anisotropy material contract.
- Verified 15 canonical labels and comments, refreshed 56 pseudo-C bodies and synced Zword. No verified world submission yet.

### 2026-12-13 (world68m–n)

- [Material and stride ownership](docs/engine/boundary-coverage/world62.md#world68mn-direct-stride-and-selected-image) verified through 00305A50. World68n passed 331 checks, consumed 23 prewarms and recorded twelve proxy and eleven indirect model pairs.
- The offline union covers 2,548 of 7,197 exact stage sets. No draw or completion is implied by that count.

### 2026-12-13 (world68j–l)

- World68j reached phase 3 with 22 prewarms consumed. [Direct model materials](docs/engine/boundary-coverage/world62.md#world68jl-direct-model-materials) follow the selected pass independently of optional CS656 culling.
- World68k mounted checks added 64 planned model stage sets. World68l passed 329 checks but its DLL build overlapped a helper rename. Discarded that stage and rebuilt under a fresh label.

### 2026-12-13 (world68f-i)

- [Interior routing](docs/engine/boundary-coverage/world62.md#world68i-resident-cubes-and-interior-variants) now handles sparse cube face strides and paired varying compaction. Mask pop uses the retained depth owner. World68i reached standard_2lyr_interior/4 after 450 intro frames and 20 prewarm hits.
- Canonical PS5 batches g and i reopened, exported and synchronized. Nine pseudo-C bodies regenerated. The [Scarlett report](docs/howto/scarlett-pipelines.md) counts offline translation separately from execution.

### 2026-12-13 (world68b-e)

- Cold/warm driver cache and in-memory mesh prewarm verified through normal startup. Six interior modules passed spirv-val. World68d showed two checkerboard cubes. World68e distinguished [reduced allocations from sparse records](docs/engine/ps5-streamed-texture-assets.md#world68-cube-residency).
- All 327 integrated checks passed. The direct scan tried all 7,197 unambiguous PS5 mesh sets in Xbox handout order. 2,357 lowered directly, 2,466 passed at least one route covering 11,821 keys. First remaining handout 57,495. These counts do not measure draws.

### 2026-12-12 (world68a)

- 325 integrated tests passed. Normal startup recorded standard_2lyr_pxm/4. World submission and presentation remain unverified.
- Classified 83,549 Xbox pipeline keys, including 471 with competing PS5 stage sets. [Evidence and limitations](docs/engine/boundary-coverage/world62.md#world68a-two-layer-model-and-scarlett-comparison).

### 2026-12-12 (world67z)

- Ground and cutout variants passed all ten mounted checks. 324 arena tests passed. Standard_ground 20 recorded at epoch 1348.
- [Next family and canonical evidence](docs/engine/boundary-coverage/world62.md#world67z-ground-and-cutout-model-shaders).

### 2026-12-12 (world67y)

- Models and proxies acquired the same live A79 buffer in epoch 1230. 324 arena checks passed. Anisotropy dirt 20 recorded.
- Ground 20 now needs scalar 1. [Current shader map and evidence](docs/engine/boundary-coverage/world62.md#world67y-shared-renderer-key-records).

### 2026-12-12 (world67x)

- Models and proxies share the 24 geometry read IDs. 323 checks and three log tests passed. The boot summary now includes complete slot results.
- Normal startup recorded emissive 20 with 15 meshlets. [Results and canonical evidence](docs/engine/boundary-coverage/world62.md#world67x-shared-geometry-read-rows).

### 2026-12-12 (world67w)

- Fixed scalar index tracking across half interpolation. Added three paired effects. 322 arena and five shader checks passed. 42 additional plans, zero lost.
- Standard and grass recorded. Emissive 20 reached phase 2. [Mounted checks and live result](docs/engine/boundary-coverage/world62.md#world67w-emissive-and-dirt-model-materials).

### 2026-12-12 (world67v)

- Connected A2, A227, B51 and B228. 322 tests passed. Normal startup recorded CS656 and indirect mesh commands for 57 and nine meshlets.
- Stopped at the next material in phase 0. [Engine publications and verification](docs/engine/boundary-coverage/world62.md#world67v-grass-frame-textures-and-ripple-records).

### 2026-12-12 (world67u)

- Checked all remaining null mesh inputs after the first failure. 316 checks passed. Verified both rings selected lane 0, record count 2.
- Refreshed canonical IDA, named pseudo-C, Zword and [evidence](docs/engine/boundary-coverage/world62.md#world67u-report-independent-draw-failures-together).

### 2026-12-12 (world67t)

- Added 18 standard model plans and prior-boot depth ranking. 313 checks and two report tests passed. Model draw and world submission remain unverified.
- Refreshed canonical IDA, manual pseudo-C, Zword and [evidence](docs/engine/boundary-coverage/world62.md#world67t-standard-model-materials).

### 2026-12-12 (world67s)

- Implemented six wetness material plans. 308 checks passed. Both mounted reports now run concurrently with staging. Grass draw remains unverified.
- Refreshed canonical IDA, manual pseudo-C, Zword and [evidence](docs/engine/boundary-coverage/world62.md#world67s-model-material-recipients).

### 2026-12-12 (world67r)

- Captured twelve-word materials for two effects. 302 checks passed. Normal startup recorded prop_2lyr_batch 4 and cleared prop_batch 26, then reached job 70.
- Refreshed canonical IDA, named pseudo-C, Zword and [evidence](docs/engine/boundary-coverage/world62.md#world67r-two-layer-material-records).

### 2026-12-12 (world67q)

- Reused linked shader contracts across effects. 301 checks passed. Nine distinct combinations recorded in job 69, no world submission.
- Refreshed canonical IDA, pseudo-C, Zword and [evidence](docs/engine/boundary-coverage/world62.md#world67q-shared-programs-across-effects).

### 2026-12-12 (world67o–p)

- Geometry rows 9 and 11 plus the completed renderer key transfer supplied the dirt pass. All five live bindings were verified. Passed 301 host checks and four staged checks. Census found 327 uncovered entries.
- [Normal startup and two verified IDA batches](docs/engine/boundary-coverage/world62.md#world67o-shared-geometry-and-key-records) include the independent wind record producer.

### 2026-12-12 (world67n)

- Added layered material profiles and corrected scalar use in shader translation. 36 mounted pairs passed, eight wind pairs remain explicitly unserved. Passed 16 shader, 292 host and four staged checks. Census found 327 uncovered entries.
- [Normal boot and verified IDA labels](docs/engine/boundary-coverage/world62.md#world67n-layered-props-at-the-shared-material-bind).

### 2026-12-12 (world67m)

- Carried the streamed view type with its resident lease. Passed 35 resource tests, 289 host checks and four staged checks. Census found 327 uncovered entries.
- Six effect/pass combinations recorded through normal startup. [Evidence and verified names](docs/engine/boundary-coverage/world62.md#world67m-streamed-view-identity-at-the-reader).

### 2026-12-12 (world67l)

- Added layered material views for four primary and cleared pairs, with separate 2D and 2D array descriptor counts. Passed 34 shader checks, 289 host checks and four staged checks. Boundary census counted 327 uncovered entries.
- Refreshed canonical IDA, named pseudo-C and Zword. Normal boot reached 450 intro frames, then job 69 stopped at T32 133Bh. [Evidence](docs/engine/boundary-coverage/world62.md#world67l-layered-prop-materials).

### 2026-12-12 (world67k)

- The proxy draw acquired CS624’s 960,000-byte frame buffer. Normal boot reached 450 intro frames, then recorded prop_batch_lod pass 18. The first unserved material is now prop_batch pass 20 at 002EBB00.
- Passed 284 host and four staged checks. Census counted 327 uncovered entries. Updated canonical IDA, named pseudo-C and Zword. [Evidence](docs/engine/boundary-coverage/world62.md#world67k-shared-extra-geometry-for-proxy-draws).

### 2026-12-12 (world67j)

- Captured both stages at the engine material bind and fixed half interpolation, uniform indices and sampler reflection. Six mounted pairs gained coverage. All 23 shader and 283 host checks passed.
- Refreshed canonical IDA, both named pseudo-C functions and Zword. Four staged checks passed and the boundary census reported 327 uncovered entries. Normal startup reached intro frame 450, then job 69 stopped at A145. [Evidence](docs/engine/boundary-coverage/world62.md#world67j-paired-lod-proxy-materials).

### 2026-12-12 (world67i)

Verified all 279 host checks and four staged checks. Material binding now carries the selected 1D texture to the primary and cleared SLOD mesh programs. Job 69 recorded prop_batch_slod and prop_batch_slod_regiontint after both regiontint_cpv passes. See [world67i](docs/engine/boundary-coverage/world62.md#world67i-prebuilt-proxy-material-at-the-engine-bind) for shader contracts, IDA verification and live evidence.

### 2026-12-12 (world67g–h)

Passed 274 host tests. Verified the aggregate instance array from class-three startup through the cleared mesh draw. World67g exposed the difference between physical capacity and logical bytes. World67h recorded the corrected range and reached the next item. See [measurements and canonical batches](docs/engine/boundary-coverage/world62.md#world67g-class-three-instance-array).

### 2026-12-12 (world67f)

Separated cleared mesh selection from command indexing. Lowered the typed scalar loads in all nine affected material programs. All 46 setup stages pass structural lowering. Verified five IDA sites, refreshed pseudo-C and synchronized Zword. See [world67f](docs/engine/boundary-coverage/world62.md#world67f-cleared-proxy-draws-and-typed-material-loads) for checks and the pass 24 stop.

### 2026-12-12 (world67d–e)

[Five engine inputs](docs/engine/boundary-coverage/world62.md#world67d-opaque-frame-inputs-before-console-binding) resolved. The frame-zero D32 clear reached B257 and job 69 recorded an indirect proxy draw at epoch 1245. Pass 24 has no proven mesh selector. Five resource and 261 host tests passed. 20 canonical entries verified, 25 pseudo-C bodies refreshed and one manual excerpt extended.

### 2026-12-12 (world67c)

PS2489 now uses regular global sampler 66. Canonical verification passed for three sites, 30 shader and 256 host tests passed, and the census reports 327 uncovered entries. Normal startup reached intro frame 450 and pass 18 with shared DA9h. [Five engine inputs remain empty](docs/engine/boundary-coverage/world62.md#world67c-fixed-global-mesh-samplers).

### 2026-12-12 (world67b)

[Packed mesh exports](docs/engine/boundary-coverage/world62.md#world67b-packed-proxy-outputs-and-shared-frame-data) and separate mesh queue and fragment frame inputs passed 25 shader tests, 252 host tests and four staged checks. Offline proxy plans rose from 392 to 404 of 1,324 after the split. Census 327. Boot reached fragment binding 12. Verified four IDA sites and refreshed 001AD5D0 pseudo-C.

### 2026-12-12 (world67a)

[Effect profiles and tessellation](docs/engine/boundary-coverage/world62.md#world67a-effect-profiles-and-tessellation-capture) publishes frozen CPU selectors and implements CS673 setup in Vulkan. Per-block material work remains open. 242 tests and four staged checks passed, census 327. Job 69 stopped at 001AE14C on pass 18 of prop_batch_slod_regiontint_cpv. Verified 22 IDA entries and refreshed four pseudo-C bodies.

### 2026-12-12 (world66z)

[Terrain inputs](docs/engine/boundary-coverage/world62.md#world66z-terrain-item-inputs) now publish live engine spans before packing. 234 focused tests and staged checks passed. Census recorded 327 uncovered entries. Boot confirmed 42 x 128, 1 x 372 and 64 x 4 in job 71 before 00312D45. Verified 25 IDA entries and refreshed 13 named pseudo-C bodies.

### 2026-12-12 (world66y)

[Water prefix](docs/engine/boundary-coverage/world62.md#world66y-main-view-water-prefix) now declares the selected resources and binds rotating graphics row 24 before testing water mode and flags. Active subpasses remain open. 231 focused tests and staged checks passed. Census recorded 327 uncovered entries. Boot stopped at 0091ECC9 with 42 terrain rows. Verified 34 canonical entries and refreshed 43 pseudo-C files including two header-only fallbacks.

### 2026-12-12 (world66x)

Adopted the pre-AGC development rule. The staged test verified the water object, flags and five virtual targets. Reopened 24 IDA sites, refreshed 58 bodies and one header, wrote a partial manual excerpt for 0369E590 and synced Zword revision 11. [Evidence](docs/engine/boundary-coverage/world62.md#world66x-main-view-water-handoff). No runtime change.

### 2026-12-12 (world66w)

The direct material handle resolved to a live TYPE_1D view. Native job 70 recorded 54 private groups again. Six registry tests and 147 host tests passed. Reopened six IDA sites, refreshed named pseudo-C and synchronized Zword. [Evidence](docs/engine/boundary-coverage/world62.md#world66w-material-texture-identity).

### 2026-12-12 (world66v)

Job 70 consumed the new private batch while shared rows stayed GPU-resident. 141 focused tests passed. Reopened 19 IDA annotations, regenerated 50 bodies and synced Zword revision 10. [Evidence](docs/engine/boundary-coverage/world62.md#world66v-private-proxy-arguments).

### 2026-12-12 (world66u)

[Higher model handoff](docs/engine/boundary-coverage/world62.md#world66u-model-pass-handoff) passed 126 Rust and six installer tests, staged checks and the previous 003016EF failure. 24 names were verified and four pseudo-C bodies refreshed. The first refusal is a private argument block with flags 4 and segment zero.

### 2026-12-12 (world66t)

[Keyed cascade depth](docs/engine/boundary-coverage/world62.md#world66t-keyed-cascade-depth) selected the second 1024 by 4096 D16 bank. The normal boot recorded the wetness draw and three more model effects. The count-range path then reached 00301320 through 003127CB and read address 8. Verified 97 tests, 22 IDA sites, 13 named pseudo-C bodies and the Zword mirror.

### 2026-12-12 (world66r–s)

[Exposure and particle grid](docs/engine/boundary-coverage/world62.md#world66r-inline-grid-ownership) ownership was verified in two normal boots. Ten named sites passed IDA reopen. The second build passed 94 tests including the mounted init/full FXDB join. [Job 70](docs/engine/boundary-coverage/world62.md#world66s-particle-grid-and-cascade-selection) acquired A153, A100 and A145, then stopped at B261. The scene selected a wrapper with flags 01A7h. Its inline token was empty.

### 2026-12-12 (world66p–q)

[Sampler state](docs/engine/boundary-coverage/world62.md#world66p-model-sampler-state-and-common-textures) passed pipeline creation. The draw acquired both common texture views. [All 11 empty fields](docs/engine/boundary-coverage/world62.md#world66q-shared-model-inputs) were joined to the mounted catalogs. Verified 51 IDA sites across the two batches. Job 70 selected the current exposure grid and stopped at its inline view.

### 2026-12-12 (world66o)

[Camera publication](docs/engine/boundary-coverage/world62.md#world66o-camera-semantic-publication) restored the auxiliary ID word consumed by reset and camera update. Job 65 bound K on the zero-mask path. Job 70 advanced to mesh pipeline creation.

### 2026-12-12 (world66m–n)

[Material view diagnostics](docs/engine/boundary-coverage/world62.md#world66m-wetness-view-identities) confirmed four streamed BC1 views and one 1D RGBA8 view. [The frame-row reader](docs/engine/boundary-coverage/world62.md#world66n-mesh-frame-address-row) resolved F75 from row zero. Verified nineteen IDA sites, nine named pseudo-C bodies and Zword revision 6.

### 2026-12-12 (world66l)

[Wetness material binding](docs/engine/boundary-coverage/world62.md#world66l-wetness-material-analysis) passed the previous scalar stop. Both generated shaders passed Vulkan validation. Verified nine new canonical instruction sites and extended the named manual 0009B250 pseudo-C. The draw remains unverified.

### 2026-12-12 (world66k)

[Model list addressing](docs/engine/boundary-coverage/world62.md#world66k-model-list-addressing) now handles VS2715 and related schedules. The wider mounted census planned 300 pass-zero graphics candidates. The normal boot recorded VS2715 and stopped at the next material's USER[11] binding.

### 2026-12-12 (world66j)

[Variable-size job 65 depth pyramid](docs/engine/boundary-coverage/world62.md#world66j-depth-pyramid-dimensions) recorded CS329, CS311 and CS309 at 1440p. Job 70 recorded CS656 and indirect mesh draws for terrain_lod_grass_wetness and four more effects. VS2715 reverses the order of the two operands in its list address add. Updated four canonical sites and regenerated BuildSceneDepthPyramid.

### 2026-12-12 (world66i)

[Two world66h boots](docs/engine/boundary-coverage/world62.md#world66i-model-visibility) passed the inline material fault. The model probe identified terrain_lod_grass_wetness, seven meshlets and the aggregate list branch. Added signed scalar extraction, single-list shader lowering, a mounted census and a Vulkan forward culling path. Refreshed 31 IDA sites, the text export, query pool and named pseudo-C.

### 2026-12-12 (Zword tooling)

[Zword 0.2.1](docs/howto/zword.md) is the default static analysis tool. [Project skill](.agents/skills/skylinevice-zword/SKILL.md) and [Scarlett replay](docs/history/producer-evidence.md#replay-an-index-lookup-with-zword) added. Verified 15,962 mirrored names, pinned MCP paging, diagnostics, ELF source bytes at 0031CB90, and named pseudo-C for 0031CB40, 0009B250 and 00920E20. All three analyses are partial. The paused world66h boot handoff is unchanged.

### 2026-12-12 (world66h)

[Model pass handoff](docs/engine/boundary-coverage/world62.md#world66h-model-pass-handoff) passed 537 host tests, 18 shader tests and staged checks for all three hooks. The mounted census planned 311 passes. Verified 13 additional canonical sites, refreshed all eight IDA query slots and extended manual pseudo-C. The game has not booted on this batch.

### 2026-12-12 (world66g)

[Normal startup](docs/engine/boundary-coverage/world62.md#world66g-proxy-mesh-family) recorded the 0-1829 mesh draw. 521 host and 17 shader tests passed. IDA verified 14 names and refreshed eight slots.

### 2026-12-12 (world66f)

[Normal startup](docs/engine/boundary-coverage/world62.md#world66f-structured-view-stride) passed resource-backed stride handling. All 518 host, 54 primitive and 3 explicit Vulkan tests passed. The next shader is 0-1829.

### 2026-12-12 (world66e)

[Normal startup](docs/engine/boundary-coverage/world62.md#world66e-shared-mesh-program) recorded six distinct proxy effects. An A[733] stride was unavailable on a later row. All 518 host tests passed.

### 2026-12-12 (world66d)

[Normal startup](docs/engine/boundary-coverage/world62.md#world66d-cleared-mesh-recording) recorded both proxy paths, including a zero selector after the CPU clear. All 517 host tests passed. Reopened IDA verified eight sites.

### 2026-12-12 (world66c)

[Normal startup](docs/engine/boundary-coverage/world62.md#world66c-primary-mesh-recording) recorded the primary 0-2262 draw. The depth-stencil aspect now survives view lookup. All 516 host and 98 texture and keyed tests passed. Submission remains unverified.

### 2026-12-12 (world66b)

[Normal startup](docs/engine/boundary-coverage/world62.md#world66b-keyed-scene-attachments) passed keyed attachment lookup and reached pipeline creation. All 516 host and 26 keyed tests passed. IDA verified 13 sites and refreshed two bodies.

### 2026-12-12 (world66a)

[Normal startup](docs/engine/boundary-coverage/world62.md#world66a-primary-proxy-attachments) converted 1,265 proxy rows and passed the former console fault. Attachment lookup rejected the first colour target. Reopened IDA verified 22 annotations and refreshed three pseudo-C bodies.

### 2026-12-12 (world65y)

[Normal startup](docs/engine/boundary-coverage/world62.md#world65y-meshlet-finalization) recorded 960 depth draws, both flushes and 1,268 finalized rows. All 506 focused host and 17 shader tests passed. Reopened IDA verified 10 annotations and refreshed two bodies.

### 2026-12-12 (world65x)

[Normal startup](docs/engine/boundary-coverage/world62.md#world65x-meshlet-reservation) reached the CS665 device feature check with 2,983 storage descriptors. All 505 focused tests passed. Reopened IDA verified 24 annotations and regenerated six pseudo-C bodies.

### 2026-12-12 (world65w)

[Two normal boots](docs/engine/boundary-coverage/world62.md#world65v-and-world65w-first-capacity-flush) recorded all seven stages in different orders. The second linked the LOD writer to its consumer and exposed two populated meshlet slots. All 474 focused host tests passed.

### 2026-12-12 (world65u)

[The cold bank and ordered dispatches](docs/engine/boundary-coverage/world62.md#world65u-ordered-culling) reached the same live root. All 470 focused tests passed. The game recorded 1216 workgroups before CS629.

### 2026-12-12 (world65t)

[Two normal boots](docs/engine/boundary-coverage/world62.md#world65s-phase-35-order) showed different culling orders. CS619 recorded 720 groups in world65s. In world65t the new shared preparation retained both billboard passes without dispatching past CS624. All 453 focused tests passed.

### 2026-12-12 (world65r)

[The fourth job 62 close](docs/engine/boundary-coverage/world62.md#world65r-billboard-record-publication) reached the stock continuation with all 44 bytes. This boot selected CS624 before CS619. Both dispatches remained pending.

### 2026-12-12 (world65q)

[Both mask restores](docs/engine/boundary-coverage/world62.md#world65q-mask-fix-and-cs624) passed staged native and live-context tests. The boot did not exercise the intermittent branch. CS624 acquired two geometry ranges and the billboard output. 450 focused host tests passed.

### 2026-12-12 (world65p)

[The intermittent mask](docs/engine/boundary-coverage/world62.md#world65p-mask-restore) recorded a rectangle and reached mode 4 before the inline restore read address 1221E. CS624 preparation was not reached. 449 host and 73 primitive tests passed.

### 2026-12-12 (world65o)

[Job 83](docs/engine/boundary-coverage/world62.md#world65o-first-instance-culling-dispatch) used the same frame and work object as job 65. CS619 sampled both whole views and recorded segment zero. IDA and three pseudo-C bodies refreshed. 443 host and 73 primitive tests passed.

### 2026-12-12 (world65n)

[Job 65](docs/engine/boundary-coverage/world62.md#world65n-depth-pyramid) recorded CS329, CS311 and CS308 on the depth recording. The same nine-level image reached job 83. 439 focused host tests and 73 primitive tests passed.

### 2026-12-12 (world65m)

[The streamed image](docs/engine/boundary-coverage/world62.md#world65m-complete-depth-recording) now samples its uploaded mip suffix. All 960 draws reached the primary command buffer. 433 focused host tests and 73 primitive tests passed.

### 2026-12-12 (world65k–l)

[The three material packets](docs/engine/boundary-coverage/world62.md#world65k-complete-material-inputs) now supply all 18 bindings each. The combined plan covers 18,650 groups. The image tracker stopped recording before rendering began. 433 focused host tests and 23 reader tests passed.

### 2026-12-12 (world65j)

[Depth texture binding](docs/engine/boundary-coverage/world62.md#world65j-weathering-image-and-material-heap-lookup) resolved the weathering image for all three material draws. Two other texture records and the first T32 indices 24A3h and 3C8Dh lacked owners in the initial lookup. The staged build and 425 focused tests passed.

### 2026-12-12 (world65g–i)

[Material depth](docs/engine/boundary-coverage/world62.md#world65g-material-records-and-camera-rows) gained the direct material record, frame constants, rotating root and samplers. The full FXDB mount now sends 10,661 descriptions through the title CPU interner and native packer. All 32 explicit IDs were observed. Slot 67 resolved alongside 64 and 66. The same proxy write still faults.

### 2026-12-12 (world65d–f)

[Depth recording](docs/engine/boundary-coverage/world62.md#world65f-native-mesh-command-recording) — matched worker scissor and camera viewport, created 21 mesh pipelines and recorded 957 draws with 1,896 unique root reads. No matching queue receipt before the crash. 405 focused host and 30 reader tests passed.

### 2026-12-12 (world65b–c)

[Depth draw inputs](docs/engine/boundary-coverage/world62.md#world65b-direct-selector-and-storage-bindings) — all 12 stages resolved selector word 10. Normal startup prepared 957 four-buffer plans and matched depth attachment 5. All 960 packets inherited a scissor with no batch toggle. 394 tests passed.

### 2026-12-12 (world65a)

[World65a](docs/engine/boundary-coverage/world62.md#world65a-per-object-camera-transforms) uploaded per-proxy transform pairs beside the material records. All 960 packets retained their transform. 366 tests passed and the independent AVX2/FMA check matched all 2,097,152 components.

### 2026-12-12 (world64z)

[World64z](docs/engine/boundary-coverage/world62.md#world64z-meshlet-slot-linkage) matched table A slot 614 across 22 program/pass pairs. 956 ordinary passes shared four storage inputs. Three stage 5136 passes still require descriptor-bank work. 361 focused tests passed.

### 2026-12-12 (world64y–yr)

[World64yr](docs/engine/boundary-coverage/world62.md#world64y-mounted-depth-programs-and-stencil-wrap) passed the earlier watchdog on unchanged retry. All placed meshlet leases resolved. The GPU mask test verified stencil wrap and colour at two alpha values. 360 focused tests passed.

### 2026-12-12 (world64w–x)

[World64w](docs/engine/boundary-coverage/world62.md#world64w-output-geometry-and-meshlet-views) retained 960 passes. All vertices resolved but every meshlet lookup used the wrong registry. Row 1472 was still empty before 063EF15D.
[World64x](docs/engine/boundary-coverage/world62.md#world64x-placed-meshlets-and-the-transition-mask) switched to the placement owner. A separate mask draw stopped on opcode 7 after the rectangle returned. 349 and 351 focused tests passed respectively.

### 2026-12-12 (world64v)

[Texture index storage](docs/engine/boundary-coverage/world62.md#world64v-material-texture-index-storage) — identified 0854A0C0, verified stage 0-5136 and captured the trailing record by value. Normal startup prepared all three binding 7 inputs from leased Vulkan storage ranges. No draw consumer yet.
All nine staged suites and 336 focused tests passed. The proxy write still ends startup before gameplay.

### 2026-12-12 (world64s)

[Prebuilt material inputs](docs/engine/boundary-coverage/world62.md#world64s-prebuilt-scalar-and-setup-continuation) — 960 technique hits, 68 misses, 957 validated plans covering 2,875 operations. Three remained blocked. Stage 0-5136 uses USER[11] as a byte offset into storage binding 7.
All nine staged suites and 330 focused tests passed, including the mounted scalar regression. The same proxy write ended normal startup. Gameplay remains unverified.

### 2026-12-12 (world64q through world64r)

[Profile and material selection](docs/engine/boundary-coverage/world62.md#world64q-profile-selection) — all 1,028 candidates lacked load-time keys. Restored four device registrations, serialized the original registrar and captured immutable keys per mounted effect.
World64r selected profile 114 and exposed scalar ID 1 on all 957 hits. Three setup misses returned mode zero. Nine staged suites and 309 focused tests passed. No world depth submission yet.

### 2026-12-12 (world64o through world64p)

[Depth camera and clipping](docs/engine/boundary-coverage/world62.md#world64o-job-65-camera-scope) — separated the list and pyramid gates, scoped the lane camera and published T/P. Per-proxy planes replaced stale output. The AVX2 oracle matched 1,048,576 coefficients.
Normal startup selected 1,025 mode 0 and three mode 4 candidates. No depth draw issued. Job 83 and the faulting proxy shared the same untouched output. Eight staged suites and 271 focused tests passed.

### 2026-12-12 (world64h through world64n)

[Depth selection and mask submission](docs/engine/boundary-coverage/world62.md#world64h-normal-startup) — mapped transform pairs, compound draws, material masks and bounds. The plane owner is absent before job 65 camera setup. Corrected the selector 3 prefix site in canonical IDA.
World64k confirmed the retained mask depth read, then hit C3 D5 at 009211CD. Added a Vulkan rectangle path at 01A1F2CD. Three following boots reached 063EF15D without exercising the intermittent rectangle. Eight staged suites and 207 focused tests passed.
A scan of 51 saved transition frames found no prior turquoise gradient. The first handoff has a matched pre-fix mesh and VS54 regression test.

### 2026-12-12 (world64f and world64g)

[Depth lists and Scaleform mask](docs/engine/boundary-coverage/world62.md#job-65-list-selection-before-the-depth-pyramid) — world64f stopped at 02588AD5. Added retained depth reads and the shared mode setter. All 134 focused tests and seven staged suites passed. World64g reached 063EF15D without invoking the mask. IDA verified 30 sites and 27 pseudo-C bodies regenerated.

### 2026-12-12 (world64d and world64e)

[Depth pyramid](docs/engine/boundary-coverage/world62.md#depth-pyramid-jobs-and-mounted-passes) — Jobs 65 and 66 resolve CS329 and CS316 respectively, then CS311 and CS308. These are candidate plans only. Both normal boots stopped at 063EF15D. All 72 focused tests passed. Canonical IDA verified 29 entries. The oversized 0369E590 pseudo-C body remains unavailable.

### 2026-12-12 (world64b and world64c)

[Culling projection and sampled descriptors](docs/engine/boundary-coverage/world62.md#culling-projection-and-sampled-descriptors) — two boots matched all three camera projections against independent enqueue snapshots. The last run verified two CPU depth uploads and a clear on the companion. All 69 culling tests, four resource tests and five staged suites passed. Canonical IDA verified 19 sites. The pseudo-C refresh produced 75 bodies and retained two pre-existing header-only results.

### 2026-12-12 (world63z and world64a)

[CS619 inputs](docs/engine/boundary-coverage/world62.md#depth-parameters-and-projection) — the mounted effect linked camera projection and depth parameters. A normal boot found no stock depth record in 621 enqueues. The next boot verified native uploads against independent probes. All 65 culling tests and five staged suites passed. IDA verified 15 sites and regenerated 23 pseudo-C bodies.

### 2026-12-12 (world63y)

[Zero-capacity culling](docs/engine/ps5-instance-culling-contract.md#zero-work-record-capacity) — the mounted control-flow walk proved the simple path bypasses all 92 work stores across four programs. CS621 GPU readback matched with and without binding 6 on simple data. The normal boot verified 1,685 simple triples in phase 22. All 62 culling tests and five staged suites passed.

### 2026-12-12 (world63w and world63x)

Two normal boots verified [native work-list offsets and read-only sections](docs/engine/boundary-coverage/world62.md#read-only-culling-upload). Mounted CS621 GPU readback corrected the counter and selection mapping. The latest build passed 60 culling tests and five staged suites. Both canonical IDA batches reopened and the affected pseudo-C body regenerated after each batch.

### 2026-12-12 (world63t through world63v)

[Culling item storage](docs/engine/boundary-coverage/world62.md#culling-item-storage) — three normal boots verified masks, item constants, repeated rows, lane output extents and the combined copy range. All seven mounted programs passed Vulkan pipeline creation offscreen. The latest build passed 46 focused tests and five staged suites. IDA verified 18 sites and refreshed the named producer body.

### 2026-12-12 (world63r and world63s)

[Phase image capture](docs/engine/boundary-coverage/world62.md#phase-image-capture) — two normal boots exposed and verified the companion wrapper correction. All 32 culling tests, the validated Vulkan lease fixture, the Scaleform triangle regression and five staged suites passed. Canonical IDA verified 17 sites and six pseudo-C bodies regenerated.

### 2026-12-12 (world63p and world63q)

[Mesh lists and phase inputs](docs/engine/boundary-coverage/world62.md#mesh-lists-and-phase-inputs) — two normal boots identified the placed mesh owner and verified the corrected leases. All 29 culling tests and two view-range tests passed. Canonical IDA verified 38 sites and nine full pseudo-C bodies regenerated.

### 2026-12-12 (world63n and world63o)

[Instance sources](docs/engine/boundary-coverage/world62.md#instance-source-acquisition) — two normal boots verified direct array uploads and structured allocation leases. Phase 35 published 1,615 native records across eight segments. All 24 focused tests passed. Canonical IDA verified 35 sites.

### 2026-12-12 (world63m)

[Native culling work list](docs/engine/boundary-coverage/world62.md#native-culling-work-list) — the normal boot verified fresh groups and published index buffers in phases 35, 21 and 22. Capacity split phase 35 once. All 21 focused tests passed. Canonical IDA verified 17 sites and three full pseudo-C bodies.

### 2026-12-12 (world63i through world63k)

[Scheduled culling](docs/engine/ps5-instance-culling-contract.md) now publishes frame-owned buffers and records pass 10 setup and pass 11 clear. Correcting the declaration lookup resolved all 1,609 phase 35 items on the second normal boot. All 15 focused tests passed. Two IDA batches verified 37 sites and regenerated 14 full pseudo-C bodies.

### 2026-12-12 (world63f through world63h)

The [scheduled culling trace](docs/engine/boundary-coverage/world62.md#scheduled-proxy-culling) matched phase 35 to the failing draw. The shader transformer now preserves the nested list lookup in 0-2262 with explicit typed reflection. The RTX 5080 ran stage 5-671 separately with synthetic buffers. Normal startup still skips 024A0070 and reaches the console shader setter.

### 2026-12-12 (world63e and world63er)

The material binder now checks publication success independently of the release pointer. Two normal boots reached the [proxy mesh list](docs/engine/boundary-coverage/world62.md) and stopped before the indirect draw. The repeat captured the primary list and argument table. IDA verification covered 14 sites and four pseudo-C bodies were refreshed.

### 2026-12-12 (world63b through world63d)

[Proxy rendering](docs/engine/boundary-coverage/world62.md) reached the four-byte array join and both bitset alternatives across normal boots. Stage 0-2262 has no consumer for graphics dword 11. Skipping that inactive write exposed a mismatch between the constant publisher's zero release pointer and the material binder's success test.

### 2026-12-12 (world62z and world63a)

The bridge TCB lookup matched the guest context through the six-target comparison. [Proxy array binding](docs/engine/boundary-coverage/world62.md) reached the two 64-byte dirty updates with 27 records. The nested draw helper still wrote a four-byte array count through an absent console descriptor.

### 2026-12-12 (world62yr)

The same PE passed the mask lookup and reached 00937F2E and 00937FB5. [Scene target setup](docs/engine/boundary-coverage/world62.md) read a null render context from Kyty guest TLS while the native job installed its state in PE TLS.

### 2026-12-12 (world62w through world62y)

[World rendering](docs/engine/boundary-coverage/world62.md) — CS2868 received stride eight at push dword four. CS2867 recorded an indirect dispatch on the same primary. The VFX visibility buffer declaration returned on the compute lane. The next fault was the billboard phase C0 slot 1F7h. The staged bind passed the null and live branch checks. The first verification boot hit the earlier mask depth read.

### 2026-12-12 (world62m through world62vr2)

[Job 62 and Scaleform](docs/engine/boundary-coverage/world62.md) — VS54 now reads the fill and edge factor in the original shader order. The new GPU test reproduced the turquoise gradient before the fix. All 13 draw tests passed after correction and both normal window transitions sampled cleanly.
The title recorded the particle clear, returned from the rotating upload and passed the shared view bind. World62vr2 verified all six mounted IDs at the constructor and resolved slot 587. A missing typed stride still prevented dispatch.

### 2026-12-12 (world62k through world62lr)

The recipe owner now reads six formats from live scene attachments. Two normal startup runs recorded VS151 and PS302–307 on the active Vulkan primary. Stock reached 06F6B996 with readiness 01010101h. GPU execution and consumption remain unverified. The next fault is a null primary read before the particle append clear. See [evidence and receipts](docs/engine/boundary-coverage/world62.md#world62l-and-world62lr).

### 2026-12-12 (world62j and probe-free repeat)
- Both normal boots recorded 128, 150 and 320-row hair key uploads. The first lookup then read through a null graphics context. The repeat confirmed the original PC 06F6A442 and address 12200h.
- [Boot evidence, remaining work and IDA receipts](docs/engine/boundary-coverage/world62.md#hair-key-bank-uploads).

### 2026-12-12 (world62i and repeat)
- The first run failed during Scaleform mask submission. The same build then reached the populated frame-record declaration and returned at 06F6A026 before stopping in the hair upload guard.
- [Boot evidence and IDA receipts](docs/engine/boundary-coverage/world62.md#frame-record-ordering).

### 2026-12-12 (world62h)
- Normal Kyty startup recorded generation 4453 and cleared the key trigger. The frame-record declaration guard then stopped on a native shell.
- [Boot evidence and IDA receipts](docs/engine/boundary-coverage/world62.md#native-key-submission).

### 2026-12-12 (world62g)
- Normal Kyty startup recorded one Format1c barrier and cleared the table dirty byte. The key buffer matched 256 × 36 bytes, but 06F6C45C wrote through a null context before the transfer.
- [Boot evidence and IDA receipts](docs/engine/boundary-coverage/world62.md#deferred-access-and-key-transfer).

### 2026-12-12 (world62f)
- Normal Kyty startup published ColorPicker semantic 0254 through the persistent thread block with a null primary. Both returns fired. The next stop was the deferred child +7FE8 guard before the table upload.
- [Boot evidence, resource ordering and IDA receipts](docs/engine/boundary-coverage/world62.md#colorpicker-and-the-return-to-job-62).

### 2026-12-12 (world62d-e)
- Restored scene view and backing fields. The stock packer now selects a two-lane record and writes 128 bytes before returning. The next stop is ColorPicker.
- [Boot evidence and IDA receipts](docs/engine/boundary-coverage/world62.md). The census guides verification after each integrated fix.

### 2026-12-12 (world62a-c)
- Normal Kyty startup passed the old rotating buffer trap. The next fault was the first pending store in the frame index upload.
- Staged null-context handling, compact source header reads and subsurface record upload. [Evidence, open calls and IDA receipts](docs/engine/boundary-coverage/world62.md).

### 2026-12-11 (r440-r452)
- Re-enabled jobs 62 and 64 with native copy and camera paths. r452a stopped inside job 62 before their pairing could be validated.
- Kyty HLE import tracer (`tools/kyty/trace/svtrace_hle.py`, Kyty `src/trace`) used for the diagnosis; cdb snapshots retired for stalls.
- Batch 2 includes partial work on compute scopes, constants, slot references, hair/decal and Scaleform masks. See [review findings](docs/engine/boundary-coverage/batch2-open-findings.md) for what remains.
- Contracts: [null-ctx constants/release](docs/engine/boundary-coverage/contracts/null-ctx-constants-and-release.md), [hair 025FE830 + Scaleform mask](docs/engine/boundary-coverage/contracts/hair-025FE830-and-scaleform-mask-gaps.md).

### 2026-12-08 (r205 and later)
- Cut rework decided; phase 1 merged: `025D58D0` grid buffer, `0135DB40`/`014CCAA0` buffer views, `0386A690`/`01BC6540`/`0386BC10` keyed targets, `01BCBCD0` family texture admit by engine arguments for every caller. Census: 4276 patched sites before the rework. [Design](docs/design/renderer-cut-rework.md).
- Docs restructured into `docs/design`, `docs/howto`, `docs/engine`, `docs/history`; index in [docs/README.md](docs/README.md).

### 2026-12-08 (r188, integ/r77)
- Boot r188: landing screen, intro movie with audio, loading screen drawn natively. Then the title loads world content: streamed textures (native owner `0133FEE0`, resident mips only, tile modes 0/5/9 checked against a Kyty tiler oracle), first world model, fragments and particle assets (1141 native textures in one asset), about 140 shader effects.
- Changes of the day: legacy descriptor pools created natively at the device stage; most state-shape guards removed ("Let the game's code run"); render-buffer index `0E6B6FEC` honoured; frame cursor adoption; Timeline scheduler and the queued Scaleform route (`00507400` -> `00512B40`) run; engine sampler state used as published; effect name pointer at `+0xD08`; pipeline warm-up primitives (`08541150`, `025280D0`, `025242C0`) return empty for native effects.
- Stop: row-180 u16 lanes (see status).

### 2026-12-08 (r152): stock streaming allocator over a native libSceAmpr provider
- Native streaming owner, AppApr bank, scratch admission and the header/payload/TXD/FXDB read lanes retired. The title's AMPR stage `08544375..085443CE`, buddy allocator, AppApr bank `06F65748` and every streamed read run as stock title code.
- The title's 23 libSceAmpr / libkernel APR PLT entries go to `sv_stream_bridge::ampr_provider` (one reserved `0x617000000` window, commit/decommit residency, APR reads on a bounded IOCP). Traps `002EDA8A`, `002EDB0A`, `0219A830`, `08AE8BC0` gone.
- [AMPR memory](docs/engine/ps5-ampr-memory.md#native-ampr-provider-r152); `target/wk-r152-stockstream/handoff.md`.

### 2026-12-07 (r77g, Kyty base switch landed)
- Normal boot r77g with the 1.002 package (eboot equals ELF `8864ed04...` apart from the SELF magic): startup group drained, lifecycle stage 3 published, row 252 placed the first post-group transient slot natively (493 resources, 1357 views, 10 aliased). Sampler table `[0E3BECD0]` became a native registry.
- Stop then: regular frame begin refused because the title epoch (390) skipped past the last native receipt (387) (`startup_output.rs:2231`); worker `r77/frameseq` owned it.
- KytyPS5 vendored at `third_party/KytyPS5`; AnyPS5 is no longer the executing base.
