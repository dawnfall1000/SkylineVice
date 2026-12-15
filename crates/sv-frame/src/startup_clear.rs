use ash::{Device, vk};

/// Logical coverage established by the title pass, after translating any alias.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClearCoverage {
    FullPixelsAndSamples,
    PartialPixels,
    PartialSamples,
    Unverified,
}

#[derive(Clone, Copy, Debug)]
pub enum ClearValue {
    Color([f32; 4]),
    Depth(f32),
}

#[derive(Clone, Copy)]
pub struct ClearAttachment {
    pub image: vk::Image,
    pub view: vk::ImageView,
    pub format: vk::Format,
    pub samples: vk::SampleCountFlags,
    pub layout: vk::ImageLayout,
    /// Dimensions of the view's sole mip, in logical pixels.
    pub extent: vk::Extent2D,
    pub view_range: vk::ImageSubresourceRange,
    pub clear_range: vk::ImageSubresourceRange,
    pub area: vk::Rect2D,
    pub coverage: ClearCoverage,
    pub value: ClearValue,
}

/// A command buffer in the caller's ordered graphics command stream.
pub struct ClearRecording<'a> {
    pub device: &'a Device,
    pub command_buffer: vk::CommandBuffer,
    pub dynamic_rendering_enabled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnsupportedClear(pub &'static str);

impl std::fmt::Display for UnsupportedClear {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "unsupported startup clear: {}", self.0)
    }
}

impl std::error::Error for UnsupportedClear {}

impl ClearAttachment {
    fn prepare(
        &self,
        aspect: vk::ImageAspectFlags,
    ) -> Result<vk::RenderingAttachmentInfo<'static>, UnsupportedClear> {
        if self.coverage != ClearCoverage::FullPixelsAndSamples {
            return Err(UnsupportedClear(
                "full logical pixel and sample coverage is unverified",
            ));
        }
        if self.image == vk::Image::null() || self.view == vk::ImageView::null() {
            return Err(UnsupportedClear("missing native image or view"));
        }
        let view = self.view_range;
        let range = self.clear_range;
        if view.aspect_mask != aspect
            || range.aspect_mask != aspect
            || view.base_mip_level != range.base_mip_level
            || view.level_count != 1
            || range.level_count != 1
            || view.base_array_layer != range.base_array_layer
            || view.layer_count != range.layer_count
            || view.layer_count == 0
            || view.base_mip_level == u32::MAX
            || view.layer_count == vk::REMAINING_ARRAY_LAYERS
            || view
                .base_array_layer
                .checked_add(view.layer_count)
                .is_none()
        {
            return Err(UnsupportedClear(
                "clear must match one complete attachment view range",
            ));
        }
        if self.area.offset != vk::Offset2D::default()
            || self.area.extent != self.extent
            || self.extent.width == 0
            || self.extent.height == 0
            || self.extent.width > i32::MAX as u32
            || self.extent.height > i32::MAX as u32
        {
            return Err(UnsupportedClear(
                "clear area must match the full logical mip extent",
            ));
        }
        if !matches!(
            self.samples,
            vk::SampleCountFlags::TYPE_1
                | vk::SampleCountFlags::TYPE_4
                | vk::SampleCountFlags::TYPE_8
        ) {
            return Err(UnsupportedClear(
                "sample count is outside the verified startup modes",
            ));
        }
        let clear = match (aspect, self.format, self.layout, self.value) {
            (
                vk::ImageAspectFlags::COLOR,
                vk::Format::R8G8B8A8_UNORM,
                vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL | vk::ImageLayout::GENERAL,
                ClearValue::Color(float32),
            ) if float32.iter().all(|&value| matches!(value, 0.0 | 1.0)) => vk::ClearValue {
                color: vk::ClearColorValue { float32 },
            },
            (
                vk::ImageAspectFlags::DEPTH,
                vk::Format::D32_SFLOAT,
                vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL | vk::ImageLayout::GENERAL,
                ClearValue::Depth(depth),
            ) if depth.to_bits() == 0 => vk::ClearValue {
                depth_stencil: vk::ClearDepthStencilValue { depth, stencil: 0 },
            },
            _ => {
                return Err(UnsupportedClear(
                    "format, layout or clear conversion is unverified",
                ));
            }
        };
        Ok(vk::RenderingAttachmentInfo::default()
            .image_view(self.view)
            .image_layout(self.layout)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .store_op(vk::AttachmentStoreOp::STORE)
            .clear_value(clear))
    }
}

