//! Job 79 (011E9820), hair coverage read by the classifier at 0643BB28.
//! The bank is private to the renderer. Its guest cells remain null.
use super::{
    hair_selection,
    title_mem::{ImageMemory, TitleMemory},
};
use crate::{
    native_mainview::services,
    startup_reader_chokes::{self as chokes, NativeBinding},
    startup_targets::startup_row180_hair_target_bank::classifier_plane,
};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::{Arc, Mutex, Once, Weak};
use sv_frame::{
    FrameGeneration,
    frame_graph::{JobCtx, NativeJob},
    recording_scope::{Domain, Producer, with_child},
    resource_access::{AccessState, AspectClass, SubRange},
};

const JOB: u32 = 0x011e_9820;
const SHELL: u32 = 0x0bef_ffe8;

struct HairTiles;
pub(crate) fn owner() -> (u32, Arc<dyn NativeJob>) {
    (JOB, Arc::new(HairTiles))
}

struct Written {
    frame: FrameGeneration,
    generation: u64,
    plane: vk::Image,
    allocation: Weak<dyn Send + Sync>,
}
static LAST: Mutex<Option<Written>> = Mutex::new(None);

// 011E9842..9866. The same gate at 0643BB14 selects the classifier default.
fn active_mask(m: &dyn TitleMemory) -> Result<Option<u64>> {
    let mask = m.u64_at(m.global(0x0c2f_d0a0))?;
    let visible = m.u64_at(m.global(0x0e67_6600))?;
    Ok((mask & visible != 0 && m.u8_at(m.global(0x0bf0_32f6))? & 1 != 0).then_some(mask))
}

impl NativeJob for HairTiles {
    fn name(&self) -> &'static str {
        "Job79 hair tile coverage"
    }
    fn domain(&self) -> Domain {
        Domain::Unspecified
    }

    fn run(&self, ctx: &mut JobCtx<'_>) -> Result<()> {
        *LAST
            .lock()
            .map_err(|_| anyhow::anyhow!("hair receipt poisoned"))? = None;
        let m = ImageMemory::live()?;
        let image = services::job_env()?.image;
        let frame = crate::startup_output::active_frame_generation()?;
        let mask = active_mask(&m)?;
        // Job 79 owns range 43 (011E9F83). The 57 at 011E98A6 is a
        // rotating constants row. Both routes attach through 011EA170.
        let range_id = 43;
        let selected = if let Some(mask) = mask {
            if m.u8_at(m.global(SHELL) + 0x7c)? == 0 {
                static MODE: Once = Once::new();
                MODE.call_once(|| eprintln!("Job79 non-tiled hair resolve omitted"));
                return Ok(());
            }
            hair_selection::selected(&m, mask)?
        } else {
            Vec::new()
        };
        let (generation, binding) = match classifier_plane(image) {
            Ok(b) => b,
            Err(e) => {
                static ABSENT: Once = Once::new();
                ABSENT.call_once(|| eprintln!("Job79 hair tile operation omitted: {e:#}"));
                return Ok(());
            }
        };
        let NativeBinding::Image {
            image: plane,
            format,
            extent,
            range,
            lease,
            ..
        } = binding
        else {
            anyhow::bail!("hair bank returned buffer")
        };
        let producer = Producer::Job {
            fn_va: ctx.job.fn_va,
            serial: ctx.job.serial,
        };
        with_child(Domain::Graphics, producer, || -> Result<()> {
            ctx.select_range(range_id)?;
            let command = *ctx.segment().context("missing hair segment")?;
            services::with_job_recording(&mut |rec| {
                ensure!(
                    rec.key == Some(frame)
                        && rec.command == command
                        && command != vk::CommandBuffer::null(),
                    "hair segment changed before clear"
                );
                // 040B9AB3..9B23 gives the root a zero clear value. Keep
                // the allocation through the frame's actual retirement.
                chokes::apply_image_discard(
                    rec,
                    image,
                    plane,
                    format,
                    Some((1, 1)),
                    SubRange {
                        mip0: 0,
                        mips: 1,
                        layer0: 0,
                        layers: 1,
                        aspect: AspectClass::Color,
                    },
                    AccessState {
                        layout: vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                        stage: vk::PipelineStageFlags2::CLEAR,
                        access: vk::AccessFlags2::TRANSFER_WRITE,
                    },
                    &lease,
                )?;
                // SAFETY: the owner checks transfer usage, format and full range.
                unsafe {
                    rec.device.cmd_clear_color_image(
                        command,
                        plane,
                        vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                        &vk::ClearColorValue { float32: [0.; 4] },
                        &[range],
                    );
                }
                Ok(())
            })
        })??;

        if selected.iter().any(|row| row.2 != 0) {
            // CS438 still owes the tile writes. Never offer this clear as
            // completed coverage for a populated selection.
            static PARTIAL: Once = Once::new();
            PARTIAL.call_once(|| eprintln!("Job79 hair range {range_id} clear recorded {frame:?}, {} selected records, first {:?}, rectangles and indirect resolve omitted", selected.len(), selected[0]));
            return Ok(());
        }
        static EMPTY: Once = Once::new();
        EMPTY.call_once(|| eprintln!("Job79 hair range {range_id} empty clear recorded {frame:?} {extent:?} bank={generation}"));
        *LAST
            .lock()
            .map_err(|_| anyhow::anyhow!("hair receipt poisoned"))? = Some(Written {
            frame,
            generation,
            plane,
            allocation: Arc::downgrade(&lease),
        });
        Ok(())
    }
}

pub(crate) fn sample(image: usize, frame: FrameGeneration) -> Result<(u64, NativeBinding)> {
    let (generation, binding) = classifier_plane(image)?;
    let NativeBinding::Image {
        image: plane,
        lease,
        ..
    } = &binding
    else {
        anyhow::bail!("hair sample is not an image")
    };
    let slot = LAST
        .lock()
        .map_err(|_| anyhow::anyhow!("hair receipt poisoned"))?;
    let write = slot.as_ref().context("no complete Job79 hair coverage")?;
    ensure!(
        write.frame == frame
            && write.generation == generation
            && write.plane == *plane
            && Weak::ptr_eq(&write.allocation, &Arc::downgrade(lease)),
        "stale Job79 hair coverage"
    );
    Ok((
        image
            .checked_add(0x10000 + SHELL as usize + 0x30)
            .context("hair slot overflow")? as u64,
        binding,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;
    #[test]
    fn classifier_and_job_share_intersection_and_flag() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u64(m.g(0x0c2f_d0a0), 0x100000003)?;
        m.put_u64(m.g(0x0e67_6600), 0x100000000)?;
        m.put_u8(m.g(0x0bf0_32f6), 2)?;
        assert_eq!(active_mask(&m)?, None);
        m.put_u8(m.g(0x0bf0_32f6), 3)?;
        assert_eq!(active_mask(&m)?, Some(0x100000003));
        m.put_u64(m.g(0x0e67_6600), 4)?;
        assert_eq!(active_mask(&m)?, None);
        Ok(())
    }
}
