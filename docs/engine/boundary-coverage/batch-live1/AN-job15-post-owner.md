# Brief AN: native owner of job type 15 RunRetailSecondaryTemporalReconstruction 011F5B30 (the in-game post chain)

## City169 worker state

City167 reached frame 2675 and refused the first private blur copy at 062B3627 because no render-state block was installed. Native job 15 now enters the worker state scope before range selection. The engine defaults come from the title cells in sv-frame. A nested job preserves its existing block, and both normal completion and early failure restore the previous TLS slot. Observe and off modes leave the block alone. Camera viewport activation and the weak hooks are still omitted. A live copy and HDR resolve must be verified separately.

## Diagnosis (director, live3i/live3j)
In-game every world frame presents the primary lease exactly as job 62 cleared it ("world frame presented without a terminal write"). The post chain (`RenderFrameWithTemporalReconstruction` 03837D00) never runs:
- Job 30 calls it only when `[a1+0x15D4] & 3 == 3`. Bit 0 is byte `[AFAB5B0 + 0x10 + (thread != owner)]` (0163C060:150-159), the scheduler's suspended-render flag. `RenderPhaseSchedulerTask_221210` 06221210 sets it to 1 only while a render suspend is active (state `+C` 4/64) and clears it on resume. live3j: `+8=1 +C=0 +10=0 +11=0` and flags 0x48. So in normal gameplay stock job 30 does not run the chain; this is not a fault.
- The regular callback 0113C130 (lifecycle mode 5) is not the world-frame path (contract S-ingame-frame-end: a world frame is job 62 ... job 64).
- The third caller is **job type 15 `RunRetailSecondaryTemporalReconstruction` 011F5B30** (call at 011F5D78, `edi = *(u32*)(a1+8)`). live3j: `frame graph: unowned render job skipped (logged once): type 15 fn 011F5B30 ... record completed by the stock consumer tail`. That is the missing in-game post chain.

## Stock body 011F5B30 (pseudo-C `target/pseudoc/01/011F5B30.c`)
1. `BeginRenderPhaseJob(a1, 15, 1)`; weak-cell hooks; `BindRenderPhaseDefaultState(a1+1904+1840*lane)`; `SwitchRetailLegacyCommandRange(ctx, 135)`.
2. `RecordResourceAccessBookkeeping` for `[TemporalReconstructionSlotCodeTable[4*AmbientLiveUploadRingIndex+28]] + 40` and `TemporalReconstructionInputReference08` (ctx+74020 stores): console context bookkeeping.
3. `SelectRenderPhaseColorTargets(ctx, RetailSceneColorAttachment ? 1 : 0, &RetailSceneColorAttachment, 1)`, `SelectRenderPhaseDepthTarget(ctx, TemporalReconstructionInputReference08, 1, 0)`, ctx state bytes 74282/74284/74674/74675; `if (!byte_D1707DD) sub_816D650(0, 0)`.
4. `qword_CDC68D0[lane + 547] = TemporalReconstructionInputReference08` (CPU store the post chain reads).
5. `RenderFrameWithTemporalReconstruction(*(u32*)(a1+8))`; `[fs:0-0x20] = 0` (active camera cleared); `EndRenderPhaseJob()`.

## Change (worktree `G:/sv-wt/AN-job15`, branch `w/AN-job15` from `integ/live1`)
1. New `post/native_post/job15.rs`: a `NativeJob` registered for `0x011F5B30` (type 15, range 135) like `Job30` (`job30.rs`), steps in stock order:
   - range 135 via `ctx.select_range`;
   - steps 1-3 console-context state omitted by name (as job 30 does for its `BindRenderPhaseDefaultState`, `SelectRenderPhase*`); the native chain binds its own targets. For `sub_816D650(0, 0)` (byte `D1707DD` == 0): it also has callers in MainView and RecordBloomPass. Do not call it; log it by name with the byte value. If its body turns out to be CPU-only state the chain needs, stop and report;
   - step 4 store replayed exactly (job30.rs `PHASE_INPUT_TABLE` / `PHASE_INPUT_SLOT` / `TEMPORAL_INPUT_08`);
   - step 5: `entry::run_native_post_call(image, view, CALLER_SECONDARY, ctx, true)` under `MODE_NATIVE`, `observe` under `MODE_OBSERVE`, otherwise omitted by name; then the `[fs:0-0x20] = 0` TLS store (scope.rs documents it).
2. `entry.rs`: `claims()` admits `CALLER_SECONDARY`. `run_native_post_call` currently `ensure!`s that only `CALLER_UI_COMPOSITE` hands a terminal write to the world frame: admit `CALLER_SECONDARY` too (both are world-frame jobs; the later write wins, `hand_off_world_output_write` already tracks superseded writes). The `OutputRefusal` → `PostCall::Omitted` arm must apply to `CALLER_SECONDARY` as well (one refusing pass omits the chain by name, it does not fail the frame).
3. Register the owner where job 30 is registered (the frame-graph registry in `sched`/`native_post` mod) and remove type 15 from the unowned set if it is listed.
4. Tests: step order and omissions with fake memory (pattern `job30.rs` tests), the claim/terminal-write rule for CALLER_SECONDARY.

Rules: `docs/engine/boundary-coverage/WORKER-COMMON.md` (CARGO_TARGET_DIR=G:/sv-target-workers, cargo check only, commit named files only, no stash, stop and report if this diagnosis is wrong); touch `crates/*/src/lib.rs` before checking.

Verify (director): `cargo test --release -p skylinevice-arena-host --lib -- native_post`; boot with `SKYLINEVICE_NATIVE_POST=1`: no `unowned render job skipped ... type 15`; `native post` lines for caller RunRetailSecondaryTemporalReconstruction; a world frame with a terminal write; non-black PNG.
