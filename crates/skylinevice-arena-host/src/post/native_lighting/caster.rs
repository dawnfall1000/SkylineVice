//! 011EEE70, range 54. Job flags select the cascade, independently of job type.
use super::{
    caster_rows,
    title::{LiveTitle, scene_flags_va},
};
use crate::{
    native_geometry::title_mem::{ImageMemory, TitleMemory},
    native_mainview::{job, services},
    native_render_phase::{PhaseCells, begin_render_phase_job, end_render_phase_job},
    startup_reader_chokes::{self as chokes, NativeBinding},
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;

use sv_frame::frame_graph::{JobCtx, NativeJob};
use sv_prim::bind_tables::{Bound, Route, SlotClass};

pub(crate) struct Job;
impl NativeJob for Job {
    fn name(&self) -> &'static str {
        "Cascade depth slice 011EEE70"
    }
    fn run(&self, ctx: &mut JobCtx<'_>) -> Result<()> {
        let env = services::job_env()?;
        let phase = ctx.job.argument as usize;
        let slice = ctx.job.flags;
        ensure!(phase != 0 && env.tls != 0, "missing caster phase or TLS");
        let cells = PhaseCells::from_image(env.image);
        let mut m = ImageMemory::live()?;
        let begin = unsafe {
            begin_render_phase_job(
                &cells,
                env.tls,
                phase,
                23u32.wrapping_add(slice),
                slice == 0,
            )
        };
        let result = (|| -> Result<()> {
            if let (Some(default), Some((binds, _))) = (begin.default_bind, job::services(ctx)) {
                if let Some(record) = std::num::NonZeroUsize::new(default.record) {
                    binds.tables.bind(
                        Route::GraphicsOnly,
                        SlotClass::C0,
                        default.id,
                        Bound::Record(record),
                    )?;
                }
            }
            m.put_u32(env.tls - 0x410, m.u32_at(phase + 0x49e4)?)?;
            m.put_u8(env.tls - 0x40c, 0)?;
            m.put_u64(env.tls - 0x408, m.u64_at(phase + 0x49e8)?)?;
            let parity = m.u32_at(m.global(0xbed0a50))?;
            let t = LiveTitle { image: env.image };
            let Some(rows) = caster_rows::select(&t, phase as u64, slice, parity)? else {
                super::log_once(&format!("caster-off-{slice}"), || {
                    format!("range54 slice={slice} phase mask off")
                });
                return Ok(());
            };
            ctx.select_range(54)?;
            let result = record(ctx, &mut m, env.image, parity, slice, rows);
            // 011F04CB..04E7. The disabled arm ends directly at 011EF096.
            let reset = [
                m.put_u32(env.tls - 0x410, 0),
                m.put_u8(env.tls - 0x40c, 0),
                m.put_u64(env.tls - 0x408, 0),
            ];
            result?;
            for field in reset {
                field?;
            }
            Ok(())
        })();
        ctx.end_job();
        let ended = unsafe { end_render_phase_job(&cells, env.tls) };
        if let Err(e) = ended {
            bail!("cascade phase close {e:?}, operation={result:?}")
        }
        result
    }
}

fn record(
    ctx: &mut JobCtx<'_>,
    m: &mut dyn TitleMemory,
    image: usize,
    parity: u32,
    slice: u32,
    rows: caster_rows::Rows,
) -> Result<()> {
    let wrapper = m.global_ptr(scene_flags_va(parity) + 8)?;
    ensure!(wrapper != 0, "cascade depth root missing");
    let backing = m.u64_at(wrapper + 8)? as usize;
    let target = crate::startup_prim_keyedtarget::depth_attachment(image, backing, wrapper)?
        .with_context(|| format!("cascade depth wrapper={wrapper:#x} backing={backing:#x}"))?;
    let NativeBinding::Image {
        image: handle,
        format,
        extent,
        view,
        ..
    } = &target
    else {
        bail!("caster depth buffer")
    };
    let info = crate::startup_prim_keyedtarget::keyed_image_info(image, backing, *handle)?
        .context("caster depth generation")?;
    ensure!(
        *format == vk::Format::D16_UNORM
            && info.key == 0x00820036
            && extent.height == 4 * extent.width,
        "unexpected caster target {target:?}"
    );
    let command = *ctx.segment().context("caster segment")?;
    // 011F0524..05AD selects a whole depth clear only on slice zero
    // with all bits set. The keyed seed at 02F2DBE9 is depth 1.0.
    if rows.all && slice == 0 {
        services::with_job_recording(&mut |rec| {
            ensure!(
                rec.command == command && rec.dynamic_rendering && rec.key.is_some(),
                "caster recording"
            );
            chokes::drain_first_init_of(rec, image, *handle)?;
            chokes::prepare_attachment(rec, image, &target)?;
            let depth = vk::RenderingAttachmentInfo::default()
                .image_view(*view)
                .image_layout(vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL)
                .load_op(vk::AttachmentLoadOp::CLEAR)
                .store_op(vk::AttachmentStoreOp::STORE)
                .clear_value(vk::ClearValue {
                    depth_stencil: vk::ClearDepthStencilValue {
                        depth: 1.,
                        stencil: 0,
                    },
                });
            let pass = vk::RenderingInfo::default()
                .layer_count(1)
                .depth_attachment(&depth)
                .render_area(vk::Rect2D::default().extent(vk::Extent2D {
                    width: extent.width,
                    height: extent.height,
                }));
            unsafe {
                rec.device.cmd_begin_rendering(command, &pass);
                rec.device.cmd_end_rendering(command);
            }
            Ok(())
        })?;
    }
    super::caster_lists::record(ctx, m, slice, &rows, (wrapper as u64, target))
}
