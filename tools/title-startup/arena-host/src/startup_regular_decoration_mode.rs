//! Recording state for the two retail decoration dispatcher mode transitions.

use crate::startup_frame_commands::FrameGeneration;
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_worker_context::WORKER_CONTEXT;
use crate::startup_title_memory::regular_frame_admitted;
use crate::startup_decoration_resources::skylinevice_decoration_resources_owner;
use anyhow::{Context, Result, ensure};
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Selection {
    Update,
    PostUpdate,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct DecorationMode {
    frame: FrameGeneration,
    receiver: usize,
    selection: Selection,
}

impl DecorationMode {
    pub(super) fn completed(self, frame: FrameGeneration) -> bool {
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
pub(super) fn receiver_admission(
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

/// # Safety
/// The byte-checked hook at ELF 0x02BB3CD4 or 0x02BB791B supplies the
/// mapped image and the original arguments, from the 0x0113C964 caller.
/// The stock dispatcher owns the receiver lock through both calls.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_select_regular_decoration_mode(
    image: *const u8,
    legacy_context: usize,
    selector: u32,
    receiver: usize,
) -> u32 {
    if legacy_context != 0 {
        // The stock helper retains its own context, packet handling and canary.
        return 0;
    }
    effect_bridge_result("regular decoration mode", || {
        ensure!(
            !image.is_null() && receiver != 0 && unsafe { regular_frame_admitted(image) },
            "decoration mode has no regular frame admission"
        );
        let qword = |rva| unsafe { image.add(rva).cast::<usize>().read_unaligned() };
        let word = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
        receiver_admission(
            qword(0x0bf8_1bd0),
            skylinevice_decoration_resources_owner.load(Ordering::Acquire),
            qword(0x0a3f_9cc0),
            receiver,
        )?;
        let lock = unsafe { AtomicU8::from_ptr((receiver + 0x694) as *mut u8) };
        ensure!(
            lock.load(Ordering::Acquire) == 1,
            "decoration mode lost the original receiver lock"
        );
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let (owner, _) = context.binding.context("missing regular renderer owner")?;
            context.slot.cpu_state(owner)?;
            let frame = context
                .first_frame
                .as_mut()
                .context("missing regular frame")?;
            let recording = frame
                .commands
                .active()
                .context("missing regular recording")?
                .key();
            ensure!(
                frame.owner == owner
                    && frame.next_frame == Some((recording.epoch(), frame.output_slot))
                    && word(0x0e7c_b964) == recording.epoch()
                    && word(0x0e7c_b968) == frame.output_slot
                    && frame.constants.is_some()
                    && frame.roots.is_some()
                    && frame.mode.is_none()
                    && frame.primary.is_none()
                    && frame.regular_pass.is_none(),
                "decoration mode is outside the pre-attachment regular recording"
            );
            let next =
                DecorationMode::select(frame.decoration_mode, recording, receiver, selector)?;
            // Vulkan producers record directly on this generation. Stock
            // packet/marker work remains guarded at its original producer.
            context.slot.invalidate_recorded_viewport(owner)?;
            frame.decoration_mode = Some(next);
            Ok(1)
        })
    })
    .unwrap_or(2)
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
