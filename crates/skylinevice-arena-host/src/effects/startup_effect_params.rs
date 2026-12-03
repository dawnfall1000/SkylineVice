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

/// ELF VAs of the two inline planner probes' merge points (`0637E3B8`, `0637E43F`).
const INLINE_PROBES: [(&str, usize); 2] =
    [("trailmap", 0x0637_E3B8), ("trailmapCompute", 0x0637_E43F)];

/// Miss continuation of the planner's inline registry probes for `trailmap` (0) and
/// `trailmapCompute` (1). Returns the CPU effect object or 0 (stock publishes null).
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
    effect_bridge_result("effect inline probe", || {
        serve_literal(image.addr(), name, caller)
    })
    .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::startup_effect_db::name_hash;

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
