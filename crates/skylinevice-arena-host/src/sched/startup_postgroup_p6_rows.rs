//! P6 census owner: the post-row-180 scheduler rows and the counted-group drain
//! (target/handoff-census-p6.md). ELF VAs; PE RVA = VA + 0x10000.
//!
//! Static facts from the retail ELF (registrars `037977 30`, `0379A3C0`,
//! `0379D040`, `03798350`, `0379B700`, `041CC060`; scheduler worker `08ABEE10`):
//!
//! * Row callbacks are ordered by registered dependency edges, not by index.
//!   `AddRetailStartupSchedulerDependencyEdge(new, looked_up_by_hash, 1)` appends
//!   the earlier row to the new row's list; the worker (`08ABEE10`) retires a row
//!   at `RetireRetailStartupSchedulerRow` (`08ABF07C`) and then performs the
//!   counted decrement `lock dec dword [S+0xB0]` at `08ABF0A2`.
//! * Rows 182 and 186 read process-wide cells that only row 181's body
//!   publishes: `[0D6FFD90]` (`03F63550`, from `0699CAA8`) and `[0CB25F88]`
//!   (`059AB778`, from `0699CAA3`). Without the registered edge both rows would
//!   fault on a null base, so the edge is the contract this owner checks.
//!
//! The owner is observe-only. One cut at `08ABF0A2` replays the original locked
//! decrement; the callback receives the row and scheduler (callee-saved RBX and
//! R13 of the worker), reads guest cells (plain loads) and records the
//! retirement order under one process-local mutex that is never nested. It never writes guest memory, never changes a register and
//! never delays a row.

use std::fmt::Write as _;
use std::sync::{LazyLock, Mutex};

use crate::startup_postgroup_map::{Guest, PE_SHIFT};

fn scheduler() -> usize {
    sv_core::sym!("MenuWitnessR56MenuA3Operand0DCDBCA0")
} // g_retailStartupScheduler
const S_ROW_COUNT: usize = 0x3C;
const S_ROW_ARRAY: usize = 0x40;
const S_PENDING: usize = 0xB0; // counted remaining rows
const S_COMPLETION_VT: usize = 0x50; // scheduler virtual slot 0x50 (completion hook)
const S_EVENT_COUNT: usize = 0xA8;
const S_EVENT_ARRAY: usize = 0x98;
const ROW_HASH: usize = 0xDC;
const ROW_STATE: usize = 0xF0;
const ROW_PHASE: usize = 0xE0;

/// A process-wide cell published by an earlier row and consumed by a later one.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Cell {
    pub(crate) name: &'static str,
    pub(crate) elf: fn() -> usize,
}

pub(crate) const PED_ARENA: Cell = Cell {
    name: "ped_arena",
    elf: || sv_core::sym!("PostgroupP6RowsPedArena0D6FFD90"),
};
pub(crate) const RIVER_OWNER: Cell = Cell {
    name: "river_owner",
    elf: || sv_core::sym!("PostgroupP6RowsRiverOwner0CB25F88"),
};
pub(crate) const DEFAULT_POOL: Cell = Cell {
    name: "default_pool",
    elf: || sv_core::sym!("PostgroupP6RowsDefaultPool0C982168"),
};

#[derive(Clone, Copy, Debug)]
pub(crate) struct RowSpec {
    pub(crate) index: u16,
    pub(crate) hash: u32,
    pub(crate) callback: u32,
    /// Registered dependency hashes (all of them; only those in `ROWS` can be
    /// checked here, the rest belong to rows that retired before row 180).
    pub(crate) deps: &'static [u32],
    pub(crate) needs: &'static [Cell],
    pub(crate) publishes: &'static [Cell],
}

pub(crate) const H180: u32 = 0x3E45_9916;
pub(crate) const H181: u32 = 0x2F43_35A5;
pub(crate) const H183: u32 = 0x8512_CC92;
pub(crate) const H188: u32 = 0x64F9_373C;

