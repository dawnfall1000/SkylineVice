//! Arena wiring for the primitive owners. The producer order and alias-first
//! destruction order are part of the title's resource lifetime contract.

use crate::{
    startup_ambient_compute, startup_core_backing, startup_frame_work, startup_postgroup_sites,
    startup_prim_keyedtarget, startup_prim_misc, startup_prim_rawview, startup_prim_texfamily,
    startup_prim_textureview, startup_prim_typedgrid, startup_prim_viewlists, startup_rawview_pool,
    startup_reader_chokes, startup_row180_c08_triple, startup_row180_c26,
    startup_row180_c26_planner, startup_row180_next4, startup_row181_rest,
    startup_row189_rest, startup_row252_prim_roots, startup_sched_reader_hooks, startup_targets,
    startup_ui_deferred_views, startup_ui_texture,
};

/// Fixed provider tables (function pointers only, no state) that lower owners
/// call back into the composition through: UI host, post/effect services (the
/// one registry for the mounted effect catalog, shared by post and sched),
/// sched archive reads and the TXD eager realizer. They are installed once at
/// arena DLL load, before the title's entry point can reach any hook, so no
/// post/UI/sched/prim hook can observe them missing regardless of hook order.
/// Each target still takes its owner lock and keeps its own missing-owner
/// error at call time. Idempotent (`OnceLock`, first registration wins).
pub(crate) fn register_composition_services() {
    crate::startup_ui_host_provider::register();
    crate::startup_prim_host::register();
    crate::startup_txd_views::register_eager_realizer(
        crate::startup_eager_texture_host::realize_eager_texture,
    );
    crate::startup_post_services::register(crate::startup_post_services::PostServices {
        with_archive: crate::startup_archive_mount::post_with_archive,
        with_deferred_lighting: crate::renderer_resources::post_with_deferred_lighting,
        with_deferred_lighting_buffers: crate::renderer_resources::post_with_deferred_lighting_buffers,
        full_effects: crate::startup_output::startup_full_effect_mount::post_full_effects,
        mounted_full_effects: crate::startup_output::startup_full_effect_mount::post_mounted_full_effects,
        effect_readiness: crate::startup_output::startup_full_effect_mount::effect_readiness,
        semantics: crate::startup_output::startup_effect_params::post_semantic_source,
        complete_transient_handoff: crate::startup_worker_context::complete_regular_transient_handoff,
    });
    crate::sched::archive_services::register(crate::sched::archive_services::ArchiveServices {
        registered_vertex: crate::startup_archive_mount::registered_vertex,
        diagnostic_im: crate::startup_archive_mount::diagnostic_im,
        fog_vertex: crate::startup_archive_mount::fog_vertex,
        verify_early_im: crate::startup_archive_mount::verify_early_im,
    });
}

/// MSVC CRT user initializer (`.CRT$XCU`): runs from the arena DLL's
/// `_DllMainCRTStartup` at process attach. The attached title imports the
/// arena statically, so this precedes every title-side hook call. Only stores
/// function pointers (no allocation, no thread, no loader call).
#[used]
#[unsafe(link_section = ".CRT$XCU")]
static REGISTER_COMPOSITION_SERVICES: extern "C" fn() = {
    extern "C" fn register_at_load() {
        register_composition_services();
    }
    register_at_load
};
#[path = "startup_texfamily_initial_upload.rs"]
mod texfamily_initial_upload;
#[path = "startup_streamed_texture_upload.rs"]
mod streamed_texture_upload;

/// The title initializes and publishes its own allocator after this call.
#[unsafe(no_mangle)]
pub extern "sysv64-unwind" fn skylinevice_startup_arena_backing() -> *mut std::ffi::c_void {
    startup_core_backing::engine_backing()
}

/// Root owners consulted by the raw-view primitive (`0135DB40`). Idempotent.
pub(crate) fn register_prim_root_resolvers() -> anyhow::Result<()> {
    startup_frame_work::register(startup_frame_work::FrameWork {
        decoration_owner: || {
            crate::startup_decoration_resources::skylinevice_decoration_resources_owner
                .load(std::sync::atomic::Ordering::Acquire)
        },
    });
    startup_prim_texfamily::register_upload_observers(
        startup_reader_chokes::tracked_upload_layout,
        // AG2: an upload is its own queued submission; an abort of a frame recording open on
        // this thread does not undo it, so its state stays out of that recording's journal.
        |image, handle, layout| startup_reader_chokes::outside_recording_journal(|| match layout {
            Some(layout) => startup_reader_chokes::adopt_layout(
                image,
                handle,
                layout,
                ash::vk::PipelineStageFlags2::ALL_TRANSFER,
                ash::vk::AccessFlags2::TRANSFER_WRITE,
            ),
            None => startup_reader_chokes::adopt_partial_upload(image, handle),
        }),
    );
    startup_prim_texfamily::register_initial_upload(texfamily_initial_upload::upload);
    startup_prim_texfamily::register_cpu_lock_upload(texfamily_initial_upload::upload_cpu_locked);
    startup_prim_texfamily::register_streamed_upload(streamed_texture_upload::upload);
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
    crate::startup_post_vertex_layout::register(crate::startup_output::startup_row179_recipe_states::common_vertex_layout);
    startup_sched_reader_hooks::register();
    startup_prim_keyedtarget::register_texture_retirement(retire_keyed_texture);
    startup_prim_rawview::register_root_resolver(startup_row252_prim_roots::prim_row252_root)?;
    // w2-14: the shared deferred release also detaches drain-built aliases.
    startup_prim_rawview::register_placed_view_retirement(
        crate::sched::row252_placement::retire_placed_view,
    );
    startup_row181_rest::register_terrain_root_resolver()
}

