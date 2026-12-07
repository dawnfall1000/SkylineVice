pub(crate) use sv_frame::startup_regular_decoration_mode::*;
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_worker_context::WORKER_CONTEXT;
use crate::startup_title_memory::regular_frame_admitted;
use anyhow::{Context, ensure};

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
        unsafe { validate_receiver(image, receiver)? };
        let word = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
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
            let next = select_mode(frame.recording_snapshot(owner, recording),
                (word(sv_core::sym!("OutputAdvancePresentedFrameImageOperand5") + 0x10000), word(sv_core::sym!("OutputAdvancePresentedFrameImageOperand6") + 0x10000)), frame.decoration_mode, receiver, selector)?;
            // Vulkan producers record directly on this generation. Stock
            // packet/marker work remains guarded at its original producer.
            context.slot.invalidate_recorded_viewport(owner)?;
            frame.decoration_mode = Some(next);
            Ok(1)
        })
    })
    .unwrap_or(2)
}
