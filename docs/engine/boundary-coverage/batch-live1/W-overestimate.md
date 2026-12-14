# Brief W: overestimate conservative rasterization in the shared fixed-graphics pipeline

## Diagnosis

Boot live1o (`D:/SkylineVice/target/ps5-kyty-live1o.log.err`): MV-15 now records all 60 im draws; the horizon-lights draw is omitted with `horizon raster key [3, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 2] needs state the native pipeline does not carry: RasterState { ..., overestimate: true, ... }` (`post/native_lighting/horizon_lights.rs:523`). Key byte 15 bit 1 is copied to context register 0x313 bit 0 (02F35B7E..91, `sv-prim/src/startup_state_registry.rs:540`), i.e. `PA_SC_CONSERVATIVE_RASTERIZATION_CNTL.OVER_RAST_ENABLE`: overestimate conservative rasterization. The native equivalent exists: `VK_EXT_conservative_rasterization` is negotiated (`sv-vkcore/src/vk_device.rs:1355/1416`, `EnabledShaderFeatures::conservative_rasterization`) and used by `post/startup_deferred_tiled_vk.rs:833-840`. The shared fixed-graphics builder `prim/startup_sv_binder.rs::FixedGraphics` (line ~1588, 14 construction sites) has no field for it.

## Change

1. Add `overestimate: bool` to `FixedGraphics` (default false at every existing construction site); when true, chain `PipelineRasterizationConservativeStateCreateInfoEXT` with `OVERESTIMATE` (extra primitive overestimation size 0) into the rasterization state, after `ensure!` that the device enabled the extension (named refusal otherwise). Include it in the pipeline cache key if `FixedGraphics` contributes to one.
2. `horizon_lights.rs`: accept `overestimate` (remove it from the refusal), pass it into the P9 pipeline; keep the other refusals.

Worktree: `git -C D:/SkylineVice worktree add G:/sv-wt/W-overestimate -b w/W-overestimate integ/live1`. Rules: `docs/engine/boundary-coverage/WORKER-COMMON.md`; Vulkan per `.Vulkan-Encyclopedia`; read the real `cargo check --release -p skylinevice-arena-host --tests` exit code; touch `crates/*/src/lib.rs` first.

Verify: `cargo test --release -p skylinevice-arena-host --lib -- horizon_lights startup_sv_binder`.
