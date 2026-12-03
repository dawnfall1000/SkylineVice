//! Native Vulkan renderer for the overlay.
//!
//! Records one dynamic-rendering pass into an existing command buffer over an existing
//! swapchain image. Owns its pipeline, descriptor pool, sampler, font-atlas images, per-frame
//! host-visible vertex/index buffers and the timestamp query ring. Every GPU object that a
//! submitted command buffer may still read is retired by a monotonically increasing frame
//! timeline value ([`FrameTicket`]); nothing here waits on the device.
//!
//! The pass loads the existing contents (`LOAD_OP_LOAD`), draws premultiplied-alpha egui
//! triangles and stores. The target image must be in a colour-attachment layout whose last
//! access was a colour attachment write (the title's own frame). `record` leaves the layout
//! and that access state unchanged, so the caller's existing transition to
//! `PRESENT_SRC_KHR` stays correct.

use std::collections::HashMap;
use std::ffi::c_void;
use std::io::Cursor;

use anyhow::{Context, Result, bail, ensure};
use ash::{Device, Instance, vk};

/// Per-frame identity used to retire GPU objects.
#[derive(Clone, Copy, Debug)]
pub struct FrameTicket {
    /// Monotonic frame counter (any numbering; used to pick a timestamp-query slot).
    pub frame_index: u64,
    /// Timeline value that is signalled when *this* frame's command buffer has finished.
    /// Must increase by at least one per recorded frame.
    pub submit_value: u64,
    /// Highest `submit_value` known to have finished on the GPU. Everything retired with a
    /// value `<= completed_value` may be destroyed or reused.
    pub completed_value: u64,
}

/// The swapchain image the overlay draws over.
#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub image: vk::Image,
    pub view: vk::ImageView,
    pub extent: vk::Extent2D,
    /// Current layout of `image` (normally `COLOR_ATTACHMENT_OPTIMAL`).
    pub layout: vk::ImageLayout,
}

/// How shader output is encoded for the swapchain format.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OutputEncoding {
    /// UNORM target with an sRGB-nonlinear colour space: egui colours as authored.
    Gamma,
    /// Linear target (sRGB-format hardware encode, or scRGB float): `scale` multiplies linear
    /// white (1.0 for sRGB formats, paper-white-nits / 80 for scRGB).
    Linear { scale: f32 },
    /// HDR10: BT.709 -> BT.2020, PQ. `paper_white_nits` is the nit level of UI white.
    Pq { paper_white_nits: f32 },
}

impl OutputEncoding {
    pub fn for_format(
        format: vk::Format,
        color_space: vk::ColorSpaceKHR,
        paper_white_nits: f32,
    ) -> Self {
        if color_space == vk::ColorSpaceKHR::HDR10_ST2084_EXT {
            return Self::Pq { paper_white_nits };
        }
        if color_space == vk::ColorSpaceKHR::EXTENDED_SRGB_LINEAR_EXT
            || format == vk::Format::R16G16B16A16_SFLOAT
        {
            return Self::Linear {
                scale: paper_white_nits / 80.0,
            };
        }
        match format {
            vk::Format::R8G8B8A8_SRGB
            | vk::Format::B8G8R8A8_SRGB
            | vk::Format::A8B8G8R8_SRGB_PACK32 => Self::Linear { scale: 1.0 },
            _ => Self::Gamma,
        }
    }

    fn push(self, extent: vk::Extent2D) -> [u8; 16] {
        let (mode, scale) = match self {
            Self::Gamma => (0u32, 1.0f32),
            Self::Linear { scale } => (1, scale),
            Self::Pq { paper_white_nits } => (2, paper_white_nits),
        };
        let mut out = [0u8; 16];
        out[0..4].copy_from_slice(&(extent.width as f32).to_ne_bytes());
        out[4..8].copy_from_slice(&(extent.height as f32).to_ne_bytes());
        out[8..12].copy_from_slice(&mode.to_ne_bytes());
        out[12..16].copy_from_slice(&scale.to_ne_bytes());
        out
    }
}

/// One overlay vertex: physical-pixel position, uv, premultiplied RGBA8 (red in the low byte).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Vertex {
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    pub color: u32,
}

/// One scissored draw. Indices are local to the call: `vertex_offset` is added by the GPU.
#[derive(Clone, Copy, Debug)]
pub struct DrawCall {
    pub index_offset: u32,
    pub index_count: u32,
    pub vertex_offset: i32,
    /// x, y, width, height in pixels, already clamped to the target.
    pub clip: [u32; 4],
    pub texture_id: u64,
}

/// A whole-texture upload or a partial patch of RGBA8 pixels.
#[derive(Clone, Debug)]
pub struct TextureUpdate {
    pub id: u64,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    pub whole: bool,
}

/// Everything the renderer needs for one frame. Empty = nothing to draw.
#[derive(Default)]
pub struct DrawData {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub calls: Vec<DrawCall>,
    pub texture_updates: Vec<TextureUpdate>,
    pub textures_to_free: Vec<u64>,
}

