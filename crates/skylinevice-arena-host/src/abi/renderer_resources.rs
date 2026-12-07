//! Arena-owned renderer resources, startup policy and retirement.
use crate::startup_default_textures::{
    PendingDefaultTextures, SampledDefaultTextureInput,
    upload_sampled_default_textures_with_cube_arrays,
};
use crate::startup_font_atlas::{PendingFontAtlas, upload_font_atlas};
use crate::startup_frame_capture::prepare_title_frame_capture;
use crate::startup_frame_output::present_timing;
use crate::stream_decode::{Decoder, DevicePlan};
use crate::vk_buffers::OwnedBuffer;
use crate::vk_device::{
    DeviceExtras, PoolResources, PresentTimingFeature, RendererPool, TITLE_PAGE_BYTES,
    lock_renderer_pool, with_startup_device,
};
use crate::vk_upload::ImageUploadContext;
use crate::vk_upload_ring::UploadQueue;
use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, vk};
use skylinevice_render_capture::{CaptureTarget, RenderDoc};
use std::path::PathBuf;
use std::sync::Arc;

struct ArenaResources {
    atlas_capture: Option<PathBuf>,
    decode_plan: DevicePlan,
    stream_decoder: Option<Decoder>,
    map_states: Option<Arc<crate::startup_map_states::MapStates>>,
    ped_samplers: Option<crate::startup_output::startup_ped_samplers::PedSamplerBank>,
    deferred_lighting: crate::startup_targets::startup_deferred_lighting_targets::ChildTargets,
    row180_descriptors: crate::startup_row180_descriptor_banks::ChildDescriptorBanks,
    row180_tiled_buffers: crate::startup_row180_tiled_buffers::TiledBuffers,
    row180_tiled_raw_buffers: crate::startup_row180_tiled_raw_buffers::TiledRawBuffers,
    row180_ph_g1: crate::startup_targets::startup_row180_ph_g1::PhG1Buffers,
    row180_hair_global_buffers: crate::startup_row180_hair_global_buffers::HairGlobalBuffers,
    row181_indices: crate::startup_row181_indices::IndexOwners,
    row181_vertices: crate::startup_row181_vertices::VertexOwners,
    row180_ph_g2: crate::startup_row180_ph_g2::G2Owners,
    row180_g5_slices: crate::startup_row180_g5_slices::SlicePool,
    row189_vfx_vbuffer: crate::startup_row189_vfx_vbuffer::Banks,
    row180_compute_graph: startup_row180_compute_graph::Resources,
    row180_semantic_fallback: crate::startup_row180_semantic_fallback::Resources,
    deferred_lighting_buffers: crate::startup_deferred_lighting_buffers::Banks,
}

impl PoolResources for ArenaResources {
    fn retire(&mut self, device: &Device) {
        // Submitters/waiters are quiescent; drop completion leases before producer roots.
        if let Err(error) = unsafe { crate::startup_cmd_recorders::release_engine_timelines() } {
            eprintln!("SkylineVice release engine completion timelines: {error:#}");
        }
        crate::startup_arena_composition::retire_prim_owners(device);
        crate::startup_row180_ph_g5::retire_device();
        self.row180_g5_slices.retire();
        // Graph dispatch is guarded, so no queue work can reference these roots.
        self.row180_compute_graph.clear();
        if self.stream_decoder.is_some()
            || self.ped_samplers.is_some()
            || !self.deferred_lighting.is_empty()
            || !self.row180_descriptors.is_empty()
            || !self.deferred_lighting_buffers.is_empty()
            || !self.row180_tiled_buffers.is_empty()
            || !self.row180_tiled_raw_buffers.is_empty()
            || !self.row180_ph_g1.is_empty()
            || !self.row180_hair_global_buffers.is_empty()
            || !self.row181_vertices.is_empty()
            || !self.row180_ph_g2.is_empty()
            || !self.row181_indices.is_empty()
            || !self.row189_vfx_vbuffer.is_empty()
        {
            // Recorded GPU work may still reference these renderer owners.
            let _ = unsafe { device.device_wait_idle() };
            drop(self.stream_decoder.take());
            drop(self.ped_samplers.take());
            self.deferred_lighting.clear();
            self.row180_descriptors.clear();
            self.deferred_lighting_buffers.clear();
            self.row180_tiled_buffers.clear();
            self.row180_tiled_raw_buffers.clear();
            self.row180_ph_g1.clear();
            self.row180_hair_global_buffers.clear();
            self.row181_indices.clear();
            self.row181_vertices.clear();
            self.row180_ph_g2.clear();
            self.row189_vfx_vbuffer.clear();
        }
        self.row180_semantic_fallback.clear();
        crate::startup_targets::startup_row180_hair_target_bank::release_device_hair_extent_banks(
            device.handle(),
        );
    }
}

