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

/// Record an engine state that is let through to stock code (AGENTS.md "Let the game's code
/// run"). The first sighting of each distinct `key` at a `site` is logged, later ones are not;
/// at most 64 distinct keys per site are logged. Never refuses and never blocks the caller.
pub fn observe_once(site: &'static str, key: u64, describe: impl FnOnce() -> String) {
    use std::collections::HashMap;
    use std::sync::Mutex;
    static SEEN: Mutex<Option<HashMap<&'static str, Vec<u64>>>> = Mutex::new(None);
    let Ok(mut seen) = SEEN.try_lock() else { return };
    let keys = seen.get_or_insert_with(HashMap::new).entry(site).or_default();
    if keys.contains(&key) || keys.len() >= 64 {
        return;
    }
    keys.push(key);
    drop(seen);
    log_now(&format!("SkylineVice observed {site}: {}", describe()));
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
