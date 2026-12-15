//! Logical state only. The batch callback may leave an unknown incoming
//! scissor untouched. Fixed candidates include the list seed and pass writes.
use super::{BatchTransition, TitleMemory, depth_fixed, depth_techniques::Packet};
use crate::native_geometry::{
    world_material::{FixedChanges, FixedState},
    world_scissor::{BATCH_SCISSOR_BIT, ScissorRect, ScissorSource, batch_scissor_transition, job_reset_default_scissor},
};
use crate::startup_worker_context::WORKER_CONTEXT;
use anyhow::Result;
use ash::vk;
use sv_frame::FrameGeneration;
use std::fmt::Write;

/// 019889D0 -> 01989525 initializes the pending worker scissor. Early job
/// recordings inherit that state until a job or batch supplies its own crop.
pub(super) fn inherited(
    mem: &dyn TitleMemory,
    frame: Option<FrameGeneration>,
) -> Option<ScissorRect> {
    let requested = frame?;
    if job_crop_enabled(mem)? {
        let rect = job65_crop(mem);
        sv_core::startup_guard_log::observe_once("job65 depth crop", u64::from(rect.is_some()), || {
            format!("frame={requested:?} rect={rect:?}")
        });
        return rect;
    }
    let (active, rect) = worker_scissor()?;
    worker_rect(requested, active, rect)
}

fn job_crop_enabled(mem: &dyn TitleMemory) -> Option<bool> {
    let flag = mem.u8_at(mem.global(0x0BF6_DF00)).ok()?;
    if flag != 0 {
        return Some(false);
    }
    let word = mem.u16_at(mem.global(0x0BF6_DF10)).ok()?;
    Some(job_reset_default_scissor(flag, word))
}

// 02E363AE..02E36475 seeds the job rectangle before the depth lists.
// The signed-zero mask on the horizontal lane always converts to x=0.
fn job65_crop(mem: &dyn TitleMemory) -> Option<ScissorRect> {
    let width = mem.u32_at(mem.global(0x0D6F_ABB0)).ok()? as i32;
    let height = mem.u32_at(mem.global(0x0D6F_ABB4)).ok()? as i32;
    let y = if mem.u8_at(mem.global(0x0BF6_DF1D)).ok()? == 1 {
        let fraction = mem.f32_at(mem.global(0x0BF6_DF14)).ok()?;
        crop_inset(height, fraction)
    } else {
        0
    };
    Some(ScissorRect {
        x: 0,
        y,
        width,
        height: height.wrapping_sub(y.wrapping_mul(2)),
    })
}

fn crop_inset(height: i32, fraction: f32) -> i32 {
    if fraction == 1.0 {
        return 0;
    }
    let h = height as f32;
    // VMINSS preserves a NaN second operand. VCVTTSS2SI returns the
    // indefinite integer for NaNs and out-of-range values.
    let scaled = (fraction + (-16.0 / h)).clamp(0.0, 1.0) * h;
    let biased = scaled + if scaled < 0.0 { -0.5 } else { 0.5 };
    if (-2147483648.0..2147483648.0).contains(&biased) {
        biased as i32
    } else {
        i32::MIN
    }
}

pub(super) fn worker_scissor() -> Option<(FrameGeneration, vk::Rect2D)> {
    WORKER_CONTEXT.with(|cell| {
        let context = cell.try_borrow().ok()?;
        let (owner, _) = context.binding?;
        context.slot.cpu_state(owner).ok()?;
        let first = context.first_frame.as_ref()?;
        if first.owner != owner {
            return None;
        }
        Some((first.commands.active()?.key(), first.pending_scissor))
    })
}

pub(super) fn opaque_pending(
    mem: &dyn TitleMemory,
    requested: Option<FrameGeneration>,
    (active, rect): (FrameGeneration, vk::Rect2D),
) -> Option<(FrameGeneration, ScissorRect)> {
    let frame = requested.unwrap_or(active);
    Some((frame, pending(mem, frame, active, rect)?))
}

