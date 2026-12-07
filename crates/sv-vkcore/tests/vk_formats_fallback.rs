//! RTX 5080 fixtures for the per-usage fallback table (`usage_fallbacks`).
//!  * `fallback_matrix_resolves_every_failed_usage`: every engine row x usage set.
//!  * `rendered_73_fallback_equals_4bit_quantised_reference`: draw into the
//!    R8G8B8A8 stand-in with the shader quantising to 4 bits, sample it, compare with
//!    the f64 reference for all 65,536 texel positions.
//!  * `native_4444_sampled_view_equals_title_route_on_gpu`: all 65,536 packed words
//!    uploaded to B4G4R4A4 and sampled through the table's view swizzle.
//! Run: cargo test -p sv-vkcore --test vk_formats_fallback -- --include-ignored --nocapture
#![allow(dead_code)]
use ash::vk;
use sv_vkcore::vk_formats::*;
use vk::{FormatFeatureFlags as F, ImageUsageFlags as U};

// ---------------------------------------------------------------- SPIR-V
struct Spv {
    head: Vec<u32>, // caps, ext, memory model, entry, modes
    annot: Vec<u32>,
    types: Vec<u32>,
    code: Vec<u32>,
    next: u32,
}

fn enc(opc: u16, ops: &[u32]) -> Vec<u32> {
    let mut v = vec![((ops.len() as u32 + 1) << 16) | opc as u32];
    v.extend_from_slice(ops);
    v
}
fn string(s: &str) -> Vec<u32> {
    let mut b = s.as_bytes().to_vec();
    b.push(0);
    while b.len() % 4 != 0 {
        b.push(0);
    }
    b.chunks(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
}

impl Spv {
    fn new() -> Self {
        Spv { head: vec![], annot: vec![], types: vec![], code: vec![], next: 1 }
    }
    fn id(&mut self) -> u32 {
        self.next += 1;
        self.next - 1
    }
    fn h(&mut self, opc: u16, ops: &[u32]) {
        self.head.extend(enc(opc, ops));
    }
    fn a(&mut self, opc: u16, ops: &[u32]) {
        self.annot.extend(enc(opc, ops));
    }
    fn t(&mut self, opc: u16, ops: &[u32]) -> u32 {
        let id = self.id();
        let mut o = vec![id];
        o.extend_from_slice(ops);
        self.types.extend(enc(opc, &o));
        id
    }
    fn c(&mut self, opc: u16, ops: &[u32]) -> u32 {
        // result type first in ops
        let id = self.id();
        let mut o = vec![ops[0], id];
        o.extend_from_slice(&ops[1..]);
        self.code.extend(enc(opc, &o));
        id
    }
    fn fconst(&mut self, ty: u32, v: f32) -> u32 {
        let id = self.id();
        self.types.extend(enc(43, &[ty, id, v.to_bits()]));
        id
    }
    fn uconst(&mut self, ty: u32, v: u32) -> u32 {
        let id = self.id();
        self.types.extend(enc(43, &[ty, id, v]));
        id
    }
    fn var(&mut self, ptr_ty: u32, class: u32) -> u32 {
        let id = self.id();
        self.types.extend(enc(59, &[ptr_ty, id, class]));
        id
    }
    fn finish(self) -> Vec<u32> {
        let mut m = vec![0x07230203, 0x00010300, 0, self.next, 0];
        m.extend(self.head);
        m.extend(self.annot);
        m.extend(self.types);
        m.extend(self.code);
        m
    }
}

fn vertex_spv() -> Vec<u32> {
    let mut s = Spv::new();
    s.h(17, &[1]);
    s.h(14, &[0, 1]);
    let main = s.id();
    let (pos, vidx) = (s.id(), s.id());
    let mut ep = vec![0, main];
    ep.extend(string("main"));
    ep.extend([pos, vidx]);
    s.h(15, &ep);
    s.a(71, &[pos, 11, 0]);
    s.a(71, &[vidx, 11, 42]);
    let void = s.t(19, &[]);
    let fnty = s.t(33, &[void]);
    let float = s.t(22, &[32]);
    let int = s.t(21, &[32, 1]);
    let v4 = s.t(23, &[float, 4]);
    let pout = s.t(32, &[3, v4]);
    let pin = s.t(32, &[1, int]);
    let i1 = s.uconst(int, 1);
    let i2 = s.uconst(int, 2);
    let f2 = s.fconst(float, 2.0);
    let fm1 = s.fconst(float, -1.0);
    let f0 = s.fconst(float, 0.0);
    let f1 = s.fconst(float, 1.0);
    // variables are emitted into `types` (global section)
    let posv = pos;
    s.types.extend(enc(59, &[pout, posv, 3]));
    s.types.extend(enc(59, &[pin, vidx, 1]));
    let l = s.id();
    s.code.extend(enc(54, &[void, main, 0, fnty]));
    s.code.extend(enc(248, &[l]));
    let v = s.c(61, &[int, vidx]);
    let sh = s.c(196, &[int, v, i1]);
    let a = s.c(199, &[int, sh, i2]);
    let b = s.c(199, &[int, v, i2]);
    let fa = s.c(111, &[float, a]);
    let fb = s.c(111, &[float, b]);
    let x0 = s.c(133, &[float, fa, f2]);
    let x = s.c(129, &[float, x0, fm1]);
    let y0 = s.c(133, &[float, fb, f2]);
    let y = s.c(129, &[float, y0, fm1]);
    let p = s.c(80, &[v4, x, y, f0, f1]);
    s.code.extend(enc(62, &[posv, p]));
    s.code.extend(enc(253, &[]));
    s.code.extend(enc(56, &[]));
    s.finish()
}

fn fragment_spv(quantise: bool) -> Vec<u32> {
    let mut s = Spv::new();
    s.h(17, &[1]);
    let glsl = s.id();
    let mut imp = vec![glsl];
    imp.extend(string("GLSL.std.450"));
    s.h(11, &imp);
    s.h(14, &[0, 1]);
    let main = s.id();
    let (fc, out) = (s.id(), s.id());
    let mut ep = vec![4, main];
    ep.extend(string("main"));
    ep.extend([fc, out]);
    s.h(15, &ep);
    s.h(16, &[main, 7]);
    s.a(71, &[fc, 11, 15]);
    s.a(71, &[out, 30, 0]);
    let void = s.t(19, &[]);
    let fnty = s.t(33, &[void]);
    let float = s.t(22, &[32]);
    let v4 = s.t(23, &[float, 4]);
    let pin = s.t(32, &[1, v4]);
    let pout = s.t(32, &[3, v4]);
    s.types.extend(enc(59, &[pin, fc, 1]));
    s.types.extend(enc(59, &[pout, out, 3]));
    let k = |s: &mut Spv, v: f32| s.fconst(float, v);
    let (c7, c3, c5, c11, c9, c13) = (k(&mut s, 7.0), k(&mut s, 3.0), k(&mut s, 5.0), k(&mut s, 11.0), k(&mut s, 9.0), k(&mut s, 13.0));
    let (c256, c255, c15, chalf, c1) = (k(&mut s, 256.0), k(&mut s, 255.0), k(&mut s, 15.0), k(&mut s, 0.5), k(&mut s, 1.0));
    let l = s.id();
    s.code.extend(enc(54, &[void, main, 0, fnty]));
    s.code.extend(enc(248, &[l]));
    let f = s.c(61, &[v4, fc]);
    let ex = s.c(81, &[float, f, 0]);
    let ey = s.c(81, &[float, f, 1]);
    let fl = |s: &mut Spv, x: u32| s.c(12, &[float, glsl, 8, x]);
    let fx = fl(&mut s, ex);
    let fy = fl(&mut s, ey);
    // mod256(t) = t - 256*floor(t/256); t up to ~6k so every step is exact
    let mut m256 = |s: &mut Spv, t: u32| {
        let d = s.c(136, &[float, t, c256]);
        let fd = s.c(12, &[float, glsl, 8, d]);
        let p = s.c(133, &[float, fd, c256]);
        s.c(131, &[float, t, p])
    };
    // r = x, g = y
    let a1 = s.c(133, &[float, fx, c7]);
    let a2 = s.c(133, &[float, fy, c3]);
    let bt = s.c(129, &[float, a1, a2]);
    let bn = m256(&mut s, bt);
    let d1 = s.c(133, &[float, fx, c5]);
    let d2 = s.c(133, &[float, fy, c11]);
    let d3 = s.c(129, &[float, d1, d2]);
    let at = s.c(129, &[float, d3, c9]);
    let an = m256(&mut s, at);
    let _ = c13;
    let mut chans = vec![];
    for n in [fx, fy, bn, an] {
        let v = s.c(136, &[float, n, c255]);
        let q = if quantise {
            let m = s.c(133, &[float, v, c15]);
            let r = s.c(129, &[float, m, chalf]);
            let fl2 = s.c(12, &[float, glsl, 8, r]);
            s.c(136, &[float, fl2, c15])
        } else {
            v
        };
        chans.push(q);
    }
    let _ = c1;
    let col = s.c(80, &[v4, chans[0], chans[1], chans[2], chans[3]]);
    s.code.extend(enc(62, &[out, col]));
    s.code.extend(enc(253, &[]));
    s.code.extend(enc(56, &[]));
    s.finish()
}

fn compute_spv() -> Vec<u32> {
    let mut s = Spv::new();
    s.h(17, &[1]);
    s.h(14, &[0, 1]);
    let main = s.id();
    let gid = s.id();
    let mut ep = vec![5, main];
    ep.extend(string("main"));
    ep.push(gid);
    s.h(15, &ep);
    s.h(16, &[main, 17, 64, 1, 1]);
    s.a(71, &[gid, 11, 28]);
    let void = s.t(19, &[]);
    let fnty = s.t(33, &[void]);
    let float = s.t(22, &[32]);
    let uint = s.t(21, &[32, 0]);
    let int = s.t(21, &[32, 1]);
    let v4 = s.t(23, &[float, 4]);
    let uv3 = s.t(23, &[uint, 3]);
    let iv2 = s.t(23, &[int, 2]);
    let pin = s.t(32, &[1, uv3]);
    let imgty = s.t(25, &[float, 1, 0, 0, 0, 1, 0]);
    let pimg = s.t(32, &[0, imgty]);
    let rarr = s.t(29, &[float]);
    let blk = s.t(30, &[rarr]);
    let pblk = s.t(32, &[12, blk]);
    let pf = s.t(32, &[12, float]);
    s.a(71, &[rarr, 6, 4]);
    s.a(71, &[blk, 2]);
    s.a(72, &[blk, 0, 35, 0]);
    s.types.extend(enc(59, &[pin, gid, 1]));
    let img = s.var(pimg, 0);
    let buf = s.var(pblk, 12);
    s.a(71, &[img, 34, 0]);
    s.a(71, &[img, 33, 0]);
    s.a(71, &[buf, 34, 0]);
    s.a(71, &[buf, 33, 1]);
    let u0 = s.uconst(uint, 0);
    let u4 = s.uconst(uint, 4);
    let u8c = s.uconst(uint, 8);
    let u255 = s.uconst(uint, 255);
    let i0 = s.uconst(int, 0);
    let l = s.id();
    s.code.extend(enc(54, &[void, main, 0, fnty]));
    s.code.extend(enc(248, &[l]));
    let g = s.c(61, &[uv3, gid]);
    let gx = s.c(81, &[uint, g, 0]);
    let x = s.c(199, &[uint, gx, u255]);
    let y = s.c(194, &[uint, gx, u8c]);
    let xi = s.c(124, &[int, x]);
    let yi = s.c(124, &[int, y]);
    let coord = s.c(80, &[iv2, xi, yi]);
    let im = s.c(61, &[imgty, img]);
    let tex = {
        let id = s.id();
        s.code.extend(enc(95, &[v4, id, im, coord, 2, i0]));
        id
    };
    let base = s.c(132, &[uint, gx, u4]);
    for k in 0..4u32 {
        let e = s.c(81, &[float, tex, k]);
        let kc = s.uconst(uint, k);
        let idx = s.c(128, &[uint, base, kc]);
        let p = s.c(65, &[pf, buf, u0, idx]);
        s.code.extend(enc(62, &[p, e]));
    }
    s.code.extend(enc(253, &[]));
    s.code.extend(enc(56, &[]));
    s.finish()
}

// ---------------------------------------------------------------- device
struct Ctx {
    _entry: ash::Entry,
    instance: ash::Instance,
    pd: vk::PhysicalDevice,
    device: ash::Device,
    queue: vk::Queue,
    family: u32,
    mem: vk::PhysicalDeviceMemoryProperties,
}

fn ctx() -> Ctx {
    let entry = unsafe { ash::Entry::load().unwrap() };
    let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
    let instance = unsafe {
        entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None).unwrap()
    };
    let pd = unsafe { instance.enumerate_physical_devices().unwrap() }
        .into_iter()
        .find(|&p| {
            unsafe { instance.get_physical_device_properties(p) }
                .device_name_as_c_str()
                .unwrap()
                .to_string_lossy()
                .contains("RTX 5080")
        })
        .expect("RTX 5080");
    let family = unsafe { instance.get_physical_device_queue_family_properties(pd) }
        .iter()
        .position(|q| q.queue_flags.contains(vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE))
        .unwrap() as u32;
    let mut f13 = vk::PhysicalDeviceVulkan13Features::default().dynamic_rendering(true);
    let q = [vk::DeviceQueueCreateInfo::default().queue_family_index(family).queue_priorities(&[1.0])];
    let device = unsafe {
        instance
            .create_device(pd, &vk::DeviceCreateInfo::default().queue_create_infos(&q).push_next(&mut f13), None)
            .unwrap()
    };
    let queue = unsafe { device.get_device_queue(family, 0) };
    let mem = unsafe { instance.get_physical_device_memory_properties(pd) };
    Ctx { _entry: entry, instance, pd, device, queue, family, mem }
}

