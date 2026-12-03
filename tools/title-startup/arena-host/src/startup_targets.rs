use anyhow::{Context, Result, bail, ensure};
use ash::{Device, Instance, vk};

/// Fields decoded at the title's logical image producer, before backing allocation.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TitleAttachmentDesc {
    pub extent: vk::Extent2D,
    pub layers: u16,
    pub kind: u8,
    pub format: u8,
    pub layout_request: u8,
    pub sample_mode: u8,
    pub mip_levels: u8,
    pub options: u16,
    pub option_byte: u8,
    pub usage_flags: u32,
    pub clear: StartupClear,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum StartupClear {
    Color([f32; 4]),
    UintColor([u32; 4]),
    Depth(f32),
}

impl StartupClear {
    /// The pass selects whether and when to consume this value.
    pub(crate) fn as_vulkan(self) -> vk::ClearValue {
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
struct AttachmentSpec {
    extent: vk::Extent2D,
    format: vk::Format,
    usage: vk::ImageUsageFlags,
    samples: vk::SampleCountFlags,
    range: vk::ImageSubresourceRange,
    clear: StartupClear,
}

impl AttachmentSpec {
    fn image_info(self) -> vk::ImageCreateInfo<'static> {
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

    fn from_title(desc: TitleAttachmentDesc, auxiliary: bool) -> Result<Self> {
        ensure!(
            desc.kind == 1
                && desc.layers == 1
                && desc.mip_levels == 1
                && desc.extent.width != 0
                && desc.extent.height != 0
                && desc.extent.width <= u32::from(u16::MAX)
                && desc.extent.height <= u32::from(u16::MAX),
            "unsupported title attachment shape: {desc:?}"
        );
        let storage_companion = !auxiliary
            && desc.format == 0x1c
            && desc.option_byte == 0x10
            && desc.usage_flags == 0xa8;
        ensure!(
            desc.layout_request == 0xff && (desc.option_byte == 0 || storage_companion),
            "unsupported title attachment layout or view options: {desc:?}"
        );
        let samples = if auxiliary {
            ensure!(
                desc.extent.width == 1 && desc.extent.height == 1 && desc.options == 1,
                "unsupported auxiliary attachment extent or options: {desc:?}"
            );
            match desc.sample_mode {
                2 => vk::SampleCountFlags::TYPE_4,
                3 => vk::SampleCountFlags::TYPE_8,
                mode => bail!("unsupported auxiliary attachment sample mode {mode}"),
            }
        } else {
            ensure!(
                desc.sample_mode == 0 && desc.options == 0x800,
                "unsupported primary output sample mode or options: {desc:?}"
            );
            vk::SampleCountFlags::TYPE_1
        };
        let (format, usage, aspect) = match (desc.format, desc.usage_flags, desc.clear) {
            (0x1c, flags, StartupClear::Color(rgba))
                if (flags == 0x28 || storage_companion)
                    && rgba.iter().all(|value| value.is_finite()) =>
            {
                let mut usage = vk::ImageUsageFlags::COLOR_ATTACHMENT;
                if storage_companion {
                    usage |= vk::ImageUsageFlags::STORAGE;
                }
                (
                    vk::Format::R8G8B8A8_UNORM,
                    usage,
                    vk::ImageAspectFlags::COLOR,
                )
            }
            (0x1d, 0x28, StartupClear::Color(rgba))
                if !auxiliary && rgba.iter().all(|value| value.is_finite()) =>
            {
                (
                    vk::Format::R8G8B8A8_SRGB,
                    vk::ImageUsageFlags::COLOR_ATTACHMENT,
                    vk::ImageAspectFlags::COLOR,
                )
            }
            (0x14, 0x48, StartupClear::Depth(depth))
                if auxiliary && (0.0..=1.0).contains(&depth) =>
            {
                (
                    vk::Format::D32_SFLOAT,
                    vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
                    vk::ImageAspectFlags::DEPTH,
                )
            }
            _ => bail!("unsupported title attachment format, usage, or clear: {desc:?}"),
        };
        Ok(Self {
            extent: desc.extent,
            format,
            usage,
            samples,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(aspect)
                .level_count(1)
                .layer_count(1),
            clear: desc.clear,
        })
    }

    fn binding<'a>(self, image: &'a vk::Image, view: &'a vk::ImageView) -> AttachmentBinding<'a> {
        AttachmentBinding {
            image,
            view,
            extent: self.extent,
            format: self.format,
            samples: self.samples,
            range: self.range,
            clear: self.clear,
        }
    }
}

/// Native attachment, subresource and logical clear handed to pass preparation.
/// The renderer retains the owner through completion of any GPU use.
pub(crate) struct AttachmentBinding<'a> {
    pub image: &'a vk::Image,
    pub view: &'a vk::ImageView,
    pub extent: vk::Extent2D,
    pub format: vk::Format,
    pub samples: vk::SampleCountFlags,
    pub range: vk::ImageSubresourceRange,
    pub clear: StartupClear,
}

pub(crate) struct AuxiliaryTargets {
    color: OwnedAttachment,
    depth: OwnedAttachment,
}

impl AuxiliaryTargets {
    /// Creates both views and their device-local backing on the renderer device.
    ///
    /// # Safety
    /// The live device must support Vulkan 1.1+ and belong to the supplied
    /// physical device and instance. The device must remain live until the pair
    /// is dropped. The caller must retire GPU references before drop and
    /// synchronize any host access required by Vulkan.
    pub(crate) unsafe fn create(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        color: TitleAttachmentDesc,
        depth: TitleAttachmentDesc,
    ) -> Result<Self> {
        let color = AttachmentSpec::from_title(color, true)?;
        let depth = AttachmentSpec::from_title(depth, true)?;
        ensure!(
            color.range.aspect_mask == vk::ImageAspectFlags::COLOR
                && depth.range.aspect_mask == vk::ImageAspectFlags::DEPTH
                && color.samples == depth.samples,
            "auxiliary pair requires one color and one depth target with matching samples"
        );
        unsafe {
            Ok(Self {
                color: OwnedAttachment::create(instance, physical, device, color)
                    .context("create startup auxiliary color")?,
                depth: OwnedAttachment::create(instance, physical, device, depth)
                    .context("create startup auxiliary depth")?,
            })
        }
    }

