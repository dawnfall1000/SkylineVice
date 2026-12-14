//! Shared design ABI for the lighting implementation children of t_4864aa68.
//! This file is compile-checked, not registered or installed. R is an existing
//! generation-coherent native resource + retained lease, not a new registry key.
#![allow(dead_code)]
use std::{num::NonZeroU32, ops::Range};

pub const LIGHT_CAPACITY: usize = 384;
pub const LIGHT_NUMERIC_STRIDE: usize = 512;
pub const DEPTH_BIN_TRANSFER: usize = 0x1002;
pub const SHADOW_ARGUMENT_BYTES: u64 = 800;
pub const SHADOW_ARGUMENT_SLOTS: u32 = 25;
pub const SHADOW_ARGUMENT_STRIDE: u64 = 32;
pub const SHADOW_REVEAL_VARIANTS: u32 = 18;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FrameIdentity {
    pub view: u32,
    pub selected_scene_row: u64,
    pub publication: u64,
}

/// The stock CPU sort only interprets title_light_index. All remaining bytes
/// move with it. snapshot_ordinal joins a descriptor-free semantic snapshot.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct SortRow {
    pub title_light_index: u32,
    pub snapshot_ordinal: u32,
    pub carried: [u32; 6],
}

/// SysV MEMORY-class by-value argument, at callee RSP+8 (48 bytes).
#[derive(Clone, Copy)]
#[repr(C, align(16))]
pub struct SortClosure {
    pub axis: [f32; 4],
    pub origin: [f32; 4],
    pub running_max: *mut f32,
    pub copied_tail: u64,
}
pub type StockCpuSort = unsafe extern "sysv64" fn(
    begin: *mut SortRow, end: *mut SortRow, ideal: usize, closure: SortClosure,
);

/// Native numeric ABI N1. Same stride, NOT the C90510 console record ABI.
/// The three resource words are replaced by scalar fields, not cleared index
/// bits. Resource identities live in LightResources, GPU remaps in a sidecar.
#[derive(Clone)]
#[repr(C)]
pub struct NumericLightN1 {
    pub words_00_2f: [u32; 12],
    pub scalar_30_u8: u32,
    pub words_34_4b: [u32; 6],
    pub scalar_4c_u8: u32,
    pub words_50_5f: [u32; 4],
    pub scalar_60_u8: u32,
    pub words_64_1ff: [u32; 103],
}

pub struct LightResources<R> {
    pub texture0: Option<R>,
    pub texture1: Option<R>,
    pub resource2: Option<R>,
}

/// Transport-only dense native table ordinals +1. Zero means absent; sampling
/// subtracts one AFTER the presence branch. Never derived from a console heap.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct LightResourceRemap {
    pub texture0_plus_one: u32,
    pub texture1_plus_one: u32,
    /// Resource2 has its own typed table/domain, not necessarily sampled images.
    pub resource2_plus_one: u32,
}

#[derive(Clone)]
#[repr(C)]
pub struct ProxyRecord {
    pub words: [u32; 34],
}

/// Game data stays CPU-only. Optional resources were selected BEFORE heap
/// arithmetic; their leases refer to the same publication as the source data.
pub struct LightSource<R> {
    pub title_light_index: u32,
    pub light_bytes: Box<[u8; 976]>,
    pub resources: LightResources<R>,
    pub lookup_slot: i32,
    pub lookup_a2: bool,
    pub source_flag_word: u32,
    pub source_index_bit_a: bool,
    pub source_index_bit_b: bool,
    pub dimensions: [u32; 2],
    pub resource_mode_byte: u8,
}