/// Static registration graph of the nine rows pending in the r12 snapshot.
pub(crate) static ROWS: LazyLock<[RowSpec; 9]> = LazyLock::new(|| [
    RowSpec {
        index: 180,
        hash: H180,
        callback: sv_core::sym!("RunRetailWeatheringStartupWorker") as u32,
        deps: &[],
        needs: &[],
        publishes: &[],
    },
    // 037977 30: 198352B0, 3E459916, A599B5CB, 36CC186C.
    RowSpec {
        index: 181,
        hash: H181,
        callback: sv_core::sym!("RunRetailDeferredMirrorStartupWorker") as u32,
        deps: &[0x1983_52B0, H180, 0xA599_B5CB, 0x36CC_186C],
        needs: &[],
        publishes: &[PED_ARENA, RIVER_OWNER],
    },
    RowSpec {
        index: 182,
        hash: 0xADCF_CF9E,
        callback: sv_core::sym!("RunRetailStartupJobADCFCF9E") as u32,
        deps: &[H181],
        needs: &[PED_ARENA],
        publishes: &[DEFAULT_POOL],
    },
    // 041CC060 inlines the edge to 2F4335A5 (lookup at 041CC6A0..6D8).
    RowSpec {
        index: 183,
        hash: H183,
        callback: sv_core::sym!("RunRetailModeTwoCameraListStartupWorker") as u32,
        deps: &[H181],
        needs: &[],
        publishes: &[],
    },
    // 0379B700: edges to 2F4335A5 (0379B761) and 8512CC92 (0379B7A9).
    RowSpec {
        index: 184,
        hash: 0xEB55_43D3,
        callback: sv_core::sym!("CompleteRetailMetadataStoreStreamingRecord") as u32,
        deps: &[H181, H183],
        needs: &[],
        publishes: &[],
    },
    RowSpec {
        index: 186,
        hash: 0x096E_AB44,
        callback: sv_core::sym!("RunRetailStartupJob096EAB44") as u32,
        deps: &[H181],
        needs: &[RIVER_OWNER],
        publishes: &[],
    },
    // 03798350: 5FDC36D5, F800FF29, 038ACC24, 3E459916.
    RowSpec {
        index: 188,
        hash: H188,
        callback: sv_core::sym!("RunRetailVfxProjectedDecalStartupWorker") as u32,
        deps: &[0x5FDC_36D5, 0xF800_FF29, 0x038A_CC24, H180],
        needs: &[],
        publishes: &[],
    },
    // 03798350: edge to the row it just registered (188, RBX) and 2F4335A5.
    RowSpec {
        index: 189,
        hash: 0x35EA_EE1E,
        callback: sv_core::sym!("RunRetailStartupJob35EAEE1E") as u32,
        deps: &[H188, H181],
        needs: &[],
        publishes: &[],
    },
    // 041E0D60 registers it without any edge; the job is enqueued by the callback itself.
    RowSpec {
        index: 252,
        hash: 0xA3EB_99CC,
        callback: sv_core::sym!("WitnessR36C2WitnessRow252EnqueueGate19") as u32,
        deps: &[],
        needs: &[],
        publishes: &[],
    },
]);

pub(crate) fn spec_for(hash: u32) -> Option<&'static RowSpec> {
    ROWS.iter().find(|r| r.hash == hash)
}

fn va(image: usize, elf: usize) -> usize {
    image + PE_SHIFT + elf
}

