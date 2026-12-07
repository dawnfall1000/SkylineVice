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
//! What is lowered (r30-w1, `target/handoff-r30-w1.md`):
//! * `0642EE76` replays stock. The key it builds is engine CPU state and the interner entry is
//!   the shared native owner (`startup_row180_intern_alt`, which also normalises the nonzero
//!   `[0E7BB878]` declaration at key `+8`); the `+C78` entries are `repr(C)`
//!   [`PassHandle`](super::startup_row180_passtables) records whose `+8` marker satisfies the
//!   stock `[pass+8] != 0` test. This reader runs before the copy each frame, so it also
//!   prebuilds the native `computeDepthCopy` pipelines ([`startup_shadow_depth_copy::prebuild`]).
//! * The compute copy is native at its engine cuts, not at these loads:
//!   `02ADF11B` (inline arm; the installer replaces this reader's thunk with the native cut) and
//!   `0643888C` (deferred job `06438840`, before its vtable binds). See
//!   [`startup_shadow_depth_copy`]. `06438931` therefore stays a focused stop that only a
//!   bypassed native cut can reach.
//!
//! * `02ADF9FA`: admit the exact native configuration for the stock CPU bind;
//!   `02ADFAEA` then owns the 1x depth-only draw before vertex reservation.
//!   `[0BE4993E] == 0` is still required; completed row 180 normally sets mode
//!   1 (compute). The multisample mode-zero recipe remains a focused stop.

use crate::startup_output::startup_row180_passtables::{owned_effect_name, selected_pass};
use crate::startup_effect_readiness::PassStages;
use std::collections::BTreeSet;
use std::sync::Mutex;

#[path = "startup_shadow_depth_copy.rs"]
pub(crate) mod startup_shadow_depth_copy;
#[path = "startup_shadow_blit_draw.rs"]
pub(crate) mod startup_shadow_blit_draw;

const SHIFT: usize = 0x10000;
const STOCK: u32 = 0;
const STOP: u32 = 2;
/// The configuration-key reader: CPU key + shared native interner (see module docs).
static KEY_SITE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("BuildShadowSmartBlitConfigurationKey"));
static BLIT_SITE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("BindShadowSmartBlitRenderConfiguration"));
const EFFECT_NAME: &str = "shadowSmartBlit";

/// Graphics (`0642EE76`, `02ADF9FA`) technique selector byte.
static BLIT_SELECTOR_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("ShadowBlitReadersGlobal0BE49B90"));
/// Compute (`02ADF11B`, `06438931`) technique selector byte.
static COMPUTE_SELECTOR_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("ShadowBlitReadersGlobal0A918C28"));

/// ELF VA of the effect load, selector cell, role.
pub(crate) static SITES: std::sync::LazyLock<[(usize, usize, &str); 4]> = std::sync::LazyLock::new(|| [
    (sv_core::sym!("BuildShadowSmartBlitConfigurationKey"), (*BLIT_SELECTOR_CELL), "blit configuration key"),
    ((*BLIT_SITE), (*BLIT_SELECTOR_CELL), "blit configuration bind"),
    (sv_core::sym!("BindShadowSmartBlitComputeStage"), (*COMPUTE_SELECTOR_CELL), "computeDepthCopy bind"),
    (sv_core::sym!("BindDispatchShadowSmartBlitComputeStage"), (*COMPUTE_SELECTOR_CELL), "computeDepthCopy bind+dispatch"),
]);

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
                    PassStages::Unlowered(reason) => format!("unlowered ({reason})"),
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
    if site == (*KEY_SITE) {
        if let Ok(mut seen) = REPORTED.lock()
            && seen.insert(site)
        {
            eprintln!("SkylineVice shadowSmartBlit configuration key at ELF {site:#x} replays stock on the native effect {effect:#x}");
            startup_shadow_depth_copy::prebuild();
        }
        return STOCK;
    }
    if site == (*BLIT_SITE) {
        return startup_shadow_blit_draw::admit_reader(image, effect);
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
        assert_eq!(skylinevice_shadow_blit_reader(0, 0x1000, sv_core::sym!("BuildShadowSmartBlitConfigurationKey")), STOCK);
        assert_eq!(skylinevice_shadow_blit_reader(image, 0, sv_core::sym!("BuildShadowSmartBlitConfigurationKey")), STOCK);
        assert_eq!(skylinevice_shadow_blit_reader(image, 0x1000, sv_core::sym!("ShadowBlitReadersSite0642EE77")), STOCK);
        // Not an owned effect in this process: stock, without touching guest memory.
        assert_eq!(skylinevice_shadow_blit_reader(image, 0x1000, sv_core::sym!("BindShadowSmartBlitComputeStage")), STOCK);
    }

    #[test]
    fn selector_cells_are_the_disassembled_rip_targets() {
        // next-instruction + disp32 at each selector load (ELF disassembly).
        assert_eq!(sv_core::sym!("ShadowBlitReadersSite02ADF12A") + 0x07E3_9AFE, (*COMPUTE_SELECTOR_CELL));
        assert_eq!(sv_core::sym!("ShadowBlitReadersSite0643893F") + 0x044E_02E9, (*COMPUTE_SELECTOR_CELL));
        assert_eq!(sv_core::sym!("ShadowBlitReadersSite02ADF9F2") + 0x0936_A19E, (*BLIT_SELECTOR_CELL));
        assert_eq!(sv_core::sym!("ShadowBlitReadersSite0642EE89") + 0x05A1_AD07, (*BLIT_SELECTOR_CELL));
    }
}
