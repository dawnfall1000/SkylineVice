//! 062DA439 consumes the GPU-written argument block at receiver+D0h.
use super::{
    job::log_once, services, water_raster_access, water_raster_resources::Inputs,
    water_raster_sets::Sets,
};
use crate::{
    startup_reader_chokes::{self as chokes, ImageRole, NativeBinding},
    startup_reader_draws::BufferSlice,
    startup_sv_pixel_binding::binder::{BindPlan, SvPipeline},
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::sync::Arc;
use sv_frame::{
    frame_graph::JobCtx,
    resource_access::{AccessState, Want},
};

// Destruction releases the set pool before the layout and referenced views.
pub(super) struct Packet {
    pub sets: Sets,
    pub pipeline: SvPipeline,
    pub inputs: Inputs,
    pub draw: Draw,
}

pub(super) enum Draw {
    Scene {
        args: BufferSlice,
        targets: [NativeBinding; 3],
    },
    Grid {
        count: u32,
        target: NativeBinding,
        format: vk::Format,
    },
}

impl Packet {
    pub(super) fn record(
        self,
        ctx: &mut JobCtx<'_>,
        title: usize,
        frame: sv_frame::FrameGeneration,
        plan: &BindPlan,
        pushes: &[(vk::ShaderStageFlags, u32, Vec<u8>)],
        size: [f32; 2],
    ) -> Result<()> {
        let packet = Arc::new(self);
        let command = *ctx.segment().context("missing raster command")?;
        let extent = vk::Extent2D {
            width: size[0] as u32,
            height: size[1] as u32,
        };
        let (viewport, scissor) = crate::startup_reader_pipelines::rectangles(
            [0., 0., size[0], size[1], 0., 1.],
            [0, 0, extent.width as i32, extent.height as i32],
            extent,
        )?;
        let mut attachments = [vk::RenderingAttachmentInfo::default(); 3];
        let (targets, args, grid_format): (&[NativeBinding], _, _) = match &packet.draw {
            Draw::Scene { args, targets } => (targets, Some(args), None),
            Draw::Grid { target, format, .. } => {
                (std::slice::from_ref(target), None, Some(*format))
            }
        };
        let mut handles = Vec::new();
        for (i, t) in targets.iter().enumerate() {
            let NativeBinding::Image {
                image,
                view,
                usage,
                extent: actual,
                format,
                role,
                dimensions,
                range,
                ..
            } = t
            else {
                bail!("buffer in raster targets")
            };
            let (expected, kind, layout, required) = if i == 2 {
                (
                    vk::Format::D32_SFLOAT,
                    ImageRole::Depth,
                    vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
                    vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
                )
            } else {
                (
                    grid_format.unwrap_or(super::water_raster::COLORS[i]),
                    ImageRole::Color,
                    vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
                    vk::ImageUsageFlags::COLOR_ATTACHMENT,
                )
            };
            ensure!(
                *format == expected
                    && *role == kind
                    && usage.contains(required)
                    && !handles.contains(image)
                    && *image != vk::Image::null()
                    && *view != vk::ImageView::null()
                    && *dimensions == (1, 1)
                    && range.level_count == 1
                    && range.layer_count == 1
                    && actual.depth == 1
                    && actual.width >= extent.width
                    && actual.height >= extent.height,
                "water attachment {i} {t:?} {actual:?} expected {extent:?}"
            );
            handles.push(*image);
            attachments[i] = vk::RenderingAttachmentInfo::default()
                .image_view(*view)
                .image_layout(layout)
                .load_op(vk::AttachmentLoadOp::LOAD)
                .store_op(vk::AttachmentStoreOp::STORE);
        }
        services::with_job_recording(&mut |rec| {
            ensure!(
                rec.key == Some(frame) && rec.command == command && rec.dynamic_rendering,
                "raster segment changed"
            );
            (rec.retain)(packet.clone())?;
            water_raster_access::prepare(rec, title, &packet.inputs, plan, targets, args)?;
            for (i, t) in targets.iter().enumerate() {
                let NativeBinding::Image {
                    image,
                    format,
                    dimensions,
                    lease,
                    ..
                } = t
                else {
                    unreachable!()
                };
                chokes::drain_first_init_of(rec, title, *image)?;
                if i == 2 {
                    chokes::apply_image_access(
                        rec,
                        title,
                        *image,
                        *format,
                        Some(*dimensions),
                        None,
                        Want::State(AccessState {
                            layout: attachments[i].image_layout,
                            stage: vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS
                                | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS,
                            access: vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ
                                | vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE,
                        }),
                        lease,
                    )?;
                } else {
                    chokes::begin_color_image_attachment(rec, title, t)?;
                }
            }
            let info = vk::RenderingInfo::default()
                .render_area(scissor)
                .layer_count(1)
                .color_attachments(&attachments[..if args.is_some() { 2 } else { 1 }]);
            let info = if args.is_some() {
                info.depth_attachment(&attachments[2])
            } else {
                info
            };
            let d = rec.device;
            let layout = packet.pipeline.layouts.pipeline_layout;
            // The acquired aliases, pipeline, descriptor pool and count buffer share the segment lease.
            unsafe {
                d.cmd_begin_rendering(command, &info);
                d.cmd_bind_pipeline(
                    command,
                    vk::PipelineBindPoint::GRAPHICS,
                    packet.pipeline.pipeline,
                );
                d.cmd_bind_descriptor_sets(
                    command,
                    vk::PipelineBindPoint::GRAPHICS,
                    layout,
                    0,
                    &[packet.sets.set],
                    &[],
                );
                d.cmd_set_viewport(command, 0, &[viewport]);
                d.cmd_set_scissor(command, 0, &[scissor]);
                for (stage, offset, bytes) in pushes {
                    d.cmd_push_constants(command, layout, *stage, *offset, bytes);
                }
                match &packet.draw {
                    Draw::Scene { args, .. } => {
                        d.cmd_draw_indirect(command, args.buffer, args.offset, 1, 16)
                    }
                    Draw::Grid { count, .. } => d.cmd_draw(command, 4, *count, 0, 0),
                }
                d.cmd_end_rendering(command);
            }
            match &packet.draw {
                Draw::Grid { count, format, .. } => log_once("water-grid-recorded", || {
                    format!(
                        "WMG_RasterizeOrthographic pass 27 VS6779 PS6836 recorded frame={frame:?} command={command:?} extent={extent:?} target={handles:?} format={format:?} instances={count}"
                    )
                }),
                Draw::Scene { args, .. } => log_once("water-raster-recorded", || {
                    format!(
                        "WMG_RasterizeHW pass 12 VS6764 PS6826 recorded frame={frame:?} command={command:?} extent={extent:?} args={:?}+{} targets={handles:?}",
                        args.buffer, args.offset
                    )
                }),
            }
            Ok(())
        })
    }
}
