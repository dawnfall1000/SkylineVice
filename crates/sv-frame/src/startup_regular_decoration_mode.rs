//! Recording state for the two retail decoration dispatcher mode transitions.

use crate::startup_frame_commands::FrameGeneration;
use crate::startup_frame_work;
use anyhow::{Result, ensure};
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Selection {
    Update,
    PostUpdate,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct DecorationMode {
    frame: FrameGeneration,
    receiver: usize,
    selection: Selection,
}

impl DecorationMode {
    pub fn completed(self, frame: FrameGeneration) -> bool {
        self.frame == frame && self.selection == Selection::PostUpdate
    }

    fn select(
        previous: Option<Self>,
        frame: FrameGeneration,
        receiver: usize,
        selector: u32,
    ) -> Result<Self> {
        if let Some(previous) = previous {
            ensure!(
                previous.frame == frame && previous.receiver == receiver,
                "decoration receiver or recording changed inside the dispatcher"
            );
        }
        let selection = match (selector, previous.map(|previous| previous.selection)) {
            (1, None | Some(Selection::PostUpdate)) => Selection::Update,
            (2, Some(Selection::Update)) => Selection::PostUpdate,
            _ => anyhow::bail!("unexpected decoration mode order at selector {selector}"),
        };
        Ok(Self {
            frame,
            receiver,
            selection,
        })
    }
}

/// Receiver identity for the two renderer-mode transitions (`11F5120`, selector 1/2).
///
/// The stock helper only flushes the renderer's deferred operations and rewinds/jumps the
/// console DCB; it never reads the decoration manager's atlas, colour or depth slots, so the
/// native replacement needs the manager identity and lock, not prepared device resources.
/// The colour/depth preparation (`64AAB50`, scheduler jobs `369E580` / `6459850`) is a different
/// scheduler row and can still be pending at the first regular frame: observed in r4-survey2
/// (epoch 0x1f5), where "regular decoration mode refused" precedes "initialized five decoration
/// depth groups". Resource readiness stays enforced at its consumers (the `02BC3BA0` draw guard,
/// the `064B0782` depth guard and `decoration_depths`), so an unprepared owner (0) is admitted
/// here, while an owner that belongs to a different receiver, a different title root, or a live
/// weak hook is still refused through the original focused trap.
pub fn receiver_admission(
    title_root: usize,
    resources_owner: usize,
    weak_hook: usize,
    receiver: usize,
) -> Result<()> {
    ensure!(
        title_root == receiver,
        "decoration mode receiver is not the title's decoration manager"
    );
    ensure!(
        resources_owner == receiver || resources_owner == 0,
        "decoration mode resources belong to another receiver"
    );
    ensure!(weak_hook == 0, "decoration mode weak hook changed");
    Ok(())
}

/// Validate the stock receiver and its lock before borrowing the worker context.
///
/// # Safety
/// The caller checks image admission and the non-null receiver from the stock call.
pub unsafe fn validate_receiver(image: *const u8, receiver: usize) -> Result<()> {
    let qword = |rva| unsafe { image.add(rva).cast::<usize>().read_unaligned() };
    receiver_admission(
        qword((sv_core::sym!("RetailDecorationBlendManager") + 0x10000)),
        startup_frame_work::decoration_owner()?,
        qword((sv_core::sym!("ThirdFinishWeakCell") + 0x10000)),
        receiver,
    )?;
    let lock = unsafe { AtomicU8::from_ptr((receiver + 0x694) as *mut u8) };
    ensure!(
        lock.load(Ordering::Acquire) == 1,
        "decoration mode lost the original receiver lock"
    );
    Ok(())
}

pub fn select_mode(frame: crate::worker_recording::WorkerRecording, observed: (u32, u32),
                   previous: Option<DecorationMode>, receiver: usize, selector: u32) -> Result<DecorationMode> {
    ensure!(frame.is_selected() && observed == (frame.key.epoch(), frame.output_slot)
        && frame.has_constants && frame.has_roots && frame.mode.is_none()
        && !frame.has_primary && !frame.has_regular_pass,
        "decoration mode is outside the pre-attachment regular recording: selected {} observed {observed:?} key ({}, {}) next {:?} constants {} roots {} mode {:?} primary {} regular pass {}",
        frame.is_selected(), frame.key.epoch(), frame.output_slot, frame.next_frame, frame.has_constants, frame.has_roots, frame.mode, frame.has_primary, frame.has_regular_pass);
    DecorationMode::select(previous, frame.key, receiver, selector)
}

#[cfg(test)]
mod survey_stop_r4_2a_tests {
    use super::*;

    const RECEIVER: usize = 0x10_0460_0000;

    #[test]
    fn unprepared_resources_do_not_refuse_the_mode_transition() {
        // r4-survey2 first regular frame: manager published, colour/depth job still pending.
        assert!(receiver_admission(RECEIVER, 0, 0, RECEIVER).is_ok());
        assert!(receiver_admission(RECEIVER, RECEIVER, 0, RECEIVER).is_ok());
    }

    #[test]
    fn foreign_owner_root_or_weak_hook_still_refuses() {
        assert!(receiver_admission(RECEIVER, RECEIVER + 0x6a0, 0, RECEIVER).is_err());
        assert!(receiver_admission(0, 0, 0, RECEIVER).is_err());
        assert!(receiver_admission(RECEIVER + 0x6a0, RECEIVER, 0, RECEIVER).is_err());
        assert!(receiver_admission(RECEIVER, RECEIVER, 1, RECEIVER).is_err());
    }
}
