//! PO-17, 03848B30. CS57 reads three 2D views and writes the bilateral grid.
use super::compute::{
    ComputeAccess, Contents, ImageFacts, ImageReadiness, ResourceOwner, ResourceSnapshot, view_comp,
};
use super::frame_contract::TargetRef;
use crate::startup_reader_chokes::{self as chokes, Recording};
use anyhow::{Context, Result, ensure};
use ash::vk::{self, Handle};
use sv_frame::resource_access::Want;
use sv_shader::Comp;

fn shape(f: &ImageFacts, target: bool) -> Result<()> {
    let r = f.view_range;
    ensure!(
        f.image != vk::Image::null()
            && f.view != vk::ImageView::null()
            && f.allocation_generation != 0
            && f.samples == vk::SampleCountFlags::TYPE_1
            && f.tiling == vk::ImageTiling::OPTIMAL
            && f.extent.width != 0
            && f.extent.height != 0
            && f.mips != 0
            && r.base_mip_level == 0
            && r.level_count == f.mips
            && f.layers == 1
            && r.base_array_layer == 0
            && r.layer_count == 1
            && f.usage.contains(f.view_usage),
        "CS57 needs a whole, single-sample image view, got {f:?}"
    );
    if target {
        ensure!(
            f.image_type == vk::ImageType::TYPE_3D
                && f.view_type == vk::ImageViewType::TYPE_3D
                && f.extent.depth == 32
                && f.mips == 1
                && f.view_format == vk::Format::R16G16_SFLOAT
                && r.aspect_mask == vk::ImageAspectFlags::COLOR
                && f.view_usage.contains(vk::ImageUsageFlags::STORAGE),
            "CS57 needs a 32-slice R16G16_SFLOAT storage grid, got {f:?}"
        );
    } else {
        ensure!(
            f.image_type == vk::ImageType::TYPE_2D
                && f.view_type == vk::ImageViewType::TYPE_2D
                && f.extent.depth == 1
                && f.view_usage.contains(vk::ImageUsageFlags::SAMPLED)
                && view_comp(f.view_format, r.aspect_mask) == Some(Comp::Float),
            "CS57 needs a 2D sampled float view, got {f:?}"
        );
    }
    Ok(())
}

/// Check all inputs before emitting barriers. A tracker entry is necessary
/// for a read, but cannot substitute for the producer's content proof.
pub(super) fn validate_source(image: usize, source: &TargetRef, target: bool) -> Result<()> {
    ensure!(image != 0, "missing CS57 tracker key");
    let f = source.facts.fact();
    shape(f, target)?;
    if !target {
        ensure!(
            chokes::tracked_whole_access(image, f.image)?.is_some_and(|s| !matches!(
                s.layout,
                vk::ImageLayout::UNDEFINED | vk::ImageLayout::PREINITIALIZED
            )),
            "CS57 sampled input {:?} lacks a complete tracked dependency",
            f.image
        );
    }
    Ok(())
}

/// The caller supplies sampled leases only after proving prior writes to
/// every texel. Abort the unsubmitted segment if dispatch admission fails
/// after recording these dependencies.
pub(super) fn snapshot(
    rec: &mut Recording<'_>,
    image: usize,
    source: &TargetRef,
    batch: u64,
    target: bool,
) -> Result<ResourceSnapshot> {
    let frame = rec.key.context("CS57 has no frame recording")?;
    ensure!(
        rec.frame == frame.generation()
            && rec.command != vk::CommandBuffer::null()
            && !rec.dynamic_rendering,
        "CS57 needs an active compute recording"
    );
    source.validate(rec.device.handle().as_raw())?;
    validate_source(image, source, target)?;
    let f = source.facts.fact();
    let (access, contents) = if target {
        // The shader does not read the previous grid. No claim about its contents.
        (ComputeAccess::StorageWrite, Contents::Undefined)
    } else {
        (ComputeAccess::SampledRead, Contents::Initialized)
    };
    let state = access.image_state().context("missing CS57 image state")?;
    // The persistent grid can still have a sampled layout from the previous
    // frame. Transition from its actual state without an alias discard or clear.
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
    let tracked = chokes::tracked_whole_access(image, f.image)?
        .context("missing whole CS57 dependency after transition")?;
    ensure!(
        tracked.layout == state.layout
            && tracked.stage.contains(state.stage)
            && tracked.access.contains(state.access),
        "CS57 tracker does not cover the requested access for {:?}",
        f.image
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
    Ok(ResourceSnapshot {
        binding: source.descriptor_binding(),
        batch,
        access,
        owner: ResourceOwner::Image {
            facts: source.facts,
            // SAFETY: the retained whole view was ordered in this segment.
            // Sampled contents require the caller's prior producer proof.
            readiness: Some(unsafe { ready.attest() }),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid() -> ImageFacts {
        let usage = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE;
        ImageFacts {
            image: vk::Image::from_raw(1),
            view: vk::ImageView::from_raw(2),
            image_type: vk::ImageType::TYPE_3D,
            view_type: vk::ImageViewType::TYPE_3D,
            view_format: vk::Format::R16G16_SFLOAT,
            extent: vk::Extent3D {
                width: 40,
                height: 23,
                depth: 32,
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
            allocation_generation: 1,
        }
    }

    #[test]
    fn grid_is_one_storage_volume_with_32_depth_slices() -> Result<()> {
        let mut f = grid();
        shape(&f, true)?;
        assert!(shape(&f, false).is_err());
        f.extent.depth = 1;
        assert!(shape(&f, true).is_err());
        f = grid();
        f.view_usage = vk::ImageUsageFlags::SAMPLED;
        assert!(shape(&f, true).is_err());
        f = grid();
        f.view_format = vk::Format::R16_SFLOAT;
        assert!(shape(&f, true).is_err());
        f = grid();
        f.mips = 2;
        f.view_range.level_count = 2;
        assert!(shape(&f, true).is_err());
        Ok(())
    }

    #[test]
    fn samples_must_cover_the_whole_single_sample_2d_image() -> Result<()> {
        let mut f = grid();
        f.extent.depth = 1;
        f.image_type = vk::ImageType::TYPE_2D;
        f.view_type = vk::ImageViewType::TYPE_2D;
        f.view_usage = vk::ImageUsageFlags::SAMPLED;
        shape(&f, false)?;
        assert!(shape(&f, true).is_err());
        f.mips = 2;
        assert!(shape(&f, false).is_err());
        f.view_range.level_count = 2;
        shape(&f, false)?;
        f.samples = vk::SampleCountFlags::TYPE_4;
        assert!(shape(&f, false).is_err());
        f.samples = vk::SampleCountFlags::TYPE_1;
        f.view_format = vk::Format::R8_UINT;
        assert!(shape(&f, false).is_err());
        Ok(())
    }
}