    pub(crate) fn color(&self) -> AttachmentBinding<'_> {
        self.color.spec.binding(&self.color.image, &self.color.view)
    }

    pub(crate) fn depth(&self) -> AttachmentBinding<'_> {
        self.depth.spec.binding(&self.depth.image, &self.depth.view)
    }
}

/// Full-size scene color from ELF 0x04236D03 and its writable companion
/// from 0x04236DAA. Both views select the same mip and layer of one image.
pub(crate) struct SceneColorTarget {
    color: OwnedAttachment,
    companion: vk::ImageView,
}

impl SceneColorTarget {
    /// Create the pair from the logical description at the retail producer.
    ///
    /// # Safety
    /// The Vulkan 1.1+ device must belong to the supplied instance and physical
    /// device and must outlive the pair. The caller must retire GPU use of both
    /// views before replacing or dropping the pair and synchronize host access
    /// as required by Vulkan.
    pub(crate) unsafe fn create(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        desc: TitleAttachmentDesc,
    ) -> Result<Self> {
        ensure!(
            desc.kind == 1
                && desc.format == 0x0a
                && desc.layout_request == 0xff
                && desc.layers == 1
                && desc.mip_levels == 1
                && desc.sample_mode == 0
                && desc.options == 0
                && desc.option_byte == 0x10
                && desc.usage_flags == 0x1a8
                && desc.extent.width != 0
                && desc.extent.height != 0
                && desc.extent.width <= u32::from(u16::MAX)
                && desc.extent.height <= u32::from(u16::MAX)
                && desc.clear == StartupClear::Color([0.0; 4]),
            "unsupported title scene color description: {desc:?}"
        );

        // 0x011EBCA3 binds color, 0x03839D4C reads its embedded texture view,
        // and 0x031DA751 records writable access through the companion.
        // 0x04236DA2 supplies the color record's backing to 0x01BC9780.
        let spec = AttachmentSpec {
            extent: desc.extent,
            format: vk::Format::R16G16B16A16_SFLOAT,
            usage: vk::ImageUsageFlags::COLOR_ATTACHMENT
                | vk::ImageUsageFlags::SAMPLED
                | vk::ImageUsageFlags::STORAGE,
            samples: vk::SampleCountFlags::TYPE_1,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1),
            clear: desc.clear,
        };
        let color = unsafe { OwnedAttachment::create(instance, physical, device, spec) }
            .context("create scene color attachment")?;
        let companion = unsafe { color.create_view(vk::ImageUsageFlags::STORAGE) }
            .context("create scene color storage companion")?;
        Ok(Self { color, companion })
    }

    pub(crate) fn color(&self) -> AttachmentBinding<'_> {
        self.color.spec.binding(&self.color.image, &self.color.view)
    }

    /// The pass owns the layout and synchronization for this shared subresource.
    pub(crate) fn companion(&self) -> AttachmentBinding<'_> {
        self.color.spec.binding(&self.color.image, &self.companion)
    }
}

impl Drop for SceneColorTarget {
    fn drop(&mut self) {
        // Retail releases the companion before the color record at 0x064E6C45.
        unsafe { self.color.device.destroy_image_view(self.companion, None) };
    }
}

/// Native leases for the verified scene target descriptions, in producer order.
pub(crate) struct SceneTargetBatch {
    targets: Vec<SceneTarget>,
}

pub(crate) struct SceneAttachment {
    depth_aliases: Option<[OwnedImageView; 4]>,
    primary: OwnedAttachment,
}

impl SceneAttachment {
    /// Color roots selected by the nested display bank. The engine's clear
    /// value is pass metadata, consumed only if the real pass requests it.
    pub(crate) unsafe fn create_nested_display_color(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        extent: vk::Extent2D,
        format: vk::Format,
    ) -> Result<Self> {
        unsafe {
            Self::create_nested_display_image(instance, physical, device, extent, format,
                vk::ImageUsageFlags::empty(), StartupClear::Color([0.0; 4]))
        }
    }

    pub(crate) unsafe fn create_nested_display_uint(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        extent: vk::Extent2D,
    ) -> Result<Self> {
        unsafe {
            Self::create_nested_display_image(instance, physical, device, extent, vk::Format::R32_UINT,
                vk::ImageUsageFlags::STORAGE, StartupClear::UintColor([0; 4]))
        }
    }

