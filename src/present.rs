use crate::gpu::{Buffer, GpuContext};
use anyhow::{Context, Result, ensure};
use ash::{khr, vk};
use std::io::Cursor;

/// A single-frame presenter for the host thread that owns the graphics/present queue.
pub struct Presenter<'a> {
    gpu: &'a GpuContext,
    chain: Option<Swapchain<'a>>,
    requested: Option<vk::Extent2D>,
    pool: vk::CommandPool,
    cmd: vk::CommandBuffer,
    fence: vk::Fence,
    fence_pending: bool,
}

impl<'a> Presenter<'a> {
    pub fn new(gpu: &'a GpuContext) -> Result<Self> {
        let d = &gpu.device;
        let pool_info = vk::CommandPoolCreateInfo::default()
            .queue_family_index(gpu.family)
            .flags(vk::CommandPoolCreateFlags::TRANSIENT);
        let mut presenter = Self {
            gpu,
            chain: None,
            requested: None,
            pool: unsafe { d.create_command_pool(&pool_info, None) }?,
            cmd: vk::CommandBuffer::null(),
            fence: vk::Fence::null(),
            fence_pending: false,
        };
        let alloc = vk::CommandBufferAllocateInfo::default()
            .command_pool(presenter.pool)
            .level(vk::CommandBufferLevel::PRIMARY)
            .command_buffer_count(1);
        unsafe {
            presenter.cmd = d.allocate_command_buffers(&alloc)?[0];
            presenter.fence = d.create_fence(&vk::FenceCreateInfo::default(), None)?;
        }
        Ok(presenter)
    }

    fn wait_and_reset(&mut self) -> Result<()> {
        if self.fence_pending {
            unsafe {
                self.gpu
                    .device
                    .wait_for_fences(&[self.fence], true, u64::MAX)?;
                self.gpu.device.reset_fences(&[self.fence])?;
            }
            self.fence_pending = false;
        }
        Ok(())
    }

    /// Returns true if the presentation request succeeded. The size is in drawable pixels.
    pub fn draw(&mut self, width: u32, height: u32, color: [f32; 4]) -> Result<bool> {
        self.draw_frame(width, height, color, false)
    }

    /// Records the original diagnostic triangle in addition to the clear.
    pub fn draw_capture_fixture(
        &mut self,
        width: u32,
        height: u32,
        color: [f32; 4],
    ) -> Result<bool> {
        self.draw_frame(width, height, color, true)
    }

    fn draw_frame(
        &mut self,
        width: u32,
        height: u32,
        color: [f32; 4],
        capture_fixture: bool,
    ) -> Result<bool> {
        if width == 0 || height == 0 {
            self.requested = None;
            return Ok(false);
        }
        self.wait_and_reset()?;
        let requested = vk::Extent2D { width, height };
        if self.requested != Some(requested) {
            self.requested = None;
            // All frame submissions have finished. Drain any queued presents before retirement.
            if self.chain.is_some() {
                unsafe { self.gpu.device.queue_wait_idle(self.gpu.queue)? };
            }
            let old = self.chain.take();
            let old_handle = old.as_ref().map_or(vk::SwapchainKHR::null(), |c| c.handle);
            self.chain = match Swapchain::create(self.gpu, requested, old_handle) {
                Err(e) if e.downcast_ref() == Some(&vk::Result::ERROR_OUT_OF_DATE_KHR) => None,
                result => result?,
            };
            if self.chain.is_none() {
                return Ok(false);
            }
            self.requested = Some(requested);
        }

        let chain = self.chain.as_mut().unwrap();
        if capture_fixture && chain.fixture.is_none() {
            chain.fixture = Some(
                CaptureFixture::create(self.gpu, chain.pass, chain.extent)
                    .context("create capture fixture")?,
            );
        }
        let (index, acquire_suboptimal) = unsafe {
            // A finite timeout lets the SDL event loop run even if the compositor stalls.
            match chain.loader.acquire_next_image(
                chain.handle,
                16_000_000,
                vk::Semaphore::null(),
                self.fence,
            ) {
                Ok(image) => image,
                Err(vk::Result::TIMEOUT | vk::Result::NOT_READY) => return Ok(false),
                Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => {
                    self.requested = None;
                    return Ok(false);
                }
                Err(e) => return Err(e).context("acquire swapchain image"),
            }
        };
        self.fence_pending = true;
        // A failure from here on can leave an acquired image unpresented. Retire that chain on retry.
        self.requested = None;
        self.wait_and_reset()?;
        let chain = self.chain.as_ref().unwrap();
        let d = &self.gpu.device;
        unsafe {
            d.reset_command_pool(self.pool, vk::CommandPoolResetFlags::empty())?;
            d.begin_command_buffer(
                self.cmd,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )?;
            let clear = [vk::ClearValue {
                color: vk::ClearColorValue { float32: color },
            }];
            let pass = vk::RenderPassBeginInfo::default()
                .render_pass(chain.pass)
                .framebuffer(chain.framebuffers[index as usize])
                .render_area(vk::Rect2D {
                    offset: vk::Offset2D::default(),
                    extent: chain.extent,
                })
                .clear_values(&clear);
            d.cmd_begin_render_pass(self.cmd, &pass, vk::SubpassContents::INLINE);
            if capture_fixture {
                chain.fixture.as_ref().unwrap().record(self.cmd);
            }
            d.cmd_end_render_pass(self.cmd);
            d.end_command_buffer(self.cmd)?;
            let commands = [self.cmd];
            let submit = vk::SubmitInfo::default().command_buffers(&commands);
            d.queue_submit(self.gpu.queue, &[submit], self.fence)?;
        }
        self.fence_pending = true;
        // Finish the final layout transition before presenting. This serialized frame path
        // needs no binary semaphore whose lifetime would extend into the presentation engine.
        self.wait_and_reset()?;
        let chain = self.chain.as_ref().unwrap();
        let handles = [chain.handle];
        let indices = [index];
        let present = vk::PresentInfoKHR::default()
            .swapchains(&handles)
            .image_indices(&indices);
        match unsafe { chain.loader.queue_present(self.gpu.queue, &present) } {
            Ok(suboptimal) => {
                if !suboptimal && !acquire_suboptimal {
                    self.requested = Some(requested);
                }
                Ok(true)
            }
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => Ok(false),
            Err(e) => Err(e).context("present swapchain image"),
        }
    }
}

