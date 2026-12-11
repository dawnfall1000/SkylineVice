//! Native `BindRegularFrameRotatingConstants` 01140C00 (r420).
//!
//! Callers: `RenderRetailRegularCallback` 0113C99C and `FinishRetailAlternateOutputRenderCallback`
//! 05308C6C, both after `RunInitialFrameSetup` (0113C923 / 05308C5F), whose native bridges
//! `skylinevice_publish_frame_constants` / `skylinevice_bind_startup_frame_roots` have already
//! published this frame's constant ranges and the three rotating roots (phases 4/9/10).
//! Since r418 the FXDB cbuffer rows `qword_BF049B0[32/33]` exist, so the stock body passes its
//! early null-row exit and faults at 01140C6E (`mov byte [ctx+0x1218C],0`, ctx = `[fs:0]-0x28` = 0).
//!
//! The entry is cut for both callers (`attach_ps5_rotating_constants_cut.py`). The thunk keeps the
//! stock prologue, calls [`skylinevice_bind_regular_frame_rotating_constants`] and continues in the
//! stock tail by the returned code, so the last title stores run as stock bytes:
//!
//! | code | stock continuation |
//! |---|---|
//! | 0 | 01140E28 pops + `ret` (`byte_BF04DAC != 1`: the stock `jne 01140E30` exit) |
//! | 1 | 01140E21 `byte_BF04DC0 = 1`, pops, `ret` (null row, or the small root+row path) |
//! | 2 | 01140E1C `call sub_120A6B0` (CPU: clears dirty-phase bits 3/4/9/10 of `masks[tid+sel]`), then 01140E21 |
//!
//! # Stock effects and native action
//!
//! | stock (ELF) | native |
//! |---|---|
//! | 01140C00 `byte_BF04DAC != 1` returns | as stock (code 0) |
//! | 01140C18 `dword_BF04DA8 = (~old) & 1`; row = `qword_BF049B0[32 + new]` | as stock |
//! | 01140C3B null row: `byte_BF04DC0 = 1` | stock tail (code 1) |
//! | weak hook `ThirdFinishWeakCell` 0A3E9CC0 `call 0` | not called; logged once |
//! | `ctx+0x1218C = 0 / 1` | context: skipped |
//! | `sub_91E330(0)` when both temporal-reconstruction slots `[0BF03728+0x38+8*{i,1-i}]` are set | context-only texture binds (slots `word_C036B20/B22` into `[fs:0]-0x28` and `[fs:0]-0x3F0`, legacy segment refcount/rollover): no native equivalent; skipped, logged once |
//! | `sub_91E060()` | context-only bind of `qword_BF0E718`/`RetailDefaultBlackOpaque2dSlot` into slot `word_C036B1E`: skipped, logged once |
//! | `sub_929050()` when `qword_C036BD0` | context-only `RecordResourceAccessBookkeeping` + bind into slot `word_C036ACC`: skipped, logged once |
//! | flags = `[[0BF04D98]]` bit 16 (`bt r12d,0x10` / `test byte [rax+2],1`) selects small or full path | as stock |
//! | `SelectRetailFrameRotatingRootBindings` 01209740: for phase bits 4 / 9 / 10 of `masks[tid+sel]` that are set: bind First / Third / Second root (context), then clear the bit | bit cleared as stock; root lane re-marked dirty on the native frame constants (roots reused from `RunInitialFrameSetup`, not re-published); the lazy `word_C042D1C` id cache sits inside the context branch: not written |
//! | `BindRetailRotatingFrameConstantRowsSmall` 012094F0: descriptor words from context slots into `row+16..` | no descriptor bytes written; the lanes of the frame constant ranges are re-marked dirty as `skylinevice_publish_frame_constants` marks them |
//! | full path: `word_BF04D90` slot clear in the context (`ReplaceLegacyTextureSlotRefAndRelease`, `ctx+0x20`, `ctx+0x6200`) | context: skipped (logged once when the word is set) |
//! | full path: `UploadRetailRotatingFrameConstantRows(ctx, row, RetailFullReadyRotatingBufferShell)` 01207AB0: memcpy `g_ambientCameraConstantPool + 0x7FC*(tid+sel)` into the selected shell child, context bookkeeping, child descriptor into the row entry of `RetailEarlyImSemanticThirdId` | the same pool range (`RetailFrameEarlySemanticConstants` 0C032C40, 0x7FC) is the native frame constant binding of that semantic; its lane is re-marked dirty; no descriptor bytes |
//! | full path: `sub_120A6B0` | title function, via the stock tail (code 2) |
//! | `byte_BF04DC0 = 1` | stock tail |
//!
//! r422: the three leaf semantics (root phase clears, small bind, upload path) and the native
//! lane marking are the shared functions of [`crate::native_rotating_rows`], which also owns the
//! leaves' own entry cuts and the row-binding wrappers.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::native_rotating_rows::{self as rows, LaneRequest, UploadMatch, UploadPath};

