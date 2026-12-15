#![cfg(all(windows, target_arch = "x86_64"))]

use std::ffi::{c_char, c_void};
// Pure entity preparation; does not alter title publications or the render loop.
#[path = "prim/entity_transform.rs"]
pub mod entity_transform;
#[path = "abi/plugin_bootstrap.rs"]
pub(crate) mod plugin_bootstrap;
#[path = "abi/startup_arena_composition.rs"]
mod startup_arena_composition;
pub(crate) use sv_frame::startup_witness_trace;
#[path = "abi/startup_quality_live.rs"]
mod startup_quality_live;
#[path = "abi/plugin_settings.rs"]
mod plugin_settings;
#[path = "abi/plugin_ui.rs"]
mod plugin_ui;
#[path = "sched/startup_row252_views.rs"]
mod startup_row252_views;
#[path = "sched/startup_row252_prim_roots.rs"]
mod startup_row252_prim_roots;
#[path = "sched/startup_sched_reader_hooks.rs"]
mod startup_sched_reader_hooks;
#[path = "abi/startup_prim_exports.rs"]
mod startup_prim_exports;
#[path = "abi/startup_prim_host.rs"]
mod startup_prim_host;
pub(crate) use sv_prim::startup_prim_agcdirect;

#[path = "av/sv_av_facade.rs"]
mod sv_av_facade;
#[path = "av/sv_audio_facade.rs"]
mod sv_audio_facade;
#[path = "av/sv_audio_services.rs"]
mod sv_audio_services;
#[path = "av/sv_audio_lifecycle.rs"]
mod sv_audio_lifecycle;
pub(crate) use sv_av::display;
// Remap C entries (`sv_input_remap_*`); linking the module keeps them in the DLL's export table.
pub use sv_input_remap::ffi as sv_input_remap_ffi;
#[allow(dead_code)] // Context readers after the legacy descriptor guard are untranslated.
pub(crate) use sv_frame::renderer_context;
pub(crate) use sv_frame::frame_primary;
#[allow(dead_code)] // Installed after the live regular callback selection is captured.
pub(crate) use sv_frame::startup_regular_pass;
#[path = "sched/startup_geometry_arena.rs"]
mod startup_geometry_arena;
#[path = "abi/renderer_output.rs"]
mod renderer_output;
#[path = "abi/renderer_resources.rs"]
mod renderer_resources;
#[path = "ui/startup_bink.rs"]
mod startup_bink;
#[path = "ui/startup_bink_frames.rs"]
mod startup_bink_frames;
#[path = "ui/startup_bink_draw.rs"]
mod startup_bink_draw;
#[path = "post/startup_blurred_edges.rs"]
mod startup_blurred_edges;
#[path = "post/startup_bloom.rs"]
mod startup_bloom;
#[allow(dead_code)] // Callback rendering is behind the scene-target boundary.
pub(crate) use sv_frame::startup_callback_render;
pub(crate) use sv_frame::startup_frame_pacing;
pub(crate) use sv_frame::startup_frame_projection;
pub(crate) use sv_frame::startup_frame_work;
#[path = "sched/startup_sched_ambient_upload.rs"]
mod startup_sched_ambient_upload;
#[path = "sched/startup_sched_claim_uimap.rs"]
mod startup_sched_claim_uimap;
#[allow(dead_code)] // Some coverage and attachment variants remain guarded.
pub(crate) use sv_frame::startup_clear;
#[path = "post/startup_composition.rs"]
mod startup_composition;
#[path = "vkcore/startup_deadeye_targets.rs"]
mod startup_deadeye_targets;
#[path = "post/startup_decoration_resources.rs"]
mod startup_decoration_resources;
// r393: native owner of ProcessRetailDecorationSceneLists 02BB3BA0 (S7 phase 1, CPU contract).
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "post/startup_decoration_scene_lists.rs"]
pub(crate) mod startup_decoration_scene_lists;
use sv_effects::startup_default_tail;
use sv_vkcore::startup_default_textures;
#[path = "post/startup_texture_compression.rs"]
mod startup_texture_compression;
pub(crate) use sv_prim::startup_txd_view;
pub(crate) use sv_prim::startup_txd_views;
#[allow(dead_code)] // Native stage and semantic consumers are still guarded.
use sv_effects::startup_effect_db;
#[allow(dead_code)] // Retained reflection and side data await native shader consumers.
use sv_effects::startup_effect_readiness;
use sv_effects::startup_effect_semantics;
use sv_effects::startup_effect_host;
#[path = "ui/startup_font_atlas.rs"]
mod startup_font_atlas;
#[allow(dead_code)] // Footage binding consumes these recipes after startup.
#[path = "post/startup_footage.rs"]
mod startup_footage;
#[allow(dead_code)] // Submission and retirement consumers remain guarded.
pub(crate) use sv_frame::startup_frame_commands;
pub(crate) use sv_frame::startup_frame_capture;
#[path = "effects/startup_curve_textures.rs"]
mod startup_curve_textures;
pub(crate) use sv_frame::startup_frame_end_timing;
#[allow(dead_code)] // Presentation is admitted only at the translated title frame-end.
mod startup_frame_output;
#[path = "post/startup_im_resources.rs"]
mod startup_im_resources;
pub(crate) use sv_av::startup_input;
use sv_stream_bridge::startup_eager_texture_host;
#[path = "abi/input.rs"]
mod input_abi;
mod startup_output;
mod startup_watchdog;
#[path = "abi/startup_heartbeat_witness.rs"]
mod startup_heartbeat_witness;
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "abi/startup_stderr_relay.rs"]
mod startup_stderr_relay;
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "abi/startup_null_sink.rs"]
mod startup_null_sink;
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "abi/startup_render_state_imports.rs"]
mod startup_render_state_imports;
pub(crate) use sv_prim::startup_txd_ingress;
#[path = "abi/startup_stream_entry.rs"]
mod startup_stream_entry;
#[path = "abi/startup_ampr_exports.rs"]
mod startup_ampr_exports;
#[path = "abi/startup_scene_retire_facade.rs"]
pub(crate) mod startup_scene_retire;
#[path = "abi/startup_archive_mount.rs"]
mod startup_archive_mount;
#[path = "abi/startup_fxdb_cbuffer_registry.rs"]
mod startup_fxdb_cbuffer_registry;
#[path = "abi/startup_ui_host_provider.rs"]
mod startup_ui_host_provider;
pub(crate) use sv_frame::startup_regular_blit_state;
#[path = "post/startup_post_vertex_layout.rs"]
mod startup_post_vertex_layout;
#[path = "post/startup_post_services.rs"]
mod startup_post_services;
#[path = "post/startup_im_archive.rs"]
mod startup_im_archive;
pub(crate) use sv_frame::startup_scene_registry;
#[path = "abi/startup_output_state.rs"]
mod startup_output_state;
#[path = "abi/startup_worker_context.rs"]
mod startup_worker_context;
// r436: per-frame native admission marker (regular vs non-admitted frame begin).
#[path = "abi/startup_frame_admission.rs"]
mod startup_frame_admission;
// AD5d: job 30's ordered-UI scope (its own scope kind: no primary, no clear).
#[path = "abi/startup_job30_ui_scope.rs"]
pub(crate) mod startup_job30_ui_scope;
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "post/startup_upscale.rs"]
mod startup_upscale;
#[allow(dead_code)] // Root update and bind producers remain guarded.
#[path = "sched/startup_post_default_roots.rs"]
mod startup_post_default_roots;
#[path = "post/startup_postfx_aces.rs"]
mod startup_postfx_aces;
#[path = "post/startup_postfx_aces_volume.rs"]
mod startup_postfx_aces_volume;
#[path = "post/startup_postfx_history_pair.rs"]
mod startup_postfx_history_pair;
#[path = "sched/startup_row179_image_recipes.rs"]
mod startup_row179_image_recipes;
#[path = "sched/startup_row179_postfx.rs"]
mod startup_row179_postfx;
#[path = "sched/startup_row179_lens.rs"]
mod startup_row179_lens;
#[allow(dead_code)] // The selected spline bake still needs its native recorder.
#[path = "post/startup_postfx_splines.rs"]
mod startup_postfx_splines;
#[path = "post/startup_postfx_lut_resources.rs"]
mod startup_postfx_lut_resources;
#[path = "effects/startup_presets.rs"]
mod startup_presets;
#[path = "post/startup_qr_resources.rs"]
mod startup_qr_resources;
#[path = "abi/startup_standard_rdp_facade.rs"]
mod startup_standard_rdp;
#[path = "effects/startup_visibility_buffer.rs"]
mod startup_visibility_buffer;
#[path = "sched/startup_map_effects.rs"]
mod startup_map_effects;
#[path = "sched/startup_lod_resources.rs"]
mod startup_lod_resources;
#[path = "abi/startup_frame_record_buffer_facade.rs"]
pub(crate) mod startup_frame_record_buffer;
#[path = "sched/startup_row180_arena_consumers.rs"]
mod startup_row180_arena_consumers;
#[path = "sched/startup_row180_default_buffer.rs"]
mod startup_row180_default_buffer;

