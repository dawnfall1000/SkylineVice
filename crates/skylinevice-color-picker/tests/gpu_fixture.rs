//! Real-device fixture (RTX 5080): runs both generated ColorPicker compute
//! programs on synthetic input and checks the colour table against the CPU
//! reference of the shader math recovered from the ISA. Also covers the
//! empty-queue cases and the out-of-range store drop.
//! `cargo test -p skylinevice-color-picker --test gpu_fixture -- --ignored --nocapture`

use anyhow::{Context, Result, bail};
use ash::{Device, Entry, Instance, vk};
use skylinevice_color_picker::owner::{Pipelines, ReductionInputs, SetPickedInputs};
use skylinevice_color_picker::reference::{self, Path, TileRecord};
use skylinevice_color_picker::{MAX_TILES, RECORD_DWORDS, TABLE_DWORDS, TILE};

struct Gpu {
    _entry: Entry,
    instance: Instance,
    physical: vk::PhysicalDevice,
    device: Device,
    queue: vk::Queue,
    family: u32,
    mem: vk::PhysicalDeviceMemoryProperties,
}

impl Gpu {
    fn new(requires_graphics: bool) -> Result<Self> {
        let entry = unsafe { Entry::load()? };
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
        let instance = unsafe {
            entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None)?
        };
        let devices = unsafe { instance.enumerate_physical_devices()? };
        let mut best = None;
        for d in devices {
            let props = unsafe { instance.get_physical_device_properties(d) };
            let name = props.device_name_as_c_str().unwrap().to_string_lossy().into_owned();
            println!("device: {name} ({:?})", props.device_type);
            if name.contains("5080") || (best.is_none() && props.device_type == vk::PhysicalDeviceType::DISCRETE_GPU) {
                best = Some(d);
            }
        }
        let physical = best.context("no discrete device")?;
        let props = unsafe { instance.get_physical_device_properties(physical) };
        println!("using: {}", props.device_name_as_c_str().unwrap().to_string_lossy());
        let mut flags = vk::QueueFlags::COMPUTE | vk::QueueFlags::TRANSFER;
        if requires_graphics {
            flags |= vk::QueueFlags::GRAPHICS;
        }
        let family = unsafe { instance.get_physical_device_queue_family_properties(physical) }
            .iter()
            .position(|q| q.queue_flags.contains(flags))
            .context("no compute queue")? as u32;
        let prio = [1.0f32];
        let qci = [vk::DeviceQueueCreateInfo::default().queue_family_index(family).queue_priorities(&prio)];
        let mut f13 = vk::PhysicalDeviceVulkan13Features::default().synchronization2(true);
        let ci = vk::DeviceCreateInfo::default().queue_create_infos(&qci).push_next(&mut f13);
        let device = unsafe { instance.create_device(physical, &ci, None)? };
        let queue = unsafe { device.get_device_queue(family, 0) };
        let mem = unsafe { instance.get_physical_device_memory_properties(physical) };
        Ok(Gpu { _entry: entry, instance, physical, device, queue, family, mem })
    }

    fn memory_type(&self, bits: u32, want: vk::MemoryPropertyFlags) -> Result<u32> {
        (0..self.mem.memory_type_count)
            .find(|&i| bits & (1 << i) != 0 && self.mem.memory_types[i as usize].property_flags.contains(want))
            .context("no memory type")
    }

    fn buffer(&self, size: u64, usage: vk::BufferUsageFlags, host: bool) -> Result<(vk::Buffer, vk::DeviceMemory)> {
        let buffer = unsafe {
            self.device.create_buffer(&vk::BufferCreateInfo::default().size(size).usage(usage), None)?
        };
        let req = unsafe { self.device.get_buffer_memory_requirements(buffer) };
        let want = if host {
            vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT
        } else {
            vk::MemoryPropertyFlags::DEVICE_LOCAL
        };
        let memory = unsafe {
            self.device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(req.size)
                    .memory_type_index(self.memory_type(req.memory_type_bits, want)?),
                None,
            )?
        };
        unsafe { self.device.bind_buffer_memory(buffer, memory, 0)? };
        Ok((buffer, memory))
    }

    fn write(&self, memory: vk::DeviceMemory, bytes: &[u8]) -> Result<()> {
        unsafe {
            let p = self.device.map_memory(memory, 0, bytes.len() as u64, vk::MemoryMapFlags::empty())?;
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), p.cast::<u8>(), bytes.len());
            self.device.unmap_memory(memory);
        }
        Ok(())
    }

    fn read(&self, memory: vk::DeviceMemory, len: usize) -> Result<Vec<u8>> {
        let mut out = vec![0u8; len];
        unsafe {
            let p = self.device.map_memory(memory, 0, len as u64, vk::MemoryMapFlags::empty())?;
            std::ptr::copy_nonoverlapping(p.cast::<u8>(), out.as_mut_ptr(), len);
            self.device.unmap_memory(memory);
        }
        Ok(out)
    }

    fn image(&self, format: vk::Format, aspect: vk::ImageAspectFlags, w: u32, h: u32) -> Result<(vk::Image, vk::DeviceMemory, vk::ImageView)> {
        let image = unsafe {
            self.device.create_image(
                &vk::ImageCreateInfo::default()
                    .image_type(vk::ImageType::TYPE_2D)
                    .format(format)
                    .extent(vk::Extent3D { width: w, height: h, depth: 1 })
                    .mip_levels(1)
                    .array_layers(1)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .tiling(vk::ImageTiling::OPTIMAL)
                    .usage(vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST)
                    .initial_layout(vk::ImageLayout::UNDEFINED),
                None,
            )?
        };
        let req = unsafe { self.device.get_image_memory_requirements(image) };
        let memory = unsafe {
            self.device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(req.size)
                    .memory_type_index(self.memory_type(req.memory_type_bits, vk::MemoryPropertyFlags::DEVICE_LOCAL)?),
                None,
            )?
        };
        unsafe { self.device.bind_image_memory(image, memory, 0)? };
        let view = unsafe {
            self.device.create_image_view(
                &vk::ImageViewCreateInfo::default()
                    .image(image)
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(format)
                    .subresource_range(
                        vk::ImageSubresourceRange::default()
                            .aspect_mask(aspect)
                            .level_count(1)
                            .layer_count(1),
                    ),
                None,
            )?
        };
        Ok((image, memory, view))
    }

    fn submit(&self, record: impl FnOnce(vk::CommandBuffer) -> Result<()>) -> Result<()> {
        unsafe {
            let pool = self.device.create_command_pool(
                &vk::CommandPoolCreateInfo::default().queue_family_index(self.family),
                None,
            )?;
            let cmd = self.device.allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(pool)
                    .level(vk::CommandBufferLevel::PRIMARY)
                    .command_buffer_count(1),
            )?[0];
            self.device.begin_command_buffer(
                cmd,
                &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )?;
            let result = record(cmd);
            self.device.end_command_buffer(cmd)?;
            if result.is_ok() {
                let cmds = [cmd];
                self.device.queue_submit(self.queue, &[vk::SubmitInfo::default().command_buffers(&cmds)], vk::Fence::null())?;
                self.device.queue_wait_idle(self.queue)?;
            }
            self.device.destroy_command_pool(pool, None);
            result
        }
    }
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 32) as u32
    }
    fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 / (1u32 << 24) as f32
    }
}

