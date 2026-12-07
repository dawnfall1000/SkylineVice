//! Row 189 vehicle-cut readers: coverage table, opt-in and the shared gate guard
//! (`target/handoff-row189-readers.md`). ELF VAs; PE RVA = VA + 0x10000.
//!
//! Outputs of the vehicle cuts (`startup_row189_rest`): the typed
//! `VehicleConfiguration`, the retained interned key, and a skipped stock warmup
//! registration. The stock cells `AAE2448` (pass id) and `AAE244C` (color state id)
//! stay stock-written, and their only engine readers are `03257CBC` / `03257D4C`
//! in the scene batch draw `03256CB0`. IDA flow-chart reachability (private copy of
//! retail.i64) proves that those two sites, the vehicle block of the draw, and
//! `08217F40` (`03257F31`/`03257F3E`) are reachable only through the nonzero edge of
//! `03257B2E: cmp dword [0D65C1C4], 0; jz 03258012`. That cell is the count of the
//! vehicle interior list `0D65C1C0`, which `0627EB70` clears each frame and fills
//! only with visible world objects of material kind 4.
//!
//! Therefore a single guard at the gate covers every reader of the cut outputs:
//! count 0 (startup, empty frame, any scene without a visible vehicle interior)
//! replays stock; count != 0 with native vehicle cuts active is a focused stop
//! because the vehicle draw itself (`03256CB0` rows, `025D...` registrations,
//! context `+0x12228`) is not lowered. The cuts are inert unless this module's
//! opt-in is satisfied, so arming them in the installer is safe.
//!
//! Status protocol for the gate bridge: 0 stock, 2 focused stop.

#![allow(dead_code)]

use std::sync::atomic::{AtomicU64, Ordering};

pub(crate) const STOCK: u32 = 0;
pub(crate) const STOP: u32 = 2;

const SHIFT: usize = 0x10000;
pub(crate) static SITE_GATE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row189ReadersGate"));
/// Vehicle interior list `D65C1C0 {capacity, count, ptr}`: the gate compares `count`.
pub(crate) static LIST_COUNT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row189ReadersListCount"));
pub(crate) const OPT_IN_ENV: &str = "SKYLINEVICE_ROW189_VEHICLE_CUTS";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Coverage {
    /// The guard thunk itself (byte-checked, patched by the installer).
    Guard,
    /// Reachable only through the nonzero edge of the guard (IDA flow chart).
    GatedByGuard,
    /// Argument builder of the warmup; admitted only by the cut's exact contract.
    CutContract,
    /// Reads the stock list/cells, not a cut output, and replays stock unchanged.
    IndependentOfCuts,
    /// A reader of a cut output with no guard; keeps the opt-in off.
    Uncovered,
}

/// (ELF VA, role, coverage). Every reader of `AAE2448` / `AAE244C` found by IDA
/// and by an independent RIP-relative byte scan of the ELF.
pub(crate) static READERS: std::sync::LazyLock<[(usize, &str, Coverage); 12]> = std::sync::LazyLock::new(|| [
    (sv_core::sym!("Row189ReadersGate"), "gate: cmp [D65C1C4],0 / jz 03258012", Coverage::Guard),
    (sv_core::sym!("Row189ReadersChecksAnchor5"), "03256CB0 reads pass id AAE2448", Coverage::GatedByGuard),
    (sv_core::sym!("Row189VehicleDepthStateRuntimeRead"), "03256CB0 reads color state AAE244C -> ctx+12228, dirty 20", Coverage::GatedByGuard),
    (sv_core::sym!("Row189ReadersChecksAnchor7"), "08217F40(pass,4) vehicle list publish", Coverage::GatedByGuard),
    (sv_core::sym!("Row189ReadersChecksAnchor8"), "08217F40(pass,5) vehicle list publish", Coverage::GatedByGuard),
    (sv_core::sym!("Row189VehicleDepthStateWarmupRead"), "03C5CED0 reads AAE244C for the state record", Coverage::CutContract),
    (sv_core::sym!("Row189ReadersChecksAnchor10"), "03C5CED0 reads AAE2448 for the pass argument", Coverage::CutContract),
    (sv_core::sym!("Row189ReadersChecksAnchor11"), "820AE0 list-count test (batch draw)", Coverage::IndependentOfCuts),
    (sv_core::sym!("Row189ReadersChecksAnchor12"), "B7DE20 list-count test (batch draw)", Coverage::IndependentOfCuts),
    (sv_core::sym!("Row189ReadersChecksAnchor13"), "BD5FD0 list-count test (batch draw)", Coverage::IndependentOfCuts),
    (sv_core::sym!("Row189ReadersChecksAnchor14"), "BD5FD0 list-count test (batch draw)", Coverage::IndependentOfCuts),
    (sv_core::sym!("Row189ReadersChecksAnchor15"), "627EB70 list append (producer, stock)", Coverage::IndependentOfCuts),
]);

