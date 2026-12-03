//! CPU publications in the mode-two map startup initializer.

use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_effect_semantics::SemanticId;
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_output::startup_full_effect_mount::FullEffectCatalog;
use crate::startup_output::startup_full_effect_mount::full_effects;
use anyhow::{Context, Result, ensure};
use std::sync::{Arc, Mutex};

const FULL_READY: usize = 0x0e40_2031;
const MAP_MODE_BLOCKED: usize = 0x0af1_9d30;

const EFFECTS: [(&str, u32, usize, u32); 3] = [
    ("uiMap", 0x623c_963e, 0x0af1_9b58, 0),
    ("minimap", 0x3d88_f3f5, 0x0af1_9b60, 3),
    ("minimap_interior", 0xefee_b6ce, 0x0af1_9b68, 4),
];

#[derive(Clone, Copy)]
#[allow(dead_code)] // The later map recipe producer consumes these owners.
pub(crate) enum MapEffect {
    UiMap,
    Minimap,
    MinimapInterior,
}

struct MapEffects {
    image: usize,
    catalog: Arc<FullEffectCatalog>,
    effects: [Arc<EffectReadiness>; EFFECTS.len()],
    semantics: [u16; SEMANTICS.len()],
    selectors: [u8; SELECTORS.len()],
}

static MAP_EFFECTS: Mutex<Option<MapEffects>> = Mutex::new(None);

/// Retain the mounted stage and pass generation for a later map recipe.
#[allow(dead_code)] // Kept until the separately guarded recipe producer is wired.
pub(crate) fn map_effect(which: MapEffect) -> Result<Arc<EffectReadiness>> {
    let owner = MAP_EFFECTS
        .lock()
        .ok()
        .context("map effect lock poisoned")?;
    let owner = owner.as_ref().context("map effects are not registered")?;
    Ok(Arc::clone(&owner.effects[which as usize]))
}

/// Return 1 with all native effects and stock scalar fields published, 2
/// for a native failure, or 0/3/4 to repeat the respective missing lookup
/// through the original diagnostic. The original effect pointer cells
/// are reserved for the console objects.
///
/// # Safety
/// Only the opcode-checked mode-two path at ELF 0x0363C607 can call this.
/// The mapped image must contain the original publication fields.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_map_effects(image: *mut u8) -> u32 {
    effect_bridge_result("startup map effects", || {
        ensure!(!image.is_null(), "missing guarded map image");
        ensure!(
            unsafe { image.add(FULL_READY).read() == 1 && image.add(MAP_MODE_BLOCKED).read() == 0 },
            "map effect startup guard changed"
        );
        ensure!(
            EFFECTS.iter().all(|&(_, _, rva, _)| unsafe {
                image.add(rva).cast::<usize>().read_unaligned() == 0
            }),
            "map effect slots already have console owners"
        );
        let full = full_effects()?;
        let mut slot = MAP_EFFECTS.lock().ok().context("map effect lock poisoned")?;
        if let Some(owner) = &*slot {
            ensure!(
                owner.image == image.addr() && Arc::ptr_eq(&owner.catalog, &full),
                "map effect generation changed"
            );
        } else {
            let mut effects = Vec::with_capacity(EFFECTS.len());
            for (name, hash, _, miss) in EFFECTS {
                if !full.contains_effect(name) {
                    return Ok(miss);
                }
                let ready = full.prepare_effect(name)?;
                let entry = ready.effect(name).context("missing linked map effect")?;
                ensure!(
                    std::ptr::eq(ready.catalog(), full.effect_catalogs()[1])
                        && name_hash(&ready.catalog().bytes()[entry.name.clone()]) == hash,
                    "mounted map effect '{name}' changed"
                );
                effects.push(ready);
            }
            let effects: [Arc<EffectReadiness>; EFFECTS.len()] = effects
                .try_into()
                .ok()
                .context("incomplete map effect batch")?;
            let ui_map = &effects[MapEffect::UiMap as usize];
            let entry = ui_map.effect("uiMap").context("missing linked uiMap")?;
            let bytes = ui_map.catalog().bytes();
            let semantics = SEMANTICS.map(|(class, hash, _)| {
                full.semantics().lookup(class, hash).map_or(0, SemanticId::value)
            });
            let selectors = SELECTORS.map(|(hash, _)| {
                entry.techniques.iter().find_map(|technique| {
                    (name_hash(&bytes[technique.name.clone()]) == hash)
                        .then_some(technique.ordinal as u8)
                }).unwrap_or(0xff)
            });
            eprintln!(
                "SkylineVice retained mounted map effect ordinals {:?}, semantics {semantics:04x?}, selectors {selectors:?}",
                std::array::from_fn::<_, { EFFECTS.len() }, _>(|index| {
                    effects[index].effect(EFFECTS[index].0).map(|effect| effect.ordinal)
                })
            );
            *slot = Some(MapEffects { image: image.addr(), catalog: full, effects, semantics, selectors });
        }
        let owner = slot.as_ref().context("missing retained map effects")?;
        // The default path stores ID zero for a missing semantic and byte
        // FF for a missing technique. Keep their retail order, including
        // the repeated hashes and nonmonotone destinations.
        for ((_, _, rva), value) in SEMANTICS.into_iter().zip(owner.semantics) {
            unsafe { image.add(rva).cast::<u16>().write_unaligned(value) };
        }
        for ((_, rva), value) in SELECTORS.into_iter().zip(owner.selectors) {
            unsafe { image.add(rva).write(value) };
        }
        Ok(1)
    })
    .unwrap_or(2)
}

