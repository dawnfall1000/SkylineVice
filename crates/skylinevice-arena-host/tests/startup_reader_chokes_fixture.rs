//! Fixture DLL: the real startup_reader_chokes.rs (cfg reader_chokes_fixture,
//! whose only difference is the owner lookup table) on a real Vulkan device.
//! Driven by tools/title-startup/test_ps5_reader_chokes.py through the
//! emitted x64 thunks.
// Built by the fixture scripts with `--cfg reader_chokes_fixture`; compiled out of plain `cargo check --tests`.
#![cfg(reader_chokes_fixture)]
#![allow(dead_code, clippy::missing_safety_doc)]

#[path = "../src/abi/startup_prim_exports.rs"]
mod startup_prim_exports;

use sv_prim::startup_reader_chokes as chokes;

use anyhow::{Context, Result};
use ash::{Device, Entry, Instance, vk};
use chokes::{ImageRole, Lease, NativeBinding, Recording};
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
    name: String,
}
// The fixture serializes all access through GPU.
unsafe impl Send for Gpu {}

static GPU: Mutex<Option<Gpu>> = Mutex::new(None);

struct Handle;
impl Drop for Handle {
    fn drop(&mut self) {}
}

fn memory_type(gpu: &Gpu, bits: u32, flags: vk::MemoryPropertyFlags) -> Result<u32> {
    let props = unsafe { gpu.instance.get_physical_device_memory_properties(gpu.physical) };
    (0..props.memory_type_count)
        .find(|&i| bits & (1 << i) != 0 && props.memory_types[i as usize].property_flags.contains(flags))
        .context("memory type")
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
    let mut v13 = vk::PhysicalDeviceVulkan13Features::default()
        .dynamic_rendering(true)
        .synchronization2(true);
    let device = unsafe {
        instance.create_device(
            physical,
            &vk::DeviceCreateInfo::default()
                .queue_create_infos(&[vk::DeviceQueueCreateInfo::default()
                    .queue_family_index(family)
                    .queue_priorities(&[1.0])])
                .push_next(&mut v13),
            None,
        )?
    };
    let queue = unsafe { device.get_device_queue(family, 0) };
    let pool = unsafe {
        device.create_command_pool(
            &vk::CommandPoolCreateInfo::default()
                .queue_family_index(family)
                .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER),
            None,
        )?
    };
    let command = unsafe {
        device.allocate_command_buffers(
            &vk::CommandBufferAllocateInfo::default()
                .command_pool(pool)
                .level(vk::CommandBufferLevel::PRIMARY)
                .command_buffer_count(1),
        )?[0]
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
        name: name.clone(),
    });
    chokes::register_recorder(recorder)?;
    Ok(name)
}

