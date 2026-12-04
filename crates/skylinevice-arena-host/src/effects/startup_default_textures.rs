use crate::vk_upload::ImageUploadContext;
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};

pub(crate) struct DefaultTextureInput<'a> {
    pub format: vk::Format,
    pub extent: vk::Extent2D,
    pub pixels: &'a [u8],
}

#[derive(Clone, Copy)]
pub(crate) enum SampledDefaultTextureShape {
    D1,
    /// One-dimensional R8 storage exposed as an alpha-only sampled view.
    D1Alpha,
    D2,
    D3,
    D2Array(u32),
    Cube,
    /// Number of cubes. Each cube occupies six consecutive layers.
    CubeArray(u32),
}

pub(crate) struct SampledDefaultTextureInput<'a> {
    pub format: vk::Format,
    pub extent: vk::Extent3D,
    pub shape: SampledDefaultTextureShape,
    pub pixels: &'a [u8],
}

/// Upload tightly packed, one-mip, one-layer 2D color images.
///
/// # Safety
/// The context's handles must belong to the same live Vulkan 1.1+ device.
/// Serialize host access to its graphics queue. Keep the device live until the
/// upload and images are destroyed. Use the images on this queue and retire all
/// GPU uses before drop.
pub(crate) unsafe fn upload_default_textures(
    context: &ImageUploadContext<'_>,
    inputs: &[DefaultTextureInput<'_>],
) -> Result<PendingDefaultTextures> {
    let inputs: Vec<_> = inputs
        .iter()
        .map(|input| SampledDefaultTextureInput {
            format: input.format,
            extent: vk::Extent3D {
                width: input.extent.width,
                height: input.extent.height,
                depth: 1,
            },
            shape: SampledDefaultTextureShape::D2,
            pixels: input.pixels,
        })
        .collect();
    unsafe { upload_sampled_default_textures(context, &inputs) }
}

/// Upload tightly packed, one-mip sampled color images in the supplied order.
///
/// # Safety
/// The handles must belong to the same live Vulkan 1.1+ device. Serialize host
/// access to the graphics queue and keep the device live until the upload and
/// images are destroyed. Use the images on this queue and retire all GPU uses
/// before drop.
pub(crate) unsafe fn upload_sampled_default_textures(
    context: &ImageUploadContext<'_>,
    inputs: &[SampledDefaultTextureInput<'_>],
) -> Result<PendingDefaultTextures> {
    unsafe { upload_sampled_default_textures_with_cube_arrays(context, inputs, false) }
}

/// Upload sampled color images, accepting cube arrays when enabled by the caller.
///
/// # Safety
/// The queue, device and resource lifetime requirements of
/// `upload_sampled_default_textures` apply. If `image_cube_array_enabled` is true,
/// `context.device` must have been created with `imageCubeArray` enabled.
pub(crate) unsafe fn upload_sampled_default_textures_with_cube_arrays(
    context: &ImageUploadContext<'_>,
    inputs: &[SampledDefaultTextureInput<'_>],
    image_cube_array_enabled: bool,
) -> Result<PendingDefaultTextures> {
    unsafe {
        upload(
            context,
            inputs,
            image_cube_array_enabled,
            vk::ImageUsageFlags::empty(),
        )
    }
}

const RANGE: vk::ImageSubresourceRange = vk::ImageSubresourceRange {
    aspect_mask: vk::ImageAspectFlags::COLOR,
    base_mip_level: 0,
    level_count: 1,
    base_array_layer: 0,
    layer_count: 1,
};

fn copy_region(offset: usize, extent: vk::Extent3D, layers: u32) -> vk::BufferImageCopy {
    vk::BufferImageCopy::default()
        .buffer_offset(offset as u64)
        .image_subresource(
            vk::ImageSubresourceLayers::default()
                .aspect_mask(RANGE.aspect_mask)
                .layer_count(layers),
        )
        .image_extent(extent)
}

impl SampledDefaultTextureShape {
    fn image_types(&self) -> (vk::ImageType, vk::ImageViewType) {
        match self {
            Self::D1 | Self::D1Alpha => (vk::ImageType::TYPE_1D, vk::ImageViewType::TYPE_1D),
            Self::D2 => (vk::ImageType::TYPE_2D, vk::ImageViewType::TYPE_2D),
            Self::D3 => (vk::ImageType::TYPE_3D, vk::ImageViewType::TYPE_3D),
            Self::D2Array(_) => (vk::ImageType::TYPE_2D, vk::ImageViewType::TYPE_2D_ARRAY),
            Self::Cube => (vk::ImageType::TYPE_2D, vk::ImageViewType::CUBE),
            Self::CubeArray(_) => (vk::ImageType::TYPE_2D, vk::ImageViewType::CUBE_ARRAY),
        }
    }

    fn layers(self) -> Result<u32> {
        Ok(match self {
            Self::D2Array(layers) => layers,
            Self::Cube => 6,
            Self::CubeArray(cubes) => cubes
                .checked_mul(6)
                .context("startup texture cube-array layer count overflow")?,
            Self::D1 | Self::D1Alpha | Self::D2 | Self::D3 => 1,
        })
    }

    fn flags(self) -> vk::ImageCreateFlags {
        match self {
            Self::Cube | Self::CubeArray(_) => vk::ImageCreateFlags::CUBE_COMPATIBLE,
            _ => vk::ImageCreateFlags::empty(),
        }
    }

    fn components(self) -> vk::ComponentMapping {
        if matches!(self, Self::D1Alpha) {
            return vk::ComponentMapping {
                r: vk::ComponentSwizzle::ZERO,
                g: vk::ComponentSwizzle::ZERO,
                b: vk::ComponentSwizzle::ZERO,
                a: vk::ComponentSwizzle::R,
            };
        }
        vk::ComponentMapping::default()
    }
}

impl SampledDefaultTextureInput<'_> {
    fn validate(&self) -> Result<u32> {
        use SampledDefaultTextureShape::*;
        let texel_bytes = match (self.shape, self.format) {
            (D1Alpha, vk::Format::R8_UNORM) => 1,
            (D1Alpha, _) => anyhow::bail!("alpha-only startup texture requires R8_UNORM"),
            (
                _,
                vk::Format::R8G8B8A8_UNORM
                | vk::Format::R8G8B8A8_SRGB
                | vk::Format::R8G8B8A8_UINT
                | vk::Format::R32_SFLOAT,
            ) => 4,
            _ => anyhow::bail!("unsupported startup texture format {:?}", self.format),
        };
        let vk::Extent3D {
            width,
            height,
            depth,
        } = self.extent;
        ensure!(
            width > 0 && height > 0 && depth > 0,
            "empty startup texture extent"
        );
        let layers = self.shape.layers()?;
        let valid_shape = match self.shape {
            D1 | D1Alpha => height == 1 && depth == 1,
            D2 | D2Array(_) => depth == 1,
            D3 => true,
            Cube | CubeArray(_) => depth == 1 && width == height,
        };
        ensure!(
            valid_shape && layers > 0,
            "invalid dimensions or layers for startup texture shape"
        );
        let bytes = (width as usize)
            .checked_mul(height as usize)
            .and_then(|texels| texels.checked_mul(depth as usize))
            .and_then(|texels| texels.checked_mul(layers as usize))
            .and_then(|texels| texels.checked_mul(texel_bytes))
            .context("startup texture byte count overflow")?;
        ensure!(
            self.pixels.len() == bytes,
            "startup texture needs {bytes} tightly packed bytes, got {}",
            self.pixels.len()
        );
        Ok(layers)
    }
}

unsafe fn upload(
    context: &ImageUploadContext<'_>,
    inputs: &[SampledDefaultTextureInput<'_>],
    image_cube_array_enabled: bool,
    extra_usage: vk::ImageUsageFlags,
) -> Result<PendingDefaultTextures> {
    ensure!(!inputs.is_empty(), "empty startup texture upload");
    let device = context.device;
    let usage = vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::SAMPLED | extra_usage;
    let mut copies = Vec::with_capacity(inputs.len());
    let mut bytes = 0_usize;
    for (index, input) in inputs.iter().enumerate() {
        let layers = input
            .validate()
            .with_context(|| format!("startup texture {index}"))?;
        ensure!(
            !matches!(input.shape, SampledDefaultTextureShape::CubeArray(_))
                || image_cube_array_enabled,
            "startup texture {index} requires imageCubeArray enabled on the logical device"
        );
        let limits = unsafe {
            context
                .instance
                .get_physical_device_image_format_properties(
                    context.physical_device,
                    input.format,
                    input.shape.image_types().0,
                    vk::ImageTiling::OPTIMAL,
                    usage,
                    input.shape.flags(),
                )
        }
        .with_context(|| {
            format!("sampled transfer destination support for startup texture {index}")
        })?;
        ensure!(
            input.extent.width <= limits.max_extent.width
                && input.extent.height <= limits.max_extent.height
                && input.extent.depth <= limits.max_extent.depth
                && layers <= limits.max_array_layers
                && input.pixels.len() as u64 <= limits.max_resource_size
                && limits.sample_counts.contains(vk::SampleCountFlags::TYPE_1),
            "startup texture {index} exceeds Vulkan image limits"
        );
        // A byte-sized preceding copy may leave the next four-byte block unaligned.
        bytes = bytes
            .checked_next_multiple_of(4)
            .context("startup texture staging alignment overflow")?;
        copies.push(copy_region(bytes, input.extent, layers));
        bytes = bytes
            .checked_add(input.pixels.len())
            .context("startup texture staging size overflow")?;
    }
    ensure!(
        bytes <= isize::MAX as usize,
        "startup texture staging exceeds addressable size"
    );

    unsafe {
        let memory = context
            .instance
            .get_physical_device_memory_properties(context.physical_device);
        let mut batch = PendingDefaultTextures {
            device: device.clone(),
            images: Vec::with_capacity(inputs.len()),
            staging: None,
            pool: vk::CommandPool::null(),
            fence: vk::Fence::null(),
            submitted: false,
        };
        for (input, copy) in inputs.iter().zip(&copies) {
            batch.images.push(DefaultTexture::create(
                device,
                &memory,
                input,
                usage,
                copy.image_subresource.layer_count,
            )?);
        }
        let staging = HostBuffer::create(
            device,
            &memory,
            bytes as u64,
            vk::BufferUsageFlags::TRANSFER_SRC,
        )?;
        staging.map(true, |mapped| {
            for (input, copy) in inputs.iter().zip(&copies) {
                std::ptr::copy_nonoverlapping(
                    input.pixels.as_ptr(),
                    mapped.add(copy.buffer_offset as usize),
                    input.pixels.len(),
                );
            }
        })?;
        let buffer = staging.handle;
        batch.staging = Some(staging);
        batch.pool = device.create_command_pool(
            &vk::CommandPoolCreateInfo::default()
                .queue_family_index(context.graphics_family)
                .flags(vk::CommandPoolCreateFlags::TRANSIENT),
            None,
        )?;
        let command = begin_command(device, batch.pool)?;
        let to_transfer: Vec<_> = batch
            .images
            .iter()
            .map(|texture| {
                texture
                    .barrier(
                        vk::ImageLayout::UNDEFINED,
                        vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    )
                    .dst_access_mask(vk::AccessFlags::TRANSFER_WRITE)
            })
            .collect();
        device.cmd_pipeline_barrier(
            command,
            vk::PipelineStageFlags::TOP_OF_PIPE,
            vk::PipelineStageFlags::TRANSFER,
            vk::DependencyFlags::empty(),
            &[],
            &[],
            &to_transfer,
        );
        for (texture, copy) in batch.images.iter().zip(&copies) {
            device.cmd_copy_buffer_to_image(
                command,
                buffer,
                texture.image,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                std::slice::from_ref(copy),
            );
        }
        let to_sample: Vec<_> = batch
            .images
            .iter()
            .map(|texture| {
                texture
                    .barrier(
                        vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                        vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                    )
                    .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                    .dst_access_mask(vk::AccessFlags::SHADER_READ)
            })
            .collect();
        device.cmd_pipeline_barrier(
            command,
            vk::PipelineStageFlags::TRANSFER,
            vk::PipelineStageFlags::ALL_COMMANDS,
            vk::DependencyFlags::empty(),
            &[],
            &[],
            &to_sample,
        );
        device.end_command_buffer(command)?;
        batch.fence = device.create_fence(&vk::FenceCreateInfo::default(), None)?;
        device
            .queue_submit(
                context.graphics_queue,
                &[vk::SubmitInfo::default().command_buffers(&[command])],
                batch.fence,
            )
            .context("submit startup sampled texture batch")?;
        batch.submitted = true;
        Ok(batch)
    }
}

unsafe fn begin_command(device: &Device, pool: vk::CommandPool) -> Result<vk::CommandBuffer> {
    unsafe {
        let command = device.allocate_command_buffers(
            &vk::CommandBufferAllocateInfo::default()
                .command_pool(pool)
                .level(vk::CommandBufferLevel::PRIMARY)
                .command_buffer_count(1),
        )?[0];
        device.begin_command_buffer(
            command,
            &vk::CommandBufferBeginInfo::default()
                .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
        )?;
        Ok(command)
    }
}

pub(crate) struct PendingDefaultTextures {
    device: Device,
    images: Vec<DefaultTexture>,
    staging: Option<HostBuffer>,
    pool: vk::CommandPool,
    fence: vk::Fence,
    submitted: bool,
}

impl PendingDefaultTextures {
    /// Poll the real submission fence. A successful poll yields the images once.
    pub(crate) fn try_finish(&mut self) -> Result<Option<Vec<DefaultTexture>>> {
        if !self.submitted
            || !unsafe { self.device.get_fence_status(self.fence) }
                .context("poll startup sampled texture fence")?
        {
            return Ok(None);
        }
        Ok(Some(self.take_completed()))
    }

    /// Wait for a producer that must finish its texture before returning.
    pub(crate) fn wait(mut self) -> Result<Vec<DefaultTexture>> {
        ensure!(self.submitted, "missing startup sampled texture submission");
        unsafe { self.device.wait_for_fences(&[self.fence], true, u64::MAX) }
            .context("wait for startup sampled texture upload")?;
        Ok(self.take_completed())
    }

    fn take_completed(&mut self) -> Vec<DefaultTexture> {
        self.retire_commands();
        std::mem::take(&mut self.images)
    }

    fn retire_commands(&mut self) {
        unsafe {
            self.device.destroy_command_pool(self.pool, None);
            self.device.destroy_fence(self.fence, None);
        }
        self.pool = vk::CommandPool::null();
        self.fence = vk::Fence::null();
        self.staging = None;
        self.submitted = false;
    }
}

impl Drop for PendingDefaultTextures {
    fn drop(&mut self) {
        if self.submitted {
            let result = unsafe { self.device.wait_for_fences(&[self.fence], true, u64::MAX) };
            if !matches!(result, Ok(()) | Err(vk::Result::ERROR_DEVICE_LOST)) {
                // Completion is unknown. Keep in-flight resources for device teardown.
                std::mem::forget(std::mem::take(&mut self.images));
                std::mem::forget(self.staging.take());
                return;
            }
        }
        self.retire_commands();
    }
}

pub(crate) struct DefaultTexture {
    device: Device,
    image: vk::Image,
    memory: vk::DeviceMemory,
    view: vk::ImageView,
    range: vk::ImageSubresourceRange,
}

impl DefaultTexture {
    pub(crate) fn sampled_view(&self) -> vk::ImageView {
        self.view
    }

    pub(crate) fn image(&self) -> vk::Image {
        self.image
    }

    /// Device that owns the image and view (borrowed by the image-family registry, r53-z1).
    pub(crate) fn device(&self) -> &Device {
        &self.device
    }

    unsafe fn create(
        device: &Device,
        memory: &vk::PhysicalDeviceMemoryProperties,
        input: &SampledDefaultTextureInput<'_>,
        usage: vk::ImageUsageFlags,
        layers: u32,
    ) -> Result<Self> {
        let (image_type, view_type) = input.shape.image_types();
        let range = RANGE.layer_count(layers);
        unsafe {
            Self::create_sampled(
                device,
                memory,
                &vk::ImageCreateInfo::default()
                    .flags(input.shape.flags())
                    .image_type(image_type)
                    .format(input.format)
                    .extent(input.extent)
                    .mip_levels(1)
                    .array_layers(range.layer_count)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .tiling(vk::ImageTiling::OPTIMAL)
                    .usage(usage)
                    .sharing_mode(vk::SharingMode::EXCLUSIVE)
                    .initial_layout(vk::ImageLayout::UNDEFINED),
                vk::ImageViewCreateInfo::default()
                    .view_type(view_type)
                    .format(input.format)
                    .components(input.shape.components())
                    .subresource_range(range),
            )
        }
    }

    /// Create a texture and view using the renderer's device-local allocator.
    /// The caller validates image support and compatible view geometry.
    pub(crate) unsafe fn create_sampled(
        device: &Device,
        memory: &vk::PhysicalDeviceMemoryProperties,
        image_info: &vk::ImageCreateInfo<'_>,
        view_info: vk::ImageViewCreateInfo<'_>,
    ) -> Result<Self> {
        unsafe {
            let image = device
                .create_image(image_info, None)
                .context("create startup sampled texture")?;
            let mut resource = Self {
                device: device.clone(),
                image,
                memory: vk::DeviceMemory::null(),
                view: vk::ImageView::null(),
                range: view_info.subresource_range,
            };
            let requirements = device.get_image_memory_requirements(image);
            let (index, _) =
                memory_type(memory, requirements, vk::MemoryPropertyFlags::DEVICE_LOCAL)?;
            let mut dedicated = vk::MemoryDedicatedAllocateInfo::default().image(image);
            resource.memory = device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(requirements.size)
                    .memory_type_index(index)
                    .push_next(&mut dedicated),
                None,
            )?;
            device.bind_image_memory(image, resource.memory, 0)?;
            resource.view = device
                .create_image_view(&view_info.image(image), None)
                .context("create startup sampled texture view")?;
            Ok(resource)
        }
    }

    fn barrier(
        &self,
        before: vk::ImageLayout,
        after: vk::ImageLayout,
    ) -> vk::ImageMemoryBarrier<'static> {
        vk::ImageMemoryBarrier::default()
            .image(self.image)
            .subresource_range(self.range)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .old_layout(before)
            .new_layout(after)
    }
}

impl Drop for DefaultTexture {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_image_view(self.view, None);
            self.device.destroy_image(self.image, None);
            self.device.free_memory(self.memory, None);
        }
    }
}

