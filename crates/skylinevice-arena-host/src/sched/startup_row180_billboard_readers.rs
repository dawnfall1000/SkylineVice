//! Row 180 billboard readers after tail B (`startup_row180_tailB.rs`).
//!
//! Tail B leaves the guest effect pointer `0BF20EA8` null, publishes the 32
//! technique selectors, and keeps the unbuilt CPU parameter block `0BF20EB0`.
//! This module owns the later readers of those cells (ELF VA; PE RVA = VA +
//! 0x10000). Evidence is static (private IDA copy, original ELF bytes):
//!
//! * `02524170 (effect, selector, class 4, ctxA, ctxB, 0)` is the one choke
//!   point for the 16 pass lookups in `02523E90` and the 4 in `02524220`
//!   (all read `0BF20EA8`). It calls `AppendRetailGraphicsRecipeStageRows`
//!   (`08541150`), which walks `[effect+0xC98/0xC68/0xC70/0xC78]` and interns
//!   pass rows. With a null effect that is a null dereference. Native: consume
//!   the retained FXDB effect (same `full_effects().prepare_effect` owner the
//!   hair/BVH declarations use), resolve the technique ordinal's passes, and
//!   record a pipeline-warm request. Selector `FF` is the stock zero-row case.
//! * `0134F931` (frame job `0134EF90`, registered by `019174A0`) binds the
//!   technique's pass object into the draw context (`[ctx+0x10]`,
//!   `[ctx+0x12198]`). Empty frame (`[0BF2AF84] == 0`): the binding has no
//!   observable consumer, so it is skipped (rejoin `0134FB9C`, the stock
//!   command-space reservation is kept). Non-empty: focused trap.
//! * `06349DF5` (`063487D0` draw translator) and `063F5A13` (`063F4480`,
//!   flag-gated by `[0BDB7AE3]`) bind pass objects into console command
//!   contexts; no native emitter exists yet, so reaching them traps (stock
//!   would fault on the null effect).
//! * `0699E79E` (`0699D430` retire): the stock destructor `02C286B0` reads
//!   `[block+0x28]`, which neither the allocator (`0006B700`) nor the
//!   constructor (`084E3B40`, writes only `+0x30`/`+0x3a`) initialises; the
//!   builder `03949320` is skipped by tail B, so the call is skipped while the
//!   native flag is set. The block is still freed and the cell nulled.
//! * `063F66FC` (`063F6350`) only copies the `0BF20EB0` pointer into CPU draw
//!   records and is left stock.

use crate::startup_guard_log::effect_bridge_result;
use crate::sched::effect_services::full_effects;
use super::startup_row180_tailB::{EFFECT, skylinevice_row180_tailb_native};
use crate::startup_effect_readiness::{EffectReadiness, EffectReadinessEntry};
use anyhow::{Context, Result, bail, ensure};
use std::collections::BTreeSet;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

const PE_SHIFT: usize = 0x10000;
const EFFECT_CELL: usize = 0x0bf2_0ea8;
static BLOCK_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180BillboardReadersBlockCell"));
/// Selector byte read by `063F5A1A`.
static AS_SELECTOR_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180BillboardReadersAsSelectorCell"));
const MISSING: u8 = u8::MAX;
const WARM_CLASS: u32 = 4;
const WARM_CAP: usize = 4096;

pub(crate) const SITE_WARM: u32 = 1;
pub(crate) const SITE_BIND: u32 = 2;
pub(crate) const SITE_DRAW: u32 = 3;
pub(crate) const SITE_AS_BIND: u32 = 4;
pub(crate) const SITE_RETIRE: u32 = 5;

/// Result of resolving a technique selector against the retained effect.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Plan {
    /// Selector `FF`: stock appends zero rows.
    NoTechnique,
    Technique {
        ordinal: usize,
        passes: usize,
    },
}

pub(crate) fn plan(entry: &EffectReadinessEntry, selector: u8) -> Result<Plan> {
    if selector == MISSING {
        return Ok(Plan::NoTechnique);
    }
    let technique = entry
        .techniques
        .get(usize::from(selector))
        .with_context(|| {
            format!("billboard selector {selector:#04x} is outside the technique list")
        })?;
    ensure!(
        technique.ordinal == usize::from(selector) && technique.passes.end <= entry.passes.len(),
        "billboard technique {selector:#04x} has inconsistent pass links"
    );
    Ok(Plan::Technique {
        ordinal: technique.ordinal,
        passes: technique.passes.len(),
    })
}

#[derive(Default)]
struct State {
    image: usize,
    readiness: Option<Arc<EffectReadiness>>,
    warm: BTreeSet<(u8, u32, u64, u64)>,
    bound_empty: u64,
    retired: u64,
}

