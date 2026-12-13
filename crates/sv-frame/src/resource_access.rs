//! S1 RA: the shared native resource-access declaration (spec
//! `docs/engine/native-renderer-spec/S1/spec.md` section 2) and the
//! per-subresource state tracker it feeds.
//!
//! ELF VAs in comments; PE RVA = VA + 0x10000.
//!
//! * [`decode_range`] / [`decode_access`]: the pure decode of the stock
//!   `RecordResourceAccessBookkeeping 0023F890 (ctx, a2, a3, a4, a5)` arguments,
//!   shared by every declaration site (`0023F890`, `00240C50`, `00240EF0`, the
//!   58 wrapper declare slots, `062FDC60`, `064137D0`).
//! * [`ENGINE_ACCESS_TABLE`]: the engine kind -> Vulkan class table, as data.
//!   S1 Q5 is open (the kind semantics live in the record decode of
//!   `ProcessDeferredRendererOperations 000227E0`, which has no pseudo-C), so
//!   the table holds the verified `a5` immediates and maps each to
//!   [`EngineClass::OrderOnly`]: a full execution + memory dependency that keeps
//!   the subresource layout. No read/write meaning is inferred from a kind
//!   (S1 2.2.1 "do not guess 0x83 = read"). Any other kind is
//!   [`AccessError::UnknownKind`].
//! * [`AccessOp`]: one declaration as it travels through a worker `ContextLog`
//!   (`LoggedOp::Access`) and is applied at replay time into the primary
//!   recording (S1 2.2.4: layout is a property of recording order).
//! * [`SubresourceTracker`]: per-image state over `(mip, layer)` with the
//!   aspect fixed by the image format (a depth-stencil image transitions both
//!   aspects together: no `separateDepthStencilLayouts`). Partial declarations
//!   split it, equal neighbours merge back ([`SubresourceTracker::runs`]); a
//!   transition emits one barrier per distinct run.
//! * Per-thread declare enable (stock `ctx+0x1218C`, ctor value 1).

use ash::vk;
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::{Arc, LazyLock, Mutex, Weak};

use crate::FrameGeneration;

// ------------------------------------------------------------------ records

/// `WORD2(a4) >= 0xF000` selects the whole resource (e.g. `0xFFFF_FFFF_FFFF`).
pub const WHOLE_THRESHOLD: u16 = 0xF000;
/// Typed texture record: `u16 +0x10 & 0x1F80 == 0x980`.
pub const TYPED_TEXTURE_MASK: u16 = 0x1F80;
pub const TYPED_TEXTURE_BITS: u16 = 0x980;
/// Depth/stencil-like format class over ids <= 0x37 (bits 20, 40, 55), plus ids 20 and 118.
pub const DEPTH_CLASS_MASK: u64 = 0x0080_0100_0010_0000;

/// The fields of a stock resource record `a3` the declaration reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ResourceRecord {
    /// `u16 +0x10`.
    pub flags: u16,
    /// `u16 +0x12` registry id (0 = no registry entry).
    pub id: u16,
    /// `u16 +0x3C` slice count.
    pub slices: u16,
    /// `u8 +0x3E` type (3 = single slice).
    pub kind: u8,
    /// `u8 +0x3F` engine format id.
    pub format: u8,
    /// `u8 +0x42` mip count (`& 0xF`).
    pub mips: u8,
}

impl ResourceRecord {
    /// # Safety
    /// `record` is a readable stock resource record (at least 0x43 bytes).
    pub unsafe fn read(record: usize) -> Self {
        let rd16 = |o: usize| unsafe { ((record + o) as *const u16).read_unaligned() };
        let rd8 = |o: usize| unsafe { ((record + o) as *const u8).read() };
        Self {
            flags: rd16(0x10),
            id: rd16(0x12),
            slices: rd16(0x3C),
            kind: rd8(0x3E),
            format: rd8(0x3F),
            mips: rd8(0x42),
        }
    }

    pub fn is_typed_texture(&self) -> bool {
        self.flags & TYPED_TEXTURE_MASK == TYPED_TEXTURE_BITS
    }

    pub fn total_mips(&self) -> u32 {
        u32::from(self.mips & 0xF).max(1)
    }

    pub fn total_layers(&self) -> u32 {
        if self.kind == 3 { 1 } else { u32::from(self.slices).max(1) }
    }

    /// Registry subresource stride (`u16 [+104]` stock); 1 = single subresource.
    pub fn stride(&self) -> u32 {
        if self.is_typed_texture() { self.total_mips() * self.total_layers() } else { 1 }
    }
}

pub fn depth_class(format: u8) -> bool {
    format == 20 || format == 118 || (format <= 0x37 && (DEPTH_CLASS_MASK >> format) & 1 != 0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AspectClass {
    Color,
    DepthStencil,
}

/// A rectangle over `(mip, layer)` of one resource.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SubRange {
    pub mip0: u32,
    pub mips: u32,
    pub layer0: u32,
    pub layers: u32,
    pub aspect: AspectClass,
}

impl SubRange {
    pub fn end_mip(&self) -> u32 {
        self.mip0 + self.mips
    }
    pub fn end_layer(&self) -> u32 {
        self.layer0 + self.layers
    }
}

/// Range carried by a declaration.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Range {
    Whole,
    Sub(SubRange),
}

// CPU declaration eligibility, independent of Vulkan layout and completion.
// FrameCommands owns the scope. Native jobs record into that same primary.
type Publication = dyn Send + Sync;
type ResourceKey = (usize, u64, u64); // title image, engine backing, native handle

#[derive(Default)]
struct CoveredCells {
    whole: bool,
    cells: HashSet<(u32, u32)>,
}

fn cells_in(r: SubRange) -> impl Iterator<Item = (u32, u32)> {
    (r.layer0..r.end_layer()).flat_map(move |layer| (r.mip0..r.end_mip()).map(move |mip| (layer, mip)))
}

impl CoveredCells {
    fn stamp(&mut self, range: Range) {
        match range {
            Range::Whole => {
                self.whole = true;
                self.cells.clear();
            }
            Range::Sub(r) if !self.whole => self.cells.extend(cells_in(r)),
            Range::Sub(_) => {}
        }
    }

    fn project(&self, requested: Range, sub: Option<SubRange>) -> Vec<Range> {
        if self.whole {
            return vec![requested];
        }
        let Some(r) = sub else { return Vec::new() };
        let hits: Vec<_> = cells_in(r).filter(|cell| self.cells.contains(cell)).collect();
        if hits.len() as u64 == u64::from(r.layers) * u64::from(r.mips) && !hits.is_empty() {
            return vec![requested];
        }
        hits.into_iter().map(|(layer0, mip0)| Range::Sub(SubRange {
            layer0, mip0, mips: 1, layers: 1, aspect: r.aspect,
        })).collect()
    }
}

#[derive(Default)]
struct Coverage(HashMap<ResourceKey, (Weak<Publication>, CoveredCells)>);

