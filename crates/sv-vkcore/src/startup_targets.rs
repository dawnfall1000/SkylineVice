use anyhow::{Context, Result, bail, ensure};
use ash::{Device, Instance, vk};

use crate::vk_targets::{AttachmentSpec, OwnedAttachment, OwnedImageView};
pub use crate::vk_targets::{AttachmentBinding, StartupClear};

/// Fields decoded at the title's logical image producer, before backing allocation.
#[derive(Clone, Copy, Debug)]
pub struct TitleAttachmentDesc {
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

impl AttachmentSpec {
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

}

/// Native attachment, subresource and logical clear handed to pass preparation.
pub struct AuxiliaryTargets {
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
    pub unsafe fn create(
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

    pub fn color(&self) -> AttachmentBinding<'_> {
        self.color.spec.binding(&self.color.image, &self.color.view)
    }

    pub fn depth(&self) -> AttachmentBinding<'_> {
        self.depth.spec.binding(&self.depth.image, &self.depth.view)
    }
}

/// Full-size scene color from ELF 0x04236D03 and its writable companion
/// from 0x04236DAA. Both views select the same mip and layer of one image.
pub struct SceneColorTarget {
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
    pub unsafe fn create(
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

    pub fn color(&self) -> AttachmentBinding<'_> {
        self.color.spec.binding(&self.color.image, &self.color.view)
    }

    /// The pass owns the layout and synchronization for this shared subresource.
    pub fn companion(&self) -> AttachmentBinding<'_> {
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
pub struct SceneTargetBatch {
    targets: Vec<SceneTarget>,
}

pub struct SceneAttachment {
    depth_aliases: Option<[OwnedImageView; 4]>,
    primary: ScenePrimary,
}

/// r84: the image behind a scene attachment: a native-only image, or one adopted
/// from a stock engine record (title identity = the record).
enum ScenePrimary {
    Owned(OwnedAttachment),
    Record(RecordSceneAttachment),
}

/// r84: a scene attachment whose title identity is the stock engine view record
/// `CreateKeyedRenderTargetAndView` 0386A690 returned (keyedtarget owns the native
/// image and its views). `keep` holds the native texture, i.e. the image AND both
/// views; `view` is the attachment view (rendering scopes, clears) and
/// `sample_view` the separate SAMPLED view (every descriptor that samples it).
///
/// r104: keyedtarget restricts the attachment view with VkImageViewUsageCreateInfo
/// to the attachment usage, so it must never be sampled:
/// VUID-VkWriteDescriptorSet-descriptorType-00337 (descriptorsets): a
/// SAMPLED_IMAGE / COMBINED_IMAGE_SAMPLER imageView "must have been created with
/// the VK_IMAGE_USAGE_SAMPLED_BIT usage flag set"; with VkImageViewUsageCreateInfo
/// chained, its usage "overrides the implicit usage parameter inherited from
/// image creation time" (resources, VkImageViewUsageCreateInfo).
pub struct RecordSceneAttachment {
    pub record: usize,
    pub image: vk::Image,
    pub view: vk::ImageView,
    pub sample_view: vk::ImageView,
    pub spec: AttachmentSpec,
    pub keep: std::sync::Arc<dyn Send + Sync>,
}

impl RecordSceneAttachment {
    /// The attachment role (rendering scopes, clears).
    pub fn binding(&self) -> AttachmentBinding<'_> {
        self.spec.binding_titled(&self.image, &self.view, self.record)
    }

    /// The sample role (descriptors). Same image, range and title identity.
    pub fn sample_binding(&self) -> AttachmentBinding<'_> {
        self.spec.binding_titled(&self.image, &self.sample_view, self.record)
    }
}

