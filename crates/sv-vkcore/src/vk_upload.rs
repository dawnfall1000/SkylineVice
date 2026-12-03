use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, vk};

use crate::vk_buffers::{OwnedBuffer, memory_type};

/// Existing device and the graphics queue that will sample the uploaded image.
pub struct ImageUploadContext<'a> {
    pub instance: &'a Instance,
    pub physical_device: vk::PhysicalDevice,
    pub device: &'a Device,
    pub graphics_queue: vk::Queue,
    pub graphics_family: u32,
}

impl ImageUploadContext<'_> {
    /// Copies the borrowed source into staging and submits on the graphics queue.
    ///
    /// # Safety
    /// These handles must refer to the same live Vulkan 1.1+ device and its
    /// graphics queue. The caller must serialize every host access to that queue.
    /// Keep the device alive until the pending upload and any resulting image
    /// have been dropped. Queue consumers on this same queue and retire all
    /// their GPU references before dropping the finished image.
    pub unsafe fn upload_r8(
        &self,
        extent: vk::Extent2D,
        pixels: &[u8],
        extra_usage: vk::ImageUsageFlags,
    ) -> Result<PendingSampledImage> {
        let format = vk::Format::R8_UNORM;
        let size = u64::from(extent.width) * u64::from(extent.height);
        ensure!(
            size != 0 && size == pixels.len() as u64,
            "R8 upload needs a full, tightly packed image"
        );
        let usage = vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::SAMPLED | extra_usage;
        let extent = vk::Extent3D {
            width: extent.width,
            height: extent.height,
            depth: 1,
        };
        let device = self.device;
        unsafe {
            let limits = self
                .instance
                .get_physical_device_image_format_properties(
                    self.physical_device,
                    format,
                    vk::ImageType::TYPE_2D,
                    vk::ImageTiling::OPTIMAL,
                    usage,
                    vk::ImageCreateFlags::empty(),
                )
                .context("query sampled atlas format support")?;
            ensure!(
                extent.width <= limits.max_extent.width
                    && extent.height <= limits.max_extent.height
                    && limits.sample_counts.contains(vk::SampleCountFlags::TYPE_1),
                "Vulkan image limits do not support the sampled image"
            );
            let memory = self
                .instance
                .get_physical_device_memory_properties(self.physical_device);
            let atlas = SampledImage::create(device, &memory, format, extent, usage)?;
            let mut staging = OwnedBuffer::allocate(
                device,
                &memory,
                pixels.len() as vk::DeviceSize,
                vk::BufferUsageFlags::TRANSFER_SRC,
                vk::MemoryPropertyFlags::HOST_VISIBLE,
            )?;
            staging.write_full(pixels)?;

            let mut pending = PendingSampledImage {
                atlas: Some(atlas),
                staging: Some(staging),
                pool: vk::CommandPool::null(),
                fence: vk::Fence::null(),
                submitted: false,
            };
            pending.pool = device
                .create_command_pool(
                    &vk::CommandPoolCreateInfo::default()
                        .queue_family_index(self.graphics_family)
                        .flags(vk::CommandPoolCreateFlags::TRANSIENT),
                    None,
                )
                .context("create sampled image upload command pool")?;
            let command = device
                .allocate_command_buffers(
                    &vk::CommandBufferAllocateInfo::default()
                        .command_pool(pending.pool)
                        .level(vk::CommandBufferLevel::PRIMARY)
                        .command_buffer_count(1),
                )
                .context("allocate sampled image upload command")?[0];
            device
                .begin_command_buffer(
                    command,
                    &vk::CommandBufferBeginInfo::default()
                        .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
                )
                .context("begin sampled image upload")?;
            let image = pending.atlas.as_ref().unwrap().image;
            let to_transfer = image_barrier(image)
                .old_layout(vk::ImageLayout::UNDEFINED)
                .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                .dst_access_mask(vk::AccessFlags::TRANSFER_WRITE);
            device.cmd_pipeline_barrier(
                command,
                vk::PipelineStageFlags::TOP_OF_PIPE,
                vk::PipelineStageFlags::TRANSFER,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[to_transfer],
            );
            device.cmd_copy_buffer_to_image(
                command,
                pending.staging.as_ref().unwrap().handle(),
                image,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                &[copy_region(extent)],
            );
            let to_sample = image_barrier(image)
                .old_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                .new_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
                .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                .dst_access_mask(vk::AccessFlags::SHADER_READ);
            device.cmd_pipeline_barrier(
                command,
                vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::ALL_COMMANDS,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[to_sample],
            );
            device
                .end_command_buffer(command)
                .context("end sampled image upload")?;
            pending.fence = device
                .create_fence(&vk::FenceCreateInfo::default(), None)
                .context("create sampled image upload fence")?;
            device
                .queue_submit(
                    self.graphics_queue,
                    &[vk::SubmitInfo::default().command_buffers(&[command])],
                    pending.fence,
                )
                .context("submit sampled image upload")?;
            pending.submitted = true;
            Ok(pending)
        }
    }
}

pub struct PendingSampledImage {
    atlas: Option<SampledImage>,
    staging: Option<OwnedBuffer>,
    pool: vk::CommandPool,
    fence: vk::Fence,
    submitted: bool,
}

impl PendingSampledImage {
    /// Wait only for a requested diagnostic capture, leaving ordinary retirement to the owner.
    pub fn wait(&self, timeout_ns: u64) -> Result<()> {
        let atlas = self.atlas.as_ref().context("missing sampled image")?;
        unsafe {
            atlas
                .device
                .wait_for_fences(&[self.fence], true, timeout_ns)
        }
        .context("wait for sampled image upload fence")
    }