impl PresentTimingFeature for present_timing::Features {
    fn relative_time(&self) -> vk::Bool32 {
        self.relative_time
    }
    fn enable_relative_time(&mut self) {
        self.relative_time = vk::TRUE;
    }
}

fn open_renderer_pool(capacity: u64) -> Result<RendererPool> {
    prepare_title_frame_capture();
    let atlas_capture = std::env::var_os("SKYLINEVICE_CAPTURE_TITLE_ATLAS")
        .map(|template| -> Result<_> {
            let template = PathBuf::from(template);
            ensure!(
                template.file_stem().is_some(),
                "missing title atlas capture filename"
            );
            RenderDoc::from_injected().context("arm title atlas capture")?;
            Ok(template)
        })
        .transpose()?;
    RendererPool::new::<_, present_timing::Features>(
        capacity,
        |instance, physical, family| {
            let plan = DevicePlan::probe(instance, physical, vk::API_VERSION_1_3, family)?;
            Ok(DeviceExtras {
                plan,
                extensions: plan.extension_names(),
                apply_core_features: |plan, core, v12| {
                    if let Some(features) = plan.compute_features() {
                        features.apply(core, v12);
                    }
                },
                decompression: plan.decompression_features(),
                maintenance5: plan.maintenance5_features(),
            })
        },
        |device| unsafe { crate::startup_frame_completion::install_completion_timelines(device) },
        |decode_plan| {
            Box::new(ArenaResources {
                atlas_capture,
                decode_plan,
                stream_decoder: None,
                map_states: None,
                ped_samplers: None,
                deferred_lighting: Default::default(),
                row180_descriptors: Default::default(),
                deferred_lighting_buffers: Default::default(),
                row180_tiled_buffers: Default::default(),
                row180_tiled_raw_buffers: Default::default(),
                row180_ph_g1: Default::default(),
                row180_hair_global_buffers: Default::default(),
                row181_indices: Default::default(),
                row181_vertices: Default::default(),
                row180_ph_g2: Default::default(),
                row180_g5_slices: Default::default(),
                row189_vfx_vbuffer: Default::default(),
                row180_compute_graph: Default::default(),
                row180_semantic_fallback: Default::default(),
            })
        },
    )
}

/// Lazily construct streaming staging on the existing renderer device and
/// serialize submissions with operations that use the renderer pool lock.
///
/// # Safety
/// Leases and recorded decoder work must retire before renderer teardown.
#[allow(dead_code)] // Awaiting a verified title GPU streaming consumer.
pub(crate) unsafe fn with_stream_upload<T>(
    work: impl FnOnce(&mut UploadQueue, DevicePlan, Option<&Decoder>) -> Result<T>,
) -> Result<T> {
    let mut pool = lock_renderer_pool()?;
    let pool = pool.as_mut().context("missing renderer pool")?;
    let (pool, resources) = pool.parts_mut::<ArenaResources>()?;
    pool.ensure_upload_ring()?;
    if resources.stream_decoder.is_none() {
        resources.stream_decoder =
            unsafe { Decoder::new(resources.decode_plan, &pool.owner.instance, &pool.device) }?;
    }
    work(
        pool.upload_ring.as_mut().unwrap(),
        resources.decode_plan,
        resources.stream_decoder.as_ref(),
    )
}

/// Reader draw constants are uploaded inside the active frame's recorder.
/// The draw records the returned lease with its own submission, not the upload queue.
pub(crate) fn frame_upload_slice(
    _image: usize,
    bytes: &[u8],
    usage: vk::BufferUsageFlags,
) -> Result<crate::startup_reader_draws::BufferSlice> {
    use crate::startup_reader_draws::BufferSlice;

    ensure!(!bytes.is_empty(), "empty reader draw upload");
    with_startup_device(|instance, physical, device| unsafe {
        let properties = instance.get_physical_device_properties(physical);
        let range = bytes.len() as vk::DeviceSize;
        if usage.contains(vk::BufferUsageFlags::UNIFORM_BUFFER) {
            ensure!(
                range <= u64::from(properties.limits.max_uniform_buffer_range),
                "reader draw upload exceeds uniform buffer range"
            );
        }
        if usage.contains(vk::BufferUsageFlags::STORAGE_BUFFER) {
            ensure!(
                range <= u64::from(properties.limits.max_storage_buffer_range),
                "reader draw upload exceeds storage buffer range"
            );
        }
        let memory = instance.get_physical_device_memory_properties(physical);
        let mut buffer = OwnedBuffer::allocate(
            device,
            &memory,
            range,
            usage,
            vk::MemoryPropertyFlags::HOST_VISIBLE,
        )?;
        buffer.write_full(bytes)?;
        Ok(BufferSlice {
            buffer: buffer.handle(),
            offset: 0,
            range,
            lease: Arc::new(buffer),
        })
    })
}

