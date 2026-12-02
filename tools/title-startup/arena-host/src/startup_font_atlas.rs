use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, vk};

const ATLAS_WIDTH: u32 = 256;
const ATLAS_HEIGHT: u32 = 128;
const ATLAS_BYTES: usize = (ATLAS_WIDTH * ATLAS_HEIGHT) as usize;

/// Existing renderer device and the graphics queue that will sample the atlas.
pub(crate) struct AtlasUploadContext<'a> {
    pub instance: &'a Instance,
    pub physical_device: vk::PhysicalDevice,
    pub device: &'a Device,
    pub graphics_queue: vk::Queue,
    pub graphics_family: u32,
}

impl AtlasUploadContext<'_> {
    /// Copies the borrowed source into staging and submits on the graphics queue.
    ///
    /// # Safety
    /// These handles must refer to the same live Vulkan 1.1+ device and its
    /// graphics queue. The caller must serialize every host access to that queue.
    /// Keep the device alive until the pending upload and any resulting atlas
    /// have been dropped. Queue consumers on this same queue and retire all
    /// their GPU references before dropping the finished atlas.
    pub(crate) unsafe fn upload(
        &self,
        format: vk::Format,
        extent: vk::Extent2D,
        pixels: &[u8],
    ) -> Result<PendingFontAtlas> {
        unsafe { self.upload_with_usage(format, extent, pixels, vk::ImageUsageFlags::empty()) }
    }

    unsafe fn upload_with_usage(
        &self,
        format: vk::Format,
        extent: vk::Extent2D,
        pixels: &[u8],
        extra_usage: vk::ImageUsageFlags,
    ) -> Result<PendingFontAtlas> {
        validate_input(format, extent, pixels.len())?;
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
                "Vulkan image limits do not support the startup font atlas"
            );
            let memory = self
                .instance
                .get_physical_device_memory_properties(self.physical_device);
            let atlas = FontAtlas::create(device, &memory, format, extent, usage)?;
            let staging = OwnedBuffer::allocate(
                device,
                &memory,
                pixels.len() as vk::DeviceSize,
                vk::BufferUsageFlags::TRANSFER_SRC,
                vk::MemoryPropertyFlags::HOST_VISIBLE,
            )?;
            let mapped = device
                .map_memory(
                    staging.memory,
                    0,
                    vk::WHOLE_SIZE,
                    vk::MemoryMapFlags::empty(),
                )
                .context("map font atlas staging memory")?;
            std::ptr::copy_nonoverlapping(pixels.as_ptr(), mapped.cast(), pixels.len());
            let flush = if staging.coherent {
                Ok(())
            } else {
                device.flush_mapped_memory_ranges(&[vk::MappedMemoryRange::default()
                    .memory(staging.memory)
                    .size(vk::WHOLE_SIZE)])
            };
            device.unmap_memory(staging.memory);
            flush.context("flush font atlas staging memory")?;

            let mut pending = PendingFontAtlas {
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
                .context("create font atlas upload command pool")?;
            let command = device
                .allocate_command_buffers(
                    &vk::CommandBufferAllocateInfo::default()
                        .command_pool(pending.pool)
                        .level(vk::CommandBufferLevel::PRIMARY)
                        .command_buffer_count(1),
                )
                .context("allocate font atlas upload command")?[0];
            device
                .begin_command_buffer(
                    command,
                    &vk::CommandBufferBeginInfo::default()
                        .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
                )
                .context("begin font atlas upload")?;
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
                pending.staging.as_ref().unwrap().buffer,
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
                .context("end font atlas upload")?;
            pending.fence = device
                .create_fence(&vk::FenceCreateInfo::default(), None)
                .context("create font atlas upload fence")?;
            device
                .queue_submit(
                    self.graphics_queue,
                    &[vk::SubmitInfo::default().command_buffers(&[command])],
                    pending.fence,
                )
                .context("submit font atlas upload")?;
            pending.submitted = true;
            Ok(pending)
        }
    }
}

