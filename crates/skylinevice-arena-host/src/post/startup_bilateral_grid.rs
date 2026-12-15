//! Row 179's independent BilateralGrid declaration at ELF 02995887.

use sv_core::startup_guard_log::effect_bridge_result;
use crate::startup_post_services::full_effects;
use sv_effects::startup_effect_db::name_hash;
use sv_effects::startup_effect_readiness::{EffectReadiness, PassReadiness, PassStages};
use sv_effects::startup_effect_semantics::{EffectSemantics, SemanticId};
use anyhow::{Context, Result, ensure};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const EFFECT: &str = "BilateralGrid";
const TECHNIQUE: u32 = 0xe243_3728;
static STOCK_EFFECT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| (sv_core::sym!("BilateralGridGlobal0B3CED18") + 0x10000));
static STOCK_RECEIVER_EFFECT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| (sv_core::sym!("BilateralGridGlobal0B3CED80") + 0x10000));
static PHASE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| (sv_core::sym!("ArenaAttachGlobal1063") + 0x10000));
static READY: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| (sv_core::sym!("BilateralGridGlobal0B3CED90") + 0x10000));

const ADMITTED: u32 = 2;
const REJECTED: u32 = 3;

// Required insertion order after 029958D6's technique registration.
const BINDINGS: [(u8, u32); 5] = [
    (3, 0xcf4e_9150),
    (0, 0x978f_d5dd),
    (0, 0x8c7d_cc95),
    (0, 0xe867_6fc2),
    (1, 0x65e2_ff90),
];

#[allow(dead_code)] // Consumed by the separately guarded compute producer.
pub(crate) struct BilateralGrid {
    readiness: Arc<EffectReadiness>,
    technique: Option<usize>,
    pub(crate) bindings: [Option<SemanticId>; BINDINGS.len()],
}

impl BilateralGrid {
    pub(crate) fn selection(&self) -> Result<(Arc<EffectReadiness>, usize)> {
        ensure!(self.admitted(), "BilateralGrid registration incomplete");
        Ok((Arc::clone(&self.readiness), self.technique.context("no grid technique")?))
    }

    fn prepare(readiness: Arc<EffectReadiness>, semantics: &EffectSemantics) -> Result<Self> {
        let effect = readiness
            .effect(EFFECT)
            .context("missing mounted BilateralGrid")?;
        let bytes = readiness.catalog().bytes();
        let technique = effect
            .techniques
            .iter()
            .find(|row| name_hash(&bytes[row.name.clone()]) == TECHNIQUE);
        if let Some(row) = technique {
            let pass = effect
                .pass(row.ordinal, 0)
                .context("missing BilateralGrid pass")?;
            ensure!(
                row.passes.len() == 1 && matches!(pass.stages, PassStages::Compute(_)),
                "BilateralGrid compute pass contract changed"
            );
        }
        let technique = technique.map(|row| row.ordinal);
        let mut bindings = [None; BINDINGS.len()];
        if technique.is_some() {
            for (slot, (class, hash)) in bindings.iter_mut().zip(BINDINGS) {
                let Some(id) = semantics.lookup(class, hash) else {
                    break;
                };
                *slot = Some(id);
            }
        }
        Ok(Self {
            readiness,
            technique,
            bindings,
        })
    }

    fn admitted(&self) -> bool {
        self.technique.is_some() && self.bindings.iter().all(Option::is_some)
    }

    #[allow(dead_code)] // Consume only an admitted owner from bilateral_grid.
    pub(crate) fn pass(&self) -> Option<(&EffectReadiness, &PassReadiness)> {
        let pass = self.readiness.effect(EFFECT)?.pass(self.technique?, 0)?;
        Some((&self.readiness, pass))
    }
}

struct Publication {
    image: usize,
    receiver: Arc<BilateralGrid>,
    phase: u32,
}

static OWNER: Mutex<Option<Publication>> = Mutex::new(None);

/// Read before the first stock binding-table access at 0384868A.
#[unsafe(no_mangle)]
pub static skylinevice_startup_bilateral_grid_native: AtomicU8 = AtomicU8::new(0);

#[allow(dead_code)]
pub(crate) fn bilateral_grid(image: usize) -> Result<Option<Arc<BilateralGrid>>> {
    let active = OWNER
        .lock()
        .ok()
        .context("BilateralGrid owner lock poisoned")?;
    let Some(publication) = active.as_ref() else {
        return Ok(None);
    };
    ensure!(
        publication.image == image,
        "BilateralGrid title image changed"
    );
    Ok((publication.phase == ADMITTED).then(|| Arc::clone(&publication.receiver)))
}

