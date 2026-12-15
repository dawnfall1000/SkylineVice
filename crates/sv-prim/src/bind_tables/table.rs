//! S3 §2.1 / F1: the native per-context bind tables and the bind idiom.
//!
//! Three slot classes, keyed by the engine's u16 semantic id (`slot = id >> 2`,
//! `lane = id & 3`), with the dirty-bit layout of the title's `ctx+0x20`:
//!
//! | class | title table      | slots | dirty bit        | pending-len cell      |
//! |-------|------------------|-------|------------------|-----------------------|
//! | C0    | `ctx+0x40`       | 1840  | `1 << lane`      | `ctx+0x6200+2*slot`   |
//! | C12   | `ctx+0x39C0`     | 880   | `0x10 << lane`   | (never read)          |
//! | C3    | `ctx+0x5540`     | 408   | `0x1000 << lane` | `ctx+0x7080+2*slot`   |
//!
//! No console word is ever stored: a slot holds a [`Bound`] (pointer identity of a
//! title view record, a CPU inline buffer, a pending CPU constant source, a
//! transient ring slice or a native token). Dirty bits are an optimisation only.

use std::num::NonZeroUsize;
use std::sync::Arc;

use anyhow::{Result, bail, ensure};

use super::ring::RingSlice;
use crate::startup_ctx_inline_buffer::InlineBuffer;
use crate::startup_reader_draws::{BufferSlice, SlotKey, Table};

pub const C0_SLOTS: usize = 1840;
pub const C12_SLOTS: usize = 880;
pub const C3_SLOTS: usize = 408;
/// `013518C0` / `01202760`: the "worker" bit 40 of `ctx+0x20`.
pub const WORKER_DIRTY_BIT: u64 = 1 << 40;
/// `01202760`: lane 0 of class 0, 1/2 and 3.
pub const FRAME_DIRTY_BITS: u64 = 0x1011;
/// Sampler side cell value of a slot without a BN-D sampler index.
pub const NO_SAMPLER: u8 = 0xFF;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SlotClass {
    /// `ctx+0x40`: pass tables A (16 B V#) and B (32 B T#).
    C0,
    /// `ctx+0x39C0`: pass tables C and D.
    C12,
    /// `ctx+0x5540`: pass table F (addresses / constants) + the 64 B record cells at `ctx+0x73C0`.
    C3,
}

impl SlotClass {
    pub const fn slots(self) -> usize {
        match self {
            SlotClass::C0 => C0_SLOTS,
            SlotClass::C12 => C12_SLOTS,
            SlotClass::C3 => C3_SLOTS,
        }
    }

    pub const fn dirty_base(self) -> u64 {
        match self {
            SlotClass::C0 => 0x1,
            SlotClass::C12 => 0x10,
            SlotClass::C3 => 0x1000,
        }
    }

    /// Dirty bit of semantic `id`: `base << (id & 3)`.
    pub const fn dirty_bit(self, id: u16) -> u64 {
        self.dirty_base() << (id & 3)
    }

    /// Title table offset (documentation and the transitional title-memory adapter only).
    pub const fn title_offset(self) -> usize {
        match self {
            SlotClass::C0 => 0x40,
            SlotClass::C12 => 0x39C0,
            SlotClass::C3 => 0x5540,
        }
    }

    /// Pass table → class (what `CTX_SLOTS_AB / CD / F` selected in `classify_slot`).
    pub const fn of_table(table: Table) -> Self {
        match table {
            Table::A | Table::B => SlotClass::C0,
            Table::C | Table::D => SlotClass::C12,
            Table::F => SlotClass::C3,
        }
    }
}

/// Whether the stock flush tests the pending CPU-constant cell for this pass table
/// (`0008E4E4` for A, `0008EB66` for F).
pub const fn table_has_pending(table: Table) -> bool {
    matches!(table, Table::A | Table::F)
}

pub const fn slot_of(id: u16) -> usize {
    (id >> 2) as usize
}

pub const fn lane_of(id: u16) -> u8 {
    (id & 3) as u8
}

/// Engine-typed view of a transient slice (CN-G): element stride and native texel format
/// (`None` = raw bytes, engine format 0x27).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TexelView {
    pub stride: u32,
    pub format: Option<ash::vk::Format>,
}

/// Backing of a native transient binding. A recording-owned allocation does not borrow ring pages.
#[derive(Clone)]
pub enum TransientSlice {
    Ring(RingSlice),
    Recording(BufferSlice),
}