/// Map initialization can run before the main thread has a renderer TLS context.
pub(crate) fn with_startup_map_states<T>(
    work: impl FnOnce(&mut Option<Arc<crate::startup_map_states::MapStates>>) -> Result<T>,
) -> Result<T> {
    let mut pool = lock_renderer_pool()?;
    let pool = pool.as_mut().context("missing renderer pool")?;
    let (_, resources) = pool.parts_mut::<ArenaResources>()?;
    work(&mut resources.map_states)
}

pub(crate) fn create_zero_camera_constants() -> Result<OwnedBuffer> {
    let pool = lock_renderer_pool()?;
    let pool = pool
        .as_ref()
        .context("missing renderer device for camera constants")?;
    let memory = unsafe {
        pool.owner
            .instance
            .get_physical_device_memory_properties(pool.physical)
    };
    unsafe {
        let mut constants = OwnedBuffer::allocate(
            &pool.device,
            &memory,
            0x80,
            vk::BufferUsageFlags::UNIFORM_BUFFER,
            vk::MemoryPropertyFlags::HOST_VISIBLE,
        )?;
        constants.zero()?;
        Ok(constants)
    }
}

pub(crate) fn with_startup_ped_sampler_bank<T>(
    work: impl FnOnce(
        &Device,
        &mut Option<crate::startup_output::startup_ped_samplers::PedSamplerBank>,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = lock_renderer_pool()?;
    let Some(pool) = pool.as_mut() else {
        return Ok(None);
    };
    let (pool, resources) = pool.parts_mut::<ArenaResources>()?;
    work(&pool.device, &mut resources.ped_samplers).map(Some)
}

pub(crate) fn with_startup_deferred_lighting<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        &mut crate::startup_targets::startup_deferred_lighting_targets::ChildTargets,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = lock_renderer_pool()?;
    let Some(pool) = pool.as_mut() else {
        return Ok(None);
    };
    let (pool, resources) = pool.parts_mut::<ArenaResources>()?;
    work(
        &pool.owner.instance,
        pool.physical,
        &pool.device,
        &mut resources.deferred_lighting,
    )
    .map(Some)
}

pub(crate) fn with_startup_row180_descriptor_banks<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        &mut crate::startup_row180_descriptor_banks::ChildDescriptorBanks,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = lock_renderer_pool()?;
    let Some(pool) = pool.as_mut() else {
        return Ok(None);
    };
    let (pool, resources) = pool.parts_mut::<ArenaResources>()?;
    work(
        &pool.owner.instance,
        pool.physical,
        &pool.device,
        &mut resources.row180_descriptors,
    )
    .map(Some)
}

pub(crate) fn with_startup_deferred_lighting_buffers<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        &mut crate::startup_deferred_lighting_buffers::Banks,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = lock_renderer_pool()?;
    let Some(pool) = pool.as_mut() else {
        return Ok(None);
    };
    let (pool, resources) = pool.parts_mut::<ArenaResources>()?;
    work(
        &pool.owner.instance,
        pool.physical,
        &pool.device,
        &mut resources.deferred_lighting_buffers,
    )
    .map(Some)
}

pub(crate) fn with_startup_row180_tiled_buffers<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        &mut crate::startup_row180_tiled_buffers::TiledBuffers,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = lock_renderer_pool()?;
    let Some(pool) = pool.as_mut() else {
        return Ok(None);
    };
    let (pool, resources) = pool.parts_mut::<ArenaResources>()?;
    work(
        &pool.owner.instance,
        pool.physical,
        &pool.device,
        &mut resources.row180_tiled_buffers,
    )
    .map(Some)
}

pub(crate) fn with_startup_row180_hair_global_buffers<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        &mut crate::startup_row180_hair_global_buffers::HairGlobalBuffers,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = lock_renderer_pool()?;
    let Some(pool) = pool.as_mut() else {
        return Ok(None);
    };
    let (pool, resources) = pool.parts_mut::<ArenaResources>()?;
    work(
        &pool.owner.instance,
        pool.physical,
        &pool.device,
        &mut resources.row180_hair_global_buffers,
    )
    .map(Some)
}