impl SceneAttachment {
    /// Color roots selected by the nested display bank. The engine's clear
    /// value is pass metadata, consumed only if the real pass requests it.
    pub unsafe fn create_nested_display_color(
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

    pub unsafe fn create_nested_display_uint(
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
        Ok(Self { depth_aliases: None, primary: ScenePrimary::Owned(primary) })
    }

    /// Two stock B2–B5 factory outputs. The clear is pass metadata and
    /// creating the image records no GPU work.
    pub unsafe fn create_b2_b5_transient(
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
            primary: ScenePrimary::Owned(primary),
        })
    }

    pub unsafe fn create_transient_sampled_view(&self) -> Result<TransientSampledView> {
        Ok(TransientSampledView(unsafe {
            OwnedImageView::create(self.owned()?, vk::ImageUsageFlags::SAMPLED)
        }?))
    }

    /// Single-view resources from the fixed scene-tail producers. The
    /// caller retains the lease until every consumer has retired.
    pub unsafe fn create(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        desc: TitleAttachmentDesc,
    ) -> Result<Self> {
        let spec = Self::spec(desc)?;
        let primary = unsafe { OwnedAttachment::create(instance, physical, device, spec) }?;
        Ok(Self { depth_aliases: None, primary: ScenePrimary::Owned(primary) })
    }

    /// The native attachment contract of a scene-tail producer description.
    pub fn spec(desc: TitleAttachmentDesc) -> Result<AttachmentSpec> {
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
            // Engine usage bit 0x80 (written as storage): same root with STORAGE.
            (0x0a, 0xa8, StartupClear::Color([0.0, 0.0, 0.0, 0.0])) => (
                vk::Format::R16G16B16A16_SFLOAT,
                sampled | color | vk::ImageUsageFlags::STORAGE,
                vk::ImageAspectFlags::COLOR,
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
        Ok(spec)
    }

    /// Full-range STORAGE view of the root for engine storage requests on a
    /// root created with `STORAGE` usage (engine usage bit `0x80`).
    pub unsafe fn create_transient_storage_view(&self) -> Result<TransientStorageView> {
        ensure!(
            self.owned()?.spec.usage.contains(vk::ImageUsageFlags::STORAGE),
            "attachment was created without STORAGE usage"
        );
        Ok(TransientStorageView(unsafe {
            OwnedImageView::create(self.owned()?, vk::ImageUsageFlags::STORAGE)
        }?))
    }

    /// Usage of the published image (COLOR_ATTACHMENT | SAMPLED for the 0x1C/0x28 scene color).
    pub fn image_usage(&self) -> vk::ImageUsageFlags {
        match &self.primary {
            ScenePrimary::Owned(owned) => owned.spec.usage,
            ScenePrimary::Record(record) => record.spec.usage,
        }
    }

    /// r84: a scene attachment over the native image of a stock engine record.
    pub fn from_record(record: RecordSceneAttachment) -> Self {
        Self { depth_aliases: None, primary: ScenePrimary::Record(record) }
    }

    pub fn is_engine_record(&self) -> bool {
        matches!(self.primary, ScenePrimary::Record(_))
    }

    fn owned(&self) -> Result<&OwnedAttachment> {
        match &self.primary {
            ScenePrimary::Owned(owned) => Ok(owned),
            ScenePrimary::Record(record) => {
                bail!("scene attachment over engine record {:#x} has no native-only image views", record.record)
            }
        }
    }

    pub fn binding(&self) -> AttachmentBinding<'_> {
        match &self.primary {
            ScenePrimary::Owned(owned) => owned.spec.binding(&owned.image, &owned.view),
            ScenePrimary::Record(record) => record.binding(),
        }
    }

    /// r104: the view role for descriptors that sample this attachment. Only a
    /// record-backed attachment has a published separate SAMPLED view; the owned
    /// primary view is created with the attachment usage only (see
    /// `create_transient_sampled_view` for its sampled role), so it is refused.
    pub fn sample_binding(&self) -> Result<AttachmentBinding<'_>> {
        match &self.primary {
            ScenePrimary::Record(record) => Ok(record.sample_binding()),
            ScenePrimary::Owned(owned) => bail!(
                "owned scene attachment {:?} has no published sample view (its primary view is attachment-only)",
                owned.view
            ),
        }
    }

    /// All four aliases share the live reconstruction depth backing. The
    /// final three views have read-only masks for both planes, depth only and
    /// stencil only, respectively. Their pass bindings apply those masks.
    /// Addresses of already created depth aliases, without exclusive access.
    pub fn published_depth_aliases(&self) -> Option<[usize; 4]> {
        self.depth_aliases.as_ref().map(|views| {
            std::array::from_fn(|index| std::ptr::from_ref(&views[index].view).addr())
        })
    }

    pub fn depth_aliases(&mut self, previous: [usize; 4]) -> Result<[usize; 4]> {
        let addresses = |views: &[OwnedImageView; 4]| {
            std::array::from_fn(|index| std::ptr::from_ref(&views[index].view).addr())
        };
        if let Some(views) = self.depth_aliases.as_ref() {
            let current = addresses(views);
            ensure!(previous == current, "foreign scene depth alias publication");
            return Ok(current);
        }
        let primary = self.owned()?;
        ensure!(previous == [0; 4] && primary.spec.format == vk::Format::D32_SFLOAT,
            "unexpected scene depth alias backing or publication");
        let depth = vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT;
        // The views have identical ranges. The console options govern access
        // at binding time and do not change the Vulkan image-view layout.
        let view = |usage| unsafe { OwnedImageView::create(primary, usage) };
        let views = [view(vk::ImageUsageFlags::SAMPLED)?, view(depth)?, view(depth)?, view(depth)?];
        Ok(addresses(self.depth_aliases.insert(views)))
    }
}

