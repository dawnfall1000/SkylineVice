//! Render declaration published by the retail Bloom startup leaf.

use sv_effects::startup_effect_db::name_hash;
use sv_effects::startup_effect_readiness::{EffectReadiness, PassReadiness, PassStages};
use sv_effects::startup_effect_semantics::SemanticId;
use sv_core::startup_guard_log::effect_bridge_result;
use crate::startup_post_services::FullEffectCatalog;
use crate::startup_post_services::full_effects;
use anyhow::{Context, Result, ensure};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const EFFECT: &str = "Bloom";
const STOCK_EFFECT_RVA: usize = 0x0BF1_E290;
const SELECTORS: [(u32, usize); 2] = [(0x4d0d_ded7, 0x0BF1_E298), (0xa37e_a70c, 0x0BF1_E299)];
const SEMANTICS: [(u8, u32, usize); 5] = [
    (3, 0xcfe5_689c, 0x0BF1_E29A),
    (0, 0xd23d_24e8, 0x0BF1_E29C),
    (0, 0xe867_6fc2, 0x0BF1_E29E),
    (1, 0x9741_28f6, 0x0BF1_E2A0),
    (1, 0xc88a_47ef, 0x0BF1_E2A2),
];

#[derive(Clone, Copy)]
#[allow(dead_code)] // Selection is made at the later frame producers.
pub(crate) enum BloomTechnique {
    Graphics,
    Compute,
}

pub(crate) struct StartupBloom {
    image: usize,
    generation: Arc<FullEffectCatalog>,
    readiness: Arc<EffectReadiness>,
    selectors: [u8; SELECTORS.len()],
    pub(crate) semantics: [Option<SemanticId>; SEMANTICS.len()],
}

impl StartupBloom {
    fn resolve(image: usize, generation: Arc<FullEffectCatalog>) -> Result<Self> {
        let readiness = generation.prepare_effect(EFFECT)?;
        let effect = readiness
            .effect(EFFECT)
            .context("missing mounted Bloom declaration")?;
        let bytes = readiness.catalog().bytes();
        let selectors = SELECTORS.map(|(hash, _)| {
            effect
                .techniques
                .iter()
                .find(|row| name_hash(&bytes[row.name.clone()]) == hash)
                .map_or(u8::MAX, |row| row.ordinal as u8)
        });
        let semantics =
            SEMANTICS.map(|(class, hash, _)| generation.semantics().lookup(class, hash));
        Ok(Self {
            image,
            generation,
            readiness,
            selectors,
            semantics,
        })
    }

    /// Resolve the variation from the live producer. The returned pass borrows
    /// the mounted shader stages and side records through this declaration.
    #[allow(dead_code)]
    pub(crate) fn pass(
        &self,
        technique: BloomTechnique,
        variation: usize,
    ) -> Result<(&EffectReadiness, &PassReadiness)> {
        let (index, compute) = match technique {
            BloomTechnique::Graphics => (0, false),
            BloomTechnique::Compute => (1, true),
        };
        let selector = self.selectors[index];
        ensure!(selector != u8::MAX, "Bloom technique lookup missed");
        let pass = self
            .readiness
            .effect(EFFECT)
            .and_then(|effect| effect.pass(usize::from(selector), variation))
            .context("Bloom variation is outside the selected technique")?;
        ensure!(
            if compute {
                matches!(pass.stages, PassStages::Compute(_))
            } else {
                matches!(
                    pass.stages,
                    PassStages::Graphics {
                        fragment: Some(_),
                        ..
                    }
                )
            },
            "Bloom mounted pass has the wrong shader stages"
        );
        Ok((&self.readiness, pass))
    }
}

// The stock Bloom pointer is borrowed from the process title's effect
// catalog. No Bloom-specific destructor or GPU attachment is owned here.
static BLOOM: Mutex<Option<Arc<StartupBloom>>> = Mutex::new(None);

/// Check before entering the stock frame producers at 0629F530, 0629FC30,
/// and 062A0350, which use the effect's old stage objects.
#[unsafe(no_mangle)]
pub static skylinevice_startup_bloom_native: AtomicU8 = AtomicU8::new(0);

#[allow(dead_code)] // The active draw and dispatch producers will take this lease.
pub(crate) fn startup_bloom(image: usize) -> Result<Arc<StartupBloom>> {
    let active = BLOOM.lock().ok().context("Bloom owner lock poisoned")?;
    let owner = active.as_ref().context("missing Bloom declaration")?;
    ensure!(owner.image == image, "Bloom title image changed");
    Ok(Arc::clone(owner))
}

/// Returns 0 to replay stock, 1 to balance the original TLS scope and rejoin
/// the cookie check at ELF 029A32D8, or 2 to stop on a native failure.
///
/// # Safety
/// At the byte-checked 029A31F5 call, pass the live writable image, after the
/// original default stores and TLS scope entry. On native success the shim
/// calls 01C9CC60 and replays the decrement from 029A3206 before rejoining.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_bloom(image: *mut u8) -> u32 {
    effect_bridge_result("startup Bloom", || {
        ensure!(!image.is_null(), "missing guarded Bloom title image");
        if unsafe { image.add(STOCK_EFFECT_RVA).cast::<usize>().read_unaligned() } != 0 {
            return Ok(0);
        }
        let generation = full_effects()?;
        if !generation.contains_effect(EFFECT) {
            return Ok(0); // Keep the original loader's miss diagnostic and fallback.
        }
        let mut active = BLOOM.lock().ok().context("Bloom owner lock poisoned")?;
        let owner = match &*active {
            Some(owner) if owner.image == image.addr() && Arc::ptr_eq(&owner.generation, &generation) => {
                Arc::clone(owner)
            }
            previous => {
                if previous.is_some() {
                    sv_core::startup_guard_log::observe_once("Bloom effect generation", 0, || {
                        "Bloom re-declared under a new mounted generation; native owner rebuilt".into()
                    });
                }
                Arc::new(StartupBloom::resolve(image.addr(), generation)?)
            }
        };
        unsafe {
            for ((_, rva), selector) in SELECTORS.into_iter().zip(owner.selectors) {
                image.add(rva).write(selector);
            }
            for ((_, _, rva), id) in SEMANTICS.into_iter().zip(owner.semantics) {
                image
                    .add(rva)
                    .cast::<u16>()
                    .write_unaligned(id.map_or(0, SemanticId::value));
            }
        }
        eprintln!(
            "SkylineVice retained mounted Bloom selectors {:?}, semantic IDs {:04x?}",
            owner.selectors,
            owner.semantics.map(|id| id.map_or(0, SemanticId::value)),
        );
        *active = Some(owner);
        skylinevice_startup_bloom_native.store(1, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}
