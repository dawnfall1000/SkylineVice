//! Image dependencies for the mounted LUT bake and the writable postfx bank.
use super::{
    NativeBinding, ResolvedImage, check_sampled_volume, check_volume_shape, storage_facts,
};
use crate::native_post::compute::{
    ComputeAccess, Contents, ImageFacts, ImageReadiness, ResourceOwner, ResourceSnapshot,
};
use crate::startup_reader_chokes::{self as chokes, ImageRole, Recording};
use anyhow::{Context, Result, ensure};
use ash::vk;
use sv_frame::resource_access::Want;

fn checked_facts(source: &ResolvedImage, target: bool) -> Result<ImageFacts> {
    let f = source
        .facts
        .context("LUT view has no owner creation facts")?;
    ensure!(
        source.image == f.image
            && source.view == f.view
            && f.image != vk::Image::null()
            && f.view != vk::ImageView::null()
            && f.allocation_generation != 0,
        "LUT image or view does not match the retained allocation"
    );
    check_volume_shape(f.view_type, f.view_range, f.extent, f.layers, f.mips)?;
    ensure!(
        f.image_type == vk::ImageType::TYPE_3D
            && f.view_range.base_mip_level == 0
            && f.view_range.level_count == f.mips
            && f.samples == vk::SampleCountFlags::TYPE_1
            && f.tiling == vk::ImageTiling::OPTIMAL
            && f.usage.contains(f.view_usage),
        "expected a full LUT volume view"
    );
    if target {
        let expected = storage_facts(f.image, f.view, f.extent, f.usage, f.allocation_generation)?;
        ensure!(
            source.txd_upload.is_none()
                && f.mips == expected.mips
                && f.view_format == expected.view_format
                && f.view_usage == expected.view_usage,
            "expected the writable primary LUT bank view"
        );
    } else {
        ensure!(
            source.txd_upload.is_some() && f.view_usage.contains(vk::ImageUsageFlags::SAMPLED),
            "LUT sample needs an eager dictionary upload and sampled view"
        );
    }
    Ok(f)
}

fn check_tracked_sample(image: usize, f: &ImageFacts) -> Result<()> {
    let prior = chokes::tracked_whole_access(image, f.image)?;
    check_sampled_volume(
        f.view_type,
        f.view_range,
        f.extent,
        f.layers,
        f.mips,
        prior.map(|s| s.layout),
    )
}

/// Read-only check of the entire row before any target can be discarded.
pub(super) fn validate_source(image: usize, source: &ResolvedImage, target: bool) -> Result<()> {
    ensure!(image != 0, "missing LUT tracker image base");
    let f = checked_facts(source, target)?;
    if !target {
        check_tracked_sample(image, &f)?;
    }
    Ok(())
}

/// Caller checks completion of this row's exact TXD upload points and admits
/// only full, write-only bakes with exclusive ownership of the destination.
/// A failure after the discard requires aborting the unsubmitted segment.
pub(super) fn snapshot(
    rec: &mut Recording<'_>,
    image: usize,
    source: &ResolvedImage,
    batch: u64,
    target: bool,
) -> Result<ResourceSnapshot> {
    let frame = rec.key.context("LUT dispatch has no frame recording")?;
    ensure!(
        rec.frame == frame.generation()
            && rec.command != vk::CommandBuffer::null()
            && !rec.dynamic_rendering
            && image != 0,
        "LUT image dependency requires the active compute recording"
    );
    let f = checked_facts(source, target)?;
    let (access, contents, role, owner) = if target {
        (
            ComputeAccess::StorageWrite,
            Contents::Undefined,
            ImageRole::Color,
            "postfx LUT bank",
        )
    } else {
        (
            ComputeAccess::SampledRead,
            Contents::Initialized,
            ImageRole::Sampled,
            "mounted TXD LUT",
        )
    };
    let state = access.image_state().context("missing LUT image state")?;
    if target {
        // A newly active placement can overlap an earlier, different VkImage.
        // Order prior alias accesses before discarding the complete volume.
        chokes::begin_aliased_compute_write(rec, image, f.image, f.view_format, &source.lease)?;
    } else {
        // use_image can initialize missing subresources with a clear. Only
        // order existing, complete eager uploads here, without a clear path.
        check_tracked_sample(image, &f)?;
        chokes::apply_image_access(
            rec,
            image,
            f.image,
            f.view_format,
            Some((f.mips, f.layers)),
            None,
            Want::State(state),
            &source.lease,
        )?;
    }
    let tracked = chokes::tracked_whole_access(image, f.image)?
        .context("missing whole LUT dependency after transition")?;
    ensure!(
        tracked.layout == state.layout
            && tracked.stage.contains(state.stage)
            && tracked.access.contains(state.access),
        "LUT tracker does not cover the requested compute access"
    );
    let ready = ImageReadiness {
        frame,
        image: f.image,
        allocation_generation: f.allocation_generation,
        range: f.view_range,
        layout: state.layout,
        stage: state.stage,
        access: state.access,
        contents,
    };
    // SAFETY: the retained dictionary or writable bank lease supplied these
    // creation facts. The transition above precedes this dispatch on the
    // same recording. Only the completed eager upload supplies initial data.
    let proof = unsafe {
        ResourceOwner::Image {
            facts: f.attest(),
            readiness: Some(ready.attest()),
        }
    };
    Ok(ResourceSnapshot {
        binding: NativeBinding::Image {
            owner,
            role,
            image: f.image,
            view: f.view,
            format: f.view_format,
            extent: f.extent,
            usage: f.view_usage,
            range: f.view_range,
            dimensions: (f.mips, f.layers),
            clear: None,
            lease: source.lease.clone(),
        },
        batch,
        access,
        owner: proof,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;
    use std::sync::Arc;

    fn bank() -> ResolvedImage {
        let image = vk::Image::from_raw(1);
        let view = vk::ImageView::from_raw(2);
        let facts = storage_facts(
            image,
            view,
            crate::startup_postfx_lut_resources::LutVolumeSpec::Primary.extent(),
            vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE,
            7,
        )
        .unwrap();
        ResolvedImage {
            owner: "fixture".into(),
            image,
            view,
            facts: Some(facts),
            txd_upload: None,
            lease: Arc::new(()),
        }
    }

    #[test]
    fn lut_images_require_the_published_bank_and_complete_volume() {
        let mut b = bank();
        assert!(validate_source(0, &b, true).is_err());
        assert!(validate_source(1, &b, true).is_ok());
        assert!(checked_facts(&b, true).is_ok());
        b.view = vk::ImageView::from_raw(9);
        assert!(checked_facts(&b, true).is_err());
        b.view = b.facts.unwrap().view;
        b.facts.as_mut().unwrap().mips = 2;
        assert!(checked_facts(&b, true).is_err());
        b.facts.as_mut().unwrap().view_range.level_count = 2;
        assert!(checked_facts(&b, true).is_err());
    }

    #[test]
    fn lut_images_cannot_infer_an_upload_from_sampled_usage() {
        let mut b = bank();
        b.facts.as_mut().unwrap().view_usage = vk::ImageUsageFlags::SAMPLED;
        assert!(checked_facts(&b, false).is_err());
        assert!(checked_facts(&b, true).is_err());
        b.facts = None;
        assert!(checked_facts(&b, false).is_err());
    }
}
