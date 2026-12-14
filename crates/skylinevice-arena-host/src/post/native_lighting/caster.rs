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
use super::cascade_record::{WrittenDependency, WrittenResource, next_output_publication};
use anyhow::{Context, Result, bail, ensure};
use ash::vk::{self, Handle};
use std::num::NonZeroU64;
use std::sync::{Arc, Mutex};

use sv_frame::FrameGeneration;
use sv_frame::frame_graph::{JobCtx, NativeJob};
use sv_prim::bind_tables::{Bound, Route, SlotClass};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Atlas {
    image: usize,
    frame: FrameGeneration,
    wrapper: usize,
    backing: usize,
    handle: vk::Image,
}

// The job dispatcher serializes range 54. A clear starts a fresh set even
// when an allocation is reused. Keep identity only, never a borrowed view.
// The content receipt is minted when the fourth slice completes the atlas.
struct Writes<R = Arc<WrittenDependency>> {
    cleared: Option<Atlas>,
    slices: u8,
    receipt: Option<R>,
}

impl<R> Default for Writes<R> {
    fn default() -> Self {
        Self {
            cleared: None,
            slices: 0,
            receipt: None,
        }
    }
}

impl<R: Clone> Writes<R> {
    fn begin_clear(&mut self, atlas: Atlas) {
        self.cleared = Some(atlas);
        self.slices = 0;
        self.receipt = None;
    }

    /// True when this slice completed all four.
    fn recorded(&mut self, atlas: Atlas, slice: u32) -> Result<bool> {
        ensure!(
            self.cleared == Some(atlas),
            "caster slice {slice} without matching clear {atlas:?}"
        );
        ensure!(slice < 4, "invalid cascade atlas slice {slice}");
        let bit = 1u8 << slice;
        ensure!(
            self.slices & bit == 0,
            "duplicate cascade atlas slice {slice}"
        );
        self.slices |= bit;
        Ok(self.slices == 0xf)
    }

    fn complete(&mut self, atlas: Atlas, receipt: R) -> Result<()> {
        ensure!(
            self.cleared == Some(atlas) && self.slices == 0xf && self.receipt.is_none(),
            "cascade atlas receipt for {atlas:?} without its four slices, mask={:#x}",
            self.slices
        );
        self.receipt = Some(receipt);
        Ok(())
    }

    fn require(&self, atlas: Atlas) -> Result<R> {
        ensure!(
            self.cleared == Some(atlas) && self.slices == 0xf,
            "CS131 needs range 54 writes to {atlas:?}, cleared={:?} recorded mask={:#x}",
            self.cleared,
            self.slices
        );
        self.receipt
            .clone()
            .with_context(|| format!("CS131 cascade atlas {atlas:?} has no write receipt"))
    }
}

static WRITES: Mutex<Writes> = Mutex::new(Writes {
    cleared: None,
    slices: 0,
    receipt: None,
});

fn writes() -> Result<std::sync::MutexGuard<'static, Writes>> {
    WRITES
        .lock()
        .map_err(|_| anyhow::anyhow!("cascade atlas writes poisoned"))
}