fn validate_input(format: vk::Format, extent: vk::Extent2D, len: usize) -> Result<()> {
    ensure!(
        format == vk::Format::R8_UNORM,
        "unsupported font atlas format {format:?}"
    );
    ensure!(
        extent.width == ATLAS_WIDTH && extent.height == ATLAS_HEIGHT,
        "unsupported font atlas extent {}x{}",
        extent.width,
        extent.height
    );
    ensure!(
        len == ATLAS_BYTES,
        "font atlas requires {ATLAS_BYTES} tight source bytes, got {len}"
    );
    Ok(())
}

pub(crate) struct PendingFontAtlas {
    atlas: Option<FontAtlas>,
    staging: Option<OwnedBuffer>,
    pool: vk::CommandPool,
    fence: vk::Fence,
    submitted: bool,
}

impl PendingFontAtlas {
    /// Wait only for a requested diagnostic capture, leaving ordinary retirement to the owner.
    pub(crate) fn wait_for_capture(&self) -> Result<()> {
        let atlas = self.atlas.as_ref().context("missing atlas for capture")?;
        unsafe {
            atlas
                .device
                .wait_for_fences(&[self.fence], true, 5_000_000_000)
        }
        .context("wait for title atlas capture fence")
    }

    /// Poll once. A signaled fence retires staging and yields the atlas once.
    pub(crate) fn try_finish(&mut self) -> Result<Option<FontAtlas>> {
        let Some(atlas) = &self.atlas else {
            return Ok(None);
        };
        if !unsafe { atlas.device.get_fence_status(self.fence) }
            .context("poll font atlas upload fence")?
        {
            return Ok(None);
        }
        self.retire_upload();
        Ok(self.atlas.take())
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

impl Drop for PendingFontAtlas {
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
pub(crate) struct FontAtlas {
    device: Device,
    image: vk::Image,
    memory: vk::DeviceMemory,
    view: vk::ImageView,
}

impl FontAtlas {
    pub(crate) fn sampled_view(&self) -> vk::ImageView {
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
                .context("create font atlas image")?;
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
                .context("allocate font atlas image memory")?;
            device
                .bind_image_memory(image, atlas.memory, 0)
                .context("bind font atlas image memory")?;
            atlas.view = device
                .create_image_view(
                    &vk::ImageViewCreateInfo::default()
                        .image(image)
                        .view_type(vk::ImageViewType::TYPE_2D)
                        .format(format)
                        .subresource_range(atlas_range()),
                    None,
                )
                .context("create font atlas sampled view")?;
            Ok(atlas)
        }
    }
}

impl Drop for FontAtlas {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_image_view(self.view, None);
            self.device.destroy_image(self.image, None);
            self.device.free_memory(self.memory, None);
        }
    }
}

pub(crate) struct OwnedBuffer {
    device: Device,
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    coherent: bool,
    persistently_mapped: bool,
    size: vk::DeviceSize,
}

impl OwnedBuffer {
    pub(crate) unsafe fn allocate(
        device: &Device,
        memory: &vk::PhysicalDeviceMemoryProperties,
        size: vk::DeviceSize,
        usage: vk::BufferUsageFlags,
        flags: vk::MemoryPropertyFlags,
    ) -> Result<Self> {
        unsafe {
            let buffer = device
                .create_buffer(
                    &vk::BufferCreateInfo::default()
                        .size(size)
                        .usage(usage)
                        .sharing_mode(vk::SharingMode::EXCLUSIVE),
                    None,
                )
                .context("create renderer buffer")?;
            let mut resource = Self {
                device: device.clone(),
                buffer,
                memory: vk::DeviceMemory::null(),
                coherent: false,
                persistently_mapped: false,
                size,
            };
            let requirements = device.get_buffer_memory_requirements(buffer);
            let (index, properties) = memory_type(memory, requirements, flags)?;
            resource.coherent = properties.contains(vk::MemoryPropertyFlags::HOST_COHERENT);
            let mut dedicated = vk::MemoryDedicatedAllocateInfo::default().buffer(buffer);
            resource.memory = device
                .allocate_memory(
                    &vk::MemoryAllocateInfo::default()
                        .allocation_size(requirements.size)
                        .memory_type_index(index)
                        .push_next(&mut dedicated),
                    None,
                )
                .context("allocate renderer buffer memory")?;
            device
                .bind_buffer_memory(buffer, resource.memory, 0)
                .context("bind renderer buffer memory")?;
            Ok(resource)
        }
    }

