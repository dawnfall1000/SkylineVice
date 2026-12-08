//! CPU registration for the mode-two postfx_aces producer at ELF 0x064B0FB3.

use sv_effects::startup_effect_db::name_hash;
use sv_effects::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use sv_effects::startup_effect_semantics::{EffectSemantics, SemanticId};
use sv_core::startup_guard_log::effect_bridge_result;
use crate::startup_post_services::full_effects;
use anyhow::{Context, Result, ensure};
use std::sync::{Arc, Mutex};

const EFFECT_NAME: &str = "postfx_aces";

// Registration order at 0x02994688..0x029946E2. Only gamut compression is
// optional. Each helper leaves the owner's subsequent insertions disabled on
// a missing required key.
const TECHNIQUES: [(u32, bool); 2] = [(0x05fb_f69d, true), (0xfa2e_90f1, false)];
const SEMANTICS: [(u8, u32); 3] = [(3, 0x970b_3b01), (0, 0x8af0_9953), (1, 0xed58_5ec5)];
const VARIATIONS: usize = 5;

#[derive(Debug)]
struct Technique {
    ordinal: usize,
    stages: [StageId; VARIATIONS],
}

struct Registration {
    // The full catalog and program ranges remain valid through 0x064B35B5.
    _readiness: Arc<EffectReadiness>,
    ordinal: usize,
    techniques: [Option<Technique>; 2],
    semantics: [Option<SemanticId>; 3],
    ready: bool,
}

impl Registration {
    fn prepare(
        readiness: Arc<EffectReadiness>,
        registry: &EffectSemantics,
    ) -> Result<Option<Self>> {
        let Some(effect) = readiness.effect(EFFECT_NAME) else {
            return Ok(None);
        };
        let ordinal = effect.ordinal;
        let bytes = readiness.catalog().bytes();
        let mut techniques = [None, None];
        let mut semantics = [None; 3];
        let mut ready = true;

        for (slot, (hash, required)) in techniques.iter_mut().zip(TECHNIQUES) {
            let Some(technique) = effect.techniques.iter().find(|technique| {
                name_hash(&bytes[technique.name.clone()]) == hash && technique.ordinal < 0xff
            }) else {
                if required {
                    ready = false;
                    break;
                }
                continue;
            };
            ensure!(
                technique.passes.len() == VARIATIONS,
                "unexpected ACES variation count for {hash:08x}"
            );
            let mut stages = Vec::with_capacity(VARIATIONS);
            for variation in 0..VARIATIONS {
                let pass = effect
                    .pass(technique.ordinal, variation)
                    .context("missing ACES compute pass")?;
                let PassStages::Compute(stage) = pass.stages else {
                    anyhow::bail!("ACES technique {hash:08x} variation {variation} is not compute");
                };
                stages.push(stage);
            }
            *slot = Some(Technique {
                ordinal: technique.ordinal,
                stages: stages
                    .try_into()
                    .map_err(|_| anyhow::anyhow!("invalid ACES variation count"))?,
            });
        }

        if ready {
            for (slot, (class, hash)) in semantics.iter_mut().zip(SEMANTICS) {
                *slot = registry.lookup(class, hash);
                if slot.is_none() {
                    ready = false;
                    break;
                }
            }
        }

        Ok(Some(Self {
            _readiness: readiness,
            ordinal,
            techniques,
            semantics,
            ready,
        }))
    }
}

static REGISTRATION: Mutex<Option<Registration>> = Mutex::new(None);

fn register(readiness: Arc<EffectReadiness>, semantics: &EffectSemantics) -> Result<bool> {
    let mut slot = REGISTRATION
        .lock()
        .ok()
        .context("ACES registration lock poisoned")?;
    if slot
        .as_ref()
        .is_some_and(|previous| !std::ptr::eq(readiness.catalog(), previous._readiness.catalog()))
    {
        sv_core::startup_guard_log::observe_once("ACES catalog generation", 0, || {
            "postfx_aces registered under a new catalog before retirement; native registration rebuilt".into()
        });
        *slot = None;
    }
    if let Some(previous) = slot.as_mut() {
        // A second registration takes phase 3 and clears the ready byte in
        // 0x02994720. The tables stay allocated until renderer teardown.
        previous.ready = false;
        return Ok(true);
    }
    let Some(binding) = Registration::prepare(readiness, semantics)? else {
        return Ok(false); // The caller preserves the stock missing-effect assertion.
    };
    eprintln!(
        "SkylineVice registered mounted postfx_aces effect {}: selectors {:?}, compute stages {:?}, semantic IDs {:04x?}, ready={}",
        binding.ordinal,
        binding
            .techniques
            .each_ref()
            .map(|technique| technique.as_ref().map(|technique| technique.ordinal)),
        binding
            .techniques
            .each_ref()
            .map(|technique| technique.as_ref().map(|technique| technique.stages)),
        binding.semantics.map(|id| id.map_or(0, SemanticId::value)),
        binding.ready,
    );
    *slot = Some(binding);
    Ok(true)
}

/// A published-catalog miss selects the original lookup and assertion.
/// A pending catalog or validation failure keeps the job from reporting success.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_prepare_startup_postfx_aces() -> u32 {
    effect_bridge_result("startup postfx_aces registration", || {
        let full = full_effects()?;
        if !full.contains_effect(EFFECT_NAME) {
            return Ok(0);
        }
        let readiness = full.prepare_effect(EFFECT_NAME)?;
        Ok(u32::from(register(readiness, full.semantics())?))
    })
    .unwrap_or(2)
}

/// A ready native owner needs a native compute consumer. Keep stock admission
/// for all other owners and states.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_startup_postfx_aces_requires_native_compute() -> u32 {
    REGISTRATION.lock().map_or(2, |slot| {
        u32::from(slot.as_ref().is_some_and(|binding| binding.ready))
    })
}

/// Call from the stock teardown alongside the original owner cleanup.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_postfx_aces() {
    if let Ok(mut slot) = REGISTRATION.lock() {
        *slot = None;
    }
}