impl TransientSlice {
    #[cfg(test)]
    pub(crate) fn ring_slice(&self) -> &RingSlice {
        match self {
            Self::Ring(slice) => slice,
            Self::Recording(_) => panic!("expected a ring-backed binding"),
        }
    }

    /// The ring allocation behind a ring-backed binding (`None` for a recording-owned one).
    pub fn ring(&self) -> Option<&RingSlice> {
        match self {
            Self::Ring(slice) => Some(slice),
            Self::Recording(_) => None,
        }
    }

    pub fn buffer_slice(&self) -> BufferSlice {
        match self {
            Self::Ring(slice) => slice.buffer_slice(),
            Self::Recording(slice) => slice.clone(),
        }
    }
}

/// A constant or typed-buffer publish copied at call time (CN-A / CN-G).
#[derive(Clone)]
pub struct TransientConst {
    pub slice: TransientSlice,
    /// Vector count the title recorded (`bytes >> 4`, record `+0x08`).
    pub vec4: u32,
    /// Bytes the caller published (the slice range is rounded up to 16).
    pub bytes: u32,
    /// Publish generation (the token is `generation << 1 | 1`).
    pub generation: u64,
    pub view: Option<TexelView>,
}

/// Declared shader access of a [`NativeStorage`] binding (P3 of the MV-15 horizon prelude: the
/// args and visible-index RW V#s at class-1 slots).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StorageAccess {
    Read,
    Write,
    ReadWrite,
}

impl StorageAccess {
    pub const fn reads(self) -> bool {
        matches!(self, StorageAccess::Read | StorageAccess::ReadWrite)
    }

    pub const fn writes(self) -> bool {
        matches!(self, StorageAccess::Write | StorageAccess::ReadWrite)
    }

    /// The shader-storage access mask the dispatch performs on the range.
    pub fn shader_access(self) -> ash::vk::AccessFlags2 {
        let mut access = ash::vk::AccessFlags2::empty();
        if self.reads() {
            access |= ash::vk::AccessFlags2::SHADER_STORAGE_READ;
        }
        if self.writes() {
            access |= ash::vk::AccessFlags2::SHADER_STORAGE_WRITE;
        }
        access
    }
}

/// A native `vk::Buffer` range bound at a class-1 semantic slot (pass table C, the 16-byte V#
/// table at `ctx+0x39C0`) of the compute domain: a native owner's storage buffer with its lease
/// and the access the item declares. The recorder barriers the range by that access and makes
/// writes visible to `consumer`.
pub struct NativeStorage {
    pub owner: &'static str,
    pub buffer: ash::vk::Buffer,
    pub offset: ash::vk::DeviceSize,
    pub range: ash::vk::DeviceSize,
    /// Element size the engine view declares (`stride` of the V#), when known.
    pub element_stride: Option<u32>,
    pub access: StorageAccess,
    /// First consumer of the dispatch's writes (stage, access), e.g. `DRAW_INDIRECT` /
    /// `INDIRECT_COMMAND_READ` for indirect args. Ignored for read-only access.
    pub consumer: (ash::vk::PipelineStageFlags2, ash::vk::AccessFlags2),
    pub lease: crate::startup_reader_chokes::Lease,
}

impl NativeStorage {
    /// Validated storage range: non-null buffer, non-empty range without overflow, an access.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        owner: &'static str,
        buffer: ash::vk::Buffer,
        offset: ash::vk::DeviceSize,
        range: ash::vk::DeviceSize,
        element_stride: Option<u32>,
        access: StorageAccess,
        consumer: (ash::vk::PipelineStageFlags2, ash::vk::AccessFlags2),
        lease: crate::startup_reader_chokes::Lease,
    ) -> Result<Self> {
        ensure!(buffer != ash::vk::Buffer::null(), "{owner}: native storage binding without a buffer");
        ensure!(range != 0 && offset.checked_add(range).is_some(), "{owner}: invalid storage range {offset:#x}+{range:#x}");
        ensure!(element_stride != Some(0), "{owner}: zero storage element stride");
        ensure!(
            !access.writes() || (!consumer.0.is_empty() && !consumer.1.is_empty()),
            "{owner}: written storage range without a declared consumer"
        );
        Ok(Self { owner, buffer, offset, range, element_stride, access, consumer, lease })
    }

    /// The resolved binding (`NativeBinding::Buffer`) the descriptor join consumes.
    pub fn binding(&self) -> crate::startup_reader_chokes::NativeBinding {
        crate::startup_reader_chokes::NativeBinding::Buffer {
            owner: self.owner,
            buffer: self.buffer,
            offset: self.offset,
            range: self.range,
            shader_offset: 0,
            element_stride: self.element_stride,
            format: None,
            lease: self.lease.clone(),
        }
    }
}