#[path = "sched/startup_row180_ph_g2.rs"]
mod startup_row180_ph_g2;
#[path = "sched/startup_row180_ph_g3.rs"]
mod startup_row180_ph_g3;
#[path = "sched/startup_row180_ph_g5.rs"]
mod startup_row180_ph_g5;
#[path = "sched/startup_row180_g5_slices.rs"]
mod startup_row180_g5_slices;
#[path = "sched/startup_c25_frame.rs"]
mod startup_c25_frame;
#[path = "sched/startup_frame_compute_copies.rs"]
mod startup_frame_compute_copies;
#[path = "sched/startup_row180_tiled_buffers.rs"]
mod startup_row180_tiled_buffers;
#[path = "sched/startup_row180_tiled_raw_buffers.rs"]
mod startup_row180_tiled_raw_buffers;
#[path = "sched/startup_row180_hair_global_buffers.rs"]
mod startup_row180_hair_global_buffers;
#[path = "sched/startup_row180_hair_key_banks.rs"]
mod startup_row180_hair_key_banks;
#[path = "sched/startup_row180_subsurface_buffers.rs"]
mod startup_row180_subsurface_buffers;
#[path = "sched/startup_row180_nested_geometry.rs"]
mod startup_row180_nested_geometry;
#[path = "sched/startup_row180_semantic_fallback.rs"]
mod startup_row180_semantic_fallback;
#[path = "sched/startup_row180_uint16_three_lane.rs"]
mod startup_row180_uint16_three_lane;
pub(crate) use sv_frame::startup_named_scope_registry;
#[path = "sched/startup_row180_named_scopes.rs"]
mod startup_row180_named_scopes;
// Primitive owners (target/integ-prim-report.md). Shared engine-format table
// first; viewlists before its producers; teardown order in retire_prim_owners.
#[allow(dead_code)] // Depth/view-type helpers await their attachment owners.
#[path = "sched/startup_postgroup.rs"]
mod startup_postgroup;
#[path = "sched/startup_postgroup_map.rs"]
mod startup_postgroup_map;
#[path = "sched/startup_postgroup_p6_rows.rs"]
mod startup_postgroup_p6_rows;
pub(crate) use sv_prim::startup_prim_viewlists;
#[path = "ui/startup_ui_deferred_views.rs"]
mod startup_ui_deferred_views;
#[path = "ui/startup_ui_shader_fuse.rs"]
mod startup_ui_shader_fuse;
pub(crate) use sv_prim::startup_prim_textureview;
#[path = "prim/startup_prim_textureview_late.rs"]
mod startup_prim_textureview_late;
pub(crate) use sv_prim::startup_prim_typedgrid;
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "post/startup_ambient_compute.rs"]
mod startup_ambient_compute;
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "sched/startup_skin_flush.rs"]
mod startup_skin_flush;
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "post/startup_ambient_sky.rs"]
mod startup_ambient_sky;
#[path = "sched/startup_postgroup_sites.rs"]
mod startup_postgroup_sites;
pub(crate) use sv_prim::startup_prim_rawview;
#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) use sv_prim::startup_prim_bindreaders;
pub(crate) use sv_prim::startup_prim_keyedtarget;
#[allow(dead_code)]
#[path = "prim/startup_prim_keyedextra.rs"]
mod startup_prim_keyedextra;
#[path = "sched/startup_row180_c07c08.rs"]
mod startup_row180_c07c08;
pub(crate) use sv_prim::startup_prim_texfamily;
#[allow(dead_code)] // C06–C09 census only; strict TexFamily admission stays detached.
#[path = "sched/startup_row180_c06c09.rs"]
mod startup_row180_c06c09;
#[path = "sched/startup_row180_c06c09_readers.rs"]
mod startup_row180_c06c09_readers;
#[path = "sched/startup_row180_c08_readers.rs"]
mod startup_row180_c08_readers;
#[path = "sched/startup_row180_c08_triple.rs"]
mod startup_row180_c08_triple;
#[path = "sched/startup_row180_c08_post.rs"]
mod startup_row180_c08_post;
pub(crate) use sv_prim::startup_prim_misc;
#[path = "prim/startup_seeded_uniform.rs"]
mod startup_seeded_uniform;
#[path = "prim/startup_prim_grid_roots.rs"]
mod startup_prim_grid_roots;
#[path = "prim/startup_bank_ring.rs"]
mod startup_bank_ring;
#[path = "abi/startup_regular_alias_camera.rs"]
mod startup_regular_alias_camera;
#[path = "prim/startup_grid_sampled.rs"]
mod startup_grid_sampled;
#[path = "prim/startup_texel_views.rs"]
mod startup_texel_views;
pub(crate) use sv_prim::startup_rawview_pool;
pub(crate) use sv_prim::startup_prim_poolviews;
#[path = "prim/startup_accel_pointer_slot.rs"]
mod startup_accel_pointer_slot;
#[path = "sched/startup_row180_next4.rs"]
mod startup_row180_next4;
#[path = "sched/startup_row180_p5_shadowzcm.rs"]
mod startup_row180_p5_shadowzcm;
#[path = "sched/startup_shadow_blit_readers.rs"]
mod startup_shadow_blit_readers;
mod startup_crenderer_init;
pub(crate) use sv_prim::startup_reader_chokes;
#[path = "prim/startup_packed_scene_reader.rs"]
mod startup_packed_scene_reader;
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "prim/startup_fire_volumes_stencil.rs"]
mod startup_fire_volumes_stencil;
pub(crate) use sv_prim::startup_reader_draws;
// r72: the shared tiled Weathering draw primitive (0006B7D0), formerly `startup_reader_draws::tiled_indirect`.
#[path = "prim/startup_weathering_tiled_draw.rs"]
mod startup_weathering_tiled_draw;
// Compile the alternate provider, without registering it alongside the menu owner.
#[path = "prim/startup_reader_pipelines.rs"]
mod startup_reader_pipelines;
// r51-s9: host bind check for sv-shader single-sample contract modules + hand-lowerer audit.
#[path = "prim/startup_sv_pixel_binding.rs"]
mod startup_sv_pixel_binding;
// r56-a6: exact stage identity and dispositions of the selected menu passes.
#[path = "prim/startup_menu_sv_routes.rs"]
mod startup_menu_sv_routes;
pub(crate) use sv_prim::startup_state_registry;
#[path = "prim/startup_terrain_raster.rs"]
mod startup_terrain_raster;
// r54-p7: slot entries of native (passtables) linked passes, and the water draw providers.
#[path = "prim/startup_native_pass_slots.rs"]
mod startup_native_pass_slots;
#[path = "prim/startup_water_draws.rs"]
mod startup_water_draws;
// te3ff: generic pipeline provider for FXDB world passes inside a native job scope.
#[path = "prim/world_pass_provider.rs"]
mod world_pass_provider;
#[path = "prim/startup_ctx_interface.rs"]
mod startup_ctx_interface;
#[path = "ui/startup_menu_variant_layout.rs"]
mod startup_menu_variant_layout;
#[path = "abi/startup_heap_slab_retire.rs"]
mod startup_heap_slab_retire;
#[path = "prim/startup_state_flush.rs"]
mod startup_state_flush;
#[path = "prim/startup_config_bind.rs"]
mod startup_config_bind;
#[path = "prim/startup_menu_emitters.rs"]
mod startup_menu_emitters;
// r72: census pins joining sv-prim tables with arena owners.
#[cfg(test)]
#[path = "prim/startup_prim_seam_tests.rs"]
mod startup_prim_seam_tests;
#[path = "ui/startup_menu_providers.rs"]
mod startup_ui_menu_graphics;
mod startup_menu_providers {
    pub(crate) use crate::startup_ui_menu_graphics::register_menu_providers;
}
// Typed producer installed at the checked ordered Scaleform sites.
#[path = "ui/startup_sf_publish.rs"]
mod startup_sf_publish;
#[path = "ui/startup_sf_vertex_format.rs"]
mod startup_sf_vertex_format;
#[path = "ui/startup_ui_cache_mirror.rs"]
mod startup_ui_cache_mirror;
// r78: Scaleform HAL InitHAL step 6 (02C16B20) with a null console context.
#[path = "ui/startup_sf_hal_init.rs"]
mod startup_sf_hal_init;
#[path = "sched/startup_row181_grid_roots.rs"]
mod startup_row181_grid_roots;
#[path = "sched/startup_row181_rest.rs"]
mod startup_row181_rest;
#[path = "sched/startup_row181_terrain_consumers.rs"]
mod startup_row181_terrain_consumers;
#[path = "sched/startup_row181_terrain_copy.rs"]
mod startup_row181_terrain_copy;
#[path = "sched/startup_row181_terrain_compute.rs"]
mod startup_row181_terrain_compute;
#[path = "sched/startup_color_picker.rs"]
mod startup_color_picker;
#[path = "sched/startup_row189_rest.rs"]
mod startup_row189_rest;
#[path = "sched/startup_row180_c26.rs"]
mod startup_row180_c26;
#[path = "sched/startup_row180_c26_planner.rs"]
mod startup_row180_c26_planner;
#[path = "sched/startup_row180_c26_readers3.rs"]
mod startup_row180_c26_readers3;
#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) use sv_prim::startup_toolkit_ops;
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "abi/startup_frame_completion_facade.rs"]
pub(crate) mod startup_frame_completion;
// r362: S5 render-job consumer cut (SKYLINEVICE_NATIVE_JOBS=1; default stock).
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "abi/startup_frame_graph_jobs_facade.rs"]
pub(crate) mod startup_frame_graph_jobs;
// r403: per-job context prologue 08BD1FD1..08BD23B0 of the same consumer (native jobs only).
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "abi/startup_frame_graph_jobs_prologue.rs"]
pub(crate) mod startup_frame_graph_jobs_prologue;
// r372 wave 2-B: native MainView owner (B1) and the pass modules it registers. The three pass
// module lines are B1's stubs; B2/B3/B4 replace the module bodies, not these lines.
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "sched/native_mainview/mod.rs"]
pub(crate) mod native_mainview;