fn recorder(_image: usize, work: &mut dyn FnMut(&mut Recording<'_>) -> Result<()>) -> Result<bool> {
    let mut guard = GPU.lock().unwrap();
    let gpu = guard.as_mut().context("gpu")?;
    if !gpu.recording {
        return Ok(false);
    }
    let device = gpu.device.clone();
    let command = gpu.command;
    let retained = &mut gpu.retained;
    let mut retain = |lease: Lease| -> Result<()> {
        retained.push(lease);
        Ok(())
    };
    let mut rec = Recording { device: &device, command, frame: 1, dynamic_rendering: true, retain: &mut retain };
    work(&mut rec)?;
    Ok(true)
}

fn begin() -> Result<()> {
    let mut guard = GPU.lock().unwrap();
    let gpu = guard.as_mut().context("gpu")?;
    unsafe {
        gpu.device.begin_command_buffer(
            gpu.command,
            &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
        )?;
    }
    gpu.recording = true;
    Ok(())
}

fn submit() -> Result<()> {
    let mut guard = GPU.lock().unwrap();
    let gpu = guard.as_mut().context("gpu")?;
    unsafe {
        gpu.device.end_command_buffer(gpu.command)?;
        gpu.device.queue_submit(
            gpu.queue,
            &[vk::SubmitInfo::default().command_buffers(&[gpu.command])],
            vk::Fence::null(),
        )?;
        gpu.device.queue_wait_idle(gpu.queue)?;
    }
    gpu.recording = false;
    gpu.retained.clear();
    Ok(())
}

fn create_image(gpu: &mut Gpu, format: vk::Format, depth: bool) -> Result<usize> {
    let usage = vk::ImageUsageFlags::SAMPLED
        | vk::ImageUsageFlags::TRANSFER_DST
        | vk::ImageUsageFlags::TRANSFER_SRC
        | if depth { vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT } else { vk::ImageUsageFlags::COLOR_ATTACHMENT };
    let image = unsafe {
        gpu.device.create_image(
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
        )?
    };
    let req = unsafe { gpu.device.get_image_memory_requirements(image) };
    let memory = unsafe {
        gpu.device.allocate_memory(
            &vk::MemoryAllocateInfo::default()
                .allocation_size(req.size)
                .memory_type_index(memory_type(gpu, req.memory_type_bits, vk::MemoryPropertyFlags::DEVICE_LOCAL)?),
            None,
        )?
    };
    unsafe { gpu.device.bind_image_memory(image, memory, 0)? };
    let aspect = if depth { vk::ImageAspectFlags::DEPTH } else { vk::ImageAspectFlags::COLOR };
    let view = unsafe {
        gpu.device.create_image_view(
            &vk::ImageViewCreateInfo::default()
                .image(image)
                .view_type(vk::ImageViewType::TYPE_2D)
                .format(format)
                .subresource_range(vk::ImageSubresourceRange {
                    aspect_mask: aspect,
                    base_mip_level: 0,
                    level_count: 1,
                    base_array_layer: 0,
                    layer_count: 1,
                }),
            None,
        )?
    };
    gpu.images.push((image, memory, view, format));
    Ok(gpu.images.len() - 1)
}

/// kind 0 colour RGBA32F (clear), 1 depth D32 (clear), 2 colour without clear,
/// 3 storage buffer, 4 sampled view of image `aux`.
fn add_native(image_base: usize, record: usize, kind: u32, aux: usize) -> Result<usize> {
    let mut guard = GPU.lock().unwrap();
    let gpu = guard.as_mut().context("gpu")?;
    let lease: Lease = Arc::new(Handle);
    let binding = match kind {
        0 | 1 | 2 | 4 => {
            let index = if kind == 4 {
                aux
            } else {
                create_image(gpu, if kind == 1 { vk::Format::D32_SFLOAT } else { vk::Format::R32G32B32A32_SFLOAT }, kind == 1)?
            };
            let (image, _, view, format) = gpu.images[index];
            let depth = format == vk::Format::D32_SFLOAT;
            NativeBinding::Image {
                owner: "fixture", dimensions: (1, 1),
                role: match kind {
                    1 => ImageRole::Depth,
                    4 => ImageRole::Sampled,
                    _ => ImageRole::Color,
                },
                image,
                view,
                format,
                extent: vk::Extent3D { width: 64, height: 32, depth: 1 },
                usage: vk::ImageUsageFlags::TRANSFER_DST,
                range: vk::ImageSubresourceRange {
                    aspect_mask: if depth { vk::ImageAspectFlags::DEPTH } else { vk::ImageAspectFlags::COLOR },
                    base_mip_level: 0,
                    level_count: 1,
                    base_array_layer: 0,
                    layer_count: 1,
                },
                clear: match kind {
                    0 => Some([0.25, 0.5, 0.75, 1.0]),
                    1 => Some([1.0, 0.0, 0.0, 0.0]),
                    _ => None,
                },
                lease,
            }
        }
        3 => {
            let buffer = unsafe {
                gpu.device.create_buffer(
                    &vk::BufferCreateInfo::default().size(0x1000).usage(vk::BufferUsageFlags::STORAGE_BUFFER),
                    None,
                )?
            };
            let req = unsafe { gpu.device.get_buffer_memory_requirements(buffer) };
            let memory = unsafe {
                gpu.device.allocate_memory(
                    &vk::MemoryAllocateInfo::default()
                        .allocation_size(req.size)
                        .memory_type_index(memory_type(gpu, req.memory_type_bits, vk::MemoryPropertyFlags::DEVICE_LOCAL)?),
                    None,
                )?
            };
            unsafe { gpu.device.bind_buffer_memory(buffer, memory, 0)? };
            gpu.buffers.push((buffer, memory));
            NativeBinding::Buffer {
                owner: "fixture",
                buffer,
                offset: 0x100,
                range: 0x400,
                element_stride: None,
                shader_offset: 4,
                format: Some(vk::Format::R32_UINT),
                lease,
            }
        }
        _ => anyhow::bail!("kind"),
    };
    chokes::fixture::FIXTURE.lock().unwrap().push((image_base, record, binding));
    Ok(gpu.images.len().saturating_sub(1))
}

/// Read texel (0,0) of image `index` (RGBA32F or D32), leaving it in `layout`.
fn read_texel(index: usize, layout: vk::ImageLayout, out: *mut f32) -> Result<()> {
    let mut guard = GPU.lock().unwrap();
    let gpu = guard.as_mut().context("gpu")?;
    let (image, _, _, format) = gpu.images[index];
    let depth = format == vk::Format::D32_SFLOAT;
    let aspect = if depth { vk::ImageAspectFlags::DEPTH } else { vk::ImageAspectFlags::COLOR };
    let buffer = unsafe {
        gpu.device.create_buffer(&vk::BufferCreateInfo::default().size(16).usage(vk::BufferUsageFlags::TRANSFER_DST), None)?
    };
    let req = unsafe { gpu.device.get_buffer_memory_requirements(buffer) };
    let memory = unsafe {
        gpu.device.allocate_memory(
            &vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(memory_type(
                gpu,
                req.memory_type_bits,
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            )?),
            None,
        )?
    };
    unsafe { gpu.device.bind_buffer_memory(buffer, memory, 0)? };
    let range = vk::ImageSubresourceRange { aspect_mask: aspect, base_mip_level: 0, level_count: 1, base_array_layer: 0, layer_count: 1 };
    let barrier = |old, new| {
        vk::ImageMemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
            .src_access_mask(vk::AccessFlags2::MEMORY_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
            .dst_access_mask(vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE)
            .old_layout(old)
            .new_layout(new)
            .image(image)
            .subresource_range(range)
    };
    unsafe {
        let d = &gpu.device;
        d.begin_command_buffer(gpu.command, &vk::CommandBufferBeginInfo::default())?;
        d.cmd_pipeline_barrier2(gpu.command, &vk::DependencyInfo::default().image_memory_barriers(&[barrier(layout, vk::ImageLayout::TRANSFER_SRC_OPTIMAL)]));
        d.cmd_copy_image_to_buffer(
            gpu.command,
            image,
            vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            buffer,
            &[vk::BufferImageCopy::default()
                .image_subresource(vk::ImageSubresourceLayers { aspect_mask: aspect, mip_level: 0, base_array_layer: 0, layer_count: 1 })
                .image_extent(vk::Extent3D { width: 1, height: 1, depth: 1 })],
        );
        d.cmd_pipeline_barrier2(gpu.command, &vk::DependencyInfo::default().image_memory_barriers(&[barrier(vk::ImageLayout::TRANSFER_SRC_OPTIMAL, layout)]));
        d.end_command_buffer(gpu.command)?;
        d.queue_submit(gpu.queue, &[vk::SubmitInfo::default().command_buffers(&[gpu.command])], vk::Fence::null())?;
        d.queue_wait_idle(gpu.queue)?;
        let p = d.map_memory(memory, 0, 16, vk::MemoryMapFlags::empty())? as *const f32;
        std::ptr::copy_nonoverlapping(p, out, if depth { 1 } else { 4 });
        d.unmap_memory(memory);
        d.destroy_buffer(buffer, None);
        d.free_memory(memory, None);
    }
    Ok(())
}

/// Overwrite colour image `index` (COLOR_ATTACHMENT_OPTIMAL in and out).
fn paint(index: usize, value: f32) -> Result<()> {
    let mut guard = GPU.lock().unwrap();
    let gpu = guard.as_mut().context("gpu")?;
    let image = gpu.images[index].0;
    let range = vk::ImageSubresourceRange { aspect_mask: vk::ImageAspectFlags::COLOR, base_mip_level: 0, level_count: 1, base_array_layer: 0, layer_count: 1 };
    let barrier = |old, new| {
        vk::ImageMemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
            .src_access_mask(vk::AccessFlags2::MEMORY_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
            .dst_access_mask(vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE)
            .old_layout(old)
            .new_layout(new)
            .image(image)
            .subresource_range(range)
    };
    unsafe {
        let d = &gpu.device;
        d.begin_command_buffer(gpu.command, &vk::CommandBufferBeginInfo::default())?;
        d.cmd_pipeline_barrier2(gpu.command, &vk::DependencyInfo::default().image_memory_barriers(&[barrier(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL, vk::ImageLayout::TRANSFER_DST_OPTIMAL)]));
        d.cmd_clear_color_image(gpu.command, image, vk::ImageLayout::TRANSFER_DST_OPTIMAL, &vk::ClearColorValue { float32: [value; 4] }, &[range]);
        d.cmd_pipeline_barrier2(gpu.command, &vk::DependencyInfo::default().image_memory_barriers(&[barrier(vk::ImageLayout::TRANSFER_DST_OPTIMAL, vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)]));
        d.end_command_buffer(gpu.command)?;
        d.queue_submit(gpu.queue, &[vk::SubmitInfo::default().command_buffers(&[gpu.command])], vk::Fence::null())?;
        d.queue_wait_idle(gpu.queue)?;
    }
    Ok(())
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
pub extern "C" fn fixture_add_native(image: usize, record: usize, kind: u32, aux: usize) -> i64 {
    match add_native(image, record, kind, aux) {
        Ok(i) => i as i64,
        Err(e) => {
            eprintln!("fixture add: {e:#}");
            -1
        }
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn fixture_read_texel(index: usize, out: *mut f32) -> u32 {
    status(read_texel(index, vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL, out))
}
#[unsafe(no_mangle)]
pub extern "C" fn fixture_read_depth(index: usize, out: *mut f32) -> u32 {
    status(read_texel(index, vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL, out))
}
#[unsafe(no_mangle)]
pub extern "C" fn fixture_paint(index: usize, value: f32) -> u32 {
    status(paint(index, value))
}
#[unsafe(no_mangle)]
pub extern "C" fn fixture_unlowered(image: usize) -> u32 {
    chokes::take_unlowered(image).map(|v| v.len() as u32).unwrap_or(u32::MAX)
}
/// Begin/end a native rendering scope over ctx's live targets: 0 ok, 1 refused.
#[unsafe(no_mangle)]
pub extern "C" fn fixture_render_scope(image: usize, ctx: usize, width: *mut u32) -> u32 {
    let result = (|| -> Result<()> {
        let mut extent = vk::Extent2D::default();
        let mut work = |rec: &mut Recording<'_>| -> Result<()> {
            extent = unsafe { chokes::begin_rendering(rec, image, ctx)? };
            unsafe { rec.device.cmd_end_rendering(rec.command) };
            Ok(())
        };
        anyhow::ensure!(recorder(image, &mut work)?, "no recording");
        unsafe { *width = extent.width };
        Ok(())
    })();
    status(result)
}
#[unsafe(no_mangle)]
pub extern "C" fn fixture_probe(image: usize, record: usize) -> u32 {
    match chokes::resolve_binding(image, record) {
        Ok(Some(NativeBinding::Buffer { offset: 0x100, range: 0x400, shader_offset: 4, .. })) => 1,
        Ok(Some(_)) => 2,
        Ok(None) => 0,
        Err(_) => 3,
    }
}
