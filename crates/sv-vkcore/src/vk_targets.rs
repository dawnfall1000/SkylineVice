use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, vk};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StartupClear {
    Color([f32; 4]),
    UintColor([u32; 4]),
    Depth(f32),
}

impl StartupClear {
    /// The pass selects whether and when to consume this value.
    pub fn as_vulkan(self) -> vk::ClearValue {
        match self {
            Self::Color(float32) => vk::ClearValue {
                color: vk::ClearColorValue { float32 },
            },
            Self::UintColor(uint32) => vk::ClearValue {
                color: vk::ClearColorValue { uint32 },
            },
            Self::Depth(depth) => vk::ClearValue {
                depth_stencil: vk::ClearDepthStencilValue { depth, stencil: 0 },
            },
        }
    }
}

#[derive(Clone, Copy)]
pub struct AttachmentSpec {
    pub extent: vk::Extent2D,
    pub format: vk::Format,
    pub usage: vk::ImageUsageFlags,
    pub samples: vk::SampleCountFlags,
    pub range: vk::ImageSubresourceRange,
    pub clear: StartupClear,
}

/// The renderer retains the owner through completion of any GPU use.
pub struct AttachmentBinding<'a> {
    pub image: &'a vk::Image,
    pub view: &'a vk::ImageView,
    /// r78: the identity the title holds for this attachment. For natively
    /// published views it is the address of `view` (the token handed to the
    /// title); for attachments over a stock engine view record (the regular
    /// callback targets, `0386A690` with texfamily backings) it is that record.
    pub title: usize,
    pub extent: vk::Extent2D,
    pub format: vk::Format,
    pub samples: vk::SampleCountFlags,
    pub range: vk::ImageSubresourceRange,
    pub clear: StartupClear,
}

pub struct OwnedImageView {
    pub device: Device,
    pub view: vk::ImageView,
}

impl OwnedImageView {
    pub unsafe fn create(
        attachment: &OwnedAttachment,
        usage: vk::ImageUsageFlags,
    ) -> Result<Self> {
        Ok(Self {
            device: attachment.device.clone(),
            view: unsafe { attachment.create_view(usage) }?,
        })
    }
}

impl Drop for OwnedImageView {
    fn drop(&mut self) {
        unsafe { self.device.destroy_image_view(self.view, None) };
    }
}

pub struct OwnedAttachment {
    pub device: Device,
    pub spec: AttachmentSpec,
    pub image: vk::Image,
    memory: vk::DeviceMemory,
    pub view: vk::ImageView,
}

impl OwnedAttachment {
    pub unsafe fn create(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        spec: AttachmentSpec,
    ) -> Result<Self> {
        unsafe { Self::create_with_view_usage(instance, physical, device, spec, spec.usage) }
    }

    pub unsafe fn create_with_view_usage(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        spec: AttachmentSpec,
        view_usage: vk::ImageUsageFlags,
    ) -> Result<Self> {
        unsafe {
            let properties = instance
                .get_physical_device_image_format_properties(
                    physical,
                    spec.format,
                    vk::ImageType::TYPE_2D,
                    vk::ImageTiling::OPTIMAL,
                    spec.usage,
                    vk::ImageCreateFlags::empty(),
                )
                .context("query Vulkan attachment format support")?;
            Self::allocate(
                instance,
                physical,
                device,
                spec,
                view_usage,
                &spec.image_info(),
                properties,
            )
        }
    }

