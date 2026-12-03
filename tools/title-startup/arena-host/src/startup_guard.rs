//! Panic/refusal guard for title-facing native hooks. A refused or panicking
//! hook logs and yields `None` so the caller replays the stock path.
//! Standalone: no sibling-system imports (core-layer helper).

use anyhow::Result;
use std::panic::catch_unwind;

pub(crate) fn effect_bridge_result<T>(
    stage: &str,
    work: impl FnOnce() -> Result<T> + std::panic::UnwindSafe,
) -> Option<T> {
    match catch_unwind(work) {
        Ok(Ok(value)) => Some(value),
        Ok(Err(error)) => {
            eprintln!("SkylineVice {stage} refused: {error:#}");
            None
        }
        Err(_) => {
            eprintln!("SkylineVice {stage} panicked");
            None
        }
    }
}
