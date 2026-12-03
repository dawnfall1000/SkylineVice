#![cfg(all(windows, target_arch = "x86_64"))]

use std::ffi::{c_char, c_void};
#[path = "abi/startup_arena_composition.rs"]
mod startup_arena_composition;
#[path = "sched/startup_row180_smh_bridge.rs"]
mod startup_row180_smh_bridge;
#[path = "sched/startup_row252_views.rs"]
mod startup_row252_views;
#[path = "sched/startup_row252_prim_roots.rs"]
mod startup_row252_prim_roots;
#[path = "sched/startup_sched_reader_hooks.rs"]
mod startup_sched_reader_hooks;
#[path = "prim/startup_prim_agcdirect.rs"]
mod startup_prim_agcdirect;

#[path = "av/audio_out2.rs"]
mod audio_out2;
#[path = "av/startup_audioout_adapter.rs"]
mod startup_audioout_adapter;
#[path = "av/display.rs"]
mod display;
#[allow(dead_code)] // Only the startup control is admitted by the title.
#[path = "stream/engine_streaming.rs"]
mod engine_streaming;
#[allow(dead_code)] // Context readers after the legacy descriptor guard are untranslated.
#[path = "frame/renderer_context.rs"]
mod renderer_context;
#[path = "frame/frame_primary.rs"]
mod frame_primary;
#[allow(dead_code)] // Installed after the live regular callback selection is captured.
#[path = "frame/startup_regular_pass.rs"]
mod startup_regular_pass;
#[path = "effects/startup_geometry_arena.rs"]
mod startup_geometry_arena;
#[path = "abi/renderer_output.rs"]
mod renderer_output;
#[path = "abi/renderer_resources.rs"]
mod renderer_resources;
#[path = "stream/startup_apr_bank.rs"]
pub mod startup_apr_bank;
#[path = "ui/startup_bink.rs"]
mod startup_bink;
#[path = "post/startup_blur_resources.rs"]
mod startup_blur_resources;
#[path = "post/startup_blurred_edges.rs"]
mod startup_blurred_edges;
#[path = "post/startup_bloom.rs"]
mod startup_bloom;
#[allow(dead_code)] // Callback rendering is behind the scene-target boundary.
#[path = "frame/startup_callback_render.rs"]
mod startup_callback_render;
#[path = "frame/startup_frame_pacing.rs"]
mod startup_frame_pacing;
#[path = "frame/startup_frame_projection.rs"]
mod startup_frame_projection;
#[path = "frame/startup_frame_work.rs"]
mod startup_frame_work;
#[path = "vkcore/startup_vk_map_state_keys.rs"]
mod startup_vk_map_state_keys;
#[path = "sched/startup_sched_ambient_upload.rs"]
mod startup_sched_ambient_upload;
#[path = "sched/startup_sched_claim_uimap.rs"]
mod startup_sched_claim_uimap;
#[allow(dead_code)] // Some coverage and attachment variants remain guarded.
#[path = "frame/startup_clear.rs"]
mod startup_clear;
#[path = "post/startup_composition.rs"]
mod startup_composition;
#[path = "frame/startup_default_clear.rs"]
mod startup_default_clear;
#[path = "vkcore/startup_deadeye_targets.rs"]
mod startup_deadeye_targets;
#[path = "post/startup_decoration_resources.rs"]
mod startup_decoration_resources;
#[path = "effects/startup_default_tail.rs"]
mod startup_default_tail;
#[allow(dead_code)] // The general 2D batch API is retained for later producers.
#[path = "effects/startup_default_textures.rs"]
mod startup_default_textures;
#[path = "post/startup_texture_compression.rs"]
mod startup_texture_compression;
#[path = "stream/startup_txd_layout.rs"]
mod startup_txd_layout;
#[path = "prim/startup_txd_view.rs"]
mod startup_txd_view;
#[allow(dead_code)] // Sampled binding consumers are still guarded.
#[path = "prim/startup_txd_views.rs"]
mod startup_txd_views;
#[allow(dead_code)] // Native stage and semantic consumers are still guarded.
#[path = "effects/startup_effect_db.rs"]
mod startup_effect_db;
#[allow(dead_code)] // Retained reflection and side data await native shader consumers.
#[path = "effects/startup_effect_readiness.rs"]
mod startup_effect_readiness;
#[path = "effects/startup_effect_semantics.rs"]
mod startup_effect_semantics;
#[path = "effects/startup_effect_host.rs"]
mod startup_effect_host;
#[path = "ui/startup_font_atlas.rs"]
mod startup_font_atlas;
#[allow(dead_code)] // Footage binding consumes these recipes after startup.
#[path = "vkcore/startup_footage.rs"]
mod startup_footage;
#[allow(dead_code)] // Submission and retirement consumers remain guarded.
#[path = "frame/startup_frame_commands.rs"]
mod startup_frame_commands;
#[path = "frame/startup_frame_capture.rs"]
mod startup_frame_capture;
#[path = "post/startup_job_im_resources.rs"]
mod startup_job_im_resources;
#[path = "effects/startup_slot_buffer.rs"]
mod startup_slot_buffer;
#[path = "effects/startup_curve_textures.rs"]
mod startup_curve_textures;
#[path = "vkcore/startup_scene_default_colors.rs"]
mod startup_scene_default_colors;
#[path = "frame/startup_frame_end_timing.rs"]
mod startup_frame_end_timing;
#[allow(dead_code)] // Presentation is admitted only at the translated title frame-end.
mod startup_frame_output;
#[path = "post/startup_im_resources.rs"]
mod startup_im_resources;
#[path = "av/startup_input.rs"]
mod startup_input;
#[path = "abi/startup_eager_texture_host.rs"]
mod startup_eager_texture_host;
mod startup_output;
#[path = "stream/startup_archive_stream.rs"]
mod startup_archive_stream;
#[path = "stream/startup_full_effect_io.rs"]
mod startup_full_effect_io;
#[path = "stream/startup_header_reads.rs"]
mod startup_header_reads;
#[path = "stream/startup_stream_scratch.rs"]
mod startup_stream_scratch;
#[path = "stream/startup_texture_io.rs"]
mod startup_texture_io;
#[path = "prim/startup_txd_ingress.rs"]
mod startup_txd_ingress;
#[path = "abi/startup_stream_entry.rs"]
mod startup_stream_entry;
#[path = "frame/startup_scene_retire.rs"]
mod startup_scene_retire;
#[path = "abi/startup_archive_mount.rs"]
mod startup_archive_mount;
#[path = "frame/startup_regular_blit_state.rs"]
mod startup_regular_blit_state;
#[path = "post/startup_post_vertex_layout.rs"]
mod startup_post_vertex_layout;
#[path = "frame/startup_scene_registry.rs"]
mod startup_scene_registry;
#[path = "abi/startup_output_state.rs"]
mod startup_output_state;
#[path = "vkcore/startup_fixed_state_presets.rs"]
mod startup_fixed_state_presets;
#[path = "abi/startup_worker_context.rs"]
mod startup_worker_context;
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "post/startup_upscale.rs"]
mod startup_upscale;
#[path = "vkcore/startup_scene_mips.rs"]
mod startup_scene_mips;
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
#[path = "frame/startup_standard_rdp.rs"]
mod startup_standard_rdp;
#[path = "effects/startup_visibility_buffer.rs"]
mod startup_visibility_buffer;
#[path = "sched/startup_map_effects.rs"]
mod startup_map_effects;
#[path = "vkcore/startup_lod_resources.rs"]
mod startup_lod_resources;
#[path = "frame/startup_frame_record_buffer.rs"]
mod startup_frame_record_buffer;
#[path = "sched/startup_row180_arena_consumers.rs"]
mod startup_row180_arena_consumers;
#[path = "sched/startup_row180_default_buffer.rs"]
mod startup_row180_default_buffer;

