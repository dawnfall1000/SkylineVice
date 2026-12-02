use crate::startup_font_atlas::AtlasUploadContext;
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::sync::Arc;

/// Logical texture descriptor at ELF 0x02D60259, shared by both mode-2 sites.
pub(crate) const JOB_IM_DESCRIPTION: [u8; 14] = [0x80, 0, 0x48, 0, 1, 0, 1, 0x29, 0, 0, 7, 0, 0, 0];
/// Tight seven-level R32F chain sized by 0x02D5FDE0 and zeroed at 0x02D60295.
pub(crate) const JOB_IM_SOURCE_BYTES: usize = 49_128;

const CHILD_COUNT: usize = 3;
const FORMAT: vk::Format = vk::Format::R32_SFLOAT;
const EXTENT: vk::Extent3D = vk::Extent3D {
    width: 128,
    height: 72,
    depth: 1,
};
const RANGE: vk::ImageSubresourceRange = vk::ImageSubresourceRange {
    aspect_mask: vk::ImageAspectFlags::COLOR,
    base_mip_level: 0,
    level_count: 7,
    base_array_layer: 0,
    layer_count: 1,
};
const USAGE: vk::ImageUsageFlags = vk::ImageUsageFlags::from_raw(
    vk::ImageUsageFlags::TRANSFER_DST.as_raw() | vk::ImageUsageFlags::SAMPLED.as_raw(),
);

/// One published group, at either ELF 0x0B9C7D58 or 0x0B9C7D60. The CPU
/// writer at 0x0625A430 selects the group and updates the active child's mip
/// chain. The binding at 0x009331D1 selects a child and uses its sampled
/// view. Keep this owner in every submission that references a child.
pub(crate) struct JobImTextures {
    children: [JobImTexture; CHILD_COUNT],
}

impl JobImTextures {
    /// The caller resolves the title epoch and group independently.
    pub(crate) fn select(&self, frame_serial: u32) -> &JobImTexture {
        &self.children[(frame_serial % CHILD_COUNT as u32) as usize]
    }
}

pub(crate) struct JobImTexture {
    device: Device,
    image: vk::Image,
    memory: vk::DeviceMemory,
    view: vk::ImageView,
}

impl JobImTexture {
    pub(crate) fn image(&self) -> vk::Image {
        self.image
    }

    pub(crate) fn sampled_view(&self) -> vk::ImageView {
        self.view
    }

    pub(crate) fn range(&self) -> vk::ImageSubresourceRange {
        RANGE
    }

    unsafe fn create(device: &Device, memory: &vk::PhysicalDeviceMemoryProperties) -> Result<Self> {
        unsafe {
            let image = device
                .create_image(
                    &vk::ImageCreateInfo::default()
                        .image_type(vk::ImageType::TYPE_2D)
                        .format(FORMAT)
                        .extent(EXTENT)
                        .mip_levels(RANGE.level_count)
                        .array_layers(RANGE.layer_count)
                        .samples(vk::SampleCountFlags::TYPE_1)
                        .tiling(vk::ImageTiling::OPTIMAL)
                        .usage(USAGE),
                    None,
                )
                .context("create job im child image")?;
            let mut child = Self {
                device: device.clone(),
                image,
                memory: vk::DeviceMemory::null(),
                view: vk::ImageView::null(),
            };
            let requirements = device.get_image_memory_requirements(image);
            let memory_type = memory
                .memory_types_as_slice()
                .iter()
                .enumerate()
                .position(|(index, candidate)| {
                    requirements.memory_type_bits & (1 << index) != 0
                        && candidate
                            .property_flags
                            .contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
                })
                .context("find device-local memory for job im child")?;
            let mut dedicated = vk::MemoryDedicatedAllocateInfo::default().image(image);
            child.memory = device
                .allocate_memory(
                    &vk::MemoryAllocateInfo::default()
                        .allocation_size(requirements.size)
                        .memory_type_index(memory_type as u32)
                        .push_next(&mut dedicated),
                    None,
                )
                .context("allocate job im child memory")?;
            device
                .bind_image_memory(image, child.memory, 0)
                .context("bind job im child memory")?;
            child.view = device
                .create_image_view(
                    &vk::ImageViewCreateInfo::default()
                        .image(image)
                        .view_type(vk::ImageViewType::TYPE_2D)
                        .format(FORMAT)
                        .subresource_range(RANGE),
                    None,
                )
                .context("create job im child sampled view")?;
            Ok(child)
        }
    }
}

impl Drop for JobImTexture {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_image_view(self.view, None);
            self.device.destroy_image(self.image, None);
            self.device.free_memory(self.memory, None);
        }
    }
}