#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "sched/startup_resource_access_bridge.rs"]
mod startup_resource_access_bridge;
#[path = "sched/native_render_phase.rs"]
pub(crate) mod native_render_phase;
// r415: SwitchRetailLegacyCommandRange 011F5120, ResetCameraAndDefaultConstantBinding 011E0630,
// UpdateCameraConstantBinding 0196D630 (entry cuts + MainView shared functions).
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "sched/native_renderer_context.rs"]
pub(crate) mod native_renderer_context;
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "sched/native_renderer_targets.rs"]
pub(crate) mod native_renderer_targets;
// r420: BindRegularFrameRotatingConstants 01140C00 entry cut (null renderer context).
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "sched/native_rotating_constants.rs"]
pub(crate) mod native_rotating_constants;
// r422: the rotating-frame-constant-row binding family (leaves 01207AB0/012094F0/01209740 and
// wrappers 01208090/0120ACB0/0249F9E0), entry cuts for every caller (null renderer context).
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "sched/native_rotating_rows.rs"]
pub(crate) mod native_rotating_rows;
// r425: terrain virtual-texture owner, block cuts of UpdateTerrainVirtualTextureState 0354A0F0
// (W / F / A / P+C / I+E; spec S7-terrain stages 0 and 1).
#[path = "sched/native_terrain_vt.rs"]
pub(crate) mod native_terrain_vt;
// bc-constants: CN-G 00090C10 typed-view upload, CN-D 01202760 frame-dirty flush, CN-E 009210C0 UI
// stage publication (shared helper; entry cut not installed yet).
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "prim/startup_boundary_constant_upload.rs"]
pub(crate) mod startup_boundary_constant_upload;
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "sched/startup_boundary_frame_flush.rs"]
pub(crate) mod startup_boundary_frame_flush;
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "ui/startup_boundary_ui_constants.rs"]
pub(crate) mod startup_boundary_ui_constants;
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "prim/native_geometry/mod.rs"]
pub(crate) mod native_geometry;
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "post/native_lighting/mod.rs"]
pub(crate) mod native_lighting;
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "post/native_post/mod.rs"]
pub(crate) mod native_post;
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "abi/startup_cmd_recorders_facade.rs"]
pub(crate) mod startup_cmd_recorders;
// Compiled for fixtures/export; the retail lane entry remains with cmd_recorders.
#[cfg(all(windows, target_arch = "x86_64"))]
#[allow(dead_code)]
#[path = "abi/startup_lane_tickets_facade.rs"]
pub(crate) mod startup_lane_tickets;
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "abi/startup_sync_owner_facade.rs"]
mod startup_sync_owner;
#[path = "sched/startup_row181_indices.rs"]
mod startup_row181_indices;
#[path = "sched/startup_row181_vertices.rs"]
mod startup_row181_vertices;
#[path = "sched/startup_row189_vfx_vbuffer.rs"]
mod startup_row189_vfx_vbuffer;
#[path = "sched/startup_row180_render_family.rs"]
mod startup_row180_render_family;
#[allow(dead_code)]
#[path = "sched/startup_row180_gpu_scratch.rs"]
mod startup_row180_gpu_scratch;
#[path = "sched/startup_row180_synthesized_buffers.rs"]
mod startup_row180_synthesized_buffers;
#[path = "sched/startup_row180_mode2_buffers.rs"]
mod startup_row180_mode2_buffers;
#[path = "sched/startup_row180_bvh_markers.rs"]
mod startup_row180_bvh_markers;
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "sched/native_rt_scene.rs"]
mod native_rt_scene;
#[path = "post/startup_deferred_graph_records.rs"]
mod startup_deferred_graph_records;
#[path = "sched/startup_row180_record_operations.rs"]
mod startup_row180_record_operations;
#[path = "sched/startup_mode2_geometry.rs"]
mod startup_mode2_geometry;
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "sched/startup_geometry_rotation.rs"]
mod startup_geometry_rotation;
#[allow(dead_code)] // Native consumers hold the buffer owners when their draws are translated.
#[path = "effects/startup_renderer_default_geometry.rs"]
mod startup_renderer_default_geometry;
#[path = "post/startup_local_exposure_images.rs"]
mod startup_local_exposure_images;
#[path = "ui/startup_claim_uimap.rs"]
mod startup_claim_uimap;
#[path = "effects/startup_weathering.rs"]
mod startup_weathering;
#[path = "effects/startup_ped_skinning.rs"]
mod startup_ped_skinning;
#[path = "post/startup_taa2.rs"]
mod startup_taa2;
#[path = "effects/startup_screen_trail.rs"]
mod startup_screen_trail;
#[allow(dead_code)] // The native weathering draw and teardown are still guarded.
#[path = "effects/startup_weathering_volume.rs"]
mod startup_weathering_volume;
#[path = "sched/startup_map_states.rs"]
mod startup_map_states;
#[path = "effects/startup_meshlet_tessellation.rs"]
mod startup_meshlet_tessellation;
#[path = "effects/startup_preset_effect.rs"]
mod startup_preset_effect;
#[path = "effects/startup_full_rotating_buffer.rs"]
mod startup_full_rotating_buffer;
#[path = "effects/startup_full_zero_constant.rs"]
mod startup_full_zero_constant;
#[path = "effects/startup_meshlet_resources.rs"]
mod startup_meshlet_resources;
#[path = "vkcore/startup_projected_decals.rs"]
mod startup_projected_decals;
#[path = "vkcore/startup_projected_decal_dispatch.rs"]
mod startup_projected_decal_dispatch;
#[path = "vkcore/startup_compute_item.rs"]
pub(crate) mod startup_compute_item;
#[path = "vkcore/startup_compute_items.rs"]
mod startup_compute_items;
#[path = "vkcore/startup_compute_item_entries.rs"]
mod startup_compute_item_entries;
#[path = "vkcore/startup_hair_select.rs"]
mod startup_hair_select;
#[path = "prim/startup_transient_constants.rs"]
mod startup_transient_constants;
// t_38861195: null-context slot-ref continuations of 00090520/00090C10 (receipts, 009308D0/0092E0D0).
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "prim/startup_slot_ref_release.rs"]
pub(crate) mod startup_slot_ref_release;
#[path = "abi/startup_mode_two_uniforms_facade.rs"]
pub(crate) mod startup_mode_two_uniforms;
#[path = "effects/startup_mode_two_particles.rs"]
mod startup_mode_two_particles;
#[allow(dead_code)] // Auxiliary and acquired-image consumers are gated by title startup.
mod sched;
pub(crate) use sv_frame::startup_regular_targets;
#[path = "post/startup_taa_transient_pair.rs"]
mod startup_taa_transient_pair;
#[allow(dead_code)] // Auxiliary and acquired-image consumers are gated by title startup.
#[path = "post/startup_display_direct.rs"]
pub(crate) mod startup_display_direct;
#[path = "post/startup_display_context.rs"]
pub(crate) mod startup_display_context;
#[path = "post/startup_deferred_frame_targets.rs"]
pub(crate) mod startup_deferred_frame_targets;
#[allow(dead_code)] // Auxiliary and acquired-image consumers are gated by title startup.
#[path = "post/startup_deferred_lighting_targets.rs"]
pub(crate) mod startup_deferred_lighting_targets;
#[allow(dead_code)] // Auxiliary and acquired-image consumers are gated by title startup.
#[path = "post/startup_luminance_pyramid.rs"]
pub(crate) mod startup_luminance_pyramid;
#[path = "post/startup_freeze_frame.rs"]
mod startup_freeze_frame;
#[allow(dead_code)] // Individual consumers are attached at their engine producers.
#[path = "post/startup_luminance_resources.rs"]
pub(crate) mod startup_luminance_resources;
#[allow(dead_code)] // Typed bindings are consumed by the corresponding frame producers.
#[path = "post/startup_display_direct_suffix.rs"]
pub(crate) mod startup_display_direct_suffix;