impl std::fmt::Debug for NativeStorage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} buffer {:?} [{:#x}+{:#x}] {:?}", self.owner, self.buffer, self.offset, self.range, self.access)
    }
}

/// What one slot holds.
#[derive(Clone)]
pub enum Bound {
    Null,
    /// Title view record pointer (identity), resolved lazily through `reader_chokes::resolve_binding`.
    Record(NonZeroUsize),
    /// `00933580` / `009252B0` / `00936560` CPU array; bytes snapshotted at resolve.
    Inline(InlineBuffer),
    /// Pending CPU constants (`SlotView::Cpu`): source pointer and the pending-len value.
    PendingCpu { ptr: usize, len: u16 },
    /// Pending CPU constants copied at publication into an allocation the slot owns (the native
    /// compute item's CN-A publication, t_47b44aa2 finding 1): no pointer into item or title
    /// memory. Resolves to `SlotView::Cpu` over `bytes`, which live as long as any clone of
    /// the binding (the table entry, a snapshot, or a recording's lease).
    OwnedCpu { bytes: Arc<[u8]>, len: u16 },
    /// Copied at publish (CN-A / CN-G).
    Transient(Arc<TransientConst>),
    /// `bind_graphics_storage` / owner-registered tokens; resolved through `SLOT_RESOLVERS`.
    NativeToken(NonZeroUsize),
    /// The engine publishes a logical address space, not one Vulkan buffer.
    /// The consuming pass must select a range (or its material record) and
    /// retain that range's generation. The legacy prefix is not CPU memory.
    GeometryStorage {
        generation: u64,
        prefix_bytes: u64,
        banks: [u64; 2],
        writable: bool,
    },
    /// Persistent table A slot whose owner supplies the current generation
    /// and its lease when a draw consumes it (00934900, row 22).
    NativeBuffer(Arc<dyn Fn() -> anyhow::Result<crate::startup_reader_chokes::NativeBinding> + Send + Sync>),
    /// Persistent table B scene target. Its owner supplies the current
    /// sampled view and lease when consumed (00927560, row 22).
    NativeSampledImage(Arc<dyn Fn() -> anyhow::Result<crate::startup_reader_chokes::NativeBinding> + Send + Sync>),
    /// Class-1 (pass table C) native storage-buffer range with its declared access (compute
    /// items: `ItemCx::bind_native_storage`).
    NativeStorage(Arc<NativeStorage>),
}

impl std::fmt::Debug for Bound {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Bound::Null => write!(f, "Null"),
            Bound::Record(p) => write!(f, "Record({:#x})", p.get()),
            Bound::Inline(b) => write!(f, "Inline({b:?})"),
            Bound::PendingCpu { ptr, len } => write!(f, "PendingCpu({ptr:#x}, {len})"),
            Bound::OwnedCpu { bytes, len } => write!(f, "OwnedCpu({} bytes, {len})", bytes.len()),
            Bound::Transient(t) => write!(f, "Transient(generation {} vec4 {} {:?})", t.generation, t.vec4, t.view),
            Bound::NativeToken(t) => write!(f, "NativeToken({:#x})", t.get()),
            Bound::NativeBuffer(_) => f.write_str("NativeBuffer"),
            Bound::GeometryStorage { generation, prefix_bytes, banks, writable } =>
                f.debug_tuple("GeometryStorage").field(generation).field(prefix_bytes).field(banks).field(writable).finish(),
            Bound::NativeSampledImage(_) => f.write_str("NativeSampledImage"),
            Bound::NativeStorage(s) => write!(f, "NativeStorage({s:?})"),
        }
    }
}