    unsafe fn create_nested_display_image(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        extent: vk::Extent2D,
        format: vk::Format,
        extra_usage: vk::ImageUsageFlags,
        clear: StartupClear,
    ) -> Result<Self> {
        let usage = vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::SAMPLED | extra_usage;
        let spec = AttachmentSpec {
            extent,
            format,
            usage,
            samples: vk::SampleCountFlags::TYPE_1,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1),
            clear,
        };
        let primary = unsafe { OwnedAttachment::create(instance, physical, device, spec) }?;
        Ok(Self { depth_aliases: None, primary })
    }

    /// Two stock B2–B5 factory outputs. The clear is pass metadata and
    /// creating the image records no GPU work.
    pub(crate) unsafe fn create_b2_b5_transient(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        extent: vk::Extent2D,
        depth: bool,
    ) -> Result<Self> {
        let (format, aspect, attachment_use, clear) = if depth {
            (
                vk::Format::D32_SFLOAT,
                vk::ImageAspectFlags::DEPTH,
                vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
                StartupClear::Depth(0.0),
            )
        } else {
            (
                vk::Format::B8G8R8A8_UNORM,
                vk::ImageAspectFlags::COLOR,
                vk::ImageUsageFlags::COLOR_ATTACHMENT,
                StartupClear::Color([0.0; 4]),
            )
        };
        let spec = AttachmentSpec {
            extent,
            format,
            usage: attachment_use | vk::ImageUsageFlags::SAMPLED,
            samples: vk::SampleCountFlags::TYPE_1,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(aspect)
                .level_count(1)
                .layer_count(1),
            clear,
        };
        let primary = unsafe {
            OwnedAttachment::create_with_view_usage(
                instance, physical, device, spec, attachment_use,
            )
        }?;
        Ok(Self {
            depth_aliases: None,
            primary,
        })
    }

    pub(crate) unsafe fn create_transient_sampled_view(&self) -> Result<TransientSampledView> {
        Ok(TransientSampledView(unsafe {
            OwnedImageView::create(&self.primary, vk::ImageUsageFlags::SAMPLED)
        }?))
    }

    /// Single-view resources from the fixed scene-tail producers. The
    /// caller retains the lease until every consumer has retired.
    pub(crate) unsafe fn create(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        desc: TitleAttachmentDesc,
    ) -> Result<Self> {
        let sampled = vk::ImageUsageFlags::SAMPLED;
        let color = vk::ImageUsageFlags::COLOR_ATTACHMENT;
        let (format, usage, aspect) = match (desc.format, desc.usage_flags, desc.clear) {
            (0x14, 0x48, StartupClear::Depth(0.0 | 1.0))
            | (0x14, 0x148, StartupClear::Depth(0.0)) => (
                vk::Format::D32_SFLOAT,
                sampled | vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
                vk::ImageAspectFlags::DEPTH,
            ),
            (0x1a, 0x28, StartupClear::Color([0.0, 0.0, 0.0, 0.0])) => (
                vk::Format::B10G11R11_UFLOAT_PACK32,
                sampled | color,
                vk::ImageAspectFlags::COLOR,
            ),
            (0x1a, 0xa8, StartupClear::Color([0.0, 0.0, 0.0, 0.0])) => (
                vk::Format::B10G11R11_UFLOAT_PACK32,
                sampled | color | vk::ImageUsageFlags::STORAGE,
                vk::ImageAspectFlags::COLOR,
            ),
            (0x1c, 0x28 | 0x128, StartupClear::Color([0.0, 0.0, 0.0, 0.0])) => (
                vk::Format::R8G8B8A8_UNORM, sampled | color, vk::ImageAspectFlags::COLOR,
            ),
            (0x1d, 0x128, StartupClear::Color([0.0, 0.0, 0.0, 0.0])) => (
                vk::Format::R8G8B8A8_SRGB, sampled | color, vk::ImageAspectFlags::COLOR,
            ),
            (0x29, 0x28, StartupClear::Color([0.0, 0.0, 0.0, 0.0])) => (
                vk::Format::R32_SFLOAT,
                sampled | color,
                vk::ImageAspectFlags::COLOR,
            ),
            (0x22, 0x28, StartupClear::Color(rgba))
                if rgba == [f32::NEG_INFINITY, 0.0, 0.0, 0.0] || rgba == [0.0; 4] =>
            {
                (vk::Format::R16G16_SFLOAT, sampled | color, vk::ImageAspectFlags::COLOR)
            }
            (0x0a, 0x28, StartupClear::Color([0.0, 0.0, 0.0, 0.0])) => (
                vk::Format::R16G16B16A16_SFLOAT, sampled | color, vk::ImageAspectFlags::COLOR,
            ),
            (0x23, 0x28, StartupClear::Color([0.0, 0.0, 0.0, 0.0])) => (
                vk::Format::R16G16_UNORM, sampled | color, vk::ImageAspectFlags::COLOR,
            ),
            _ => bail!("unsupported scene-tail attachment {desc:?}"),
        };
        let spec = AttachmentSpec {
            extent: desc.extent,
            format,
            usage,
            samples: vk::SampleCountFlags::TYPE_1,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(aspect)
                .level_count(1)
                .layer_count(1),
            clear: desc.clear,
        };
        let primary = unsafe { OwnedAttachment::create(instance, physical, device, spec) }?;
        Ok(Self { depth_aliases: None, primary })
    }

    pub(crate) fn binding(&self) -> AttachmentBinding<'_> {
        self.primary.spec.binding(&self.primary.image, &self.primary.view)
    }

    /// All four aliases share the live reconstruction depth backing. The
    /// final three views have read-only masks for both planes, depth only and
    /// stencil only, respectively. Their pass bindings apply those masks.
    pub(crate) fn depth_aliases(&mut self, previous: [usize; 4]) -> Result<[usize; 4]> {
        let addresses = |views: &[OwnedImageView; 4]| {
            std::array::from_fn(|index| std::ptr::from_ref(&views[index].view).addr())
        };
        if let Some(views) = self.depth_aliases.as_ref() {
            let current = addresses(views);
            ensure!(previous == current, "foreign scene depth alias publication");
            return Ok(current);
        }
        ensure!(previous == [0; 4] && self.primary.spec.format == vk::Format::D32_SFLOAT,
            "unexpected scene depth alias backing or publication");
        let depth = vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT;
        // The views have identical ranges. The console options govern access
        // at binding time and do not change the Vulkan image-view layout.
        let view = |usage| unsafe { OwnedImageView::create(&self.primary, usage) };
        let views = [view(vk::ImageUsageFlags::SAMPLED)?, view(depth)?, view(depth)?, view(depth)?];
        Ok(addresses(self.depth_aliases.insert(views)))
    }
}

pub(crate) struct TransientSampledView(OwnedImageView);

impl TransientSampledView {
    pub(crate) fn handle(&self) -> vk::ImageView {
        self.0.view
    }
}

