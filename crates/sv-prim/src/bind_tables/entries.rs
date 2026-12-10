//! S3 BN-A / BN-A2 / BN-C / BN-D / BN-E as pure operations over [`BindTables`].
//! No title hook is installed here; S5's dispatcher wires the entry points.

use std::collections::HashMap;

use anyhow::Result;

use super::table::{BindTables, Bound, Domain, Route, SlotClass};
use crate::startup_ctx_inline_buffer::InlineBuffer;

/// Engine CPU reads of title objects (wrappers, backings, the dictionary). Tests use a map.
pub trait TitleMem {
    fn u16(&self, at: usize) -> u16;
    fn u32(&self, at: usize) -> u32;
    fn u64(&self, at: usize) -> u64;
}

/// Live title memory.
pub struct LiveMem;

impl TitleMem for LiveMem {
    fn u16(&self, at: usize) -> u16 {
        // SAFETY: callers pass live engine objects of the synchronous entry.
        unsafe { (at as *const u16).read_unaligned() }
    }
    fn u32(&self, at: usize) -> u32 {
        unsafe { (at as *const u32).read_unaligned() }
    }
    fn u64(&self, at: usize) -> u64 {
        unsafe { (at as *const u64).read_unaligned() }
    }
}

/// `wrapper[+0x28]` / `backing[+0x28]`: the view record a bind publishes.
pub const OBJECT_VIEW: usize = 0x28;
/// `backing[+0x12]`: the resource registry id (`RendererResourceRegistryCapacity` test).
pub const BACKING_REGISTRY_ID: usize = 0x12;

/// `RecordResourceAccessBookkeeping` mode immediates at the bind sites (meaning [I]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessMode {
    /// 129: sampled plane read (`010D8140`, `011FE0F0`, `01A22D20`).
    SampledPlane = 129,
    /// 131: dictionary read (`012DE4A0`).
    Dictionary = 131,
}

/// Hand-off to S1 `declare()`: the whole-resource read a bind implies.
pub trait AccessDeclare {
    fn declare(&mut self, backing: usize, mode: AccessMode);
}

/// No declaration (callers without the bookkeeping branch, tests).
pub struct NoAccess;
impl AccessDeclare for NoAccess {
    fn declare(&mut self, _: usize, _: AccessMode) {}
}

// ------------------------------------------------------------------ BN-A

/// BN-A `0092A310(id, wrapper)` / `00929C60(id, record)` / `0092E220` / `0092F7E0` ...:
/// `bind(route, c0, id, wrapper ? Record(wrapper[+0x28]) : Null)`.
pub fn bind_wrapper(tables: &mut BindTables, route: Route, mem: &dyn TitleMem, id: u16, wrapper: usize) -> Result<bool> {
    let record = if wrapper == 0 { 0 } else { mem.u64(wrapper + OBJECT_VIEW) as usize };
    tables.bind(route, SlotClass::C0, id, Bound::record(record))
}

/// BN-A with the record given directly (`00929C60`).
pub fn bind_record(tables: &mut BindTables, route: Route, id: u16, record: usize) -> Result<bool> {
    tables.bind(route, SlotClass::C0, id, Bound::record(record))
}

/// `010D8140` / `011FE0F0` / `012DE5A0`: the access-bookkeeping branch (`backing[+0x12] - 1 <
/// capacity` → declare), then the bind of `backing[+0x28]`.
pub fn bind_backing(
    tables: &mut BindTables,
    route: Route,
    mem: &dyn TitleMem,
    id: u16,
    backing: usize,
    registry_capacity: u32,
    mode: AccessMode,
    access: &mut dyn AccessDeclare,
) -> Result<bool> {
    if backing != 0 && u32::from(mem.u16(backing + BACKING_REGISTRY_ID)).wrapping_sub(1) < registry_capacity {
        access.declare(backing, mode);
    }
    bind_wrapper(tables, route, mem, id, backing)
}

// ------------------------------------------------------------------ BN-A2

/// `qword_BF0E6E0` (bucket array pointer), `dword_BF0E6E8` (bucket count); entry
/// `{u32 hash; u16 id @+4; next @+8}`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TitleDictionary {
    pub buckets: usize,
    pub bucket_count: u32,
}

impl TitleDictionary {
    /// The chain walk of `012DE4A0`. 0 = miss (or an id-0 entry).
    pub fn lookup(&self, mem: &dyn TitleMem, hash: u32) -> u16 {
        if self.buckets == 0 || self.bucket_count == 0 {
            return 0;
        }
        let mut entry = mem.u64(self.buckets + 8 * (hash % self.bucket_count) as usize) as usize;
        let mut guard = 0u32;
        while entry != 0 && guard < 1 << 16 {
            if mem.u32(entry) == hash {
                return mem.u16(entry + 4);
            }
            entry = mem.u64(entry + 8) as usize;
            guard += 1;
        }
        0
    }
}