impl Coverage {
    fn stamp(&mut self, key: ResourceKey, lease: &Arc<Publication>, range: Range) {
        let publication = Arc::downgrade(lease);
        let entry = self.0.entry(key).or_insert_with(|| (publication.clone(), CoveredCells::default()));
        if !entry.0.ptr_eq(&publication) {
            *entry = (publication, CoveredCells::default());
        }
        entry.1.stamp(range);
    }

    fn project(&self, key: ResourceKey, lease: &Arc<Publication>, requested: Range, sub: Option<SubRange>) -> Vec<Range> {
        self.0.get(&key)
            .filter(|(publication, _)| publication.ptr_eq(&Arc::downgrade(lease)))
            .map_or_else(Vec::new, |(_, cells)| cells.project(requested, sub))
    }
}

static RECORDING_COVERAGE: LazyLock<Mutex<HashMap<FrameGeneration, Coverage>>> = LazyLock::new(Default::default);

/// The CPU eligibility scope survives a prefix submit/resume, but not a final
/// submit, abort or owner drop. The actual command recorder owns the GPU leases.
pub(crate) struct CoverageScope(FrameGeneration);

impl CoverageScope {
    pub(crate) fn begin(key: FrameGeneration) -> Self {
        RECORDING_COVERAGE.lock().unwrap_or_else(|e| e.into_inner()).insert(key, Coverage::default());
        Self(key)
    }
}

impl Drop for CoverageScope {
    fn drop(&mut self) {
        RECORDING_COVERAGE.lock().unwrap_or_else(|e| e.into_inner()).remove(&self.0);
    }
}

/// Stamp only after an operation records successfully on this generation.
pub fn stamp_declaration(frame: FrameGeneration, key: ResourceKey, lease: &Arc<Publication>, range: Range) {
    if let Some(coverage) = RECORDING_COVERAGE.lock().unwrap_or_else(|e| e.into_inner()).get_mut(&frame) {
        coverage.stamp(key, lease, range);
    }
}

/// Intersect the request with earlier declarations without adding coverage.
/// `sub` is the concrete image footprint, including for whole-image requests.
pub fn project_declaration(frame: FrameGeneration, key: ResourceKey, lease: &Arc<Publication>, requested: Range, sub: Option<SubRange>) -> Vec<Range> {
    RECORDING_COVERAGE.lock().unwrap_or_else(|e| e.into_inner()).get(&frame)
        .map_or_else(Vec::new, |coverage| coverage.project(key, lease, requested, sub))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessError {
    /// `a5` is outside the verified immediates; the kind table (Q5) does not know it.
    UnknownKind { a5: u32 },
    /// `a2` is not 0 (graphics) or 1 (compute).
    BadPipe { a2: u8 },
    /// A packed range with a zero mip or slice count.
    EmptyRange { packed: u64 },
    /// A packed range outside the record's mips/slices.
    OutOfRange { packed: u64, mips: u32, layers: u32 },
}

impl fmt::Display for AccessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownKind { a5 } => write!(
                f,
                "resource access kind {a5:#x} is not one of the verified declarations (S1 Q5 kind table)"
            ),
            Self::BadPipe { a2 } => write!(f, "resource access pipe {a2} is neither graphics (0) nor compute (1)"),
            Self::EmptyRange { packed } => write!(f, "packed subresource range {packed:#x} has a zero count"),
            Self::OutOfRange { packed, mips, layers } => {
                write!(f, "packed subresource range {packed:#x} exceeds the record ({mips} mips, {layers} slices)")
            }
        }
    }
}

impl std::error::Error for AccessError {}

/// Stock `a4`: low dword bits 0-3 first mip, 5-15 first slice, 16-19 mip
/// count, 21-31 slice count; high dword bits 12-15 total mips, 0-11 total
/// slices. `WORD2(a4) >= 0xF000` or a single-subresource record = whole.
pub fn decode_range(packed: u64, record: &ResourceRecord) -> Result<SubRange, AccessError> {
    let mips = record.total_mips();
    let layers = record.total_layers();
    let aspect = if depth_class(record.format) { AspectClass::DepthStencil } else { AspectClass::Color };
    let whole = SubRange { mip0: 0, mips, layer0: 0, layers, aspect };
    if record.stride() == 1 || (packed >> 32) as u16 >= WHOLE_THRESHOLD {
        return Ok(whole);
    }
    let lo = packed as u32;
    let range = SubRange {
        mip0: lo & 0xF,
        layer0: (lo >> 5) & 0x7FF,
        mips: (lo >> 16) & 0xF,
        layers: lo >> 21,
        aspect,
    };
    if range.mips == 0 || range.layers == 0 {
        return Err(AccessError::EmptyRange { packed });
    }
    if range.end_mip() > mips || range.end_layer() > layers {
        return Err(AccessError::OutOfRange { packed, mips, layers });
    }
    Ok(range)
}

/// High-dword totals of a packed range: (total mips, total slices).
pub fn packed_totals(packed: u64) -> (u32, u32) {
    let hi = (packed >> 32) as u32;
    ((hi >> 12) & 0xF, hi & 0xFFF)
}

// ------------------------------------------------------------------- access

/// Stock `a2`: the declaring pipe (0 = graphics, 571 sites; 1 = compute, 168 sites).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pipe {
    Graphics,
    Compute,
}

/// `RetailResourceAccessActionFlags 09E80880`: dwords 0..0x1F read as identity in the ELF (Q5).
pub const ACTION_FLAGS: [u32; 32] = {
    let mut t = [0u32; 32];
    let mut i = 0;
    while i < 32 {
        t[i] = i as u32;
        i += 1;
    }
    t
};

/// The original 12 game-side immediates (S1 2.1), then the two graphics
/// declarations from PrepareSelectedRenderTargets (01989694 and 01989A08).
/// These order the prior accesses. The attachment owner supplies the exact
/// layout, stage and write access when it records the color or depth clear.
pub const OBSERVED_ACCESS: [u16; 14] = [0x83, 0x85, 0x81, 0x99, 0x98, 0x87, 0x8E, 0x86, 0x8F, 0x89, 0x88, 0x9C, 0x9D, 0x9E];

/// Vulkan class of an engine kind. Only what S1 proves is here: a legal kind
/// orders against every earlier use without changing the layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EngineClass {
    OrderOnly,
}

/// Kind -> class, as data (S1 2.2.1). Q5 replaces rows with exact classes.
pub static ENGINE_ACCESS_TABLE: [(u16, EngineClass); OBSERVED_ACCESS.len()] = [
    (0x83, EngineClass::OrderOnly),
    (0x85, EngineClass::OrderOnly),
    (0x81, EngineClass::OrderOnly),
    (0x99, EngineClass::OrderOnly),
    (0x98, EngineClass::OrderOnly),
    (0x87, EngineClass::OrderOnly),
    (0x8E, EngineClass::OrderOnly),
    (0x86, EngineClass::OrderOnly),
    (0x8F, EngineClass::OrderOnly),
    (0x89, EngineClass::OrderOnly),
    (0x88, EngineClass::OrderOnly),
    (0x9C, EngineClass::OrderOnly),
    (0x9D, EngineClass::OrderOnly),
    (0x9E, EngineClass::OrderOnly),
];

