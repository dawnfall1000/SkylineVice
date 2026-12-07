//! Scheduler-side composition of the mounted map effect and UI publication.

use crate::startup_claim_uimap::publish_claim_uimap;
use crate::startup_map_effects::{MapEffect, map_effect};
use crate::startup_guard_log::effect_bridge_result;
use crate::sched::effect_services::full_effects;
use anyhow::ensure;

static LEGACY_EFFECT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("ArenaAttachGlobal910") + 0x10000);

/// 0 replays the mandatory original lookup, 1 continues at ELF 02F32CFE
/// with the area selectors and semantics published, and 2 diagnoses invalid
/// native input. The original effect pointer stays reserved.
///
/// # Safety
/// Only the byte-checked hook at ELF 02F32C29 supplies the mapped title image
/// with its original writable publication cells.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_claim_uimap(image: *const u8) -> u32 {
    effect_bridge_result("startup area uiMap", || {
        ensure!(!image.is_null(), "missing guarded area map image");
        if unsafe { image.add(*LEGACY_EFFECT).cast::<usize>().read_unaligned() } != 0 {
            return Ok(0);
        }
        let full = full_effects()?;
        if !full.contains_effect("uiMap") {
            return Ok(0);
        }
        let readiness = map_effect(MapEffect::UiMap)?;
        unsafe {
            publish_claim_uimap(
                image,
                readiness,
                full.effect_catalogs()[1],
                full.semantics(),
            )
        }
    })
    .unwrap_or(2)
}