fn bytes_of<T: Copy>(v: &[T]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(v.as_ptr().cast(), std::mem::size_of_val(v)) }
}

fn transition(
    device: &Device,
    cmd: vk::CommandBuffer,
    image: vk::Image,
    aspect: vk::ImageAspectFlags,
    from: vk::ImageLayout,
    to: vk::ImageLayout,
    (ss, sa): (vk::PipelineStageFlags2, vk::AccessFlags2),
    (ds, da): (vk::PipelineStageFlags2, vk::AccessFlags2),
) {
    let b = vk::ImageMemoryBarrier2::default()
        .src_stage_mask(ss)
        .src_access_mask(sa)
        .dst_stage_mask(ds)
        .dst_access_mask(da)
        .old_layout(from)
        .new_layout(to)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .image(image)
        .subresource_range(
            vk::ImageSubresourceRange::default().aspect_mask(aspect).level_count(1).layer_count(1),
        );
    unsafe {
        device.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().image_memory_barriers(std::slice::from_ref(&b)))
    };
}

/// Table device buffer plus a helper to fill and read it back.
struct Table {
    buffer: vk::Buffer,
    stage: vk::Buffer,
    stage_mem: vk::DeviceMemory,
}

fn table_fill_and_read(gpu: &Gpu, table: &Table, fill: Option<&[u32]>) -> Result<Vec<u32>> {
    let bytes = TABLE_DWORDS as usize * 4;
    if let Some(fill) = fill {
        gpu.write(table.stage_mem, bytes_of(fill))?;
        gpu.submit(|cmd| unsafe {
            gpu.device.cmd_copy_buffer(cmd, table.stage, table.buffer, &[vk::BufferCopy::default().size(bytes as u64)]);
            Ok(())
        })?;
        return Ok(vec![]);
    }
    gpu.submit(|cmd| unsafe {
        gpu.device.cmd_copy_buffer(cmd, table.buffer, table.stage, &[vk::BufferCopy::default().size(bytes as u64)]);
        Ok(())
    })?;
    let raw = gpu.read(table.stage_mem, bytes)?;
    Ok(raw.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect())
}

