//! Wave 2-B1: the native main-view job owner (job type 1, `MainViewRenderPhase_ExecuteJob`
//! 0369E590) as the frame-skeleton tier T0 (S6b section 4), and the pass registry the geometry
//! (B2), lighting (B3) and post (B4) modules plug into.
//!
//! - `passlist` (generated): the 323 S5 pass-list rows with ranges, S5 pass ids, placement and
//!   the stock branch gates recovered from the ELF.
//! - `gates`: row gate evaluation over the `EngineGlobals` snapshot.
//! - `plan`: pure step list (range selects, T0 rows, group anchors, unowned rows).
//! - `camera`: S2b T/P/K blocks and their publisher (S3 bind tables + frame ring).
//! - `services`: `JobServices` implementations and the frame-recording segment source.
//! - `registry`: `PassId -> passes` from the four modules' `native_passes()`.
//! - `job`: the `NativeJob` owner of 0369E590.
//!
//! Interface for pass modules: export `pub fn native_passes() -> Vec<Arc<dyn NativePass>>`;
//! `PassId` = S5 id (`MV-01..MV-17`, `PO-01..PO-28`); a main-view group's passes run at the
//! group's anchor row (`plan::anchor_seq`) inside the job's frame recording; inside `record`,
//! use `ctx.segment()` (the frame's primary command buffer), `ctx.binds::<ArenaBindTables>()`,
//! `ctx.constants::<ArenaConstantRing>()`, `services::job_env()` (image, guest TLS) and
//! `services::with_job_recording()` (the reader-chokes `Recording` of the frame).

// Part of the surface is for the B2/B3/B4 pass modules and the tests.
#![allow(dead_code)]