#[path = "sched/startup_row180_ph_g2.rs"]
mod startup_row180_ph_g2;
#[path = "sched/startup_row180_ph_g3.rs"]
mod startup_row180_ph_g3;
#[path = "sched/startup_row180_c08fix.rs"]
mod startup_row180_c08fix;
#[path = "sched/startup_row180_ph_g5.rs"]
mod startup_row180_ph_g5;
#[path = "sched/startup_row180_descriptor_banks.rs"]
mod startup_row180_descriptor_banks;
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
#[path = "sched/startup_row180_post_depth_mode7.rs"]
mod startup_row180_post_depth_mode7;
#[path = "frame/startup_named_scope_registry.rs"]
mod startup_named_scope_registry;
#[path = "sched/startup_row180_named_scopes.rs"]
mod startup_row180_named_scopes;
// Primitive owners (target/integ-prim-report.md). Shared engine-format table
// first; viewlists before its producers; teardown order in retire_prim_owners.
#[allow(dead_code)] // Depth/view-type helpers await their attachment owners.
#[path = "sched/startup_postgroup.rs"]
mod startup_postgroup;
#[path = "sched/startup_postgroup_map.rs"]
mod startup_postgroup_map;
#[allow(dead_code)] // Lanes/recipes are wired per producer as readers are lowered.
#[path = "prim/startup_prim_viewlists.rs"]
mod startup_prim_viewlists;
#[path = "ui/startup_ui_deferred_views.rs"]
mod startup_ui_deferred_views;
#[path = "ui/startup_ui_shader_fuse.rs"]
mod startup_ui_shader_fuse;
#[allow(dead_code)] // No retail route enrolled yet (handoff-prim-textureview.md).
#[path = "prim/startup_prim_textureview.rs"]
mod startup_prim_textureview;
#[allow(dead_code)] // ADMISSIONS empty; reached through the raw-view dispatcher.
#[path = "prim/startup_prim_typedgrid.rs"]
mod startup_prim_typedgrid;
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "post/startup_ambient_compute.rs"]
mod startup_ambient_compute;
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "post/startup_ambient_sky.rs"]
mod startup_ambient_sky;
#[path = "sched/startup_postgroup_sites.rs"]
mod startup_postgroup_sites;
#[allow(dead_code)] // acquire/status are the API for not-yet-lowered binders.
#[path = "prim/startup_prim_rawview.rs"]
mod startup_prim_rawview;
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "prim/startup_prim_bindreaders.rs"]
mod startup_prim_bindreaders;
#[allow(dead_code)]
#[path = "prim/startup_prim_keyedtarget.rs"]
mod startup_prim_keyedtarget;
#[path = "sched/startup_row180_c07c08.rs"]
mod startup_row180_c07c08;
#[allow(dead_code)]
#[path = "prim/startup_prim_texfamily.rs"]
mod startup_prim_texfamily;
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
#[allow(dead_code)]
#[path = "prim/startup_prim_misc.rs"]
mod startup_prim_misc;
#[path = "prim/startup_rawview_pool.rs"]
mod startup_rawview_pool;
#[path = "sched/startup_row180_next4.rs"]
mod startup_row180_next4;
mod startup_crenderer_init;
#[path = "prim/startup_reader_chokes.rs"]
mod startup_reader_chokes;
#[path = "prim/startup_reader_draws.rs"]
mod startup_reader_draws;
#[path = "ui/startup_menu_providers.rs"]
mod startup_ui_menu_graphics;
mod startup_menu_providers {
    pub(crate) use crate::startup_ui_menu_graphics::register_menu_providers;
}
// Compiled for fixtures/export; the typed publisher is not installed in retail.
#[path = "ui/startup_sf_publish.rs"]
mod startup_sf_publish;
#[path = "sched/startup_row181_rest.rs"]
mod startup_row181_rest;
#[path = "sched/startup_row181_terrain_consumers.rs"]
mod startup_row181_terrain_consumers;
#[path = "sched/startup_row181_terrain_copy.rs"]
mod startup_row181_terrain_copy;
#[path = "sched/startup_row181_terrain_compute.rs"]
mod startup_row181_terrain_compute;
#[path = "sched/startup_row189_rest.rs"]
mod startup_row189_rest;
#[path = "sched/startup_row180_c26.rs"]
mod startup_row180_c26;
#[path = "sched/startup_row180_c26_planner.rs"]
mod startup_row180_c26_planner;
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "prim/startup_toolkit_ops.rs"]
mod startup_toolkit_ops;
#[path = "sched/startup_row180_tailA.rs"]
mod startup_row180_tail_a;
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "frame/startup_frame_completion.rs"]
mod startup_frame_completion;
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "frame/startup_cmd_recorders.rs"]
mod startup_cmd_recorders;
// Compiled for fixtures/export; the retail lane entry remains with cmd_recorders.
#[cfg(all(windows, target_arch = "x86_64"))]
#[allow(dead_code)]
#[path = "frame/startup_lane_tickets.rs"]
mod startup_lane_tickets;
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
#[path = "sched/startup_row180_rotating_banks.rs"]
mod startup_row180_rotating_banks;
#[cfg(windows)]
#[path = "vkcore/startup_depth_pyramid_companion.rs"]
mod startup_depth_pyramid_companion;
#[path = "sched/startup_row180_synthesized_buffers.rs"]
mod startup_row180_synthesized_buffers;
#[path = "sched/startup_row180_mode2_buffers.rs"]
mod startup_row180_mode2_buffers;
#[path = "sched/startup_row180_bvh_markers.rs"]
mod startup_row180_bvh_markers;
#[path = "post/startup_deferred_graph_records.rs"]
mod startup_deferred_graph_records;
#[path = "sched/startup_row180_stride_two.rs"]
mod startup_row180_stride_two;
#[path = "sched/startup_row180_record_operations.rs"]
mod startup_row180_record_operations;
#[path = "effects/startup_mode2_geometry.rs"]
mod startup_mode2_geometry;
#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "effects/startup_geometry_rotation.rs"]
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
#[path = "sched/startup_map_banks.rs"]
mod startup_map_banks;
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
#[allow(dead_code)] // Recording and CPU mapping consumers remain guarded.
#[path = "sched/startup_row189_shell.rs"]
mod startup_row189_shell;
#[allow(dead_code)] // Installed by the combined particle startup and consumer cuts.
#[path = "effects/startup_particle_state.rs"]
mod startup_particle_state;
#[path = "sched/startup_row189_resources.rs"]
mod startup_row189_resources;
#[path = "vkcore/startup_projected_decals.rs"]
mod startup_projected_decals;
#[path = "frame/startup_mode_two_uniforms.rs"]
mod startup_mode_two_uniforms;
#[path = "effects/startup_mode_two_particles.rs"]
mod startup_mode_two_particles;
#[path = "frame/startup_mode2_structured_bank.rs"]
mod startup_mode2_structured_bank;
#[allow(dead_code)] // Auxiliary and acquired-image consumers are gated by title startup.
mod sched;
#[path = "frame/startup_regular_targets.rs"]
pub(crate) mod startup_regular_targets;
#[allow(dead_code)] // Bound by the row 179 native startup and render cuts.
#[path = "post/startup_taa_resources.rs"]
pub(crate) mod startup_taa_resources;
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
#[allow(dead_code)] // Allocation and GPU binding consumers remain behind the startup gate.
#[path = "stream/streaming_memory.rs"]
mod streaming_memory;
#[allow(dead_code)] // Title GPU consumers still need verified streaming layouts.
#[path = "stream/stream_decode.rs"]
mod stream_decode;
#[allow(dead_code)] // Title GPU consumers still need verified streaming layouts.
#[path = "stream/stream_upload.rs"]
mod stream_upload;
#[path = "vkcore/vk_buffers.rs"]
mod vk_buffers;
#[path = "vkcore/vk_device.rs"]
mod vk_device;
#[path = "vkcore/vk_formats.rs"]
mod vk_formats;
#[path = "vkcore/vk_targets.rs"]
mod vk_targets;
#[path = "vkcore/vk_upload.rs"]
mod vk_upload;
#[path = "vkcore/vk_upload_ring.rs"]
mod vk_upload_ring;
#[path = "ui/startup_ui_texture.rs"]
mod startup_ui_texture;

