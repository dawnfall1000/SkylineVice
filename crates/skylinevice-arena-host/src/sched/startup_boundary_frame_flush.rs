//! CN-D entry owner for `FlushRenderPhaseFrameConstants` `01202760` (bc-constants).
//!
//! Stock body (contract `docs/engine/boundary-coverage/contracts/t_6ed9425a.md` section 2), in
//! order, with `t = u8 [fs:0]-0x144` and `s = u8 [fs:0]-0x3F8`:
//!
//! 1. `qword [a1+0x1E818] = 0; qword [a1+0x1E7F8] = 0; word [a1+0x20] |= 0x1011` (context: skipped,
//!    replaced by [`sv_prim::bind_tables::BindTables::mark_frame_dirty`] on the job's tables).
//! 2. For each phase `K` in `{dword 09C7D04C = 0x8, 09C7BC7C = 0x10, 09C7A38C = 0x200,
//!    09C7C5F0 = 0x400}`: `qword [[fs:0]-0x28]+0x20 |= 1<<40` (context, skipped) and, when set,
//!    `[[fs:0]-0x3F0]+0x20 |= 1<<40` (logged once); then `s == 1`: dwords `[j]`, `[j+5]`, `[j+10]`
//!    of `RetailFrameDirtyPhaseMasks 0C036A00` `|= K` with `j = t + 1`; otherwise dwords `0..15`
//!    `|= K` (ymm 8 + xmm 4 + qword 2 + tail dword; the stock byte-wide tail forms are the same
//!    OR for these `K`).
//! 3. Table `0E3D1BE0` (rows of 6 dwords, `dword 0E3D1C28` rows, per-row lane count at dword 5):
//!    `s != 0`: `row[s + t] = -1` of every row; `s == 0`: lanes `0..row[5]` of every row `= -1`.
//! 4. Both context dirty ORs again (context skipped / second context logged), `byte [0E63A7E0 + t + s]
//!    = 1`, result `t + s`.
//!
//! The four weak-callback cells `0A3E9CC0/CD0/CD8/D68` are zero in the shipped image and have no
//! writer, so no `sub_0` call exists; the installer asserts that and this owner logs once if one
//! is set. Steps 2-4 are CPU title memory and are replayed verbatim for every thread; the context
//! halves become the job's frame-dirty mark (queued on the native job running on this thread, or
//! logged once when none runs). `a1 != 0` never reaches this module (the thunk replays stock).

use anyhow::Result;
use sv_frame::frame_graph::{DeferredJobOp, JobServices, defer_to_running_job, job_running_on_thread};

use crate::native_mainview::services::ArenaBindTables;
use crate::native_renderer_context::PE_BIAS;

/// `RetailFrameDirtyPhaseMasks` (15 dwords).
const DIRTY_MASKS_VA: usize = 0x0C03_6A00;
/// The four phase constants read by `vbroadcastss` (and the byte forms): VA of each dword.
const PHASE_CONSTANT_VAS: [usize; 4] = [0x09C7_D04C, 0x09C7_BC7C, 0x09C7_A38C, 0x09C7_C5F0];
/// Tail table `0E3D1BE0`, its row-count dword and the `0E63A7E0` flag bytes.
const TAIL_TABLE_VA: usize = 0x0E3D_1BE0;
const TAIL_ROWS_VA: usize = 0x0E3D_1C28;
const FLAGS_VA: usize = 0x0E63_A7E0;
/// Weak-callback cells `0A3E9CC0`, `0A3E9CD0`, `0A3E9CD8`, `0A3E9D68`.
pub const WEAK_CELL_VAS: [usize; 4] = [0x0A3E_9CC0, 0x0A3E_9CD0, 0x0A3E_9CD8, 0x0A3E_9D68];

const TLS_THREAD_INDEX: usize = 0x144;
const TLS_FRAME_SELECT: usize = 0x3F8;
const TLS_SECOND_CONTEXT: usize = 0x3F0;

/// Absolute addresses of every title cell the flush touches.
#[derive(Clone, Copy, Debug)]
pub struct FlushCells {
    pub masks: usize,
    pub phase_constants: [usize; 4],
    pub tail_table: usize,
    pub tail_rows: usize,
    pub flags: usize,
    pub weak: [usize; 4],
}

impl FlushCells {
    pub fn from_image(image: usize) -> Self {
        let at = |va: usize| image + va + PE_BIAS;
        Self {
            masks: at(DIRTY_MASKS_VA),
            phase_constants: PHASE_CONSTANT_VAS.map(at),
            tail_table: at(TAIL_TABLE_VA),
            tail_rows: at(TAIL_ROWS_VA),
            flags: at(FLAGS_VA),
            weak: WEAK_CELL_VAS.map(at),
        }
    }
}