/// `{3,4} -> 1, 12 -> 8, 13 -> 9` (bitmask 0x3018), else unchanged.
pub fn normalise_kind(kind: u8) -> u8 {
    match kind & 0x1F {
        3 | 4 => 1,
        12 => 8,
        13 => 9,
        k => k,
    }
}

/// Modifier bits OR'd into the action flags.
pub fn access_modifier(a5: u32) -> u32 {
    if a5 & 0x80 != 0 {
        if a5 & 0x20 != 0 { 0x2000_0000 } else { 0x1000_0000 }
    } else if a5 & 0x40 != 0 {
        0x3000_0000
    } else {
        0
    }
}

/// A decoded engine declaration (`a5`, `a2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EngineAccess {
    /// Stock `a5` (low 16 bits).
    pub raw: u16,
    /// Normalised kind.
    pub kind: u8,
    /// `ACTION_FLAGS[kind] | modifier`.
    pub flags: u32,
    pub pipe: Pipe,
    /// The 9-bit per-subresource entry `(a5 & 0xFFE0) | kind | (a2 << 8)`.
    pub entry: u16,
}

/// Field decode only (no table lookup).
pub fn decode_access_fields(a5: u32, a2: u8) -> Result<EngineAccess, AccessError> {
    let pipe = match a2 {
        0 => Pipe::Graphics,
        1 => Pipe::Compute,
        _ => return Err(AccessError::BadPipe { a2 }),
    };
    let kind = normalise_kind(a5 as u8);
    Ok(EngineAccess {
        raw: a5 as u16,
        kind,
        flags: ACTION_FLAGS[kind as usize] | access_modifier(a5),
        pipe,
        entry: ((a5 & 0xFFE0) as u16) | u16::from(kind) | (u16::from(a2) << 8),
    })
}

/// Decode and classify. Unknown kinds are a named error (log-once stop at the caller).
pub fn decode_access(a5: u32, a2: u8) -> Result<(EngineAccess, EngineClass), AccessError> {
    let access = decode_access_fields(a5, a2)?;
    let class = engine_class(a5)?;
    Ok((access, class))
}

pub fn engine_class(a5: u32) -> Result<EngineClass, AccessError> {
    if a5 > 0xFFFF {
        return Err(AccessError::UnknownKind { a5 });
    }
    ENGINE_ACCESS_TABLE
        .iter()
        .find(|(raw, _)| u32::from(*raw) == a5)
        .map(|(_, class)| *class)
        .ok_or(AccessError::UnknownKind { a5 })
}

/// Projection at 00240C50 has its own admission, not the declaration table.
pub fn decode_projection(raw: u16, pipe: u8) -> Result<EngineAccess, AccessError> {
    match raw {
        0x21 | 0x25 | 0x9C => decode_access_fields(u32::from(raw), pipe),
        a5 => Err(AccessError::UnknownKind { a5: u32::from(a5) }),
    }
}

/// The 001FDB60 visitor's own code/flag encoding and pipe split.
pub fn decode_projection_visitor(code: u16, flag: u8) -> Result<EngineAccess, AccessError> {
    let raw = code | if flag == 0 { 0x80 } else if flag & 1 != 0 { 0xA0 }
        else if flag & 2 != 0 { 0x20 } else { 0x40 };
    match (code, flag) {
        (1 | 5 | 0x85, 0) | (0x25, 2) | (0x45, 4) =>
            decode_access_fields(u32::from(raw), u8::from(code & 31 == 5)),
        _ => Err(AccessError::UnknownKind { a5: u32::from(raw) }),
    }
}

/// 00220730 does not apply the generic dispatcher's low-kind remap.
pub fn decode_declaration_visitor(code: u16, flag: u8) -> EngineAccess {
    let kind = (code & 31) as u8;
    let v7 = code | (u16::from(flag & 1) << 5);
    let flags = ACTION_FLAGS[kind as usize] | if v7 & 0x20 != 0 { 0x2000_0000 } else { 0x1000_0000 };
    let staged = (v7 | 0x80) as u8;
    EngineAccess { raw: u16::from(staged), kind, flags, pipe: Pipe::Compute, entry: u16::from(staged) }
}

/// Vulkan state of a subresource or buffer after an access.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AccessState {
    pub layout: vk::ImageLayout,
    pub stage: vk::PipelineStageFlags2,
    pub access: vk::AccessFlags2,
}

pub const WRITE_ACCESS: vk::AccessFlags2 = vk::AccessFlags2::from_raw(
    vk::AccessFlags2::SHADER_STORAGE_WRITE.as_raw()
        | vk::AccessFlags2::SHADER_WRITE.as_raw()
        | vk::AccessFlags2::TRANSFER_WRITE.as_raw()
        | vk::AccessFlags2::COLOR_ATTACHMENT_WRITE.as_raw()
        | vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE.as_raw()
        | vk::AccessFlags2::HOST_WRITE.as_raw()
        | vk::AccessFlags2::MEMORY_WRITE.as_raw(),
);

impl AccessState {
    pub fn is_write(&self) -> bool {
        self.access.intersects(WRITE_ACCESS)
    }

    /// Full dependency that keeps `layout` (an [`EngineClass::OrderOnly`] declaration).
    pub fn order_only(layout: vk::ImageLayout) -> Self {
        Self {
            layout,
            stage: vk::PipelineStageFlags2::ALL_COMMANDS,
            access: vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE,
        }
    }
}

/// What a native bind/draw/dispatch/copy/clear owner knows it does with a resource.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NativeAccess {
    Sampled,
    ComputeSampled,
    Storage,
    ComputeStorageWrite,
    ComputeStorageReadWrite,
    TransferSrc,
    TransferDst,
    ClearDst,
    ColorAttachment,
    DepthAttachment,
    // Buffer uses (layout is ignored for buffers).
    VertexInput,
    IndexInput,
    IndirectArgs,
    ShaderRead,
    /// Buffer read by a mesh-stage graphics draw (meshlet records, vertex streams, constants):
    /// `VK_EXT_mesh_shader` stage plus the fragment stage.
    MeshShaderRead,
    ComputeShaderRead,
    ComputeShaderWrite,
}

