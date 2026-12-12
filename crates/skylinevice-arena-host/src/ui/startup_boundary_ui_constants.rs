//! CN-E: UI stage-constant publication `009210C0 PackAndPublishUiStageConstantsAndRegisterDrawState`
//! (bc-constants). Shared helper, pending record and (uninstalled) entry export.
//!
//! `a1` is the Scaleform HAL interface (`HAL + 0x1248`), not a renderer context. Stock reads the
//! 32 stage-semantic flag bytes `a1+0x18..` and, for every flagged semantic `i` of the 38, joins
//! it with two shader-reflection tables (`[[a1+0x1320]+0x10]` = bucket A, `[[a1+0x1328]+0x10]` =
//! bucket B, 10 bytes per semantic: `s16 first_vec4 (<0 absent)`, `s16 dword_offset` at +2,
//! `s16 size_bytes` at +6). A semantic present in table B goes to bucket B only, else to bucket
//! A when present there. Per bucket: `min_first`, `end = max((size + 4*first + 3) >> 2)`,
//! `src_dword = first_flagged.offset - 4*first_flagged.first`, `bytes = 16*(end - min_first)`
//! (32-bit wrapping: an empty bucket gives 0). Bucket A is published first, to the pass-entry slot
//! word `[[a1+0x1338]+0xA]` (the VS span per `startup_sf_hal_draw`, [I]), then B to `+0xC` (PS);
//! a zero slot word or zero `bytes` skips the publish. The source is `a1 + 0x68 + 4*src_dword`.
//!
//! After publication stock clears the flag bytes (`a1+0x18..0x38`, qword `a1+0x36`), caches the
//! declaration `q = [[[a1+0x1330]+0x10]+0x10]` in `[a1+0x1340]` and writes the scalar tail
//! (`WaterScalarRangeWriter 00920E20(ctx, a1+0x8908, [a1+0x8918], 0)`), and clears `[a1+0x60]`,
//! `dword [a1+0x64]` on entry. The ctx stores (`[ctx+0x121D0]`, `[ctx+0x123B2] |= 0x80`,
//! `[ctx+0x125D8] = 0`, the `ctx+2*slot+0x7080` pending cells) are console.
//!
//! * [`collect`] reads the ranges (and copies their bytes) before the flags are cleared.
//! * [`apply_cpu_stores`] performs the title-visible stores in stock order for
//!   the solid fill at `08D054C8` and ordered rectangle at `01A1F2CD`.
//! * [`StageStore`] is the pending-constants record per HAL: a slot without a new range keeps its
//!   last span (as the context does); a set left unconsumed at the next call for the HAL or at
//!   frame end is a named refusal.
//!
//! **No entry cut is installed.** The solid fill and ordered rectangle share
//! the CPU stores at their own cuts. The entry cut lands per
//! caller route together with that route's draw owner, which takes the pending set with
//! [`take_pending`]. The result of `009210C0` (RAX of `00920E20`) is dead at every caller: 0.

#![allow(dead_code)] // the draw owners that take the pending set land with the entry cut

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use anyhow::{Result, bail, ensure};

const SEMANTICS: usize = 38;
const FLAGS: usize = 0x18;
const TAIL_QWORD: usize = 0x36;
const UNIFORMS: usize = 0x68;
const UNIFORM_BYTES: usize = 0x8908 - UNIFORMS;
const OWNER: usize = 0x1318;
const REFLECTION_A: usize = 0x1320;
const REFLECTION_B: usize = 0x1328;
const DECL_OWNER: usize = 0x1330;
const PASS_ENTRY: usize = 0x1338;
const DECL_CACHE: usize = 0x1340;
const SCALARS: usize = 0x8908;
const SCALAR_COUNT: usize = 0x8918;
/// `HAL+9BA0`, the console context the stock publication writes into (null natively).
pub const HAL_CONTEXT_FROM_OWNER: usize = 0x9BA0;
/// Largest scalar tail the CN-C shadow keeps (`USER_DWORDS`).
const MAX_SCALARS: u32 = 64;

