//! 062DA439 consumes the GPU-written argument block at receiver+D0h.
//! 062DA4E7 calls 062CFC70 for the optional direct strip on the same targets.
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
    resource_access::{AccessState, AspectClass, SubRange, Want},
};

// Destruction releases the set pool before the layout and referenced views.
pub(crate) struct Packet {
    pub sets: Sets,
    pub pipeline: SvPipeline,
    pub inputs: Inputs,
    pub draw: Draw,
}

pub(crate) enum Draw {
    Direct {
        target: NativeBinding,
        format: vk::Format,
        vertices: u32,
        vertex: Option<BufferSlice>,
    },
    Scene {
        args: BufferSlice,
        targets: [NativeBinding; 3],
    },
    Secondary {
        first: u32,
        count: u32,
        targets: [NativeBinding; 3],
    },
    Grid {
        count: u32,
        target: NativeBinding,
        format: vk::Format,
    },
}

fn secondary_range(first: u32, count: u32) -> Result<()> {
    ensure!(
        count != 0 && first.checked_add(count).is_some(),
        "invalid secondary water strip first={first} count={count}"
    );
    Ok(())
}

impl Packet {
    pub(crate) fn record(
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
        let direct = matches!(&packet.draw, Draw::Direct { .. });
        let mut attachments = [vk::RenderingAttachmentInfo::default(); 3];
        let (targets, args, grid_format): (&[NativeBinding], _, _) = match &packet.draw {
            Draw::Direct {
                target,
                format,
                vertices,
                vertex,
            } => {
                ensure!(*vertices > 0, "empty direct draw");
                if let Some(slice) = vertex {
                    ensure!(
                        slice.buffer != vk::Buffer::null()
                            && slice.range > 0
                            && slice.offset.checked_add(slice.range).is_some(),
                        "invalid direct vertex upload"
                    );
                }
                (std::slice::from_ref(target), None, Some(*format))
            }
            Draw::Scene { args, targets } => (targets, Some(args), None),
            Draw::Secondary {
                first,
                count,
                targets,
            } => {
                secondary_range(*first, *count)?;
                ensure!(
                    packet.inputs.pairs.is_none(),
                    "secondary water strip has a pairs binding"
                );
                (targets, None, None)
            }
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
                    && (if direct {
                        dimensions.0 > 0
                            && dimensions.1 == 1
                            && range.base_mip_level == 0
                            && range.base_array_layer == 0
                            && range.aspect_mask == vk::ImageAspectFlags::COLOR
                    } else {
                        *dimensions == (1, 1)
                    })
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
                if direct {
                    ensure!(
                        chokes::tracked_runs(title, *image)?
                            .iter()
                            .any(|(m, mc, l, lc, state)| *m == 0
                                && *mc > 0
                                && *l == 0
                                && *lc > 0
                                && state
                                    .is_some_and(|layout| layout != vk::ImageLayout::UNDEFINED)),
                        "direct draw LOAD has no initialized base mip for {image:?}"
                    );
                    chokes::apply_image_access(
                        rec,
                        title,
                        *image,
                        *format,
                        Some(*dimensions),
                        Some(SubRange {
                            mip0: 0,
                            mips: 1,
                            layer0: 0,
                            layers: 1,
                            aspect: AspectClass::Color,
                        }),
                        Want::State(AccessState {
                            layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
                            stage: vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
                            access: vk::AccessFlags2::COLOR_ATTACHMENT_READ
                                | vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
                        }),
                        lease,
                    )?;
                } else if i == 2 {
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
            if let Draw::Direct {
                vertex: Some(slice),
                ..
            } = &packet.draw
            {
                let barrier = vk::BufferMemoryBarrier2::default()
                    .buffer(slice.buffer)
                    .offset(slice.offset)
                    .size(slice.range)
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .src_stage_mask(
                        vk::PipelineStageFlags2::HOST | vk::PipelineStageFlags2::ALL_TRANSFER,
                    )
                    .src_access_mask(
                        vk::AccessFlags2::HOST_WRITE | vk::AccessFlags2::TRANSFER_WRITE,
                    )
                    .dst_stage_mask(vk::PipelineStageFlags2::VERTEX_ATTRIBUTE_INPUT)
                    .dst_access_mask(vk::AccessFlags2::VERTEX_ATTRIBUTE_READ);
                // The packet holds the upload slice through segment retirement.
                unsafe {
                    rec.device.cmd_pipeline_barrier2(
                        command,
                        &vk::DependencyInfo::default()
                            .buffer_memory_barriers(std::slice::from_ref(&barrier)),
                    );
                }
            }
            // Both scene draws load two colors and depth, including the strip
            // that takes its instance count directly from the engine.
            let scene = matches!(&packet.draw, Draw::Scene { .. } | Draw::Secondary { .. });
            let info = vk::RenderingInfo::default()
                .render_area(scissor)
                .layer_count(1)
                .color_attachments(&attachments[..if scene { 2 } else { 1 }]);
            let info = if scene {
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
                if packet.sets.set != vk::DescriptorSet::null() {
                    d.cmd_bind_descriptor_sets(
                        command,
                        vk::PipelineBindPoint::GRAPHICS,
                        layout,
                        0,
                        &[packet.sets.set],
                        &[],
                    );
                }
                d.cmd_set_viewport(command, 0, &[viewport]);
                d.cmd_set_scissor(command, 0, &[scissor]);
                for (stage, offset, bytes) in pushes {
                    d.cmd_push_constants(command, layout, *stage, *offset, bytes);
                }
                match &packet.draw {
                    Draw::Scene { args, .. } => {
                        d.cmd_draw_indirect(command, args.buffer, args.offset, 1, 16)
                    }
                    // 062CFE4F uses a zero base instance. USER6 already carries first.
                    Draw::Secondary { count, .. } => d.cmd_draw(command, 4, *count, 0, 0),
                    Draw::Direct {
                        vertex, vertices, ..
                    } => {
                        if let Some(slice) = vertex {
                            d.cmd_bind_vertex_buffers(command, 0, &[slice.buffer], &[slice.offset]);
                        }
                        d.cmd_draw(command, *vertices, 1, 0, 0)
                    }
                    Draw::Grid { count, .. } => d.cmd_draw(command, 4, *count, 0, 0),
                }
                d.cmd_end_rendering(command);
            }
            // Scene and 062DA4E7 both record motion into MRT 1 (0D6FABE0).
            let motion = match &packet.draw {
                Draw::Scene { .. } => Some("water scene motion indirect"),
                Draw::Secondary { .. } => Some("water secondary motion"),
                Draw::Direct { .. } | Draw::Grid { .. } => None,
            };
            if let (Some(label), Some(NativeBinding::Image { image, view, .. })) =
                (motion, targets.get(1))
            {
                crate::native_post::rsf_evidence::attachment(
                    rec.key, rec.command, *image, *view, scissor, label,
                );
            }
            match &packet.draw {
                Draw::Direct { .. } => {}
                Draw::Secondary { first, count, .. } => log_once("water-secondary-recorded", || {
                    format!(
                        "062CFC70 water secondary strip recorded frame={frame:?} command={command:?} extent={extent:?} first={first} count={count} targets={handles:?}"
                    )
                }),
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

#[test]
fn secondary_strip_requires_nonempty_nonwrapping_instance_range() {
    assert!(secondary_range(0, 1).is_ok());
    assert!(secondary_range(73, 2).is_ok());
    assert!(secondary_range(73, 0).is_err());
    assert!(secondary_range(u32::MAX - 1, 2).is_err());
}
