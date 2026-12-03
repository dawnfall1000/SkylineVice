use crate::startup_callback_render::{
    PROGRESS_VERTEX_BYTES, ProgressPipeline, ProgressTransforms, ProgressVertices, record_color_clear,
};
use crate::startup_composition::CompositionPipeline;
use crate::startup_default_tail::EarlyImUse;
use crate::startup_default_textures::{
    PendingDefaultTextures, SampledDefaultTextureInput,
    upload_sampled_default_textures_with_cube_arrays,
};
use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_font_atlas::{AtlasUploadContext, OwnedBuffer, PendingFontAtlas};
use crate::startup_frame_capture::{TitleFrameCapture, TitleFrameCaptureWindow, prepare_title_frame_capture};
use crate::startup_frame_commands::{FrameCommands, FrameGeneration, RecordingFrame, SubmittedFrame};
use crate::startup_frame_output::{
    AcquireResult, AcquiredOutput, FrameOutput, OutputGeneration, PresentCompletion, PresentResult,
    Retirement, present_timing,
};
use crate::startup_targets::{PrimaryOutputTarget, StartupClear};
use crate::stream_decode::{Decoder, DevicePlan};
use crate::stream_upload::{UploadLimits, UploadQueue};
use anyhow::{Context, Result, ensure};
use ash::{Device, Entry, Instance, khr, vk};
use sdl3::video::Window;
use skylinevice_render_capture::{CaptureTarget, RenderDoc};
use std::ffi::CStr;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicU64, Ordering};

#[allow(dead_code)] // Installed after the live regular callback selection is captured.
#[path = "startup_regular_pass.rs"]
pub(crate) mod startup_regular_pass;

#[path = "startup_geometry_arena.rs"]
pub(crate) mod startup_geometry_arena;

const TITLE_PAGE_BYTES: u64 = 64 * 1024;
static RENDERER_POOL: Mutex<Option<RendererPool>> = Mutex::new(None);
static NEXT_OUTPUT_GENERATION: AtomicU64 = AtomicU64::new(1);

struct RendererInstance {
    entry: Entry,
    instance: Instance,
    surface_capabilities2: bool,
}

impl Drop for RendererInstance {
    fn drop(&mut self) {
        unsafe { self.instance.destroy_instance(None) };
    }
}

struct RendererPool {
    device: Device,
    memory: vk::DeviceMemory,
    timeline: vk::Semaphore,
    capacity: u64,
    startup_ranges: Option<[Range<vk::DeviceSize>; 2]>,
    physical: vk::PhysicalDevice,
    family: u32,
    core_features: vk::PhysicalDeviceFeatures,
    max_sampler_anisotropy: f32,
    relative_present_timing: std::result::Result<(), &'static str>,
    owner: RendererInstance,
    atlas_capture: Option<PathBuf>,
    decode_plan: DevicePlan,
    stream_decoder: Option<Decoder>,
    stream_upload: Option<UploadQueue>,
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
    row189_vfx_vbuffer: crate::startup_row189_vfx_vbuffer::Banks,
    row180_compute_graph: startup_row180_compute_graph::Resources,
    row180_semantic_fallback: crate::startup_row180_semantic_fallback::Resources,
    deferred_lighting_buffers: crate::startup_deferred_lighting_buffers::Banks,
}

impl Drop for RendererPool {
    fn drop(&mut self) {
        drop(self.stream_upload.take());
        // Primitive owners: aliases before roots (crate::retire_prim_owners).
        // Their objects hold device clones, so they must die before the device.
        // Wait first: recorded work may still use a primitive owner's alias.
        let _ = unsafe { self.device.device_wait_idle() };
        // Submitters/waiters are quiescent; drop completion leases before producer roots.
        if let Err(error) = unsafe { crate::startup_cmd_recorders::release_engine_timelines() } {
            eprintln!("SkylineVice release engine completion timelines: {error:#}");
        }
        crate::retire_prim_owners(&self.device);
        // Graph dispatch is guarded, so no queue work can reference these roots.
        self.row180_compute_graph.clear();
        if self.stream_decoder.is_some() || self.ped_samplers.is_some()
            || !self.deferred_lighting.is_empty() || !self.row180_descriptors.is_empty()
            || !self.deferred_lighting_buffers.is_empty()
            || !self.row180_tiled_buffers.is_empty()
            || !self.row180_tiled_raw_buffers.is_empty()
            || !self.row180_ph_g1.is_empty()
            || !self.row180_hair_global_buffers.is_empty()
            || !self.row181_vertices.is_empty() || !self.row180_ph_g2.is_empty()
            || !self.row181_indices.is_empty() || !self.row189_vfx_vbuffer.is_empty()
        {
            // Recorded GPU work may still reference these renderer owners.
            let _ = unsafe { self.device.device_wait_idle() };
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
        crate::startup_targets::startup_row180_hair_target_bank::release_device_hair_extent_banks(self.device.handle());
        // The diagnostic reserves memory ranges and stops before queue use.
        unsafe {
            self.device.destroy_semaphore(self.timeline, None);
            self.device.free_memory(self.memory, None);
            self.device.destroy_device(None);
        }
    }
}

impl RendererPool {
    fn ensure_stream_upload(&mut self) -> Result<()> {
        if self.stream_upload.is_none() {
            self.stream_upload = Some(unsafe {
                UploadQueue::new(
                    &self.owner.instance, self.physical, &self.device,
                    self.device.get_device_queue(self.family, 0), self.family,
                    UploadLimits { bytes: 32 * 1024 * 1024, leases: 128, batches: 8, copies_per_batch: 32 },
                )
            }?);
        }
        Ok(())
    }

