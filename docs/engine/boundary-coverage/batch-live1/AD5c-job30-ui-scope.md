# Brief AD5c: job-30 UI scope through the alternate-output pattern (shared attachment owner + UI scope state)

Answers AD5b's stop (w/AD5b-jobui merged into integ/live1 `f46e841ca`): the ordered-UI scope owners (`skylinevice_begin_ordered_ui_context` 00512C2A, content gate, `ordered_ui_target` in `submit_indexed`) require `first_frame.regular_ui` / `regular_pass`, so `DrawOrderedUiRecordBanks(0)` from job 30 would trap; and two access trackers (RegularTarget access records vs the reader image tracker) would see attachments 3/5/7.

## Director diagnosis

The repo already opens a UI scope outside the regular callback: the alternate-output callback `05308C40` (r436, `ui/startup_alternate_output.rs`). In transient mode 1 its offscreen selection is exactly job 30's in-game case, the published scene colour `[0BF1A5C0]` (scene attachment 7) with the scene depth:
- `attachments()` binds through the shared attachment owner `record_regular_attachments_with_clear(image, color, depth, clear)` (RegularTarget tracking, the same tracker the regular pass uses: no second tracker),
- then opens the scope: `frame.regular_snapshot = Some(viewport)`, `frame.regular_ui = Some(RegularUiState::alternate_output(pass.frame, output))`, `startup_ui_context::alternate_output_bind(image, color, depth)`,
- and `end_of_pass()` performs the title-visible CPU stores of the close.

Job 30 is the same shape: step 4 selects colour `[0BF1A5C0]` (ordered-UI source) + depth (`[0BF1A5C8]` attachment 3, or `[0BF1A428]` attachment 5), then steps 5..8 draw ordered UI (fade, QR, `DrawOrderedUiRecordBanks(0)`, fade) into it.

## Change (worktree `G:/sv-wt/AD5c-jobscope`, branch `w/AD5c-jobscope` from `integ/live1`)

1. Job 30 (`post/native_post/job30.rs` / `job30_ui.rs`), after the step-4 selection with an ordered-UI source: bind the selected colour/depth records through the shared attachment owner (the `record_regular_attachments` family; **no clear** unless stock job 30 clears: transcribe `02DA5302..02DA548B` from the ELF, `SelectRenderPhaseColorTargets` / `DepthTarget` / `PrepareSelectedRenderTargets` decide) and open the UI scope like `alternate_output` (a `RegularUiState::job30(frame, output)` constructor next to `alternate_output`, plus the `startup_ui_context` bind for job 30). Close it at the job's end in stock order (`02DA7907..02DA7A5E`: PopRendererStateStack etc.; restore `regular_ui` / `regular_snapshot` / attachment state so the later regular callback of the same frame starts as today). A drop guard closes on early returns.
2. With the scope open, run `DrawOrderedUiRecordBanks(0)` (018E4600) stock: its Scaleform draws reach the existing HAL owner and `ordered_ui_target` through the normal regular-UI state; drop the "omitted by name" for it.
3. Fade: use the regular `record_fade` route inside the open scope; remove AD5b's separate `record_job30_fade` path and its reader-tracker barriers (one tracker per image).
4. If `WORKER_CONTEXT.first_frame` is not the job thread's (job 30 runs on another thread than the regular callback), stop and report with the thread facts: do not add a cross-thread copy.

Rules: `docs/engine/boundary-coverage/WORKER-COMMON.md` (CARGO_TARGET_DIR=G:/sv-target-workers, cargo check only, commit named files only); Vulkan per `.Vulkan-Encyclopedia`; touch `crates/*/src/lib.rs` before checking.

Verify (director): `cargo test --release -p skylinevice-arena-host --lib -- native_post::job30 native_post::job30_ui sf_default_target startup_ui_composite startup_alternate_output startup_regular_ui`; boot: job-30 Scaleform draws recorded into attachment 7, no `ordered UI output is unprepared`.