static STATE: Mutex<State> = Mutex::new(State {
    image: 0,
    readiness: None,
    warm: BTreeSet::new(),
    bound_empty: 0,
    retired: 0,
});

/// Admission shared by every site: the tail B flag is set and the guest effect
/// pointer is still null (a stock owner would have stored a real pointer).
pub(crate) fn admitted(native: bool, read_cell: impl Fn(usize) -> u64) -> bool {
    native && read_cell(EFFECT_CELL) == 0
}

/// Pure site decision. `selector` and `count` are the values the thunk read
/// from registers/guest cells. Return: 0 stock, 1 native, 2 focused trap.
pub(crate) fn decide(
    entry: &EffectReadinessEntry,
    site: u32,
    selector: u32,
    count: u64,
) -> Result<u32> {
    let selector = u8::try_from(selector).context("billboard selector is not a byte")?;
    let planned = plan(entry, selector);
    match site {
        SITE_WARM => {
            planned?;
            Ok(1)
        }
        SITE_BIND => {
            // Both a valid selector and an empty frame are required.
            ensure!(
                matches!(planned?, Plan::Technique { .. }),
                "billboard bind with no technique selector"
            );
            if count == 0 {
                Ok(1)
            } else {
                bail!("billboard draw batch ({count} records) needs the native emitter")
            }
        }
        SITE_DRAW | SITE_AS_BIND => {
            planned?;
            bail!("billboard pass bind into a console command context needs the native emitter")
        }
        _ => bail!("unknown billboard reader site {site}"),
    }
}

pub(crate) fn caster_effect(image: usize) -> Result<Arc<EffectReadiness>> {
    let mut state = STATE.lock().ok().context("billboard reader lock poisoned")?;
    retained(image as *mut u8, &mut state)
}

fn retained(image: *mut u8, state: &mut State) -> Result<Arc<EffectReadiness>> {
    if let Some(readiness) = &state.readiness {
        ensure!(state.image == image.addr(), "{EFFECT} image changed");
        return Ok(Arc::clone(readiness));
    }
    let full = full_effects()?;
    let readiness = full.prepare_effect(EFFECT)?;
    ensure!(
        std::ptr::eq(readiness.catalog(), full.effect_catalogs()[1]),
        "{EFFECT} did not come from the full FXDB"
    );
    ensure!(
        readiness.effect(EFFECT).is_some(),
        "missing retained {EFFECT}"
    );
    state.image = image.addr();
    state.readiness = Some(Arc::clone(&readiness));
    Ok(readiness)
}

unsafe fn read_cell(image: *mut u8, cell: usize) -> u64 {
    unsafe { image.add(PE_SHIFT + cell).cast::<u64>().read_unaligned() }
}

fn describe(readiness: &EffectReadiness, selector: u8) -> String {
    let Some(entry) = readiness.effect(EFFECT) else {
        return format!("selector {selector:#04x}");
    };
    match entry.techniques.get(usize::from(selector)) {
        Some(t) => format!(
            "selector {selector:#04x} technique `{}` ({} passes)",
            String::from_utf8_lossy(&readiness.catalog().bytes()[t.name.clone()]),
            t.passes.len()
        ),
        None => format!("selector {selector:#04x}"),
    }
}

unsafe fn consume(image: *mut u8, site: u32, a: u64, b: u64, c: u64, d: u64) -> Result<u32> {
    ensure!(!image.is_null(), "missing billboard reader image");
    let native = skylinevice_row180_tailb_native.load(Ordering::Acquire) & 1 != 0;
    if !admitted(native, |cell| unsafe { read_cell(image, cell) }) {
        return Ok(0);
    }
    let mut state = STATE
        .lock()
        .ok()
        .context("billboard reader lock poisoned")?;
    if site == SITE_RETIRE {
        // The unbuilt block has nothing to release; the stock destructor
        // would read its uninitialised `+0x28`. Retire the registry too.
        ensure!(
            unsafe { read_cell(image, (*BLOCK_CELL)) } != 0,
            "billboard parameter block is already gone"
        );
        state.warm.clear();
        state.retired += 1;
        return Ok(1);
    }
    let readiness = retained(image, &mut state)?;
    let entry = readiness
        .effect(EFFECT)
        .context("missing retained effect")?;
    let (selector, count) = match site {
        SITE_WARM => {
            ensure!(b == u64::from(WARM_CLASS), "unexpected recipe class {b}");
            (a, 0)
        }
        SITE_BIND => (a, b),
        SITE_AS_BIND => (
            u64::from(unsafe { read_cell(image, (*AS_SELECTOR_CELL)) } as u8),
            0,
        ),
        _ => (a, 0),
    };
    let result = decide(entry, site, selector as u32, count);
    match &result {
        Ok(_) if site == SITE_WARM => {
            let key = (selector as u8, b as u32, c, d);
            if state.warm.len() < WARM_CAP {
                state.warm.insert(key);
            }
        }
        Ok(_) => state.bound_empty += 1,
        Err(error) => eprintln!(
            "SkylineVice row 180 billboard reader site {site}: {} -> {error:#}",
            describe(&readiness, selector as u8)
        ),
    }
    result
}

