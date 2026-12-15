//! At 03FD1318 the constructor takes D's backing for E (01BC9780, BF0F150).
//! Their planner key 00A4008F starts at PO-10, after the outer tuple save.

use super::{compute::ImageFacts, frame_contract::TargetRef};
use crate::{
    native_mainview::water_placement::placed_binding,
    sched::row252_placement::{PlacedHandle, TransientKey, ViewRole, find_placed_transient},
    startup_reader_chokes::NativeBinding,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::sync::Arc;

const BLUR: u32 = 143;
const TEMPORAL: u32 = 145;

pub(super) fn acquire(image: usize, d: &TargetRef, e: usize) -> Result<TargetRef> {
    ensure!(e != 0, "MissingPublication: scene E BF0F150");
    // The shared resolver checks the record's +8 backing and selects the late
    // storage view or the matching queued view under its placement generation.
    let binding = placed_binding(image, d.backing_identity, e, ViewRole::Storage, BLUR)
        .with_context(|| format!("MissingPublication: scene E BF0F150 record {e:#x}"))?;
    let key = TransientKey::Guest {
        backing: d.backing_identity,
    };
    let root = find_placed_transient(image as *const u8, key)?
        .context("MissingPublication: scene D BF0F148 placement")?;
    ensure!(
        root.key == key
            && root.descriptor.generation == root.generation
            && root.first_pass <= BLUR
            && root.last_pass >= TEMPORAL
            && matches!(root.handle, PlacedHandle::Image { image, .. } if image == d.facts.fact().image),
        "GenerationChanged: scene D/E placement must cover ranges {BLUR} through {TEMPORAL}"
    );
    alias(d, e, binding)
}

fn alias(d: &TargetRef, e: usize, binding: NativeBinding) -> Result<TargetRef> {
    let NativeBinding::Image {
        image,
        view,
        format,
        extent,
        usage,
        range,
        dimensions,
        lease,
        ..
    } = binding
    else {
        bail!("scene E requires an image view")
    };
    let f = d.facts.fact();
    ensure!(
        image == f.image
            && view != vk::ImageView::null()
            && view != f.view
            && format == vk::Format::R16G16B16A16_SFLOAT
            && format == f.view_format
            && f.image_type == vk::ImageType::TYPE_2D
            && f.view_type == vk::ImageViewType::TYPE_2D
            && f.samples == vk::SampleCountFlags::TYPE_1
            && extent == f.extent
            && extent.depth == 1
            && dimensions == (1, 1)
            && dimensions == (f.mips, f.layers)
            && usage.contains(vk::ImageUsageFlags::STORAGE)
            && f.usage.contains(vk::ImageUsageFlags::STORAGE),
        "scene E {e:#x} must be the RGBA16F storage view of scene D {:#x}",
        d.engine_view_identity
    );
    ensure!(
        [range, f.view_range]
            .iter()
            .all(|r| r.aspect_mask == vk::ImageAspectFlags::COLOR
                && r.base_mip_level == 0
                && r.level_count == 1
                && r.base_array_layer == 0
                && r.layer_count == 1),
        "scene D/E require a matching single colour subresource"
    );
    // Keep the keyed allocation generation for both references. The placement
    // generation belongs to the storage view lease and has its own counter.
    let facts = ImageFacts {
        view,
        view_range: range,
        view_usage: vk::ImageUsageFlags::STORAGE,
        components: vk::ComponentMapping::default(),
        ..*f
    };
    Ok(TargetRef {
        engine_view_identity: e,
        backing_identity: d.backing_identity,
        publication: d.publication,
        // SAFETY: the placement owner resolved a storage-only view of this
        // exact single-level image. Both publications stay leased together.
        facts: unsafe { facts.attest() },
        lease: Arc::new((lease, d.lease.clone())),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_reader_chokes::ImageRole;
    use ash::vk::Handle;

    fn pair() -> (TargetRef, NativeBinding) {
        let mut d = super::super::job30_tests::mock_frame(15)
            .state
            .selected_primary
            .clone();
        let mut facts = *d.facts.fact();
        facts.view_format = vk::Format::R16G16B16A16_SFLOAT;
        // CPU-only fixture. Neither handle is submitted.
        d.facts = unsafe { facts.attest() };
        let binding = NativeBinding::Image {
            owner: "fixture",
            role: ImageRole::Sampled,
            image: facts.image,
            view: vk::ImageView::from_raw(321),
            format: facts.view_format,
            extent: facts.extent,
            usage: facts.usage,
            range: facts.view_range,
            dimensions: (1, 1),
            clear: None,
            lease: Arc::new(()),
        };
        (d, binding)
    }

    #[test]
    fn scene_e_preserves_keyed_generation_and_both_leases() -> Result<()> {
        let (d, binding) = pair();
        let NativeBinding::Image { lease, .. } = &binding else {
            unreachable!()
        };
        let storage = Arc::downgrade(lease);
        let keyed = Arc::downgrade(&d.lease);
        let e = alias(&d, 42, binding)?;
        assert!(d.same_range(&e));
        assert_eq!(e.engine_view_identity, 42);
        assert_eq!(e.facts.fact().view_usage, vk::ImageUsageFlags::STORAGE);
        drop(d);
        assert!(storage.upgrade().is_some() && keyed.upgrade().is_some());
        drop(e);
        assert!(storage.upgrade().is_none() && keyed.upgrade().is_none());
        Ok(())
    }

    #[test]
    fn scene_e_rejects_another_image_or_mip() {
        let (d, mut binding) = pair();
        if let NativeBinding::Image { image, .. } = &mut binding {
            *image = vk::Image::from_raw(222);
        }
        assert!(alias(&d, 42, binding).is_err());
        let (d, mut binding) = pair();
        if let NativeBinding::Image { range, .. } = &mut binding {
            range.base_mip_level = 1;
        }
        assert!(alias(&d, 42, binding).is_err());
    }
}
