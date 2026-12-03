#![allow(dead_code)]
//! GPU-vs-CPU fixture for the native lowering of the non-ray SR passes. Runs every lowered catalog program on the real
//! device with randomised (seeded) region/buffer/image data and compares all written buffers and storage images with the
//! CPU Wave64 interpreter (the specification). Payloads are read from the local dump (`SR_PROGRAM_DIR`), never shipped.
//!
//! rustc --edition 2024 -C opt-level=1 --extern ash=... --extern anyhow=... tests/startup_rt_sr_lower_fixture.rs -o <out>.exe
//! Usage: <exe> <groupsX> <groupsY> <point|linear> [filter-substring] [seed]
//! Env: FX_LIMITS=x,y,z (dispatch initiator 0x20: counts are threads), FX_DEBUG/FX_STOP/FX_VERBOSE (bisection).
use sv_rt::startup_rt_sr_lower as lower;
use anyhow::{Context, Result, bail, ensure};
use ash::{Device, Entry, Instance, vk};
use lower::interp::{Env, Image, Meta, sampler_state};
use lower::spv::{BindKind, Lowered};
use lower::catalog;
use lower::fnv1a64;
use lower::*;
use std::collections::BTreeMap;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as u32
    }
    fn word(&mut self) -> u32 {
        let r = self.next();
        match r % 10 {
            0..=3 => (r >> 8) % 9,
            4..=7 => (((r >> 8) & 0xffff) as f32 / 32768.0).to_bits(),
            _ => ((((r >> 8) & 0xffff) as f32 / 32768.0) - 1.0).to_bits(),
        }
    }
    fn uword(&mut self) -> u32 {
        (self.next() >> 4) % 6
    }
}

struct Gpu {
    _entry: Entry,
    instance: Instance,
    device: Device,
    queue: vk::Queue,
    family: u32,
    mem: vk::PhysicalDeviceMemoryProperties,
    pool: vk::CommandPool,
    name: String,
}
struct Buf {
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    ptr: *mut u8,
    size: u64,
}
struct Img {
    image: vk::Image,
    memory: vk::DeviceMemory,
    view: vk::ImageView,
    extent: [u32; 3],
    layers: u32,
    bytes: u64,
}

