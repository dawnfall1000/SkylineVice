//! Arena composition of the CPU effect owners: supplies the mounted-FXDB readiness,
//! the row-180 effect registry and the title ABI entries that sit on top of the
//! CPU pass-table / recipe / registry owners (all of which live in effects and
//! take an [`EffectHost`]).
use crate::startup_guard_log::effect_bridge_result;
use super::{
    startup_effect_registry::{self, Source, read_name},
    startup_full_effect_mount::registry_effect_name,
    startup_indirect_lighting::selectors_are_native,
    startup_row180_intern_alt,
    startup_row180_passtables,
    startup_row180_recipe_effects::{self as recipe, EFFECT, RECIPES},
};
use crate::sched::effect_services::SchedEffectHost;
pub(crate) use crate::sched::effect_services::retain_effect;
use anyhow::Result;

/// Effect object whose `+C60` compute entries are zeroed stage shells (terrain
/// compute-stage setup walks the stage object). See
/// `startup_row180_passtables::retain_effect_stubbed_with`.
pub(crate) fn retain_effect_stubbed(image: usize, name: &'static str) -> Result<usize> {
    startup_row180_passtables::retain_effect_stubbed_with(&SchedEffectHost, image, name)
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
    /// Before the full FXDB mounts, init-FXDB effects (`im`) are named from the init
    /// owner; `publish` builds them from the init readiness. The registry caches the
    /// object by key, so the full mount does not re-serve them.
    fn canonical(&self, hash: u32) -> Result<Option<String>> {
        registry_effect_name(hash)
    }

    fn publish(&self, image: usize, name: &'static str) -> Result<usize> {
        // Effects whose compute items reach the shared dispatch `00920B80` through inlined stage
        // compares get zeroed stage shells (`startup_compute_items::STUBBED_EFFECTS`).
        if crate::startup_compute_items::stub_compute(name) {
            return retain_effect_stubbed(image, name);
        }
        retain_effect(image, name, &[])
    }
}

/// Inline-probe registry lookup for a literal name, against the mounted FXDB
/// (see `startup_effect_registry::serve_literal`).
pub(crate) fn serve_literal(image: usize, name: &str, caller_elf: usize) -> Result<usize> {
    startup_effect_registry::serve_literal(&Mounted, image, name, caller_elf)
}

/// Key-only registry lookup against the mounted FXDB (see
/// `startup_effect_registry::serve_key`): same verdicts and objects as the name paths.
pub(crate) fn serve_key(image: usize, key: u32, caller_elf: usize) -> Result<usize> {
    startup_effect_registry::serve_key(&Mounted, image, key, caller_elf)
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
    match std::panic::catch_unwind(|| recipe::retain(&SchedEffectHost, image, EFFECT, RECIPES)) {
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
