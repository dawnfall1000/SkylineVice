//! Draw-time readers of the served `shadowSmartBlit` effect (ELF VAs; PE RVA = VA + 0x10000).
//! Evidence and limits: `target/handoff-r23-p1.md`.
//!
//! `029A0DF0` publishes the CPU effect object at `0BE49930` (r21-stop owner). Four frame-time
//! readers load it and select a pass through the object's `+C68` technique words:
//!
//! | Site | Reads | Selector cell | Role |
//! |---|---|---|---|
//! | `0642EE76` | `+C68`, `+C78` | `0BE49B90` | builds the 32-byte render-configuration key and interns it (`025263C0`) into `0BE4CAD0` |
//! | `02ADF9FA` | `+C68`, `+C70` | `0BE49B90` | binds that configuration through `0197A7F0` for the blit draw |
//! | `02ADF11B` | `+C60`, `+C68`, `+C70` | `0A918C28` | compute pass: row byte 5 selects a `+C60` stage, bound on the renderer context |
//! | `06438931` | `+C60`, `+C68`, `+C70` | `0A918C28` | same compute pass through the context vtable (`+0x68` bind, `+0x168` dispatch) |
//!
//! What is lowered:
//! * `0642EE76` is served by the pass-table owner itself. Its pass handles are `repr(C)`
//!   [`PassHandle`](super::startup_row180_passtables) records whose `+8` marker satisfies the
//!   stock `[pass+8] != 0` test, so the stock interner call runs and the interner owner answers
//!   with a native configuration. This also serves every other reader with that test
//!   (`02524DCD` and the sibling interner callers); no per-site arm exists.
//!
//! What is not lowered (first unimplemented operation, a focused STOP behind a verified gate):
//! * The compute bind/dispatch (`02ADF11B`, `06438931`) and the graphics blit bind (`02ADF9FA`)
//!   need the shadow depth source/destination resources and the lowered `computeDepthCopy` and
//!   blit programs. The stock readers would dereference the native stage record at `+0xD0..F3`
//!   (stage diff at `02ADF19C..02ADF27C`) or write console state, so they must not run on an
//!   owned object. [`skylinevice_shadow_blit_reader`] answers 0 for every foreign effect (stock
//!   replays unchanged) and 2 for the owned `shadowSmartBlit` after resolving which FXDB pass
//!   the selector names, so the stop reports the exact stage the next cut must lower.

use crate::startup_output::startup_row180_passtables::{owned_effect_name, selected_pass};
use crate::startup_effect_readiness::PassStages;
use std::collections::BTreeSet;
use std::sync::Mutex;

const SHIFT: usize = 0x10000;
const STOCK: u32 = 0;
const STOP: u32 = 2;
const EFFECT_NAME: &str = "shadowSmartBlit";

/// Graphics (`0642EE76`, `02ADF9FA`) technique selector byte.
const BLIT_SELECTOR_CELL: usize = 0x0BE4_9B90;
/// Compute (`02ADF11B`, `06438931`) technique selector byte.
const COMPUTE_SELECTOR_CELL: usize = 0x0A91_8C28;

/// ELF VA of the effect load, selector cell, role.
pub(crate) const SITES: [(usize, usize, &str); 4] = [
    (0x0642_EE76, BLIT_SELECTOR_CELL, "blit configuration key"),
    (0x02AD_F9FA, BLIT_SELECTOR_CELL, "blit configuration bind"),
    (0x02AD_F11B, COMPUTE_SELECTOR_CELL, "computeDepthCopy bind"),
    (0x0643_8931, COMPUTE_SELECTOR_CELL, "computeDepthCopy bind+dispatch"),
];

static REPORTED: Mutex<BTreeSet<usize>> = Mutex::new(BTreeSet::new());

fn describe(image: usize, effect: usize, selector: usize) -> String {
    match selected_pass(image, effect, selector, 0) {
        Some((ready, effect_ordinal, pass)) => {
            let desc = ready
                .effects()
                .iter()
                .find(|e| e.ordinal == effect_ordinal)
                .and_then(|e| e.pass(selector, 0))
                .map(|p| match &p.stages {
                    PassStages::Compute(id) => format!("compute stage {}", id.ordinal),
                    PassStages::Graphics { vertex, fragment, .. } => format!(
                        "graphics VS {} PS {}",
                        vertex.ordinal,
                        fragment.map_or_else(|| "none".to_owned(), |f| f.ordinal.to_string())
                    ),
                })
                .unwrap_or_else(|| "unresolved".to_owned());
            format!("selector {selector} variation 0 = pass {pass}, {desc}")
        }
        None => format!("selector {selector:#x} resolves to no pass (variation 0)"),
    }
}

/// Gate at the four effect loads. `effect` is the value just loaded from `0BE49930` (the guest
/// register); `site` is the ELF VA. 0 = stock (null, foreign or other effect), 2 = focused stop.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_shadow_blit_reader(image: usize, effect: usize, site: usize) -> u32 {
    if image == 0 || effect == 0 {
        return STOCK;
    }
    let Some(&(_, cell, role)) = SITES.iter().find(|(elf, ..)| *elf == site) else {
        return STOCK;
    };
    if owned_effect_name(image, effect) != Some(EFFECT_NAME) {
        return STOCK;
    }
    // One guest byte from the mapped image (the stock reader loads it a few instructions later).
    let selector = usize::from(unsafe { std::ptr::read_volatile((image + SHIFT + cell) as *const u8) });
    if let Ok(mut seen) = REPORTED.lock()
        && seen.insert(site)
    {
        eprintln!(
            "SkylineVice shadowSmartBlit reader at ELF {site:#x} ({role}) reached the native effect {effect:#x}: {} (unported native recorder)",
            describe(image, effect, selector)
        );
    }
    STOP
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn foreign_null_and_unknown_sites_replay_stock() {
        let image = 0x4000_0000;
        assert_eq!(skylinevice_shadow_blit_reader(0, 0x1000, 0x0642_EE76), STOCK);
        assert_eq!(skylinevice_shadow_blit_reader(image, 0, 0x0642_EE76), STOCK);
        assert_eq!(skylinevice_shadow_blit_reader(image, 0x1000, 0x0642_EE77), STOCK);
        // Not an owned effect in this process: stock, without touching guest memory.
        assert_eq!(skylinevice_shadow_blit_reader(image, 0x1000, 0x02AD_F11B), STOCK);
    }

    #[test]
    fn selector_cells_are_the_disassembled_rip_targets() {
        // next-instruction + disp32 at each selector load (ELF disassembly).
        assert_eq!(0x02AD_F12A + 0x07E3_9AFE, COMPUTE_SELECTOR_CELL);
        assert_eq!(0x0643_893F + 0x044E_02E9, COMPUTE_SELECTOR_CELL);
        assert_eq!(0x02AD_F9F2 + 0x0936_A19E, BLIT_SELECTOR_CELL);
        assert_eq!(0x0642_EE89 + 0x05A1_AD07, BLIT_SELECTOR_CELL);
    }
}
