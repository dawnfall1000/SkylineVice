//! S4 MD-1..MD-4 mechanical lift: the pattern table (data, generated from the ELF by
//! `tools/census/md_lift_patterns.py`) and the driver entry policy.
//!
//! Patterns: P1 post-draw wait/rollover bracket -> nothing; P2 inline class-0/3 bind
//! store (and the `+0xE780` pool clear) -> S3 `bind`/`bind_null`; P3
//! `UpdateCameraConstantBinding` -> S2 CAM; P4 weak-cell `sub_0` -> nothing; P5 renderer
//! call -> native op; P6 TLS cell access -> stays a title-memory access; P7
//! `ctx+0x12110` -> `JobCtx` lane id; G = game-core callee, stays a stock ELF call.
//!
//! The statement-for-statement bodies of MD-1/MD-3/MD-4 (12.2k + 3.4k + 2k pseudo-C
//! lines) are not lifted in this wave. Per S4 MD-3 "until then the thunk at entry logs
//! once `(entry, caller)` and returns (the batch is skipped and counted)":
//! [`skylinevice_md_driver_entry`] is that thunk target.

use std::collections::HashSet;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, PartialOrd, Ord)]
pub(crate) enum Driver {
    /// `002E88C0 ProcessDrawableModelVirtualOperation`.
    MD1,
    /// `002FE400 ProcessRetailMeshVisibilityIndirectByPhase`.
    MD2,
    /// `00309B60 DrawSceneBatchBeforeModelGeometryRun`.
    MD3A,
    /// `00316860 ProcessSceneModelRenderBatches`.
    MD3B,
    /// `0031E420 DrawSceneCarriedModelCandidates`.
    MD4,
}

impl Driver {
    pub(crate) const ALL: [Driver; 5] = [Driver::MD1, Driver::MD2, Driver::MD3A, Driver::MD3B, Driver::MD4];

    pub(crate) const fn entry(self) -> u32 {
        match self {
            Driver::MD1 => 0x002E_88C0,
            Driver::MD2 => 0x002F_E400,
            Driver::MD3A => 0x0030_9B60,
            Driver::MD3B => 0x0031_6860,
            Driver::MD4 => 0x0031_E420,
        }
    }

    /// End (exclusive) from the pseudo-C header.
    pub(crate) const fn end(self) -> u32 {
        match self {
            Driver::MD1 => 0x002E_B080,
            Driver::MD2 => 0x002F_FFE8,
            Driver::MD3A => 0x0031_264A,
            Driver::MD3B => 0x0031_CB36,
            Driver::MD4 => 0x0032_2D74,
        }
    }

    pub(crate) fn from_entry(va: u32) -> Option<Self> {
        Self::ALL.into_iter().find(|d| d.entry() == va)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, PartialOrd, Ord)]
pub(crate) enum Pattern {
    P1,
    P2,
    P3,
    P4,
    P5,
    P6,
    P7,
    G,
}

#[path = "lift_table.rs"]
mod table;
pub(crate) use table::{LIFT_CENSUS, LIFT_SITES};

/// Pattern of a site inside a driver (the lift asks this for every statement it ports).
pub(crate) fn pattern_at(site: u32) -> Option<(Driver, Pattern, u32)> {
    LIFT_SITES.binary_search_by_key(&site, |row| row.0).ok().map(|i| (LIFT_SITES[i].1, LIFT_SITES[i].2, LIFT_SITES[i].3))
}

/// What a pattern becomes natively.
pub(crate) fn native_action(pattern: Pattern) -> &'static str {
    match pattern {
        Pattern::P1 => "nothing (post-draw wait/rollover bracket is console)",
        Pattern::P2 => "S3 BindTables::bind / bind_null (inline class-0/3 store, pool clear)",
        Pattern::P3 => "S2 CAM update_camera_constants",
        Pattern::P4 => "nothing (weak cell)",
        Pattern::P5 => "native op (S4 DW/DS/MP/CN entries)",
        Pattern::P6 => "title TLS memory access at the same program point",
        Pattern::P7 => "JobCtx lane id",
        Pattern::G => "stock ELF call (game core)",
    }
}

pub(crate) fn census(driver: Driver, pattern: Pattern) -> u32 {
    LIFT_CENSUS.iter().find(|(d, p, _)| *d == driver && *p == pattern).map_or(0, |row| row.2)
}

static SKIPPED: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];
static LOGGED: Mutex<Option<HashSet<(u32, u64)>>> = Mutex::new(None);

/// Skipped batches per driver since start.
pub(crate) fn skipped(driver: Driver) -> u64 {
    SKIPPED[driver as usize].load(Ordering::Relaxed)
}

