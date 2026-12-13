//! 0651271A..06512A32. The color and depth clears are separate operations.
//! The later scene draw selects different color wrappers and loads this depth.
use super::{job::log_once, services};
use crate::{
    native_geometry::title_mem::TitleMemory,
    startup_reader_chokes::{self as chokes, NativeBinding},
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use sv_frame::{
    frame_graph::JobCtx,
    resource_access::{AccessState, Want},
};
use sv_prim::startup_prim_keyedtarget::{color_attachment, water_scene_depth_attachment};

pub(crate) fn extent(m: &dyn TitleMemory, wrapper: usize) -> Result<[f32; 2]> {
    ensure!(wrapper != 0, "missing scene dimensions wrapper");
    let texture = m.u64_at(wrapper + 8)? as usize;
    ensure!(texture != 0, "missing scene dimensions backing");
    let mip = (m.u8_at(wrapper + 0x12)? >> 1) & 15;
    Ok([
        (m.u16_at(texture + 0x38)? >> mip).max(1) as f32,
        (m.u16_at(texture + 0x3a)? >> mip).max(1) as f32,
    ])
}

fn registered(m: &dyn TitleMemory, texture: usize) -> Result<bool> {
    Ok(texture != 0
        && m.u16_at(texture + 0x12)?.wrapping_sub(1) < m.u16_at(m.global(0x0E7B_BC50))?)
}

fn clear(ctx: &mut JobCtx<'_>, title: usize, binding: NativeBinding, depth: bool) -> Result<()> {
    let NativeBinding::Image {
        image,
        view,
        format,
        extent,
        dimensions,
        lease,
        usage,
        ..
    } = &binding
    else {
        bail!("scene attachment is a buffer")
    };
    let (expected, flags, layout) = if depth {
        (
            vk::Format::D32_SFLOAT,
            vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
            vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
        )
    } else {
        (
            vk::Format::R32_UINT,
            vk::ImageUsageFlags::COLOR_ATTACHMENT,
            vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
        )
    };
    ensure!(
        *format == expected
            && usage.contains(flags)
            && *dimensions == (1, 1)
            && extent.depth == 1
            && extent.width != 0
            && extent.height != 0,
        "scene attachment {binding:?} expected {expected:?} single plane"
    );
    let cmd = *ctx.segment().context("missing scene segment")?;
    services::with_job_recording(&mut |rec| {
        ensure!(
            rec.command == cmd && rec.dynamic_rendering && rec.key.is_some(),
            "scene clear requires active dynamic rendering segment"
        );
        chokes::drain_first_init_of(rec, title, *image)?;
        if depth {
            chokes::apply_image_access(
                rec,
                title,
                *image,
                *format,
                Some(*dimensions),
                None,
                Want::State(AccessState {
                    layout,
                    stage: vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS
                        | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS,
                    access: vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ
                        | vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE,
                }),
                lease,
            )?;
        } else {
            chokes::begin_color_image_attachment(rec, title, &binding)?;
        }
        let attachment = vk::RenderingAttachmentInfo::default()
            .image_view(*view)
            .image_layout(layout)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .store_op(vk::AttachmentStoreOp::STORE)
            .clear_value(if depth {
                vk::ClearValue {
                    depth_stencil: vk::ClearDepthStencilValue {
                        depth: 0.,
                        stencil: 0,
                    },
                }
            } else {
                vk::ClearValue {
                    color: vk::ClearColorValue { uint32: [0; 4] },
                }
            });
        let info = vk::RenderingInfo::default()
            .layer_count(1)
            .render_area(vk::Rect2D {
                offset: Default::default(),
                extent: vk::Extent2D {
                    width: extent.width,
                    height: extent.height,
                },
            });
        let info = if depth {
            info.depth_attachment(&attachment)
        } else {
            info.color_attachments(std::slice::from_ref(&attachment))
        };
        // SAFETY: keyed attachment identity checked under the registry lock.
        // The transitions above retain the lease through completion.
        unsafe {
            rec.device.cmd_begin_rendering(rec.command, &info);
            rec.device.cmd_end_rendering(rec.command);
        }
        log_once(
            if depth {
                "water-scene-depth"
            } else {
                "water-scene-color"
            },
            || {
                format!(
                    "water scene clear recorded {:?} {image:?} {format:?} {extent:?}",
                    rec.key
                )
            },
        );
        Ok(())
    })
}

pub(super) fn prepare(
    m: &crate::native_geometry::title_mem::ImageMemory,
    title: usize,
    ctx: &mut JobCtx<'_>,
) -> Result<()> {
    let color = m.global_ptr(0x0BF6_9278)?;
    if color != 0 {
        let root = m.u64_at(color + 8)? as usize;
        let binding = color_attachment(title, root, color)?
            .with_context(|| format!("missing scene color {color:#x} backing {root:#x}"))?;
        if registered(m, root)? {
            ctx.declare()?
                .declare_title(0, root as u64, m.u64_at(color + 0x18)?, 0x9d)?;
        }
        clear(ctx, title, binding, false)?;
    }
    let alias = m.global_ptr(0x0BF6_9280)?;
    if alias != 0 {
        let root = m.u64_at(alias + 8)? as usize;
        if registered(m, root)? {
            let span =
                u64::from(m.u32_at(alias + 0x12)?) | (u64::from(m.u16_at(alias + 0x16)?) << 32);
            ctx.declare()?.declare_title(1, root as u64, span, 0x85)?;
        }
    }
    let size = extent(m, m.global_ptr(0x0BF6_3DA0)?)?;
    // SAFETY: 06512869 supplies two live floats. Stock 013603F0 updates
    // worker-local size, reciprocals and dirty bits, testing both contexts.
    unsafe {
        let publish: unsafe extern "sysv64" fn(*const f32) =
            std::mem::transmute(m.global(0x0136_03F0));
        publish(size.as_ptr());
    }
    for (global, whole) in [(0x0C04_2D08, true), (0x0BF1_A428, false)] {
        let wrapper = m.global_ptr(global)?;
        if wrapper == 0 {
            continue;
        }
        let root = m.u64_at(wrapper + 8)? as usize;
        if registered(m, root)? {
            let span = if whole {
                0xffff_ffff_ffff
            } else {
                m.u64_at(wrapper + 0x18)?
            };
            ctx.declare()?.declare_title(0, root as u64, span, 0x81)?;
        }
    }
    let depth = m.global_ptr(0x0BF6_3DB8)?;
    if depth != 0 {
        let root = m.u64_at(depth + 8)? as usize;
        let (binding, _) = water_scene_depth_attachment(title, root, depth)?
            .with_context(|| format!("missing scene depth {depth:#x} backing {root:#x}"))?;
        if registered(m, root)? {
            ctx.declare()?
                .declare_title(0, root as u64, m.u64_at(depth + 0x18)?, 0x9e)?;
        }
        clear(ctx, title, binding, true)?;
    }
    Ok(())
}

#[test]
fn dimensions_use_selected_mip_and_clamp_both_axes() -> Result<()> {
    use crate::native_geometry::title_mem::FakeMemory;
    let mut m = FakeMemory::default();
    m.put_u64(0x10008, 0x20000)?;
    m.put_u8(0x10012, 0xe5)?;
    m.put_u32(0x20038, (3 << 16) | 1025)?;
    assert_eq!(extent(&m, 0x10000)?, [256., 1.]);
    Ok(())
}
