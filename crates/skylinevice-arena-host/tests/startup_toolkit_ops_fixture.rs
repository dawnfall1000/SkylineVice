//! Fixture DLL: the real startup_toolkit_ops.rs and startup_reader_chokes.rs
//! (cfg reader_chokes_fixture: only the owner lookup is a table) and
//! startup_default_clear.rs, on a real Vulkan device. Driven by
//! tools/title-startup/test_ps5_toolkit_ops.py (ctypes + emitted x64 thunks).
// Built by the fixture scripts with `--cfg reader_chokes_fixture`; compiled out of plain `cargo check --tests`.
#![cfg(reader_chokes_fixture)]
#![allow(dead_code, clippy::missing_safety_doc)]

#[path = "../src/abi/startup_prim_exports.rs"]
mod startup_prim_exports;

use sv_prim::startup_reader_chokes;
use sv_vkcore::startup_default_clear;
use sv_prim::startup_toolkit_ops;

use anyhow::{Context, Result};
use ash::{Device, Entry, Instance, vk};
use startup_reader_chokes as chokes;
use startup_toolkit_ops as ops;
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
    images: Vec<(vk::Image, vk::DeviceMemory, vk::ImageView, vk::Format, vk::ImageSubresourceRange)>,
    buffers: Vec<(vk::Buffer, vk::DeviceMemory, u64)>,
}
unsafe impl Send for Gpu {}
static GPU: Mutex<Option<Gpu>> = Mutex::new(None);
static LEDGER: Mutex<Option<ops::FragmentLedger>> = Mutex::new(None);

struct Handle;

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
    let name = name_of(physical);
    *GPU.lock().unwrap() = Some(Gpu {
        _entry: entry, instance, physical, device, queue, pool, command, recording: false,
        retained: Vec::new(), images: Vec::new(), buffers: Vec::new(),
    });
    *LEDGER.lock().unwrap() = Some(ops::FragmentLedger::default());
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
            let k = n.len().min(len);
            unsafe { std::ptr::copy_nonoverlapping(n.as_ptr(), name, k) };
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
    status((|| {
        let mut guard = GPU.lock().unwrap();
        let gpu = guard.as_mut().context("gpu")?;
        unsafe {
            gpu.device.begin_command_buffer(gpu.command, &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT))?;
        }
        gpu.recording = true;
        Ok(())
    })())
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_submit() -> u32 {
    status((|| {
        let mut guard = GPU.lock().unwrap();
        let gpu = guard.as_mut().context("gpu")?;
        unsafe {
            gpu.device.end_command_buffer(gpu.command)?;
            gpu.device.queue_submit(gpu.queue, &[vk::SubmitInfo::default().command_buffers(&[gpu.command])], vk::Fence::null())?;
            gpu.device.queue_wait_idle(gpu.queue)?;
        }
        gpu.recording = false;
        gpu.retained.clear();
        Ok(())
    })())
}

/// kind: 0 colour, 1 depth/stencil. Registers (image_base, record) with the choke owner table.
#[unsafe(no_mangle)]
pub extern "C" fn fixture_add_image(image_base: usize, record: usize, format: i32, kind: u32, mips: u32, layers: u32, role: u32) -> i64 {
    let r = (|| -> Result<i64> {
        let mut guard = GPU.lock().unwrap();
        let gpu = guard.as_mut().context("gpu")?;
        let format = vk::Format::from_raw(format);
        let depth = kind == 1;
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
                    .mip_levels(mips)
                    .array_layers(layers)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .tiling(vk::ImageTiling::OPTIMAL)
                    .usage(usage),
                None,
            )?
        };
        let req = unsafe { gpu.device.get_image_memory_requirements(image) };
        let memory = unsafe {
            gpu.device.allocate_memory(
                &vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(memory_type(gpu, req.memory_type_bits, vk::MemoryPropertyFlags::DEVICE_LOCAL)?),
                None,
            )?
        };
        unsafe { gpu.device.bind_image_memory(image, memory, 0)? };
        let aspect = match format {
            vk::Format::D32_SFLOAT_S8_UINT | vk::Format::D24_UNORM_S8_UINT => vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL,
            vk::Format::D32_SFLOAT | vk::Format::D16_UNORM => vk::ImageAspectFlags::DEPTH,
            _ => vk::ImageAspectFlags::COLOR,
        };
        let range = vk::ImageSubresourceRange { aspect_mask: aspect, base_mip_level: 0, level_count: mips, base_array_layer: 0, layer_count: layers };
        let view = unsafe {
            gpu.device.create_image_view(
                &vk::ImageViewCreateInfo::default()
                    .image(image)
                    .view_type(vk::ImageViewType::TYPE_2D_ARRAY)
                    .format(format)
                    .subresource_range(range),
                None,
            )?
        };
        gpu.images.push((image, memory, view, format, range));
        let lease: Lease = Arc::new(Handle);
        let binding = NativeBinding::Image {
            owner: "fixture", dimensions: (mips, layers),
            role: match role { 1 => ImageRole::Depth, 2 => ImageRole::Sampled, _ => ImageRole::Color },
            image,
            view,
            format,
            extent: vk::Extent3D { width: 64, height: 32, depth: 1 },
            usage,
            range,
            clear: None,
            lease,
        };
        chokes::fixture::FIXTURE.lock().unwrap().push((image_base, record, binding));
        Ok(gpu.images.len() as i64 - 1)
    })();
    r.unwrap_or_else(|e| {
        eprintln!("fixture add_image: {e:#}");
        -1
    })
}

