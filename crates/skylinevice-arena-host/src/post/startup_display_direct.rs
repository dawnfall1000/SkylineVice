//! Direct display images, projector bank and final output of `03FCFED0`.
//!
//! Cut rework phase 2: no hook remains on the factory. Its 26 `0386A690` calls (returns
//! `03FCFFE8..03FD177D` minus the five display-suffix roots) reach the keyed-target owner by
//! their arguments; the owner creates the native image after the stock record and publishes it
//! in the shared transient registry under the stock backing. The stock wrappers stay in their
//! engine cells and the frame-binding readers are not fenced.
//!
//! [`display_root`] is the registry lookup for native consumers: engine cell -> wrapper ->
//! backing (`wrapper+8`) -> transient texture published under that backing.

use crate::startup_output::startup_transient_transition::{TEXTURES, TransientTexture};
use anyhow::{Context, Result};
use std::sync::Arc;

const PE_SHIFT: usize = 0x10000;

pub(crate) struct DisplayRoot {
    format: u8,
    /// Lease on the native image the keyed owner published for this backing.
    #[allow(dead_code)]
    texture: TransientTexture,
}

impl DisplayRoot {
    /// Engine format byte of the stock wrapper (`wrapper+0x13`).
    pub(crate) fn engine_format(&self) -> u8 {
        self.format
    }
}

unsafe fn read<T: Copy>(base: usize, offset: usize) -> T {
    unsafe { (base as *const u8).add(offset).cast::<T>().read_unaligned() }
}

/// The native image behind the display wrapper stored at ELF global `slot`, if the shared
/// keyed owner published one for its backing. `None`: empty cell, or a stock record without a
/// native half. A GPU recorder must retain the returned Arc until submission completes.
pub(crate) fn display_root(image: *const u8, slot: usize) -> Result<Option<Arc<DisplayRoot>>> {
    let base = image.addr();
    let wrapper = unsafe { read::<usize>(base, slot + PE_SHIFT) };
    if wrapper == 0 {
        return Ok(None);
    }
    let backing = unsafe { read::<usize>(wrapper, 8) };
    if backing == 0 {
        return Ok(None);
    }
    let texture = TEXTURES
        .lock()
        .ok()
        .context("transient texture owner lock poisoned")?
        .get(&(base, backing))
        .cloned();
    Ok(texture.map(|texture| {
        Arc::new(DisplayRoot {
            format: unsafe { read::<u8>(wrapper, 0x13) },
            texture,
        })
    }))
}