impl NativeAccess {
    pub fn state(self) -> AccessState {
        use vk::{AccessFlags2 as A, ImageLayout as L, PipelineStageFlags2 as S};
        let graphics = S::VERTEX_SHADER | S::FRAGMENT_SHADER;
        let (layout, stage, access) = match self {
            Self::Sampled => (L::SHADER_READ_ONLY_OPTIMAL, graphics, A::SHADER_SAMPLED_READ),
            Self::ComputeSampled => (L::SHADER_READ_ONLY_OPTIMAL, S::COMPUTE_SHADER, A::SHADER_SAMPLED_READ),
            Self::Storage => (L::GENERAL, graphics, A::SHADER_STORAGE_READ | A::SHADER_STORAGE_WRITE),
            Self::ComputeStorageWrite => (L::GENERAL, S::COMPUTE_SHADER, A::SHADER_STORAGE_WRITE),
            Self::ComputeStorageReadWrite => {
                (L::GENERAL, S::COMPUTE_SHADER, A::SHADER_STORAGE_READ | A::SHADER_STORAGE_WRITE)
            }
            Self::TransferSrc => (L::TRANSFER_SRC_OPTIMAL, S::COPY, A::TRANSFER_READ),
            Self::TransferDst => (L::TRANSFER_DST_OPTIMAL, S::COPY, A::TRANSFER_WRITE),
            Self::ClearDst => (L::TRANSFER_DST_OPTIMAL, S::CLEAR, A::TRANSFER_WRITE),
            Self::ColorAttachment => (
                L::COLOR_ATTACHMENT_OPTIMAL,
                S::COLOR_ATTACHMENT_OUTPUT,
                A::COLOR_ATTACHMENT_READ | A::COLOR_ATTACHMENT_WRITE,
            ),
            Self::DepthAttachment => (
                L::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
                S::EARLY_FRAGMENT_TESTS | S::LATE_FRAGMENT_TESTS,
                A::DEPTH_STENCIL_ATTACHMENT_READ | A::DEPTH_STENCIL_ATTACHMENT_WRITE,
            ),
            Self::VertexInput => (L::UNDEFINED, S::VERTEX_ATTRIBUTE_INPUT, A::VERTEX_ATTRIBUTE_READ),
            Self::IndexInput => (L::UNDEFINED, S::INDEX_INPUT, A::INDEX_READ),
            Self::IndirectArgs => (L::UNDEFINED, S::DRAW_INDIRECT, A::INDIRECT_COMMAND_READ),
            Self::ShaderRead => (L::UNDEFINED, graphics, A::SHADER_STORAGE_READ | A::UNIFORM_READ),
            Self::MeshShaderRead => {
                (L::UNDEFINED, S::MESH_SHADER_EXT | S::FRAGMENT_SHADER, A::SHADER_STORAGE_READ | A::UNIFORM_READ)
            }
            Self::ComputeShaderRead => (L::UNDEFINED, S::COMPUTE_SHADER, A::SHADER_STORAGE_READ | A::UNIFORM_READ),
            Self::ComputeShaderWrite => {
                (L::UNDEFINED, S::COMPUTE_SHADER, A::SHADER_STORAGE_READ | A::SHADER_STORAGE_WRITE)
            }
        };
        AccessState { layout, stage, access }
    }

    pub fn is_read(self) -> bool {
        !self.state().is_write()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Access {
    /// Bind-derived: the native owner knows the exact use.
    Native(NativeAccess),
    /// Title CPU declaration (`0023F890` arguments), lowered through [`ENGINE_ACCESS_TABLE`].
    Engine(EngineAccess),
}

/// One declaration as logged by a worker and replayed into the primary recording.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AccessOp {
    /// Logical completion lane (gfx 0, compute 8..12). Single native queue:
    /// recording order suffices; a second queue turns a lane crossing into a
    /// timeline wait on the producing lane's stamp (S1 2.2.4).
    pub lane: u8,
    /// Engine object address (the lifetime key).
    pub key: u64,
    pub range: Range,
    pub access: Access,
}

// ------------------------------------------------------------- enable flag

thread_local! {
    static DECLARE_ENABLED: Cell<bool> = const { Cell::new(true) };
}

/// Per-thread `ctx+0x1218C` (stock prologue `if (*(u8*)(ctx+74124) != 1) return`).
pub fn declare_enabled() -> bool {
    DECLARE_ENABLED.with(Cell::get)
}

/// Set by the native pass equivalent of `MainViewRenderPhase_ExecuteJob`; returns the previous value.
pub fn set_declare_enabled(on: bool) -> bool {
    DECLARE_ENABLED.with(|c| c.replace(on))
}

/// Restores the previous enable value on drop.
pub struct DeclareScope(bool);

impl DeclareScope {
    pub fn new(on: bool) -> Self {
        Self(set_declare_enabled(on))
    }
}

impl Drop for DeclareScope {
    fn drop(&mut self) {
        set_declare_enabled(self.0);
    }
}

// ----------------------------------------------------------------- tracker

/// A rectangle over `(mip, layer)` with one value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect<T> {
    pub mip0: u32,
    pub mips: u32,
    pub layer0: u32,
    pub layers: u32,
    pub value: T,
}

/// Greedy merge of a dense `mips x layers` grid into rectangles: equal
/// neighbours along layers, then identical segments across consecutive mips.
pub fn merge_rects<T: Copy + PartialEq>(cells: &[T], mips: u32, layers: u32) -> Vec<Rect<T>> {
    debug_assert_eq!(cells.len(), (mips * layers) as usize);
    let mut out: Vec<Rect<T>> = Vec::new();
    let mut open: Vec<usize> = Vec::new(); // indices in `out` that end at the previous mip
    for mip in 0..mips {
        let row = &cells[(mip * layers) as usize..((mip + 1) * layers) as usize];
        let mut segments: Vec<(u32, u32, T)> = Vec::new();
        for (layer, value) in row.iter().enumerate() {
            match segments.last_mut() {
                Some((_, count, v)) if *v == *value => *count += 1,
                _ => segments.push((layer as u32, 1, *value)),
            }
        }
        let mut next_open = Vec::with_capacity(segments.len());
        for (layer0, layers_n, value) in segments {
            let extend = open.iter().copied().find(|&i| {
                let r = &out[i];
                r.layer0 == layer0 && r.layers == layers_n && r.value == value && r.mip0 + r.mips == mip
            });
            match extend {
                Some(i) => {
                    out[i].mips += 1;
                    next_open.push(i);
                }
                None => {
                    out.push(Rect { mip0: mip, mips: 1, layer0, layers: layers_n, value });
                    next_open.push(out.len() - 1);
                }
            }
        }
        open = next_open;
    }
    out
}

/// What a declaration requires of each subresource in its range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Want {
    State(AccessState),
    /// [`EngineClass::OrderOnly`]: order after every earlier use, keep the layout.
    OrderOnly,
}

/// One planned `VkImageMemoryBarrier2` (range `None` = whole image, REMAINING counts).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlannedBarrier {
    pub range: Option<(u32, u32, u32, u32)>,
    pub old_layout: vk::ImageLayout,
    pub src_stage: vk::PipelineStageFlags2,
    pub src_access: vk::AccessFlags2,
    pub new_layout: vk::ImageLayout,
    pub dst_stage: vk::PipelineStageFlags2,
    pub dst_access: vk::AccessFlags2,
}