unsafe fn rd<T: Copy>(addr: usize) -> T {
    unsafe { (addr as *const T).read_unaligned() }
}

unsafe fn wr<T: Copy>(addr: usize, value: T) {
    unsafe { (addr as *mut T).write_unaligned(value) }
}

/// Which pass-entry slot a span publishes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stage {
    /// Pass entry `+0xA`, accumulated from the `a1+0x1320` reflection table ([I] vertex stage).
    A,
    /// Pass entry `+0xC`, accumulated from the `a1+0x1328` reflection table ([I] pixel stage).
    B,
}

/// One published constant range: the pass-entry slot word and a copy of the bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StageSpan {
    pub stage: Stage,
    pub slot_word: u16,
    pub bytes: Arc<[u8]>,
}

/// What one `009210C0` call publishes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StageRanges {
    pub a: Option<StageSpan>,
    pub b: Option<StageSpan>,
}

/// The pending set a native draw owner takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingStageConstants {
    pub hal: usize,
    pub ranges: StageRanges,
    /// The declaration record stock caches in `[a1+0x1340]` (0 when the owner has none).
    pub decl: usize,
    /// The `00920E20` scalar tail (`[a1+0x8918]` dwords); forwarded by the draw owner to the CN-C
    /// owner (`UserDataShadow::set_scalars(base, values, limit)`, base from the bound stage).
    pub scalars: Vec<u32>,
}

#[derive(Clone, Copy, Default)]
struct Bucket {
    end: i32,
    first: i32,
    src_dword: i32,
}

impl Bucket {
    fn new() -> Self {
        Self { end: -1, first: 0x7FFF_FFFF, src_dword: 0 }
    }

    /// One flagged semantic (`first >= 0`): the stock `v5/v9/v12` arithmetic.
    fn add(&mut self, first: i16, offset: i16, size: i16) {
        let first = i32::from(first);
        if self.end < 0 {
            self.src_dword = i32::from(offset).wrapping_sub(first.wrapping_mul(4));
        }
        let end = i32::from(size).wrapping_add(first.wrapping_mul(4)).wrapping_add(3) >> 2;
        self.first = self.first.min(first);
        self.end = self.end.max(end);
    }

    fn bytes(&self) -> i32 {
        self.end.wrapping_sub(self.first).wrapping_mul(16)
    }
}

/// Reads and copies the ranges `009210C0` would publish, before its flag bytes are cleared.
///
/// # Safety
/// `a1` is a live HAL interface (`HAL + 0x1248`) of the mapped title.
pub unsafe fn collect(a1: usize) -> Result<StageRanges> {
    unsafe {
        let table_a: usize = rd::<usize>(a1 + REFLECTION_A);
        let table_b: usize = rd::<usize>(a1 + REFLECTION_B);
        ensure!(table_a != 0 && table_b != 0, "UI stage publication without its two reflection records");
        let (table_a, table_b): (usize, usize) = (rd(table_a + 0x10), rd(table_b + 0x10));
        ensure!(table_a != 0 && table_b != 0, "UI stage publication: a reflection record has no semantic table");
        let (mut a, mut b) = (Bucket::new(), Bucket::new());
        for i in 0..SEMANTICS {
            if rd::<u8>(a1 + FLAGS + i) != 1 {
                continue;
            }
            let entry = |table: usize| -> (i16, i16, i16) { (rd(table + 10 * i), rd(table + 10 * i + 2), rd(table + 10 * i + 6)) };
            let (first, offset, size) = entry(table_b);
            if first >= 0 {
                b.add(first, offset, size);
                continue;
            }
            let (first, offset, size) = entry(table_a);
            if first >= 0 {
                a.add(first, offset, size);
            }
        }
        let pass: usize = rd(a1 + PASS_ENTRY);
        ensure!(pass != 0, "UI stage publication without a pass entry");
        let span = |stage: Stage, slot_at: usize, bucket: &Bucket| -> Result<Option<StageSpan>> {
            let slot_word: u16 = rd(pass + slot_at);
            let bytes = bucket.bytes();
            if slot_word == 0 || bytes == 0 {
                return Ok(None);
            }
            ensure!(bytes > 0, "UI stage {stage:?} constant range is negative ({bytes} bytes)");
            let (start, len) = (4 * i64::from(bucket.src_dword), i64::from(bytes));
            ensure!(
                start >= 0 && start + len <= UNIFORM_BYTES as i64,
                "UI stage {stage:?} constant range {start:#x}+{len:#x} is outside the uniform array ({UNIFORM_BYTES:#x} bytes)"
            );
            let src = a1 + UNIFORMS + start as usize;
            let copy = std::slice::from_raw_parts(src as *const u8, len as usize).to_vec();
            Ok(Some(StageSpan { stage, slot_word, bytes: copy.into() }))
        };
        Ok(StageRanges { a: span(Stage::A, 0xA, &a)?, b: span(Stage::B, 0xC, &b)? })
    }
}