pub const PE_BIAS: usize = 0x10000;

const ENABLE_VA: usize = 0x0BF0_4DAC; // byte_BF04DAC
const TOGGLE_VA: usize = 0x0BF0_4DA8; // dword_BF04DA8
const ROWS_VA: usize = 0x0BF0_49B0; // qword_BF049B0 (rows 32/33 at +0x100)
const FLAGS_PTR_VA: usize = 0x0BF0_4D98; // pointer to the flags dword
const SLOT_WORD_VA: usize = 0x0BF0_4D90; // word_BF04D90
const SHELL_VA: usize = 0x0BF0_4DF0; // RetailFullReadyRotatingBufferShell
const WEAK_VA: usize = 0x0A3E_9CC0; // ThirdFinishWeakCell
const TEMPORAL_VA: usize = 0x0BF0_3728; // TemporalReconstructionSlotCodeTable
const RING_INDEX_VA: usize = 0x0BF0_3ABC; // AmbientLiveUploadRingIndex (movsxd)
const RESOURCE_VA: usize = 0x0C03_6BD0; // qword_C036BD0
const DIRTY_MASKS_VA: usize = 0x0C03_6A00; // RetailFrameDirtyPhaseMasks
const POOL_VA: usize = 0x0C03_2C40; // g_ambientCameraConstantPool = RetailFrameEarlySemanticConstants
const THIRD_SEMANTIC_VA: usize = 0x0C03_6A96; // RetailEarlyImSemanticThirdId (word, 01207BEA)

// TLS (`[fs:0] - N`).
#[cfg(test)]
const TLS_THREAD_INDEX: usize = 0x144;
#[cfg(test)]
const TLS_FRAME_SELECT: usize = 0x3F8;

/// Addresses of every title cell the function touches (image + VA + bias, or synthetic).
#[derive(Clone, Copy, Debug)]
pub struct RotatingCells {
    pub enable: usize,
    pub toggle: usize,
    pub rows: usize,
    pub flags_ptr: usize,
    pub slot_word: usize,
    pub shell: usize,
    pub weak: usize,
    pub temporal: usize,
    pub ring_index: usize,
    pub resource: usize,
    pub dirty_masks: usize,
    pub pool: usize,
    pub third_semantic: usize,
}

