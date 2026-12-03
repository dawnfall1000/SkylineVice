//! Compatibility imports for the former renderer hub. Prefer the owning modules.

#[allow(unused_imports)] // Keep the old hub paths while other owners are split.
pub(crate) use crate::{
    frame_primary::{PrimarySubmission, RecordedPrimary},
    renderer_output::{RendererOutput, StartupCallbackDraw, create_output},
    renderer_resources::{
        create_startup_frame_commands, create_zero_camera_constants, frame_upload_slice,
        skylinevice_initialize_renderer_pool, upload_startup_atlas, upload_startup_default_texture,
        upload_startup_sampled_batch, with_job_im_upload, with_startup_deferred_lighting,
        with_startup_deferred_lighting_buffers, with_startup_map_states,
        with_startup_ped_sampler_bank, with_startup_row180_compute_graph,
        with_startup_row180_descriptor_banks, with_startup_row180_hair_global_buffers,
        with_startup_row180_ph_g1, with_startup_row180_ph_g2,
        with_startup_row180_semantic_fallback, with_startup_row180_tiled_buffers,
        with_startup_row180_tiled_raw_buffers, with_startup_row181_indices,
        with_startup_row181_vertices, with_startup_row189_vfx_vbuffer, with_stream_upload,
    },
    stream_upload::with_eager_texture_upload,
    vk_device::{check_clear_configuration_formats, reserve_startup_ranges, with_startup_device},
};

#[allow(dead_code)] // Installed after the live regular callback selection is captured.
#[path = "../frame/startup_regular_pass.rs"]
pub(crate) mod startup_regular_pass;

#[path = "../effects/startup_geometry_arena.rs"]
pub(crate) mod startup_geometry_arena;
