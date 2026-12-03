#![cfg(all(windows, target_arch = "x86_64"))]

use std::ffi::{c_char, c_void};
use std::sync::OnceLock;

mod audio_out2;
mod startup_audioout_adapter;
mod display;
#[allow(dead_code)] // Only the startup control is admitted by the title.
mod engine_streaming;
#[allow(dead_code)] // Context readers after the legacy descriptor guard are untranslated.
mod renderer_context;
mod frame_primary;
mod renderer_memory;
mod renderer_output;
mod renderer_resources;
pub mod startup_apr_bank;
mod startup_bink;
mod startup_blur_resources;
mod startup_blurred_edges;
mod startup_bloom;
#[allow(dead_code)] // Callback rendering is behind the scene-target boundary.
mod startup_callback_render;
mod startup_core_win32;
mod startup_frame_pacing;
mod startup_frame_projection;
mod startup_frame_work;
mod startup_vk_map_state_keys;
mod startup_sched_ambient_upload;
mod startup_sched_claim_uimap;
#[allow(dead_code)] // Some coverage and attachment variants remain guarded.
mod startup_clear;
mod startup_composition;
mod startup_default_clear;
mod startup_deadeye_targets;
mod startup_decoration_resources;
mod startup_default_tail;
#[allow(dead_code)] // The general 2D batch API is retained for later producers.
mod startup_default_textures;
mod startup_texture_compression;
mod startup_txd_layout;
mod startup_txd_view;
#[allow(dead_code)] // Sampled binding consumers are still guarded.
mod startup_txd_views;
#[allow(dead_code)] // Native stage and semantic consumers are still guarded.
mod startup_effect_db;
#[allow(dead_code)] // Retained reflection and side data await native shader consumers.
mod startup_effect_readiness;
mod startup_effect_semantics;
mod startup_effect_host;
mod startup_font_atlas;
#[allow(dead_code)] // Footage binding consumes these recipes after startup.
mod startup_footage;
#[allow(dead_code)] // Submission and retirement consumers remain guarded.
mod startup_frame_commands;
mod startup_frame_capture;
mod startup_job_im_resources;
mod startup_slot_buffer;
mod startup_curve_textures;
mod startup_scene_default_colors;
mod startup_frame_end_timing;
#[allow(dead_code)] // Presentation is admitted only at the translated title frame-end.
mod startup_frame_output;
mod startup_im_resources;
mod startup_input;
mod startup_output;
mod startup_title_memory;
mod startup_guard_log;
mod startup_archive_mount;
mod startup_scene_registry;
mod startup_output_state;
mod startup_fixed_state_presets;
mod startup_worker_context;
mod startup_catalog_access;
mod startup_transient_access;
#[cfg(all(windows, target_arch = "x86_64"))]
mod startup_upscale;
mod startup_scene_mips;
#[allow(dead_code)] // Root update and bind producers remain guarded.
mod startup_post_default_roots;
mod startup_postfx_aces;
mod startup_postfx_aces_volume;
mod startup_postfx_history_pair;
mod startup_row179_image_recipes;
mod startup_row179_postfx;
mod startup_row179_lens;
#[allow(dead_code)] // The selected spline bake still needs its native recorder.
mod startup_postfx_splines;
mod startup_postfx_lut_resources;
mod startup_presets;
mod startup_qr_resources;
mod startup_standard_rdp;
mod startup_visibility_buffer;
mod startup_map_effects;
mod startup_lod_resources;
mod startup_frame_record_buffer;
mod startup_row180_arena_consumers;
mod startup_row180_default_buffer;

