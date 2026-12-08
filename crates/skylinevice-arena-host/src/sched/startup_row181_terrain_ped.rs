//! Phase 2 (cut rework): the world-feature resources run stock.
//!
//! Row 181 terrain/PED (02996140, 05B98F70, 0643D700, 0643D8A0), the depth-pyramid
//! companion (01BC7A80) and the particle state banks (025D47A0) call the shared
//! primitives unmodified: the shared owners create the native half, keyed by the
//! engine record, and stock stores the record in its engine cell. Retirement is the
//! stock release through the owners' retire hooks.
//!
//! What remains here is the one predicate the class-4 readers keep: a stock reader
//! whose function goes on to a console call (AGC/AgcDriver import or the thread render
//! context at `fs:[0]-0x28`) still refuses when the record it loaded has a native half,
//! so the record never reaches the console path. A record the shared owners left stock
//! (arguments not served) passes: that is the stock contract. These readers are the
//! phase-3 list (`target/wk-p2-world/handoff.md`).
use crate::startup_guard_log::observe_once;
use crate::startup_reader_chokes as chokes;
use crate::{startup_prim_rawview as rawview, startup_prim_texfamily as texfamily};

/// Whether a shared registry owns a native half for this engine record. Lookups are
/// by record identity; console descriptor words are never interpreted.
pub(crate) fn native_record(image: usize, record: usize) -> anyhow::Result<bool> {
    if record == 0 {
        return Ok(false);
    }
    Ok(rawview::resolve_root(image, record)?.is_some()
        || texfamily::resolve_backing(image, record).is_some()
        || chokes::resolve_binding(image, record)?.is_some())
}

/// Class-4 reader fence. `record` is the value the stock instruction loads (or the
/// word at the cell a stock `lea` addresses); `site` is the reader's ELF VA, for the
/// log only. 0 = stock continues, 1 = refuse (named log line, then the thunk's UD2).
///
/// # Safety
/// Only the byte-checked reader thunks call this, with the mapped title image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_world_record_native(image: usize, record: usize, site: u32) -> u32 {
    // A failed lookup is not a refusal: stock continues and the case is logged once.
    let native = match std::panic::catch_unwind(|| native_record(image, record)) {
        Ok(Ok(native)) => native,
        Ok(Err(error)) => {
            observe_once("world reader lookup failed", u64::from(site), || {
                format!("ELF {site:08X} record {record:#x}: {error:#}; stock continues")
            });
            false
        }
        Err(_) => false,
    };
    if native {
        observe_once("world reader refused", u64::from(site), || {
            format!(
                "ELF {site:08X} loaded record {record:#x} with a native half; the stock reader goes on \
                 to a console call (phase 3), refusing"
            )
        });
    }
    u32::from(native)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn null_record_is_never_native() {
        assert!(!native_record(0x1000_0000, 0).unwrap());
        assert_eq!(unsafe { skylinevice_world_record_native(0x1000_0000, 0, 0x0091_F8E7) }, 0);
    }
}
