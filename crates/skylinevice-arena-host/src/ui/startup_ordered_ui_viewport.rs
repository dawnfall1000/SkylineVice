//! Root viewport published by the ordered movie update on the regular frame.

use super::startup_ui_host::WORKER_CONTEXT;
use crate::startup_guard_log::{effect_bridge_result, trace_renderer_frame};
use crate::startup_frame_commands::FrameGeneration;
use anyhow::{Context, Result, ensure};

#[derive(Clone, Copy)]
pub(super) struct OrderedUiViewport {
    receiver: usize,
    // Stock child +0x1C0: left, top, right, bottom. Presence carries the
    // pending transform update represented by the stock child +0x280 byte.
    bounds: [f32; 4],
}

/// Read the published root bounds before preparing the selected UI transform.
/// The pass clip rectangle is a separate input to that transform.
#[expect(
    dead_code,
    reason = "ordered UI transform consumer has its own integration cut"
)]
pub(crate) fn ordered_ui_root_viewport(
    receiver: usize,
    recording: FrameGeneration,
) -> Result<Option<[f32; 4]>> {
    WORKER_CONTEXT.with_borrow(|context| {
        let frame = context
            .first_frame
            .as_ref()
            .context("missing UI recording")?;
        let ui = frame
            .regular_ui
            .as_ref()
            .context("missing ordered UI state")?;
        ensure!(
            ui.frame == recording
                && ui.output.is_some()
                && !ui.restored
                && frame
                    .commands
                    .active()
                    .is_some_and(|active| active.key() == recording),
            "ordered UI viewport belongs to a different recording or scope"
        );
        Ok(ui
            .ordered_viewports
            .iter()
            .flatten()
            .find(|viewport| viewport.receiver == receiver)
            .map(|viewport| viewport.bounds))
    })
}

/// Return 0 for the original store, 1 for native publication, 2 for a guard.
///
/// # Safety
/// The exact call-chain guard supplies the mapped image, pinned live receiver
/// RBX, resolved title descriptor RSI, and the original saved XMM0 bytes.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_ordered_ui_viewport(
    image: *const u8,
    receiver: *const u8,
    descriptor: *const u8,
    normalized: *const [f32; 4],
) -> u32 {
    effect_bridge_result("ordered UI root viewport", || {
        ensure!(!receiver.is_null(), "ordered UI has no renderer receiver");
        let receiver_ptr = |offset| unsafe { receiver.add(offset).cast::<usize>().read_unaligned() };
        // r78: `+258` is the HAL's CPU MatrixState (InitHAL 02F38090); the
        // widened thunk replays the stock store into it after this returns.
        // Only a live console context `+9BA0` is refused below.

        ensure!(
            !image.is_null() && !descriptor.is_null() && !normalized.is_null()
                && unsafe { crate::startup_frame_admission::output_frame_admitted(image) },
            "ordered UI viewport has no original input or regular admission"
        );
        let qword = |rva| unsafe { image.add(rva).cast::<usize>().read_unaligned() };
        let word = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
        let manager = qword((sv_core::sym!("OrderedUiManagerCell") + 0x10000)) as *const u8;
        ensure!(
            !manager.is_null() && receiver_ptr(0x9ba0) == 0
                && qword((sv_core::sym!("ThirdFinishWeakCell") + 0x10000)) == 0 && qword((sv_core::sym!("ArenaAttachGlobal1411") + 0x10000)) == 0,
            "unhandled ordered UI manager or legacy renderer context"
        );
        let slot = (0..2)
            .position(|slot| {
                let selected = unsafe { manager.add(0xd0 + slot * 8).cast::<usize>().read_unaligned() };
                selected == receiver.addr()
            })
            .context("ordered UI receiver is outside the original manager slots")?;

        // Keep the title's signed, wrapping endpoint arithmetic and width/
        // height selection. XMM0 is the result of the original conversion.
        let coord = |offset| unsafe { descriptor.add(offset).cast::<i32>().read_unaligned() };
        let left = coord(0xa8);
        let top = coord(0xac);
        let (width, height) = if coord(0xc8) & 0x10 != 0 {
            (coord(0xb4), coord(0xb0))
        } else {
            (coord(0xb0), coord(0xb4))
        };
        let expected = [left, top, left.wrapping_add(width), top.wrapping_add(height)];
        let bounds = unsafe { normalized.read_unaligned() };
        ensure!(
            coord(0xa0) != 0 && coord(0xa4) != 0
                && bounds.map(f32::to_bits) == expected.map(|value| (value as f32).to_bits()),
            "ordered UI viewport {bounds:?} disagrees with stock descriptor {expected:?}"
        );

        WORKER_CONTEXT.with_borrow_mut(|context| {
            let (owner, _) = context.binding.context("missing regular renderer owner")?;
            context.slot.cpu_state(owner)?;
            let frame = context.first_frame.as_mut().context("missing active regular frame")?;
            let ui = frame.regular_ui.as_mut().context("ordered UI output is unprepared")?;
            // AD5d: a job-30 scope runs before the regular begin adopts the early recording, so
            // the frame's mode, cursor and output slot are not this frame's yet; it is admitted by
            // its recording (the active early job recording) and the title epoch instead.
            let regular_frame = ui.is_job30()
                || (frame.next_frame == Some((ui.frame.epoch(), frame.output_slot))
                    && word((sv_core::sym!("OutputAdvancePresentedFrameImageOperand6") + 0x10000)) == frame.output_slot);
            ensure!(
                frame.owner == owner
                    && ui.admits(frame.mode, frame.commands.active().map(|active| active.key()))
                    && regular_frame
                    && frame.commands.active().is_some_and(|active| active.key() == ui.frame)
                    && word((sv_core::sym!("OutputAdvancePresentedFrameImageOperand5") + 0x10000)) == ui.frame.epoch()
                    && ui.output.is_some()
                    && !ui.restored,
                "ordered UI viewport is outside the original movie update scope"
            );
            let first = ui.ordered_viewports[slot].is_none();
            ui.ordered_viewports[slot] = Some(OrderedUiViewport {
                receiver: receiver.addr(),
                bounds,
            });
            if first && trace_renderer_frame(ui.frame.epoch()) {
                eprintln!(
                    "SkylineVice ordered UI root viewport {:?}: receiver {receiver:p}, bounds {bounds:?}",
                    ui.frame
                );
            }
            Ok(1)
        })
    })
    .unwrap_or(2)
}