mod startup_row180_ph_g2;
mod startup_row180_ph_g3;
mod startup_row180_c08fix;
mod startup_row180_ph_g5;
mod startup_row180_descriptor_banks;
mod startup_row180_tiled_buffers;
mod startup_row180_tiled_raw_buffers;
mod startup_row180_hair_global_buffers;
mod startup_row180_hair_key_banks;
mod startup_row180_subsurface_buffers;
mod startup_row180_nested_geometry;
mod startup_row180_semantic_fallback;
mod startup_row180_uint16_three_lane;
mod startup_row180_post_depth_mode7;
mod startup_named_scope_registry;
mod startup_row180_named_scopes;
// Primitive owners (target/integ-prim-report.md). Shared engine-format table
// first; viewlists before its producers; teardown order in retire_prim_owners.
#[allow(dead_code)] // Depth/view-type helpers await their attachment owners.
mod startup_prim_formats;
mod startup_postgroup;
mod startup_postgroup_map;
#[allow(dead_code)] // Lanes/recipes are wired per producer as readers are lowered.
mod startup_prim_viewlists;
mod startup_ui_deferred_views;
mod startup_ui_shader_fuse;
#[allow(dead_code)] // No retail route enrolled yet (handoff-prim-textureview.md).
mod startup_prim_textureview;
#[allow(dead_code)] // ADMISSIONS empty; reached through the raw-view dispatcher.
mod startup_prim_typedgrid;
#[cfg(all(windows, target_arch = "x86_64"))]
mod startup_ambient_compute;
#[cfg(all(windows, target_arch = "x86_64"))]
mod startup_ambient_sky;
mod startup_postgroup_sites;
#[allow(dead_code)] // acquire/status are the API for not-yet-lowered binders.
mod startup_prim_rawview;
#[cfg(all(windows, target_arch = "x86_64"))]
mod startup_prim_bindreaders;
#[allow(dead_code)]
mod startup_prim_keyedtarget;
mod startup_row180_c07c08;
#[allow(dead_code)]
mod startup_prim_texfamily;
#[allow(dead_code)] // C06–C09 census only; strict TexFamily admission stays detached.
mod startup_row180_c06c09;
mod startup_row180_c06c09_readers;
mod startup_row180_c08_readers;
mod startup_row180_c08_triple;
mod startup_row180_c08_post;
#[allow(dead_code)]
mod startup_prim_misc;
mod startup_rawview_pool;
mod startup_row180_next4;
mod startup_crenderer_init;
mod startup_reader_chokes;
mod startup_reader_draws;
#[path = "startup_menu_providers.rs"]
mod startup_ui_menu_graphics;
mod startup_menu_providers {
    pub(crate) use crate::startup_ui_menu_graphics::register_menu_providers;
}
// Compiled for fixtures/export; the typed publisher is not installed in retail.
mod startup_sf_publish;
mod startup_row181_rest;
mod startup_row181_terrain_consumers;
mod startup_row181_terrain_copy;
mod startup_row181_terrain_compute;
mod startup_row189_rest;
mod startup_row180_c26;
mod startup_row180_c26_planner;
#[cfg(all(windows, target_arch = "x86_64"))]
mod startup_toolkit_ops;
#[path = "startup_row180_tailA.rs"]
mod startup_row180_tail_a;
#[cfg(all(windows, target_arch = "x86_64"))]
mod startup_frame_completion;
#[cfg(all(windows, target_arch = "x86_64"))]
mod startup_cmd_recorders;
// Compiled for fixtures/export; the retail lane entry remains with cmd_recorders.
#[cfg(all(windows, target_arch = "x86_64"))]
#[allow(dead_code)]
mod startup_lane_tickets;
mod startup_row181_indices;
mod startup_row181_vertices;
mod startup_row189_vfx_vbuffer;
mod startup_row180_render_family;
#[allow(dead_code)]
mod startup_row180_gpu_scratch;
mod startup_row180_rotating_banks;
#[cfg(windows)]
mod startup_depth_pyramid_companion;
mod startup_row180_synthesized_buffers;
mod startup_row180_mode2_buffers;
mod startup_row180_bvh_markers;
mod startup_deferred_graph_records;
mod startup_row180_stride_two;
mod startup_row180_record_operations;
mod startup_mode2_geometry;
#[cfg(all(windows, target_arch = "x86_64"))]
mod startup_geometry_rotation;
#[allow(dead_code)] // Native consumers hold the buffer owners when their draws are translated.
mod startup_renderer_default_geometry;
mod startup_local_exposure_images;
mod startup_claim_uimap;
mod startup_weathering;
mod startup_ped_skinning;
mod startup_taa2;
mod startup_screen_trail;
#[allow(dead_code)] // The native weathering draw and teardown are still guarded.
mod startup_weathering_volume;
mod startup_map_banks;
mod startup_map_states;
mod startup_meshlet_tessellation;
mod startup_preset_effect;
mod startup_full_rotating_buffer;
mod startup_full_zero_constant;
mod startup_meshlet_resources;
#[allow(dead_code)] // Recording and CPU mapping consumers remain guarded.
mod startup_row189_shell;
#[allow(dead_code)] // Installed by the combined particle startup and consumer cuts.
mod startup_particle_state;
mod startup_row189_resources;
mod startup_projected_decals;
mod startup_mode_two_uniforms;
mod startup_mode_two_particles;
mod startup_mode2_structured_bank;
#[allow(dead_code)] // Auxiliary and acquired-image consumers are gated by title startup.
mod startup_targets;
mod startup_turbulent_displace;
#[allow(dead_code)] // EntityMask recipes are consumed at the later ApplyFog draw.
mod startup_entity_mask;
mod startup_transient_a9_aa;
#[allow(dead_code)] // Ordinary UI draws await the live renderer hook.
mod startup_ui_draw;
#[allow(dead_code)] // Installed only at a witnessed ordinary cache and draw cut.
mod startup_ui_ingress;
#[allow(dead_code)] // UI materials are selected by the ordered draw hook.
mod startup_ui_material;
#[allow(dead_code)] // Mesh cache publication belongs to the title producer.
mod startup_ui_mesh;
#[allow(dead_code)] // The regular UI prepass owns the mounted blit pair.
mod startup_ui_prepass_shader;
#[allow(dead_code)] // Allocation and GPU binding consumers remain behind the startup gate.
mod streaming_memory;
#[allow(dead_code)] // Title GPU consumers still need verified streaming layouts.
mod stream_decode;
#[allow(dead_code)] // Title GPU consumers still need verified streaming layouts.
mod stream_upload;
mod vk_buffers;
mod vk_device;
mod vk_formats;
mod vk_targets;
mod vk_upload;
mod vk_upload_ring;
mod startup_ui_texture;