pub(crate) use sv_core::startup_core_backing;
pub(crate) use sv_core::startup_core_win32;
pub(crate) use sv_core::startup_guard_log;
pub(crate) use sv_core::startup_title_memory;
pub(crate) use sv_core::startup_core_win32::{GetModuleHandleA, GetProcAddress};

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

/// Return an application-content error when both metadata files are absent.
///
/// # Safety
/// The title must pass the original application's integer output pointer.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64-unwind" fn skylinevice_read_app_parameter(
    index: u32,
    output: *mut i32,
) -> i32 {
    const CONTENT_NOT_FOUND: i32 = 0x80D90005_u32 as i32;
    const CONTENT_UNAVAILABLE: i32 = 0x80D90001_u32 as i32;
    const FILE_NOT_FOUND: i32 = 0x80020002_u32 as i32;
    type Reachability = unsafe extern "sysv64-unwind" fn(*const c_char) -> i32;
    type GetParameter = unsafe extern "sysv64-unwind" fn(u32, *mut i32) -> i32;

    unsafe {
        let content = GetModuleHandleA(c"libSceAppContent.prx".as_ptr());
        if content.is_null() {
            return CONTENT_UNAVAILABLE;
        }
        let parameter = GetProcAddress(content, c"99b82IKXpH4".as_ptr());
        if parameter.is_null() {
            return CONTENT_UNAVAILABLE;
        }
        let parameter = std::mem::transmute::<*const c_void, GetParameter>(parameter);
        let kernel = GetModuleHandleA(c"libkernel.prx".as_ptr());
        if !kernel.is_null() && (1..=4).contains(&index) && !output.is_null() {
            let check = GetProcAddress(kernel, c"uWyW3v98sU4".as_ptr());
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
#[path = "post/startup_deferred_declarations.rs"]
mod startup_deferred_declarations;
#[path = "post/startup_deferred_tiled.rs"]
mod startup_deferred_tiled;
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
