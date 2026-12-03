//! Arena wiring for the primitive owners. The producer order and alias-first
//! destruction order are part of the title's resource lifetime contract.

use crate::{
    startup_ambient_compute, startup_core_backing, startup_frame_work, startup_postgroup_sites,
    startup_prim_keyedtarget, startup_prim_misc, startup_prim_rawview, startup_prim_texfamily,
    startup_prim_textureview, startup_prim_typedgrid, startup_prim_viewlists, startup_rawview_pool,
    startup_reader_chokes, startup_row180_c08_triple, startup_row180_c26,
    startup_row180_c26_planner, startup_row180_next4, startup_row180_tail_a, startup_row181_rest,
    startup_row189_rest, startup_row252_prim_roots, startup_sched_reader_hooks, startup_targets,
    startup_ui_deferred_views, startup_ui_texture,
};

/// The title initializes and publishes its own allocator after this call.
#[unsafe(no_mangle)]
pub extern "sysv64-unwind" fn skylinevice_startup_arena_backing() -> *mut std::ffi::c_void {
    startup_core_backing::engine_backing()
}

/// Root owners consulted by the raw-view primitive (`0135DB40`). Idempotent.
pub(crate) fn register_prim_root_resolvers() -> anyhow::Result<()> {
    crate::startup_ui_host_provider::register();
    crate::startup_txd_views::register_eager_realizer(
        crate::startup_eager_texture_host::realize_eager_texture,
    );
    startup_frame_work::register(startup_frame_work::FrameWork {
        decoration_owner: || {
            crate::startup_decoration_resources::skylinevice_decoration_resources_owner
                .load(std::sync::atomic::Ordering::Acquire)
        },
    });
    startup_prim_texfamily::register_upload_observers(
        startup_reader_chokes::tracked_upload_layout,
        |image, handle, layout| match layout {
            Some(layout) => startup_reader_chokes::adopt_layout(
                image,
                handle,
                layout,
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
    crate::startup_post_vertex_layout::register(crate::startup_output::startup_row179_recipe_states::common_vertex_layout);
    crate::startup_post_services::register(crate::startup_post_services::PostServices {
        with_archive: crate::startup_archive_mount::post_with_archive,
        with_deferred_lighting: crate::renderer_resources::post_with_deferred_lighting,
        with_deferred_lighting_buffers: crate::renderer_resources::post_with_deferred_lighting_buffers,
        full_effects: crate::startup_output::startup_full_effect_mount::post_full_effects,
        mounted_full_effects: crate::startup_output::startup_full_effect_mount::post_mounted_full_effects,
        complete_transient_handoff: crate::startup_worker_context::complete_regular_transient_handoff,
    });
    startup_sched_reader_hooks::register();
    startup_prim_keyedtarget::register_texture_retirement(retire_keyed_texture);
    startup_prim_rawview::register_root_resolver(startup_row252_prim_roots::prim_row252_root)?;
    startup_row181_rest::register_terrain_root_resolver()
}

/// Device teardown for the primitive owners, alias-before-root:
/// raw views (aliases of row-252/typed-grid roots) -> texture views ->
/// viewlists publications -> misc aliases/roots -> typed-grid aliases/roots ->
/// keyed-target buffers -> texfamily records/state/backings.
/// Called with the device idle; returns whether any owner held objects.
pub(crate) fn retire_prim_owners(device: &ash::Device) -> bool {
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
    live |= crate::startup_ui_menu_graphics::retire_device();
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

use crate::startup_output::{startup_row180_next2, startup_transient_transition as transient};

fn retire_keyed_texture(image: usize, backing: usize) -> anyhow::Result<()> {
    transient::retire_transient_texture(image as *const u8, backing)
}

const KEYED_HOOKS: startup_prim_keyedtarget::KeyedHooks = startup_prim_keyedtarget::KeyedHooks {
    extra_caller: startup_row180_next2::extra_keyed_caller,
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