/// T is the existing transactional CPU history publication, committed only
/// after preparation/recording admission; dropping it aborts, never flips.
pub struct PreparedLightBatch<R, T> {
    pub frame: FrameIdentity,
    pub title_light_ids: Vec<u32>,
    pub numeric: Vec<NumericLightN1>,
    pub resources: Vec<LightResources<R>>,
    pub depth_bins_and_footer: Box<[u8; DEPTH_BIN_TRANSFER]>,
    pub flags_a: [u32; 12],
    pub flags_b: [u32; 12],
    /// Types 1,4,32,2; shader variations 1,5,7,3 in that order.
    pub proxies: [Vec<ProxyRecord>; 4],
    pub max_depth_bits: u32,
    /// Complete actually bound 738C9838 reader set, preflighted before shared upload.
    pub consumer_manifest: Vec<SelectedPass>,
    pub history: T,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RayPath { OffByTitle, BaseBvh4, TrinityBvh8 }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShadowPath { OffByTitle, RasterComposite, AsyncReveal, AsyncOther }

/// A missing enabled dependency is an input error, not permission to change
/// RayPath/GI/shadow/legacy/tiled selections. Legacy and tiled are independent.
pub struct SelectedInputs<R> {
    pub frame: FrameIdentity,
    pub legacy: bool,
    pub tiled: bool,
    pub shadow: ShadowPath,
    pub ray_path: RayPath,
    pub gi_selected: bool,
    pub ray_scene: Option<R>,
    pub gi_publications: Vec<R>,
    pub camera_tpk: R,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ViewRange {
    pub mip0: u32, pub mips: u32,
    pub layer0: u32, pub layers: u32,
    pub aspect_mask: u32,
}

pub struct LeasedView<R> {
    pub engine_view: u64,
    pub engine_backing: u64,
    pub publication: u64,
    pub normalized_range: ViewRange,
    pub extent: [u32; 3],
    pub native_format: i32,
    pub native: R,
}

pub struct LeasedBytes<R> {
    pub engine_root: u64,
    pub publication: u64,
    pub range: Range<u64>,
    pub native: R,
}

/// Four numeric planes, never an indirect-dispatch argument or a descriptor.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct ShadowQuad { pub planes: [[u32; 4]; 4] }

pub struct PreparedShadow<R> {
    pub frame: FrameIdentity,
    pub classifier_owner: u64,
    /// owner+0x10 and owner+0x18 alias must refer to this SAME allocation.
    pub arguments: LeasedBytes<R>,
    /// owner+0x20, writable +0x28 and sampled +0x30 aliases.
    pub classification_list: LeasedBytes<R>,
    pub quads: Vec<ShadowQuad>,
    pub quad_count: u32,
    /// USER[2]+0x660, D21DC24E -> BE85BF0 -> BE85BE8 backing.
    pub primary_resolve: LeasedView<R>,
    /// USER[2]+0x640, 99822A87 -> packed-scene writable companion.
    pub packed_scene_companion: LeasedView<R>,
    pub selections: Vec<SelectedPass>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DirectionalSourceKind { ProducedDirectional, OptionalContextFallback }

pub struct DirectionalFinalize<R, C> {
    pub frame: FrameIdentity,
    pub selection: SelectedPass,
    pub source: LeasedView<R>,
    pub source_kind: DirectionalSourceKind,
    pub source_producer_completion: C,
    pub destination: LeasedView<R>,
    pub scene_depth: LeasedView<R>,
    pub sampled_helper: LeasedView<R>,
    pub constants_and_camera: Vec<R>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StageIdentity {
    pub family: u8, pub ordinal: u32,
    pub header_sha256: [u8; 32], pub code_sha256: [u8; 32],
}
#[derive(Clone)]
pub struct SelectedPass {
    pub effect: String,
    pub mounted_publication: u64,
    pub selector: u16,
    pub variation: u16,
    pub stages: Vec<StageIdentity>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UseKind { UploadWrite, ShaderRead, ShaderStorageReadWrite, AttachmentWrite, IndirectRead }
pub struct ResourceUse<R> {
    pub resource: R,
    pub kind: UseKind,
    pub byte_range: Option<Range<u64>>,
    pub view_range: Option<ViewRange>,
}

/// C is the existing frame-owned completion/retention handle. Native owners
/// retain all R values before encoding the first command which references them.
pub struct RecordedStep<R, C> {
    pub commands: NonZeroU32,
    pub uses: Vec<ResourceUse<R>>,
    pub completion: C,
}
pub enum StepOutcome<R, C> {
    OffByTitle,
    NoWorkBySource,
    Recorded(RecordedStep<R, C>),
}

const _: () = assert!(size_of::<SortRow>() == 32);
const _: () = assert!(size_of::<SortClosure>() == 48);
const _: () = assert!(size_of::<NumericLightN1>() == 512);
const _: () = assert!(std::mem::offset_of!(NumericLightN1, scalar_30_u8) == 0x30);
const _: () = assert!(std::mem::offset_of!(NumericLightN1, scalar_4c_u8) == 0x4c);
const _: () = assert!(std::mem::offset_of!(NumericLightN1, scalar_60_u8) == 0x60);
const _: () = assert!(size_of::<ProxyRecord>() == 136);
const _: () = assert!(size_of::<ShadowQuad>() == 64);