    /// # Safety
    /// The buffer must be unmapped and have no in-flight device reads or writes.
    pub(crate) unsafe fn zero(&mut self) -> Result<()> {
        let len = usize::try_from(self.size).context("renderer buffer is too large to zero")?;
        unsafe { self.initialize(|mapped| std::ptr::write_bytes(mapped, 0, len)) }
    }

    /// # Safety
    /// The buffer must be unmapped and have no in-flight device reads or writes.
    pub(crate) unsafe fn write_full(&mut self, bytes: &[u8]) -> Result<()> {
        anyhow::ensure!(bytes.len() as u64 == self.size, "incorrect renderer buffer input size");
        unsafe { self.write_prefix(bytes) }
    }

    /// # Safety
    /// The buffer must be unmapped and have no in-flight device reads or writes.
    pub(crate) unsafe fn write_prefix(&mut self, bytes: &[u8]) -> Result<()> {
        anyhow::ensure!(bytes.len() as u64 <= self.size, "renderer buffer input exceeds allocation");
        if bytes.is_empty() {
            return Ok(());
        }
        unsafe {
            self.initialize(|mapped| std::ptr::copy_nonoverlapping(bytes.as_ptr(), mapped, bytes.len()))
        }
    }

    unsafe fn initialize(&mut self, write: impl FnOnce(*mut u8)) -> Result<()> {
        unsafe {
            let mapped = self
                .device
                .map_memory(self.memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty())
                .context("map renderer buffer for initialization")?;
            write(mapped.cast());
            let result = if self.coherent {
                Ok(())
            } else {
                self.device
                    .flush_mapped_memory_ranges(&[vk::MappedMemoryRange::default()
                        .memory(self.memory)
                        .size(vk::WHOLE_SIZE)])
            };
            self.device.unmap_memory(self.memory);
            result.context("flush renderer buffer initialization")
        }
    }

    pub(crate) fn handle(&self) -> vk::Buffer {
        self.buffer
    }

    /// The caller must order all host and device accesses and keep the owner
    /// alive until the last use of the mapping.
    pub(crate) unsafe fn map_coherent(&mut self) -> Result<*mut u8> {
        anyhow::ensure!(self.coherent, "renderer buffer is not host coherent");
        anyhow::ensure!(!self.persistently_mapped, "renderer buffer is already mapped");
        let pointer = unsafe {
            self.device
                .map_memory(self.memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty())
        }
        .context("persistently map renderer buffer")?;
        self.persistently_mapped = true;
        Ok(pointer.cast())
    }
}

impl Drop for OwnedBuffer {
    fn drop(&mut self) {
        unsafe {
            if self.persistently_mapped {
                self.device.unmap_memory(self.memory);
            }
            self.device.destroy_buffer(self.buffer, None);
            self.device.free_memory(self.memory, None);
        }
    }
}

fn memory_type(
    memory: &vk::PhysicalDeviceMemoryProperties,
    requirements: vk::MemoryRequirements,
    required: vk::MemoryPropertyFlags,
) -> Result<(u32, vk::MemoryPropertyFlags)> {
    memory
        .memory_types_as_slice()
        .iter()
        .enumerate()
        .filter(|(index, ty)| {
            let disallowed = vk::MemoryPropertyFlags::PROTECTED
                | vk::MemoryPropertyFlags::LAZILY_ALLOCATED
                | vk::MemoryPropertyFlags::DEVICE_COHERENT_AMD;
            requirements.memory_type_bits & (1 << index) != 0
                && ty.property_flags.contains(required)
                && !ty.property_flags.intersects(disallowed)
        })
        .max_by_key(|(_, ty)| {
            required.contains(vk::MemoryPropertyFlags::HOST_VISIBLE)
                && ty
                    .property_flags
                    .contains(vk::MemoryPropertyFlags::HOST_COHERENT)
        })
        .map(|(index, ty)| (index as u32, ty.property_flags))
        .context("no compatible Vulkan font atlas memory type")
}