impl RotatingCells {
    pub fn from_image(image: usize) -> Self {
        let at = |va: usize| image + va + PE_BIAS;
        Self {
            enable: at(ENABLE_VA),
            toggle: at(TOGGLE_VA),
            rows: at(ROWS_VA),
            flags_ptr: at(FLAGS_PTR_VA),
            slot_word: at(SLOT_WORD_VA),
            shell: at(SHELL_VA),
            weak: at(WEAK_VA),
            temporal: at(TEMPORAL_VA),
            ring_index: at(RING_INDEX_VA),
            resource: at(RESOURCE_VA),
            dirty_masks: at(DIRTY_MASKS_VA),
            pool: at(POOL_VA),
            third_semantic: at(THIRD_SEMANTIC_VA),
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
    crate::native_mainview::job::log_once(format!("rotating-constants:{key}"), line);
}

/// Which stock tail the thunk continues in (the export's return value).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u64)]
pub enum Tail {
    /// 01140E28: pops + `ret` (`byte_BF04DAC != 1`).
    Return = 0,
    /// 01140E21: `byte_BF04DC0 = 1`, `ret`.
    Done = 1,
    /// 01140E1C: `call sub_120A6B0`, then `byte_BF04DC0 = 1`, `ret`.
    Full = 2,
}

/// Context-only callees the stock body would have called (all skipped natively).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SkippedCallees {
    /// `sub_91E330(0)`: both temporal-reconstruction slots set.
    pub temporal_binds: bool,
    /// `sub_91E060()`: every body run.
    pub black_default_bind: bool,
    /// `sub_929050()`: `qword_C036BD0` set.
    pub resource_bind: bool,
    /// Full path with `word_BF04D90` set: the context slot clear.
    pub slot_word_clear: Option<u16>,
}

/// Result of the CPU replay.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Replay {
    pub tail: Tail,
    /// Selected row (`qword_BF049B0[32 + toggle]`), 0 when null or not reached.
    pub row: usize,
    /// New toggle value (row index - 32).
    pub lane: u32,
    /// Flags bit 16: the full path (slot clear, upload, `sub_120A6B0`).
    pub full: bool,
    /// Root phase bits `SelectRetailFrameRotatingRootBindings` found set and cleared.
    pub root_phases: u32,
    /// `tid + sel` of the mask word and the pool row (None without guest TLS).
    pub frame_index: Option<u32>,
    pub skipped: SkippedCallees,
    /// `RetailFullReadyRotatingBufferShell` passed to the stock upload.
    pub shell: usize,
    /// Full path: which path the (shared) upload took.
    pub upload: Option<UploadPath>,
}

impl Replay {
    fn exit(tail: Tail) -> Self {
        Self { tail, row: 0, lane: 0, full: false, root_phases: 0, frame_index: None, skipped: SkippedCallees::default(), shell: 0, upload: None }
    }

    /// What this replay asks of the native frame constants (the small bind runs whenever the
    /// row exists).
    pub fn lane_request(&self) -> LaneRequest {
        LaneRequest {
            root_phases: self.root_phases,
            small: self.row != 0,
            upload: self.upload.is_some_and(UploadPath::uploads),
            frame_index: self.frame_index,
        }
    }
}

/// CPU half of `BindRegularFrameRotatingConstants` 01140C00: every title-visible store except the
/// two tail stores the stock tail performs (`sub_120A6B0`, `byte_BF04DC0`).
///
/// # Safety
/// `cells` address mapped title memory; `tls`, when set, is this thread's guest TLS base; the
/// flags pointer `[0BF04D98]`, when non-null, addresses a mapped dword.
pub unsafe fn replay(cells: &RotatingCells, tls: Option<usize>) -> Replay {
    unsafe {
        if rd::<u8>(cells.enable) != 1 {
            return Replay::exit(Tail::Return);
        }
        let lane = !rd::<u32>(cells.toggle) & 1;
        let row: usize = rd(cells.rows + 0x100 + 8 * lane as usize);
        wr::<u32>(cells.toggle, lane);
        if row == 0 {
            return Replay { lane, ..Replay::exit(Tail::Done) };
        }
        let shell: usize = rd(cells.shell);
        if rd::<usize>(cells.weak) != 0 {
            note("weak-hook", || "BindRegularFrameRotatingConstants: ThirdFinishWeakCell is set (stock `call 0`); not called natively".into());
        }
        let ring = i64::from(rd::<i32>(cells.ring_index));
        let slot = |index: i64| rd::<usize>(cells.temporal.wrapping_add((0x38 + 8 * index) as usize));
        let skipped_temporal = slot(ring) != 0 && slot(1 - ring) != 0;
        let resource_bind = rd::<usize>(cells.resource) != 0;
        let flags: usize = rd(cells.flags_ptr);
        let full = if flags == 0 {
            note("null-flags", || "BindRegularFrameRotatingConstants: flags pointer [0BF04D98] is null (stock dereferences it); small path".into());
            false
        } else {
            rd::<u8>(flags + 2) & 1 != 0
        };
        let frame_index = rows::frame_index(tls);
        // SelectRetailFrameRotatingRootBindings 01209740 (shared): test, (context bind), clear.
        let root_phases = rows::select_roots(cells.dirty_masks, frame_index);
        let slot_word = if full { Some(rd::<u16>(cells.slot_word)).filter(|w| *w != 0) } else { None };
        // UploadRetailRotatingFrameConstantRows 01207AB0 (shared), full path only. A non-null row
        // takes no title-visible store there; a refusal (null record) cannot happen before the
        // small bind would have read the same record, so it is reported as no upload.
        let upload = if full { Some(rows::upload_rows(cells.dirty_masks, row, shell, frame_index).unwrap_or(UploadPath::NoFrameIndex)) } else { None };
        Replay {
            tail: if full { Tail::Full } else { Tail::Done },
            row,
            lane,
            full,
            root_phases,
            frame_index,
            skipped: SkippedCallees { temporal_binds: skipped_temporal, black_default_bind: true, resource_bind, slot_word_clear: slot_word },
            shell,
            upload,
        }
    }
}

