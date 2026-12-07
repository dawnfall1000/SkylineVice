//! CPU publications in the mode-two map startup initializer.

use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_effect_semantics::SemanticId;
use crate::startup_guard_log::effect_bridge_result;
use crate::sched::effect_services::FullEffectCatalog;
use crate::sched::effect_services::full_effects;
use anyhow::{Context, Result, ensure};
use std::sync::{Arc, Mutex};

static FULL_READY: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("g_retailFullModeOneFxdbReady") + 0x10000
    });
static MAP_MODE_BLOCKED: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailModeTwoMapReadyByte") + 0x10000);

const EFFECTS_COUNT: usize = 3;
static EFFECTS: std::sync::LazyLock<[(&'static str, u32, usize, u32); EFFECTS_COUNT]> =
    std::sync::LazyLock::new(|| {
        [
            (
                "uiMap",
                0x623c_963e,
                sv_core::sym!("RetailUiMapEffect") + 0x10000,
                0,
            ),
            (
                "minimap",
                0x3d88_f3f5,
                sv_core::sym!("RetailMinimapEffect") + 0x10000,
                3,
            ),
            (
                "minimap_interior",
                0xefee_b6ce,
                sv_core::sym!("RetailMinimapInteriorEffect") + 0x10000,
                4,
            ),
        ]
    });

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
    effects: [Arc<EffectReadiness>; EFFECTS_COUNT],
    semantics: [u16; SEMANTICS_COUNT],
    selectors: [u8; SELECTORS_COUNT],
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
            unsafe { image.add(*FULL_READY).read() == 1 && image.add(*MAP_MODE_BLOCKED).read() == 0 },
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
            let mut effects = Vec::with_capacity(EFFECTS_COUNT);
            for (name, hash, _, miss) in *EFFECTS {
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
            let effects: [Arc<EffectReadiness>; EFFECTS_COUNT] = effects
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
                std::array::from_fn::<_, { EFFECTS_COUNT }, _>(|index| {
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
const SEMANTICS_COUNT: usize = 26;
static SEMANTICS: std::sync::LazyLock<[(u8, u32, usize); SEMANTICS_COUNT]> =
    std::sync::LazyLock::new(|| {
        [
            (
                0,
                0x2124_69a4,
                sv_core::sym!("RetailMapSemanticCell1") + 0x10000,
            ),
            (
                0,
                0xaf21_4da2,
                sv_core::sym!("RetailMapSemanticCell2") + 0x10000,
            ),
            (
                0,
                0x0201_8997,
                sv_core::sym!("RetailMapSemanticCell3") + 0x10000,
            ),
            (
                0,
                0xe39b_9aee,
                sv_core::sym!("RetailMapSemanticCell4") + 0x10000,
            ),
            (
                0,
                0x1997_c2b9,
                sv_core::sym!("RetailMapSemanticCell5") + 0x10000,
            ),
            (
                0,
                0x2875_c361,
                sv_core::sym!("RetailMapSemanticCell6") + 0x10000,
            ),
            (
                0,
                0xa6cf_fbc9,
                sv_core::sym!("RetailMapSemanticCell7") + 0x10000,
            ),
            (
                0,
                0x14c9_9f32,
                sv_core::sym!("RetailMapSemanticCell8") + 0x10000,
            ),
            (
                0,
                0x533f_d1cc,
                sv_core::sym!("RetailMapSemanticCell9") + 0x10000,
            ),
            (
                0,
                0x5ccb_5cf2,
                sv_core::sym!("RetailMapSemanticCell10") + 0x10000,
            ),
            (
                0,
                0x8d13_681c,
                sv_core::sym!("RetailMapSemanticCell11") + 0x10000,
            ),
            (
                1,
                0x01af_d879,
                sv_core::sym!("RetailMapSemanticCell12") + 0x10000,
            ),
            (
                0,
                0x0201_8997,
                sv_core::sym!("RetailMapSemanticCell13") + 0x10000,
            ),
            (
                0,
                0x2875_c361,
                sv_core::sym!("RetailMapSemanticCell14") + 0x10000,
            ),
            (
                0,
                0xe89e_8dad,
                sv_core::sym!("RetailMapSemanticCell15") + 0x10000,
            ),
            (
                3,
                0x57bc_6968,
                sv_core::sym!("RetailMapSemanticCell16") + 0x10000,
            ),
            (
                3,
                0xa951_60a6,
                sv_core::sym!("RetailMapSemanticCell17") + 0x10000,
            ),
            (
                3,
                0xb240_19b1,
                sv_core::sym!("RetailMapSemanticCell18") + 0x10000,
            ),
            (
                3,
                0xf750_8d7a,
                sv_core::sym!("RetailMapSemanticCell19") + 0x10000,
            ),
            (
                3,
                0x7b07_807a,
                sv_core::sym!("RetailMapSemanticCell20") + 0x10000,
            ),
            (
                3,
                0x51ce_eb7f,
                sv_core::sym!("RetailMapSemanticCell21") + 0x10000,
            ),
            (
                3,
                0xda94_ebdc,
                sv_core::sym!("RetailMapSemanticCell22") + 0x10000,
            ),
            (
                3,
                0x7925_3b68,
                sv_core::sym!("RetailMapSemanticCell23") + 0x10000,
            ),
            (
                3,
                0x2350_8dca,
                sv_core::sym!("RetailMapSemanticCell24") + 0x10000,
            ),
            (
                3,
                0xaf83_4cc4,
                sv_core::sym!("RetailMapSemanticCell25") + 0x10000,
            ),
            (
                3,
                0xbf43_a27f,
                sv_core::sym!("RetailMapSemanticCell26") + 0x10000,
            ),
        ]
    });

// Ordered scans over uiMap technique names at 0363C84F..0363CB87.
const SELECTORS_COUNT: usize = 19;
static SELECTORS: std::sync::LazyLock<[(u32, usize); SELECTORS_COUNT]> =
    std::sync::LazyLock::new(|| {
        [
            (
                0x547f_d8a7,
                sv_core::sym!("RetailMapSelectorCell1") + 0x10000,
            ),
            (
                0x5d6c_39bb,
                sv_core::sym!("RetailMapSelectorCell2") + 0x10000,
            ),
            (
                0xfcc6_4ecc,
                sv_core::sym!("RetailMapSelectorCell3") + 0x10000,
            ),
            (
                0x320c_32c7,
                sv_core::sym!("RetailMapSelectorCell4") + 0x10000,
            ),
            (
                0xffba_55b5,
                sv_core::sym!("RetailMapSelectorCell5") + 0x10000,
            ),
            (
                0xa2a3_c59d,
                sv_core::sym!("RetailMapSelectorCell6") + 0x10000,
            ),
            (
                0xd326_3333,
                sv_core::sym!("RetailMapSelectorCell7") + 0x10000,
            ),
            (
                0x96b6_3bd9,
                sv_core::sym!("RetailMapSelectorCell8") + 0x10000,
            ),
            (
                0x6e70_4376,
                sv_core::sym!("RetailMapSelectorCell9") + 0x10000,
            ),
            (
                0xa8b5_0130,
                sv_core::sym!("RetailMapSelectorCell10") + 0x10000,
            ),
            (
                0x2650_f7d9,
                sv_core::sym!("RetailMapSelectorCell11") + 0x10000,
            ),
            (
                0x9809_9412,
                sv_core::sym!("RetailMapSelectorCell12") + 0x10000,
            ),
            (
                0x27d4_dd22,
                sv_core::sym!("RetailMapSelectorCell13") + 0x10000,
            ),
            (
                0xd9f9_a1f8,
                sv_core::sym!("RetailMapSelectorCell14") + 0x10000,
            ),
            (
                0x9ad3_748c,
                sv_core::sym!("RetailMapSelectorCell15") + 0x10000,
            ),
            (
                0xef4c_edf3,
                sv_core::sym!("RetailMapSelectorCell16") + 0x10000,
            ),
            (
                0xae7f_faf2,
                sv_core::sym!("RetailMapSelectorCell17") + 0x10000,
            ),
            (
                0xd7a4_2d47,
                sv_core::sym!("RetailMapSelectorCell18") + 0x10000,
            ),
            (0x25d8_3550, sv_core::sym!("ArenaAttachGlobal439") + 0x10000),
        ]
    });
