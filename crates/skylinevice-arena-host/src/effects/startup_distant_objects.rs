//! CPU declaration and selectors for the stock DistantObjects initializer.

use crate::startup_guard_log::effect_bridge_result;
use crate::startup_effect_db::name_hash;
use crate::startup_output::startup_full_effect_mount::FullEffectCatalog;
use crate::startup_output::startup_full_effect_mount::full_effects;
use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_effect_semantics::SemanticId;
use anyhow::{Context, Result, ensure};
use std::ops::Range;
use std::sync::{Arc, Mutex};

const NAME: &str = "DistantObjects";
const LEGACY_EFFECT: usize = 0x0cd3_9000;
const SELECTORS: [(u32, Option<usize>); 7] = [
    (0x4b3e_ba38, Some(0x0cd3_9008)),
    (0x2a45_447c, Some(0x0a92_2c94)),
    (0xf8f8_5aa8, Some(0x0a92_2c95)),
    (0x7df5_fea9, Some(0x0a92_2c96)),
    (0x882a_eb2d, Some(0x0a92_2c97)),
    (0x75ea_a6fe, None), // Published by the later horizon setup.
    (0xe572_4681, None),
];
const SEMANTICS: [(u8, u32, usize); 15] = [
    (0, 0x2124_69a4, 0x0cd3_900a),
    (0, 0x6303_1fb5, 0x0cd3_900c),
    (3, 0xf9e5_7154, 0x0cd3_900e),
    (0, 0x6ca6_645d, 0x0b9b_48d0),
    (0, 0x87d4_43ea, 0x0b9b_48d2),
    (0, 0xdfcb_4731, 0x0b9b_48d4),
    (0, 0x4ce6_b6a9, 0x0b9b_48d6),
    (0, 0xcec2_786f, 0x0b9b_48d8),
    (0, 0x15bf_f099, 0x0b9b_48da),
    (0, 0x1c9f_9a34, 0x0b9b_48dc),
    (1, 0x9371_e8ec, 0x0b9b_48de),
    (3, 0xe736_45b0, 0x0b9b_48e0),
    (0, 0x7423_42c9, 0x0b9b_48e2),
    (1, 0x354c_e88d, 0x0b9b_48e4),
    (1, 0x891b_efd3, 0x0b9b_48e6),
];
const WRAPPER_SEMANTICS: usize = 3;

pub(crate) struct DistantObjectsInputs {
    image: usize,
    catalog: Arc<FullEffectCatalog>,
    pub(crate) readiness: Arc<EffectReadiness>,
    selectors: [u8; SELECTORS.len()],
    semantics: [Option<SemanticId>; SEMANTICS.len()],
    _parameters: Range<usize>,
    _declarations: [Option<Range<usize>>; SEMANTICS.len()],
}

impl DistantObjectsInputs {
    pub(crate) fn selector(&self, hash: u32) -> Option<u8> {
        SELECTORS
            .iter()
            .position(|&(key, _)| key == hash)
            .map(|index| self.selectors[index])
    }

    pub(crate) fn semantic(&self, class: u8, hash: u32) -> Option<SemanticId> {
        self.catalog.semantics().lookup(class, hash)
    }
}

// Retail keeps the effect singleton published beyond either LOD initializer.
// Recipe and recording consumers clone this owner to hold the mounted bytes.
static DISTANT_OBJECTS: Mutex<Option<Arc<DistantObjectsInputs>>> = Mutex::new(None);

pub(crate) fn distant_objects_inputs(image: usize) -> Result<Arc<DistantObjectsInputs>> {
    let active_catalog = full_effects()?;
    let slot = DISTANT_OBJECTS
        .lock()
        .ok()
        .context("DistantObjects owner lock poisoned")?;
    let owner = slot
        .as_ref()
        .context("missing mounted DistantObjects owner")?;
    ensure!(
        owner.image == image && Arc::ptr_eq(&owner.catalog, &active_catalog),
        "DistantObjects owner generation changed"
    );
    Ok(Arc::clone(owner))
}

/// Byte-checked caller at ELF 0x02533385 supplies the original writable image.
/// Status 0 replays the mandatory stock lookup, 1 rejoins the sampler prefix,
/// and 2 diagnoses a rejected native input.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_distant_objects(image: *mut u8) -> u32 {
    effect_bridge_result("startup DistantObjects", || {
        ensure!(!image.is_null(), "missing DistantObjects image");
        ensure!(unsafe { image.add(0x0b9b_442a).read() } == 1,
            "DistantObjects call is outside the admitted LOD initializer");
        if unsafe { image.add(LEGACY_EFFECT).cast::<usize>().read_unaligned() } != 0 {
            return Ok(0);
        }
        let full = full_effects()?;
        if !full.contains_effect(NAME) {
            return Ok(0);
        }
        let mut slot = DISTANT_OBJECTS.lock().ok().context("DistantObjects owner lock poisoned")?;
        if let Some(owner) = &*slot {
            ensure!(owner.image == image.addr() && Arc::ptr_eq(&owner.catalog, &full),
                "DistantObjects owner generation changed");
        } else {
            let readiness = full.prepare_effect(NAME)?;
            let effect = readiness.effect(NAME).context("missing mounted DistantObjects effect")?;
            let catalog = readiness.catalog();
            let bytes = catalog.bytes();
            let key = name_hash(&bytes[effect.name.clone()]);
            ensure!(std::ptr::eq(catalog, full.effect_catalogs()[1])
                && (key, effect.ordinal, effect.techniques.len(), effect.passes.len()) == (0x26a2_6f2b, 51, 7, 8),
                "mounted DistantObjects declaration changed");
            let record = catalog.effect(NAME).context("missing DistantObjects raw record")?;
            let selectors = SELECTORS.map(|(hash, _)| {
                effect.techniques.iter().find(|row| name_hash(&bytes[row.name.clone()]) == hash)
                    .map_or(u8::MAX, |row| row.ordinal as u8)
            });
            let semantics = SEMANTICS.map(|(class, hash, _)| full.semantics().lookup(class, hash));
            let declarations = SEMANTICS.map(|(class, hash, _)| {
                record.semantic_declarations.iter().flatten().find_map(|entry| {
                    (entry.class == class && entry.hash == hash).then(|| entry.record.clone())
                })
            });
            let parameters = record.parameters.clone();
            eprintln!("SkylineVice retained mounted DistantObjects effect {}, selectors {selectors:?}, semantics {:04x?}",
                effect.ordinal, semantics.map(|id| id.map_or(0, SemanticId::value)));
            *slot = Some(Arc::new(DistantObjectsInputs { image: image.addr(), catalog: full, readiness,
                selectors, semantics, _parameters: parameters, _declarations: declarations }));
        }
        let owner = slot.as_ref().context("missing retained DistantObjects owner")?;
        let publish_selector = |index: usize| {
            if let Some(rva) = SELECTORS[index].1 {
                unsafe { image.add(rva).write(owner.selectors[index]) };
            }
        };
        let publish_semantics = |range: Range<usize>| {
            for index in range {
                let id = owner.semantics[index].map_or(0, SemanticId::value);
                unsafe { image.add(SEMANTICS[index].2).cast::<u16>().write_unaligned(id) };
            }
        };
        publish_selector(0);
        publish_semantics(0..WRAPPER_SEMANTICS);
        for index in 1..5 {
            publish_selector(index);
        }
        publish_semantics(WRAPPER_SEMANTICS..SEMANTICS.len());
        Ok(1)
    }).unwrap_or(2)
}