impl Gpu {
    unsafe fn new() -> Result<Self> {
        unsafe {
            let entry = Entry::load()?;
            let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
            let instance = entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None)?;
            let mut chosen = None;
            for p in instance.enumerate_physical_devices()? {
                let props = instance.get_physical_device_properties(p);
                if props.device_type == vk::PhysicalDeviceType::DISCRETE_GPU {
                    chosen = Some((p, props));
                    break;
                }
            }
            let (physical, props) = chosen.context("no discrete GPU")?;
            let name = props.device_name_as_c_str()?.to_string_lossy().to_string();
            let family = instance
                .get_physical_device_queue_family_properties(physical)
                .iter()
                .position(|q| q.queue_flags.contains(vk::QueueFlags::COMPUTE))
                .context("no compute queue")? as u32;
            let prio = [1.0f32];
            let qi = [vk::DeviceQueueCreateInfo::default().queue_family_index(family).queue_priorities(&prio)];
            let feats = vk::PhysicalDeviceFeatures::default()
                .shader_storage_image_read_without_format(true)
                .shader_storage_image_write_without_format(true)
                .shader_image_gather_extended(true);
            let mut f12 = vk::PhysicalDeviceVulkan12Features::default().vulkan_memory_model(false);
            let info = vk::DeviceCreateInfo::default().queue_create_infos(&qi).enabled_features(&feats).push_next(&mut f12);
            let device = instance.create_device(physical, &info, None)?;
            let queue = device.get_device_queue(family, 0);
            let pool = device.create_command_pool(
                &vk::CommandPoolCreateInfo::default().queue_family_index(family).flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER),
                None,
            )?;
            let mem = instance.get_physical_device_memory_properties(physical);
            Ok(Gpu { _entry: entry, instance, device, queue, family, mem, pool, name })
        }
    }
    fn find_mem(&self, bits: u32, want: vk::MemoryPropertyFlags) -> Result<u32> {
        (0..self.mem.memory_type_count)
            .find(|&i| bits & (1 << i) != 0 && self.mem.memory_types[i as usize].property_flags.contains(want))
            .context("no memory type")
    }
    unsafe fn buf(&self, size: u64) -> Result<Buf> {
        unsafe {
            let size = size.max(16);
            let b = self.device.create_buffer(
                &vk::BufferCreateInfo::default()
                    .size(size)
                    .usage(vk::BufferUsageFlags::STORAGE_BUFFER | vk::BufferUsageFlags::TRANSFER_SRC | vk::BufferUsageFlags::TRANSFER_DST),
                None,
            )?;
            let req = self.device.get_buffer_memory_requirements(b);
            let mt = self.find_mem(req.memory_type_bits, vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT)?;
            let m = self.device.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(mt), None)?;
            self.device.bind_buffer_memory(b, m, 0)?;
            let ptr = self.device.map_memory(m, 0, size, vk::MemoryMapFlags::empty())? as *mut u8;
            std::ptr::write_bytes(ptr, 0, size as usize);
            Ok(Buf { buffer: b, memory: m, ptr, size })
        }
    }
    unsafe fn free_buf(&self, b: &Buf) {
        unsafe {
            self.device.destroy_buffer(b.buffer, None);
            self.device.free_memory(b.memory, None);
        }
    }
    unsafe fn img(&self, dim: u8, size: [u32; 3], uint: bool, storage: bool) -> Result<Img> {
        unsafe {
            let (ty, vt, extent, layers) = match dim {
                0 => (vk::ImageType::TYPE_1D, vk::ImageViewType::TYPE_1D, [size[0], 1, 1], 1),
                1 => (vk::ImageType::TYPE_2D, vk::ImageViewType::TYPE_2D, [size[0], size[1], 1], 1),
                2 => (vk::ImageType::TYPE_3D, vk::ImageViewType::TYPE_3D, [size[0], size[1], size[2]], 1),
                _ => (vk::ImageType::TYPE_2D, vk::ImageViewType::TYPE_2D_ARRAY, [size[0], size[1], 1], size[2].max(1)),
            };
            let fmt = if uint && storage { vk::Format::R32_UINT } else if uint { vk::Format::R32G32B32A32_UINT } else { vk::Format::R32G32B32A32_SFLOAT };
            let usage = vk::ImageUsageFlags::TRANSFER_SRC | vk::ImageUsageFlags::TRANSFER_DST | if storage { vk::ImageUsageFlags::STORAGE } else { vk::ImageUsageFlags::SAMPLED };
            let image = self.device.create_image(
                &vk::ImageCreateInfo::default()
                    .image_type(ty)
                    .format(fmt)
                    .extent(vk::Extent3D { width: extent[0], height: extent[1], depth: extent[2] })
                    .mip_levels(1)
                    .array_layers(layers)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .tiling(vk::ImageTiling::OPTIMAL)
                    .usage(usage)
                    .initial_layout(vk::ImageLayout::UNDEFINED),
                None,
            )?;
            let req = self.device.get_image_memory_requirements(image);
            let mt = self.find_mem(req.memory_type_bits, vk::MemoryPropertyFlags::DEVICE_LOCAL)?;
            let memory = self.device.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(mt), None)?;
            self.device.bind_image_memory(image, memory, 0)?;
            let view = self.device.create_image_view(
                &vk::ImageViewCreateInfo::default().image(image).view_type(vt).format(fmt).subresource_range(vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    base_mip_level: 0,
                    level_count: 1,
                    base_array_layer: 0,
                    layer_count: layers,
                }),
                None,
            )?;
            let bytes = u64::from(extent[0]) * u64::from(extent[1]) * u64::from(extent[2]) * u64::from(layers) * if uint && storage { 4 } else { 16 };
            Ok(Img { image, memory, view, extent, layers, bytes })
        }
    }
    unsafe fn one_shot(&self, f: impl FnOnce(vk::CommandBuffer)) -> Result<()> {
        unsafe {
            let cb = self.device.allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default().command_pool(self.pool).level(vk::CommandBufferLevel::PRIMARY).command_buffer_count(1),
            )?[0];
            self.device.begin_command_buffer(cb, &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT))?;
            f(cb);
            self.device.end_command_buffer(cb)?;
            let cbs = [cb];
            let fence = self.device.create_fence(&vk::FenceCreateInfo::default(), None)?;
            self.device.queue_submit(self.queue, &[vk::SubmitInfo::default().command_buffers(&cbs)], fence)?;
            self.device.wait_for_fences(&[fence], true, 20_000_000_000).context("GPU timeout")?;
            self.device.destroy_fence(fence, None);
            self.device.free_command_buffers(self.pool, &cbs);
            Ok(())
        }
    }
}