const SENTINEL: u32 = 0xdead_beef;

#[test]
#[ignore = "requires a Vulkan device (RTX 5080 in the survey)"]
fn color_picker_gpu_fixture() -> Result<()> {
    run_color_picker_gpu_fixture(false)
}

#[test]
#[ignore = "requires a Vulkan device"]
fn color_picker_retail_formats_gpu_fixture() -> Result<()> {
    run_color_picker_gpu_fixture(true)
}

fn decode_srgb_byte(encoded: u8) -> f32 {
    let x = f32::from(encoded) / 255.0;
    if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
}

fn run_color_picker_gpu_fixture(retail_formats: bool) -> Result<()> {
    let gpu = Gpu::new(retail_formats)?;
    let pipelines = Pipelines::new(&gpu.device)?;
    let usage = vk::BufferUsageFlags::STORAGE_BUFFER | vk::BufferUsageFlags::TRANSFER_SRC | vk::BufferUsageFlags::TRANSFER_DST;
    let (tbuf, _tmem) = gpu.buffer(u64::from(TABLE_DWORDS) * 4, usage, false)?;
    let (sbuf, smem) = gpu.buffer(u64::from(TABLE_DWORDS) * 4, usage, true)?;
    let table = Table { buffer: tbuf, stage: sbuf, stage_mem: smem };
    let table_info = vk::DescriptorBufferInfo::default().buffer(tbuf).range(u64::from(TABLE_DWORDS) * 4);
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);

    // ---- CS_SetPickedColors -------------------------------------------------
    let mut expected = vec![SENTINEL; TABLE_DWORDS as usize];
    table_fill_and_read(&gpu, &table, Some(&expected))?;
    let count = 331usize; // not a multiple of 64: exercises the tail guard
    let mut requests = vec![];
    for i in 0..count as u32 {
        // Unique destinations spread over the table; two are out of range and must drop.
        let dest = if i == 7 {
            TABLE_DWORDS
        } else if i == 8 {
            0xffff_ff00
        } else {
            i * 23 + 5
        };
        requests.push((dest, rng.next()));
    }
    let flat: Vec<u32> = requests.iter().flat_map(|&(d, c)| [d, c]).collect();
    let (rbuf, rmem) = gpu.buffer(4096, usage, true)?;
    gpu.write(rmem, bytes_of(&flat))?;
    let inputs = SetPickedInputs {
        requests: vk::DescriptorBufferInfo::default().buffer(rbuf).range(4096),
        table: table_info,
    };
    let package = pipelines.set_picked_package(&inputs)?;
    // Empty queue first: records nothing, table must stay untouched.
    gpu.submit(|cmd| pipelines.record_set_picked(cmd, &package, &inputs, 0))?;
    let got = table_fill_and_read(&gpu, &table, None)?;
    assert!(got.iter().all(|&w| w == SENTINEL), "empty queue must not write the table");
    gpu.submit(|cmd| pipelines.record_set_picked(cmd, &package, &inputs, count as u32))?;
    let got = table_fill_and_read(&gpu, &table, None)?;
    reference::set_picked_colors(&requests, count, &mut expected);
    assert_eq!(got, expected, "CS_SetPickedColors table mismatch");
    println!("SetPickedColors: {count} requests, {} dwords checked exactly", got.len());

    // ---- CS_Reduction -------------------------------------------------------
    let width = TILE as u32 * MAX_TILES;
    let height = TILE as u32;
    let mut color = vec![[0f32; 4]; (width * height) as usize];
    let mut depth = vec![0f32; (width * height) as usize];
    let mut srgb_bytes = vec![[0u8; 4]; color.len()];
    let mut d16_words = vec![0u16; depth.len()];
    let mut records = vec![];
    let mut tile_color = vec![vec![[0f32; 3]; TILE * TILE]; MAX_TILES as usize];
    let mut tile_depth = vec![vec![0f32; TILE * TILE]; MAX_TILES as usize];
    for g in 0..MAX_TILES as usize {
        let kind = g % 5;
        let base = [0.15 + 0.7 * rng.unit(), 0.1 + 0.8 * rng.unit(), 0.05 + 0.9 * rng.unit()];
        for i in 0..TILE * TILE {
            let (x, y) = (i % TILE, i / TILE);
            let jitter = |c: f32, r: &mut Rng| (c + 0.1 * (r.unit() - 0.5)).max(0.0);
            let c = [jitter(base[0], &mut rng), jitter(base[1], &mut rng), jitter(base[2], &mut rng)];
            // kind 0: no pixel has depth (empty tile); others: ~80% valid.
            let d = if kind == 0 { 0.0 } else if rng.unit() < 0.8 { 0.05 + rng.unit() } else { 0.0 };
            let px = (g * TILE + x) + y * width as usize;
            if retail_formats {
                let rgb = c.map(|v| (v * 255.0).round() as u8);
                srgb_bytes[px] = [rgb[0], rgb[1], rgb[2], 255];
                // A few valid pixels use the lowest nonzero D16 code. Kind 0
                // remains wholly empty to exercise the exact zero/fallback path.
                let code = if d > 0.0 && i % 2 == 0 { 1 } else { (d * 65535.0).round() as u16 };
                d16_words[px] = code;
                tile_color[g][i] = rgb.map(decode_srgb_byte);
                tile_depth[g][i] = f32::from(code) / 65535.0;
            } else {
                color[px] = [c[0], c[1], c[2], 1.0];
                depth[px] = d;
                tile_color[g][i] = c;
                tile_depth[g][i] = d;
            }
        }
        let fallback = 0xff00_0000 | (rng.next() & 0x00ff_ffff);
        let rec = match kind {
            // wide box: mean survives
            1 => TileRecord { dest: 11 + g as u32, fallback, min: [0.0; 3], max: [8.0, 8.0, 8.0], flags: 0 },
            // saturation minimum 0.97: outside, fallback kept
            2 => TileRecord { dest: 11 + g as u32, fallback, min: [0.0, 0.97, 0.0], max: [8.0; 3], flags: 0 },
            // outside, clamp mode
            3 => TileRecord { dest: 11 + g as u32, fallback, min: [0.05, 0.97, 0.2], max: [0.9, 1.0, 0.8], flags: 1 },
            // clamp mode with value capped low
            4 => TileRecord { dest: 11 + g as u32, fallback, min: [0.0, 0.0, 0.0], max: [8.0, 8.0, 0.2], flags: 1 },
            _ => TileRecord { dest: 11 + g as u32, fallback, min: [0.0; 3], max: [8.0; 3], flags: 1 },
        };
        records.push(rec);
    }
    // One destination outside the table: the store must drop (like a structured-buffer OOB store).
    records[1].dest = TABLE_DWORDS + 3;
    let rec_dwords: Vec<u32> = records.iter().flat_map(|r| r.to_dwords()).collect();
    assert_eq!(rec_dwords.len(), MAX_TILES as usize * RECORD_DWORDS);
    // Unique destinations.
    let mut seen: Vec<u32> = records.iter().map(|r| r.dest).collect();
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), records.len());

    let color_aspect = vk::ImageAspectFlags::COLOR;
    let (cf, df, depth_aspect, color_data, depth_data) = if retail_formats {
        (vk::Format::R8G8B8A8_SRGB, vk::Format::D16_UNORM, vk::ImageAspectFlags::DEPTH,
         bytes_of(&srgb_bytes), bytes_of(&d16_words))
    } else {
        (vk::Format::R32G32B32A32_SFLOAT, vk::Format::R32_SFLOAT, color_aspect,
         bytes_of(&color), bytes_of(&depth))
    };
    let (cimg, cm, cview) = gpu.image(cf, color_aspect, width, height)?;
    let (dimg, dm, dview) = gpu.image(df, depth_aspect, width, height)?;
    let up = vk::BufferUsageFlags::TRANSFER_SRC;
    let (cs, csm) = gpu.buffer(color_data.len() as u64, up, true)?;
    let (ds, dsm) = gpu.buffer(depth_data.len() as u64, up, true)?;
    gpu.write(csm, color_data)?;
    gpu.write(dsm, depth_data)?;
    gpu.submit(|cmd| {
        let none = (vk::PipelineStageFlags2::NONE, vk::AccessFlags2::NONE);
        let xfer = (vk::PipelineStageFlags2::COPY, vk::AccessFlags2::TRANSFER_WRITE);
        let read = (vk::PipelineStageFlags2::COMPUTE_SHADER, vk::AccessFlags2::SHADER_SAMPLED_READ);
        for (img, buf, aspect) in [(cimg, cs, color_aspect), (dimg, ds, depth_aspect)] {
            let copy = vk::BufferImageCopy::default()
                .image_subresource(vk::ImageSubresourceLayers::default().aspect_mask(aspect).layer_count(1))
                .image_extent(vk::Extent3D { width, height, depth: 1 });
            transition(&gpu.device, cmd, img, aspect, vk::ImageLayout::UNDEFINED, vk::ImageLayout::TRANSFER_DST_OPTIMAL, none, xfer);
            unsafe { gpu.device.cmd_copy_buffer_to_image(cmd, buf, img, vk::ImageLayout::TRANSFER_DST_OPTIMAL, &[copy]) };
            transition(&gpu.device, cmd, img, aspect, vk::ImageLayout::TRANSFER_DST_OPTIMAL, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL, xfer, read);
        }
        Ok(())
    })?;
    let (recbuf, recmem) = gpu.buffer(u64::from(MAX_TILES) * 36, usage, true)?;
    gpu.write(recmem, bytes_of(&rec_dwords))?;
    let rin = ReductionInputs {
        depth: dview,
        color: cview,
        depth_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
        color_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
        records: vk::DescriptorBufferInfo::default().buffer(recbuf).range(u64::from(MAX_TILES) * 36),
        table: table_info,
    };
    let rpackage = pipelines.reduction_package(&rin)?;
    let before = vec![SENTINEL; TABLE_DWORDS as usize];
    table_fill_and_read(&gpu, &table, Some(&before))?;
    // Empty queue: zero groups, nothing recorded, table untouched.
    gpu.submit(|cmd| pipelines.record_reduction(cmd, &rpackage, &rin, 0))?;
    assert!(table_fill_and_read(&gpu, &table, None)?.iter().all(|&w| w == SENTINEL));
    gpu.submit(|cmd| pipelines.record_reduction(cmd, &rpackage, &rin, MAX_TILES))?;
    let got = table_fill_and_read(&gpu, &table, None)?;

    let mut want = before.clone();
    let color_at = |g: usize, i: usize| tile_color[g][i];
    let depth_at = |g: usize, i: usize| tile_depth[g][i];
    reference::reduction(&color_at, &depth_at, &records, MAX_TILES as usize, &mut want);
    let mut paths = [0usize; 4];
    let mut worst = 0u32;
    for (g, rec) in records.iter().enumerate() {
        let (sums, has) = reference::tile_sums(&tile_color[g], &tile_depth[g]);
        let (expect, path) = reference::tile_color_path(sums, has, rec);
        paths[path as usize] += 1;
        let Some(&actual) = got.get(rec.dest as usize) else {
            continue; // dropped out-of-range store: checked below as untouched
        };
        let _ = expect;
        for sh in [0, 8, 16, 24] {
            // Fixed-function sRGB decode can round differently from the CPU.
            // The fallback/alpha bytes are still exact.
            let tolerance = u32::from(sh < 24 &&
                (path == Path::OutsideClamped || retail_formats && path == Path::Mean));
            let (a, e) = ((actual >> sh) & 0xff, (want[rec.dest as usize] >> sh) & 0xff);
            let diff = a.abs_diff(e);
            worst = worst.max(diff);
            if diff > tolerance {
                bail!("tile {g} path {path:?} byte {} gpu {a} ref {e} (gpu {actual:08x} ref {:08x})", sh / 8, want[rec.dest as usize]);
            }
        }
    }
    // Every dword outside the tile destinations is untouched, including the dropped OOB store.
    for (i, (&g, &w)) in got.iter().zip(&before).enumerate() {
        if !records.iter().any(|r| r.dest as usize == i) {
            assert_eq!(g, w, "table dword {i} written outside the request records");
        }
    }
    println!("Reduction: {MAX_TILES} tiles; paths NoPixels/Mean/OutsideFallback/OutsideClamped = {paths:?}; worst byte delta {worst}");
    assert!(paths.iter().all(|&n| n > 0), "fixture must cover every arm: {paths:?}");
    unsafe {
        let mut sg = vk::PhysicalDeviceSubgroupProperties::default();
        let mut p2 = vk::PhysicalDeviceProperties2::default().push_next(&mut sg);
        gpu.instance.get_physical_device_properties2(gpu.physical, &mut p2);
        println!("subgroup size {} (programs use no subgroup operations)", sg.subgroup_size);
        gpu.device.device_wait_idle()?;
        drop(rpackage);
        drop(package);
        drop(pipelines);
        for (img, mem, view) in [(cimg, cm, cview), (dimg, dm, dview)] {
            gpu.device.destroy_image_view(view, None);
            gpu.device.destroy_image(img, None);
            gpu.device.free_memory(mem, None);
        }
        for (buf, mem) in [(cs, csm), (ds, dsm), (rbuf, rmem), (recbuf, recmem), (tbuf, _tmem), (sbuf, smem)] {
            gpu.device.destroy_buffer(buf, None);
            gpu.device.free_memory(mem, None);
        }
        gpu.device.destroy_device(None);
        gpu.instance.destroy_instance(None);
    }
    Ok(())
}
