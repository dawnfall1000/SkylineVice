//! The scene tuple starts with BF1A3A0 in A at 038389B7..03838A20. The
//! temporal call reads G or A at 038420B4..038420E5 after intervening swaps.
//! Keep the initial image available for comparison without filling a missing
//! temporal input from it. Neither lookup establishes the last GPU write.

use super::frame_contract::PostFrame;
use super::rsf_inputs::Source;
use anyhow::{Context, Result, ensure};
use ash::vk;
use sv_frame::startup_scene_registry::SCENE_COLOR;

pub(super) fn seed(token: usize, output_generation: u64) -> Result<Source> {
    let scene = SCENE_COLOR.lock().ok().context("scene colour lock poisoned")?;
    let owner = scene.as_ref().context("MissingPublication: BF1A3A0 scene colour")?;
    let colour = owner.color();
    ensure!(
        owner.output_generation == output_generation,
        "GenerationChanged: BF1A3A0 generation {}, output {output_generation}",
        owner.output_generation
    );
    ensure!(
        token != 0 && colour.title == token,
        "MissingPublication: BF1A3A0 token {token:#x}, scene colour {:#x}",
        colour.title
    );
    // SceneColorTarget creates a single 2D image. OwnedAttachment::create
    // uses the full image usage for this primary view.
    let usage = owner.image_usage();
    ensure!(
        *colour.image != vk::Image::null() && *colour.view != vk::ImageView::null()
            && colour.format == vk::Format::R16G16B16A16_SFLOAT
            && usage.contains(vk::ImageUsageFlags::SAMPLED),
        "BF1A3A0 token {token:#x} requires sampled RGBA16F scene colour"
    );
    check_range(colour.extent, colour.samples, colour.range)?;
    Ok(Source {
        image: *colour.image,
        view: *colour.view,
        format: colour.format,
        extent: colour.extent,
        usage,
        generation: owner.output_generation,
        token,
        lease: owner.lease(),
    })
}

fn check_range(extent: vk::Extent2D, samples: vk::SampleCountFlags, range: vk::ImageSubresourceRange) -> Result<()> {
    ensure!(
        extent.width > 0 && extent.height > 0 && samples == vk::SampleCountFlags::TYPE_1
            && range.aspect_mask == vk::ImageAspectFlags::COLOR
            && range.base_mip_level == 0 && range.level_count == 1
            && range.base_array_layer == 0 && range.layer_count == 1,
        "unsupported temporal colour extent {extent:?}, samples {samples:?}, range {range:?}"
    );
    Ok(())
}

pub(super) fn selected(frame: &PostFrame) -> Result<Source> {
    let target = frame.state.scene.source()?;
    target.validate(frame.frame.device_epoch)?;
    let facts = target.facts.fact();
    let extent = vk::Extent2D { width: facts.extent.width, height: facts.extent.height };
    check_range(extent, facts.samples, facts.view_range)?;
    ensure!(
        facts.image_type == vk::ImageType::TYPE_2D && facts.view_type == vk::ImageViewType::TYPE_2D
            && facts.extent.depth == 1 && facts.mips == 1 && facts.layers == 1
            && facts.usage.contains(vk::ImageUsageFlags::SAMPLED)
            && facts.view_usage.contains(vk::ImageUsageFlags::SAMPLED)
            && facts.view_format != vk::Format::UNDEFINED,
        "temporal G/A colour requires a sampled 2D view, got {facts:?}"
    );
    Ok(Source {
        image: facts.image,
        view: facts.view,
        format: facts.view_format,
        extent,
        usage: facts.usage,
        generation: facts.allocation_generation,
        token: target.engine_view_identity,
        lease: target.lease.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{compute::ImageFacts, frame_contract::TargetRef, job30_tests::mock_frame};
    use std::sync::Arc;

    fn colour(frame: &PostFrame, token: usize, edit: impl FnOnce(&mut ImageFacts)) -> TargetRef {
        let mut target = frame.state.selected_primary.clone();
        let mut facts = *target.facts.fact();
        facts.usage |= vk::ImageUsageFlags::SAMPLED;
        facts.view_usage |= vk::ImageUsageFlags::SAMPLED;
        facts.allocation_generation = 14;
        edit(&mut facts);
        // CPU-only structural fixtures. No handles leave these tests.
        target.facts = unsafe { facts.attest() };
        target.engine_view_identity = token;
        target.lease = Arc::new(());
        target
    }

    #[test]
    fn temporal_colour_follows_g_then_a_and_keeps_the_allocation_alive() {
        let mut frame = mock_frame(15);
        assert!(selected(&frame).is_err());
        frame.state.scene.a = Some(colour(&frame, 1, |_| {}));
        assert_eq!(selected(&frame).unwrap().token, 1);
        let g = colour(&frame, 2, |_| {});
        let weak = Arc::downgrade(&g.lease);
        frame.state.scene.g = Some(g);
        let source = selected(&frame).unwrap();
        assert_eq!((source.token, source.generation), (2, 14));
        drop(frame);
        assert!(weak.upgrade().is_some());
        drop(source);
        assert!(weak.upgrade().is_none());
    }

    #[test]
    fn invalid_g_never_falls_back_to_a() {
        let mut frame = mock_frame(-1);
        frame.state.scene.a = Some(colour(&frame, 1, |_| {}));
        let mut stale = colour(&frame, 2, |_| {});
        stale.publication.device_epoch += 1;
        frame.state.scene.g = Some(stale);
        assert!(selected(&frame).is_err());
        frame.state.scene.g = Some(colour(&frame, 2, |f| f.view_usage = vk::ImageUsageFlags::COLOR_ATTACHMENT));
        assert!(selected(&frame).is_err());
        frame.state.scene.g = Some(colour(&frame, 2, |f| f.view_range.base_mip_level = 1));
        assert!(selected(&frame).is_err());
        frame.state.scene.g = Some(colour(&frame, 2, |f| f.view_range.aspect_mask = vk::ImageAspectFlags::DEPTH));
        assert!(selected(&frame).is_err());
    }
}
