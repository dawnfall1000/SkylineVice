//! CPU declaration selected at ELF 0x029A1505 by the mode-two startup job.

use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_effect_semantics::SemanticId;
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_output::startup_full_effect_mount::FullEffectCatalog;
use crate::startup_output::startup_full_effect_mount::full_effects;
use anyhow::{Context, Result, ensure};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const EFFECT_NAME: &[u8] = b"deadEyeTargets";
const EFFECT_KEY: u32 = 0xe722_0c9c;
const DRAW_KEY: u32 = 0x8602_3e32;
const UNRESOLVED_SELECTOR: u8 = 0xff;

const LEGACY_EFFECT_RVA: usize = 0x0cd3_7e88;
const SELECTOR_RVA: usize = 0x0cd3_7e90;
const SEMANTICS: [(u8, u32, usize); 4] = [
    (0, 0xf3b6_cac3, 0x0cd3_7e92),
    (0, 0x8298_02ee, 0x0cd3_7e94),
    (0, 0xa6d7_36a6, 0x0cd3_7e96),
    (3, 0xaa03_73ab, 0x0cd3_7e98),
];

#[allow(dead_code)] // The active graphics producer will consume this declaration.
pub(crate) struct DeadEyeTargets {
    image: usize,
    generation: Arc<FullEffectCatalog>,
    member: usize,
    ordinal: usize,
    pub(crate) selector: u8,
    pub(crate) semantics: [Option<SemanticId>; SEMANTICS.len()],
}

impl DeadEyeTargets {
    fn resolve(image: usize, generation: Arc<FullEffectCatalog>) -> Result<Option<Self>> {
        let catalogs = generation.effect_catalogs();
        let Some((member, ordinal, effect)) =
            catalogs.iter().enumerate().find_map(|(member, catalog)| {
                let (ordinal, effect) = catalog.effect_by_hash(EFFECT_KEY)?;
                Some((member, ordinal, effect))
            })
        else {
            return Ok(None);
        };
        let bytes = catalogs[member].bytes();
        ensure!(
            bytes[effect.name.clone()].eq_ignore_ascii_case(EFFECT_NAME),
            "deadEyeTargets effect name changed"
        );
        let names = &bytes[effect.technique_names.clone()];
        let (words, _) = bytes[effect.techniques.clone()].as_chunks::<4>();
        // 0x029A153A stops at the first equal technique hash and publishes
        // the low byte. A lookup miss leaves 0xFF and still resolves semantics.
        let selector = words
            .iter()
            .position(|word| {
                let offset = (u32::from_le_bytes(*word) & 0x7fff) as usize;
                let name = names[offset..].split(|&byte| byte == 0).next().unwrap();
                name_hash(name) == DRAW_KEY
            })
            .map_or(UNRESOLVED_SELECTOR, |index| index as u8);
        let semantics =
            SEMANTICS.map(|(class, hash, _)| generation.semantics().lookup(class, hash));
        Ok(Some(Self {
            image,
            generation,
            member,
            ordinal,
            selector,
            semantics,
        }))
    }

    /// Validate the selected pass only when the actual graphics producer is
    /// reached. This does not lower or execute either stage.
    #[allow(dead_code)]
    pub(crate) fn prepare_draw(&self) -> Result<Arc<EffectReadiness>> {
        ensure!(
            self.selector != UNRESOLVED_SELECTOR,
            "missing deadEyeTargets draw technique"
        );
        let catalog = self.generation.effect_catalogs()[self.member];
        let readiness = self
            .generation
            .prepare_effect(std::str::from_utf8(EFFECT_NAME)?)?;
        let effect = readiness
            .effect("deadEyeTargets")
            .context("missing deadEyeTargets readiness")?;
        ensure!(
            std::ptr::eq(readiness.catalog(), catalog) && effect.ordinal == self.ordinal,
            "deadEyeTargets catalog identity changed"
        );
        Ok(readiness)
    }
}

static DEAD_EYE_TARGETS: Mutex<Option<Arc<DeadEyeTargets>>> = Mutex::new(None);

/// Stock graphics entry must stop or invoke its real native owner before
/// reading the constant semantic at 0x02DA5A4A when this flag is set.
#[unsafe(no_mangle)]
pub static skylinevice_startup_deadeye_targets_native: AtomicU8 = AtomicU8::new(0);

#[allow(dead_code)] // Draw selection remains at the future engine consumer.
pub(crate) fn deadeye_targets(image: usize) -> Result<Arc<DeadEyeTargets>> {
    let active = DEAD_EYE_TARGETS
        .lock()
        .ok()
        .context("deadEyeTargets owner lock poisoned")?;
    let owner = active.as_ref().context("missing deadEyeTargets owner")?;
    ensure!(owner.image == image, "deadEyeTargets title image changed");
    Ok(Arc::clone(owner))
}

/// 0 replays the original optional lookup, 1 rejoins the epilogue at ELF
/// 0x029A15A4, and 2 preserves a hard failure on invalid native inputs.
///
/// # Safety
/// Only the byte-checked hook at ELF 0x029A1505 supplies the mapped and live
/// title image, after the original prefix. The caller preserves that prefix
/// and guards its later legacy draw sites when the native flag is published.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_deadeye_targets(image: *mut u8) -> u32 {
    effect_bridge_result("startup deadEyeTargets", || {
        ensure!(
            !image.is_null(),
            "missing guarded deadEyeTargets title image"
        );
        if unsafe {
            image
                .add(LEGACY_EFFECT_RVA)
                .cast::<usize>()
                .read_unaligned()
        } != 0
        {
            return Ok(0);
        }
        let generation = full_effects()?;
        let mut active = DEAD_EYE_TARGETS
            .lock()
            .ok()
            .context("deadEyeTargets owner lock poisoned")?;
        let owner = match &*active {
            Some(owner) => {
                ensure!(
                    owner.image == image.addr() && Arc::ptr_eq(&owner.generation, &generation),
                    "deadEyeTargets effect generation changed"
                );
                Arc::clone(owner)
            }
            None => {
                let Some(owner) = DeadEyeTargets::resolve(image.addr(), generation)? else {
                    return Ok(0); // Keep the stock miss and its untouched scalar cells.
                };
                Arc::new(owner)
            }
        };
        unsafe {
            image.add(SELECTOR_RVA).write(owner.selector);
            for ((_, _, rva), id) in SEMANTICS.into_iter().zip(owner.semantics) {
                image
                    .add(rva)
                    .cast::<u16>()
                    .write_unaligned(id.map_or(0, SemanticId::value));
            }
        }
        eprintln!(
            "SkylineVice retained deadEyeTargets effect {}, selector {:#04x}, semantic IDs {:04x?}",
            owner.ordinal,
            owner.selector,
            owner.semantics.map(|id| id.map_or(0, SemanticId::value)),
        );
        *active = Some(owner);
        skylinevice_startup_deadeye_targets_native.store(1, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}
