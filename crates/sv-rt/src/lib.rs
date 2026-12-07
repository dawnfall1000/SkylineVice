//! sv-rt: dormant ray-tracing owners (scene registry/BLAS+TLAS build, ray-query trace,
//! SR lowering, baked-BVH stream, reconstruction depth). UNWIRED: the arena does not depend
//! on this crate and nothing here is installed in retail (see target/handoff-w2-rt.md).
//! Depends only on sv-vkcore and sv-effects (sv-core is not used yet); no frame/stream edges.
//! Planned later edges (injection, not yet needed): sv-frame (viewport/camera/target receipts
//! for tracing), stream-bridge (engine scene/retirement receipts, BVH payload reads).
#![cfg(all(windows, target_arch = "x86_64"))]
#![allow(dead_code)]

pub mod startup_bvh_stream;
pub mod startup_reconstruction_depth;
pub mod startup_rt_build_seam;
pub mod startup_rt_bvh8;
pub mod startup_rt_scene;
#[cfg(test)]
mod startup_rt_scene_fixture;
pub mod startup_rt_scene_hooks;
pub mod startup_rt_sr_lower;
pub mod startup_rt_trace;
pub mod startup_rt_trace_srt;
