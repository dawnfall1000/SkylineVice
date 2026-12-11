//! Context-free RT Registry, checked baked conversion and coherent leased scene seam.
//! No inherited host RT job, title-global reads, ctx-layout geometry or debug blit is installed.
//! Parent injects selected same-generation scene inputs and owns actual hook installation.
#![cfg(all(windows, target_arch = "x86_64"))]
#![allow(dead_code)]

pub mod startup_bvh_stream;
pub mod startup_reconstruction_depth;
pub mod startup_rt_bind;
pub mod startup_rt_baked;
pub mod startup_rt_source_remap;
pub mod native_rt_scene;
pub mod startup_rt_build_seam;
pub mod startup_rt_bvh8;
pub mod startup_rt_scene;
pub mod startup_rt_scene_collect;
#[cfg(test)]
mod startup_rt_scene_fixture;
#[cfg(test)]
mod startup_rt_lifecycle_fixture;
pub mod startup_rt_debug_trace;
pub mod startup_rt_scene_hooks;
pub mod startup_rt_scene_publish;
pub mod startup_rt_sr_lower;
pub mod startup_rt_trace;
pub mod startup_rt_trace_srt;