pub(crate) fn with_startup_row180_tiled_raw_buffers<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        &mut crate::startup_row180_tiled_raw_buffers::TiledRawBuffers,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = lock_renderer_pool()?;
    let Some(pool) = pool.as_mut() else {
        return Ok(None);
    };
    let (pool, resources) = pool.parts_mut::<ArenaResources>()?;
    work(
        &pool.owner.instance,
        pool.physical,
        &pool.device,
        &mut resources.row180_tiled_raw_buffers,
    )
    .map(Some)
}

pub(crate) fn with_startup_row180_ph_g1<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        &mut crate::startup_targets::startup_row180_ph_g1::PhG1Buffers,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = lock_renderer_pool()?;
    let Some(pool) = pool.as_mut() else {
        return Ok(None);
    };
    let (pool, resources) = pool.parts_mut::<ArenaResources>()?;
    work(
        &pool.owner.instance,
        pool.physical,
        &pool.device,
        &mut resources.row180_ph_g1,
    )
    .map(Some)
}

pub(crate) fn with_startup_row180_semantic_fallback<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        &mut crate::startup_row180_semantic_fallback::Resources,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = lock_renderer_pool()?;
    let Some(pool) = pool.as_mut() else {
        return Ok(None);
    };
    let (pool, resources) = pool.parts_mut::<ArenaResources>()?;
    work(
        &pool.owner.instance,
        pool.physical,
        &pool.device,
        &mut resources.row180_semantic_fallback,
    )
    .map(Some)
}

pub(crate) fn with_startup_row180_compute_graph<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        &mut startup_row180_compute_graph::Resources,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = lock_renderer_pool()?;
    let Some(pool) = pool.as_mut() else {
        return Ok(None);
    };
    let (pool, resources) = pool.parts_mut::<ArenaResources>()?;
    work(
        &pool.owner.instance,
        pool.physical,
        &pool.device,
        &mut resources.row180_compute_graph,
    )
    .map(Some)
}

pub(crate) fn with_startup_row181_vertices<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        u32,
        &mut crate::startup_row181_vertices::VertexOwners,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = lock_renderer_pool()?;
    let Some(pool) = pool.as_mut() else {
        return Ok(None);
    };
    let (pool, resources) = pool.parts_mut::<ArenaResources>()?;
    work(
        &pool.owner.instance,
        pool.physical,
        &pool.device,
        pool.family,
        &mut resources.row181_vertices,
    )
    .map(Some)
}

pub(crate) fn with_startup_row180_ph_g2<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        u32,
        &mut crate::startup_row180_ph_g2::G2Owners,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = lock_renderer_pool()?;
    let Some(pool) = pool.as_mut() else {
        return Ok(None);
    };
    let (pool, resources) = pool.parts_mut::<ArenaResources>()?;
    work(
        &pool.owner.instance,
        pool.physical,
        &pool.device,
        pool.family,
        &mut resources.row180_ph_g2,
    )
    .map(Some)
}

pub(crate) fn with_startup_row181_indices<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        &mut crate::startup_row181_indices::IndexOwners,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = lock_renderer_pool()?;
    let Some(pool) = pool.as_mut() else {
        return Ok(None);
    };
    let (pool, resources) = pool.parts_mut::<ArenaResources>()?;
    work(
        &pool.owner.instance,
        pool.physical,
        &pool.device,
        &mut resources.row181_indices,
    )
    .map(Some)
}

pub(crate) fn with_startup_row189_vfx_vbuffer<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        &mut crate::startup_row189_vfx_vbuffer::Banks,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = lock_renderer_pool()?;
    let Some(pool) = pool.as_mut() else {
        return Ok(None);
    };
    let (pool, resources) = pool.parts_mut::<ArenaResources>()?;
    work(
        &pool.owner.instance,
        pool.physical,
        &pool.device,
        &mut resources.row189_vfx_vbuffer,
    )
    .map(Some)
}

pub(crate) fn create_startup_frame_commands() -> Result<crate::startup_frame_commands::FrameCommands>
{
    let pool = lock_renderer_pool()?;
    let pool = pool
        .as_ref()
        .context("missing renderer device for recording")?;
    unsafe {
        let queue = pool.device.get_device_queue(pool.family, 0);
        crate::startup_frame_commands::FrameCommands::new(&pool.device, queue, pool.family)
    }
}