    fn new(capacity: u64) -> Result<Self> {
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
        unsafe {
            let entry = Entry::load().context("load Vulkan")?;
            let app = vk::ApplicationInfo::default()
                .application_name(c"SkylineVice")
                .api_version(vk::API_VERSION_1_3);
            let mut extensions = vec![
                khr::surface::NAME.as_ptr(),
                khr::win32_surface::NAME.as_ptr(),
            ];
            let surface_capabilities2 = entry.enumerate_instance_extension_properties(None)?
                .iter()
                .any(|extension| extension.extension_name_as_c_str() == Ok(khr::get_surface_capabilities2::NAME));
            if surface_capabilities2 {
                extensions.push(khr::get_surface_capabilities2::NAME.as_ptr());
            }
            let instance = entry
                .create_instance(
                    &vk::InstanceCreateInfo::default()
                        .application_info(&app)
                        .enabled_extension_names(&extensions),
                    None,
                )
                .context("create renderer Vulkan instance")?;
            let owner = RendererInstance { entry, instance, surface_capabilities2 };
            let mut candidates = owner.instance.enumerate_physical_devices()?;
            candidates.sort_by_key(|&physical| {
                owner
                    .instance
                    .get_physical_device_properties(physical)
                    .device_type
                    != vk::PhysicalDeviceType::DISCRETE_GPU
            });

            let mut errors = Vec::new();
            for physical in candidates {
                match try_open_pool(&owner, physical, capacity) {
                    Ok((
                        device,
                        family,
                        memory,
                        timeline,
                        core_features,
                        max_sampler_anisotropy,
                        relative_present_timing,
                        decode_plan,
                    )) => {
                        return Ok(Self {
                            device,
                            memory,
                            timeline,
                            capacity,
                            startup_ranges: None,
                            physical,
                            family,
                            core_features,
                            max_sampler_anisotropy,
                            relative_present_timing,
                            owner,
                            atlas_capture,
                            decode_plan,
                            stream_decoder: None,
                            stream_upload: None,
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
                            row189_vfx_vbuffer: Default::default(),
                            row180_compute_graph: Default::default(),
                            row180_semantic_fallback: Default::default(),
                        });
                    }
                    Err(error) => errors.push(error.to_string()),
                }
            }
            anyhow::bail!(
                "no Vulkan device could back the renderer pool: {}",
                errors.join(", ")
            );
        }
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
    let mut pool = RENDERER_POOL.lock().map_err(|_| anyhow::anyhow!("renderer pool lock poisoned"))?;
    let pool = pool.as_mut().context("missing renderer pool")?;
    pool.ensure_stream_upload()?;
    if pool.stream_decoder.is_none() {
        pool.stream_decoder = unsafe { Decoder::new(pool.decode_plan, &pool.owner.instance, &pool.device) }?;
    }
    work(pool.stream_upload.as_mut().unwrap(), pool.decode_plan, pool.stream_decoder.as_ref())
}

/// Run eager texture allocation and upload under the renderer queue lock.
pub(crate) fn with_eager_texture_upload<T>(
    work: impl FnOnce(
        &Instance, vk::PhysicalDevice, &Device, vk::PhysicalDeviceFeatures, &mut UploadQueue,
    ) -> Result<T>,
) -> Result<T> {
    let mut pool = RENDERER_POOL.lock().map_err(|_| anyhow::anyhow!("renderer pool lock poisoned"))?;
    let pool = pool.as_mut().context("missing renderer pool")?;
    pool.ensure_stream_upload()?;
    work(
        &pool.owner.instance, pool.physical, &pool.device, pool.core_features,
        pool.stream_upload.as_mut().unwrap(),
    )
}

/// Reader draw constants are uploaded inside the active frame's recorder.
/// The draw records the returned lease with its own submission, not the upload queue.
pub(crate) fn frame_upload_slice(
    _image: usize,
    bytes: &[u8],
    usage: vk::BufferUsageFlags,
) -> Result<crate::startup_reader_draws::BufferSlice> {
    use crate::startup_font_atlas::OwnedBuffer;
    use crate::startup_reader_draws::BufferSlice;

    ensure!(!bytes.is_empty(), "empty reader draw upload");
    with_startup_device(|instance, physical, device| unsafe {
        let properties = instance.get_physical_device_properties(physical);
        let range = bytes.len() as vk::DeviceSize;
        if usage.contains(vk::BufferUsageFlags::UNIFORM_BUFFER) {
            ensure!(range <= u64::from(properties.limits.max_uniform_buffer_range),
                "reader draw upload exceeds uniform buffer range");
        }
        if usage.contains(vk::BufferUsageFlags::STORAGE_BUFFER) {
            ensure!(range <= u64::from(properties.limits.max_storage_buffer_range),
                "reader draw upload exceeds storage buffer range");
        }
        let memory = instance.get_physical_device_memory_properties(physical);
        let mut buffer = OwnedBuffer::allocate(
            device, &memory, range, usage, vk::MemoryPropertyFlags::HOST_VISIBLE,
        )?;
        buffer.write_full(bytes)?;
        Ok(BufferSlice { buffer: buffer.handle(), offset: 0, range, lease: Arc::new(buffer) })
    })
}

/// Map initialization can run before the main thread has a renderer TLS context.
pub(crate) fn with_startup_map_states<T>(
    work: impl FnOnce(&mut Option<Arc<crate::startup_map_states::MapStates>>) -> Result<T>,
) -> Result<T> {
    let mut pool = RENDERER_POOL
        .lock()
        .map_err(|_| anyhow::anyhow!("renderer pool lock poisoned"))?;
    let pool = pool.as_mut().context("missing renderer pool")?;
    work(&mut pool.map_states)
}

fn startup_ranges(first: u64, second: u64, capacity: u64) -> Result<[Range<vk::DeviceSize>; 2]> {
    let first = first
        .checked_next_multiple_of(TITLE_PAGE_BYTES)
        .context("first range size overflow")?;
    let second = second
        .checked_next_multiple_of(TITLE_PAGE_BYTES)
        .context("second range size overflow")?;
    let end = first
        .checked_add(second)
        .context("renderer ranges overflow")?;
    ensure!(
        end <= capacity,
        "renderer ranges need {end:#x} bytes from a {capacity:#x}-byte pool"
    );
    Ok([0..first, first..end])
}

pub(crate) fn reserve_startup_ranges(first: u64, second: u64) -> Result<()> {
    let mut pool = RENDERER_POOL
        .lock()
        .map_err(|_| anyhow::anyhow!("renderer pool lock poisoned"))?;
    let pool = pool
        .as_mut()
        .context("Vulkan renderer device is unavailable")?;
    ensure!(
        pool.startup_ranges.is_none(),
        "renderer ranges already reserved"
    );
    // The title publishes two adjacent arena ranges after its console ring.
    // The native pool starts these at offset zero. Each future bind must
    // check its resource's Vulkan memory requirements against its own range.
    let ranges = startup_ranges(first, second, pool.capacity)?;
    eprintln!(
        "SkylineVice native device-local startup ranges: [{:#x}, {:#x}) and [{:#x}, {:#x})",
        ranges[0].start, ranges[0].end, ranges[1].start, ranges[1].end
    );
    pool.startup_ranges = Some(ranges);
    Ok(())
}

pub(crate) fn check_clear_configuration_formats(
    colors: &[vk::Format],
    depth: vk::Format,
) -> Result<()> {
    let pool = RENDERER_POOL
        .lock()
        .map_err(|_| anyhow::anyhow!("renderer pool lock poisoned"))?;
    let pool = pool
        .as_ref()
        .context("Vulkan renderer device is unavailable")?;
    ensure!(
        pool.core_features.depth_clamp != 0,
        "Vulkan device lacks depth clamp for the title clear raster"
    );
    let features = |format| unsafe {
        pool.owner
            .instance
            .get_physical_device_format_properties(pool.physical, format)
            .optimal_tiling_features
    };
    for &format in colors {
        ensure!(
            features(format).contains(vk::FormatFeatureFlags::COLOR_ATTACHMENT),
            "Vulkan format {format:?} lacks optimal color attachment support"
        );
    }
    ensure!(
        features(depth).contains(vk::FormatFeatureFlags::DEPTH_STENCIL_ATTACHMENT),
        "Vulkan format {depth:?} lacks optimal depth attachment support"
    );
    Ok(())
}

pub(crate) fn create_zero_camera_constants() -> Result<OwnedBuffer> {
    let pool = RENDERER_POOL
        .lock()
        .map_err(|_| anyhow::anyhow!("renderer pool lock poisoned"))?;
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

pub(crate) fn with_startup_device<T>(
    work: impl FnOnce(&Instance, vk::PhysicalDevice, &Device) -> Result<T>,
) -> Result<T> {
    let pool = RENDERER_POOL
        .lock()
        .map_err(|_| anyhow::anyhow!("renderer pool lock poisoned"))?;
    let pool = pool.as_ref().context("missing renderer device")?;
    work(&pool.owner.instance, pool.physical, &pool.device)
}

pub(crate) fn with_startup_ped_sampler_bank<T>(
    work: impl FnOnce(
        &Device,
        &mut Option<crate::startup_output::startup_ped_samplers::PedSamplerBank>,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = RENDERER_POOL
        .lock()
        .map_err(|_| anyhow::anyhow!("renderer pool lock poisoned"))?;
    let Some(pool) = pool.as_mut() else {
        return Ok(None);
    };
    work(&pool.device, &mut pool.ped_samplers).map(Some)
}

pub(crate) fn with_startup_deferred_lighting<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        &mut crate::startup_targets::startup_deferred_lighting_targets::ChildTargets,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = RENDERER_POOL
        .lock()
        .map_err(|_| anyhow::anyhow!("renderer pool lock poisoned"))?;
    let Some(pool) = pool.as_mut() else { return Ok(None) };
    work(&pool.owner.instance, pool.physical, &pool.device, &mut pool.deferred_lighting).map(Some)
}

pub(crate) fn with_startup_row180_descriptor_banks<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        &mut crate::startup_row180_descriptor_banks::ChildDescriptorBanks,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = RENDERER_POOL
        .lock()
        .map_err(|_| anyhow::anyhow!("renderer pool lock poisoned"))?;
    let Some(pool) = pool.as_mut() else { return Ok(None) };
    work(&pool.owner.instance, pool.physical, &pool.device, &mut pool.row180_descriptors).map(Some)
}

pub(crate) fn with_startup_deferred_lighting_buffers<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        &mut crate::startup_deferred_lighting_buffers::Banks,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = RENDERER_POOL
        .lock()
        .map_err(|_| anyhow::anyhow!("renderer pool lock poisoned"))?;
    let Some(pool) = pool.as_mut() else { return Ok(None) };
    work(&pool.owner.instance, pool.physical, &pool.device, &mut pool.deferred_lighting_buffers).map(Some)
}

pub(crate) fn with_startup_row180_tiled_buffers<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        &mut crate::startup_row180_tiled_buffers::TiledBuffers,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = RENDERER_POOL
        .lock()
        .map_err(|_| anyhow::anyhow!("renderer pool lock poisoned"))?;
    let Some(pool) = pool.as_mut() else { return Ok(None) };
    work(&pool.owner.instance, pool.physical, &pool.device, &mut pool.row180_tiled_buffers).map(Some)
}