impl Ctx {
    fn features(&self, f: vk::Format) -> F {
        unsafe { self.instance.get_physical_device_format_properties(self.pd, f) }.optimal_tiling_features
    }
    fn alloc(&self, req: vk::MemoryRequirements, flags: vk::MemoryPropertyFlags) -> vk::DeviceMemory {
        let t = (0..self.mem.memory_type_count)
            .find(|&i| req.memory_type_bits & (1 << i) != 0 && self.mem.memory_types[i as usize].property_flags.contains(flags))
            .unwrap();
        unsafe {
            self.device
                .allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(t), None)
                .unwrap()
        }
    }
    fn image(&self, fmt: vk::Format, usage: U) -> (vk::Image, vk::DeviceMemory) {
        let img = unsafe {
            self.device
                .create_image(
                    &vk::ImageCreateInfo::default()
                        .image_type(vk::ImageType::TYPE_2D)
                        .format(fmt)
                        .extent(vk::Extent3D { width: 256, height: 256, depth: 1 })
                        .mip_levels(1)
                        .array_layers(1)
                        .samples(vk::SampleCountFlags::TYPE_1)
                        .tiling(vk::ImageTiling::OPTIMAL)
                        .usage(usage),
                    None,
                )
                .unwrap()
        };
        let mem = self.alloc(unsafe { self.device.get_image_memory_requirements(img) }, vk::MemoryPropertyFlags::DEVICE_LOCAL);
        unsafe { self.device.bind_image_memory(img, mem, 0).unwrap() };
        (img, mem)
    }
    fn view(&self, img: vk::Image, fmt: vk::Format, sw: vk::ComponentMapping) -> vk::ImageView {
        unsafe {
            self.device
                .create_image_view(
                    &vk::ImageViewCreateInfo::default()
                        .image(img)
                        .view_type(vk::ImageViewType::TYPE_2D)
                        .format(fmt)
                        .components(sw)
                        .subresource_range(vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1)),
                    None,
                )
                .unwrap()
        }
    }
    fn buffer(&self, size: u64, usage: vk::BufferUsageFlags) -> (vk::Buffer, vk::DeviceMemory) {
        let b = unsafe {
            self.device.create_buffer(&vk::BufferCreateInfo::default().size(size).usage(usage), None).unwrap()
        };
        let m = self.alloc(
            unsafe { self.device.get_buffer_memory_requirements(b) },
            vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
        );
        unsafe { self.device.bind_buffer_memory(b, m, 0).unwrap() };
        (b, m)
    }
    fn module(&self, w: &[u32]) -> vk::ShaderModule {
        unsafe { self.device.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(w), None).unwrap() }
    }
}