fn barrier_all(d: &Device, cb: vk::CommandBuffer) {
    let mb = [vk::MemoryBarrier::default()
        .src_access_mask(vk::AccessFlags::MEMORY_WRITE | vk::AccessFlags::MEMORY_READ)
        .dst_access_mask(vk::AccessFlags::MEMORY_WRITE | vk::AccessFlags::MEMORY_READ)];
    unsafe {
        d.cmd_pipeline_barrier(cb, vk::PipelineStageFlags::ALL_COMMANDS, vk::PipelineStageFlags::ALL_COMMANDS, vk::DependencyFlags::empty(), &mb, &[], &[]);
    }
}

fn layout_barrier(d: &Device, cb: vk::CommandBuffer, im: &Img, old: vk::ImageLayout, new: vk::ImageLayout) {
    let b = [vk::ImageMemoryBarrier::default()
        .old_layout(old)
        .new_layout(new)
        .src_access_mask(vk::AccessFlags::MEMORY_WRITE)
        .dst_access_mask(vk::AccessFlags::MEMORY_READ | vk::AccessFlags::MEMORY_WRITE)
        .image(im.image)
        .subresource_range(vk::ImageSubresourceRange { aspect_mask: vk::ImageAspectFlags::COLOR, base_mip_level: 0, level_count: 1, base_array_layer: 0, layer_count: im.layers })];
    unsafe { d.cmd_pipeline_barrier(cb, vk::PipelineStageFlags::ALL_COMMANDS, vk::PipelineStageFlags::ALL_COMMANDS, vk::DependencyFlags::empty(), &[], &[], &b) }
}

fn region(im: &Img) -> vk::BufferImageCopy {
    vk::BufferImageCopy::default().image_subresource(vk::ImageSubresourceLayers { aspect_mask: vk::ImageAspectFlags::COLOR, mip_level: 0, base_array_layer: 0, layer_count: im.layers }).image_extent(vk::Extent3D { width: im.extent[0], height: im.extent[1], depth: im.extent[2] })
}

struct Prog {
    eff: String,
    ord: u32,
    tag: String,
    meta: Meta,
    prog: decode::Program,
    plan: plan::Plan,
    end: u32,
}

fn mixed_f32_close(a: u32, b: u32, point: bool) -> bool {
    if a == b {
        return true;
    }
    let (x, y) = (f32::from_bits(a), f32::from_bits(b));
    if x.is_nan() && y.is_nan() {
        return true;
    }
    if !x.is_normal() || !y.is_normal() {
        return false; // zero/denormal/inf must match bit-exactly (small integers look like denormals)
    }
    let tol = if point { 1e-4 } else { 4e-3 };
    (x - y).abs() <= tol * x.abs().max(y.abs())
}