/// Rows whose registered dependencies (among the tracked rows) are all in `done`.
pub(crate) fn ready(done: &[u32]) -> Vec<u16> {
    ROWS.iter()
        .filter(|r| !done.contains(&r.hash))
        .filter(|r| {
            r.deps
                .iter()
                .filter(|d| ROWS.iter().any(|x| x.hash == **d))
                .all(|d| done.contains(d))
        })
        .map(|r| r.index)
        .collect()
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Retire {
    pub(crate) index: Option<u32>,
    pub(crate) hash: u32,
    pub(crate) tracked: bool,
    pub(crate) order: usize,
    pub(crate) pending_before: Option<u32>,
    /// Tracked dependencies that had not retired before this row did.
    pub(crate) missing_deps: Vec<u32>,
    /// Cells this row consumes that read as null at retirement (it would have faulted).
    pub(crate) null_needs: Vec<&'static str>,
    pub(crate) cells: Vec<(&'static str, Option<u64>)>,
    /// `pending_before == 1`: this retirement drains the counted group.
    pub(crate) last: bool,
    pub(crate) phase: Option<u8>,
    pub(crate) state: Option<u32>,
}

#[derive(Default)]
pub(crate) struct Ledger {
    done: Vec<u32>,
    retired: usize,
}

impl Ledger {
    /// Reads guest memory only; the caller serialises `Ledger` updates and holds
    /// no lock while the guest is read.
    pub(crate) fn retire(
        &mut self,
        g: &dyn Guest,
        image: usize,
        row: usize,
        sched: usize,
    ) -> Retire {
        let hash = g.u32(row + ROW_HASH).unwrap_or(0);
        let pending_before = g.u32(sched + S_PENDING);
        let spec = spec_for(hash);
        let index = row_index(g, sched, row);
        self.retired += 1;
        let mut r = Retire {
            index,
            hash,
            tracked: spec.is_some(),
            order: self.retired,
            pending_before,
            last: pending_before == Some(1),
            phase: g.u8(row + ROW_PHASE),
            state: g.u32(row + ROW_STATE),
            ..Retire::default()
        };
        if let Some(s) = spec {
            r.missing_deps = s
                .deps
                .iter()
                .copied()
                .filter(|d| ROWS.iter().any(|x| x.hash == *d) && !self.done.contains(d))
                .collect();
            for c in s.needs {
                if g.u64(va(image, (c.elf)())).unwrap_or(0) == 0 {
                    r.null_needs.push(c.name);
                }
            }
            for c in s.publishes {
                r.cells.push((c.name, g.u64(va(image, (c.elf)()))));
            }
            self.done.push(hash);
        }
        r
    }
}

fn row_index(g: &dyn Guest, sched: usize, row: usize) -> Option<u32> {
    let count = g.u32(sched + S_ROW_COUNT)?.min(1024);
    let array = g.u64(sched + S_ROW_ARRAY)? as usize;
    (0..count).find(|i| g.u64(array + *i as usize * 8) == Some(row as u64))
}

impl Retire {
    fn describe(&self) -> String {
        let mut s = format!(
            "order={} idx={} hash={:#010x} tracked={} pending_before={}",
            self.order,
            self.index.map_or("?".into(), |i| i.to_string()),
            self.hash,
            self.tracked,
            self.pending_before.map_or("?".into(), |p| p.to_string()),
        );
        if !self.missing_deps.is_empty() {
            let _ = write!(
                s,
                " ORDER_VIOLATION missing_deps={:08x?}",
                self.missing_deps
            );
        }
        if !self.null_needs.is_empty() {
            let _ = write!(s, " NULL_CONSUMED_CELL={:?}", self.null_needs);
        }
        for (n, v) in &self.cells {
            match v {
                Some(v) => {
                    let _ = write!(s, " {n}={v:#x}");
                }
                None => {
                    let _ = write!(s, " {n}=?");
                }
            }
        }
        if self.last {
            s.push_str(" GROUP_DRAINED");
        }
        s
    }
}

/// What the scheduler does right after the last counted retirement
/// (`08ABF100..08ABF156`): the completion virtual (slot 0x50, skipped while it is
/// still `nullsub_1`) and one decrement per registered event counter, setting
/// event bit 1 when a counter was at `0x80000001`.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Drain {
    pub(crate) completion_slot: Option<u64>,
    pub(crate) event_counters: Option<u32>,
}

pub(crate) fn drain_receipt(g: &dyn Guest, sched: usize) -> Drain {
    let vt = g.u64(sched).unwrap_or(0) as usize;
    Drain {
        completion_slot: (vt != 0).then(|| g.u64(vt + S_COMPLETION_VT)).flatten(),
        event_counters: g
            .u32(sched + S_EVENT_COUNT)
            .filter(|_| g.u64(sched + S_EVENT_ARRAY).is_some()),
    }
}

struct Live;

impl Guest for Live {
    fn read(&self, addr: usize, out: &mut [u8]) -> bool {
        if addr < 0x10000 {
            return false;
        }
        unsafe { std::ptr::copy_nonoverlapping(addr as *const u8, out.as_mut_ptr(), out.len()) };
        true
    }
}

static LEDGER: LazyLock<Mutex<Ledger>> = LazyLock::new(|| Mutex::new(Ledger::default()));

/// Observe-only cut at `08ABF0A2` (`lock dec dword [rbx+0B0h]`), before the
/// decrement. `row` is the worker's R13, `sched` its RBX. Always returns 0; the
/// thunk then replays the locked decrement so the title observes nothing.
///
/// # Safety
/// `image` is the retail image base; `row` and `sched` are the worker's live
/// callee-saved registers at the cut.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_postgroup_p6_row_retire(
    image: usize,
    site: u32,
    row: usize,
    sched: usize,
) -> u32 {
    if image == 0 || site != sv_core::sym!("PostgroupP6RowsSite") as u32 || row == 0 || sched == 0 {
        return 0;
    }
    // Lock audit: LEDGER is process-local and never nested. While it is held only
    // plain guest loads run (no engine call, no Vulkan, no logging); the eprintln!
    // below happens after the guard is dropped. A row worker therefore waits on
    // this mutex only for the other workers' few loads.
    let probe = Retire {
        hash: Live.u32(row + ROW_HASH).unwrap_or(0),
        ..Retire::default()
    };
    let wanted = spec_for(probe.hash).is_some() || Live.u32(sched + S_PENDING) == Some(1);
    let r = {
        let mut ledger = LEDGER.lock().unwrap_or_else(|p| p.into_inner());
        ledger.retire(&Live, image, row, sched)
    };
    if wanted || r.order <= 3 {
        eprintln!("SkylineVice postgroup p6 row-retire: {}", r.describe());
    }
    if r.last {
        let d = drain_receipt(&Live, sched);
        let expected = Live.u64(va(image, scheduler()));
        eprintln!(
            "SkylineVice postgroup p6 group-drain: completion_slot={:#x?} event_counters={:?} sched_matches_global={}",
            d.completion_slot,
            d.event_counters,
            expected == Some(sched as u64)
        );
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct Fake(HashMap<usize, u8>);
    impl Fake {
        fn put(&mut self, a: usize, b: &[u8]) {
            for (i, v) in b.iter().enumerate() {
                self.0.insert(a + i, *v);
            }
        }
        fn put32(&mut self, a: usize, v: u32) {
            self.put(a, &v.to_le_bytes());
        }
        fn put64(&mut self, a: usize, v: u64) {
            self.put(a, &v.to_le_bytes());
        }
    }
    impl Guest for Fake {
        fn read(&self, addr: usize, out: &mut [u8]) -> bool {
            for (i, o) in out.iter_mut().enumerate() {
                match self.0.get(&(addr + i)) {
                    Some(b) => *o = *b,
                    None => return false,
                }
            }
            true
        }
    }

    const IMAGE: usize = 0x1_4000_0000;
    const SCHED: usize = 0x2_0000_0000;
    const ARRAY: usize = 0x2_1000_0000;
    const ROWS_AT: usize = 0x2_2000_0000;

    fn world(pending: u32) -> Fake {
        let mut g = Fake::default();
        g.put32(SCHED + S_ROW_COUNT, ROWS.len() as u32);
        g.put64(SCHED + S_ROW_ARRAY, ARRAY as u64);
        g.put32(SCHED + S_PENDING, pending);
        for (i, r) in ROWS.iter().enumerate() {
            let at = ROWS_AT + i * 0x100;
            g.put64(ARRAY + i * 8, at as u64);
            g.put32(at + ROW_HASH, r.hash);
            g.put(at + ROW_PHASE, &[0]);
            g.put32(at + ROW_STATE, 0);
        }
        g
    }
    fn row(i: usize) -> usize {
        ROWS_AT + i * 0x100
    }
    fn at(h: u32) -> usize {
        ROWS.iter().position(|r| r.hash == h).unwrap()
    }

    #[test]
    fn registration_graph_matches_the_registrars() {
        // Once 180 retired, 181 and 188 (their other dependencies are outside the nine rows) and
        // the edge-free 252 are ready; 182/183/186 wait on 181, 184 on 183, 189 on 188 and 181.
        assert_eq!(ready(&[H180]), vec![181, 188, 252]);
        assert_eq!(ready(&[H180, H181]), vec![182, 183, 186, 188, 252]);
        assert_eq!(ready(&[H180, H181, H188]), vec![182, 183, 186, 189, 252]);
        assert_eq!(ready(&[H180, H181, H183]), vec![182, 184, 186, 188, 252]);
        // 186/182 can never be ready before 181.
        assert!(!ready(&[H180]).contains(&182) && !ready(&[H180]).contains(&186));
    }

    #[test]
    fn retirement_in_registered_order_has_no_violation_and_reports_published_cells() {
        let mut g = world(9);
        g.put64(va(IMAGE, (PED_ARENA.elf)()), 0x10_0000);
        g.put64(va(IMAGE, (RIVER_OWNER.elf)()), 0x20_0000);
        g.put64(va(IMAGE, (DEFAULT_POOL.elf)()), 0x30_0000);
        let mut l = Ledger::default();
        for h in [H180, H181] {
            let r = l.retire(&g, IMAGE, row(at(h)), SCHED);
            assert!(r.missing_deps.is_empty() && r.tracked);
        }
        let r = l.retire(&g, IMAGE, row(at(0x096E_AB44)), SCHED);
        assert_eq!(r.index, Some(5));
        assert!(r.null_needs.is_empty() && r.missing_deps.is_empty());
        assert!(!r.last);
        assert_eq!(r.order, 3);
    }

    #[test]
    fn out_of_order_retirement_and_null_cells_are_reported() {
        let g = world(9);
        let mut l = Ledger::default();
        let r = l.retire(&g, IMAGE, row(at(0x096E_AB44)), SCHED);
        assert_eq!(r.missing_deps, vec![H181]);
        assert_eq!(r.null_needs, vec!["river_owner"]);
        let r = l.retire(&g, IMAGE, row(at(0x35EA_EE1E)), SCHED);
        assert_eq!(r.missing_deps, vec![H188, H181]);
        assert!(r.describe().contains("ORDER_VIOLATION"));
    }

    #[test]
    fn last_counted_row_is_flagged_and_unknown_rows_are_untracked() {
        let g = world(1);
        let mut l = Ledger::default();
        let r = l.retire(&g, IMAGE, row(at(0xA3EB_99CC)), SCHED);
        assert!(r.last && r.describe().contains("GROUP_DRAINED"));
        let mut g2 = world(5);
        g2.put32(row(0) + ROW_HASH, 0x1234_5678);
        let r = Ledger::default().retire(&g2, IMAGE, row(0), SCHED);
        assert!(!r.tracked && r.index == Some(0) && r.missing_deps.is_empty());
    }

    #[test]
    fn drain_receipt_reads_completion_slot_and_event_counters() {
        let mut g = Fake::default();
        g.put64(SCHED, 0x5_0000);
        g.put64(0x5_0000 + S_COMPLETION_VT, 0xDEAD_BEEF);
        g.put32(SCHED + S_EVENT_COUNT, 2);
        g.put64(SCHED + S_EVENT_ARRAY, 0x6_0000);
        assert_eq!(
            drain_receipt(&g, SCHED),
            Drain {
                completion_slot: Some(0xDEAD_BEEF),
                event_counters: Some(2)
            }
        );
    }

    #[test]
    fn spec_table_is_consistent() {
        for r in ROWS.iter() {
            assert!(!r.deps.contains(&r.hash));
            assert_eq!(spec_for(r.hash).map(|s| s.index), Some(r.index));
        }
        let mut h: Vec<u32> = ROWS.iter().map(|r| r.hash).collect();
        h.sort();
        h.dedup();
        assert_eq!(h.len(), ROWS.len());
    }
}