/// Reads the scalar tail `00920E20` receives.
///
/// # Safety
/// As [`collect`].
pub unsafe fn scalars(a1: usize) -> Result<Vec<u32>> {
    unsafe {
        let count: u32 = rd(a1 + SCALAR_COUNT);
        ensure!(count <= MAX_SCALARS, "UI stage scalar tail of {count} dwords exceeds the {MAX_SCALARS}-dword user data shadow");
        Ok(std::slice::from_raw_parts((a1 + SCALARS) as *const u32, count as usize).to_vec())
    }
}

/// The title-visible stores of `009210C0` (`009210D1..D5`, `00921241..4E`, `0092125E..83`), in
/// stock order. Returns the declaration record now cached in `[a1+0x1340]` when the owner has
/// one. Call after [`collect`] and [`scalars`].
///
/// # Safety
/// As [`collect`].
pub unsafe fn apply_cpu_stores(a1: usize) -> Result<usize> {
    unsafe {
        let owner: usize = rd(a1 + DECL_OWNER);
        ensure!(owner != 0, "constant publication without its declaration owner");
        wr::<u8>(a1 + 0x60, 0);
        wr::<u32>(a1 + 0x64, 0);
        wr::<[u8; 32]>(a1 + FLAGS, [0; 32]);
        wr::<u64>(a1 + TAIL_QWORD, 0);
        let source: usize = rd(owner + 0x10);
        if source == 0 {
            return Ok(0);
        }
        let decl: usize = rd(source + 0x10);
        if rd::<usize>(a1 + DECL_CACHE) != decl {
            wr::<usize>(a1 + DECL_CACHE, decl);
        }
        Ok(decl)
    }
}

/// `[[a1+0x1318]+0x9BA0]`: the console context of the HAL (null natively).
///
/// # Safety
/// As [`collect`].
pub unsafe fn console_context(a1: usize) -> usize {
    unsafe {
        let owner: usize = rd(a1 + OWNER);
        if owner == 0 { 0 } else { rd(owner + HAL_CONTEXT_FROM_OWNER) }
    }
}

// ------------------------------------------------------------------ pending record

/// Per-HAL stage constants: the last span of each stage and the pending (unconsumed) set.
#[derive(Default)]
pub struct StageStore {
    hals: HashMap<usize, HalStage>,
}

#[derive(Default)]
struct HalStage {
    last_a: Option<StageSpan>,
    last_b: Option<StageSpan>,
    pending: Option<PendingStageConstants>,
}

impl StageStore {
    /// Records one `009210C0` call. A set the previous call left unconsumed is a refusal (the
    /// draw it belonged to never ran: a silent drop would lose constants).
    pub fn record(&mut self, pending: PendingStageConstants) -> Result<()> {
        let hal = self.hals.entry(pending.hal).or_default();
        if let Some(previous) = &hal.pending {
            bail!(
                "UI stage constants of HAL {:#x} were published again before a native draw consumed the previous set \
                 (stage A {} bytes, stage B {} bytes)",
                pending.hal,
                previous.ranges.a.as_ref().map_or(0, |s| s.bytes.len()),
                previous.ranges.b.as_ref().map_or(0, |s| s.bytes.len()),
            );
        }
        if let Some(span) = &pending.ranges.a {
            hal.last_a = Some(span.clone());
        }
        if let Some(span) = &pending.ranges.b {
            hal.last_b = Some(span.clone());
        }
        hal.pending = Some(pending);
        Ok(())
    }