pub struct TransientSampledView(OwnedImageView);

pub struct TransientStorageView(OwnedImageView);

impl TransientStorageView {
    pub fn handle(&self) -> vk::ImageView {
        self.0.view
    }
}

impl TransientSampledView {
    pub fn handle(&self) -> vk::ImageView {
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
    pub unsafe fn create(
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

    pub fn targets(&self) -> &[SceneTarget] {
        &self.targets
    }
}

pub struct SceneTarget {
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
                // Format 0x56 is owned by PackedSceneTarget (CPU view record plus
                // two views); it is never a plain SceneTarget.
                (0x56, ..) => bail!("format 0x56 publishes through PackedSceneTarget, not SceneTargetBatch"),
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

    pub fn primary(&self) -> AttachmentBinding<'_> {
        self.primary
            .spec
            .binding(&self.primary.image, &self.primary.view)
    }

    pub fn companion(&self) -> AttachmentBinding<'_> {
        self.primary
            .spec
            .binding(&self.primary.image, &self.companion.view)
    }

    /// The extra sampled record published by the three half-resolution sites.
    pub fn sampled_companion(&self) -> Option<AttachmentBinding<'_>> {
        self.separate_sampled.as_ref().map(|sampled| {
            self.primary
                .spec
                .binding(&self.primary.image, &sampled.view)
        })
    }
}

/// Resource lease for the 0x04237561 primary and 0x042375C5 companion.
/// The title publication path (`skylinevice_create_startup_scene_target`, site
/// 0x04247561) realizes it here rather than in `SceneTarget::describe`: the
/// engine record published to ELF 0x0BF1A400 is a CPU view record, not a bare
/// Vulkan view, so it needs its own owner.
pub struct PackedSceneTarget {
    // Both views must be destroyed before the shared backing.
    storage: OwnedImageView,
    primary: OwnedAttachment,
}

impl PackedSceneTarget {
    /// The engine description the stock producer at ELF 0x04237531..0x0423755C
    /// passes for this target: format 0x56, usage 0xA8, no option byte, white
    /// clear. The extent is the engine's own (2560x1440 in the observed boot).
    pub fn accepts(desc: &TitleAttachmentDesc) -> bool {
        desc.format == 0x56
            && desc.usage_flags == 0xa8
            && desc.option_byte == 0
            && desc.clear == StartupClear::Color([1.0; 4])
    }