impl DrawData {
    pub fn is_empty(&self) -> bool {
        self.calls.is_empty() && self.texture_updates.is_empty() && self.textures_to_free.is_empty()
    }
    pub fn clear(&mut self) {
        self.vertices.clear();
        self.indices.clear();
        self.calls.clear();
        self.texture_updates.clear();
        self.textures_to_free.clear();
    }
}

struct HostBuffer {
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    ptr: *mut u8,
    size: u64,
    /// Timeline value of the last submission that reads/writes this buffer.
    last_use: u64,
}

struct Texture {
    image: vk::Image,
    memory: vk::DeviceMemory,
    view: vk::ImageView,
    set: vk::DescriptorSet,
    width: u32,
    height: u32,
}

enum Garbage {
    Buffer(HostBuffer),
    Texture(Texture),
    Pipeline(vk::Pipeline),
}

const MAX_TEXTURES: u32 = 16;
/// Query slots in the GPU-time ring; each slot has a begin and an end timestamp.
const TIMER_SLOTS: usize = 8;
const MAX_POOLED_BUFFERS: usize = 6;

/// GPU frame-time ring built on Vulkan timestamp queries. Results are read on the host without
/// waiting, only after the owning frame's timeline value has completed.
struct GpuTimer {
    pool: vk::QueryPool,
    period_ns: f32,
    mask: u64,
    /// For each slot: the submit_value of the frame that wrote it and whether the end stamp landed.
    slots: [Option<(u64, bool)>; TIMER_SLOTS],
}

pub struct OverlayRenderer {
    device: Device,
    memory: vk::PhysicalDeviceMemoryProperties,
    format: vk::Format,
    encoding: OutputEncoding,
    set_layout: vk::DescriptorSetLayout,
    pipeline_layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    sampler: vk::Sampler,
    descriptor_pool: vk::DescriptorPool,
    textures: HashMap<u64, Texture>,
    frame_buffers: Vec<HostBuffer>,
    staging: Vec<HostBuffer>,
    garbage: Vec<(u64, Garbage)>,
    timer: Option<GpuTimer>,
    last_submit: u64,
    destroyed: bool,
    /// Frame time results (ms) harvested by `collect_gpu_times`.
    gpu_results: Vec<f32>,
}

// Host pointers are only touched on the thread that records; the type is moved into the
// renderer thread once.
unsafe impl Send for OverlayRenderer {}

impl OverlayRenderer {
    /// # Safety
    /// `device` must be a live Vulkan 1.3 device (dynamic rendering and synchronization2
    /// enabled) created from `instance`/`physical_device`; `queue_family` must be the family
    /// the recorded command buffers are submitted on.
    pub unsafe fn new(
        instance: &Instance,
        physical_device: vk::PhysicalDevice,
        device: &Device,
        queue_family: u32,
        format: vk::Format,
        encoding: OutputEncoding,
    ) -> Result<Self> {
        let memory = unsafe { instance.get_physical_device_memory_properties(physical_device) };
        let families =
            unsafe { instance.get_physical_device_queue_family_properties(physical_device) };
        let valid_bits = families
            .get(queue_family as usize)
            .map_or(0, |family| family.timestamp_valid_bits);
        let limits = unsafe { instance.get_physical_device_properties(physical_device) }.limits;

        let mut this = Self {
            device: device.clone(),
            memory,
            format,
            encoding,
            set_layout: vk::DescriptorSetLayout::null(),
            pipeline_layout: vk::PipelineLayout::null(),
            pipeline: vk::Pipeline::null(),
            sampler: vk::Sampler::null(),
            descriptor_pool: vk::DescriptorPool::null(),
            textures: HashMap::new(),
            frame_buffers: Vec::new(),
            staging: Vec::new(),
            garbage: Vec::new(),
            timer: None,
            last_submit: 0,
            destroyed: false,
            gpu_results: Vec::new(),
        };
        let built = unsafe { this.build(valid_bits, limits.timestamp_period) };
        if let Err(error) = built {
            unsafe { this.destroy_now() };
            return Err(error);
        }
        Ok(this)
    }

