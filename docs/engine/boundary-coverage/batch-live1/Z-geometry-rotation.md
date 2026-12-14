# Brief Z: geometry rotation waits for the GPU use of the replica it reuses

## Diagnosis

Boot live1s (`D:/SkylineVice/target/ps5-kyty-live1s.log.err`): the first world frame is presented (`world frame presented without a terminal write ... epoch 1225`). On the next frame the main thread stops at `mode-two geometry rotation refused: geometry rotation needs native recording retirement before reuse [0, 0, 2, 2, 0, 0]` (`sched/startup_geometry_rotation.rs:229`). `GeometrySlot::try_begin_cpu_batch` (`sched/startup_geometry_arena.rs:239-279`) returns `None` when a target replica still has a live `GeometryGpuUse` lease (`access.gpu.strong_count() != 0`); that lease is retained by a frame's `commands.retain(frame, lease)` (`:366`) until that frame's recording is retired after GPU completion. Stock rotates the replicas without a CPU check: the replica count bounds how far the GPU may lag (the title's frame pacing keeps the GPU within that window). Natively the CPU reached the rotation before the recording that last used the replica was retired (in flight, or completed but not yet reaped on the world-frame path).

## Change

In `startup_geometry_rotation.rs::before` (and `try_begin_cpu_batch` or a new blocking variant in `startup_geometry_arena.rs`): when a target replica is still leased, (1) run the frame-recording retirement that reaps completed recordings (the same reap the regular frame end / next frame begin uses; find and call it, do not duplicate it), (2) if still leased, wait on the GPU timeline value of the recording that holds the lease (the frame's submission ticket) with a bounded wait (2 s), then reap again, (3) only then refuse by name with the holder's frame generation and ticket. Log once the first time a wait was needed (with the waited time). Verify also that the world-frame finish path (`abi/startup_world_frame_end.rs`, U2) performs the same per-frame retirement duties as the regular path; if it does not, add the missing call there and state it.

Worktree: `git -C D:/SkylineVice worktree add G:/sv-wt/Z-rotation -b w/Z-rotation integ/live1`. Rules: `docs/engine/boundary-coverage/WORKER-COMMON.md`; Vulkan timeline semantics per `.Vulkan-Encyclopedia`; read the real `cargo check --release -p skylinevice-arena-host --tests` exit code; touch `crates/*/src/lib.rs` first.

Verify: `cargo test --release -p skylinevice-arena-host --lib -- geometry_rotation geometry_arena` plus a test: a leased replica that is released by retirement within the wait proceeds; one that is never released is refused by name.
