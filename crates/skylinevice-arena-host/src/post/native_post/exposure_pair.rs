//! PO-18 loads A and D at 03848F7B/82. The native allocation hook replaces
//! both guest stores at 03869245/81. Neither lease attests a luminance write.
use super::compute::ImageFacts;
use super::frame_contract::{PostFrame, PublicationKey, TargetRef};
use crate::startup_local_exposure_images::{ExposureImage, luminance_pair};
use anyhow::{Result, ensure};
use ash::vk::{self, Handle};
use std::sync::Arc;

pub(super) fn acquire(frame: &PostFrame, image: usize) -> Result<[TargetRef; 2]> {
    let [a, d] = luminance_pair(image)?;
    let epoch = frame.frame.device_epoch;
    check_pair(a.facts.fact(), d.facts.fact())?;
    Ok([
        target(epoch, 0x0386_923C, a)?,
        target(epoch, 0x0386_9278, d)?,
    ])
}

pub(super) fn target(epoch: u64, site: u64, owner: Arc<ExposureImage>) -> Result<TargetRef> {
    let facts = owner.facts.fact();
    ensure!(
        owner.texture.device().handle().as_raw() == epoch
            && owner.texture.image() == facts.image
            && owner.texture.sampled_view() == facts.view,
        "GenerationChanged: LocalExposure allocation at {site:08X} belongs to another device or view"
    );
    // The title cells are not populated by the native hook. Keep stable
    // opaque view and backing identities through the same retained owner.
    let target = TargetRef {
        engine_view_identity: Arc::as_ptr(&owner).addr(),
        backing_identity: Arc::as_ptr(&owner.texture).addr(),
        publication: PublicationKey {
            device_epoch: epoch,
            owner_instance: site,
            generation: facts.allocation_generation,
        },
        facts: owner.facts,
        lease: owner,
    };
    target.validate(epoch)?;
    Ok(target)
}

fn check_pair(a: &ImageFacts, d: &ImageFacts) -> Result<()> {
    ensure!(
        a.image != d.image
            && a.view != d.view
            && a.allocation_generation != d.allocation_generation,
        "LocalExposure A/D must be separate allocations"
    );
    ensure!(
        a.extent == d.extent && a.extent.width > 0 && a.extent.height > 0 && a.extent.depth == 1,
        "LocalExposure A/D extents {:?} and {:?}",
        a.extent,
        d.extent
    );
    let usage = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::COLOR_ATTACHMENT;
    for (name, f) in [("A", a), ("D", d)] {
        let r = f.view_range;
        ensure!(
            f.allocation_generation != 0
                && f.image_type == vk::ImageType::TYPE_2D
                && f.view_type == vk::ImageViewType::TYPE_2D
                && f.view_format == vk::Format::R16_SFLOAT
                && f.samples == vk::SampleCountFlags::TYPE_1
                && f.usage.contains(usage)
                && f.view_usage.contains(usage)
                && f.mips == 1
                && f.layers == 1
                && r.aspect_mask == vk::ImageAspectFlags::COLOR
                && r.base_mip_level == 0
                && r.level_count == 1
                && r.base_array_layer == 0
                && r.layer_count == 1,
            "LocalExposure {name} has incompatible luminance image {f:?}"
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(id: u64) -> ImageFacts {
        let usage = vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::SAMPLED;
        ImageFacts {
            image: vk::Image::from_raw(id),
            view: vk::ImageView::from_raw(id + 10),
            image_type: vk::ImageType::TYPE_2D,
            view_type: vk::ImageViewType::TYPE_2D,
            view_format: vk::Format::R16_SFLOAT,
            extent: vk::Extent3D {
                width: 320,
                height: 180,
                depth: 1,
            },
            mips: 1,
            layers: 1,
            samples: vk::SampleCountFlags::TYPE_1,
            tiling: vk::ImageTiling::OPTIMAL,
            usage,
            view_usage: usage,
            components: vk::ComponentMapping::default(),
            view_range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1),
            allocation_generation: id,
        }
    }

    #[test]
    fn luminance_uses_live_allocations_and_matching_extents() -> Result<()> {
        let (mut a, mut d) = (image(1), image(2));
        check_pair(&a, &d)?;
        assert!(check_pair(&a, &a).is_err());
        d.extent.width = 480;
        assert!(check_pair(&a, &d).is_err());
        a.extent = d.extent;
        check_pair(&a, &d)?;
        d.allocation_generation = a.allocation_generation;
        assert!(check_pair(&a, &d).is_err());
        Ok(())
    }

    #[test]
    fn rejects_grid_format_or_a_sample_only_view() {
        let a = image(1);
        let mut d = image(2);
        d.view_format = vk::Format::R16G16_SFLOAT;
        assert!(check_pair(&a, &d).is_err());
        d.view_format = vk::Format::R16_SFLOAT;
        d.view_usage = vk::ImageUsageFlags::SAMPLED;
        assert!(check_pair(&a, &d).is_err());
    }
}