pub(crate) fn with_startup_row180_hair_global_buffers<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        &mut crate::startup_row180_hair_global_buffers::HairGlobalBuffers,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = RENDERER_POOL
        .lock()
        .map_err(|_| anyhow::anyhow!("renderer pool lock poisoned"))?;
    let Some(pool) = pool.as_mut() else { return Ok(None) };
    work(&pool.owner.instance, pool.physical, &pool.device, &mut pool.row180_hair_global_buffers).map(Some)
}

pub(crate) fn with_startup_row180_tiled_raw_buffers<T>(
    work: impl FnOnce(
        &Instance,
        vk::PhysicalDevice,
        &Device,
        &mut crate::startup_row180_tiled_raw_buffers::TiledRawBuffers,
    ) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = RENDERER_POOL
        .lock()
        .map_err(|_| anyhow::anyhow!("renderer pool lock poisoned"))?;
    let Some(pool) = pool.as_mut() else { return Ok(None) };
    work(&pool.owner.instance, pool.physical, &pool.device, &mut pool.row180_tiled_raw_buffers).map(Some)
}

pub(crate) fn with_startup_row180_ph_g1<T>(
    work: impl FnOnce(&Instance, vk::PhysicalDevice, &Device, &mut crate::startup_targets::startup_row180_ph_g1::PhG1Buffers) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = RENDERER_POOL
        .lock()
        .map_err(|_| anyhow::anyhow!("renderer pool lock poisoned"))?;
    let Some(pool) = pool.as_mut() else { return Ok(None) };
    work(&pool.owner.instance, pool.physical, &pool.device, &mut pool.row180_ph_g1).map(Some)
}

pub(crate) fn with_startup_row180_semantic_fallback<T>(
    work: impl FnOnce(&Instance, vk::PhysicalDevice, &Device, &mut crate::startup_row180_semantic_fallback::Resources) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = RENDERER_POOL
        .lock()
        .map_err(|_| anyhow::anyhow!("renderer pool lock poisoned"))?;
    let Some(pool) = pool.as_mut() else { return Ok(None) };
    work(&pool.owner.instance, pool.physical, &pool.device, &mut pool.row180_semantic_fallback).map(Some)
}

pub(crate) fn with_startup_row180_compute_graph<T>(
    work: impl FnOnce(&Instance, vk::PhysicalDevice, &Device, &mut startup_row180_compute_graph::Resources) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = RENDERER_POOL
        .lock()
        .map_err(|_| anyhow::anyhow!("renderer pool lock poisoned"))?;
    let Some(pool) = pool.as_mut() else { return Ok(None) };
    work(&pool.owner.instance, pool.physical, &pool.device, &mut pool.row180_compute_graph).map(Some)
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
    let mut pool = RENDERER_POOL
        .lock()
        .map_err(|_| anyhow::anyhow!("renderer pool lock poisoned"))?;
    let Some(pool) = pool.as_mut() else { return Ok(None) };
    work(&pool.owner.instance, pool.physical, &pool.device, pool.family, &mut pool.row181_vertices).map(Some)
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
    let mut pool = RENDERER_POOL
        .lock()
        .map_err(|_| anyhow::anyhow!("renderer pool lock poisoned"))?;
    let Some(pool) = pool.as_mut() else { return Ok(None) };
    work(&pool.owner.instance, pool.physical, &pool.device, pool.family, &mut pool.row180_ph_g2).map(Some)
}

pub(crate) fn with_startup_row181_indices<T>(
    work: impl FnOnce(&Instance, vk::PhysicalDevice, &Device, &mut crate::startup_row181_indices::IndexOwners) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = RENDERER_POOL
        .lock()
        .map_err(|_| anyhow::anyhow!("renderer pool lock poisoned"))?;
    let Some(pool) = pool.as_mut() else { return Ok(None) };
    work(&pool.owner.instance, pool.physical, &pool.device, &mut pool.row181_indices).map(Some)
}

pub(crate) fn with_startup_row189_vfx_vbuffer<T>(
    work: impl FnOnce(&Instance, vk::PhysicalDevice, &Device, &mut crate::startup_row189_vfx_vbuffer::Banks) -> Result<T>,
) -> Result<Option<T>> {
    let mut pool = RENDERER_POOL
        .lock()
        .map_err(|_| anyhow::anyhow!("renderer pool lock poisoned"))?;
    let Some(pool) = pool.as_mut() else { return Ok(None) };
    work(&pool.owner.instance, pool.physical, &pool.device, &mut pool.row189_vfx_vbuffer).map(Some)
}

pub(crate) fn create_startup_frame_commands() -> Result<crate::startup_frame_commands::FrameCommands> {
    let pool = RENDERER_POOL
        .lock()
        .map_err(|_| anyhow::anyhow!("renderer pool lock poisoned"))?;
    let pool = pool.as_ref().context("missing renderer device for recording")?;
    unsafe {
        let queue = pool.device.get_device_queue(pool.family, 0);
        crate::startup_frame_commands::FrameCommands::new(&pool.device, queue, pool.family)
    }
}

