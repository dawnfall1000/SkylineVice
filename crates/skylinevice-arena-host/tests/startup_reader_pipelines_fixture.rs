//! Fixture DLL for test_ps5_reader_pipelines.py: the real startup_reader_pipelines.rs,
//! startup_reader_draws.rs (+ the handoff hook), startup_reader_chokes.rs (+ the
//! reader-draws integration), startup_callback_render.rs (+ pub lower_program),
//! startup_ui_material.rs and the FXDB decoders, under `--cfg reader_chokes_fixture`
//! (only the owner lookup tables differ). Driven through emitted x64 entry thunks
//! on a real Vulkan device.
// Built by the fixture scripts with `--cfg reader_chokes_fixture`; compiled out of plain `cargo check --tests`.
#![cfg(reader_chokes_fixture)]
#![allow(dead_code, clippy::missing_safety_doc, unexpected_cfgs)]

#[path = "../src/abi/startup_prim_exports.rs"]
mod startup_prim_exports;

use sv_prim::startup_reader_chokes;
use sv_prim::startup_reader_draws;
use sv_frame::startup_callback_render;
use sv_frame::startup_clear;
use sv_frame::startup_frame_commands;
use sv_effects::startup_effect_db;
use sv_effects::startup_effect_readiness;
#[path = "../src/ui/startup_ui_material.rs"]
mod startup_ui_material;
use sv_frame::startup_witness_trace;
use sv_vkcore::vk_formats;
#[path = "../src/prim/startup_reader_pipelines.rs"]
mod startup_reader_pipelines;

use anyhow::{Context, Result, ensure};
use ash::{Device, Entry, Instance, vk};
use startup_reader_chokes::{ImageRole, Lease, NativeBinding, Recording};
use startup_reader_draws as draws;
use std::sync::{Arc, Mutex};

struct Gpu {
    _entry: Entry,
    instance: Instance,
    physical: vk::PhysicalDevice,
    device: Device,
    queue: vk::Queue,
    pool: vk::CommandPool,
    command: vk::CommandBuffer,
    recording: bool,
    retained: Vec<Lease>,
    images: Vec<(vk::Image, vk::DeviceMemory, vk::ImageView, vk::Format)>,
    buffers: Vec<(vk::Buffer, vk::DeviceMemory)>,
    sampler: vk::Sampler,
    name: String,
}
unsafe impl Send for Gpu {}
static GPU: Mutex<Option<Gpu>> = Mutex::new(None);

struct Handle;

struct BufferLease {
    device: Device,
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
}
impl Drop for BufferLease {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_buffer(self.buffer, None);
            self.device.free_memory(self.memory, None);
        }
    }
}

fn memory_type(instance: &Instance, physical: vk::PhysicalDevice, bits: u32, flags: vk::MemoryPropertyFlags) -> Result<u32> {
    let props = unsafe { instance.get_physical_device_memory_properties(physical) };
    (0..props.memory_type_count)
        .find(|&i| bits & (1 << i) != 0 && props.memory_types[i as usize].property_flags.contains(flags))
        .context("memory type")
}

fn host_buffer(gpu: &Gpu, bytes: &[u8], usage: vk::BufferUsageFlags) -> Result<BufferLease> {
    unsafe {
        let buffer = gpu.device.create_buffer(&vk::BufferCreateInfo::default().size(bytes.len().max(16) as u64).usage(usage), None)?;
        let req = gpu.device.get_buffer_memory_requirements(buffer);
        let memory = gpu.device.allocate_memory(
            &vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(memory_type(
                &gpu.instance,
                gpu.physical,
                req.memory_type_bits,
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            )?),
            None,
        )?;
        gpu.device.bind_buffer_memory(buffer, memory, 0)?;
        let p = gpu.device.map_memory(memory, 0, req.size, vk::MemoryMapFlags::empty())? as *mut u8;
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
        gpu.device.unmap_memory(memory);
        Ok(BufferLease { device: gpu.device.clone(), buffer, memory })
    }
}

static UPLOADS: Mutex<u32> = Mutex::new(0);

