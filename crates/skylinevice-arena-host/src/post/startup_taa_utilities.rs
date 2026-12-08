//! Row 179 mounted TAA utilities declaration and CPU binding inputs.

use sv_core::startup_guard_log::effect_bridge_result;
use crate::startup_post_services::full_effects;
use sv_effects::startup_effect_db::name_hash;
use sv_effects::startup_effect_readiness::{EffectReadiness, PassReadiness, PassStages};
use sv_effects::startup_effect_semantics::{EffectSemantics, SemanticId};
use anyhow::{Context, Result, ensure};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const EFFECT_NAME: &str = "taa_utilities";
const TECHNIQUE_HASH: u32 = 0xe398_1f81;
static STOCK_EFFECT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("TaaUtilitiesShaderSet") + 0x10000);
static SELECTOR: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("TaaUtilitiesTechniqueIndex") + 0x10000);
const BINDING_BASE: usize = 0x0b3e_181a;
const NO_TECHNIQUE: u8 = 0xff;

// Original classed lookups at 029A2147..029A229F, in destination order.
const BINDINGS: [(u8, u32); 18] = [
    (3, 0xe90d_eb2a),
    (0, 0x984f_d7fd),
    (0, 0x87c4_cd95),
    (0, 0x65f0_7a66),
    (0, 0xb786_302c),
    (0, 0xed99_4fc4),
    (0, 0x2be2_a8c0),
    (0, 0x1c21_1fb9),
    (0, 0x40b1_5f50),
    (0, 0x615b_a1dd),
    (0, 0x894f_9965),
    (1, 0x8ab4_2250),
    (1, 0x726c_f539),
    (1, 0xb42f_7933),
    (1, 0x36c0_dac9),
    (1, 0xf1d7_d3e8),
    (1, 0x4c63_a753),
    (1, 0xb306_ff8f),
];

pub(crate) struct TaaUtilities {
    readiness: Arc<EffectReadiness>,
    selector: u8,
    bindings: [Option<SemanticId>; BINDINGS.len()],
}

impl TaaUtilities {
    fn prepare(readiness: Arc<EffectReadiness>, semantics: &EffectSemantics) -> Result<Self> {
        let effect = readiness
            .effect(EFFECT_NAME)
            .context("missing mounted taa_utilities")?;
        let bytes = readiness.catalog().bytes();
        let mut selector = NO_TECHNIQUE;
        if let Some(row) = effect
            .techniques
            .iter()
            .find(|row| name_hash(&bytes[row.name.clone()]) == TECHNIQUE_HASH)
        {
            ensure!(
                row.ordinal < usize::from(NO_TECHNIQUE),
                "taa_utilities selector is out of range"
            );
            ensure!(
                effect.passes[row.passes.clone()]
                    .iter()
                    .all(|pass| matches!(pass.stages, PassStages::Compute(_))),
                "taa_utilities technique changed stage family"
            );
            selector = row.ordinal as u8;
        }
        Ok(Self {
            readiness,
            selector,
            bindings: BINDINGS.map(|(class, hash)| semantics.lookup(class, hash)),
        })
    }

    #[allow(dead_code)] // The later render producer chooses the live variation.
    pub(crate) fn pass(&self, variation: usize) -> Option<(&EffectReadiness, &PassReadiness)> {
        if self.selector == NO_TECHNIQUE {
            return None;
        }
        let pass = self
            .readiness
            .effect(EFFECT_NAME)?
            .pass(usize::from(self.selector), variation)?;
        Some((&self.readiness, pass))
    }
}

struct Publication {
    image: usize,
    owner: Arc<TaaUtilities>,
}

// The original publishes a borrowed effect for the reconstruction subsystem's
// frame lifetime. Neither the temporary archive slab nor the TAA2 owner owns it.
static UTILITIES: Mutex<Option<Publication>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub static skylinevice_startup_taa_utilities_native: AtomicU8 = AtomicU8::new(0);

#[allow(dead_code)] // Used by the later TAA utilities render producer.
pub(crate) fn taa_utilities(image: usize) -> Result<Option<Arc<TaaUtilities>>> {
    let active = UTILITIES
        .lock()
        .ok()
        .context("taa_utilities owner lock poisoned")?;
    let Some(publication) = active.as_ref() else {
        return Ok(None);
    };
    ensure!(
        publication.image == image,
        "taa_utilities title image changed"
    );
    Ok(Some(Arc::clone(&publication.owner)))
}

/// 0 replays the original required lookup at 029A20ED and rejoins 029A20F2.
/// 1 replays 029A20F9's stock scope getter and 029A20FE's decrement, then
/// rejoins 029A22AB. 2 diagnoses invalid preparation.
///
/// # Safety
/// The byte-checked hook supplies the pinned mapped ELF base with writable
/// selector and binding globals. The calling fragment owns the stock scope.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_taa_utilities(image: *mut u8) -> u32 {
    effect_bridge_result("startup taa_utilities", || {
        ensure!(!image.is_null(), "missing taa_utilities title image");
        let mut active = UTILITIES
            .lock()
            .ok()
            .context("taa_utilities owner lock poisoned")?;
        if unsafe { image.add((*STOCK_EFFECT)).cast::<usize>().read_unaligned() } != 0 {
            if active.is_some() {
                sv_core::startup_guard_log::observe_once("conflicting stock and native taa_utilities owners", 0, || {
                    "conflicting stock and native taa_utilities owners (native owner live); the stock path runs".into()
                });
            }
            return Ok(0);
        }
        let full = full_effects()?;
        if !full.contains_effect(EFFECT_NAME) {
            if active.is_some() {
                sv_core::startup_guard_log::observe_once("mounted taa_utilities disappeared", 0, || {
                    "mounted taa_utilities disappeared (native owner live); the stock path runs".into()
                });
            }
            return Ok(0);
        }
        let mounted = full.effect_catalogs()[1];
        if active.as_ref().is_some_and(|publication| !(publication.image == image.addr() && std::ptr::eq(publication.owner.readiness.catalog(), mounted))) {
            // A new image or mounted catalog without the reset edge: rebuild the native owner.
            sv_core::startup_guard_log::observe_once("taa_utilities mounted generation changed", 0, || {
                "taa_utilities mounted generation changed; native owner rebuilt".into()
            });
            *active = None;
        }
        if active.is_none() {
            let readiness = full.prepare_effect(EFFECT_NAME)?;
            ensure!(
                std::ptr::eq(readiness.catalog(), mounted),
                "taa_utilities must come from the full FXDB"
            );
            *active = Some(Publication {
                image: image.addr(),
                owner: Arc::new(TaaUtilities::prepare(readiness, full.semantics())?),
            });
        }
        let owner = &active.as_ref().expect("prepared taa_utilities").owner;
        unsafe {
            image.add((*SELECTOR)).write(owner.selector);
            for (index, id) in owner.bindings.iter().enumerate() {
                image
                    .add(BINDING_BASE + 2 * index)
                    .cast::<u16>()
                    .write_unaligned(id.map_or(0, SemanticId::value).to_le());
            }
        }
        skylinevice_startup_taa_utilities_native.store(1, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}