// Original calls at 0363C644..0363C843. All destinations are PE RVAs.
const SEMANTICS: [(u8, u32, usize); 26] = [
    (0, 0x2124_69a4, 0x0af1_9b7a),
    (0, 0xaf21_4da2, 0x0af1_9b7c),
    (0, 0x0201_8997, 0x0af1_9b7e),
    (0, 0xe39b_9aee, 0x0af1_9b80),
    (0, 0x1997_c2b9, 0x0af1_9b82),
    (0, 0x2875_c361, 0x0af1_9b84),
    (0, 0xa6cf_fbc9, 0x0af1_9b86),
    (0, 0x14c9_9f32, 0x0af1_9b88),
    (0, 0x533f_d1cc, 0x0af1_9b8a),
    (0, 0x5ccb_5cf2, 0x0af1_9b8c),
    (0, 0x8d13_681c, 0x0af1_9b8e),
    (1, 0x01af_d879, 0x0af1_9b96),
    (0, 0x0201_8997, 0x0af1_9b90),
    (0, 0x2875_c361, 0x0af1_9b92),
    (0, 0xe89e_8dad, 0x0af1_9b94),
    (3, 0x57bc_6968, 0x0af1_9b98),
    (3, 0xa951_60a6, 0x0af1_9b9a),
    (3, 0xb240_19b1, 0x0af1_9b9c),
    (3, 0xf750_8d7a, 0x0af1_9b9e),
    (3, 0x7b07_807a, 0x0af1_9ba0),
    (3, 0x51ce_eb7f, 0x0af1_9ba2),
    (3, 0xda94_ebdc, 0x0af1_9ba4),
    (3, 0x7925_3b68, 0x0af1_9ba6),
    (3, 0x2350_8dca, 0x0af1_9ba8),
    (3, 0xaf83_4cc4, 0x0af1_9baa),
    (3, 0xbf43_a27f, 0x0af1_9bac),
];

// Ordered scans over uiMap technique names at 0363C84F..0363CB87.
const SELECTORS: [(u32, usize); 19] = [
    (0x547f_d8a7, 0x0af1_9bae),
    (0x5d6c_39bb, 0x0af1_9baf),
    (0xfcc6_4ecc, 0x0af1_9bb0),
    (0x320c_32c7, 0x0af1_9bb1),
    (0xffba_55b5, 0x0af1_9bb2),
    (0xa2a3_c59d, 0x0af1_9bb5),
    (0xd326_3333, 0x0af1_9bb6),
    (0x96b6_3bd9, 0x0af1_9bb3),
    (0x6e70_4376, 0x0af1_9bb4),
    (0xa8b5_0130, 0x0af1_9bb7),
    (0x2650_f7d9, 0x0af1_9bb8),
    (0x9809_9412, 0x0af1_9bb9),
    (0x27d4_dd22, 0x0af1_9bba),
    (0xd9f9_a1f8, 0x0af1_9bbb),
    (0x9ad3_748c, 0x0af1_9bbc),
    (0xef4c_edf3, 0x0af1_9bbd),
    (0xae7f_faf2, 0x0af1_9bbe),
    (0xd7a4_2d47, 0x0af1_9bbf),
    (0x25d8_3550, 0x0af1_9bc0),
];
