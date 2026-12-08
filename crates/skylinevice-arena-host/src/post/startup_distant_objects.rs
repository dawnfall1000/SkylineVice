//! CPU declaration and selectors for the stock DistantObjects initializer.

use sv_core::startup_guard_log::effect_bridge_result;
use sv_effects::startup_effect_db::name_hash;
use crate::startup_post_services::FullEffectCatalog;
use crate::startup_post_services::full_effects;
use sv_effects::startup_effect_readiness::EffectReadiness;
use sv_effects::startup_effect_semantics::SemanticId;
use anyhow::{Context, Result, ensure};
use std::ops::Range;
use std::sync::{Arc, Mutex};

const NAME: &str = "DistantObjects";
static LEGACY_EFFECT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        (sv_core::sym!("RetailDistantObjectsLegacyEffect") + 0x10000)
    });
const SELECTOR_COUNT: usize = 7;
static SELECTORS: std::sync::LazyLock<[(u32, Option<usize>); SELECTOR_COUNT]> =
    std::sync::LazyLock::new(|| {
        [
            (
                0x4b3e_ba38,
                Some((sv_core::sym!("DistantObjectsSelectors10CD29008") + 0x10000)),
            ),
            (
                0x2a45_447c,
                Some((sv_core::sym!("DistantObjectsSelectors20A912C94") + 0x10000)),
            ),
            (
                0xf8f8_5aa8,
                Some((sv_core::sym!("DistantObjectsSelectors30A912C95") + 0x10000)),
            ),
            (
                0x7df5_fea9,
                Some((sv_core::sym!("DistantObjectsSelectors40A912C96") + 0x10000)),
            ),
            (
                0x882a_eb2d,
                Some((sv_core::sym!("DistantObjectsSelectors50A912C97") + 0x10000)),
            ),
            (0x75ea_a6fe, None), // Published by the later horizon setup.
            (0xe572_4681, None),
        ]
    });
const SEMANTIC_COUNT: usize = 15;
static SEMANTICS: std::sync::LazyLock<[(u8, u32, usize); SEMANTIC_COUNT]> =
    std::sync::LazyLock::new(|| {
        [
            (
                0,
                0x2124_69a4,
                (sv_core::sym!("DistantObjectsSemantics10CD2900A") + 0x10000),
            ),
            (
                0,
                0x6303_1fb5,
                (sv_core::sym!("DistantObjectsSemantics20CD2900C") + 0x10000),
            ),
            (
                3,
                0xf9e5_7154,
                (sv_core::sym!("DistantObjectsSemantics30CD2900E") + 0x10000),
            ),
            (
                0,
                0x6ca6_645d,
                (sv_core::sym!("DistantObjectsSemantics40B9A48D0") + 0x10000),
            ),
            (
                0,
                0x87d4_43ea,
                (sv_core::sym!("DistantObjectsSemantics50B9A48D2") + 0x10000),
            ),
            (
                0,
                0xdfcb_4731,
                (sv_core::sym!("DistantObjectsSemantics60B9A48D4") + 0x10000),
            ),
            (
                0,
                0x4ce6_b6a9,
                (sv_core::sym!("DistantObjectsSemantics70B9A48D6") + 0x10000),
            ),
            (
                0,
                0xcec2_786f,
                (sv_core::sym!("DistantObjectsSemantics80B9A48D8") + 0x10000),
            ),
            (
                0,
                0x15bf_f099,
                (sv_core::sym!("DistantObjectsSemantics90B9A48DA") + 0x10000),
            ),
            (
                0,
                0x1c9f_9a34,
                (sv_core::sym!("DistantObjectsSemantics100B9A48DC") + 0x10000),
            ),
            (
                1,
                0x9371_e8ec,
                (sv_core::sym!("DistantObjectsSemantics110B9A48DE") + 0x10000),
            ),
            (
                3,
                0xe736_45b0,
                (sv_core::sym!("DistantObjectsSemantics120B9A48E0") + 0x10000),
            ),
            (
                0,
                0x7423_42c9,
                (sv_core::sym!("DistantObjectsSemantics130B9A48E2") + 0x10000),
            ),
            (
                1,
                0x354c_e88d,
                (sv_core::sym!("DistantObjectsSemantics140B9A48E4") + 0x10000),
            ),
            (
                1,
                0x891b_efd3,
                (sv_core::sym!("DistantObjectsSemantics150B9A48E6") + 0x10000),
            ),
        ]
    });
const WRAPPER_SEMANTICS: usize = 3;

pub(crate) struct DistantObjectsInputs {
    image: usize,
    catalog: Arc<FullEffectCatalog>,
    pub(crate) readiness: Arc<EffectReadiness>,
    selectors: [u8; SELECTOR_COUNT],
    semantics: [Option<SemanticId>; SEMANTIC_COUNT],
    _parameters: Range<usize>,
    _declarations: [Option<Range<usize>>; SEMANTIC_COUNT],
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
        let lod_phase = unsafe { image.add((sv_core::sym!("ArenaAttachGlobal495") + 0x10000)).read() };
        if lod_phase != 1 {
            sv_core::startup_guard_log::observe_once("DistantObjects LOD initializer phase", u64::from(lod_phase), || {
                format!("DistantObjects declaration with LOD phase byte {lod_phase}; admitted")
            });
        }
        if unsafe { image.add(*LEGACY_EFFECT).cast::<usize>().read_unaligned() } != 0 {
            return Ok(0);
        }
        let full = full_effects()?;
        if !full.contains_effect(NAME) {
            return Ok(0);
        }
        let mut slot = DISTANT_OBJECTS.lock().ok().context("DistantObjects owner lock poisoned")?;
        if slot.as_ref().is_some_and(|owner| owner.image != image.addr() || !Arc::ptr_eq(&owner.catalog, &full)) {
            sv_core::startup_guard_log::observe_once("DistantObjects owner generation", 0, || {
                "DistantObjects re-declared under a new catalog generation; native owner rebuilt".into()
            });
            *slot = None;
        }
        if slot.is_none() {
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
        publish_semantics(WRAPPER_SEMANTICS..SEMANTIC_COUNT);
        Ok(1)
    }).unwrap_or(2)
}