fn pending(
    mem: &dyn TitleMemory,
    requested: FrameGeneration,
    active: FrameGeneration,
    rect: vk::Rect2D,
) -> Option<ScissorRect> {
    // The opaque job uses its own 011E1150 crop producer.
    let rect = worker_rect(requested, active, rect)?;
    if job_crop_enabled(mem)? {
        return None;
    }
    Some(rect)
}

fn worker_rect(
    requested: FrameGeneration,
    active: FrameGeneration,
    rect: vk::Rect2D,
) -> Option<ScissorRect> {
    if requested != active {
        return None;
    }
    Some(ScissorRect {
        x: rect.offset.x,
        y: rect.offset.y,
        width: rect.extent.width.try_into().ok()?,
        height: rect.extent.height.try_into().ok()?,
    })
}

fn transition(mem: &dyn TitleMemory, from: u16, to: u16) -> Result<Option<ScissorRect>> {
    let source = if from & BATCH_SCISSOR_BIT == 0 && to & BATCH_SCISSOR_BIT != 0 {
        let start = mem.global(0x0E6F_9C20);
        let mut bounds = [0.0; 4];
        for (i, value) in bounds.iter_mut().enumerate() {
            *value = mem.f32_at(start + i * 4)?;
        }
        Some(ScissorSource {
            bounds,
            width: mem.u32_at(mem.global(0x0D6F_ABB0))? as i32,
            height: mem.u32_at(mem.global(0x0D6F_ABB4))? as i32,
        })
    } else {
        None
    };
    Ok(batch_scissor_transition(from, to, source.as_ref())?)
}

pub(super) struct State {
    pub(super) scissor: Option<ScissorRect>,
    changes: Vec<(BatchTransition, ScissorRect)>,
    rects: Vec<(ScissorRect, usize)>,
    unknown: usize,
    first_error: Option<String>,
    fixed: Result<FixedState>,
    states: Vec<(FixedState, usize)>,
    overrides: [usize; 4],
    image: Option<usize>,
}

fn count<T: Copy + Eq>(counts: &mut Vec<(T, usize)>, value: T) {
    if let Some((_, n)) = counts.iter_mut().find(|(v, _)| *v == value) {
        *n += 1;
    } else {
        counts.push((value, 1));
    }
}

impl State {
    pub(super) fn new(mem: &dyn TitleMemory, scissor: Option<ScissorRect>) -> Self {
        Self {
            scissor,
            changes: Vec::new(),
            rects: Vec::new(),
            unknown: 0,
            first_error: None,
            fixed: depth_fixed::initial(mem),
            states: Vec::new(),
            overrides: [0; 4],
            image: None,
        }
    }

    pub(super) fn transition(&mut self, mem: &dyn TitleMemory, change: BatchTransition) {
        match transition(mem, change.from, change.to) {
            Ok(Some(rect)) => {
                self.scissor = Some(rect);
                if self.changes.len() < 4 {
                    self.changes.push((change, rect));
                }
            }
            Ok(None) => {}
            Err(error) => {
                self.scissor = None;
                self.first_error
                    .get_or_insert_with(|| format!("{change:?} {error:#}"));
            }
        }
    }

    fn advance(&mut self, changes: &FixedChanges) -> Option<FixedState> {
        match self.scissor {
            Some(rect) => count(&mut self.rects, rect),
            None => self.unknown += 1,
        }
        self.overrides[0] += usize::from(changes.raster.is_some());
        self.overrides[1] += usize::from(changes.depth.is_some());
        self.overrides[2] += usize::from(changes.color.is_some());
        self.overrides[3] += usize::from(changes.stencil.is_some());
        let fixed = self.fixed.as_mut().ok()?;
        depth_fixed::advance(fixed, changes);
        count(&mut self.states, *fixed);
        Some(*fixed)
    }

    pub(super) fn apply(&mut self, packet: &mut Packet) {
        self.image.get_or_insert(packet.plan.image);
        packet.fixed = self.advance(&packet.plan.fixed);
        packet.scissor = self.scissor;
    }

