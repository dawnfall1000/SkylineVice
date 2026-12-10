//! sv-rt: ray-tracing owners (scene registry/BLAS+TLAS build, producer-side collection,
//! ray-query trace, SR lowering, baked-BVH stream, reconstruction depth).
//! Wired (docs/engine/vulkan-rt/design.md slice a): the arena host owns a
//! `startup_rt_scene::Registry` (`RtSceneResources`) and drives it from the native body of
//! render job 37/78 through `startup_rt_scene_collect`. Not wired yet: the trace kernels
//! (`startup_rt_trace`, `startup_rt_bvh8`), SR lowering and the baked-BVH stream.
//! Depends on sv-vkcore, sv-effects, sv-shader and sv-core; no frame/stream edges (the frame
//! owner's receipts reach the registry through `Completion::External`).
#![cfg(all(windows, target_arch = "x86_64"))]
#![allow(dead_code)]

pub mod startup_bvh_stream;
pub mod startup_reconstruction_depth;
pub mod startup_rt_build_seam;
pub mod startup_rt_bvh8;
pub mod startup_rt_scene;
pub mod startup_rt_scene_collect;
#[cfg(test)]
mod startup_rt_scene_fixture;
pub mod startup_rt_scene_hooks;
pub mod startup_rt_sr_lower;
pub mod startup_rt_trace;
pub mod startup_rt_trace_srt;