impl SceneTargetBatch {
    /// Validate the complete batch before allocating and return it only once all
    /// backing images and views exist. The producer supplies the resolved extents.
    ///
    /// # Safety
    /// The Vulkan 1.1+ device must belong to the supplied instance and physical
    /// device and must outlive the batch. The caller synchronizes host access and
    /// retires all GPU references before dropping or replacing the batch.
    pub(crate) unsafe fn create(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        descriptions: &[TitleAttachmentDesc],
    ) -> Result<Self> {
        let specs = descriptions
            .iter()
            .copied()
            .enumerate()
            .map(|(index, desc)| {
                SceneTarget::describe(desc)
                    .with_context(|| format!("validate scene target {index}"))
            })
            .collect::<Result<Vec<_>>>()?;
        let mut targets = Vec::with_capacity(specs.len());
        for (index, (spec, primary_usage, companion_usage, separate_sampled)) in
            specs.into_iter().enumerate()
        {
            let target = unsafe {
                SceneTarget::create(
                    instance,
                    physical,
                    device,
                    spec,
                    primary_usage,
                    companion_usage,
                    separate_sampled,
                )
            }
            .with_context(|| format!("create scene target {index} ({:?})", spec.format))?;
            targets.push(target);
        }
        Ok(Self { targets })
    }

    pub(crate) fn targets(&self) -> &[SceneTarget] {
        &self.targets
    }
}

pub(crate) struct SceneTarget {
    // Rust drops fields in declaration order. Both companion views precede the
    // image owner and therefore also unwind safely on partial batch creation.
    companion: OwnedImageView,
    separate_sampled: Option<OwnedImageView>,
    primary: OwnedAttachment,
}

impl SceneTarget {
    fn validate_shape(desc: TitleAttachmentDesc) -> Result<()> {
        ensure!(
            desc.kind == 1
                && desc.layout_request == 0xff
                && desc.layers == 1
                && desc.mip_levels == 1
                && desc.sample_mode == 0
                && (desc.options == 0 || (desc.format, desc.usage_flags, desc.options) == (0x14, 0x148, 1))
                && (1..=u32::from(u16::MAX)).contains(&desc.extent.width)
                && (1..=u32::from(u16::MAX)).contains(&desc.extent.height),
            "unsupported title scene target shape: {desc:?}"
        );
        Ok(())
    }

    fn describe(
        desc: TitleAttachmentDesc,
    ) -> Result<(AttachmentSpec, vk::ImageUsageFlags, vk::ImageUsageFlags, bool)> {
        Self::validate_shape(desc)?;
        let sampled = vk::ImageUsageFlags::SAMPLED;
        // 0x042383BD owns a depth attachment. 0x0423840D requests
        // its depth-plane texture view on the same backing.
        if matches!((desc.format, desc.usage_flags, desc.option_byte, desc.clear),
            (0x14, 0x1c8, 0x10, StartupClear::Depth(0.0))
            | (0x14, 0x148 | 0x48, 0, StartupClear::Depth(0.0)))
        {
            let depth = vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT;
            return Ok((
                AttachmentSpec {
                    extent: desc.extent,
                    format: vk::Format::D32_SFLOAT,
                    usage: depth | sampled,
                    samples: vk::SampleCountFlags::TYPE_1,
                    range: vk::ImageSubresourceRange::default()
                        .aspect_mask(vk::ImageAspectFlags::DEPTH)
                        .level_count(1)
                        .layer_count(1),
                    clear: desc.clear,
                },
                depth,
                sampled,
                false,
            ));
        }
        let color_sampled = vk::ImageUsageFlags::COLOR_ATTACHMENT | sampled;
        let (format, primary_usage, separate_sampled, clear) =
            match (desc.format, desc.usage_flags, desc.option_byte, desc.clear) {
                // 0x04236F85, 0x042371D7, 0x04237433. Engine table
                // 0x09E8E040 -> AGC 0x14 (UINT class 4, one 32-bit lane).
                // 0x03839FC8 / 0x0383A17E select writable companions, and
                // 0x03839E28 / 0x03840E55 select the separate sampled views.
                (0x2a, 0x88, 0, StartupClear::Color([0.0, 0.0, 0.0, 0.0])) => (
                    vk::Format::R32_UINT,
                    sampled,
                    true,
                    StartupClear::UintColor([0; 4]),
                ),
                // 0x04237865/0x042378CA and 0x042382E9/0x0423834D
                // publish color and writable records. 0x0120A981 and
                // 0x036A1C02 bind the respective writable records.
                (0x2a, 0xa8, 0x10 | 0, StartupClear::Color([0.0, 0.0, 0.0, 0.0])) => (
                    vk::Format::R32_UINT,
                    color_sampled,
                    false,
                    StartupClear::UintColor([0; 4]),
                ),
                // 0x04238217/0x0423827B and 0x0642819E. Engine 0x3D maps
                // to AGC 0x01, a single 8-bit UNORM component.
                (0x3d, 0xa8, 0 | 0x13, StartupClear::Color([0.0, 0.0, 0.0, 0.0])) => {
                    (vk::Format::R8_UNORM, color_sampled, false, desc.clear)
                }
                // 0x04237DF3 creates the backing, 0x04237E24 the attachment
                // and 0x04237E98 its writable view. AGC 0x05 is R8_UINT.
                (0x3e, 0xa8, 3, StartupClear::Color([0.0, 0.0, 0.0, 1.0])) => (
                    vk::Format::R8_UINT, color_sampled, false, StartupClear::UintColor([0, 0, 0, 1]),
                ),
                // 0x04237A44 and 0x04237BFE specify AGC 0x40 and 0x3E.
                // The first companion is bound to the writable slot at 0x0120AC62.
                (0x10, 0xa8, 3, StartupClear::Color([0.0, 0.0, 0.0, 0.0])) => {
                    (vk::Format::R32G32_SFLOAT, color_sampled, false, desc.clear)
                }
                (0x11, 0xa8, 3, StartupClear::Color([0.0, 0.0, 0.0, 0.0])) => (
                    vk::Format::R32G32_UINT, color_sampled, false, StartupClear::UintColor([0; 4]),
                ),
                // 0x04238B38 / 0x04238C19 select AGC 0x32 or 0x24 from the
                // engine's output mode byte and request a writable companion.
                (0x18, 0xa8, 0x10 | 0x13, StartupClear::Color([0.0, 0.0, 0.0, 0.0])) => (
                    vk::Format::A2B10G10R10_UNORM_PACK32, color_sampled, false, desc.clear,
                ),
                (0x1a, 0xa8, 0x10 | 0x13, StartupClear::Color([0.0, 0.0, 0.0, 0.0])) => (
                    vk::Format::B10G11R11_UFLOAT_PACK32, color_sampled, false, desc.clear,
                ),
                // 0x04237CE5 supplies a broadcast binary32 +infinity tuple.
                // Retain the logical tuple here. Packing it belongs to clear execution.
                (0x2a, 0xa8, 3, StartupClear::Color(rgba)) if rgba == [f32::INFINITY; 4] => {
                    (vk::Format::R32_UINT, color_sampled, false, desc.clear)
                }
                (0x56, ..) => bail!("packed scene target publication awaits title shader evidence"),
                // 0x042386AA/0x0423870E and 0x042389E4/0x04238A3E;
                // AGC 0x16, float class 7. 0x0315E4C7 and 0x0315E343
                // track writes through the companions. These are color-aspect
                // R32 images on this path, whose usage omits depth attachment.
                (0x29, 0x88, 0x10, StartupClear::Color([0.0, 0.0, 0.0, 0.0])) => {
                    (vk::Format::R32_SFLOAT, sampled, false, desc.clear)
                }
                (0x10, 0x88, 0x10, StartupClear::Color([0.0, 0.0, 0.0, 0.0])) => {
                    (vk::Format::R32G32_SFLOAT, sampled, false, desc.clear)
                }
                (0x2a, 0x88, 0x10, StartupClear::Color([0.0, 0.0, 0.0, 0.0])) => (
                    vk::Format::R32_UINT, sampled, false, StartupClear::UintColor([0; 4]),
                ),
                (0x3e, 0x88, 0x10, StartupClear::Color([0.0, 0.0, 0.0, 0.0])) => (
                    vk::Format::R8_UINT, sampled, false, StartupClear::UintColor([0; 4]),
                ),
                // 0x04239998 and 0x04239B67 preserve the engine's AGC 0x39
                // signed normalized recipe while recomputing each extent.
                (0x1f, 0x88, 0x10, StartupClear::Color([0.0, 0.0, 0.0, 0.0])) => {
                    (vk::Format::R8G8B8A8_SNORM, sampled, false, desc.clear)
                }
                _ => bail!("unsupported title scene target format, usage, or clear: {desc:?}"),
            };
        Ok((
            AttachmentSpec {
                extent: desc.extent,
                format,
                usage: primary_usage | vk::ImageUsageFlags::STORAGE,
                samples: vk::SampleCountFlags::TYPE_1,
                range: vk::ImageSubresourceRange::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .level_count(1)
                    .layer_count(1),
                clear,
            },
            primary_usage,
            vk::ImageUsageFlags::STORAGE,
            separate_sampled,
        ))
    }

