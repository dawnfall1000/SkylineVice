//! Arena composition of the CPU effect owners: supplies the mounted-FXDB readiness,
//! the row-180 effect registry and the title ABI entries that sit on top of the
//! CPU pass-table / recipe / registry owners (all of which live in effects and
//! take an [`EffectHost`]).
use crate::startup_guard_log::effect_bridge_result;
use super::{
    startup_effect_registry::{self, Source, read_name},
    startup_full_effect_mount::{effect_readiness, full_effects},
    startup_indirect_lighting::selectors_are_native,
    startup_row180_intern_alt,
    startup_row180_passtables::{self, Slots},
    startup_row180_recipe_effects::{self as recipe, EFFECT, RECIPES},
};
use crate::startup_effect_host::EffectHost;
use crate::startup_effect_readiness::EffectReadiness;
use anyhow::{Context, Result};
use std::sync::Arc;

pub(crate) struct ArenaEffectHost;

impl EffectHost for ArenaEffectHost {
    fn readiness(&self, name: &str) -> Result<Arc<EffectReadiness>> {
        effect_readiness(name)
    }

    fn full_readiness(&self, name: &str) -> Result<Arc<EffectReadiness>> {
        full_effects()?.prepare_effect(name)
    }

    fn register_effect(
        &self,
        image: usize,
        address: usize,
        ready: Arc<EffectReadiness>,
        name: &'static str,
    ) -> Result<()> {
        startup_row180_intern_alt::register_effect(image, address, ready, name)
    }
}

pub(crate) fn retain_effect(
    image: usize,
    name: &'static str,
    required: &[(u32, usize)],
) -> Result<usize> {
    retain_effect_slots(image, name, required, &[])
}

/// See `startup_row180_passtables::retain_effect_slots_with`.
pub(crate) fn retain_effect_slots(
    image: usize,
    name: &'static str,
    required: &[(u32, usize)],
    slots: Slots<'_>,
) -> Result<usize> {
    startup_row180_passtables::retain_effect_slots_with(&ArenaEffectHost, image, name, required, slots)
}

/// Effect object whose `+C60` compute entries are zeroed stage shells (terrain
/// compute-stage setup walks the stage object). See
/// `startup_row180_passtables::retain_effect_stubbed_with`.
pub(crate) fn retain_effect_stubbed(image: usize, name: &'static str) -> Result<usize> {
    startup_row180_passtables::retain_effect_stubbed_with(&ArenaEffectHost, image, name)
}

/// Copy the first published key for a known record without dereferencing any
/// guest pointer. Consumers must select the actual pass row independently.
pub(crate) fn configuration_inputs(image: usize, address: usize) -> Option<[u8; 32]> {
    if let Some(raw) = startup_row180_intern_alt::configuration_inputs(image, address) {
        return Some(raw);
    }
    startup_row180_passtables::owned_configuration_inputs(image, address)
}

struct Mounted;

impl Source for Mounted {
    fn canonical(&self, hash: u32) -> Result<Option<String>> {
        let full = full_effects()?;
        for catalog in full.effect_catalogs() {
            if let Some((_, effect)) = catalog.effect_by_hash(hash) {
                let raw = &catalog.bytes()[effect.name.clone()];
                return Ok(Some(
                    std::str::from_utf8(raw)
                        .context("non-UTF-8 FXDB effect name")?
                        .to_owned(),
                ));
            }
        }
        Ok(None)
    }

    fn publish(&self, image: usize, name: &'static str) -> Result<usize> {
        retain_effect(image, name, &[])
    }
}

/// Inline-probe registry lookup for a literal name, against the mounted FXDB
/// (see `startup_effect_registry::serve_literal`).
pub(crate) fn serve_literal(image: usize, name: &str, caller_elf: usize) -> Result<usize> {
    startup_effect_registry::serve_literal(&Mounted, image, name, caller_elf)
}

/// Miss-branch entry (SysV): `image` = PE base, `name` = guest `RDI`, `flags` =
/// guest `RSI`, `hash` = guest `EBX` (the stock key), `ret` = the guest return
/// word of `RequireRetailRegisteredShaderEffect` (`[RBP+8]`). Returns the CPU
/// effect object or 0 to run the original assertion.
///
/// # Safety
/// `name` must be null or a guest string.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_effect_registry_lookup(
    image: *mut u8,
    name: *const u8,
    flags: usize,
    hash: usize,
    ret: usize,
) -> usize {
    let raw = unsafe { read_name(name) };
    effect_bridge_result("effect registry miss", || {
        startup_effect_registry::serve(&Mounted, image.addr(), &raw, flags, hash as u32, ret)
    })
    .unwrap_or(0)
}


fn try_sr(image: usize, failure: usize) -> usize {
    match std::panic::catch_unwind(|| recipe::retain(&ArenaEffectHost, image, EFFECT, RECIPES)) {
        Ok(Ok(addr)) => addr,
        Ok(Err(err)) => {
            eprintln!("SkylineVice row 180 recipe effect {EFFECT}: {err:#}");
            failure
        }
        Err(_) => failure,
    }
}

/// Shared declaration ABI (admission in `startup_row180_recipe_effects`).
///
/// # Safety
/// `name` is dereferenced only after the recipe owner admits its address.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_recipe_effect_declare(
    image: usize,
    name: *const u8,
    flags: usize,
    ret: usize,
) -> usize {
    if !unsafe { recipe::admit_declare(image, name, flags, ret) } {
        return 0;
    }
    try_sr(image, 0)
}

/// The existing indirect-lighting arm has already resolved BOTH declarations
/// and deliberately skipped their stores. Only borrow the object for these
/// checked startup loads; never populate the skipped guest global here.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row180_recipe_effect_load(image: usize) -> usize {
    if image == 0 || !selectors_are_native(2) {
        return 0;
    }
    try_sr(image, 1)
}

// Reuse the recipe owner's exact caller/literal/selector admission. If table
// promotion fails, return its existing guarded object/result, not stock with
// an already-native selection. The new object is distinct from its guard set.
fn upgrade_sr(image: usize, old: usize) -> usize {
    if old <= 1 {
        return old;
    }
    match std::panic::catch_unwind(|| retain_effect(image, "sr_denoising", &[(0xc849_fe51, 8)])) {
        Ok(Ok(new)) => new,
        Ok(Err(err)) => {
            eprintln!("SkylineVice row 180 pass tables sr_denoising: {err:#}");
            old
        }
        Err(_) => old,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_passtables_declare(
    image: usize,
    name: *const u8,
    flags: usize,
    ret: usize,
) -> usize {
    upgrade_sr(image, unsafe {
        skylinevice_row180_recipe_effect_declare(image, name, flags, ret)
    })
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row180_passtables_load(image: usize) -> usize {
    upgrade_sr(image, skylinevice_row180_recipe_effect_load(image))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_effect_db::name_hash;

    const IMAGE: usize = 0x4000_0000;
    const RET: usize = IMAGE + 0x10000 + 0x0252_F38E;

    #[test]
    fn bridge_rejects_bad_guest_inputs() {
        startup_effect_registry::clear();
        unsafe {
            assert_eq!(
                skylinevice_effect_registry_lookup(IMAGE as *mut u8, std::ptr::null(), 0, 1, RET),
                0
            );
            // Not mounted in this process: the bridge answers 0 (stock).
            assert_eq!(
                skylinevice_effect_registry_lookup(
                    IMAGE as *mut u8,
                    b"weathering\0".as_ptr(),
                    0,
                    name_hash(b"weathering") as usize,
                    RET
                ),
                0
            );
        }
        startup_effect_registry::clear();
    }
}