const BASE: usize = 0xFA00000000;
const BYTES: usize = 20 * 1024 * 1024;
const GRANULE: usize = 16 * 1024;
const PAGE_READWRITE: u32 = 0x04;

type Contains = unsafe extern "C" fn(*const c_void, usize) -> bool;
type Claim = unsafe extern "C-unwind" fn(*const c_void, usize);
type Commit = unsafe extern "C-unwind" fn(*mut c_void, usize, u32, usize);

pub(crate) use startup_core_win32::{GetModuleHandleA, GetProcAddress};

fn commit_engine_backing() -> usize {
    // The matched Windows loader has already reserved this address space. Use
    // its host range tracker for the claim and Windows placeholder transition.
    unsafe {
        let host = GetModuleHandleA(c"libc.prx".as_ptr());
        if host.is_null() {
            return 0;
        }
        let contains = GetProcAddress(host, c"yW6EkY1-BUI".as_ptr());
        let claim = GetProcAddress(host, c"mg0dlzkFZtU".as_ptr());
        let commit = GetProcAddress(host, c"zzm++CV28Xs".as_ptr());
        if contains.is_null() || claim.is_null() || commit.is_null() {
            return 0;
        }
        let contains = std::mem::transmute::<*const c_void, Contains>(contains);
        let claim = std::mem::transmute::<*const c_void, Claim>(claim);
        let commit = std::mem::transmute::<*const c_void, Commit>(commit);
        let base = BASE as *mut c_void;
        if !contains(base, BYTES) {
            return 0;
        }
        claim(base, BYTES);
        commit(base, BYTES, PAGE_READWRITE, GRANULE);
    }
    BASE
}