fn barrier(
    c: &Ctx,
    cmd: vk::CommandBuffer,
    img: vk::Image,
    old: vk::ImageLayout,
    new: vk::ImageLayout,
    src: (vk::PipelineStageFlags, vk::AccessFlags),
    dst: (vk::PipelineStageFlags, vk::AccessFlags),
) {
    let b = vk::ImageMemoryBarrier::default()
        .image(img)
        .old_layout(old)
        .new_layout(new)
        .src_access_mask(src.1)
        .dst_access_mask(dst.1)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .subresource_range(vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1));
    unsafe { c.device.cmd_pipeline_barrier(cmd, src.0, dst.0, vk::DependencyFlags::empty(), &[], &[], &[b]) };
}

fn read_f32(c: &Ctx, mem: vk::DeviceMemory, n: usize) -> Vec<f32> {
    unsafe {
        let p = c.device.map_memory(mem, 0, (n * 4) as u64, vk::MemoryMapFlags::empty()).unwrap() as *const f32;
        let v = std::slice::from_raw_parts(p, n).to_vec();
        c.device.unmap_memory(mem);
        v
    }
}

/// Dispatch the 256x256 texelFetch dump of `view`; returns 4 floats per texel.
fn sample_dump(c: &Ctx, cmd_setup: impl FnOnce(vk::CommandBuffer), views: &[vk::ImageView]) -> Vec<Vec<f32>> {
    unsafe {
        let d = &c.device;
        let bindings = [
            vk::DescriptorSetLayoutBinding::default().binding(0).descriptor_type(vk::DescriptorType::SAMPLED_IMAGE).descriptor_count(1).stage_flags(vk::ShaderStageFlags::COMPUTE),
            vk::DescriptorSetLayoutBinding::default().binding(1).descriptor_type(vk::DescriptorType::STORAGE_BUFFER).descriptor_count(1).stage_flags(vk::ShaderStageFlags::COMPUTE),
        ];
        let dsl = d.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings), None).unwrap();
        let pl = d.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default().set_layouts(&[dsl]), None).unwrap();
        let sm = c.module(&compute_spv());
        let cp = d
            .create_compute_pipelines(
                vk::PipelineCache::null(),
                &[vk::ComputePipelineCreateInfo::default()
                    .layout(pl)
                    .stage(vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::COMPUTE).module(sm).name(c"main"))],
                None,
            )
            .unwrap()[0];
        let n = views.len() as u32;
        let pool = d
            .create_descriptor_pool(
                &vk::DescriptorPoolCreateInfo::default().max_sets(n).pool_sizes(&[
                    vk::DescriptorPoolSize::default().ty(vk::DescriptorType::SAMPLED_IMAGE).descriptor_count(n),
                    vk::DescriptorPoolSize::default().ty(vk::DescriptorType::STORAGE_BUFFER).descriptor_count(n),
                ]),
                None,
            )
            .unwrap();
        let sets = d.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo::default().descriptor_pool(pool).set_layouts(&vec![dsl; views.len()])).unwrap();
        let bytes = 65536 * 16;
        let outs: Vec<_> = views.iter().map(|_| c.buffer(bytes, vk::BufferUsageFlags::STORAGE_BUFFER)).collect();
        for (i, v) in views.iter().enumerate() {
            let ii = [vk::DescriptorImageInfo::default().image_view(*v).image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];
            let bi = [vk::DescriptorBufferInfo::default().buffer(outs[i].0).range(vk::WHOLE_SIZE)];
            d.update_descriptor_sets(
                &[
                    vk::WriteDescriptorSet::default().dst_set(sets[i]).dst_binding(0).descriptor_type(vk::DescriptorType::SAMPLED_IMAGE).image_info(&ii),
                    vk::WriteDescriptorSet::default().dst_set(sets[i]).dst_binding(1).descriptor_type(vk::DescriptorType::STORAGE_BUFFER).buffer_info(&bi),
                ],
                &[],
            );
        }
        let cpool = d.create_command_pool(&vk::CommandPoolCreateInfo::default().queue_family_index(c.family), None).unwrap();
        let cmd = d.allocate_command_buffers(&vk::CommandBufferAllocateInfo::default().command_pool(cpool).command_buffer_count(1)).unwrap()[0];
        d.begin_command_buffer(cmd, &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT)).unwrap();
        cmd_setup(cmd);
        d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::COMPUTE, cp);
        for s in &sets {
            d.cmd_bind_descriptor_sets(cmd, vk::PipelineBindPoint::COMPUTE, pl, 0, &[*s], &[]);
            d.cmd_dispatch(cmd, 1024, 1, 1);
        }
        d.cmd_pipeline_barrier(
            cmd,
            vk::PipelineStageFlags::COMPUTE_SHADER,
            vk::PipelineStageFlags::HOST,
            vk::DependencyFlags::empty(),
            &[vk::MemoryBarrier::default().src_access_mask(vk::AccessFlags::SHADER_WRITE).dst_access_mask(vk::AccessFlags::HOST_READ)],
            &[],
            &[],
        );
        d.end_command_buffer(cmd).unwrap();
        let fence = d.create_fence(&vk::FenceCreateInfo::default(), None).unwrap();
        d.queue_submit(c.queue, &[vk::SubmitInfo::default().command_buffers(&[cmd])], fence).unwrap();
        d.wait_for_fences(&[fence], true, u64::MAX).unwrap();
        outs.iter().map(|o| read_f32(c, o.1, 65536 * 4)).collect()
    }
}

