//! Mounted CPU registration for the retail decoration system receiver.

use sv_core::startup_guard_log::effect_bridge_result;
use sv_effects::startup_effect_db::name_hash;
use crate::startup_post_services::FullEffectCatalog;
use crate::startup_post_services::full_effects;
use sv_effects::startup_effect_readiness::EffectReadiness;
use sv_effects::startup_effect_semantics::SemanticId;
use anyhow::{Context, Result, ensure};
use std::ops::Range;
use std::sync::{Arc, Mutex};

const EFFECT_NAME: &str = "decoration_blend";
const EFFECT_HASH: u32 = 0x730b_2194;
const LEGACY_EFFECT: usize = 0x650;
const SELECTORS: [(usize, u32); 3] = [
    (0x658, 0x730b_2194), // decoration_blend
    (0x659, 0xcf8f_e484), // decoration_dilate
    (0x65a, 0x99a3_6931), // decoration_copy
];
const SEMANTICS: [(usize, u8, u32); 5] = [
    (0x646, 3, 0x8298_c460),
    (0x648, 0, 0x95b2_7789),
    (0x64a, 0, 0xf376_43eb),
    (0x64c, 0, 0x6fa7_87da),
    (0x64e, 1, 0x5036_4299),
];

#[derive(Clone)]
#[allow(dead_code)] // Read by the separately wired CPU warmup and later render producers.
pub(crate) struct DecorationBlendInputs {
    pub(crate) readiness: Arc<EffectReadiness>,
    pub(crate) selectors: [u8; SELECTORS.len()],
    pub(crate) parameters: Range<usize>,
    pub(crate) semantics: [Option<SemanticId>; SEMANTICS.len()],
    pub(crate) declarations: [Option<Range<usize>>; SEMANTICS.len()],
}

struct DecorationEffect {
    image: usize,
    receiver: usize,
    catalog: Arc<FullEffectCatalog>,
    input: DecorationBlendInputs,
}

// 0649DB16 constructs a new receiver before it swaps and destroys the old
// one at 0649DB32..4E. Both can hold the mounted generation concurrently.
static EFFECTS: Mutex<Vec<DecorationEffect>> = Mutex::new(Vec::new());

#[allow(dead_code)]
pub(crate) fn decoration_blend_inputs(
    image: usize,
    receiver: usize,
) -> Result<DecorationBlendInputs> {
    let active = EFFECTS
        .lock()
        .ok()
        .context("decoration effect lock poisoned")?;
    let owner = active
        .iter()
        .find(|owner| owner.receiver == receiver)
        .context("missing mounted decoration effect owner")?;
    ensure!(owner.image == image, "decoration effect image changed");
    Ok(owner.input.clone())
}

/// 0 replays the mandatory stock lookup, 1 rejoins at 0394DA28 with DL
/// restored from receiver+65A, and 2 diagnoses invalid native inputs.
///
/// # Safety
/// The byte-checked hook at ELF 0394D99A must supply the pinned mapped
/// image and the valid 0x6A0 receiver from RBX, before it is globally published.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_decoration_effect(
    image: *const u8,
    receiver: *mut u8,
) -> u32 {
    effect_bridge_result("startup decoration_blend", || {
        ensure!(!image.is_null() && !receiver.is_null(), "missing decoration receiver");
        let full = full_effects()?;
        if !full.contains_effect(EFFECT_NAME) {
            return Ok(0);
        }
        let mut active = EFFECTS.lock().ok().context("decoration effect lock poisoned")?;
        if let Some(index) = active.iter().position(|owner| {
            owner.receiver == receiver.addr()
                && (image.addr() != owner.image || !Arc::ptr_eq(&full, &owner.catalog))
        }) {
            sv_core::startup_guard_log::observe_once("decoration_blend generation", receiver.addr() as u64, || {
                format!("decoration_blend re-declared on receiver {receiver:p} under a new generation; native owner rebuilt")
            });
            active.swap_remove(index);
        }
        let owner = if let Some(index) = active.iter().position(|owner| owner.receiver == receiver.addr()) {
            &active[index]
        } else {
            let readiness = full.prepare_effect(EFFECT_NAME)?;
            let effect = readiness.effect(EFFECT_NAME).context("missing mounted decoration_blend")?;
            let catalog = readiness.catalog();
            let bytes = catalog.bytes();
            ensure!(
                std::ptr::eq(catalog, full.effect_catalogs()[1])
                    && name_hash(&bytes[effect.name.clone()]) == EFFECT_HASH,
                "decoration_blend effect identity changed"
            );
            let record = catalog.effect(EFFECT_NAME).context("missing decoration effect record")?;
            let selectors = SELECTORS.map(|(_, hash)| {
                effect.techniques.iter()
                    .find(|row| name_hash(&bytes[row.name.clone()]) == hash)
                    .map_or(0xff, |row| row.ordinal as u8)
            });
            let semantics = SEMANTICS.map(|(_, class, hash)| full.semantics().lookup(class, hash));
            let declarations = SEMANTICS.map(|(_, class, hash)| {
                record.semantic_declarations.iter().flatten().find_map(|row| {
                    (row.class == class && row.hash == hash).then(|| row.record.clone())
                })
            });
            let parameters = record.parameters.clone();
            eprintln!(
                "SkylineVice retained mounted decoration_blend effect {}, selectors {selectors:?}, semantics {:04x?}",
                effect.ordinal, semantics.map(|id| id.map_or(0, SemanticId::value))
            );
            active.try_reserve(1).context("reserve decoration effect owner")?;
            let index = active.len();
            active.push(DecorationEffect {
                image: image.addr(),
                receiver: receiver.addr(),
                catalog: full,
                input: DecorationBlendInputs { readiness, selectors, parameters, semantics, declarations },
            });
            &active[index]
        };
        // Stock writes this field for the first time here. The native
        // receiver carries its effect in the registry, not a console pointer.
        unsafe { receiver.add(LEGACY_EFFECT).cast::<usize>().write_unaligned(0) };
        for ((offset, _, _), id) in SEMANTICS.into_iter().zip(owner.input.semantics) {
            unsafe { receiver.add(offset).cast::<u16>().write_unaligned(id.map_or(0, SemanticId::value)) };
        }
        for ((offset, _), selector) in SELECTORS.into_iter().zip(owner.input.selectors) {
            unsafe { receiver.add(offset).write(selector) };
        }
        Ok(1)
    })
    .unwrap_or(2)
}

/// 0 allows the stock consumer, 1 selects the native owner, and 2 diagnoses
/// an unavailable owner registry. Guard before reading receiver+650.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_startup_decoration_effect_active(receiver: usize) -> u32 {
    effect_bridge_result("decoration effect consumer", || {
        let active = EFFECTS
            .lock()
            .ok()
            .context("decoration effect lock poisoned")?;
        Ok(u32::from(
            active.iter().any(|owner| owner.receiver == receiver),
        ))
    })
    .unwrap_or(2)
}

/// Detach the owner before the original destructor at ELF 06499CA0. A
/// downstream consumer that already cloned readiness retains its catalog.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_decoration_effect(
    image: usize,
    receiver: usize,
) -> bool {
    effect_bridge_result("retire decoration effect", || {
        let mut active = EFFECTS
            .lock()
            .ok()
            .context("decoration effect lock poisoned")?;
        if let Some(index) = active.iter().position(|owner| owner.receiver == receiver) {
            let _ = image;
            active.swap_remove(index);
        }
        Ok(())
    })
    .is_some()
}