impl PlannedBarrier {
    pub fn image_barrier(&self, image: vk::Image, aspect: vk::ImageAspectFlags) -> vk::ImageMemoryBarrier2<'static> {
        let (base_mip_level, level_count, base_array_layer, layer_count) =
            self.range.unwrap_or((0, vk::REMAINING_MIP_LEVELS, 0, vk::REMAINING_ARRAY_LAYERS));
        vk::ImageMemoryBarrier2::default()
            .src_stage_mask(self.src_stage)
            .src_access_mask(self.src_access)
            .dst_stage_mask(self.dst_stage)
            .dst_access_mask(self.dst_access)
            .old_layout(self.old_layout)
            .new_layout(self.new_layout)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(image)
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask: aspect,
                base_mip_level,
                level_count,
                base_array_layer,
                layer_count,
            })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackerError {
    DimsChanged { had: (u32, u32), got: (u32, u32) },
    EmptyDims,
    /// A partial range on an image whose mip/layer counts are unknown.
    UnknownDims,
    OutOfRange { range: (u32, u32, u32, u32), dims: (u32, u32) },
}

impl fmt::Display for TrackerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DimsChanged { had, got } => write!(f, "tracked image dimensions changed from {had:?} to {got:?}"),
            Self::EmptyDims => f.write_str("tracked image has zero mips or layers"),
            Self::UnknownDims => f.write_str("partial subresource range on an image with unknown mip/layer counts"),
            Self::OutOfRange { range, dims } => write!(f, "subresource range {range:?} exceeds image dims {dims:?}"),
        }
    }
}

impl std::error::Error for TrackerError {}

/// Per-image subresource state. Until the mip/layer counts are known
/// ([`Self::set_dims`]) the image is one whole cell (whole-image owners).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubresourceTracker {
    dims: Option<(u32, u32)>,
    cells: Vec<Option<AccessState>>,
}

impl Default for SubresourceTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl SubresourceTracker {
    pub fn new() -> Self {
        Self { dims: None, cells: vec![None] }
    }

    pub fn whole(state: AccessState) -> Self {
        Self { dims: None, cells: vec![Some(state)] }
    }

    pub fn dims(&self) -> Option<(u32, u32)> {
        self.dims
    }

    /// Fix the mip/layer counts. A whole-cell tracker expands its state to every subresource.
    pub fn set_dims(&mut self, mips: u32, layers: u32) -> Result<(), TrackerError> {
        if mips == 0 || layers == 0 {
            return Err(TrackerError::EmptyDims);
        }
        match self.dims {
            Some(had) if had == (mips, layers) => Ok(()),
            Some(had) => Err(TrackerError::DimsChanged { had, got: (mips, layers) }),
            None => {
                let value = self.cells[0];
                self.cells = vec![value; (mips * layers) as usize];
                self.dims = Some((mips, layers));
                Ok(())
            }
        }
    }

    /// Any subresource has a tracked state.
    pub fn is_tracked(&self) -> bool {
        self.cells.iter().any(Option::is_some)
    }

    /// The state when every subresource agrees.
    pub fn uniform(&self) -> Option<AccessState> {
        let first = self.cells[0]?;
        self.cells.iter().all(|c| *c == Some(first)).then_some(first)
    }

    /// Layout of the first subresource (diagnostics of mixed images).
    pub fn first_layout(&self) -> Option<vk::ImageLayout> {
        self.cells.iter().flatten().next().map(|s| s.layout)
    }

    /// Distinct runs (merged rectangles); a single entry for a uniform image.
    pub fn runs(&self) -> Vec<Rect<Option<AccessState>>> {
        let (mips, layers) = self.dims.unwrap_or((1, 1));
        merge_rects(&self.cells, mips, layers)
    }

    pub fn set_all(&mut self, state: Option<AccessState>) {
        self.cells.iter_mut().for_each(|c| *c = state);
    }

    fn cells_of(&self, range: Option<SubRange>) -> Result<Vec<usize>, TrackerError> {
        let Some(r) = range else {
            return Ok((0..self.cells.len()).collect());
        };
        let Some((mips, layers)) = self.dims else {
            return Err(TrackerError::UnknownDims);
        };
        if r.mips == 0 || r.layers == 0 || r.end_mip() > mips || r.end_layer() > layers {
            return Err(TrackerError::OutOfRange { range: (r.mip0, r.mips, r.layer0, r.layers), dims: (mips, layers) });
        }
        let mut out = Vec::with_capacity((r.mips * r.layers) as usize);
        for mip in r.mip0..r.end_mip() {
            for layer in r.layer0..r.end_layer() {
                out.push((mip * layers + layer) as usize);
            }
        }
        Ok(out)
    }

    /// Plan the barriers for `want` over `range` (None = whole image) and
    /// commit the new state. `discard`: the old contents are not needed
    /// (`UNDEFINED` old layout, ordered after all earlier commands).
    ///
    /// Rules (S1 2.2.3): read-after-read in the same layout emits nothing and
    /// accumulates the reader stages (so a later write waits for every reader);
    /// any write or layout change emits one barrier per distinct run, its old
    /// layout taken from the run; an untracked subresource transitions from
    /// `UNDEFINED`. An [`Want::OrderOnly`] declaration on an untracked
    /// subresource emits nothing (the first binder owns its first use).
    pub fn plan(&mut self, range: Option<SubRange>, want: Want, discard: bool) -> Result<Vec<PlannedBarrier>, TrackerError> {
        let indices = self.cells_of(range)?;
        // Per cell: Some(barrier key) when a barrier is needed.
        let mut barrier_grid: Vec<Option<PlannedBarrier>> = vec![None; self.cells.len()];
        for &i in &indices {
            let current = self.cells[i];
            let (barrier, next) = match (want, current) {
                (Want::OrderOnly, None) => (None, None),
                (Want::OrderOnly, Some(c)) => {
                    let to = AccessState::order_only(c.layout);
                    (Some(edge(Some(c), to, false)), Some(to))
                }
                (Want::State(to), _) if discard => (Some(edge(None, to, true)), Some(to)),
                (Want::State(to), None) => (Some(edge(None, to, false)), Some(to)),
                (Want::State(to), Some(c)) => {
                    if c.layout == to.layout && !c.is_write() && !to.is_write() {
                        let merged = AccessState { layout: c.layout, stage: c.stage | to.stage, access: c.access | to.access };
                        (None, Some(merged))
                    } else {
                        (Some(edge(Some(c), to, false)), Some(to))
                    }
                }
            };
            barrier_grid[i] = barrier;
            self.cells[i] = next;
        }
        let (mips, layers) = self.dims.unwrap_or((1, 1));
        let full = self.dims.is_none();
        Ok(merge_rects(&barrier_grid, mips, layers)
            .into_iter()
            .filter_map(|r| {
                let mut b = r.value?;
                let covers_all = r.mips == mips && r.layers == layers;
                b.range = if full || covers_all { None } else { Some((r.mip0, r.mips, r.layer0, r.layers)) };
                Some(b)
            })
            .collect())
    }
}