struct HostBuffer {
    device: Device,
    handle: vk::Buffer,
    memory: vk::DeviceMemory,
    coherent: bool,
}

impl HostBuffer {
    unsafe fn create(
        device: &Device,
        memory: &vk::PhysicalDeviceMemoryProperties,
        size: u64,
        usage: vk::BufferUsageFlags,
    ) -> Result<Self> {
        unsafe {
            let handle = device.create_buffer(
                &vk::BufferCreateInfo::default()
                    .size(size)
                    .usage(usage)
                    .sharing_mode(vk::SharingMode::EXCLUSIVE),
                None,
            )?;
            let mut resource = Self {
                device: device.clone(),
                handle,
                memory: vk::DeviceMemory::null(),
                coherent: false,
            };
            let requirements = device.get_buffer_memory_requirements(handle);
            let (index, properties) =
                memory_type(memory, requirements, vk::MemoryPropertyFlags::HOST_VISIBLE)?;
            let mut dedicated = vk::MemoryDedicatedAllocateInfo::default().buffer(handle);
            resource.memory = device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(requirements.size)
                    .memory_type_index(index)
                    .push_next(&mut dedicated),
                None,
            )?;
            device.bind_buffer_memory(handle, resource.memory, 0)?;
            resource.coherent = properties.contains(vk::MemoryPropertyFlags::HOST_COHERENT);
            Ok(resource)
        }
    }

    unsafe fn map(&self, write: bool, access: impl FnOnce(*mut u8)) -> Result<()> {
        let device = &self.device;
        unsafe {
            let mapped =
                device.map_memory(self.memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty())?;
            let range = [vk::MappedMemoryRange::default()
                .memory(self.memory)
                .size(vk::WHOLE_SIZE)];
            let result = (|| {
                if !write && !self.coherent {
                    device.invalidate_mapped_memory_ranges(&range)?;
                }
                access(mapped.cast());
                if write && !self.coherent {
                    device.flush_mapped_memory_ranges(&range)?;
                }
                Ok(())
            })();
            device.unmap_memory(self.memory);
            result
        }
    }
}