pub(crate) fn coverage_complete() -> bool {
    READERS.iter().all(|&(_, _, c)| c != Coverage::Uncovered)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Enablement {
    Enabled,
    OptInMissing,
    ReaderUncovered,
    GuardNotInstalled,
}

/// Pure decision, separately testable.
pub(crate) fn decide(opt_in: bool, coverage: bool, guard_patched: bool) -> Enablement {
    if !opt_in {
        Enablement::OptInMissing
    } else if !coverage {
        Enablement::ReaderUncovered
    } else if !guard_patched {
        Enablement::GuardNotInstalled
    } else {
        Enablement::Enabled
    }
}

fn opt_in() -> bool {
    std::env::var(OPT_IN_ENV).is_ok_and(|v| v == "1")
}

/// The installer replaces the 13-byte stock `83 3D disp32 00 0F 84 rel32` with a JMP.
fn guard_patched(image: usize) -> bool {
    if image == 0 {
        return false;
    }
    let at = image + SHIFT + *SITE_GATE;
    unsafe { (at as *const u8).read_volatile() == 0xe9 }
}

pub(crate) fn enablement(image: usize) -> Enablement {
    decide(opt_in(), coverage_complete(), guard_patched(image))
}

/// Gate for `startup_row189_rest`'s vehicle bridges: false replays stock.
pub(crate) fn vehicle_cuts_enabled(image: usize) -> bool {
    enablement(image) == Enablement::Enabled
}

static GATE_CLEAR: AtomicU64 = AtomicU64::new(0);
static GATE_SEEN: AtomicU64 = AtomicU64::new(0);

/// (frames with an empty vehicle list, frames with a nonempty one).
pub(crate) fn gate_counts() -> (u64, u64) {
    (GATE_CLEAR.load(Ordering::Relaxed), GATE_SEEN.load(Ordering::Relaxed))
}

/// Guard at `03257B2E`. RDI = image, ESI = site. List count 0 replays stock. A
/// nonempty list while native vehicle cuts are retained stops: the vehicle draw
/// is not lowered, and silently running its stock console half is not valid.
///
/// # Safety
/// `image` is the guest image base; the cell is byte-checked by the installer.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row189_readers_gate(image: usize, site: u32) -> u32 {
    if image == 0 || site as usize != *SITE_GATE {
        return STOP;
    }
    let count = unsafe { ((image + SHIFT + *LIST_COUNT) as *const u32).read_volatile() };
    if count == 0 {
        GATE_CLEAR.fetch_add(1, Ordering::Relaxed);
        return STOCK;
    }
    GATE_SEEN.fetch_add(1, Ordering::Relaxed);
    if crate::startup_row189_rest::vehicle_configuration(image).is_some() {
        eprintln!(
            "SkylineVice row 189: vehicle interior list has {count} entries while the native \
             vehicle cuts are active; the vehicle draw is not lowered (stop)"
        );
        return STOP;
    }
    STOCK
}