// ---------------------------------------------------------------- tests
#[test]
#[ignore = "requires a live RTX 5080"]
fn fallback_matrix_resolves_every_failed_usage() {
    let c = ctx();
    let image_ok = |fmt: vk::Format, usage: U| {
        unsafe {
            c.instance.get_physical_device_image_format_properties(c.pd, fmt, vk::ImageType::TYPE_2D, vk::ImageTiling::OPTIMAL, usage, vk::ImageCreateFlags::empty())
        }
        .is_ok()
    };
    let base = U::SAMPLED | U::TRANSFER_DST;
    let sets = [("color", base | U::COLOR_ATTACHMENT), ("storage", base | U::STORAGE), ("color+storage", base | U::COLOR_ATTACHMENT | U::STORAGE)];
    println!("code\tengine_vk\tusage\tnative_image\tresolution");
    let mut unresolved = vec![];
    for code in 0u8..128 {
        let Some(m) = engine_format_to_vk(code, 0) else { continue };
        for (name, usage) in sets {
            let native = image_ok(m.format, usage);
            let res = engine_format_for_usage(code, usage, |f| c.features(f));
            let line = match (&res, native) {
                (Ok(r), _) if r.fallback.is_some() => {
                    let fb = r.fallback.unwrap();
                    // the substitute itself must create an image + the swizzled sampled view
                    assert!(image_ok(r.format, usage), "{code:02x} {name} fallback {:?}", r.format);
                    format!("fallback {:?} {:?} q={:?}", r.format, fb.fidelity, r.quantise_bits)
                }
                (Ok(r), true) => format!("native {:?}", r.format),
                (Ok(_), false) => panic!("{code:02x} {name}: table says native but device refuses image creation"),
                (Err(e), true) => format!("native image ok, check_optimal_features {e:?} (non-identity view or aspect rule)"),
                (Err(e), false) => {
                    let sib = storage_sibling(code).filter(|(f, _)| usage.contains(U::STORAGE) && !usage.contains(U::COLOR_ATTACHMENT) && c.features(*f).contains(F::STORAGE_IMAGE));
                    match sib {
                        Some((f, why)) => format!("storage sibling view {f:?} ({why})"),
                        None => {
                            unresolved.push((code, name));
                            format!("NO FALLBACK: {e:?}")
                        }
                    }
                }
            };
            println!("{code:02X}\t{:?}\t{name}\t{}\t{line}", m.format, native as u8);
        }
    }
    println!("unresolved {unresolved:02x?}");
    // Only block-compressed formats (not render targets by nature) may remain unresolved.
    // sRGB colour+storage / 5551+565 storage resolve via storage_sibling (storage-only sets).
    for (code, name) in &unresolved {
        assert!(
            matches!(code, 0x43 | 0x47..=0x63) || (matches!(code, 0x1d | 0x5b | 0x55 | 0x56) && *name == "color+storage") || (matches!(code, 0x1d|0x5b|0x55|0x56) && *name == "storage"),
            "{code:02x} {name}"
        );
    }
    // mutable-format proof for the storage siblings (image in engine format, storage view in sibling).
    for code in [0x1du8, 0x5b, 0x55, 0x56] {
        let m = engine_format_to_vk(code, 0).unwrap();
        let (sib, _) = storage_sibling(code).unwrap();
        let formats = [m.format, sib];
        let mut list = vk::ImageFormatListCreateInfo::default().view_formats(&formats);
        let img = unsafe {
            c.device.create_image(
                &vk::ImageCreateInfo::default()
                    .flags(vk::ImageCreateFlags::MUTABLE_FORMAT | vk::ImageCreateFlags::EXTENDED_USAGE)
                    .image_type(vk::ImageType::TYPE_2D)
                    .format(m.format)
                    .extent(vk::Extent3D { width: 64, height: 64, depth: 1 })
                    .mip_levels(1)
                    .array_layers(1)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .tiling(vk::ImageTiling::OPTIMAL)
                    .usage(U::SAMPLED | U::TRANSFER_DST | U::STORAGE)
                    .push_next(&mut list),
                None,
            )
        }
        .unwrap_or_else(|e| panic!("{code:02x}: mutable storage image {e:?}"));
        let mem = c.alloc(unsafe { c.device.get_image_memory_requirements(img) }, vk::MemoryPropertyFlags::DEVICE_LOCAL);
        unsafe { c.device.bind_image_memory(img, mem, 0).unwrap() };
        let mut vu = vk::ImageViewUsageCreateInfo::default().usage(U::STORAGE);
        let v = unsafe {
            c.device
                .create_image_view(
                    &vk::ImageViewCreateInfo::default()
                        .image(img)
                        .view_type(vk::ImageViewType::TYPE_2D)
                        .format(sib)
                        .subresource_range(vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1))
                        .push_next(&mut vu),
                    None,
                )
                .unwrap_or_else(|e| panic!("{code:02x}: storage view {e:?}"))
        };
        println!("sibling {code:02x}: {:?} image + {sib:?} STORAGE view created", m.format);
        unsafe {
            c.device.destroy_image_view(v, None);
            c.device.destroy_image(img, None);
            c.device.free_memory(mem, None);
        }
    }
    // 0x73 decision: forced wide fallback on a device that also cannot do it natively.
    let r = engine_format_for_usage(0x73, base | U::COLOR_ATTACHMENT, |f| c.features(f)).unwrap();
    assert_eq!(r.format, vk::Format::R8G8B8A8_UNORM);
    assert_eq!(r.quantise_bits, [4; 4]);
    let s = engine_format_for_usage(0x73, base, |f| c.features(f)).unwrap();
    assert_eq!(s.format, vk::Format::B4G4R4A4_UNORM_PACK16);
    // Forced even if the device claimed native support (lane-order argument).
    let all = F::from_raw(!0);
    assert_eq!(engine_format_for_usage(0x73, base | U::COLOR_ATTACHMENT, |_| all).unwrap().format, vk::Format::R8G8B8A8_UNORM);
}