#[allow(dead_code)] // Auxiliary and acquired-image consumers are gated by title startup.
#[path = "vkcore/startup_targets.rs"]
mod startup_targets;
#[path = "effects/startup_turbulent_displace.rs"]
mod startup_turbulent_displace;
#[allow(dead_code)] // EntityMask recipes are consumed at the later ApplyFog draw.
#[path = "effects/startup_entity_mask.rs"]
mod startup_entity_mask;
#[path = "post/startup_transient_a9_aa.rs"]
mod startup_transient_a9_aa;
#[allow(dead_code)] // Ordinary UI draws await the live renderer hook.
#[path = "ui/startup_ui_draw.rs"]
mod startup_ui_draw;
#[allow(dead_code)] // Installed only at a witnessed ordinary cache and draw cut.
#[path = "ui/startup_ui_ingress.rs"]
mod startup_ui_ingress;
#[allow(dead_code)] // UI materials are selected by the ordered draw hook.
#[path = "ui/startup_ui_material.rs"]
mod startup_ui_material;
#[allow(dead_code)] // Mesh cache publication belongs to the title producer.
#[path = "ui/startup_ui_mesh.rs"]
mod startup_ui_mesh;
#[allow(dead_code)] // The regular UI prepass owns the mounted blit pair.
#[path = "ui/startup_ui_prepass_shader.rs"]
mod startup_ui_prepass_shader;
#[path = "ui/startup_ui_texture.rs"]
mod startup_ui_texture;

