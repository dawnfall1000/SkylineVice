//! Native owner of render job type 37 / 78 (`RunRetailFrameRendererJob` 011E6B30 ->
//! `RunRetailRendererFrameWithRtUpdate` 032325E0), the attachment point of the engine's
//! ray-tracing producers (docs/engine/vulkan-rt/design.md D3, steps a5 / RU-01, RU-02).
//!
//! - `job`: the `NativeJob` owner: native `BeginRenderPhaseJob` / range 41 / `EndRenderPhaseJob`
//!   and the RT stage (scene collect, BLAS work and TLAS build on the frame's command buffer).
//! - Guest reads live in `rt/startup_rt_scene_read.rs`; Vulkan objects and their lifetime in
//!   `rt/startup_rt_scene_owner.rs` (crate `sv-rt`).
//!
//! With ray tracing unavailable (refused at device init or `SKYLINEVICE_RT=0`) the RT stage is
//! skipped after one log line and the job is the range marker only.

pub mod job;

use std::sync::Arc;

use sv_frame::frame_graph::NativeJob;

/// Render-job owner of this module: `(job function VA, owner)`.
pub fn native_job() -> (u32, Arc<dyn NativeJob>) {
    (job::RT_UPDATE_JOB_FN, Arc::new(job::RtUpdateJob))
}
