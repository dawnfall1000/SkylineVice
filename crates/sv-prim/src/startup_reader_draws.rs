//! Lowered draw and copy readers (target/handoff-reader-draws.md).
//!
//! ELF VAs; PE RVA = VA + 0x10000. `startup_reader_chokes` stops every native
//! view that reaches the ten descriptor copies inside the draw/copy emitters
//! with a focused UD2. This module moves the cut up to the engine operations
//! themselves, where their inputs still carry engine meaning:
//!
//! * `DRAW-INDEXED` `0008DF30(ctx, index_count, first_index, vertex_offset)`.
//! * `DRAW-AUTO`    `0006E830(ctx, vertex_count, first_vertex)`; engine
//!   primitive 0x13 (ctx+1222D) expands quads through the global quad index
//!   object `0E3CF370` (6 indices per 4 vertices).
//! * `COPY`         `0026A900(ctx, dst_region, src_region)`.
//!
//! Each entry (8-byte prologue) classifies the bound state through the primitive
//! owners (`reader_chokes::resolve_binding`: texfamily token, rawview
//! `acquire`, misc `live_descriptor`, registered resolvers). Only pointer
//! identity is used for owner matching; console words are never read.
//!
//! * Everything stock -> 0, the stock body replays unchanged (its descriptor
//!   reads stay guarded by reader_chokes).
//! * Native targets / views / index object, and every other input native or
//!   engine CPU data -> the operation is recorded natively on the active
//!   recording and the thunk returns to the caller (1). A draw is recorded
//!   inside `reader_chokes::begin_rendering`; a copy is a transfer outside any
//!   rendering scope (Vulkan forbids copies inside one).
//! * Mixed stock/native inputs, unresolved views, or an engine branch that is
//!   not lowered (draw callback, pending deferred ops, unmapped shader slot,
//!   untracked image read) -> focused UD2 (2).
//!
//! The native draw skips only console packaging: dirty bits at ctx+0x20 stay
//! pending (the next stock draw re-emits them), register caches (ctx+4905C,
//! +49060) and legacy-storage refcounts are untouched, so they still describe
//! the console stream. The engine-visible "work recorded" byte ctx+0x12124 is
//! set as the stock body sets it unconditionally (0008E063 / 0006E967).
//!
//! Status protocol: 0 stock, 1 native, 2 focused stop.

#![allow(unexpected_cfgs, dead_code)]

use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};
use std::sync::{Arc, Mutex};

use crate::bind_tables;
use crate::startup_reader_chokes as chokes;
use chokes::{ImageRole, ImageUse, Lease, NativeBinding, Recording};

pub const STOCK: u32 = 0;
pub const NATIVE: u32 = 1;
pub const STOP: u32 = 2;

/// Owner tag of the ordered-UI mounted TXD sample (`startup_sf_publish` publishes it).
pub const MOUNTED_TXD_SAMPLE_OWNER: &str = "ordered-ui-mounted-txd";
/// Terrain rectangle-list primitive (`startup_terrain_raster::RECT_LIST_PRIMITIVE`).
pub const TERRAIN_RECT_LIST_PRIMITIVE: u8 = 0x11;
pub const OP_DRAW_INDEXED: u32 = 0x0008_DF30;
pub const OP_DRAW_AUTO: u32 = 0x0006_E830;
pub const OP_COPY: u32 = 0x0026_A900;
/// Mip generation (r27-t3): compute arm / library arm, both `(wrapper, first source mip)`.
pub const OP_MIPGEN_IM: u32 = 0x0198_7BE0;
pub const OP_MIPGEN_LIB: u32 = 0x0854_0930;

#[doc(hidden)]
pub const PE_SHIFT: usize = 0x10000;

// ---- renderer context (static, ELF disassembly of 0008DF30 / 0006E830)
/// Pending dirty qword merged at entry (0008DF6E) with this mask (xmmword 09AB6820).
const CTX_DIRTY: usize = 0x20;
const CTX_DIRTY_MERGED: usize = 0x123B0;
const DIRTY_MASK: u64 = 0x0000_03FF_FFFD_FFFF;
/// Bits that call the context callback at ctx+121A0 (0008DF64..DFA5).
const CALLBACK_BITS: u64 = 0x0000_0300_0000_0000;
const CTX_CALLBACK: usize = 0x121A0;
/// Slot tables: A/B at ctx+0x40 (0008E4A0, 0008EA4A), C/D at ctx+0x39C0
/// (0008EA9A, 0008EAEA), F at ctx+0x5540 (0008EB20). Pending CPU constant
/// sizes: A at ctx+0x6200 (0008E4E4), F at ctx+0x7080 (0008EB66).
const CTX_SLOTS_AB: usize = 0x40;
const CTX_SLOTS_CD: usize = 0x39C0;
const CTX_SLOTS_F: usize = 0x5540;
const CTX_PENDING_A: usize = 0x6200;
const CTX_PENDING_F: usize = 0x7080;
const SLOT_COUNT: usize = 0x800; // 11-bit slot index

/// Bind an owner-qualified native storage range at the engine's class-A bind
/// choke. Only the CPU slot identity is published, never a descriptor or
/// Vulkan handle. An ordinary engine rebinding of the same slot supersedes it.
/// `token` must be admitted by the shared early resolver, even after retirement.
///
/// S3 §3 adapter: the native form is [`bind_graphics_storage_native`] (no `ctx`). While stock
/// binds still write the title context, this keeps writing the title slot exactly as before and
/// mirrors the bind into the context's native tables (`bind_tables::context`, keyed by the
/// title context identity) so S5's native dispatcher finds the same state.
pub unsafe fn bind_graphics_storage(ctx: usize, semantic: u16, token: usize) -> Result<()> {
    if semantic == 0 {
        return Ok(());
    }
    let slot = (semantic >> 2) as usize;
    ensure!(ctx != 0 && slot < SLOT_COUNT && token != 0, "invalid graphics storage bind");
    unsafe {
        let pending = (ctx + CTX_PENDING_A + 2 * slot) as *mut u16;
        let word = (ctx + CTX_SLOTS_AB + 8 * slot) as *mut usize;
        if word.read_unaligned() != token || pending.read_unaligned() != 0 {
            word.write_unaligned(token);
            pending.write_unaligned(0);
            let dirty = (ctx + CTX_DIRTY) as *mut u64;
            dirty.write_unaligned(dirty.read_unaligned() | (1 << (semantic & 3)));
        }
    }
    if slot < bind_tables::table::C0_SLOTS {
        if let Some(key) = bind_tables::ContextKey::title(ctx) {
            bind_tables::context::with_tables(key, false, |tables| bind_graphics_storage_native(tables, semantic, token))?;
        }
    }
    Ok(())
}

/// S3 §3: `bind(gfx, c0, semantic, NativeToken(token))`, no title memory. The token is
/// resolved at draw time through the registered owner resolvers and the early resolver.
pub fn bind_graphics_storage_native(tables: &mut bind_tables::BindTables, semantic: u16, token: usize) -> Result<bool> {
    let token = std::num::NonZeroUsize::new(token).context("null graphics storage token")?;
    tables.gfx.bind_token(semantic, token)
}

/// Linked pass and colour recipe installed by 011DE090.
#[doc(hidden)]
pub const CTX_PASS: usize = 0x121D8;
const CTX_RECIPE: usize = 0x125D8;
const CTX_WORK: usize = 0x12124;
/// Engine primitive code (0006E98E; 0x13 = quad list).
const CTX_PRIMITIVE: usize = 0x1222D;
const PRIMITIVE_QUADS: u8 = 0x13;
/// Index object (its +18 is the stock index address, 0008E0A8) and the index
/// size shift applied to first_index (0008E0A0).
const CTX_INDEX_OBJECT: usize = 0x124C8;
const CTX_INDEX_SHIFT: usize = 0x49064;
/// Draw modifier: the stock emits the draw only if bits 29..31 are set (0008E090).
const CTX_DRAW_MODIFIER: usize = 0x49068;
const DRAW_ENABLE: u64 = 0xE000_0000;
/// Deferred renderer operations 0026A900 processes first (0026A945).
const CTX_DEFERRED: usize = 0x1E690;
/// Global quad index object read by the 0x13 arm of 0006E830.
static QUAD_INDEX_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("ReaderDrawsQuadIndexCell"));
// ---- linked pass (0008E124 r13 = pass; 0008E406 table = [pass+0x30+8*stage])
const PASS_TABLES: usize = 0x30;
const PASS_STAGE_BYTES: usize = 0x50;
const STAGES: usize = 4;
const TABLE_COUNTS: usize = 0x0A; // A,B,C,D at +A..+D, F at +F
/// Cooked flag: 085146B0 sets it to 1 (08514AF4) on every side record it cooks, and 0851F840 cooks
/// every +CE8 record before 08514DC0 links it, so a linked stock table always reads 1 (r55-n1).
const TABLE_COOKED: usize = 0x0E;
const TABLE_ENTRIES: usize = 0x18;
// ---- copy region records (0026A900 a2/a3)
const REGION_KIND: usize = 0x00;
const REGION_OBJECT: usize = 0x08;
const REGION_BOX: usize = 0x20; // x0 y0 z0 x1 y1 z1 (u32)
const REGION_SUBRESOURCE: usize = 0x38; // -1 = all, else mip + mips*(slice + slices*plane)
const OBJECT_KIND: usize = 0x10; // u16; (& 0x1F80) == 0x980 = texture backing
const OBJECT_VIEW: usize = 0x28;
const BACKING_FLAGS: usize = 0x0E;

#[doc(hidden)]
pub unsafe fn rd<T: Copy>(p: usize) -> T {
    unsafe { (p as *const T).read_unaligned() }
}

// --------------------------------------------------------------- pass slots

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Table {
    /// 16-byte buffer descriptors at ctx+0x40; may carry pending CPU constants.
    A,
    /// 32-byte image descriptors at ctx+0x40.
    B,
    /// 16-byte buffer descriptors at ctx+0x39C0.
    C,
    /// 32-byte image descriptors at ctx+0x39C0.
    D,
    /// 8-byte buffer addresses at ctx+0x5540; may carry pending CPU constants.
    F,
}

/// One entry of a linked pass resource table: stage, table, ctx slot and the
/// shader user-data dword it feeds (bits 16..25).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SlotKey {
    pub stage: u8,
    pub table: Table,
    pub slot: u16,
    pub dword: u16,
}

#[derive(Clone, Debug)]
pub enum SlotView {
    /// Null slot (the stock writes a zero descriptor).
    Null,
    Native(NativeBinding),
    /// Engine CPU constants pending upload (pointer, size) — engine meaning, no console words.
    Cpu { ptr: usize, len: usize },
}

pub enum Classified {
    Stock,
    Unresolved(String),
    View(SlotView),
}

/// The pass resource entries, in the stock consumption order (A,B,C,D,F per
/// stage whose stage byte is not 0xFF).
pub unsafe fn pass_slots(pass: usize) -> Result<Vec<SlotKey>> {
    ensure!(pass != 0, "no linked pass bound at ctx+121D8");
    let mut out = Vec::new();
    for stage in 0..STAGES {
        if unsafe { rd::<u8>(pass + PASS_STAGE_BYTES + stage) } == 0xFF {
            continue;
        }
        let table = unsafe { rd::<usize>(pass + PASS_TABLES + 8 * stage) };
        ensure!(table != 0, "stage {stage} has no resource table");
        ensure!(
            unsafe { rd::<u8>(table + TABLE_COOKED) } == 1,
            "stage {stage} table +0E is not the cooked flag 085146B0 sets"
        );
        let mut cursor = table + TABLE_ENTRIES;
        for (field, kind) in [(0usize, Table::A), (1, Table::B), (2, Table::C), (3, Table::D), (5, Table::F)] {
            let count = unsafe { rd::<u8>(table + TABLE_COUNTS + field) };
            for _ in 0..count {
                let word = unsafe { rd::<u32>(cursor) };
                cursor += 4;
                out.push(SlotKey {
                    stage: stage as u8,
                    table: kind,
                    slot: (word & 0x7FF) as u16,
                    dword: ((word >> 16) & 0x3FF) as u16,
                });
            }
        }
    }
    Ok(out)
}

unsafe fn classify_record(image: usize, record: usize) -> Classified {
    if record == 0 {
        return Classified::View(SlotView::Null);
    }
    match chokes::resolve_binding(image, record) {
        Ok(Some(binding)) => Classified::View(SlotView::Native(binding)),
        Ok(None) => Classified::Stock,
        Err(error) => Classified::Unresolved(format!("{error:#}")),
    }
}

/// S3 §3: the reader choke over the native bind tables. The slot entry comes from the
/// context's native [`bind_tables::BindTables`] when S5 marked that context authoritative, and
/// otherwise from the title context words through the transitional [`title_entry`] adapter (to be
/// deleted with the title-memory reads); the resolution rules are one function,
/// [`bind_tables::resolve`], in the stock order (TXD hook, pending-len, owner resolvers, null F
/// default address, record / inline / transient).
pub unsafe fn classify_slot(image: usize, ctx: usize, key: SlotKey) -> Classified {
    unsafe { classify_slot_in(image, ctx, key, true) }
}

/// Return the graphics classification and the record selected by the same
/// lookup. A job or native context can supply it even when the block is empty.
/// Pending CPU constants and native tokens are not view records.
///
/// # Safety
/// Same conditions as [`classify_slot`]. The address conveys no ownership.
pub unsafe fn classify_slot_with_record(image: usize, ctx: usize, key: SlotKey) -> (Classified, Option<usize>) {
    let (resolved, record) = unsafe { resolve_slot_in(image, ctx, key, true) };
    (classified(resolved), record)
}

/// Like [`classify_slot_with_record`], but allow sharing a selected large structured
/// CPU upload when every shader alias of this key is proven read-only.
///
/// # Safety
/// Same conditions as [`classify_slot`]. The frame must own the draw recording,
/// and the proof must cover all consumers of this binding in the draw.
pub unsafe fn classify_read_only_slot_with_record(
    image: usize, ctx: usize, key: SlotKey, frame: sv_frame::FrameGeneration,
    read_only: impl Fn() -> bool,
) -> (Classified, Option<usize>) {
    let (resolved, record) = unsafe {
        resolve_slot_with_proof(image, ctx, key, true, Some((frame, &read_only)))
    };
    (classified(resolved), record)
}

/// [`classify_slot`] with the job overlay made explicit. te3ff (c): inside a native job scope
/// (`ctx` is the thread render state block) a draw's key first consults the running job's S3
/// graphics domain ([`register_job_graphics_entry`]): natively published camera T/P/K blocks and
/// frame-constant rows live only there. Compute dispatches (`graphics_overlay = false`) and every
/// other `ctx` keep the previous lookup byte for byte.
unsafe fn classify_slot_in(image: usize, ctx: usize, key: SlotKey, graphics_overlay: bool) -> Classified {
    classified(unsafe { resolve_slot_in(image, ctx, key, graphics_overlay) }.0)
}

/// Give an engine row producer a chance to supply an absent address binding.
/// An existing record, including one only stock can interpret, keeps precedence.
///
/// # Safety
/// Same conditions as [`classify_slot`]. CPU views returned by the producer
/// must remain readable through the caller's draw upload.
pub unsafe fn classify_with_frame_row(
    image: usize, ctx: usize, key: SlotKey,
    row: impl FnOnce() -> Result<Option<SlotView>>,
) -> Result<Classified> {
    let (resolved, _) = unsafe { resolve_slot_in(image, ctx, key, true) };
    with_frame_row(resolved, row)
}

fn with_frame_row(resolved: bind_tables::Resolution, row: impl FnOnce() -> Result<Option<SlotView>>) -> Result<Classified> {
    if matches!(resolved, bind_tables::Resolution::DefaultAddress) {
        if let Some(view) = row()? {
            return Ok(Classified::View(view));
        }
    }
    Ok(classified(resolved))
}

fn selected_record(entry: Option<&bind_tables::SlotEntry>) -> Option<usize> {
    let entry = entry?;
    match &entry.bound {
        bind_tables::Bound::Record(p) if entry.pending == 0 => Some(p.get()),
        _ => None,
    }
}

unsafe fn resolve_slot_in(
    image: usize, ctx: usize, key: SlotKey, graphics_overlay: bool,
) -> (bind_tables::Resolution, Option<usize>) {
    unsafe { resolve_slot_with_proof(image, ctx, key, graphics_overlay, None) }
}

unsafe fn resolve_slot_with_proof(
    image: usize, ctx: usize, key: SlotKey, graphics_overlay: bool,
    read_only: Option<(sv_frame::FrameGeneration, &dyn Fn() -> bool)>,
) -> (bind_tables::Resolution, Option<usize>) {
    let block = in_block_scope(ctx);
    let job = if graphics_overlay && block { job_graphics_entry(key) } else { None };
    let native = if job.as_ref().is_some_and(entry_is_set) {
        None
    } else {
        bind_tables::ContextKey::title(ctx).and_then(|k| bind_tables::context::authoritative_entry(k, key, false))
    };
    let (entry, title) = select_entry(block, job, native, || unsafe { title_entry(ctx, key) });
    let resolver = ReaderResolver { image, ctx, title, read_only };
    (bind_tables::resolve(&resolver, key, entry.as_ref()), selected_record(entry.as_ref()))
}

/// Slot source precedence: a set entry of the running job's S3 graphics domain, then an
/// authoritative native context entry, then the context words. The bool is "the entry came from
/// the context words" (inline records are then context addresses).
///
/// In the thread render state block (`block`) a nonempty entry the title's own block holds for
/// the slot (written by the engine's bind helpers for this very draw) beats a job overlay entry,
/// which may be stale from an earlier draw; outside the block the order above is unchanged.
fn select_entry(
    block: bool,
    job: Option<bind_tables::SlotEntry>,
    authoritative: Option<Option<bind_tables::SlotEntry>>,
    title: impl FnOnce() -> bind_tables::SlotEntry,
) -> (Option<bind_tables::SlotEntry>, bool) {
    let mut held = None;
    let mut title = Some(title);
    if block {
        let entry = (title.take().expect("title closure"))();
        if entry_is_set(&entry) {
            return (Some(entry), true);
        }
        held = Some(entry);
    }
    if let Some(entry) = job.filter(entry_is_set) {
        return (Some(entry), false);
    }
    match authoritative {
        Some(entry) => (entry, false),
        None => (Some(held.unwrap_or_else(|| (title.take().expect("title closure"))())), true),
    }
}

/// An S3 entry that holds something (a bound view/token/transient or pending CPU constants).
fn entry_is_set(entry: &bind_tables::SlotEntry) -> bool {
    !entry.bound.is_null() || entry.pending != 0
}

/// The running native job's S3 graphics-domain entry for `key` on this thread (`None` when no
/// job runs or the key is outside the table). Registered by the job services owner.
pub type JobGraphicsEntry = fn(SlotKey) -> Option<bind_tables::SlotEntry>;
static JOB_GRAPHICS_ENTRY: Mutex<Option<JobGraphicsEntry>> = Mutex::new(None);

pub fn register_job_graphics_entry(source: JobGraphicsEntry) {
    if let Ok(mut slot) = JOB_GRAPHICS_ENTRY.lock() {
        *slot = Some(source);
    }
}

fn job_graphics_entry(key: SlotKey) -> Option<bind_tables::SlotEntry> {
    let source = (*JOB_GRAPHICS_ENTRY.lock().ok()?)?;
    source(key)
}

fn classified(r: bind_tables::Resolution) -> Classified {
    use bind_tables::Resolution as R;
    match r {
        R::Null => Classified::View(SlotView::Null),
        // 0008EB28: a null F slot binds the stock global default address.
        R::DefaultAddress | R::Stock => Classified::Stock,
        R::Native(b) => Classified::View(SlotView::Native(b)),
        R::Cpu { ptr, len } => Classified::View(SlotView::Cpu { ptr, len }),
        R::Unresolved(why) => Classified::Unresolved(why),
    }
}