// Stream node readers and decode/upload assets: sv-stream-bridge (r152: no streaming owner).
pub(crate) use sv_stream_bridge::startup_archive_stream;
pub(crate) use sv_stream_bridge::startup_full_effect_io;
pub(crate) use sv_stream_bridge::startup_stream_nodes;
pub(crate) use sv_stream_bridge::stream_decode;
pub(crate) use sv_stream_bridge::stream_upload;
pub(crate) use sv_vkcore::startup_vk_map_state_keys;
pub(crate) use sv_vkcore::startup_default_clear;
pub(crate) use sv_vkcore::startup_fixed_state_presets;
pub(crate) use sv_vkcore::startup_scene_mips;
pub(crate) use sv_vkcore::vk_buffers;
pub(crate) use sv_vkcore::vk_device;
pub(crate) use sv_vkcore::vk_formats;
pub(crate) use sv_vkcore::vk_targets;
pub(crate) use sv_vkcore::vk_upload;
pub(crate) use sv_vkcore::vk_upload_ring;
pub(crate) use sv_core::startup_core_backing;
pub(crate) use sv_core::startup_core_win32;
pub(crate) use sv_core::startup_guard_log;
pub(crate) use sv_core::startup_title_memory;
pub(crate) use sv_core::startup_core_win32::provider_export;