    unsafe fn create(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        spec: AttachmentSpec,
        primary_usage: vk::ImageUsageFlags,
        companion_usage: vk::ImageUsageFlags,
        separate_sampled: bool,
    ) -> Result<Self> {
        let primary = unsafe {
            OwnedAttachment::create_with_view_usage(instance, physical, device, spec, primary_usage)
        }?;
        let companion = unsafe { OwnedImageView::create(&primary, companion_usage) }
            .context("create scene target companion")?;
        let separate_sampled = separate_sampled
            .then(|| unsafe { OwnedImageView::create(&primary, vk::ImageUsageFlags::SAMPLED) })
            .transpose()
            .context("create scene target sampled companion")?;
        Ok(Self {
            companion,
            separate_sampled,
            primary,
        })
    }

    pub(crate) fn primary(&self) -> AttachmentBinding<'_> {
        self.primary
            .spec
            .binding(&self.primary.image, &self.primary.view)
    }

    pub(crate) fn companion(&self) -> AttachmentBinding<'_> {
        self.primary
            .spec
            .binding(&self.primary.image, &self.companion.view)
    }

    /// The extra sampled record published by the three half-resolution sites.
    pub(crate) fn sampled_companion(&self) -> Option<AttachmentBinding<'_>> {
        self.separate_sampled.as_ref().map(|sampled| {
            self.primary
                .spec
                .binding(&self.primary.image, &sampled.view)
        })
    }
}

/// Resource lease for the 0x04237561 primary and 0x042375C5 companion.
/// The title publication path stays gated in SceneTarget::describe.
#[allow(dead_code)]
pub(crate) struct PackedSceneTarget {
    // Both views must be destroyed before the shared backing.
    storage: OwnedImageView,
    primary: OwnedAttachment,
}