/// 0 runs the original lookup and null path at 02995887..02995896.
/// 1 and 3 resume the 02995979 epilogue with AL=1 and AL=0 respectively.
/// 2 reports a failed native prerequisite.
///
/// # Safety
/// The byte-checked bridge supplies the mapped ELF base with writable
/// B3CED88 and B3CED90 at the original call.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_bilateral_grid(image: *mut u8) -> u32 {
    effect_bridge_result("startup BilateralGrid", || {
        ensure!(!image.is_null(), "missing BilateralGrid title image");
        let mut active = OWNER
            .lock()
            .ok()
            .context("BilateralGrid owner lock poisoned")?;
        let word = |offset| unsafe { image.add(offset).cast::<usize>().read_unaligned() };
        let phase = unsafe { image.add((*PHASE)).cast::<u32>() };
        let prior_phase = unsafe { phase.read_unaligned() };
        if word((*STOCK_EFFECT)) != 0
            || word((*STOCK_RECEIVER_EFFECT)) != 0
            || (active.is_none() && prior_phase != 0)
        {
            if active.is_some() {
                sv_core::startup_guard_log::observe_once("BilateralGrid stock owner beside native", 0, || {
                    "stock effect slots are published while a native owner exists; stock continues".into()
                });
            }
            return Ok(0);
        }
        let full = full_effects()?;
        if !full.contains_effect(EFFECT) {
            if active.is_some() {
                sv_core::startup_guard_log::observe_once("BilateralGrid unmounted beside native", 0, || {
                    "full FXDB no longer lists BilateralGrid; stock lookup continues".into()
                });
            }
            return Ok(0);
        }
        let mounted = full.effect_catalogs()[1];
        if active.as_ref().is_some_and(|publication| {
            publication.image != image.addr()
                || publication.phase != prior_phase
                || !std::ptr::eq(publication.receiver.readiness.catalog(), mounted)
        }) {
            // A new receiver generation without the reset edge: rebuild the native owner.
            sv_core::startup_guard_log::observe_once("BilateralGrid receiver generation", u64::from(prior_phase), || {
                format!("BilateralGrid re-entered with phase {prior_phase} without a reset; native owner rebuilt")
            });
            *active = None;
        }
        let phase_value = if let Some(publication) = active.as_mut() {
            // 02995988 takes phase 3 before the first helper on every reentry.
            publication.phase = REJECTED;
            REJECTED
        } else {
            let readiness = full.prepare_effect(EFFECT)?;
            ensure!(
                std::ptr::eq(readiness.catalog(), mounted),
                "BilateralGrid must come from the full FXDB"
            );
            let receiver = Arc::new(BilateralGrid::prepare(readiness, full.semantics())?);
            let phase = if receiver.admitted() {
                ADMITTED
            } else {
                REJECTED
            };
            *active = Some(Publication {
                image: image.addr(),
                receiver,
                phase,
            });
            phase
        };
        let admitted = phase_value == ADMITTED;
        // The guest tables remain untouched. Publish ownership before the
        // ready byte can admit a frame to the original binding path.
        unsafe { phase.write_unaligned(phase_value) };
        skylinevice_startup_bilateral_grid_native.store(1, Ordering::Release);
        unsafe { image.add((*READY)).write(u8::from(admitted)) };
        Ok(if admitted { 1 } else { 3 })
    })
    .unwrap_or(2)
}

/// 0 is cold, 1 retired, and 2 diagnoses a mismatched reset. Replay the
/// stock call at 0629559B on either successful outcome.
///
/// # Safety
/// The caller supplies the original mapped ELF base at the quiescent
/// BilateralGrid receiver reset. The original 02BBF520 clears the guest phase.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_startup_bilateral_grid(image: *mut u8) -> u32 {
    effect_bridge_result("startup BilateralGrid reset", || {
        ensure!(!image.is_null(), "missing BilateralGrid title image");
        let mut active = OWNER
            .lock()
            .ok()
            .context("BilateralGrid owner lock poisoned")?;
        let Some(publication) = active.as_ref() else {
            return Ok(0);
        };
        let _ = publication;
        unsafe { image.add((*READY)).write(0) };
        let retired = active.take();
        skylinevice_startup_bilateral_grid_native.store(0, Ordering::Release);
        drop(active);
        drop(retired);
        Ok(1)
    })
    .unwrap_or(2)
}
