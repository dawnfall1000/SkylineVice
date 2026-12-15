# Brief AG: one access tracker for the regular / scene attachment images

## Evidence

Boot live2o: `job 30 ordered ui scope refused: ... job-30 colour 0x10055c6050: reader tracker TRANSFER_DST_OPTIMAL and regular record SHADER_READ_ONLY_OPTIMAL disagree and the order of their last writers is unknown (last job-30 hand-off None, ...)`.

The same VkImage (scene attachment 7, also attachments 3/5 and the regular targets) is tracked twice:
- `sv-frame/src/startup_regular_targets.rs` `RegularTarget`: its own access record (`previous_access` 181, `commit_access` 219 at regular submission, AD5d's `hand_off_access` 230), used by the regular pass barriers;
- the reader image tracker in `sv-prim/src/startup_reader_chokes.rs` (`images: HashMap<(image base, VkImage), ImageTracker>`), used by every job path (job 65, job 30 scope, first-init clears, the post chain).

Each records only its own users, so each is stale whenever the other wrote last (here: the first-init clear went through the reader tracker, the regular pass's sampled read through the RegularTarget record). AD5d's reconcile has to refuse because neither knows the order.

## Change (worktree `G:/sv-wt/AG-tracker`, branch `w/AG-tracker` from `integ/live1`)

Make the reader image tracker the single source of truth for these images:
1. `RegularTarget::previous_access` / `commit_access` / `hand_off_access` become views onto the reader tracker entry of `(image base, VkImage)` for the target (whole-image state via the existing `tracked_whole_access` / plan / commit API in `startup_reader_chokes`), recorded at the same points where the regular pass records its barriers today (record time, not submission time: barriers are planned in recording order on one queue, so the tracker's recording-order state is the correct predecessor).
2. Delete the separate RegularTarget access record and AD5d's hand-off / reconcile in `abi/startup_job30_ui_scope.rs` (open plans barriers from the reader tracker only; close writes nothing extra).
3. Keep every regular-path barrier the same where the two trackers agreed (tests: existing `startup_regular_targets`, `startup_regular_pass`, ui tests); where they disagree the reader tracker's recording-order state wins.
4. Aborted recordings: the reader tracker already handles abort/rollback for its users; check the regular pass abort path (`startup_output.rs` abort) restores the tracker state the same way and add a test.

Rules: `docs/engine/boundary-coverage/WORKER-COMMON.md` (CARGO_TARGET_DIR=G:/sv-target-workers, cargo check only, commit named files only); Vulkan per `.Vulkan-Encyclopedia`; touch `crates/*/src/lib.rs` before checking. If a regular-path user needs state the reader tracker cannot express, stop and report it.

Verify (director): `cargo test --release -p sv-frame --lib -- startup_regular_targets startup_regular_pass`, `cargo test --release -p sv-prim --lib -- startup_reader`, `cargo test --release -p skylinevice-arena-host --lib -- startup_job30_ui_scope startup_regular_ui startup_ui_context native_post`; boot: no tracker-disagreement refusal, job-30 scope opens.