    /// Poll once. A signaled fence retires staging and yields the image once.
    pub fn try_finish(&mut self) -> Result<Option<SampledImage>> {
        let Some(atlas) = &self.atlas else {
            return Ok(None);
        };
        if !unsafe { atlas.device.get_fence_status(self.fence) }
            .context("poll sampled image upload fence")?
        {
            return Ok(None);
        }
        self.retire_upload();
        Ok(self.atlas.take())
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn is_retired(&self) -> bool {
        self.staging.is_none() && self.pool == vk::CommandPool::null()
    }

    fn retire_upload(&mut self) {
        let device = &self.atlas.as_ref().unwrap().device;
        unsafe {
            device.destroy_command_pool(self.pool, None);
            device.destroy_fence(self.fence, None);
        }
        self.pool = vk::CommandPool::null();
        self.fence = vk::Fence::null();
        self.staging = None;
        self.submitted = false;
    }
}

impl Drop for PendingSampledImage {
    fn drop(&mut self) {
        let Some(atlas) = &self.atlas else {
            return;
        };
        if self.submitted {
            // Abandoned startup or shutdown only. Normal retirement polls.
            let result = unsafe { atlas.device.wait_for_fences(&[self.fence], true, u64::MAX) };
            if !matches!(result, Ok(()) | Err(vk::Result::ERROR_DEVICE_LOST)) {
                // Completion is unknown. Leave these handles for device teardown.
                std::mem::forget(self.staging.take());
                std::mem::forget(self.atlas.take());
                return;
            }
        }
        self.retire_upload();
    }
}

/// Owns the sampled image and view. The renderer retains it through last use.
pub struct SampledImage {
    device: Device,
    image: vk::Image,
    memory: vk::DeviceMemory,
    view: vk::ImageView,
}

impl SampledImage {
    #[cfg(any(test, feature = "test-support"))]
    pub fn image(&self) -> vk::Image {
        self.image
    }

    pub fn sampled_view(&self) -> vk::ImageView {
        self.view
    }

    unsafe fn create(
        device: &Device,
        memory: &vk::PhysicalDeviceMemoryProperties,
        format: vk::Format,
        extent: vk::Extent3D,
        usage: vk::ImageUsageFlags,
    ) -> Result<Self> {
        unsafe {
            let image = device
                .create_image(
                    &vk::ImageCreateInfo::default()
                        .image_type(vk::ImageType::TYPE_2D)
                        .format(format)
                        .extent(extent)
                        .mip_levels(1)
                        .array_layers(1)
                        .samples(vk::SampleCountFlags::TYPE_1)
                        .tiling(vk::ImageTiling::OPTIMAL)
                        .usage(usage)
                        .sharing_mode(vk::SharingMode::EXCLUSIVE)
                        .initial_layout(vk::ImageLayout::UNDEFINED),
                    None,
                )
                .context("create sampled image image")?;
            let mut atlas = Self {
                device: device.clone(),
                image,
                memory: vk::DeviceMemory::null(),
                view: vk::ImageView::null(),
            };
            let requirements = device.get_image_memory_requirements(image);
            let (index, _) =
                memory_type(memory, requirements, vk::MemoryPropertyFlags::DEVICE_LOCAL)?;
            let mut dedicated = vk::MemoryDedicatedAllocateInfo::default().image(image);
            atlas.memory = device
                .allocate_memory(
                    &vk::MemoryAllocateInfo::default()
                        .allocation_size(requirements.size)
                        .memory_type_index(index)
                        .push_next(&mut dedicated),
                    None,
                )
                .context("allocate sampled image image memory")?;
            device
                .bind_image_memory(image, atlas.memory, 0)
                .context("bind sampled image image memory")?;
            atlas.view = device
                .create_image_view(
                    &vk::ImageViewCreateInfo::default()
                        .image(image)
                        .view_type(vk::ImageViewType::TYPE_2D)
                        .format(format)
                        .subresource_range(color_range()),
                    None,
                )
                .context("create sampled image sampled view")?;
            Ok(atlas)
        }
    }
}

impl Drop for SampledImage {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_image_view(self.view, None);
            self.device.destroy_image(self.image, None);
            self.device.free_memory(self.memory, None);
        }
    }
}

fn color_range() -> vk::ImageSubresourceRange {
    vk::ImageSubresourceRange::default()
        .aspect_mask(vk::ImageAspectFlags::COLOR)
        .level_count(1)
        .layer_count(1)
}

pub fn image_barrier(image: vk::Image) -> vk::ImageMemoryBarrier<'static> {
    vk::ImageMemoryBarrier::default()
        .image(image)
        .subresource_range(color_range())
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
}

pub fn copy_region(extent: vk::Extent3D) -> vk::BufferImageCopy {
    vk::BufferImageCopy::default()
        .image_extent(extent)
        .image_subresource(
            vk::ImageSubresourceLayers::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .layer_count(1),
        )
}

/// Run a mode-2 image upload using the existing serialized renderer queue.
pub fn with_job_im_upload<T>(
    work: impl FnOnce(&ImageUploadContext<'_>) -> Result<T>,
) -> Result<T> {
    let pool = crate::vk_device::lock_renderer_pool()?;
    let pool = pool
        .as_ref()
        .context("missing renderer for mode-2 im textures")?;
    let context = ImageUploadContext {
        instance: &pool.owner.instance,
        physical_device: pool.physical,
        device: &pool.device,
        graphics_queue: unsafe { pool.device.get_device_queue(pool.family, 0) },
        graphics_family: pool.family,
    };
    work(&context)
}
