//! Upstream observations needed before frame command bookkeeping.

use anyhow::{Context, Result};
use std::sync::OnceLock;

pub(crate) struct FrameWork {
    pub(crate) decoration_owner: fn() -> usize,
}

static WORK: OnceLock<FrameWork> = OnceLock::new();

/// The arena installs these process-lifetime functions during startup.
/// No device handle or generation is stored here.
pub(crate) fn register(work: FrameWork) {
    WORK.get_or_init(|| work);
}

/// Copy the function pointer before invoking it. Call only before taking a
/// worker frame borrow or output lock.
pub(crate) fn decoration_owner() -> Result<usize> {
    let read = WORK
        .get()
        .context("missing startup frame work")?
        .decoration_owner;
    Ok(read())
}