unsafe fn rd<T: Copy>(addr: usize) -> T {
    unsafe { (addr as *const T).read_unaligned() }
}

unsafe fn wr<T: Copy>(addr: usize, value: T) {
    unsafe { (addr as *mut T).write_unaligned(value) }
}

fn note(key: &str, line: impl FnOnce() -> String) {
    crate::native_mainview::job::log_once(format!("frame-flush:{key}"), line);
}

/// Every title-visible store of `FlushRenderPhaseFrameConstants` after the context ones; returns
/// the stock result `t + s`.
///
/// # Safety
/// `tls` is this thread's guest TLS base; `cells` address mapped title memory (the tail table has
/// `dword [tail_rows]` rows of six dwords, the flag array covers `t + s`).
pub unsafe fn replay_frame_flush(cells: &FlushCells, tls: usize) -> u64 {
    unsafe {
        for cell in cells.weak {
            if rd::<usize>(cell) != 0 {
                note("weak-cell", || "FlushRenderPhaseFrameConstants: a weak callback cell is set (stock `call` of it); not called natively".into());
                break;
            }
        }
        let t = usize::from(rd::<u8>(tls - TLS_THREAD_INDEX));
        let s = usize::from(rd::<u8>(tls - TLS_FRAME_SELECT));
        for constant in cells.phase_constants {
            let k: u32 = rd(constant);
            second_context(tls);
            if s == 1 {
                let j = t + s;
                for row in [j, j + 5, j + 10] {
                    let at = cells.masks + 4 * row;
                    wr::<u32>(at, rd::<u32>(at) | k);
                }
            } else {
                for word in 0..15 {
                    let at = cells.masks + 4 * word;
                    wr::<u32>(at, rd::<u32>(at) | k);
                }
            }
        }
        let rows: i32 = rd(cells.tail_rows);
        if s != 0 {
            for row in 0..rows.max(0) as usize {
                wr::<i32>(cells.tail_table + 4 * (6 * row + s + t), -1);
            }
        } else {
            for row in 0..rows.max(0) as usize {
                let base = cells.tail_table + 4 * 6 * row;
                let lanes: i32 = rd(base + 4 * 5);
                for lane in 0..lanes.max(0) as usize {
                    wr::<i32>(base + 4 * lane, -1);
                }
            }
        }
        second_context(tls);
        wr::<u8>(cells.flags + t + s, 1);
        (t + s) as u64
    }
}

/// `[[fs:0]-0x3F0]+0x20 |= 1<<40` is the second renderer context's dirty bit; it is the renderer's.
unsafe fn second_context(tls: usize) {
    if unsafe { rd::<usize>(tls - TLS_SECOND_CONTEXT) } != 0 {
        note("second-context", || {
            "FlushRenderPhaseFrameConstants: [fs:0]-0x3F0 context is set; its dirty bit 40 is not written natively".into()
        });
    }
}

/// Queues `BindTables::mark_frame_dirty` on the native job running on this thread.
fn mark_job_dirty() {
    if !job_running_on_thread() {
        note("outside-job", || {
            "FlushRenderPhaseFrameConstants outside a native render job: no job bind tables; CPU stores only".into()
        });
        return;
    }
    let op = DeferredJobOp::Services(Box::new(|services: &mut JobServices<'_>| -> Result<()> {
        let Some(binds) = services.binds.as_deref_mut().and_then(|b| b.as_any_mut().downcast_mut::<ArenaBindTables>()) else {
            note("no-services", || "FlushRenderPhaseFrameConstants inside a native job without S3 services".into());
            return Ok(());
        };
        binds.tables.mark_frame_dirty();
        Ok(())
    }));
    if defer_to_running_job(op).is_err() {
        note("job-ended", || "FlushRenderPhaseFrameConstants: the native job ended before the dirty mark was queued".into());
    }
}