#[allow(dead_code)]
impl PackedSceneTarget {
    /// Realize the backing and views for the retail format-0x56 producer.
    ///
    /// # Safety
    /// The instance and device must use Vulkan 1.2+ and the device must belong
    /// to the supplied physical device. Keep it alive until drop. Synchronize
    /// host access and retire all GPU uses of either view before dropping.
    pub(crate) unsafe fn create(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        desc: TitleAttachmentDesc,
    ) -> Result<Self> {
        SceneTarget::validate_shape(desc)?;
        ensure!(
            desc.format == 0x56
                && desc.usage_flags == 0xa8
                && desc.option_byte == 0
                && desc.clear == StartupClear::Color([1.0; 4]),
            "unsupported packed scene target description: {desc:?}"
        );
        ensure!(
            unsafe { instance.get_physical_device_properties(physical) }.api_version
                >= vk::API_VERSION_1_2,
            "packed scene target requires Vulkan 1.2 image format lists"
        );

        // Engine table 0x09E8E1A0 maps this to linear AGC 0x86: B/G/R/A
        // from low to high bits. 0x00931E20 samples the primary, 0x0644E7A5
        // selects it as an MRT, and 0x0092FE67 binds the writable companion.
        let packed = vk::Format::A1R5G5B5_UNORM_PACK16;
        let uint = vk::Format::R16_UINT;
        let primary_usage = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::COLOR_ATTACHMENT;
        let storage_usage = vk::ImageUsageFlags::STORAGE;
        for (format, required) in [
            (
                packed,
                vk::FormatFeatureFlags::SAMPLED_IMAGE | vk::FormatFeatureFlags::COLOR_ATTACHMENT,
            ),
            (uint, vk::FormatFeatureFlags::STORAGE_IMAGE),
        ] {
            let properties =
                unsafe { instance.get_physical_device_format_properties(physical, format) };
            ensure!(
                properties.optimal_tiling_features.contains(required),
                "packed scene view format {format:?} lacks optimal tiling features {required:?}"
            );
        }

        let spec = AttachmentSpec {
            extent: desc.extent,
            format: packed,
            usage: primary_usage | storage_usage,
            samples: vk::SampleCountFlags::TYPE_1,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1),
            clear: desc.clear,
        };
        let flags = vk::ImageCreateFlags::MUTABLE_FORMAT | vk::ImageCreateFlags::EXTENDED_USAGE;
        let formats = [packed, uint];
        let mut query_formats = vk::ImageFormatListCreateInfo::default().view_formats(&formats);
        let query = vk::PhysicalDeviceImageFormatInfo2::default()
            .format(spec.format)
            .ty(vk::ImageType::TYPE_2D)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(spec.usage)
            .flags(flags)
            .push_next(&mut query_formats);
        let mut properties = vk::ImageFormatProperties2::default();
        unsafe {
            instance.get_physical_device_image_format_properties2(physical, &query, &mut properties)
        }
        .context("query packed scene backing with its two view formats")?;
        let mut image_formats = vk::ImageFormatListCreateInfo::default().view_formats(&formats);
        let info = spec.image_info().flags(flags).push_next(&mut image_formats);
        let primary = unsafe {
            OwnedAttachment::allocate(
                instance,
                physical,
                device,
                spec,
                primary_usage,
                &info,
                properties.image_format_properties,
            )
        }
        .context("create packed scene primary")?;
        let storage = OwnedImageView {
            device: device.clone(),
            view: unsafe { primary.create_view_with_format(uint, storage_usage) }
                .context("create packed scene R16_UINT storage view")?,
        };
        Ok(Self { storage, primary })
    }

    pub(crate) fn primary(&self) -> AttachmentBinding<'_> {
        self.primary
            .spec
            .binding(&self.primary.image, &self.primary.view)
    }

    /// Borrow the typed view for an r16ui shader. The pass owns the layout
    /// transitions and visibility between its accesses to the shared subresource.
    ///
    /// # Safety
    /// The caller must pass the core feature bits actually enabled at creation
    /// of this logical device and verify the shader's packed-word semantics.
    pub(crate) unsafe fn storage_view(
        &self,
        enabled_features: &vk::PhysicalDeviceFeatures,
    ) -> Result<&vk::ImageView> {
        ensure!(
            enabled_features.shader_storage_image_extended_formats == vk::TRUE,
            "packed scene shader requires enabled shaderStorageImageExtendedFormats"
        );
        Ok(&self.storage.view)
    }
}

struct OwnedImageView {
    device: Device,
    view: vk::ImageView,
}