/// `hash -> id` cache, invalidated when the dictionary mode (`dword_BF0E700`) changes.
/// Misses are not cached (game core may still be filling the dictionary).
#[derive(Default)]
pub struct DictionaryCache {
    mode: u32,
    hits: HashMap<u32, u16>,
}

impl DictionaryCache {
    pub fn lookup(&mut self, mem: &dyn TitleMem, dict: TitleDictionary, mode: u32, hash: u32) -> u16 {
        if mode != self.mode {
            self.mode = mode;
            self.hits.clear();
        }
        if let Some(&id) = self.hits.get(&hash) {
            return id;
        }
        let id = dict.lookup(mem, hash);
        if id != 0 {
            self.hits.insert(hash, id);
        }
        id
    }
}

/// BN-A2 `012DE4A0(ctx, hash, backing)`: mode 2 and a non-null backing; on a dictionary hit with
/// a nonzero id, access bookkeeping then a **graphics-only** class-0 bind of `backing[+0x28]`.
/// Returns `backing` unchanged (the stock return value).
#[allow(clippy::too_many_arguments)]
pub fn bind_dictionary(
    tables: &mut BindTables,
    cache: &mut DictionaryCache,
    mem: &dyn TitleMem,
    dict: TitleDictionary,
    mode: u32,
    hash: u32,
    backing: usize,
    registry_capacity: u32,
    access: &mut dyn AccessDeclare,
) -> Result<usize> {
    if mode != 2 || backing == 0 {
        return Ok(backing);
    }
    let id = cache.lookup(mem, dict, mode, hash);
    if id == 0 {
        return Ok(backing);
    }
    bind_backing(tables, Route::GraphicsOnly, mem, id, backing, registry_capacity, AccessMode::Dictionary, access)?;
    Ok(backing)
}

// ------------------------------------------------------------------ BN-C

/// Result of a CPU buffer bind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InlineOutcome {
    Bound,
    /// `ptr == 0` with bytes: the slot binds Null.
    Null,
    /// Invalid `(fmt, stride)`: the validator path of `01364420` keeps the previous words.
    KeptPrevious(String),
    /// `semantic == 0`.
    Skipped,
}

/// BN-C `00933580(ctx, semantic, ptr, bytes, stride)` (fmt 0) / `00936560(..., fmt)` /
/// `009252B0`: the slot names the CPU array; bytes are snapshotted at resolve.
pub fn bind_inline_cpu(tables: &mut BindTables, route: Route, semantic: u16, ptr: usize, bytes: u32, stride: u32, fmt: u8) -> Result<InlineOutcome> {
    if semantic == 0 {
        return Ok(InlineOutcome::Skipped);
    }
    if ptr == 0 && bytes != 0 {
        for d in tables.domains_mut(route)? {
            d.bind_inline(semantic, Bound::Null)?;
        }
        return Ok(InlineOutcome::Null);
    }
    let buffer = match InlineBuffer::from_engine(ptr, bytes, stride, fmt) {
        Ok(b) => b,
        Err(e) => {
            let why = format!("{e:#}");
            sv_core::startup_guard_log::observe_once("bind-tables inline buffer kept previous", (u64::from(fmt) << 32) | u64::from(stride), || {
                format!("SkylineVice bind tables: CPU buffer bind semantic {semantic:#x} fmt {fmt:#x} stride {stride}: {why}; the slot keeps its previous binding (01364420 failure path); continues")
            });
            return Ok(InlineOutcome::KeptPrevious(why));
        }
    };
    for d in tables.domains_mut(route)? {
        d.bind_inline(semantic, Bound::Inline(buffer))?;
    }
    Ok(InlineOutcome::Bound)
}

// ------------------------------------------------------------------ BN-D

/// `01A22D20`: sampler index of a fill control word, `((low8 + 3*high8) % 256) % 6`.
pub const fn sf_sampler_index(control: u16) -> u8 {
    let low = (control & 0xFF) as u32;
    let high = (control >> 8) as u32;
    (((low + 3 * high) % 256) % 6) as u8
}

/// BN-D plane bind on the ordered-UI domain (graphics only): `record == 0` clears the slot.
pub fn bind_ui_plane(ui: &mut Domain, word: u16, record: usize, sampler: Option<u8>) -> Result<bool> {
    ui.bind_with_sampler(SlotClass::C0, word, Bound::record(record), sampler.unwrap_or(super::table::NO_SAMPLER))
}

// ------------------------------------------------------------------ BN-E