impl Bound {
    pub fn record(ptr: usize) -> Self {
        NonZeroUsize::new(ptr).map_or(Bound::Null, Bound::Record)
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Bound::Null)
    }

    /// The F1 change filter: identity comparison (`V != ctx.tbl[slot]`).
    pub fn same(&self, other: &Bound) -> bool {
        match (self, other) {
            (Bound::Null, Bound::Null) => true,
            (Bound::Record(a), Bound::Record(b)) => a == b,
            (Bound::Inline(a), Bound::Inline(b)) => a == b,
            (Bound::PendingCpu { ptr: a, len: x }, Bound::PendingCpu { ptr: b, len: y }) => a == b && x == y,
            (Bound::OwnedCpu { bytes: a, len: x }, Bound::OwnedCpu { bytes: b, len: y }) => Arc::ptr_eq(a, b) && x == y,
            (Bound::Transient(a), Bound::Transient(b)) => a.generation == b.generation,
            (Bound::NativeToken(a), Bound::NativeToken(b)) => a == b,
            (Bound::GeometryStorage { generation: a, prefix_bytes: b, banks: c, writable: d },
             Bound::GeometryStorage { generation: x, prefix_bytes: y, banks: z, writable: w }) =>
                (a, b, c, d) == (x, y, z, w),
            (Bound::NativeBuffer(a), Bound::NativeBuffer(b)) => Arc::ptr_eq(a, b),
            (Bound::NativeSampledImage(a), Bound::NativeSampledImage(b)) => Arc::ptr_eq(a, b),
            (Bound::NativeStorage(a), Bound::NativeStorage(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }

    /// The pointer word the title slot would hold for owner matching and the pending rule.
    /// Inline buffers, owned CPU copies, native buffers and transient slices have no title word (0).
    pub fn word(&self) -> usize {
        match self {
            Bound::Record(p) | Bound::NativeToken(p) => p.get(),
            Bound::PendingCpu { ptr, .. } => *ptr,
            Bound::Null | Bound::Inline(_) | Bound::OwnedCpu { .. } | Bound::Transient(_)
            | Bound::NativeBuffer(_) | Bound::NativeSampledImage(_) | Bound::GeometryStorage { .. }
            | Bound::NativeStorage(_) => 0,
        }
    }
}

/// One slot as the reader sees it.
#[derive(Clone, Debug)]
pub struct SlotEntry {
    pub bound: Bound,
    /// The pending-len cell (`0x6200` / `0x7080`); only tables A and F read it.
    pub pending: u16,
    /// BN-D sampler index side cell ([`NO_SAMPLER`] when absent).
    pub sampler: u8,
}

impl SlotEntry {
    pub fn null() -> Self {
        SlotEntry { bound: Bound::Null, pending: 0, sampler: NO_SAMPLER }
    }
}

#[derive(Clone)]
pub struct SlotTable {
    v: Vec<Bound>,
    pending_len: Vec<u16>,
    sampler: Vec<u8>,
}

impl SlotTable {
    fn new(n: usize) -> Self {
        SlotTable { v: vec![Bound::Null; n], pending_len: vec![0; n], sampler: vec![NO_SAMPLER; n] }
    }

    pub fn len(&self) -> usize {
        self.v.len()
    }

    pub fn is_empty(&self) -> bool {
        self.v.is_empty()
    }

    fn clear(&mut self) {
        self.v.iter_mut().for_each(|b| *b = Bound::Null);
        self.pending_len.iter_mut().for_each(|p| *p = 0);
        self.sampler.iter_mut().for_each(|s| *s = NO_SAMPLER);
    }
}

/// The 64-byte record cell `ctx+0x73C0+0x40*slot` kept as native fields (CN-A F4).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ConstRecord {
    /// `+0x08`: `bytes >> 4`.
    pub vec4: u32,
    /// `+0x0C`: `old & 0xF000 | 0x10`.
    pub flags: u16,
    /// Active publication identity; 0 = no bound native generation. The stock inline address
    /// at +0x18 is left stale on unpublish, but the live segment reference is dropped.
    pub generation: u64,
    /// Low semantic bits of the most recent publisher, for the job-owner close clear.
    lane: u8,
}

/// One domain (graphics = the thread context, compute = the mode-zero companion, F2).
#[derive(Clone)]
pub struct Domain {
    c0: SlotTable,
    c12: SlotTable,
    c3: SlotTable,
    records: Vec<ConstRecord>,
    /// Same bit layout as `ctx+0x20`.
    pub dirty: u64,
    /// Dirty bit 40 (`013518C0`, `01202760`, `00328B00`).
    pub frame_dirty_worker: bool,
    /// CN-C sticky user-data shadow (what `ctx+0x1E248` / `+0x1E728` held).
    pub user_data: super::constants::UserDataShadow,
}

impl Default for Domain {
    fn default() -> Self {
        Self::new()
    }
}

impl Domain {
    pub fn new() -> Self {
        Domain {
            c0: SlotTable::new(C0_SLOTS),
            c12: SlotTable::new(C12_SLOTS),
            c3: SlotTable::new(C3_SLOTS),
            records: vec![ConstRecord::default(); C3_SLOTS],
            dirty: 0,
            frame_dirty_worker: false,
            user_data: Default::default(),
        }
    }

    fn table(&self, class: SlotClass) -> &SlotTable {
        match class {
            SlotClass::C0 => &self.c0,
            SlotClass::C12 => &self.c12,
            SlotClass::C3 => &self.c3,
        }
    }

    fn table_mut(&mut self, class: SlotClass) -> &mut SlotTable {
        match class {
            SlotClass::C0 => &mut self.c0,
            SlotClass::C12 => &mut self.c12,
            SlotClass::C3 => &mut self.c3,
        }
    }

    fn checked_slot(class: SlotClass, id: u16) -> Result<usize> {
        let slot = slot_of(id);
        ensure!(slot < class.slots(), "semantic id {id:#x} (slot {slot}) is outside the {class:?} table ({} slots)", class.slots());
        Ok(slot)
    }

    /// F1 idiom: change filter → store → dirty bit → clear the pending-len cell. `id == 0` is
    /// "absent" and skipped. Returns whether the slot changed. Null form included: a null bind
    /// dirties only when the slot was non-null.
    pub fn bind(&mut self, class: SlotClass, id: u16, bound: Bound) -> Result<bool> {
        if id == 0 {
            return Ok(false);
        }
        let slot = Self::checked_slot(class, id)?;
        Ok(self.store(class, slot, id, bound))
    }

    fn store(&mut self, class: SlotClass, slot: usize, id: u16, bound: Bound) -> bool {
        let table = self.table_mut(class);
        if table.v[slot].same(&bound) {
            return false;
        }
        table.v[slot] = bound;
        table.pending_len[slot] = 0;
        table.sampler[slot] = NO_SAMPLER;
        self.dirty |= class.dirty_bit(id);
        true
    }

    pub fn bind_null(&mut self, class: SlotClass, id: u16) -> Result<bool> {
        self.bind(class, id, Bound::Null)
    }

    /// `bind_graphics_storage` semantics: class 0, rewrite when the token differs or the
    /// pending cell is set (an ordinary engine rebinding of the slot supersedes it).
    pub fn bind_token(&mut self, id: u16, token: NonZeroUsize) -> Result<bool> {
        if id == 0 {
            return Ok(false);
        }
        let slot = Self::checked_slot(SlotClass::C0, id)?;
        let bound = Bound::NativeToken(token);
        let t = &mut self.c0;
        if t.v[slot].same(&bound) && t.pending_len[slot] == 0 {
            return Ok(false);
        }
        t.v[slot] = bound;
        t.pending_len[slot] = 0;
        t.sampler[slot] = NO_SAMPLER;
        self.dirty |= SlotClass::C0.dirty_bit(id);
        Ok(true)
    }

    /// `00933580` (BN-C): the slot names a new CPU array; stored unconditionally (the bytes
    /// behind the same pointer may have changed), pending cell cleared, dirty set.
    pub fn bind_inline(&mut self, id: u16, bound: Bound) -> Result<()> {
        if id == 0 {
            return Ok(());
        }
        let slot = Self::checked_slot(SlotClass::C0, id)?;
        let t = &mut self.c0;
        t.v[slot] = bound;
        t.pending_len[slot] = 0;
        t.sampler[slot] = NO_SAMPLER;
        self.dirty |= SlotClass::C0.dirty_bit(id);
        Ok(())
    }

    /// A CPU constant source with a nonzero pending length (`SlotView::Cpu` at resolve).
    pub fn bind_pending_cpu(&mut self, class: SlotClass, id: u16, ptr: usize, len: u16) -> Result<()> {
        ensure!(class != SlotClass::C12, "pending CPU constants exist only for class 0 and class 3 tables");
        if id == 0 {
            return Ok(());
        }
        let slot = Self::checked_slot(class, id)?;
        let t = self.table_mut(class);
        t.v[slot] = Bound::PendingCpu { ptr, len };
        t.pending_len[slot] = len;
        t.sampler[slot] = NO_SAMPLER;
        self.dirty |= class.dirty_bit(id);
        Ok(())
    }

    /// Pending CPU constants the slot owns (`Bound::OwnedCpu`): `len` is the pending-len value
    /// (padded bytes, at most `bytes.len()`).
    pub fn bind_owned_cpu(&mut self, class: SlotClass, id: u16, bytes: Arc<[u8]>, len: u16) -> Result<()> {
        ensure!(class != SlotClass::C12, "pending CPU constants exist only for class 0 and class 3 tables");
        ensure!(len != 0 && usize::from(len) <= bytes.len(), "owned CPU constants of {} bytes with pending length {len}", bytes.len());
        if id == 0 {
            return Ok(());
        }
        let slot = Self::checked_slot(class, id)?;
        let t = self.table_mut(class);
        t.v[slot] = Bound::OwnedCpu { bytes, len };
        t.pending_len[slot] = len;
        t.sampler[slot] = NO_SAMPLER;
        self.dirty |= class.dirty_bit(id);
        Ok(())
    }

    /// Store with a sampler side cell (BN-D plane binds).
    pub fn bind_with_sampler(&mut self, class: SlotClass, id: u16, bound: Bound, sampler: u8) -> Result<bool> {
        let changed = self.bind(class, id, bound)?;
        if id != 0 {
            let slot = slot_of(id);
            self.table_mut(class).sampler[slot] = sampler;
        }
        Ok(changed)
    }

    /// CN-A publish of slot `slot` (no id-0 skip: `00090520` publishes whatever slot it is given).
    pub(crate) fn publish_c3(&mut self, id: u16, t: Arc<TransientConst>) -> Result<()> {
        let slot = Self::checked_slot(SlotClass::C3, id)?;
        let rec = &mut self.records[slot];
        rec.vec4 = t.vec4;
        rec.flags = (rec.flags & 0xF000) | 0x10;
        rec.generation = t.generation;
        rec.lane = (id & 3) as u8;
        self.c3.v[slot] = Bound::Transient(t);
        self.dirty |= SlotClass::C3.dirty_bit(id);
        Ok(())
    }

    /// CN-A with `bytes == 0`: clears a bound class-3 slot (and its pending cell); a null slot
    /// is left untouched (no dirty bit). Returns whether the slot changed.
    pub(crate) fn unpublish_c3(&mut self, id: u16) -> Result<bool> {
        let slot = Self::checked_slot(SlotClass::C3, id)?;
        if self.c3.v[slot].is_null() {
            return Ok(false);
        }
        self.c3.v[slot] = Bound::Null;
        self.c3.pending_len[slot] = 0;
        // 00090AC4..00090B21 clears binding, segment ref and pending word and ORs the
        // selected dirty bit. It does NOT overwrite the inline record's count or flags.
        self.records[slot].generation = 0;
        self.dirty |= SlotClass::C3.dirty_bit(id);
        Ok(true)
    }

    /// The callers' `len_b[slot] = 0` after a publish (`retain_slot_token`).
    pub(crate) fn clear_pending(&mut self, class: SlotClass, slot: usize) -> Result<()> {
        ensure!(slot < class.slots(), "slot {slot} outside the {class:?} table");
        self.table_mut(class).pending_len[slot] = 0;
        Ok(())
    }

    pub fn get(&self, class: SlotClass, slot: usize) -> Option<&Bound> {
        self.table(class).v.get(slot)
    }

    pub fn pending_len(&self, class: SlotClass, slot: usize) -> Option<u16> {
        self.table(class).pending_len.get(slot).copied()
    }

    pub fn record(&self, slot: usize) -> Option<ConstRecord> {
        self.records.get(slot).copied()
    }

    /// The entry a pass key reads. `None` = slot index outside the native table.
    pub fn entry(&self, key: SlotKey) -> Option<SlotEntry> {
        let class = SlotClass::of_table(key.table);
        let t = self.table(class);
        let slot = usize::from(key.slot);
        (slot < t.len()).then(|| SlotEntry { bound: t.v[slot].clone(), pending: t.pending_len[slot], sampler: t.sampler[slot] })
    }

    /// Immutable per-draw/dispatch copy of the slots a pass reads (`snapshot(domain)`).
    pub fn snapshot(&self, keys: &[SlotKey]) -> Snapshot {
        Snapshot {
            dirty: self.dirty,
            entries: keys.iter().map(|&k| (k, self.entry(k))).collect(),
        }
    }

    pub fn mark_frame_dirty(&mut self) {
        self.dirty |= FRAME_DIRTY_BITS;
        self.frame_dirty_worker = true;
    }

    pub fn mark_worker_dirty(&mut self) {
        self.frame_dirty_worker = true;
    }

    /// The recorder consumed the dirty state (never semantics: it only lets a rewrite be skipped).
    pub fn take_dirty(&mut self) -> (u64, bool) {
        let out = (self.dirty, self.frame_dirty_worker);
        self.dirty = 0;
        self.frame_dirty_worker = false;
        out
    }

    /// Captures exactly the requested `(class, semantic id)` slots (bound value, pending-len cell,
    /// sampler cell and, for class 3, the record cell) plus the dirty bits. Only those slots are
    /// copied (`Bound` clones share their `Arc`s); the tables are not cloned. A duplicate slot is
    /// captured once. `id == 0` names slot 0 like [`Domain::publish_c3`]; ranges are checked.
    pub fn checkpoint(&self, slots: &[(SlotClass, u16)]) -> Result<DomainCheckpoint> {
        let mut saved: Vec<SlotCheckpoint> = Vec::with_capacity(slots.len());
        for &(class, id) in slots {
            let slot = Self::checked_slot(class, id)?;
            if saved.iter().any(|s| s.class == class && s.slot == slot) {
                continue;
            }
            let t = self.table(class);
            saved.push(SlotCheckpoint {
                class,
                slot,
                entry: SlotEntry { bound: t.v[slot].clone(), pending: t.pending_len[slot], sampler: t.sampler[slot] },
                record: (class == SlotClass::C3).then(|| self.records[slot]),
            });
        }
        Ok(DomainCheckpoint { slots: saved, dirty: self.dirty, frame_dirty_worker: self.frame_dirty_worker })
    }

    /// Puts every checkpointed slot, record cell and the dirty/frame bits back exactly as captured.
    /// Best effort: every slot is attempted; the first failure is returned afterwards.
    pub fn restore(&mut self, checkpoint: &DomainCheckpoint) -> Result<()> {
        let mut first: Option<anyhow::Error> = None;
        for s in &checkpoint.slots {
            if s.slot >= s.class.slots() {
                first.get_or_insert_with(|| anyhow::anyhow!("checkpoint slot {} is outside the {:?} table", s.slot, s.class));
                continue;
            }
            let t = self.table_mut(s.class);
            t.v[s.slot] = s.entry.bound.clone();
            t.pending_len[s.slot] = s.entry.pending;
            t.sampler[s.slot] = s.entry.sampler;
            if let Some(record) = s.record {
                self.records[s.slot] = record;
            }
        }
        self.dirty = checkpoint.dirty;
        self.frame_dirty_worker = checkpoint.frame_dirty_worker;
        first.map_or(Ok(()), Err)
    }

    /// Every table and record cleared (UI-domain discard).
    pub fn clear(&mut self) {
        self.c0.clear();
        self.c12.clear();
        self.c3.clear();
        self.records.iter_mut().for_each(|r| *r = ConstRecord::default());
        self.dirty = 0;
        self.frame_dirty_worker = false;
    }
}

#[derive(Clone, Debug)]
struct SlotCheckpoint {
    class: SlotClass,
    slot: usize,
    entry: SlotEntry,
    /// Class 3 only: the 64-byte record cell.
    record: Option<ConstRecord>,
}

/// Saved state of a few slots of one [`Domain`] (see [`Domain::checkpoint`]).
#[derive(Clone, Debug)]
pub struct DomainCheckpoint {
    slots: Vec<SlotCheckpoint>,
    dirty: u64,
    frame_dirty_worker: bool,
}

/// Saved state of the routed domains of a [`BindTables`] (see [`BindTables::checkpoint`]).
#[derive(Clone, Debug)]
pub struct TablesCheckpoint {
    gfx: Option<DomainCheckpoint>,
    compute: Option<DomainCheckpoint>,
}

/// An immutable copy of the slots one draw/dispatch reads.
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub dirty: u64,
    /// `None` = key outside the native table (a named refusal at resolve).
    pub entries: Vec<(SlotKey, Option<SlotEntry>)>,
}