fn edge(from: Option<AccessState>, to: AccessState, discard: bool) -> PlannedBarrier {
    let (old_layout, src_stage, src_access) = match from {
        _ if discard => (vk::ImageLayout::UNDEFINED, vk::PipelineStageFlags2::ALL_COMMANDS, vk::AccessFlags2::NONE),
        Some(c) => (c.layout, c.stage, c.access),
        None => (vk::ImageLayout::UNDEFINED, vk::PipelineStageFlags2::TOP_OF_PIPE, vk::AccessFlags2::NONE),
    };
    PlannedBarrier {
        range: None,
        old_layout,
        src_stage,
        src_access,
        new_layout: to.layout,
        dst_stage: to.stage,
        dst_access: to.access,
    }
}

/// Buffer hazard tracking: one global memory barrier class per transition
/// (S1 2.2.2: no per-buffer ranges; only the order matters).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BufferTracker {
    last: Option<AccessState>,
}

/// One planned global `VkMemoryBarrier2`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlannedMemoryBarrier {
    pub src_stage: vk::PipelineStageFlags2,
    pub src_access: vk::AccessFlags2,
    pub dst_stage: vk::PipelineStageFlags2,
    pub dst_access: vk::AccessFlags2,
}

impl PlannedMemoryBarrier {
    pub fn memory_barrier(&self) -> vk::MemoryBarrier2<'static> {
        vk::MemoryBarrier2::default()
            .src_stage_mask(self.src_stage)
            .src_access_mask(self.src_access)
            .dst_stage_mask(self.dst_stage)
            .dst_access_mask(self.dst_access)
    }
}

impl BufferTracker {
    pub fn last(&self) -> Option<AccessState> {
        self.last
    }