// ------------------------------------------------------------------ native frame constants

/// Applies the shared lane decision to this worker's live frame (nothing is re-published).
fn mark_native_frame(replay: &Replay, cells: &RotatingCells) {
    const WHO: &str = "BindRegularFrameRotatingConstants";
    if let Some(update) = rows::mark_native_frame(&replay.lane_request(), cells.pool, cells.third_semantic, WHO) {
        let upload = if replay.full { update.upload.clone() } else { UploadMatch::NotRun };
        note("first", || {
            format!(
                "BindRegularFrameRotatingConstants native: row {:#x} (lane {}), {} path, root phases {:#x}, dirty lanes {:#x}, upload {:?} ({:?}), shell {:#x}",
                replay.row, replay.lane, if replay.full { "full" } else { "small" }, replay.root_phases, update.lanes, upload, replay.upload, replay.shell
            )
        });
    }
}

fn note_skipped(skipped: &SkippedCallees) {
    if skipped.temporal_binds {
        note("91E330", || "BindRegularFrameRotatingConstants: sub_91E330(0) temporal-reconstruction binds are renderer-context work; skipped".into());
    }
    if skipped.black_default_bind {
        note("91E060", || "BindRegularFrameRotatingConstants: sub_91E060 default 2D bind is renderer-context work; skipped".into());
    }
    if skipped.resource_bind {
        note("929050", || "BindRegularFrameRotatingConstants: sub_929050 resource bookkeeping/bind is renderer-context work; skipped".into());
    }
    if let Some(word) = skipped.slot_word_clear {
        note("BF04D90", || format!("BindRegularFrameRotatingConstants: word_BF04D90 = {word:#x} context slot clear skipped (null renderer context)"));
    }
}

// ------------------------------------------------------------------ entry cut

static NO_TLS_LOGGED: AtomicBool = AtomicBool::new(false);