/// Which domains an entry writes (F2 / §2.2 domain selection).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    /// Graphics path: the thread context, and the companion when it exists (`[fs:0]-0x3F0`).
    Graphics,
    /// Graphics context only (`012DE4A0`, `00090520`, `01A22D20`).
    GraphicsOnly,
    /// ACB wrapper table / ACB forms (`000E70B0`, `003EDA30`): the compute domain only.
    ComputeOnly,
}

/// Per renderer-context identity (thread/job context) state: graphics and compute domains.
#[derive(Clone)]
pub struct BindTables {
    pub gfx: Domain,
    pub compute: Option<Domain>,
}

impl BindTables {
    /// `companion` = the mode-zero compute twin exists (`RendererPostDeviceFlag == 1`).
    pub fn new(companion: bool) -> Self {
        BindTables { gfx: Domain::new(), compute: companion.then(Domain::new) }
    }

    pub fn has_companion(&self) -> bool {
        self.compute.is_some()
    }

    /// Drop CN-A recording publications when a persistent job table leaves its owner scope.
    /// The actual recording retains its own leases, including superseded values.
    pub fn clear_recording_compute_constants(&mut self) {
        if let Some(domain) = &mut self.compute {
            for slot in 0..SlotClass::C3.slots() {
                if matches!(&domain.c3.v[slot], Bound::Transient(t) if matches!(&t.slice, TransientSlice::Recording(_))) {
                    let id = (slot as u16) << 2 | u16::from(domain.records[slot].lane);
                    // `slot` was checked by construction; use the same zero-byte arm as CN-A.
                    let _ = domain.unpublish_c3(id);
                }
            }
        }
    }