/// Export facade: a cdylib only exports `no_mangle` symbols defined in this crate.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_startup_resource_arena_backing(
    bytes: usize,
    excluded_bytes: usize,
) -> usize {
    sv_core::startup_resource_arena::backing(bytes, excluded_bytes)
}

/// Releases the exact range at the stock teardown after its consumers retire.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_release_startup_resource_arena_backing(
    base: usize,
    bytes: usize,
) -> u32 {
    sv_core::startup_resource_arena::release_backing(base, bytes)
}

/// Engine CPU heap slab owner for `0847EC30` (see `sv_core::startup_heap_slab`).
/// `bump` is the engine cell `[0AAF1C00]` holding the requested base, `out` is
/// the stack cell the stock code reads the mapped base from. Returns 1 when
/// the slab is claimed and `*out` is set, 0 for the stock failure edge.
///
/// # Safety
/// `bump` and `out` must be the title's valid, writable 8-byte cells.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_engine_heap_slab(
    bytes: usize,
    kind: u32,
    bump: *const usize,
    out: *mut usize,
) -> u32 {
    if bump.is_null() || out.is_null() {
        return 0;
    }
    let hint = unsafe { bump.read() };
    let witness = startup_witness_trace::heap_slab_claim(hint, bytes, kind);
    match sv_core::startup_heap_slab::claim(hint, bytes, kind) {
        Ok(base) => {
            unsafe { out.write(base) };
            if let Some((hit, tid)) = witness {
                startup_witness_trace::emit(
                    "g14",
                    sv_core::sym!("HeapSlabSuccess") as u32,
                    "heap_slab_rejoin",
                    format_args!("tid={tid:x} hit={hit:x} phase=out_published ptr={base:016x}"),
                );
            }
            1
        }
        Err(error) => {
            eprintln!("SkylineVice heap slab {hint:#x}+{bytes:#x} rejected: {error:?}");
            0
        }
    }
}