fn main() -> Result<()> {
    let a: Vec<String> = std::env::args().filter(|x| !x.starts_with("--")).collect(); // libtest-style flags (e.g. --test-threads=1) are ignored
    let gx: u32 = a.get(1).map_or(1, |x| x.parse().unwrap());
    let gy: u32 = a.get(2).map_or(1, |x| x.parse().unwrap());
    let point = a.get(3).map_or(true, |x| x == "point");
    let filter = a.get(4).cloned().unwrap_or_default();
    let seed: u64 = a.get(5).map_or(0x9e3779b97f4a7c15, |x| x.parse().unwrap());
    // The original programs are never shipped: they are read from the user's local dump (`<stage>.bin` per stage).
    let dir = std::env::var("SR_PROGRAM_DIR").unwrap_or_else(|_| "D:/SkylineVice/target/wk-srproofshaders/40000/".into());
    if !std::path::Path::new(&dir).exists() {
        println!("SKIP: no local program dump at {dir} (set SR_PROGRAM_DIR)");
        return Ok(());
    }
    let gpu = unsafe { Gpu::new()? };
    println!("device: {}  groups {gx}x{gy}x1  sampling {}", gpu.name, if point { "point" } else { "linear" });
    let mut tally = (0, 0, 0);
    for row in catalog::PASSES.iter().filter(|r| r.class.lowered()) {
        let name = if row.class == catalog::SrClass::GraphicsPixelPass { format!("tiled:{}", &row.stage[2..]) } else { format!("{}:{}", row.effect, row.pass) };
        if !filter.is_empty() && !name.contains(&filter) {
            continue;
        }
        let code = std::fs::read(format!("{dir}{}.bin", row.stage))?;
        ensure!(code.len() as u32 == row.len && fnv1a64(&code) == row.fnv, "{}: local program does not match the catalog", row.name);
        let mut meta = row.meta();
        meta.debug_dump = std::env::var("FX_DEBUG").is_ok();
        meta.stop_pc = std::env::var("FX_STOP").ok().and_then(|x| u32::from_str_radix(x.trim_start_matches("0x"), 16).ok()).unwrap_or(u32::MAX);
        let p = decode::decode_program(&code)?;
        let end = decode::check_reach(&p)?.min(meta.stop_pc);
        let pl = plan::plan(&p, end, meta.user_dwords, meta.wave32)?;
        let low = spv::lower(&p, &pl, end, &meta, &Default::default())?;
        let pr = Prog { eff: row.effect.into(), ord: row.pass, tag: row.stage.into(), meta, prog: p, plan: pl, end };
        match unsafe { run_one(&gpu, &pr, &low, [gx, gy, 1], point, seed) } {
            Ok((bad, total, note)) => {
                if bad == 0 {
                    tally.0 += 1;
                } else {
                    tally.1 += 1;
                }
                println!("{name:16} {} mismatches {bad}/{total} {note}", pr.tag);
            }
            Err(e) => {
                tally.2 += 1;
                println!("{name:16} {} ERROR {e:#}", pr.tag);
            }
        }
    }
    println!("match {} / diverge {} / error {}", tally.0, tally.1, tally.2);
    ensure!(tally.1 == 0 && tally.2 == 0, "GPU lowering diverges from the CPU reference");
    Ok(())
}