fn atlas_range() -> vk::ImageSubresourceRange {
    vk::ImageSubresourceRange::default()
        .aspect_mask(vk::ImageAspectFlags::COLOR)
        .level_count(1)
        .layer_count(1)
}

fn image_barrier(image: vk::Image) -> vk::ImageMemoryBarrier<'static> {
    vk::ImageMemoryBarrier::default()
        .image(image)
        .subresource_range(atlas_range())
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
}

fn copy_region(extent: vk::Extent3D) -> vk::BufferImageCopy {
    vk::BufferImageCopy::default()
        .image_extent(extent)
        .image_subresource(
            vk::ImageSubresourceLayers::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .layer_count(1),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::Entry;

    const EXTENT: vk::Extent2D = vk::Extent2D {
        width: ATLAS_WIDTH,
        height: ATLAS_HEIGHT,
    };

    #[test]
    fn rejects_other_formats_extents_and_strides() {
        assert!(validate_input(vk::Format::R8_UNORM, EXTENT, ATLAS_BYTES).is_ok());
        assert!(validate_input(vk::Format::R8_UINT, EXTENT, ATLAS_BYTES).is_err());
        assert!(
            validate_input(
                vk::Format::R8_UNORM,
                vk::Extent2D {
                    width: 128,
                    height: 256
                },
                ATLAS_BYTES
            )
            .is_err()
        );
        assert!(validate_input(vk::Format::R8_UNORM, EXTENT, ATLAS_BYTES - 1).is_err());
        assert!(
            validate_input(
                vk::Format::R8_UNORM,
                EXTENT,
                ATLAS_BYTES + ATLAS_HEIGHT as usize
            )
            .is_err()
        );
    }

    struct TestInstance(Instance);

    impl Drop for TestInstance {
        fn drop(&mut self) {
            unsafe { self.0.destroy_instance(None) };
        }
    }

    struct TestDevice {
        device: Device,
        readback_pool: vk::CommandPool,
    }

    impl Drop for TestDevice {
        fn drop(&mut self) {
            unsafe {
                self.device.destroy_command_pool(self.readback_pool, None);
                self.device.destroy_device(None);
            }
        }
    }

    #[test]
    fn gpu_upload_round_trips_every_texel() -> Result<()> {
        unsafe {
            let entry = Entry::load()?;
            let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_1);
            let instance = TestInstance(entry.create_instance(
                &vk::InstanceCreateInfo::default().application_info(&app),
                None,
            )?);
            let (physical_device, graphics_family) = instance
                .0
                .enumerate_physical_devices()?
                .into_iter()
                .find_map(|physical| {
                    if instance
                        .0
                        .get_physical_device_properties(physical)
                        .api_version
                        < vk::API_VERSION_1_1
                    {
                        return None;
                    }
                    instance
                        .0
                        .get_physical_device_queue_family_properties(physical)
                        .iter()
                        .position(|family| {
                            family.queue_count > 0
                                && family.queue_flags.contains(vk::QueueFlags::GRAPHICS)
                        })
                        .map(|index| (physical, index as u32))
                })
                .context("no Vulkan 1.1 graphics device for font atlas test")?;
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(graphics_family)
                .queue_priorities(&[1.0])];
            let mut test = TestDevice {
                device: instance.0.create_device(
                    physical_device,
                    &vk::DeviceCreateInfo::default().queue_create_infos(&queues),
                    None,
                )?,
                readback_pool: vk::CommandPool::null(),
            };
            let device = &test.device;
            let graphics_queue = device.get_device_queue(graphics_family, 0);
            let context = AtlasUploadContext {
                instance: &instance.0,
                physical_device,
                device,
                graphics_queue,
                graphics_family,
            };
            let pixels = || {
                (0..ATLAS_BYTES)
                    .map(|i| (i ^ (i >> 5) ^ ((i >> 8) * 53)) as u8)
                    .collect::<Vec<_>>()
            };
            let mut pending = {
                let source = pixels();
                context.upload_with_usage(
                    vk::Format::R8_UNORM,
                    EXTENT,
                    &source,
                    vk::ImageUsageFlags::TRANSFER_SRC,
                )?
            };
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            let atlas = loop {
                if let Some(atlas) = pending.try_finish()? {
                    break atlas;
                }
                ensure!(
                    std::time::Instant::now() < deadline,
                    "font atlas upload timed out"
                );
                std::thread::yield_now();
            };
            assert_ne!(atlas.sampled_view(), vk::ImageView::null());
            assert!(pending.staging.is_none() && pending.pool == vk::CommandPool::null());
            assert!(pending.try_finish()?.is_none());
            let memory = instance
                .0
                .get_physical_device_memory_properties(physical_device);
            let readback = OwnedBuffer::allocate(
                device,
                &memory,
                ATLAS_BYTES as u64,
                vk::BufferUsageFlags::TRANSFER_DST,
                vk::MemoryPropertyFlags::HOST_VISIBLE,
            )?;
            test.readback_pool = device.create_command_pool(
                &vk::CommandPoolCreateInfo::default().queue_family_index(graphics_family),
                None,
            )?;
            let command = device.allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(test.readback_pool)
                    .level(vk::CommandBufferLevel::PRIMARY)
                    .command_buffer_count(1),
            )?[0];
            device.begin_command_buffer(
                command,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )?;
            let to_readback = image_barrier(atlas.image)
                .old_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
                .new_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL)
                .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                .dst_access_mask(vk::AccessFlags::TRANSFER_READ);
            device.cmd_pipeline_barrier(
                command,
                vk::PipelineStageFlags::ALL_COMMANDS,
                vk::PipelineStageFlags::TRANSFER,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[to_readback],
            );
            device.cmd_copy_image_to_buffer(
                command,
                atlas.image,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                readback.buffer,
                &[copy_region(vk::Extent3D {
                    width: EXTENT.width,
                    height: EXTENT.height,
                    depth: 1,
                })],
            );
            let to_host = vk::MemoryBarrier::default()
                .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                .dst_access_mask(vk::AccessFlags::HOST_READ);
            device.cmd_pipeline_barrier(
                command,
                vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::HOST,
                vk::DependencyFlags::empty(),
                &[to_host],
                &[],
                &[],
            );
            device.end_command_buffer(command)?;
            device.queue_submit(
                graphics_queue,
                &[vk::SubmitInfo::default().command_buffers(&[command])],
                vk::Fence::null(),
            )?;
            device.queue_wait_idle(graphics_queue)?;
            let mapped = device.map_memory(
                readback.memory,
                0,
                vk::WHOLE_SIZE,
                vk::MemoryMapFlags::empty(),
            )?;
            let verify = (|| -> Result<bool> {
                if !readback.coherent {
                    device.invalidate_mapped_memory_ranges(&[vk::MappedMemoryRange::default()
                        .memory(readback.memory)
                        .size(vk::WHOLE_SIZE)])?;
                }
                let actual = std::slice::from_raw_parts(mapped.cast::<u8>(), ATLAS_BYTES);
                Ok(actual == pixels())
            })();
            device.unmap_memory(readback.memory);
            ensure!(
                verify?,
                "synthetic font atlas GPU readback differs from source"
            );

            // Exercise the production usage and abandoned-upload cleanup.
            drop(context.upload(vk::Format::R8_UNORM, EXTENT, &pixels())?);
            Ok(())
        }
    }
}
