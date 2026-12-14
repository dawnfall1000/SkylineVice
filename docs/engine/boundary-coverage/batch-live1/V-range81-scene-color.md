# Brief V: range-81 colour [0BF1A3A0] is the native SCENE_COLOR publication

## Diagnosis

Boot live1m (`D:/SkylineVice/target/ps5-kyty-live1m.log.err`): all 60 MV-15 im draws and the horizon-lights draw are skipped with `range-81 color0 [0BF1A3A0] record 0xffdd36d990 has no native attachment` (61 times). `[0BF1A3A0]` (`RetailSceneColorAttachment`) is published by the native scene-colour producer `startup_output.rs` ~2040-2100: `SCENE_COLOR` (`sv_frame::startup_scene_registry`) holds a `PublishedSceneColor` whose `publication().attachment` is the address of its Rust `PackedSceneRecord` primary (`0xffdd36d990`, a host address), and `owner.color()` is the `AttachmentBinding` (image, view, format, extent) for it. `range81_targets::targets` resolves the cell through `startup_reader_chokes::resolve_attachment`, which does not know that record. Depth `[0D6663E0]` resolved (no depth refusal in the log).

## Change (`crates/skylinevice-arena-host/src/sched/native_mainview/range81_targets.rs`)

Resolve colour0 by identity: lock `SCENE_COLOR`; if `owner.publication().attachment == [0BF1A3A0]`, build the colour binding from `owner.color()` (image/view/format/extent, colour aspect, mip 0, layer 0) with the lease that keeps the image alive through the recording (follow how other consumers of `PublishedSceneColor` / `PublishedSceneAttachment::target` retain it; if `PublishedSceneColor` has no shared lease, change its `targets` to an `Arc` like J did for `PublishedSceneStorage._buffer` and state it). Otherwise fall back to `resolve_attachment` as today. Never read title memory through the record address. Keep the companion out (range 81 binds the primary only).

Worktree: `git -C D:/SkylineVice worktree add G:/sv-wt/V-scenecolor -b w/V-scenecolor integ/live1`. Rules: `docs/engine/boundary-coverage/WORKER-COMMON.md`; read the real `cargo check --release -p skylinevice-arena-host --tests` / `-p sv-frame --tests` exit codes; touch `crates/*/src/lib.rs` first.

Verify: `cargo test --release -p skylinevice-arena-host --lib -- range81` plus a test with a fake SCENE_COLOR publication (match / mismatch).
