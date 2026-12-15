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

/// CS2703 reset inputs. The vertex count alone loses both the aspect ratio
/// and whether the vertex shader generates three or six vertices per tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Grid {
    pub(super) extent: [u32; 2],
    pub(super) multiplier: u32,
}

struct Receipt<T> {
    constants: super::tile_pixel::Snapshot,
    image: usize,
    frame: FrameGeneration,
    args: Weak<T>,
    grid: Grid,
}

// Only the recording slot indexes this map. Reusing the slot replaces its
// sole receipt, even across a frame owner change.
static RECORDED: Mutex<BTreeMap<usize, Receipt<Row180Mode2Buffer>>> = Mutex::new(BTreeMap::new());

fn check<T>(
    receipts: &BTreeMap<usize, Receipt<T>>,
    image: usize,
    frame: FrameGeneration,
    args: &Arc<T>,
) -> Result<Grid> {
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
    Ok(receipt.grid)
}

fn recording(frame: FrameGeneration) -> Result<()> {
    ensure!(
        submission_state(frame) == SubmissionState::Recording,
        "tiled mask recording no longer active for {frame:?}"
    );
    Ok(())
}

/// A repeated reset also invalidates a prior dispatch in this frame, even
/// if the new dispatch is subsequently omitted for missing inputs.
pub(super) fn invalidate(frame: FrameGeneration) -> Result<()> {
    let mut receipts = RECORDED
        .lock()
        .ok()
        .context("tiled mask receipt lock poisoned")?;
    recording(frame)?;
    receipts.remove(&frame.slot());
    Ok(())
}

/// Publish only after recording both dispatches and the dependency.
pub(super) fn publish(
    image: usize,
    frame: FrameGeneration,
    args: &Arc<Row180Mode2Buffer>,
    grid: Grid,
    constants: super::tile_pixel::Snapshot,
) -> Result<()> {
    let mut receipts = RECORDED
        .lock()
        .ok()
        .context("tiled mask receipt lock poisoned")?;
    recording(frame)?;
    receipts.insert(
        frame.slot(),
        Receipt {
            constants,
            image,
            frame,
            args: Arc::downgrade(args),
            grid,
        },
    );
    Ok(())
}

pub(super) fn require(
    image: usize,
    frame: FrameGeneration,
    args: &Arc<Row180Mode2Buffer>,
) -> Result<(Grid, super::tile_pixel::Snapshot)> {
    let receipts = RECORDED
        .lock()
        .ok()
        .context("tiled mask receipt lock poisoned")?;
    recording(frame)?;
    let grid = check(&receipts, image, frame, args)?;
    Ok((grid, receipts[&frame.slot()].constants.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_recorded_owner_generation_image_and_allocation_match() -> Result<()> {
        let frame = FrameGeneration::synthetic(1, 7);
        let args = Arc::new(17);
        let grid = Grid {
            extent: [20, 12],
            multiplier: 3,
        };
        let mut receipts = BTreeMap::new();
        assert!(check(&receipts, 10, frame, &args).is_err());
        receipts.insert(
            frame.slot(),
            Receipt {
                constants: Arc::new(Ok([0; 0x218])),
                image: 10,
                frame,
                args: Arc::downgrade(&args),
                grid,
            },
        );
        assert_eq!(check(&receipts, 10, frame, &args.clone())?, grid);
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