    /// The consuming draw takes (and clears) the pending set.
    pub fn take(&mut self, hal: usize) -> Option<PendingStageConstants> {
        self.hals.get_mut(&hal)?.pending.take()
    }

    /// The span a stage holds now: its last publish, which survives draws without a new range.
    pub fn current(&self, hal: usize, stage: Stage) -> Option<&StageSpan> {
        let hal = self.hals.get(&hal)?;
        match stage {
            Stage::A => hal.last_a.as_ref(),
            Stage::B => hal.last_b.as_ref(),
        }
    }

    /// Frame end: every pending set must have been consumed.
    pub fn end_frame(&mut self) -> Result<()> {
        let stranded: Vec<usize> = self.hals.iter().filter(|(_, h)| h.pending.is_some()).map(|(hal, _)| *hal).collect();
        if let Some(hal) = stranded.first() {
            for hal in &stranded {
                self.hals.get_mut(hal).map(|h| h.pending = None);
            }
            bail!("UI stage constants of HAL {hal:#x} reached frame end without a native draw consuming them ({} HAL(s))", stranded.len());
        }
        Ok(())
    }
}

thread_local! {
    static STORE: RefCell<StageStore> = RefCell::new(StageStore::default());
}

/// The consuming draw owner takes the HAL's pending set (ordered UI recording is per thread).
pub fn take_pending(hal: usize) -> Option<PendingStageConstants> {
    STORE.with_borrow_mut(|store| store.take(hal))
}

/// The span a stage of `hal` currently holds.
pub fn current_span(hal: usize, stage: Stage) -> Option<StageSpan> {
    STORE.with_borrow(|store| store.current(hal, stage).cloned())
}

/// Frame-end check of the thread's pending sets.
pub fn end_frame() -> Result<()> {
    STORE.with_borrow_mut(StageStore::end_frame)
}

/// Native `009210C0` for a HAL without a console context: collect, replay the CPU stores, record
/// the pending set. Returns the stock result (dead at every caller): 0.
///
/// # Safety
/// `a1` is a live HAL interface of the mapped title.
pub unsafe fn publish(a1: usize) -> Result<u64> {
    unsafe {
        let ranges = collect(a1)?;
        let tail = scalars(a1)?;
        let decl = apply_cpu_stores(a1)?;
        let hal = a1 - HAL_INTERFACE;
        STORE.with_borrow_mut(|store| store.record(PendingStageConstants { hal, ranges, decl, scalars: tail }))?;
        Ok(0)
    }
}

/// `HAL + 0x1248` is the interface (`startup_sf_child_material::INTERFACE`).
const HAL_INTERFACE: usize = 0x1248;