impl Drop for Presenter<'_> {
    fn drop(&mut self) {
        unsafe {
            if self.fence_pending {
                let _ = self
                    .gpu
                    .device
                    .wait_for_fences(&[self.fence], true, u64::MAX);
            }
            if self.chain.is_some() {
                let _ = self.gpu.device.queue_wait_idle(self.gpu.queue);
            }
            self.gpu.device.destroy_command_pool(self.pool, None);
            self.gpu.device.destroy_fence(self.fence, None);
        }
    }
}

struct Swapchain<'a> {
    device: &'a ash::Device,
    loader: khr::swapchain::Device,
    handle: vk::SwapchainKHR,
    extent: vk::Extent2D,
    pass: vk::RenderPass,
    views: Vec<vk::ImageView>,
    framebuffers: Vec<vk::Framebuffer>,
    fixture: Option<CaptureFixture<'a>>,
}

impl<'a> Swapchain<'a> {
    fn create(
        gpu: &'a GpuContext,
        requested: vk::Extent2D,
        old: vk::SwapchainKHR,
    ) -> Result<Option<Self>> {
        let (surface_loader, surface) = gpu.surface();
        let caps = unsafe {
            surface_loader.get_physical_device_surface_capabilities(gpu.physical, surface)?
        };
        let extent = if caps.current_extent.width == u32::MAX {
            vk::Extent2D {
                width: requested
                    .width
                    .clamp(caps.min_image_extent.width, caps.max_image_extent.width),
                height: requested
                    .height
                    .clamp(caps.min_image_extent.height, caps.max_image_extent.height),
            }
        } else {
            caps.current_extent
        };
        if extent.width == 0 || extent.height == 0 {
            return Ok(None);
        }
        let formats =
            unsafe { surface_loader.get_physical_device_surface_formats(gpu.physical, surface)? };
        let mut format = *formats
            .iter()
            .find(|f| {
                f.format == vk::Format::B8G8R8A8_SRGB
                    && f.color_space == vk::ColorSpaceKHR::SRGB_NONLINEAR
            })
            .or_else(|| formats.first())
            .context("surface exposes no formats")?;
        if format.format == vk::Format::UNDEFINED {
            format.format = vk::Format::B8G8R8A8_SRGB;
        }
        let alpha = [
            vk::CompositeAlphaFlagsKHR::OPAQUE,
            vk::CompositeAlphaFlagsKHR::PRE_MULTIPLIED,
            vk::CompositeAlphaFlagsKHR::POST_MULTIPLIED,
            vk::CompositeAlphaFlagsKHR::INHERIT,
        ]
        .into_iter()
        .find(|a| caps.supported_composite_alpha.contains(*a))
        .context("surface exposes no composite alpha mode")?;
        let mut count = caps.min_image_count.saturating_add(1);
        if caps.max_image_count != 0 {
            count = count.min(caps.max_image_count);
        }
        let create = vk::SwapchainCreateInfoKHR::default()
            .surface(surface)
            .min_image_count(count)
            .image_extent(extent)
            .image_array_layers(1)
            .image_format(format.format)
            .image_color_space(format.color_space)
            .image_usage(vk::ImageUsageFlags::COLOR_ATTACHMENT)
            .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
            .pre_transform(caps.current_transform)
            .composite_alpha(alpha)
            .present_mode(vk::PresentModeKHR::FIFO)
            .clipped(true)
            .old_swapchain(old);
        let d = &gpu.device;
        let loader = khr::swapchain::Device::new(&gpu.instance, d);
        let handle = unsafe { loader.create_swapchain(&create, None) }?;
        let mut chain = Self {
            device: d,
            loader,
            handle,
            extent,
            pass: vk::RenderPass::null(),
            views: Vec::new(),
            framebuffers: Vec::new(),
            fixture: None,
        };

        let attachments = [vk::AttachmentDescription::default()
            .format(format.format)
            .samples(vk::SampleCountFlags::TYPE_1)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .store_op(vk::AttachmentStoreOp::STORE)
            .stencil_load_op(vk::AttachmentLoadOp::DONT_CARE)
            .stencil_store_op(vk::AttachmentStoreOp::DONT_CARE)
            .initial_layout(vk::ImageLayout::UNDEFINED)
            .final_layout(vk::ImageLayout::PRESENT_SRC_KHR)];
        let colors = [vk::AttachmentReference::default()
            .attachment(0)
            .layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)];
        let subpasses = [vk::SubpassDescription::default()
            .pipeline_bind_point(vk::PipelineBindPoint::GRAPHICS)
            .color_attachments(&colors)];
        let pass = vk::RenderPassCreateInfo::default()
            .attachments(&attachments)
            .subpasses(&subpasses);
        let range = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(1)
            .layer_count(1);
        unsafe {
            chain.pass = d.create_render_pass(&pass, None)?;
            let images = chain.loader.get_swapchain_images(handle)?;
            ensure!(!images.is_empty(), "swapchain has no images");
            for image in images {
                let view_info = vk::ImageViewCreateInfo::default()
                    .image(image)
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(format.format)
                    .subresource_range(range);
                let view = d.create_image_view(&view_info, None)?;
                chain.views.push(view);
                let views = [view];
                let fb_info = vk::FramebufferCreateInfo::default()
                    .render_pass(chain.pass)
                    .attachments(&views)
                    .width(extent.width)
                    .height(extent.height)
                    .layers(1);
                chain
                    .framebuffers
                    .push(d.create_framebuffer(&fb_info, None)?);
            }
        }
        Ok(Some(chain))
    }
}