/// Return an application-content error when both metadata files are absent.
///
/// # Safety
/// The title must pass the original application's integer output pointer.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64-unwind" fn skylinevice_read_app_parameter(
    index: u32,
    output: *mut i32,
) -> i32 {
    if let Err(message) = sv_core::startup_symbols::verify_runtime() {
        eprintln!("SkylineVice startup symbols: {message}");
        std::process::abort();
    }
    const CONTENT_NOT_FOUND: i32 = 0x80D90005_u32 as i32;
    const CONTENT_UNAVAILABLE: i32 = 0x80D90001_u32 as i32;
    const FILE_NOT_FOUND: i32 = 0x80020002_u32 as i32;
    type Reachability = unsafe extern "sysv64-unwind" fn(*const c_char) -> i32;
    type GetParameter = unsafe extern "sysv64-unwind" fn(u32, *mut i32) -> i32;

    unsafe {
        // AnyPS5 provider DLLs or KytyPS5 HLE (sv_core::startup_core_win32::provider_export).
        let parameter = provider_export(c"libSceAppContent.prx", c"99b82IKXpH4");
        if parameter.is_null() {
            return CONTENT_UNAVAILABLE;
        }
        let parameter = std::mem::transmute::<*const c_void, GetParameter>(parameter);
        if (1..=4).contains(&index) && !output.is_null() {
            let check = provider_export(c"libkernel.prx", c"uWyW3v98sU4");
            if !check.is_null() {
                let check = std::mem::transmute::<*const c_void, Reachability>(check);
                if check(c"/app0/sce_sys/param.json".as_ptr()) == FILE_NOT_FOUND
                    && check(c"/app0/sce_sys/param.sfo".as_ptr()) == FILE_NOT_FOUND
                {
                    return CONTENT_NOT_FOUND;
                }
            }
        }
        parameter(index, output)
    }
}