/// The full clear and all four list closures were recorded with no pending
/// proxies, on the returned receipt's command segment. This does not prove
/// pipeline completeness, submission or readiness. The consumer must still
/// transition the depth image and order its read after the attachment writes
/// on the frame queue (WrittenDependency::require plus the image tracker).
pub(super) fn atlas_receipt(
    image: usize,
    frame: FrameGeneration,
    wrapper: usize,
    backing: usize,
    handle: vk::Image,
) -> Result<Arc<WrittenDependency>> {
    writes()?.require(Atlas {
        image,
        frame,
        wrapper,
        backing,
        handle,
    })
}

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
    let handle = *handle;
    let family = crate::vk_device::lock_renderer_pool()?
        .as_ref()
        .context("caster renderer")?
        .family;
    let mut atlas = None;
    // 011F0524..05AD selects a whole depth clear only on slice zero
    // with all bits set. The keyed seed at 02F2DBE9 is depth 1.0.
    services::with_job_recording(&mut |rec| {
        ensure!(
            rec.command == command && rec.dynamic_rendering,
            "caster recording"
        );
        let key = Atlas {
            image,
            frame: rec.key.context("caster frame generation")?,
            wrapper,
            backing,
            handle,
        };
        if rows.all && slice == 0 {
            chokes::drain_first_init_of(rec, image, handle)?;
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
            writes()?.begin_clear(key);
        }
        atlas = Some(key);
        Ok(())
    })?;
    let atlas = atlas.context("missing caster recording")?;
    let no_pending = super::caster_lists::record(ctx, m, slice, &rows, (wrapper as u64, target))?;
    services::with_job_recording(&mut |rec| {
        ensure!(
            rec.command == command && rec.key == Some(atlas.frame),
            "caster recording changed during slice {slice}"
        );
        if rows.all && no_pending && writes()?.recorded(atlas, slice)? {
            // SAFETY: the clear and all four slices' depth writes to this
            // backing/image were recorded on exactly this command segment
            // (checked above and at the clear), with their leases retained.
            let receipt = unsafe {
                WrittenDependency::after_write(
                    rec,
                    next_output_publication(NonZeroU64::MIN)?.value(),
                    family,
                    WrittenResource::Image {
                        backing: backing as u64,
                        image: handle.as_raw(),
                    },
                )
            }?;
            writes()?.complete(atlas, Arc::new(receipt))?;
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;

    fn atlas() -> Atlas {
        Atlas {
            image: 1,
            frame: FrameGeneration::synthetic(1, 7),
            wrapper: 2,
            backing: 3,
            handle: vk::Image::from_raw(4),
        }
    }

    #[test]
    fn clear_and_each_distinct_slice_are_required() -> Result<()> {
        let a = atlas();
        let mut writes = Writes::<u32>::default();
        assert!(writes.recorded(a, 0).is_err());
        writes.begin_clear(a);
        assert!(writes.recorded(a, 4).is_err());
        for (n, slice) in [0, 3, 1, 2].into_iter().enumerate() {
            assert!(writes.require(a).is_err());
            assert!(writes.complete(a, 9).is_err());
            assert_eq!(writes.recorded(a, slice)?, n == 3);
            assert!(writes.recorded(a, slice).is_err());
        }
        // Four slices without the minted receipt are still refused.
        assert!(writes.require(a).is_err());
        writes.complete(a, 9)?;
        assert!(writes.complete(a, 10).is_err());
        assert_eq!(writes.require(a)?, 9);
        writes.begin_clear(a);
        assert!(writes.require(a).is_err());
        Ok(())
    }

    #[test]
    fn receipt_is_absent_until_the_fourth_slice_of_this_atlas() -> Result<()> {
        let a = atlas();
        let mut writes = Writes::<u32>::default();
        writes.begin_clear(a);
        for slice in 0..3 {
            assert!(!writes.recorded(a, slice)?);
        }
        assert!(writes.require(a).is_err());
        assert!(writes.recorded(a, 3)?);
        writes.complete(a, 7)?;
        let other = Atlas {
            frame: FrameGeneration::synthetic(2, 7),
            ..a
        };
        assert!(writes.require(other).is_err());
        assert_eq!(writes.require(a)?, 7);
        Ok(())
    }

    #[test]
    fn atlas_identity_cannot_cross_allocations_or_frames() -> Result<()> {
        let a = atlas();
        let mut writes = Writes::<u32>::default();
        writes.begin_clear(a);
        let others = [
            Atlas { image: 2, ..a },
            Atlas {
                frame: FrameGeneration::synthetic(2, 7),
                ..a
            },
            Atlas {
                frame: FrameGeneration::synthetic(1, 8),
                ..a
            },
            Atlas { wrapper: 5, ..a },
            Atlas { backing: 6, ..a },
            Atlas {
                handle: vk::Image::from_raw(7),
                ..a
            },
        ];
        for other in others {
            assert!(writes.recorded(other, 0).is_err());
        }
        for slice in 0..4 {
            writes.recorded(a, slice)?;
        }
        writes.complete(a, 1)?;
        writes.require(a)?;
        for other in others {
            assert!(writes.require(other).is_err());
        }
        Ok(())
    }
}
