//! Export of the native synchronisation owner (round 21 p9). The owner lives in
//! `sv_frame::startup_sync_owner`; this file only supplies the active primary
//! recording through the reader-choke recorder registered by the frame owner.
//!
//! r22-p4: job-worker threads (no renderer binding) log their sync calls; the
//! submitting thread replays them (`flush_worker_logs_into`) and evaluates the
//! host gates (`wait_host_gates`) right before the primary is queued.

use anyhow::Result;
use ash::vk;
use std::sync::Arc;
use sv_frame::startup_acb_stream::AcbPrepared;
use sv_frame::startup_sync_owner::{BarrierPlan, SyncRecorder, sync_site};

/// A job worker never owns a primary recording: it has no renderer binding.
/// A thread whose context is mid-borrow (the frame thread inside its own
/// recording scope) is never a worker. `SKYLINEVICE_SYNC_WORKER_LOG=0`
/// restores the focused stop for off-thread calls.
fn is_job_worker() -> bool {
    if std::env::var_os("SKYLINEVICE_SYNC_WORKER_LOG").is_some_and(|v| v == "0") {
        return false;
    }
    crate::startup_worker_context::WORKER_CONTEXT
        .try_with(|context| context.try_borrow().is_ok_and(|c| c.binding.is_none()))
        .unwrap_or(false)
}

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

    fn off_thread(&mut self) -> Result<bool> {
        Ok(is_job_worker())
    }

    fn dispatch(&mut self, prepared: &mut dyn AcbPrepared) -> Result<bool> {
        Ok(crate::startup_reader_chokes::with_recording(self.image, &mut |rec| {
            // SAFETY: the frame owner records outside rendering scopes; the
            // prepared pass keeps its resources through `retain`.
            unsafe { prepared.record(rec.device, rec.command, &mut *rec.retain) }
        })
        .is_ok())
    }
}

/// Recorder over the frame's own command buffer, for the submitter that
/// already holds the recording (never re-enters the worker context).
struct FrameRecording<'a> {
    device: &'a ash::Device,
    command: vk::CommandBuffer,
    retain: &'a mut dyn FnMut(Arc<dyn Send + Sync>) -> Result<()>,
}

impl SyncRecorder for FrameRecording<'_> {
    fn active(&mut self) -> Result<bool> {
        Ok(true)
    }

    fn barrier(&mut self, plan: &BarrierPlan) -> Result<bool> {
        // SAFETY: the submitter records outside rendering scopes on this device
        // with synchronization2 enabled (same contract as the primary path).
        unsafe { plan.record(self.device, self.command) };
        Ok(true)
    }

    fn dispatch(&mut self, prepared: &mut dyn AcbPrepared) -> Result<bool> {
        // SAFETY: same contract as the barrier path; `retain` is the frame's
        // own retention list (released with the submission fence).
        unsafe { prepared.record(self.device, self.command, &mut *self.retain) }?;
        Ok(true)
    }
}

/// Submitter hook, before the primary is queued: replay job-worker sync logs
/// into the frame recording and evaluate the host gates of its waits.
/// Returns the number of replayed operations.
///
/// # Safety
/// `image` is the mapped title image; `command` is recording on `device`,
/// outside a rendering scope.
pub(crate) unsafe fn prepare_primary_submit(
    image: *const u8,
    device: &ash::Device,
    command: vk::CommandBuffer,
    retain: &mut dyn FnMut(Arc<dyn Send + Sync>) -> Result<()>,
) -> Result<usize> {
    let replayed = sv_frame::startup_sync_owner::flush_worker_logs(&mut FrameRecording {
        device,
        command,
        retain,
    })?;
    unsafe { sv_frame::startup_sync_owner::wait_host_gates(image) }?;
    Ok(replayed)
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