/// Device teardown for the primitive owners, alias-before-root:
/// raw views (aliases of row-252/typed-grid roots) -> texture views ->
/// viewlists publications -> misc aliases/roots -> typed-grid aliases/roots ->
/// keyed-target buffers -> texfamily records/state/backings.
/// Called with the device idle; returns whether any owner held objects.
pub(crate) fn retire_prim_owners(device: &ash::Device) -> bool {
    // Pool-view identities first: their aliases live in the raw-view and misc registries below.
    let mut live = crate::startup_prim_poolviews::retire_device();
    live |= startup_prim_rawview::retire_device();
    live |= startup_row180_c08_triple::retire_device();
    live |= crate::startup_color_picker::retire_device();
    live |= crate::sched::startup_row180_ph_g4::retire_c17_device();
    live |= crate::startup_output::startup_row180_post_weather::retire_device();
    live |= crate::startup_output::startup_full_effect_mount::startup_weathering_pipeline::retire_device();
    live |= crate::startup_row181_rest::retire_water_programs();
    live |= crate::startup_deferred_tiled_bounds::retire_device();
    live |= crate::startup_deferred_tiled_masks::retire_device();
    live |= crate::startup_deferred_tiled_laser_fallback::retire_device();
    live |= startup_prim_textureview::retire_device();
    live |= startup_ui_deferred_views::retire_device();
    live |= startup_prim_viewlists::retire_device();
    live |= startup_targets::startup_row189_visibility_attachment::retire_device();
    live |= startup_row189_rest::retire_device();
    live |= startup_prim_misc::retire_device(device);
    live |= startup_rawview_pool::retire_device(device);
    live |= startup_row180_next4::retire_device();
    live |= crate::startup_ui_menu_graphics::retire_device();
    live |= crate::startup_output::startup_regular_ui::startup_ui_context::bink_ui_frame::retire_device();
    live |= crate::startup_water_draws::retire_device();
    live |= crate::world_pass_provider::retire_device();
    live |= crate::native_geometry::mesh_route::retire_device();
    live |= crate::startup_terrain_raster::pass::retire_device();
    live |= crate::startup_state_registry::retire_device(device);
    live |= startup_ambient_compute::retire_device();
    live |= startup_prim_typedgrid::retire_device();
    live |= startup_postgroup_sites::retire_device();
    live |= crate::startup_seeded_uniform::retire_device();
    live |= crate::startup_grid_sampled::retire_device();
    // CS 1409 ring receipts before the grid roots tombstone their pooled records.
    live |= crate::startup_ctx_interface::water_readback::retire_device();
    live |= crate::startup_prim_grid_roots::retire_device();
    live |= crate::startup_texel_views::retire_device();
    live |= startup_row180_c26::retire_device();
    live |= startup_row180_c26_planner::retire_device();
    live |= crate::startup_row181_terrain_compute::retire_device();
    live |= crate::startup_projected_decal_dispatch::retire_device();
    live |= crate::startup_texture_compression::dispatch::retire_device();
    live |= startup_row181_rest::retire_terrain_pages();
    live |= startup_prim_keyedtarget::retire_device();
    live |= crate::startup_prim_keyedextra::retire_device();
    startup_targets::startup_row181_river::drain();
    live |= crate::startup_bink_frames::retire_device();
    live |= crate::startup_bink_draw::retire_device();
    live |= startup_prim_texfamily::retire_device();
    live |= crate::startup_regular_pass::startup_regular_blit::retire_blit_pipelines();
    live
}

use crate::startup_output::startup_transient_transition as transient;

fn retire_keyed_texture(image: usize, backing: usize) -> anyhow::Result<()> {
    transient::retire_transient_texture(image as *const u8, backing)
}

const KEYED_HOOKS: startup_prim_keyedtarget::KeyedHooks = startup_prim_keyedtarget::KeyedHooks {
    publish_texture: |image, backing, first, last, handle, views, lease| unsafe {
        transient::publish_transient_texture(
            image as *const u8,
            backing,
            first,
            last,
            handle,
            transient::TransientViews {
                sampled: views.sampled,
                storage: views.storage,
                attachment: views.attachment,
            },
            lease,
        )
    },
};

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_keyedtarget_entry(
    image: usize,
    entry: u32,
    spill: usize,
    trampoline: usize,
    rbp: usize,
) -> u32 {
    unsafe {
        startup_prim_keyedtarget::entry_bridge(
            image,
            entry,
            spill,
            trampoline,
            rbp,
            &KEYED_HOOKS,
            retire_keyed_texture,
        )
    }
}

/// Mid-function hook after the stock planner call in the keyed arm of
/// `01BC6540` (`startup_prim_keyedtarget::ROOT_PUBLISH_SITE`). Publishes the
/// native image for the stock backing; always lets stock continue.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_keyedroot_publish(
    image: usize,
    spill: usize,
    prior: usize,
    rbp: usize,
) -> u32 {
    unsafe {
        startup_prim_keyedtarget::root_publish_bridge(
            image,
            spill,
            prior,
            rbp,
            &KEYED_HOOKS,
            retire_keyed_texture,
        )
    }
}

#[cfg(test)]
mod tests {
    /// The `.CRT$XCU` initializer also runs in the test executable: the shared
    /// post/sched services must be present before any test calls a hook.
    #[test]
    fn post_services_registered_at_dll_load() {
        let missing = "missing post services registration";
        if let Err(error) = crate::startup_post_services::mounted_full_effects() {
            assert!(!format!("{error:#}").contains(missing), "{error:#}");
        }
        if let Err(error) = crate::sched::effect_services::full_effects() {
            assert!(!format!("{error:#}").contains(missing), "{error:#}");
        }
    }
}
