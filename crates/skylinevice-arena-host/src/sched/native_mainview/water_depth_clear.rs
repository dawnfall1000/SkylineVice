//! 065131D6..06513253 clears the entire keyed depth target before the
//! per-view tile loop. 0394F3F9 supplies the factory's zero clear value.
use super::{job::log_once, services, water_depth::Target};
use crate::startup_reader_chokes::{self as chokes, NativeBinding};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use sv_frame::{
    frame_graph::JobCtx,
    resource_access::{AccessState, Want},
};
use sv_prim::startup_prim_keyedtarget::water_depth_attachment;

const LAYOUT: vk::ImageLayout = vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL;

fn attachment(view: vk::ImageView) -> vk::RenderingAttachmentInfo<'static> {
    vk::RenderingAttachmentInfo::default()
        .image_view(view)
        .image_layout(LAYOUT)
        .load_op(vk::AttachmentLoadOp::CLEAR)
        .store_op(vk::AttachmentStoreOp::STORE)
        .clear_value(vk::ClearValue {
            depth_stencil: vk::ClearDepthStencilValue {
                depth: 0.0,
                stencil: 0,
            },
        })
}

fn rendering<'a>(
    depth: &'a vk::RenderingAttachmentInfo<'a>,
    extent: vk::Extent3D,
) -> vk::RenderingInfo<'a> {
    vk::RenderingInfo::default()
        .depth_attachment(depth)
        .layer_count(1)
        .render_area(vk::Rect2D {
            offset: vk::Offset2D::default(),
            extent: vk::Extent2D {
                width: extent.width,
                height: extent.height,
            },
        })
}

pub(super) fn record(ctx: &mut JobCtx<'_>, title: usize, target: &Target) -> Result<()> {
    ensure!(
        services::job_env()?.image == title,
        "water depth title changed"
    );
    let (binding, _) = water_depth_attachment(title, target.texture, target.wrapper)?
        .with_context(|| format!("missing keyed water depth attachment for {target:?}"))?;
    let NativeBinding::Image {
        image,
        view,
        format,
        extent,
        dimensions,
        lease,
        ..
    } = binding
    else {
        bail!("water depth expected an image for {target:?}");
    };
    ensure!(
        target.mip == 0 && target.extent.map(u32::from) == [extent.width, extent.height],
        "water depth target {target:?} disagrees with keyed extent {extent:?}"
    );
    let segment = *ctx.segment().context("missing water depth frame segment")?;
    services::with_job_recording(&mut |rec| {
        let frame = rec.key.context("missing water depth frame identity")?;
        ensure!(segment == rec.command, "water depth segment changed");
        ensure!(
            rec.dynamic_rendering,
            "water depth requires dynamic rendering"
        );
        chokes::drain_first_init_of(rec, title, image)?;
        let barriers = chokes::apply_image_access(
            rec,
            title,
            image,
            format,
            Some(dimensions),
            None,
            Want::State(AccessState {
                layout: LAYOUT,
                stage: vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS
                    | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS,
                access: vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ
                    | vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE,
            }),
            &lease,
        )?;
        let depth = attachment(view);
        let info = rendering(&depth, extent);
        // SAFETY: the keyed owner checked the single-layer D16 attachment.
        // apply_image_access retained its lease through fence completion and
        // transitioned it on this primary before the first water tile.
        unsafe {
            rec.device.cmd_begin_rendering(rec.command, &info);
            rec.device.cmd_end_rendering(rec.command);
        }
        log_once("water-depth-clear", || {
            format!(
                "water depth clear recorded frame={frame:?} image={image:?} view={view:?} extent={extent:?} barriers={barriers}"
            )
        });
        Ok(())
    })
}

#[test]
fn depth_only_clear_stores_the_entire_target() {
    use ash::vk::Handle;
    let view = vk::ImageView::from_raw(1);
    let depth = attachment(view);
    let info = rendering(
        &depth,
        vk::Extent3D {
            width: 512,
            height: 512,
            depth: 1,
        },
    );
    assert_eq!(info.color_attachment_count, 0);
    assert!(info.p_stencil_attachment.is_null());
    assert_eq!(info.p_depth_attachment, &depth as *const _);
    assert_eq!(info.layer_count, 1);
    assert_eq!(info.render_area.offset, vk::Offset2D::default());
    assert_eq!(
        info.render_area.extent,
        vk::Extent2D {
            width: 512,
            height: 512
        }
    );
    assert_eq!(depth.image_view, view);
    assert_eq!(depth.load_op, vk::AttachmentLoadOp::CLEAR);
    assert_eq!(depth.store_op, vk::AttachmentStoreOp::STORE);
    // SAFETY: attachment initialized the depth_stencil union member.
    assert_eq!(unsafe { depth.clear_value.depth_stencil.depth }, 0.0);
}