    pub(super) fn describe(&self, line: &mut String) {
        let _ = write!(
            line,
            " packet_scissor_unknown={} rects={:?} first_changes={:?} scissor_error={:?} fixed_candidates={} overrides(raster/depth/color/stencil)={:?}",
            self.unknown,
            self.rects,
            self.changes,
            self.first_error,
            self.states.len(),
            self.overrides
        );
        if let Err(error) = &self.fixed {
            let _ = write!(line, " fixed_seed_error={error:#}");
        }
        if let Some(image) = self.image {
            for &(state, n) in self.states.iter().take(3) {
                let _ = write!(
                    line,
                    " candidate(count={n} {})",
                    depth_fixed::describe(image, state)
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::{
        title_mem::FakeMemory, world_list::ListStage, world_scissor::DEFAULT_RECT,
    };

    #[test]
    fn job65_crop_takes_priority_only_for_the_depth_job() -> Result<()> {
        let frame = FrameGeneration::synthetic(1, 4);
        let mut mem = FakeMemory::default();
        mem.put_u32(mem.g(0x0BF6_DF10), 511)?;
        mem.put_u32(mem.g(0x0D6F_ABB0), 1920)?;
        mem.put_u32(mem.g(0x0D6F_ABB4), 1080)?;
        mem.put_f32(mem.g(0x0BF6_DF14), 0.25)?;
        let full = ScissorRect { x: 0, y: 0, width: 1920, height: 1080 };
        assert_eq!(inherited(&mem, None), None);
        assert_eq!(inherited(&mem, Some(frame)), Some(full));
        mem.put_u8(mem.g(0x0BF6_DF1D), 1)?;
        let cropped = ScissorRect { y: 254, height: 572, ..full };
        assert_eq!(inherited(&mem, Some(frame)), Some(cropped));
        assert_eq!(opaque_pending(&mem, Some(frame), (frame, vk::Rect2D::default())), None);
        mem.put_u8(mem.g(0x0BF6_DF1D), 2)?;
        assert_eq!(inherited(&mem, Some(frame)), Some(full));
        mem.put_u8(mem.g(0x0BF6_DF00), 1)?;
        assert_eq!(job_crop_enabled(&mem), Some(false));
        mem.put_u8(mem.g(0x0BF6_DF00), 0)?;
        mem.put_u32(mem.g(0x0BF6_DF10), 0x3ff)?;
        assert_eq!(job_crop_enabled(&mem), Some(false));
        Ok(())
    }

    #[test]
    fn job65_crop_preserves_rounding_clamp_and_indefinite_conversion() {
        assert_eq!(crop_inset(1024, 1.0), 0);
        assert_eq!(crop_inset(1024, 16.5 / 1024.0), 1);
        assert_eq!(crop_inset(1024, 0.001), 0);
        assert_eq!(crop_inset(1024, 1.5), 1024);
        assert_eq!(crop_inset(0, 0.25), 0);
        assert_eq!(crop_inset(1024, f32::NAN), i32::MIN);
        assert_eq!(crop_inset(i32::MAX, 2.0), i32::MIN);
    }

    #[test]
    fn opaque_scope_without_frame_uses_active_worker_but_rejects_stale_key() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_u8(mem.g(0x0BF6_DF00), 0)?;
        mem.put_u32(mem.g(0x0BF6_DF10), 255)?;
        let active = FrameGeneration::synthetic(1, 4);
        let worker = (active, vk::Rect2D {
            offset: vk::Offset2D { x: 7, y: 9 },
            extent: vk::Extent2D { width: 800, height: 600 },
        });
        let expected = Some((active, ScissorRect { x: 7, y: 9, width: 800, height: 600 }));
        assert_eq!(opaque_pending(&mem, None, worker), expected);
        assert_eq!(opaque_pending(&mem, Some(active), worker), expected);
        assert_eq!(opaque_pending(&mem, Some(FrameGeneration::synthetic(1, 3)), worker), None);
        Ok(())
    }

    #[test]
    fn depth_raster_inherits_only_matching_uncropped_frame() -> Result<()> {
        let mut mem = FakeMemory::default();
        let frame = FrameGeneration::synthetic(1, 4);
        let mut rect = vk::Rect2D {
            offset: vk::Offset2D { x: 7, y: 9 },
            extent: vk::Extent2D { width: 1234, height: 567 },
        };
        mem.put_u8(mem.g(0x0BF6_DF00), 0)?;
        mem.put_u32(mem.g(0x0BF6_DF10), 255)?;
        assert_eq!(
            pending(&mem, frame, frame, rect),
            Some(ScissorRect { x: 7, y: 9, width: 1234, height: 567 })
        );
        assert_eq!(inherited(&mem, None), None);
        assert_eq!(
            pending(&mem, frame, frame, vk::Rect2D::default()),
            Some(ScissorRect { x: 0, y: 0, width: 0, height: 0 })
        );
        assert_eq!(pending(&mem, frame, FrameGeneration::synthetic(2, 4), rect), None);
        assert_eq!(pending(&mem, frame, FrameGeneration::synthetic(1, 5), rect), None);
        mem.put_u32(mem.g(0x0BF6_DF10), 511)?;
        assert_eq!(pending(&mem, frame, frame, rect), None);
        mem.put_u8(mem.g(0x0BF6_DF00), 1)?;
        assert!(pending(&mem, frame, frame, rect).is_some());
        rect.extent.width = u32::MAX;
        assert_eq!(pending(&mem, frame, frame, rect), None);
        Ok(())
    }

    #[test]
    fn only_a_toggle_establishes_a_rect_and_close_carries_into_execute() -> Result<()> {
        let mut mem = FakeMemory::default();
        let mut state = State::new(&mem, None);
        let change = |from, to| BatchTransition {
            stage: ListStage::Prepare,
            from,
            to,
        };
        state.transition(&mem, change(0, 2));
        state.advance(&FixedChanges::default());
        assert_eq!(state.unknown, 1);
        for (i, value) in [-0.5, -0.5, 0.5, 0.5].into_iter().enumerate() {
            mem.put_f32(mem.g(0x0E6F_9C20) + i * 4, value)?;
        }
        mem.put_u32(mem.g(0x0D6F_ABB0), 800)?;
        mem.put_u32(mem.g(0x0D6F_ABB4), 600)?;
        state.transition(&mem, change(2, 8));
        let expected = ScissorRect {
            x: 200,
            y: 150,
            width: 401,
            height: 301,
        };
        assert_eq!(state.scissor, Some(expected));
        mem.put_f32(mem.g(0x0E6F_9C20), f32::NAN)?;
        state.transition(&mem, change(8, 10));
        assert_eq!(state.scissor, Some(expected));
        state.transition(&mem, change(10, 0));
        state.transition(
            &mem,
            BatchTransition {
                stage: ListStage::Execute,
                from: 0,
                to: 2,
            },
        );
        assert_eq!(state.scissor, Some(DEFAULT_RECT));
        assert!(state.first_error.is_none());
        state.transition(&mem, change(2, 8));
        assert!(state.scissor.is_none() && state.first_error.is_some());
        Ok(())
    }

    #[test]
    fn pass_updates_persist_and_list_begin_reseeds_fixed_only() {
        let mem = FakeMemory::default();
        let mut state = State::new(&mem, Some(DEFAULT_RECT));
        let original = *state.fixed.as_ref().unwrap();
        state.advance(&FixedChanges {
            depth: Some(51),
            ..Default::default()
        });
        let latest = state
            .advance(&FixedChanges {
                raster: Some(7),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(latest.depth, Some(51));
        assert_eq!(latest.raster, Some(7));
        assert_eq!(state.overrides, [1, 1, 0, 0]);
        assert_eq!(state.rects, [(DEFAULT_RECT, 2)]);
        let next = State::new(&mem, state.scissor);
        assert_eq!(next.fixed.unwrap(), original);
        assert_eq!(next.scissor, Some(DEFAULT_RECT));
    }
}