unsafe fn run_one(gpu: &Gpu, pr: &Prog, low: &Lowered, groups: [u32; 3], point: bool, seed: u64) -> Result<(usize, usize, String)> {
    unsafe {
        let d = &gpu.device;
        let mut rng = Rng(seed ^ (u64::from(pr.ord) << 32) | 1);
        // ---- environment
        let mut env = Env::default();
        env.point_sampling = point;
        for _ in 0..16 {
            env.user.push(rng.uword());
        }
        let mut samp_words: BTreeMap<String, [u32; 4]> = BTreeMap::new();
        let mut img_kind: BTreeMap<String, (u8, bool, bool)> = BTreeMap::new();
        for b in &low.bindings {
            match &b.kind {
                BindKind::Region => {
                    env.regions.insert(b.path.clone(), (0..4096).map(|_| rng.uword()).collect());
                }
                BindKind::Buffer => {
                    if b.path == "DEBUG" {
                        env.bufs.insert(b.path.clone(), vec![0; 32768]);
                    } else {
                        env.bufs.insert(b.path.clone(), (0..16384).map(|_| rng.word()).collect());
                    }
                    env.strides.insert(b.path.clone(), 16);
                }
                BindKind::SampledImage { dim, uint } | BindKind::StorageImage { dim, uint } => {
                    let storage = matches!(b.kind, BindKind::StorageImage { .. });
                    let size = match dim {
                        0 => [1024, 1, 1],
                        1 => [128, 128, 1],
                        2 => [32, 32, 16],
                        _ => [64, 64, 4],
                    };
                    let n = (size[0] * size[1] * size[2]) as usize;
                    let texels: Vec<[u32; 4]> = (0..n).map(|_| if *uint && storage { [rng.uword(), 0, 0, 1] } else if *uint { [rng.uword(), rng.uword(), rng.uword(), rng.uword()] } else { [rng.word(), rng.word(), rng.word(), rng.word()] }).collect();
                    env.imgs.insert(b.path.clone(), Image { dim: *dim, size, texels });
                    img_kind.insert(b.path.clone(), (*dim, *uint, storage));
                }
                BindKind::Sampler { words } => {
                    samp_words.insert(b.path.clone(), *words);
                }
                BindKind::SamplerDesc => {
                    let w = [2 | (2 << 3) | (2 << 6), 0, (1 << 20) | (1 << 22), 0];
                    env.samplers.insert(b.path.clone(), w);
                    samp_words.insert(b.path.clone(), w);
                }
            }
        }
        let env0 = env.clone();
        env.trace.clear();
        if std::env::var("FX_REGDATA").is_ok() {
            for (k, v) in &env0.regions {
                eprintln!("    REGION {k}: w4={} w16..20={:?} w202={}", v[4], &v[16..20], v[202]);
            }
        }
        // ---- GPU objects
        let words = &low.spirv;
        if std::env::var("FX_DUMP").is_ok() { std::fs::write(format!("D:/SkylineVice/target/wk-rtsrlower/spv/{}_{}.spv", pr.eff, pr.ord), words.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>())?; }
        eprintln!("  {} bindings {:?}", pr.tag, low.bindings.iter().map(|b| format!("{}:{:?}", b.binding, b.kind)).collect::<Vec<_>>());
        let module = d.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(words), None).context("shader module")?;
        eprintln!("  module ok");
        let dbs: Vec<vk::DescriptorSetLayoutBinding> = low
            .bindings
            .iter()
            .map(|b| {
                let ty = match b.kind {
                    BindKind::Region | BindKind::Buffer => vk::DescriptorType::STORAGE_BUFFER,
                    BindKind::SampledImage { .. } => vk::DescriptorType::SAMPLED_IMAGE,
                    BindKind::StorageImage { .. } => vk::DescriptorType::STORAGE_IMAGE,
                    BindKind::Sampler { .. } | BindKind::SamplerDesc => vk::DescriptorType::SAMPLER,
                };
                vk::DescriptorSetLayoutBinding::default().binding(b.binding).descriptor_type(ty).descriptor_count(1).stage_flags(vk::ShaderStageFlags::COMPUTE)
            })
            .collect();
        let dsl = d.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&dbs), None)?;
        let pcr = [vk::PushConstantRange::default().stage_flags(vk::ShaderStageFlags::COMPUTE).offset(0).size(low.push_dwords * 4)];
        let dsls = [dsl];
        let pl = d.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default().set_layouts(&dsls).push_constant_ranges(&pcr), None)?;
        let name = std::ffi::CString::new("main")?;
        let pipe = d
            .create_compute_pipelines(
                vk::PipelineCache::null(),
                &[vk::ComputePipelineCreateInfo::default()
                    .stage(vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::COMPUTE).module(module).name(&name))
                    .layout(pl)],
                None,
            )
            .map_err(|e| anyhow::anyhow!("pipeline: {:?}", e.1))?[0];
        eprintln!("  pipeline ok");
        let sizes = [
            vk::DescriptorPoolSize { ty: vk::DescriptorType::STORAGE_BUFFER, descriptor_count: 64 },
            vk::DescriptorPoolSize { ty: vk::DescriptorType::SAMPLED_IMAGE, descriptor_count: 64 },
            vk::DescriptorPoolSize { ty: vk::DescriptorType::STORAGE_IMAGE, descriptor_count: 64 },
            vk::DescriptorPoolSize { ty: vk::DescriptorType::SAMPLER, descriptor_count: 64 },
        ];
        let dpool = d.create_descriptor_pool(&vk::DescriptorPoolCreateInfo::default().max_sets(1).pool_sizes(&sizes), None)?;
        let set = d.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo::default().descriptor_pool(dpool).set_layouts(&dsls))?[0];
        let mut bufs: BTreeMap<String, Buf> = BTreeMap::new();
        let mut imgs: BTreeMap<String, Img> = BTreeMap::new();
        let mut samplers: Vec<vk::Sampler> = vec![];
        let mut binfo: Vec<vk::DescriptorBufferInfo> = vec![];
        let mut iinfo: Vec<vk::DescriptorImageInfo> = vec![];
        // build all resources first so the info vectors never reallocate under references
        for b in &low.bindings {
            match &b.kind {
                BindKind::Region | BindKind::Buffer => {
                    let src = if matches!(b.kind, BindKind::Region) { &env0.regions[&b.path] } else { &env0.bufs[&b.path] };
                    let bf = gpu.buf(src.len() as u64 * 4)?;
                    std::ptr::copy_nonoverlapping(src.as_ptr() as *const u8, bf.ptr, src.len() * 4);
                    bufs.insert(b.path.clone(), bf);
                }
                BindKind::SampledImage { dim, uint } | BindKind::StorageImage { dim, uint } => {
                    let storage = matches!(b.kind, BindKind::StorageImage { .. });
                    let e = &env0.imgs[&b.path];
                    let im = gpu.img(*dim, e.size, *uint, storage)?;
                    let st = gpu.buf(im.bytes)?;
                    if *uint && storage {
                        for (k, t) in e.texels.iter().enumerate() {
                            *(st.ptr as *mut u32).add(k) = t[0];
                        }
                    } else {
                        std::ptr::copy_nonoverlapping(e.texels.as_ptr() as *const u8, st.ptr, e.texels.len() * 16);
                    }
                    gpu.one_shot(|cb| {
                        layout_barrier(d, cb, &im, vk::ImageLayout::UNDEFINED, vk::ImageLayout::TRANSFER_DST_OPTIMAL);
                        d.cmd_copy_buffer_to_image(cb, st.buffer, im.image, vk::ImageLayout::TRANSFER_DST_OPTIMAL, &[region(&im)]);
                        layout_barrier(d, cb, &im, vk::ImageLayout::TRANSFER_DST_OPTIMAL, vk::ImageLayout::GENERAL);
                    })?;
                    gpu.free_buf(&st);
                    imgs.insert(b.path.clone(), im);
                }
                _ => {}
            }
        }
        for b in &low.bindings {
            match &b.kind {
                BindKind::Region | BindKind::Buffer => {
                    binfo.push(vk::DescriptorBufferInfo { buffer: bufs[&b.path].buffer, offset: 0, range: vk::WHOLE_SIZE });
                }
                BindKind::SampledImage { .. } | BindKind::StorageImage { .. } => {
                    iinfo.push(vk::DescriptorImageInfo { sampler: vk::Sampler::null(), image_view: imgs[&b.path].view, image_layout: vk::ImageLayout::GENERAL });
                }
                BindKind::Sampler { .. } | BindKind::SamplerDesc => {
                    let st = sampler_state(samp_words[&b.path]);
                    let lin = !point && (st.mag_linear || st.min_linear);
                    let f = if lin { vk::Filter::LINEAR } else { vk::Filter::NEAREST };
                    let s = d.create_sampler(
                        &vk::SamplerCreateInfo::default()
                            .mag_filter(f)
                            .min_filter(f)
                            .mipmap_mode(vk::SamplerMipmapMode::NEAREST)
                            .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                            .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                            .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                            .max_lod(0.0),
                        None,
                    )?;
                    samplers.push(s);
                    iinfo.push(vk::DescriptorImageInfo { sampler: s, image_view: vk::ImageView::null(), image_layout: vk::ImageLayout::GENERAL });
                }
            }
        }
        let (mut bi, mut ii) = (0usize, 0usize);
        let mut writes = vec![];
        for b in &low.bindings {
            let w = vk::WriteDescriptorSet::default().dst_set(set).dst_binding(b.binding);
            match &b.kind {
                BindKind::Region | BindKind::Buffer => {
                    writes.push(w.descriptor_type(vk::DescriptorType::STORAGE_BUFFER).buffer_info(std::slice::from_ref(&binfo[bi])));
                    bi += 1;
                }
                BindKind::SampledImage { .. } => {
                    writes.push(w.descriptor_type(vk::DescriptorType::SAMPLED_IMAGE).image_info(std::slice::from_ref(&iinfo[ii])));
                    ii += 1;
                }
                BindKind::StorageImage { .. } => {
                    writes.push(w.descriptor_type(vk::DescriptorType::STORAGE_IMAGE).image_info(std::slice::from_ref(&iinfo[ii])));
                    ii += 1;
                }
                _ => {
                    writes.push(w.descriptor_type(vk::DescriptorType::SAMPLER).image_info(std::slice::from_ref(&iinfo[ii])));
                    ii += 1;
                }
            }
        }
        d.update_descriptor_sets(&writes, &[]);
        eprintln!("  descriptors ok");
        // push constants
        let mut pc = vec![0u32; low.push_dwords as usize];
        for k in 0..16.min(pc.len()) {
            pc[k] = env.user[k];
        }
        let mut j = 0;
        for b in &low.bindings {
            if matches!(b.kind, BindKind::Buffer) {
                pc[low.strides_at as usize + j] = env.strides[&b.path];
                j += 1;
            }
        }
        let lim: Option<[u32; 3]> = std::env::var("FX_LIMITS").ok().map(|v| { let p: Vec<u32> = v.split(',').map(|x| x.parse().unwrap()).collect(); [p[0], p[1], p[2]] });
        for k in 0..3 {
            pc[low.limits_at as usize + k] = lim.map_or(u32::MAX, |l| l[k]);
        }
        env.thread_limits = lim;
        gpu.one_shot(|cb| {
            d.cmd_bind_pipeline(cb, vk::PipelineBindPoint::COMPUTE, pipe);
            d.cmd_bind_descriptor_sets(cb, vk::PipelineBindPoint::COMPUTE, pl, 0, &[set], &[]);
            d.cmd_push_constants(cb, pl, vk::ShaderStageFlags::COMPUTE, 0, std::slice::from_raw_parts(pc.as_ptr() as *const u8, pc.len() * 4));
            d.cmd_dispatch(cb, groups[0], groups[1], groups[2]);
            barrier_all(d, cb);
        })?;
        eprintln!("  gpu done");
        // ---- CPU reference
        let mut cpu_note = String::new();
        for z in 0..groups[2] {
            for y in 0..groups[1] {
                for x in 0..groups[0] {
                    { env.trace.clear(); interp::run(&pr.prog, &pr.plan, &pr.meta, &mut env, [x, y, z]) }.with_context(|| format!("cpu reference group {x},{y},{z}"))?;
                }
            }
        }
        eprintln!("  cpu done");
        // ---- compare
        let mut wmask: BTreeMap<String, u32> = BTreeMap::new();
        for (idx, st) in pr.plan.sites.iter().enumerate() {
            if let plan::Site::Img { origin, .. } = st {
                let ins = &pr.prog.ins[idx];
                if ins.name == "image_store" {
                    *wmask.entry(pr.plan.origin_path(*origin)).or_default() |= (ins.w[0] >> 8) & 0xf;
                } else if ins.name.starts_with("image_atomic") {
                    *wmask.entry(pr.plan.origin_path(*origin)).or_default() |= 1;
                }
            }
        }
        let verbose = std::env::var("FX_VERBOSE").is_ok();
        let (mut bad, mut total) = (0usize, 0usize);
        let mut first = String::new();
        for b in &low.bindings {
            if std::env::var("FX_TRACE_CMP").is_ok() { eprintln!("  cmp {} {:?}", b.path, b.kind); }
            match &b.kind {
                BindKind::Buffer if b.path == "DEBUG" => {
                    let g = std::slice::from_raw_parts(bufs[&b.path].ptr as *const u32, 32768);
                    let (cs, cv) = env.dump.as_ref().context("no cpu dump")?;
                    let user = pr.meta.user_dwords as usize;
                    let mut n = 0;
                    for r in 0..128usize {
                        if r < user || g[r] == 0 && cs[r] == 0 { continue; }
                        if cs[r] != g[r] {
                            n += 1;
                            if n <= 12 { eprintln!("    DEBUG s{r}: cpu {:#010x} gpu {:#010x}", cs[r], g[r]); }
                        }
                    }
                    for r in 0..cv.len().min(256) {
                        let mut shown = 0;
                        for l in 0..(pr.meta.workgroup[0] * pr.meta.workgroup[1] * pr.meta.workgroup[2]) as usize {
                            let gv = g[128 + r * 64 + l];
                            if cv[r][l] != gv {
                                n += 1;
                                if shown < 3 && n <= 40 { shown += 1; eprintln!("    DEBUG v{r}[{l}]: cpu {:#010x} gpu {:#010x}", cv[r][l], gv); }
                            }
                        }
                    }
                    {
                        let cpu_t = &env.trace;
                        // GPU trace was written by every invocation (identical when pc is uniform)
                        let mut gt: Vec<u32> = vec![];
                        for k in 0..8000 { let x = g[16384 + k]; if k >= cpu_t.len() && x == 0 && k > 0 { break; } gt.push(x); }
                        let nmin = cpu_t.len().min(gt.len());
                        let first = (0..nmin).find(|&k| cpu_t[k] != gt[k]);
                        eprintln!("    TRACE cpu {} blocks, gpu {} entries, first divergence {:?}", cpu_t.len(), gt.len(), first);
                        if let Some(f) = first { eprintln!("    cpu[{}..]={:?} gpu={:?}", f.saturating_sub(2), &cpu_t[f.saturating_sub(2)..(f + 4).min(cpu_t.len())], &gt[f.saturating_sub(2)..(f + 4).min(gt.len())]); }
                    }
                    eprintln!("    DEBUG register mismatches: {n}");
                    if std::env::var("FX_REGS").is_ok() {
                        for r in [0usize, 4, 5, 8, 9, 29, 28, 106, 107, 126, 127] { eprintln!("    s{r}: cpu {:#x} gpu {:#x}", cs[r], g[r]); }
                        for r in 0..6 { eprintln!("    v{r}: cpu {:x?} gpu {:x?}", &cv[r][..10], &g[128 + r * 64..128 + r * 64 + 10]); }
                    }
                }
                BindKind::Buffer => {
                    let cpu = &env.bufs[&b.path];
                    let g = std::slice::from_raw_parts(bufs[&b.path].ptr as *const u32, cpu.len());
                    if std::env::var("FX_BUFDUMP").is_ok() {
                        let o = &env0.bufs[&b.path];
                        let ch: Vec<String> = (0..cpu.len()).filter(|&k| cpu[k] != o[k] || g[k] != o[k]).take(24).map(|k| format!("[{k}] init {:#x} cpu {:#x} gpu {:#x}", o[k], cpu[k], g[k])).collect();
                        eprintln!("    BUF {}: {}", b.path, ch.join("; "));
                    }
                    for (k, (x, y)) in cpu.iter().zip(g).enumerate() {
                        total += 1;
                        if !mixed_f32_close(*x, *y, point) {
                            bad += 1;
                            if verbose && bad <= 12 {
                                eprintln!("    buf {} [{k}] cpu {x:#010x} gpu {y:#010x}", b.path);
                            }
                            if first.is_empty() {
                                first = format!("first buf {} [{k}] cpu {x:#010x} gpu {y:#010x}", b.path);
                            }
                        }
                    }
                }
                BindKind::StorageImage { .. } => {
                    let im = &imgs[&b.path];
                    let st = gpu.buf(im.bytes)?;
                    gpu.one_shot(|cb| {
                        layout_barrier(d, cb, im, vk::ImageLayout::GENERAL, vk::ImageLayout::TRANSFER_SRC_OPTIMAL);
                        d.cmd_copy_image_to_buffer(cb, im.image, vk::ImageLayout::TRANSFER_SRC_OPTIMAL, st.buffer, &[region(im)]);
                    })?;
                    let cpu = &env.imgs[&b.path];
                    let r32 = matches!(b.kind, BindKind::StorageImage { uint: true, .. });
                    let g: Vec<[u32; 4]> = if r32 {
                        (0..cpu.texels.len()).map(|k| [*(st.ptr as *const u32).add(k), 0, 0, 1]).collect()
                    } else {
                        std::slice::from_raw_parts(st.ptr as *const [u32; 4], cpu.texels.len()).to_vec()
                    };
                    for (k, (x, y)) in cpu.texels.iter().zip(&g).enumerate() {
                        for c in 0..(if r32 { 1 } else { 4 }) {
                            if (wmask.get(&b.path).copied().unwrap_or(0xf) >> c) & 1 == 0 {
                                continue;
                            }
                            total += 1;
                            if !mixed_f32_close(x[c], y[c], point) {
                                bad += 1;
                                if verbose && bad <= 12 {
                                    eprintln!("    img {} [{k}].{c} cpu {:#010x} gpu {:#010x}", b.path, x[c], y[c]);
                                }
                                if first.is_empty() {
                                    first = format!("first img {} [{k}].{c} cpu {:#010x} gpu {:#010x}", b.path, x[c], y[c]);
                                }
                            }
                        }
                    }
                    gpu.free_buf(&st);
                }
                _ => {}
            }
        }
        // ---- cleanup
        for s in samplers {
            d.destroy_sampler(s, None);
        }
        for (_, b) in bufs {
            gpu.free_buf(&b);
        }
        for (_, im) in imgs {
            d.destroy_image_view(im.view, None);
            d.destroy_image(im.image, None);
            d.free_memory(im.memory, None);
        }
        d.destroy_descriptor_pool(dpool, None);
        d.destroy_pipeline(pipe, None);
        d.destroy_pipeline_layout(pl, None);
        d.destroy_descriptor_set_layout(dsl, None);
        d.destroy_shader_module(module, None);
        let _ = cpu_note;
        Ok((bad, total, first))
    }
}
