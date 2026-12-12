//! Fixture DLL: the real startup_reader_draws.rs and startup_reader_chokes.rs
//! (with the handoff's integration lines applied by the test script) under
//! `--cfg reader_chokes_fixture`, whose only differences are the owner lookup
//! tables. Driven by tools/title-startup/test_ps5_reader_draws.py through the
//! emitted x64 entry thunks, on a real Vulkan device.
// Built by the fixture scripts with `--cfg reader_chokes_fixture`; compiled out of plain `cargo check --tests`.
#![cfg(reader_chokes_fixture)]
#![allow(dead_code, clippy::missing_safety_doc)]

#[path = "../src/abi/startup_prim_exports.rs"]
mod startup_prim_exports;

use sv_prim::startup_reader_chokes;
use sv_prim::startup_reader_draws;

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
    pipelines: Vec<(u8, vk::Format, Arc<PipelineSet>)>,
    name: String,
}
unsafe impl Send for Gpu {}
static GPU: Mutex<Option<Gpu>> = Mutex::new(None);

/// Fixture identity of the bound pass: (effect, selector, variation).
static PASS_IDENTITY: Mutex<(usize, usize, usize)> = Mutex::new((0, 0, 0));
/// Slot keys of the test pass: (uniform A, sampled B, vertex C).
static PASS_SLOTS: Mutex<Option<[(u8, u16, u16); 3]>> = Mutex::new(None);

struct Handle;

struct PipelineSet {
    device: Device,
    pipeline: vk::Pipeline,
    layout: vk::PipelineLayout,
    set_layout: vk::DescriptorSetLayout,
}
impl Drop for PipelineSet {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_pipeline(self.pipeline, None);
            self.device.destroy_pipeline_layout(self.layout, None);
            self.device.destroy_descriptor_set_layout(self.set_layout, None);
        }
    }
}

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

// ------------------------------------------------------------------ SPIR-V

struct Spv {
    words: Vec<u32>,
    bound: u32,
}
impl Spv {
    fn new() -> Self {
        Spv { words: Vec::new(), bound: 1 }
    }
    fn id(&mut self) -> u32 {
        self.bound += 1;
        self.bound - 1
    }
    fn op(&mut self, code: u32, args: &[u32]) {
        self.words.push(((args.len() as u32 + 1) << 16) | code);
        self.words.extend_from_slice(args);
    }
    fn finish(self) -> Vec<u32> {
        let mut out = vec![0x0723_0203, 0x0001_0000, 0, self.bound, 0];
        out.extend(self.words);
        out
    }
}
const MAIN: [u32; 2] = [0x6E69_616D, 0];

/// layout(location=0) in vec2 p; gl_Position = vec4(p, 0, 1)
fn vertex_spirv() -> Vec<u32> {
    let mut s = Spv::new();
    let (main, pos, out) = (s.id(), s.id(), s.id());
    let (void, func, f32t, v2, v4, pin, pout, c0, c1) = (s.id(), s.id(), s.id(), s.id(), s.id(), s.id(), s.id(), s.id(), s.id());
    let (label, p, x, y, v) = (s.id(), s.id(), s.id(), s.id(), s.id());
    s.op(17, &[1]);
    s.op(14, &[0, 1]);
    s.op(15, &[0, main, MAIN[0], MAIN[1], pos, out]);
    s.op(71, &[pos, 30, 0]);
    s.op(71, &[out, 11, 0]);
    s.op(19, &[void]);
    s.op(33, &[func, void]);
    s.op(22, &[f32t, 32]);
    s.op(23, &[v2, f32t, 2]);
    s.op(23, &[v4, f32t, 4]);
    s.op(32, &[pin, 1, v2]);
    s.op(32, &[pout, 3, v4]);
    s.op(59, &[pin, pos, 1]);
    s.op(59, &[pout, out, 3]);
    s.op(43, &[f32t, c0, 0f32.to_bits()]);
    s.op(43, &[f32t, c1, 1f32.to_bits()]);
    s.op(54, &[void, main, 0, func]);
    s.op(248, &[label]);
    s.op(61, &[v2, p, pos]);
    s.op(81, &[f32t, x, p, 0]);
    s.op(81, &[f32t, y, p, 1]);
    s.op(80, &[v4, v, x, y, c0, c1]);
    s.op(62, &[out, v]);
    s.op(253, &[]);
    s.op(56, &[]);
    s.finish()
}