fn binding_of(index: usize) -> Result<NativeBinding> {
    let guard = GPU.lock().unwrap();
    let gpu = guard.as_ref().context("gpu")?;
    let (image, _, view, format, range) = gpu.images[index];
    let aspect_depth = range.aspect_mask.contains(vk::ImageAspectFlags::DEPTH);
    Ok(NativeBinding::Image {
        owner: "fixture", dimensions: (range.level_count, range.layer_count),
        role: if aspect_depth { ImageRole::Depth } else { ImageRole::Color },
        image, view, format,
        extent: vk::Extent3D { width: 64, height: 32, depth: 1 },
        usage: vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::TRANSFER_SRC,
        range,
        clear: None,
        lease: Arc::new(Handle),
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_add_buffer(size: u64) -> i64 {
    let r = (|| -> Result<i64> {
        let mut guard = GPU.lock().unwrap();
        let gpu = guard.as_mut().context("gpu")?;
        let buffer = unsafe {
            gpu.device.create_buffer(
                &vk::BufferCreateInfo::default().size(size).usage(vk::BufferUsageFlags::TRANSFER_DST | vk::BufferUsageFlags::TRANSFER_SRC | vk::BufferUsageFlags::STORAGE_BUFFER),
                None,
            )?
        };
        let req = unsafe { gpu.device.get_buffer_memory_requirements(buffer) };
        let memory = unsafe {
            gpu.device.allocate_memory(
                &vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(memory_type(
                    gpu, req.memory_type_bits, vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT)?),
                None,
            )?
        };
        unsafe {
            gpu.device.bind_buffer_memory(buffer, memory, 0)?;
            let p = gpu.device.map_memory(memory, 0, size, vk::MemoryMapFlags::empty())? as *mut u8;
            std::ptr::write_bytes(p, 0xAA, size as usize);
            gpu.device.unmap_memory(memory);
        }
        gpu.buffers.push((buffer, memory, size));
        Ok(gpu.buffers.len() as i64 - 1)
    })();
    r.unwrap_or(-1)
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_read_buffer(index: usize, offset: u64, n: usize, out: *mut u8) -> u32 {
    status((|| {
        let guard = GPU.lock().unwrap();
        let gpu = guard.as_ref().context("gpu")?;
        let (_, memory, size) = gpu.buffers[index];
        unsafe {
            let p = gpu.device.map_memory(memory, 0, size, vk::MemoryMapFlags::empty())? as *const u8;
            std::ptr::copy_nonoverlapping(p.add(offset as usize), out, n);
            gpu.device.unmap_memory(memory);
        }
        Ok(())
    })())
}

/// Read `n` bytes at texel (x, y) of (mip, layer), `aspect` raw VkImageAspectFlags, from the tracked layout.
#[unsafe(no_mangle)]
pub extern "C" fn fixture_read_image(image_base: usize, index: usize, mip: u32, layer: u32, x: u32, y: u32, aspect: u32, n: usize, out: *mut u8) -> u32 {
    status((|| {
        let mut guard = GPU.lock().unwrap();
        let gpu = guard.as_mut().context("gpu")?;
        let (image, _, _, _, full) = gpu.images[index];
        let layout = chokes::tracked_upload_layout(image_base, image)?.context("image has no tracked layout")?;
        let aspect = vk::ImageAspectFlags::from_raw(aspect);
        let buffer = unsafe { gpu.device.create_buffer(&vk::BufferCreateInfo::default().size(64).usage(vk::BufferUsageFlags::TRANSFER_DST), None)? };
        let req = unsafe { gpu.device.get_buffer_memory_requirements(buffer) };
        let memory = unsafe {
            gpu.device.allocate_memory(
                &vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(memory_type(
                    gpu, req.memory_type_bits, vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT)?),
                None,
            )?
        };
        unsafe { gpu.device.bind_buffer_memory(buffer, memory, 0)? };
        let range = vk::ImageSubresourceRange { aspect_mask: full.aspect_mask, base_mip_level: 0, level_count: full.level_count, base_array_layer: 0, layer_count: full.layer_count };
        let barrier = |old, new| {
            vk::ImageMemoryBarrier2::default()
                .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS).src_access_mask(vk::AccessFlags2::MEMORY_WRITE)
                .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS).dst_access_mask(vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE)
                .old_layout(old).new_layout(new).image(image).subresource_range(range)
        };
        unsafe {
            let d = &gpu.device;
            d.begin_command_buffer(gpu.command, &vk::CommandBufferBeginInfo::default())?;
            d.cmd_pipeline_barrier2(gpu.command, &vk::DependencyInfo::default().image_memory_barriers(&[barrier(layout, vk::ImageLayout::TRANSFER_SRC_OPTIMAL)]));
            d.cmd_copy_image_to_buffer(gpu.command, image, vk::ImageLayout::TRANSFER_SRC_OPTIMAL, buffer, &[vk::BufferImageCopy::default()
                .image_subresource(vk::ImageSubresourceLayers { aspect_mask: aspect, mip_level: mip, base_array_layer: layer, layer_count: 1 })
                .image_offset(vk::Offset3D { x: x as i32, y: y as i32, z: 0 })
                .image_extent(vk::Extent3D { width: 1, height: 1, depth: 1 })]);
            d.cmd_pipeline_barrier2(gpu.command, &vk::DependencyInfo::default().image_memory_barriers(&[barrier(vk::ImageLayout::TRANSFER_SRC_OPTIMAL, layout)]));
            d.end_command_buffer(gpu.command)?;
            d.queue_submit(gpu.queue, &[vk::SubmitInfo::default().command_buffers(&[gpu.command])], vk::Fence::null())?;
            d.queue_wait_idle(gpu.queue)?;
            let p = d.map_memory(memory, 0, 64, vk::MemoryMapFlags::empty())? as *const u8;
            std::ptr::copy_nonoverlapping(p, out, n);
            d.unmap_memory(memory);
            d.destroy_buffer(buffer, None);
            d.free_memory(memory, None);
        }
        Ok(())
    })())
}

/// Pre-fill a colour image with a sentinel through the tracker (TRANSFER_DST), outside the lowering.
#[unsafe(no_mangle)]
pub extern "C" fn fixture_paint(image_base: usize, index: usize, v: f32) -> u32 {
    status((|| {
        let binding = binding_of(index)?;
        let NativeBinding::Image { image, range, .. } = &binding else { unreachable!() };
        let mut work = |rec: &mut Recording<'_>| -> Result<()> {
            chokes::use_image(rec, image_base, &binding, chokes::ImageUse::TransferDst)?;
            unsafe { rec.device.cmd_clear_color_image(rec.command, *image, vk::ImageLayout::TRANSFER_DST_OPTIMAL, &vk::ClearColorValue { float32: [v; 4] }, &[*range]) };
            Ok(())
        };
        anyhow::ensure!(recorder(image_base, &mut work)?, "no recording");
        Ok(())
    })())
}

fn code(result: Result<ops::Lowered>) -> u32 {
    match result {
        Ok(ops::Lowered::NoOp(_)) => 0,
        Ok(ops::Lowered::Barrier) => 1,
        Ok(ops::Lowered::Recorded(_)) => 2,
        Err(e) => {
            eprintln!("fixture lowering refused: {e:#}");
            99
        }
    }
}

fn in_recording(f: impl FnOnce(&mut Recording<'_>) -> Result<ops::Lowered>) -> u32 {
    let mut out = None;
    let mut f = Some(f);
    let mut work = |rec: &mut Recording<'_>| -> Result<()> {
        out = Some(f.take().unwrap()(rec));
        Ok(())
    };
    match recorder(0, &mut work) {
        Ok(true) => code(out.unwrap()),
        _ => 98,
    }
}

fn range_of(index: usize, off: u64, size: u64) -> ops::BufferRange {
    let guard = GPU.lock().unwrap();
    let gpu = guard.as_ref().unwrap();
    ops::BufferRange { buffer: gpu.buffers[index].0, offset: off, size }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn fixture_fill(buf: usize, off: u64, size: u64, count_dwords: u64, pattern: *const u32, n: usize, mask: u32) -> u32 {
    let pat = unsafe { std::slice::from_raw_parts(pattern, n) }.to_vec();
    let dst = range_of(buf, off, size);
    in_recording(|rec| ops::fill_dwords(rec, &dst, count_dwords, &pat, mask))
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_copy_buffer(src: usize, soff: u64, dst: usize, doff: u64, size: u64) -> u32 {
    let (s, d) = (range_of(src, soff, 0x10000), range_of(dst, doff, 0x10000));
    in_recording(|rec| ops::copy_buffer(rec, &s, &d, size))
}

/// kind 0 float, 1 uint, 2 sint.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fixture_clear_image(image_base: usize, index: usize, m0: u32, m1: u32, l0: u32, l1: u32, kind: u32, words: *const u32, frag: u32) -> u32 {
    let w = unsafe { std::slice::from_raw_parts(words, 4) };
    let bits = match kind {
        0 => ops::ClearBits::Float([f32::from_bits(w[0]), f32::from_bits(w[1]), f32::from_bits(w[2]), f32::from_bits(w[3])]),
        1 => ops::ClearBits::Uint([w[0], w[1], w[2], w[3]]),
        _ => ops::ClearBits::Sint([w[0] as i32, w[1] as i32, w[2] as i32, w[3] as i32]),
    };
    let binding = match binding_of(index) { Ok(b) => b, Err(_) => return 97 };
    let sub = ops::Subresources { first_mip: m0, last_mip: m1, first_layer: l0, last_layer: l1 };
    let mut ledger = LEDGER.lock().unwrap();
    let ledger = ledger.as_mut().unwrap();
    match frag {
        0 => in_recording(|rec| ops::clear_image_range(rec, image_base, &binding, sub, bits)),
        1 => in_recording(|rec| ledger.frag0(rec, image_base, &binding, sub, bits)),
        _ => code(ledger.extra_fragments(&binding, sub, bits)),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_copy_image(image_base: usize, src: usize, dst: usize, mip: u32, l0: u32, l1: u32) -> u32 {
    let (s, d) = match (binding_of(src), binding_of(dst)) { (Ok(s), Ok(d)) => (s, d), _ => return 97 };
    in_recording(|rec| ops::copy_image_raw(rec, image_base, &s, &d, mip, (l0, l1), vk::Extent3D { width: 64 >> mip, height: 32 >> mip, depth: 1 }))
}

/// op: 0 htile, 1 htile-his, 2 retile32, 3 retile64, 4 retile 5-byte (refused), 5 cleartopixel, 6 metadata fill, 7 vrs, 8 dummy ps.
#[unsafe(no_mangle)]
pub extern "C" fn fixture_metadata(op: u32, index: i64) -> u32 {
    use ops::MetadataOp::*;
    let op = match op {
        0 => HtileFixup, 1 => HtileHisFixup, 2 => DccRetile { bytes_per_pixel: 4 }, 3 => DccRetile { bytes_per_pixel: 8 },
        4 => DccRetile { bytes_per_pixel: 5 }, 5 => DccClearToPixel, 6 => MetadataFill, 7 => VrsConvert, _ => DummyPixelStage,
    };
    let binding = if index >= 0 { binding_of(index as usize).ok() } else { None };
    in_recording(|rec| ops::lower_metadata(Some(rec), op, binding.as_ref()))
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_metadata_norec(op: u32) -> u32 {
    let _ = op;
    code(ops::lower_metadata(None, ops::MetadataOp::HtileFixup, None))
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_stats(out: *mut u64) {
    let (a, b, c, d) = ops::take_stats();
    unsafe {
        *out = a; *out.add(1) = b; *out.add(2) = c; *out.add(3) = d;
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_catalog(i: usize, out: *mut u8, len: usize) -> u32 {
    let Some(p) = ops::PROGRAMS.get(i) else { return 1 };
    let class = match p.class { ops::Class::Metadata => 'a', ops::Class::Data => 'b', ops::Class::Unknown => 'c' };
    let reach = match p.reach { ops::Reach::Live => "live", ops::Reach::Dead => "dead" };
    let s = format!("{}|{:08X}|{}|{}|{}", p.name, p.cell, class, reach, p.lowering);
    let k = s.len().min(len);
    unsafe { std::ptr::copy_nonoverlapping(s.as_ptr(), out, k) };
    if k < len { unsafe { *out.add(k) = 0 } }
    0
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_f16(x: f32) -> f32 {
    ops::f16_rtz(x)
}

/// Compare `pixel_kind` with DefaultClearRecipes::select over every mask and format combination.
#[unsafe(no_mangle)]
pub extern "C" fn fixture_crosscheck(tested: *mut u64) -> u64 {
    use ops::PixelKind::*;
    let recipes = startup_default_clear::DefaultClearRecipes::from_verified_retail();
    let formats: [Option<u8>; 13] = [None, Some(0x1c), Some(0x0b), Some(0x0d), Some(0x10), Some(0x11), Some(0x29), Some(0x2a), Some(0x2b), Some(0x39), Some(0x3e), Some(0x38), Some(0x25)];
    let (mut bad, mut n) = (0u64, 0u64);
    for len in 0..=3usize {
        let combos = formats.len().pow(len as u32);
        for c in 0..combos {
            let mut active = Vec::new();
            let mut x = c;
            for _ in 0..len {
                active.push(formats[x % formats.len()]);
                x /= formats.len();
            }
            for mask in 0..16u8 {
                let stock = recipes.select(mask, &active).map(|r| format!("{r:?}"));
                let mine = ops::pixel_kind(mask, &active).map(|k| match k {
                    Int32 => "Int32", Uint32 => "Uint32", Uint64 => "Uint64", Unorm16 => "Unorm16", Snorm16 => "Snorm16",
                    Ordinary => "Ordinary", Multi4 => "Multi4", MixedF16Uint16 => "MixedF16Uint16", Float32 => "Float32", Float64 => "Float64",
                });
                n += 1;
                let same = match (&stock, &mine) {
                    (None, None) => true,
                    (Some(s), Some(m)) => s.contains(&format!("pixel: {m}")),
                    _ => false,
                };
                if !same {
                    bad += 1;
                }
            }
        }
    }
    unsafe { *tested = n };
    bad
}

/// carriers_to_bits status: 0 ok float, 1 ok uint, 2 ok sint, 99 refused; payload in out[4].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fixture_carriers(kind: u32, format: i32, w: *const u32, out: *mut u32) -> u32 {
    use ops::PixelKind::*;
    let kind = [Int32, Uint32, Uint64, Unorm16, Snorm16, Ordinary, Multi4, MixedF16Uint16, Float32, Float64][kind as usize];
    let w = unsafe { std::slice::from_raw_parts(w, 4) };
    match ops::carriers_to_bits(kind, vk::Format::from_raw(format), [w[0], w[1], w[2], w[3]]) {
        Ok(ops::ClearBits::Float(v)) => { for i in 0..4 { unsafe { *out.add(i) = v[i].to_bits() } } 0 }
        Ok(ops::ClearBits::Uint(v)) => { for i in 0..4 { unsafe { *out.add(i) = v[i] } } 1 }
        Ok(ops::ClearBits::Sint(v)) => { for i in 0..4 { unsafe { *out.add(i) = v[i] as u32 } } 2 }
        Err(_) => 99,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_writes_of_state(state: u16) -> u32 {
    match ops::writes_of_state(state, 1, 2, 3, 4) {
        Some(w) => (w.depth as u32) | ((w.stencil as u32) << 1),
        None => 99,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_selection(word: u32, out: *mut u32) -> u32 {
    match ops::normalize_selection(word) {
        Ok(s) => { unsafe { *out = s.first_mip; *out.add(1) = s.last_mip; *out.add(2) = s.first_layer; *out.add(3) = s.last_layer; } 0 }
        Err(_) => 99,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_materialize(image_base: usize, index: usize, word: u32, words: *const u32) -> u32 {
    let w = unsafe { std::slice::from_raw_parts(words, 4) };
    let binding = match binding_of(index) { Ok(b) => b, Err(_) => return 97 };
    let v = [f32::from_bits(w[0]), f32::from_bits(w[1]), f32::from_bits(w[2]), f32::from_bits(w[3])];
    in_recording(|rec| ops::lower_materialize(rec, image_base, &binding, word, v))
}
