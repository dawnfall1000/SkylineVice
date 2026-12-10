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
use std::any::{Any, TypeId};
use std::path::PathBuf;
use crate::sched::renderer_banks::SchedResources;
use std::sync::Arc;

struct ArenaResources {
    atlas_capture: Option<PathBuf>,
    decode_plan: DevicePlan,
    stream_decoder: Option<Decoder>,
    scheduler: SchedResources,
    ped_samplers: Option<crate::startup_output::startup_ped_samplers::PedSamplerBank>,
    deferred_lighting: crate::startup_targets::startup_deferred_lighting_targets::ChildTargets,
    deferred_lighting_buffers: crate::startup_deferred_lighting_buffers::Banks,
    rt_scene: RtSceneSlot,
}

/// The native RT scene owner (docs/engine/vulkan-rt/design.md 2.3): created on first use when
/// the device negotiated ray tracing, absent for good otherwise.
enum RtSceneSlot {
    /// Not asked for yet.
    Unprobed,
    Ready(Box<crate::startup_rt_scene_owner::RtSceneResources>),
    /// Ray tracing was refused at device init, or the owner could not be created (logged).
    Unavailable,
}

impl PoolResources for ArenaResources {
    fn component_mut(&mut self, kind: TypeId) -> Option<&mut dyn Any> {
        (kind == TypeId::of::<SchedResources>()).then_some(&mut self.scheduler)
    }

    fn retire(&mut self, device: &Device) {
        // The RT owner goes first: its acceleration structures and buffers may be referenced by
        // submitted frames, so the device is made idle before they are destroyed.
        if let RtSceneSlot::Ready(mut rt_scene) = std::mem::replace(&mut self.rt_scene, RtSceneSlot::Unavailable) {
            let _ = unsafe { device.device_wait_idle() };
            rt_scene.retire();
        }
        // Submitters/waiters are quiescent; drop completion leases before producer roots.
        if let Err(error) = unsafe { crate::startup_cmd_recorders::release_engine_timelines() } {
            eprintln!("SkylineVice release engine completion timelines: {error:#}");
        }
        crate::startup_arena_composition::retire_prim_owners(device);
        self.scheduler.row180_g5_slices.retire();
        // Graph dispatch is guarded, so no queue work can reference these roots.
        self.scheduler.row180_compute_graph.clear();
        if self.stream_decoder.is_some()
            || self.ped_samplers.is_some()
            || !self.deferred_lighting.is_empty()
            || !self.deferred_lighting_buffers.is_empty()
            || !self.scheduler.row180_tiled_buffers.is_empty()
            || !self.scheduler.row180_tiled_raw_buffers.is_empty()
            || !self.scheduler.row180_ph_g1.is_empty()
            || !self.scheduler.row180_hair_global_buffers.is_empty()
            || !self.scheduler.row181_vertices.is_empty()
            || !self.scheduler.row181_indices.is_empty()
            || !self.scheduler.row189_vfx_vbuffer.is_empty()
        {
            // Recorded GPU work may still reference these renderer owners.
            let _ = unsafe { device.device_wait_idle() };
            drop(self.stream_decoder.take());
            drop(self.ped_samplers.take());
            self.deferred_lighting.clear();
            self.deferred_lighting_buffers.clear();
            self.scheduler.row180_tiled_buffers.clear();
            self.scheduler.row180_tiled_raw_buffers.clear();
            self.scheduler.row180_ph_g1.clear();
            self.scheduler.row180_hair_global_buffers.clear();
            self.scheduler.row181_indices.clear();
            self.scheduler.row181_vertices.clear();
            self.scheduler.row189_vfx_vbuffer.clear();
        }
        self.scheduler.row180_semantic_fallback.clear();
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
                scheduler: SchedResources::default(),
                ped_samplers: None,
                deferred_lighting: Default::default(),
                deferred_lighting_buffers: Default::default(),
                rt_scene: RtSceneSlot::Unprobed,
            })
        },
    )
}

/// Runs `work` on the native RT scene owner and the device services it records with.
/// `Ok(None)`: there is no renderer device, or ray tracing is unavailable on it (refused at
/// device init, `SKYLINEVICE_RT=0`, or the owner could not be created). That is the clean skip
/// of the non-RT path: no registry, no memory, nothing recorded.
pub(crate) fn with_rt_scene<T>(
    work: impl FnOnce(
        &mut crate::vk_device::DeviceServices,
        &mut crate::startup_rt_scene_owner::RtSceneResources,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = lock_renderer_pool()?;
    let Some(pool) = pool.as_mut() else {
        return Ok(None);
    };
    let (pool, resources) = pool.parts_mut::<ArenaResources>()?;
    if matches!(resources.rt_scene, RtSceneSlot::Unprobed) {
        resources.rt_scene = match pool.enabled_shader_features.ray_tracing_support() {
            crate::vk_device::RayTracingSupport::Refused(why) => {
                eprintln!("SkylineVice RT scene: no native owner ({why}); the RT stage of render job 37/78 is skipped");
                RtSceneSlot::Unavailable
            }
            crate::vk_device::RayTracingSupport::Enabled(_) => {
                // SAFETY: the owner is retired in `PoolResources::retire`, before the device.
                match unsafe { crate::startup_rt_scene_owner::RtSceneResources::create(pool) } {
                    Ok(owner) => RtSceneSlot::Ready(Box::new(owner)),
                    Err(error) => {
                        eprintln!("SkylineVice RT scene: native owner not created: {error:#}; the RT stage is skipped");
                        RtSceneSlot::Unavailable
                    }
                }
            }
        };
    }
    match &mut resources.rt_scene {
        RtSceneSlot::Ready(owner) => work(pool, owner).map(Some),
        RtSceneSlot::Unprobed | RtSceneSlot::Unavailable => Ok(None),
    }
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

pub(crate) fn post_with_deferred_lighting(
    work: &mut crate::startup_post_services::DeferredLightingWork<'_>,
) -> Result<Option<()>> {
    with_startup_deferred_lighting(|instance, physical, device, targets| {
        work(instance, physical, device, targets)
    })
}

pub(crate) fn post_with_deferred_lighting_buffers(
    work: &mut crate::startup_post_services::DeferredLightingBuffersWork<'_>,
) -> Result<Option<()>> {
    with_startup_deferred_lighting_buffers(|instance, physical, device, banks| {
        work(instance, physical, device, banks)
    })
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

pub(crate) fn create_startup_frame_commands() -> Result<crate::startup_frame_commands::FrameCommands>
{
    let pool = lock_renderer_pool()?;
    let pool = pool
        .as_ref()
        .context("missing renderer device for recording")?;
    unsafe {
        let queue = pool.device.get_device_queue(pool.family, 0);
        let properties = pool.owner.instance.get_physical_device_memory_properties(pool.physical);
        let mut frames = crate::startup_frame_commands::FrameCommands::new(&pool.device, queue, pool.family)?;
        frames.enable_recording_labels(&properties)?;
        Ok(frames)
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