/// Entry export of the (not yet installed) `009210C0` cut: `rdi == a1`; returns 0.
///
/// # Safety
/// Only the byte-checked entry thunk calls this, with `[[a1+0x1318]+0x9BA0] == 0`.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_boundary_ui_stage_constants(a1: usize) -> u64 {
    match unsafe { publish(a1) } {
        Ok(result) => result,
        Err(error) => {
            // Named refusal: the title must not continue with constants silently dropped.
            sv_core::startup_guard_log::log_now(&format!("SkylineVice UI stage constants: refused ({error:#})"));
            std::process::abort()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: usize = 0xA000;
    const TABLE_A: usize = 0x9700;
    const TABLE_B: usize = 0x9900;

    /// A synthetic HAL interface in one buffer: `a1` at offset 0.
    struct Rig {
        mem: Vec<u64>,
    }

    impl Rig {
        fn new() -> Self {
            let mut rig = Rig { mem: vec![0u64; SIZE / 8] };
            let base = rig.base();
            // reflection records -> tables, tables absent (first = -1) everywhere
            rig.put(REFLECTION_A, base + 0x9100);
            rig.put(REFLECTION_B, base + 0x9200);
            rig.put(0x9100 + 0x10, base + TABLE_A);
            rig.put(0x9200 + 0x10, base + TABLE_B);
            for i in 0..SEMANTICS {
                rig.put::<i16>(TABLE_A + 10 * i, -1);
                rig.put::<i16>(TABLE_B + 10 * i, -1);
            }
            // pass entry slot words: +0xA = 0x0044, +0xC = 0x0048
            rig.put(PASS_ENTRY, base + 0x9300);
            rig.put::<u16>(0x9300 + 0xA, 0x44);
            rig.put::<u16>(0x9300 + 0xC, 0x48);
            // declaration owner -> source -> declaration q
            rig.put(DECL_OWNER, base + 0x9400);
            rig.put(0x9400 + 0x10, base + 0x9500);
            rig.put(0x9500 + 0x10, 0xDEC1usize);
            rig.put(OWNER, base + 0x9600);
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
        fn semantic(&mut self, i: usize, table: usize, first: i16, offset: i16, size: i16) {
            self.put(table + 10 * i, first);
            self.put(table + 10 * i + 2, offset);
            self.put(table + 10 * i + 6, size);
        }
        fn flag(&mut self, i: usize) {
            self.put::<u8>(FLAGS + i, 1);
        }
        fn fill_uniforms(&mut self) {
            // The synthetic interface embeds live pointers starting at OWNER.
            for dword in 0..(OWNER - UNIFORMS) / 4 {
                self.put::<u32>(UNIFORMS + 4 * dword, 0x1000_0000 + dword as u32);
            }
        }
    }

    #[test]
    fn a_semantic_in_both_tables_goes_to_stage_b_only() {
        let mut rig = Rig::new();
        rig.fill_uniforms();
        for (field, target) in [
            (OWNER, 0x9600),
            (REFLECTION_A, 0x9100),
            (REFLECTION_B, 0x9200),
            (DECL_OWNER, 0x9400),
            (PASS_ENTRY, 0x9300),
        ] {
            assert_eq!(rig.get::<usize>(field), rig.base() + target, "field {field:#x}");
        }
        rig.semantic(3, TABLE_A, 2, 20, 16);
        rig.semantic(3, TABLE_B, 4, 40, 32);
        rig.flag(3);
        let ranges = unsafe { collect(rig.base()) }.unwrap();
        assert!(ranges.a.is_none());
        let b = ranges.b.unwrap();
        assert_eq!(b.slot_word, 0x48);
        // end = (32 + 16 + 3) >> 2 = 12, first = 4: 8 vec4 = 128 bytes; src_dword = 40 - 16 = 24
        assert_eq!(b.bytes.len(), 128);
        assert_eq!(&b.bytes[..4], &(0x1000_0000u32 + 24).to_le_bytes());
    }

    #[test]
    fn buckets_take_min_first_max_end_and_the_first_flagged_source() {
        let mut rig = Rig::new();
        rig.fill_uniforms();
        rig.semantic(1, TABLE_A, 6, 30, 16); // end (16+24+3)>>2 = 10
        rig.semantic(5, TABLE_A, 2, 99, 8); // end (8+8+3)>>2 = 4; first flagged is semantic 1
        rig.flag(1);
        rig.flag(5);
        let ranges = unsafe { collect(rig.base()) }.unwrap();
        let a = ranges.a.unwrap();
        assert_eq!(a.slot_word, 0x44);
        assert_eq!(a.bytes.len(), 16 * (10 - 2));
        assert_eq!(&a.bytes[..4], &(0x1000_0000u32 + (30 - 24)).to_le_bytes());
        assert!(ranges.b.is_none());
    }

    #[test]
    fn empty_buckets_and_zero_slot_words_publish_nothing() {
        let mut rig = Rig::new();
        assert_eq!(unsafe { collect(rig.base()) }.unwrap(), StageRanges::default());
        rig.semantic(0, TABLE_B, 0, 0, 16);
        rig.flag(0);
        rig.put::<u16>(0x9300 + 0xC, 0);
        assert!(unsafe { collect(rig.base()) }.unwrap().b.is_none());
    }

    #[test]
    fn a_range_outside_the_uniform_array_is_refused() {
        let mut rig = Rig::new();
        rig.semantic(0, TABLE_A, 0x1000, 0, 16);
        rig.flag(0);
        assert!(unsafe { collect(rig.base()) }.is_err());
    }

    #[test]
    fn cpu_stores_clear_flags_and_cache_the_declaration() {
        let mut rig = Rig::new();
        rig.flag(7);
        rig.put::<u8>(0x60, 9);
        rig.put::<u32>(0x64, 9);
        rig.put::<u64>(TAIL_QWORD, u64::MAX);
        assert_eq!(unsafe { apply_cpu_stores(rig.base()) }.unwrap(), 0xDEC1);
        assert_eq!(rig.get::<[u8; 32]>(FLAGS), [0; 32]);
        assert_eq!((rig.get::<u8>(0x60), rig.get::<u32>(0x64), rig.get::<u64>(TAIL_QWORD)), (0, 0, 0));
        assert_eq!(rig.get::<usize>(DECL_CACHE), 0xDEC1);
        // no declaration source: cache untouched
        rig.put(0x9400 + 0x10, 0usize);
        rig.put(DECL_CACHE, 0x77usize);
        assert_eq!(unsafe { apply_cpu_stores(rig.base()) }.unwrap(), 0);
        assert_eq!(rig.get::<usize>(DECL_CACHE), 0x77);
    }

    #[test]
    fn publish_records_and_the_draw_takes_the_set() {
        let mut rig = Rig::new();
        rig.fill_uniforms();
        rig.semantic(2, TABLE_B, 0, 8, 16);
        rig.flag(2);
        rig.put::<u32>(SCALAR_COUNT, 2);
        rig.put::<[u32; 2]>(SCALARS, [11, 22]);
        // publish derives the HAL as a1 - 0x1248: place a1 inside the buffer so the key is stable
        let a1 = rig.base();
        let pending = {
            let ranges = unsafe { collect(a1) }.unwrap();
            let tail = unsafe { scalars(a1) }.unwrap();
            let decl = unsafe { apply_cpu_stores(a1) }.unwrap();
            PendingStageConstants { hal: 0xAA, ranges, decl, scalars: tail }
        };
        let mut store = StageStore::default();
        store.record(pending.clone()).unwrap();
        // unconsumed at the next call: named refusal
        assert!(store.record(pending.clone()).is_err());
        let taken = store.take(0xAA).unwrap();
        assert_eq!(taken.scalars, vec![11, 22]);
        assert_eq!(taken.decl, 0xDEC1);
        assert!(store.take(0xAA).is_none());
        // the stage keeps its last span for a draw without a new range
        // 00921176 / 009211AB: 16 dwords from offset 8 span four vec4s (64 bytes).
        let check_span = |store: &StageStore| {
            let bytes = &store.current(0xAA, Stage::B).unwrap().bytes;
            assert_eq!(bytes.len(), 64);
            assert_eq!(&bytes[..4], &(0x1000_0000u32 + 8).to_le_bytes());
            assert_eq!(&bytes[60..], &(0x1000_0000u32 + 23).to_le_bytes());
        };
        check_span(&store);
        store.record(PendingStageConstants { hal: 0xAA, ranges: StageRanges::default(), decl: 0, scalars: vec![] }).unwrap();
        check_span(&store);
        assert!(store.end_frame().is_err(), "a stranded set at frame end is a refusal");
        assert!(store.end_frame().is_ok(), "the refusal clears the stranded set");
    }

    #[test]
    fn a_null_console_context_is_read_through_the_hal_owner() {
        let rig = Rig::new();
        // The owner block (0x9600) is shorter than +0x9BA0, so only the absent-owner shape is
        // exercised: a1+0x1318 == 0 reads as no context.
        let mut bare = Rig::new();
        bare.put(OWNER, 0usize);
        assert_eq!(unsafe { console_context(bare.base()) }, 0);
        let _ = rig;
    }
}