impl Drop for HostBuffer {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_buffer(self.handle, None);
            self.device.free_memory(self.memory, None);
        }
    }
}

fn memory_type(
    memory: &vk::PhysicalDeviceMemoryProperties,
    requirements: vk::MemoryRequirements,
    required: vk::MemoryPropertyFlags,
) -> Result<(u32, vk::MemoryPropertyFlags)> {
    let excluded = vk::MemoryPropertyFlags::PROTECTED
        | vk::MemoryPropertyFlags::LAZILY_ALLOCATED
        | vk::MemoryPropertyFlags::DEVICE_COHERENT_AMD;
    memory
        .memory_types_as_slice()
        .iter()
        .enumerate()
        .filter(|(index, ty)| {
            requirements.memory_type_bits & (1 << index) != 0
                && ty.property_flags.contains(required)
                && !ty.property_flags.intersects(excluded)
        })
        .max_by_key(|(_, ty)| {
            required.contains(vk::MemoryPropertyFlags::HOST_VISIBLE)
                && ty
                    .property_flags
                    .contains(vk::MemoryPropertyFlags::HOST_COHERENT)
        })
        .map(|(index, ty)| (index as u32, ty.property_flags))
        .context("no compatible startup texture memory type")
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::{Entry, Instance};
    use std::time::{Duration, Instant};

    fn extent(width: u32, height: u32, depth: u32) -> vk::Extent3D {
        vk::Extent3D {
            width,
            height,
            depth,
        }
    }

    #[test]
    fn rejects_unsupported_formats_shapes_and_source_lengths() {
        let valid = SampledDefaultTextureInput {
            format: vk::Format::R8G8B8A8_UNORM,
            extent: extent(1, 1, 1),
            shape: SampledDefaultTextureShape::D2,
            pixels: &[13, 37, 61, 127],
        };
        assert!(valid.validate().is_ok());
        for invalid in [
            SampledDefaultTextureInput {
                format: vk::Format::BC1_RGBA_UNORM_BLOCK,
                ..valid
            },
            SampledDefaultTextureInput {
                format: vk::Format::D32_SFLOAT,
                ..valid
            },
            SampledDefaultTextureInput {
                extent: extent(0, 1, 1),
                ..valid
            },
            SampledDefaultTextureInput {
                extent: extent(1, 1, 2),
                ..valid
            },
            SampledDefaultTextureInput {
                extent: extent(u32::MAX, u32::MAX, 1),
                ..valid
            },
            SampledDefaultTextureInput {
                pixels: &[13, 37, 61],
                ..valid
            },
            SampledDefaultTextureInput {
                pixels: &[13, 37, 61, 127, 0],
                ..valid
            },
            SampledDefaultTextureInput {
                extent: extent(1, 1, 2),
                shape: SampledDefaultTextureShape::D3,
                ..valid
            },
            SampledDefaultTextureInput {
                extent: extent(1, 2, 1),
                shape: SampledDefaultTextureShape::D1,
                ..valid
            },
            SampledDefaultTextureInput {
                shape: SampledDefaultTextureShape::D2Array(0),
                ..valid
            },
            SampledDefaultTextureInput {
                extent: extent(1, 2, 1),
                shape: SampledDefaultTextureShape::Cube,
                ..valid
            },
            SampledDefaultTextureInput {
                shape: SampledDefaultTextureShape::Cube,
                ..valid
            },
        ] {
            assert!(invalid.validate().is_err());
        }
    }

    #[test]
    fn validates_cube_array_faces_and_source_size() {
        let pixels = [0; 48];
        let valid = SampledDefaultTextureInput {
            format: vk::Format::R8G8B8A8_UNORM,
            extent: extent(1, 1, 1),
            shape: SampledDefaultTextureShape::CubeArray(2),
            pixels: &pixels,
        };
        assert_eq!(valid.validate().unwrap(), 12);
        assert_eq!(
            valid.shape.image_types(),
            (vk::ImageType::TYPE_2D, vk::ImageViewType::CUBE_ARRAY)
        );
        assert_eq!(valid.shape.flags(), vk::ImageCreateFlags::CUBE_COMPATIBLE);
        for invalid in [
            SampledDefaultTextureInput {
                shape: SampledDefaultTextureShape::CubeArray(0),
                ..valid
            },
            SampledDefaultTextureInput {
                shape: SampledDefaultTextureShape::CubeArray(u32::MAX / 6 + 1),
                ..valid
            },
            SampledDefaultTextureInput {
                extent: extent(1, 2, 1),
                ..valid
            },
            SampledDefaultTextureInput {
                extent: extent(1, 1, 2),
                ..valid
            },
            SampledDefaultTextureInput {
                pixels: &pixels[..24],
                ..valid
            },
        ] {
            assert!(invalid.validate().is_err());
        }
    }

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

    #[test]
    fn gpu_batch_round_trips_texels_and_retires_staging() -> Result<()> {
        unsafe {
            let entry = Entry::load()?;
            let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_1);
            let instance = TestInstance(entry.create_instance(
                &vk::InstanceCreateInfo::default().application_info(&app),
                None,
            )?);
            let physicals = instance.0.enumerate_physical_devices()?;
            let candidates = physicals.iter().filter_map(|&physical| {
                let props = instance.0.get_physical_device_properties(physical);
                if props.api_version < vk::API_VERSION_1_1 {
                    return None;
                }
                let family = instance
                    .0
                    .get_physical_device_queue_family_properties(physical)
                    .iter()
                    .position(|family| {
                        family.queue_count > 0
                            && family.queue_flags.contains(vk::QueueFlags::GRAPHICS)
                    })?;
                Some((physical, family as u32, props))
            });
            let (physical_device, graphics_family, props) = candidates
                .max_by_key(|(_, _, props)| {
                    props.device_type == vk::PhysicalDeviceType::DISCRETE_GPU
                })
                .context("no Vulkan 1.1 graphics device")?;
            let supported = instance.0.get_physical_device_features(physical_device);
            let image_cube_array_enabled = supported.image_cube_array == vk::TRUE;
            let features =
                vk::PhysicalDeviceFeatures::default().image_cube_array(image_cube_array_enabled);
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(graphics_family)
                .queue_priorities(&[1.0])];
            let mut test = TestDevice {
                device: instance.0.create_device(
                    physical_device,
                    &vk::DeviceCreateInfo::default()
                        .queue_create_infos(&queues)
                        .enabled_features(&features),
                    None,
                )?,
                pool: vk::CommandPool::null(),
            };
            eprintln!(
                "Startup default texture readback on {} (imageCubeArray enabled: {})",
                props.device_name_as_c_str()?.to_string_lossy(),
                image_cube_array_enabled
            );
            test.pool = test.device.create_command_pool(
                &vk::CommandPoolCreateInfo::default().queue_family_index(graphics_family),
                None,
            )?;
            let device = &test.device;
            let graphics_queue = device.get_device_queue(graphics_family, 0);
            let context = ImageUploadContext {
                instance: &instance.0,
                physical_device,
                device,
                graphics_queue,
                graphics_family,
            };
            assert!(upload_default_textures(&context, &[]).is_err());
            // Exercise the simple public entry point and the abandoned-pending cleanup path.
            drop(upload_default_textures(
                &context,
                &[DefaultTextureInput {
                    format: vk::Format::R8G8B8A8_UNORM,
                    extent: vk::Extent2D {
                        width: 1,
                        height: 1,
                    },
                    pixels: &[3, 5, 7, 11],
                }],
            )?);
            let cube_faces: Vec<_> = (0..12u8)
                .flat_map(|face| [face, 31 + face, 91 - face, 149 + face])
                .collect();
            let cube_array = SampledDefaultTextureInput {
                format: vk::Format::R8G8B8A8_UNORM,
                extent: extent(1, 1, 1),
                shape: SampledDefaultTextureShape::CubeArray(2),
                pixels: &cube_faces,
            };
            let error =
                upload_sampled_default_textures(&context, std::slice::from_ref(&cube_array))
                    .err()
                    .context("cube-array upload accepted without explicit feature enablement")?;
            assert!(
                error
                    .to_string()
                    .contains("requires imageCubeArray enabled")
            );
            if image_cube_array_enabled {
                let limits = instance.0.get_physical_device_image_format_properties(
                    physical_device,
                    cube_array.format,
                    vk::ImageType::TYPE_2D,
                    vk::ImageTiling::OPTIMAL,
                    vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::SAMPLED,
                    vk::ImageCreateFlags::CUBE_COMPATIBLE,
                )?;
                let cubes = limits.max_array_layers / 6 + 1;
                let oversized_faces = vec![0; cubes as usize * 6 * 4];
                let error = upload_sampled_default_textures_with_cube_arrays(
                    &context,
                    &[SampledDefaultTextureInput {
                        shape: SampledDefaultTextureShape::CubeArray(cubes),
                        pixels: &oversized_faces,
                        ..cube_array
                    }],
                    true,
                )
                .err()
                .context("cube-array upload accepted more layers than the image limit")?;
                assert!(error.to_string().contains("exceeds Vulkan image limits"));
            }

            let volume_texels = [(-2.25_f32).to_le_bytes(), 3.75_f32.to_le_bytes()].concat();
            let mut inputs = vec![
                SampledDefaultTextureInput {
                    format: vk::Format::R8G8B8A8_UNORM,
                    extent: extent(1, 1, 1),
                    shape: SampledDefaultTextureShape::D2,
                    pixels: &[13, 37, 61, 127],
                },
                SampledDefaultTextureInput {
                    format: vk::Format::R8G8B8A8_UINT,
                    extent: extent(2, 1, 1),
                    shape: SampledDefaultTextureShape::D2,
                    pixels: &[231, 173, 131, 97, 81, 32, 17, 7],
                },
                SampledDefaultTextureInput {
                    format: vk::Format::R32_SFLOAT,
                    extent: extent(1, 1, 2),
                    shape: SampledDefaultTextureShape::D3,
                    pixels: &volume_texels,
                },
                SampledDefaultTextureInput {
                    format: vk::Format::R8G8B8A8_SRGB,
                    extent: extent(2, 1, 1),
                    shape: SampledDefaultTextureShape::D1,
                    pixels: &[185, 200, 202, 255, 97, 72, 53, 32],
                },
                SampledDefaultTextureInput {
                    format: vk::Format::R8G8B8A8_UNORM,
                    extent: extent(1, 1, 1),
                    shape: SampledDefaultTextureShape::D2Array(2),
                    pixels: &[4, 8, 12, 16, 20, 24, 28, 32],
                },
                SampledDefaultTextureInput {
                    format: vk::Format::R8G8B8A8_UNORM,
                    extent: extent(1, 1, 1),
                    shape: SampledDefaultTextureShape::Cube,
                    pixels: &[
                        1, 7, 13, 19, 25, 31, 37, 43, 49, 55, 61, 67, 73, 79, 85, 91, 97, 103, 109,
                        115, 121, 127, 133, 139,
                    ],
                },
            ];
            if image_cube_array_enabled {
                inputs.push(cube_array);
            }
            let mut pending = upload(
                &context,
                &inputs,
                image_cube_array_enabled,
                vk::ImageUsageFlags::TRANSFER_SRC,
            )?;
            let deadline = Instant::now() + Duration::from_secs(5);
            let images = loop {
                if let Some(images) = pending.try_finish()? {
                    break images;
                }
                ensure!(
                    Instant::now() < deadline,
                    "startup texture upload timed out"
                );
                std::thread::yield_now();
            };
            assert_eq!(images.len(), inputs.len());
            assert!(
                images
                    .iter()
                    .all(|image| image.sampled_view() != vk::ImageView::null())
            );
            assert!(pending.staging.is_none() && pending.pool == vk::CommandPool::null());
            assert!(pending.try_finish()?.is_none());
            let expected: Vec<_> = inputs
                .iter()
                .flat_map(|input| input.pixels.iter().copied())
                .collect();
            let memory = instance
                .0
                .get_physical_device_memory_properties(physical_device);
            let readback = HostBuffer::create(
                device,
                &memory,
                expected.len() as u64,
                vk::BufferUsageFlags::TRANSFER_DST,
            )?;
            let command = begin_command(device, test.pool)?;
            let to_readback: Vec<_> = images
                .iter()
                .map(|texture| {
                    texture
                        .barrier(
                            vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                            vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                        )
                        .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                        .dst_access_mask(vk::AccessFlags::TRANSFER_READ)
                })
                .collect();
            device.cmd_pipeline_barrier(
                command,
                vk::PipelineStageFlags::ALL_COMMANDS,
                vk::PipelineStageFlags::TRANSFER,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &to_readback,
            );
            let mut offset = 0;
            for (image, input) in images.iter().zip(&inputs) {
                let layers = input.shape.layers()?;
                assert_eq!(image.range.layer_count, layers);
                let copies = if matches!(input.shape, SampledDefaultTextureShape::CubeArray(_)) {
                    // Copy each layer independently to verify face order across both cubes.
                    let face_bytes = input.pixels.len() / layers as usize;
                    (0..layers)
                        .map(|layer| {
                            let face_offset = offset + layer as usize * face_bytes;
                            let mut copy = copy_region(face_offset, input.extent, 1);
                            copy.image_subresource.base_array_layer = layer;
                            copy
                        })
                        .collect()
                } else {
                    vec![copy_region(offset, input.extent, layers)]
                };
                device.cmd_copy_image_to_buffer(
                    command,
                    image.image,
                    vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                    readback.handle,
                    &copies,
                );
                offset += input.pixels.len();
            }
            let to_host = [vk::MemoryBarrier::default()
                .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                .dst_access_mask(vk::AccessFlags::HOST_READ)];
            device.cmd_pipeline_barrier(
                command,
                vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::HOST,
                vk::DependencyFlags::empty(),
                &to_host,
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
            readback.map(false, |data| {
                assert_eq!(std::slice::from_raw_parts(data, expected.len()), expected);
            })?;
            Ok(())
        }
    }
}