pub(crate) fn upload_startup_atlas(pixels: &[u8]) -> Result<PendingFontAtlas> {
    let mut pool = RENDERER_POOL
        .lock()
        .map_err(|_| anyhow::anyhow!("renderer pool lock poisoned"))?;
    let pool = pool
        .as_mut()
        .context("missing renderer device for atlas upload")?;
    let queue = unsafe { pool.device.get_device_queue(pool.family, 0) };
    let atlas = AtlasUploadContext {
        instance: &pool.owner.instance,
        physical_device: pool.physical,
        device: &pool.device,
        graphics_queue: queue,
        graphics_family: pool.family,
    };
    let upload = || unsafe {
        atlas.upload(
            vk::Format::R8_UNORM,
            vk::Extent2D {
                width: 256,
                height: 128,
            },
            pixels,
        )
    };
    let Some(template) = pool.atlas_capture.as_ref() else {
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
    pool.atlas_capture = None;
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
    let pool = RENDERER_POOL
        .lock()
        .map_err(|_| anyhow::anyhow!("renderer pool lock poisoned"))?;
    let pool = pool
        .as_ref()
        .context("missing renderer for default texture")?;
    let context = AtlasUploadContext {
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
    work: impl FnOnce(&AtlasUploadContext<'_>) -> Result<T>,
) -> Result<T> {
    let pool = RENDERER_POOL
        .lock()
        .map_err(|_| anyhow::anyhow!("renderer pool lock poisoned"))?;
    let pool = pool.as_ref().context("missing renderer for mode-2 im textures")?;
    let context = AtlasUploadContext {
        instance: &pool.owner.instance,
        physical_device: pool.physical,
        device: &pool.device,
        graphics_queue: unsafe { pool.device.get_device_queue(pool.family, 0) },
        graphics_family: pool.family,
    };
    work(&context)
}

unsafe fn try_open_pool(
    owner: &RendererInstance,
    physical: vk::PhysicalDevice,
    capacity: u64,
) -> Result<(
    Device,
    u32,
    vk::DeviceMemory,
    vk::Semaphore,
    vk::PhysicalDeviceFeatures,
    f32,
    std::result::Result<(), &'static str>,
    DevicePlan,
)> {
    unsafe {
        let instance = &owner.instance;
        let mut maintenance = vk::PhysicalDeviceMaintenance3Properties::default();
        let mut properties = vk::PhysicalDeviceProperties2::default().push_next(&mut maintenance);
        instance.get_physical_device_properties2(physical, &mut properties);
        let properties = properties.properties;
        let name = CStr::from_ptr(properties.device_name.as_ptr()).to_string_lossy();
        ensure!(
            properties.api_version >= vk::API_VERSION_1_3,
            "{name} lacks Vulkan 1.3"
        );
        ensure!(
            capacity <= maintenance.max_memory_allocation_size,
            "{name} allocation limit is below the requested pool size"
        );
        let win32_surface = khr::win32_surface::Instance::new(&owner.entry, instance);
        let family = instance
            .get_physical_device_queue_family_properties(physical)
            .iter()
            .enumerate()
            .find(|&(index, q)| {
                q.queue_count != 0
                    && q.queue_flags
                        .contains(vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE)
                    && win32_surface
                        .get_physical_device_win32_presentation_support(physical, index as u32)
            })
            .map(|(index, _)| index as u32)
            .with_context(|| {
                format!("{name} has no graphics, compute, and Windows presentation queue")
            })?;
        let memory = instance.get_physical_device_memory_properties(physical);
        let (index, _) = memory.memory_types[..memory.memory_type_count as usize]
            .iter()
            .enumerate()
            .filter(|(_, ty)| {
                ty.property_flags
                    .contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
                    && !ty.property_flags.intersects(
                        vk::MemoryPropertyFlags::PROTECTED
                            | vk::MemoryPropertyFlags::LAZILY_ALLOCATED,
                    )
                    && memory.memory_heaps[ty.heap_index as usize].size >= capacity
            })
            .min_by_key(|(_, ty)| {
                ty.property_flags
                    .contains(vk::MemoryPropertyFlags::HOST_VISIBLE)
            })
            .with_context(|| format!("{name} has no device-local memory type for the pool"))?;
        let queues = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(family)
            .queue_priorities(&[1.0])];
        let extensions = instance.enumerate_device_extension_properties(physical)?;
        let supports = |name| {
            extensions
                .iter()
                .any(|e| e.extension_name_as_c_str() == Ok(name))
        };
        let ray_extensions = [
            khr::acceleration_structure::NAME,
            khr::ray_tracing_pipeline::NAME,
            khr::deferred_host_operations::NAME,
        ];
        let ray_candidate = ray_extensions.iter().copied().all(supports);
        let timing_extensions = [c"VK_EXT_present_timing", c"VK_KHR_present_id2", khr::calibrated_timestamps::NAME];
        let mut relative_present_timing = if !owner.surface_capabilities2 {
            Err("Vulkan instance lacks VK_KHR_get_surface_capabilities2")
        } else if !extensions.iter().any(|extension| {
            extension.extension_name_as_c_str() == Ok(timing_extensions[0])
                && extension.spec_version >= 3
        }) {
            Err("Vulkan device lacks VK_EXT_present_timing revision 3")
        } else if !timing_extensions[1..].iter().copied().all(supports) {
            Err("VK_EXT_present_timing needs VK_KHR_present_id2 and VK_KHR_calibrated_timestamps")
        } else {
            Ok(())
        };
        let mut v12 = vk::PhysicalDeviceVulkan12Features::default();
        let mut v13 = vk::PhysicalDeviceVulkan13Features::default();
        let mut acceleration = vk::PhysicalDeviceAccelerationStructureFeaturesKHR::default();
        let mut ray_pipeline = vk::PhysicalDeviceRayTracingPipelineFeaturesKHR::default();
        let mut timing = present_timing::Features::default();
        let mut features = vk::PhysicalDeviceFeatures2::default()
            .push_next(&mut v12)
            .push_next(&mut v13);
        if ray_candidate {
            features = features
                .push_next(&mut acceleration)
                .push_next(&mut ray_pipeline);
        }
        if relative_present_timing.is_ok() {
            features = features.push_next(&mut timing);
        }
        instance.get_physical_device_features2(physical, &mut features);
        let depth_clamp = features.features.depth_clamp != 0;
        let mut core_features = vk::PhysicalDeviceFeatures::default()
            .depth_clamp(depth_clamp)
            .image_cube_array(features.features.image_cube_array != 0)
            .texture_compression_bc(features.features.texture_compression_bc != 0)
            .sampler_anisotropy(features.features.sampler_anisotropy == vk::TRUE);
        if relative_present_timing.is_ok() && timing.relative_time == vk::FALSE {
            relative_present_timing = Err("Vulkan device does not support presentAtRelativeTime");
        }
        ensure!(
            v12.timeline_semaphore != 0 && v13.synchronization2 != 0,
            "{name} lacks timeline semaphores or synchronization2"
        );
        ensure!(v13.dynamic_rendering != 0, "{name} lacks dynamic rendering");
        let buffer_address = v12.buffer_device_address != 0;
        let ray_enabled = ray_candidate
            && buffer_address
            && acceleration.acceleration_structure != 0
            && ray_pipeline.ray_tracing_pipeline != 0;
        let mut enabled12 = vk::PhysicalDeviceVulkan12Features::default()
            .timeline_semaphore(true)
            .buffer_device_address(buffer_address);
        let mut enabled13 = vk::PhysicalDeviceVulkan13Features::default()
            .synchronization2(true)
            .dynamic_rendering(true);
        let mut device_extensions = vec![khr::swapchain::NAME.as_ptr()];
        let decode_plan = DevicePlan::probe(instance, physical, vk::API_VERSION_1_3, family)?;
        device_extensions.extend(decode_plan.extension_names().iter().map(|name| name.as_ptr()));
        if let Some(features) = decode_plan.compute_features() {
            features.apply(&mut core_features, &mut enabled12);
        }
        if ray_enabled {
            device_extensions.extend(ray_extensions.iter().map(|name| name.as_ptr()));
        }
        if relative_present_timing.is_ok() {
            device_extensions.extend(timing_extensions.iter().map(|name| name.as_ptr()));
        }
        let mut enable_timing = present_timing::Features::default();
        enable_timing.relative_time = vk::TRUE;
        let mut enable_acceleration = vk::PhysicalDeviceAccelerationStructureFeaturesKHR::default()
            .acceleration_structure(true);
        let mut enable_ray =
            vk::PhysicalDeviceRayTracingPipelineFeaturesKHR::default().ray_tracing_pipeline(true);
        let mut enable_decompression = decode_plan.decompression_features();
        let mut enable_maintenance5 = decode_plan.maintenance5_features();
        let mut device_info = vk::DeviceCreateInfo::default()
            .queue_create_infos(&queues)
            .enabled_extension_names(&device_extensions)
            .enabled_features(&core_features)
            .push_next(&mut enabled12)
            .push_next(&mut enabled13);
        if let Some(features) = enable_decompression.as_mut() {
            device_info = device_info.push_next(features);
        }
        if let Some(features) = enable_maintenance5.as_mut() {
            device_info = device_info.push_next(features);
        }
        if ray_enabled {
            device_info = device_info
                .push_next(&mut enable_acceleration)
                .push_next(&mut enable_ray);
        }
        if relative_present_timing.is_ok() {
            device_info = device_info.push_next(&mut enable_timing);
        }
        let device = instance
            .create_device(physical, &device_info, None)
            .with_context(|| format!("create Vulkan device on {name}"))?;
        let mut address_flags =
            vk::MemoryAllocateFlagsInfo::default().flags(vk::MemoryAllocateFlags::DEVICE_ADDRESS);
        let mut info = vk::MemoryAllocateInfo::default()
            .allocation_size(capacity)
            .memory_type_index(index as u32);
        if buffer_address {
            info = info.push_next(&mut address_flags);
        }
        match device.allocate_memory(&info, None) {
            Ok(memory) => {
                let mut timeline_info = vk::SemaphoreTypeCreateInfo::default()
                    .semaphore_type(vk::SemaphoreType::TIMELINE);
                let timeline = match device.create_semaphore(
                    &vk::SemaphoreCreateInfo::default().push_next(&mut timeline_info),
                    None,
                ) {
                    Ok(timeline) => timeline,
                    Err(error) => {
                        device.free_memory(memory, None);
                        device.destroy_device(None);
                        return Err(error).context("create renderer timeline");
                    }
                };
                if let Err(error) = crate::startup_frame_completion::install_completion_timelines(&device) {
                    device.destroy_semaphore(timeline, None);
                    device.free_memory(memory, None);
                    device.destroy_device(None);
                    return Err(error).context("install engine completion timelines");
                }
                eprintln!(
                    "SkylineVice Vulkan renderer pool: {capacity} bytes on {name}, type {index}"
                );
                eprintln!(
                    "SkylineVice Vulkan queue features: timeline, synchronization2, dynamic rendering, ray tracing {ray_enabled}, buffer device address {buffer_address}, sampler anisotropy {} (limit {}x)",
                    core_features.sampler_anisotropy == vk::TRUE,
                    properties.limits.max_sampler_anisotropy,
                );
                Ok((
                    device,
                    family,
                    memory,
                    timeline,
                    core_features,
                    properties.limits.max_sampler_anisotropy,
                    relative_present_timing,
                    decode_plan,
                ))
            }
            Err(error) => {
                device.destroy_device(None);
                Err(error)
                    .with_context(|| format!("{name} could not allocate renderer pool memory"))
            }
        }
    }
}

pub(crate) struct RendererOutput {
    _primary: PrimaryOutputTarget,
    color_space: vk::ColorSpaceKHR,
    device: Device,
    loader: khr::surface::Instance,
    surface: vk::SurfaceKHR,
    swapchains: khr::swapchain::Device,
    swapchain: vk::SwapchainKHR,
    images: Vec<vk::Image>,
    views: Vec<vk::ImageView>,
    companion_views: Vec<vk::ImageView>,
    generation: u64,
    queue: vk::Queue,
    frame_output: Option<FrameOutput>,
    capture_window: Option<TitleFrameCaptureWindow>,
    composition: Option<Arc<CompositionPipeline>>,
    sampler_anisotropy_enabled: bool,
    max_sampler_anisotropy: f32,
    relative_present_timing: std::result::Result<vk::Flags, &'static str>,
}

pub(crate) struct RecordedPrimary {
    frame: FrameGeneration,
    pub lease: AcquiredOutput,
    pub image: vk::Image,
    pub view: vk::ImageView,
    pub range: vk::ImageSubresourceRange,
    pub layout: vk::ImageLayout,
    pub access: vk::AccessFlags2,
    pub first_access_stage: vk::PipelineStageFlags2,
}

pub(crate) struct StartupCallbackDraw<'a> {
    pub packed_rgba: u32,
    pub pipeline: &'a ProgressPipeline,
    pub vertices: ProgressVertices,
    pub vertex_bytes: &'a [u8; PROGRESS_VERTEX_BYTES],
    pub transforms: &'a ProgressTransforms,
    pub viewport: vk::Viewport,
    pub scissor: vk::Rect2D,
}

pub(crate) struct PrimarySubmission {
    pub submitted: SubmittedFrame,
    pub present: Result<PresentResult>,
}

impl RendererOutput {
    /// Fetch the existing HWND and instance only for the selected diagnostic epoch.
    pub(crate) fn begin_frame_capture(output: &Mutex<Self>, epoch: u32) -> Option<TitleFrameCapture> {
        TitleFrameCapture::begin(epoch, |template| {
            let output = output
                .lock()
                .map_err(|_| anyhow::anyhow!("renderer output lock poisoned"))?;
            let window = output
                .capture_window
                .as_ref()
                .context("missing title frame capture window")?;
            // This scope lives on the renderer worker, whose output/window owners
            // outlive the recording and discard it before teardown.
            unsafe { window.begin(output.loader.instance(), template) }
        })
    }

    /// Lazily realize the immutable mounted im selection for this output.
    /// Supply the same published effect and technique throughout this output's
    /// lifetime. Frame receipts retain the pipeline independently of this cache.
    pub(crate) fn composition_pipeline(
        &mut self,
        readiness: &EffectReadiness,
        early_im: &EarlyImUse,
    ) -> Result<Arc<CompositionPipeline>> {
        if let Some(pipeline) = &self.composition {
            return Ok(Arc::clone(pipeline));
        }
        let pipeline = unsafe {
            CompositionPipeline::new(
                &self.device,
                readiness,
                early_im,
                self.sampler_anisotropy_enabled,
                self.max_sampler_anisotropy,
            )?
        };
        self.composition = Some(Arc::clone(&pipeline));
        Ok(pipeline)
    }

    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    pub(crate) fn settings(&self) -> (vk::Extent2D, vk::Format, vk::ColorSpaceKHR) {
        (
            self._primary.extent(),
            self._primary.image_format(),
            self.color_space,
        )
    }

    /// Retail 0x0852232E takes effect after the current flip is queued.
    /// The logical 60 Hz basis selects the rate and remains separate from
    /// SDL's observed host mode and the compositor's physical cadence.
    pub(crate) fn set_flip_rate(
        &mut self,
        generation: u64,
        rate: u32,
        interval_us: u32,
        logical_hz: u32,
    ) -> Result<()> {
        ensure!(generation == self.generation, "flip-rate output generation changed");
        ensure!(
            (rate, interval_us, logical_hz) == (2, 33_333, 60),
            "unverified retail flip rate {rate}, interval {interval_us} us, logical basis {logical_hz} Hz"
        );
        let stages = self.relative_present_timing
            .map_err(|reason| anyhow::anyhow!("native flip pacing unavailable: {reason}"))?;
        let output = self.frame_output.as_mut().context("missing primary output synchronization")?;
        let pool = RENDERER_POOL
            .lock()
            .map_err(|_| anyhow::anyhow!("renderer pool lock poisoned"))?;
        let pool = pool.as_ref().context("Vulkan renderer device is unavailable")?;
        let clock = unsafe {
            present_timing::relative_timing(&pool.owner.instance, &self.device, self.swapchain, stages)?
        };
        output.set_flip_interval(clock, u64::from(interval_us) * 1_000)?;
        eprintln!(
            "SkylineVice armed Vulkan FIFO relative presentation timing for generation {generation}: rate {rate}, interval {interval_us} us, logical basis {logical_hz} Hz"
        );
        Ok(())
    }

    pub(crate) fn record_primary_clear(
        &mut self,
        commands: &mut FrameCommands,
        generation: u64,
        title_slot: u32,
        area: vk::Rect2D,
    ) -> Result<RecordedPrimary> {
        ensure!(
            area == self.primary_area(),
            "primary clear is outside the verified full RGBA8 view"
        );
        let mut primary = self.acquire_primary(commands, generation, title_slot)?;
        let cleared = self.primary_frame(commands, &primary).and_then(|frame| {
            let target = self.primary_attachment(&primary);
            unsafe {
                record_full_attachment_clear(
                    &ClearRecording {
                        device: &self.device,
                        command_buffer: frame.command_buffer(),
                        dynamic_rendering_enabled: true,
                    },
                    Some(&target),
                    None,
                )?;
            }
            Ok(())
        });
        if let Err(error) = cleared {
            self.abandon_primary_after_error(commands, primary.lease);
            return Err(error);
        }
        primary.access = vk::AccessFlags2::COLOR_ATTACHMENT_WRITE;
        let acquired = primary.lease;
        eprintln!(
            "SkylineVice recorded title primary color clear generation {}, title slot {}, acquired image {} ({:?}, color view {:?}): {:?} to {:?}, mip/layer 0+1, full RGBA and sample 0, pending bits [0, 0, 0, 0]",
            acquired.generation(), acquired.title_slot(), acquired.image_index(), primary.image,
            primary.view, acquired.old_layout(), primary.layout,
        );
        Ok(primary)
    }

    /// Begin color attachment use for the active recording. The acquired
    /// image starts in the layout tracked by the swapchain owner.
    /// Record a color write before submission, or abandon the lease on failure.
    pub(crate) fn acquire_primary(
        &mut self,
        commands: &mut FrameCommands,
        generation: u64,
        title_slot: u32,
    ) -> Result<RecordedPrimary> {
        let frame = commands.active().context("missing live primary recording")?;
        ensure!(generation == self.generation, "primary output generation changed");
        ensure!(
            self._primary.image_format() == vk::Format::R8G8B8A8_UNORM,
            "primary output requires the verified RGBA8 view"
        );
        if self.frame_output.is_none() {
            self.frame_output = Some(unsafe {
                FrameOutput::new(
                    &self.device,
                    &self.swapchains,
                    self.queue,
                    OutputGeneration {
                        swapchain: self.swapchain,
                        image_count: self.images.len(),
                        title_slot_count: self._primary.title_slot_count(),
                        generation,
                        present_completion: PresentCompletion::Reacquire,
                    },
                )?
            });
        }
        let output = self.frame_output.as_mut().context("missing primary output synchronization")?;
        let result = output.acquire(commands, frame.key(), title_slot, 1_000_000_000)?;
        let AcquireResult::Acquired(acquired) = result else {
            anyhow::bail!("primary acquisition did not provide an image: {result:?}");
        };
        let recorded = (|| -> Result<RecordedPrimary> {
            ensure!(!acquired.suboptimal(), "primary output requires recreation after suboptimal acquire");
            let info = vk::SwapchainCreateInfoKHR::default()
                .image_format(self._primary.image_format())
                .image_color_space(self.color_space)
                .image_extent(self._primary.extent())
                .image_array_layers(1)
                .image_usage(self._primary.image_usage());
            let binding = unsafe {
                self._primary.bind_acquired(&info, &self.images, &self.views,
                    acquired.title_slot(), acquired.image_index())?
            };
            let StartupClear::Color(rgba) = binding.clear else {
                anyhow::bail!("primary resource does not own a color clear");
            };
            ensure!(
                rgba.map(f32::to_bits) == [0; 4]
                    && binding.samples == vk::SampleCountFlags::TYPE_1
                    && binding.range.base_mip_level == 0 && binding.range.level_count == 1
                    && binding.range.base_array_layer == 0 && binding.range.layer_count == 1
                    && binding.range.aspect_mask == vk::ImageAspectFlags::COLOR,
                "primary pending value, sample mode or acquired range changed"
            );
            let layout = vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL;
            let stage = vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT;
            let barrier = vk::ImageMemoryBarrier2::default()
                .src_stage_mask(stage)
                .dst_stage_mask(stage)
                .dst_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE)
                .old_layout(acquired.old_layout())
                .new_layout(layout)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(*binding.image)
                .subresource_range(binding.range);
            unsafe {
                self.device.cmd_pipeline_barrier2(
                    frame.command_buffer(),
                    &vk::DependencyInfo::default().image_memory_barriers(&[barrier]),
                );
            }
            Ok(RecordedPrimary {
                frame: frame.key(),
                lease: acquired,
                image: *binding.image,
                view: *binding.view,
                range: binding.range,
                layout,
                access: vk::AccessFlags2::NONE,
                first_access_stage: stage,
            })
        })();
        if recorded.is_err() {
            self.abandon_primary_after_error(commands, acquired);
        }
        recorded
    }

    fn primary_area(&self) -> vk::Rect2D {
        vk::Rect2D {
            offset: vk::Offset2D::default(),
            extent: self._primary.extent(),
        }
    }

    fn primary_attachment(&self, primary: &RecordedPrimary) -> ClearAttachment {
        ClearAttachment {
            image: primary.image,
            view: primary.view,
            format: self._primary.image_format(),
            samples: vk::SampleCountFlags::TYPE_1,
            layout: primary.layout,
            extent: self._primary.extent(),
            view_range: primary.range,
            clear_range: primary.range,
            area: self.primary_area(),
            coverage: ClearCoverage::FullPixelsAndSamples,
            value: ClearValue::Color([0.0; 4]),
        }
    }

    fn primary_frame(
        &self,
        commands: &FrameCommands,
        primary: &RecordedPrimary,
    ) -> Result<RecordingFrame> {
        let frame = commands.active().context("missing live primary recording")?;
        let index = primary.lease.image_index() as usize;
        ensure!(
            primary.frame == frame.key()
                && primary.lease.generation() == self.generation
                && self.images.get(index) == Some(&primary.image)
                && self.views.get(index) == Some(&primary.view),
            "recorded primary does not match the live acquired backing"
        );
        ensure!(
            primary.layout == vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL
                && primary.first_access_stage == vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
            "recorded primary does not have the expected color attachment layout and stage"
        );
        Ok(frame)
    }

    /// Record the callback's full RGBA8 clear and progress draw on the
    /// existing primary lease, after acquisition or the first-frame clear.
    ///
    /// # Safety
    /// Pass the unchanged lease and its active recording outside any rendering
    /// scope. The only previous image accesses may be the acquired layout
    /// transition and primary color attachment accesses on this recording.
    /// Supply a compatible single-sample RGBA8 pipeline and valid dynamic state
    /// and vertex slice on this device. The slice must be safe to update and
    /// have TRANSFER_DST and VERTEX_BUFFER usage. Retain the pipeline and
    /// buffer through the submission receipt. Abandon the lease on error.
    pub(crate) unsafe fn record_startup_callback(
        &self,
        commands: &FrameCommands,
        primary: &mut RecordedPrimary,
        draw: StartupCallbackDraw<'_>,
    ) -> Result<()> {
        let frame = self.primary_frame(commands, primary)?;
        let command = frame.command_buffer();
        let target = self.primary_attachment(primary);
        let stage = vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT;
        let write = vk::AccessFlags2::COLOR_ATTACHMENT_WRITE;
        ensure!(
            primary.access.is_empty() || primary.access == write,
            "unexpected primary access before startup callback"
        );
        let color_dependency = |dst_access| {
            vk::ImageMemoryBarrier2::default()
                .src_stage_mask(stage)
                .src_access_mask(write)
                .dst_stage_mask(stage)
                .dst_access_mask(dst_access)
                .old_layout(primary.layout)
                .new_layout(primary.layout)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(primary.image)
                .subresource_range(primary.range)
        };
        unsafe {
            draw.vertices.record_upload(&self.device, frame, draw.vertex_bytes)?;
            if primary.access == write {
                // Order the callback clear after any earlier attachment store.
                self.device.cmd_pipeline_barrier2(
                    command,
                    &vk::DependencyInfo::default().image_memory_barriers(&[color_dependency(write)]),
                );
            }
            record_color_clear(&self.device, frame, &target, draw.packed_rgba)?;
            // Preserve the clear for the progress scope's attachment load.
            self.device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().image_memory_barriers(&[color_dependency(
                    vk::AccessFlags2::COLOR_ATTACHMENT_READ | write,
                )]),
            );
            let color = vk::RenderingAttachmentInfo::default()
                .image_view(target.view)
                .image_layout(target.layout)
                .load_op(vk::AttachmentLoadOp::LOAD)
                .store_op(vk::AttachmentStoreOp::STORE);
            self.device.cmd_begin_rendering(
                command,
                &vk::RenderingInfo::default()
                    .render_area(target.area)
                    .layer_count(1)
                    .color_attachments(&[color]),
            );
            let recorded = draw.pipeline.record(
                frame,
                draw.vertices,
                draw.transforms,
                draw.viewport,
                draw.scissor,
            );
            self.device.cmd_end_rendering(command);
            recorded?;
        }
        primary.access = write;
        Ok(())
    }

    /// An outer error abandons the unsubmitted lease. An accepted submission
    /// retains its receipt even when WSI rejects the presentation.
    ///
    /// # Safety
    /// Supply the unchanged primary record with its originating output and
    /// command owner. End all rendering scopes and synchronize other use of
    /// the command buffer. The primary color write must be its last image
    /// access. Retain all recorded resources through submission completion.
    pub(crate) unsafe fn submit_and_present_primary(
        &mut self,
        commands: &mut FrameCommands,
        primary: RecordedPrimary,
        title_image: *mut u8,
    ) -> Result<PrimarySubmission> {
        let lease = primary.lease;
        let result = (|| {
            let frame = self.primary_frame(commands, &primary)?;
            ensure!(
                primary.access == vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
                "recorded primary does not have the expected color attachment access"
            );
            let output = self
                .frame_output
                .as_mut()
                .context("missing primary output synchronization")?;
            // Other renderer submissions serialize on this same queue lock.
            let _queue = RENDERER_POOL
                .lock()
                .map_err(|_| anyhow::anyhow!("renderer pool lock poisoned"))?;
            let barrier = vk::ImageMemoryBarrier2::default()
                .src_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
                .src_access_mask(primary.access)
                .dst_stage_mask(vk::PipelineStageFlags2::NONE)
                .old_layout(primary.layout)
                .new_layout(vk::ImageLayout::PRESENT_SRC_KHR)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(primary.image)
                .subresource_range(primary.range);
            unsafe {
                self.device.cmd_pipeline_barrier2(
                    frame.command_buffer(),
                    &vk::DependencyInfo::default().image_memory_barriers(&[barrier]),
                );
                let submitted =
                    output.submit(commands, lease, vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT, Some(title_image))?;
                let present = output.present(lease);
                Ok(PrimarySubmission { submitted, present })
            }
        })();
        if result.is_err() {
            self.abandon_primary_after_error(commands, lease);
        }
        result
    }

    pub(crate) fn abandon_primary(&mut self, commands: &mut FrameCommands, lease: AcquiredOutput) -> Result<()> {
        let output = self.frame_output.as_mut().context("missing primary output synchronization")?;
        output.abandon(lease)?;
        let aborted = if commands.active().is_some_and(|frame| frame.key() == lease.frame()) {
            unsafe { commands.abort(lease.frame()) }
        } else {
            Ok(())
        };
        match output.retire(commands, 1_000_000_000) {
            Ok(Retirement::Ready) => eprintln!("SkylineVice retired abandoned primary acquisition"),
            Ok(state) => eprintln!("SkylineVice retained abandoned primary resources: {state:?}"),
            Err(error) => return Err(error).context("retire abandoned primary acquisition"),
        }
        aborted
    }

    pub(crate) fn abandon_primary_after_error(&mut self, commands: &mut FrameCommands, lease: AcquiredOutput) {
        if let Err(error) = self.abandon_primary(commands, lease) {
            eprintln!("SkylineVice failed to abandon primary: {error:#}");
        }
    }
}

