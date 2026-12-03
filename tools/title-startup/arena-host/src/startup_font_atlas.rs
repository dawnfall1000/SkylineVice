use anyhow::{Result, ensure};
use ash::vk;

#[allow(unused_imports)] // Compatibility for callers owned by parallel changes.
pub(crate) use crate::vk_buffers::OwnedBuffer;
use crate::vk_upload::{ImageUploadContext, PendingSampledImage, SampledImage};

const ATLAS_WIDTH: u32 = 256;
const ATLAS_HEIGHT: u32 = 128;
const ATLAS_BYTES: usize = (ATLAS_WIDTH * ATLAS_HEIGHT) as usize;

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

/// Apply the title's atlas shape/format contract before allocating generic GPU resources.
///
/// # Safety
/// The upload context must satisfy `ImageUploadContext::upload_r8`'s Vulkan
/// device and queue lifetime/serialization requirements.
pub(crate) unsafe fn upload_font_atlas(
    context: &ImageUploadContext<'_>,
    pixels: &[u8],
) -> Result<PendingFontAtlas> {
    unsafe {
        upload_with_usage(
            context,
            vk::Format::R8_UNORM,
            vk::Extent2D {
                width: ATLAS_WIDTH,
                height: ATLAS_HEIGHT,
            },
            pixels,
            vk::ImageUsageFlags::empty(),
        )
    }
}

unsafe fn upload_with_usage(
    context: &ImageUploadContext<'_>,
    format: vk::Format,
    extent: vk::Extent2D,
    pixels: &[u8],
    usage: vk::ImageUsageFlags,
) -> Result<PendingFontAtlas> {
    validate_input(format, extent, pixels.len())?;
    unsafe {
        context
            .upload_r8(extent, pixels, usage)
            .map(PendingFontAtlas)
    }
}

pub(crate) struct PendingFontAtlas(PendingSampledImage);

impl PendingFontAtlas {
    pub(crate) fn wait_for_capture(&self) -> Result<()> {
        self.0
            .wait(5_000_000_000)
            .map_err(|error| error.context("wait for title atlas capture fence"))
    }

    pub(crate) fn try_finish(&mut self) -> Result<Option<FontAtlas>> {
        self.0.try_finish().map(|image| image.map(FontAtlas))
    }
}

pub(crate) struct FontAtlas(SampledImage);

impl FontAtlas {
    pub(crate) fn sampled_view(&self) -> vk::ImageView {
        self.0.sampled_view()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vk_upload::{copy_region, image_barrier};
    use anyhow::Context;
    use ash::Entry;
    use ash::{Device, Instance};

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
            let context = ImageUploadContext {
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
                upload_with_usage(
                    &context,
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
            assert!(pending.0.is_retired());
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
            let to_readback = image_barrier(atlas.0.image())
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
                atlas.0.image(),
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                readback.handle(),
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
            ensure!(
                readback.readback_matches(&pixels())?,
                "synthetic font atlas GPU readback differs from source"
            );

            // Exercise the production usage and abandoned-upload cleanup.
            drop(upload_font_atlas(&context, &pixels())?);
            Ok(())
        }
    }
}
