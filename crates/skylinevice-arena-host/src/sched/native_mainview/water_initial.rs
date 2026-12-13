//! First-init clears recorded on the same primary as the water pass.
//! These receipts prove provenance only. Consumers still check the latest
//! whole-image state and order their reads after the transfer.
use crate::startup_reader_chokes::Recording;
use anyhow::{Context, Result, ensure};
use ash::vk::{self, Handle};
use std::sync::{Arc, Mutex, Weak};
use sv_frame::FrameGeneration;

struct Batch {
    key: FrameGeneration,
    command: vk::CommandBuffer,
    images: Vec<(usize, u64)>,
}

static BATCHES: Mutex<Vec<Weak<Batch>>> = Mutex::new(Vec::new());

/// Call after drain_pending_first_init with its initialised image keys.
pub(crate) fn retain(rec: &mut Recording<'_>, keys: &[(usize, u64)]) -> Result<()> {
    let Some(key) = rec.key else { return Ok(()) };
    if keys.is_empty() {
        return Ok(());
    }
    ensure!(
        rec.command != vk::CommandBuffer::null() && rec.frame == key.generation(),
        "invalid first-init recording identity"
    );
    let batch = Arc::new(Batch {
        key,
        command: rec.command,
        images: keys.to_vec(),
    });
    // The recording owns the only strong reference. Never call the frame
    // owner under the index lock or publish a failed retention.
    let weak = Arc::downgrade(&batch);
    (rec.retain)(batch)?;
    let mut batches = BATCHES
        .lock()
        .ok()
        .context("water first-init index poisoned")?;
    batches.retain(|entry| entry.strong_count() != 0);
    batches.push(weak);
    Ok(())
}

fn lookup(
    batches: &mut Vec<Weak<Batch>>,
    key: Option<FrameGeneration>,
    frame: u64,
    command: vk::CommandBuffer,
    image: usize,
    handle: vk::Image,
) -> bool {
    let mut found = false;
    batches.retain(|entry| {
        let Some(batch) = entry.upgrade() else {
            return false;
        };
        if Some(batch.key) == key
            && batch.key.generation() == frame
            && batch.command == command
            && image != 0
            && handle != vk::Image::null()
            && batch.images.contains(&(image, handle.as_raw()))
        {
            found = true;
        }
        true
    });
    found
}

pub(super) fn contains(rec: &Recording<'_>, image: usize, handle: vk::Image) -> Result<bool> {
    let mut batches = BATCHES
        .lock()
        .ok()
        .context("water first-init index poisoned")?;
    Ok(lookup(
        &mut batches,
        rec.key,
        rec.frame,
        rec.command,
        image,
        handle,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_recording_and_image_pair_only_until_fence() {
        let key = FrameGeneration::synthetic(1, 7);
        let command = vk::CommandBuffer::from_raw(2);
        let batch = Arc::new(Batch {
            key,
            command,
            images: vec![(3, 4), (5, 6)],
        });
        let mut batches = vec![Arc::downgrade(&batch)];
        let a = vk::Image::from_raw(4);
        let b = vk::Image::from_raw(6);
        assert!(lookup(&mut batches, Some(key), 7, command, 3, a));
        assert!(lookup(&mut batches, Some(key), 7, command, 5, b));
        for stale in [
            None,
            Some(FrameGeneration::synthetic(2, 7)),
            Some(FrameGeneration::synthetic(1, 8)),
        ] {
            assert!(!lookup(&mut batches, stale, 7, command, 3, a));
        }
        assert!(!lookup(&mut batches, Some(key), 8, command, 3, a));
        assert!(!lookup(
            &mut batches,
            Some(key),
            7,
            vk::CommandBuffer::from_raw(9),
            3,
            a
        ));
        assert!(!lookup(&mut batches, Some(key), 7, command, 5, a));
        assert!(!lookup(&mut batches, Some(key), 7, command, 3, b));
        drop(batch);
        assert!(!lookup(&mut batches, Some(key), 7, command, 3, a));
        assert!(batches.is_empty());
    }
}
