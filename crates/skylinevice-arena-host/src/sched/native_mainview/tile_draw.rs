//! MV-14 row 234. A recorded indirect draw is never a full-pass receipt.
use super::{
    job::{log_once, services},
    services::with_job_recording,
    tile_descriptors::Packet,
    tile_graphics, tile_indirect, tile_plan, tile_targets, water_raster_access,
};
use crate::{
    native_geometry::title_mem::{ImageMemory, PE_BIAS, TitleMemory},
    startup_reader_chokes::{self as chokes, NativeBinding},
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::sync::Arc;
use sv_frame::{
    FrameGeneration,
    frame_graph::JobCtx,
    resource_access::{AccessState, Want},
};

fn initialized(runs: &[(u32, u32, u32, u32, Option<vk::ImageLayout>)]) -> bool {
    runs.iter().any(|&(m, n, l, k, state)| {
        m == 0 && l == 0 && n > 0 && k > 0 && state.is_some_and(|s| s != vk::ImageLayout::UNDEFINED)
    })
}

pub(super) fn record(image: usize, key: FrameGeneration, ctx: &mut JobCtx<'_>) -> Result<()> {
    let m = ImageMemory::live()?;
    ensure!(m.global(0) == image + PE_BIAS, "MV-14 title changed");
    let first = tile_plan::plan(
        m.f32_at(m.global(0x0d79_ae88))?,
        m.f32_at(m.global(0x0d79_ae8c))?,
    )
    .next()
    .context("missing MV-14 plan")?;
    if first.recipe != 0 {
        log_once("mv14-alternate", || {
            "MV-14 row 234 skipped 180 draws in groups 3,1,2: light readers unverified".into()
        });
        return Ok(());
    }
    let mut prepare = || -> Result<_> {
        let args = tile_indirect::acquire(image, key)?;
        let recipe = tile_graphics::recipe(image, &m, first)?;
        let selection = tile_graphics::Selection::new(&args, first, recipe)?;
        let (binds, _) = services(ctx).context("missing MV-14 tables")?;
        let prepared = selection.prepare_lights(image, key, &binds.tables)?;
        Ok((args, selection.command, prepared))
    };
    let (args, indirect, prepared) = match (prepare)() {
        Ok(v) => v,
        Err(e) => {
            log_once("mv14-standard-input", || {
                format!(
                    "MV-14 row 234 skipped PS6175 at 063D4BA9: {e:#}. Other 179 draws lack verified readers"
                )
            });
            return Ok(());
        }
    };
    let targets = tile_targets::acquire(image, &m)?;
    // Building the packet calls back into the upload and device services.
    let device = crate::vk_device::with_startup_device(|_, _, d| Ok(d.clone()))?;
    let packet = match prepared.write(&device, targets) {
        Ok(p) => Arc::new(p),
        Err(e) => {
            log_once("mv14-standard-pipeline", || {
                format!(
                    "MV-14 skipped PS6175 packet at 063D4BA9: {e:#}. Other 179 draws lack verified readers"
                )
            });
            return Ok(());
        }
    };
    let cmd = *ctx.segment().context("missing MV-14 segment")?;
    draw(image, cmd, &args, indirect, packet)?;
    log_once("mv14-standard-recorded", || {
        format!(
            "MV-14 recorded PS6175 at 063D4BA9 {key:?} {cmd:?}. Skipped 179 remaining draws in groups 0,1,2: unverified light readers"
        )
    });
    Ok(())
}

fn draw(
    image: usize,
    cmd: vk::CommandBuffer,
    args: &tile_indirect::Arguments,
    indirect: vk::DescriptorBufferInfo,
    packet: Arc<Packet>,
) -> Result<()> {
    let t = &packet.targets;
    let NativeBinding::Image {
        image: z,
        view,
        format,
        dimensions,
        lease,
        extent: size,
        ..
    } = &t.depth
    else {
        bail!("MV-14 depth buffer")
    };
    // The F11 projection was checked against the matching full-resolution
    // colour mip by Prepared::write. Range 80 has no separate scissor update.
    let extent = vk::Extent2D {
        width: size.width,
        height: size.height,
    };
    let (vp, scissor) = crate::startup_reader_pipelines::rectangles(
        [0., 0., size.width as f32, size.height as f32, 0., 1.],
        [
            0,
            0,
            i32::try_from(size.width)?,
            i32::try_from(size.height)?,
        ],
        extent,
    )?;
    let depth = vk::RenderingAttachmentInfo::default()
        .image_view(*view)
        .image_layout(vk::ImageLayout::DEPTH_STENCIL_READ_ONLY_OPTIMAL)
        .load_op(vk::AttachmentLoadOp::LOAD)
        .store_op(vk::AttachmentStoreOp::NONE);
    let stencil = matches!(
        *format,
        vk::Format::D16_UNORM_S8_UINT
            | vk::Format::D24_UNORM_S8_UINT
            | vk::Format::D32_SFLOAT_S8_UINT
    );
    let targets: Vec<_> = std::iter::once(&t.colour)
        .chain(t.secondary.iter())
        .chain([&t.depth])
        .cloned()
        .collect();
    with_job_recording(&mut |rec| {
        ensure!(
            rec.command == cmd && rec.dynamic_rendering,
            "MV-14 segment changed"
        );
        args.retain(rec)?;
        (rec.retain)(packet.clone())?;
        let mut colors = Vec::new();
        for (i, target) in targets.iter().enumerate() {
            let NativeBinding::Image {
                image: handle,
                view,
                ..
            } = target
            else {
                bail!("MV-14 attachment {i} is a buffer")
            };
            ensure!(
                !targets[..i]
                    .iter()
                    .any(|prev| matches!(prev,NativeBinding::Image{image,..} if image==handle)),
                "MV-14 duplicate attachment {handle:?}"
            );
            chokes::drain_first_init_of(rec, image, *handle)?;
            ensure!(
                initialized(&chokes::tracked_runs(image, *handle)?),
                "MV-14 LOAD without initialized base subresource {handle:?}"
            );
            if handle != z {
                colors.push(
                    vk::RenderingAttachmentInfo::default()
                        .image_view(*view)
                        .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                        .load_op(vk::AttachmentLoadOp::LOAD)
                        .store_op(vk::AttachmentStoreOp::STORE),
                );
            }
        }
        water_raster_access::prepare_tiled(
            rec,
            image,
            &packet.inputs,
            &packet.plan,
            &targets,
            indirect,
            &packet.lights,
        )?;
        for target in &targets[..colors.len()] {
            chokes::begin_color_image_attachment(rec, image, target)?;
        }
        chokes::apply_image_access(
            rec,
            image,
            *z,
            *format,
            Some(*dimensions),
            None,
            Want::State(AccessState {
                layout: vk::ImageLayout::DEPTH_STENCIL_READ_ONLY_OPTIMAL,
                stage: vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS
                    | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS,
                access: vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ,
            }),
            lease,
        )?;
        let rendering = vk::RenderingInfo::default()
            .render_area(vk::Rect2D {
                offset: Default::default(),
                extent,
            })
            .layer_count(1)
            .color_attachments(&colors)
            .depth_attachment(&depth);
        let rendering = if stencil {
            rendering.stencil_attachment(&depth)
        } else {
            rendering
        };
        let d = rec.device;
        let layout = packet.pipeline.layouts.pipeline_layout;
        // SAFETY: all views, sets and uploads live with the retained packet.
        // The indirect owner and 16-byte command range were checked above.
        unsafe {
            d.cmd_begin_rendering(cmd, &rendering);
            d.cmd_bind_pipeline(
                cmd,
                vk::PipelineBindPoint::GRAPHICS,
                packet.pipeline.pipeline,
            );
            d.cmd_bind_descriptor_sets(
                cmd,
                vk::PipelineBindPoint::GRAPHICS,
                layout,
                0,
                &[packet.sets.set],
                &[],
            );
            d.cmd_set_viewport(cmd, 0, &[vp]);
            d.cmd_set_scissor(cmd, 0, &[scissor]);
            for (stage, offset, bytes) in &packet.push {
                d.cmd_push_constants(cmd, layout, *stage, *offset, bytes);
            }
            d.cmd_draw_indirect(cmd, indirect.buffer, indirect.offset, 1, 16);
            d.cmd_end_rendering(cmd);
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn load_needs_the_base_mip_and_layer() {
        let state = Some(vk::ImageLayout::GENERAL);
        assert!(!initialized(&[
            (1, 1, 0, 1, state),
            (0, 1, 1, 1, state),
            (0, 1, 0, 1, None),
            (0, 1, 0, 1, Some(vk::ImageLayout::UNDEFINED))
        ]));
        assert!(initialized(&[(0, 2, 0, 4, state)]));
    }
}
