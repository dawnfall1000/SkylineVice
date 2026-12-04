//! Startup wait policy: a wait for work that is making progress (a main-thread
//! device creation, a GPU transfer fence) has no short fixed deadline, because
//! CPU load stretches it arbitrarily. Only a long watchdog remains, and every
//! expiry names the stalled phase so a real hang is distinguishable from load.
use anyhow::{Result, bail};
use std::time::{Duration, Instant};

/// Upper bound for any single startup phase on a loaded machine.
pub(crate) const STARTUP_WATCHDOG: Duration = Duration::from_secs(180);

/// Poll `done` (sleeping 1 ms between polls) until it yields `Some`, or the
/// watchdog expires with `phase` named in the error.
pub(crate) fn poll_phase<T>(
    phase: &str,
    mut done: impl FnMut() -> Result<Option<T>>,
) -> Result<T> {
    let start = Instant::now();
    loop {
        if let Some(value) = done()? {
            return Ok(value);
        }
        if start.elapsed() >= STARTUP_WATCHDOG {
            bail!(
                "startup watchdog: phase `{phase}` made no progress for {} s",
                STARTUP_WATCHDOG.as_secs()
            );
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}