    unsafe fn build(&mut self, valid_bits: u32, period: f32) -> Result<()> {
        let device = self.device.clone();
        unsafe {
            let binding = [vk::DescriptorSetLayoutBinding::default()
                .binding(0)
                .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::FRAGMENT)];
            self.set_layout = device
                .create_descriptor_set_layout(
                    &vk::DescriptorSetLayoutCreateInfo::default().bindings(&binding),
                    None,
                )
                .context("overlay descriptor set layout")?;
            let layouts = [self.set_layout];
            let push = [vk::PushConstantRange::default()
                .stage_flags(vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT)
                .offset(0)
                .size(16)];
            self.pipeline_layout = device
                .create_pipeline_layout(
                    &vk::PipelineLayoutCreateInfo::default()
                        .set_layouts(&layouts)
                        .push_constant_ranges(&push),
                    None,
                )
                .context("overlay pipeline layout")?;
            self.sampler = device
                .create_sampler(
                    &vk::SamplerCreateInfo::default()
                        .mag_filter(vk::Filter::LINEAR)
                        .min_filter(vk::Filter::LINEAR)
                        .mipmap_mode(vk::SamplerMipmapMode::NEAREST)
                        .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                        .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                        .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE),
                    None,
                )
                .context("overlay sampler")?;
            let sizes = [vk::DescriptorPoolSize::default()
                .ty(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                .descriptor_count(MAX_TEXTURES)];
            self.descriptor_pool = device
                .create_descriptor_pool(
                    &vk::DescriptorPoolCreateInfo::default()
                        .flags(vk::DescriptorPoolCreateFlags::FREE_DESCRIPTOR_SET)
                        .max_sets(MAX_TEXTURES)
                        .pool_sizes(&sizes),
                    None,
                )
                .context("overlay descriptor pool")?;
            self.pipeline = self.create_pipeline(self.format)?;
            if valid_bits != 0 && period > 0.0 {
                let pool = device
                    .create_query_pool(
                        &vk::QueryPoolCreateInfo::default()
                            .query_type(vk::QueryType::TIMESTAMP)
                            .query_count((TIMER_SLOTS * 2) as u32),
                        None,
                    )
                    .context("overlay timestamp query pool")?;
                self.timer = Some(GpuTimer {
                    pool,
                    period_ns: period,
                    mask: if valid_bits >= 64 {
                        u64::MAX
                    } else {
                        (1u64 << valid_bits) - 1
                    },
                    slots: [None; TIMER_SLOTS],
                });
            }
        }
        Ok(())
    }

    unsafe fn create_pipeline(&self, format: vk::Format) -> Result<vk::Pipeline> {
        let device = &self.device;
        let load = |bytes: &'static [u8]| -> Result<vk::ShaderModule> {
            let code = ash::util::read_spv(&mut Cursor::new(bytes)).context("read overlay spv")?;
            unsafe {
                device
                    .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&code), None)
                    .context("create overlay shader module")
            }
        };
        let vert = load(include_bytes!("shader/overlay.vert.spv"))?;
        let frag = match load(include_bytes!("shader/overlay.frag.spv")) {
            Ok(frag) => frag,
            Err(error) => {
                unsafe { device.destroy_shader_module(vert, None) };
                return Err(error);
            }
        };
        let entry = c"main";
        let stages = [
            vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::VERTEX)
                .module(vert)
                .name(entry),
            vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::FRAGMENT)
                .module(frag)
                .name(entry),
        ];
        let bindings = [vk::VertexInputBindingDescription::default()
            .binding(0)
            .stride(std::mem::size_of::<Vertex>() as u32)
            .input_rate(vk::VertexInputRate::VERTEX)];
        let attributes = [
            vk::VertexInputAttributeDescription::default()
                .location(0)
                .binding(0)
                .format(vk::Format::R32G32_SFLOAT)
                .offset(0),
            vk::VertexInputAttributeDescription::default()
                .location(1)
                .binding(0)
                .format(vk::Format::R32G32_SFLOAT)
                .offset(8),
            vk::VertexInputAttributeDescription::default()
                .location(2)
                .binding(0)
                .format(vk::Format::R8G8B8A8_UNORM)
                .offset(16),
        ];
        let vertex_input = vk::PipelineVertexInputStateCreateInfo::default()
            .vertex_binding_descriptions(&bindings)
            .vertex_attribute_descriptions(&attributes);
        let assembly = vk::PipelineInputAssemblyStateCreateInfo::default()
            .topology(vk::PrimitiveTopology::TRIANGLE_LIST);
        let viewport = vk::PipelineViewportStateCreateInfo::default()
            .viewport_count(1)
            .scissor_count(1);
        let raster = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .cull_mode(vk::CullModeFlags::NONE)
            .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
            .line_width(1.0);
        let multisample = vk::PipelineMultisampleStateCreateInfo::default()
            .rasterization_samples(vk::SampleCountFlags::TYPE_1);
        // Premultiplied alpha, matching egui's tessellation.
        let blend_attachment = [vk::PipelineColorBlendAttachmentState::default()
            .blend_enable(true)
            .src_color_blend_factor(vk::BlendFactor::ONE)
            .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
            .color_blend_op(vk::BlendOp::ADD)
            .src_alpha_blend_factor(vk::BlendFactor::ONE)
            .dst_alpha_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
            .alpha_blend_op(vk::BlendOp::ADD)
            .color_write_mask(vk::ColorComponentFlags::RGBA)];
        let blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(&blend_attachment);
        let dynamic_states = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
        let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dynamic_states);
        let formats = [format];
        let mut rendering =
            vk::PipelineRenderingCreateInfo::default().color_attachment_formats(&formats);
        let info = vk::GraphicsPipelineCreateInfo::default()
            .stages(&stages)
            .vertex_input_state(&vertex_input)
            .input_assembly_state(&assembly)
            .viewport_state(&viewport)
            .rasterization_state(&raster)
            .multisample_state(&multisample)
            .color_blend_state(&blend)
            .dynamic_state(&dynamic)
            .layout(self.pipeline_layout)
            .render_pass(vk::RenderPass::null())
            .push_next(&mut rendering);
        let result =
            unsafe { device.create_graphics_pipelines(vk::PipelineCache::null(), &[info], None) };
        unsafe {
            device.destroy_shader_module(vert, None);
            device.destroy_shader_module(frag, None);
        }
        match result {
            Ok(pipelines) => Ok(pipelines[0]),
            Err((_, error)) => Err(error).context("create overlay graphics pipeline"),
        }
    }

    /// Whether GPU timestamps can be used on the recording queue.
    pub fn gpu_timing_supported(&self) -> bool {
        self.timer.is_some()
    }

    /// Output surface changed (swapchain recreated with a new format / colour space).
    ///
    /// # Safety
    /// Same device as `new`.
    pub unsafe fn set_output(
        &mut self,
        format: vk::Format,
        encoding: OutputEncoding,
    ) -> Result<()> {
        self.encoding = encoding;
        if format != self.format {
            let pipeline = unsafe { self.create_pipeline(format)? };
            let old = std::mem::replace(&mut self.pipeline, pipeline);
            self.format = format;
            self.garbage
                .push((self.last_submit, Garbage::Pipeline(old)));
        }
        Ok(())
    }

    pub fn encoding(&self) -> OutputEncoding {
        self.encoding
    }

    fn find_memory(&self, bits: u32, flags: vk::MemoryPropertyFlags) -> Option<u32> {
        (0..self.memory.memory_type_count).find(|&i| {
            bits & (1 << i) != 0
                && self.memory.memory_types[i as usize]
                    .property_flags
                    .contains(flags)
        })
    }

    unsafe fn new_host_buffer(&self, size: u64, usage: vk::BufferUsageFlags) -> Result<HostBuffer> {
        let device = &self.device;
        unsafe {
            let buffer = device
                .create_buffer(
                    &vk::BufferCreateInfo::default()
                        .size(size)
                        .usage(usage)
                        .sharing_mode(vk::SharingMode::EXCLUSIVE),
                    None,
                )
                .context("overlay buffer")?;
            let requirements = device.get_buffer_memory_requirements(buffer);
            let Some(index) = self.find_memory(
                requirements.memory_type_bits,
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            ) else {
                device.destroy_buffer(buffer, None);
                bail!("no host-visible coherent memory type for overlay buffers");
            };
            let memory = match device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(requirements.size)
                    .memory_type_index(index),
                None,
            ) {
                Ok(memory) => memory,
                Err(error) => {
                    device.destroy_buffer(buffer, None);
                    return Err(error).context("overlay buffer memory");
                }
            };
            let mapped = device.bind_buffer_memory(buffer, memory, 0).and_then(|()| {
                device.map_memory(memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty())
            });
            match mapped {
                Ok(ptr) => Ok(HostBuffer {
                    buffer,
                    memory,
                    ptr: ptr.cast::<u8>(),
                    size,
                    last_use: 0,
                }),
                Err(error) => {
                    device.free_memory(memory, None);
                    device.destroy_buffer(buffer, None);
                    Err(error).context("map overlay buffer")
                }
            }
        }
    }

    unsafe fn destroy_host_buffer(&self, buffer: HostBuffer) {
        unsafe {
            self.device.unmap_memory(buffer.memory);
            self.device.destroy_buffer(buffer.buffer, None);
            self.device.free_memory(buffer.memory, None);
        }
    }

    /// Pick a free pooled buffer (retired by the timeline) of at least `size` bytes, growing or
    /// adding as needed. Returns an index into `pool_of(staging)`.
    unsafe fn acquire(
        &mut self,
        staging: bool,
        size: u64,
        completed: u64,
        usage: vk::BufferUsageFlags,
    ) -> Result<usize> {
        let size = size.max(4096).next_power_of_two();
        let pool = if staging {
            &mut self.staging
        } else {
            &mut self.frame_buffers
        };
        if let Some(index) = pool
            .iter()
            .position(|b| b.last_use <= completed && b.size >= size)
        {
            return Ok(index);
        }
        let fresh = unsafe { self.new_host_buffer(size, usage)? };
        let pool = if staging {
            &mut self.staging
        } else {
            &mut self.frame_buffers
        };
        // Replace a free-but-too-small buffer rather than growing the pool without bound.
        if pool.len() >= MAX_POOLED_BUFFERS {
            if let Some(small) = pool.iter().position(|b| b.last_use <= completed) {
                let old = std::mem::replace(&mut pool[small], fresh);
                unsafe { self.destroy_host_buffer(old) };
                return Ok(small);
            }
        }
        pool.push(fresh);
        Ok(pool.len() - 1)
    }

    unsafe fn collect_garbage(&mut self, completed: u64) {
        let mut index = 0;
        while index < self.garbage.len() {
            if self.garbage[index].0 <= completed {
                let (_, item) = self.garbage.swap_remove(index);
                unsafe { self.destroy_garbage(item) };
            } else {
                index += 1;
            }
        }
    }

    unsafe fn destroy_garbage(&self, item: Garbage) {
        unsafe {
            match item {
                Garbage::Buffer(buffer) => self.destroy_host_buffer(buffer),
                Garbage::Texture(texture) => self.destroy_texture(&texture),
                Garbage::Pipeline(pipeline) => self.device.destroy_pipeline(pipeline, None),
            }
        }
    }

    unsafe fn destroy_texture(&self, texture: &Texture) {
        unsafe {
            if texture.set != vk::DescriptorSet::null() {
                let _ = self
                    .device
                    .free_descriptor_sets(self.descriptor_pool, &[texture.set]);
            }
            self.device.destroy_image_view(texture.view, None);
            self.device.destroy_image(texture.image, None);
            self.device.free_memory(texture.memory, None);
        }
    }

    unsafe fn create_texture(&self, width: u32, height: u32) -> Result<Texture> {
        let device = &self.device;
        unsafe {
            let image = device
                .create_image(
                    &vk::ImageCreateInfo::default()
                        .image_type(vk::ImageType::TYPE_2D)
                        .format(vk::Format::R8G8B8A8_UNORM)
                        .extent(vk::Extent3D {
                            width,
                            height,
                            depth: 1,
                        })
                        .mip_levels(1)
                        .array_layers(1)
                        .samples(vk::SampleCountFlags::TYPE_1)
                        .tiling(vk::ImageTiling::OPTIMAL)
                        .usage(vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST)
                        .initial_layout(vk::ImageLayout::UNDEFINED),
                    None,
                )
                .context("overlay texture image")?;
            let requirements = device.get_image_memory_requirements(image);
            let Some(index) = self.find_memory(
                requirements.memory_type_bits,
                vk::MemoryPropertyFlags::DEVICE_LOCAL,
            ) else {
                device.destroy_image(image, None);
                bail!("no device-local memory type for overlay texture");
            };
            let memory = device
                .allocate_memory(
                    &vk::MemoryAllocateInfo::default()
                        .allocation_size(requirements.size)
                        .memory_type_index(index),
                    None,
                )
                .inspect_err(|_| device.destroy_image(image, None))
                .context("overlay texture memory")?;
            let built = (|| -> Result<(vk::ImageView, vk::DescriptorSet)> {
                device.bind_image_memory(image, memory, 0)?;
                let view = device.create_image_view(
                    &vk::ImageViewCreateInfo::default()
                        .image(image)
                        .view_type(vk::ImageViewType::TYPE_2D)
                        .format(vk::Format::R8G8B8A8_UNORM)
                        .subresource_range(color_range()),
                    None,
                )?;
                let layouts = [self.set_layout];
                let set = match device.allocate_descriptor_sets(
                    &vk::DescriptorSetAllocateInfo::default()
                        .descriptor_pool(self.descriptor_pool)
                        .set_layouts(&layouts),
                ) {
                    Ok(sets) => sets[0],
                    Err(error) => {
                        device.destroy_image_view(view, None);
                        return Err(error.into());
                    }
                };
                let info = [vk::DescriptorImageInfo::default()
                    .sampler(self.sampler)
                    .image_view(view)
                    .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];
                device.update_descriptor_sets(
                    &[vk::WriteDescriptorSet::default()
                        .dst_set(set)
                        .dst_binding(0)
                        .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                        .image_info(&info)],
                    &[],
                );
                Ok((view, set))
            })();
            match built {
                Ok((view, set)) => Ok(Texture {
                    image,
                    memory,
                    view,
                    set,
                    width,
                    height,
                }),
                Err(error) => {
                    device.destroy_image(image, None);
                    device.free_memory(memory, None);
                    Err(error).context("overlay texture view/descriptor")
                }
            }
        }
    }

    /// Stage and record texture creations and patches. Outside any rendering scope.
    unsafe fn record_texture_updates(
        &mut self,
        cmd: vk::CommandBuffer,
        updates: &[TextureUpdate],
        ticket: &FrameTicket,
    ) -> Result<()> {
        for update in updates {
            ensure!(
                update.pixels.len() == update.width as usize * update.height as usize * 4
                    && update.width != 0
                    && update.height != 0,
                "overlay texture update has inconsistent pixel data"
            );
            // Whole upload: (re)create when absent or resized, otherwise overwrite in place.
            let mut old_layout = vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL;
            let needs_new = match self.textures.get(&update.id) {
                None => true,
                Some(t) => update.whole && (t.width != update.width || t.height != update.height),
            };
            if needs_new {
                ensure!(update.whole, "overlay patch for an unknown texture");
                let fresh = unsafe { self.create_texture(update.width, update.height)? };
                if let Some(old) = self.textures.insert(update.id, fresh) {
                    self.garbage
                        .push((ticket.submit_value, Garbage::Texture(old)));
                }
                old_layout = vk::ImageLayout::UNDEFINED;
            }
            let image = self.textures[&update.id].image;
            let index = unsafe {
                self.acquire(
                    true,
                    update.pixels.len() as u64,
                    ticket.completed_value,
                    vk::BufferUsageFlags::TRANSFER_SRC,
                )?
            };
            let staging = &mut self.staging[index];
            staging.last_use = ticket.submit_value;
            unsafe {
                std::ptr::copy_nonoverlapping(
                    update.pixels.as_ptr(),
                    staging.ptr,
                    update.pixels.len(),
                );
            }
            let buffer = staging.buffer;
            let (src_stage, src_access) = if old_layout == vk::ImageLayout::UNDEFINED {
                (vk::PipelineStageFlags2::NONE, vk::AccessFlags2::NONE)
            } else {
                (
                    vk::PipelineStageFlags2::FRAGMENT_SHADER,
                    vk::AccessFlags2::SHADER_SAMPLED_READ,
                )
            };
            let to_dst = image_barrier(
                image,
                src_stage,
                src_access,
                vk::PipelineStageFlags2::COPY,
                vk::AccessFlags2::TRANSFER_WRITE,
                old_layout,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            );
            let to_read = image_barrier(
                image,
                vk::PipelineStageFlags2::COPY,
                vk::AccessFlags2::TRANSFER_WRITE,
                vk::PipelineStageFlags2::FRAGMENT_SHADER,
                vk::AccessFlags2::SHADER_SAMPLED_READ,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
            );
            unsafe {
                self.device.cmd_pipeline_barrier2(
                    cmd,
                    &vk::DependencyInfo::default().image_memory_barriers(&[to_dst]),
                );
                self.device.cmd_copy_buffer_to_image(
                    cmd,
                    buffer,
                    image,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    &[vk::BufferImageCopy::default()
                        .image_subresource(vk::ImageSubresourceLayers {
                            aspect_mask: vk::ImageAspectFlags::COLOR,
                            mip_level: 0,
                            base_array_layer: 0,
                            layer_count: 1,
                        })
                        .image_offset(vk::Offset3D {
                            x: update.x as i32,
                            y: update.y as i32,
                            z: 0,
                        })
                        .image_extent(vk::Extent3D {
                            width: update.width,
                            height: update.height,
                            depth: 1,
                        })],
                );
                self.device.cmd_pipeline_barrier2(
                    cmd,
                    &vk::DependencyInfo::default().image_memory_barriers(&[to_read]),
                );
            }
        }
        Ok(())
    }

    /// Start a GPU-time measurement for this frame. Call right after the command buffer begins
    /// (before the title's work) and only while GPU timing is wanted: when the overlay is idle
    /// the host must not call this, and then no timestamp is recorded or read.
    ///
    /// # Safety
    /// `cmd` must be in the recording state on the queue family given to `new`, outside any
    /// rendering scope.
    pub unsafe fn record_gpu_timer_begin(&mut self, cmd: vk::CommandBuffer, ticket: &FrameTicket) {
        unsafe { self.harvest_gpu_times(ticket.completed_value) };
        let Some(timer) = self.timer.as_mut() else {
            return;
        };
        let slot = (ticket.frame_index % TIMER_SLOTS as u64) as usize;
        if timer.slots[slot].is_some() {
            return; // ring wrapped over an unfinished frame: skip this frame's measurement
        }
        timer.slots[slot] = Some((ticket.submit_value, false));
        unsafe {
            self.device
                .cmd_reset_query_pool(cmd, timer.pool, (slot * 2) as u32, 2);
            self.device.cmd_write_timestamp2(
                cmd,
                vk::PipelineStageFlags2::ALL_COMMANDS,
                timer.pool,
                (slot * 2) as u32,
            );
        }
    }

    /// Read finished frames' timestamps (non-blocking `vkGetQueryPoolResults`, no waits).
    unsafe fn harvest_gpu_times(&mut self, completed: u64) {
        let Some(timer) = self.timer.as_mut() else {
            return;
        };
        for slot in 0..TIMER_SLOTS {
            let Some((value, ended)) = timer.slots[slot] else {
                continue;
            };
            if value > completed {
                continue;
            }
            timer.slots[slot] = None;
            if !ended {
                continue;
            }
            let mut data = [[0u64; 2]; 2];
            let read = unsafe {
                self.device.get_query_pool_results(
                    timer.pool,
                    (slot * 2) as u32,
                    &mut data,
                    vk::QueryResultFlags::TYPE_64 | vk::QueryResultFlags::WITH_AVAILABILITY,
                )
            };
            if read.is_ok() && data[0][1] != 0 && data[1][1] != 0 {
                let ticks = data[1][0].wrapping_sub(data[0][0]) & timer.mask;
                self.gpu_results
                    .push((ticks as f64 * f64::from(timer.period_ns) / 1.0e6) as f32);
            }
        }
    }

    /// Drain the GPU frame times (milliseconds) harvested so far.
    pub fn take_gpu_times(&mut self) -> Vec<f32> {
        std::mem::take(&mut self.gpu_results)
    }

    /// Record the overlay pass (and any pending texture uploads) into `cmd`.
    ///
    /// `draw` may be empty; the call then only closes a started GPU timer. With nothing to draw
    /// and no timer running it records nothing.
    ///
    /// # Safety
    /// `cmd` must be recording on the queue family given to `new`, outside any rendering
    /// scope. `target.image` must be in `target.layout` (a colour-attachment layout) and the
    /// latest access to it must be a colour attachment write, as at the end of the title frame.
    /// Retire values must follow [`FrameTicket`].
    pub unsafe fn record(
        &mut self,
        cmd: vk::CommandBuffer,
        target: &Target,
        draw: &DrawData,
        ticket: &FrameTicket,
    ) -> Result<()> {
        ensure!(!self.destroyed, "overlay renderer already destroyed");
        self.last_submit = self.last_submit.max(ticket.submit_value);
        unsafe { self.collect_garbage(ticket.completed_value) };

        if !draw.is_empty() {
            unsafe { self.record_texture_updates(cmd, &draw.texture_updates, ticket)? };
            for id in &draw.textures_to_free {
                if let Some(texture) = self.textures.remove(id) {
                    self.garbage
                        .push((ticket.submit_value, Garbage::Texture(texture)));
                }
            }
            if !draw.calls.is_empty() && target.extent.width != 0 && target.extent.height != 0 {
                unsafe { self.record_pass(cmd, target, draw, ticket)? };
            }
        }
        self.record_gpu_timer_end(cmd, ticket);
        Ok(())
    }

    fn record_gpu_timer_end(&mut self, cmd: vk::CommandBuffer, ticket: &FrameTicket) {
        let Some(timer) = self.timer.as_mut() else {
            return;
        };
        let slot = (ticket.frame_index % TIMER_SLOTS as u64) as usize;
        if let Some((value, ended)) = &mut timer.slots[slot] {
            if *value == ticket.submit_value && !*ended {
                *ended = true;
                unsafe {
                    self.device.cmd_write_timestamp2(
                        cmd,
                        vk::PipelineStageFlags2::ALL_COMMANDS,
                        timer.pool,
                        (slot * 2 + 1) as u32,
                    );
                }
            }
        }
    }

    unsafe fn record_pass(
        &mut self,
        cmd: vk::CommandBuffer,
        target: &Target,
        draw: &DrawData,
        ticket: &FrameTicket,
    ) -> Result<()> {
        let vertex_bytes = std::mem::size_of_val(draw.vertices.as_slice()) as u64;
        let index_bytes = std::mem::size_of_val(draw.indices.as_slice()) as u64;
        let index_start = vertex_bytes.next_multiple_of(4);
        let total = index_start + index_bytes;
        let slot = unsafe {
            self.acquire(
                false,
                total,
                ticket.completed_value,
                vk::BufferUsageFlags::VERTEX_BUFFER | vk::BufferUsageFlags::INDEX_BUFFER,
            )?
        };
        let buffer = &mut self.frame_buffers[slot];
        buffer.last_use = ticket.submit_value;
        unsafe {
            std::ptr::copy_nonoverlapping(
                draw.vertices.as_ptr().cast::<u8>(),
                buffer.ptr,
                vertex_bytes as usize,
            );
            std::ptr::copy_nonoverlapping(
                draw.indices.as_ptr().cast::<u8>(),
                buffer.ptr.add(index_start as usize),
                index_bytes as usize,
            );
        }
        let vk_buffer = buffer.buffer;
        let device = &self.device;
        let write = vk::AccessFlags2::COLOR_ATTACHMENT_WRITE;
        let stage = vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT;
        // Order our blends after the title's last attachment store; layout unchanged.
        let barrier = vk::ImageMemoryBarrier2::default()
            .src_stage_mask(stage)
            .src_access_mask(write)
            .dst_stage_mask(stage)
            .dst_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_READ | write)
            .old_layout(target.layout)
            .new_layout(target.layout)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(target.image)
            .subresource_range(color_range());
        let area = vk::Rect2D {
            offset: vk::Offset2D::default(),
            extent: target.extent,
        };
        let attachment = [vk::RenderingAttachmentInfo::default()
            .image_view(target.view)
            .image_layout(target.layout)
            .load_op(vk::AttachmentLoadOp::LOAD)
            .store_op(vk::AttachmentStoreOp::STORE)];
        unsafe {
            device.cmd_pipeline_barrier2(
                cmd,
                &vk::DependencyInfo::default().image_memory_barriers(&[barrier]),
            );
            device.cmd_begin_rendering(
                cmd,
                &vk::RenderingInfo::default()
                    .render_area(area)
                    .layer_count(1)
                    .color_attachments(&attachment),
            );
            device.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, self.pipeline);
            device.cmd_set_viewport(
                cmd,
                0,
                &[vk::Viewport {
                    x: 0.0,
                    y: 0.0,
                    width: target.extent.width as f32,
                    height: target.extent.height as f32,
                    min_depth: 0.0,
                    max_depth: 1.0,
                }],
            );
            device.cmd_push_constants(
                cmd,
                self.pipeline_layout,
                vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT,
                0,
                &self.encoding.push(target.extent),
            );
            device.cmd_bind_vertex_buffers(cmd, 0, &[vk_buffer], &[0]);
            device.cmd_bind_index_buffer(cmd, vk_buffer, index_start, vk::IndexType::UINT32);
            let mut bound = None;
            for call in &draw.calls {
                let Some(texture) = self.textures.get(&call.texture_id) else {
                    continue;
                };
                let [x, y, w, h] = call.clip;
                if x >= target.extent.width || y >= target.extent.height || w == 0 || h == 0 {
                    continue;
                }
                device.cmd_set_scissor(
                    cmd,
                    0,
                    &[vk::Rect2D {
                        offset: vk::Offset2D {
                            x: x as i32,
                            y: y as i32,
                        },
                        extent: vk::Extent2D {
                            width: w.min(target.extent.width - x),
                            height: h.min(target.extent.height - y),
                        },
                    }],
                );
                if bound != Some(call.texture_id) {
                    device.cmd_bind_descriptor_sets(
                        cmd,
                        vk::PipelineBindPoint::GRAPHICS,
                        self.pipeline_layout,
                        0,
                        &[texture.set],
                        &[],
                    );
                    bound = Some(call.texture_id);
                }
                device.cmd_draw_indexed(
                    cmd,
                    call.index_count,
                    1,
                    call.index_offset,
                    call.vertex_offset,
                    0,
                );
            }
            device.cmd_end_rendering(cmd);
        }
        Ok(())
    }

    /// Destroy every GPU object. The caller guarantees no submitted command buffer that used
    /// this renderer is still executing (e.g. after `device_wait_idle` or a final fence wait).
    ///
    /// # Safety
    /// See above. The device must still be alive.
    pub unsafe fn destroy(&mut self) {
        unsafe { self.destroy_now() };
    }

    unsafe fn destroy_now(&mut self) {
        if self.destroyed {
            return;
        }
        self.destroyed = true;
        unsafe {
            for (_, item) in std::mem::take(&mut self.garbage) {
                self.destroy_garbage(item);
            }
            for (_, texture) in std::mem::take(&mut self.textures) {
                self.destroy_texture(&texture);
            }
            for buffer in std::mem::take(&mut self.frame_buffers) {
                self.destroy_host_buffer(buffer);
            }
            for buffer in std::mem::take(&mut self.staging) {
                self.destroy_host_buffer(buffer);
            }
            if let Some(timer) = self.timer.take() {
                self.device.destroy_query_pool(timer.pool, None);
            }
            let device = &self.device;
            if self.pipeline != vk::Pipeline::null() {
                device.destroy_pipeline(self.pipeline, None);
            }
            if self.descriptor_pool != vk::DescriptorPool::null() {
                device.destroy_descriptor_pool(self.descriptor_pool, None);
            }
            if self.sampler != vk::Sampler::null() {
                device.destroy_sampler(self.sampler, None);
            }
            if self.pipeline_layout != vk::PipelineLayout::null() {
                device.destroy_pipeline_layout(self.pipeline_layout, None);
            }
            if self.set_layout != vk::DescriptorSetLayout::null() {
                device.destroy_descriptor_set_layout(self.set_layout, None);
            }
        }
    }
}

fn color_range() -> vk::ImageSubresourceRange {
    vk::ImageSubresourceRange {
        aspect_mask: vk::ImageAspectFlags::COLOR,
        base_mip_level: 0,
        level_count: 1,
        base_array_layer: 0,
        layer_count: 1,
    }
}

fn image_barrier<'a>(
    image: vk::Image,
    src_stage: vk::PipelineStageFlags2,
    src_access: vk::AccessFlags2,
    dst_stage: vk::PipelineStageFlags2,
    dst_access: vk::AccessFlags2,
    old: vk::ImageLayout,
    new: vk::ImageLayout,
) -> vk::ImageMemoryBarrier2<'a> {
    vk::ImageMemoryBarrier2::default()
        .src_stage_mask(src_stage)
        .src_access_mask(src_access)
        .dst_stage_mask(dst_stage)
        .dst_access_mask(dst_access)
        .old_layout(old)
        .new_layout(new)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .image(image)
        .subresource_range(color_range())
}

#[allow(dead_code)]
fn _assert_ptr(_: *mut c_void) {}