impl Drop for RendererOutput {
    fn drop(&mut self) {
        if self.frame_output.as_ref().is_some_and(|output| !output.can_destroy()) {
            eprintln!("SkylineVice retained primary swapchain resources pending WSI retirement");
            return;
        }
        drop(self.frame_output.take());
        unsafe {
            for view in self.views.drain(..).chain(self.companion_views.drain(..)) {
                self.device.destroy_image_view(view, None);
            }
            if self.swapchain != vk::SwapchainKHR::null() {
                self.swapchains.destroy_swapchain(self.swapchain, None);
            }
            self.loader.destroy_surface(self.surface, None);
        }
    }
}

pub(crate) fn create_output(
    window: &Window,
    primary: PrimaryOutputTarget,
) -> Result<RendererOutput> {
    let pool = RENDERER_POOL
        .lock()
        .map_err(|_| anyhow::anyhow!("renderer pool lock poisoned"))?;
    let pool = pool
        .as_ref()
        .context("Vulkan renderer device is unavailable")?;
    let instance = &pool.owner.instance;
    for extension in window.vulkan_instance_extensions()? {
        ensure!(
            extension.as_bytes() == khr::surface::NAME.to_bytes()
                || extension.as_bytes() == khr::win32_surface::NAME.to_bytes(),
            "Vulkan instance lacks SDL extension {extension:?}"
        );
    }
    unsafe {
        let mut output = RendererOutput {
            _primary: primary,
            color_space: vk::ColorSpaceKHR::SRGB_NONLINEAR,
            device: pool.device.clone(),
            loader: khr::surface::Instance::new(&pool.owner.entry, instance),
            surface: window.vulkan_create_surface(instance.handle())?,
            swapchains: khr::swapchain::Device::new(instance, &pool.device),
            swapchain: vk::SwapchainKHR::null(),
            images: Vec::new(),
            views: Vec::new(),
            companion_views: Vec::new(),
            generation: NEXT_OUTPUT_GENERATION
                .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
                .map_err(|_| anyhow::anyhow!("output generations exhausted"))?,
            queue: pool.device.get_device_queue(pool.family, 0),
            frame_output: None,
            capture_window: TitleFrameCaptureWindow::from_window(window),
            composition: None,
            sampler_anisotropy_enabled: pool.core_features.sampler_anisotropy == vk::TRUE,
            max_sampler_anisotropy: pool.max_sampler_anisotropy,
            relative_present_timing: Err("swapchain timing has not been queried"),
        };
        ensure!(
            output.loader.get_physical_device_surface_support(
                pool.physical,
                pool.family,
                output.surface
            )?,
            "the renderer queue cannot present to the SDL window"
        );
        let caps = output
            .loader
            .get_physical_device_surface_capabilities(pool.physical, output.surface)?;
        let timing_stages = match pool.relative_present_timing {
            Ok(()) => {
                let mut timing = present_timing::SurfaceCapabilities::default();
                khr::get_surface_capabilities2::Instance::new(&pool.owner.entry, instance)
                    .get_physical_device_surface_capabilities2(
                        pool.physical,
                        &vk::PhysicalDeviceSurfaceInfo2KHR::default().surface(output.surface),
                        &mut vk::SurfaceCapabilities2KHR::default().push_next(&mut timing),
                    )
                    .context("query SDL surface timing capabilities")?;
                let stages = timing.stages;
                eprintln!(
                    "SkylineVice SDL surface timing: relative={}, absolute={}, timestamps={}, stages={stages:#x}",
                    timing.relative_time != vk::FALSE, timing.absolute_time != vk::FALSE,
                    timing.present_timing != vk::FALSE,
                );
                if timing.relative_time == vk::FALSE {
                    Err("SDL Vulkan surface does not support relative presentation timing")
                } else {
                    Ok(stages)
                }
            }
            Err(reason) => Err(reason),
        };
        use sdl3::sys::video::{SDL_GetCurrentDisplayMode, SDL_GetDisplayForWindow};
        let display = SDL_GetDisplayForWindow(window.raw());
        if let Some(mode) = SDL_GetCurrentDisplayMode(display).as_ref() {
            eprintln!(
                "SkylineVice SDL host display mode: {}x{} at {} Hz ({}/{})",
                mode.w, mode.h, mode.refresh_rate, mode.refresh_rate_numerator, mode.refresh_rate_denominator,
            );
        } else {
            eprintln!("SkylineVice SDL host display mode unavailable: {}", sdl3::get_error());
        }
        let formats = output
            .loader
            .get_physical_device_surface_formats(pool.physical, output.surface)?;
        let format = output._primary.image_format();
        let color_space = output.color_space;
        ensure!(
            formats.iter().any(|available| {
                available.format == format && available.color_space == color_space
            }),
            "the SDL surface cannot present logical {format:?} in {color_space:?}"
        );
        let usage = output._primary.image_usage();
        let storage_companion = usage.contains(vk::ImageUsageFlags::STORAGE);
        let mut features = vk::FormatFeatureFlags::COLOR_ATTACHMENT;
        if storage_companion {
            features |= vk::FormatFeatureFlags::STORAGE_IMAGE;
        }
        ensure!(
            instance
                .get_physical_device_format_properties(pool.physical, format)
                .optimal_tiling_features
                .contains(features),
            "the Vulkan device cannot use {format:?} with {features:?}"
        );
        let image_limits = instance
            .get_physical_device_image_format_properties(
                pool.physical,
                format,
                vk::ImageType::TYPE_2D,
                vk::ImageTiling::OPTIMAL,
                usage,
                vk::ImageCreateFlags::empty(),
            )
            .context("query Vulkan output image format and usage")?;
        let alpha = [
            vk::CompositeAlphaFlagsKHR::OPAQUE,
            vk::CompositeAlphaFlagsKHR::PRE_MULTIPLIED,
            vk::CompositeAlphaFlagsKHR::POST_MULTIPLIED,
            vk::CompositeAlphaFlagsKHR::INHERIT,
        ]
        .into_iter()
        .find(|flags| caps.supported_composite_alpha.contains(*flags))
        .context("the SDL surface has no supported alpha mode")?;
        let extent = output._primary.extent();
        let vk::Extent2D { width, height } = extent;
        ensure!(
            window.size_in_pixels() == (width, height)
                && width <= image_limits.max_extent.width
                && height <= image_limits.max_extent.height
                && (caps.current_extent.width == u32::MAX || caps.current_extent == extent)
                && (caps.min_image_extent.width..=caps.max_image_extent.width).contains(&width)
                && (caps.min_image_extent.height..=caps.max_image_extent.height).contains(&height),
            "the SDL surface cannot provide the requested {width}x{height} pixel extent"
        );
        ensure!(
            caps.supported_usage_flags.contains(usage),
            "the SDL surface does not support requested {usage:?} usage"
        );
        let title_target_count = output._primary.title_slot_count();
        let count = caps.min_image_count.max(title_target_count);
        ensure!(
            caps.max_image_count == 0 || count <= caps.max_image_count,
            "the SDL surface cannot support {title_target_count} requested targets"
        );
        let timing_flag = timing_stages.map_or_else(
            |_| vk::SwapchainCreateFlagsKHR::empty(),
            |_| present_timing::SWAPCHAIN_FLAG,
        );
        let info = vk::SwapchainCreateInfoKHR::default()
            .flags(timing_flag)
            .surface(output.surface)
            .min_image_count(count)
            .image_format(format)
            .image_color_space(color_space)
            .image_extent(extent)
            .image_array_layers(1)
            .image_usage(usage)
            .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
            .pre_transform(caps.current_transform)
            .composite_alpha(alpha)
            .present_mode(vk::PresentModeKHR::FIFO)
            .clipped(true);
        output._primary.check_swapchain(&info)?;
        output.swapchain = output.swapchains.create_swapchain(&info, None)?;
        output.relative_present_timing = timing_stages;
        output.images = output.swapchains.get_swapchain_images(output.swapchain)?;
        ensure!(
            output.images.len() >= count as usize,
            "the Vulkan swapchain returned too few images"
        );
        let color = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(1)
            .layer_count(1);
        for &image in &output.images {
            let view = vk::ImageViewCreateInfo::default()
                .image(image)
                .view_type(vk::ImageViewType::TYPE_2D)
                .format(format)
                .subresource_range(color);
            output
                .views
                .push(pool.device.create_image_view(&view, None)?);
            if storage_companion {
                let mut companion_usage =
                    vk::ImageViewUsageCreateInfo::default().usage(vk::ImageUsageFlags::STORAGE);
                output.companion_views.push(
                    pool.device
                        .create_image_view(&view.push_next(&mut companion_usage), None)?,
                );
            }
        }
        eprintln!(
            "SkylineVice Vulkan output: {}x{}, {format:?} views, {color_space:?} presentation, {} images and {} storage companion views on renderer queue family {}",
            extent.width,
            extent.height,
            output.images.len(),
            output.companion_views.len(),
            pool.family
        );
        Ok(output)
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
        let mut pool = RENDERER_POOL
            .lock()
            .map_err(|_| anyhow::anyhow!("renderer pool lock poisoned"))?;
        if let Some(pool) = pool.as_ref() {
            ensure!(
                pool.capacity == capacity,
                "renderer pool already has a different capacity"
            );
        } else {
            *pool = Some(RendererPool::new(capacity)?);
            crate::register_prim_root_resolvers()?;
        }
        Ok(())
    })();
    if let Err(error) = result {
        eprintln!("SkylineVice renderer pool initialization failed: {error:#}");
        return false;
    }
    true
}
use crate::startup_clear::{
    ClearAttachment, ClearCoverage, ClearRecording, ClearValue, record_full_attachment_clear,
};
use crate::startup_output::startup_row180_hair_graph::startup_row180_compute_graph;