fn uploader(_image: usize, bytes: &[u8], usage: vk::BufferUsageFlags) -> Result<draws::BufferSlice> {
    let guard = GPU.lock().unwrap();
    let gpu = guard.as_ref().context("gpu")?;
    let lease = Arc::new(host_buffer(gpu, bytes, usage)?);
    *UPLOADS.lock().unwrap() += 1;
    Ok(draws::BufferSlice { buffer: lease.buffer, offset: 0, range: bytes.len() as u64, lease })
}

fn setup() -> Result<String> {
    let entry = unsafe { Entry::load()? };
    let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
    let instance = unsafe { entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None)? };
    let physicals = unsafe { instance.enumerate_physical_devices()? };
    let name_of = |p: vk::PhysicalDevice| unsafe {
        let props = instance.get_physical_device_properties(p);
        std::ffi::CStr::from_ptr(props.device_name.as_ptr()).to_string_lossy().into_owned()
    };
    let physical = physicals
        .iter()
        .copied()
        .find(|&p| name_of(p).contains("5080"))
        .or_else(|| physicals.first().copied())
        .context("no Vulkan device")?;
    let family = unsafe { instance.get_physical_device_queue_family_properties(physical) }
        .iter()
        .position(|q| q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
        .context("graphics family")? as u32;
    let mut v13 = vk::PhysicalDeviceVulkan13Features::default().dynamic_rendering(true).synchronization2(true);
    let device = unsafe {
        instance.create_device(
            physical,
            &vk::DeviceCreateInfo::default()
                .queue_create_infos(&[vk::DeviceQueueCreateInfo::default().queue_family_index(family).queue_priorities(&[1.0])])
                .push_next(&mut v13),
            None,
        )?
    };
    let queue = unsafe { device.get_device_queue(family, 0) };
    let pool = unsafe {
        device.create_command_pool(
            &vk::CommandPoolCreateInfo::default().queue_family_index(family).flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER),
            None,
        )?
    };
    let command = unsafe {
        device.allocate_command_buffers(
            &vk::CommandBufferAllocateInfo::default().command_pool(pool).level(vk::CommandBufferLevel::PRIMARY).command_buffer_count(1),
        )?[0]
    };
    let sampler = unsafe {
        device.create_sampler(
            &vk::SamplerCreateInfo::default()
                .mag_filter(vk::Filter::NEAREST)
                .min_filter(vk::Filter::NEAREST)
                .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE),
            None,
        )?
    };
    let name = name_of(physical);
    *GPU.lock().unwrap() = Some(Gpu {
        _entry: entry,
        instance,
        physical,
        device,
        queue,
        pool,
        command,
        recording: false,
        retained: Vec::new(),
        images: Vec::new(),
        buffers: Vec::new(),
        sampler,
        name: name.clone(),
    });
    startup_reader_chokes::register_recorder(recorder)?;
    draws::register_uploader(uploader)?;
    Ok(name)
}

fn recorder(_image: usize, work: &mut dyn FnMut(&mut Recording<'_>) -> Result<()>) -> Result<bool> {
    // The provider/uploader lock GPU themselves: clone out what the recording needs.
    let (device, command) = {
        let guard = GPU.lock().unwrap();
        let gpu = guard.as_ref().context("gpu")?;
        if !gpu.recording {
            return Ok(false);
        }
        (gpu.device.clone(), gpu.command)
    };
    let mut retained: Vec<Lease> = Vec::new();
    let mut retain = |lease: Lease| -> Result<()> {
        retained.push(lease);
        Ok(())
    };
    let mut rec = Recording { device: &device, command, frame: 1, dynamic_rendering: true, retain: &mut retain };
    let result = work(&mut rec);
    GPU.lock().unwrap().as_mut().context("gpu")?.retained.extend(retained);
    result?;
    Ok(true)
}

fn begin() -> Result<()> {
    let mut guard = GPU.lock().unwrap();
    let gpu = guard.as_mut().context("gpu")?;
    unsafe {
        gpu.device.begin_command_buffer(gpu.command, &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT))?;
    }
    gpu.recording = true;
    Ok(())
}