#[test]
#[ignore = "requires a live RTX 5080"]
fn rendered_73_fallback_equals_4bit_quantised_reference() {
    let c = ctx();
    let usage = U::SAMPLED | U::TRANSFER_DST | U::COLOR_ATTACHMENT;
    let r = engine_format_for_usage(0x73, usage, |f| c.features(f)).unwrap();
    assert!(r.fallback.is_some());
    let (img, _mem) = c.image(r.format, U::COLOR_ATTACHMENT | U::SAMPLED);
    let att = c.view(img, r.format, vk::ComponentMapping::default());
    let smp = c.view(img, r.format, r.sampled_swizzle);
    unsafe {
        let d = &c.device;
        let pl = d.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default(), None).unwrap();
        let vs = c.module(&vertex_spv());
        let fs = c.module(&fragment_spv(true));
        let stages = [
            vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::VERTEX).module(vs).name(c"main"),
            vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::FRAGMENT).module(fs).name(c"main"),
        ];
        let vi = vk::PipelineVertexInputStateCreateInfo::default();
        let ia = vk::PipelineInputAssemblyStateCreateInfo::default().topology(vk::PrimitiveTopology::TRIANGLE_LIST);
        let vp = [vk::Viewport { x: 0.0, y: 0.0, width: 256.0, height: 256.0, min_depth: 0.0, max_depth: 1.0 }];
        let sc = [vk::Rect2D { offset: vk::Offset2D::default(), extent: vk::Extent2D { width: 256, height: 256 } }];
        let vps = vk::PipelineViewportStateCreateInfo::default().viewports(&vp).scissors(&sc);
        let rs = vk::PipelineRasterizationStateCreateInfo::default().polygon_mode(vk::PolygonMode::FILL).cull_mode(vk::CullModeFlags::NONE).line_width(1.0);
        let ms = vk::PipelineMultisampleStateCreateInfo::default().rasterization_samples(vk::SampleCountFlags::TYPE_1);
        let ba = [vk::PipelineColorBlendAttachmentState::default().color_write_mask(vk::ColorComponentFlags::RGBA)];
        let cb = vk::PipelineColorBlendStateCreateInfo::default().attachments(&ba);
        let fmts = [r.format];
        let mut pr = vk::PipelineRenderingCreateInfo::default().color_attachment_formats(&fmts);
        let gp = d
            .create_graphics_pipelines(
                vk::PipelineCache::null(),
                &[vk::GraphicsPipelineCreateInfo::default()
                    .stages(&stages)
                    .vertex_input_state(&vi)
                    .input_assembly_state(&ia)
                    .viewport_state(&vps)
                    .rasterization_state(&rs)
                    .multisample_state(&ms)
                    .color_blend_state(&cb)
                    .layout(pl)
                    .push_next(&mut pr)],
                None,
            )
            .map_err(|e| e.1)
            .unwrap()[0];
        let out = sample_dump(
            &c,
            |cmd| {
                barrier(&c, cmd, img, vk::ImageLayout::UNDEFINED, vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL, (vk::PipelineStageFlags::TOP_OF_PIPE, vk::AccessFlags::empty()), (vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT, vk::AccessFlags::COLOR_ATTACHMENT_WRITE));
                let ca = [vk::RenderingAttachmentInfo::default()
                    .image_view(att)
                    .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                    .load_op(vk::AttachmentLoadOp::CLEAR)
                    .store_op(vk::AttachmentStoreOp::STORE)
                    .clear_value(vk::ClearValue { color: vk::ClearColorValue { float32: [0.0; 4] } })];
                d.cmd_begin_rendering(cmd, &vk::RenderingInfo::default().render_area(sc[0]).layer_count(1).color_attachments(&ca));
                d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, gp);
                d.cmd_draw(cmd, 3, 1, 0, 0);
                d.cmd_end_rendering(cmd);
                barrier(&c, cmd, img, vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL, (vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT, vk::AccessFlags::COLOR_ATTACHMENT_WRITE), (vk::PipelineStageFlags::COMPUTE_SHADER, vk::AccessFlags::SHADER_READ));
            },
            &[smp],
        );
        let got = &out[0];
        let mut worst = 0f64;
        let mut levels = std::collections::BTreeSet::new();
        for y in 0..256usize {
            for x in 0..256usize {
                let n = [x, y, (x * 7 + y * 3) % 256, (x * 5 + y * 11 + 9) % 256];
                for k in 0..4 {
                    let v = n[k] as f64 / 255.0;
                    let q = ((v * 15.0 + 0.5).floor() / 15.0) as f64;
                    let g = got[(y * 256 + x) * 4 + k] as f64;
                    worst = worst.max((g - q).abs());
                    levels.insert((g * 15.0).round() as i32);
                    // same reference as the library helper
                    assert_eq!(quantise_unorm(4, v as f32) as f64 - q < 1e-6, true);
                }
            }
        }
        println!("73 fallback render->sample: 65536 texels x4 channels, max |gpu - reference| = {worst:e}, distinct 4-bit levels seen {levels:?}");
        assert!(worst < 1e-6);
        assert_eq!(levels.len(), 16);
    }
}