/// Entry cut at 01140C00: `rdi` = image (thunk). Returns the [`Tail`] code the thunk continues in.
///
/// # Safety
/// Only the byte-checked entry thunk calls this, on a title thread.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_bind_regular_frame_rotating_constants(image: usize) -> u64 {
    let (tls, _) = unsafe { crate::startup_reader_chokes::startup_reader_deferred::guest_thread_context(image) };
    let tls = (tls != 0).then_some(tls);
    if tls.is_none() && !NO_TLS_LOGGED.swap(true, Ordering::AcqRel) {
        sv_core::startup_guard_log::log_now("SkylineVice BindRegularFrameRotatingConstants without guest TLS; root phase bits not tested");
    }
    let cells = RotatingCells::from_image(image);
    let replay = unsafe { replay(&cells, tls) };
    if replay.row != 0 {
        note_skipped(&replay.skipped);
        mark_native_frame(&replay, &cells);
    }
    replay.tail as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    const TLS_AT: usize = 0x1000;
    const ENABLE: usize = 0x1100;
    const TOGGLE: usize = 0x1104;
    const ROWS: usize = 0x1200; // rows 32/33 at +0x100
    const FLAGS_PTR: usize = 0x1400;
    const FLAGS: usize = 0x1408;
    const SLOT_WORD: usize = 0x1410;
    const SHELL: usize = 0x1418;
    const WEAK: usize = 0x1420;
    const RING: usize = 0x1428;
    const RESOURCE: usize = 0x1430;
    const THIRD: usize = 0x1438;
    const TEMPORAL: usize = 0x1500;
    const MASKS: usize = 0x1600;
    const POOL: usize = 0x2000;
    const BLOCK: usize = 0x4000;

    struct Rig {
        mem: Vec<u64>,
        cells: RotatingCells,
    }

    impl Rig {
        fn new() -> Self {
            let mem = vec![0u64; BLOCK / 8];
            let b = mem.as_ptr() as usize;
            let cells = RotatingCells {
                enable: b + ENABLE,
                toggle: b + TOGGLE,
                rows: b + ROWS,
                flags_ptr: b + FLAGS_PTR,
                slot_word: b + SLOT_WORD,
                shell: b + SHELL,
                weak: b + WEAK,
                temporal: b + TEMPORAL,
                ring_index: b + RING,
                resource: b + RESOURCE,
                dirty_masks: b + MASKS,
                pool: b + POOL,
                third_semantic: b + THIRD,
            };
            let mut rig = Self { mem, cells };
            rig.put(ENABLE, 1u8);
            rig.put(FLAGS_PTR, b + FLAGS);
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
        fn tls(&mut self, tid: u8, sel: u8) -> usize {
            self.put(TLS_AT - TLS_THREAD_INDEX, tid);
            self.put(TLS_AT - TLS_FRAME_SELECT, sel);
            self.base() + TLS_AT
        }
        fn run(&self, tls: Option<usize>) -> Replay {
            unsafe { replay(&self.cells, tls) }
        }
    }

    #[test]
    fn disabled_returns_without_touching_the_toggle() {
        let mut rig = Rig::new();
        rig.put(ENABLE, 0u8);
        rig.put(TOGGLE, 1u32);
        let r = rig.run(None);
        assert_eq!(r.tail, Tail::Return);
        assert_eq!(rig.get::<u32>(TOGGLE), 1);
        rig.put(ENABLE, 2u8);
        assert_eq!(rig.run(None).tail, Tail::Return, "only byte value 1 enables (cmp byte,1)");
    }

    #[test]
    fn toggle_flips_and_null_row_takes_the_flag_tail() {
        let rig = Rig::new();
        let r = rig.run(None);
        assert_eq!((r.tail, r.lane, r.row), (Tail::Done, 1, 0));
        assert_eq!(rig.get::<u32>(TOGGLE), 1);
        let r = rig.run(None);
        assert_eq!((r.tail, r.lane), (Tail::Done, 0));
        assert_eq!(rig.get::<u32>(TOGGLE), 0);
    }

    #[test]
    fn toggle_uses_only_bit_zero_of_the_old_value() {
        let mut rig = Rig::new();
        rig.put(TOGGLE, 0xFFFF_FFFEu32);
        rig.put(ROWS + 0x108, 0xAAAAusize);
        let r = rig.run(None);
        assert_eq!((r.lane, r.row), (1, 0xAAAA));
        assert_eq!(rig.get::<u32>(TOGGLE), 1);
    }

    #[test]
    fn small_path_selects_row_and_clears_only_set_root_phases() {
        let mut rig = Rig::new();
        rig.put(ROWS + 0x100, 0x5000usize); // row 32 (lane 0)
        rig.put(TOGGLE, 1u32);
        rig.put(SHELL, 0x7777usize);
        let tls = rig.tls(1, 1);
        rig.put(MASKS + 8, (1u32 << 4) | (1 << 10) | (1 << 3) | 1);
        let r = rig.run(Some(tls));
        assert_eq!(r.tail, Tail::Done);
        assert_eq!((r.row, r.lane, r.full, r.shell), (0x5000, 0, false, 0x7777));
        assert_eq!(r.frame_index, Some(2));
        assert_eq!(r.root_phases, (1 << 4) | (1 << 10));
        assert_eq!(rig.get::<u32>(MASKS + 8), (1 << 3) | 1, "bit 3 / bit 0 are not root phases");
        assert_eq!(rig.get::<u32>(MASKS), 0);
        assert!(r.skipped.black_default_bind && !r.skipped.temporal_binds && !r.skipped.resource_bind);
        assert_eq!(r.skipped.slot_word_clear, None);
    }

    #[test]
    fn full_path_reads_flag_bit_sixteen_and_the_slot_word() {
        let mut rig = Rig::new();
        rig.put(ROWS + 0x108, 0x5000usize);
        rig.put(FLAGS, 0x1_0000u32);
        rig.put(SLOT_WORD, 0x46u16);
        let r = rig.run(None);
        assert_eq!(r.tail, Tail::Full);
        assert!(r.full);
        assert_eq!(r.skipped.slot_word_clear, Some(0x46));
        assert_eq!(r.frame_index, None);
        assert_eq!(r.root_phases, 0, "no TLS: masks untouched");
        rig.put(FLAGS, 0xFFFE_FFFFu32);
        assert_eq!(rig.run(None).tail, Tail::Done);
    }

    #[test]
    fn null_flags_pointer_takes_the_small_path() {
        let mut rig = Rig::new();
        rig.put(ROWS + 0x108, 0x5000usize);
        rig.put(FLAGS_PTR, 0usize);
        assert_eq!(rig.run(None).tail, Tail::Done);
    }

    #[test]
    fn temporal_binds_need_both_ring_slots_and_resource_bind_its_global() {
        let mut rig = Rig::new();
        // Each run toggles BF04DA8, so the second run selects row 32: both rows must exist.
        rig.put(ROWS + 0x100, 0x5000usize);
        rig.put(ROWS + 0x108, 0x5000usize);
        rig.put(RING, 1i32);
        rig.put(TEMPORAL + 0x38 + 8, 0x10usize);
        assert!(!rig.run(None).skipped.temporal_binds);
        rig.put(TEMPORAL + 0x38, 0x20usize);
        rig.put(RESOURCE, 0x30usize);
        let r = rig.run(None);
        assert!(r.skipped.temporal_binds && r.skipped.resource_bind);
    }

    #[test]
    fn lane_request_follows_the_shared_upload_path() {
        const ROW_OBJ: usize = 0x3000;
        const RECORD: usize = 0x3100;
        let mut rig = Rig::new();
        let b = rig.base();
        rig.put(ROWS + 0x100, b + ROW_OBJ); // row 32 (lane 0 after the toggle from 1)
        rig.put(ROWS + 0x108, b + ROW_OBJ);
        rig.put(ROW_OBJ + 8, (b + RECORD) | 1);
        rig.put(FLAGS, 0x1_0000u32);
        let tls = rig.tls(0, 0);
        // Full path, shell set: the stock upload copies into the shell child every call.
        rig.put(SHELL, 0x7777usize);
        let r = rig.run(Some(tls));
        assert_eq!(r.upload, Some(UploadPath::Shell));
        assert_eq!(r.lane_request(), LaneRequest { root_phases: 0, small: true, upload: true, frame_index: Some(0) });
        // Full path, no shell, phase 3 clear: the ring path does nothing.
        rig.put(SHELL, 0usize);
        let r = rig.run(Some(tls));
        assert_eq!(r.upload, Some(UploadPath::RingClean));
        assert!(!r.lane_request().upload);
        // Phase 3 set: ring upload (no title store; the stock tail sub_120A6B0 clears the bit).
        rig.put(MASKS, (1u32 << 3) | (1 << 9));
        let r = rig.run(Some(tls));
        assert_eq!(r.upload, Some(UploadPath::Ring));
        assert_eq!(r.lane_request(), LaneRequest { root_phases: 1 << 9, small: true, upload: true, frame_index: Some(0) });
        assert_eq!(rig.get::<u32>(MASKS), 1 << 3, "the upload leaves bit 3; Select cleared bit 9");
        // Small path: no upload.
        rig.put(FLAGS, 0u32);
        let r = rig.run(Some(tls));
        assert_eq!(r.upload, None);
        assert!(r.lane_request().small && !r.lane_request().upload);
    }

    #[test]
    fn cells_from_image_add_the_pe_bias() {
        let c = RotatingCells::from_image(0x1_0000_0000);
        assert_eq!(c.enable, 0x1_0000_0000 + 0x0BF0_4DAC + 0x10000);
        assert_eq!(c.pool, 0x1_0000_0000 + 0x0C03_2C40 + 0x10000);
        assert_eq!(c.third_semantic, 0x1_0000_0000 + 0x0C03_6A96 + 0x10000);
    }
}
