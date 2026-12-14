# Brief O: MV-15 draws (targets, camera, world setter, class-1 storage bind)

Contracts: `L-mainview-targets-camera.md`, `M-camera-world-setter.md`, `K-mv15-context-block.md` (same folder). Three workers now (disjoint files); the draw wiring (O3) follows after they merge.

## O1 (Implementer): range-81 attachment state accessor — new `crates/skylinevice-arena-host/src/sched/native_mainview/range81_targets.rs`

Per L §(MV-15 entry): the inline Select pairs at 036B6A0F / 036B6A89 bind color0 = `[0BF1A3A0]` (native `sv_frame` `SCENE_COLOR` / `PublishedSceneColor`) and depth = `[0D6663E0]` (texfamily record over `SCENE_ATTACHMENTS[5]`, resolve from the live record with `startup_reader_chokes::resolve_attachment`), depth flag 1 = **read-only depth** (depth test without writes; record `depth_write = false` and use the read-only depth layout), viewport `(0,0,W,H,0,1)` from the color view's mip extent, scissor rewritten only when `[BF6DF00]==0 && [BF6DF11]==1 && [BF6DF10]==0xFF` (else inherit: the native job's current scissor). Expose:

```rust
pub(crate) struct Range81Targets { pub color: NativeBinding, pub depth: NativeBinding, pub depth_read_only: bool, pub viewport: vk::Viewport, pub scissor: Option<vk::Rect2D> }
pub(crate) fn targets(ctx: &JobCtx<'_>, image: usize) -> Result<Range81Targets>
```
Named refusal per missing input, collected. Log once with the resolved images.

## O1b (Senior): camera activation rows 250 / 258 / 274 / 260 and row 69 — `native_mainview/{job.rs,plan.rs,camera.rs}`

Per L §3.2/§4: `ActivateViewportCameraConstants(camera = [fs:0]-0x20, identity placement record)` guarded by `camera[+0x715]==0`, then `+0x715 = 1`; port the camera stores bit-exactly, publish T/P via `publish_tp`, run `update_k` when the K masks differ, clear `+0x715` at the stock point; do not call `activate_camera` wholesale. Build the 64-byte identity record from ELF constants `09C7A2DC`, `09ABEEE0`, `09AB6460` (read from the image). Row 260: argument `[fs:0]-0x20` (implement as its stock callee). Row 69: argument `phase+0x770`, gated as row 47. Correct `plan.rs` (row 250's guard sits between rows 245 and 246; row 274's calls belong to MV-13's range-78 block and row 240) per L. Leave the TLS `-0xA3C` restore at 036B681D as stock-logged (open item).

## O2a (Senior): 011DE310 port + class-1 native storage-buffer bind — `sched/native_renderer_context.rs`, `vkcore/startup_compute_items.rs` (+ the compute `ItemCx` binder)

1. `set_camera_world_matrix(cells, camera, matrix) -> SavedCameraWorld` (all CPU stores of M §1, bit-exact incl. the w forcing and the C+0x715 clear; cell size from dword `[09C7E004]` read live) and `restore_camera_world(saved)`; the T republish (`0x1D970B17`, C+0x240..0x27F ++ C+0x340..0x37F) and the K tail as M describes, through the existing `publish_tp` / `update_k` routes when called inside a native job.
2. Class-1 (A table) **native storage-buffer** bind in the compute-item route: let a compute item bind a native `vk::Buffer` range (with lease and access: read / write / read-write) at a class-1 semantic slot, alongside the existing view-record / inline / constant / sampled-image kinds; barriers by the item's declared access (MISSING_RW_BIND in `horizon_lights.rs`).

Rules for all: `docs/engine/boundary-coverage/WORKER-COMMON.md`, worktrees `G:/sv-wt/O1-targets` (`w/O1-targets`), `G:/sv-wt/O1b-camera` (`w/O1b-camera`), `G:/sv-wt/O2a-world` (`w/O2a-world`) from `integ/live1`. Vulkan per `.Vulkan-Encyclopedia`. Read the real `cargo check --release -p skylinevice-arena-host --tests` exit code.

Verify: `cargo test --release -p skylinevice-arena-host --lib -- native_mainview native_renderer_context startup_compute_items` plus focused tests per item.