/// Implements one flags-2 call to 0x02D603C0. Its factory at 0x08542170
/// creates three independently allocated children with sampled usage (8).
/// On a child allocation failure the title destroys preceding children and
/// clears the slots. Return None so the caller can apply its original failure
/// handling. Other errors identify an unsupported input or a renderer failure.
/// The scratch source remains borrowed, and success returns all seven mips of
/// each child in SHADER_READ_ONLY_OPTIMAL, with their initialization complete.
///
/// # Safety
/// Keep the Vulkan device live through child destruction and serialize host
/// access to the graphics queue. Retain the returned owner through every GPU
/// use. Consumers must track the actual access and layout after each use.
pub(crate) unsafe fn create_job_im_textures(
    context: &AtlasUploadContext<'_>,
    description: [u8; 14],
    source: &[u8],
) -> Result<Option<Arc<JobImTextures>>> {
    ensure!(
        description == JOB_IM_DESCRIPTION,
        "unsupported mode-2 job im texture description {description:02x?}"
    );
    ensure!(
        source.len() == JOB_IM_SOURCE_BYTES && source.iter().all(|&byte| byte == 0),
        "unsupported mode-2 job im texture source"
    );

    let limits = unsafe {
        context
            .instance
            .get_physical_device_image_format_properties(
                context.physical_device,
                FORMAT,
                vk::ImageType::TYPE_2D,
                vk::ImageTiling::OPTIMAL,
                USAGE,
                vk::ImageCreateFlags::empty(),
            )
    }
    .context("query job im texture format support")?;
    ensure!(
        limits.max_extent.width >= EXTENT.width
            && limits.max_extent.height >= EXTENT.height
            && limits.max_extent.depth >= EXTENT.depth
            && limits.max_mip_levels >= RANGE.level_count
            && limits.max_array_layers >= RANGE.layer_count
            && limits.sample_counts.contains(vk::SampleCountFlags::TYPE_1),
        "Vulkan image limits do not support mode-2 job im textures"
    );
    let memory = unsafe {
        context
            .instance
            .get_physical_device_memory_properties(context.physical_device)
    };
    let mut children = Vec::with_capacity(CHILD_COUNT);
    for _ in 0..CHILD_COUNT {
        match unsafe { JobImTexture::create(context.device, &memory) } {
            Ok(child) => children.push(child),
            Err(error)
                if matches!(
                    error.downcast_ref::<vk::Result>().copied(),
                    Some(
                        vk::Result::ERROR_OUT_OF_HOST_MEMORY
                            | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                            | vk::Result::ERROR_TOO_MANY_OBJECTS
                    )
                ) =>
            {
                return Ok(None);
            }
            Err(error) => return Err(error),
        }
    }
    let textures = JobImTextures {
        children: children
            .try_into()
            .ok()
            .context("incorrect mode-2 job im child count")?,
    };
    let init = unsafe { InitCommands::create(context) }?;
    unsafe { init.submit(context.graphics_queue, &textures.children) }?;
    let waited = unsafe {
        context
            .device
            .wait_for_fences(&[init.fence], true, u64::MAX)
    };
    if let Err(error) = waited {
        if error != vk::Result::ERROR_DEVICE_LOST {
            // The submission may still reference both owners. On an uncertain
            // wait failure leave their Vulkan objects with the process device.
            std::mem::forget(init);
            std::mem::forget(textures);
        }
        return Err(error).context("wait for job im texture initialization");
    }
    Ok(Some(Arc::new(textures)))
}

struct InitCommands<'a> {
    device: &'a Device,
    pool: vk::CommandPool,
    fence: vk::Fence,
}

impl<'a> InitCommands<'a> {
    unsafe fn create(context: &AtlasUploadContext<'a>) -> Result<Self> {
        let device = context.device;
        let pool = unsafe {
            device.create_command_pool(
                &vk::CommandPoolCreateInfo::default()
                    .queue_family_index(context.graphics_family)
                    .flags(vk::CommandPoolCreateFlags::TRANSIENT),
                None,
            )
        }
        .context("create job im initialization command pool")?;
        let mut init = Self {
            device,
            pool,
            fence: vk::Fence::null(),
        };
        init.fence = unsafe { device.create_fence(&vk::FenceCreateInfo::default(), None) }
            .context("create job im initialization fence")?;
        Ok(init)
    }

    unsafe fn submit(
        &self,
        queue: vk::Queue,
        children: &[JobImTexture; CHILD_COUNT],
    ) -> Result<()> {
        let device = self.device;
        unsafe {
            let commands = device
                .allocate_command_buffers(
                    &vk::CommandBufferAllocateInfo::default()
                        .command_pool(self.pool)
                        .level(vk::CommandBufferLevel::PRIMARY)
                        .command_buffer_count(1),
                )
                .context("allocate job im initialization command buffer")?;
            let command = commands[0];
            device
                .begin_command_buffer(
                    command,
                    &vk::CommandBufferBeginInfo::default()
                        .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
                )
                .context("begin job im initialization command buffer")?;
            let before_clear = children.each_ref().map(|child| {
                vk::ImageMemoryBarrier::default()
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .image(child.image)
                    .subresource_range(RANGE)
                    .old_layout(vk::ImageLayout::UNDEFINED)
                    .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                    .dst_access_mask(vk::AccessFlags::TRANSFER_WRITE)
            });
            device.cmd_pipeline_barrier(
                command,
                vk::PipelineStageFlags::TOP_OF_PIPE,
                vk::PipelineStageFlags::TRANSFER,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &before_clear,
            );
            for child in children {
                device.cmd_clear_color_image(
                    command,
                    child.image,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    &vk::ClearColorValue { float32: [0.0; 4] },
                    &[RANGE],
                );
            }
            let after_clear = before_clear.map(|barrier| {
                barrier
                    .old_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                    .new_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
                    .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                    .dst_access_mask(vk::AccessFlags::SHADER_READ)
            });
            device.cmd_pipeline_barrier(
                command,
                vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::ALL_COMMANDS,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &after_clear,
            );
            device
                .end_command_buffer(command)
                .context("end job im initialization command buffer")?;
            device
                .queue_submit(
                    queue,
                    &[vk::SubmitInfo::default().command_buffers(&commands)],
                    self.fence,
                )
                .context("submit job im texture initialization")
        }
    }
}

impl Drop for InitCommands<'_> {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_fence(self.fence, None);
            self.device.destroy_command_pool(self.pool, None);
        }
    }
}