/// The title initializes and publishes its own allocator after this call.
#[unsafe(no_mangle)]
pub extern "sysv64-unwind" fn skylinevice_startup_arena_backing() -> *mut c_void {
    static BACKING: OnceLock<usize> = OnceLock::new();
    *BACKING.get_or_init(commit_engine_backing) as *mut c_void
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
mod startup_deferred_cpu_recipes;

#[cfg(all(windows, target_arch = "x86_64"))]
mod startup_deferred_declarations;
mod startup_deferred_tiled;
mod startup_row180_completion;

#[cfg(all(windows, target_arch = "x86_64"))]
#[allow(dead_code)] // Typed recipes are selected at the deferred tiled render producers.
mod startup_deferred_tiled_cpu;

#[cfg(all(windows, target_arch = "x86_64"))]
#[allow(dead_code)] // Typed bindings are consumed by the corresponding frame producers.
mod startup_deferred_lighting_buffers;

/// Root owners consulted by the raw-view primitive (`0135DB40`). Idempotent.
fn register_prim_root_resolvers() -> anyhow::Result<()> {
    startup_frame_work::register(startup_frame_work::FrameWork {
        decoration_owner: || {
            startup_decoration_resources::skylinevice_decoration_resources_owner
                .load(std::sync::atomic::Ordering::Acquire)
        },
    });
    startup_prim_texfamily::register_upload_observers(
        startup_reader_chokes::tracked_upload_layout,
        |image, handle, layout| match layout {
            Some(layout) => startup_reader_chokes::adopt_layout(
                image, handle, layout,
                ash::vk::PipelineStageFlags2::ALL_TRANSFER,
                ash::vk::AccessFlags2::TRANSFER_WRITE,
            ),
            None => startup_reader_chokes::adopt_partial_upload(image, handle),
        },
    );
    startup_prim_texfamily::register_retirement_observers(
        |image, backing, vk_image| {
            startup_ui_texture::retire_backing(image, backing);
            if let Err(error) = startup_reader_chokes::forget_vk_image(image, vk_image) {
                eprintln!("SkylineVice retire reader image layout: {error:#}");
            }
        },
        |image| {
            if let Err(error) = startup_reader_chokes::retire_image(image) {
                eprintln!("SkylineVice retire reader image state: {error:#}");
            }
            startup_ui_texture::retire_all(image);
        },
    );
    startup_prim_rawview::register_root_resolver(prim_row252_root)?;
    startup_row181_rest::register_terrain_root_resolver()
}

/// Row-252 placement as a raw-view root owner: a guest backing (`root`) that
/// the placement owner placed as a native buffer. Pass-free lookup (stock
/// view construction happens outside a pass); the clone is the lease.
fn prim_row252_root(image: usize, root: usize) -> Option<startup_prim_rawview::RootBacking> {
    if unsafe { startup_row181_terrain_consumers::is_page_table_root(image, root) } {
        return None; // BA58 is validated and claimed only by the specialized terrain resolver.
    }
    if let Some(keyed) = startup_row180_c07c08::keyed_buffer_root(image, root) {
        return Some(keyed);
    }
    use crate::startup_output::startup_transient_transition::row252_placement as p;
    let t = p::find_placed_transient(image as *const u8, p::TransientKey::Guest { backing: root })
        .ok()
        .flatten()?;
    let p::PlacedHandle::Buffer { buffer, size } = t.handle else {
        return None;
    };
    Some(startup_prim_rawview::RootBacking {
        buffer,
        base: 0,
        size,
        generation: t.generation,
        lease: std::sync::Arc::new(t),
    })
}

/// Device teardown for the primitive owners, alias-before-root:
/// raw views (aliases of row-252/typed-grid roots) -> texture views ->
/// viewlists publications -> misc aliases/roots -> typed-grid aliases/roots ->
/// keyed-target buffers -> texfamily records/state/backings.
/// Called with the device idle; returns whether any owner held objects.
fn retire_prim_owners(device: &ash::Device) -> bool {
    let mut live = startup_prim_rawview::retire_device();
    live |= startup_row180_c08_triple::retire_device();
    live |= startup_prim_textureview::retire_device();
    live |= startup_ui_deferred_views::retire_device();
    live |= startup_prim_viewlists::retire_device();
    live |= startup_targets::startup_row189_visibility_attachment::retire_device();
    live |= startup_row189_rest::retire_device();
    live |= startup_prim_misc::retire_device(device);
    live |= startup_rawview_pool::retire_device(device);
    live |= startup_row180_next4::retire_device();
    live |= startup_ui_menu_graphics::retire_device();
    live |= startup_ambient_compute::retire_device();
    live |= startup_prim_typedgrid::retire_device();
    live |= startup_postgroup_sites::retire_device();
    live |= startup_row180_tail_a::retire_device();
    live |= startup_row180_c26::retire_device();
    live |= startup_row180_c26_planner::retire_device();
    live |= startup_row181_rest::retire_terrain_pages();
    live |= startup_prim_keyedtarget::retire_device();
    startup_targets::startup_row181_river::drain();
    live |= startup_prim_texfamily::retire_device();
    live
}