    pub fn domains_mut(&mut self, route: Route) -> Result<Vec<&mut Domain>> {
        Ok(match route {
            Route::Graphics => {
                let mut out = vec![&mut self.gfx];
                if let Some(c) = self.compute.as_mut() {
                    out.push(c);
                }
                out
            }
            Route::GraphicsOnly => vec![&mut self.gfx],
            Route::ComputeOnly => match self.compute.as_mut() {
                Some(c) => vec![c],
                None => bail!("compute-domain bind without a mode-zero companion context"),
            },
        })
    }

    pub fn domain(&self, compute: bool) -> Option<&Domain> {
        if compute { self.compute.as_ref() } else { Some(&self.gfx) }
    }

    /// F1 on every routed domain. Returns whether any domain changed.
    pub fn bind(&mut self, route: Route, class: SlotClass, id: u16, bound: Bound) -> Result<bool> {
        let mut changed = false;
        for d in self.domains_mut(route)? {
            changed |= d.bind(class, id, bound.clone())?;
        }
        Ok(changed)
    }

    pub fn bind_null(&mut self, route: Route, class: SlotClass, id: u16) -> Result<bool> {
        self.bind(route, class, id, Bound::Null)
    }

    /// Captures the requested slots on every domain `route` writes. Take it before the first
    /// write of a transaction; it never touches the frame ring (published slices stay owned by
    /// whoever recorded them).
    pub fn checkpoint(&self, route: Route, slots: &[(SlotClass, u16)]) -> Result<TablesCheckpoint> {
        let gfx = match route {
            Route::Graphics | Route::GraphicsOnly => Some(self.gfx.checkpoint(slots)?),
            Route::ComputeOnly => None,
        };
        let compute = match route {
            Route::GraphicsOnly => None,
            Route::Graphics => self.compute.as_ref().map(|d| d.checkpoint(slots)).transpose()?,
            Route::ComputeOnly => match self.compute.as_ref() {
                Some(d) => Some(d.checkpoint(slots)?),
                None => bail!("compute-domain checkpoint without a mode-zero companion context"),
            },
        };
        Ok(TablesCheckpoint { gfx, compute })
    }