#[cfg(all(windows, target_arch = "x86_64"))]
#[allow(dead_code)] // Typed recipes are lowered when their frame producer is attached.
#[path = "post/startup_deferred_cpu_recipes.rs"]
mod startup_deferred_cpu_recipes;

#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "post/deferred_lookup_vk.rs"]
mod deferred_lookup_vk;

#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "post/particle_append_clear_vk.rs"]
mod particle_append_clear_vk;

#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "post/startup_deferred_declarations.rs"]
mod startup_deferred_declarations;
#[path = "post/startup_deferred_tiled.rs"]
mod startup_deferred_tiled;
#[path = "post/startup_deferred_tiled_vk.rs"]
mod startup_deferred_tiled_vk;
#[path = "post/startup_deferred_tiled_bounds.rs"]
mod startup_deferred_tiled_bounds;
#[path = "post/startup_deferred_tiled_masks.rs"]
mod startup_deferred_tiled_masks;
#[path = "post/startup_deferred_tiled_laser_fallback.rs"]
mod startup_deferred_tiled_laser_fallback;
#[path = "sched/startup_row180_completion.rs"]
mod startup_row180_completion;

#[cfg(all(windows, target_arch = "x86_64"))]
#[allow(dead_code)] // Typed recipes are selected at the deferred tiled render producers.
#[path = "post/startup_deferred_tiled_cpu.rs"]
mod startup_deferred_tiled_cpu;

#[cfg(all(windows, target_arch = "x86_64"))]
#[allow(dead_code)] // Typed bindings are consumed by the corresponding frame producers.
#[path = "post/startup_deferred_lighting_buffers.rs"]
mod startup_deferred_lighting_buffers;