/// Records one complete load-clear/store rendering scope at the current position.
///
/// # Safety
/// The device must be a live Vulkan 1.3 device with dynamicRendering enabled.
/// The command buffer must be recording on a graphics family for that device,
/// outside another render or video scope. Each supplied handle, view format,
/// extent, range and sample count must describe a live attachment of the right
/// usage on this device. The caller must establish the image layouts, queue
/// ownership and access dependencies before recording/executing the scope, and
/// synchronize subsequent uses. The caller retains all resources through GPU
/// retirement and ensures the selected attachment clears may execute together,
/// including that their backing memory does not alias.
pub unsafe fn record_full_attachment_clear(
    recording: &ClearRecording<'_>,
    color: Option<&ClearAttachment>,
    depth: Option<&ClearAttachment>,
) -> Result<(), UnsupportedClear> {
    if !recording.dynamic_rendering_enabled || recording.command_buffer == vk::CommandBuffer::null()
    {
        return Err(UnsupportedClear(
            "no eligible Vulkan dynamic rendering context",
        ));
    }
    let first = color
        .or(depth)
        .ok_or(UnsupportedClear("no selected attachments"))?;
    if let (Some(color), Some(depth)) = (color, depth)
        && (color.image == depth.image
            || color.extent != depth.extent
            || color.view_range.layer_count != depth.view_range.layer_count
            || color.samples != depth.samples)
    {
        return Err(UnsupportedClear(
            "color and depth attachment geometry is incompatible",
        ));
    }
    let color = color
        .map(|attachment| attachment.prepare(vk::ImageAspectFlags::COLOR))
        .transpose()?;
    let depth = depth
        .map(|attachment| attachment.prepare(vk::ImageAspectFlags::DEPTH))
        .transpose()?;
    let mut rendering = vk::RenderingInfo::default()
        .render_area(first.area)
        .layer_count(first.view_range.layer_count)
        .color_attachments(color.as_slice());
    if let Some(depth) = &depth {
        rendering = rendering.depth_attachment(depth);
    }
    unsafe {
        recording
            .device
            .cmd_begin_rendering(recording.command_buffer, &rendering);
        recording.device.cmd_end_rendering(recording.command_buffer);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::{Context, Result, ensure};
    use ash::{Entry, Instance};

    struct TestInstance(Instance);

    impl Drop for TestInstance {
        fn drop(&mut self) {
            unsafe { self.0.destroy_instance(None) };
        }
    }

    struct TestDevice {
        device: Device,
        pool: vk::CommandPool,
    }

    impl Drop for TestDevice {
        fn drop(&mut self) {
            unsafe {
                self.device.destroy_command_pool(self.pool, None);
                self.device.destroy_device(None);
            }
        }
    }

    struct TestImage<'a> {
        device: &'a Device,
        image: vk::Image,
        memory: vk::DeviceMemory,
        view: vk::ImageView,
    }

    impl Drop for TestImage<'_> {
        fn drop(&mut self) {
            unsafe {
                self.device.destroy_image_view(self.view, None);
                self.device.destroy_image(self.image, None);
                self.device.free_memory(self.memory, None);
            }
        }
    }

    struct Readback<'a> {
        device: &'a Device,
        buffer: vk::Buffer,
        memory: vk::DeviceMemory,
    }

    impl Drop for Readback<'_> {
        fn drop(&mut self) {
            unsafe {
                self.device.destroy_buffer(self.buffer, None);
                self.device.free_memory(self.memory, None);
            }
        }
    }

    unsafe fn allocate(
        device: &Device,
        memory: &vk::PhysicalDeviceMemoryProperties,
        requirements: vk::MemoryRequirements,
        flags: vk::MemoryPropertyFlags,
    ) -> Result<vk::DeviceMemory> {
        let index = memory
            .memory_types_as_slice()
            .iter()
            .enumerate()
            .find(|(i, t)| {
                requirements.memory_type_bits & (1 << i) != 0 && t.property_flags.contains(flags)
            })
            .context("no compatible Vulkan test memory")?
            .0 as u32;
        Ok(unsafe {
            device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(requirements.size)
                    .memory_type_index(index),
                None,
            )?
        })
    }

    const BASE_EXTENT: vk::Extent3D = vk::Extent3D {
        width: 10,
        height: 6,
        depth: 1,
    };
    const VIEW_EXTENT: vk::Extent2D = vk::Extent2D {
        width: 5,
        height: 3,
    };

    unsafe fn attachment<'a>(
        device: &'a Device,
        memory: &vk::PhysicalDeviceMemoryProperties,
        format: vk::Format,
        usage: vk::ImageUsageFlags,
        aspect: vk::ImageAspectFlags,
        value: ClearValue,
    ) -> Result<(TestImage<'a>, ClearAttachment)> {
        unsafe {
            let range = vk::ImageSubresourceRange::default()
                .aspect_mask(aspect)
                .base_mip_level(1)
                .level_count(1)
                .base_array_layer(1)
                .layer_count(1);
            let mut resource = TestImage {
                device,
                image: device.create_image(
                    &vk::ImageCreateInfo::default()
                        .image_type(vk::ImageType::TYPE_2D)
                        .format(format)
                        .extent(BASE_EXTENT)
                        .mip_levels(2)
                        .array_layers(2)
                        .samples(vk::SampleCountFlags::TYPE_1)
                        .tiling(vk::ImageTiling::OPTIMAL)
                        .usage(
                            usage
                                | vk::ImageUsageFlags::TRANSFER_SRC
                                | vk::ImageUsageFlags::TRANSFER_DST,
                        ),
                    None,
                )?,
                memory: vk::DeviceMemory::null(),
                view: vk::ImageView::null(),
            };
            resource.memory = allocate(
                device,
                memory,
                device.get_image_memory_requirements(resource.image),
                vk::MemoryPropertyFlags::DEVICE_LOCAL,
            )?;
            device.bind_image_memory(resource.image, resource.memory, 0)?;
            resource.view = device.create_image_view(
                &vk::ImageViewCreateInfo::default()
                    .image(resource.image)
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(format)
                    .subresource_range(range),
                None,
            )?;
            let clear = ClearAttachment {
                image: resource.image,
                view: resource.view,
                format,
                samples: vk::SampleCountFlags::TYPE_1,
                layout: vk::ImageLayout::GENERAL,
                extent: VIEW_EXTENT,
                view_range: range,
                clear_range: range,
                area: vk::Rect2D {
                    offset: vk::Offset2D::default(),
                    extent: VIEW_EXTENT,
                },
                coverage: ClearCoverage::FullPixelsAndSamples,
                value,
            };
            Ok((resource, clear))
        }
    }

    #[test]
    fn vulkan_clear_and_preserve_neighbor_mips_and_layers() -> Result<()> {
        unsafe {
            let entry = Entry::load()?;
            let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
            let instance = TestInstance(entry.create_instance(
                &vk::InstanceCreateInfo::default().application_info(&app),
                None,
            )?);
            let instance = &instance.0;
            let physical = *instance
                .enumerate_physical_devices()?
                .first()
                .context("no Vulkan adapter")?;
            ensure!(
                instance
                    .get_physical_device_properties(physical)
                    .api_version
                    >= vk::API_VERSION_1_3,
                "test requires Vulkan 1.3"
            );
            let mut rendering = vk::PhysicalDeviceVulkan13Features::default();
            instance.get_physical_device_features2(
                physical,
                &mut vk::PhysicalDeviceFeatures2::default().push_next(&mut rendering),
            );
            ensure!(
                rendering.dynamic_rendering != 0,
                "test requires dynamic rendering"
            );
            let family = instance
                .get_physical_device_queue_family_properties(physical)
                .iter()
                .position(|q| {
                    q.queue_count != 0 && q.queue_flags.contains(vk::QueueFlags::GRAPHICS)
                })
                .context("no graphics queue")? as u32;
            let queue_info = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&[1.0])];
            let mut enabled = vk::PhysicalDeviceVulkan13Features::default().dynamic_rendering(true);
            let mut owner = TestDevice {
                device: instance.create_device(
                    physical,
                    &vk::DeviceCreateInfo::default()
                        .queue_create_infos(&queue_info)
                        .push_next(&mut enabled),
                    None,
                )?,
                pool: vk::CommandPool::null(),
            };
            let device = &owner.device;
            owner.pool = device.create_command_pool(
                &vk::CommandPoolCreateInfo::default().queue_family_index(family),
                None,
            )?;
            let command = device.allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(owner.pool)
                    .command_buffer_count(1),
            )?[0];
            let memory = instance.get_physical_device_memory_properties(physical);
            let (_color_owner, color) = attachment(
                device,
                &memory,
                vk::Format::R8G8B8A8_UNORM,
                vk::ImageUsageFlags::COLOR_ATTACHMENT,
                vk::ImageAspectFlags::COLOR,
                ClearValue::Color([1.0; 4]),
            )?;
            let (_depth_owner, depth) = attachment(
                device,
                &memory,
                vk::Format::D32_SFLOAT,
                vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
                vk::ImageAspectFlags::DEPTH,
                ClearValue::Depth(0.0),
            )?;
            const BYTES_PER_IMAGE: usize = (10 * 6 + 5 * 3) * 2 * 4;
            let mut readback = Readback {
                device,
                buffer: device.create_buffer(
                    &vk::BufferCreateInfo::default()
                        .size((2 * BYTES_PER_IMAGE) as u64)
                        .usage(vk::BufferUsageFlags::TRANSFER_DST),
                    None,
                )?,
                memory: vk::DeviceMemory::null(),
            };
            readback.memory = allocate(
                device,
                &memory,
                device.get_buffer_memory_requirements(readback.buffer),
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            )?;
            device.bind_buffer_memory(readback.buffer, readback.memory, 0)?;

            device.begin_command_buffer(command, &vk::CommandBufferBeginInfo::default())?; #[allow(unused_unsafe)] unsafe { sv_vkcore::vk_diag::mark_begin(command) };
            let whole_image = |aspect| {
                vk::ImageSubresourceRange::default()
                    .aspect_mask(aspect)
                    .level_count(2)
                    .layer_count(2)
            };
            let initial = [color, depth].map(|a| {
                vk::ImageMemoryBarrier::default()
                    .image(a.image)
                    .old_layout(vk::ImageLayout::UNDEFINED)
                    .new_layout(vk::ImageLayout::GENERAL)
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                    .subresource_range(whole_image(a.view_range.aspect_mask))
            });
            device.cmd_pipeline_barrier(
                command,
                vk::PipelineStageFlags::TOP_OF_PIPE,
                vk::PipelineStageFlags::TRANSFER,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &initial,
            );
            device.cmd_clear_color_image(
                command,
                color.image,
                color.layout,
                &vk::ClearColorValue {
                    float32: [0.0, 1.0, 0.0, 1.0],
                },
                &[whole_image(vk::ImageAspectFlags::COLOR)],
            );
            device.cmd_clear_depth_stencil_image(
                command,
                depth.image,
                depth.layout,
                &vk::ClearDepthStencilValue {
                    depth: 1.0,
                    stencil: 0,
                },
                &[whole_image(vk::ImageAspectFlags::DEPTH)],
            );
            let attachment_stages = vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT
                | vk::PipelineStageFlags::EARLY_FRAGMENT_TESTS
                | vk::PipelineStageFlags::LATE_FRAGMENT_TESTS;
            let attachment_writes = vk::AccessFlags::COLOR_ATTACHMENT_WRITE
                | vk::AccessFlags::DEPTH_STENCIL_ATTACHMENT_WRITE;
            let before = vk::MemoryBarrier::default()
                .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                .dst_access_mask(attachment_writes);
            device.cmd_pipeline_barrier(
                command,
                vk::PipelineStageFlags::TRANSFER,
                attachment_stages,
                vk::DependencyFlags::empty(),
                &[before],
                &[],
                &[],
            );
            let recording = ClearRecording {
                device,
                command_buffer: command,
                dynamic_rendering_enabled: true,
            };
            for coverage in [
                ClearCoverage::PartialPixels,
                ClearCoverage::PartialSamples,
                ClearCoverage::Unverified,
            ] {
                assert!(
                    record_full_attachment_clear(
                        &recording,
                        Some(&color),
                        Some(&ClearAttachment { coverage, ..depth })
                    )
                    .is_err()
                );
            }
            assert!(
                record_full_attachment_clear(
                    &recording,
                    Some(&ClearAttachment {
                        clear_range: color.clear_range.base_array_layer(0),
                        ..color
                    }),
                    None
                )
                .is_err()
            );
            record_full_attachment_clear(&recording, Some(&color), Some(&depth))?;
            let after = vk::MemoryBarrier::default()
                .src_access_mask(attachment_writes | vk::AccessFlags::TRANSFER_WRITE)
                .dst_access_mask(vk::AccessFlags::TRANSFER_READ);
            device.cmd_pipeline_barrier(
                command,
                attachment_stages | vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::TRANSFER,
                vk::DependencyFlags::empty(),
                &[after],
                &[],
                &[],
            );
            let mut offset = 0;
            let mut checks = Vec::new();
            for a in [color, depth] {
                for mip in 0..2 {
                    for layer in 0..2 {
                        let extent = vk::Extent3D {
                            width: BASE_EXTENT.width >> mip,
                            height: BASE_EXTENT.height >> mip,
                            depth: 1,
                        };
                        let subresource = vk::ImageSubresourceLayers::default()
                            .aspect_mask(a.view_range.aspect_mask)
                            .mip_level(mip)
                            .base_array_layer(layer)
                            .layer_count(1);
                        let region = vk::BufferImageCopy::default()
                            .buffer_offset(offset as u64)
                            .image_subresource(subresource)
                            .image_extent(extent);
                        device.cmd_copy_image_to_buffer(
                            command,
                            a.image,
                            a.layout,
                            readback.buffer,
                            &[region],
                        );
                        let end = offset + (extent.width * extent.height * 4) as usize;
                        let touched = mip == 1 && layer == 1;
                        let expected = match (a.value, touched) {
                            (ClearValue::Color(_), true) => [255; 4],
                            (ClearValue::Color(_), false) => [0, 255, 0, 255],
                            (ClearValue::Depth(_), true) => 0.0f32.to_le_bytes(),
                            (ClearValue::Depth(_), false) => 1.0f32.to_le_bytes(),
                        };
                        checks.push((offset..end, expected));
                        offset = end;
                    }
                }
            }
            let host = vk::MemoryBarrier::default()
                .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                .dst_access_mask(vk::AccessFlags::HOST_READ);
            device.cmd_pipeline_barrier(
                command,
                vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::HOST,
                vk::DependencyFlags::empty(),
                &[host],
                &[],
                &[],
            );
            device.end_command_buffer(command)?;
            let queue = device.get_device_queue(family, 0);
            device.queue_submit(
                queue,
                &[vk::SubmitInfo::default().command_buffers(&[command])],
                vk::Fence::null(),
            )?;
            device.queue_wait_idle(queue)?;
            let ptr = device.map_memory(
                readback.memory,
                0,
                offset as u64,
                vk::MemoryMapFlags::empty(),
            )?;
            let bytes = std::slice::from_raw_parts(ptr.cast::<u8>(), offset);
            let valid = checks.iter().all(|(range, expected)| {
                let (dwords, remaining) = bytes[range.clone()].as_chunks::<4>();
                remaining.is_empty() && dwords.iter().all(|pixel| pixel == expected)
            });
            device.unmap_memory(readback.memory);
            assert!(
                valid,
                "GPU color/depth readback differed from the selected clear or neighboring sentinels"
            );
            Ok(())
        }
    }
}