/// Transitional adapter: the entry the title context holds for `key` (slot word and, for tables
/// A and F, the pending CPU-constant cell `0008E4E4` / `0008EB66`). The word is kept as a record
/// identity; the context-inline record of `00936560` / `01342DE0` is recognised by
/// [`ReaderResolver::record`] (it needs the context address).
///
/// # Safety
/// `ctx` is the live title renderer context.
unsafe fn title_entry(ctx: usize, key: SlotKey) -> bind_tables::SlotEntry {
    let slot = key.slot as usize;
    let (table, pending) = match key.table {
        Table::A => (CTX_SLOTS_AB, Some(CTX_PENDING_A)),
        Table::B => (CTX_SLOTS_AB, None),
        Table::C | Table::D => (CTX_SLOTS_CD, None),
        Table::F => (CTX_SLOTS_F, Some(CTX_PENDING_F)),
    };
    let word = unsafe { rd::<usize>(ctx + table + 8 * slot) };
    let pending = pending.map_or(0, |cells| unsafe { rd::<u16>(ctx + cells + 2 * slot) });
    bind_tables::SlotEntry { bound: bind_tables::Bound::record(word), pending, sampler: bind_tables::table::NO_SAMPLER }
}

/// The engine identity of the block's slot record, for native access declarations.
/// # Safety
/// `ctx` is the currently installed block; `key` came from the linked pass.
pub unsafe fn block_slot_record(ctx: usize, key: SlotKey) -> usize {
    match unsafe { title_entry(ctx, key) }.bound {
        bind_tables::Bound::Record(record) => record.get(),
        _ => 0,
    }
}

/// The owners `classify_slot` consults.
struct ReaderResolver<'a> {
    image: usize,
    ctx: usize,
    read_only: Option<(sv_frame::FrameGeneration, &'a dyn Fn() -> bool)>,
    /// The entry came from the title context (inline records are context addresses).
    title: bool,
}

pub fn share_inline_upload(
    table: Table,
    buffer: &crate::startup_ctx_inline_buffer::InlineBuffer,
    prove: impl FnOnce() -> bool,
) -> bool {
    table == Table::A
        && buffer.bytes > 0x1_0000
        && buffer.format == crate::startup_ctx_inline_buffer::InlineFormat::Structured
        && prove()
}

impl bind_tables::SlotResolver for ReaderResolver<'_> {
    fn sampled_hook(&self, key: SlotKey, word: usize) -> Result<Option<NativeBinding>> {
        #[cfg(not(reader_chokes_fixture))]
        {
            let pass = unsafe { rd::<usize>(self.ctx + CTX_PASS) };
            unsafe { crate::host_services::take_txd_sample(self.image, self.ctx, pass, key, word) }
        }
        #[cfg(reader_chokes_fixture)]
        {
            let _ = (key, word);
            Ok(None)
        }
    }

    fn owner_view(&self, key: SlotKey, word: usize) -> Option<SlotView> {
        owner_slot_view(self.image, self.ctx, key, word)
    }

    fn record(&self, key: SlotKey, record: usize) -> Result<Option<NativeBinding>> {
        if self.title && key.table == Table::A {
            // r311: the context-inline buffer record of 00936560 / 01342DE0 needs the context.
            return unsafe { chokes::resolve_slot_binding(self.image, self.ctx, key.slot, record) };
        }
        chokes::resolve_binding(self.image, record)
    }

    fn inline(&self, key: SlotKey, buffer: &crate::startup_ctx_inline_buffer::InlineBuffer) -> Result<Option<NativeBinding>> {
        // Defer reflection until overlay selection, pending constants and any
        // registered owner have all yielded to the CPU inline descriptor.
        if let Some((frame, prove)) = self.read_only
            && share_inline_upload(key.table, buffer, prove)
        {
            return unsafe { crate::startup_ctx_inline_buffer::bind_cpu_read_only(self.image, buffer, frame) }.map(Some);
        }
        chokes::resolve_inline(self.image, buffer).map(Some)
    }
}

/// Owner resolver for an engine slot record the generic classifier cannot name: the owner that
/// published the record's engine inputs answers with their view (r57: the terrain structured CPU
/// binds of `00936560`, `startup_terrain_raster::pass::resolve_slot`). `None` = not its record.
pub type SlotResolver = fn(image: usize, ctx: usize, key: SlotKey, word: usize) -> Option<SlotView>;
static SLOT_RESOLVERS: Mutex<Vec<SlotResolver>> = Mutex::new(Vec::new());

pub fn register_slot_resolver(resolver: SlotResolver) -> Result<()> {
    let mut all = SLOT_RESOLVERS.lock().ok().context("reader draw slot resolver lock poisoned")?;
    if !all.iter().any(|known| *known as usize == resolver as usize) {
        all.push(resolver);
    }
    Ok(())
}

fn owner_slot_view(image: usize, ctx: usize, key: SlotKey, word: usize) -> Option<SlotView> {
    if word == 0 {
        return None;
    }
    let resolvers = SLOT_RESOLVERS.lock().ok()?.clone();
    resolvers.into_iter().find_map(|resolve| resolve(image, ctx, key, word))
}

/// Owner proof that slots of the bound pass are never read by the pass's lowered program: the owner of
/// the exact pass identity joins its lowered stages with `keys` and answers the keys that join maps to
/// no descriptor and no vertex stream (`SlotTarget::Unused`). `None` = not its pass / nothing proven.
pub type UnreadSlots = fn(image: usize, ctx: usize, pass: usize, keys: &[SlotKey]) -> Option<Vec<SlotKey>>;
static UNREAD_SLOTS: Mutex<Vec<UnreadSlots>> = Mutex::new(Vec::new());

pub fn register_unread_slots(owner: UnreadSlots) -> Result<()> {
    let mut all = UNREAD_SLOTS.lock().ok().context("reader draw unread-slot owner lock poisoned")?;
    if !all.iter().any(|known| *known as usize == owner as usize) {
        all.push(owner);
    }
    Ok(())
}

/// Keys of `keys` the first answering owner proves unread (empty when no owner answers).
fn proven_unread_slots(image: usize, ctx: usize, pass: usize, keys: &[SlotKey]) -> Vec<SlotKey> {
    let Ok(owners) = UNREAD_SLOTS.lock().map(|o| o.clone()) else { return vec![] };
    owners.into_iter().find_map(|owner| owner(image, ctx, pass, keys)).unwrap_or_default()
}

/// Split the classified pass slots: a stock/unresolved slot is closed (bound as `SlotView::Null`,
/// never written) only when it is in `unread`; every other one stays a refusal. Views are kept.
fn close_unread(classified: Vec<(SlotKey, Classified)>, unread: &[SlotKey]) -> (Vec<(SlotKey, SlotView)>, Vec<SlotKey>, Vec<String>) {
    let mut slots = Vec::new();
    let mut closed = Vec::new();
    let mut problems = Vec::new();
    for (key, class) in classified {
        match class {
            Classified::View(view) => slots.push((key, view)),
            _ if unread.contains(&key) => {
                closed.push(key);
                slots.push((key, SlotView::Null));
            }
            Classified::Stock => problems.push(format!("{key:?} is a stock console view")),
            Classified::Unresolved(why) => problems.push(format!("{key:?}: {why}")),
        }
    }
    (slots, closed, problems)
}

// ------------------------------------------------------- pipeline providers

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawCall {
    Indexed { index_count: u32, first_index: u32, vertex_offset: i32, instances: u32 },
    Auto { vertex_count: u32, first_vertex: u32, instances: u32 },
}

/// Everything a provider needs to choose its lowered pipeline.
pub struct PipelineRequest<'a> {
    pub image: usize,
    pub ctx: usize,
    /// Linked pass at ctx+121D8 and colour recipe at ctx+125D8 (pointer identity).
    pub pass: usize,
    pub recipe: usize,
    /// Engine primitive code at ctx+1222D.
    pub primitive: u8,
    pub call: DrawCall,
    pub index_type: Option<vk::IndexType>,
    /// Attachment formats by colour slot (UNDEFINED = unbound) and depth.
    pub color_formats: &'a [vk::Format],
    pub depth_format: vk::Format,
    pub extent: vk::Extent2D,
    pub slots: &'a [(SlotKey, SlotView)],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotTarget {
    Descriptor {
        set: u32,
        binding: u32,
        ty: vk::DescriptorType,
        sampler: vk::Sampler,
        /// The shader adds the owner's `shader_offset` itself.
        shader_offset_ok: bool,
    },
    Vertex { binding: u32 },
    /// Exact reflected, read-only A-table buffer. Only this target admits a
    /// rotating root fallback when the title deliberately left A null.
    ReadOnlyFrameRoot { binding: u32, ty: vk::DescriptorType },
    /// Bound by the engine but not read by the lowered program.
    Unused,
}

/// A pipeline lowered for one pass/recipe/attachment set. The provider owns
/// the handles; `lease` keeps them alive until the recording's fence.
pub struct NativePipeline {
    pub pipeline: vk::Pipeline,
    pub layout: vk::PipelineLayout,
    pub set_layouts: Vec<vk::DescriptorSetLayout>,
    pub immutable_samplers: u32,
    /// Provider-owned descriptors not backed by a pass-table SlotKey.
    pub extra_descriptors: Vec<DescriptorWrite>,
    pub slots: Vec<(SlotKey, SlotTarget)>,
    pub viewport: vk::Viewport,
    pub scissor: vk::Rect2D,
    pub push: Vec<(vk::ShaderStageFlags, u32, Vec<u8>)>,
    pub lease: Lease,
    /// Replacement direct nonindexed draw for a provider-owned stream/topology.
    /// `None` preserves the engine call.
    pub call: Option<DrawCall>,
    /// Provider-owned vertex streams (engine vertex table or expanded geometry).
    pub extra_vertex: Vec<(u32, BufferSlice)>,
}