/// Wrapper vtables (`GetOrCreateRetailContextInterfaceWrapper 03E95CD0`).
pub const WRAPPER_TABLE_DCB: u32 = 0x0A3D_C5E8;
pub const WRAPPER_TABLE_ACB: u32 = 0x0A3D_C2C8;

/// Domain a wrapper table's bind slots write (Q3: `000B4DF0` in `0A3DC5E8` writes the DCB span
/// `ctx+0x12610` → graphics; `0A3DC2C8` slot bodies emit ACB packets → compute).
pub fn wrapper_route(table: u32) -> Option<Route> {
    match table {
        WRAPPER_TABLE_DCB => Some(Route::GraphicsOnly),
        WRAPPER_TABLE_ACB => Some(Route::ComputeOnly),
        _ => None,
    }
}

/// The semantic adapters the 34 BN-E slots collapse to (one native function per semantic).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WrapperSemantic {
    /// +0x98 `BindStorageView`.
    StorageView,
    /// +0xA0 class-3 pointer under a semantic id.
    ClassThreePointer,
    /// +0xA8 / +0xB0 class-0/3 pointer variants.
    PointerVariant,
    /// +0xB8 transient constant publish (CN-A form `000B4DF0`).
    PublishConstant,
    /// +0xC0 allocate transient tail + bind (CN-A).
    TransientBind,
    /// +0xC8 / +0xD0 / +0x140 inline raw address range (record cell `ctx+0x73C0`).
    RawRange,
    /// +0xD8 / +0x148 / +0x150 class-0 pointer.
    ClassZeroPointer,
    /// +0xE0..+0x138 typed / structured buffer views (CN-G and BN-C forms).
    TypedView,
}

impl WrapperSemantic {
    pub fn class(self) -> SlotClass {
        match self {
            WrapperSemantic::ClassThreePointer | WrapperSemantic::PublishConstant | WrapperSemantic::RawRange => SlotClass::C3,
            WrapperSemantic::StorageView
            | WrapperSemantic::PointerVariant
            | WrapperSemantic::TransientBind
            | WrapperSemantic::ClassZeroPointer
            | WrapperSemantic::TypedView => SlotClass::C0,
        }
    }
}

/// Slot offset → semantic, from the slot-role column of `ctx-interface-slots.tsv` as quoted in
/// S3 BN-E (bodies [I]). Slots +0xE8/+0xF0/+0x118/+0x120/+0x128 are the CN-G typed forms.
pub const WRAPPER_BIND_SLOTS: &[(u16, WrapperSemantic)] = &[
    (0x98, WrapperSemantic::StorageView),
    (0xA0, WrapperSemantic::ClassThreePointer),
    (0xA8, WrapperSemantic::PointerVariant),
    (0xB0, WrapperSemantic::PointerVariant),
    (0xB8, WrapperSemantic::PublishConstant),
    (0xC0, WrapperSemantic::TransientBind),
    (0xC8, WrapperSemantic::RawRange),
    (0xD0, WrapperSemantic::RawRange),
    (0xD8, WrapperSemantic::ClassZeroPointer),
    (0xE0, WrapperSemantic::TypedView),
    (0xE8, WrapperSemantic::TypedView),
    (0xF0, WrapperSemantic::TypedView),
    (0xF8, WrapperSemantic::TypedView),
    (0x100, WrapperSemantic::TypedView),
    (0x108, WrapperSemantic::TypedView),
    (0x110, WrapperSemantic::TypedView),
    (0x118, WrapperSemantic::TypedView),
    (0x120, WrapperSemantic::TypedView),
    (0x128, WrapperSemantic::TypedView),
    (0x130, WrapperSemantic::TypedView),
    (0x138, WrapperSemantic::TypedView),
    (0x140, WrapperSemantic::RawRange),
    (0x148, WrapperSemantic::ClassZeroPointer),
    (0x150, WrapperSemantic::ClassZeroPointer),
];

pub fn wrapper_semantic(slot_offset: u16) -> Option<WrapperSemantic> {
    WRAPPER_BIND_SLOTS.iter().find(|(o, _)| *o == slot_offset).map(|(_, s)| *s)
}

/// BN-E pointer adapters (+0xA0 / +0xD8 / +0x148 ...): one native bind per semantic.
pub fn wrapper_bind_pointer(tables: &mut BindTables, table: u32, slot_offset: u16, id: u16, pointer: usize) -> Result<bool> {
    let route = wrapper_route(table).ok_or_else(|| anyhow::anyhow!("{table:#x} is not a context-interface wrapper table"))?;
    let semantic = wrapper_semantic(slot_offset).ok_or_else(|| anyhow::anyhow!("wrapper slot +{slot_offset:#x} is not a bind slot"))?;
    tables.bind(route, semantic.class(), id, Bound::record(pointer))
}