mod water;
pub(crate) mod range81_targets;
mod tile_lighting;
mod tile_draw;
mod tile_readers;
pub(crate) mod tile_cache;
#[cfg(test)]
mod tile_reader_audit;
mod tile_indirect;
mod tile_graphics;
mod tile_descriptors;
mod tile_fixed;
mod tile_vertex_masks;
mod tile_vertex_slots;
mod tile_aux;
mod tile_aux_views;
mod tile_aux_program;
mod tile_incoming;
mod tile_constants128;
mod tile_pixel_slots;
#[cfg(test)]
mod tile_aux_gpu;
mod tile_pixel;
mod tile_pixel_curve;
mod tile_pixel_tail;
mod tile_plan;
mod tile_depth;
mod tile_depth_stage;
mod tile_diffuse;
mod tile_common;
mod tile_aux_sample;
mod tile_bank_sample;
mod tile_volume_bank;
#[cfg(test)]
pub(crate) use tile_bank_sample::packed_sample;
mod tile_history_sample;
mod tile_aux_history;
mod tile_previous;
mod tile_gated_sample;
mod tile_water_grid;
mod tile_water_samples;
mod tile_formats;
mod tile_dispatch;
mod tile_packet;
mod tile_image_bind;
mod tile_mask_receipt;
mod tile_texels;
mod tile_frame_views;
mod tile_scene_views;
mod tile_inherited;
mod tile_sample;
mod tile_link;
mod tile_outputs;
pub(crate) mod tile_planes;
mod tile_reset;
mod tile_targets;
mod water_dictionary;
pub(crate) use water_dictionary::lighting_dictionary;
pub(crate) use water_scene_targets::extent as view_extent;
pub(crate) mod rt_frame;
mod rt_pairs;
mod rt_parts;
mod rt_drawable;
mod rt_queue;
mod rt_mesh;
mod rt_model;
mod rt_raster;
mod rt_blas;
mod rt_material;
mod rt_mask;
mod rt_layers;
mod rt_level;
pub(crate) use rt_level::resident_type_one;
mod rt_instance_mask;
mod rt_placements;
pub(crate) use rt_placements::rotation::current_rotation_view;
mod rt_pose;
mod rt_transform;
mod water_inputs;
pub(crate) mod ptx_tint;
mod ptx_tint_dispatch;
pub(crate) mod ptx_sprite;
mod ptx_sprite_dispatch;
mod ptx_sprite_frame;
mod ptx_sprite_view;
pub(crate) mod ptx_view;
mod ptx_view_camera;
mod ptx_view_dispatch;
mod water_queue;
mod water_frame;
mod water_frame_array;
mod water_rdp;
mod water_rdp_constants;
mod water_rdp_scene;
mod water_rdp_wrapper;
mod water_geometry_callbacks;
mod water_geometry_rows;
mod water_scene_rows;
mod water_scene_inputs;
mod water_cascades;
mod water_row;
mod water_row_frame;
mod water_row_tail;
mod water_row_temporal;
mod water_row_ripple;
pub(crate) use water_row_ripple::{selected_ripple_texture, shadow_source};
mod water_row_history;
mod water_row_grid;
mod water_view_constants;
mod water_patch_program;
mod water_patch_camera;
mod water_viewport;
mod water_ortho;
mod water_patch_bank;
mod water_patch_texels;
mod water_patch_record;
mod water_patch_indirect;
mod water_patch_viewport;
mod water_patch_inputs;
mod water_patch_constants;
mod water_patch_cull;
mod water_patch_generation;
mod water_patch_reset;
mod water_wait_inputs;
mod water_compute;
mod water_batch;
mod water_sources;
mod water_writes;
mod water_mip_packet;
mod water_wet_packet;
mod water_wet_order;
mod water_wet_record;
mod water_sim_bind;
mod water_shallow;
mod water_surface_bind;
mod water_surface_constants;
mod water_surface_filters;
mod water_surface_images;
mod water_surface_update;
mod water_disturbance;
pub(crate) mod water_initial;
mod water_surface_record;
mod water_surface_driver;
mod water_surface_wave;
mod water_surface_reset;
mod water_surface_clear;
mod water_ocean_bind;
mod water_ocean_content;
mod water_ocean_packet;
mod water_ocean_record;
mod water_keyframes;
mod water_interpolate;
mod water_ocean_resources;
pub(crate) mod water_txd;
mod water_ocean;
mod water_sim_grid;
pub(crate) mod water_jobs;
mod water_masked;
mod water_outer;
mod water_mips;
mod water_mip_bind;
pub(crate) mod water_placement;
mod water_fast_mips;
pub(crate) mod water_programs;
mod water_wetupdate;
mod water_wet_bind;
mod water_depth;
mod water_depth_batch;
mod water_depth_clear;
mod water_scene_targets;
pub(crate) mod density;
mod density_dispatch;
mod density_views;
pub(crate) mod depth_processing;
mod depth_processing_inputs;
mod depth_processing_access;
pub(crate) mod tiled_clusters;
mod depth_processing_constants;
mod optical_constants;
pub(crate) use optical_constants::reveal_heightmap;
mod reveal_rows;
pub(crate) use reveal_rows::{reveal_hair, reveal_skin_record};
mod optical_views;
mod depth_processing_outputs;
mod water_raster;
pub(crate) mod water_raster_sets;
pub(crate) mod water_raster_draw;
pub(crate) mod water_raster_fixed;
pub(crate) mod water_raster_access;
pub(crate) mod water_raster_resources;
mod water_raster_bank;
mod water_raster_inputs;
mod water_row_resources;
mod water_row_textures;
pub mod camera;
pub mod gates;
pub mod job;
pub mod passlist;
pub mod plan;
pub mod registry;
pub mod services;
pub mod temporal_scalars;

#[cfg(test)]
mod tests;

use std::sync::Arc;

use sv_frame::frame_graph::JobRegistry;

/// Registers the main-view owner (called once when the dispatcher is built). Pass-module
/// registration errors are logged and the valid passes stay registered.
pub fn install(registry: &mut JobRegistry) -> anyhow::Result<()> {
    let (passes, errors) = registry::from_modules();
    for error in errors {
        eprintln!("SkylineVice frame graph: native pass registration refused: {error:#}");
    }
    let ids: Vec<&str> = passes.ids().map(|id| id.0).collect();
    // The title enqueues the tail-jump entry, not the body. Register both to the same
    // owner; dispatch stays keyed by exact function identity, never just job type 1.
    let queued_entry = sv_core::sym!("MainViewRenderJobQueueEntry") as u32;
    eprintln!(
        "SkylineVice frame graph: native MainView owner for {:08X} registered (queue entry {queued_entry:08X}; T0 rows native; pass groups registered: [{}])",
        job::MAIN_VIEW_JOB_FN,
        ids.join(" ")
    );
    let owner = Arc::new(job::MainViewJob::new(passes));
    registry.register(job::MAIN_VIEW_JOB_FN, owner.clone())?;
    registry.register(0x011E_EE70, Arc::new(crate::native_lighting::caster::Job))?;
    registry.register(queued_entry, owner)
}

#[cfg(test)]
mod tile_reduce_gpu;