#[test]
#[ignore = "requires a live RTX 5080"]
fn native_4444_sampled_view_equals_title_route_on_gpu() {
    let c = ctx();
    let m = engine_format_to_vk(0x73, 0).unwrap();
    let (img, _mem) = c.image(m.format, U::SAMPLED | U::TRANSFER_DST);
    let smp = c.view(img, m.format, m.swizzle);
    let (sb, smem) = c.buffer(65536 * 2, vk::BufferUsageFlags::TRANSFER_SRC);
    unsafe {
        let p = c.device.map_memory(smem, 0, 65536 * 2, vk::MemoryMapFlags::empty()).unwrap() as *mut u16;
        for w in 0..65536usize {
            p.add(w).write(w as u16);
        }
        c.device.unmap_memory(smem);
    }
    let out = sample_dump(
        &c,
        |cmd| unsafe {
            barrier(&c, cmd, img, vk::ImageLayout::UNDEFINED, vk::ImageLayout::TRANSFER_DST_OPTIMAL, (vk::PipelineStageFlags::TOP_OF_PIPE, vk::AccessFlags::empty()), (vk::PipelineStageFlags::TRANSFER, vk::AccessFlags::TRANSFER_WRITE));
            c.device.cmd_copy_buffer_to_image(
                cmd,
                sb,
                img,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                &[vk::BufferImageCopy::default()
                    .image_subresource(vk::ImageSubresourceLayers::default().aspect_mask(vk::ImageAspectFlags::COLOR).layer_count(1))
                    .image_extent(vk::Extent3D { width: 256, height: 256, depth: 1 })],
            );
            barrier(&c, cmd, img, vk::ImageLayout::TRANSFER_DST_OPTIMAL, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL, (vk::PipelineStageFlags::TRANSFER, vk::AccessFlags::TRANSFER_WRITE), (vk::PipelineStageFlags::COMPUTE_SHADER, vk::AccessFlags::SHADER_READ));
        },
        &[smp],
    );
    // title route 0xF2E: selectors [6,5,4,7] -> source nibble [2,1,0,3] for logical R,G,B,A
    let sel = [0, 3, 6, 9].map(|s| (0xf2eu32 >> s & 7) - 4);
    let mut worst = 0f32;
    for w in 0..65536usize {
        for k in 0..4 {
            let e = ((w >> (4 * sel[k])) & 0xf) as f32 / 15.0;
            worst = worst.max((out[0][w * 4 + k] - e).abs());
        }
    }
    println!("native B4G4R4A4 sampled view: 65536 words, max |gpu - title route| = {worst:e}");
    assert!(worst < 1e-6);
}