    /// RAW/WAR/WAW emit one barrier; read-after-read accumulates the readers.
    pub fn plan(&mut self, want: Want) -> Option<PlannedMemoryBarrier> {
        let to = match want {
            Want::State(s) => AccessState { layout: vk::ImageLayout::UNDEFINED, ..s },
            Want::OrderOnly => AccessState::order_only(vk::ImageLayout::UNDEFINED),
        };
        let Some(c) = self.last else {
            self.last = Some(to);
            return None;
        };
        if !c.is_write() && !to.is_write() {
            self.last = Some(AccessState { stage: c.stage | to.stage, access: c.access | to.access, ..c });
            return None;
        }
        self.last = Some(to);
        Some(PlannedMemoryBarrier { src_stage: c.stage, src_access: c.access, dst_stage: to.stage, dst_access: to.access })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cells(mip0: u32, mips: u32, layer0: u32, layers: u32) -> SubRange {
        SubRange { mip0, mips, layer0, layers, aspect: AspectClass::Color }
    }

    #[test]
    fn declaration_coverage_projection_does_not_stamp_or_expand() {
        let mut coverage = Coverage::default();
        let lease: Arc<Publication> = Arc::new(1);
        let key = (1, 2, 3);
        let full = cells(0, 3, 0, 2);
        let a = Range::Sub(cells(2, 1, 0, 1));
        let b = Range::Sub(cells(0, 1, 1, 1));
        assert!(coverage.project(key, &lease, Range::Whole, Some(full)).is_empty());
        coverage.stamp(key, &lease, b);
        coverage.stamp(key, &lease, a);
        assert_eq!(coverage.project(key, &lease, Range::Whole, Some(full)), vec![a, b]);
        assert_eq!(coverage.project(key, &lease, Range::Whole, Some(full)), vec![a, b]);
        assert_eq!(coverage.project(key, &lease, b, Some(cells(0, 1, 1, 1))), vec![b]);
        let replacement: Arc<Publication> = Arc::new(2);
        assert!(coverage.project(key, &replacement, Range::Whole, Some(full)).is_empty());
        coverage.stamp(key, &replacement, a);
        assert_eq!(coverage.project(key, &replacement, Range::Whole, Some(full)), vec![a]);
        coverage.stamp(key, &replacement, Range::Whole);
        assert_eq!(coverage.project(key, &replacement, Range::Whole, Some(full)), vec![Range::Whole]);
        assert_eq!(coverage.project(key, &replacement, a, Some(cells(2, 1, 0, 1))), vec![a]);
        assert_eq!(Arc::strong_count(&replacement), 1); // only the recorder, not coverage, retains owners
    }

    #[test]
    fn declaration_coverage_projection_and_visitor_decoders_are_separate() {
        for (raw, kind) in [(0x21, 1), (0x25, 5), (0x9C, 28)] {
            let op = decode_projection(raw, 1).unwrap();
            assert_eq!((op.raw, op.kind, op.pipe), (raw, kind, Pipe::Compute));
        }
        assert!(decode_access(0x25, 1).is_err());
        assert!(decode_projection(0x85, 1).is_err());
        for (code, flag, raw, pipe) in [(0x85, 0, 0x85, Pipe::Compute), (0x25, 2, 0x25, Pipe::Compute),
                                        (0x45, 4, 0x45, Pipe::Compute), (1, 0, 0x81, Pipe::Graphics)] {
            let op = decode_projection_visitor(code, flag).unwrap();
            assert_eq!((op.raw, op.pipe), (raw, pipe));
        }
        assert!(decode_projection_visitor(0xFFFF, 0).is_err());
        for (flag, raw, flags) in [(0, 0x85, 0x1000_0005), (1, 0xA5, 0x2000_0005), (2, 0x85, 0x1000_0005)] {
            let op = decode_declaration_visitor(5, flag);
            assert_eq!((op.raw, op.entry, op.flags, op.pipe), (raw, raw, flags, Pipe::Compute));
        }
    }

    fn texture(mips: u8, slices: u16, format: u8) -> ResourceRecord {
        ResourceRecord { flags: 0x980, id: 7, slices, kind: 1, format, mips }
    }

    fn packed(mip0: u32, layer0: u32, mips: u32, layers: u32, total_mips: u32, total_slices: u32) -> u64 {
        let lo = mip0 | (layer0 << 5) | (mips << 16) | (layers << 21);
        let hi = (total_mips << 12) | total_slices;
        u64::from(lo) | (u64::from(hi) << 32)
    }

    #[test]
    fn decode_range_whole_sentinel_rect_and_stride_one() {
        let rec = texture(4, 6, 0x1c);
        let whole = SubRange { mip0: 0, mips: 4, layer0: 0, layers: 6, aspect: AspectClass::Color };
        assert_eq!(decode_range(0xFFFF_FFFF_FFFF, &rec), Ok(whole));
        assert_eq!(decode_range(0xF000_0000_0000, &rec), Ok(whole));
        // Every bit field.
        let r = decode_range(packed(1, 2, 2, 3, 4, 6), &rec).unwrap();
        assert_eq!((r.mip0, r.mips, r.layer0, r.layers), (1, 2, 2, 3));
        let r = decode_range(packed(3, 5, 1, 1, 4, 6), &rec).unwrap();
        assert_eq!((r.mip0, r.mips, r.layer0, r.layers), (3, 1, 5, 1));
        assert_eq!(packed_totals(packed(0, 0, 1, 1, 4, 6)), (4, 6));
        // Wide slice fields (11 bits).
        let wide = texture(1, 2000, 0x1c);
        let r = decode_range(packed(0, 1500, 1, 400, 1, 2000), &wide).unwrap();
        assert_eq!((r.layer0, r.layers), (1500, 400));
        // Stride 1 (single subresource, buffers) ignores a4.
        let single = texture(1, 1, 0x1c);
        assert_eq!(decode_range(packed(3, 9, 0, 0, 1, 1), &single).unwrap().mips, 1);
        let buffer = ResourceRecord { flags: 0x4000, ..texture(4, 6, 0x1c) };
        assert_eq!(buffer.stride(), 1);
        assert_eq!(decode_range(packed(1, 1, 1, 1, 4, 6), &buffer).unwrap().layers, 6);
        // Type 3 is single-slice.
        let volume = ResourceRecord { kind: 3, ..texture(2, 64, 0x1c) };
        assert_eq!(volume.total_layers(), 1);
        // Errors.
        assert_eq!(decode_range(packed(0, 0, 0, 1, 4, 6), &rec), Err(AccessError::EmptyRange { packed: packed(0, 0, 0, 1, 4, 6) }));
        assert!(matches!(decode_range(packed(3, 0, 2, 1, 4, 6), &rec), Err(AccessError::OutOfRange { .. })));
        assert!(matches!(decode_range(packed(0, 5, 1, 2, 4, 6), &rec), Err(AccessError::OutOfRange { .. })));
    }

    #[test]
    fn depth_class_aspect() {
        for f in [20u8, 40, 55, 118] {
            assert!(depth_class(f), "{f}");
            assert_eq!(decode_range(u64::MAX, &texture(1, 1, f)).unwrap().aspect, AspectClass::DepthStencil);
        }
        // 55 (0x37) is depth: bit 55 of the 0023F890 mask 0x80010000100000 (bits 20, 40, 55).
        for f in [0u8, 19, 21, 0x1c, 0x38, 117] {
            assert!(!depth_class(f), "{f}");
        }
    }

    #[test]
    fn decode_access_observed_normalisation_and_modifiers() {
        for a5 in OBSERVED_ACCESS {
            let (access, class) = decode_access(u32::from(a5), 0).unwrap();
            assert_eq!(class, EngineClass::OrderOnly);
            assert_eq!(access.raw, a5);
            // Bit 0x80 alone (0x20 clear in every row): modifier 0x10000000.
            assert_eq!(access.flags & 0xF000_0000, 0x1000_0000, "{a5:#x}");
            assert_eq!(access.flags & 0x1F, u32::from(access.kind));
        }
        for raw in [0x9d, 0x9e] {
            let (access, _) = decode_access(raw, 0).unwrap();
            assert_eq!(access.pipe, Pipe::Graphics);
            assert_eq!(access.entry, raw as u16);
            assert_eq!(access.flags, 0x1000_0000 | (raw & 31));
        }
        // 0x83: kind 3 -> 1; 0x85 stays 5; 0x8E 14; 0x99 25.
        assert_eq!(decode_access(0x83, 0).unwrap().0.kind, 1);
        assert_eq!(decode_access(0x85, 1).unwrap().0.kind, 5);
        assert_eq!(decode_access(0x8E, 0).unwrap().0.kind, 0xE);
        assert_eq!(decode_access(0x99, 0).unwrap().0.kind, 0x19);
        for (k, n) in [(3u8, 1u8), (4, 1), (12, 8), (13, 9), (1, 1), (5, 5), (8, 8), (9, 9), (0x1C, 0x1C)] {
            assert_eq!(normalise_kind(k), n);
        }
        // Modifiers.
        assert_eq!(access_modifier(0xA0), 0x2000_0000);
        assert_eq!(access_modifier(0x80), 0x1000_0000);
        assert_eq!(access_modifier(0x40), 0x3000_0000);
        assert_eq!(access_modifier(0x60), 0x3000_0000);
        assert_eq!(access_modifier(0x20), 0);
        assert_eq!(decode_access_fields(0xA4, 0).unwrap().flags, 0x2000_0001);
        assert_eq!(decode_access_fields(0x4C, 1).unwrap().flags, 0x3000_0008);
        // 9-bit entry carries the pipe in bit 8.
        assert_eq!(decode_access(0x83, 1).unwrap().0.entry, 0x80 | 1 | 0x100);
        assert_eq!(decode_access(0x83, 1).unwrap().0.pipe, Pipe::Compute);
        // Unknown kinds and pipes are named errors.
        assert_eq!(decode_access(0x84, 0), Err(AccessError::UnknownKind { a5: 0x84 }));
        assert_eq!(decode_access(0x03, 0), Err(AccessError::UnknownKind { a5: 0x03 }));
        assert_eq!(decode_access(0x1_0083, 0), Err(AccessError::UnknownKind { a5: 0x1_0083 }));
        assert_eq!(decode_access(0x83, 2), Err(AccessError::BadPipe { a2: 2 }));
    }

    #[test]
    fn enable_flag_is_per_thread_and_scoped() {
        assert!(declare_enabled());
        {
            let _off = DeclareScope::new(false);
            assert!(!declare_enabled());
            std::thread::spawn(|| assert!(declare_enabled())).join().unwrap();
        }
        assert!(declare_enabled());
    }

    fn st(access: NativeAccess) -> AccessState {
        access.state()
    }

    fn sub(mip0: u32, mips: u32, layer0: u32, layers: u32) -> SubRange {
        SubRange { mip0, mips, layer0, layers, aspect: AspectClass::Color }
    }

    #[test]
    fn tracker_whole_split_merge() {
        let mut t = SubresourceTracker::new();
        t.set_dims(3, 2).unwrap();
        // Whole first write: one barrier from UNDEFINED, no explicit range.
        let b = t.plan(None, Want::State(st(NativeAccess::ColorAttachment)), false).unwrap();
        assert_eq!(b.len(), 1);
        assert_eq!(b[0].range, None);
        assert_eq!(b[0].old_layout, vk::ImageLayout::UNDEFINED);
        assert_eq!(t.runs().len(), 1);
        // Split: sample mip 1 only.
        let b = t.plan(Some(sub(1, 1, 0, 2)), Want::State(st(NativeAccess::Sampled)), false).unwrap();
        assert_eq!(b.len(), 1);
        assert_eq!(b[0].range, Some((1, 1, 0, 2)));
        assert_eq!(b[0].old_layout, vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL);
        assert_eq!(t.runs().len(), 3, "{:?}", t.runs());
        assert_eq!(t.uniform(), None);
        // Whole transition: one barrier per distinct run, each with its own old layout.
        let b = t.plan(None, Want::State(st(NativeAccess::TransferDst)), false).unwrap();
        assert_eq!(b.len(), 3, "{b:?}");
        let olds: Vec<_> = b.iter().map(|x| (x.range, x.old_layout)).collect();
        assert!(olds.contains(&(Some((1, 1, 0, 2)), vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)));
        assert!(olds.contains(&(Some((0, 1, 0, 2)), vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)));
        assert!(olds.contains(&(Some((2, 1, 0, 2)), vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)));
        // Merged back.
        assert_eq!(t.runs().len(), 1);
        assert_eq!(t.uniform(), Some(st(NativeAccess::TransferDst)));
    }

    #[test]
    fn tracker_read_after_read_and_write_after_read() {
        let mut t = SubresourceTracker::whole(st(NativeAccess::TransferDst));
        // Write -> read: one barrier.
        let b = t.plan(None, Want::State(st(NativeAccess::Sampled)), false).unwrap();
        assert_eq!(b.len(), 1);
        assert_eq!(b[0].src_access, vk::AccessFlags2::TRANSFER_WRITE);
        // Read after read in the same layout: no barrier, readers accumulate.
        assert!(t.plan(None, Want::State(st(NativeAccess::ComputeSampled)), false).unwrap().is_empty());
        let readers = t.uniform().unwrap();
        assert!(readers.stage.contains(vk::PipelineStageFlags2::FRAGMENT_SHADER | vk::PipelineStageFlags2::COMPUTE_SHADER));
        // Write after read: one barrier whose source covers every reader.
        let b = t.plan(None, Want::State(st(NativeAccess::ComputeStorageWrite)), false).unwrap();
        assert_eq!(b.len(), 1);
        assert_eq!(b[0].old_layout, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL);
        assert_eq!(b[0].new_layout, vk::ImageLayout::GENERAL);
        assert_eq!(b[0].src_stage, readers.stage);
        assert_eq!(b[0].src_access, readers.access);
        // Write after write in the same layout still orders.
        assert_eq!(t.plan(None, Want::State(st(NativeAccess::ComputeStorageWrite)), false).unwrap().len(), 1);
    }

    #[test]
    fn tracker_layout_change_per_run_depth_and_discard() {
        let mut t = SubresourceTracker::new();
        t.set_dims(1, 4).unwrap();
        t.plan(Some(sub(0, 1, 0, 2)), Want::State(st(NativeAccess::DepthAttachment)), false).unwrap();
        assert_eq!(t.runs().len(), 2); // [0,2) depth, [2,4) untracked
        let b = t.plan(None, Want::State(st(NativeAccess::Sampled)), false).unwrap();
        assert_eq!(b.len(), 2);
        assert!(b.iter().any(|x| x.old_layout == vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL && x.range == Some((0, 1, 0, 2))));
        assert!(b.iter().any(|x| x.old_layout == vk::ImageLayout::UNDEFINED && x.src_stage == vk::PipelineStageFlags2::TOP_OF_PIPE));
        // Depth-stencil aspect is the caller's (both aspects together).
        let barrier = b[0].image_barrier(vk::Image::null(), vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL);
        assert_eq!(barrier.subresource_range.aspect_mask, vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL);
        // Discard always starts from UNDEFINED after all commands.
        let b = t.plan(None, Want::State(st(NativeAccess::ClearDst)), true).unwrap();
        assert_eq!(b.len(), 1);
        assert_eq!((b[0].old_layout, b[0].src_stage), (vk::ImageLayout::UNDEFINED, vk::PipelineStageFlags2::ALL_COMMANDS));
        // Unknown dims: whole cell, REMAINING ranges; a partial range is refused.
        let mut u = SubresourceTracker::new();
        assert_eq!(u.plan(Some(sub(0, 1, 0, 1)), Want::OrderOnly, false), Err(TrackerError::UnknownDims));
        let b = u.plan(None, Want::State(st(NativeAccess::Sampled)), false).unwrap();
        let barrier = b[0].image_barrier(vk::Image::null(), vk::ImageAspectFlags::COLOR);
        assert_eq!(barrier.subresource_range.level_count, vk::REMAINING_MIP_LEVELS);
        assert!(t.set_dims(2, 4).is_err());
        assert!(t.plan(Some(sub(0, 1, 3, 2)), Want::OrderOnly, false).is_err());
    }

    #[test]
    fn order_only_keeps_layout_and_skips_untracked() {
        let mut t = SubresourceTracker::new();
        assert!(t.plan(None, Want::OrderOnly, false).unwrap().is_empty());
        assert!(!t.is_tracked(), "an engine declaration never invents a first use");
        t.plan(None, Want::State(st(NativeAccess::Sampled)), false).unwrap();
        let b = t.plan(None, Want::OrderOnly, false).unwrap();
        assert_eq!(b.len(), 1);
        assert_eq!((b[0].old_layout, b[0].new_layout), (vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL));
        assert_eq!(b[0].dst_stage, vk::PipelineStageFlags2::ALL_COMMANDS);
    }

    #[test]
    fn buffer_tracker_global_barrier_classes() {
        let mut b = BufferTracker::default();
        assert_eq!(b.plan(Want::State(st(NativeAccess::ComputeShaderWrite))), None);
        let raw = b.plan(Want::State(st(NativeAccess::IndirectArgs))).unwrap();
        assert_eq!(raw.src_stage, vk::PipelineStageFlags2::COMPUTE_SHADER);
        assert_eq!(raw.dst_access, vk::AccessFlags2::INDIRECT_COMMAND_READ);
        assert_eq!(b.plan(Want::State(st(NativeAccess::VertexInput))), None);
        let war = b.plan(Want::OrderOnly).unwrap();
        assert!(war.src_stage.contains(vk::PipelineStageFlags2::DRAW_INDIRECT | vk::PipelineStageFlags2::VERTEX_ATTRIBUTE_INPUT));
    }

    #[test]
    fn merge_rects_vertical_and_horizontal() {
        // 3 mips x 4 layers: layers 0..2 = 1, 2..4 = 2 on every mip.
        let cells = [1, 1, 2, 2, 1, 1, 2, 2, 1, 1, 2, 2];
        let r = merge_rects(&cells, 3, 4);
        assert_eq!(r.len(), 2);
        assert_eq!((r[0].mips, r[0].layers, r[0].value), (3, 2, 1));
        assert_eq!((r[1].layer0, r[1].mips, r[1].value), (2, 3, 2));
    }
}