/// Entry cut at `01202760` (and the tail jump of `08162420`): the thunk forwards only `rdi == 0`
/// calls, with `rdi` replaced by the mapped image. Returns the stock result `t + s`.
///
/// # Safety
/// Only the byte-checked entry thunk calls this, on a title thread.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_boundary_flush_frame_constants(image: usize) -> u64 {
    let (tls, _) = unsafe { crate::startup_reader_chokes::startup_reader_deferred::guest_thread_context(image) };
    if tls == 0 {
        note("no-tls", || "FlushRenderPhaseFrameConstants without guest TLS; nothing done".into());
        return 0;
    }
    mark_job_dirty();
    unsafe { replay_frame_flush(&FlushCells::from_image(image), tls) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TLS_AT: usize = 0x1000;
    const MASKS: usize = 0x1400;
    const K: usize = 0x1500;
    const TAIL: usize = 0x1600;
    const ROWS: usize = 0x1700;
    const FLAGS: usize = 0x1800;
    const WEAK: usize = 0x1900;
    const SIZE: usize = 0x2000;

    struct Rig {
        mem: Vec<u64>,
        cells: FlushCells,
        tls: usize,
    }

    impl Rig {
        fn new(t: u8, s: u8, rows: i32) -> Self {
            let mem = vec![0u64; SIZE / 8];
            let base = mem.as_ptr() as usize;
            let mut rig = Self {
                cells: FlushCells {
                    masks: base + MASKS,
                    phase_constants: std::array::from_fn(|i| base + K + 4 * i),
                    tail_table: base + TAIL,
                    tail_rows: base + ROWS,
                    flags: base + FLAGS,
                    weak: std::array::from_fn(|i| base + WEAK + 8 * i),
                },
                tls: base + TLS_AT,
                mem,
            };
            for (i, k) in [0x8u32, 0x10, 0x200, 0x400].into_iter().enumerate() {
                rig.put(K + 4 * i, k);
            }
            rig.put(TLS_AT - TLS_THREAD_INDEX, t);
            rig.put(TLS_AT - TLS_FRAME_SELECT, s);
            rig.put(ROWS, rows);
            rig
        }
        fn base(&self) -> usize {
            self.mem.as_ptr() as usize
        }
        fn put<T: Copy>(&mut self, off: usize, v: T) {
            unsafe { wr(self.base() + off, v) }
        }
        fn get<T: Copy>(&self, off: usize) -> T {
            unsafe { rd(self.base() + off) }
        }
        fn masks(&self) -> [u32; 15] {
            std::array::from_fn(|i| self.get(MASKS + 4 * i))
        }
        fn run(&mut self) -> u64 {
            unsafe { replay_frame_flush(&self.cells, self.tls) }
        }
    }

    const ALL: u32 = 0x8 | 0x10 | 0x200 | 0x400;

    #[test]
    fn indexed_selector_ors_three_rows_of_the_thread_slot() {
        let mut rig = Rig::new(2, 1, 3);
        assert_eq!(rig.run(), 3);
        let m = rig.masks();
        let touched: Vec<usize> = (0..15).filter(|&i| m[i] != 0).collect();
        assert_eq!(touched, vec![3, 8, 13], "j = t + 1 = 3, then +5 and +10");
        assert!(touched.iter().all(|&i| m[i] == ALL));
        assert_eq!(rig.get::<u8>(FLAGS + 3), 1);
    }

    #[test]
    fn other_selectors_or_the_blanket_fifteen_dwords() {
        for s in [0u8, 2] {
            let mut rig = Rig::new(1, s, 3);
            rig.run();
            assert!(rig.masks().iter().all(|&m| m == ALL), "selector {s}");
        }
    }

    #[test]
    fn nonzero_selector_marks_one_lane_of_every_row() {
        let mut rig = Rig::new(1, 2, 3);
        assert_eq!(rig.run(), 3);
        for row in 0..3 {
            for lane in 0..6 {
                let v: i32 = rig.get(TAIL + 4 * (6 * row + lane));
                assert_eq!(v, if lane == 3 { -1 } else { 0 }, "row {row} lane {lane}");
            }
        }
    }

    #[test]
    fn zero_selector_marks_each_rows_lane_count() {
        let mut rig = Rig::new(0, 0, 3);
        for (row, count) in [5i32, 2, 0].into_iter().enumerate() {
            rig.put(TAIL + 4 * (6 * row + 5), count);
        }
        assert_eq!(rig.run(), 0);
        for (row, count) in [5usize, 2, 0].into_iter().enumerate() {
            for lane in 0..5 {
                let v: i32 = rig.get(TAIL + 4 * (6 * row + lane));
                assert_eq!(v == -1, lane < count, "row {row} lane {lane}");
            }
        }
        assert_eq!(rig.get::<u8>(FLAGS), 1);
    }

    #[test]
    fn existing_bits_are_kept_and_the_row_count_bounds_the_table() {
        let mut rig = Rig::new(0, 2, 1);
        rig.put(MASKS, 0x4000_0000u32);
        rig.put(TAIL + 4 * 6, 7i32);
        rig.run();
        assert_eq!(rig.masks()[0], 0x4000_0000 | ALL);
        assert_eq!(rig.get::<i32>(TAIL + 4 * 6 + 4 * 2), 0, "row 1 is beyond the stock row count");
        assert_eq!(rig.get::<i32>(TAIL + 4 * 2), -1);
    }
}
