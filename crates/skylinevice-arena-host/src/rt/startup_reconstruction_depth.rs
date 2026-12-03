//! Native backing and view contracts for scene attachment 5 only.
//! Allocation leaves both aspects undefined and records no GPU work.

use super::{AttachmentSpec, OwnedAttachment, OwnedImageView, StartupClear};
use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, vk};

pub(crate) const FORMAT: vk::Format = vk::Format::D32_SFLOAT_S8_UINT;
pub(crate) const RETAIL_CLEAR: vk::ClearDepthStencilValue = vk::ClearDepthStencilValue {
    depth: 0.0,
    stencil: 7,
};
const BOTH: vk::ImageAspectFlags = vk::ImageAspectFlags::from_raw(
    vk::ImageAspectFlags::DEPTH.as_raw() | vk::ImageAspectFlags::STENCIL.as_raw(),
);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AttachmentMode {
    Writable,
    ReadOnlyBoth,
    ReadOnlyDepth,
    ReadOnlyStencil,
}

impl AttachmentMode {
    pub(crate) fn layout(self) -> vk::ImageLayout {
        match self {
            Self::Writable => vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
            Self::ReadOnlyBoth => vk::ImageLayout::DEPTH_STENCIL_READ_ONLY_OPTIMAL,
            Self::ReadOnlyDepth => vk::ImageLayout::DEPTH_READ_ONLY_STENCIL_ATTACHMENT_OPTIMAL,
            Self::ReadOnlyStencil => vk::ImageLayout::DEPTH_ATTACHMENT_STENCIL_READ_ONLY_OPTIMAL,
        }
    }