/// set0 b0 sampler2D, set0 b1 uniform { vec4 c }; o = textureLod(t, 0.5, 0) * c
fn fragment_spirv() -> Vec<u32> {
    let mut s = Spv::new();
    let (main, o, tex, ubo) = (s.id(), s.id(), s.id(), s.id());
    let (void, func, f32t, v2, v4, img, simg, psimg, block, pblock, pv4u, i32t, ci0, pout, ch, c0, uv) = (
        s.id(), s.id(), s.id(), s.id(), s.id(), s.id(), s.id(), s.id(), s.id(), s.id(), s.id(), s.id(), s.id(), s.id(), s.id(), s.id(), s.id(),
    );
    let (label, sv, t, cp, c, r) = (s.id(), s.id(), s.id(), s.id(), s.id(), s.id());
    s.op(17, &[1]);
    s.op(14, &[0, 1]);
    s.op(15, &[4, main, MAIN[0], MAIN[1], o]);
    s.op(16, &[main, 7]);
    s.op(71, &[o, 30, 0]);
    s.op(71, &[tex, 34, 0]);
    s.op(71, &[tex, 33, 0]);
    s.op(71, &[ubo, 34, 0]);
    s.op(71, &[ubo, 33, 1]);
    s.op(71, &[block, 2]);
    s.op(72, &[block, 0, 35, 0]);
    s.op(19, &[void]);
    s.op(33, &[func, void]);
    s.op(22, &[f32t, 32]);
    s.op(23, &[v2, f32t, 2]);
    s.op(23, &[v4, f32t, 4]);
    s.op(25, &[img, f32t, 1, 0, 0, 0, 1, 0]);
    s.op(27, &[simg, img]);
    s.op(32, &[psimg, 0, simg]);
    s.op(59, &[psimg, tex, 0]);
    s.op(30, &[block, v4]);
    s.op(32, &[pblock, 2, block]);
    s.op(59, &[pblock, ubo, 2]);
    s.op(32, &[pv4u, 2, v4]);
    s.op(21, &[i32t, 32, 1]);
    s.op(43, &[i32t, ci0, 0]);
    s.op(32, &[pout, 3, v4]);
    s.op(59, &[pout, o, 3]);
    s.op(43, &[f32t, ch, 0.5f32.to_bits()]);
    s.op(43, &[f32t, c0, 0f32.to_bits()]);
    s.op(44, &[v2, uv, ch, ch]);
    s.op(54, &[void, main, 0, func]);
    s.op(248, &[label]);
    s.op(61, &[simg, sv, tex]);
    s.op(88, &[v4, t, sv, uv, 2, c0]);
    s.op(65, &[pv4u, cp, ubo, ci0]);
    s.op(61, &[v4, c, cp]);
    s.op(133, &[v4, r, t, c]);
    s.op(62, &[o, r]);
    s.op(253, &[]);
    s.op(56, &[]);
    s.finish()
}

fn create_pipeline(device: &Device, topology: vk::PrimitiveTopology, color: vk::Format) -> Result<PipelineSet> {
    unsafe {
        let set_layout = device.create_descriptor_set_layout(
            &vk::DescriptorSetLayoutCreateInfo::default().bindings(&[
                vk::DescriptorSetLayoutBinding::default()
                    .binding(0)
                    .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                    .descriptor_count(1)
                    .stage_flags(vk::ShaderStageFlags::FRAGMENT),
                vk::DescriptorSetLayoutBinding::default()
                    .binding(1)
                    .descriptor_type(vk::DescriptorType::UNIFORM_BUFFER)
                    .descriptor_count(1)
                    .stage_flags(vk::ShaderStageFlags::FRAGMENT),
            ]),
            None,
        )?;
        let layout = device.create_pipeline_layout(
            &vk::PipelineLayoutCreateInfo::default().set_layouts(std::slice::from_ref(&set_layout)),
            None,
        )?;
        let vs_code = vertex_spirv();
        let fs_code = fragment_spirv();
        let vs = device.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&vs_code), None)?;
        let fs = device.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&fs_code), None)?;
        let stages = [
            vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::VERTEX).module(vs).name(c"main"),
            vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::FRAGMENT).module(fs).name(c"main"),
        ];
        let bindings = [vk::VertexInputBindingDescription { binding: 0, stride: 8, input_rate: vk::VertexInputRate::VERTEX }];
        let attributes = [vk::VertexInputAttributeDescription { location: 0, binding: 0, format: vk::Format::R32G32_SFLOAT, offset: 0 }];
        let vertex = vk::PipelineVertexInputStateCreateInfo::default()
            .vertex_binding_descriptions(&bindings)
            .vertex_attribute_descriptions(&attributes);
        let assembly = vk::PipelineInputAssemblyStateCreateInfo::default().topology(topology);
        let viewport = vk::PipelineViewportStateCreateInfo::default().viewport_count(1).scissor_count(1);
        let raster = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .cull_mode(vk::CullModeFlags::NONE)
            .line_width(1.0);
        let multisample = vk::PipelineMultisampleStateCreateInfo::default().rasterization_samples(vk::SampleCountFlags::TYPE_1);
        let blend_attachment = [vk::PipelineColorBlendAttachmentState::default().color_write_mask(vk::ColorComponentFlags::RGBA)];
        let blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(&blend_attachment);
        let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&[vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR]);
        let formats = [color];
        let mut rendering = vk::PipelineRenderingCreateInfo::default().color_attachment_formats(&formats);
        let info = vk::GraphicsPipelineCreateInfo::default()
            .stages(&stages)
            .vertex_input_state(&vertex)
            .input_assembly_state(&assembly)
            .viewport_state(&viewport)
            .rasterization_state(&raster)
            .multisample_state(&multisample)
            .color_blend_state(&blend)
            .dynamic_state(&dynamic)
            .layout(layout)
            .push_next(&mut rendering);
        let result = device.create_graphics_pipelines(vk::PipelineCache::null(), &[info], None);
        device.destroy_shader_module(vs, None);
        device.destroy_shader_module(fs, None);
        let pipeline = result.map_err(|(_, e)| e)?[0];
        Ok(PipelineSet { device: device.clone(), pipeline, layout, set_layout })
    }
}

