//! MV-08 records the mask dispatches and indirect-read barrier before MV-14
//! consumes the arguments. This receipt proves recording order only. The
//! command owner retains the allocation until GPU retirement.
use crate::startup_row180_mode2_buffers::Row180Mode2Buffer;
use anyhow::{Context, Result, ensure};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, Weak},
};
use sv_frame::{
    FrameGeneration,
    startup_frame_commands::{SubmissionState, submission_state},
};

struct Receipt<T> {
    image: usize,
    frame: FrameGeneration,
    args: Weak<T>,
}

// Only the recording slot indexes this map. Reusing the slot replaces its
// sole receipt, even across a frame owner change.
static RECORDED: Mutex<BTreeMap<usize, Receipt<Row180Mode2Buffer>>> = Mutex::new(BTreeMap::new());

fn check<T>(
    receipts: &BTreeMap<usize, Receipt<T>>,
    image: usize,
    frame: FrameGeneration,
    args: &Arc<T>,
) -> Result<()> {
    let receipt = receipts
        .get(&frame.slot())
        .with_context(|| format!("MV-14 missing tiled mask producer for {frame:?}"))?;
    ensure!(
        receipt.image == image && receipt.frame == frame,
        "MV-14 stale tiled mask producer {:#x} {:?}, expected {image:#x} {frame:?}",
        receipt.image,
        receipt.frame
    );
    // The consumer holds a strong Arc. A dead Weak cannot match a new Arc,
    // even when Vulkan has reused the same buffer handle.
    ensure!(
        receipt.args.ptr_eq(&Arc::downgrade(args)),
        "MV-14 tiled argument allocation replaced for {frame:?}"
    );
    Ok(())
}

fn recording(frame: FrameGeneration) -> Result<()> {
    ensure!(
        submission_state(frame) == SubmissionState::Recording,
        "tiled mask recording no longer active for {frame:?}"
    );
    Ok(())
}

/// Publish only after recording both dispatches and the dependency.
pub(super) fn publish(
    image: usize,
    frame: FrameGeneration,
    args: &Arc<Row180Mode2Buffer>,
) -> Result<()> {
    let mut receipts = RECORDED
        .lock()
        .ok()
        .context("tiled mask receipt lock poisoned")?;
    recording(frame)?;
    receipts.insert(
        frame.slot(),
        Receipt {
            image,
            frame,
            args: Arc::downgrade(args),
        },
    );
    Ok(())
}

pub(super) fn require(
    image: usize,
    frame: FrameGeneration,
    args: &Arc<Row180Mode2Buffer>,
) -> Result<()> {
    let receipts = RECORDED
        .lock()
        .ok()
        .context("tiled mask receipt lock poisoned")?;
    recording(frame)?;
    check(&receipts, image, frame, args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_recorded_owner_generation_image_and_allocation_match() -> Result<()> {
        let frame = FrameGeneration::synthetic(1, 7);
        let args = Arc::new(17);
        let mut receipts = BTreeMap::new();
        assert!(check(&receipts, 10, frame, &args).is_err());
        receipts.insert(
            frame.slot(),
            Receipt {
                image: 10,
                frame,
                args: Arc::downgrade(&args),
            },
        );
        check(&receipts, 10, frame, &args.clone())?;
        assert!(check(&receipts, 11, frame, &args).is_err());
        assert!(check(&receipts, 10, FrameGeneration::synthetic(2, 7), &args).is_err());
        assert!(check(&receipts, 10, FrameGeneration::synthetic(1, 8), &args).is_err());
        let replacement = Arc::new(17);
        assert!(check(&receipts, 10, frame, &replacement).is_err());
        drop(args);
        assert!(receipts[&frame.slot()].args.upgrade().is_none());
        assert!(check(&receipts, 10, frame, &replacement).is_err());
        Ok(())
    }

    #[test]
    fn aborted_or_unknown_frame_cannot_publish_or_consume() {
        assert!(recording(FrameGeneration::synthetic(u64::MAX - 17, 7)).is_err());
    }
}
