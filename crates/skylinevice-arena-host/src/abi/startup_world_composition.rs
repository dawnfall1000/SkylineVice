//! Job 30 step 9, ordinary 02DA797B -> 02F5F0C0. The ordered UI scope
//! has closed. Its scene colour is the source, and job 62 owns the primary.

use super::startup_regular_finish::world_frame_end;
use super::{WORKER_CONTEXT, camera_constant_blocks, read_camera_float};
use crate::startup_composition::{CompositionInput, full_clip_square};
use crate::startup_ui_draw::ui_rectangles;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::Arc;
use sv_frame::FrameGeneration;
use sv_frame::startup_regular_pass::RecordedRegularPass;
use sv_frame::startup_regular_targets::RegularTarget;

fn input(
    camera: &[u8; 0x1d0],
    [x, y, w, h, near, far]: [f32; 6],
    extent: vk::Extent2D,
) -> Result<CompositionInput> {
    // 02F5F775 derives the rectangle from the title destination. The raster
    // viewport at 02F5F2A2 covers the acquired image even at a different scale.
    ensure!(
        [x, y] == [0.0, 0.0]
            && [w, h].iter().all(|v| (1.0..=16384.0).contains(v) && v.fract() == 0.0)
            && [near, far] == [0.0, 1.0],
        "pass 92 unsupported title camera viewport {:?}",
        [x, y, w, h, near, far]
    );
    let area = vk::Rect2D { offset: vk::Offset2D::default(), extent };
    let (viewport, scissor) = ui_rectangles(
        [0.0, 0.0, extent.width as f32, extent.height as f32, near, far],
        // Same step-3 scissor as startup_job30_ui_scope. The scope has
        // restored the prior worker's scissor by the time we reach this call.
        [0, 0, 0x3fff, 0x3fff],
        extent,
        area,
    )?;
    let (a, b) = camera_constant_blocks(camera);
    let matrix = |bytes: &[u8], base: usize| {
        std::array::from_fn(|row| {
            std::array::from_fn(|column| read_camera_float(bytes, base + row * 16 + column * 4))
        })
    };
    Ok(CompositionInput {
        alternate_path: false,
        explicit_destination: false,
        variation: 0,
        destination_mip: 0,
        destination_layer: 0,
        destination_extent: extent,
        title_extent: vk::Extent2D { width: w as u32, height: h as u32 },
        a: matrix(&a, 0),
        b: matrix(&b, 0x160),
        color_mask: vk::ColorComponentFlags::RGBA,
        viewport,
        scissor,
    })
}

/// Record only the ordinary null-destination arm selected by the caller.
/// A recording error must propagate to the frame owner for rollback.
pub(crate) fn record(
    colour: RegularTarget,
    key: FrameGeneration,
    primary_image: vk::Image,
    camera: &[u8; 0x1d0],
    viewport: [f32; 6],
) -> Result<()> {
    let write = WORKER_CONTEXT.with_borrow_mut(|context| -> Result<_> {
        let frame = context.first_frame.as_mut().context("pass 92 missing frame owner")?;
        let recording = frame.commands.active().context("pass 92 missing recording")?;
        let world = frame.world_frame.as_ref().context("pass 92 outside a world frame")?;
        ensure!(
            recording.key() == key && world.frame == key && frame.job30_ui_pass.is_none(),
            "pass 92 recording changed or ordered UI scope still open for {key:?}"
        );
        let (output, primary) = frame.primary.as_mut().context("pass 92 missing primary lease")?;
        ensure!(
            primary.frame == key
                && primary.lease.frame() == key
                && primary.lease.title_slot() == world.title_slot
                && primary.image == primary_image
                && primary.image != vk::Image::null()
                && primary.view != vk::ImageView::null()
                && primary.layout == vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL
                && primary.access == vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
            "pass 92 primary changed or has no loaded colour write for {key:?}"
        );
        let renderer = output.lock().ok().context("pass 92 output lock poisoned")?;
        renderer.primary_image_facts(primary)?;
        let (extent, format, _) = renderer.settings();
        let binding = colour.sampled_color_binding()?;
        let range = binding.range;
        ensure!(
            format == vk::Format::R8G8B8A8_UNORM
                && binding.format == format
                && binding.samples == vk::SampleCountFlags::TYPE_1
                && *binding.image != primary_image
                && *binding.image != vk::Image::null()
                && *binding.view != vk::ImageView::null()
                && range.base_mip_level == 0 && range.level_count == 1
                && range.base_array_layer == 0 && range.layer_count == 1,
            "pass 92 incompatible scene colour {:?} or primary {format:?}",
            binding.format
        );
        let title = binding.title;
        let pipeline = renderer.composition_pipeline()?;
        let input = input(camera, viewport, extent)?;
        let clip = pipeline.clip_rows(&input)?;
        ensure!(full_clip_square(&clip), "pass 92 camera does not cover title output: {clip:?}");

        let previous = colour.previous_access()?;
        frame.commands.retain(key, Arc::new(colour.clone()))?;
        let mut pass = RecordedRegularPass::job_scope(key, (colour, previous), None);
        // SAFETY: the source scope has ended on this recording. The shared
        // transition validates its latest writer and updates the reader tracker.
        // The frame retains the source until the fence, including on failure.
        let sample = unsafe {
            renderer.regular_target_view().prepare_regular_color_sampling(&frame.commands, &mut pass, title)?
        };
        // SAFETY: same device and recording outside rendering. Job 62 cleared
        // this exact primary. The output owner retains the sampled write below.
        unsafe { pipeline.record(recording, primary, extent, &pass, sample, input) }
    })?;
    // Hand-off borrows the worker context again and retains any earlier write.
    world_frame_end::hand_off_world_output_write("job30.pass92", write, vec![])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_blocks_and_actual_raster_extent_are_independent() -> Result<()> {
        let mut camera = [0; 0x1d0];
        let mut put = |at: usize, value: f32| camera[at..at + 4].copy_from_slice(&value.to_le_bytes());
        put(0x14, 11.0);
        // Projection+160 is the product of the matrices at camera+40 and +80.
        put(0x40 + 0x24, 2.0);
        put(0x80 + 0x1c, 3.0);
        let extent = vk::Extent2D { width: 1920, height: 1080 };
        let pass = input(&camera, [0.0, 0.0, 3840.0, 2160.0, 0.0, 1.0], extent)?;
        assert_eq!(pass.a[1][1], 11.0);
        assert_eq!(pass.b[2][3], 6.0);
        assert_eq!(pass.title_extent, vk::Extent2D { width: 3840, height: 2160 });
        assert_eq!(pass.destination_extent, extent);
        assert_eq!(pass.scissor.extent, extent);
        assert_eq!((pass.viewport.y, pass.viewport.height), (1080.0, -1080.0));
        Ok(())
    }

    #[test]
    fn invalid_camera_or_empty_destination_cannot_record() {
        let extent = vk::Extent2D { width: 100, height: 80 };
        let camera = [0; 0x1d0];
        let viewport = [0.0, 0.0, 100.0, 80.0, 0.0, 1.0];
        for (index, bad) in [(0, 1.0), (2, 0.0), (3, 80.5), (2, f32::NAN), (5, 0.0)] {
            let mut changed = viewport;
            changed[index] = bad;
            assert!(input(&camera, changed, extent).is_err());
        }
        assert!(input(&camera, viewport, vk::Extent2D::default()).is_err());
    }
}