    /// Realize the backing and views for the retail format-0x56 producer.
    ///
    /// # Safety
    /// The instance and device must use Vulkan 1.2+ and the device must belong
    /// to the supplied physical device. Keep it alive until drop. Synchronize
    /// host access and retire all GPU uses of either view before dropping.
    pub unsafe fn create(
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
        // TRANSFER_DST serves the engine's creation clear (white), recorded by the
        // reader choke at first attachment use (`prepare_attachment`).
        let primary_usage = vk::ImageUsageFlags::SAMPLED
            | vk::ImageUsageFlags::COLOR_ATTACHMENT
            | vk::ImageUsageFlags::TRANSFER_DST;
        let storage_usage = vk::ImageUsageFlags::STORAGE;
        for (format, required) in [
            (
                packed,
                vk::FormatFeatureFlags::SAMPLED_IMAGE
                    | vk::FormatFeatureFlags::COLOR_ATTACHMENT
                    | vk::FormatFeatureFlags::TRANSFER_DST,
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

    pub fn primary(&self) -> AttachmentBinding<'_> {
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
    pub unsafe fn storage_view(
        &self,
        enabled_features: &vk::PhysicalDeviceFeatures,
    ) -> Result<&vk::ImageView> {
        ensure!(
            enabled_features.shader_storage_image_extended_formats == vk::TRUE,
            "packed scene shader requires enabled shaderStorageImageExtendedFormats"
        );
        Ok(&self.storage.view)
    }

    /// Usage of the shared backing (sampled, colour attachment, creation clear, storage).
    pub fn image_usage(&self) -> vk::ImageUsageFlags {
        self.primary.spec.usage
    }

    /// Typed format of the writable companion view.
    pub fn storage_format(&self) -> vk::Format {
        vk::Format::R16_UINT
    }

    /// Stable identity of the writable (R16_UINT) companion view for the
    /// title-visible publication cell. Not a use of the view.
    pub fn storage_identity(&self) -> &vk::ImageView {
        &self.storage.view
    }
}


pub struct PrimaryOutputTarget {
    spec: AttachmentSpec,
    title_slot_count: u32,
}

impl PrimaryOutputTarget {
    pub fn new(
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

    pub fn image_format(&self) -> vk::Format {
        self.spec.format
    }

    pub fn extent(&self) -> vk::Extent2D {
        self.spec.extent
    }

    pub fn title_slot_count(&self) -> u32 {
        self.title_slot_count
    }

    pub fn image_usage(&self) -> vk::ImageUsageFlags {
        self.spec.usage
    }

    /// Prefer the title's buffering depth where possible, but Vulkan owns the
    /// physical image count. The engine ordinal is a frame input, not an image index.
    pub fn swapchain_image_request(&self, caps: &vk::SurfaceCapabilitiesKHR) -> Result<u32> {
        let min = caps.min_image_count;
        let max = caps.max_image_count;
        ensure!(
            min != 0 && (max == 0 || max >= min),
            "invalid surface image count bounds"
        );
        let preferred = min.max(self.title_slot_count);
        Ok(if max == 0 { preferred } else { preferred.min(max) })
    }

    /// Validate the parameters used by the output owner's successful creation.
    pub fn check_swapchain(&self, info: &vk::SwapchainCreateInfoKHR<'_>) -> Result<()> {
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
    pub unsafe fn bind_acquired<'a>(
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
        let caps = vk::SurfaceCapabilitiesKHR::default().min_image_count(1);
        assert_eq!(primary.swapchain_image_request(&caps)?, 2);
        assert_eq!(primary.swapchain_image_request(&caps.max_image_count(1))?, 1);
        assert_eq!(primary.swapchain_image_request(&caps.min_image_count(3))?, 3);
        assert!(primary.swapchain_image_request(&caps.min_image_count(2).max_image_count(1)).is_err());
        use ash::vk::Handle as _;
        let image = [vk::Image::from_raw(1)];
        let view = [vk::ImageView::from_raw(2)];
        // These stand-ins are only borrowed and compared, never sent to Vulkan.
        unsafe {
            let binding = primary.bind_acquired(&compatible, &image, &view, 1, 0)?;
            assert_eq!(binding.image, &image[0]);
            assert_eq!(binding.view, &view[0]);
            assert!(primary.bind_acquired(&compatible, &image, &view, 2, 0).is_err());
            assert!(primary.bind_acquired(&compatible, &image, &view, 1, 1).is_err());
        }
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


#[cfg(test)]
mod r84_record_scene_tests {
    use super::*;
    use ash::vk::Handle;

    #[test]
    fn record_scene_attachment_is_titled_by_the_record() {
        let desc = TitleAttachmentDesc {
            extent: vk::Extent2D { width: 1920, height: 1080 },
            layers: 1, kind: 1, format: 0x1c, layout_request: 0xff, sample_mode: 0, mip_levels: 1,
            options: 0, option_byte: 3, usage_flags: 0x28, clear: StartupClear::Color([0.0; 4]),
        };
        let spec = SceneAttachment::spec(desc).unwrap();
        assert_eq!((spec.format, spec.usage), (vk::Format::R8G8B8A8_UNORM, vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::COLOR_ATTACHMENT));
        let mut scene = SceneAttachment::from_record(RecordSceneAttachment {
            record: 0x10_0629_5f70,
            image: vk::Image::from_raw(7),
            view: vk::ImageView::from_raw(9),
            sample_view: vk::ImageView::from_raw(11),
            spec,
            keep: std::sync::Arc::new(()),
        });
        assert!(scene.is_engine_record());
        let binding = scene.binding();
        assert_eq!((binding.title, binding.view.as_raw(), binding.image.as_raw()), (0x10_0629_5f70, 9, 7));
        // r104: the sample role is the separate SAMPLED view of the same image.
        let sample = scene.sample_binding().unwrap();
        assert_eq!((sample.title, sample.view.as_raw(), sample.image.as_raw()), (0x10_0629_5f70, 11, 7));
        assert_eq!((sample.format, sample.extent), (binding.format, binding.extent));
        assert_eq!(sample.range.aspect_mask, binding.range.aspect_mask);
        assert_eq!(scene.image_usage(), spec.usage);
        // Native-only views (transient sampled/storage, depth aliases) need an owned image.
        assert!(unsafe { scene.create_transient_sampled_view() }.is_err());
        assert!(scene.depth_aliases([0; 4]).is_err());
        assert!(scene.published_depth_aliases().is_none());
    }
}
