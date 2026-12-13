//! 0615A719 and 0615A99F..0615AA99, in physical history order.
//! 01354AEC/01354C2F also clear the selected triplets. Only their first
//! cells feed the scalar wetupdate reads.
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

struct Clear {
    view: WaterView,
    color: vk::RenderingAttachmentInfo<'static>,
    publish: bool,
}

fn owned(
    m: &dyn TitleMemory,
    title: usize,
    wrapper: usize,
    expected: vk::Format,
    publish: bool,
) -> Result<Clear> {
    let key = backing(m, wrapper)?;
    let owner =
        tex::resolve_backing(title, key).with_context(|| format!("no water backing {key:#x}"))?;
    let (role, view, format, image, range) = tex::resolve_view_with_format(title, wrapper)
        .with_context(|| format!("no water attachment {wrapper:#x}"))?;
    ensure!(
        role == tex::Role::ColorAttachment
            && Arc::ptr_eq(&owner.image, &image)
            && view != vk::ImageView::null()
            && image.image != vk::Image::null()
            && image.extent.width != 0
            && image.extent.height != 0
            && image.layers == 1
            && image.mips == 1
            && image.extent.depth == 1
            && image.format == format
            && format == expected
            && image.usage.contains(vk::ImageUsageFlags::COLOR_ATTACHMENT)
            && (expected != vk::Format::R16_SFLOAT
                || (owner.clear == [0.; 4] && image.usage.contains(vk::ImageUsageFlags::SAMPLED)))
            && range.aspect_mask == vk::ImageAspectFlags::COLOR
            && (
                range.base_mip_level,
                range.level_count,
                range.base_array_layer,
                range.layer_count
            ) == (0, 1, 0, 1),
        "water {key:#x} role={role:?} format={format:?} expected={expected:?} extent={:?} range={range:?} clear={:?}",
        image.extent,
        owner.clear
    );
    let color = attachment(view, format, owner.clear)?;
    let view = WaterView {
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
    };
    Ok(Clear {
        view,
        color,
        publish,
    })
}

fn attachment(
    view: vk::ImageView,
    format: vk::Format,
    clear: [f32; 4],
) -> Result<vk::RenderingAttachmentInfo<'static>> {
    let color = match format {
        vk::Format::R32_UINT if clear == [0.; 4] => vk::ClearColorValue { uint32: [0; 4] },
        vk::Format::R16_SFLOAT | vk::Format::R32_SFLOAT | vk::Format::R32G32_SFLOAT => {
            vk::ClearColorValue { float32: clear }
        }
        _ => anyhow::bail!("unexpected surface clear format {format:?}"),
    };
    Ok(vk::RenderingAttachmentInfo::default()
        .image_view(view)
        .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
        .load_op(vk::AttachmentLoadOp::CLEAR)
        .store_op(vk::AttachmentStoreOp::STORE)
        .clear_value(vk::ClearValue { color }))
}

// 0386F958/984/9A6 and 0387005A/081 select the engine format codes.
fn triplet_cell(cell: u32) -> Result<(vk::Format, bool)> {
    let (code, publish) = match cell {
        0x0BF6_E140 | 0x0BF6_E240 => (0x29, true),
        0x0BF6_E150 | 0x0BF6_E250 => (0x10, false),
        0x0BF6_E160 | 0x0BF6_E260 => (0x29, false),
        _ => anyhow::bail!("unknown water triplet cell {cell:#x}"),
    };
    let format =
        sv_vkcore::vk_formats::engine_format_to_vk(code, 0).context("water triplet format")?;
    Ok((format.format, publish))
}

/// 011EB170 clears non-null entries in caller order at 011EB208/2B4/35D.
pub(super) fn triplets(m: &dyn TitleMemory, title: usize, targets: &[(u32, usize)]) -> Result<()> {
    let mut resolved = Vec::with_capacity(targets.len());
    let mut failures = Vec::new();
    for &(cell, wrapper) in targets {
        match triplet_cell(cell)
            .and_then(|(format, publish)| owned(m, title, wrapper, format, publish))
        {
            Ok(clear) => resolved.push(clear),
            Err(error) => failures.push(format!("cell {cell:#x} wrapper {wrapper:#x}: {error:#}")),
        }
    }
    ensure!(
        failures.is_empty(),
        "water triplets {} resolved, failures {failures:?}",
        resolved.len()
    );
    // 01350943 stays on the active primary. 18h is a rotating constants row.
    if resolved.is_empty() {
        return Ok(());
    }
    record_clears(title, None, &resolved)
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
        let mut add = |wrapper: usize, result: Result<Clear>| match result {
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
                    Ok(Clear {
                        color: attachment(v.view, v.format, [0.; 4])?,
                        view: v,
                        publish: false,
                    })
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
                add(
                    wrapper,
                    owned(m, title, wrapper, vk::Format::R16_SFLOAT, false),
                );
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
    record_clears(title, Some(segment), &targets)
}

fn record_clears(
    title: usize,
    expected: Option<vk::CommandBuffer>,
    targets: &[Clear],
) -> Result<()> {
    let label = if expected.is_some() {
        "surface-clears"
    } else {
        "water-triplet-clears"
    };
    services::with_job_recording(&mut |rec| {
        let key = rec.key.context("missing surface frame identity")?;
        let segment = rec.command;
        ensure!(
            segment != vk::CommandBuffer::null()
                && key.generation() == rec.frame
                && expected.is_none_or(|cmd| cmd == segment)
                && rec.dynamic_rendering,
            "{label} needs dynamic rendering on current primary"
        );
        let mut barriers = 0;
        for target in targets {
            let v = &target.view;
            let colors = [target.color];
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
            if target.publish {
                super::water_writes::publish_clear(rec, title, v)?;
            }
        }
        log_once(label, || {
            format!(
                "{label} recorded frame={key:?} barriers={barriers} targets={:?}",
                targets
                    .iter()
                    .map(|target| &target.view)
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
        let a = attachment(v, f, [0.; 4])?;
        assert_eq!(a.image_view, v);
        assert_eq!(a.load_op, vk::AttachmentLoadOp::CLEAR);
        assert_eq!(a.store_op, vk::AttachmentStoreOp::STORE);
        // SAFETY: both fully initialized union variants have four zero words.
        assert_eq!(unsafe { a.clear_value.color.uint32 }, [0; 4]);
    }
    assert!(attachment(v, vk::Format::D16_UNORM, [0.; 4]).is_err());
    Ok(())
}

#[test]
fn triplets_keep_owner_color_and_publish_only_first_cells() -> Result<()> {
    use ash::vk::Handle;
    let clear = [-0.5, 1.25, 0.125, -1.];
    for base in [0x0BF6_E140, 0x0BF6_E240] {
        for (offset, format) in [
            (0, vk::Format::R32_SFLOAT),
            (16, vk::Format::R32G32_SFLOAT),
            (32, vk::Format::R32_SFLOAT),
        ] {
            assert_eq!(triplet_cell(base + offset)?, (format, offset == 0));
            let a = attachment(vk::ImageView::from_raw(1), format, clear)?;
            // SAFETY: all four float lanes were initialized for these formats.
            assert_eq!(unsafe { a.clear_value.color.float32 }, clear);
        }
        assert!(triplet_cell(base + 8).is_err());
        assert!(triplet_cell(base + 48).is_err());
    }
    Ok(())
}