impl Drop for Swapchain<'_> {
    fn drop(&mut self) {
        drop(self.fixture.take());
        unsafe {
            for &fb in &self.framebuffers {
                self.device.destroy_framebuffer(fb, None);
            }
            for &view in &self.views {
                self.device.destroy_image_view(view, None);
            }
            self.device.destroy_render_pass(self.pass, None);
            self.loader.destroy_swapchain(self.handle, None);
        }
    }
}

// Keep the extent-dependent pipeline with the render pass it was created against.
struct CaptureFixture<'a> {
    device: &'a ash::Device,
    vertices: Buffer,
    layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
}

impl<'a> CaptureFixture<'a> {
    fn create(gpu: &'a GpuContext, pass: vk::RenderPass, extent: vk::Extent2D) -> Result<Self> {
        // Clip-space XY and linear RGB. The drawable center lies well within the triangle.
        let vertices: [[f32; 5]; 3] = [
            [-0.75, -0.75, 1.0, 0.0, 0.0],
            [0.75, -0.75, 0.0, 1.0, 0.0],
            [0.0, 0.75, 0.0, 0.0, 1.0],
        ];
        let bytes: Vec<_> = vertices
            .into_iter()
            .flatten()
            .flat_map(f32::to_ne_bytes)
            .collect();
        let buffer = gpu.buffer(
            bytes.len() as u64,
            vk::BufferUsageFlags::VERTEX_BUFFER,
            vk::MemoryPropertyFlags::HOST_VISIBLE,
        )?;
        buffer.write(&bytes)?;
        let device = &gpu.device;
        let mut fixture = Self {
            device,
            vertices: buffer,
            layout: unsafe {
                device.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default(), None)?
            },
            pipeline: vk::Pipeline::null(),
        };
        let shader_sources: [(vk::ShaderStageFlags, &[u8]); 2] = [
            (
                vk::ShaderStageFlags::VERTEX,
                include_bytes!(concat!(env!("OUT_DIR"), "/capture_fixture.vert.spv")),
            ),
            (
                vk::ShaderStageFlags::FRAGMENT,
                include_bytes!(concat!(env!("OUT_DIR"), "/capture_fixture.frag.spv")),
            ),
        ];
        let mut stages = Vec::with_capacity(shader_sources.len());
        let result = (|| -> Result<vk::Pipeline> {
            for (stage, bytes) in shader_sources {
                let code = ash::util::read_spv(&mut Cursor::new(bytes))?;
                let module = unsafe {
                    device.create_shader_module(
                        &vk::ShaderModuleCreateInfo::default().code(&code),
                        None,
                    )?
                };
                stages.push(
                    vk::PipelineShaderStageCreateInfo::default()
                        .stage(stage)
                        .module(module)
                        .name(c"main"),
                );
            }
            fixture.create_pipeline(pass, extent, &stages)
        })();
        for stage in stages {
            unsafe { device.destroy_shader_module(stage.module, None) };
        }
        fixture.pipeline = result?;
        Ok(fixture)
    }

    fn create_pipeline(
        &self,
        pass: vk::RenderPass,
        extent: vk::Extent2D,
        stages: &[vk::PipelineShaderStageCreateInfo<'_>],
    ) -> Result<vk::Pipeline> {
        let bindings = [vk::VertexInputBindingDescription {
            binding: 0,
            stride: size_of::<[f32; 5]>() as u32,
            input_rate: vk::VertexInputRate::VERTEX,
        }];
        let attributes = [
            vk::VertexInputAttributeDescription {
                location: 0,
                binding: 0,
                format: vk::Format::R32G32_SFLOAT,
                offset: 0,
            },
            vk::VertexInputAttributeDescription {
                location: 1,
                binding: 0,
                format: vk::Format::R32G32B32_SFLOAT,
                offset: size_of::<[f32; 2]>() as u32,
            },
        ];
        let vertex_input = vk::PipelineVertexInputStateCreateInfo::default()
            .vertex_binding_descriptions(&bindings)
            .vertex_attribute_descriptions(&attributes);
        let assembly = vk::PipelineInputAssemblyStateCreateInfo::default()
            .topology(vk::PrimitiveTopology::TRIANGLE_LIST);
        let viewports = [vk::Viewport::default()
            .width(extent.width as f32)
            .height(extent.height as f32)
            .max_depth(1.0)];
        let scissors = [vk::Rect2D::default().extent(extent)];
        let viewport = vk::PipelineViewportStateCreateInfo::default()
            .viewports(&viewports)
            .scissors(&scissors);
        let raster = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .cull_mode(vk::CullModeFlags::NONE)
            .line_width(1.0);
        let multisample = vk::PipelineMultisampleStateCreateInfo::default()
            .rasterization_samples(vk::SampleCountFlags::TYPE_1);
        let attachments = [vk::PipelineColorBlendAttachmentState::default()
            .color_write_mask(vk::ColorComponentFlags::RGBA)];
        let blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(&attachments);
        let info = vk::GraphicsPipelineCreateInfo::default()
            .stages(stages)
            .vertex_input_state(&vertex_input)
            .input_assembly_state(&assembly)
            .viewport_state(&viewport)
            .rasterization_state(&raster)
            .multisample_state(&multisample)
            .color_blend_state(&blend)
            .layout(self.layout)
            .render_pass(pass);
        unsafe {
            self.device
                .create_graphics_pipelines(vk::PipelineCache::null(), &[info], None)
                .map(|pipelines| pipelines[0])
                .map_err(|(partial, err)| {
                    for pipeline in partial {
                        self.device.destroy_pipeline(pipeline, None);
                    }
                    err.into()
                })
        }
    }

    fn record(&self, cmd: vk::CommandBuffer) {
        unsafe {
            self.device
                .cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, self.pipeline);
            self.device
                .cmd_bind_vertex_buffers(cmd, 0, &[self.vertices.handle], &[0]);
            self.device.cmd_draw(cmd, 3, 1, 0, 0);
        }
    }
}

impl Drop for CaptureFixture<'_> {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_pipeline(self.pipeline, None);
            self.device.destroy_pipeline_layout(self.layout, None);
        }
    }
}