/// Test provider: claims only the pass the fixture effect publishes.
fn provider(request: &draws::PipelineRequest<'_>, device: &Device) -> Result<Option<draws::NativePipeline>> {
    let (effect, selector, variation) = *PASS_IDENTITY.lock().unwrap();
    if !unsafe { draws::bound_pass_is(effect, selector, variation, request.pass) } {
        return Ok(None);
    }
    let topology = match request.primitive {
        5 => vk::PrimitiveTopology::TRIANGLE_STRIP, // engine code 5 -> AGC strip (docs/history/ps5-im-untextured-program.md)
        4 => vk::PrimitiveTopology::TRIANGLE_LIST,  // fixture-only code
        other => anyhow::bail!("fixture provider: primitive {other:#x}"),
    };
    ensure!(request.color_formats.len() == 1 && request.depth_format == vk::Format::UNDEFINED, "fixture pass is colour-only");
    let color = request.color_formats[0];
    let mut guard = GPU.lock().unwrap();
    let gpu = guard.as_mut().context("gpu")?;
    let set = match gpu.pipelines.iter().find(|(p, f, _)| *p == request.primitive && *f == color) {
        Some((_, _, set)) => set.clone(),
        None => {
            let set = Arc::new(create_pipeline(device, topology, color)?);
            gpu.pipelines.push((request.primitive, color, set.clone()));
            set
        }
    };
    let [(st_a, slot_a, dw_a), (st_b, slot_b, dw_b), (st_c, slot_c, dw_c)] = PASS_SLOTS.lock().unwrap().context("slots")?;
    let key = |stage, table, slot, dword| draws::SlotKey { stage, table, slot, dword };
    let slots = vec![
        (
            key(st_a, draws::Table::A, slot_a, dw_a),
            draws::SlotTarget::Descriptor { set: 0, binding: 1, ty: vk::DescriptorType::UNIFORM_BUFFER, sampler: vk::Sampler::null(), shader_offset_ok: false },
        ),
        (
            key(st_b, draws::Table::B, slot_b, dw_b),
            draws::SlotTarget::Descriptor { set: 0, binding: 0, ty: vk::DescriptorType::COMBINED_IMAGE_SAMPLER, sampler: gpu.sampler, shader_offset_ok: false },
        ),
        (key(st_c, draws::Table::C, slot_c, dw_c), draws::SlotTarget::Vertex { binding: 0 }),
    ];
    let e = request.extent;
    Ok(Some(draws::NativePipeline {
        pipeline: set.pipeline,
        layout: set.layout,
        set_layouts: vec![set.set_layout],
        immutable_samplers: 0,
        extra_descriptors: vec![],
        slots,
        viewport: vk::Viewport { x: 0.0, y: 0.0, width: e.width as f32, height: e.height as f32, min_depth: 0.0, max_depth: 1.0 },
        scissor: vk::Rect2D { offset: vk::Offset2D::default(), extent: e },
        push: Vec::new(),
        lease: set,
        call: None,
        extra_vertex: Vec::new(),
    }))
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
        pipelines: Vec::new(),
        name: name.clone(),
    });
    startup_reader_chokes::register_recorder(recorder)?;
    draws::register_pipeline_provider(provider)?;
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
#[unsafe(no_mangle)]
pub extern "C" fn fixture_set_pass(effect: usize, selector: usize, variation: usize, a: u64, b: u64, c: u64) {
    *PASS_IDENTITY.lock().unwrap() = (effect, selector, variation);
    let unpack = |v: u64| ((v >> 32) as u8, (v >> 16) as u16, v as u16);
    *PASS_SLOTS.lock().unwrap() = Some([unpack(a), unpack(b), unpack(c)]);
}
#[unsafe(no_mangle)]
pub extern "C" fn fixture_uploads() -> u32 {
    *UPLOADS.lock().unwrap()
}
#[unsafe(no_mangle)]
pub extern "C" fn fixture_retained() -> u32 {
    GPU.lock().unwrap().as_ref().map_or(0, |g| g.retained.len() as u32)
}
