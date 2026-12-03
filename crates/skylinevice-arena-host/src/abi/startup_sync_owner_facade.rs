//! Export of the native synchronisation owner (round 21 p9). The owner lives in
//! `sv_frame::startup_sync_owner`; this file only supplies the active primary
//! recording through the reader-choke recorder registered by the frame owner.

use anyhow::Result;
use sv_frame::startup_sync_owner::{BarrierPlan, SyncRecorder, sync_site};

struct ActiveRecording {
    image: usize,
}

impl SyncRecorder for ActiveRecording {
    fn active(&mut self) -> Result<bool> {
        Ok(crate::startup_reader_chokes::with_recording(self.image, &mut |_| Ok(())).is_ok())
    }

    fn barrier(&mut self, plan: &BarrierPlan) -> Result<bool> {
        Ok(crate::startup_reader_chokes::with_recording(self.image, &mut |rec| {
            // SAFETY: the frame owner records outside rendering scopes on this
            // device with synchronization2 enabled.
            unsafe { plan.record(rec.device, rec.command) };
            Ok(())
        })
        .is_ok())
    }
}

/// Entry of every installed AGC synchronisation call site.
/// 0 replays the stock call, 1 the native arm handled it, else focused UD2.
///
/// # Safety
/// `image` is the mapped title image, `spill` the thunk's saved register frame.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_sync_site(
    image: *mut u8,
    spill: *mut u64,
    kind: u32,
    site: u32,
) -> u32 {
    let mut recorder = ActiveRecording { image: image as usize };
    unsafe { sync_site(image, spill, kind, site, &mut recorder) }
}

/// Submitter hook: the primary frame was accepted by the queue with the stamp
/// just published at E3BED00[0]. Binds the recorded label writes to it.
///
/// # Safety
/// `image` is the mapped title image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_sync_primary_submitted(image: *const u8) -> u32 {
    unsafe { sv_frame::startup_sync_owner::on_primary_submitted_from_image(image) as u32 }
}