/// Entry-thunk policy of the unported drivers: count, log once per `(entry, caller)`, return
/// 1 (the stock body is not entered; the caller continues after the call).
pub(crate) fn driver_entry(entry: u32, caller: u64) -> u32 {
    let Some(driver) = Driver::from_entry(entry) else {
        eprintln!("SkylineVice native geometry: driver thunk for unknown entry {entry:08X}");
        return 1;
    };
    SKIPPED[driver as usize].fetch_add(1, Ordering::Relaxed);
    let mut guard = LOGGED.lock().unwrap_or_else(|p| p.into_inner());
    if guard.get_or_insert_with(HashSet::new).insert((entry, caller)) {
        eprintln!(
            "SkylineVice native geometry: {driver:?} {entry:08X} from caller {caller:#x} is not lifted yet (S4 MD-3 rule): batch skipped, model geometry on this path is not drawn"
        );
    }
    1
}

/// Thunk target for the installer at the driver entries (`rdi` = entry VA, `rsi` = return address).
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_md_driver_entry(entry: u32, caller: u64) -> u32 {
    driver_entry(entry, caller)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(driver: Driver, pattern: Pattern, target: u32) -> usize {
        LIFT_SITES.iter().filter(|r| r.1 == driver && r.2 == pattern && r.3 == target).count()
    }

    #[test]
    fn md_lift_census_matches_s4() {
        // S4 MD-3: 9 / 6 RolloverRendererCommandContext calls; P2 = 12+6 / 8+4 inline
        // stores + pool clears; UpdateCameraConstantBinding x3 / x2; ctx+0x12110 reads 3 / 2.
        const ROLLOVER: u32 = 0x011F_7180;
        assert_eq!((count(Driver::MD3A, Pattern::P1, ROLLOVER), count(Driver::MD3B, Pattern::P1, ROLLOVER)), (9, 6));
        assert_eq!((count(Driver::MD3A, Pattern::P2, 0), count(Driver::MD3B, Pattern::P2, 0)), (12, 8));
        assert_eq!((count(Driver::MD3A, Pattern::P2, 0xE780), count(Driver::MD3B, Pattern::P2, 0xE780)), (6, 4));
        assert_eq!((census(Driver::MD3A, Pattern::P3), census(Driver::MD3B, Pattern::P3)), (3, 2));
        assert_eq!((census(Driver::MD3A, Pattern::P7), census(Driver::MD3B, Pattern::P7)), (3, 2));
        // S4 MD-1: 4 post-draw wait/rollover brackets.
        assert_eq!(count(Driver::MD1, Pattern::P1, ROLLOVER), 4);
        // MD-2's two console imports (DrawIndirect 08F69150, SetBaseIndirectArgs 08F69180) are P5.
        assert_eq!(count(Driver::MD2, Pattern::P5, 0x08F6_9150), 1);
        assert_eq!(count(Driver::MD2, Pattern::P5, 0x08F6_9180), 1);
        for agc in [0x08F6_9150, 0x08F6_9180, 0x08F6_8F60] {
            assert!(LIFT_SITES.iter().filter(|r| r.3 == agc).all(|r| r.2 == Pattern::P5), "{agc:08X}");
        }
    }

    #[test]
    fn table_is_sorted_and_inside_its_drivers() {
        assert!(LIFT_SITES.windows(2).all(|w| w[0].0 < w[1].0));
        for (site, driver, _, _) in LIFT_SITES.iter() {
            assert!((driver.entry()..driver.end()).contains(site), "{site:08X} outside {driver:?}");
        }
        let census_total: u32 = LIFT_CENSUS.iter().map(|r| r.2).sum();
        assert_eq!(census_total as usize, LIFT_SITES.len());
    }

    #[test]
    fn renderer_calls_are_p5_and_camera_is_p3() {
        let p5: Vec<u32> = LIFT_SITES.iter().filter(|r| r.2 == Pattern::P5).map(|r| r.3).collect();
        assert!(p5.contains(&0x0031_2A10), "PrepareGeometryMeshletDispatch");
        assert!(p5.contains(&0x0009_B250), "model pass interpreter");
        assert!(LIFT_SITES.iter().filter(|r| r.3 == 0x0196_D630).all(|r| r.2 == Pattern::P3));
        let (site, driver, _, _) = LIFT_SITES.iter().copied().find(|r| r.2 == Pattern::P1).unwrap();
        assert_eq!(pattern_at(site), Some((driver, Pattern::P1, LIFT_SITES.iter().find(|r| r.0 == site).unwrap().3)));
        assert!(pattern_at(0).is_none());
    }

    #[test]
    fn entry_policy_counts_and_returns() {
        let before = skipped(Driver::MD4);
        assert_eq!(driver_entry(0x0031_E420, 0x0634_4070), 1);
        assert_eq!(driver_entry(0x0031_E420, 0x0634_4070), 1);
        assert_eq!(skipped(Driver::MD4), before + 2);
        assert_eq!(Driver::from_entry(0x0030_9B60), Some(Driver::MD3A));
        assert!(native_action(Pattern::P1).starts_with("nothing"));
    }
}