impl OwnedImageView {
    unsafe fn create(attachment: &OwnedAttachment, usage: vk::ImageUsageFlags) -> Result<Self> {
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

struct OwnedAttachment {
    device: Device,
    spec: AttachmentSpec,
    image: vk::Image,
    memory: vk::DeviceMemory,
    view: vk::ImageView,
}

impl OwnedAttachment {
    unsafe fn create(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        spec: AttachmentSpec,
    ) -> Result<Self> {
        unsafe { Self::create_with_view_usage(instance, physical, device, spec, spec.usage) }
    }

    unsafe fn create_with_view_usage(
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

    unsafe fn allocate(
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

    unsafe fn create_view(
        &self,
        usage: vk::ImageUsageFlags,
    ) -> ash::prelude::VkResult<vk::ImageView> {
        unsafe { self.create_view_with_format(self.spec.format, usage) }
    }

    unsafe fn create_view_with_format(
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

pub(crate) struct PrimaryOutputTarget {
    spec: AttachmentSpec,
    title_slot_count: u32,
}

impl PrimaryOutputTarget {
    pub(crate) fn new(
        desc: TitleAttachmentDesc,
        title_slot_count: u32,
        secondary_enabled: bool,
    ) -> Result<Self> {
        ensure!(title_slot_count != 0, "title primary output has no slots");
        ensure!(!secondary_enabled, "secondary output is unsupported");
        Ok(Self {
            spec: AttachmentSpec::from_title(desc, false)?,
            title_slot_count,
        })
    }

    pub(crate) fn image_format(&self) -> vk::Format {
        self.spec.format
    }

    pub(crate) fn extent(&self) -> vk::Extent2D {
        self.spec.extent
    }

    pub(crate) fn title_slot_count(&self) -> u32 {
        self.title_slot_count
    }

    pub(crate) fn image_usage(&self) -> vk::ImageUsageFlags {
        self.spec.usage
    }

    /// Validate the parameters used by the output owner's successful creation.
    pub(crate) fn check_swapchain(&self, info: &vk::SwapchainCreateInfoKHR<'_>) -> Result<()> {
        ensure!(
            info.image_extent == self.spec.extent
                && info.image_format == self.image_format()
                && info.image_color_space == vk::ColorSpaceKHR::SRGB_NONLINEAR
                && info.image_array_layers == 1
                && info.image_usage.contains(self.spec.usage),
            "swapchain does not match the title primary output extent, format, or usage"
        );
        Ok(())
    }

    /// Borrow the acquired slot from the output owner. The caller supplies the
    /// native index after mapping the selected engine slot to this frame's acquisition.
    ///
    /// # Safety
    /// The info must describe the live swapchain that owns the images. The views
    /// must be its corresponding live 2D color views with the same format and
    /// full single-mip, single-layer range. The index must be acquired for the
    /// current frame and the owner must retain it through GPU completion.
    pub(crate) unsafe fn bind_acquired<'a>(
        &self,
        info: &vk::SwapchainCreateInfoKHR<'_>,
        images: &'a [vk::Image],
        views: &'a [vk::ImageView],
        title_slot: u32,
        acquired_index: u32,
    ) -> Result<AttachmentBinding<'a>> {
        self.check_swapchain(info)?;
        ensure!(
            title_slot < self.title_slot_count,
            "title primary output slot is out of range"
        );
        ensure!(
            images.len() >= self.title_slot_count as usize,
            "swapchain has fewer images than the title's slot count"
        );
        ensure!(
            images.len() == views.len(),
            "swapchain image and view counts differ"
        );
        let index = acquired_index as usize;
        let image = images
            .get(index)
            .context("acquired swapchain index is out of range")?;
        let view = &views[index];
        ensure!(
            *image != vk::Image::null() && *view != vk::ImageView::null(),
            "acquired swapchain attachment has null handles"
        );
        Ok(self.spec.binding(image, view))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::Entry;

    fn auxiliary_descriptions(sample_mode: u8) -> (TitleAttachmentDesc, TitleAttachmentDesc) {
        let color = TitleAttachmentDesc {
            extent: vk::Extent2D {
                width: 1,
                height: 1,
            },
            layers: 1,
            kind: 1,
            format: 0x1c,
            layout_request: 0xff,
            sample_mode,
            mip_levels: 1,
            options: 1,
            option_byte: 0,
            usage_flags: 0x28,
            clear: StartupClear::Color([1.0; 4]),
        };
        let depth = TitleAttachmentDesc {
            format: 0x14,
            usage_flags: 0x48,
            clear: StartupClear::Depth(0.0),
            ..color
        };
        (color, depth)
    }

    #[test]
    fn primary_output_format_selection() -> Result<()> {
        let (color, _) = auxiliary_descriptions(2);
        let desc = TitleAttachmentDesc {
            extent: vk::Extent2D {
                width: 1920,
                height: 1080,
            },
            sample_mode: 0,
            options: 0x800,
            clear: StartupClear::Color([0.0; 4]),
            ..color
        };
        let primary = PrimaryOutputTarget::new(desc, 2, false)?;
        assert_eq!(primary.image_format(), vk::Format::R8G8B8A8_UNORM);
        assert_eq!(primary.spec.samples, vk::SampleCountFlags::TYPE_1);
        assert_eq!(primary.spec.clear, StartupClear::Color([0.0; 4]));
        let compatible = vk::SwapchainCreateInfoKHR::default()
            .image_format(vk::Format::R8G8B8A8_UNORM)
            .image_extent(desc.extent)
            .image_color_space(vk::ColorSpaceKHR::SRGB_NONLINEAR)
            .image_array_layers(1)
            .image_usage(vk::ImageUsageFlags::COLOR_ATTACHMENT);
        primary.check_swapchain(&compatible)?;
        assert!(
            primary
                .check_swapchain(&compatible.image_format(vk::Format::B8G8R8A8_UNORM))
                .is_err()
        );
        assert!(
            primary
                .check_swapchain(&compatible.image_format(vk::Format::R8G8B8A8_SRGB))
                .is_err()
        );
        let srgb = PrimaryOutputTarget::new(
            TitleAttachmentDesc {
                format: 0x1d,
                ..desc
            },
            2,
            false,
        )?;
        srgb.check_swapchain(&compatible.image_format(vk::Format::R8G8B8A8_SRGB))?;
        assert!(srgb.check_swapchain(&compatible).is_err());
        for format in [0x18, 0x0a] {
            assert!(
                PrimaryOutputTarget::new(TitleAttachmentDesc { format, ..desc }, 2, false).is_err()
            );
        }
        assert!(PrimaryOutputTarget::new(desc, 0, false).is_err());
        assert!(PrimaryOutputTarget::new(desc, 2, true).is_err());
        let companion_desc = TitleAttachmentDesc {
            usage_flags: 0xa8,
            option_byte: 0x10,
            ..desc
        };
        let companion = PrimaryOutputTarget::new(companion_desc, 2, false)?;
        assert!(companion.check_swapchain(&compatible).is_err());
        companion
            .check_swapchain(&compatible.image_usage(
                vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::STORAGE,
            ))?;
        assert!(
            PrimaryOutputTarget::new(
                TitleAttachmentDesc {
                    format: 0x1d,
                    ..companion_desc
                },
                2,
                false
            )
            .is_err()
        );
        Ok(())
    }

    struct TestInstance(Instance);

    impl Drop for TestInstance {
        fn drop(&mut self) {
            unsafe { self.0.destroy_instance(None) };
        }
    }

    struct TestDevice(Device);

    impl Drop for TestDevice {
        fn drop(&mut self) {
            unsafe { self.0.destroy_device(None) };
        }
    }

    #[test]
    fn auxiliary_vulkan_lifetimes() -> Result<()> {
        unsafe {
            let entry = Entry::load()?;
            let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_1);
            let owner = TestInstance(entry.create_instance(
                &vk::InstanceCreateInfo::default().application_info(&app),
                None,
            )?);
            let instance = &owner.0;
            let physical = *instance
                .enumerate_physical_devices()?
                .first()
                .context("no Vulkan physical device")?;
            let properties = instance.get_physical_device_properties(physical);
            ensure!(
                properties.api_version >= vk::API_VERSION_1_1,
                "test requires Vulkan 1.1"
            );
            let family = instance
                .get_physical_device_queue_family_properties(physical)
                .iter()
                .position(|q| q.queue_count > 0 && q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
                .context("test device has no graphics queue")?;
            let queue = vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family as u32)
                .queue_priorities(&[1.0]);
            let device = TestDevice(instance.create_device(
                physical,
                &vk::DeviceCreateInfo::default().queue_create_infos(&[queue]),
                None,
            )?);
            for (mode, samples) in [
                (2, vk::SampleCountFlags::TYPE_4),
                (3, vk::SampleCountFlags::TYPE_8),
            ] {
                let (color, depth) = auxiliary_descriptions(mode);
                let supports = |desc| {
                    let spec = AttachmentSpec::from_title(desc, true).unwrap();
                    instance
                        .get_physical_device_image_format_properties(
                            physical,
                            spec.format,
                            vk::ImageType::TYPE_2D,
                            vk::ImageTiling::OPTIMAL,
                            spec.usage,
                            vk::ImageCreateFlags::empty(),
                        )
                        .is_ok_and(|p| p.sample_counts.contains(spec.samples))
                };
                let supported = supports(color) && supports(depth);
                ensure!(
                    mode != 2 || supported,
                    "test requires native 4x auxiliary formats"
                );
                for _ in 0..2 {
                    let pair =
                        AuxiliaryTargets::create(instance, physical, &device.0, color, depth);
                    if !supported {
                        assert!(pair.is_err(), "unsupported mode {mode} must fail");
                        continue;
                    }
                    let pair = pair?;
                    let color = pair.color();
                    let depth = pair.depth();
                    assert_eq!(color.format, vk::Format::R8G8B8A8_UNORM);
                    assert_eq!(depth.format, vk::Format::D32_SFLOAT);
                    assert_eq!(color.range.aspect_mask, vk::ImageAspectFlags::COLOR);
                    assert_eq!(depth.range.aspect_mask, vk::ImageAspectFlags::DEPTH);
                    assert_eq!(color.clear.as_vulkan().color.float32, [1.0; 4]);
                    assert_eq!(depth.clear.as_vulkan().depth_stencil.depth, 0.0);
                    for binding in [color, depth] {
                        assert_ne!(*binding.image, vk::Image::null());
                        assert_ne!(*binding.view, vk::ImageView::null());
                        assert_eq!(binding.samples, samples);
                        assert_eq!(
                            binding.extent,
                            vk::Extent2D {
                                width: 1,
                                height: 1
                            }
                        );
                        assert_eq!(binding.range.level_count, 1);
                        assert_eq!(binding.range.layer_count, 1);
                    }
                }
                println!(
                    "{samples:?}: {}",
                    if supported {
                        "created and dropped twice"
                    } else {
                        "rejected"
                    }
                );
            }
            let (color, depth) = auxiliary_descriptions(2);
            let mismatch = TitleAttachmentDesc {
                sample_mode: 3,
                ..depth
            };
            assert!(
                AuxiliaryTargets::create(instance, physical, &device.0, color, mismatch).is_err()
            );
            Ok(())
        }
    }
}
#[path = "startup_regular_targets.rs"]
pub(crate) mod startup_regular_targets;

#[path = "startup_mirror_targets.rs"]
pub(crate) mod startup_mirror_targets;
#[path = "startup_row180_nested_subsurface.rs"]
pub(crate) mod startup_row180_nested_subsurface;
#[path = "startup_row180_subsurface_half_target.rs"]
pub(crate) mod startup_row180_subsurface_half_target;
#[allow(dead_code)] // Bound by the row 179 native startup and render cuts.
#[path = "startup_taa_resources.rs"]
pub(crate) mod startup_taa_resources;
#[path = "startup_taa_transient_pair.rs"]
mod startup_taa_transient_pair;
#[path = "startup_display_direct.rs"]
pub(crate) mod startup_display_direct;
#[path = "startup_display_context.rs"]
pub(crate) mod startup_display_context;
#[path = "startup_deferred_frame_targets.rs"]
pub(crate) mod startup_deferred_frame_targets;
#[path = "startup_deferred_lighting_targets.rs"]
pub(crate) mod startup_deferred_lighting_targets;
#[path = "startup_row180_scaled_targets.rs"]
pub(crate) mod startup_row180_scaled_targets;
#[allow(dead_code)] // The pass/placement consumers remain guarded.
#[path = "startup_row189_visibility_attachment.rs"]
pub(crate) mod startup_row189_visibility_attachment;
#[path = "startup_row181_terrain_ped.rs"]
pub(crate) mod startup_row181_terrain_ped;
#[path = "startup_row181_river.rs"]
pub(crate) mod startup_row181_river;
#[path = "startup_luminance_pyramid.rs"]
pub(crate) mod startup_luminance_pyramid;
#[path = "startup_freeze_frame.rs"]
mod startup_freeze_frame;


#[allow(dead_code)] // Individual consumers are attached at their engine producers.
#[path = "startup_luminance_resources.rs"]
pub(crate) mod startup_luminance_resources;

#[allow(dead_code)] // Typed bindings are consumed by the corresponding frame producers.
#[path = "startup_display_direct_suffix.rs"]
pub(crate) mod startup_display_direct_suffix;
#[path = "startup_row180_hair_target_bank.rs"]
pub(crate) mod startup_row180_hair_target_bank;
#[path = "startup_row180_ph_g4.rs"]
pub(crate) mod startup_row180_ph_g4;
#[path = "startup_row180_ph_g1.rs"]
pub(crate) mod startup_row180_ph_g1;
