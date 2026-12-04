//! Arena composition for effect parameter publication and inline registry probes.

use super::startup_full_effect_mount::FullEffectCatalog;
use super::startup_row180_effect_hooks::serve_literal;
use crate::startup_archive_mount::ARCHIVE_STARTUP;
use crate::startup_guard_log::effect_bridge_result;
use anyhow::{Context, Result};
use std::sync::Arc;
use sv_effects::startup_effect_params::{SemanticSource, build};
pub(crate) use sv_effects::startup_effect_params::{ParameterLayout, SharedTable, layout, pass_block};

/// Take the registry out from under the archive lock; the build below runs without it.
fn semantic_source() -> Result<SemanticSource<FullEffectCatalog>> {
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

/// Build the layout for a retained effect. A refusal leaves `effect+0` null (the previous
/// behaviour) and is reported; it never blocks the effect from being served.
pub(crate) fn publish(
    name: &str,
    decl: &[u8],
    passes: &[u8],
    pass_count: u16,
    side_flag: u8,
    after_lists: u32,
) -> Option<ParameterLayout> {
    let source = match semantic_source() {
        Ok(source) => source,
        Err(error) => {
            eprintln!("SkylineVice effect params '{name}': no semantic registry: {error:#}");
            return None;
        }
    };
    match build(
        decl,
        passes,
        pass_count,
        side_flag,
        after_lists,
        &|class, hash| source.id(class, hash),
    ) {
        Ok(layout) => Some(layout),
        Err(error) => {
            eprintln!(
                "SkylineVice effect params '{name}': layout refused, effect+0 stays null: {error:#}"
            );
            None
        }
    }
}

/// Inline `E3F2000` probes (no call into `03948FC0`) by `which`: effect name and the ELF VA
/// of the merge-point store the installer detours. Every constant-key inline probe in the
/// ELF is enrolled (r45-l1 whole-ELF scan of RIP-relative `E3F2000`/`E3F2008` readers):
/// 0/1 the trail-map planner (`0637DDB0`); 2 `ShallowWaterSim` and 3 `WaterSimMgr` in the
/// water simulation init (`041CC950`, `041CCF..`, reached from `0650CC2D -> 041CC8A0`);
/// 4 `ShotTrajectory` (`03C63306`). Each consumer dereferences `effect+0xCF8`/`+0xC80`
/// right after the store with no null test (r43-witness AVs at `041CCA24`/`041CCA30`).
const INLINE_PROBES: [(&str, usize); 5] = [
    ("trailmap", 0x0637_E3B8),
    ("trailmapCompute", 0x0637_E43F),
    ("ShallowWaterSim", 0x041C_CA1B),
    ("WaterSimMgr", 0x041C_D0C9),
    ("ShotTrajectory", 0x03C6_338A),
];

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
const PROBE_CALLERS: [(usize, u32, &str); 2] = [
    (0x029A_0E27, 0x8db4_42bb, "shadowSmartBlit"),
    (0x0299_F2A3, 0xb47b_c16e, "fallen_snow"),
];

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
        for (_, key, name) in PROBE_CALLERS {
            assert_eq!(name_hash(name.as_bytes()), key, "{name}");
        }
        unsafe {
            // Unenrolled return word and a wrong key both keep the stock null.
            assert_eq!(skylinevice_effect_registry_probe_miss(0x4000_0000 as *mut u8, 0x8db4_42bb, 0x4000_0000 + 0x10000 + 0x0299_D14E), 0);
            assert_eq!(skylinevice_effect_registry_probe_miss(0x4000_0000 as *mut u8, 1, 0x4000_0000 + 0x10000 + 0x029A_0E27), 0);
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