    /// The pass is responsible for matching pipeline writes, clears and stores to this mask.
    pub(crate) fn writable_aspects(self) -> vk::ImageAspectFlags {
        match self {
            Self::Writable => BOTH,
            Self::ReadOnlyBoth => vk::ImageAspectFlags::empty(),
            Self::ReadOnlyDepth => vk::ImageAspectFlags::STENCIL,
            Self::ReadOnlyStencil => vk::ImageAspectFlags::DEPTH,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DepthView {
    DepthSample,
    StencilSample,
    Attachment(AttachmentMode),
}

impl DepthView {
    pub(crate) fn range(self) -> vk::ImageSubresourceRange {
        let aspect = match self {
            Self::DepthSample => vk::ImageAspectFlags::DEPTH,
            Self::StencilSample => vk::ImageAspectFlags::STENCIL,
            Self::Attachment(_) => BOTH,
        };
        vk::ImageSubresourceRange::default()
            .aspect_mask(aspect)
            .level_count(1)
            .layer_count(1)
    }

    fn usage(self) -> vk::ImageUsageFlags {
        match self {
            Self::DepthSample | Self::StencilSample => vk::ImageUsageFlags::SAMPLED,
            Self::Attachment(_) => vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
        }
    }
}

/// Stock order; slot 0 is the stencil SRV (ELF 0x0D6FABF8), not a depth SRV.
const PUBLISHED_ALIASES: [DepthView; 4] = [
    DepthView::StencilSample,
    DepthView::Attachment(AttachmentMode::ReadOnlyBoth),
    DepthView::Attachment(AttachmentMode::ReadOnlyDepth),
    DepthView::Attachment(AttachmentMode::ReadOnlyStencil),
];

/// Called only at the verified scene slot 5 producer. The standard
/// attachment allocator retains format checks and device-local ownership.
/// `clear` must represent `RETAIL_CLEAR` in the shared pass metadata; it is
/// not executed here.
///
/// # Safety
/// This must be the Vulkan 1.1+ device for `physical`; it must outlive the
/// returned owner. Retire all references before releasing the allocation.
pub(super) unsafe fn create_primary(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    device: &Device,
    extent: vk::Extent2D,
    clear: StartupClear,
) -> Result<OwnedAttachment> {
    ensure!(
        extent.width != 0 && extent.height != 0,
        "empty reconstruction depth extent"
    );
    let root = DepthView::Attachment(AttachmentMode::Writable);
    let spec = AttachmentSpec {
        extent,
        format: FORMAT,
        usage: root.usage() | vk::ImageUsageFlags::SAMPLED,
        samples: vk::SampleCountFlags::TYPE_1,
        range: root.range(),
        clear,
    };
    unsafe {
        OwnedAttachment::create_with_view_usage(instance, physical, device, spec, root.usage())
    }
}

/// Store before the primary in the containing owner so views are destroyed first.
/// Publication tokens are addresses of the handle fields: keep this value in
/// stable storage after publication, exactly like the existing scene owner.
pub(crate) struct ReconstructionDepthViews {
    aliases: [OwnedImageView; 4],
    depth_sample: OwnedImageView,
}

impl ReconstructionDepthViews {
    /// All five views are created or none are returned. The writable combined
    /// view is already owned by `primary` and is not recreated here.
    ///
    /// # Safety
    /// The primary must outlive the views, and the caller must retire GPU
    /// references before dropping the views or their primary.
    pub(super) unsafe fn create(primary: &OwnedAttachment) -> Result<Self> {
        ensure!(
            primary.spec.format == FORMAT
                && primary.spec.range.aspect_mask == BOTH
                && primary.spec.usage.contains(
                    vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT
                ),
            "incorrect reconstruction depth backing"
        );
        let create = |role: DepthView| -> Result<_> {
            // Single-aspect SRVs retain the backing format; the view aspect
            // selects the float depth or unsigned stencil shader value.
            let mut usage = vk::ImageViewUsageCreateInfo::default().usage(role.usage());
            let info = vk::ImageViewCreateInfo::default()
                .image(primary.image)
                .view_type(vk::ImageViewType::TYPE_2D)
                .format(FORMAT)
                .subresource_range(role.range())
                .push_next(&mut usage);
            let view = unsafe { primary.device.create_image_view(&info, None) }
                .with_context(|| format!("create reconstruction depth view {role:?}"))?;
            Ok(OwnedImageView {
                device: primary.device.clone(),
                view,
            })
        };
        let [stencil, both_ro, depth_ro, stencil_ro] = PUBLISHED_ALIASES;
        Ok(Self {
            aliases: [
                create(stencil)?,
                create(both_ro)?,
                create(depth_ro)?,
                create(stencil_ro)?,
            ],
            depth_sample: create(DepthView::DepthSample)?,
        })
    }

    pub(crate) fn published_aliases(&self) -> [usize; 4] {
        self.aliases
            .each_ref()
            .map(|alias| std::ptr::from_ref(&alias.view).addr())
    }

    pub(crate) fn view(&self, role: DepthView) -> Option<&vk::ImageView> {
        if role == DepthView::DepthSample {
            return Some(&self.depth_sample.view);
        }
        PUBLISHED_ALIASES
            .iter()
            .position(|&alias| alias == role)
            .map(|i| &self.aliases[i].view)
    }
}

/// The pass chooses the actual usage; an allocated view is not evidence that
/// a producer ran. Sampling here is ordered *after* attachment use, not a
/// simultaneous attachment/sample feedback loop.
#[derive(Clone, Copy)]
pub(crate) enum DepthUse {
    Attachment(AttachmentMode),
    Sampled(vk::PipelineStageFlags2),
}

impl DepthUse {
    pub(crate) fn layout(self) -> vk::ImageLayout {
        match self {
            Self::Attachment(mode) => mode.layout(),
            Self::Sampled(_) => vk::ImageLayout::DEPTH_STENCIL_READ_ONLY_OPTIMAL,
        }
    }

    fn scope(self) -> (vk::PipelineStageFlags2, vk::AccessFlags2) {
        match self {
            Self::Attachment(mode) => {
                let mut access = vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ;
                if !mode.writable_aspects().is_empty() {
                    access |= vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE;
                }
                (
                    vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS
                        | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS,
                    access,
                )
            }
            Self::Sampled(shader_stages) => (shader_stages, vk::AccessFlags2::SHADER_SAMPLED_READ),
        }
    }
}

/// Same-queue synchronization2 barrier description; applies to the full shared
/// subresource even when the next shader only samples one plane. No separate
/// depth/stencil layout feature is required. `None` discards both aspects and
/// is only valid for first use or deliberate discard. Use actual nonempty
/// shader stages supported by the queue for `Sampled`.
///
/// The caller must track producer execution/content validity independently,
/// include any unsynchronized writes in its source scope, and use its own
/// submission/ownership transfer for a different queue.
pub(crate) fn depth_barrier(
    image: vk::Image,
    previous: Option<DepthUse>,
    next: DepthUse,
) -> vk::ImageMemoryBarrier2<'static> {
    let (src_stage, src_access) = previous.map_or(
        (vk::PipelineStageFlags2::NONE, vk::AccessFlags2::NONE),
        DepthUse::scope,
    );
    let (dst_stage, dst_access) = next.scope();
    vk::ImageMemoryBarrier2::default()
        .src_stage_mask(src_stage)
        .src_access_mask(src_access)
        .dst_stage_mask(dst_stage)
        .dst_access_mask(dst_access)
        .old_layout(previous.map_or(vk::ImageLayout::UNDEFINED, DepthUse::layout))
        .new_layout(next.layout())
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .image(image)
        .subresource_range(DepthView::Attachment(AttachmentMode::Writable).range())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sampling_views_select_one_plane_and_attachment_views_select_both() {
        use DepthView::*;
        assert_eq!(DepthSample.range().aspect_mask, vk::ImageAspectFlags::DEPTH);
        assert_eq!(
            StencilSample.range().aspect_mask,
            vk::ImageAspectFlags::STENCIL
        );
        assert_eq!(StencilSample.usage(), vk::ImageUsageFlags::SAMPLED);
        for mode in [
            AttachmentMode::Writable,
            AttachmentMode::ReadOnlyBoth,
            AttachmentMode::ReadOnlyDepth,
            AttachmentMode::ReadOnlyStencil,
        ] {
            assert_eq!(Attachment(mode).range().aspect_mask, BOTH);
            assert_eq!(
                Attachment(mode).usage(),
                vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT
            );
        }
        assert_eq!(
            PUBLISHED_ALIASES,
            [
                StencilSample,
                Attachment(AttachmentMode::ReadOnlyBoth),
                Attachment(AttachmentMode::ReadOnlyDepth),
                Attachment(AttachmentMode::ReadOnlyStencil)
            ]
        );
        assert_eq!(RETAIL_CLEAR.depth, 0.0);
        assert_eq!(RETAIL_CLEAR.stencil, 7);
    }

    #[test]
    fn attachment_modes_keep_the_other_plane_writable() {
        use AttachmentMode::*;
        let modes = [
            (
                Writable,
                vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
                BOTH,
            ),
            (
                ReadOnlyBoth,
                vk::ImageLayout::DEPTH_STENCIL_READ_ONLY_OPTIMAL,
                vk::ImageAspectFlags::empty(),
            ),
            (
                ReadOnlyDepth,
                vk::ImageLayout::DEPTH_READ_ONLY_STENCIL_ATTACHMENT_OPTIMAL,
                vk::ImageAspectFlags::STENCIL,
            ),
            (
                ReadOnlyStencil,
                vk::ImageLayout::DEPTH_ATTACHMENT_STENCIL_READ_ONLY_OPTIMAL,
                vk::ImageAspectFlags::DEPTH,
            ),
        ];
        for (mode, layout, writable) in modes {
            assert_eq!(mode.layout(), layout);
            assert_eq!(mode.writable_aspects(), writable);
        }
    }

    #[test]
    fn fixup_sampling_depends_on_both_attachment_test_stages() {
        let barrier = depth_barrier(
            vk::Image::null(),
            Some(DepthUse::Attachment(AttachmentMode::Writable)),
            DepthUse::Sampled(vk::PipelineStageFlags2::COMPUTE_SHADER),
        );
        assert_eq!(barrier.subresource_range.aspect_mask, BOTH);
        assert_eq!(
            barrier.src_stage_mask,
            vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS
                | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS
        );
        assert!(
            barrier
                .src_access_mask
                .contains(vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE)
        );
        assert_eq!(
            barrier.dst_stage_mask,
            vk::PipelineStageFlags2::COMPUTE_SHADER
        );
        assert_eq!(
            barrier.dst_access_mask,
            vk::AccessFlags2::SHADER_SAMPLED_READ
        );
        assert_eq!(
            barrier.new_layout,
            vk::ImageLayout::DEPTH_STENCIL_READ_ONLY_OPTIMAL
        );
        assert_eq!(barrier.src_queue_family_index, vk::QUEUE_FAMILY_IGNORED);
        assert_eq!(barrier.dst_queue_family_index, vk::QUEUE_FAMILY_IGNORED);
    }
}
