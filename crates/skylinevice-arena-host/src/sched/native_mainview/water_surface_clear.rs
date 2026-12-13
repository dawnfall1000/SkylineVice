//! 0615A719 and 0615A99F..0615AA99, in physical history order.
//! These are full color writes. They never publish a filter or wet ticket.
use super::{
    job::log_once,
    services,
    water_jobs::backing,
    water_placement::{self, WaterView},
    water_surface_reset::{Disturbance, Plan},
};
use crate::{
    native_geometry::title_mem::TitleMemory, startup_prim_texfamily as tex,
    startup_reader_chokes as chokes,
};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::Arc;
use sv_frame::{
    frame_graph::JobCtx,
    resource_access::{AccessState, Want},
};

fn history(m: &dyn TitleMemory, title: usize, wrapper: usize) -> Result<WaterView> {
    let key = backing(m, wrapper)?;
    let owner =
        tex::resolve_backing(title, key).with_context(|| format!("no history backing {key:#x}"))?;
    let (role, view, format, image, range) = tex::resolve_view_with_format(title, wrapper)
        .with_context(|| format!("no history attachment {wrapper:#x}"))?;
    ensure!(
        role == tex::Role::ColorAttachment
            && Arc::ptr_eq(&owner.image, &image)
            && image.layers == 1
            && image.mips == 1
            && image.extent.depth == 1
            && image.format == format
            && format == vk::Format::R16_SFLOAT
            && image
                .usage
                .contains(vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::SAMPLED)
            && range.aspect_mask == vk::ImageAspectFlags::COLOR
            && (
                range.base_mip_level,
                range.level_count,
                range.base_array_layer,
                range.layer_count
            ) == (0, 1, 0, 1)
            && owner.clear == [0.; 4],
        "history {key:#x} role={role:?} format={format:?} extent={:?} range={range:?} clear={:?}",
        image.extent,
        owner.clear
    );
    Ok(WaterView {
        image: image.image,
        view,
        format,
        range,
        extent: vk::Extent2D {
            width: image.extent.width,
            height: image.extent.height,
        },
        generation: owner.generation,
        alias: false,
        lease: owner,
    })
}

fn attachment(
    view: vk::ImageView,
    format: vk::Format,
) -> Result<vk::RenderingAttachmentInfo<'static>> {
    let color = match format {
        vk::Format::R32_UINT => vk::ClearColorValue { uint32: [0; 4] },
        vk::Format::R16_SFLOAT => vk::ClearColorValue { float32: [0.; 4] },
        _ => anyhow::bail!("unexpected surface clear format {format:?}"),
    };
    Ok(vk::RenderingAttachmentInfo::default()
        .image_view(view)
        .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
        .load_op(vk::AttachmentLoadOp::CLEAR)
        .store_op(vk::AttachmentStoreOp::STORE)
        .clear_value(vk::ClearValue { color }))
}

pub(super) fn record(
    m: &dyn TitleMemory,
    title: usize,
    ctx: &mut JobCtx<'_>,
    plans: &[Plan; 2],
) -> Result<()> {
    let mut targets = Vec::new();
    let mut failures = Vec::new();
    for plan in plans {
        let mut add = |wrapper: usize, result: Result<WaterView>| match result {
            Ok(view) => targets.push(view),
            Err(error) => failures.push(format!(
                "scene {:#x} wrapper {wrapper:#x}: {error:#}",
                plan.scene
            )),
        };
        match plan.disturbance {
            Disturbance::Inactive | Disturbance::Clear(0) => (),
            Disturbance::Clear(wrapper) => add(
                wrapper,
                backing(m, wrapper).and_then(|key| {
                    let v = water_placement::disturbance_target(title, key, wrapper)?;
                    ensure!(
                        v.format == vk::Format::R32_UINT,
                        "disturbance format {:?}",
                        v.format
                    );
                    Ok(v)
                }),
            ),
            Disturbance::Draw { wrapper, count } => add(
                wrapper,
                Err(anyhow::anyhow!(
                    "0615A69C disturbance draw list requires native owner count={count}"
                )),
            ),
        }
        for &wrapper in &plan.history {
            if wrapper != 0 {
                add(wrapper, history(m, title, wrapper));
            }
        }
    }
    ensure!(
        failures.is_empty(),
        "surface reset {} resolved, failures {failures:?}",
        targets.len()
    );
    if targets.is_empty() {
        return Ok(());
    }
    ctx.select_range(4)?;
    let segment = *ctx.segment().context("missing surface frame segment")?;
    services::with_job_recording(&mut |rec| {
        let key = rec.key.context("missing surface frame identity")?;
        ensure!(
            rec.command == segment && rec.dynamic_rendering,
            "surface reset needs dynamic rendering on current primary"
        );
        let mut barriers = 0;
        for v in &targets {
            let colors = [attachment(v.view, v.format)?];
            let info = vk::RenderingInfo::default()
                .color_attachments(&colors)
                .layer_count(1)
                .render_area(vk::Rect2D {
                    offset: Default::default(),
                    extent: v.extent,
                });
            barriers += if v.alias {
                chokes::begin_aliased_color_clear(rec, title, v.image, v.format, &v.lease)?
            } else {
                chokes::drain_first_init_of(rec, title, v.image)?;
                chokes::apply_image_access(
                    rec,
                    title,
                    v.image,
                    v.format,
                    Some((1, 1)),
                    None,
                    Want::State(AccessState {
                        layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
                        stage: vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
                        access: vk::AccessFlags2::COLOR_ATTACHMENT_READ
                            | vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
                    }),
                    &v.lease,
                )?
            };
            // SAFETY: the owner verified a full single-plane attachment and
            // the access transition retained its generation through the fence.
            unsafe {
                rec.device.cmd_begin_rendering(segment, &info);
                rec.device.cmd_end_rendering(segment);
            }
        }
        log_once("surface-clears", || {
            format!(
                "surface wave clears recorded frame={key:?} barriers={barriers} targets={:?}",
                targets
                    .iter()
                    .map(|v| (v.image, v.generation, v.format, v.extent, v.alias))
                    .collect::<Vec<_>>()
            )
        });
        Ok(())
    })
}

#[test]
fn typed_surface_clears_store_zero() -> Result<()> {
    use ash::vk::Handle;
    let v = vk::ImageView::from_raw(1);
    for f in [vk::Format::R16_SFLOAT, vk::Format::R32_UINT] {
        let a = attachment(v, f)?;
        assert_eq!(a.image_view, v);
        assert_eq!(a.load_op, vk::AttachmentLoadOp::CLEAR);
        assert_eq!(a.store_op, vk::AttachmentStoreOp::STORE);
        // SAFETY: both fully initialized union variants have four zero words.
        assert_eq!(unsafe { a.clear_value.color.uint32 }, [0; 4]);
    }
    assert!(attachment(v, vk::Format::D16_UNORM).is_err());
    Ok(())
}
