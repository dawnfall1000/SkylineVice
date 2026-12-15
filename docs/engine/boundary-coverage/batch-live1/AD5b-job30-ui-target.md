# Brief AD5b: job-30 UI target = scene attachments 7/3 (engine records), native fade and Scaleform draws into it

Answers AD5's stop (w/AD5-jobui merged into integ/live1 `3ed597522`): "no engine view record exists for the primary output" and "the menu-path fade/Scaleform owners record only into the regular callback's UI pass".

## Director diagnosis

In game job 30 does not target the primary output for UI. Live boots (live1v..live2a) log `job 30 view 30: step 4 selects OutputSelection { color: OrderedUiSource, depth: OptionalDisplayDepth, color_cell: 0x10055d1160, ordered_ui_source: true }`.
- `v509 = [0BF1A5C0] g_orderedUiSourceCell5C0` = `g_retailSceneOutputExtentColorAttachment`, **scene attachment 7** (colour): an engine view record made by the stock keyed factory `0386A690` and adopted natively by `skylinevice_adopt_scene_attachment` (`startup_output.rs` ~2780, `SCENE_ATTACHMENTS[7]`, Option-1 design: record over a native image).
- `OptionalDisplayDepth = [0BF1A5C8] g_retailSceneOptionalDisplayDepth`, published at `042384A9` by the keyedtarget return `042384A5` = **scene attachment 3** (depth), adopted into `SCENE_ATTACHMENTS[3]`. The other depth arm `TemporalInput08 = [0BF1A428]` is the keyed-target depth record (adopted by the keyedtarget owner).
- The same cells feed the menu-path regular callback (`0113CAF2`, `0113CE94`, `0113CA7F`, `0113CEA8` in `RenderRetailRegularCallback`), so the regular UI pass already draws into these records' native images.

So the job-30 Scaleform target has real engine records; no new record or factory is needed. The ordered UI is drawn into attachment 7 and later composited into the selected output (range 183 / `02F5F0C0`, wave 2).

## Change (worktree `G:/sv-wt/AD5b-jobui`, branch `w/AD5b-jobui` from `integ/live1`)

1. `post/native_post/job30_ui.rs`: `JOB30_UI_TARGET.records = Some((colour record = source_cell / destination cell of the selection, depth record = the depth arm's cell value))`, accepted only when each record resolves to a native image: colour via `SCENE_ATTACHMENTS` (index 7) by record identity, depth via `SCENE_ATTACHMENTS[3]` or the keyed-target registry for `0BF1A428`; otherwise refuse by name with the cell, record and the missing owner. Stock `0050E700` then builds the RenderTarget from them (existing cut in `ui/startup_sf_default_target.rs`; its holder retains/releases the records).
2. A job-30 target path in the two draw owners (keep the regular path byte-identical):
   - Fade: `record_fade` in `ui/startup_ui_composite.rs` (`RetailFadeDraw 08C10070`).
   - Scaleform: `ui/startup_sf_hal_draw.rs` (`record` / `ordinary_targets`).
   When `job30_ui::current_target()` is set, record with `native_mainview::services::with_job_recording` into the job-30 frame recording, attachments = the native views of the resolved colour/depth records (attachment views, `sampled` vs `attachment` split as in keyedtarget), formats/extent from those images; same programs, pipelines and state as the regular path; barriers through the existing `startup_reader_chokes` image tracker.
3. Fade gate (AD5 finding): `sub_5251F00(0)` draws too; both fade calls draw when the decoded gate holds.
4. Step 8 order stays stock (fade(0), QR, once-byte, `DrawOrderedUiRecordBanks(0)`, fade(1)); `DrawOrderedUiRecordBanks(0)` runs stock CPU with the override active so its Scaleform draws reach the job-30 path.

Rules: `docs/engine/boundary-coverage/WORKER-COMMON.md` (CARGO_TARGET_DIR=G:/sv-target-workers, cargo check only, commit named files only); Vulkan per `.Vulkan-Encyclopedia`. Touch `crates/*/src/lib.rs` before checking.

Verify (director): `cargo test --release -p skylinevice-arena-host --lib -- native_post::job30 native_post::job30_ui sf_default_target startup_ui_composite startup_sf_hal_draw`; boot: `job 30` Scaleform draw count > 0 into attachment 7, no `0050E3BE` null-context log.