fn submit() -> Result<()> {
    let retained = {
        let mut guard = GPU.lock().unwrap();
        let gpu = guard.as_mut().context("gpu")?;
        unsafe {
            gpu.device.end_command_buffer(gpu.command)?;
            gpu.device.queue_submit(gpu.queue, &[vk::SubmitInfo::default().command_buffers(&[gpu.command])], vk::Fence::null())?;
            gpu.device.queue_wait_idle(gpu.queue)?;
        }
        gpu.recording = false;
        std::mem::take(&mut gpu.retained)
    };
    drop(retained); // leases (pools, uploads) retire after the fence
    Ok(())
}

fn create_image(gpu: &mut Gpu, format: vk::Format) -> Result<usize> {
    let usage = vk::ImageUsageFlags::SAMPLED
        | vk::ImageUsageFlags::TRANSFER_DST
        | vk::ImageUsageFlags::TRANSFER_SRC
        | vk::ImageUsageFlags::COLOR_ATTACHMENT;
    unsafe {
        let image = gpu.device.create_image(
            &vk::ImageCreateInfo::default()
                .image_type(vk::ImageType::TYPE_2D)
                .format(format)
                .extent(vk::Extent3D { width: 64, height: 32, depth: 1 })
                .mip_levels(1)
                .array_layers(1)
                .samples(vk::SampleCountFlags::TYPE_1)
                .tiling(vk::ImageTiling::OPTIMAL)
                .usage(usage),
            None,
        )?;
        let req = gpu.device.get_image_memory_requirements(image);
        let memory = gpu.device.allocate_memory(
            &vk::MemoryAllocateInfo::default()
                .allocation_size(req.size)
                .memory_type_index(memory_type(&gpu.instance, gpu.physical, req.memory_type_bits, vk::MemoryPropertyFlags::DEVICE_LOCAL)?),
            None,
        )?;
        gpu.device.bind_image_memory(image, memory, 0)?;
        let view = gpu.device.create_image_view(
            &vk::ImageViewCreateInfo::default()
                .image(image)
                .view_type(vk::ImageViewType::TYPE_2D)
                .format(format)
                .subresource_range(color_range()),
            None,
        )?;
        gpu.images.push((image, memory, view, format));
    }
    Ok(gpu.images.len() - 1)
}

fn color_range() -> vk::ImageSubresourceRange {
    vk::ImageSubresourceRange { aspect_mask: vk::ImageAspectFlags::COLOR, base_mip_level: 0, level_count: 1, base_array_layer: 0, layer_count: 1 }
}

fn binding_for(gpu: &Gpu, index: usize, role: ImageRole, clear: Option<[f32; 4]>) -> NativeBinding {
    let (image, _, view, format) = gpu.images[index];
    NativeBinding::Image {
        owner: "fixture", dimensions: (1, 1),
        role,
        image,
        view,
        format,
        extent: vk::Extent3D { width: 64, height: 32, depth: 1 },
        usage: vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::COLOR_ATTACHMENT,
        range: color_range(),
        clear,
        lease: Arc::new(Handle),
    }
}

