use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, vk};
use std::sync::Arc;

const MAX_SCENE_MIP_LEVELS: usize = 16;

const IMAGE_USAGE: vk::ImageUsageFlags = vk::ImageUsageFlags::from_raw(
    vk::ImageUsageFlags::SAMPLED.as_raw() | vk::ImageUsageFlags::STORAGE.as_raw(),
);

/// One device-local image for the full-resolution scene producer at ELF
/// 0x04237622, whose return is stored at 0x0BF03540.
///
/// The engine chooses one 2D layer, one sample and six mip levels at
/// 0x04237605–0x0423761E. Engine format 0x1A resolves through 0x09E8DFC0
/// to AGC 0x24 with routing 0x3AC. The pinned AnyPS5 TextureFormat table
/// corroborates its B10G11R11 packed-float sampled interpretation.
///
/// 0x040D4638 prepares the backing's whole-chain texture view. The loops
/// at 0x01BC866F and 0x01BC891D create single-mip texture and writable
/// views on that backing. 0x03074F54 and 0x03075028 consume writable entries
/// by mip. Vulkan exposes the full sampled chain and single-mip views of
/// both roles on the same image.
pub struct SceneMipChain {
    device: Device,
    output_generation: u64,
    shape: SceneMipShape,
    image: vk::Image,
    // Returned to the shared sub-allocator after the image is destroyed.
    allocation: Option<crate::vk_memory::MemoryAllocation>,
    sampled_chain: vk::ImageView,
    sampled_mips: [vk::ImageView; MAX_SCENE_MIP_LEVELS],
    storage_mips: [vk::ImageView; MAX_SCENE_MIP_LEVELS],
    attachment_mips: [vk::ImageView; MAX_SCENE_MIP_LEVELS],
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct SceneMipShape {
    pub extent: vk::Extent2D,
    pub format: vk::Format,
    pub levels: usize,
}

impl SceneMipChain {
    /// Keep publication addresses stable on a repeated request. The startup
    /// caller validates its prior publication against this owner before use.
    ///
    /// # Safety
    /// The Vulkan 1.1+ device belongs to the supplied instance and physical
    /// device and must outlive the owner. The caller serializes access, tracks
    /// layouts and dependencies per subresource, and retires all GPU references
    /// before removing or dropping the owner.
    pub unsafe fn get_or_create<'owner>(
        owner: &'owner mut Option<Box<Self>>,
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        output_generation: u64,
        shape: SceneMipShape,
    ) -> Result<&'owner Self> {
        if owner.is_none() {
            ensure!(
                matches!(shape.levels, 2 | 5 | 6),
                "invalid scene mip recipe"
            );
            let chain = unsafe {
                Self::create(
                    instance,
                    physical,
                    device,
                    output_generation,
                    shape,
                    IMAGE_USAGE,
                    false,
                )
            }?;
            return Ok(owner.insert(Box::new(chain)));
        }
        let chain = owner.as_deref().context("missing scene mip chain")?;
        chain.check_request(device, output_generation, shape)?;
        Ok(chain)
    }

    fn check_request(&self, device: &Device, generation: u64, shape: SceneMipShape) -> Result<()> {
        ensure!(
            self.output_generation == generation
                && self.shape == shape
                && self.device.handle() == device.handle(),
            "scene mip chain requires retirement before replacement"
        );
        Ok(())
    }

    /// The writable float pair is leased by command recordings. Allocate in
    /// its final shared owner before publishing addresses of the view cells.
    ///
    /// # Safety
    /// The instance, physical and logical device must match. The device must
    /// outlive all leases, including recordings retained until GPU completion.
    pub unsafe fn get_or_create_writable<'owner>(
        owner: &'owner mut Option<Arc<Self>>,
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        output_generation: u64,
        shape: SceneMipShape,
    ) -> Result<&'owner Self> {
        ensure!(shape.levels == 2 && shape.format == vk::Format::R32_SFLOAT,
            "invalid writable scene mip recipe");
        if owner.is_none() {
            let chain = unsafe {
                Self::create(instance, physical, device, output_generation, shape, IMAGE_USAGE, false)
            }?;
            return Ok(owner.insert(Arc::new(chain)));
        }
        let chain = owner.as_deref().context("missing writable scene mip chain")?;
        chain.check_request(device, output_generation, shape)?;
        Ok(chain)
    }

    pub fn shape(&self) -> SceneMipShape {
        self.shape
    }

    /// Backing token followed by the two writable tokens in engine order.
    pub fn writable_publication(&self) -> Result<[usize; 3]> {
        ensure!(self.shape.levels == 2 && self.shape.format == vk::Format::R32_SFLOAT
            && self.image != vk::Image::null() && self.sampled_chain != vk::ImageView::null()
            && self.storage_mips().iter().all(|&view| view != vk::ImageView::null()),
            "invalid writable scene mip views");
        Ok([
            std::ptr::from_ref(self.sampled_chain()).addr(),
            std::ptr::from_ref(&self.storage_mips()[0]).addr(),
            std::ptr::from_ref(&self.storage_mips()[1]).addr(),
        ])
    }

    /// Dedicated packed display root from ELF 03868F2D. Stock creates one
    /// attachment and writable view per mip in addition to the sampled chain.
    pub unsafe fn create_display_chain(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        extent: vk::Extent2D,
    ) -> Result<Self> {
        let shape = SceneMipShape {
            extent,
            format: vk::Format::B10G11R11_UFLOAT_PACK32,
            levels: 8,
        };
        unsafe {
            Self::create(
                instance,
                physical,
                device,
                0,
                shape,
                IMAGE_USAGE | vk::ImageUsageFlags::COLOR_ATTACHMENT,
                false,
            )
        }
    }

    /// The depth pyramid has a mandatory sampled chain and nullable
    /// per-mip sampled and writable aliases.
    pub unsafe fn create_depth_pyramid(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        extent: vk::Extent2D,
        aliases: usize,
    ) -> Result<Self> {
        let shape = SceneMipShape {
            extent,
            format: vk::Format::R32_SFLOAT,
            levels: aliases.max(1),
        };
        unsafe { Self::create(instance, physical, device, 0, shape, IMAGE_USAGE, true) }
    }

    unsafe fn create(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        output_generation: u64,
        shape: SceneMipShape,
        usage: vk::ImageUsageFlags,
        nullable_aliases: bool,
    ) -> Result<Self> {
        let extent = shape.extent;
        let mip_levels = shape.levels as u32;
        ensure!(
            (1..=MAX_SCENE_MIP_LEVELS).contains(&shape.levels)
                && extent.width != 0
                && extent.height != 0
                && extent.width.max(extent.height).ilog2() + 1 >= mip_levels,
            "invalid extent for {mip_levels} scene mips: {extent:?}"
        );
        let properties = unsafe {
            instance.get_physical_device_image_format_properties(
                physical,
                shape.format,
                vk::ImageType::TYPE_2D,
                vk::ImageTiling::OPTIMAL,
                usage,
                vk::ImageCreateFlags::empty(),
            )
        }
        .context("query scene mip image support")?;
        ensure!(
            extent.width <= properties.max_extent.width
                && extent.height <= properties.max_extent.height
                && mip_levels <= properties.max_mip_levels
                && properties
                    .sample_counts
                    .contains(vk::SampleCountFlags::TYPE_1),
            "device does not support a {mip_levels}-level {:?} scene image at {extent:?}",
            shape.format,
        );

        // Allocation leaves contents undefined. Each engine pass decides when
        // a mip is written and whether its clear metadata applies.
        let info = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(shape.format)
            .extent(vk::Extent3D {
                width: extent.width,
                height: extent.height,
                depth: 1,
            })
            .mip_levels(mip_levels)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(usage)
            .sharing_mode(vk::SharingMode::EXCLUSIVE)
            .initial_layout(vk::ImageLayout::UNDEFINED);
        let image =
            unsafe { device.create_image(&info, None) }.context("create scene mip image")?;
        let mut chain = Self {
            device: device.clone(),
            output_generation,
            shape,
            image,
            allocation: None,
            sampled_chain: vk::ImageView::null(),
            sampled_mips: [vk::ImageView::null(); MAX_SCENE_MIP_LEVELS],
            storage_mips: [vk::ImageView::null(); MAX_SCENE_MIP_LEVELS],
            attachment_mips: [vk::ImageView::null(); MAX_SCENE_MIP_LEVELS],
        };
        let memory_properties = unsafe { instance.get_physical_device_memory_properties(physical) };
        let select = |requirements: &vk::MemoryRequirements| memory_properties
            .memory_types_as_slice()
            .iter()
            .enumerate()
            .position(|(index, memory_type)| {
                let flags = memory_type.property_flags;
                requirements.memory_type_bits & (1 << index) != 0
                    && flags.contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
                    && !flags.intersects(
                        vk::MemoryPropertyFlags::LAZILY_ALLOCATED
                            | vk::MemoryPropertyFlags::PROTECTED
                            | vk::MemoryPropertyFlags::DEVICE_COHERENT_AMD,
                    )
            })
            .map(|index| index as u32)
            .context("no compatible device-local scene mip memory type");
        chain.allocation = Some(
            unsafe {
                crate::vk_memory::allocate_image(
                    device,
                    &memory_properties,
                    image,
                    crate::vk_memory::ResourceTiling::Optimal,
                    select,
                )
            }
            .context("allocate scene mip memory")?,
        );

        chain.sampled_chain =
            unsafe { chain.create_view(vk::ImageUsageFlags::SAMPLED, 0, mip_levels) }
                .context("create the full-chain sampled view")?;
        let alias_levels =
            if nullable_aliases && shape.extent.width == 1 && shape.extent.height == 1 {
                0
            } else {
                shape.levels
            };
        for mip in 0..alias_levels {
            let alias = |usage| match unsafe { chain.create_view(usage, mip as u32, 1) } {
                Err(
                    vk::Result::ERROR_OUT_OF_DEVICE_MEMORY | vk::Result::ERROR_OUT_OF_HOST_MEMORY,
                ) if nullable_aliases => Ok(vk::ImageView::null()),
                result => {
                    result.with_context(|| format!("create {usage:?} view of scene mip {mip}"))
                }
            };
            let sampled = alias(vk::ImageUsageFlags::SAMPLED)?;
            let storage = alias(vk::ImageUsageFlags::STORAGE);
            chain.sampled_mips[mip] = sampled;
            chain.storage_mips[mip] = storage?;
            if usage.contains(vk::ImageUsageFlags::COLOR_ATTACHMENT) {
                chain.attachment_mips[mip] = unsafe {
                    chain.create_view(vk::ImageUsageFlags::COLOR_ATTACHMENT, mip as u32, 1)
                }
                .with_context(|| format!("create attachment view of display mip {mip}"))?;
            }
        }
        Ok(chain)
    }

    unsafe fn create_view(
        &self,
        usage: vk::ImageUsageFlags,
        base_mip: u32,
        mip_count: u32,
    ) -> ash::prelude::VkResult<vk::ImageView> {
        let mut view_usage = vk::ImageViewUsageCreateInfo::default().usage(usage);
        let view = vk::ImageViewCreateInfo::default()
            .image(self.image)
            .view_type(vk::ImageViewType::TYPE_2D)
            .format(self.shape.format)
            .subresource_range(
                vk::ImageSubresourceRange::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .base_mip_level(base_mip)
                    .level_count(mip_count)
                    .layer_count(1),
            )
            .push_next(&mut view_usage);
        unsafe { self.device.create_image_view(&view, None) }
    }

    pub fn image(&self) -> vk::Image {
        self.image
    }

    pub fn sampled_chain(&self) -> &vk::ImageView {
        &self.sampled_chain
    }

    pub fn sampled_mips(&self) -> &[vk::ImageView] {
        &self.sampled_mips[..self.shape.levels]
    }

    pub fn storage_mips(&self) -> &[vk::ImageView] {
        &self.storage_mips[..self.shape.levels]
    }

    pub fn display_attachments(&self) -> &[vk::ImageView] {
        &self.attachment_mips[..self.shape.levels]
    }
}

impl Drop for SceneMipChain {
    fn drop(&mut self) {
        unsafe {
            for view in self
                .sampled_mips
                .into_iter()
                .chain(self.storage_mips)
                .chain(self.attachment_mips)
                .chain([self.sampled_chain])
            {
                self.device.destroy_image_view(view, None);
            }
            self.device.destroy_image(self.image, None);
        }
        drop(self.allocation.take());
    }
}