    pub unsafe fn allocate(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        spec: AttachmentSpec,
        view_usage: vk::ImageUsageFlags,
        info: &vk::ImageCreateInfo<'_>,
        properties: vk::ImageFormatProperties,
    ) -> Result<Self> {
        unsafe {
            ensure!(
                properties.sample_counts.contains(spec.samples),
                "Vulkan attachment format {:?} does not support requested {:?}",
                spec.format,
                spec.samples
            );
            ensure!(
                spec.extent.width <= properties.max_extent.width
                    && spec.extent.height <= properties.max_extent.height,
                "Vulkan attachment extent {:?} exceeds format {:?} limit {:?}",
                spec.extent,
                spec.format,
                properties.max_extent
            );
            let mut attachment = Self {
                device: device.clone(),
                spec,
                image: device.create_image(info, None).context("create image")?,
                memory: vk::DeviceMemory::null(),
                view: vk::ImageView::null(),
            };
            let requirements = device.get_image_memory_requirements(attachment.image);
            let memory = instance.get_physical_device_memory_properties(physical);
            let index = memory
                .memory_types_as_slice()
                .iter()
                .enumerate()
                .find(|(index, memory_type)| {
                    requirements.memory_type_bits & (1 << index) != 0
                        && memory_type
                            .property_flags
                            .contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
                        && !memory_type.property_flags.intersects(
                            vk::MemoryPropertyFlags::LAZILY_ALLOCATED
                                | vk::MemoryPropertyFlags::PROTECTED
                                | vk::MemoryPropertyFlags::DEVICE_COHERENT_AMD,
                        )
                })
                .map(|(index, _)| index as u32)
                .context("no compatible device-local attachment memory type")?;
            let mut dedicated = vk::MemoryDedicatedAllocateInfo::default().image(attachment.image);
            let allocate = vk::MemoryAllocateInfo::default()
                .allocation_size(requirements.size)
                .memory_type_index(index)
                .push_next(&mut dedicated);
            attachment.memory = device
                .allocate_memory(&allocate, None)
                .context("allocate image memory")?;
            device
                .bind_image_memory(attachment.image, attachment.memory, 0)
                .context("bind image memory")?;
            attachment.view = attachment
                .create_view(view_usage)
                .context("create attachment view")?;
            Ok(attachment)
        }
    }

    pub unsafe fn create_view(
        &self,
        usage: vk::ImageUsageFlags,
    ) -> ash::prelude::VkResult<vk::ImageView> {
        unsafe { self.create_view_with_format(self.spec.format, usage) }
    }

    pub unsafe fn create_view_with_format(
        &self,
        format: vk::Format,
        usage: vk::ImageUsageFlags,
    ) -> ash::prelude::VkResult<vk::ImageView> {
        let mut view_usage = vk::ImageViewUsageCreateInfo::default().usage(usage);
        let view = vk::ImageViewCreateInfo::default()
            .image(self.image)
            .view_type(vk::ImageViewType::TYPE_2D)
            .format(format)
            .subresource_range(self.spec.range)
            .push_next(&mut view_usage);
        unsafe { self.device.create_image_view(&view, None) }
    }
}

impl Drop for OwnedAttachment {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_image_view(self.view, None);
            self.device.destroy_image(self.image, None);
            self.device.free_memory(self.memory, None);
        }
    }
}

impl AttachmentSpec {
    pub fn image_info(self) -> vk::ImageCreateInfo<'static> {
        vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(self.format)
            .extent(vk::Extent3D {
                width: self.extent.width,
                height: self.extent.height,
                depth: 1,
            })
            .mip_levels(1)
            .array_layers(1)
            .samples(self.samples)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(self.usage)
            .sharing_mode(vk::SharingMode::EXCLUSIVE)
            .initial_layout(vk::ImageLayout::UNDEFINED)
    }
}

impl AttachmentSpec {
    /// A binding whose title identity is an engine view record (not the view address).
    pub fn binding_titled<'a>(
        self,
        image: &'a vk::Image,
        view: &'a vk::ImageView,
        title: usize,
    ) -> AttachmentBinding<'a> {
        AttachmentBinding { title, ..self.binding(image, view) }
    }

    pub fn binding<'a>(
        self,
        image: &'a vk::Image,
        view: &'a vk::ImageView,
    ) -> AttachmentBinding<'a> {
        AttachmentBinding {
            image,
            view,
            title: std::ptr::from_ref(view).addr(),
            extent: self.extent,
            format: self.format,
            samples: self.samples,
            range: self.range,
            clear: self.clear,
        }
    }
}