/// kind 0 colour target with creation clear, 1 colour target without clear,
/// 2 sampled view of image `aux`, 3 vertex/index buffer holding `bytes`,
/// 4 copy backing of image `aux` (role colour), 5 copy backing of `aux` (role sampled).
fn add_native(image_base: usize, record: usize, kind: u32, aux: usize, bytes: &[u8]) -> Result<usize> {
    let mut guard = GPU.lock().unwrap();
    let gpu = guard.as_mut().context("gpu")?;
    match kind {
        0 | 1 => {
            let index = create_image(gpu, vk::Format::R32G32B32A32_SFLOAT)?;
            let clear = (kind == 0).then_some([0.25, 0.5, 0.75, 1.0]);
            let b = binding_for(gpu, index, ImageRole::Color, clear);
            startup_reader_chokes::fixture::FIXTURE.lock().unwrap().push((image_base, record, b));
            Ok(index)
        }
        2 => {
            let b = binding_for(gpu, aux, ImageRole::Sampled, None);
            startup_reader_chokes::fixture::FIXTURE.lock().unwrap().push((image_base, record, b));
            Ok(aux)
        }
        3 => {
            let lease = Arc::new(host_buffer(
                gpu,
                bytes,
                vk::BufferUsageFlags::VERTEX_BUFFER | vk::BufferUsageFlags::INDEX_BUFFER | vk::BufferUsageFlags::STORAGE_BUFFER,
            )?);
            let b = NativeBinding::Buffer {
                owner: "fixture",
                buffer: lease.buffer,
                offset: 0,
                range: bytes.len() as u64,
                element_stride: None,
                shader_offset: 0,
                format: None,
                lease,
            };
            startup_reader_chokes::fixture::FIXTURE.lock().unwrap().push((image_base, record, b));
            Ok(0)
        }
        4 | 5 => {
            let role = if kind == 4 { ImageRole::Color } else { ImageRole::Sampled };
            let b = binding_for(gpu, aux, role, None);
            draws::fixture::COPY_IMAGES.lock().unwrap().push((
                image_base,
                record,
                draws::CopyImage { binding: b, mips: 1, layers: 1, volume: false },
            ));
            Ok(aux)
        }
        _ => anyhow::bail!("kind"),
    }
}

fn new_image() -> Result<usize> {
    let mut guard = GPU.lock().unwrap();
    let gpu = guard.as_mut().context("gpu")?;
    create_image(gpu, vk::Format::R32G32B32A32_SFLOAT)
}