/// Ok(None) = "not my pass". Providers match the bound pass by identity, e.g.
/// with [`bound_pass_is`] against their retained effect.
pub type PipelineProvider = fn(&PipelineRequest<'_>, &Device) -> Result<Option<NativePipeline>>;
static PROVIDERS: Mutex<Vec<PipelineProvider>> = Mutex::new(Vec::new());

pub fn register_pipeline_provider(provider: PipelineProvider) -> Result<()> {
    let mut all = PROVIDERS.lock().ok().context("reader draw provider lock poisoned")?;
    if !all.iter().any(|known| *known as usize == provider as usize) {
        all.push(provider);
    }
    Ok(())
}

/// Generic providers (te3ff: FXDB world passes) asked only after every dedicated provider
/// declined, whatever the registration order: a dedicated owner of a pass keeps precedence.
static FALLBACK_PROVIDERS: Mutex<Vec<PipelineProvider>> = Mutex::new(Vec::new());

pub fn register_fallback_pipeline_provider(provider: PipelineProvider) -> Result<()> {
    let mut all = FALLBACK_PROVIDERS.lock().ok().context("reader draw fallback provider lock poisoned")?;
    if !all.iter().any(|known| *known as usize == provider as usize) {
        all.push(provider);
    }
    Ok(())
}

/// Whether `pass` is the linked pass the retained `effect` publishes for
/// technique `selector` and `variation` (effect +C68 technique words, bits
/// 15..23 = base pass; +C78 pass owners; +CF8 technique count; 011DE090).
pub unsafe fn bound_pass_is(effect: usize, selector: usize, variation: usize, pass: usize) -> bool {
    if effect == 0 || pass == 0 {
        return false;
    }
    unsafe {
        let count = rd::<u16>(effect + 0xCF8) as usize;
        let techniques = rd::<usize>(effect + 0xC68);
        let objects = rd::<usize>(effect + 0xC78);
        if selector >= count || techniques == 0 || objects == 0 {
            return false;
        }
        let base = ((rd::<u32>(techniques + 4 * selector) >> 15) & 0x1FF) as usize;
        rd::<usize>(objects + 8 * (base + variation)) == pass
    }
}

// ----------------------------------------------------------------- uploads

#[derive(Clone)]
pub struct BufferSlice {
    pub buffer: vk::Buffer,
    pub offset: vk::DeviceSize,
    pub range: vk::DeviceSize,
    pub lease: Lease,
}

/// Frame-owned host-visible upload (persistently mapped slice, retired on the
/// recording's timeline). Returns a slice holding exactly `bytes`.
pub type Uploader = fn(image: usize, bytes: &[u8], usage: vk::BufferUsageFlags) -> Result<BufferSlice>;
static UPLOADER: Mutex<Option<Uploader>> = Mutex::new(None);

pub fn register_uploader(uploader: Uploader) -> Result<()> {
    *UPLOADER.lock().ok().context("reader draw uploader lock poisoned")? = Some(uploader);
    Ok(())
}

const UPLOAD_WINDOW: u32 = 8192;

#[derive(Default)]
struct UploadStats {
    calls: u32,
    bytes: u64,
    largest: usize,
}

#[derive(Default)]
struct UploadWindow {
    calls: u32,
    bytes: u64,
    sites: std::collections::BTreeMap<(&'static str, u32, u32), UploadStats>,
}

impl UploadWindow {
    fn record(&mut self, file: &'static str, line: u32, usage: u32, len: usize) -> Option<String> {
        use std::fmt::Write;
        let stats = self.sites.entry((file, line, usage)).or_default();
        stats.calls += 1;
        stats.bytes = stats.bytes.saturating_add(len as u64);
        stats.largest = stats.largest.max(len);
        self.bytes = self.bytes.saturating_add(len as u64);
        self.calls += 1;
        if self.calls < UPLOAD_WINDOW {
            return None;
        }

        // Bound both the number of keys and the lifetime of each thread's counters.
        let window = std::mem::take(self);
        let mut rows: Vec<_> = window.sites.into_iter().collect();
        rows.sort_by_key(|(_, stats)| std::cmp::Reverse(stats.bytes));
        let mut report = format!(
            "SkylineVice upload sites thread={:?} calls={} bytes={} sites={}",
            std::thread::current().id(), window.calls, window.bytes, rows.len()
        );
        for ((file, line, usage), stats) in rows.into_iter().take(5) {
            let _ = write!(report, " [{file}:{line} usage={usage:#x} calls={} bytes={} max={}]",
                stats.calls, stats.bytes, stats.largest);
        }
        Some(report)
    }
}

#[track_caller]
pub fn upload(image: usize, bytes: &[u8], usage: vk::BufferUsageFlags) -> Result<BufferSlice> {
    let uploader = UPLOADER
        .lock()
        .ok()
        .context("reader draw uploader lock poisoned")?
        .context("no native upload owner registered for engine CPU constants")?;
    let slice = uploader(image, bytes, usage)?;
    static PROFILE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *PROFILE.get_or_init(|| std::env::var("SKYLINEVICE_DIAG_UPLOAD_SITES").is_ok_and(|v| v == "1")) {
        thread_local! {
            static WINDOW: std::cell::RefCell<UploadWindow> = Default::default();
        }
        let site = std::panic::Location::caller();
        let report = WINDOW.try_with(|window| {
            window.borrow_mut().record(site.file(), site.line(), usage.as_raw(), bytes.len())
        });
        if let Ok(Some(report)) = report {
            use std::io::Write;
            let _ = writeln!(std::io::stderr().lock(), "{report}");
        }
    }
    Ok(slice)
}

// ------------------------------------------------------- texel buffer views

/// A texel-buffer view for a native buffer binding, plus the lease that keeps the
/// view's buffer (and the view itself when it is owned) alive until the recording's fence.
#[derive(Clone)]
pub struct TexelBinding {
    pub view: vk::BufferView,
    /// Format of `view`: the numeric class the shader's texel declaration must match (VUID-*-format-07753).
    pub format: vk::Format,
    pub lease: Lease,
}

/// Resolves a native buffer binding to a texel view for a `UNIFORM_TEXEL_BUFFER` /
/// `STORAGE_TEXEL_BUFFER` descriptor (`startup_texel_views::provide`). The owner validates the
/// format features, texel-buffer limits and view window; an `Err` is a focused stop at bind.
pub type TexelProvider = fn(binding: &NativeBinding, ty: vk::DescriptorType) -> Result<TexelBinding>;
static TEXEL_PROVIDER: Mutex<Option<TexelProvider>> = Mutex::new(None);

pub fn register_texel_provider(provider: TexelProvider) -> Result<()> {
    *TEXEL_PROVIDER.lock().ok().context("reader draw texel provider lock poisoned")? = Some(provider);
    Ok(())
}

/// Resolve through the existing leased texel-view owner without a guest context.
pub fn texel_binding(binding: &NativeBinding, ty: vk::DescriptorType) -> Result<TexelBinding> {
    let provider = TEXEL_PROVIDER
        .lock()
        .ok()
        .context("reader draw texel provider lock poisoned")?
        .context("no native texel view owner registered for texel buffer descriptors")?;
    provider(binding, ty)
}

// ------------------------------------------------------- generic draw record

#[derive(Clone)]
pub enum DescriptorResource {
    Image { binding: NativeBinding, layout_use: ImageUse },
    Buffer(BufferSlice),
    /// A separately reflected sampler has no image view or image barrier.
    Sampler(Lease),
    /// Fully populated array; registry owns its handles until idle device retirement.
    SamplerArray(Arc<[vk::Sampler]>),
    /// `UNIFORM_TEXEL_BUFFER` / `STORAGE_TEXEL_BUFFER`: a typed buffer view (`texel_buffer_view`).
    Texel(TexelBinding),
    /// Owner-written `SAMPLED_IMAGE` array, element `i` at array element `i`. Every element of the
    /// layout's `descriptor_count` must be present (no partially bound arrays).
    ImageArray(Arc<[NativeBinding]>),
}

#[derive(Clone)]
pub struct DescriptorWrite {
    pub set: u32,
    pub binding: u32,
    pub ty: vk::DescriptorType,
    pub sampler: vk::Sampler,
    pub resource: DescriptorResource,
}

/// One native draw. The UI prepared-batch owner fills this from its own
/// mesh/material owners and calls [`record_in_scope`] inside its scope, or
/// [`record_draw`] to get the generic `begin_rendering` scope.
pub struct NativeDraw {
    pub pipeline: vk::Pipeline,
    pub layout: vk::PipelineLayout,
    pub set_layouts: Vec<vk::DescriptorSetLayout>,
    pub immutable_samplers: u32,
    pub descriptors: Vec<DescriptorWrite>,
    /// Vertex buffers by binding number.
    pub vertex: Vec<(u32, BufferSlice)>,
    pub index: Option<(BufferSlice, vk::IndexType)>,
    pub call: DrawCall,
    pub viewport: vk::Viewport,
    pub scissor: vk::Rect2D,
    pub push: Vec<(vk::ShaderStageFlags, u32, Vec<u8>)>,
    pub leases: Vec<Lease>,
}

struct PoolLease {
    device: Device,
    pool: vk::DescriptorPool,
}
impl Drop for PoolLease {
    fn drop(&mut self) {
        unsafe { self.device.destroy_descriptor_pool(self.pool, None) };
    }
}

/// Barriers for everything the draw reads, recorded before any rendering
/// scope: image layouts through the reader_chokes tracker, and one memory
/// dependency from earlier GPU writes to vertex/index/shader buffer reads.
pub unsafe fn prepare_reads(rec: &mut Recording<'_>, image: usize, draw: &NativeDraw) -> Result<()> {
    unsafe { prepare_graphics_reads(rec, image, draw, vk::PipelineStageFlags2::VERTEX_SHADER) }
}

/// Like `prepare_reads`, but the pre-raster shader is MeshEXT, not vertex.
pub unsafe fn prepare_mesh_reads(rec: &mut Recording<'_>, image: usize, draw: &NativeDraw) -> Result<()> {
    unsafe { prepare_graphics_reads(rec, image, draw, vk::PipelineStageFlags2::MESH_SHADER_EXT) }
}

/// Prepare mesh and fragment image reads before a rendering scope. The caller
/// declares its own mesh buffers independently of these descriptor writes.
pub fn prepare_mesh_images(rec: &mut Recording<'_>, image: usize, writes: &[DescriptorWrite]) -> Result<()> {
    prepare_graphics_images(rec, image, writes, vk::PipelineStageFlags2::MESH_SHADER_EXT)
}

fn prepare_graphics_images(
    rec: &mut Recording<'_>, image: usize, writes: &[DescriptorWrite], pre_raster: vk::PipelineStageFlags2,
) -> Result<()> {
    fn describe(write: &DescriptorWrite, index: usize, binding: &NativeBinding) -> String {
        let prefix = format!("graphics set {} binding {}[{index}] {binding:?}", write.set, write.binding);
        match binding {
            NativeBinding::Image { view, .. } => format!("{prefix} view {view:?}"),
            _ => prefix,
        }
    }
    let prepare = |rec: &mut Recording<'_>, binding: &NativeBinding, layout_use: ImageUse| -> Result<()> {
        #[cfg(not(reader_chokes_fixture))]
        if let NativeBinding::Image { owner, role, usage, lease, .. } = binding {
            if *owner == MOUNTED_TXD_SAMPLE_OWNER {
                ensure!(layout_use == ImageUse::Sampled && *role == ImageRole::Sampled
                    && *usage == vk::ImageUsageFlags::SAMPLED,
                    "ordered mounted TXD view is not an immutable sample");
                // Its lease owns the eager upload point, image and view.
                // Publication follows upload submission on graphics queue 0;
                // its final full-range barrier orders subsequent sampled reads
                // on that same queue. This read-only view never enters the
                // mutable image-layout tracker.
                (rec.retain)(lease.clone())?;
                return Ok(());
            }
        }
        chokes::use_graphics_image_at(rec, image, binding, layout_use, pre_raster,
            chokes::ReadPoint::BeforeRendering)
    };
    for write in writes {
        match &write.resource {
            DescriptorResource::Image { binding, layout_use } => {
                prepare(rec, binding, *layout_use).with_context(|| describe(write, 0, binding))?;
            }
            DescriptorResource::ImageArray(bindings) => {
                for (index, binding) in bindings.iter().enumerate() {
                    prepare(rec, binding, ImageUse::Sampled).with_context(|| describe(write, index, binding))?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

unsafe fn prepare_graphics_reads(
    rec: &mut Recording<'_>, image: usize, draw: &NativeDraw, pre_raster: vk::PipelineStageFlags2,
) -> Result<()> {
    prepare_graphics_images(rec, image, &draw.descriptors, pre_raster)?;
    let buffers = !draw.vertex.is_empty()
        || draw.index.is_some()
        || draw
            .descriptors
            .iter()
            .any(|w| matches!(w.resource, DescriptorResource::Buffer(_) | DescriptorResource::Texel(_)));
    if buffers {
        let barrier = vk::MemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
            .src_access_mask(vk::AccessFlags2::MEMORY_WRITE)
            .dst_stage_mask(
                vk::PipelineStageFlags2::VERTEX_INPUT
                    | pre_raster
                    | vk::PipelineStageFlags2::FRAGMENT_SHADER,
            )
            .dst_access_mask(
                vk::AccessFlags2::VERTEX_ATTRIBUTE_READ
                    | vk::AccessFlags2::INDEX_READ
                    | vk::AccessFlags2::UNIFORM_READ
                    | vk::AccessFlags2::SHADER_STORAGE_READ
                    // Storage descriptors may be written by either graphics stage.
                    // Include WAW visibility as well as read-after-write visibility.
                    | vk::AccessFlags2::SHADER_STORAGE_WRITE
                    | vk::AccessFlags2::SHADER_SAMPLED_READ,
            );
        unsafe {
            rec.device
                .cmd_pipeline_barrier2(rec.command, &vk::DependencyInfo::default().memory_barriers(&[barrier]));
        }
    }
    Ok(())
}

/// Scope-free draw: binds and draws inside the caller's rendering scope.
/// Image layouts must already be prepared ([`prepare_reads`]).
pub unsafe fn record_in_scope(rec: &mut Recording<'_>, draw: &NativeDraw) -> Result<()> {
    unsafe { record_in_scope_inner(rec, draw, None) }
}

/// Prepare descriptor sets and retain the draw's resources on its recording.
/// The caller binds the returned sets using the pipeline layout they were built for.
pub unsafe fn prepare_draw_sets(rec: &mut Recording<'_>, draw: &NativeDraw) -> Result<Vec<vk::DescriptorSet>> {
    let device = rec.device;
    for lease in &draw.leases {
        (rec.retain)(lease.clone())?;
    }
    // Descriptor sets: one pool per draw, retired with the recording.
    let mut sets = Vec::new();
    if !draw.set_layouts.is_empty() {
        let mut sizes: Vec<vk::DescriptorPoolSize> = Vec::new();
        for write in &draw.descriptors {
            let count = match &write.resource {
                DescriptorResource::SamplerArray(samplers) => {
                    ensure!(write.ty == vk::DescriptorType::SAMPLER && !samplers.is_empty(),
                        "invalid standalone sampler array descriptor");
                    u32::try_from(samplers.len())?
                }
                DescriptorResource::ImageArray(images) => {
                    ensure!(write.ty == vk::DescriptorType::SAMPLED_IMAGE && !images.is_empty(),
                        "invalid sampled image array descriptor");
                    u32::try_from(images.len())?
                }
                _ => 1,
            };
            match sizes.iter_mut().find(|s| s.ty == write.ty) {
                Some(size) => size.descriptor_count += count,
                None => sizes.push(vk::DescriptorPoolSize { ty: write.ty, descriptor_count: count }),
            }
        }
        if draw.immutable_samplers != 0 {
            match sizes.iter_mut().find(|s| s.ty == vk::DescriptorType::SAMPLER) {
                Some(size) => size.descriptor_count += draw.immutable_samplers,
                None => sizes.push(vk::DescriptorPoolSize { ty: vk::DescriptorType::SAMPLER, descriptor_count: draw.immutable_samplers }),
            }
        }
        if sizes.is_empty() {
            sizes.push(vk::DescriptorPoolSize { ty: vk::DescriptorType::UNIFORM_BUFFER, descriptor_count: 1 });
        }
        let pool = unsafe {
            device.create_descriptor_pool(
                &vk::DescriptorPoolCreateInfo::default()
                    .max_sets(draw.set_layouts.len() as u32)
                    .pool_sizes(&sizes),
                None,
            )?
        };
        (rec.retain)(Arc::new(PoolLease { device: device.clone(), pool }))?;
        sets = unsafe {
            device.allocate_descriptor_sets(
                &vk::DescriptorSetAllocateInfo::default()
                    .descriptor_pool(pool)
                    .set_layouts(&draw.set_layouts),
            )?
        };
        let mut images = Vec::new();
        let mut sampler_arrays = Vec::new();
        let mut image_arrays = Vec::new();
        let mut buffers = Vec::new();
        let mut texels = Vec::new();
        for write in &draw.descriptors {
            ensure!((write.set as usize) < sets.len(), "descriptor set {} outside the layout", write.set);
            match &write.resource {
                DescriptorResource::Image { binding, layout_use } => {
                    let NativeBinding::Image { view, lease, .. } = binding else { bail!("buffer in an image descriptor") };
                    (rec.retain)(lease.clone())?;
                    let layout = match layout_use {
                        ImageUse::Storage | ImageUse::ComputeStorageWrite | ImageUse::ComputeStorageReadWrite
                            | ImageUse::ComputeSampledGeneral => vk::ImageLayout::GENERAL,
                        _ => vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                    };
                    // AA2: storage writes need an identity-swizzle view of the same image.
                    let view = crate::startup_storage_views::descriptor_image_view(write.ty, *view)
                        .with_context(|| format!("set {} binding {}", write.set, write.binding))?;
                    images.push((write, vk::DescriptorImageInfo { sampler: write.sampler, image_view: view, image_layout: layout }));
                }
                DescriptorResource::Sampler(lease) => {
                    ensure!(write.ty == vk::DescriptorType::SAMPLER && write.sampler != vk::Sampler::null(),
                        "invalid standalone sampler descriptor");
                    (rec.retain)(lease.clone())?;
                    images.push((write, vk::DescriptorImageInfo::default().sampler(write.sampler)));
                }
                DescriptorResource::SamplerArray(samplers) => {
                    ensure!(samplers.iter().all(|&s| s != vk::Sampler::null()), "unpopulated sampler array element");
                    sampler_arrays.push((write, samplers.iter().map(|&s| vk::DescriptorImageInfo::default().sampler(s)).collect::<Vec<_>>()));
                }
                DescriptorResource::ImageArray(bindings) => {
                    let mut infos = Vec::with_capacity(bindings.len());
                    for binding in bindings.iter() {
                        let NativeBinding::Image { view, lease, .. } = binding else { bail!("buffer in a sampled image array") };
                        (rec.retain)(lease.clone())?;
                        infos.push(vk::DescriptorImageInfo { sampler: vk::Sampler::null(), image_view: *view, image_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL });
                    }
                    image_arrays.push((write, infos));
                }
                DescriptorResource::Buffer(slice) => {
                    (rec.retain)(slice.lease.clone())?;
                    buffers.push((write, vk::DescriptorBufferInfo { buffer: slice.buffer, offset: slice.offset, range: slice.range }));
                }
                DescriptorResource::Texel(texel) => {
                    ensure!(
                        matches!(
                            write.ty,
                            vk::DescriptorType::UNIFORM_TEXEL_BUFFER | vk::DescriptorType::STORAGE_TEXEL_BUFFER
                        ),
                        "texel view bound to descriptor {:?}",
                        write.ty
                    );
                    (rec.retain)(texel.lease.clone())?;
                    texels.push((write, texel.view));
                }
            }
        }
        let mut writes = Vec::new();
        for (write, info) in &images {
            writes.push(
                vk::WriteDescriptorSet::default()
                    .dst_set(sets[write.set as usize])
                    .dst_binding(write.binding)
                    .descriptor_type(write.ty)
                    .image_info(std::slice::from_ref(info)),
            );
        }
        for (write, info) in &buffers {
            writes.push(
                vk::WriteDescriptorSet::default()
                    .dst_set(sets[write.set as usize])
                    .dst_binding(write.binding)
                    .descriptor_type(write.ty)
                    .buffer_info(std::slice::from_ref(info)),
            );
        }
        for (write, infos) in &sampler_arrays {
            writes.push(vk::WriteDescriptorSet::default()
                .dst_set(sets[write.set as usize]).dst_binding(write.binding)
                .descriptor_type(vk::DescriptorType::SAMPLER).image_info(infos));
        }
        for (write, infos) in &image_arrays {
            writes.push(vk::WriteDescriptorSet::default()
                .dst_set(sets[write.set as usize]).dst_binding(write.binding)
                .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE).image_info(infos));
        }
        for (write, view) in &texels {
            writes.push(
                vk::WriteDescriptorSet::default()
                    .dst_set(sets[write.set as usize])
                    .dst_binding(write.binding)
                    .descriptor_type(write.ty)
                    .texel_buffer_view(std::slice::from_ref(view)),
            );
        }
        unsafe { device.update_descriptor_sets(&writes, &[]) };
    }
    Ok(sets)
}

unsafe fn record_in_scope_inner(
    rec: &mut Recording<'_>,
    draw: &NativeDraw,
    indirect: Option<(vk::Buffer, vk::DeviceSize)>,
) -> Result<()> {
    let sets = unsafe { prepare_draw_sets(rec, draw) }?;
    let device = rec.device;
    unsafe {
        let cb = rec.command;
        device.cmd_bind_pipeline(cb, vk::PipelineBindPoint::GRAPHICS, draw.pipeline);
        device.cmd_set_viewport(cb, 0, &[draw.viewport]);
        device.cmd_set_scissor(cb, 0, &[draw.scissor]);
        if !sets.is_empty() {
            device.cmd_bind_descriptor_sets(cb, vk::PipelineBindPoint::GRAPHICS, draw.layout, 0, &sets, &[]);
        }
        for (stages, offset, bytes) in &draw.push {
            device.cmd_push_constants(cb, draw.layout, *stages, *offset, bytes);
        }
        for (binding, slice) in &draw.vertex {
            (rec.retain)(slice.lease.clone())?;
            device.cmd_bind_vertex_buffers(cb, *binding, &[slice.buffer], &[slice.offset]);
        }
        if let Some((buffer, offset)) = indirect {
            device.cmd_draw_indirect(cb, buffer, offset, 1, DRAW_INDIRECT_BYTES);
            return Ok(());
        }
        match draw.call {
            DrawCall::Indexed { index_count, first_index, vertex_offset, instances } => {
                let (slice, ty) = draw.index.as_ref().context("indexed draw without an index buffer")?;
                (rec.retain)(slice.lease.clone())?;
                device.cmd_bind_index_buffer(cb, slice.buffer, slice.offset, *ty);
                device.cmd_draw_indexed(cb, index_count, instances, first_index, vertex_offset, 0);
            }
            DrawCall::Auto { vertex_count, first_vertex, instances } => {
                device.cmd_draw(cb, vertex_count, instances, first_vertex, 0);
            }
        }
    }
    Ok(())
}

/// Full draw over ctx's live native targets: read barriers, the generic
/// LOAD/STORE `begin_rendering` scope, the draw, end of scope.
pub unsafe fn record_draw(rec: &mut Recording<'_>, image: usize, ctx: usize, draw: &NativeDraw) -> Result<vk::Extent2D> {
    unsafe {
        prepare_reads(rec, image, draw)?;
        let extent = chokes::begin_rendering(rec, image, ctx)?;
        let result = record_in_scope(rec, draw);
        rec.device.cmd_end_rendering(rec.command);
        result.map(|()| extent)
    }
}

// -------------------------------------------------------- ctx-driven draws

const DRAW_INDIRECT_BYTES: u32 = std::mem::size_of::<vk::DrawIndirectCommand>() as u32;

fn indirect_record_offset(args: &BufferSlice, byte_offset: u32) -> Result<vk::DeviceSize> {
    let byte_offset = u64::from(byte_offset);
    ensure!(
        byte_offset + u64::from(DRAW_INDIRECT_BYTES) <= args.range,
        "indirect draw record exceeds the owned argument range"
    );
    let offset = args
        .offset
        .checked_add(byte_offset)
        .context("indirect draw offset overflow")?;
    ensure!(
        args.buffer != vk::Buffer::null()
            && offset % 4 == 0
            && offset.checked_add(u64::from(DRAW_INDIRECT_BYTES)).is_some(),
        "invalid indirect draw address"
    );
    Ok(offset)
}

/// Shared native recording half of the non-indexed indirect primitive. It
/// uses the same pipeline, descriptors and dynamic rendering as direct draws.
/// No argument readback: the dispatch writes the Vulkan command on the GPU.
///
/// # Safety
/// `args` must have INDIRECT_BUFFER usage and name an initialized Vulkan
/// DrawIndirectCommand written by compute on this queue. The caller owns
/// stock draw-enable/flush/bookkeeping decisions and any earlier cross-queue
/// dependency. In particular the writer must emit firstInstance=0 unless the
/// logical device has enabled drawIndirectFirstInstance.
pub unsafe fn record_indirect_draw(
    rec: &mut Recording<'_>,
    image: usize,
    ctx: usize,
    draw: &NativeDraw,
    args: &BufferSlice,
    byte_offset: u32,
) -> Result<vk::Extent2D> {
    ensure!(matches!(draw.call, DrawCall::Auto { .. }) && draw.index.is_none(),
        "non-indexed indirect draw requires a non-indexed pipeline recipe");
    let offset = indirect_record_offset(args, byte_offset)?;
    (rec.retain)(args.lease.clone())?;
    unsafe { prepare_reads(rec, image, draw)? };
    let barrier = vk::BufferMemoryBarrier2::default()
        .src_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
        .src_access_mask(vk::AccessFlags2::SHADER_STORAGE_WRITE)
        .dst_stage_mask(vk::PipelineStageFlags2::DRAW_INDIRECT)
        .dst_access_mask(vk::AccessFlags2::INDIRECT_COMMAND_READ)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .buffer(args.buffer)
        .offset(offset)
        .size(u64::from(DRAW_INDIRECT_BYTES));
    unsafe {
        rec.device.cmd_pipeline_barrier2(
            rec.command, &vk::DependencyInfo::default().buffer_memory_barriers(&[barrier]),
        );
        let extent = chokes::begin_rendering(rec, image, ctx)?;
        let result = record_in_scope_inner(rec, draw, Some((args.buffer, offset)));
        rec.device.cmd_end_rendering(rec.command);
        result.map(|()| extent)
    }
}

fn buffer_slice(binding: &NativeBinding, shader_offset_ok: bool) -> Result<BufferSlice> {
    let NativeBinding::Buffer { buffer, offset, range, shader_offset, lease, .. } = binding else {
        bail!("image bound where the lowered program reads a buffer");
    };
    ensure!(
        *shader_offset == 0 || shader_offset_ok,
        "native buffer needs shader offset {shader_offset} that the lowered program does not apply"
    );
    Ok(BufferSlice { buffer: *buffer, offset: *offset, range: *range, lease: lease.clone() })
}

unsafe fn cpu_bytes(ptr: usize, len: usize) -> Vec<u8> {
    unsafe { std::slice::from_raw_parts(ptr as *const u8, len).to_vec() }
}

fn image_handle(binding: &NativeBinding) -> Option<vk::Image> {
    match binding {
        NativeBinding::Image { image, .. } => Some(*image),
        _ => None,
    }
}

/// Classify and, when native, record a draw. `a`,`b`,`c` are the stock
/// arguments after ctx: indexed (count, first index, vertex offset), auto
/// (count, first vertex, -).
pub unsafe fn draw_entry(image: usize, op: u32, ctx: usize, a: u32, b: u32, c: u32) -> Result<u32> {
    unsafe { draw_primitive(image, op, ctx, a, b, c, 1, false, false, 0) }
}

/// Shared draw owner for 00074A50 (count, instance count, offset).
/// Keep the offset's unresolved UC register semantics out of the Native path.
/// te3ff: inside a native job scope the [`block_policy`] never replays stock.
pub unsafe fn rectangle_entry(image: usize, ctx: usize, count: u32, instances: u32, offset: u32) -> Result<u32> {
    block_policy(image, || sv_core::sym!("ApplyRetailRectanglePassAndDrawState") as u32, ctx, || unsafe {
        draw_primitive(image, OP_DRAW_AUTO, ctx, count, 0, 0, instances, true, true, offset)
    })
}

/// Retail direct auto (`0001F280`): no quad conversion or explicit UC write.
pub unsafe fn direct_auto_entry(image: usize, ctx: usize, count: u32) -> Result<u32> {
    unsafe { draw_primitive(image, OP_DRAW_AUTO, ctx, count, 0, 0, 1, true, false, 0) }
}

/// Retail instanced indexed (`00300190`): count, instances, first index, UC.
/// The final draw receives an index address, not a vertex-base adjustment.
/// te3ff: inside a native job scope the [`block_policy`] never replays stock.
pub unsafe fn instanced_index_entry(image: usize, ctx: usize, count: u32, instances: u32, first_index: u32, uc: u32) -> Result<u32> {
    block_policy(image, || sv_core::sym!("EmitRetailInstancedIndexedDraw") as u32, ctx, || unsafe {
        draw_primitive(image, OP_DRAW_INDEXED, ctx, count, first_index, 0, instances, true, false, uc)
    })
}

unsafe fn draw_primitive(image: usize, op: u32, ctx: usize, a: u32, b: u32, c: u32, instances: u32, scoped: bool, rectangle: bool, uc: u32) -> Result<u32> {
    unsafe { draw_primitive_with(image, op, ctx, a, b, c, instances, scoped, rectangle, uc, None) }
}

/// Records the native draw on the active recording instead of the direct
/// [`record_draw`] (r53-g1: the shared non-indexed indirect primitive `0006B7D0`).
#[doc(hidden)]
pub type IndirectRecorder<'a> = &'a mut dyn FnMut(&mut Recording<'_>, &NativeDraw) -> Result<vk::Extent2D>;

#[allow(clippy::too_many_arguments)]
#[doc(hidden)]
pub unsafe fn draw_primitive_with(image: usize, op: u32, ctx: usize, a: u32, b: u32, c: u32, instances: u32, scoped: bool, rectangle: bool, uc: u32, mut indirect: Option<IndirectRecorder<'_>>) -> Result<u32> {
    ensure!(ctx != 0, "null renderer context");
    let indexed = op == OP_DRAW_INDEXED;
    // te3ff: the thread render state block holds engine state only; its console caches
    // (ctx+0x49064 index shift) are never written, so engine-derived values replace them below.
    let block = in_block_scope(ctx);
    let primitive = unsafe { rd::<u8>(ctx + CTX_PRIMITIVE) };
    // ---- classification (pointer identity only)
    let mut native_needed = false;
    let mut problems: Vec<String> = Vec::new();
    let targets = unsafe { chokes::current_targets(image, ctx) };
    let target_state = match &targets {
        Ok(t) => {
            let any = t.color.iter().any(Option::is_some) || t.depth.is_some();
            native_needed |= any;
            any
        }
        Err(error) => {
            // All-stock sets bail with "stock console target"; mixed sets
            // also bail. Distinguish by probing for any native slot.
            let msg = format!("{error:#}");
            if unsafe { any_native_target(image, ctx) } {
                native_needed = true;
                problems.push(format!("attachments: {msg}"));
            }
            false
        }
    };
    #[cfg(not(reader_chokes_fixture))]
    let row181_vertex = if unsafe { rd::<u32>(ctx + 0x123C0) } != 0 {
        let shell = unsafe { rd::<usize>(ctx + 0x122B0) };
        let vertex = crate::host_services::draw_stream_zero(image, shell)?;
        native_needed |= vertex.is_some();
        vertex
    } else {
        None
    };
    let pass = unsafe { rd::<usize>(ctx + CTX_PASS) };
    let mut slots = Vec::new();
    let mut closed_slots: Vec<SlotKey> = Vec::new();
    // r54-p7: a native (passtables / row-180 interner) pass is not a stock linked pass. Walking it
    // reads neighbouring PassHandles as table pointers; stock cannot draw it either.
    #[cfg(not(reader_chokes_fixture))]
    let native_pass = pass != 0 && crate::host_services::pass_is_native(image, pass);
    #[cfg(reader_chokes_fixture)]
    let native_pass = false;
    native_needed |= native_pass;
    if pass != 0 {
        #[cfg(not(reader_chokes_fixture))]
        let keys = if native_pass {
            crate::host_services::native_pass_slots(image, pass)
        } else {
            unsafe { pass_slots(pass) }
        };
        #[cfg(reader_chokes_fixture)]
        let keys = unsafe { pass_slots(pass) };
        match keys {
            Ok(keys) => {
                let classified: Vec<(SlotKey, Classified)> =
                    keys.iter().map(|&key| (key, unsafe { classify_slot(image, ctx, key) })).collect();
                // Only a slot the pass owner proves unread is closed; any other stock or
                // unresolved slot still refuses the draw below.
                // Asked only for a draw that is native anyway (a stock draw replays stock).
                let native_view = classified.iter().any(|(_, c)| matches!(c, Classified::View(SlotView::Native(_))));
                let unread = if (native_needed || native_view)
                    && classified.iter().any(|(_, c)| !matches!(c, Classified::View(_)))
                {
                    proven_unread_slots(image, ctx, pass, &keys)
                } else {
                    vec![]
                };
                let (views, closed, refused) = close_unread(classified, &unread);
                native_needed |= views.iter().any(|(_, view)| matches!(view, SlotView::Native(_)));
                slots = views;
                closed_slots = closed;
                problems.extend(refused);
            }
            Err(error) => problems.push(format!("pass tables: {error:#}")),
        }
    } else {
        problems.push("no linked pass bound".into());
    }
    let quads = !indexed && primitive == PRIMITIVE_QUADS && (!scoped || rectangle);
    let index_object = if indexed {
        Some(unsafe { rd::<usize>(ctx + CTX_INDEX_OBJECT) })
    } else if quads {
        Some(unsafe { rd::<usize>(image + PE_SHIFT + (*QUAD_INDEX_CELL)) })
    } else {
        None
    };
    let mut index_binding = None;
    if let Some(object) = index_object {
        // Block scope: the index root is resolved through the raw-view root front first, as an
        // exact-bounds buffer with its lease; the descriptor resolver is only the fallback.
        let root = if block && object != 0 {
            match crate::startup_prim_rawview::resolve_root(image, object) {
                Ok(root) => root,
                Err(error) => {
                    problems.push(format!("index root: {error:#}"));
                    None
                }
            }
        } else {
            None
        };
        let classified = match root {
            Some(root) => Classified::View(SlotView::Native(root_buffer(root))),
            None => unsafe { classify_record(image, object) },
        };
        match classified {
            Classified::View(SlotView::Native(binding)) => {
                native_needed = true;
                index_binding = Some(binding);
            }
            Classified::View(_) => problems.push("null index object".into()),
            Classified::Stock => problems.push("stock console index object".into()),
            Classified::Unresolved(why) => problems.push(format!("index object: {why}")),
        }
    }
    if !native_needed {
        return Ok(STOCK);
    }
    ensure!(target_state, "native draw without a fully native attachment set: {problems:?}");
    // Only the terrain pass proves RCX is an allocator-relative first vertex
    // (000FC310 -> E7BB8E0 -> 011ED3CF). Other passes retain the UC guard.
    #[cfg(not(reader_chokes_fixture))]
    let terrain_rectangle = rectangle && !indexed
        && primitive == TERRAIN_RECT_LIST_PRIMITIVE
        && unsafe { crate::host_services::is_terrain_pass(image, pass) };
    #[cfg(reader_chokes_fixture)]
    let terrain_rectangle = false;
    // 0354C716 skips filling the stream, but still calls 011ED3A0 with count 0.
    let empty_terrain = terrain_rectangle && a == 0;
    ensure!(empty_terrain || problems.is_empty(), "native draw with stock/unresolved inputs: {problems:?}");
    // ---- engine branches the native path must honour
    let pending = (unsafe { rd::<u64>(ctx + CTX_DIRTY) } & DIRTY_MASK) | unsafe { rd::<u64>(ctx + CTX_DIRTY_MERGED) };
    ensure!(
        pending & CALLBACK_BITS == 0 || unsafe { rd::<usize>(ctx + CTX_CALLBACK) } == 0,
        "draw callback at ctx+121A0 is pending (not lowered)"
    );
    // These native entries bypass 00129BB0; do not skip its deferred drain.
    ensure!(!scoped || unsafe { rd::<u32>(ctx + CTX_DEFERRED) } == 0, "draw has pending deferred renderer operations");
    ensure!(!scoped || rectangle || indexed || primitive != PRIMITIVE_QUADS,
        "direct nonindexed quad topology is not lowered");
    #[cfg(not(reader_chokes_fixture))]
    let _scope = if scoped { crate::host_services::enter_native_emitter(ctx) } else { None };
    // Block scope: ctx+0x49068 is never initialised there (pseudoc 00129BB0:1305/1335 derives it
    // from linked pass +0x188, which a native 16-byte PassHandle does not have), so the host
    // decides from the owned pass; the pass is never dereferenced. Outside: the stock gate bits.
    let enabled = decide_draw_enable(
        block,
        if block { 0 } else { unsafe { rd::<u64>(ctx + CTX_DRAW_MODIFIER) } },
        if block { draw_enable_hook(image, pass) } else { None },
    )?;
    if block && !enabled {
        // The gate is kept as the existing path has it (te3ff (e)). In the block it reads the
        // console hardware-state cache ctx+0x49068 the block never initialises: make that visible.
        let pass = unsafe { rd::<usize>(ctx + CTX_PASS) };
        sv_core::startup_guard_log::observe_once("thread render state draw-enable gate", u64::from(op), || {
            format!(
                "entry {op:08X}: ctx+0x49068 & 0xE0000000 == 0 in the thread render state block (pass {pass:#x}, \
                 {}); draw counted as recorded without Vulkan work, as the stock gate does",
                describe_pass(image, pass)
            )
        });
    }
    if !enabled || empty_terrain {
        // No visible draw work; leave 011ED3A0's stock CPU cleanup in place.
        unsafe { (ctx as *mut u8).add(CTX_WORK).write(1) };
        return Ok(NATIVE);
    }
    ensure!(uc == 0 || terrain_rectangle, "draw uses an unverified nonzero UC value {uc:#x}");
    let index_type = if indexed || quads {
        Some(match if quads {
            1
        } else if scoped || block {
            // FlushRetailPendingDrawState would derive 49064 from the engine
            // index object when dirty. This native entry never writes that cache
            // (and the thread render state block never holds it).
            let object = index_object.context("missing index object")?;
            ensure!(object != 0, "null index object");
            match unsafe { rd::<u16>(object + 0x0c) } & 0x0fff {
                2 => 1,
                4 => 2,
                element => bail!("unsupported index element {element}"),
            }
        } else {
            unsafe { rd::<u8>(ctx + CTX_INDEX_SHIFT) }
        } {
            1 => vk::IndexType::UINT16,
            2 => vk::IndexType::UINT32,
            shift => bail!("unsupported index size shift {shift}"),
        })
    } else {
        None
    };
    // DRAW-AUTO quads: the 0x13 arm reads the quad object directly; the
    // native quad index object must be 16-bit (its stock DrawIndex uses the
    // context index size, so require a native owner for that object).
    let call = if indexed {
        DrawCall::Indexed { index_count: a, first_index: b, vertex_offset: c as i32, instances }
    } else if quads {
        DrawCall::Indexed { index_count: a.wrapping_mul(6) >> 2, first_index: 0, vertex_offset: b as i32, instances }
    } else {
        DrawCall::Auto { vertex_count: a, first_vertex: if terrain_rectangle { uc } else { b }, instances }
    };
    if scoped || block {
        if let (DrawCall::Indexed { first_index, index_count, .. }, Some(binding), Some(ty)) =
            (call, index_binding.as_ref(), index_type)
        {
            let buffer = buffer_slice(binding, false)?;
            let bytes = u64::from(if ty == vk::IndexType::UINT16 { 2u32 } else { 4u32 });
            ensure!(buffer.offset % bytes == 0 && (u64::from(first_index) + u64::from(index_count)) * bytes <= buffer.range,
                "indexed draw exceeds native buffer range");
        }
    }
    let targets = targets?;
    let mut color_formats = Vec::new();
    let mut extent: Option<vk::Extent2D> = None;
    let mut fit = |binding: &NativeBinding| {
        if let NativeBinding::Image { extent: e, range, .. } = binding {
            let mip = range.base_mip_level;
            let here = vk::Extent2D { width: (e.width >> mip).max(1), height: (e.height >> mip).max(1) };
            extent = Some(extent.map_or(here, |x| vk::Extent2D { width: x.width.min(here.width), height: x.height.min(here.height) }));
        }
    };
    for slot in &targets.color {
        match slot {
            Some((_, binding @ NativeBinding::Image { format, .. })) => {
                color_formats.push(*format);
                fit(binding);
            }
            _ => color_formats.push(vk::Format::UNDEFINED),
        }
    }
    while color_formats.last() == Some(&vk::Format::UNDEFINED) {
        color_formats.pop();
    }
    let depth_format = match &targets.depth {
        Some((_, binding @ NativeBinding::Image { format, .. })) => {
            fit(binding);
            *format
        }
        _ => vk::Format::UNDEFINED,
    };
    let attachment_images: Vec<vk::Image> = targets
        .color
        .iter()
        .flatten()
        .chain(targets.depth.iter())
        .filter_map(|(_, b)| image_handle(b))
        .collect();
    let request = PipelineRequest {
        image,
        ctx,
        pass,
        recipe: unsafe { rd::<usize>(ctx + CTX_RECIPE) },
        primitive,
        call,
        index_type,
        color_formats: &color_formats,
        depth_format,
        extent: extent.context("no bound native attachment")?,
        slots: &slots,
    };
    #[cfg(not(reader_chokes_fixture))]
    let roots = slots.iter().any(|(slot, view)| slot.table == Table::A && matches!(view, SlotView::Null))
        .then(|| crate::host_services::rotating_roots_for_draw(image, ctx)).flatten();
    chokes::with_recording(image, &mut |rec| {
        let pipeline = select_pipeline(&request, rec.device)?;
        for key in &closed_slots {
            ensure!(
                pipeline.slots.iter().any(|(k, t)| k == key && *t == SlotTarget::Unused),
                "{key:?} was closed as unread, but the selected pipeline does not map it Unused"
            );
        }
        ensure!(indirect.is_none() || pipeline.call.is_none(),
            "an indirect draw cannot replace its CPU draw packet");
        ensure!(!terrain_rectangle || pipeline.call.is_some(),
            "terrain rectangle pipeline did not supply the expanded draw");
        #[cfg(not(reader_chokes_fixture))]
        let resolve_root = |slot| match (&roots, rec.key) {
            (Some(roots), Some(generation)) => roots(slot, generation),
            _ => Ok(None),
        };
        #[cfg(reader_chokes_fixture)]
        let resolve_root = |_| Ok(None);
        let built = unsafe { build_draw(image, &request, pipeline, index_binding.clone(), &attachment_images, resolve_root) }?;
        #[cfg(not(reader_chokes_fixture))]
        if let Some(vertex) = &row181_vertex {
            ensure!(matches!(request.call, DrawCall::Auto { vertex_count, first_vertex, .. }
                if u64::from(first_vertex) + u64::from(vertex_count) <= u64::from(vertex.vertex_count)),
                "row 181 vertex record 0 has an unknown draw topology or range");
            ensure!(built.vertex.iter().any(|(binding, slice)| *binding == 0 && slice.buffer == vertex.buffer),
                "row 181 vertex record 0 pipeline did not bind its native vertex buffer");
        }
        let _extent = match indirect.as_mut() {
            Some(record) => record(rec, &built)?,
            None => unsafe { record_draw(rec, image, ctx, &built)? },
        };
        Ok(())
    })?;
    unsafe { (ctx as *mut u8).add(CTX_WORK).write(1) };
    Ok(NATIVE)
}

// `0006B7D0` DRAW-INDIRECT (r53-g1): the shared tiled Weathering draw primitive lives in the
// arena (`startup_weathering_tiled_draw`, r72 merge) and records through [`draw_primitive_with`].

unsafe fn any_native_target(image: usize, ctx: usize) -> bool {
    const CTX_COLOR_VIEWS: usize = 0x124D0;
    const CTX_DEPTH_VIEW: usize = 0x12510;
    const CTX_COLOR_COUNT: usize = 0x1251C;
    let count = (unsafe { rd::<u32>(ctx + CTX_COLOR_COUNT) } as usize).min(8);
    let views = (0..count)
        .map(|slot| unsafe { rd::<usize>(ctx + CTX_COLOR_VIEWS + 8 * slot) })
        .chain(std::iter::once(unsafe { rd::<usize>(ctx + CTX_DEPTH_VIEW) }));
    views.filter(|&v| v != 0).any(|view| chokes::resolve_attachment(image, view).is_some())
}

fn select_pipeline(request: &PipelineRequest<'_>, device: &Device) -> Result<NativePipeline> {
    let mut providers = PROVIDERS.lock().ok().context("reader draw provider lock poisoned")?.clone();
    providers.extend(FALLBACK_PROVIDERS.lock().ok().context("reader draw fallback provider lock poisoned")?.iter().copied());
    for provider in providers {
        if let Some(pipeline) = provider(request, device)? {
            return Ok(pipeline);
        }
    }
    bail!(
        "no lowered pipeline for linked pass {:#x} recipe {:#x} primitive {:#x}",
        request.pass,
        request.recipe,
        request.primitive
    )
}

pub unsafe fn build_draw(
    image: usize,
    request: &PipelineRequest<'_>,
    pipeline: NativePipeline,
    index: Option<NativeBinding>,
    attachments: &[vk::Image],
    mut resolve_root: impl FnMut(u16) -> Result<Option<BufferSlice>>,
) -> Result<NativeDraw> {
    if pipeline.call.is_some() {
        ensure!(matches!(request.call, DrawCall::Auto { .. })
            && matches!(pipeline.call, Some(DrawCall::Auto { .. }))
            && request.index_type.is_none() && index.is_none() && !pipeline.extra_vertex.is_empty(),
            "draw override requires a direct nonindexed draw with a provider-owned stream");
    }
    let mut draw = NativeDraw {
        pipeline: pipeline.pipeline,
        layout: pipeline.layout,
        set_layouts: pipeline.set_layouts.clone(),
        immutable_samplers: pipeline.immutable_samplers,
        descriptors: pipeline.extra_descriptors,
        vertex: Vec::new(),
        index: None,
        call: pipeline.call.unwrap_or(request.call),
        viewport: pipeline.viewport,
        scissor: pipeline.scissor,
        push: pipeline.push.clone(),
        leases: vec![pipeline.lease.clone()],
    };
    draw.vertex.extend(pipeline.extra_vertex.iter().cloned());
    for write in &draw.descriptors {
        if let DescriptorResource::ImageArray(bindings) = &write.resource {
            ensure!(
                bindings.iter().all(|b| image_handle(b).is_some_and(|handle| !attachments.contains(&handle))),
                "binding {}: sampled image array element is not an image or is a bound attachment (feedback loop)",
                write.binding
            );
        }
    }
    for (key, view) in request.slots {
        let target = pipeline
            .slots
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, t)| *t)
            .with_context(|| format!("lowered pipeline does not map bound slot {key:?}"))?;
        let target = match target {
            SlotTarget::ReadOnlyFrameRoot { binding, ty } => {
                ensure!(key.table == Table::A && matches!(ty, vk::DescriptorType::STORAGE_BUFFER | vk::DescriptorType::UNIFORM_BUFFER),
                    "invalid reflected frame-root target: {key:?}, {ty:?}");
                if matches!(view, SlotView::Null) {
                    if let Some(slice) = resolve_root(key.slot)? {
                        draw.descriptors.push(DescriptorWrite { set: 0, binding, ty,
                            sampler: vk::Sampler::null(), resource: DescriptorResource::Buffer(slice) });
                        continue;
                    }
                }
                // A real slot writer is authoritative. Otherwise the ordinary
                // null-input failure below still applies to an unclaimed slot.
                SlotTarget::Descriptor { set: 0, binding, ty, sampler: vk::Sampler::null(), shader_offset_ok: false }
            }
            other => other,
        };
        match (target, view) {
            (SlotTarget::ReadOnlyFrameRoot { .. }, _) => unreachable!(),
            (SlotTarget::Unused, _) => {}
            (_, SlotView::Null) => bail!("{key:?}: null slot read by the lowered program (no null descriptors)"),
            (SlotTarget::Vertex { binding }, SlotView::Native(b)) => draw.vertex.push((binding, buffer_slice(b, false)?)),
            (SlotTarget::Vertex { binding }, SlotView::Cpu { ptr, len }) => {
                let bytes = unsafe { cpu_bytes(*ptr, *len) };
                draw.vertex.push((binding, upload(image, &bytes, vk::BufferUsageFlags::VERTEX_BUFFER)?));
            }
            (SlotTarget::Descriptor { set, binding, ty, sampler, shader_offset_ok }, view) => {
                let resource = match (ty, view) {
                    (
                        vk::DescriptorType::UNIFORM_BUFFER | vk::DescriptorType::STORAGE_BUFFER,
                        SlotView::Native(b),
                    ) => DescriptorResource::Buffer(buffer_slice(b, shader_offset_ok)?),
                    (vk::DescriptorType::UNIFORM_BUFFER | vk::DescriptorType::STORAGE_BUFFER, SlotView::Cpu { ptr, len }) => {
                        let usage = if ty == vk::DescriptorType::UNIFORM_BUFFER {
                            vk::BufferUsageFlags::UNIFORM_BUFFER
                        } else {
                            vk::BufferUsageFlags::STORAGE_BUFFER
                        };
                        let bytes = unsafe { cpu_bytes(*ptr, *len) };
                        DescriptorResource::Buffer(upload(image, &bytes, usage)?)
                    }
                    (
                        vk::DescriptorType::UNIFORM_TEXEL_BUFFER | vk::DescriptorType::STORAGE_TEXEL_BUFFER,
                        SlotView::Native(b @ NativeBinding::Buffer { .. }),
                    ) => DescriptorResource::Texel(texel_binding(b, ty)?),
                    (
                        vk::DescriptorType::SAMPLED_IMAGE
                        | vk::DescriptorType::COMBINED_IMAGE_SAMPLER
                        | vk::DescriptorType::STORAGE_IMAGE,
                        SlotView::Native(b @ NativeBinding::Image { image: handle, .. }),
                    ) => {
                        ensure!(
                            !attachments.contains(handle),
                            "{key:?}: image is also a bound attachment (feedback loop)"
                        );
                        ensure!(
                            ty != vk::DescriptorType::COMBINED_IMAGE_SAMPLER || sampler != vk::Sampler::null(),
                            "{key:?}: combined sampler without the owner's sampler"
                        );
                        let layout_use = if ty == vk::DescriptorType::STORAGE_IMAGE { ImageUse::Storage } else { ImageUse::Sampled };
                        DescriptorResource::Image { binding: b.clone(), layout_use }
                    }
                    (ty, view) => bail!("{key:?}: {view:?} cannot back descriptor {ty:?}"),
                };
                draw.descriptors.push(DescriptorWrite { set, binding, ty, sampler, resource });
            }
        }
    }
    if let Some(binding) = index {
        let ty = request.index_type.context("index object without an index type")?;
        draw.index = Some((buffer_slice(&binding, false)?, ty));
    }
    Ok(draw)
}

/// What [`compute_descriptors`] resolved for one engine compute dispatch.
#[derive(Clone, Default)]
pub struct ComputeBinds {
    pub writes: Vec<DescriptorWrite>,
    /// The native binding behind each slot-served descriptor (bind-time contract checks).
    pub natives: Vec<(SlotKey, u32, NativeBinding)>,
    /// Element stride by planned binding, from the leased view or the ctx-inline owner.
    pub strides: Vec<(u32, u32)>,
    /// Owned CPU constant copies (`Bound::OwnedCpu`) the dispatch read: the recording retains
    /// them until its fence (t_47b44aa2 finding 1), so a binding's bytes outlive the item that
    /// published them for as long as the recording that consumed them.
    pub leases: Vec<Lease>,
    /// Class-1 native storage ranges the dispatch reads or writes, with their declared access
    /// (`Bound::NativeStorage`): the recorder barriers each range by that access.
    pub storage: Vec<StorageUse>,
}

/// One class-1 native storage range served to a planned compute descriptor.
#[derive(Clone, Debug)]
pub struct StorageUse {
    pub key: SlotKey,
    pub binding: u32,
    pub ty: vk::DescriptorType,
    pub storage: Arc<bind_tables::NativeStorage>,
}

/// The native storage range behind `entry` (`None` for every other binding).
fn native_storage(entry: Option<&bind_tables::SlotEntry>) -> Option<Arc<bind_tables::NativeStorage>> {
    match entry.map(|e| &e.bound) {
        Some(bind_tables::Bound::NativeStorage(storage)) => Some(Arc::clone(storage)),
        _ => None,
    }
}

/// Join the storage ranges the classification saw with the descriptors the program reads. A
/// written range behind a descriptor the shader cannot write (uniform / sampled) would bind the
/// wrong thing: a refusal naming the slot.
fn storage_uses(out: &ComputeBinds, seen: Vec<(SlotKey, Arc<bind_tables::NativeStorage>)>) -> Result<Vec<StorageUse>> {
    let mut uses = Vec::new();
    for (key, storage) in seen {
        // A key the program does not read (`SlotTarget::Unused`) has no descriptor.
        let Some(&(_, binding, _)) = out.natives.iter().find(|(k, _, _)| *k == key) else { continue };
        let ty = out
            .writes
            .iter()
            .find(|w| w.binding == binding)
            .map(|w| w.ty)
            .with_context(|| format!("{key:?}: native storage binding {binding} has no descriptor write"))?;
        ensure!(
            !storage.access.writes()
                || matches!(ty, vk::DescriptorType::STORAGE_BUFFER | vk::DescriptorType::STORAGE_TEXEL_BUFFER),
            "{key:?}: {:?} range {storage:?} behind a non-storage descriptor {ty:?}",
            storage.access
        );
        uses.push(StorageUse { key, binding, ty, storage });
    }
    Ok(uses)
}

/// The lease of an owned CPU copy behind `entry` (`None` for every other binding).
fn owned_cpu_lease(entry: Option<&bind_tables::SlotEntry>) -> Option<Lease> {
    match entry.map(|e| &e.bound) {
        Some(bind_tables::Bound::OwnedCpu { bytes, .. }) => Some(Arc::new(Arc::clone(bytes)) as Lease),
        _ => None,
    }
}

/// Compute counterpart of the slot join in [`draw_primitive_with`]/[`build_draw`] for an engine
/// compute dispatch (`00920B80` scheduled compute items): every key of the linked compute stage is
/// classified from the live ctx tables, and the planned descriptor targets receive native
/// resources: storage/uniform buffers (native or the engine's CPU constants, uploaded now), texel
/// buffers, and sampled/storage images of a native owner. A stock console view, an unresolved
/// record, a null slot read by the program, a combined sampler without its owner's sampler, or a
/// vertex target is a typed refusal naming the slot, never a guessed binding. Storage images are
/// marked `ComputeStorageReadWrite`, sampled ones `ComputeSampled`; [`prepare_compute_images`]
/// puts them in those layouts on the recording.
///
/// # Safety
/// `ctx` is the live renderer context of the dispatching thread.
pub unsafe fn compute_descriptors(
    image: usize,
    ctx: usize,
    keys: &[SlotKey],
    targets: &[(SlotKey, SlotTarget)],
) -> Result<ComputeBinds> {
    compute_descriptors_with(image, keys, targets, &mut |key| unsafe { classify_slot_in(image, ctx, key, false) })
}

/// Record-backed form of [`compute_descriptors`] for a compute item dispatched without a title
/// renderer context (t_c2645562: the context is null in world). Every key is classified from the
/// compute domain of the lane's native [`bind_tables::BindTables`] registered under `tables`
/// (nothing registered = nothing bound: every slot null), with the same resolution rules
/// ([`bind_tables::resolve`]) minus the two title-context owners: the table-B TXD sample hook and
/// the registered owner resolvers (both are keyed by a title context, none exists here). A null
/// class-3 slot stays the stock default address, i.e. a refusal.
pub fn compute_descriptors_native(
    image: usize,
    tables: bind_tables::ContextKey,
    keys: &[SlotKey],
    targets: &[(SlotKey, SlotTarget)],
) -> Result<ComputeBinds> {
    let mut leases = Vec::new();
    let mut storage = Vec::new();
    let mut out = compute_descriptors_with(image, keys, targets, &mut |key| {
        let entry = native_compute_entry(tables, key);
        leases.extend(owned_cpu_lease(entry.as_ref()));
        storage.extend(native_storage(entry.as_ref()).map(|s| (key, s)));
        classified(bind_tables::resolve(&NativeResolver { image }, key, entry.as_ref()))
    })?;
    out.leases = leases;
    out.storage = storage_uses(&out, storage)?;
    Ok(out)
}

/// [`compute_descriptors_native`] over tables the caller holds (a native job's `JobServices`
/// tables, t_9035cb1c): the same classification of the compute domain, no registry lookup.
pub fn compute_descriptors_in(
    image: usize,
    tables: &bind_tables::BindTables,
    keys: &[SlotKey],
    targets: &[(SlotKey, SlotTarget)],
) -> Result<ComputeBinds> {
    let mut leases = Vec::new();
    let mut storage = Vec::new();
    let mut out = compute_descriptors_with(image, keys, targets, &mut |key| {
        let entry = compute_entry_in(tables, key);
        leases.extend(owned_cpu_lease(entry.as_ref()));
        storage.extend(native_storage(entry.as_ref()).map(|s| (key, s)));
        classified(bind_tables::resolve(&NativeResolver { image }, key, entry.as_ref()))
    })?;
    out.leases = leases;
    out.storage = storage_uses(&out, storage)?;
    Ok(out)
}

/// Slot entry of the compute domain of `tables` (no compute domain = nothing bound: null;
/// `None` = slot outside the table).
pub fn compute_entry_in(tables: &bind_tables::BindTables, key: SlotKey) -> Option<bind_tables::SlotEntry> {
    match tables.domain(true) {
        None => Some(bind_tables::SlotEntry::null()),
        Some(domain) => domain.entry(key),
    }
}

/// Slot entry of the native compute domain of `tables` (`None` = slot outside the table).
fn native_compute_entry(tables: bind_tables::ContextKey, key: SlotKey) -> Option<bind_tables::SlotEntry> {
    match bind_tables::context::with_existing(tables, |t| t.domain(true).map(|d| d.entry(key))) {
        // Nothing registered for this lane, or no compute domain: nothing was bound.
        None | Some(None) => Some(bind_tables::SlotEntry::null()),
        Some(Some(entry)) => entry,
    }
}

/// Owners of a context-free (native record) slot: identity records and CPU inline arrays.
struct NativeResolver {
    image: usize,
}

impl bind_tables::SlotResolver for NativeResolver {
    fn owner_view(&self, _key: SlotKey, _word: usize) -> Option<SlotView> {
        None
    }

    fn record(&self, _key: SlotKey, record: usize) -> Result<Option<NativeBinding>> {
        chokes::resolve_binding(self.image, record)
    }

    fn inline(&self, _key: SlotKey, buffer: &crate::startup_ctx_inline_buffer::InlineBuffer) -> Result<Option<NativeBinding>> {
        chokes::resolve_inline(self.image, buffer).map(Some)
    }
}

/// Convert a single producer-resolved view through the compute recorder's
/// normal descriptor and stride rules.
///
/// # Safety
/// A CPU view must be readable for its entire range until this call returns.
pub unsafe fn compute_descriptor_view(
    image: usize, key: SlotKey, targets: &[(SlotKey, SlotTarget)], view: SlotView,
) -> Result<ComputeBinds> {
    compute_descriptors_with(image, &[key], targets, &mut |_| Classified::View(view.clone()))
}

fn compute_descriptors_with(
    image: usize,
    keys: &[SlotKey],
    targets: &[(SlotKey, SlotTarget)],
    classify: &mut dyn FnMut(SlotKey) -> Classified,
) -> Result<ComputeBinds> {
    let mut out = ComputeBinds::default();
    for &key in keys {
        let target = targets
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, t)| *t)
            .with_context(|| format!("lowered compute program does not map bound slot {key:?}"))?;
        if target == SlotTarget::Unused {
            continue;
        }
        let view = match classify(key) {
            Classified::View(view) => view,
            Classified::Stock => bail!("{key:?} is a stock console view"),
            Classified::Unresolved(why) => bail!("{key:?}: {why}"),
        };
        let SlotTarget::Descriptor { set, binding, ty, sampler, shader_offset_ok } = target else {
            bail!("{key:?}: compute dispatch admits descriptor targets only, got {target:?}");
        };
        if let SlotView::Native(native) = &view {
            if let NativeBinding::Buffer { element_stride, .. } = native {
                if let Some(stride) = element_stride.or_else(|| crate::startup_ctx_inline_buffer::inline_stride(native)) {
                    out.strides.push((binding, stride));
                }
            }
            out.natives.push((key, binding, native.clone()));
        }
        let resource = match (ty, &view) {
            (_, SlotView::Null) => bail!("{key:?}: null slot read by the lowered program (no null descriptors)"),
            (vk::DescriptorType::UNIFORM_BUFFER | vk::DescriptorType::STORAGE_BUFFER, SlotView::Native(b)) => {
                DescriptorResource::Buffer(buffer_slice(b, shader_offset_ok)?)
            }
            (vk::DescriptorType::UNIFORM_BUFFER | vk::DescriptorType::STORAGE_BUFFER, SlotView::Cpu { ptr, len }) => {
                let usage = if ty == vk::DescriptorType::UNIFORM_BUFFER {
                    vk::BufferUsageFlags::UNIFORM_BUFFER
                } else {
                    vk::BufferUsageFlags::STORAGE_BUFFER
                };
                let bytes = unsafe { cpu_bytes(*ptr, *len) };
                DescriptorResource::Buffer(upload(image, &bytes, usage)?)
            }
            (
                vk::DescriptorType::UNIFORM_TEXEL_BUFFER | vk::DescriptorType::STORAGE_TEXEL_BUFFER,
                SlotView::Native(b @ NativeBinding::Buffer { .. }),
            ) => DescriptorResource::Texel(texel_binding(b, ty)?),
            (
                vk::DescriptorType::SAMPLED_IMAGE | vk::DescriptorType::COMBINED_IMAGE_SAMPLER | vk::DescriptorType::STORAGE_IMAGE,
                SlotView::Native(b @ NativeBinding::Image { view: image_view, usage, .. }),
            ) => {
                ensure!(*image_view != vk::ImageView::null(), "{key:?}: native image has no view for a compute descriptor");
                ensure!(
                    ty != vk::DescriptorType::COMBINED_IMAGE_SAMPLER || sampler != vk::Sampler::null(),
                    "{key:?}: combined sampler without the owner's sampler"
                );
                let storage = ty == vk::DescriptorType::STORAGE_IMAGE;
                let needed = if storage { vk::ImageUsageFlags::STORAGE } else { vk::ImageUsageFlags::SAMPLED };
                ensure!(usage.contains(needed), "{key:?}: native image usage {usage:?} lacks {needed:?} for {ty:?}");
                let layout_use = if storage { ImageUse::ComputeStorageReadWrite } else { ImageUse::ComputeSampled };
                DescriptorResource::Image { binding: b.clone(), layout_use }
            }
            (ty, view) => bail!("{key:?}: {view:?} cannot back compute descriptor {ty:?}"),
        };
        out.writes.push(DescriptorWrite { set, binding, ty, sampler, resource });
    }
    Ok(out)
}

/// Prepare exact compute view regions on the active recording. GENERAL is a
/// layout decision only: sampled descriptors retain sampled access and first-read
/// initialization, including when another view writes the same backing.
pub fn prepare_compute_images(rec: &mut Recording<'_>, image: usize, writes: &mut [DescriptorWrite]) -> Result<()> {
    use chokes::image_access::{ViewUse, compute_plan};
    // t_47b44aa2 finding 2: `Recording::dynamic_rendering` is the recorder's capability flag
    // (`reader_recorder` sets it on every frame recording), not an open rendering scope; native
    // passes begin and end their scope inside one call. Refusing on it refused every item
    // dispatch (same removal as `use_compute_image`, d9bd8f87). An image that is an attachment of
    // a still-open scope is refused per image by `use_compute_image` (`in_open_scope`).
    let mut indices = Vec::new();
    let mut views = Vec::new();
    for (index, w) in writes.iter().enumerate() {
        let DescriptorResource::Image { binding, .. } = &w.resource else { continue };
        let NativeBinding::Image { image, range, dimensions, .. } = binding else { bail!("buffer in an image descriptor") };
        let range = chokes::image_access::resolve_range(*range, *dimensions)?;
        let storage = w.ty == vk::DescriptorType::STORAGE_IMAGE;
        ensure!(storage || matches!(w.ty, vk::DescriptorType::SAMPLED_IMAGE | vk::DescriptorType::COMBINED_IMAGE_SAMPLER),
            "unexpected compute image descriptor type {:?}", w.ty);
        indices.push(index);
        views.push(ViewUse { image: *image, range, sampled: !storage, storage });
    }
    let plan = compute_plan(&views)?;
    // A streamed view carries the residency proof for its full uploaded
    // suffix. Resolve and retain each original view before the region planner's
    // subdivisions can lose that proof. Upload already made it visible to
    // ALL_COMMANDS for sampled reads. No GENERAL or storage alias is legal.
    let partial = chokes::partial_compute_views(image, views.iter().map(|v| v.image))?;
    // When a compute producer supplies a mounted TXD, eager upload published
    // SHADER_READ_ONLY_OPTIMAL on this queue. Never let first-read target
    // initialization clear it. Check aliases across the entire image, even
    // disjoint mips that the region planner can otherwise treat separately.
    #[cfg(not(reader_chokes_fixture))]
    let mounted = {
        let descriptors: &[DescriptorWrite] = writes;
        let aliases = || descriptors.iter().flat_map(|w| {
            let (bindings, usage): (&[NativeBinding], _) = match &w.resource {
                DescriptorResource::Image { binding, layout_use } => (std::slice::from_ref(binding), *layout_use),
                DescriptorResource::ImageArray(elements) => (elements.as_ref(), ImageUse::ComputeSampled),
                _ => (&[], ImageUse::ComputeSampled),
            };
            bindings.iter().map(move |b| (w.ty, usage, b))
        });
        let handles: std::collections::HashSet<_> = aliases().filter_map(|(_, _, b)| match b {
            NativeBinding::Image { owner, image, .. } if *owner == MOUNTED_TXD_SAMPLE_OWNER => Some(*image),
            _ => None,
        }).collect();
        if !handles.is_empty() {
            let mut leases = Vec::new();
            for (ty, usage, b) in aliases() {
                let NativeBinding::Image { owner, role, image, view, usage: flags, lease, .. } = b else { continue };
                if !handles.contains(image) { continue; }
                ensure!(*owner == MOUNTED_TXD_SAMPLE_OWNER && *role == ImageRole::Sampled
                    && *flags == vk::ImageUsageFlags::SAMPLED
                    && *image != vk::Image::null() && *view != vk::ImageView::null()
                    && matches!(ty, vk::DescriptorType::SAMPLED_IMAGE | vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                    && matches!(usage, ImageUse::Sampled | ImageUse::ComputeSampled),
                    "mounted TXD compute alias {image:?} is not an immutable sample: {owner} {role:?} {flags:?} {ty:?} {usage:?}");
                leases.push(lease.clone());
            }
            for (i, v) in views.iter().enumerate().filter(|(_, v)| handles.contains(&v.image)) {
                ensure!(!partial[i] && !plan.general[i] && !v.storage,
                    "mounted TXD compute image {:?} requires a full read-only upload", v.image);
            }
            // Owner-written arrays are outside compute_plan's scalar regions.
            if descriptors.iter().any(|w| matches!(w.resource, DescriptorResource::ImageArray(_))) {
                let arrays_only = handles.iter().copied().filter(|h| !views.iter().any(|v| v.image == *h));
                ensure!(!chokes::partial_compute_views(image, arrays_only)?.contains(&true),
                    "mounted TXD compute array contains a partial upload");
            }
            for lease in leases { (rec.retain)(lease)?; }
        }
        handles
    };
    for (i, &index) in indices.iter().enumerate() {
        if !partial[i] { continue; }
        let write = &writes[index];
        ensure!(views[i].sampled && !plan.general[i],
            "compute binding {} requires writable layout on a streamed suffix", write.binding);
        let DescriptorResource::Image { binding, .. } = &write.resource else { unreachable!() };
        chokes::use_streamed_suffix(rec, image, binding, ImageUse::ComputeSampled)
            .with_context(|| format!("compute binding {}", write.binding))?;
    }
    for region in &plan.regions {
        if partial[region.source] { continue; }
        #[cfg(not(reader_chokes_fixture))]
        if mounted.contains(&views[region.source].image) { continue; }
        let DescriptorResource::Image { binding, .. } = &writes[indices[region.source]].resource else { unreachable!() };
        let mut binding = binding.clone();
        let NativeBinding::Image { range, .. } = &mut binding else { unreachable!() };
        *range = region.range;
        chokes::use_compute_image(rec, image, &binding, region.state, region.sampled)?;
    }
    // Publish descriptor layouts only after preparation succeeded. Keep the
    // selected sampled/storage semantics separate from descriptor imageLayout.
    for (i, &index) in indices.iter().enumerate() {
        let DescriptorResource::Image { layout_use, .. } = &mut writes[index].resource else { unreachable!() };
        *layout_use = if views[i].storage { ImageUse::ComputeStorageReadWrite }
            else if plan.general[i] { ImageUse::ComputeSampledGeneral }
            else { ImageUse::ComputeSampled };
    }
    Ok(())
}

// ------------------------------------------------------------------- copy

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region {
    pub kind: u32,
    pub object: usize,
    pub bounds: [u32; 6],
    pub subresource: u32,
}

/// Decode a full copy region.
///
/// # Safety
/// `record` must provide readable, initialized kind, object, box and subresource fields
/// through +0x3B. A compact CPU source does not satisfy this contract.
pub unsafe fn read_region(record: usize) -> Region {
    unsafe {
        Region {
            kind: rd(record + REGION_KIND),
            object: rd(record + REGION_OBJECT),
            bounds: std::array::from_fn(|i| rd(record + REGION_BOX + 4 * i)),
            subresource: rd(record + REGION_SUBRESOURCE),
        }
    }
}

/// The CPU producer at 013451F4..01345209 supplies a 32-byte source header.
/// The transfer owner reads the size and pitch directly from +0x10 and +0x18.
/// The texture fields below are unused on that arm.
///
/// # Safety
/// Kind 1 requires readable, initialized kind and CPU pointer fields at +0 and +8.
/// Other kinds require the full record described by [`read_region`].
unsafe fn read_copy_source(record: usize) -> Region {
    let kind = unsafe { rd::<u32>(record + REGION_KIND) };
    if kind == 1 {
        Region { kind, object: unsafe { rd(record + REGION_OBJECT) }, bounds: [0; 6], subresource: 0 }
    } else {
        unsafe { read_region(record) }
    }
}

/// Native image behind a copy object (texture backing), by identity.
#[derive(Clone)]
pub struct CopyImage {
    pub binding: NativeBinding,
    pub mips: u32,
    pub layers: u32,
    pub volume: bool,
}

mod owners {
    use super::*;
    use crate::startup_prim_texfamily as texfamily;

    /// Texfamily backing by pointer identity, else a registered owner of the
    /// backing's view record (+0x28).
    pub(super) unsafe fn copy_image(image: usize, object: usize) -> Result<Option<CopyImage>> {
        #[cfg(feature = "fixture-support")]
        if chokes::fixture::enabled() { return unsafe { fixture::copy_image(image, object) }; }
        if let Some(backing) = texfamily::resolve_backing(image, object) {
            let img = &backing.image;
            let aspect = if img.depth { vk::ImageAspectFlags::DEPTH } else { vk::ImageAspectFlags::COLOR };
            let flags = unsafe { rd::<u16>(object + BACKING_FLAGS) };
            let role = if img.usage.contains(vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT) {
                ImageRole::Depth
            } else if img.usage.contains(vk::ImageUsageFlags::COLOR_ATTACHMENT) {
                ImageRole::Color
            } else {
                ImageRole::Sampled
            };
            return Ok(Some(CopyImage {
                binding: NativeBinding::Image {
                    owner: "texfamily", dimensions: (img.mips, img.layers),
                    role,
                    image: img.image,
                    view: vk::ImageView::null(),
                    format: img.format,
                    extent: img.extent,
                    usage: img.usage,
                    range: vk::ImageSubresourceRange {
                        aspect_mask: aspect,
                        base_mip_level: 0,
                        level_count: img.mips,
                        base_array_layer: 0,
                        layer_count: img.layers,
                    },
                    clear: (flags & 0x60 != 0).then_some(backing.clear),
                    lease: img.clone(),
                },
                mips: img.mips,
                layers: img.layers,
                volume: backing.desc.kind == 3,
            }));
        }
        let view = unsafe { rd::<usize>(object + OBJECT_VIEW) };
        if view == 0 {
            return Ok(None);
        }
        Ok(match chokes::resolve_binding(image, view)? {
            Some(binding @ NativeBinding::Image { range, extent, .. }) => Some(CopyImage {
                mips: range.level_count,
                layers: range.layer_count,
                volume: extent.depth > 1,
                binding,
            }),
            Some(_) => bail!("copy texture object {object:#x} resolves to a native buffer"),
            None => None,
        })
    }
}

#[cfg(feature = "fixture-support")]
pub mod fixture {
    use super::*;
    pub static COPY_IMAGES: Mutex<Vec<(usize, usize, CopyImage)>> = Mutex::new(Vec::new());
    pub(super) unsafe fn copy_image(image: usize, object: usize) -> Result<Option<CopyImage>> {
        let all = COPY_IMAGES.lock().ok().context("fixture lock")?;
        Ok(all.iter().find(|(i, o, _)| *i == image && *o == object).map(|(_, _, c)| c.clone()))
    }
}

fn subresource(sub: u32, img: &CopyImage) -> Result<Option<(u32, u32)>> {
    if sub == u32::MAX {
        return Ok(None);
    }
    let slices = if img.volume { 1 } else { img.layers };
    let per_plane = img.mips * slices;
    ensure!(per_plane != 0, "copy image without subresources");
    ensure!(sub / per_plane == 0, "copy of plane {} (multi-plane not lowered)", sub / per_plane);
    Ok(Some((sub % img.mips, (sub % per_plane) / img.mips)))
}

#[cfg(not(reader_chokes_fixture))]
#[path = "startup_copy_transfer.rs"]
pub mod copy_transfer;

#[cfg(not(reader_chokes_fixture))]
#[path = "startup_mipgen.rs"]
pub mod mipgen;

/// Recorder of a `RendererCopyRegion` called without a renderer context (`[fs:0]-0x28 == 0`, a
/// native render job such as type 64 06F705E0 at 06F70870): the calling thread's active native
/// frame recording, the one the context-free S1 declare entry (0023F890) records into. Never
/// opens a frame. No recording is a named refusal: the copy has no native root to land in.
pub(crate) type ActiveRecorder =
    fn(usize, &mut dyn FnMut(&mut chokes::Recording<'_>) -> Result<()>) -> Result<bool>;

pub(crate) fn record_without_context(
    image: usize,
    recorder: ActiveRecorder,
    work: &mut dyn FnMut(&mut chokes::Recording<'_>) -> Result<()>,
) -> Result<()> {
    ensure!(
        recorder(image, work)?,
        "RendererCopyRegion 0026A900 with a null renderer context: no active native frame recording on this thread"
    );
    Ok(())
}

/// Pending deferred renderer operations (`ctx+0x1E690`) that stock 0026A945 drains before a copy.
/// A null context has no deferred list.
pub(crate) unsafe fn deferred_pending(ctx: usize) -> bool {
    ctx != 0 && unsafe { rd::<u32>(ctx + CTX_DEFERRED) } != 0
}

/// COPY entry. Check transfer-backed CPU/raw regions before the image-image arm.
///
/// `ctx == 0` (no console context on this thread): sources and destinations resolve exactly as
/// with a context; the copy records on the thread's active native recording
/// ([`record_without_context`]). A copy with no native operand cannot replay stock there (the
/// stock body dereferences the context), so it is a named refusal instead of `STOCK`.
///
/// # Safety
/// `dst` must satisfy [`read_region`]. A kind-1 `src` needs only the 32-byte CPU header
/// (kind, pointer, size and pitch) and readable payload for the requested transfer.
/// Other sources require full regions. Referenced engine objects and any live context
/// must remain valid for this operation.
pub unsafe fn copy_entry(image: usize, ctx: usize, dst: usize, src: usize, caller: usize) -> Result<u32> {
    unsafe { copy_entry_with(image, ctx, dst, src, caller, chokes::try_with_recording) }
}

/// # Safety
/// The same operand and context lifetimes as [`copy_entry`] apply.
pub(crate) unsafe fn copy_entry_with(
    image: usize,
    ctx: usize,
    dst: usize,
    src: usize,
    caller: usize,
    active: ActiveRecorder,
) -> Result<u32> {
    ensure!(dst != 0 && src != 0, "null copy argument");
    let d = unsafe { read_region(dst) };
    let s = unsafe { read_copy_source(src) };
    // Stock replay reaches the incumbent G2 interior arm at 0026AA1C for
    // this return word. Do not steal it, even when operands have native roots.
    if caller.checked_sub(image) == Some(PE_SHIFT + sv_core::sym!("DefaultReadersEmitReaderSite10")) {
        return Ok(STOCK);
    }
    #[cfg(not(reader_chokes_fixture))]
    if unsafe { copy_transfer::try_copy(image, ctx, dst, src, &d, &s, active, caller)? } {
        return Ok(NATIVE);
    }
    // Src kind 1 = engine CPU bytes (0026A900 first arm); only the
    // destination object can be native then.
    let dst_native = if d.object != 0 { unsafe { owners::copy_image(image, d.object)? } } else { None };
    let src_native = if s.kind != 1 && s.object != 0 { unsafe { owners::copy_image(image, s.object)? } } else { None };
    if dst_native.is_none() && src_native.is_none() {
        // Buffer objects owned by rawview/misc behind +0x28 also count.
        for (region, what) in [(&d, "destination"), (&s, "source")] {
            if region.object != 0 && !(what == "source" && s.kind == 1) {
                let view = unsafe { rd::<usize>(region.object + OBJECT_VIEW) };
                if view != 0 {
                    if let Ok(Some(NativeBinding::Buffer { .. })) = chokes::resolve_binding(image, view) {
                        bail!("copy {what} is a native buffer object (buffer copies not lowered here)");
                    }
                }
            }
        }
        ensure!(
            ctx != 0,
            "RendererCopyRegion 0026A900 with a null renderer context: neither operand has a native owner (dst {:#x}, src {:#x})",
            d.object,
            s.object
        );
        return Ok(STOCK);
    }
    ensure!(s.kind != 1, "CPU-source copy into a native texture is not lowered");
    let (Some(di), Some(si)) = (dst_native, src_native) else {
        bail!("mixed stock/native texture copy");
    };
    ensure!(
        !unsafe { deferred_pending(ctx) },
        "native copy with pending deferred renderer operations (0026A945 runs them first)"
    );
    let NativeBinding::Image { image: dst_img, format: dst_fmt, extent: dst_ext, range: dst_range, .. } = &di.binding else {
        unreachable!()
    };
    let NativeBinding::Image { image: src_img, format: src_fmt, extent: src_ext, range: src_range, .. } = &si.binding else {
        unreachable!()
    };
    ensure!(dst_img != src_img, "copy within one native image is not lowered");
    ensure!(dst_fmt == src_fmt, "native copy {src_fmt:?} -> {dst_fmt:?} needs the stock format conversion");
    let aspect = dst_range.aspect_mask;
    ensure!(aspect == src_range.aspect_mask, "copy between colour and depth aspects");
    let mut regions = Vec::new();
    let full = |b: &[u32; 6]| b[3] == b[0] && b[4] == b[1] && b[2] == b[5];
    match (subresource(d.subresource, &di)?, subresource(s.subresource, &si)?) {
        (None, None) => {
            ensure!(full(&d.bounds) && full(&s.bounds), "partial box over all subresources");
            ensure!(
                di.mips == si.mips && di.layers == si.layers && dst_ext == src_ext,
                "whole-resource copy between differently shaped images"
            );
            for mip in 0..di.mips {
                let extent = vk::Extent3D {
                    width: (dst_ext.width >> mip).max(1),
                    height: (dst_ext.height >> mip).max(1),
                    depth: (dst_ext.depth >> mip).max(1),
                };
                let layers = |_: ()| vk::ImageSubresourceLayers {
                    aspect_mask: aspect,
                    mip_level: mip,
                    base_array_layer: 0,
                    layer_count: if di.volume { 1 } else { di.layers },
                };
                regions.push(
                    vk::ImageCopy::default()
                        .src_subresource(layers(()))
                        .dst_subresource(layers(()))
                        .extent(extent),
                );
            }
        }
        (Some((dmip, dlayer)), Some((smip, slayer))) => {
            let level = |e: &vk::Extent3D, mip: u32| vk::Extent3D {
                width: (e.width >> mip).max(1),
                height: (e.height >> mip).max(1),
                depth: (e.depth >> mip).max(1),
            };
            let span = |b: &[u32; 6], whole: vk::Extent3D, volume: bool| -> Result<(vk::Offset3D, vk::Extent3D)> {
                if full(b) {
                    return Ok((vk::Offset3D::default(), whole));
                }
                ensure!(b[3] > b[0] && b[4] > b[1], "empty or inverted copy box {b:?}");
                let depth = if volume { b[5].saturating_sub(b[2]).max(1) } else { 1 };
                ensure!(volume || (b[2] == 0 && b[5] <= 1), "slice range in a 2D copy box {b:?}");
                Ok((
                    vk::Offset3D { x: b[0] as i32, y: b[1] as i32, z: if volume { b[2] as i32 } else { 0 } },
                    vk::Extent3D { width: b[3] - b[0], height: b[4] - b[1], depth },
                ))
            };
            let (doff, dext) = span(&d.bounds, level(dst_ext, dmip), di.volume)?;
            let (soff, sext) = span(&s.bounds, level(src_ext, smip), si.volume)?;
            ensure!(dext == sext, "scaled copy {sext:?} -> {dext:?} is not lowered");
            let inside = |o: vk::Offset3D, e: vk::Extent3D, w: vk::Extent3D| {
                o.x as u32 + e.width <= w.width && o.y as u32 + e.height <= w.height && o.z as u32 + e.depth <= w.depth
            };
            ensure!(
                inside(doff, dext, level(dst_ext, dmip)) && inside(soff, sext, level(src_ext, smip)),
                "copy box outside the subresource"
            );
            ensure!(dmip < di.mips && smip < si.mips, "copy mip outside the native image");
            regions.push(
                vk::ImageCopy::default()
                    .src_subresource(vk::ImageSubresourceLayers { aspect_mask: aspect, mip_level: smip, base_array_layer: slayer, layer_count: 1 })
                    .src_offset(soff)
                    .dst_subresource(vk::ImageSubresourceLayers { aspect_mask: aspect, mip_level: dmip, base_array_layer: dlayer, layer_count: 1 })
                    .dst_offset(doff)
                    .extent(dext),
            );
        }
        _ => bail!("copy between one subresource and all subresources"),
    }
    let (dst_binding, src_binding) = (di.binding.clone(), si.binding.clone());
    let (dst_img, src_img) = (*dst_img, *src_img);
    let mut work = |rec: &mut chokes::Recording<'_>| -> Result<()> {
        // Image trackers plan the synchronization2 barriers (TRANSFER_SRC/DST layouts).
        chokes::use_image(rec, image, &src_binding, ImageUse::TransferSrc)?;
        chokes::use_image(rec, image, &dst_binding, ImageUse::TransferDst)?;
        unsafe {
            rec.device.cmd_copy_image(
                rec.command,
                src_img,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                dst_img,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                &regions,
            );
        }
        Ok(())
    };
    if ctx == 0 {
        record_without_context(image, active, &mut work)?;
    } else {
        chokes::with_recording(image, &mut work)?;
        unsafe { (ctx as *mut u8).add(CTX_WORK).write(1) };
    }
    Ok(NATIVE)
}

// ------------------------------------------- thread render state block (te3ff)

/// A resolved raw-view root as a native buffer binding with exactly the root's bytes.
fn root_buffer(root: crate::startup_prim_rawview::RootBacking) -> NativeBinding {
    NativeBinding::Buffer {
        owner: "root",
        buffer: root.buffer,
        offset: root.base,
        range: root.size,
        element_stride: None,
        shader_offset: 0,
        format: None,
        lease: root.lease,
    }
}

/// Host decision whether a draw with this bound pass is enabled in the thread render state block:
/// `Some(true)` an owned Graphics pass, `Some(false)` an owned Compute/Unlowered pass, `None`
/// unknown (named refusal). Registered by the arena; never reads the pass memory.
pub type DrawEnable = fn(usize, usize) -> Option<bool>;
static DRAW_ENABLE_HOOK: Mutex<Option<DrawEnable>> = Mutex::new(None);

pub fn register_draw_enable(hook: DrawEnable) {
    if let Ok(mut slot) = DRAW_ENABLE_HOOK.lock() {
        *slot = Some(hook);
    }
}

/// The registered hook's answer for `(image, pass)`; `None` when unregistered or unknown.
pub fn draw_enable_hook(image: usize, pass: usize) -> Option<bool> {
    let hook = (*DRAW_ENABLE_HOOK.lock().ok()?)?;
    hook(image, pass)
}

/// The shared enable gate of classic and mesh draws. Outside the block the stock bits
/// (`ctx+0x49068 & 0xE0000000`) decide, exactly as before; in the block the host decision does.
pub fn decide_draw_enable(block: bool, stock_bits: u64, host: Option<bool>) -> Result<bool> {
    if !block {
        return Ok(stock_bits & DRAW_ENABLE != 0);
    }
    host.context("draw-enable: bound pass is unknown to the host (not an owned native pass); refusing")
}

/// [`decide_draw_enable`] for the block, with the registered hook: the mesh route's entry.
pub fn block_draw_enabled(image: usize, pass: usize) -> Result<bool> {
    decide_draw_enable(true, 0, draw_enable_hook(image, pass))
}

/// `ctx` is the native thread render state block (`sv_frame::thread_render_state`): the entry
/// runs inside a native job scope. Any other value (title context, null) keeps every previous path.
pub fn in_block_scope(ctx: usize) -> bool {
    sv_frame::thread_render_state::is_state_block(ctx)
}

/// Skips of draw/dispatch operations inside a native job scope (all entries, all reasons).
static BLOCK_SKIPS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn block_skips() -> u64 {
    BLOCK_SKIPS.load(std::sync::atomic::Ordering::Relaxed)
}

/// Names the effect/technique/pass of a linked pass handle for skip lines (the FXDB owner
/// registers it). `None` = not a pass it owns.
pub type PassDescriber = fn(image: usize, pass: usize) -> Option<String>;
static PASS_DESCRIBER: Mutex<Option<PassDescriber>> = Mutex::new(None);

pub fn register_pass_describer(describer: PassDescriber) {
    if let Ok(mut slot) = PASS_DESCRIBER.lock() {
        *slot = Some(describer);
    }
}

pub fn describe_pass(image: usize, pass: usize) -> String {
    let describer = PASS_DESCRIBER.lock().ok().and_then(|slot| *slot);
    describer
        .and_then(|describe| describe(image, pass))
        .unwrap_or_else(|| format!("effect unknown, linked pass {pass:#x}"))
}

/// Reason text with its numbers removed: one log line per reason *kind*, not per draw value.
fn reason_class(reason: &str) -> String {
    let mut out = String::with_capacity(reason.len());
    let mut in_number = false;
    let mut chars = reason.chars().peekable();
    while let Some(ch) = chars.next() {
        let starts_hex = ch == '0' && matches!(chars.peek(), Some('x' | 'X'));
        if ch.is_ascii_digit() || (in_number && ch.is_ascii_hexdigit()) || starts_hex {
            if starts_hex {
                chars.next();
            }
            if !in_number {
                out.push('#');
            }
            in_number = true;
        } else {
            in_number = false;
            out.push(ch);
        }
    }
    out
}

fn skip_key(entry: u32, pass: usize, reason: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (entry, pass, reason_class(reason)).hash(&mut h);
    h.finish()
}

/// Logs (once per entry VA, linked pass identity and reason kind) and counts one skipped
/// operation of a native job scope. The pass handle names the effect, technique and pass.
pub fn skip_in_block(image: usize, entry: u32, ctx: usize, reason: &str) {
    static SEEN: Mutex<Option<std::collections::HashSet<u64>>> = Mutex::new(None);
    const MAX_LINES: usize = 4096;
    let total = BLOCK_SKIPS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    // SAFETY: `ctx` is the live state block of this thread (checked by the caller).
    let pass = if ctx != 0 { unsafe { rd::<usize>(ctx + CTX_PASS) } } else { 0 };
    let key = skip_key(entry, pass, reason);
    let first = SEEN.lock().is_ok_and(|mut seen| {
        let seen = seen.get_or_insert_with(Default::default);
        seen.len() < MAX_LINES && seen.insert(key)
    });
    if first {
        sv_core::startup_guard_log::log_now(&format!(
            "SkylineVice thread render state: entry {entry:08X} skipped (logged once per entry/pass/reason; \
             {total} skipped so far): {}: {reason}",
            describe_pass(image, pass)
        ));
    }
}

/// te3ff (a): the skip policy of every draw/dispatch entry cut inside a native job scope.
/// Outside the scope `work` runs and its result is returned unchanged. Inside it the entry never
/// returns STOCK (the stock body would encode console packets through the block's null command
/// cursor): an operation no provider claims, whose pipeline/bindings cannot be resolved, that
/// stops or panics, is logged once, counted, and answered NATIVE so the thunk returns to the
/// caller with its saved registers (the stock emitters return no value).
pub fn block_policy(image: usize, entry: impl FnOnce() -> u32, ctx: usize, work: impl FnOnce() -> Result<u32>) -> Result<u32> {
    block_policy_with(in_block_scope(ctx), image, entry, ctx, work)
}

fn block_policy_with(
    block: bool,
    image: usize,
    entry: impl FnOnce() -> u32,
    ctx: usize,
    work: impl FnOnce() -> Result<u32>,
) -> Result<u32> {
    if !block {
        return work();
    }
    let reason = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)) {
        Ok(Ok(NATIVE)) => return Ok(NATIVE),
        Ok(Ok(STOCK)) => "no native owner claimed the operation (stock body would encode console packets)".to_owned(),
        Ok(Ok(status)) => format!("native owner answered status {status}"),
        Ok(Err(error)) => format!("{error:#}"),
        Err(_) => "native owner panicked".to_owned(),
    };
    skip_in_block(image, entry(), ctx, &reason);
    Ok(NATIVE)
}

// ---------------------------------------------------------------- exports

fn bridge(name: &str, f: impl FnOnce() -> Result<u32>) -> u32 {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(Ok(status)) => status,
        Ok(Err(error)) => {
            eprintln!("SkylineVice reader draw {name} stop: {error:#}");
            STOP
        }
        Err(_) => {
            eprintln!("SkylineVice reader draw {name} panicked");
            STOP
        }
    }
}

/// Entry bridge for 0008DF30 / 0006E830 / 0026A900. `op` is the entry VA.
/// Draws: (ctx, a, b, c) = stock (rdi, esi, edx, ecx). Copy: (ctx, dst, src).
pub unsafe extern "sysv64" fn skylinevice_reader_draw(image: usize, op: u32, ctx: usize, a: usize, b: usize, c: usize) -> u32 {
    match op {
        // te3ff: inside a native job scope the block policy never replays stock.
        OP_DRAW_INDEXED => bridge("DRAW-INDEXED 0008DF30", || {
            block_policy(image, || op, ctx, || unsafe { draw_entry(image, op, ctx, a as u32, b as u32, c as u32) })
        }),
        OP_DRAW_AUTO => bridge("DRAW-AUTO 0006E830", || {
            block_policy(image, || op, ctx, || unsafe { draw_entry(image, op, ctx, a as u32, b as u32, c as u32) })
        }),
        OP_COPY => bridge("COPY 0026A900", || unsafe { copy_entry(image, ctx, a, b, c) }),
        // ctx = wrapper (stock rdi), a = first source mip (stock esi).
        #[cfg(not(reader_chokes_fixture))]
        OP_MIPGEN_IM | OP_MIPGEN_LIB => bridge("MIPGEN 01987BE0/08540930", || unsafe { mipgen::mipgen_entry(image, ctx, a as u32) }),
        _ => {
            eprintln!("SkylineVice reader draw: unknown op {op:#x}");
            STOP
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upload_window_groups_by_site_and_usage() {
        let mut window = UploadWindow::default();
        for (file, line, usage, bytes) in [
            ("a.rs", 5, 1, 200), ("a.rs", 5, 1, 100), ("a.rs", 5, 2, 32),
            ("a.rs", 6, 1, 64), ("b.rs", 5, 1, 16),
        ] {
            assert!(window.record(file, line, usage, bytes).is_none());
        }
        assert_eq!(window.sites.len(), 4);
        let stats = &window.sites[&("a.rs", 5, 1)];
        assert_eq!((stats.calls, stats.bytes, stats.largest), (2, 300, 200));
        assert_eq!((window.calls, window.bytes), (5, 412));
    }

    #[test]
    fn upload_window_reports_five_largest_sites_then_resets() {
        let mut window = UploadWindow::default();
        for line in 1..=6 {
            assert!(window.record("a.rs", line, 1, line as usize).is_none());
        }
        for _ in 6..UPLOAD_WINDOW - 1 {
            assert!(window.record("b.rs", 7, 2, 1).is_none());
        }
        let report = window.record("b.rs", 7, 2, 9).unwrap();
        assert!(report.contains("calls=8192 bytes=8215 sites=7"));
        assert!(report.contains("[b.rs:7 usage=0x2 calls=8186 bytes=8194 max=9] [a.rs:6 "));
        assert_eq!(report.matches(" usage=").count(), 5);
        assert!(!report.contains("a.rs:2 "));
        assert!(window.sites.is_empty());
        assert_eq!((window.calls, window.bytes), (0, 0));
        assert!(window.record("b.rs", 7, 2, 1).is_none());
        assert_eq!((window.calls, window.bytes), (1, 1));
    }

    #[test]
    fn compute_descriptor_stride_follows_view_class_and_binding() -> Result<()> {
        use crate::startup_prim_rawview::ViewClass;
        use ash::vk::Handle;

        let key = SlotKey { stage: 5, table: Table::C, slot: 587, dword: 4 };
        let target = SlotTarget::Descriptor {
            set: 0, binding: 2, ty: vk::DescriptorType::STORAGE_BUFFER,
            sampler: vk::Sampler::null(), shader_offset_ok: false,
        };
        let typed = ViewClass::Typed { engine_format: 0x29, format: vk::Format::R32_SFLOAT, stride: 4 };
        for (class, expected) in [
            (Some(ViewClass::Raw), Some(1)),
            (Some(ViewClass::Structured { stride: 24 }), Some(24)),
            (Some(typed), Some(4)),
            (None, None),
        ] {
            let buffer = NativeBinding::Buffer {
                owner: "stride-test", buffer: vk::Buffer::from_raw(1), offset: 0, range: 96, shader_offset: 0,
                element_stride: class.map(ViewClass::element_stride), format: None, lease: Arc::new(()),
            };
            let binds = compute_descriptors_with(0, &[key], &[(key, target)], &mut |_| {
                Classified::View(SlotView::Native(buffer.clone()))
            })?;
            assert_eq!(binds.strides, expected.map(|n| (2, n)).into_iter().collect::<Vec<_>>());
        }
        Ok(())
    }

    #[cfg(not(reader_chokes_fixture))]
    #[test]
    fn mesh_images_retain_mounted_single_and_array_views() -> Result<()> {
        use ash::vk::Handle;
        let device = unsafe { ash::Device::load_with(|_| std::ptr::null(), vk::Device::null()) };
        let lease: Lease = Arc::new(());
        let sample = NativeBinding::Image {
            owner: MOUNTED_TXD_SAMPLE_OWNER,
            role: ImageRole::Sampled,
            image: vk::Image::from_raw(1),
            view: vk::ImageView::from_raw(2),
            format: vk::Format::R8G8B8A8_UNORM,
            extent: vk::Extent3D { width: 1, height: 1, depth: 1 },
            usage: vk::ImageUsageFlags::SAMPLED,
            range: vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1),
            dimensions: (1, 1),
            clear: None,
            lease: lease.clone(),
        };
        let write = |binding, resource| DescriptorWrite {
            set: 0, binding, ty: vk::DescriptorType::SAMPLED_IMAGE, sampler: vk::Sampler::null(), resource,
        };
        let mut retained = Vec::new();
        let mut rec = Recording {
            device: &device,
            command: vk::CommandBuffer::null(),
            frame: 1,
            key: None,
            dynamic_rendering: true,
            retain: &mut |owner| { retained.push(owner); Ok(()) },
        };
        prepare_mesh_images(&mut rec, 0, &[
            write(1, DescriptorResource::Image { binding: sample.clone(), layout_use: ImageUse::Sampled }),
            write(8, DescriptorResource::ImageArray(vec![sample.clone(); 5].into())),
        ])?;
        let invalid = write(2, DescriptorResource::Image { binding: sample, layout_use: ImageUse::Storage });
        assert!(prepare_mesh_images(&mut rec, 0, &[invalid]).is_err());
        assert_eq!(retained.len(), 6);
        assert!(retained.iter().all(|owner| Arc::ptr_eq(owner, &lease)));
        Ok(())
    }

    #[cfg(not(reader_chokes_fixture))]
    #[test]
    fn compute_mounted_txd_preserves_upload_and_refuses_mutable_aliases() -> Result<()> {
        use ash::vk::Handle;
        const BASE: usize = 0x7_7700_a249;
        let image = vk::Image::from_raw(0x9_a249);
        let device = unsafe { Device::load_with(|_| std::ptr::null(), vk::Device::null()) };
        let lease: Lease = Arc::new(());
        let sample = |owner, role, usage, mip, ty, layout_use| DescriptorWrite {
            set: 0, binding: mip, ty, sampler: vk::Sampler::null(),
            resource: DescriptorResource::Image {
                binding: NativeBinding::Image {
                    owner, role, image, view: vk::ImageView::from_raw(2 + u64::from(mip)),
                    format: vk::Format::R8G8B8A8_UNORM,
                    extent: vk::Extent3D { width: 4, height: 4, depth: 1 }, usage,
                    range: vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::COLOR)
                        .base_mip_level(mip).level_count(1).layer_count(1),
                    dimensions: (2, 1), clear: None, lease: lease.clone(),
                },
                layout_use,
            },
        };
        let owner = MOUNTED_TXD_SAMPLE_OWNER;
        let role = ImageRole::Sampled;
        let flags = vk::ImageUsageFlags::SAMPLED;
        let ty = vk::DescriptorType::SAMPLED_IMAGE;
        let read = ImageUse::ComputeSampled;
        let valid = sample(owner, role, flags, 0, ty, read);
        let mut retained = Vec::new();
        let mut rec = Recording {
            device: &device, command: vk::CommandBuffer::null(), frame: 1, key: None,
            dynamic_rendering: true, retain: &mut |v| { retained.push(v); Ok(()) },
        };
        for invalid in [
            sample("other", role, flags, 1, ty, read),
            sample(owner, ImageRole::Color, flags, 1, ty, read),
            sample(owner, role, flags | vk::ImageUsageFlags::STORAGE, 1, ty, read),
            sample(owner, role, flags, 1, ty, ImageUse::ComputeSampledGeneral),
            sample(owner, role, flags, 1, vk::DescriptorType::STORAGE_IMAGE, ImageUse::ComputeStorageWrite),
        ] {
            assert!(prepare_compute_images(&mut rec, BASE, &mut [invalid, valid.clone()]).is_err());
        }
        let mut writes = [valid.clone(), sample(owner, role, flags, 1, ty, ImageUse::Sampled)];
        prepare_compute_images(&mut rec, BASE, &mut writes)?;
        assert!(writes.iter().all(|w| matches!(w.resource, DescriptorResource::Image {
            layout_use: ImageUse::ComputeSampled, ..
        })));
        assert!(!chokes::image_tracked(BASE, image)?);
        chokes::adopt_partial_upload(BASE, image)?;
        assert!(prepare_compute_images(&mut rec, BASE, &mut [valid]).is_err());
        chokes::retire_image(BASE)?;
        assert_eq!(retained.len(), 2);
        assert!(retained.iter().all(|v| Arc::ptr_eq(v, &lease)));
        Ok(())
    }

    /// t_47b44aa2 finding 2: a compute item dispatch with no image writes on a reader recording
    /// (whose `dynamic_rendering` capability flag is always set) is not refused, and touches no
    /// device entry point.
    #[test]
    fn compute_images_with_no_image_writes_are_not_refused_on_a_reader_recording() {
        let device = unsafe { ash::Device::load_with(|_| std::ptr::null(), vk::Device::null()) };
        let mut retained = 0usize;
        let mut retain = |_lease: Lease| {
            retained += 1;
            Ok(())
        };
        let mut rec = chokes::Recording {
            device: &device,
            command: vk::CommandBuffer::null(),
            frame: 3,
            key: None,
            dynamic_rendering: true,
            retain: &mut retain,
        };
        let lease: Lease = Arc::new(());
        let mut writes = vec![DescriptorWrite {
            set: 0,
            binding: 0,
            ty: vk::DescriptorType::STORAGE_BUFFER,
            sampler: vk::Sampler::null(),
            resource: DescriptorResource::Buffer(BufferSlice { buffer: vk::Buffer::null(), offset: 0, range: 16, lease }),
        }];
        prepare_compute_images(&mut rec, 0x4000_0000, &mut writes).expect("not refused");
        prepare_compute_images(&mut rec, 0x4000_0000, &mut []).expect("no writes at all");
        drop(rec);
        assert_eq!(retained, 0, "nothing to prepare");
    }

    #[test]
    fn cpu_copy_source_uses_only_the_32_byte_producer_header() {
        let payload = [0x5Au8; 16];
        let ptr = payload.as_ptr() as usize;
        let header = [1u64, ptr as u64, payload.len() as u64, 0];
        assert_eq!(std::mem::size_of_val(&header), 0x20);
        let source = unsafe { read_copy_source(header.as_ptr() as usize) };
        assert_eq!(source, Region { kind: 1, object: ptr, bounds: [0; 6], subresource: 0 });
    }

    // ---- type 64 (06F705E0 at 06F70870): RendererCopyRegion with a null renderer context.

    mod null_ctx_copy {
        use super::*;
        use std::sync::Mutex;
        use std::sync::atomic::{AtomicUsize, Ordering};

        /// Serializes the tests that share the counters below.
        static SERIAL: Mutex<()> = Mutex::new(());
        static RECORDER_CALLS: AtomicUsize = AtomicUsize::new(0);
        static COPIES: AtomicUsize = AtomicUsize::new(0);
        static LAST_COMMAND: AtomicUsize = AtomicUsize::new(0);

        unsafe extern "system" fn fake_copy_buffer(
            command: vk::CommandBuffer,
            _src: vk::Buffer,
            _dst: vk::Buffer,
            count: u32,
            _regions: *const vk::BufferCopy,
        ) {
            LAST_COMMAND.store(vk::Handle::as_raw(command) as usize, Ordering::SeqCst);
            COPIES.fetch_add(count as usize, Ordering::SeqCst);
        }

        /// A device whose only entry point is a recording `vkCmdCopyBuffer` (others stay ash's panicking stubs).
        fn fake_device() -> ash::Device {
            unsafe {
                ash::Device::load_with(
                    |name| {
                        if name.to_bytes() == b"vkCmdCopyBuffer" {
                            fake_copy_buffer as *const std::ffi::c_void
                        } else {
                            std::ptr::null()
                        }
                    },
                    vk::Device::null(),
                )
            }
        }

        const FAKE_COMMAND: u64 = 0x5164_0870;

        /// Fake active recorder: the thread has an open native frame recording.
        fn active(_image: usize, work: &mut dyn FnMut(&mut chokes::Recording<'_>) -> Result<()>) -> Result<bool> {
            RECORDER_CALLS.fetch_add(1, Ordering::SeqCst);
            let device = fake_device();
            let mut retain = |_lease: Lease| Ok(());
            work(&mut chokes::Recording {
                device: &device,
                command: vk::Handle::from_raw(FAKE_COMMAND),
                frame: 7,
                key: None,
                dynamic_rendering: true,
                retain: &mut retain,
            })?;
            Ok(true)
        }

        /// Fake recorder of a thread with no open recording.
        fn idle(_image: usize, _work: &mut dyn FnMut(&mut chokes::Recording<'_>) -> Result<()>) -> Result<bool> {
            RECORDER_CALLS.fetch_add(1, Ordering::SeqCst);
            Ok(false)
        }

        fn reset() -> std::sync::MutexGuard<'static, ()> {
            let guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
            RECORDER_CALLS.store(0, Ordering::SeqCst);
            COPIES.store(0, Ordering::SeqCst);
            LAST_COMMAND.store(0, Ordering::SeqCst);
            guard
        }

        /// Stock-shaped 06F70870 operands: two regions `{kind 0, object, box 0, sub -1, +0x18 = -1}`
        /// over zeroed resource records (no `+0x28` view, no registry owner).
        struct Operands {
            _objects: Vec<u64>,
            dst: Vec<u64>,
            src: Vec<u64>,
        }

        fn operands() -> Operands {
            let objects = vec![0u64; 32];
            let base = objects.as_ptr() as u64;
            let region = |object: u64| {
                let mut r = vec![0u64; 8];
                r[REGION_OBJECT / 8] = object;
                r[3] = u64::MAX; // +0x18 = -1 (whole range / min of both sizes)
                r[REGION_SUBRESOURCE / 8] = u64::from(u32::MAX);
                r
            };
            Operands { dst: region(base), src: region(base + 0x80), _objects: objects }
        }

        /// A distinct title image base no native registry knows.
        const IMAGE: usize = 0x7A64_0000_0000;

        #[test]
        fn active_recording_runs_the_copy_work_on_the_thread_recording() {
            let _g = reset();
            let mut ran = 0;
            let result = record_without_context(IMAGE, active, &mut |rec| {
                assert!(rec.dynamic_rendering && rec.key.is_none());
                ran += 1;
                unsafe {
                    rec.device.cmd_copy_buffer(rec.command, vk::Buffer::null(), vk::Buffer::null(), &[vk::BufferCopy::default()]);
                }
                Ok(())
            });
            assert!(result.is_ok(), "{result:?}");
            assert_eq!((ran, RECORDER_CALLS.load(Ordering::SeqCst)), (1, 1));
            assert_eq!(COPIES.load(Ordering::SeqCst), 1);
            assert_eq!(LAST_COMMAND.load(Ordering::SeqCst), FAKE_COMMAND as usize);
        }

        #[test]
        fn no_active_recording_is_a_named_refusal() {
            let _g = reset();
            let error = record_without_context(IMAGE, idle, &mut |_| panic!("no recording: work must not run"))
                .expect_err("a null-context copy without a recording must refuse");
            assert!(format!("{error:#}").contains("no active native frame recording"), "{error:#}");
            assert_eq!(RECORDER_CALLS.load(Ordering::SeqCst), 1);
        }

        #[test]
        fn null_context_without_native_operands_refuses_instead_of_stock() {
            let _g = reset();
            let ops = operands();
            let (dst, src) = (ops.dst.as_ptr() as usize, ops.src.as_ptr() as usize);
            let error = unsafe { copy_entry_with(IMAGE, 0, dst, src, 0, active) }
                .expect_err("stock 0026A900 would dereference the null context");
            let text = format!("{error:#}");
            assert!(text.contains("null renderer context") && text.contains("native owner"), "{text}");
            assert_eq!(RECORDER_CALLS.load(Ordering::SeqCst), 0, "nothing to record");
        }

        #[test]
        fn context_path_still_replays_stock_for_stock_operands() {
            let _g = reset();
            let ops = operands();
            let (dst, src) = (ops.dst.as_ptr() as usize, ops.src.as_ptr() as usize);
            let ctx = vec![0u8; CTX_DEFERRED + 8];
            let status = unsafe { copy_entry_with(IMAGE, ctx.as_ptr() as usize, dst, src, 0, active) }.unwrap();
            assert_eq!(status, STOCK);
            assert_eq!(RECORDER_CALLS.load(Ordering::SeqCst), 0);
        }

        #[test]
        fn null_context_has_no_deferred_operations() {
            assert!(!unsafe { deferred_pending(0) });
            let mut ctx = vec![0u8; CTX_DEFERRED + 8];
            assert!(!unsafe { deferred_pending(ctx.as_ptr() as usize) });
            ctx[CTX_DEFERRED] = 1;
            assert!(unsafe { deferred_pending(ctx.as_ptr() as usize) });
        }

        #[test]
        fn null_copy_regions_still_refuse() {
            let _g = reset();
            assert!(unsafe { copy_entry_with(IMAGE, 0, 0, 0, 0, active) }.is_err());
        }
    }

    #[test]
    fn frame_row_replaces_only_an_empty_address() -> Result<()> {
        use bind_tables::Resolution as R;
        let supplied = with_frame_row(R::DefaultAddress, || Ok(Some(SlotView::Cpu {ptr:0x10000,len:0x290})))?;
        assert!(matches!(supplied, Classified::View(SlotView::Cpu {ptr:0x10000,len:0x290})));
        assert!(matches!(with_frame_row(R::DefaultAddress, || Ok(None))?, Classified::Stock));
        assert!(matches!(with_frame_row(R::Stock, || panic!("existing record"))?, Classified::Stock));
        assert!(matches!(with_frame_row(R::Cpu {ptr:42,len:16}, || panic!("pending constants"))?,
            Classified::View(SlotView::Cpu {ptr:42,len:16})));
        assert!(matches!(with_frame_row(R::Null, || panic!("null texture"))?, Classified::View(SlotView::Null)));
        Ok(())
    }

    /// One stage resource table as 085146B0 leaves it after cooking: counts at +0A..+0F (A,B,C,D,_,F),
    /// cooked flag at +0E (08514AF4), cooked words `slot | dword << 16` from +18.
    fn table(flag_0e: u8) -> Vec<u8> {
        let mut t = vec![0u8; 0x18 + 8];
        t[0x0A + 1] = 1; // one B entry
        t[0x0A + 5] = 1; // one F entry
        t[0x0E] = flag_0e;
        t[0x18..0x1C].copy_from_slice(&(0x123u32 | 4 << 16).to_le_bytes());
        t[0x1C..0x20].copy_from_slice(&(0x45u32 | 8 << 16).to_le_bytes());
        t
    }

    /// A linked stock pass with only engine table 1 present (`+0x50..+0x53 = FF 00 FF FF`, the
    /// ShallowWaterSim / shadowSmartBlit shape) and its table pointer at `+0x30 + 8*1`.
    fn pass(table: &[u8]) -> Vec<u8> {
        let mut p = vec![0u8; 0x60];
        p[0x50..0x54].copy_from_slice(&[0xFF, 0x00, 0xFF, 0xFF]);
        p[0x38..0x40].copy_from_slice(&(table.as_ptr() as usize).to_le_bytes());
        p
    }

    /// r55-n1: every linked stock table reads `+0E == 1`; an uncooked (0) or any other value is
    /// not a table the stock emitter consumes and must be refused, never decoded.
    #[test]
    fn stock_pass_slots_accept_cooked_table_only() {
        let cooked = table(1);
        let linked = pass(&cooked);
        let keys = unsafe { pass_slots(linked.as_ptr() as usize) }.expect("a cooked linked stock table is accepted");
        assert_eq!(
            keys,
            vec![
                SlotKey { stage: 1, table: Table::B, slot: 0x123, dword: 4 },
                SlotKey { stage: 1, table: Table::F, slot: 0x45, dword: 8 },
            ]
        );
        for flag in [0u8, 2, 0xFF] {
            let malformed = table(flag);
            let linked = pass(&malformed);
            assert!(unsafe { pass_slots(linked.as_ptr() as usize) }.is_err(), "+0E = {flag:#x} must be refused");
        }
    }

    /// r59: only a stock/unresolved slot the pass owner proves unread is closed; any other one still
    /// refuses, and a classified view is never replaced.
    #[test]
    fn unread_slots_close_only_proven_keys() {
        let key = |slot| SlotKey { stage: 0, table: Table::A, slot, dword: 2 };
        let classified = vec![
            (key(1), Classified::Stock),
            (key(2), Classified::Unresolved("stale".into())),
            (key(3), Classified::Stock),
            (key(4), Classified::View(SlotView::Cpu { ptr: 0x1000, len: 4 })),
        ];
        let (slots, closed, problems) = close_unread(classified, &[key(1), key(2), key(4)]);
        assert_eq!(closed, vec![key(1), key(2)]);
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("slot: 3"), "{problems:?}");
        assert!(matches!(slots.as_slice(), [(k1, SlotView::Null), (k2, SlotView::Null), (k4, SlotView::Cpu { ptr: 0x1000, len: 4 })]
            if *k1 == key(1) && *k2 == key(2) && *k4 == key(4)));
        let (_, closed, problems) = close_unread(vec![(key(1), Classified::Stock)], &[]);
        assert!(closed.is_empty() && problems.len() == 1, "no proof closes nothing");
    }

    /// te3ff (a): outside a native job scope the entry result is untouched (STOCK replays stock,
    /// errors stay focused stops); inside it no outcome is STOCK and nothing is an error.
    #[test]
    fn block_policy_never_replays_stock_in_block_scope() {
        let entry = || 0x0008_DF30;
        // Outside: byte-for-byte the previous results.
        assert_eq!(block_policy_with(false, 0, entry, 0, || Ok(STOCK)).unwrap(), STOCK);
        assert_eq!(block_policy_with(false, 0, entry, 0, || Ok(NATIVE)).unwrap(), NATIVE);
        assert_eq!(block_policy_with(false, 0, entry, 0, || Ok(STOP)).unwrap(), STOP);
        assert!(block_policy_with(false, 0, entry, 0, || Err(anyhow::anyhow!("unresolved slot"))).is_err());
        // Inside: unclaimed, stopped, failed and panicking operations are skipped as NATIVE.
        let before = block_skips();
        assert_eq!(block_policy_with(true, 0, entry, 0, || Ok(NATIVE)).unwrap(), NATIVE);
        assert_eq!(block_skips(), before, "a recorded draw is not a skip");
        for outcome in [Ok(STOCK), Ok(STOP), Err(anyhow::anyhow!("no lowered pipeline for linked pass 0x1234"))] {
            assert_eq!(block_policy_with(true, 0, entry, 0, || outcome).unwrap(), NATIVE);
        }
        assert_eq!(block_policy_with(true, 0, entry, 0, || -> Result<u32> { panic!("owner bug") }).unwrap(), NATIVE);
        assert!(block_skips() >= before + 4);
        // A non-block context never takes the policy (the real scope test).
        assert!(!in_block_scope(0) && !in_block_scope(0x1000));
    }

    /// One skip line per reason kind: numbers do not split the log key.
    #[test]
    fn skip_reasons_are_classed_without_numbers() {
        assert_eq!(reason_class("view 0x1F2e: 12 vertices"), reason_class("view 0xABC0: 7 vertices"));
        assert_ne!(reason_class("stock console index object"), reason_class("null index object"));
        assert_eq!(skip_key(1, 2, "draw reads 10 vertices"), skip_key(1, 2, "draw reads 99 vertices"));
        assert_ne!(skip_key(1, 2, "x"), skip_key(1, 3, "x"), "the pass identity splits the key");
    }

    /// te3ff (c): a set job S3 graphics entry wins over the authoritative context entry and the
    /// context words; an unset (null, no pending) job entry falls through; without a job entry the
    /// previous precedence is unchanged.
    #[test]
    fn job_graphics_overlay_precedence() {
        use bind_tables::{Bound, SlotEntry};
        let record = |p: usize| SlotEntry { bound: Bound::record(p), pending: 0, sampler: bind_tables::table::NO_SAMPLER };
        let word = |e: &Option<SlotEntry>| e.as_ref().map(|e| e.bound.word());
        let (e, title) = select_entry(false, Some(record(0x10)), Some(Some(record(0x20))), || record(0x30));
        assert_eq!((word(&e), title), (Some(0x10), false));
        let (e, title) = select_entry(false, Some(SlotEntry::null()), Some(Some(record(0x20))), || record(0x30));
        assert_eq!((word(&e), title), (Some(0x20), false), "a null job entry is not an overlay");
        let pending = SlotEntry { bound: Bound::Null, pending: 4, sampler: bind_tables::table::NO_SAMPLER };
        let (e, _) = select_entry(false, Some(pending), None, || record(0x30));
        assert_eq!(e.map(|e| e.pending), Some(4), "pending constants are a set entry");
        let (e, title) = select_entry(false, None, Some(None), || record(0x30));
        assert!(e.is_none() && !title, "authoritative slot outside the table stays a refusal");
        let (e, title) = select_entry(false, None, None, || record(0x30));
        assert_eq!((word(&e), title), (Some(0x30), true), "context words, as before");
        // Block scope: a nonempty title block entry beats a (stale) job overlay and the
        // authoritative entry; an empty one falls back to the previous order.
        let (e, title) = select_entry(true, Some(record(0x10)), Some(Some(record(0x20))), || record(0x30));
        assert_eq!((word(&e), title), (Some(0x30), true));
        let (e, title) = select_entry(true, Some(record(0x10)), None, || SlotEntry::null());
        assert_eq!((word(&e), title), (Some(0x10), false), "empty block entry: job overlay still serves");
        let (e, title) = select_entry(true, None, Some(Some(record(0x20))), || SlotEntry::null());
        assert_eq!((word(&e), title), (Some(0x20), false));
        let pending = SlotEntry { bound: Bound::Null, pending: 4, sampler: bind_tables::table::NO_SAMPLER };
        let (e, title) = select_entry(true, Some(record(0x10)), None, || pending);
        assert_eq!((e.map(|e| e.pending), title), (Some(4), true));
        // Outside the block the title closure is never consulted for precedence.
        let (e, _) = select_entry(false, Some(record(0x10)), None, || panic!("not consulted"));
        assert_eq!(word(&e), Some(0x10));
    }

    #[test]
    fn share_inline_upload_defers_reflection_and_requires_read_only() {
        use crate::startup_ctx_inline_buffer::{InlineBuffer, InlineFormat};
        let large = InlineBuffer { ptr: 0x1000, bytes: 960000, stride: 48, format: InlineFormat::Structured };
        assert!(!share_inline_upload(Table::F, &large, || panic!("wrong table")));
        let small = InlineBuffer { bytes: 65536, stride: 16, ..large };
        assert!(!share_inline_upload(Table::A, &small, || panic!("small buffer")));
        let raw = InlineBuffer { format: InlineFormat::Raw, ..large };
        assert!(!share_inline_upload(Table::A, &raw, || panic!("raw buffer")));
        assert!(!share_inline_upload(Table::A, &large, || false));
        assert!(share_inline_upload(Table::A, &large, || true));
    }

    #[test]
    fn selected_record_tracks_block_overlay_and_context_precedence() {
        use bind_tables::{Bound, SlotEntry};
        let record = |p| SlotEntry { bound: Bound::record(p), ..SlotEntry::null() };
        let (entry, _) = select_entry(true, Some(record(0x10)), None, SlotEntry::null);
        assert_eq!(selected_record(entry.as_ref()), Some(0x10));
        let (entry, _) = select_entry(true, Some(record(0x10)), None, || record(0x30));
        assert_eq!(selected_record(entry.as_ref()), Some(0x30));
        let (entry, _) = select_entry(true, None, Some(Some(record(0x20))), SlotEntry::null);
        assert_eq!(selected_record(entry.as_ref()), Some(0x20));
    }

    #[test]
    fn selected_record_excludes_pending_sources_and_native_tokens() {
        use bind_tables::{Bound, SlotEntry};
        let pending = SlotEntry { bound: Bound::record(0x30), pending: 4, ..SlotEntry::null() };
        let overlay = SlotEntry { bound: Bound::record(0x10), ..SlotEntry::null() };
        let (entry, _) = select_entry(true, Some(overlay), None, || pending);
        assert_eq!(selected_record(entry.as_ref()), None);
        let token = Bound::NativeToken(std::num::NonZeroUsize::new(0x40).unwrap());
        assert_eq!(selected_record(Some(&SlotEntry { bound: token, ..SlotEntry::null() })), None);
        assert_eq!(selected_record(None), None);
    }

    /// Draw-enable decision: outside the block the stock gate bits decide (hook ignored); in the
    /// block the host hook decides and an unknown pass is a named refusal.
    #[test]
    fn draw_enable_decisions() {
        assert!(decide_draw_enable(false, 0xE000_0000, Some(false)).unwrap());
        assert!(!decide_draw_enable(false, 0, Some(true)).unwrap());
        assert!(decide_draw_enable(true, 0, Some(true)).unwrap(), "owned graphics pass draws without the console cache");
        assert!(!decide_draw_enable(true, 0xE000_0000, Some(false)).unwrap(), "compute/unlowered never draws");
        let why = decide_draw_enable(true, 0, None).unwrap_err().to_string();
        assert!(why.contains("draw-enable") && why.contains("unknown"), "{why}");
    }
}

// ---- w2-05 (wave-2 package pkg-w2-05.tsv): RendererDrawAuto interior sites
//
// All 46 wave-2 open rows of package w2-05 are calls *inside* the DRAW-AUTO body
// `0006E830..000718CD` (one chunk, IDA size 0x309D): 45 raw libSceAgc calls plus the
// `FlushRetailPendingDrawState` call at 0006E944. IDA (retail.i64, sha256 8864ed04..)
// lists 131 external code xrefs into the function, every one a `call` to the entry
// 0006E830; no jump, tail call or data reference reaches the body. The entry is cut
// caller-agnostically by `attach_ps5_reader_draws` -> `skylinevice_reader_draw`
// (`draw_entry`): native inputs are recorded natively and return (1), mixed inputs stop
// (2), and only an all-stock bound state replays the stock body (0). These sites are
// therefore that unclaimed stock replay, served by the existing primitive owner; no
// per-callsite code is added. (site, return, console callee)
#[cfg(test)]
mod w2_05_draw_auto_interior {
    use super::OP_DRAW_AUTO;

    /// End of the single DRAW-AUTO chunk (IDA `0006E830..000718CD`).
    const DRAW_AUTO_END: u32 = 0x0007_18CD;

    const SERVED: &[(u32, u32, &str)] = &[
        (0x0006_E944, 0x0006_E949, "FlushRetailPendingDrawState"),
        (0x0006_E9BB, 0x0006_E9C0, "sceAgcDcbDrawIndexAuto"),
        (0x0006_EB50, 0x0006_EB55, "sceAgcDcbSetNumInstances"),
        (0x0006_EB7B, 0x0006_EB80, "sceAgcDcbSetUcRegisterDirect"),
        (0x0006_EBB2, 0x0006_EBB7, "sceAgcDcbDrawIndex"),
        (0x0006_F105, 0x0006_F10A, "sceAgcCbNopGetSize"),
        (0x0006_F1D5, 0x0006_F1DA, "sceAgcDcbCondExec"),
        (0x0006_F251, 0x0006_F256, "sceAgcDcbJump"),
        (0x0006_F300, 0x0006_F305, "sceAgcJumpPatchSetTarget_0300"),
        (0x0006_F763, 0x0006_F768, "sceAgcCbNopGetSize"),
        (0x0006_F828, 0x0006_F82D, "sceAgcDcbCondExec"),
        (0x0006_F8A2, 0x0006_F8A7, "sceAgcDcbJump"),
        (0x0006_F951, 0x0006_F956, "sceAgcJumpPatchSetTarget_0300"),
        (0x0006_FBBF, 0x0006_FBC4, "sceAgcCbNopGetSize"),
        (0x0006_FC81, 0x0006_FC86, "sceAgcDcbCondExec"),
        (0x0006_FCF4, 0x0006_FCF9, "sceAgcDcbJump"),
        (0x0007_0071, 0x0007_0076, "sceAgcCbSetShRegisterRangeDirect"),
        (0x0007_0190, 0x0007_0195, "sceAgcCbSetShRegisterRangeDirect"),
        (0x0007_025D, 0x0007_0262, "sceAgcCbSetShRegisterRangeDirect"),
        (0x0007_037B, 0x0007_0380, "sceAgcCbSetShRegisterRangeDirect"),
        (0x0007_0455, 0x0007_045A, "sceAgcCbSetShRegisterRangeDirect"),
        (0x0007_0751, 0x0007_0756, "sceAgcCbNopGetSize"),
        (0x0007_080B, 0x0007_0810, "sceAgcDcbCondExec"),
        (0x0007_0971, 0x0007_0976, "sceAgcCbNopGetSize"),
        (0x0007_0A2B, 0x0007_0A30, "sceAgcDcbCondExec"),
        (0x0007_0A9F, 0x0007_0AA4, "sceAgcDcbJump"),
        (0x0007_0B5D, 0x0007_0B62, "sceAgcDcbJump"),
        (0x0007_0C29, 0x0007_0C2E, "sceAgcJumpPatchSetTarget_0300"),
        (0x0007_0C9E, 0x0007_0CA3, "sceAgcCbSetShRegisterRangeDirect"),
        (0x0007_0CAF, 0x0007_0CB4, "sceAgcGetDataPacketPayloadAddress_0090"),
        (0x0007_0D2A, 0x0007_0D2F, "sceAgcCbSetShRegisterRangeDirect"),
        (0x0007_0D3B, 0x0007_0D40, "sceAgcGetDataPacketPayloadAddress_0090"),
        (0x0007_0DB6, 0x0007_0DBB, "sceAgcCbSetShRegisterRangeDirect"),
        (0x0007_0DC7, 0x0007_0DCC, "sceAgcGetDataPacketPayloadAddress_0090"),
        (0x0007_1000, 0x0007_1005, "sceAgcJumpPatchSetTarget_0300"),
        (0x0007_1012, 0x0007_1017, "sceAgcJumpPatchSetTarget_0300"),
        (0x0007_1692, 0x0007_1697, "sceAgcCondExecPatchSetEnd"),
        (0x0007_16B6, 0x0007_16BB, "sceAgcCondExecPatchSetEnd"),
        (0x0007_16C4, 0x0007_16C9, "sceAgcSetNop"),
        (0x0007_16CB, 0x0007_16D0, "sceAgcSetNop"),
        (0x0007_16E8, 0x0007_16ED, "sceAgcCondExecPatchSetEnd"),
        (0x0007_16F6, 0x0007_16FB, "sceAgcSetNop"),
        (0x0007_1713, 0x0007_1718, "sceAgcCondExecPatchSetEnd"),
        (0x0007_1737, 0x0007_173C, "sceAgcCondExecPatchSetEnd"),
        (0x0007_1745, 0x0007_174A, "sceAgcSetNop"),
        (0x0007_174C, 0x0007_1751, "sceAgcSetNop"),
    ];

    #[test]
    fn w2_05_rows_are_interior_to_the_draw_auto_entry_cut() {
        assert_eq!(SERVED.len(), 46, "pkg-w2-05 row count");
        let mut last = OP_DRAW_AUTO;
        for &(site, ret, callee) in SERVED {
            assert!(site > last, "sorted and unique: {site:#x}");
            assert!(site > OP_DRAW_AUTO + 8 && ret <= DRAW_AUTO_END, "{site:#x} outside the cut body");
            assert_eq!(ret, site + 5, "near call at {site:#x}");
            assert!(!callee.is_empty());
            last = site;
        }
    }
}
