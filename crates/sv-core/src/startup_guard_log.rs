//! Panic/refusal guard and renderer-frame trace gate shared by every native hook owner.
//! A refused or panicking hook logs and yields `None` so the caller replays the
//! stock path. Core-layer helper: no sibling-system imports.
use anyhow::Result;
use std::panic::catch_unwind;
use std::sync::OnceLock;

/// Synchronous writer to the real stderr, installed by the stderr relay.
/// Refusals often precede a terminal guest `ud2`/`int 41`; a line queued in
/// the relay is lost when the debugger stops the process (boot r77a).
pub static DIRECT_LOG: OnceLock<fn(&str)> = OnceLock::new();

/// Log a line that may be the last one before a guest stop.
pub fn log_now(line: &str) {
    match DIRECT_LOG.get() {
        Some(write) => write(line),
        None => eprintln!("{line}"),
    }
}

pub fn trace_renderer_frame(epoch: u32) -> bool {
    // Keep the bootstrap and first regular frame as milestone diagnostics.
    static ENABLED: OnceLock<bool> = OnceLock::new();
    epoch <= 1
        || *ENABLED.get_or_init(|| std::env::var_os("SKYLINEVICE_TRACE_RENDERER_FRAMES").is_some())
}

pub fn effect_bridge(stage: &str, work: impl FnOnce() -> Result<()> + std::panic::UnwindSafe) -> bool {
    effect_bridge_result(stage, work).is_some()
}

pub fn effect_bridge_result<T>(
    stage: &str,
    work: impl FnOnce() -> Result<T> + std::panic::UnwindSafe,
) -> Option<T> {
    match catch_unwind(work) {
        Ok(Ok(value)) => Some(value),
        Ok(Err(error)) => {
            log_now(&format!("SkylineVice {stage} refused: {error:#}"));
            None
        }
        Err(_) => {
            log_now(&format!("SkylineVice {stage} panicked"));
            None
        }
    }
}