pub(crate) fn upload_startup_atlas(pixels: &[u8]) -> Result<PendingFontAtlas> {
    let mut pool = lock_renderer_pool()?;
    let pool = pool
        .as_mut()
        .context("missing renderer device for atlas upload")?;
    let (pool, resources) = pool.parts_mut::<ArenaResources>()?;
    let queue = unsafe { pool.device.get_device_queue(pool.family, 0) };
    let atlas = ImageUploadContext {
        instance: &pool.owner.instance,
        physical_device: pool.physical,
        device: &pool.device,
        graphics_queue: queue,
        graphics_family: pool.family,
    };
    let upload = || unsafe { upload_font_atlas(&atlas, pixels) };
    let Some(template) = resources.atlas_capture.as_ref() else {
        return upload();
    };
    // Keep the existing renderer instance and serialized queue live until RenderDoc
    // has saved the completed transfer. The ordinary path still polls in the owner.
    let target = unsafe { CaptureTarget::vulkan(atlas.instance, None) }
        .context("select title atlas capture target")?;
    let renderdoc = RenderDoc::from_injected().context("load title atlas capture API")?;
    let capture = renderdoc
        .begin(target, template)
        .context("begin title atlas capture")?;
    eprintln!("SkylineVice title atlas capture began before Vulkan image creation");
    let pending = upload()?;
    if let Err(error) = pending.wait_for_capture() {
        drop(capture);
        return Err(error);
    }
    let path = capture
        .finish()
        .context("save completed title atlas capture")?;
    eprintln!(
        "SkylineVice title atlas capture saved after fence completion: {}",
        path.display()
    );
    resources.atlas_capture = None;
    Ok(pending)
}

pub(crate) fn upload_startup_default_texture(
    input: SampledDefaultTextureInput<'_>,
) -> Result<PendingDefaultTextures> {
    upload_startup_sampled_batch(&[input])
}

pub(crate) fn upload_startup_sampled_batch(
    inputs: &[SampledDefaultTextureInput<'_>],
) -> Result<PendingDefaultTextures> {
    let pool = lock_renderer_pool()?;
    let pool = pool
        .as_ref()
        .context("missing renderer for default texture")?;
    let context = ImageUploadContext {
        instance: &pool.owner.instance,
        physical_device: pool.physical,
        device: &pool.device,
        graphics_queue: unsafe { pool.device.get_device_queue(pool.family, 0) },
        graphics_family: pool.family,
    };
    // The renderer lock serializes submissions to its process-lived queue.
    unsafe {
        upload_sampled_default_textures_with_cube_arrays(
            &context,
            inputs,
            pool.core_features.image_cube_array != 0,
        )
    }
}

pub(crate) fn with_job_im_upload<T>(
    work: impl FnOnce(&ImageUploadContext<'_>) -> Result<T>,
) -> Result<T> {
    let pool = lock_renderer_pool()?;
    let pool = pool
        .as_ref()
        .context("missing renderer for mode-2 im textures")?;
    let context = ImageUploadContext {
        instance: &pool.owner.instance,
        physical_device: pool.physical,
        device: &pool.device,
        graphics_queue: unsafe { pool.device.get_device_queue(pool.family, 0) },
        graphics_family: pool.family,
    };
    work(&context)
}

/// Borrow the persistent G5 slabs of the current logical renderer device.
pub(crate) fn with_startup_g5_slices<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        &mut crate::startup_row180_g5_slices::SlicePool,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = lock_renderer_pool()?;
    let Some(pool) = pool.as_mut() else { return Ok(None) };
    let (pool, resources) = pool.parts_mut::<ArenaResources>()?;
    work(&pool.owner.instance, pool.physical, &pool.device, &mut resources.row180_g5_slices).map(Some)
}

/// The title pool producer passes its selected capacity in pages.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_initialize_renderer_pool(pages: u64) -> bool {
    let result = (|| {
        let capacity = pages
            .checked_mul(TITLE_PAGE_BYTES)
            .context("renderer pool size overflow")?;
        ensure!(capacity != 0, "renderer pool size is zero");
        let mut pool = lock_renderer_pool()?;
        if let Some(pool) = pool.as_ref() {
            ensure!(
                pool.capacity == capacity,
                "renderer pool already has a different capacity"
            );
        } else {
            *pool = Some(open_renderer_pool(capacity)?);
            crate::startup_arena_composition::register_prim_root_resolvers()?;
        }
        Ok(())
    })();
    if let Err(error) = result {
        eprintln!("SkylineVice renderer pool initialization failed: {error:#}");
        return false;
    }
    true
}
use crate::startup_output::startup_row180_hair_graph::startup_row180_compute_graph;
