//! Arena composition for effect parameter publication and inline registry probes.

use super::startup_full_effect_mount::FullEffectCatalog;
use super::startup_row180_effect_hooks::serve_literal;
use crate::startup_archive_mount::ARCHIVE_STARTUP;
use crate::startup_guard_log::effect_bridge_result;
use anyhow::{Context, Result};
use std::sync::Arc;
use sv_effects::startup_effect_params::SemanticSource;

/// Take the registry out from under the archive lock; the build below runs without it.
pub(crate) fn semantic_source() -> Result<SemanticSource<FullEffectCatalog>> {
    let archive = ARCHIVE_STARTUP
        .lock()
        .ok()
        .context("archive owner lock poisoned")?;
    let archive = archive.as_ref().context("missing native archive bank")?;
    if let Some(full) = &archive.composition.full_effects {
        return Ok(SemanticSource::Full(Arc::clone(full)));
    }
    let init = archive
        .composition.effects
        .as_ref()
        .context("missing init FXDB seed owner")?;
    Ok(SemanticSource::Init(init.semantics.clone()))
}

/// Post-view of `semantic_source` for the shared composition services.
pub(crate) fn post_semantic_source()
-> Result<SemanticSource<crate::startup_post_services::FullEffectCatalog>> {
    Ok(match semantic_source()? {
        SemanticSource::Full(full) => {
            SemanticSource::Full(full as Arc<crate::startup_post_services::FullEffectCatalog>)
        }
        SemanticSource::Init(init) => SemanticSource::Init(init),
    })
}

/// Inline `E3F2000` probes (no call into `03948FC0`) by `which`: effect name and the ELF VA
/// of the merge-point store the installer detours. Every constant-key inline probe in the
/// ELF is enrolled (r45-l1 whole-ELF scan of RIP-relative `E3F2000`/`E3F2008` readers):
/// 0/1 the trail-map planner (`0637DDB0`); 2 `ShallowWaterSim` and 3 `WaterSimMgr` in the
/// water simulation init (`041CC950`, `041CCF..`, reached from `0650CC2D -> 041CC8A0`);
/// 4 `ShotTrajectory` (`03C63306`). Each consumer dereferences `effect+0xCF8`/`+0xC80`
/// right after the store with no null test (r43-witness AVs at `041CCA24`/`041CCA30`).
static INLINE_PROBES: std::sync::LazyLock<[(&str, usize); 5]> = std::sync::LazyLock::new(|| [
    ("trailmap", sv_core::sym!("EffectParamsProbesAnchor2")),
    ("trailmapCompute", sv_core::sym!("EffectParamsProbesAnchor3")),
    ("ShallowWaterSim", sv_core::sym!("WaterSim_StoreShallowWaterSimEffect")),
    ("WaterSimMgr", sv_core::sym!("WaterSim_StoreWaterSimMgrEffect")),
    ("ShotTrajectory", sv_core::sym!("ShotTrajectory_StoreEffect")),
]);

/// Miss continuation of the inline registry probes listed in [`INLINE_PROBES`]. Returns
/// the CPU effect object or 0 (stock publishes null).
///
/// # Safety
/// `image` is the PE base the installer passed.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_effect_params_inline_lookup(
    image: *mut u8,
    which: usize,
) -> usize {
    let Some(&(name, caller)) = INLINE_PROBES.get(which) else {
        return 0;
    };
    let object = effect_bridge_result("effect inline probe", || {
        serve_literal(image.addr(), name, caller)
    })
    .unwrap_or(0);
    if object == 0 && matches!(which, 2 | 3) {
        eprintln!(
            "SkylineVice water effect publication refused: {name} at ELF {caller:#010x}; required CPU tables unavailable"
        );
    }
    object
}

/// Direct callers of the effect-set probe `025D00E0` (key in `EDI`, same set `E3F2000` as
/// `RequireRetailRegisteredShaderEffect`) enrolled for the native miss: ELF return word,
/// stock key, effect name. Each caller dereferences `effect+0xCF8` / `+0xC80` with no null
/// test, so a stock miss is a null AV (r21-menu1: `029A0E44`, shadowSmartBlit init from row
/// 180 `064D7E29`). Not enrolled, stock null kept: `025CFBAE` texturecompression (its only
/// caller `0449DEB4` is owned by the texture-compression owner), `025D3897` Autofocus (tests
/// null), and the per-site arms that call the probe from their own thunks (`025CFFE8`
/// DepthOfField, `02993FB4` meshlet_tessellation, `0299D149` motion blur) whose return words
/// are inside the thunks.
static PROBE_CALLERS: std::sync::LazyLock<[(usize, u32, &str); 2]> = std::sync::LazyLock::new(|| [
    (sv_core::sym!("EffectParamsUnenrolledReturnSite"), 0x8db4_42bb, "shadowSmartBlit"),
    (sv_core::sym!("EffectParamsSite0299F2A3"), 0xb47b_c16e, "fallen_snow"),
]);

/// Miss continuation of `025D00E0` (thunk at `025D01A1`, FXDB completion ready). `key` is
/// the guest `EDI`, `ret` the guest return word. Returns the CPU effect object the
/// effect-registry owner serves for the enrolled caller, or 0 (stock null).
///
/// # Safety
/// `image` is the PE base the installer passed.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_effect_registry_probe_miss(
    image: *mut u8,
    key: usize,
    ret: usize,
) -> usize {
    let base = image.addr();
    let caller = ret.wrapping_sub(base.wrapping_add(0x10000));
    let Some(&(_, expected, name)) = PROBE_CALLERS.iter().find(|(elf, ..)| *elf == caller) else {
        return 0;
    };
    if key as u32 != expected {
        return 0;
    }
    effect_bridge_result("effect set probe miss", || serve_literal(base, name, caller)).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::startup_effect_db::name_hash;

    #[test]
    fn probe_callers_match_the_stock_keys() {
        for &(_, key, name) in PROBE_CALLERS.iter() {
            assert_eq!(name_hash(name.as_bytes()), key, "{name}");
        }
        unsafe {
            // Unenrolled return word and a wrong key both keep the stock null.
            assert_eq!(skylinevice_effect_registry_probe_miss(0x4000_0000 as *mut u8, 0x8db4_42bb, 0x4000_0000 + 0x10000 + sv_core::sym!("Row179PostEffectsStockReturnSite97")), 0);
            assert_eq!(skylinevice_effect_registry_probe_miss(0x4000_0000 as *mut u8, 1, 0x4000_0000 + 0x10000 + sv_core::sym!("EffectParamsUnenrolledReturnSite")), 0);
        }
    }

    #[test]
    fn inline_probe_names_match_the_stock_keys() {
        assert_eq!(name_hash(b"trailmap"), 0xa006_2d75);
        assert_eq!(name_hash(b"trailmapCompute"), 0xcf19_31ca);
        assert_eq!(name_hash(b"trailmapRender"), 0x7740_914c);
        // No mounted catalog in this process: the bridge answers 0 and stock stays null.
        unsafe {
            assert_eq!(
                skylinevice_effect_params_inline_lookup(0x4000_0000 as *mut u8, 0),
                0
            );
            assert_eq!(
                skylinevice_effect_params_inline_lookup(0x4000_0000 as *mut u8, 9),
                0
            );
        }
    }
}