/// Registered-pass-warm requests recorded so far (native pipeline cache input).
#[allow(dead_code)]
pub(crate) fn warm_requests() -> Vec<(u8, u32, u64, u64)> {
    STATE
        .lock()
        .map(|state| state.warm.iter().copied().collect())
        .unwrap_or_default()
}

/// Drop the registry (process teardown / tests).
#[allow(dead_code)]
pub(crate) fn clear() {
    if let Ok(mut state) = STATE.lock() {
        *state = State::default();
    }
}

/// Single entry for every thunk. SysV: RDI image, ESI site, RDX/RCX/R8/R9 the
/// site arguments. Return 0 stock replay, 1 native, anything else focused UD2.
///
/// * `SITE_WARM` (02524170 entry, original ESI/EDX/RCX/R8 shifted up by one
///   argument slot): a = selector, b = class (always 4), c = ctxA, d = ctxB.
/// * `SITE_BIND` (0134F931): a = selector byte (R12), b = count (R14D).
/// * `SITE_DRAW` (06349DF5): a = selector byte `[rbp-0xC0]`.
/// * `SITE_AS_BIND` (063F5A13): selector is read from `0BF20ED6`.
/// * `SITE_RETIRE` (0699E79E): no arguments.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_billboard_reader(
    image: *mut u8,
    site: u32,
    a: u64,
    b: u64,
    c: u64,
    d: u64,
) -> u32 {
    effect_bridge_result("row 180 billboard reader", || unsafe {
        consume(image, site, a, b, c, d)
    })
    .unwrap_or(2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_effect_readiness::{PassReadiness, PassStages, StageId, TechniqueReadiness};

    fn entry(techniques: usize) -> EffectReadinessEntry {
        let stage = StageId {
            family: 0,
            ordinal: 0,
        };
        EffectReadinessEntry {
            ordinal: 0,
            name: 0..0,
            local_stages: std::array::from_fn(|_| Vec::new()),
            side_records: Vec::new(),
            techniques: (0..techniques)
                .map(|ordinal| TechniqueReadiness {
                    ordinal,
                    word: 0,
                    name: 0..0,
                    passes: ordinal..ordinal + 1,
                })
                .collect(),
            passes: (0..techniques)
                .map(|ordinal| PassReadiness {
                    ordinal,
                    stages: PassStages::Compute(stage),
                    record: 0..0,
                    side_indices: [None; 4],
                })
                .collect(),
        }
    }

    #[test]
    fn plan_resolves_ordinals() {
        let e = entry(3);
        assert_eq!(plan(&e, 0xff).unwrap(), Plan::NoTechnique);
        assert_eq!(
            plan(&e, 2).unwrap(),
            Plan::Technique {
                ordinal: 2,
                passes: 1
            }
        );
        assert!(plan(&e, 3).is_err());
        assert!(plan(&entry(0), 0).is_err());
    }

    #[test]
    fn warm_accepts_valid_and_missing_selectors() {
        let e = entry(4);
        assert_eq!(decide(&e, SITE_WARM, 0xff, 0).unwrap(), 1);
        assert_eq!(decide(&e, SITE_WARM, 3, 0).unwrap(), 1);
        assert!(decide(&e, SITE_WARM, 9, 0).is_err());
        assert!(decide(&e, SITE_WARM, 0x100, 0).is_err());
    }

    #[test]
    fn bind_is_native_only_for_empty_frames() {
        let e = entry(4);
        assert_eq!(decide(&e, SITE_BIND, 2, 0).unwrap(), 1);
        assert!(decide(&e, SITE_BIND, 2, 1).is_err());
        assert!(decide(&e, SITE_BIND, 0xff, 0).is_err());
    }

    #[test]
    fn console_command_binds_always_trap_after_validation() {
        let e = entry(4);
        assert!(decide(&e, SITE_DRAW, 1, 0).is_err());
        assert!(decide(&e, SITE_AS_BIND, 1, 0).is_err());
        assert!(decide(&e, 99, 1, 0).is_err());
    }

    #[test]
    fn admission_needs_flag_and_null_effect() {
        assert!(admitted(true, |_| 0));
        assert!(!admitted(false, |_| 0));
        assert!(!admitted(true, |cell| if cell == EFFECT_CELL {
            0x1000
        } else {
            0
        }));
    }
}