    /// Restores a [`TablesCheckpoint`] on every domain it captured; best effort, first error returned.
    pub fn restore(&mut self, checkpoint: &TablesCheckpoint) -> Result<()> {
        let mut first: Option<anyhow::Error> = None;
        if let Some(saved) = &checkpoint.gfx {
            if let Err(e) = self.gfx.restore(saved) {
                first.get_or_insert(e);
            }
        }
        if let Some(saved) = &checkpoint.compute {
            match self.compute.as_mut() {
                Some(d) => {
                    if let Err(e) = d.restore(saved) {
                        first.get_or_insert(e);
                    }
                }
                None => {
                    first.get_or_insert_with(|| anyhow::anyhow!("checkpointed compute domain no longer exists"));
                }
            }
        }
        first.map_or(Ok(()), Err)
    }

    /// `01202760` FlushRenderPhaseFrameConstants: `dirty |= 0x1011` and the worker bit on both domains.
    pub fn mark_frame_dirty(&mut self) {
        self.gfx.mark_frame_dirty();
        if let Some(c) = self.compute.as_mut() {
            c.mark_frame_dirty();
        }
    }

    /// `013518C0` (CN-F) / `00328B00`: the worker bit on both domains.
    pub fn mark_worker_dirty(&mut self) {
        self.gfx.mark_worker_dirty();
        if let Some(c) = self.compute.as_mut() {
            c.mark_worker_dirty();
        }
    }
}