/// Read texel (x,y) of image `index` (RGBA32F), from and back to `layout`.
fn read_texel(index: usize, layout: vk::ImageLayout, x: i32, y: i32, out: *mut f32) -> Result<()> {
    let guard = GPU.lock().unwrap();
    let gpu = guard.as_ref().context("gpu")?;
    let (image, _, _, _) = gpu.images[index];
    let staging = host_buffer(gpu, &[0u8; 16], vk::BufferUsageFlags::TRANSFER_DST)?;
    let barrier = |old, new| {
        vk::ImageMemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
            .src_access_mask(vk::AccessFlags2::MEMORY_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
            .dst_access_mask(vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE)
            .old_layout(old)
            .new_layout(new)
            .image(image)
            .subresource_range(color_range())
    };
    unsafe {
        let d = &gpu.device;
        d.begin_command_buffer(gpu.command, &vk::CommandBufferBeginInfo::default())?;
        d.cmd_pipeline_barrier2(gpu.command, &vk::DependencyInfo::default().image_memory_barriers(&[barrier(layout, vk::ImageLayout::TRANSFER_SRC_OPTIMAL)]));
        d.cmd_copy_image_to_buffer(
            gpu.command,
            image,
            vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            staging.buffer,
            &[vk::BufferImageCopy::default()
                .image_subresource(vk::ImageSubresourceLayers { aspect_mask: vk::ImageAspectFlags::COLOR, mip_level: 0, base_array_layer: 0, layer_count: 1 })
                .image_offset(vk::Offset3D { x, y, z: 0 })
                .image_extent(vk::Extent3D { width: 1, height: 1, depth: 1 })],
        );
        d.cmd_pipeline_barrier2(gpu.command, &vk::DependencyInfo::default().image_memory_barriers(&[barrier(vk::ImageLayout::TRANSFER_SRC_OPTIMAL, layout)]));
        d.end_command_buffer(gpu.command)?;
        d.queue_submit(gpu.queue, &[vk::SubmitInfo::default().command_buffers(&[gpu.command])], vk::Fence::null())?;
        d.queue_wait_idle(gpu.queue)?;
        let p = d.map_memory(staging.memory, 0, 16, vk::MemoryMapFlags::empty())? as *const f32;
        std::ptr::copy_nonoverlapping(p, out, 4);
        d.unmap_memory(staging.memory);
    }
    Ok(())
}

/// Fill image `index` (UNDEFINED -> COLOR_ATTACHMENT_OPTIMAL) with `value`
/// and hand its state to the tracker, as an upload owner would.
fn paint(image_base: usize, index: usize, value: [f32; 4]) -> Result<()> {
    let image = {
        let guard = GPU.lock().unwrap();
        let gpu = guard.as_ref().context("gpu")?;
        let image = gpu.images[index].0;
        let barrier = |old, new| {
            vk::ImageMemoryBarrier2::default()
                .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
                .src_access_mask(vk::AccessFlags2::MEMORY_WRITE)
                .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
                .dst_access_mask(vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE)
                .old_layout(old)
                .new_layout(new)
                .image(image)
                .subresource_range(color_range())
        };
        unsafe {
            let d = &gpu.device;
            d.begin_command_buffer(gpu.command, &vk::CommandBufferBeginInfo::default())?;
            d.cmd_pipeline_barrier2(gpu.command, &vk::DependencyInfo::default().image_memory_barriers(&[barrier(vk::ImageLayout::UNDEFINED, vk::ImageLayout::TRANSFER_DST_OPTIMAL)]));
            d.cmd_clear_color_image(gpu.command, image, vk::ImageLayout::TRANSFER_DST_OPTIMAL, &vk::ClearColorValue { float32: value }, &[color_range()]);
            d.cmd_pipeline_barrier2(gpu.command, &vk::DependencyInfo::default().image_memory_barriers(&[barrier(vk::ImageLayout::TRANSFER_DST_OPTIMAL, vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)]));
            d.end_command_buffer(gpu.command)?;
            d.queue_submit(gpu.queue, &[vk::SubmitInfo::default().command_buffers(&[gpu.command])], vk::Fence::null())?;
            d.queue_wait_idle(gpu.queue)?;
        }
        image
    };
    startup_reader_chokes::adopt_layout(
        image_base,
        image,
        vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
        vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
        vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
    )
}

fn status(result: Result<()>) -> u32 {
    match result {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("fixture error: {e:#}");
            1
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_setup(name: *mut u8, len: usize) -> u32 {
    sv_prim::startup_reader_chokes::fixture::enable();
    match setup() {
        Ok(n) => {
            let bytes = n.as_bytes();
            let k = bytes.len().min(len);
            unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), name, k) };
            0
        }
        Err(e) => {
            eprintln!("fixture setup: {e:#}");
            1
        }
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn fixture_begin() -> u32 {
    status(begin())
}
#[unsafe(no_mangle)]
pub extern "C" fn fixture_submit() -> u32 {
    status(submit())
}
#[unsafe(no_mangle)]
pub extern "C" fn fixture_add_native(image: usize, record: usize, kind: u32, aux: usize, bytes: *const u8, len: usize) -> i64 {
    let data = if bytes.is_null() { &[][..] } else { unsafe { std::slice::from_raw_parts(bytes, len) } };
    match add_native(image, record, kind, aux, data) {
        Ok(i) => i as i64,
        Err(e) => {
            eprintln!("fixture add: {e:#}");
            -1
        }
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn fixture_new_image() -> i64 {
    new_image().map(|i| i as i64).unwrap_or(-1)
}
#[unsafe(no_mangle)]
pub extern "C" fn fixture_paint(image: usize, index: usize, r: f32, g: f32, b: f32, a: f32) -> u32 {
    status(paint(image, index, [r, g, b, a]))
}
/// layout: 0 colour attachment, 1 shader read-only, 2 transfer dst.
#[unsafe(no_mangle)]
pub extern "C" fn fixture_read_texel(index: usize, layout: u32, x: i32, y: i32, out: *mut f32) -> u32 {
    let layout = match layout {
        0 => vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
        1 => vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
        _ => vk::ImageLayout::TRANSFER_DST_OPTIMAL,
    };
    status(read_texel(index, layout, x, y, out))
}
fn load_catalog(path: &str, mode_one: bool, logical: &str, skip: u64, len: usize) -> Result<Arc<startup_effect_readiness::EffectReadiness>> {
    use std::io::{Read, Seek, SeekFrom};
    let mut bytes = vec![0u8; len];
    let mut file = std::fs::File::open(path)?;
    if skip != 0 {
        file.seek(SeekFrom::Start(skip))?;
    }
    if len == 0 {
        bytes.clear();
        file.read_to_end(&mut bytes)?;
    } else {
        file.read_exact(&mut bytes)?;
    }
    let member = startup_effect_db::MountedMember { expected_path: logical, opened_path: logical, logical_len: bytes.len(), extended_stages: false };
    let catalog = if mode_one {
        startup_effect_db::decode_mode_one(member, bytes.into())
    } else {
        startup_effect_db::decode_mode_zero(member, bytes.into())
    }
    .map_err(|e| anyhow::anyhow!("{e}"))?;
    let readiness = startup_effect_readiness::EffectReadiness::build(Arc::new(catalog), false).map_err(|e| anyhow::anyhow!("{e}"))?;
    Ok(Arc::new(readiness))
}

/// Load the mounted FXDB and register the reader pipeline provider (subgroup size 32).
#[unsafe(no_mangle)]
pub extern "C" fn fixture_register(path: *const u8, len: usize) -> u32 {
    let path = unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(path, len)) }.to_owned();
    status((|| {
        let readiness = load_catalog(&path, false, "platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb", 0, 0)?;
        startup_reader_pipelines::register_reader_pipelines(readiness, 32)
    })())
}
#[unsafe(no_mangle)]
pub extern "C" fn fixture_set_sf_hal(hal: usize) -> u32 {
    status(startup_reader_pipelines::set_scaleform_hal(hal))
}
/// 20 floats: position rows (8), uv rows (8), rgba (4). `with_sampler` != 0 publishes the fixture NEAREST sampler.
#[unsafe(no_mangle)]
pub extern "C" fn fixture_publish_sf(ctx: usize, floats: *const f32, with_sampler: u32) -> u32 {
    let f = unsafe { std::slice::from_raw_parts(floats, 20) };
    let sampler = if with_sampler != 0 { GPU.lock().unwrap().as_ref().map_or(vk::Sampler::null(), |g| g.sampler) } else { vk::Sampler::null() };
    status(startup_reader_pipelines::publish_sf_inputs(
        ctx,
        startup_reader_pipelines::SfInputs {
            position: [[f[0], f[1], f[2], f[3]], [f[4], f[5], f[6], f[7]]],
            uv: [[f[8], f[9], f[10], f[11]], [f[12], f[13], f[14], f[15]]],
            rgba: [f[16], f[17], f[18], f[19]],
            sampler,
            lease: Arc::new(Handle),
        },
    ))
}
/// out[0..4] = lowerings, pipelines created, pipeline hits, layouts created.
#[unsafe(no_mangle)]
pub extern "C" fn fixture_stats(out: *mut u32) -> u32 {
    status((|| {
        let s = startup_reader_pipelines::stats()?;
        unsafe { std::slice::from_raw_parts_mut(out, 4) }.copy_from_slice(&[s.lowerings, s.pipelines_created, s.pipeline_hits, s.layouts_created]);
        Ok(())
    })())
}
/// Audit an arbitrary SPIR-V module; out = [subgroup_ops, subgroup_builtins, entry count]; returns 2 when the
/// Wave64 policy refuses it (wave_agnostic = 0), 1 on a structural error.
#[unsafe(no_mangle)]
pub extern "C" fn fixture_audit(words: *const u32, count: usize, wave_agnostic: u32, subgroup: u32, out: *mut u32) -> u32 {
    let words = unsafe { std::slice::from_raw_parts(words, count) };
    match startup_reader_pipelines::audit_spirv(words) {
        Err(e) => {
            eprintln!("audit: {e:#}");
            1
        }
        Ok(a) => {
            unsafe { std::slice::from_raw_parts_mut(out, 3) }.copy_from_slice(&[a.subgroup_ops as u32, a.subgroup_builtins as u32, a.entries.len() as u32]);
            match startup_reader_pipelines::check_wave_policy(&a, wave_agnostic != 0, subgroup) {
                Ok(()) => 0,
                Err(e) => {
                    eprintln!("wave policy: {e:#}");
                    2
                }
            }
        }
    }
}
/// Lower every registered program from the catalog at `path` (mode zero) and write per-program audit lines to `out_path`.
#[unsafe(no_mangle)]
pub extern "C" fn fixture_lower_all(path: *const u8, len: usize, out_path: *const u8, out_len: usize) -> u32 {
    let s = |p: *const u8, n: usize| unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(p, n)) }.to_owned();
    let (path, out_path) = (s(path, len), s(out_path, out_len));
    status((|| {
        let readiness = load_catalog(&path, false, "platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb", 0, 0)?;
        let mut text = String::new();
        for (program, effect, technique) in [
            (startup_reader_pipelines::Program::SfSolid, "scaleform_shaders_base_text", "SF_Solid"),
            (startup_reader_pipelines::Program::SfTex, "scaleform_shaders_base", "SF_TexTG"),
            (startup_reader_pipelines::Program::ImDefaultPosCpv, "im", "default_pos_cpv"),
        ] {
            let pair = startup_reader_pipelines::program_pair(&readiness, effect, technique, 0)?;
            text += &format!("{program:?}\t{effect}/{technique}\tVS {} {:016x}/{:016x}\tPS {} {:016x}/{:016x}\n", pair.vertex.ordinal, pair.vertex_fp.header, pair.vertex_fp.code, pair.fragment.ordinal, pair.fragment_fp.header, pair.fragment_fp.code);
        }
        std::fs::write(&out_path, text)?;
        Ok(())
    })())
}
/// Census of the catalog: mode 0 = `path` is a standalone FXDB; mode 1 = `path` is the dump shaders.rpf (final-init member at 0xE980000).
/// Writes a TSV to `out_path`; returns the number of rows (u32::MAX on error).
#[unsafe(no_mangle)]
pub extern "C" fn fixture_census(path: *const u8, len: usize, mode: u32, out_path: *const u8, out_len: usize) -> u32 {
    let s = |p: *const u8, n: usize| unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(p, n)) }.to_owned();
    let (path, out_path) = (s(path, len), s(out_path, out_len));
    let result: Result<u32> = (|| {
        // mode 1: `path` is the local dump shaders.rpf; the final-init member sits at 0xE980000 (1721148 bytes).
        let readiness = if mode == 1 {
            load_catalog(&path, false, "platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb", 0xE980000, 1_721_148)?
        } else {
            load_catalog(&path, false, "platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb", 0, 0)?
        };
        let rows = startup_reader_pipelines::census(&readiness);
        let mut text = String::from("effect\ttechnique\tpass\tvs\tps\tstatus\tdetail\n");
        for r in &rows {
            let (status, detail) = match &r.status {
                startup_reader_pipelines::CensusStatus::Lowered(p) => ("lowered", format!("{p:?}")),
                startup_reader_pipelines::CensusStatus::OwnedElsewhere(o) => ("owned-elsewhere", o.to_string()),
                startup_reader_pipelines::CensusStatus::Undecodable(w) => ("undecodable", w.clone()),
            };
            text += &format!("{}\t{}\t{}\t{}\t{}\t{status}\t{detail}\n", r.effect, r.technique, r.pass, r.vertex.ordinal, r.fragment.map_or("-".into(), |f| f.ordinal.to_string()));
        }
        std::fs::write(&out_path, text)?;
        Ok(rows.len() as u32)
    })();
    match result {
        Ok(n) => n,
        Err(e) => {
            eprintln!("census: {e:#}");
            u32::MAX
        }
    }
}
/// Write `explain_pass` for (image, pass) into out (NUL terminated); returns the length, 0 = not a registered pass.
#[unsafe(no_mangle)]
pub extern "C" fn fixture_explain(image: usize, pass: usize, out: *mut u8, cap: usize) -> usize {
    match startup_reader_pipelines::explain_pass(image, pass) {
        Ok(Some(text)) => {
            let k = text.len().min(cap - 1);
            unsafe {
                std::ptr::copy_nonoverlapping(text.as_ptr(), out, k);
                *out.add(k) = 0;
            }
            k
        }
        _ => 0,
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn fixture_uploads() -> u32 {
    *UPLOADS.lock().unwrap()
}
#[unsafe(no_mangle)]
pub extern "C" fn fixture_retained() -> u32 {
    GPU.lock().unwrap().as_ref().map_or(0, |g| g.retained.len() as u32)
}
