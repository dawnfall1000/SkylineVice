//! Native owner for the retail image-resource family (primitive owner `texfamily`).
//!
//! Hooked entries (retail ELF VAs, PE RVA = VA + 0x10000):
//!   01BC6540 render-target root (key==0 immediate arm)   01BC7E10 / 01BCBCD0 image backing constructors
//!   01BCA490 sampled view     01BCA250 depth view         01BC71C0 auxiliary colour view
//!   01BCB3A0 per-backing resource-state block
//!
//! Engine meaning (static, from Hex-Rays on the canonical DB copy): a backing is a 96-byte engine
//! object (vtable A398C50) whose +56/+62 bytes copy the 16-byte image description (w,h,depth/array,
//! kind,format,samples,mips,flags). Views are 32/168/1056-byte records whose +24/+28 hold CPU-computed
//! subresource range bits and whose console part (T#/RT descriptor words, `0E3BEC30` pool slot,
//! `RendererResourceRegistry` entry) is what this owner replaces by a native Vulkan image/view and a
//! tagged native token. Transient (tag-2) arms are guest bookkeeping consumed by row 252 and are
//! replayed stock. r405: a record's descriptor word (sampled `+0x18`, target body `+0x20`) is a real
//! slot of the title's texture alias pool (the console T32 descriptor heap `[0E7911F8]`), popped and
//! pushed with the stock pool semantics (`startup_descriptor_heap`); the slot holds a 32-byte token
//! header (`TOKEN_MAGIC`), the native objects stay in this registry keyed by the slot and record, and
//! stock heap indices `(slot - [0E7911F8]) >> 5` are dense. Sampled views are mirrored into the global
//! bindless set (`startup_bindless_heap`) at their heap index.
//!
//! Admission (cut rework phase 1, r205; docs/design/renderer-cut-rework.md): one native owner serves every
//! caller, decided by the primitive's arguments (description, usage flags, cfg/seed shape, existing
//! object, view request). Arguments the native half does not serve run the stock primitive and are
//! logged once (`decline`); Vulkan exhaustion maps to the primitive's own stock failure result.
//! The return word is consulted only for (a) the existing-arm replay precedence
//! (`existing_arm_replay`, phase-2 debt) and (b) listed overrides that carry information the
//! arguments do not: the C16 standalone colour cell, the placed shadow-cache block, the Scaleform
//! lane routes, the dictionary BC zero span, Bink planes, borrowed-storage producers and the
//! `03006321` inline-descriptor slot.

use anyhow::{Context, Result, bail, ensure};
use ash::{Device, Instance, vk};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, atomic::{AtomicU64, Ordering}};

use crate::host_services::PlacementLease as Lease;
use crate::device_service::with_startup_device;

#[path = "startup_texfamily_one_depth.rs"]
mod one_depth;
pub use one_depth::{default_one_depth, prepare_default_one_depth};

pub const STOCK: u32 = 0;
pub const DONE: u32 = 1;
pub const REJECT: u32 = 2;

pub const WHICH_ROOT: u32 = 0; // 01BC6540
pub const WHICH_SAMPLED_VIEW: u32 = 1; // 01BCA490
pub const WHICH_DEPTH_VIEW: u32 = 2; // 01BCA250
pub const WHICH_STATE_BLOCK: u32 = 3; // 01BCB3A0
pub const WHICH_AUX_COLOR_VIEW: u32 = 4; // 01BC71C0
pub const WHICH_TEXTURE_BACKING: u32 = 5; // 01BCBCD0
const WHICH_STANDALONE_COLOR_BODY: u32 = 8; // 08517340
const WHICH_NORMALIZED_VIEW: u32 = 7; // 01BCADB0 (pool sink 01BCAE60)
pub const WHICH_COLOR_BACKING: u32 = 6; // 01BC7E10

const PE: usize = 0x10000;
static VT_BACKING: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PrimTexfamilyBackingVtable"));
static VT_ROOT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PrimTexfamilyRootVtable"));
static VT_DEPTH: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PrimTexfamilyDepthVtable"));
static VT_COLOR: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PrimTexfamilyColorVtable"));
static VT_VIEW: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailTextureSampledAuxiliaryVtable"));
static VT_TEXTURE_VIEW: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PrimTexfamilyTextureViewVtable")); // 01BC9780 record vtable
static ALLOCATOR_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RendererTailFallbackAllocator"));
static FORMAT_BITS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailEngineSelectorStrideBits")); // dword per engine format-1
static STATE_TABLE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PrimTexfamilyStateTable")); // dword per resource state kind
static REGISTRY_FREELIST: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("WitnessR51S11ProbesG85")); // qword; null until unported device init runs
pub use crate::startup_descriptor_heap::TOKEN_MAGIC; // "TXF1", the slot token header
use crate::startup_bindless_heap as bindless;
use crate::startup_descriptor_heap as heap;
static POOL_CELLS: std::sync::LazyLock<heap::PoolCells> = std::sync::LazyLock::new(heap::PoolCells::texture);

// Saved-register frame written by the shared thunk prologue (`_SAVE`), qword indices.
const F_R9: usize = 2;
const F_R8: usize = 3;
const F_RDI: usize = 4;
const F_RSI: usize = 5;
const F_RDX: usize = 6;
const F_RCX: usize = 7;
const F_RAX: usize = 8;
const F_STACK: usize = 27; // first stack argument (return address is index 26)
// 01BCBCD0 is hooked at entry+8, after `push rbp; push r15; push r14`: stack arguments start 3 later.
const F_STACK_TAIL8: usize = F_STACK + 3;

fn g(image: usize, elf: usize) -> usize {
    image + elf + PE
}
unsafe fn rd<T: Copy>(p: usize) -> T {
    unsafe { (p as *const T).read_unaligned() }
}
unsafe fn wr<T: Copy>(p: usize, v: T) {
    unsafe { (p as *mut T).write_unaligned(v) }
}

// ---------------------------------------------------------------- local format shim
// Same signature as `sv_vkcore::vk_formats::engine_format_to_vk` (published in
// target/prim-formats-api.md). Replace this module by that `use` when it lands.
pub mod formats {
    //! Integrated: the central title table (`sv_vkcore::vk_formats`),
    //! restricted to this owner's former non-block colour code set. Non-identity
    //! lane routes (15/57/5B/41/73/7F) are refused (stock replay), except the codes in
    //! `SWIZZLED_SAMPLED_CODES` (0x57), which sampled views serve with a component mapping.
    pub use sv_vkcore::vk_formats::EngineVkFormat;

    const OWNER_CODES: &[u8] = &[0x02, 0x03, 0x04, 0x06, 0x07, 0x08, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e, 0x10, 0x11, 0x12, 0x14, 0x15, 0x16, 0x18, 0x19, 0x1a, 0x1c, 0x1d, 0x1e, 0x1f, 0x20, 0x22, 0x23, 0x24, 0x25, 0x26, 0x28, 0x29, 0x2a, 0x2b, 0x31, 0x32, 0x33, 0x34, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x3b, 0x3d, 0x3e, 0x3f, 0x40, 0x41, 0x43, 0x47, 0x55, 0x56, 0x57, 0x5b, 0x73, 0x76, 0x7f];

    pub fn engine_format_to_vk(code: u8, view_mode: u8) -> Option<EngineVkFormat> {
        if view_mode != 0 || !OWNER_CODES.contains(&code) {
            return None;
        }
        sv_vkcore::vk_formats::engine_format_to_vk(code, view_mode)
            .filter(|m| is_identity(m.swizzle))
    }

    /// Title lane routes that are a pure channel permutation of an identity-class Vulkan format.
    /// Images of these codes are served only through *component-mapped sampled views* (the
    /// mapping is the shared-table swizzle); attachment/storage views of them are refused
    /// (stock replay). 0x57 = BGRA8 lane route (C08 `06327FEC`, stop r7-1a). 15/5B/41/73/7F keep
    /// being refused until a caller needs them and their readers are proven.
    const SWIZZLED_SAMPLED_CODES: &[u8] = &[0x57];

    /// Mapping-aware table lookup used by the image and view builders of this owner.
    /// r205: block-compressed codes (first proven by the Scaleform HAL descriptors at
    /// 09EF8BD0: 47/4A/4D/62) are ordinary sampled images for every caller; geometry and
    /// format come from the shared table, and a code the device cannot create takes stock.
    pub fn engine_format_to_vk_mapped(code: u8, view_mode: u8) -> Option<EngineVkFormat> {
        if view_mode != 0 || !(OWNER_CODES.contains(&code) || super::is_block_compressed(code)) {
            return None;
        }
        sv_vkcore::vk_formats::engine_format_to_vk(code, view_mode)
            .filter(|m| is_identity(m.swizzle) || SWIZZLED_SAMPLED_CODES.contains(&code))
    }

    pub fn is_identity(c: ash::vk::ComponentMapping) -> bool {
        let i = ash::vk::ComponentSwizzle::IDENTITY;
        [c.r, c.g, c.b, c.a] == [i; 4]
    }

    pub fn same_swizzle(a: ash::vk::ComponentMapping, b: ash::vk::ComponentMapping) -> bool {
        [a.r, a.g, a.b, a.a] == [b.r, b.g, b.b, b.a]
    }
}
use formats::{engine_format_to_vk_mapped, is_identity, same_swizzle};

#[path = "startup_bink_planes.rs"]
mod startup_bink_planes;
pub use startup_bink_planes::{BinkPlaneStaging, map_decoder_plane, resolve_bink_plane};

// r225: CPU-lockable textures at the 0133E600 texture arm (host staging + explicit upload).
#[path = "startup_texfamily_cpu_lock.rs"]
mod cpu_lock;
pub use cpu_lock::{CpuLockUpload, cpu_lock_receipt, flush_cpu_locked, register_cpu_lock_upload};

// ---------------------------------------------------------------- pure engine math
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Desc {
    pub w: u16,
    pub h: u16,
    pub cnt: u16, // depth for kind 3, array/face count otherwise
    pub kind: u8, // 0 = 1D, 1 = 2D, 2 = cube, 3 = 3D
    pub fmt: u8,
    pub tile: u8,
    pub samples: u8,
    pub mips: u8,
    pub f11: u16,
    pub f13: u8,
}

pub unsafe fn read_desc(p: usize) -> Desc {
    unsafe {
        Desc {
            w: rd(p),
            h: rd(p + 2),
            cnt: rd(p + 4),
            kind: rd(p + 6),
            fmt: rd(p + 7),
            tile: rd(p + 8),
            samples: rd(p + 9),
            mips: rd(p + 10),
            f11: rd(p + 11),
            f13: rd(p + 13),
        }
    }
}

const DEPTHISH_MASK: u64 = 0x0080_0100_0010_0000; // formats 20, 36, 55 (+118 tested separately)
fn in_gate_set(fmt: u8) -> bool {
    (fmt <= 0x37 && (DEPTHISH_MASK >> fmt) & 1 == 1) || fmt == 118
}

/// Stock admission at 01BC7E10+0x2D / 01BCBCD0+0x2D: false = the stock function returns NULL.
pub fn desc_valid(d: &Desc) -> bool {
    if d.w == 0 || d.h == 0 {
        return false;
    }
    if d.f13 & 2 != 0 && d.f13 & 1 == 0 {
        if in_gate_set(d.fmt) && d.f11 & 1 != 0 {
            return true;
        }
        return (d.fmt == 118 || d.fmt == 20) && d.f11 & 0x100 != 0;
    }
    true
}

/// Inferred: engine formats the title uses as depth planes when the render-target gate bit is set.
pub fn is_depth_class(d: &Desc) -> bool {
    matches!(d.fmt, 20 | 40 | 55 | 118) && d.f13 & 2 != 0
}

/// Depth-plane image format of an engine code, from the one shared table (`vk_formats`):
/// 0x14 D32+S8, 0x28 D32, 0x37 D16, 0x76 D16+S8 (widened to D32+S8 by the caller only when the
/// device cannot use D16+S8).
fn depth_vk(fmt: u8) -> Option<vk::Format> {
    sv_vkcore::vk_formats::engine_depth_attachment_to_vk(fmt).map(|m| m.format)
}

/// True if a depth format carries a stencil plane (attachment views cover both aspects).
fn has_stencil(f: vk::Format) -> bool {
    matches!(f, vk::Format::D16_UNORM_S8_UINT | vk::Format::D24_UNORM_S8_UINT | vk::Format::D32_SFLOAT_S8_UINT)
}

/// 1BCABF0 NormalizeTextureViewRequest. `req` = u32 words (+4 mip, +8 mips, +12 layer, +16 layers)
/// and bytes +24/+25/+26 as `[u8; 28]` little endian; returns (bits lo, bits hi).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewReq {
    pub w0: u32,
    pub first_mip: u32,
    pub mips: u32,
    pub first_layer: u32,
    pub layers: u32,
    pub w5: u32,
    pub b24: u8,
    pub ty: u8,
    pub fmt: u8,
}
pub unsafe fn read_req(p: usize) -> ViewReq {
    unsafe {
        ViewReq {
            w0: rd(p),
            first_mip: rd(p + 4),
            mips: rd(p + 8),
            first_layer: rd(p + 12),
            layers: rd(p + 16),
            w5: rd(p + 20),
            b24: rd(p + 24),
            ty: rd(p + 25),
            fmt: rd(p + 26),
        }
    }
}
pub unsafe fn write_req(p: usize, r: &ViewReq) {
    unsafe {
        wr(p + 4, r.first_mip);
        wr(p + 8, r.mips);
        wr(p + 12, r.first_layer);
        wr(p + 16, r.layers);
        wr(p + 26, r.fmt);
    }
}

pub fn normalize_view_request(d: &Desc, r: &mut ViewReq) -> (u32, u16) {
    let v3 = d.mips as u32;
    let mut v2 = r.first_mip;
    if v2 >= v3 {
        v2 = v3.wrapping_sub(1);
        r.first_mip = v2;
    }
    let mut v4 = r.mips;
    if v4 > v3.wrapping_sub(v2) {
        v4 = v3.wrapping_sub(v2);
        r.mips = v4;
    }
    let (v9, _kind): (u32, u8);
    if r.ty == 0 {
        v9 = match d.kind {
            0 | 1 => d.cnt as u32,
            2 => d.cnt as u32 / 6,
            3 => 1,
            _ => d.cnt as u32,
        };
    } else if r.ty != 11 {
        let v8 = if d.kind == 3 { 1 } else { d.cnt as u32 };
        v9 = if r.ty & 0xFE == 8 { v8 / 6 } else { v8 };
    } else {
        v9 = if d.kind == 3 { d.cnt as u32 } else { 1 };
    }
    let v9 = v9 & 0xFFFF;
    let mut v10 = r.first_layer;
    if v10 >= v9 {
        v10 = v9.wrapping_sub(1);
        r.first_layer = v10;
    }
    let mut v11 = r.layers;
    if v11 > v9.wrapping_sub(v10) {
        v11 = v9.wrapping_sub(v10);
        r.layers = v11;
    }
    if r.fmt == 0 {
        r.fmt = d.fmt;
    }
    if (v2 | v10) == 0 && v4 == v3 && v11 == v9 {
        let full = match r.b24 {
            1 => d.fmt != 20 && d.fmt != 118,
            2 => false,
            _ => true,
        };
        if full {
            return (0xFFFF_FFFF, 0xFFFF);
        }
    }
    let lo = (v2 & 0xF) | ((v10 << 5) & 0xFFFF) | if r.b24 == 2 { 16 } else { 0 } | ((v4 & 0xF) << 16) | (v11 << 21);
    let v19 = if d.kind == 3 { 1u16 } else { d.cnt & 0xFFF };
    (lo, ((d.mips as u16) << 12) | v19)
}

fn depth_flag(fmt: u8) -> u32 {
    // 20 and 118 -> 0; every other format -> 0x100000 (55 and 40 included).
    if fmt == 20 || fmt == 118 { 0 } else { 0x10_0000 }
}

/// 8517230: subresource bits for a render-target / depth view request (mutates the request).
pub fn view_bits(d: &Desc, mip: &mut u32, slice0: &mut u32, nslices: &mut u32, fmt: &mut u8) -> (u32, u16) {
    let v3 = d.mips as u32;
    let mut v2 = *mip;
    if v2 >= v3 {
        v2 = v3.wrapping_sub(1);
        *mip = v2;
    }
    let v6 = if d.kind != 3 { d.cnt as u32 } else { 1 };
    let mut v5 = *slice0;
    if v5 >= v6 {
        v5 = v6.wrapping_sub(1);
        *slice0 = v5;
    }
    let mut v7 = *nslices;
    if v7 > v6.wrapping_sub(v5) {
        v7 = v6.wrapping_sub(v5);
        *nslices = v7;
    }
    if *fmt == 0 {
        *fmt = d.fmt;
    }
    if v2 != 0 || v3 != 1 || v5 != 0 || v7 != v6 {
        let lo = (depth_flag(d.fmt) | (v2 & 0xF) | ((v5 << 5) & 0xFFFF) | (v7 << 21) | 0x1_0000) ^ 0x10_0000;
        let hi = ((v3 as u16) << 12) | if d.kind != 3 { d.cnt & 0xFFF } else { 1 };
        (lo, hi)
    } else {
        (0xFFFF_FFFF, 0xFFFF)
    }
}

/// Root record bits written by 01BC6540's immediate arm (+24 lo, +28 hi, +18 flag byte).
pub fn root_bits(d: &Desc) -> (u32, u16, u8) {
    let mips = d.mips as u32;
    let flag = if mips == 0 { 0xFFu8 } else { 0 };
    let v51: u32 = if d.kind != 3 { d.cnt as u32 } else { 1 };
    let v50: u32 = if v51 == 0 { u32::MAX } else { 0 };
    let v52 = if v51.wrapping_sub(v50) < 0xFFF { v51.wrapping_sub(v50) } else { 4095 };
    if mips != 0 && v51 != 0 && mips == 1 && v52 == v51 {
        return (0xFFFF_FFFF, 0xFFFF, flag & 0x1E);
    }
    let lo = (depth_flag(d.fmt) | (flag as u32 & 0xF) | (v50 & 0xFFE0) | (v52 << 21) | 0x1_0000) ^ 0x10_0000;
    let hi = ((mips as u16) << 12) | if d.kind != 3 { d.cnt & 0xFFF } else { 1 };
    (lo, hi, flag & 0x1E)
}

/// View type byte pair `(type, kind4)` written to record +16 (01BCA490 switch).
pub fn view_type_kind(d: &Desc, req_ty: u8) -> (u8, u8) {
    let force_array = d.f13 & 0x80 != 0;
    let msaa = d.samples != 0;
    if req_ty != 0 {
        let k = match req_ty {
            4..=7 => 1,
            1 | 12 => 4,
            2 | 3 => 0,
            8 | 9 => 2,
            10 | 11 => 3,
            _ => 5,
        };
        return (req_ty, k);
    }
    match d.kind {
        0 => (if d.cnt <= 1 { if force_array { 3 } else { 2 } } else { 3 }, 0),
        1 => {
            let t = if msaa {
                if d.cnt <= 1 { if force_array { 7 } else { 5 } } else { 7 }
            } else if d.cnt <= 1 {
                if force_array { 6 } else { 4 }
            } else {
                6
            };
            (t, 1)
        }
        2 => (if d.cnt <= 6 { if force_array { 9 } else { 8 } } else { 9 }, 2),
        3 => (10, 3),
        _ => (1, 4),
    }
}

fn mip_chain(w: u32, h: u32, d: u32) -> u32 {
    32 - w.max(h).max(d).max(1).leading_zeros()
}

/// BC formats whose title element is one 4x4 block (09E8DC40 entry 4 or 8 => 8 or 16 bytes).
fn is_block_compressed(fmt: u8) -> bool {
    matches!(fmt, 0x47 | 0x48 | 0x4a | 0x4b | 0x4d | 0x4e | 0x50 | 0x51 | 0x53 | 0x54 | 0x5f | 0x60 | 0x62 | 0x63)
}

/// Texel count of the linear mip chain (what stock stores at backing+8 as bytes/bytes-per-element,
/// but computed without the console tiling size). Inferred substitute; see handoff.
pub fn linear_elements(d: &Desc) -> Option<u64> {
    let mut total = 0u64;
    let block = if is_block_compressed(d.fmt) { 4 } else { 1 };
    for m in 0..d.mips as u32 {
        let w = (d.w as u64 >> m).max(1).div_ceil(block);
        let h = (d.h as u64 >> m).max(1).div_ceil(block);
        let z = if d.kind == 3 { (d.cnt as u64 >> m).max(1) } else { 1 };
        total = total.checked_add(w.checked_mul(h)?.checked_mul(z)?)?;
    }
    let layers = if d.kind == 3 { 1 } else { d.cnt.max(1) as u64 };
    total.checked_mul(layers)
}

/// bytes per element exactly as InitializeTargetResourceRegistryEntry derives it from `09E8DC40`.
pub fn bytes_per_element(fmt: u8, table_entry: u32) -> u32 {
    let a = fmt.wrapping_sub(70);
    let b = fmt.wrapping_sub(94);
    if a < 15 || (b <= 30 && (2013265983u32 >> b) & 1 == 1) { 2 * table_entry } else { table_entry >> 3 }
}

// ---------------------------------------------------------------- native resources
// The Vulkan image owns its native memory; this claim only tracks the engine's
// borrowed address range and must outlive the CPU backing and every native view.
struct BorrowedPlacement {
    address: u64,
    lease: Lease,
}

impl Drop for BorrowedPlacement {
    fn drop(&mut self) {
        let released = crate::host_services::placement_release(self.address, self.lease);
        if sv_frame::startup_witness_trace::enabled() {
            sv_frame::startup_witness_trace::emit("g14", (*FRAME_TEXTURE_RETURN) as u32,
                "frame_texture_placement_drop", format_args!("address={:#x} lease_id={} lease_generation={} released={released}",
                    self.address, self.lease.id, self.lease.generation));
        }
    }
}

pub struct NativeImage {
    dev: Device,
    pub image: vk::Image,
    /// Range of the shared device sub-allocator (r398); `None` for borrowed images.
    /// Returned after the image is destroyed, i.e. after the last lease dropped.
    memory: Option<sv_vkcore::vk_memory::MemoryAllocation>,
    pub format: vk::Format,
    pub extent: vk::Extent3D,
    pub mips: u32,
    pub layers: u32,
    pub depth: bool,
    pub usage: vk::ImageUsageFlags,
    /// Title lane route of the engine format as a component mapping (identity for most codes).
    /// Applied to sampled views only.
    pub swizzle: vk::ComponentMapping,
    /// How a colour-attachment view of this image receives the engine's colour output. Only
    /// identity routes can be bound by a native colour consumer as-is (attachment views always
    /// carry the identity swizzle: VUID-VkRenderingInfo-colorAttachmentCount-09479).
    pub attachment_route: AttachmentRoute,
    views: Mutex<Vec<vk::ImageView>>,
    /// Streamed sampled views keyed by `first_mip`. A streamed view is always the suffix
    /// `[first_mip, mips)` over all layers of an image whose format, layers and shape are
    /// immutable, so `first_mip` identifies it. At most `mips` entries. Handles are owned by
    /// `views` (created with `make_view`) and die with the image; this map only memoizes them.
    streamed_sampled_views: Mutex<HashMap<u32, vk::ImageView>>,
    // Only stencil consumers allocate this index. The image's views list owns each sibling.
    stencil_samples: OnceLock<Box<StencilSamples>>,
    // A one-level solid image can supply both a planar and a cube input.
    // The generation owns both representations. The cube has no back link.
    solid_cube: OnceLock<(Arc<NativeImage>, vk::ImageView)>,
    // Only the engine's OneScalar2d default can own a Dref counterpart.
    one_depth: Mutex<Option<Box<one_depth::Cached>>>,
    // Created before replacing the old generation. `views` owns the handle.
    standalone_color_view: Option<vk::ImageView>,
    placement: Option<BorrowedPlacement>,
    // Present only if both formats were named at VkImage creation.
    frame_formats: Option<FrameFormats>,
    /// Created with VK_IMAGE_CREATE_CUBE_COMPATIBLE_BIT: cube and cube-array views are valid
    /// (VUID-VkImageViewCreateInfo-image-01003).
    cube_compatible: bool,
    /// Externally owned image (r53-z1 engine default slots): the lease keeps the owner's image,
    /// memory and sampled view alive; this record only destroys views it created itself.
    borrowed: Option<Arc<dyn Send + Sync>>,
}
/// Memory-growth accounting of native texture-family images (created / retired by the title /
/// last lease dropped), printed every 1000 creations.
pub(crate) static IMAGE_COUNTS: [std::sync::atomic::AtomicU64; 3] =
    [std::sync::atomic::AtomicU64::new(0), std::sync::atomic::AtomicU64::new(0), std::sync::atomic::AtomicU64::new(0)];

pub(crate) fn count_image(kind: usize) {
    use std::sync::atomic::Ordering::Relaxed;
    let n = IMAGE_COUNTS[kind].fetch_add(1, Relaxed) + 1;
    if kind == 0 && n % 1000 == 0 {
        eprintln!(
            "SkylineVice texfamily images: created {n}, backings retired by the title {}, images dropped {}",
            IMAGE_COUNTS[1].load(Relaxed),
            IMAGE_COUNTS[2].load(Relaxed)
        );
    }
}

impl Drop for NativeImage {
    fn drop(&mut self) {
        count_image(2);
        if self.borrowed.is_none() {
            // S1 LP: the last lease is gone (every recording that retained it completed):
            // the tracker forgets this handle now, before Vulkan may reuse it.
            crate::startup_reader_chokes::release_lease_image(self.image);
        }
        // AA2: identity storage views of this image die with it (its last lease retired).
        crate::startup_storage_views::release_image(self.image);
        unsafe {
            for v in self.views.lock().unwrap().drain(..) {
                self.dev.destroy_image_view(v, None);
            }
            if self.borrowed.is_none() {
                self.dev.destroy_image(self.image, None);
            }
        }
        drop(self.memory.take());
    }
}

/// Engine colour-output routing of a native colour attachment (r78 Scaleform targets).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttachmentRoute {
    /// The fragment output's components land in the image's components as-is.
    Identity,
    /// Engine format 0x41 (A8): the engine colour buffer stores the *alpha* output in the single
    /// channel; the native image is R8_UNORM, so a consumer must route alpha to R before binding.
    AlphaToRed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Sampled,
    DepthAttachment,
    ColorAttachment,
}

#[derive(Clone, Copy, Debug)]
pub struct ViewRange {
    pub view_type: vk::ImageViewType,
    pub first_mip: u32,
    pub mips: u32,
    pub first_layer: u32,
    pub layers: u32,
}

pub struct NativeBacking {
    pub image: Arc<NativeImage>,
    pub desc: Desc,
    pub generation: u64,
    pub clear: [f32; 4],
}

/// Native replacement of the 01BCB3A0 per-subresource state block: one dword per mip*slice,
/// initial value `STATE_TABLE[kind] | 0x10000000` exactly as the stock fill loop writes it.
pub struct StateBlock {
    pub states: Vec<u32>,
    pub generation: u64,
}

pub struct Record {
    pub role: Role,
    pub backing: usize,
    pub view: vk::ImageView,
    pub format: vk::Format,
    pub image: Arc<NativeImage>,
    pub range: ViewRange,
    /// The texture alias pool slot published in the record's descriptor word (r405).
    slot: usize,
    /// Dense heap index of `slot` (`(slot - [0E7911F8]) >> 5`).
    index: u32,
    generation: u64,
    /// Distinct publication identity even when a view is rebuilt over the same backing.
    read_generation: u64,
    /// Element `index` of the bindless set names this view.
    bindless: bool,
}

impl Record {
    fn new(role: Role, backing: usize, view: vk::ImageView, format: vk::Format, image: Arc<NativeImage>, range: ViewRange,
        (slot, owner): (usize, heap::SlotOwner)) -> Self {
        Record { role, backing, view, format, image, range, slot, index: owner.index, generation: owner.generation, read_generation: GENERATION.fetch_add(1, Ordering::Relaxed), bindless: false }
    }
}

/// A generation-scoped submission receipt. This is intentionally not a `ready`
/// boolean: consumers must order their recording after the exact queue point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InitialContent {
    backing_generation: u64,
    point: sv_vkcore::vk_upload_ring::UploadPoint,
}
impl InitialContent {
    pub fn backing_generation(self) -> u64 { self.backing_generation }
    pub fn upload_dependency(self) -> sv_vkcore::vk_upload_ring::UploadPoint { self.point }
}

/// Coherent sampled-view identity and allocation lifetime. The producer
/// must separately establish content readiness and synchronization.
#[derive(Clone)]
pub struct OwnedSampledView {
    backing_key: usize,
    backing: Arc<NativeBacking>,
    view: vk::ImageView,
    view_generation: u64,
    format: vk::Format,
    range: ViewRange,
}
impl OwnedSampledView {
    pub fn backing_key(&self) -> usize { self.backing_key }
    pub fn image(&self) -> &Arc<NativeImage> { &self.backing.image }
    pub fn backing_generation(&self) -> u64 { self.backing.generation }
    pub fn view_generation(&self) -> u64 { self.view_generation }
    pub fn view(&self) -> vk::ImageView { self.view }
    pub fn format(&self) -> vk::Format { self.format }
    pub fn range(&self) -> vk::ImageSubresourceRange {
        vk::ImageSubresourceRange { aspect_mask: vk::ImageAspectFlags::COLOR,
            base_mip_level: self.range.first_mip, level_count: self.range.mips,
            base_array_layer: self.range.first_layer, layer_count: self.range.layers }
    }
    pub fn view_type(&self) -> vk::ImageViewType { self.range.view_type }
}

/// A sampled view and its matching initial-upload receipt, captured under
/// one bank lock. Keeping this lease does not establish a memory dependency.
#[derive(Clone)]
pub struct OwnedSampledRead {
    sampled: OwnedSampledView,
    content: InitialContent,
}
impl OwnedSampledRead {
    pub fn image(&self) -> &Arc<NativeImage> { self.sampled.image() }
    pub fn backing_generation(&self) -> u64 { self.sampled.backing_generation() }
    pub fn view_generation(&self) -> u64 { self.sampled.view_generation() }
    pub fn view(&self) -> vk::ImageView { self.sampled.view() }
    pub fn format(&self) -> vk::Format { self.sampled.format() }
    pub fn range(&self) -> vk::ImageSubresourceRange { self.sampled.range() }
    pub fn view_type(&self) -> vk::ImageViewType { self.sampled.view_type() }
    pub fn content(&self) -> InitialContent { self.content }
}

#[cfg(all(test, feature = "fixture-support"))]
#[path = "startup_texfamily_world_read_tests.rs"]
mod world_read_tests;

#[derive(Default)]
struct Bank {
    backings: HashMap<usize, Arc<NativeBacking>>,
    /// Only actual tracked initial submissions mint these generation-scoped receipts.
    initial_content: HashMap<usize, InitialContent>,
    records: HashMap<usize, Record>,
    states: HashMap<usize, StateBlock>,
    bink_planes: HashMap<usize, BinkPlaneStaging>,
    /// r167: streamed world textures (stock CPU record, native image keyed by the record).
    streamed: HashMap<usize, StreamedState>,
    /// Embedded sampled view record (backing + 0x60) of every streamed backing seen at
    /// 0133FEE0 -> its backing, description and, when the texels cannot be served, why.
    streamed_views: HashMap<usize, StreamedView>,
    /// Backing -> its registered embedded view record (key of `streamed_views`).
    streamed_view_of: HashMap<usize, usize>,
    /// Placeholder images by view shape (created at 0133FEE0, never at bind time).
    placeholders: HashMap<PlaceholderShape, Placeholder>,
    /// Backings whose placeholder use was already logged.
    placeholder_logged: std::collections::HashSet<usize>,
    /// r405: texture alias pool slots held by this owner's view records.
    slots: heap::SlotRegistry,
}

/// r167/r172: native state of a streamed texture backing (`startup_streamed_texture`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StreamedState {
    /// The native image holds the texels of the backing's resident levels.
    pub valid: bool,
    /// Request dword +0x14 of the last 0133FEE0 call: the top levels of the description that
    /// are not resident (D). Levels below D were never backed by the title.
    pub dropped_levels: u32,
    /// Lowest level with uploaded content (levels `uploaded_from..mips` hold texels);
    /// `mips` when nothing was uploaded yet.
    pub uploaded_from: u32,
    /// Completed uploads into this image.
    pub uploads: u32,
    /// Cached sampled view over the resident levels (null until first requested, reset when
    /// the resident range changes; old views live until the image is dropped).
    pub view: vk::ImageView,
}

impl StreamedState {
    /// The levels a sampled view may reach: resident (>= D) and uploaded.
    pub fn sampled_levels(&self, mips: u32) -> std::ops::Range<u32> {
        self.dropped_levels.max(self.uploaded_from).min(mips)..mips
    }
}

/// r167/r172: upload of detiled tight levels `first..first + chain.len()` (all layers per
/// level) into a native image. `whole` = after this upload every level of the image holds
/// texels (whole-image layout may be published).
pub type StreamedUpload = fn(usize, &Arc<NativeImage>, u32, &[Vec<u8>], bool) -> Result<()>;
static STREAMED_UPLOAD: OnceLock<StreamedUpload> = OnceLock::new();

pub fn register_streamed_upload(upload: StreamedUpload) {
    STREAMED_UPLOAD.get_or_init(|| upload);
}

pub(crate) fn streamed_upload() -> Option<StreamedUpload> {
    STREAMED_UPLOAD.get().copied()
}

/// Native state of a streamed backing, if it has a native image.
pub fn streamed_state(image: usize, backing: usize) -> Option<StreamedState> {
    with_bank(image, |b| b.streamed.get(&backing).copied())
}

/// Registry-owned resources only; retired images held by upload/frame completion leases are
/// deliberately not counted here. Pair with `sv_vkcore::vk_memory::stats(device)` after
/// collecting every consuming lane to distinguish live resources from pooled free memory.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StreamedRegistryStats {
    pub states: usize,
    pub view_records: usize,
    pub native_images: usize,
    pub native_bytes: u64,
    pub cached_suffix_views: usize,
    pub placeholder_images: usize,
}

pub fn streamed_registry_stats(image: usize) -> StreamedRegistryStats {
    let (mut stats, natives) = with_bank(image, |b| {
        let natives: Vec<_> = b.streamed.keys().filter_map(|key| b.backings.get(key).cloned()).collect();
        (StreamedRegistryStats { states: b.streamed.len(), view_records: b.streamed_views.len(),
            native_images: natives.len(), placeholder_images: b.placeholders.len(), ..Default::default() }, natives)
    });
    // Never nest the registry and image-cache locks (lookup creates a view before updating
    // its advisory state cache). This diagnostic snapshot need not be globally atomic.
    for native in &natives {
        stats.native_bytes = stats.native_bytes.saturating_add(native.image.memory.as_ref().map_or(0, |m| m.size()));
        stats.cached_suffix_views += native.image.streamed_sampled_views.lock().unwrap().len();
    }
    stats
}

/// r167: the native backing of a streamed record for `desc`: the registered one when its
/// description matches, else a fresh sampled-only image in `format` with the sampled `swizzle`
/// (the TXD sampled mapping, `resolve_txd_sampled_view`); a description change in place retires
/// the old native backing first. `Ok(Err(reason))`: no native image can be made for `desc`.
pub(crate) fn streamed_backing_for(
    image: usize, backing: usize, desc: &Desc, format: vk::Format, swizzle: vk::ComponentMapping,
) -> Result<std::result::Result<(Arc<NativeBacking>, bool), String>> {
    // One registry read: backing and state are judged together. Only a VALID streamed state
    // may be reused; an invalid one (content withdrawn) retires and recreates the image so a
    // new producer never overwrites an image an in-flight recording may still read.
    let existing = with_bank(image, |b| {
        b.backings.get(&backing).cloned().map(|n| (n, b.streamed.get(&backing).is_some_and(|s| s.valid)))
    });
    if let Some((native, valid)) = existing {
        if valid && native.desc == *desc && native.image.format == format {
            return Ok(Ok((native, false)));
        }
        retire_backing(image, backing);
    }
    let img = match with_startup_device(|inst, phys, dev| make_sampled_image_on_device(inst, phys, dev, desc, format, swizzle))? {
        Ok(img) => img,
        Err(reason) => return Ok(Err(reason)),
    };
    let generation = GENERATION.fetch_add(1, Ordering::Relaxed);
    Ok(Ok((Arc::new(NativeBacking { image: Arc::new(img), desc: *desc, generation, clear: [0.0; 4] }), true)))
}

/// Called at the producer after proving that every texel in the only
/// resident block has the same value. Copy the original encoded block, so
/// sRGB conversion, component mapping and alpha use the same sampler path.
pub(crate) fn publish_solid_cube(
    image: usize, native: &NativeBacking, block: &[u8], upload: StreamedUpload,
) -> Result<()> {
    let source = &native.image;
    let d = native.desc;
    ensure!((d.w, d.h, d.kind, d.cnt, d.mips, d.samples) == (4, 4, 1, 1, 1, 0)
        && source.layers == 1 && source.mips == 1, "invalid solid texture shape");
    let desc = Desc { kind: 2, cnt: 6, ..d };
    let cube = with_startup_device(|inst, phys, dev| {
        make_sampled_image_on_device(inst, phys, dev, &desc, source.format, source.swizzle)
    })?.map_err(|why| anyhow::anyhow!("solid cube image: {why}"))?;
    let cube = Arc::new(cube);
    let r = ViewRange { view_type: vk::ImageViewType::CUBE, first_mip: 0, mips: 1, first_layer: 0, layers: 6 };
    let (view, _) = make_view(&cube, r, Role::Sampled, None)?.context("solid cube sampled view")?;
    upload(image, &cube, 0, &[block.repeat(6)], true)?;
    source.solid_cube.set((cube, view)).map_err(|_| anyhow::anyhow!("duplicate solid cube publication"))
}

impl StreamedBinding {
    pub(crate) fn solid_cube(&self) -> Option<Self> {
        if self.placeholder || self.range.base_mip_level != 0 || self.range.level_count != 1
            || self.range.base_array_layer != 0 || self.range.layer_count != 1 {
            return None;
        }
        let (image, view) = self.image.solid_cube.get()?;
        sv_core::startup_guard_log::observe_once("streamed solid cube", self.format.as_raw() as u64, ||
            format!("planar={:?} cube={:?} format={:?}", self.image.image, image.image, self.format));
        Some(Self { view: *view, format: self.format, image: image.clone(),
            range: vk::ImageSubresourceRange { layer_count: 6, ..self.range },
            placeholder: false, placeholder_reason: None })
    }
}

/// r170: a sampled-only 2D / 2D-array image (SAMPLED | TRANSFER_DST, OPTIMAL tiling) for a
/// resident streamed chain. `Ok(Err(reason))` names exactly why the device cannot create it.
fn make_sampled_image_on_device(
    inst: &Instance, phys: vk::PhysicalDevice, dev: &Device, d: &Desc, format: vk::Format, swizzle: vk::ComponentMapping,
) -> Result<std::result::Result<NativeImage, String>> {
    if !matches!(d.kind, 1..=3) || d.samples != 0 {
        return Ok(Err(format!("kind {} samples {} is not a single-sample 2D (array), cube or 3D texture", d.kind, d.samples)));
    }
    // Kind 3: `cnt` is the depth of a one-layer 3D image; kinds 1 and 2: `cnt` layers / faces.
    let volume = d.kind == 3;
    let (w, h) = (u32::from(d.w), u32::from(d.h));
    let (depth, layers) = if volume { (u32::from(d.cnt.max(1)), 1) } else { (1, u32::from(d.cnt.max(1))) };
    let image_type = if volume { vk::ImageType::TYPE_3D } else { vk::ImageType::TYPE_2D };
    if d.kind == 2 && (w != h || layers % 6 != 0) {
        return Ok(Err(format!("cube description {w}x{h} with {layers} faces")));
    }
    let chain = mip_chain(w, h, depth);
    if d.mips == 0 || u32::from(d.mips) > chain {
        return Ok(Err(format!("mip count {} outside 1..={chain} for {w}x{h}", d.mips)));
    }
    let usage = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST;
    unsafe {
        let features = inst.get_physical_device_format_properties(phys, format).optimal_tiling_features;
        for (need, name) in [(vk::FormatFeatureFlags::SAMPLED_IMAGE, "SAMPLED_IMAGE"), (vk::FormatFeatureFlags::TRANSFER_DST, "TRANSFER_DST")] {
            if !features.contains(need) {
                return Ok(Err(format!("device lacks optimal-tiling {name} for {format:?} (features {features:?})")));
            }
        }
        // Only where the device accepts the flag for this format and usage; otherwise as before.
        let cube_compatible = !volume && cube_capable_2d(d.kind, d.samples, w, h, layers)
            && inst.get_physical_device_image_format_properties(
                phys, format, vk::ImageType::TYPE_2D, vk::ImageTiling::OPTIMAL, usage, vk::ImageCreateFlags::CUBE_COMPATIBLE,
            ).is_ok();
        if d.kind == 2 && !cube_compatible {
            return Ok(Err(format!("device rejects a cube-compatible {format:?} image {w}x{h}x{layers}")));
        }
        let flags = if cube_compatible { vk::ImageCreateFlags::CUBE_COMPATIBLE } else { vk::ImageCreateFlags::empty() };
        let limits = match inst.get_physical_device_image_format_properties(
            phys, format, image_type, vk::ImageTiling::OPTIMAL, usage, flags,
        ) {
            Ok(limits) => limits,
            Err(e) => return Ok(Err(format!("image format properties for {format:?} rejected: {e:?}"))),
        };
        if w > limits.max_extent.width || h > limits.max_extent.height || depth > limits.max_extent.depth
            || u32::from(d.mips) > limits.max_mip_levels || layers > limits.max_array_layers
        {
            return Ok(Err(format!("{w}x{h}x{depth} layers {layers} mips {} exceeds the {format:?} limits {:?}", d.mips, limits)));
        }
        let ci = vk::ImageCreateInfo::default()
            .flags(flags)
            .image_type(image_type)
            .format(format)
            .extent(vk::Extent3D { width: w, height: h, depth })
            .mip_levels(u32::from(d.mips))
            .array_layers(layers)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(usage)
            .initial_layout(vk::ImageLayout::UNDEFINED);
        let image = dev.create_image(&ci, None)?;
        count_image(0);
        let memory = match allocate_native_image_memory(inst, phys, dev, image) {
            Ok(m) => m,
            Err(NativeImageMemoryError::Allocate { size, error }) => {
                dev.destroy_image(image, None);
                return Ok(Err(format!("device memory for {size:#x} bytes: {error:#}")));
            }
            Err(NativeImageMemoryError::Bind(error)) => {
                dev.destroy_image(image, None);
                return Err(error.context("bind streamed image memory"));
            }
        };
        crate::startup_reader_chokes::mark_lease_owned(image);
        Ok(Ok(NativeImage {
            dev: dev.clone(),
            image,
            memory: Some(memory),
            format,
            extent: vk::Extent3D { width: w, height: h, depth },
            mips: u32::from(d.mips),
            layers,
            depth: false,
            usage,
            swizzle,
            attachment_route: AttachmentRoute::Identity,
            views: Mutex::new(Vec::new()),
            streamed_sampled_views: Mutex::new(HashMap::new()),
            stencil_samples: OnceLock::new(),
            solid_cube: OnceLock::new(),
            one_depth: Mutex::new(None),
            standalone_color_view: None,
            placement: None,
            frame_formats: None,
            cube_compatible,
            borrowed: None,
        }))
    }
}

/// Publish (or update) a streamed backing and its state.
pub(crate) fn streamed_publish(image: usize, backing: usize, native: Arc<NativeBacking>, state: StreamedState) {
    let removed = with_bank(image, |b| {
        b.initial_content.remove(&backing);
        let removed = b.backings.insert(backing, native);
        b.streamed.insert(backing, state);
        removed
    });
    // NativeImage::drop calls the reader tracker. Never destroy the last old lease while
    // holding this registry lock (the same rule as retirement and the completion ledger).
    drop(removed);
}

/// Atomically withdraw the content of a streamed backing: its `StreamedState` and native
/// backing leave the registry together, but only when `backing` is a streamed backing (has
/// a `StreamedState`); other backings are untouched. The `streamed_views` / `streamed_view_of`
/// fallback registration is preserved so lookups keep resolving to the placeholder. In-flight
/// recordings keep the old image through their `Arc` leases; the next producer
/// (`streamed_backing_for`) allocates a fresh image instead of overwriting it. Never waits on
/// the GPU. The removed `Arc` is dropped after the registry lock and the existing retirement
/// observer is notified, as in `retire_backing`. Returns true when streamed content was removed.
pub fn invalidate_streamed_content(image: usize, backing: usize) -> bool {
    let (had_state, removed) = with_bank(image, |b| {
        if b.streamed.remove(&backing).is_none() {
            return (false, None);
        }
        // Withdraw every ordinary record aliasing this backing first, so ordinary lookups
        // cannot keep resolving the old image. The backing stays in `b.backings` until all
        // detaches are done: record drops then never release the last image under the lock.
        let aliases: Vec<usize> = b.records.iter().filter(|(_, r)| r.backing == backing).map(|(&k, _)| k).collect();
        for rec in aliases {
            detach(b, image, rec, Detach::Orphan);
        }
        b.initial_content.remove(&backing);
        (true, b.backings.remove(&backing))
    });
    if let (Some(native), Some((retire, _))) = (&removed, RETIREMENT_OBSERVERS.get()) {
        retire(image, backing, native.image.image);
    }
    drop(removed);
    had_state
}

/// Registry-coherent snapshot: the native backing and its state read in ONE registry closure.
fn streamed_snapshot(image: usize, backing: usize) -> Option<(Arc<NativeBacking>, StreamedState)> {
    with_bank(image, |b| Some((b.backings.get(&backing)?.clone(), *b.streamed.get(&backing)?)))
}

/// The sampled view of `native` over the levels `state` makes resident and uploaded, memoized
/// per `first_mip` on the image (at most `mips` views per image, however often the resident
/// range oscillates). Uses only the given snapshot and never re-resolves the registry for
/// the lease; `state.view` is ignored as possibly stale and is refreshed afterwards only
/// if the registered backing is still this one and its levels still match.
fn streamed_view_for_snapshot(
    image: usize, backing: usize, native: &Arc<NativeBacking>, state: &StreamedState,
) -> Result<Option<(vk::ImageView, vk::ImageSubresourceRange, vk::ImageViewType)>> {
    let img = &native.image;
    let levels = state.sampled_levels(img.mips);
    if !state.valid || levels.is_empty() {
        return Ok(None);
    }
    let range = vk::ImageSubresourceRange {
        aspect_mask: vk::ImageAspectFlags::COLOR,
        base_mip_level: levels.start,
        level_count: levels.end - levels.start,
        base_array_layer: 0,
        layer_count: img.layers,
    };
    let Some(shape) = PlaceholderShape::of(&native.desc) else { return Ok(None) };
    // The suffix cache belongs to this immutable image. Its shape stays the
    // same across cache hits, even if the title record is since republished.
    let view_type = shape.view_type();
    let view = {
        // Create and cache under one lock: concurrent callers of the same suffix share a view.
        let mut cache = img.streamed_sampled_views.lock().unwrap();
        match cache.get(&levels.start) {
            Some(&view) => view,
            None => {
                let r = ViewRange { view_type, first_mip: levels.start, mips: levels.end - levels.start, first_layer: 0, layers: img.layers };
                let Some((view, _)) = make_view(img, r, Role::Sampled, None)? else { return Ok(None) };
                cache.insert(levels.start, view);
                view
            }
        }
    };
    with_bank(image, |b| {
        if b.backings.get(&backing).is_some_and(|n| Arc::ptr_eq(n, native)) {
            if let Some(s) = b.streamed.get_mut(&backing) {
                if s.valid && s.sampled_levels(img.mips) == levels {
                    s.view = view;
                }
            }
        }
    });
    Ok(Some((view, range, view_type)))
}

/// r172: the sampled view of a streamed backing over its resident, uploaded levels
/// (`VkImageSubresourceRange` base = max(D, first uploaded level), count = mips - base, all
/// layers). The never-written levels below it stay in VK_IMAGE_LAYOUT_UNDEFINED and are not
/// reachable through this view (layout is per subresource; a descriptor's layout covers only
/// the subresources accessible from its view). `None`: no native image, content invalid, or
/// no resident uploaded level.
///
/// The result is a coherent snapshot of the native backing and its state taken in one registry
/// read, but the raw handles carry NO ownership: nothing keeps the image alive after the call.
/// A concurrent retirement may destroy it once the last lease drops. A consumer that records
/// the view must hold the image lease, which only `streamed_binding` returns.
pub fn streamed_sampled_view(image: usize, backing: usize) -> Result<Option<(vk::ImageView, vk::Format, vk::ImageSubresourceRange)>> {
    let Some((native, state)) = streamed_snapshot(image, backing) else { return Ok(None) };
    Ok(streamed_view_for_snapshot(image, backing, &native, &state)?.map(|(view, range, _)| (view, native.image.format, range)))
}

// ------------------------------------------------ streamed texture consumers and placeholders

/// View shape a sampled slot expects of a texture description (the stock sampled view takes its
/// dimension from the backing's kind and layer count, `CreateSampledTextureView` 01BCA490).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PlaceholderShape {
    D2,
    D2Array,
    Cube,
    D3,
}

impl PlaceholderShape {
    /// `None`: a shape no native streamed view serves (1D, multisampled, cube arrays).
    pub fn of(d: &Desc) -> Option<Self> {
        if d.samples != 0 {
            return None;
        }
        match (d.kind, d.cnt.max(1)) {
            (1, 1) => Some(Self::D2),
            (1, _) => Some(Self::D2Array),
            (2, 6) => Some(Self::Cube),
            (3, _) => Some(Self::D3),
            _ => None,
        }
    }

    pub fn view_type(self) -> vk::ImageViewType {
        match self {
            Self::D2 => vk::ImageViewType::TYPE_2D,
            Self::D2Array => vk::ImageViewType::TYPE_2D_ARRAY,
            Self::Cube => vk::ImageViewType::CUBE,
            Self::D3 => vk::ImageViewType::TYPE_3D,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::D2 => "2D",
            Self::D2Array => "2D array",
            Self::Cube => "cube",
            Self::D3 => "3D",
        }
    }

    /// Description of the placeholder image of this shape (RGBA8, one level).
    fn desc(self) -> Desc {
        let edge = PLACEHOLDER_EDGE as u16;
        let (kind, cnt) = match self {
            Self::D2 | Self::D2Array => (1, 1),
            Self::Cube => (2, 6),
            Self::D3 => (3, edge),
        };
        Desc { w: edge, h: edge, cnt, kind, fmt: 0x1c, tile: 0, samples: 0, mips: 1, f11: 0, f13: 0 }
    }
}

/// Edge of the placeholder images and of one checker cell, in texels.
pub const PLACEHOLDER_EDGE: u32 = 16;
pub const PLACEHOLDER_CELL: u32 = 4;
/// Owner tags of streamed bindings (`NativeBinding::Image::owner`).
pub const STREAMED_OWNER: &str = "streamed-texture";
pub const PLACEHOLDER_OWNER: &str = "placeholder-texture";
/// Placeholder log lines per run; later assets are counted only (`placeholder_counts`).
const PLACEHOLDER_LOG_LINES: u64 = 256;

/// Tight RGBA8 texels of the placeholder: magenta / black checkerboard, `slices` slices (array
/// layers, cube faces or depth) of `edge` x `edge`, cells of `cell` texels in all three axes.
pub fn placeholder_checkerboard(edge: u32, cell: u32, slices: u32) -> Vec<u8> {
    let cell = cell.max(1);
    let mut out = Vec::with_capacity((edge * edge * slices * 4) as usize);
    for z in 0..slices {
        for y in 0..edge {
            for x in 0..edge {
                let magenta = (x / cell + y / cell + z / cell) % 2 == 0;
                out.extend_from_slice(if magenta { &[0xFF, 0x00, 0xFF, 0xFF] } else { &[0x00, 0x00, 0x00, 0xFF] });
            }
        }
    }
    out
}

struct Placeholder {
    image: Arc<NativeImage>,
    view: vk::ImageView,
}

/// A streamed backing's embedded sampled view record, as registered at 0133FEE0.
#[derive(Clone, Debug)]
struct StreamedView {
    backing: usize,
    desc: Desc,
    /// Exact live descriptor address published with this embedded view.
    descriptor: Option<usize>,
    /// Why the native owner holds no texels for this texture (`None`: served).
    unserved: Option<Arc<str>>,
}

static PLACEHOLDER_ASSETS: AtomicU64 = AtomicU64::new(0);
static PLACEHOLDER_BINDS: AtomicU64 = AtomicU64::new(0);
static STREAMED_BINDS: AtomicU64 = AtomicU64::new(0);

/// (distinct textures that were given a placeholder, placeholder binds, real streamed binds).
pub fn placeholder_counts() -> (u64, u64, u64) {
    (PLACEHOLDER_ASSETS.load(Ordering::Relaxed), PLACEHOLDER_BINDS.load(Ordering::Relaxed), STREAMED_BINDS.load(Ordering::Relaxed))
}

fn embedded_descriptor(view: usize) -> Option<usize> {
    let mut bytes = [0; 8];
    sv_core::startup_title_memory::read_title_memory(view.checked_add(0x18)? as *const u8, &mut bytes).ok()?;
    Some(usize::from_le_bytes(bytes)).filter(|&token| token != 0)
}

/// Recover unique, exact streamed T32 owners for one material bank.
/// Never search by the truncated ID of a dictionary handle.
pub fn streamed_descriptors(image: usize, tokens: &[usize]) -> HashMap<usize, Option<(usize, usize)>> {
    let wanted: std::collections::HashSet<_> = tokens.iter().copied().collect();
    with_bank(image, |bank| {
        let mut found = HashMap::new();
        for (&view, entry) in &bank.streamed_views {
            let Some(token) = entry.descriptor else { continue };
            if wanted.contains(&token) {
                found.entry(token).and_modify(|v| *v = None).or_insert(Some((entry.backing, view)));
            }
        }
        found
    })
}

#[cfg(test)]
#[test]
fn streamed_descriptors_require_unique_exact_publications() {
    let image = 0x5701_9209;
    let desc = PlaceholderShape::D2.desc();
    let mut records = [[0usize; 4]; 3];
    let token = 0x2400usize;
    records[0][3] = token;
    records[1][3] = token;
    records[2][3] = token + 32;
    let [a, b, c] = records.each_ref().map(|record| record.as_ptr() as usize);
    streamed_register_view(image, 0x1000, a, &desc, None);
    assert_eq!(streamed_descriptors(image, &[token])[&token], Some((0x1000, a)));
    streamed_register_view(image, 0x2000, b, &desc, None);
    assert_eq!(streamed_descriptors(image, &[token])[&token], None);
    streamed_register_view(image, 0x2000, c, &desc, None);
    let found = streamed_descriptors(image, &[token, token+32]);
    assert_eq!(found[&token], Some((0x1000, a)));
    assert_eq!(found[&(token+32)], Some((0x2000, c)));
    assert!(streamed_descriptors(image, &[token+1]).is_empty());
    with_bank(image, |bank| {
        bank.streamed_views.clear();
        bank.streamed_view_of.clear();
    });
}

/// Register (or refresh) the embedded sampled view `view` of streamed backing `backing`.
/// `unserved` names why its texels are not in a native image; `None` after a served call.
pub(crate) fn streamed_register_view(image: usize, backing: usize, view: usize, desc: &Desc, unserved: Option<String>) {
    if view == 0 {
        return;
    }
    let descriptor = embedded_descriptor(view);
    with_bank(image, |b| {
        if let Some(old) = b.streamed_view_of.insert(backing, view) {
            if old != view {
                b.streamed_views.remove(&old);
            }
        }
        b.streamed_views.insert(view, StreamedView { backing, descriptor, desc: *desc, unserved: unserved.map(Arc::from) });
    });
}

/// Create the placeholder image of `shape` once per title image (called from the 0133FEE0
/// hook, where streamed uploads are already made; never from a bind inside a recording).
/// `Ok(false)`: the device or the uploader cannot provide it (logged once per shape).
pub(crate) fn ensure_placeholder(image: usize, shape: PlaceholderShape) -> Result<bool> {
    if with_bank(image, |b| b.placeholders.contains_key(&shape)) {
        return Ok(true);
    }
    let Some(upload) = streamed_upload() else { return Ok(false) };
    let desc = shape.desc();
    let created = with_startup_device(|inst, phys, dev| {
        make_sampled_image_on_device(inst, phys, dev, &desc, vk::Format::R8G8B8A8_UNORM, vk::ComponentMapping::default())
    })?;
    let native = match created {
        Ok(native) => Arc::new(native),
        Err(reason) => {
            sv_core::startup_guard_log::observe_once("placeholder texture unavailable", shape as u64, || format!("{} placeholder: {reason}", shape.name()));
            return Ok(false);
        }
    };
    let slices = native.layers * native.extent.depth;
    upload(image, &native, 0, &[placeholder_checkerboard(PLACEHOLDER_EDGE, PLACEHOLDER_CELL, slices)], true)
        .with_context(|| format!("{} placeholder texture upload", shape.name()))?;
    let range = ViewRange { view_type: shape.view_type(), first_mip: 0, mips: 1, first_layer: 0, layers: native.layers };
    let Some((view, _)) = make_view(&native, range, Role::Sampled, None)? else { return Ok(false) };
    let fresh = with_bank(image, |b| {
        if b.placeholders.contains_key(&shape) {
            return false;
        }
        b.placeholders.insert(shape, Placeholder { image: native.clone(), view });
        true
    });
    if fresh {
        sv_core::startup_guard_log::log_now(&format!(
            "SkylineVice placeholder texture ready: {} {PLACEHOLDER_EDGE}x{PLACEHOLDER_EDGE} magenta/black checkerboard",
            shape.name()
        ));
    }
    Ok(true)
}

/// Native image behind the embedded sampled view record of a streamed backing.
pub struct StreamedBinding {
    pub view: vk::ImageView,
    pub format: vk::Format,
    pub image: Arc<NativeImage>,
    pub range: vk::ImageSubresourceRange,
    /// The checkerboard stands in for texels the native owner does not hold.
    pub placeholder: bool,
    /// Loader-owned failure explanation; absent for a real resident binding.
    pub placeholder_reason: Option<Arc<str>>,
}

/// Consumer lookup by engine object identity: `record` is the embedded sampled view record of
/// a streamed backing (registered at 0133FEE0). Served texture: its native image over the
/// resident uploaded levels. Texture whose texels are not held natively (format, kind or layout
/// not served, levels not resident, pages released): the placeholder of the same view shape,
/// with one log line per texture. `None`: not a streamed view record, or no placeholder exists
/// for the shape (the record stays a stock view for the caller).
pub fn streamed_binding(image: usize, record: usize) -> Result<Option<StreamedBinding>> {
    Ok(streamed_binding_typed(image, record)?.map(|(binding, _)| binding))
}

/// Return the created view's type and lease from the same streamed snapshot.
/// Embedded records do not occupy the ordinary texfamily token table.
pub(crate) fn streamed_binding_typed(image: usize, record: usize) -> Result<Option<(StreamedBinding, vk::ImageViewType)>> {
    let Some((entry, snapshot)) = streamed_binding_snapshot(image, record) else { return Ok(None) };
    streamed_binding_finish_typed(image, entry, snapshot, true)
}

/// The entity helper owns a bounded diagnostic budget. Do not also grow the
/// legacy per-backing log set or emit a second line for its lookups.
pub(crate) fn streamed_binding_quiet(image: usize, record: usize) -> Result<Option<StreamedBinding>> {
    let Some((entry, snapshot)) = streamed_binding_snapshot(image, record) else { return Ok(None) };
    streamed_binding_finish(image, entry, snapshot, false)
}

/// Atomic lookup half: the view record entry plus the backing and state, all read in ONE
/// registry closure (one generation).
fn streamed_binding_snapshot(image: usize, record: usize) -> Option<(StreamedView, Option<(Arc<NativeBacking>, StreamedState)>)> {
    with_bank(image, |b| {
        let entry = b.streamed_views.get(&record).cloned()?;
        let snapshot = b.backings.get(&entry.backing).cloned().zip(b.streamed.get(&entry.backing).copied());
        Some((entry, snapshot))
    })
}

/// Failure-only comparison of the producer publication with the current
/// title record. Neither snapshot supplies a substitute image or view.
pub fn streamed_view_diagnostic(image: usize, record: usize) -> Option<String> {
    let (entry, snapshot) = streamed_binding_snapshot(image, record)?;
    let mut raw = [0; 0x80];
    let live = sv_core::startup_title_memory::read_title_memory(entry.backing as *const u8, &mut raw)
        .map(|()| {
            let r = crate::startup_streamed_texture::StreamedRecord::decode(&raw);
            format!("view={:#x} desc={:?} data={:#x} flags={:#x}", r.inline_view, r.desc, r.data, r.flags)
        }).unwrap_or_else(|e| format!("{e:#}"));
    let resident = snapshot.map(|(_, state)| (state.valid, state.dropped_levels));
    Some(format!("stream publication backing={:#x} desc={:?} resident(valid,dropped)={resident:?} live {live}",
        entry.backing, entry.desc))
}

fn streamed_binding_finish(
    image: usize, entry: StreamedView, snapshot: Option<(Arc<NativeBacking>, StreamedState)>, log_placeholder: bool,
) -> Result<Option<StreamedBinding>> {
    Ok(streamed_binding_finish_typed(image, entry, snapshot, log_placeholder)?.map(|(binding, _)| binding))
}

/// Finalization half: builds view, range and lease from exactly the given snapshot, with no
/// further registry read for the real binding.
fn streamed_binding_finish_typed(
    image: usize, entry: StreamedView, snapshot: Option<(Arc<NativeBacking>, StreamedState)>, log_placeholder: bool,
) -> Result<Option<(StreamedBinding, vk::ImageViewType)>> {
    if entry.unserved.is_none() {
        if let Some((native, state)) = &snapshot {
            if let Some((view, range, view_type)) = streamed_view_for_snapshot(image, entry.backing, native, state)? {
                STREAMED_BINDS.fetch_add(1, Ordering::Relaxed);
                return Ok(Some((StreamedBinding {
                    view, format: native.image.format, image: native.image.clone(), range,
                    placeholder: false, placeholder_reason: None,
                }, view_type)));
            }
        }
    }
    let Some(shape) = PlaceholderShape::of(&entry.desc) else { return Ok(None) };
    let (placeholder, first) = with_bank(image, |b| {
        let p = b.placeholders.get(&shape).map(|p| (p.image.clone(), p.view));
        let first = log_placeholder && p.is_some() && b.placeholder_logged.insert(entry.backing);
        (p, first)
    });
    let Some((native, view)) = placeholder else { return Ok(None) };
    PLACEHOLDER_BINDS.fetch_add(1, Ordering::Relaxed);
    if first {
        let n = PLACEHOLDER_ASSETS.fetch_add(1, Ordering::Relaxed) + 1;
        if n <= PLACEHOLDER_LOG_LINES {
            let d = &entry.desc;
            let why = entry.unserved.as_deref().unwrap_or("no resident uploaded level");
            sv_core::startup_guard_log::log_now(&format!(
                "SkylineVice PLACEHOLDER: texture {:#x} (fmt {:#x} kind {} {}x{}x{} mips {}) not loaded: {why}; using the {} checkerboard",
                entry.backing, d.fmt, d.kind, d.w, d.h, d.cnt, d.mips, shape.name()
            ));
        }
        if n == PLACEHOLDER_LOG_LINES {
            sv_core::startup_guard_log::log_now("SkylineVice PLACEHOLDER: further textures are counted, not logged");
        }
    }
    let range = vk::ImageSubresourceRange {
        aspect_mask: vk::ImageAspectFlags::COLOR,
        base_mip_level: 0,
        level_count: 1,
        base_array_layer: 0,
        layer_count: native.layers,
    };
    Ok(Some((StreamedBinding {
        view, format: native.format, image: native, range, placeholder: true,
        placeholder_reason: Some(entry.unserved.unwrap_or_else(|| Arc::from("no resident uploaded level"))),
    }, shape.view_type())))
}

/// Test-only: a streamed state without a native image (registry lifecycle tests are GPU-free).
#[cfg(test)]
pub(crate) fn streamed_insert_state(image: usize, backing: usize, state: StreamedState) {
    with_bank(image, |b| {
        b.streamed.insert(backing, state);
    });
}

/// Update the state of a registered streamed backing; false when it has none.
pub(crate) fn streamed_update(image: usize, backing: usize, f: impl FnOnce(&mut StreamedState)) -> bool {
    with_bank(image, |b| b.streamed.get_mut(&backing).map(f).is_some())
}

static BANKS: Mutex<Option<HashMap<usize, Bank>>> = Mutex::new(None);
static GENERATION: AtomicU64 = AtomicU64::new(1);
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn with_bank<T>(image: usize, f: impl FnOnce(&mut Bank) -> T) -> T {
    let mut g = BANKS.lock().unwrap();
    f(g.get_or_insert_with(HashMap::new).entry(image).or_default())
}

impl Bank {
    fn acquire_sampled_view(&self, record: usize, expected_backing: Option<usize>) -> Result<OwnedSampledView> {
        let r = self.records.get(&record).context("sampled read: native record unavailable")?;
        if let Some(expected) = expected_backing {
            ensure!(r.backing == expected, "sampled read: record/backing mismatch");
        }
        let backing = self.backings.get(&r.backing).context("sampled read: native backing unavailable")?;
        ensure!(r.role == Role::Sampled && !r.image.depth
            && r.image.usage.contains(vk::ImageUsageFlags::SAMPLED)
            && Arc::ptr_eq(&r.image, &backing.image) && r.generation == backing.generation,
            "sampled read: role or backing generation mismatch");
        ensure!(r.view != vk::ImageView::null() && r.range.mips > 0 && r.range.layers > 0
            && r.range.first_mip.checked_add(r.range.mips).is_some_and(|end| end <= r.image.mips)
            && r.range.first_layer.checked_add(r.range.layers).is_some_and(|end| end <= r.image.layers),
            "sampled read: invalid view range");
        Ok(OwnedSampledView { backing_key: r.backing, backing: backing.clone(), view: r.view,
            view_generation: r.read_generation, format: r.format, range: r.range })
    }

    fn acquire_sampled_read(&self, record: usize, expected_backing: usize) -> Result<OwnedSampledRead> {
        let sampled = self.acquire_sampled_view(record, Some(expected_backing))?;
        let content = *self.initial_content.get(&expected_backing)
            .context("sampled read: tracked content upload unavailable")?;
        ensure!(content.backing_generation == sampled.backing_generation(),
            "sampled read: stale content publication");
        Ok(OwnedSampledRead { sampled, content })
    }
}

/// Lease the registered sampled view without requiring an initial upload.
/// With no expected backing, the bank record supplies the backing key.
/// GPU-produced images still require a producer dependency before sampling.
pub fn acquire_sampled_view(image: usize, record: usize, expected_backing: Option<usize>) -> Result<OwnedSampledView> {
    with_bank(image, |b| b.acquire_sampled_view(record, expected_backing))
}

/// Acquire inside the existing bank lock while the caller owns its real CPU
/// publication borrow. The returned initial-upload dependency is queued, never
/// synchronously waited here. Only the primary recording consumes this image.
pub fn acquire_sampled_read(image: usize, record: usize, expected_backing: usize) -> Result<OwnedSampledRead> {
    with_bank(image, |b| b.acquire_sampled_read(record, expected_backing))
}

/// A later CPU writer withdraws initial-content admission before exposing its
/// staging span. Already captured leases remain alive; ordering that later write
/// with their actual recordings is still the recording owner's responsibility.
fn invalidate_initial_content(image: usize, backing: usize) {
    with_bank(image, |b| { b.initial_content.remove(&backing); });
}

pub fn resolve_backing(image: usize, backing: usize) -> Option<Arc<NativeBacking>> {
    with_bank(image, |b| b.backings.get(&backing).cloned())
}

// Each sibling covers one mip and one layer of one immutable image generation.
#[derive(Default)]
struct StencilSamples(Mutex<HashMap<(u32, u32), vk::ImageView>>);

impl StencilSamples {
    fn get_or_create(
        &self,
        range: vk::ImageSubresourceRange,
        owned: &Mutex<Vec<vk::ImageView>>,
        create: impl FnOnce() -> Result<vk::ImageView>,
    ) -> Result<vk::ImageView> {
        let key = (range.base_mip_level, range.base_array_layer);
        let mut samples = self.0.lock().map_err(|_| anyhow::anyhow!("stencil sample cache poisoned"))?;
        if let Some(&view) = samples.get(&key) {
            return Ok(view);
        }
        let mut views = owned.lock().map_err(|_| anyhow::anyhow!("texfamily view list poisoned"))?;
        let view = create()?;
        views.push(view);
        samples.insert(key, view);
        Ok(view)
    }
}

fn stencil_range(r: ViewRange, mips: u32, layers: u32) -> Result<vk::ImageSubresourceRange> {
    ensure!(
        r.view_type == vk::ImageViewType::TYPE_2D && r.mips == 1 && r.layers == 1
            && r.first_mip < mips && r.first_layer < layers,
        "invalid stencil sample range {r:?} for {mips} mips and {layers} layers"
    );
    Ok(vk::ImageSubresourceRange::default()
        .aspect_mask(vk::ImageAspectFlags::STENCIL)
        .base_mip_level(r.first_mip)
        .level_count(1)
        .base_array_layer(r.first_layer)
        .layer_count(1))
}

/// The reconstruction stencil selector (0D6FABF8, semantic AAB0CCB1) reads
/// integer bits from the same subresource as the ordinary sampled depth view.
/// Select it only at a proven stencil consumer. Retain the returned image
/// through completion, including after the engine retires the source record.
pub fn resolve_stencil_sample(
    image: usize,
    record: usize,
) -> Result<Option<(usize, vk::ImageView, Arc<NativeImage>, vk::ImageSubresourceRange)>> {
    let snapshot = with_bank(image, |bank| -> Result<_> {
        let Some(r) = bank.records.get(&record) else { return Ok(None) };
        let backing = bank.backings.get(&r.backing).context("stencil sample missing native backing")?;
        let img = &r.image;
        ensure!(
            r.backing != 0 && Arc::ptr_eq(img, &backing.image) && r.generation == backing.generation,
            "stencil record {record:#x} backing {:#x} generation mismatch", r.backing
        );
        ensure!(
            r.role == Role::Sampled && r.view != vk::ImageView::null() && img.image != vk::Image::null()
                && img.depth && img.format == vk::Format::D32_SFLOAT_S8_UINT && r.format == img.format
                && img.usage.contains(vk::ImageUsageFlags::SAMPLED)
                && img.extent.width != 0 && img.extent.height != 0 && img.extent.depth == 1,
            "stencil record {record:#x} expected sampled D32S8 depth, got {:?} {:?} on {:?} {:?}",
            r.role, r.format, img.format, img.usage
        );
        let range = stencil_range(r.range, img.mips, img.layers)?;
        Ok(Some((r.backing, img.clone(), range)))
    })?;
    let Some((backing, img, range)) = snapshot else { return Ok(None) };
    // The image lease covers Vulkan creation outside the publication lock.
    let cache = img.stencil_samples.get_or_init(Box::default);
    let view = cache.get_or_create(range, &img.views, || {
        let mut usage = vk::ImageViewUsageCreateInfo::default().usage(vk::ImageUsageFlags::SAMPLED);
        let info = vk::ImageViewCreateInfo::default()
            .image(img.image)
            .view_type(vk::ImageViewType::TYPE_2D)
            .format(img.format)
            .components(vk::ComponentMapping::default())
            .subresource_range(range)
            .push_next(&mut usage);
        unsafe { img.dev.create_image_view(&info, None) }
            .with_context(|| format!("create stencil sibling for texfamily record {record:#x}"))
    })?;
    Ok(Some((backing, view, img, range)))
}

/// Lookup for native consumers: the Vulkan view behind a guest view record (`+24` token owner).
pub fn resolve_view(image: usize, record: usize) -> Option<(Role, vk::ImageView, Arc<NativeImage>, vk::ImageSubresourceRange)> {
    resolve_view_with_format(image, record).map(|(role, view, _, img, range)| (role, view, img, range))
}

pub fn resolve_view_with_format(image: usize, record: usize) -> Option<(Role, vk::ImageView, vk::Format, Arc<NativeImage>, vk::ImageSubresourceRange)> {
    with_bank(image, |b| {
        b.records.get(&record).map(|r| {
            let aspect = view_aspect(r.image.depth, r.role, r.format);
            (
                r.role,
                r.view,
                r.format,
                r.image.clone(),
                vk::ImageSubresourceRange {
                    aspect_mask: aspect,
                    base_mip_level: r.range.first_mip,
                    level_count: r.range.mips,
                    base_array_layer: r.range.first_layer,
                    layer_count: r.range.layers,
                },
            )
        })
    })
}
/// Token-keyed lookup for native consumers that only hold the guest `+24` token (AGC bind /
/// SetRenderTarget providers, the txd reader guards): returns (image base, record, backing, view).
pub fn resolve_token(token: usize) -> Option<(usize, usize, usize, Role, vk::ImageView, Arc<NativeImage>, vk::ImageSubresourceRange)> {
    resolve_token_with_format(token).map(|(image, record, backing, role, view, _, img, range)|
        (image, record, backing, role, view, img, range))
}

// Do not label a mutable attachment with its backing image format.
pub fn resolve_token_with_format(token: usize) -> Option<(usize, usize, usize, Role, vk::ImageView, vk::Format, Arc<NativeImage>, vk::ImageSubresourceRange)> {
    let (image, record, backing) = owner_of_token(token)?;
    let (role, view, format, img, range) = resolve_view_with_format(image, record)?;
    Some((image, record, backing, role, view, format, img, range))
}
/// Registry state of a texture alias pool slot (never dereferenced).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SlotState {
    /// (image base, record, backing): the record's live native view.
    Live(usize, usize, usize),
    /// (image base, record): the native view was retired; the engine record still holds the slot.
    Orphan(usize, usize),
    None,
}

fn slot_state(token: usize) -> SlotState {
    if token == 0 || token % heap::SLOT_BYTES != 0 {
        return SlotState::None;
    }
    let g = BANKS.lock().unwrap_or_else(|e| e.into_inner());
    let Some(banks) = g.as_ref() else { return SlotState::None };
    for (&image, bank) in banks.iter() {
        if let Some(o) = bank.slots.live(token) {
            if let Some(r) = bank.records.get(&o.record).filter(|r| r.slot == token) {
                return SlotState::Live(image, o.record, r.backing);
            }
        }
        if let Some(o) = bank.slots.orphan(token) {
            return SlotState::Orphan(image, o.record);
        }
    }
    SlotState::None
}

/// (image base, record address, backing address) owning a live native slot, else None. O(1) per
/// title image: the registry is keyed by slot address.
pub fn owner_of_token(token: usize) -> Option<(usize, usize, usize)> {
    match slot_state(token) {
        SlotState::Live(image, rec, backing) => Some((image, rec, backing)),
        _ => None,
    }
}

/// The slot record `rec` publishes and its heap index, if `rec` has a live native view.
pub fn slot_of_record(image: usize, rec: usize) -> Option<(usize, u32)> {
    with_bank(image, |b| b.records.get(&rec).map(|r| (r.slot, r.index)))
}

/// Dense stock heap index (`(view+0x18 - [0E7911F8]) >> 5`) of a native view record, for binders
/// that index the bindless set (`startup_bindless_heap::bindless_set`).
pub fn heap_index_of(view_record: usize) -> Option<u32> {
    let g = BANKS.lock().unwrap_or_else(|e| e.into_inner());
    g.as_ref()?.values().find_map(|b| b.records.get(&view_record).map(|r| r.index))
}

/// The Vulkan view type of a native record's view.
pub fn view_type_of(image: usize, rec: usize) -> Option<vk::ImageViewType> {
    with_bank(image, |b| b.records.get(&rec).map(|r| r.range.view_type))
}
/// Guard contract for `skylinevice_txd_view_edge`: None = not a texfamily token (txd/stock rules
/// apply); Some(1) = live native token matching (backing, record) (op 1 retires record + backing);
/// Some(-1) = stale/inconsistent (focused trap). Reads (op 0) answer 1, which the guard thunk
/// turns into the focused UD2 until a native binder is wired through `resolve_token`.
pub fn txd_guard(texture: usize, auxiliary: usize, token: usize, operation: u32) -> Option<i32> {
    let token_only = texture == 0 && auxiliary == 0;
    match slot_state(token) {
        SlotState::Live(image, rec, backing) => {
            if !token_only && (texture != backing || auxiliary != rec) {
                return Some(-1);
            }
            if operation == 1 {
                // Answer 1 makes the thunk skip the stock pool release: the slot goes back to the
                // pool here, through the stock push, exactly once.
                with_bank(image, |b| detach(b, image, rec, Detach::Release));
                retire_backing(image, backing);
            }
            Some(1)
        }
        // Retired native views keep their slot until the record word is released, so a stale
        // reader traps instead of reading a token header as a console T#. At the destructor (op 1)
        // the cut at 002F2490 may already have retired the backing: the slot is released here
        // (the thunk skips the stock pool release on answer 1).
        SlotState::Orphan(image, rec) => Some(if operation == 1 {
            if token_only || auxiliary == rec {
                with_bank(image, |b| detach(b, image, rec, Detach::Release));
            }
            1
        } else {
            -1
        }),
        SlotState::None => None,
    }
}
pub fn resolve_state(image: usize, backing: usize) -> Option<Vec<u32>> {
    with_bank(image, |b| b.states.get(&backing).map(|s| s.states.clone()))
}
pub fn is_token(ptr: usize) -> bool {
    ptr != 0 && unsafe { rd::<u32>(ptr) } == TOKEN_MAGIC
}

// Shared-crate owners invalidate upload and binding state; isolated fixtures
// can exercise this registry without pulling in the frame and UI modules.
type RetirementObservers = (fn(usize, usize, vk::Image), fn(usize));
static RETIREMENT_OBSERVERS: OnceLock<RetirementObservers> = OnceLock::new();

pub fn register_retirement_observers(
    backing: fn(usize, usize, vk::Image),
    image: fn(usize),
) {
    RETIREMENT_OBSERVERS.get_or_init(|| (backing, image));
}

// Upload owners share the reader's layout ledger, without requiring it in standalone fixtures.
type UploadLayout = fn(usize, vk::Image) -> Result<Option<vk::ImageLayout>>;
type UploadPublish = fn(usize, vk::Image, Option<vk::ImageLayout>) -> Result<()>;
static UPLOAD_OBSERVERS: OnceLock<(UploadLayout, UploadPublish)> = OnceLock::new();

// The standalone primitive fixture can supply a CPU witness instead of a renderer queue.
type InitialUpload = fn(usize, &Arc<NativeImage>, usize, usize) -> Result<()>;
static INITIAL_UPLOAD: OnceLock<InitialUpload> = OnceLock::new();

/// Successful queue submission, not completion. The opaque point is minted only
/// by the upload queue. Legacy callbacks deliberately cannot create readiness.
pub type TrackedInitialUpload = fn(usize, &Arc<NativeImage>, usize, usize) -> Result<sv_vkcore::vk_upload_ring::UploadPoint>;
static TRACKED_INITIAL_UPLOAD: OnceLock<TrackedInitialUpload> = OnceLock::new();
pub fn register_tracked_initial_upload(upload: TrackedInitialUpload) {
    TRACKED_INITIAL_UPLOAD.get_or_init(|| upload);
}

pub fn register_initial_upload(upload: InitialUpload) {
    INITIAL_UPLOAD.get_or_init(|| upload);
}

// r205: the WindNew (032A3F10) and curve-table (03C582D0) per-return lanes are gone; both are the
// shared seed rule of `seed_contract`. Evidence kept for the volume case: the producer writes its
// rounded grid dimensions at 032A4090..032A40AD, allocates and zeros W*H*D*8 bytes at
// 032A412F..032A41AB and describes exactly that span at 032A41BF..032A41E7 (no alternate rows, no
// borrowed storage). Stock derives source pitches from the description at 02253D90 (kind-3 arm
// 022540C0 reads desc+4 as Z): row = W*bpe, slice = row*H, one mip, one array layer. 01BCDAF3
// skips the copy on a null source. The immediate 01BC9780 consumer (032A42AF/032A42B4) publishes
// the full view as type 10.

/// CPU initial-data contract of `ConfigureRetailTextureBackingAndLayout` (`01BCC4E0`), as every
/// seeding producer fills it: `cfg+0` source, `cfg+8` source capacity, `cfg+0x10/+0x18` (borrowed
/// storage address/span) zero, and the tail words `cfg+0x20` (dword) / `cfg+0x24` (byte) zero.
/// Stock copies the source into the console layout of the backing; the native owner uploads the
/// same bytes into the Vulkan image. r225: the seed is the whole tight mip chain (layer-major,
/// levels in order, as `02253D90` reads it; e.g. the mode-2 `im` lanes of 08542170, 128x72 R32F
/// 7 levels = 49128 bytes) or mip 0 alone (one layer or a volume). Admitted for tightly packed
/// colour levels (non-block, non-depth): a 2D image, a packed 3D volume (all Z slices), and (r209) 1D images, 2D
/// arrays and cube / cube arrays with every layer packed in order. The layer order is the stock
/// source-offset rule `02253D90`: `offset = layer * sum(mip sizes) + mip offset`, so with one mip
/// each layer is one tight `W*H*bpe` span after the previous one. Producers verified so far: river
/// seed `0299DC8F` (1x1 fmt 1C, 0x80808080), water surface detail `041D9F8E` (1x1 fmt 1C,
/// 0x00008080, r48-o1), the curve table `03C58479` (16 x rows fmt 0A, rows*128 bytes), the WindNew
/// volumes `032A3F10` (W*H*D*8 bytes) and the 21 engine defaults of `01BC4120` through `01BC7E10`
/// (1x1 2D / 3D fmt 1C/1E/29, 1x1 cube and 2D arrays of 2/6/12 layers, 256x1 1D fmt 1D).
#[derive(Debug, PartialEq, Eq)]
enum Seed {
    /// No CPU seed (cfg null, or source and borrowed address both zero): an empty image.
    Empty,
    /// The console re-described a depth span. Neither its address nor contents belong to the new image.
    IndependentDepth,
    Pixels(CpuPixels),
    /// A seed the owner cannot express; the name of the failed check.
    Refused(&'static str),
}

const SEED_LENGTH_REFUSAL: &str = "seed-length-not-tight-chain-or-mip0-span";

/// (mip-0 span, whole tight chain) of a description in bytes: per level `max(w>>m,1) *
/// max(h>>m,1)` texels, times `max(d>>m,1)` for a volume or the layer count otherwise, in the
/// stock source order of `02253D90` (layer-major, levels in order). Uncompressed formats only.
pub(crate) fn tight_seed_spans(d: &Desc, bpe: u64) -> Option<(u64, u64)> {
    if d.mips == 0 || d.mips > 64 { return None }
    let volume = d.kind == 3;
    let layers = if volume { 1 } else { u64::from(d.cnt.max(1)) };
    let h = if d.kind == 0 { 1 } else { u64::from(d.h) };
    let level = |m: u32| -> Option<u64> {
        let z = if volume { (u64::from(d.cnt) >> m).max(1) } else { 1 };
        (u64::from(d.w) >> m).max(1).checked_mul((h >> m).max(1))?.checked_mul(z)?.checked_mul(bpe)
    };
    let mut per_layer = 0u64;
    for m in 0..u32::from(d.mips) {
        per_layer = per_layer.checked_add(level(m)?)?;
    }
    Some((level(0)?.checked_mul(layers)?, per_layer.checked_mul(layers)?))
}

/// Pure part of [`cpu_seed`]: `cfg` = the first five qwords, `table_entry` = `09E8DC40[fmt-1]`.
fn seed_contract(d: &Desc, cfg: [u64; 5], table_entry: u32) -> Seed {
    backing_seed_contract(d, cfg, table_entry, None)
}

fn backing_seed_contract(d: &Desc, cfg: [u64; 5], table_entry: u32, target_flags: Option<u32>) -> Seed {
    let [source, len, borrowed, span, tail] = cfg;
    // 08CFA6B0 -> 01BC7E10: Scaleform changes the depth footprint, not just the view.
    // The title initializes the new footprint before using it. Never alias the source lease.
    if target_flags == Some(0x48) && d.fmt == 0x14 && borrowed != 0 && span != 0 {
        return Seed::IndependentDepth;
    }
    if source == 0 && borrowed == 0 {
        return Seed::Empty; // stock skips the copy (01BCDAF3) and allocates an empty image
    }
    if borrowed != 0 || span != 0 {
        return Seed::Refused("cfg-borrowed-storage-without-producer-contract");
    }
    // Stock writes exactly through cfg+0x24 (dword +0x20, byte +0x24); bytes above are padding.
    if tail & 0xFF_FFFF_FFFF != 0 {
        return Seed::Refused("cfg-tail-words-nonzero");
    }
    // One mip of a 1D image (h 1), a 2D image or array, a cube or cube array (square faces,
    // whole cubes), or a 3D volume whose Z extent is desc+4.
    let shape = match d.kind {
        0 => d.h == 1 && d.cnt >= 1,
        1 | 3 => d.cnt >= 1,
        2 => d.w == d.h && d.cnt >= 6 && d.cnt % 6 == 0,
        _ => false,
    };
    if !shape || d.mips == 0 || d.samples != 0 {
        return Seed::Refused("seed-not-image-shape");
    }
    if is_depth_class(d) || is_block_compressed(d.fmt) {
        return Seed::Refused("seed-format-class-not-lowered");
    }
    let bpe = bytes_per_element(d.fmt, table_entry) as u64;
    // r225: the whole tight chain (02253D90 source order: per layer, levels 0..n in order), or
    // the mip-0 span alone. Z slices of a volume, or the layers of 1D/2D/cube arrays.
    let Some((mip0, chain)) = tight_seed_spans(d, bpe) else {
        return Seed::Refused("seed-span-overflow");
    };
    // A mip-0-only seed of a layered multi-level image would place layer L at L * mip-0 span,
    // where stock reads it at L * chain: not the same bytes, keep stock.
    let layered = d.kind != 3 && d.cnt > 1;
    // A capacity larger than the description does not initialize its tail.
    // Prefer a complete chain; preserve the exact mip-0-only exception, never
    // infer a partial chain (especially not array layer-major offsets).
    let copied = if len >= chain { chain }
        else if len == mip0 && (d.mips == 1 || !layered) { mip0 }
        else { return Seed::Refused(SEED_LENGTH_REFUSAL) };
    if bpe == 0 || copied == 0 {
        return Seed::Refused(SEED_LENGTH_REFUSAL);
    }
    let (Ok(source), Ok(copied)) = (usize::try_from(source), usize::try_from(copied)) else {
        return Seed::Refused("seed-source-range-overflow");
    };
    if source.checked_add(copied).is_none() || u64::try_from(source).ok().and_then(|s| s.checked_add(len)).is_none() {
        return Seed::Refused("seed-source-range-overflow");
    }
    Seed::Pixels((source, copied))
}

unsafe fn cpu_seed(image: usize, a: &BackingArgs, ret: usize) -> Seed {
    unsafe { backing_cpu_seed(image, a, ret, None) }
}

unsafe fn backing_cpu_seed(image: usize, a: &BackingArgs, ret: usize, target_flags: Option<u32>) -> Seed {
    if a.cfg == 0 {
        return Seed::Empty;
    }
    unsafe {
        let d = read_desc(a.desc);
        let cfg = [rd(a.cfg), rd(a.cfg + 8), rd(a.cfg + 0x10), rd(a.cfg + 0x18), rd(a.cfg + 0x20)];
        let table_entry: u32 = rd(g(image, (*FORMAT_BITS)) + 4 * (d.fmt as usize).wrapping_sub(1));
        let seed = if target_flags.is_some() {
            backing_seed_contract(&d, cfg, table_entry, target_flags)
        } else {
            seed_contract(&d, cfg, table_entry)
        };
        if ret == sv_core::sym!("PrimTexfamilySite06525D08") && is_block_compressed(d.fmt) {
            return dictionary_square_bc_seed(&d, cfg, table_entry);
        }
        seed
    }
}

/// `06525C2D..06525CC4`: the dictionary square fallback zeroes exactly
/// `side² * (selector_stride_bits >> 3)` bytes before initializing mip 0.
/// The zero bytes need no row repack, but never read outside that span.
fn dictionary_square_bc_seed(d: &Desc, cfg: [u64; 5], table_entry: u32) -> Seed {
    let [source, len, borrowed, span, tail] = cfg;
    if borrowed != 0 || span != 0 || tail & 0xFF_FFFF_FFFF != 0
        || d.w == 0 || d.w != d.h || d.kind != 1 || d.mips != 1 || d.cnt != 1 || d.samples != 0
    {
        return Seed::Refused("dictionary-square-bc-description-or-cfg");
    }
    let side = u64::from(d.w);
    let expected = side * side * u64::from(table_entry >> 3);
    if len != expected || (source as usize).checked_add(len as usize).is_none() {
        return Seed::Refused("dictionary-square-bc-source-span");
    }
    if source == 0 {
        return Seed::Empty; // same null-source copy gate as stock
    }
    let tight = side.div_ceil(4).pow(2) * u64::from(bytes_per_element(d.fmt, table_entry));
    if tight == 0 || tight > len {
        return Seed::Refused("dictionary-square-bc-zero-span-too-small");
    }
    Seed::Pixels((source as usize, tight as usize))
}

#[cfg(test)]
mod seed_contract_tests {
    use super::*;

    const ONE: Desc = Desc { w: 1, h: 1, cnt: 1, kind: 1, fmt: 0x1c, tile: 0xff, samples: 0, mips: 1, f11: 0, f13: 0 };

    #[test]
    fn redescribed_scaleform_depth_borrow_allocates_independent_storage() {
        let depth = Desc { w: 113, h: 71, fmt: 0x14, ..ONE };
        let cfg = [0, 0, 0x201000, 0x10000, 0];
        let refused = Seed::Refused("cfg-borrowed-storage-without-producer-contract");
        assert_eq!(backing_seed_contract(&depth, cfg, 32, Some(0x48)), Seed::IndependentDepth);
        assert_eq!(depth_vk(depth.fmt), Some(vk::Format::D32_SFLOAT_S8_UINT));
        assert_eq!(backing_seed_contract(&depth, cfg, 32, Some(0x49)), refused);
        assert_eq!(backing_seed_contract(&ONE, cfg, 32, Some(0x48)), refused);
        assert_eq!(seed_contract(&depth, cfg, 32), refused);
        assert_eq!(backing_seed_contract(&depth, [0, 0, cfg[2], 0, 0], 32, Some(0x48)), refused);
    }

    #[test]
    fn world_curve_capacity_copies_only_initialized_texels() {
        let d = Desc { w: 128, h: 1, cnt: 1, kind: 0, fmt: 0x36,
            tile: 0xff, samples: 0, mips: 1, f11: 0, f13: 0 };
        for (fmt, bits, capacity, footprint) in [(0x36, 16, 0x100, 0x100),
            (0x22, 32, 0x400, 0x200), (0x0a, 64, 0x1000, 0x400)] {
            let d = Desc { fmt, ..d };
            assert_eq!(seed_contract(&d, [0x1000, capacity, 0, 0, 0], bits),
                Seed::Pixels((0x1000, footprint)));
            assert_eq!(seed_contract(&d, [0x1000, footprint as u64 - 1, 0, 0, 0], bits),
                Seed::Refused(SEED_LENGTH_REFUSAL));
            assert!(matches!(seed_contract(&d, [u64::MAX - 16, capacity, 0, 0, 0], bits), Seed::Refused(_)));
            assert!(matches!(seed_contract(&d, [0x1000, capacity, 0x2000, capacity, 0], bits), Seed::Refused(_)));
        }
    }

    #[test]
    fn world_curve_oversized_capacity_never_becomes_a_partial_mip_chain() {
        let d = Desc { w: 8, h: 4, cnt: 2, kind: 1, fmt: 0x1c,
            tile: 0xff, samples: 0, mips: 2, f11: 0, f13: 0 };
        let (mip0, chain) = tight_seed_spans(&d, 4).unwrap();
        assert_eq!(seed_contract(&d, [0x1000, chain + 4096, 0, 0, 0], 32), Seed::Pixels((0x1000, chain as usize)));
        assert_eq!(seed_contract(&d, [0x1000, mip0, 0, 0, 0], 32), Seed::Refused(SEED_LENGTH_REFUSAL));
        assert_eq!(seed_contract(&d, [0x1000, chain - 1, 0, 0, 0], 32), Seed::Refused(SEED_LENGTH_REFUSAL));
        assert_eq!(tight_seed_spans(&Desc { mips: 65, ..d }, 4), None);
    }

    #[test]
    fn water_surface_detail_and_river_seed_texels_are_one_tight_rgba8_texel() {
        // 041D9F4A..041D9F7B: {src, 4, 0, 0, 0 through +0x24}; 09E8DC40[0x1B] = 32 bits.
        assert_eq!(seed_contract(&ONE, [0x1000, 4, 0, 0, 0], 32), Seed::Pixels((0x1000, 4)));
        assert_eq!(seed_contract(&ONE, [0x1000, 4, 0, 0, 0xAB << 40], 32), Seed::Pixels((0x1000, 4)), "padding");
        assert_eq!(seed_contract(&ONE, [0x1000, 3, 0, 0, 0], 32), Seed::Refused(SEED_LENGTH_REFUSAL));
        assert_eq!(seed_contract(&ONE, [0x1000, 4, 0, 0, 1 << 32], 32), Seed::Refused("cfg-tail-words-nonzero"));
        assert_eq!(seed_contract(&ONE, [0x1000, 4, 0x2000, 4, 0], 32),
            Seed::Refused("cfg-borrowed-storage-without-producer-contract"));
        assert_eq!(seed_contract(&ONE, [0, 4, 0, 0, 0], 32), Seed::Empty);
        // r225: a 2x2 two-level image is seeded by its tight chain (16 + 4) or by mip 0 alone.
        let two = Desc { mips: 2, w: 2, h: 2, ..ONE };
        assert_eq!(seed_contract(&two, [0x1000, 20, 0, 0, 0], 32), Seed::Pixels((0x1000, 20)));
        assert_eq!(seed_contract(&two, [0x1000, 16, 0, 0, 0], 32), Seed::Pixels((0x1000, 16)));
        assert_eq!(seed_contract(&two, [0x1000, 18, 0, 0, 0], 32), Seed::Refused(SEED_LENGTH_REFUSAL));
        assert_eq!(seed_contract(&Desc { samples: 1, ..two }, [0x1000, 20, 0, 0, 0], 32),
            Seed::Refused("seed-not-image-shape"));
    }

    // w2-20: no return-specific texture override. Exercise the same shared
    // seed/empty and image/view shape gates as the primitive entry.
    #[test]
    fn row181_river_and_ped_are_generic_texfamily_shapes() {
        let packed = Desc { w: 256, h: 256, fmt: 0x18, ..ONE };
        let cases = [
            (sv_core::sym!("PrimTexfamilySite0299DC94"), ONE, [0x1000, 4, 0, 0, 0], Seed::Pixels((0x1000, 4))),
            (sv_core::sym!("PrimTexfamilySite029A36DE"), ONE, [0x2000, 4, 0, 0, 0], Seed::Pixels((0x2000, 4))),
            (sv_core::sym!("PrimTexfamilySite03867212"), packed, [0; 5], Seed::Empty),
        ];
        let image = 0x1000_0000;
        for (ret, desc, cfg, expect) in cases {
            assert!(return_admitted(image, image + PE + ret), "{ret:08X}");
            assert!(desc_valid(&desc));
            assert_eq!(seed_contract(&desc, cfg, 32), expect);
        }
        assert_eq!(engine_format_to_vk_mapped(packed.fmt, 0).unwrap().format,
                   vk::Format::A2B10G10R10_UNORM_PACK32);
        // 03867246: 09AB0C60 seeds {2, 0, 15, 0}; 03867232/39
        // set the layer count and clear the format/type overrides.
        let mut req = ViewReq { w0: 2, first_mip: 0, mips: 15, first_layer: 0,
            layers: 0xfff, w5: 0, b24: 0, ty: 0, fmt: 0 };
        assert_eq!(vk_view_type(view_type_kind(&packed, req.ty).0), Some(vk::ImageViewType::TYPE_2D));
        assert_eq!(normalize_view_request(&packed, &mut req), (u32::MAX, u16::MAX));
        assert_eq!((req.first_mip, req.mips, req.first_layer, req.layers, req.fmt), (0, 1, 0, 1, 0x18));
    }

    #[test]
    fn dictionary_square_bc_uses_only_the_zero_filled_span() {
        let d = Desc { w: 16, h: 16, fmt: 0x4a, ..ONE };
        assert_eq!(dictionary_square_bc_seed(&d, [0x1000, 256, 0, 0, 0], 8), Seed::Pixels((0x1000, 256)));
        let d = Desc { w: 5, h: 5, ..d };
        assert_eq!(dictionary_square_bc_seed(&d, [0x1000, 25, 0, 0, 0], 8), Seed::Refused("dictionary-square-bc-zero-span-too-small"));
        let d = Desc { fmt: 0x47, ..d };
        assert_eq!(dictionary_square_bc_seed(&d, [0; 5], 4), Seed::Empty);
    }

    #[test]
    fn curve_table_rows_are_tight_rgba16f_rows() {
        // 03C582D0: 16 RGBA16F texels per row, rows rounded to four; cfg {src, rows*128}.
        let d = Desc { w: 16, h: 8, cnt: 1, kind: 1, fmt: 0x0a, tile: 0, samples: 0, mips: 1, f11: 0, f13: 0 };
        assert_eq!(seed_contract(&d, [0x1000, 1024, 0, 0, 0], 64), Seed::Pixels((0x1000, 1024)));
        assert_eq!(seed_contract(&d, [0x1000, 1023, 0, 0, 0], 64), Seed::Refused(SEED_LENGTH_REFUSAL));
    }

    #[test]
    fn wind_volumes_are_the_shared_seed_rule() {
        // 032A4248 class: kind 3, fmt 0x0A (64 bits), W*H*D*8 zeroed bytes, one mip.
        let v = Desc { w: 8, h: 8, cnt: 4, kind: 3, fmt: 0x0a, tile: 0xff, samples: 0, mips: 1, f11: 0, f13: 0 };
        assert_eq!(seed_contract(&v, [0x1000, 8 * 8 * 4 * 8, 0, 0, 0], 64), Seed::Pixels((0x1000, 2048)));
        assert_eq!(seed_contract(&v, [0, 2048, 0, 0, 0], 64), Seed::Empty, "null source: stock skips the copy");
        assert_eq!(seed_contract(&v, [0x1000, 512, 0, 0, 0], 64), Seed::Refused(SEED_LENGTH_REFUSAL));
        // r225: two volume levels: mip 0 alone (2048) or the chain (2048 + 4*4*2*8).
        assert_eq!(seed_contract(&Desc { mips: 2, ..v }, [0x1000, 2048, 0, 0, 0], 64), Seed::Pixels((0x1000, 2048)));
        assert_eq!(seed_contract(&Desc { mips: 2, ..v }, [0x1000, 2304, 0, 0, 0], 64), Seed::Pixels((0x1000, 2304)));
        assert_eq!(seed_contract(&Desc { mips: 2, ..v }, [0x1000, 2560, 0, 0, 0], 64), Seed::Pixels((0x1000, 2304)));
        // A layered two-level array: only the whole chain (4 * (512 + 128)); mip-0 span refused.
        assert_eq!(seed_contract(&Desc { mips: 2, kind: 1, ..v }, [0x1000, 2560, 0, 0, 0], 64), Seed::Pixels((0x1000, 2560)));
        assert_eq!(seed_contract(&Desc { mips: 2, kind: 1, ..v }, [0x1000, 2048, 0, 0, 0], 64), Seed::Refused(SEED_LENGTH_REFUSAL));
        // r209: a 2D array of the same span is the same tight rule over four layers.
        assert_eq!(seed_contract(&Desc { kind: 1, ..v }, [0x1000, 2048, 0, 0, 0], 64), Seed::Pixels((0x1000, 2048)));
        // Cubes need square faces and whole cubes.
        assert_eq!(seed_contract(&Desc { kind: 2, cnt: 6, ..v }, [0x1000, 8 * 8 * 6 * 8, 0, 0, 0], 64),
            Seed::Pixels((0x1000, 3072)));
        assert_eq!(seed_contract(&Desc { kind: 2, cnt: 4, ..v }, [0x1000, 2048, 0, 0, 0], 64),
            Seed::Refused("seed-not-image-shape"));
        assert_eq!(seed_contract(&Desc { kind: 2, cnt: 6, h: 4, ..v }, [0x1000, 8 * 4 * 6 * 8, 0, 0, 0], 64),
            Seed::Refused("seed-not-image-shape"));
        // 1D images are one row.
        assert_eq!(seed_contract(&Desc { kind: 0, h: 2, cnt: 1, ..v }, [0x1000, 128, 0, 0, 0], 64),
            Seed::Refused("seed-not-image-shape"));
    }

    /// r209: the 21 engine defaults of `ConstructInitialAuxiliaryTargetViews` (01BC4120), as the
    /// stock code builds them before `call 01BC7E10` (ELF literals: descriptor dword at +0,
    /// count word at +4, `kind | fmt << 8 | 0xFF << 16` dword at +6, mips byte 1 at +0A, zero
    /// +0B..+0D; cfg {pixels, length, 0, 0, 0}, usage 8). Every one is a plain uncompressed CPU seed
    /// of the shared rule, sampled through the inline view (flag 8) of the expected type.
    #[test]
    fn engine_default_calls_are_admitted_by_arguments() {
        // Return words of the 21 stock `call 01BC7E10` in 01BC4120 (call site + 5, ELF literals).
        let image = 0x4000_0000usize;
        for ret in [0x01BC4466usize, 0x01BC44A6, 0x01BC44F0, 0x01BC4530, 0x01BC4577, 0x01BC45BB, 0x01BC4606,
            0x01BC464A, 0x01BC4695, 0x01BC46D9, 0x01BC4719, 0x01BC4761, 0x01BC47A5, 0x01BC4A70, 0x01BC4AEC,
            0x01BC4B37, 0x01BC4BB3, 0x01BC4C26, 0x01BC4C90, 0x01BC4CFD, 0x01BC4D95] {
            assert!(return_admitted(image, image + PE + ret), "{ret:08X}");
        }
        // The auxiliary colour/depth pair keeps its existing arm (01BC4897 / 01BC48D6).
        for ret in [0x01BC489Cusize, 0x01BC48DB] {
            assert!(!return_admitted(image, image + PE + ret), "{ret:08X}");
        }
    }

    #[test]
    fn engine_default_textures_are_shared_seed_shapes() {
        // (store site, w, h, cnt, kind, fmt, seed length, Vulkan view type)
        let defaults: [(u32, u16, u16, u16, u8, u8, u64, vk::ImageViewType); 21] = [
            (0x01BC4487, 1, 1, 1, 1, 0x1c, 4, vk::ImageViewType::TYPE_2D),
            (0x01BC44CC, 1, 1, 1, 1, 0x1c, 4, vk::ImageViewType::TYPE_2D),
            (0x01BC4511, 1, 1, 1, 1, 0x1c, 4, vk::ImageViewType::TYPE_2D),
            (0x01BC4553, 1, 1, 1, 1, 0x1e, 4, vk::ImageViewType::TYPE_2D),
            (0x01BC459C, 1, 1, 1, 1, 0x1c, 4, vk::ImageViewType::TYPE_2D),
            (0x01BC45E2, 1, 1, 1, 1, 0x1c, 4, vk::ImageViewType::TYPE_2D),
            (0x01BC462B, 1, 1, 1, 1, 0x29, 4, vk::ImageViewType::TYPE_2D),
            (0x01BC4671, 1, 1, 1, 1, 0x29, 4, vk::ImageViewType::TYPE_2D),
            (0x01BC46BA, 1, 1, 1, 3, 0x1c, 4, vk::ImageViewType::TYPE_3D),
            (0x01BC46FA, 1, 1, 1, 3, 0x1c, 4, vk::ImageViewType::TYPE_3D),
            (0x01BC4742, 1, 1, 1, 3, 0x1c, 4, vk::ImageViewType::TYPE_3D),
            (0x01BC4786, 1, 1, 1, 1, 0x1c, 4, vk::ImageViewType::TYPE_2D),
            (0x01BC47AC, 1, 1, 1, 1, 0x29, 4, vk::ImageViewType::TYPE_2D),
            (0x01BC4A93, 1, 1, 6, 2, 0x1c, 0x18, vk::ImageViewType::CUBE),
            (0x01BC4B0F, 1, 1, 6, 1, 0x1c, 0x18, vk::ImageViewType::TYPE_2D_ARRAY),
            (0x01BC4B5A, 1, 1, 6, 2, 0x1c, 0x18, vk::ImageViewType::CUBE),
            (0x01BC4BE0, 1, 1, 6, 1, 0x1c, 0x18, vk::ImageViewType::TYPE_2D_ARRAY),
            (0x01BC4C4A, 1, 1, 12, 2, 0x1c, 0x30, vk::ImageViewType::CUBE_ARRAY),
            (0x01BC4CB5, 1, 1, 12, 2, 0x1c, 0x30, vk::ImageViewType::CUBE_ARRAY),
            (0x01BC4D0A, 1, 1, 2, 1, 0x1c, 8, vk::ImageViewType::TYPE_2D_ARRAY),
            (0x01BC4D95, 256, 1, 1, 0, 0x1d, 0x400, vk::ImageViewType::TYPE_1D),
        ];
        for (store, w, h, cnt, kind, fmt, len, view_type) in defaults {
            let mut bytes = [0u8; 14];
            bytes[0..2].copy_from_slice(&w.to_le_bytes());
            bytes[2..4].copy_from_slice(&h.to_le_bytes());
            bytes[4..6].copy_from_slice(&cnt.to_le_bytes());
            bytes[6..10].copy_from_slice(&(u32::from(kind) | u32::from(fmt) << 8 | 0xff << 16).to_le_bytes());
            bytes[10] = 1;
            let d = unsafe { read_desc(bytes.as_ptr() as usize) };
            assert!(desc_valid(&d), "{store:08X}");
            assert!(!is_depth_class(&d) && !is_block_compressed(d.fmt), "{store:08X}");
            assert!(engine_format_to_vk_mapped(d.fmt, 0).is_some(), "{store:08X} fmt {fmt:#x}");
            // All four formats are 32-bit texels (09E8DC40 entry 32).
            assert_eq!(bytes_per_element(d.fmt, 32), 4);
            assert_eq!(seed_contract(&d, [0x1000, len, 0, 0, 0], 32), Seed::Pixels((0x1000, len as usize)), "{store:08X}");
            assert_eq!(seed_contract(&d, [0x1000, len - 4, 0, 0, 0], 32),
                Seed::Refused(SEED_LENGTH_REFUSAL), "{store:08X}");
            // Inline sampled view (usage 8) as `prepare_backing` builds it.
            let mut req = ViewReq { w0: 2, first_mip: 0, mips: 0xF, first_layer: 0, layers: 0xFFF, w5: 0, b24: 0, ty: 0, fmt: 0 };
            normalize_view_request(&d, &mut req);
            let (ty, _) = view_type_kind(&d, 0);
            assert_eq!(vk_view_type(ty), Some(view_type), "{store:08X}");
            let faces = if kind == 2 { 6 } else { 1 };
            let layers = if kind == 3 { 1 } else { req.layers.max(1) * faces };
            assert_eq!(layers, if kind == 3 { 1 } else { u32::from(cnt) }, "{store:08X} view covers every layer");
            assert_eq!(linear_elements(&d), Some(u64::from(w) * u64::from(cnt)), "{store:08X}");
        }
    }
}
/// Return word of `01BC7D11 call 01BC7E10` in the placed-target wrapper `01BC7C10`. Its only
/// callers, the light shadow-cache tier builders `04168BE0` (x3) and `0642DBC0` (x3), allocate one
/// block from the render-configuration bucket allocator (size/alignment from `03819340`) and pass
/// it as borrowed storage: cfg `{0, 0, block, span, 0, 1}` (stock `01BCC4E0` stores cfg+0x10 at
/// backing+0x18 and returns before any initial-data copy). The three targets of a tier alias the
/// block; the builder records the alias set itself in tag-2 entries after creation.
static PLACED_TARGET_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PrimTexfamilyPlacedTargetReturn"));
/// S1 1.3.5 / Q1: native backing shells never set `u16 +0x10` bit 2 (console-owned storage),
/// so neither console storage arm of 00C95770 / 00C87990 runs for them.
#[cfg(test)]
mod console_storage_flag_tests {
    use super::*;

    #[test]
    fn typed_grid_color_prior_and_unlinked_backing_dispatch_to_storage_bridge() {
        // A null object is refused before reading guest memory. An unhandled
        // selector would instead replay the stock window.
        for selector in [13, 14, 15] {
            let status = unsafe { skylinevice_prim_texfamily_free(0, std::ptr::null_mut(), selector, 0) };
            assert_eq!(status, crate::startup_lifetime::REFUSE, "selector {selector}");
        }
    }

    #[test]
    fn native_shell_flags_never_carry_bit_2() {
        let desc = [0u8; 16];
        for a3 in 0..=255u8 {
            for init_a5 in 0..=255u8 {
                for prior in [0u16, 0xFFFF, 0x0004, 0x8040] {
                    let mut shell = [0u8; 96];
                    shell[16..18].copy_from_slice(&prior.to_le_bytes());
                    let a = BackingArgs {
                        tag: 0, desc: desc.as_ptr() as usize, a3, flags: 0x48, init_a5, plus76: 0, clear: 0,
                        cfg: 0, ptr32: 0, existing: 0, storage_borrowed: false,
                    };
                    unsafe { write_entry_fields(shell.as_mut_ptr() as usize, &a, 1, 4) };
                    let flags = u16::from_le_bytes([shell[16], shell[17]]);
                    assert_eq!(flags & 4, 0, "a3 {a3} init_a5 {init_a5} prior {prior:#x}: flags {flags:#x}");
                    assert_eq!(flags & 0x1F80, 0x980, "typed texture record");
                }
            }
        }
    }
}

#[cfg(test)]
mod placed_target_cfg_tests {
    use super::*;

    fn args(cfg: &[u64; 5], existing: usize, tag: usize) -> BackingArgs {
        BackingArgs { tag, desc: 0, a3: 1, flags: 0x48, init_a5: 0, plus76: 2, clear: 0,
            cfg: cfg.as_ptr() as usize, ptr32: 0, existing, storage_borrowed: false }
    }

    #[test]
    fn admits_only_the_borrowed_block_record_of_01bc7c10() {
        // 04168F05..04168F1E: {0, 0, block, span, dword 0 | byte 1 << 32}
        let ok = [0, 0, 0x1000_0000, 0x40_0000, 1 << 32];
        assert!(borrowed_storage_cfg(&args(&ok, 0, 0)));
        assert!(!borrowed_storage_cfg(&args(&ok, 0x2000, 0)), "existing backing");
        assert!(!borrowed_storage_cfg(&args(&ok, 0, 0x3000)), "tagged backing");
        assert!(!borrowed_storage_cfg(&args(&[0x5000, 64, 0x1000_0000, 0x40_0000, 1 << 32], 0, 0)), "source pixels");
        assert!(!borrowed_storage_cfg(&args(&[0, 0, 0, 0x40_0000, 1 << 32], 0, 0)), "no block");
        assert!(!borrowed_storage_cfg(&args(&[0, 0, 0x1000_0000, 0, 1 << 32], 0, 0)), "no span");
        assert!(!borrowed_storage_cfg(&args(&[0, 0, 0x1000_0000, 0x40_0000, 1 << 32 | 7], 0, 0)), "cfg+0x20");
        let mut none = args(&ok, 0, 0);
        none.cfg = 0;
        assert!(!borrowed_storage_cfg(&none));
    }
}

pub fn register_upload_observers(layout: UploadLayout, publish: UploadPublish) {
    UPLOAD_OBSERVERS.get_or_init(|| (layout, publish));
}

pub fn tracked_upload_layout(image: usize, handle: vk::Image) -> Result<Option<vk::ImageLayout>> {
    UPLOAD_OBSERVERS.get().map_or(Ok(None), |(layout, _)| layout(image, handle))
}

/// The producer ended a same-queue transfer write. `None` means it wrote only
/// part of the image, so whole-image reader transitions are not valid yet.
pub fn publish_upload_layout(image: usize, handle: vk::Image, layout: Option<vk::ImageLayout>) -> Result<()> {
    UPLOAD_OBSERVERS.get().map_or(Ok(()), |(_, publish)| publish(image, handle, layout))
}

/// Retire views before roots; the Vulkan objects die when the last `Arc` lease is dropped.
pub fn retire_backing(image: usize, backing: usize) -> bool {
    // r225: the host staging span of a CPU-locked lane (and the +0x18 that publishes it).
    unsafe { cpu_lock::retire(image, backing, true) };
    let removed = with_bank(image, |b| {
        // r405: the engine records keep their slot words; the stock or native release of each
        // word frees the slot later (orphan).
        let records: Vec<usize> = b.records.iter().filter(|(_, r)| r.backing == backing).map(|(&rec, _)| rec).collect();
        for rec in records {
            detach(b, image, rec, Detach::Orphan);
        }
        b.states.remove(&backing);
        b.bink_planes.remove(&backing);
        b.streamed.remove(&backing);
        if let Some(view) = b.streamed_view_of.remove(&backing) {
            b.streamed_views.remove(&view);
        }
        b.placeholder_logged.remove(&backing);
        b.initial_content.remove(&backing);
        b.backings.remove(&backing)
    });
    if removed.is_some() {
        count_image(1);
    }
    if let (Some(native), Some((retire, _))) = (&removed, RETIREMENT_OBSERVERS.get()) {
        retire(image, backing, native.image.image);
    }
    removed.is_some()
}
/// The native view of `record` is withdrawn while its engine word stays (orphan slot).
pub fn retire_record(image: usize, record: usize) -> bool {
    with_bank(image, |b| detach(b, image, record, Detach::Orphan))
}

/// What happens to a record's slot when its native view leaves the registry (r405).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Detach {
    /// The engine record keeps its word: a later stock or native release of the word frees it.
    Orphan,
    /// The word is cleared (or its record re-described) by a path that bypasses the stock push:
    /// the slot goes back to the pool here with the stock push, exactly once.
    Release,
    /// The stock release (`01BCBAB0` body after the `+0xA` guard) pushes the slot right after:
    /// forget it only.
    Stock,
    /// The record memory is freed (sized-free entries): a `+0x18` word follows stock (no release
    /// is made for it there; the slot stays allocated as stock leaves it), a `+0x20` body word,
    /// which no stock path releases, is released here.
    Freed,
}

/// The slot still carries the header this registry wrote for `owner` (no stock push or re-pop
/// happened since). Guards every native push of an orphan against a double free.
fn header_intact(slot: usize, owner: &heap::SlotOwner) -> bool {
    let bytes = unsafe { rd::<[u8; heap::SLOT_BYTES]>(slot) };
    let h = heap::TokenHeader::from_bytes(&bytes);
    h.magic == TOKEN_MAGIC && h.record == owner.record as u64 && h.id == owner.id
}

/// Remove `rec`'s native view (bindless element released) and dispose of its slot.
fn detach(b: &mut Bank, image: usize, rec: usize, how: Detach) -> bool {
    let removed = b.records.remove(&rec);
    if let Some(r) = removed.as_ref().filter(|r| r.bindless) {
        if let Err(e) = bindless::release(r.index) {
            sv_core::startup_guard_log::observe_once("texfamily bindless release", r.index as u64, || format!("{e:#}"));
        }
    }
    let Some((slot, owner, live)) = b.slots.of_record(rec) else { return removed.is_some() };
    let push = match how {
        Detach::Orphan => {
            if live {
                b.slots.orphan_live(slot, rec);
            }
            false
        }
        Detach::Stock => false,
        Detach::Release => true,
        Detach::Freed => owner.body,
    };
    if !push || !header_intact(slot, &owner) {
        if how != Detach::Orphan {
            if how == Detach::Freed && header_intact(slot, &owner) {
                // The dying `+0x18` word keeps its slot as stock would; it is no token any more.
                unsafe { std::ptr::write_bytes(slot as *mut u8, 0, heap::SLOT_BYTES) };
            }
            b.slots.take(slot, rec);
        }
        return true;
    }
    if let Err(e) = heap::release(&mut heap::LivePool { image }, &POOL_CELLS, &mut b.slots, slot, rec) {
        sv_core::startup_guard_log::observe_once("texfamily slot release", slot as u64, || format!("record {rec:#x}: {e:#}"));
    }
    true
}

/// Pop a texture alias pool slot for `rec` (stock pop, token header written, registered live).
/// `Ok(None)`: named refusal (pool exhausted, stock `int 41` at 01BCB387, or a pool double free),
/// logged; the caller returns REJECT.
fn mint(b: &mut Bank, image: usize, role: Role, rec: usize, generation: u64, body: bool) -> Result<Option<(usize, heap::SlotOwner)>> {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    match heap::mint(&mut heap::LivePool { image }, &POOL_CELLS, &mut b.slots, rec, role as u32, id, generation, body) {
        Ok(minted) => Ok(Some(minted)),
        Err(e) if e.downcast_ref::<heap::HeapRefusal>().is_some() => {
            eprintln!("SkylineVice texfamily record {rec:#x}: {e:#}");
            Ok(None)
        }
        Err(e) => Err(e),
    }
}

fn mint_for(image: usize, role: Role, rec: usize, generation: u64, body: bool) -> Result<Option<(usize, heap::SlotOwner)>> {
    with_bank(image, |b| mint(b, image, role, rec, generation, body))
}

/// Mirror a sampled record into the bindless set at its heap index: binding 0 gets a 2D view
/// (the record's own 2D view, or a 2D view of the first layer of a 2D-array view), binding 1 a
/// cube view (the record's own, or the first cube of a cube-array view). Other view types leave
/// both elements to the defaults. Failures are logged once (the stock path is unaffected).
fn publish_bindless(image: usize, rec: usize) {
    if !bindless::is_active() {
        return;
    }
    let Some((slot, img, view, format, r)) = with_bank(image, |b| {
        b.records.get(&rec).filter(|r| r.role == Role::Sampled && !r.bindless).map(|r| (r.slot, r.image.clone(), r.view, r.format, r.range))
    }) else { return };
    let fmt = (format != img.format).then_some(format);
    let derived = |view_type, layers| {
        make_view(&img, ViewRange { view_type, layers, ..r }, Role::Sampled, fmt).map(|v| v.map(|(v, _)| v))
    };
    let views = match r.view_type {
        vk::ImageViewType::TYPE_2D => Ok([Some(view), None]),
        vk::ImageViewType::TYPE_2D_ARRAY => derived(vk::ImageViewType::TYPE_2D, 1).map(|v| [v, None]),
        vk::ImageViewType::CUBE => Ok([None, Some(view)]),
        vk::ImageViewType::CUBE_ARRAY => derived(vk::ImageViewType::CUBE, 6).map(|v| [None, v]),
        _ => Ok([None, None]),
    };
    let result = views.and_then(|views| {
        let lease: bindless::Lease = img.clone();
        with_bank(image, |b| match b.records.get_mut(&rec).filter(|r| r.slot == slot && !r.bindless) {
            Some(r) => {
                r.bindless = true;
                bindless::write(r.index, views, lease)
            }
            None => Ok(()),
        })
    });
    if let Err(e) = result {
        sv_core::startup_guard_log::observe_once("texfamily bindless write", rec as u64, || format!("record {rec:#x}: {e:#}"));
    }
}

pub fn retire_all(image: usize) {
    if let Some((_, retire)) = RETIREMENT_OBSERVERS.get() {
        retire(image);
    }
    cpu_lock::retire_image(image);
    let mut g = BANKS.lock().unwrap();
    if let Some(m) = g.as_mut() {
        if let Some(b) = m.get_mut(&image) {
            for r in b.records.values().filter(|r| r.bindless) {
                let _ = bindless::release(r.index);
            }
            b.slots.clear();
            b.records.clear();
            b.states.clear();
            b.bink_planes.clear();
            b.streamed.clear();
            b.streamed_views.clear();
            b.streamed_view_of.clear();
            b.placeholders.clear();
            b.placeholder_logged.clear();
            b.initial_content.clear();
            b.backings.clear();
        }
        m.remove(&image);
    }
}

/// Device teardown: every image, records before state blocks before backings.
pub fn retire_device() -> bool {
    cpu_lock::retire_device();
    bindless::retire_device();
    let Some(mut m) = BANKS.lock().unwrap_or_else(|e| e.into_inner()).take() else { return false };
    if let Some((_, retire)) = RETIREMENT_OBSERVERS.get() {
        for &image in m.keys() {
            retire(image);
        }
    }
    let live = m.values().any(|b| !b.records.is_empty() || !b.states.is_empty() || !b.backings.is_empty() || !b.bink_planes.is_empty());
    for b in m.values_mut() {
        b.records.clear();
    }
    for b in m.values_mut() {
        b.states.clear();
    }
    for b in m.values_mut() {
        b.bink_planes.clear();
        b.streamed.clear();
        b.streamed_views.clear();
        b.streamed_view_of.clear();
        b.placeholders.clear();
        b.placeholder_logged.clear();
        b.initial_content.clear();
        b.backings.clear();
    }
    m.clear();
    live
}

fn find_memory_type(p: &vk::PhysicalDeviceMemoryProperties, bits: u32) -> Result<u32> {
    (0..p.memory_type_count)
        .find(|&i| bits & (1 << i) != 0 && p.memory_types[i as usize].property_flags.contains(vk::MemoryPropertyFlags::DEVICE_LOCAL))
        .context("no device-local memory type")
}

enum NativeImageMemoryError {
    /// No memory type or Vulkan memory exhaustion (`size` = the image's requirement).
    Allocate { size: u64, error: anyhow::Error },
    Bind(anyhow::Error),
}

/// Device-local memory for an optimal-tiling native image from the shared
/// device sub-allocator (r398: one VkDeviceMemory per image made in-world
/// retirement free thousands of allocations per frame).
unsafe fn allocate_native_image_memory(
    inst: &Instance,
    phys: vk::PhysicalDevice,
    dev: &Device,
    image: vk::Image,
) -> std::result::Result<sv_vkcore::vk_memory::MemoryAllocation, NativeImageMemoryError> {
    use sv_vkcore::vk_memory as mem;
    unsafe {
        let props = inst.get_physical_device_memory_properties(phys);
        let requirements = mem::image_requirements(dev, image);
        let size = requirements.requirements.size;
        let allocation = find_memory_type(&props, requirements.requirements.memory_type_bits)
            .and_then(|ty| {
                mem::allocate(dev, &props, &requirements, ty, mem::ResourceTiling::Optimal,
                    mem::DedicatedTarget::Image(image), false)
            })
            .map_err(|error| NativeImageMemoryError::Allocate { size, error })?;
        dev.bind_image_memory(image, allocation.memory(), allocation.offset())
            .map_err(|error| NativeImageMemoryError::Bind(anyhow::Error::new(error)))?;
        Ok(allocation)
    }
}

/// Only the regular frame-texture producer has proven that it can select
/// either sibling (0184DE2E..0184DE47). Do not admit other 32-bit formats.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct FrameFormats([vk::Format; 2]);

impl FrameFormats {
    fn for_desc(d: Desc) -> Option<Self> {
        if !matches!(d.fmt, 0x1c | 0x1d) || d.kind != 1 || d.cnt != 1 ||
            d.samples != 0 || d.mips != 1 || is_depth_class(&d) {
            return None;
        }
        let unorm = formats::engine_format_to_vk(0x1c, 0)?.format;
        let srgb = formats::engine_format_to_vk(0x1d, 0)?.format;
        Some(Self([unorm, srgb]))
    }

    fn allows(self, image: vk::Format, view: vk::Format) -> bool {
        matches!((image, view),
            (vk::Format::R8G8B8A8_UNORM, vk::Format::R8G8B8A8_SRGB) |
            (vk::Format::R8G8B8A8_SRGB, vk::Format::R8G8B8A8_UNORM)) &&
            self.0.contains(&image) && self.0.contains(&view)
    }
}

/// Native image for an engine description. Format features are queried; missing features take the
/// stock path (`Ok(None)`), never a default.
fn make_image(d: &Desc, standalone_color: bool, frame_formats: Option<FrameFormats>) -> Result<Option<NativeImage>> {
    with_startup_device(|inst, phys, dev| make_image_on_device(inst, phys, dev, d, standalone_color, frame_formats))
}

fn make_image_on_device(inst: &Instance, phys: vk::PhysicalDevice, dev: &Device,
    d: &Desc, standalone_color: bool, frame_formats: Option<FrameFormats>,
) -> Result<Option<NativeImage>> {
    if d.samples != 0 || d.kind > 3 || d.mips == 0 {
        return Ok(None);
    }
    let depth = is_depth_class(d) || depth_usage_lane(d);
    let (format, swizzle, route) = if depth {
        // r205: every depth plane follows the engine depth class of the shared vk_formats
        // table (0x14 is D32 + S8, the image format the keyed scene depth [0BF1A5C8] and the
        // row-252 placement views use). D16 + S8 widens to D32 + S8 only when the device
        // cannot use it as a depth attachment.
        let Some(mapped) = sv_vkcore::vk_formats::engine_depth_attachment_to_vk(d.fmt) else { return Ok(None) };
        let usable = |f: vk::Format| unsafe {
            inst.get_physical_device_format_properties(phys, f).optimal_tiling_features
                .contains(vk::FormatFeatureFlags::DEPTH_STENCIL_ATTACHMENT | vk::FormatFeatureFlags::SAMPLED_IMAGE)
        };
        let format = if usable(mapped.format) {
            mapped.format
        } else {
            match sv_vkcore::vk_formats::widen_d16_stencil(mapped) {
                Some(wide) if usable(wide.format) => wide.format,
                _ => return Ok(None),
            }
        };
        (format, vk::ComponentMapping::default(), AttachmentRoute::Identity)
    } else if let Some((f, route)) = scaleform_target_format(d.fmt) {
        (f.format, f.swizzle, route)
    } else {
        match engine_format_to_vk_mapped(d.fmt, 0) {
            Some(f) => (f.format, f.swizzle, AttachmentRoute::Identity),
            None => return Ok(None),
        }
    };
    let (w, h) = (d.w as u32, if d.kind == 0 { 1 } else { d.h as u32 });
    let (z, layers) = if d.kind == 3 { (d.cnt.max(1) as u32, 1) } else { (1, d.cnt.max(1) as u32) };
    if d.mips as u32 > mip_chain(w, h, z) {
        return Ok(None);
    }
    unsafe {
        let props = inst.get_physical_device_format_properties(phys, format);
        let mut f = props.optimal_tiling_features;
        if let Some(FrameFormats(formats)) = frame_formats {
            // Views inherit image usage. Advertise only features common to both
            // (in particular, not storage if only the UNORM view supports it).
            for sibling in formats {
                f &= inst.get_physical_device_format_properties(phys, sibling).optimal_tiling_features;
            }
        }
        if !f.contains(vk::FormatFeatureFlags::SAMPLED_IMAGE) {
            return Ok(None);
        }
        if SCALEFORM_TARGET_LANE.with(|c| c.get())
            && !standalone_color && !f.contains(vk::FormatFeatureFlags::TRANSFER_DST)
        {
            return Ok(None);
        }
        let mut usage = vk::ImageUsageFlags::SAMPLED;
        for (feat, u) in [
            (vk::FormatFeatureFlags::TRANSFER_SRC, vk::ImageUsageFlags::TRANSFER_SRC),
            (vk::FormatFeatureFlags::TRANSFER_DST, vk::ImageUsageFlags::TRANSFER_DST),
        ] {
            if f.contains(feat) {
                usage |= u;
            }
        }
        if depth {
            if !f.contains(vk::FormatFeatureFlags::DEPTH_STENCIL_ATTACHMENT) {
                return Ok(None);
            }
            usage |= vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT;
        } else {
            if f.contains(vk::FormatFeatureFlags::COLOR_ATTACHMENT) {
                usage |= vk::ImageUsageFlags::COLOR_ATTACHMENT;
            }
            if f.contains(vk::FormatFeatureFlags::STORAGE_IMAGE) {
                usage |= vk::ImageUsageFlags::STORAGE;
            }
        }
        if (standalone_color || frame_formats.is_some()) && !usage.contains(vk::ImageUsageFlags::COLOR_ATTACHMENT) {
            return Ok(None);
        }
        let image_type = match d.kind {
            0 => vk::ImageType::TYPE_1D,
            3 => vk::ImageType::TYPE_3D,
            _ => vk::ImageType::TYPE_2D,
        };
        let mut flags = vk::ImageCreateFlags::empty();
        if d.kind == 2 {
            if layers % 6 != 0 || w != h {
                return Ok(None);
            }
            flags |= vk::ImageCreateFlags::CUBE_COMPATIBLE;
        } else if cube_capable_2d(d.kind, d.samples, w, h, layers)
            && inst.get_physical_device_image_format_properties(
                phys, format, image_type, vk::ImageTiling::OPTIMAL, usage, vk::ImageCreateFlags::CUBE_COMPATIBLE,
            ).is_ok()
        {
            // Only where the device accepts the flag for this format and usage; otherwise as before.
            flags |= vk::ImageCreateFlags::CUBE_COMPATIBLE;
        }
        let cube_compatible = flags.contains(vk::ImageCreateFlags::CUBE_COMPATIBLE);
        let format_list = frame_formats.map_or([format; 2], |pair| pair.0);
        if frame_formats.is_some() {
            flags |= vk::ImageCreateFlags::MUTABLE_FORMAT;
        }
        let mut ci = vk::ImageCreateInfo::default()
            .flags(flags)
            .image_type(image_type)
            .format(format)
            .extent(vk::Extent3D { width: w, height: h, depth: z })
            .mip_levels(d.mips as u32)
            .array_layers(layers)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(usage)
            .initial_layout(vk::ImageLayout::UNDEFINED);
        let mut list = vk::ImageFormatListCreateInfo::default().view_formats(&format_list);
        if frame_formats.is_some() {
            let query = vk::PhysicalDeviceImageFormatInfo2::default()
                .format(format).ty(image_type).tiling(vk::ImageTiling::OPTIMAL)
                .usage(usage).flags(flags).push_next(&mut list);
            if inst.get_physical_device_image_format_properties2(phys, &query,
                &mut vk::ImageFormatProperties2::default()).is_err() {
                return Ok(None);
            }
            ci = ci.push_next(&mut list);
        } else if inst.get_physical_device_image_format_properties(
            phys, format, image_type, vk::ImageTiling::OPTIMAL, usage, flags).is_err() {
            return Ok(None);
        }
        let image = dev.create_image(&ci, None)?;
        count_image(0);
        let memory = match allocate_native_image_memory(inst, phys, dev, image) {
            Ok(m) => m,
            Err(NativeImageMemoryError::Allocate { error, .. }) => {
                dev.destroy_image(image, None);
                // The exact standalone owner distinguishes Vulkan exhaustion
                // (original null continuation) from an unsupported recipe.
                return if standalone_color { Err(error) } else { Ok(None) };
            }
            Err(NativeImageMemoryError::Bind(error)) => {
                dev.destroy_image(image, None);
                return Err(error.context("bind image memory"));
            }
        };
        crate::startup_reader_chokes::mark_lease_owned(image);
        Ok(Some(NativeImage {
            dev: dev.clone(),
            image,
            memory: Some(memory),
            format,
            extent: vk::Extent3D { width: w, height: h, depth: z },
            mips: d.mips as u32,
            layers,
            depth,
            usage,
            swizzle,
            attachment_route: route,
            views: Mutex::new(Vec::new()),
            streamed_sampled_views: Mutex::new(HashMap::new()),
            stencil_samples: OnceLock::new(),
            solid_cube: OnceLock::new(),
            one_depth: Mutex::new(None),
            standalone_color_view: None,
            placement: None,
            frame_formats,
            cube_compatible,
            borrowed: None,
        }))
    }
}

/// The engine also takes cube views of square 2D array textures with six or more layers, not
/// only of kind-2 (cube) descriptors. Such an image may carry CUBE_COMPATIBLE (spec,
/// VkImageCreateInfo: 2D, width == height, arrayLayers >= 6, one sample).
pub fn cube_capable_2d(kind: u8, samples: u8, w: u32, h: u32, layers: u32) -> bool {
    matches!(kind, 1 | 2) && samples == 0 && w == h && layers >= 6
}

fn vk_view_type(ty: u8) -> Option<vk::ImageViewType> {
    Some(match ty {
        2 => vk::ImageViewType::TYPE_1D,
        3 => vk::ImageViewType::TYPE_1D_ARRAY,
        4 => vk::ImageViewType::TYPE_2D,
        6 => vk::ImageViewType::TYPE_2D_ARRAY,
        8 => vk::ImageViewType::CUBE,
        9 => vk::ImageViewType::CUBE_ARRAY,
        10 | 11 => vk::ImageViewType::TYPE_3D,
        _ => return None, // 0/1/12 non-image, 5/7 multisampled: not lowered
    })
}

// Consumers must see exactly the aspects used by vkCreateImageView.
fn view_aspect(depth: bool, role: Role, format: vk::Format) -> vk::ImageAspectFlags {
    use vk::ImageAspectFlags as Aspect;
    if !depth {
        Aspect::COLOR
    } else if role == Role::DepthAttachment && has_stencil(format) {
        Aspect::DEPTH | Aspect::STENCIL
    } else {
        Aspect::DEPTH
    }
}

fn make_view(img: &NativeImage, r: ViewRange, role: Role, fmt_override: Option<vk::Format>) -> Result<Option<(vk::ImageView, ViewRange)>> {
    let format = fmt_override.unwrap_or(img.format);
    if format != img.format && !img.frame_formats.is_some_and(|pair| pair.allows(img.format, format)) {
        bail!("view format {format:?} not admitted for image format {:?}", img.format);
    }
    // A non-identity lane route exists only as a sampled-view component mapping; attachment
    // views cannot carry one, so those keep the stock path.
    if !is_identity(img.swizzle) && role != Role::Sampled && img.attachment_route != AttachmentRoute::AlphaToRed {
        return Ok(None);
    }
    if matches!(r.view_type, vk::ImageViewType::CUBE | vk::ImageViewType::CUBE_ARRAY) && !img.cube_compatible {
        // A cube view of an image created without CUBE_COMPATIBLE is invalid; keep the stock path.
        sv_core::startup_guard_log::observe_once("texfamily cube view of a non-cube image", ash::vk::Handle::as_raw(img.image), || {
            format!("image {:?} {:?} {}x{} layers {}: no native cube view", img.image, img.format, img.extent.width, img.extent.height, img.layers)
        });
        return Ok(None);
    }
    let aspect = view_aspect(img.depth, role, format);
    if r.first_mip + r.mips > img.mips || r.first_layer + r.layers > img.layers {
        return Ok(None);
    }
    let range = vk::ImageSubresourceRange {
        aspect_mask: aspect,
        base_mip_level: r.first_mip,
        level_count: r.mips,
        base_array_layer: r.first_layer,
        layer_count: r.layers,
    };
    let view = unsafe {
        img.dev.create_image_view(
            &vk::ImageViewCreateInfo::default()
                .image(img.image)
                .view_type(r.view_type)
                .format(format)
                .components(if role == Role::Sampled { img.swizzle } else { vk::ComponentMapping::default() })
                .subresource_range(range),
            None,
        )?
    };
    // Diagnostic (opt-in): the create parameters of every texfamily view, to join a live view
    // handle from the trace with its type, format, role, swizzle and range.
    if std::env::var_os("SKYLINEVICE_TRACE_VIEWS").is_some() {
        use ash::vk::Handle;
        eprintln!(
            "SkylineVice texfamily view {:#x} image {:#x} type {:?} format {:?} (image {:?}) role {:?} swizzle {:?} range {:?} image mips {} layers {}",
            view.as_raw(), img.image.as_raw(), r.view_type, format, img.format, role as u8,
            if role == Role::Sampled { img.swizzle } else { vk::ComponentMapping::default() }, range, img.mips, img.layers
        );
    }
    img.views.lock().unwrap().push(view);
    // AA2: a storage-image descriptor of this view must use an identity view of the same
    // image/format/type/range; the shared write path creates it and `Drop` releases it.
    if role == Role::Sampled && !is_identity(img.swizzle) {
        crate::startup_storage_views::register_swizzled(&img.dev, view, crate::startup_storage_views::ViewKey {
            image: img.image, format, view_type: r.view_type, range: range.into(),
        });
    }
    Ok(Some((view, r)))
}

// ---------------------------------------------------------------- guest allocation
unsafe fn engine_alloc(image: usize, size: usize, align: usize) -> Option<usize> {
    unsafe {
        let cell: usize = rd(g(image, (*ALLOCATOR_CELL)));
        if cell == 0 {
            return None;
        }
        let vt: usize = rd(cell);
        let f: usize = rd(vt);
        if f == 0 {
            return None;
        }
        let f: unsafe extern "sysv64" fn(usize, usize, usize) -> usize = std::mem::transmute(f);
        let p = f(cell, size, align);
        (p != 0).then_some(p)
    }
}

/// The tagged transient list at +48; returns the tag-2 entry (`(word & 7) == 2`) if any.
unsafe fn tag2_entry(backing: usize) -> Option<usize> {
    unsafe {
        let mut p: usize = rd(backing + 48);
        while p != 0 {
            let w: u64 = rd(p);
            if w & 7 == 2 {
                return Some(p);
            }
            p = (w & !7) as usize;
        }
        None
    }
}

/// Stock arm test shared by 01BCA490 / 01BCA250 / 01BC71C0: deferred iff `+16` bit 2 is clear and a
/// tag-2 entry exists whose `+17 != 0xFF`.
pub unsafe fn is_deferred(backing: usize) -> bool {
    unsafe {
        if rd::<u8>(backing + 16) & 4 != 0 {
            return false;
        }
        match tag2_entry(backing) {
            Some(e) => rd::<u8>(e + 17) != 0xFF,
            None => false,
        }
    }
}

// ---------------------------------------------------------------- backing construction
#[derive(Clone, Copy)]
struct BackingArgs {
    tag: usize,
    desc: usize,
    a3: u8,
    flags: u32,
    init_a5: u8,
    plus76: u16,
    clear: usize,
    cfg: usize,
    ptr32: usize,
    existing: usize,
    /// cfg carries only engine-allocated borrowed storage (`PLACED_TARGET_RETURN`): the native image
    /// owns its own memory; the engine block stays allocated and owned by the engine.
    storage_borrowed: bool,
}

type CpuPixels = (usize, usize); // validated pointer and byte count

/// Everything the stock constructor validates and the native owner creates before its first guest
/// write (shared by the fresh arm and the in-place re-initialisation of an existing native backing).
struct Prepared {
    initial_upload: Option<sv_vkcore::vk_upload_ring::UploadPoint>,
    d: Desc,
    native: Arc<NativeImage>,
    aux: Option<(Role, vk::ImageView, ViewRange, u8)>,
    elements: u64,
    bpe: u32,
}

/// Stock gates at the top of `01BC7E10` / `01BCBCD0` plus the Vulkan image and the optional inline
/// sampled view (flag 8). `None` = take stock (stock returns NULL, or the input is not lowered).
unsafe fn prepare_backing(
    image: usize, a: &BackingArgs, pixels: Option<CpuPixels>, placement: Option<BorrowedPlacement>,
    standalone_color: bool, frame_formats: Option<FrameFormats>,
) -> Result<Option<Prepared>> {
    unsafe {
        // Nonempty cfg is never treated as an empty image for an unknown caller.
        if pixels.is_none() && a.cfg != 0 && !a.storage_borrowed && !(rd::<u64>(a.cfg) == 0 && rd::<u64>(a.cfg + 16) == 0) {
            return Ok(None);
        }
        let d = read_desc(a.desc);
        if !desc_valid(&d) {
            return Ok(None); // stock returns NULL for the same input
        }
        if a.flags & 0x60 != 0 && a.clear == 0 {
            return Ok(None); // stock dereferences the clear colour; keep its behaviour
        }
        let table_entry: u32 = rd(g(image, (*FORMAT_BITS)) + 4 * (d.fmt as usize).wrapping_sub(1));
        let bpe = bytes_per_element(d.fmt, table_entry);
        let (Some(elements), true) = (linear_elements(&d), d.fmt != 0 && bpe != 0) else {
            return Ok(None);
        };
        let Some(mut native) = make_image(&d, standalone_color, frame_formats)? else { return Ok(None) };
        native.placement = placement;
        if standalone_color {
            let Some((view, _)) = make_view(&native, standalone_color_range(), Role::ColorAttachment, None)?
            else { return Ok(None) };
            native.standalone_color_view = Some(view);
        }
        let native = Arc::new(native);
        // Inline sampled view (flag 8): validated and created before any guest write.
        let mut aux: Option<(Role, vk::ImageView, ViewRange, u8)> = None;
        if a.flags & 8 != 0 {
            let mut req = ViewReq { w0: a.plus76 as u32, first_mip: 0, mips: 0xF, first_layer: 0, layers: 0xFFF, w5: 0, b24: matches!(d.fmt, 20 | 36 | 55 | 118) as u8, ty: 0, fmt: 0 };
            normalize_view_request(&d, &mut req);
            let (ty, k4) = view_type_kind(&d, 0);
            let Some(vt) = vk_view_type(ty) else { return Ok(None) };
            let scale = if matches!(vt, vk::ImageViewType::CUBE | vk::ImageViewType::CUBE_ARRAY) { 6 } else { 1 };
            let (fl, nl) = if vt == vk::ImageViewType::TYPE_3D { (0, 1) } else { (req.first_layer * scale, req.layers.max(1) * scale) };
            let r = ViewRange { view_type: vt, first_mip: req.first_mip, mips: req.mips.max(1), first_layer: fl, layers: nl };
            let Some((view, range)) = make_view(&native, r, Role::Sampled, None)? else { return Ok(None) };
            aux = Some((Role::Sampled, view, range, (16 * ty) | k4));
        }
        let initial_upload = if let Some((source, bytes)) = pixels {
            if let Some(upload) = TRACKED_INITIAL_UPLOAD.get() {
                Some(upload(image, &native, source, bytes)?)
            } else {
                let upload = INITIAL_UPLOAD.get().context("native initial texture uploader unavailable")?;
                upload(image, &native, source, bytes)?;
                None // fixture/legacy upload is never a world content receipt
            }
        } else { None };
        Ok(Some(Prepared { initial_upload, d, native, aux, elements, bpe }))
    }
}

/// `InitializeTargetResourceRegistryEntry` (`01BCC370`), CPU part. Read-modify-write fields use the
/// record's current words, so the same code serves a fresh record and an existing one.
unsafe fn write_entry_fields(p: usize, a: &BackingArgs, elements: u64, bpe: u32) {
    unsafe {
        // stock: byte size / bytes-per-element == texel count (linear chain here, see `linear_elements`)
        wr::<u32>(p + 8, elements as u32);
        let w12: u16 = rd(p + 12);
        wr::<u16>(p + 12, bpe as u16 | (w12 & 0xF000));
        wr::<u16>(p + 14, a.flags as u16);
        let w16: u16 = rd(p + 16);
        wr::<u16>(p + 16, (w16 & 0x8040).wrapping_add((a.a3 & 3) as u16 | ((8 * a.init_a5 as u16) & 0x18)).wrapping_add(2432));
        wr::<u32>(p + 20, 0);
        wr::<u16>(p + 76, a.plus76);
        wr::<u64>(p + 56, rd(a.desc));
        wr::<u64>(p + 62, rd(a.desc + 6));
        wr::<u16>(p + 70, 1);
        let w79: u8 = rd(p + 79);
        wr::<u8>(p + 79, ((a.init_a5 & 2 != 0) as u8) | (w79 & 0xF0));
    }
}

/// Per-subresource state block (the `01BCB3A0` contents) for a freshly (re)initialised backing.
unsafe fn initial_states(image: usize, a: &BackingArgs, d: &Desc) -> Vec<u32> {
    unsafe {
        let initial: u32 = rd::<u32>(g(image, (*STATE_TABLE)) + 4 * state_kind(a.flags as u8) as usize) | 0x1000_0000;
        let slices = if d.kind == 3 { 1 } else { d.cnt.max(1) as usize };
        vec![initial; d.mips as usize * slices]
    }
}

/// The placed-target cfg shape of `PLACED_TARGET_RETURN`: no source pixels, a nonzero borrowed
/// block and span, and no other cfg word. A fresh backing only (the wrapper passes no existing one).
fn borrowed_storage_cfg(a: &BackingArgs) -> bool {
    if a.cfg == 0 || a.existing != 0 || a.tag != 0 {
        return false;
    }
    unsafe {
        rd::<u64>(a.cfg) == 0
            && rd::<u64>(a.cfg + 8) == 0
            && rd::<u64>(a.cfg + 16) != 0
            && rd::<u64>(a.cfg + 24) != 0
            && rd::<u32>(a.cfg + 32) == 0
    }
}

unsafe fn create_backing(image: usize, a: &BackingArgs) -> Result<(u32, usize)> {
    unsafe { build_backing(image, a, None) }
}

/// Flag word of the auxiliary view record EMBEDDED at backing+96 (01BC7E10/01BCBCD0 `+112 = 20`).
const EMBEDDED_AUX_FLAGS: u16 = 0x0014;

/// Seed of a separately allocated (engine_alloc(32)) view record: 0x0314 / 0x0214 (bit 1 of +0x11 set).
fn separate_view_flags(write_type: bool) -> u16 {
    if write_type { 0x0314 } else { 0x0214 }
}

unsafe fn build_backing(image: usize, a: &BackingArgs, pixels: Option<CpuPixels>) -> Result<(u32, usize)> {
    unsafe {
        if a.existing != 0 {
            return rebuild_backing(image, a, pixels, false);
        }
        build_fresh_backing(image, a, pixels, None, false)
    }
}

unsafe fn build_fresh_backing(
    image: usize, a: &BackingArgs, pixels: Option<CpuPixels>, placement: Option<BorrowedPlacement>,
    standalone_color: bool,
) -> Result<(u32, usize)> {
    unsafe { build_fresh_backing_with_formats(image, a, pixels, placement, standalone_color, None) }
}

unsafe fn build_fresh_backing_with_formats(
    image: usize, a: &BackingArgs, pixels: Option<CpuPixels>, placement: Option<BorrowedPlacement>,
    standalone_color: bool, frame_formats: Option<FrameFormats>,
) -> Result<(u32, usize)> {
    unsafe {
        let Some(Prepared { initial_upload, d, native, aux, elements, bpe }) = prepare_backing(image, a, pixels, placement, standalone_color, frame_formats)? else { return Ok((STOCK, 0)) };
        let size = 96 + if a.flags & 8 != 0 { 32 } else { 0 };
        let Some(p) = engine_alloc(image, size, 8) else {
            if pixels.is_some() {
                if let Some((retire, _)) = RETIREMENT_OBSERVERS.get() {
                    retire(image, 0, native.image); // upload submitted, shell not published
                }
            }
            // Nothing has been published: the standalone wrapper handles NULL.
            return Ok((if standalone_color { DONE } else { STOCK }, 0));
        };
        std::ptr::write_bytes(p as *mut u8, 0, size);
        wr::<u64>(p, g(image, (*VT_BACKING)) as u64);
        wr::<u16>(p + 60, 1);
        wr::<u8>(p + 66, 1);
        wr::<u32>(p + 62, 0x00FF_0001);
        wr::<u32>(p + 80, u32::MAX);
        if a.tag != 0 {
            let Some(n) = engine_alloc(image, 16, 16) else {
                return Ok((REJECT, 0)); // stock traps (INT41/BUG) at the same allocation
            };
            wr::<u64>(n, 5);
            wr::<u64>(n + 8, a.tag as u64);
            wr::<u64>(p + 48, n as u64);
        }
        wr::<u32>(p + 72, if a.ptr32 != 0 { rd(a.ptr32) } else { 0 });
        write_entry_fields(p, a, elements, bpe);
        let mut clear = [0f32; 4];
        if a.flags & 0x60 != 0 {
            clear = rd(a.clear);
        }
        let generation = GENERATION.fetch_add(1, Ordering::Relaxed);
        let backing = Arc::new(NativeBacking { image: native.clone(), desc: d, generation, clear });
        let states = initial_states(image, a, &d);
        let mut aux_record = None;
        if let Some((role, view, range, tk)) = aux {
            let rec = p + 96;
            wr::<u64>(rec, g(image, (*VT_VIEW)) as u64);
            wr::<u64>(rec + 8, p as u64);
            // Embedded record: stock 01BC7E10/01BCBCD0 write `+112 = 20` (0x0014), so byte +0x11 is 0.
            // 002F2630 tests `[+17] & 2` to decide the record is a separate 32-byte heap block
            // (003A4C90 frees it); an embedded record must therefore never carry bit 1 there.
            wr::<u16>(rec + 16, EMBEDDED_AUX_FLAGS);
            wr::<u8>(rec + 16, tk);
            wr::<u32>(rec + 18, u32::MAX);
            wr::<u16>(rec + 22, u16::MAX);
            // Stock pops the inline view's slot in 01BCADB0 at this point (int 41 when exhausted).
            let Some(minted) = mint_for(image, role, rec, generation, false)? else { return Ok((REJECT, 0)) };
            wr::<u64>(rec + 24, minted.0 as u64);
            wr::<u64>(p + 40, rec as u64);
            aux_record = Some((rec, Record::new(role, p, view, native.format, native.clone(), range, minted)));
        }
        let aux_rec = aux_record.as_ref().map(|(rec, _)| *rec);
        with_bank(image, |b| {
            b.backings.insert(p, backing);
            b.initial_content.remove(&p);
            if let Some(point) = initial_upload {
                b.initial_content.insert(p, InitialContent { backing_generation: generation, point });
            }
            b.states.insert(p, StateBlock { states, generation });
            if let Some((rec, r)) = aux_record {
                b.records.insert(rec, r);
            }
        });
        if let Some(rec) = aux_rec {
            publish_bindless(image, rec);
        }
        if pixels.is_none() {
            register_fresh_target_backing(image, a, &d, &native);
        }
        remember_cpu_seed(image, p, generation, pixels);
        Ok((DONE, p))
    }
}

/// r225: keep the seed bytes of a native image for its first CPU lock (the staging span starts
/// from the image's last known content). The producer frees its source after the constructor.
fn remember_cpu_seed(image: usize, backing: usize, generation: u64, pixels: Option<CpuPixels>) {
    let Some((source, len)) = pixels else { return };
    let mut bytes = vec![0u8; len];
    match sv_core::startup_title_memory::read_title_memory(source as *const u8, &mut bytes) {
        Ok(()) => cpu_lock::remember_seed(image, backing, generation, &bytes),
        Err(error) => sv_core::startup_guard_log::observe_once("texfamily cpu lock seed read", backing as u64, || {
            format!("texfamily backing {backing:#x}: seed of {len} bytes at {source:#x} not kept for a CPU lock: {error:#}")
        }),
    }
}

// r306: a render-target class backing without initial data (render-target root and colour
// target backing arms incl. the standalone and placed-target wrappers, the Scaleform target
// lane, depth planes) is queued for its first initialisation at the next frame begin
// (`startup_reader_chokes::register_fresh_target`), so it has defined contents (its creation
// clear, zero without one) before any rendering scope can read it. CPU-seeded backings and
// generic empty textures (CPU-lock lanes, streamed textures) have their own producer.
thread_local! {
    static TARGET_ARM: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

struct TargetArm(bool);
impl TargetArm {
    fn enter() -> Self {
        TargetArm(TARGET_ARM.with(|c| c.replace(true)))
    }

    // 01BC5120 builds the GPU-only ambient array via the generic texture
    // constructor. 01BC5203 creates its storage alias, 01651AEE reads +28.
    fn texback(ret: usize) -> Option<Self> {
        (ret == sv_core::sym!("PrimTexfamilySite01BC5125")).then(Self::enter)
    }
}
impl Drop for TargetArm {
    fn drop(&mut self) {
        let prior = self.0;
        TARGET_ARM.with(|c| c.set(prior));
    }
}

fn fresh_target_class(d: &Desc) -> bool {
    TARGET_ARM.with(|c| c.get()) || SCALEFORM_TARGET_LANE.with(|c| c.get()) || is_depth_class(d) || depth_usage_lane(d)
}

fn register_fresh_target_backing(image: usize, a: &BackingArgs, d: &Desc, native: &Arc<NativeImage>) {
    if !fresh_target_class(d) || native.borrowed.is_some() {
        return;
    }
    let clear = (a.flags & 0x60 != 0 && a.clear != 0).then(|| unsafe { rd::<[f32; 4]>(a.clear) });
    let aspect = if native.depth {
        if has_stencil(native.format) {
            vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL
        } else {
            vk::ImageAspectFlags::DEPTH
        }
    } else {
        vk::ImageAspectFlags::COLOR
    };
    let target = crate::startup_reader_chokes::FreshTarget {
        owner: "texfamily",
        image_base: image,
        image: native.image,
        image_type: match d.kind {
            0 => vk::ImageType::TYPE_1D,
            3 => vk::ImageType::TYPE_3D,
            _ => vk::ImageType::TYPE_2D,
        },
        format: native.format,
        extent: native.extent,
        range: vk::ImageSubresourceRange {
            aspect_mask: aspect,
            base_mip_level: 0,
            level_count: native.mips,
            base_array_layer: 0,
            layer_count: native.layers,
        },
        usage: native.usage,
        clear,
    };
    let lease: crate::startup_reader_chokes::Lease = native.clone();
    if let Err(error) = crate::startup_reader_chokes::register_fresh_target(target, &lease) {
        sv_core::startup_guard_log::observe_once("texfamily fresh target registration", vk::Handle::as_raw(native.image), || {
            format!("texfamily image {:?} {:?}: first-init registration failed: {error:#}", native.image, native.format)
        });
    }
}

/// Live records of `image` whose token satisfies `pred` (the token is never dereferenced here).
/// Used by heap-index readers that only hold `(token - [0E7911F8]) >> 5`.
pub fn records_with_token(image: usize, mut pred: impl FnMut(usize) -> bool) -> Vec<(usize, usize)> {
    with_bank(image, |b| {
        b.records
            .iter()
            .map(|(&rec, r)| (rec, r.slot))
            .filter(|&(_, token)| pred(token))
            .collect()
    })
}

/// Stock `01BC7E10` existing-backing arm (`a11 != 0`), for a backing this owner created: the same
/// backing object is re-described in place. Stock order: remember `+70`, release the inline view's
/// descriptor (`01BCBAB0(+40)`), skip the console storage/registry release (native `+24`/`+18` are
/// 0), re-run `InitializeTargetResourceRegistryEntry`, restore `+70`, then re-describe the inline
/// view when flag 8 is set. The tag list (`+48`) and `+72` are not touched by the arm. The native
/// image, state block and inline-view token are replaced; view records of the old image stay in the
/// bank (stale, as stock descriptors would) until their owner rebuilds them in place, and the old
/// image lives until the last lease drops. Anything not native (legacy backing, foreign inline view)
/// or not lowered takes stock before any guest write, so stock still owns its failure paths.
unsafe fn reinit_backing(image: usize, a: &BackingArgs) -> Result<(u32, usize)> {
    unsafe { rebuild_backing(image, a, None, false) }
}

unsafe fn rebuild_backing(
    image: usize, a: &BackingArgs, pixels: Option<CpuPixels>, standalone_color: bool,
) -> Result<(u32, usize)> {
    unsafe {
        let p = a.existing;
        let Some(old) = resolve_backing(image, p) else { return Ok((STOCK, 0)) };
        if p & 7 != 0 || rd::<u64>(p) != g(image, (*VT_BACKING)) as u64 {
            return Ok((STOCK, 0));
        }
        let inline: usize = rd(p + 40);
        if inline != 0 && !(inline == p + 96 && with_bank(image, |b| b.records.contains_key(&inline))) {
            return Ok((STOCK, 0)); // not this owner's inline view
        }
        if a.flags & 8 != 0 && inline == 0 {
            return Ok((STOCK, 0)); // stock dereferences the missing inline view; keep its behaviour
        }
        let Some(Prepared { initial_upload, d, native, aux, elements, bpe }) = prepare_backing(image, a, pixels, None, standalone_color, None)? else { return Ok((STOCK, 0)) };
        let refs: u16 = rd(p + 70);
        write_entry_fields(p, a, elements, bpe);
        wr::<u16>(p + 70, refs);
        let mut clear = [0f32; 4];
        if a.flags & 0x60 != 0 {
            clear = rd(a.clear);
        }
        let generation = GENERATION.fetch_add(1, Ordering::Relaxed);
        let backing = Arc::new(NativeBacking { image: native.clone(), desc: d, generation, clear });
        let states = initial_states(image, a, &d);
        let mut new_record = None;
        if inline != 0 {
            // 01BCBAB0(+40): the old descriptor is released (stock push of its slot) and
            // `[view+0x18]` zeroed.
            with_bank(image, |b| detach(b, image, inline, Detach::Release));
            wr::<u64>(inline + 24, 0);
            if let Some((role, view, range, tk)) = aux {
                wr::<u64>(inline + 8, p as u64);
                wr::<u8>(inline + 16, tk);
                wr::<u32>(inline + 18, u32::MAX);
                wr::<u16>(inline + 22, u16::MAX);
                let Some(minted) = mint_for(image, role, inline, generation, false)? else { return Ok((REJECT, 0)) };
                wr::<u64>(inline + 24, minted.0 as u64);
                new_record = Some(Record::new(role, p, view, native.format, native.clone(), range, minted));
            }
        }
        let republish = new_record.is_some();
        with_bank(image, |b| {
            b.backings.insert(p, backing);
            b.initial_content.remove(&p);
            if let Some(point) = initial_upload {
                b.initial_content.insert(p, InitialContent { backing_generation: generation, point });
            }
            b.states.insert(p, StateBlock { states, generation });
            if let Some(r) = new_record {
                b.records.insert(inline, r);
            }
        });
        if republish {
            publish_bindless(image, inline);
        }
        if let Some((retire, _)) = RETIREMENT_OBSERVERS.get() {
            retire(image, p, old.image.image);
        }
        // r225: a re-described lane drops its staging (new description, new image); the next
        // CPU lock stages the new one from the new seed.
        cpu_lock::retire(image, p, true);
        if pixels.is_none() {
            register_fresh_target_backing(image, a, &d, &native);
        }
        remember_cpu_seed(image, p, generation, pixels);
        Ok((DONE, p))
    }
}

fn state_kind(a4: u8) -> u8 {
    // 01BCB3A0 initial resource-state selector from the flag byte
    if a4 & 4 != 0 {
        7
    } else if a4 & 2 != 0 {
        8 + 2 * ((a4 & 8) >> 3)
    } else if a4 & 1 != 0 {
        9 | ((a4 & 8) >> 2)
    } else if a4 & 0x10 != 0 {
        6
    } else if a4 & 0x80 != 0 {
        5
    } else if a4 & 8 != 0 {
        1
    } else if a4 & 0x20 != 0 {
        14
    } else if a4 & 0x40 != 0 {
        15
    } else {
        0
    }
}

// ---------------------------------------------------------------- record construction
unsafe fn init_header(rec: usize, vt: usize, w18: u16) {
    unsafe {
        wr::<u64>(rec, vt as u64);
        wr::<u64>(rec + 8, 0);
        wr::<u16>(rec + 16, 1);
        wr::<u16>(rec + 18, w18);
        wr::<u64>(rec + 20, 0xFFFF_FFFF_0000_0000);
        wr::<u32>(rec + 28, 0xFFFF);
    }
}

unsafe fn sampled_view(image: usize, backing: usize, req_p: usize, existing: usize) -> Result<(u32, usize)> {
    unsafe { view_record(image, backing, req_p, existing, (*VT_VIEW), false) }
}

/// 01BC9780 ConstructTextureViewOfExistingBacking for a backing this owner
/// created natively. Its immediate arm is the 01BCA490 record (same +8/+16/
/// +18/+22 fields from the same type switch and 01BCABF0 normalisation) with
/// vtable 0A295F50 and the inferred type written back to request +25; +24 is
/// this owner's token instead of the 01BCADB0 pool descriptor. STOCK means
/// "not a native immediate backing" or "not lowered" (caller decides).
///
/// # Safety
/// `backing`, `req_p` (28-byte request) and `existing` are the stock arguments.
pub unsafe fn texture_view_of_native(image: usize, backing: usize, req_p: usize, existing: usize) -> Result<(u32, usize)> {
    unsafe { view_record(image, backing, req_p, existing, (*VT_TEXTURE_VIEW), true) }
}

/// True if `backing` is a live backing of this owner on the immediate arm.
///
/// # Safety
/// `backing` is a guest pointer or null.
pub unsafe fn is_native_immediate(image: usize, backing: usize) -> bool {
    backing != 0 && resolve_backing(image, backing).is_some() && unsafe { !is_deferred(backing) }
}

unsafe fn view_record(image: usize, backing: usize, req_p: usize, existing: usize, vt_elf: usize, write_type: bool) -> Result<(u32, usize)> {
    unsafe {
        if backing == 0 || is_deferred(backing) {
            return Ok((STOCK, 0));
        }
        let Some(bk) = resolve_backing(image, backing) else { return Ok((STOCK, 0)) };
        let d = bk.desc;
        let mut req = read_req(req_p);
        let (ty, k4) = view_type_kind(&d, req.ty);
        let Some(vt) = vk_view_type(ty) else { return Ok((STOCK, 0)) };
        if existing != 0 {
            if rd::<u64>(existing) != g(image, vt_elf) as u64 {
                return Ok((STOCK, 0));
            }
            let old: usize = rd(existing + 24);
            if old != 0 && !with_bank(image, |b| b.records.get(&existing).is_some_and(|r| r.slot == old)) {
                return Ok((STOCK, 0));
            }
        }
        let mut work = req;
        let (lo, hi) = normalize_view_request(&d, &mut work);
        let fmt_override = if req.fmt == 0 || req.fmt == d.fmt {
            None
        } else {
            match engine_format_to_vk_mapped(req.fmt, 0) {
                // a reinterpreting request must carry the image's own lane route
                Some(f) if same_swizzle(f.swizzle, bk.image.swizzle) && (f.format == bk.image.format ||
                    bk.image.frame_formats.is_some_and(|pair| pair.allows(bk.image.format, f.format))) => Some(f.format),
                _ if bk.image.frame_formats.is_some() => bail!(
                    "sampled format {:#04x} not admitted for backing format {:#04x} ({:?})", req.fmt, d.fmt, bk.image.format),
                _ => return Ok((STOCK, 0)),
            }
        };
        let scale = if matches!(vt, vk::ImageViewType::CUBE | vk::ImageViewType::CUBE_ARRAY) { 6 } else { 1 };
        let (fl, nl) = if vt == vk::ImageViewType::TYPE_3D { (0, 1) } else { (work.first_layer * scale, work.layers.max(1) * scale) };
        let r = ViewRange { view_type: vt, first_mip: work.first_mip, mips: work.mips.max(1), first_layer: fl, layers: nl };
        let mut write_normalized_request = || {
            req = work;
            write_req(req_p, &req);
            if write_type && req.ty == 0 {
                wr::<u8>(req_p + 25, ty);
            }
        };
        let (view, range) = match make_view(&bk.image, r, Role::Sampled, fmt_override) {
            Ok(Some(view)) => view,
            Ok(None) => return Ok((STOCK, 0)),
            // w2-01: an exhausted native descriptor takes the same null path
            // as 01BC9E64 / 01BCA5F5's free branch. The stock constructor had
            // already normalized the request and consumed any prior record.
            Err(ref e) if matches!(e.downcast_ref::<vk::Result>().copied(),
                Some(vk::Result::ERROR_OUT_OF_HOST_MEMORY | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                    | vk::Result::ERROR_TOO_MANY_OBJECTS)) => {
                write_normalized_request();
                if existing != 0 {
                    // The stock free branch releases the record's slot (01BCBAB0) before the free.
                    with_bank(image, |b| detach(b, image, existing, Detach::Release));
                    wr::<usize>(existing + 8, backing);
                    wr::<u64>(existing + 24, 0);
                    if write_type {
                        // 01BC9E64: RetailTlsAllocatorFree(record, 32).
                        let free: unsafe extern "sysv64" fn(usize, usize) =
                            std::mem::transmute(g(image, sv_core::sym!("DeferredGraphRecordsDeferredGraphRecordsAnchor6")));
                        free(existing, 32);
                    } else {
                        // 01BCAAD2: the sampled record's deleting destructor.
                        let destroy: unsafe extern "sysv64" fn(usize) =
                            std::mem::transmute(rd::<usize>(g(image, vt_elf) + 8));
                        destroy(existing);
                    }
                }
                return Ok((DONE, 0));
            }
            Err(e) => return Err(e),
        };
        let rec = if existing != 0 {
            existing
        } else {
            let Some(rec) = engine_alloc(image, 32, 16) else {
                // No guest record was allocated (do not enter the console body).
                let mut views = bk.image.views.lock().unwrap();
                if let Some(i) = views.iter().position(|&v| v == view) {
                    views.swap_remove(i);
                    bk.image.dev.destroy_image_view(view, None);
                }
                return Ok((DONE, 0));
            };
            wr::<u64>(rec, g(image, vt_elf) as u64);
            wr::<u64>(rec + 8, 0);
            wr::<u16>(rec + 16, separate_view_flags(write_type)); // stock seeds 0x0314 / 0x0214
            wr::<u32>(rec + 18, u32::MAX);
            wr::<u16>(rec + 22, u16::MAX);
            wr::<u64>(rec + 24, 0);
            rec
        };
        write_normalized_request();
        wr::<u64>(rec + 8, backing as u64);
        wr::<u8>(rec + 16, (16 * ty) | k4);
        wr::<u32>(rec + 18, lo);
        wr::<u16>(rec + 22, hi);
        let generation = bk.generation;
        // Stock re-describes an existing record by releasing its slot (01BCBAB0) and popping a
        // new one in 01BCADB0.
        if existing != 0 {
            with_bank(image, |b| detach(b, image, existing, Detach::Release));
            wr::<u64>(rec + 24, 0);
        }
        let Some(minted) = mint_for(image, Role::Sampled, rec, generation, false)? else { return Ok((REJECT, 0)) };
        wr::<u64>(rec + 24, minted.0 as u64);
        with_bank(image, |b| b.records.insert(rec, Record::new(Role::Sampled, backing, view, fmt_override.unwrap_or(bk.image.format), bk.image.clone(), range, minted)));
        publish_bindless(image, rec);
        Ok((DONE, rec))
    }
}

/// Depth (168 B, +24/+28 via the xor transform of 01BCA250) and aux colour (1056 B, direct bits of
/// 01BC71C0) views share one shape: header, backing reference, subresource bits, token in the body.
///
/// A depth-class view (`01BCA250`) requested over a colour-class native image (the per-subresource
/// builder `01BC9F70` does this for every backing; stock then encodes a colour target descriptor
/// through `08517A80`) keeps its stock CPU shape (vtable, backing reference, subresource bits) and
/// carries a colour-attachment token; readers resolve the role from the token. r205: decided by the
/// arguments (backing class), for every caller.
/// Witness-only mirror of the STOCK arms of [`target_view`]: `(code, name, request)`. Reads only; the
/// request dwords are `{mip, slice0, nslices, format}` as `target_view` reads them.
unsafe fn target_view_stock_reason(image: usize, backing: usize, req_p: usize, depth: bool) -> (u8, &'static str, String) {
    unsafe {
        let req = format!("{}/{}/{}/{:#x}", rd::<u32>(req_p), rd::<u32>(req_p + 4), rd::<u32>(req_p + 8), rd::<u8>(req_p + 12));
        if backing == 0 {
            return (1, "null-backing", req);
        }
        if is_deferred(backing) {
            return (2, "deferred-backing", req);
        }
        let Some(bk) = resolve_backing(image, backing) else { return (3, "backing-not-native", req) };
        if !depth && bk.image.depth {
            return (4, "colour-view-of-depth-image", req);
        }
        let (mut mip, mut s0, mut ns): (u32, u32, u32) = (rd(req_p), rd(req_p + 4), rd(req_p + 8));
        let mut fmt: u8 = rd(req_p + 12);
        let d = bk.desc;
        let _ = view_bits(&d, &mut mip, &mut s0, &mut ns, &mut fmt);
        if fmt != d.fmt {
            return (5, "format-differs-from-backing", format!("{req} (backing_fmt={:#04x})", d.fmt));
        }
        if d.kind != 1 {
            return (6, "not-2d", req);
        }
        (7, "existing-record-mismatch-or-alloc-or-view", req)
    }
}
unsafe fn target_view(image: usize, backing: usize, req_p: usize, existing: usize, depth: bool) -> Result<(u32, usize)> {
    unsafe {
        if backing == 0 || is_deferred(backing) {
            return Ok((STOCK, 0));
        }
        let Some(bk) = resolve_backing(image, backing) else { return Ok((STOCK, 0)) };
        let d = bk.desc;
        let colour_target_record = depth && !bk.image.depth;
        if depth != bk.image.depth && !colour_target_record {
            return Ok((STOCK, 0)); // role/class mismatch (e.g. depth view of a colour-class image)
        }
        if existing != 0 {
            let vt = g(image, if depth { (*VT_DEPTH) } else { (*VT_COLOR) }) as u64;
            if rd::<u64>(existing) != vt || rd::<usize>(existing + 8) != backing {
                return Ok((STOCK, 0)); // stock would release/retarget the old backing reference
            }
        }
        let (mut mip, mut s0, mut ns): (u32, u32, u32) = (rd(req_p), rd(req_p + 4), rd(req_p + 8));
        let mut fmt: u8 = rd(req_p + 12);
        let (lo, hi) = view_bits(&d, &mut mip, &mut s0, &mut ns, &mut fmt);
        let fmt_override = if fmt == d.fmt { None } else {
            match formats::engine_format_to_vk(fmt, 0) {
                Some(f) if !depth && bk.image.frame_formats.is_some_and(|pair| pair.allows(bk.image.format, f.format)) => Some(f.format),
                // No stock descriptor body can interpret a mutable native frame root.
                _ if bk.image.frame_formats.is_some() => bail!(
                    "target format {fmt:#04x} not admitted for backing format {:#04x} ({:?})", d.fmt, bk.image.format),
                _ => return Ok((STOCK, 0)),
            }
        };
        let vt = if d.kind == 3 {
            vk::ImageViewType::TYPE_2D_ARRAY
        } else if d.cnt > 1 {
            vk::ImageViewType::TYPE_2D_ARRAY
        } else {
            vk::ImageViewType::TYPE_2D
        };
        if d.kind != 1 {
            return Ok((STOCK, 0)); // attachments are lowered for 2D images only
        }
        let r = ViewRange { view_type: vt, first_mip: mip, mips: 1, first_layer: s0, layers: ns.max(1) };
        let role = if depth && !colour_target_record { Role::DepthAttachment } else { Role::ColorAttachment };
        let (view, range) = match make_view(&bk.image, r, role, fmt_override) {
            Ok(Some(v)) => v,
            Ok(None) => return Ok((STOCK, 0)),
            Err(ref err) if bk.image.frame_formats.is_some() && existing == 0 && matches!(
                err.downcast_ref::<vk::Result>().copied(), Some(vk::Result::ERROR_OUT_OF_HOST_MEMORY |
                    vk::Result::ERROR_OUT_OF_DEVICE_MEMORY | vk::Result::ERROR_TOO_MANY_OBJECTS)) => {
                // The caller's null-view continuation releases the frame owner.
                return Ok((DONE, 0));
            }
            Err(err) => return Err(err),
        };
        let size = if depth { 168 } else { 1056 };
        let rec = if existing != 0 {
            existing
        } else {
            let Some(rec) = engine_alloc(image, size, 16) else {
                bk.image.views.lock().unwrap().retain(|&v| v != view);
                bk.image.dev.destroy_image_view(view, None);
                return Ok((if bk.image.frame_formats.is_some() { DONE } else { STOCK }, 0));
            };
            init_header(rec, g(image, if depth { (*VT_DEPTH) } else { (*VT_COLOR) }), if depth { 0 } else { 1 });
            wr::<u64>(rec + 8, backing as u64);
            let rc: u16 = rd(backing + 70);
            wr::<u16>(backing + 70, rc.wrapping_add(1));
            rec
        };
        write_target_request(req_p, mip, s0, ns, fmt);
        if depth {
            let lo = if (hi_nibble(lo, hi)) == 0xF { lo } else { (depth_flag(d.fmt) | (lo & 0xFFEF_FFEF)) ^ 0x10_0000 };
            wr::<u32>(rec + 24, lo);
            wr::<u16>(rec + 28, hi);
            let b: u8 = rd(rec + 18);
            let b = (rd::<u8>(req_p + 13) << 5) | (b & 0xDF);
            wr::<u8>(rec + 18, (rd::<u8>(req_p + 14) << 6) | (b & 0xBF));
            wr::<u8>(rec + 19, fmt);
        } else {
            wr::<u32>(rec + 24, lo);
            wr::<u16>(rec + 28, hi);
            let b: u8 = rd(rec + 18);
            wr::<u8>(rec + 18, ((2 * mip) as u8 & 0x1E) | (b & 0xE1));
            wr::<u8>(rec + 19, fmt);
        }
        if existing != 0 {
            // The re-described record's body word: its slot goes back to the pool.
            with_bank(image, |b| detach(b, image, existing, Detach::Release));
        }
        std::ptr::write_bytes((rec + 32) as *mut u8, 0, size - 32);
        let Some(minted) = mint_for(image, role, rec, bk.generation, true)? else { return Ok((REJECT, 0)) };
        wr::<u64>(rec + 32, minted.0 as u64);
        with_bank(image, |b| b.records.insert(rec, Record::new(role, backing, view, fmt_override.unwrap_or(bk.image.format), bk.image.clone(), range, minted)));
        Ok((DONE, rec))
    }
}
/// `0300631C` has already normalised the request and published the CPU
/// header of `backing+0x28`'s inline record. Its return word `03006321`
/// stores our result to the same record's +0x18. Other callers of 01BCADB0
/// can store the return in other records; they must not alias this slot.
unsafe fn normalized_inline_view(
    image: usize, backing: usize, request: usize, mode: u32,
) -> Result<(u32, usize)> {
    let Some(bk) = resolve_backing(image, backing) else { return Ok((STOCK, 0)) };
    // Native admission has committed. An unknown layout must not reach the
    // legacy descriptor pool with a null console backing.
    if request == 0 || mode != 0 || bk.image.depth || unsafe {
        is_deferred(backing) || !cpu_lock::console_address_is_native(image, backing) || read_desc(backing + 56) != bk.desc
    } {
        return Ok((REJECT, 0));
    }
    let rec = unsafe { rd::<usize>(backing + 40) };
    if rec != backing + 96 || unsafe { rd::<usize>(rec + 8) } != backing {
        return Ok((REJECT, 0));
    }
    let req = unsafe { read_req(request) };
    let (ty, kind) = view_type_kind(&bk.desc, req.ty);
    if req.b24 != 0 || req.fmt != bk.desc.fmt || req.first_mip != 0 ||
        req.mips != bk.desc.mips as u32 || req.first_layer != 0 ||
        req.layers != bk.desc.cnt as u32 || bk.desc.kind != 1 ||
        unsafe { rd::<u8>(rec + 16) } != (16 * ty) | kind {
        return Ok((REJECT, 0));
    }
    let token = unsafe { rd::<usize>(rec + 24) };
    let current = with_bank(image, |bank| bank.records.get(&rec).map(|r|
        r.backing == backing && r.role == Role::Sampled && r.generation == bk.generation &&
        r.slot == token && r.range.first_mip == 0 &&
        r.range.mips == req.mips && r.range.first_layer == 0 && r.range.layers == req.layers));
    match (current, token) {
        (Some(true), _) => return Ok((DONE, token)), // idempotent on a prepared inline view
        (None, 0) => {},                             // prior 01BCBAB0 release cleared the slot
        _ => return Ok((REJECT, 0)),
    }
    let Some(view_type) = vk_view_type(ty) else { return Ok((REJECT, 0)) };
    let range = ViewRange { view_type, first_mip: 0, mips: req.mips, first_layer: 0, layers: req.layers };
    let Some((view, range)) = make_view(&bk.image, range, Role::Sampled, None)? else {
        return Ok((REJECT, 0));
    };
    let format = bk.image.format;
    let image_lease = bk.image.clone();
    let published = with_bank(image, |bank| -> Result<Option<usize>> {
        if !bank.backings.get(&backing).is_some_and(|b| Arc::ptr_eq(b, &bk)) ||
            bank.records.contains_key(&rec) {
            return Ok(None);
        }
        // The slot 01BCADB0 would pop for this view (stock int 41 when exhausted -> REJECT).
        let Some(minted) = mint(bank, image, Role::Sampled, rec, bk.generation, false)? else { return Ok(None) };
        bank.records.insert(rec, Record::new(Role::Sampled, backing, view, format, image_lease, range, minted));
        Ok(Some(minted.0))
    })?;
    // The guest continuation, not this bridge, stores the returned slot at +0x18.
    Ok(match published {
        Some(slot) => {
            publish_bindless(image, rec);
            (DONE, slot)
        }
        None => (REJECT, 0),
    })
}

fn hi_nibble(lo: u32, hi: u16) -> u32 {
    let v = (hi as u64) << 32 | lo as u64;
    ((v >> 44) & 0xF) as u32
}
unsafe fn write_target_request(p: usize, mip: u32, s0: u32, ns: u32, fmt: u8) {
    unsafe {
        wr(p, mip);
        wr(p + 4, s0);
        wr(p + 8, ns);
        wr(p + 12, fmt);
    }
}

/// `01BC6540` key==0 with an existing root (`a3 != 0`): stock re-describes the root's backing in
/// place (`CreateColorTargetBacking(..., existing = root+8)`), leaves the root's backing reference
/// alone (same object) and recomputes the root bits from the new description. Roots or backings
/// that are not this owner's (legacy roots, retargeting to a different backing) take stock.
unsafe fn root_reinit(image: usize, a: &BackingArgs) -> Result<(u32, usize)> {
    unsafe {
        let root = a.existing;
        if root & 7 != 0 || rd::<u64>(root) != g(image, (*VT_ROOT)) as u64 {
            return Ok((STOCK, 0));
        }
        let backing: usize = rd(root + 8);
        if backing == 0 || resolve_backing(image, backing).is_none() {
            return Ok((STOCK, 0));
        }
        let ba = BackingArgs { existing: backing, ..*a };
        let (st, _) = reinit_backing(image, &ba)?;
        if st != DONE {
            return Ok((st, 0));
        }
        let d = read_desc(a.desc);
        let (lo, hi, flag) = root_bits(&d);
        wr::<u32>(root + 24, lo);
        wr::<u16>(root + 28, hi);
        let b: u8 = rd(root + 18);
        wr::<u8>(root + 18, (flag & 0x1E) | (b & 0xE1));
        wr::<u8>(root + 19, d.fmt);
        Ok((DONE, root))
    }
}

unsafe fn root_record(image: usize, a: &BackingArgs, key: u32) -> Result<(u32, usize)> {
    unsafe {
        if key != 0 {
            return Ok((STOCK, 0)); // transient arm stays guest bookkeeping
        }
        if a.existing != 0 {
            return root_reinit(image, a);
        }
        let (st, backing) = create_backing(image, a)?;
        if st != DONE {
            return Ok((st, 0));
        }
        let Some(rec) = engine_alloc(image, 32, 16) else {
            // stock would trap here after having built the backing; retire ours, keep that behaviour
            retire_backing(image, backing);
            return Ok((REJECT, 0));
        };
        let d = read_desc(a.desc);
        init_header(rec, g(image, (*VT_ROOT)), 0);
        wr::<u64>(rec + 8, backing as u64);
        let (lo, hi, flag) = root_bits(&d);
        wr::<u32>(rec + 24, lo);
        wr::<u16>(rec + 28, hi);
        let b: u8 = rd(rec + 18);
        wr::<u8>(rec + 18, (flag & 0x1E) | (b & 0xE1));
        wr::<u8>(rec + 19, d.fmt);
        Ok((DONE, rec))
    }
}

// ---------------------------------------------------------------- C16 standalone colour
static STANDALONE_BACKING_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PrimTexfamilyStandaloneBackingReturn"));

// 0386A690's colour arm calls the backing factory with entry RSP=RBP-0x78.
// The return to 02F2DB00 is therefore at entry RSP+0x80, not an argument.
// From the same frame RBX's prior comes from the live publication cell.
unsafe fn standalone_cell(image: usize, frame: *mut u64) -> Option<(usize, u8)> {
    if unsafe { arg(frame, F_STACK - 1) } as usize != g(image, (*STANDALONE_BACKING_RETURN)) {
        return None;
    }
    let outer = (unsafe { arg(frame, F_STACK - 1 + 0x80 / 8) } as usize).checked_sub(g(image, 0))?;
    match outer {
        o if o == sv_core::sym!("PrimTexfamilySite02F2DE3A") => Some((g(image, sv_core::sym!("PrimTexfamilyStandaloneCellA")), 0x56)),
        o if o == sv_core::sym!("PrimTexfamilySite02F2DE83") => Some((g(image, sv_core::sym!("PrimTexfamilyStandaloneCellB")), 0x38)),
        _ => None,
    }
}

fn standalone_color_range() -> ViewRange {
    ViewRange { view_type: vk::ImageViewType::TYPE_2D, first_mip: 0, mips: 1, first_layer: 0, layers: 1 }
}

// NULL makes 0386A78F take the original 0386A9DC error branch; the outer
// producer then overwrites the cell. Drop only its reference to a prior
// wrapper. Other guest refs and in-flight native leases retain their backing.
unsafe fn standalone_null(image: usize, prior: usize) -> (u32, usize) {
    if prior != 0 {
        let release: unsafe extern "sysv64" fn(usize) -> u32 =
            unsafe { std::mem::transmute(g(image, sv_core::sym!("Row189VisibilityAttachmentReleaseTarget"))) };
        unsafe { release(prior) };
    }
    (DONE, 0)
}

/// `None`: the arguments are not the standalone recipe; the call is served by the generic
/// colour-backing path like any other caller (logged once).
unsafe fn standalone_backing(image: usize, cell: usize, fmt: u8, a: &BackingArgs, ret_elf: usize) -> Option<(u32, usize)> {
    unsafe {
        let d = read_desc(a.desc);
        let prior: usize = rd(cell);
        if a.tag != 0 || a.a3 != 1 || a.flags != 0x28 || a.init_a5 != 0 || a.plus76 != 2
            || a.cfg != 0 || a.ptr32 != 0 || a.clear == 0
            || d != (Desc { fmt, cnt: 1, kind: 1, tile: 0xff, samples: 0, mips: 1, f11: 0, f13: 3, ..d })
            || (prior == 0 && a.existing != 0)
            || (prior != 0 && (rd::<usize>(prior) != g(image, (*VT_COLOR))
                || a.existing == 0 || rd::<usize>(prior + 8) != a.existing))
        {
            sv_core::startup_guard_log::observe_once("texfamily standalone colour recipe differs, generic backing path",
                shape_key(a), || format!("caller ELF {ret_elf:08X} format={fmt:#x} desc={d:?} flags={:#x} prior={prior:#x} existing={:#x}",
                    a.flags, a.existing));
            return None;
        }
        if !desc_valid(&d) {
            return Some(standalone_null(image, prior)); // same null as 01BC8270; no allocation
        }
        let result = if a.existing == 0 {
            build_fresh_backing(image, a, None, None, true)
        } else {
            rebuild_backing(image, a, None, true)
        };
        Some(match result {
            Ok((DONE, backing)) => (DONE, backing),
            Err(error) if vulkan_exhausted(&error) => {
                eprintln!("texfamily standalone {fmt:#x} allocation: {error:#}");
                standalone_null(image, prior)
            }
            Ok((REJECT, _)) => (REJECT, 0), // stock's own trap at the same allocation
            other => {
                if let Err(error) = &other {
                    eprintln!("texfamily standalone {fmt:#x}: {error:#}");
                }
                (backing_stock(image, WHICH_COLOR_BACKING, ret_elf, a, "standalone-colour-not-lowered"), 0)
            }
        })
    }
}

// Keep 01BC71C0's stock CPU wrapper allocation, refcounts, normalization and
// return. 08517340 only fills its console descriptor body; replace that body
// with the prepared view on the same backing generation.
unsafe fn standalone_color_body(image: usize, frame: *mut u64) -> u32 {
    unsafe {
        let rec = arg(frame, F_RDI) as usize;
        if rec == 0 {
            return STOCK;
        }
        let backing = rd::<usize>(rec + 8);
        let Some(bk) = resolve_backing(image, backing) else { return STOCK };
        let Some(view) = bk.image.standalone_color_view else { return STOCK };
        let req = arg(frame, F_RSI) as usize;
        // Admitted by arguments: a colour wrapper over a standalone native backing whose request
        // is the prepared whole-image view. Anything else keeps the stock body.
        if rd::<usize>(rec) != g(image, (*VT_COLOR)) || req == 0
            || [rd::<u32>(req), rd::<u32>(req + 4), rd::<u32>(req + 8)] != [0, 0, 1]
            || rd::<u8>(req + 12) != bk.desc.fmt
        {
            let ret_elf = (arg(frame, F_STACK - 1) as usize).wrapping_sub(g(image, 0));
            return decline(WHICH_STANDALONE_COLOR_BODY, ret_elf, "standalone-view-request", u64::from(bk.desc.fmt), || {
                let words = if req == 0 { [0; 3] } else { [rd::<u32>(req), rd::<u32>(req + 4), rd::<u32>(req + 8)] };
                format!("record={rec:#x} backing={backing:#x} request={words:?} fmt={:#x}",
                    if req == 0 { 0 } else { rd::<u8>(req + 12) })
            });
        }
        // A wrapper re-filled in place gives its previous body slot back first.
        with_bank(image, |b| detach(b, image, rec, Detach::Release));
        std::ptr::write_bytes((rec + 32) as *mut u8, 0, 1056 - 32);
        let minted = match mint_for(image, Role::ColorAttachment, rec, bk.generation, true) {
            Ok(Some(minted)) => minted,
            Ok(None) => return REJECT,
            Err(e) => {
                eprintln!("texfamily standalone colour body {rec:#x}: {e:#}");
                return REJECT;
            }
        };
        wr::<usize>(rec + 32, minted.0);
        with_bank(image, |b| b.records.insert(rec, Record::new(
            Role::ColorAttachment, backing, view, bk.image.format, bk.image.clone(), standalone_color_range(), minted,
        )));
        DONE // 01BC7318 returns the stock wrapper in R14, not the helper's RAX
    }
}

// ---------------------------------------------------------------- hook entry
unsafe fn arg(frame: *mut u64, i: usize) -> u64 {
    unsafe { *frame.add(i) }
}

/// Existing-arm replay precedence list (see [`existing_arm_replay`]; phase-2
/// debt): call sites already owned by an existing per-callsite arm (call/return
/// window patched in the integrated stage, or an arm thunk returning into the
/// retail word) keep their stock contract; the primitive replays stock for
/// them. ELF return VAs, sorted; generated from the integrated PE vs
/// ps5-boot-current and re-checked against target/stage in r205.
/// 04249131 / 062FF19D / 041EA6E4 (former row-180 G3 frontiers, removed): the
/// indirect-lighting banks now reach this owner for those calls.
/// r209: the 21 engine-default returns of 01BC4120 (01BC4466..01BC4D95) are
/// removed: those stock calls now reach this owner by their arguments. The
/// auxiliary colour/depth pair (01BC489C, 01BC48DB) keeps its arm.
/// r290: the scene reconstruction depth returns (04238604 01BC7E10, 0423863B 01BCA250,
/// 04238FF2 01BCA490, 0423902F / 04239054 / 0423907A 01BCA250) are removed: their
/// producer arms are gone and the stock calls reach this owner by their arguments.
static EXISTING_ARM_RETURNS: std::sync::LazyLock<Vec<u32>> =
    std::sync::LazyLock::new(|| { let mut v = vec![
    (sv_core::sym!("PrimTexfamilySite00AC3A28") as u32), (sv_core::sym!("PrimTexfamilySite01BC489C") as u32), (sv_core::sym!("ArenaAttachSite253") as u32), (sv_core::sym!("PrimTexfamilySite01BC4922") as u32), (sv_core::sym!("RejoinRetailCpuTexturePrepAfterNativeAuxiliaryPair") as u32),
    (sv_core::sym!("Row180ScaledTargetsAnchorsSite23") as u32), (sv_core::sym!("PrimTexfamilySite04236D08") as u32), (sv_core::sym!("PrimTexfamilySite04236D39") as u32), (sv_core::sym!("PrimTexfamilySite04236F8A") as u32), (sv_core::sym!("PrimTexfamilySite04237047") as u32), (sv_core::sym!("PrimTexfamilySite042371DC") as u32),
    (sv_core::sym!("PrimTexfamilySite04237299") as u32), (sv_core::sym!("PrimTexfamilySite04237438") as u32), (sv_core::sym!("PrimTexfamilySite042374F2") as u32), (sv_core::sym!("PrimTexfamilySite04237DF8") as u32), (sv_core::sym!("PrimTexfamilySite04237E29") as u32), 
    (sv_core::sym!("PrimTexfamilySite042386AF") as u32), (sv_core::sym!("PrimTexfamilySite0423876C") as u32), (sv_core::sym!("PublishRetailSceneFullResolutionDepthCompanion") as u32), (sv_core::sym!("ArenaAttachSite752") as u32), (sv_core::sym!("PrimTexfamilySite042389E9") as u32),
    (sv_core::sym!("PrimTexfamilySite04239482") as u32), (sv_core::sym!("PrimTexfamilySite04239519") as u32),
    (sv_core::sym!("PrimTexfamilySite042395B4") as u32), (sv_core::sym!("PrimTexfamilySite042397B4") as u32), (sv_core::sym!("PrimTexfamilySite0423999D") as u32), (sv_core::sym!("PrimTexfamilySite04239B6C") as u32), (sv_core::sym!("PrimTexfamilySite04239C2E") as u32), (sv_core::sym!("PrimTexfamilySite04239E0F") as u32),
        sv_core::sym!("PrimTexfamilySite01BC5E6F") as u32,
        sv_core::sym!("PrimTexfamilySite01BC6013") as u32,
        sv_core::sym!("stop_after_native_atlas_fence_before_legacy_font_stores") as u32,
        sv_core::sym!("PrimTexfamilySite0386BA4C") as u32,
        sv_core::sym!("PrimTexfamilySite0386E991") as u32,
        sv_core::sym!("PrimTexfamilySite0408F83B") as u32,
        sv_core::sym!("Row180ScaledTargetsAnchorsSite20") as u32,
        sv_core::sym!("PrimTexfamilySite062B7295") as u32,
        sv_core::sym!("PrimTexfamilySite062B748D") as u32,
        sv_core::sym!("Row180HairKeyBanksWitnessesAnchor21") as u32,
        sv_core::sym!("Row180HairKeyBanksWitnessesAnchor22") as u32,
]; v.sort_unstable(); v });

#[cfg(test)]
mod w2_12 {
    use super::*;

    // (alias return, backing-factory return, exact root selector). Since p2/phg45
    // the five nonzero 01BC6540 roots have no G4 arm either: every row is admitted.
    // The last row uses 0386A690, not 01BC6540 (keyed backing, row-252 recipe).
    static CASCADE_ALIASES: std::sync::LazyLock<[(usize, usize, u32); 15]> =
    std::sync::LazyLock::new(|| [
        (sv_core::sym!("PrimTexfamilySite02F2E254"), sv_core::sym!("PrimTexfamilySite02F2E1EF"), 0),
        (sv_core::sym!("PrimTexfamilySite02F2E32D"), sv_core::sym!("PrimTexfamilySite02F2E2C8"), 0),
        (sv_core::sym!("PrimTexfamilySite02F2E3CE"), sv_core::sym!("PrimTexfamilySite02F2E369"), 0),
        (sv_core::sym!("PrimTexfamilySite02F2E4A8"), sv_core::sym!("PrimTexfamilySite02F2E443"), 0),
        (sv_core::sym!("PrimTexfamilySite02F2E5DD"), sv_core::sym!("PrimTexfamilySite02F2E578"), 0x0047_0046),
        (sv_core::sym!("PrimTexfamilySite02F2E681"), sv_core::sym!("PrimTexfamilySite02F2E61C"), 0),
        (sv_core::sym!("PrimTexfamilySite02F2E728"), sv_core::sym!("PrimTexfamilySite02F2E6C3"), 0x0047_0046),
        (sv_core::sym!("PrimTexfamilySite02F2E7CF"), sv_core::sym!("PrimTexfamilySite02F2E76A"), 0x0047_0046),
        (sv_core::sym!("PrimTexfamilySite02F2E876"), sv_core::sym!("PrimTexfamilySite02F2E811"), 0x0047_0046),
        (sv_core::sym!("PrimTexfamilySite02F2EA5A"), sv_core::sym!("PrimTexfamilySite02F2E9F5"), 0x0047_0046),
        (sv_core::sym!("PrimTexfamilySite02F2EB27"), sv_core::sym!("PrimTexfamilySite02F2EAC2"), 0),
        (sv_core::sym!("PrimTexfamilySite02F2EC58"), sv_core::sym!("PrimTexfamilySite02F2EBF3"), 0),
        (sv_core::sym!("PrimTexfamilySite02F2EE2C"), sv_core::sym!("PrimTexfamilySite02F2EDC7"), 0),
        (sv_core::sym!("PrimTexfamilySite02F2EED0"), sv_core::sym!("PrimTexfamilySite02F2EE6B"), 0),
        (sv_core::sym!("PrimTexfamilySite02F2F293"), sv_core::sym!("PrimTexfamilySite02F2F230"), 0x0052_0036),
    ]);

    #[test]
    fn immediate_cascade_roots_are_not_excluded_as_g4_keyed() {
        let image = 0x400000;
        assert!(EXISTING_ARM_RETURNS.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(CASCADE_ALIASES.windows(2).all(|pair| pair[0].0 < pair[1].0));
        for (alias, root, key) in CASCADE_ALIASES.iter().copied() {
            assert!(root < alias);
            if key != 0x0052_0036 {
                assert!(return_admitted(image, image + PE + root), "alias {alias:08X}");
            }
        }
        assert!(return_admitted(image, image + PE + sv_core::sym!("PrimTexfamilySite041D9F93"))); // CPU-seeded water detail
        assert!(!return_admitted(image, image + PE + 0x08F6_A000)); // foreign thunk return
    }
}

/// Existing-arm replay precedence (cut rework phase 1; phase-2 debt). This is
/// not a caller filter: admission to the native owner is decided by the
/// primitive's arguments alone (`run`). The only calls the owner leaves to
/// stock by return word are replays of the primitive by another module's
/// existing arm, which must not be double-owned:
/// * host (Rust) or scene-code thunk return words outside ELF text
///   (`0..08F6A000`), e.g. ph_g4's Rust replay of 01BC6540;
/// * the ELF return words in `EXISTING_ARM_RETURNS`: since r46-m1 a thunk that
///   replays a relocated stock call reaches the callee with the original
///   return word (`attach_ps5_return_words`). Every entry's call site is
///   patched in the integrated stage except `0386BA4C`, whose stock record the
///   nested-dimensions alias arm (`0386BA53` store) publishes.
/// Phase 2 deletes those arms and this list with them.
fn existing_arm_replay(image: usize, ret: usize) -> bool {
    let Some(elf) = ret.checked_sub(image + PE) else { return true };
    elf >= 0x08F6_A000 || EXISTING_ARM_RETURNS.binary_search(&(elf as u32)).is_ok()
}

/// [`existing_arm_replay`] for the return word of the hooked frame.
fn replayed_by_existing_arm(image: usize, frame: *mut u64, which: u32) -> bool {
    existing_arm_replay(image, unsafe { *frame.add(return_slot(which)) } as usize)
}

/// Frame index of the caller's return word for `which`.
fn return_slot(which: u32) -> usize {
    if which == WHICH_TEXTURE_BACKING { F_STACK_TAIL8 - 1 } else { F_STACK - 1 }
}

/// Kept name and signature for `startup_prim_keyedtarget` (keyed-root
/// publication): true for every retail caller that is not an existing-arm
/// replay ([`existing_arm_replay`]). It no longer filters callers.
pub fn return_admitted(image: usize, ret: usize) -> bool {
    !existing_arm_replay(image, ret)
}

#[cfg(test)]
mod r205_admission_by_arguments {
    use super::*;

    /// r290: the scene reconstruction depth producer (04238636 BuildSceneRenderTargets) and its
    /// four alias views reach the owner by their arguments. ELF return words, independent
    /// literals from the stock disassembly (call site + 5).
    #[test]
    fn scene_reconstruction_depth_returns_are_admitted() {
        let image = 0x4000_0000usize;
        for elf in [0x0423_8604usize, 0x0423_863B, 0x0423_8FF2, 0x0423_902F, 0x0423_9054, 0x0423_907A] {
            assert!(EXISTING_ARM_RETURNS.binary_search(&(elf as u32)).is_err(), "{elf:08X}");
            assert!(return_admitted(image, image + PE + elf), "{elf:08X}");
        }
        assert_eq!(sv_core::sym!("PrimTexfamilySite0423863B"), 0x0423_863B);
        assert_eq!(sv_core::sym!("ArenaAttachSite367"), 0x0423_907A);
    }

    #[test]
    fn only_existing_arm_replays_take_stock_by_return_word() {
        let image = 0x4000_0000usize;
        let at = |elf: usize| image + PE + elf;
        // Any retail return word that is not an existing-arm replay is admitted, listed or not.
        for elf in [0x0000_1000usize, 0x0123_4567, 0x0E4B_53C8 & 0x07FF_FFFF, 0x08F6_9FFF] {
            if EXISTING_ARM_RETURNS.binary_search(&(elf as u32)).is_err() {
                assert!(return_admitted(image, at(elf)), "{elf:08X}");
                assert!(!existing_arm_replay(image, at(elf)));
            }
        }
        // Existing-arm replays: the list, host/thunk return words, and words below the image.
        for &ret in EXISTING_ARM_RETURNS.iter() {
            assert!(existing_arm_replay(image, at(ret as usize)) && !return_admitted(image, at(ret as usize)));
        }
        assert!(existing_arm_replay(image, at(0x08F6_A000)));
        assert!(existing_arm_replay(image, 0x1000));
        assert!(EXISTING_ARM_RETURNS.windows(2).all(|p| p[0] < p[1]));
        assert_eq!(return_slot(WHICH_TEXTURE_BACKING), F_STACK_TAIL8 - 1);
        assert_eq!(return_slot(WHICH_COLOR_BACKING), F_STACK - 1);
    }

    #[test]
    fn unserved_arguments_run_stock_and_never_trap() {
        assert_eq!(decline(WHICH_TEXTURE_BACKING, 0x0123_4567, "r205-test", 7, || "detail".into()), STOCK);
        assert_eq!(decline(WHICH_TEXTURE_BACKING, 0x0123_4567, "r205-test", 7, || unreachable!("logged once")), STOCK);
        assert!(vulkan_exhausted(&anyhow::Error::new(vk::Result::ERROR_OUT_OF_DEVICE_MEMORY)));
        assert!(!vulkan_exhausted(&anyhow::anyhow!("upload layout mismatch")));
    }

    #[test]
    fn block_compressed_codes_are_descriptor_admitted_for_every_caller() {
        // Formerly only inside the Scaleform materialize lane.
        for code in [0x47u8, 0x4a, 0x4d] {
            assert!(!SCALEFORM_TARGET_LANE.with(|c| c.get()));
            assert!(engine_format_to_vk_mapped(code, 0).is_some(), "{code:#x}");
        }
        // Lane-routed attachment codes stay with the listed Scaleform override.
        assert!(scaleform_target_format(0x41).is_none());
    }
}

// ---------------------------------------------------------------- w2-08
#[cfg(test)]
mod w2_08_tests {
    use super::*;

    // (alias return, backing/attachment producer return, alias publication offset).
    // These are provenance assertions, not a return allow-list for 01BC9780.
    static WATER_VIEWS: std::sync::LazyLock<Vec<(u32, u32, usize)>> =
    std::sync::LazyLock::new(|| vec![
        (sv_core::sym!("PrimTexfamilySite06154A71") as u32, (sv_core::sym!("PrimTexfamilySite061549F1") as u32), 0x160), // immediate
        (sv_core::sym!("PrimTexfamilySite06154B7B") as u32, (sv_core::sym!("PrimTexfamilySite06154AFB") as u32), 0x168), // immediate
        (sv_core::sym!("PrimTexfamilySite06154C44") as u32, (sv_core::sym!("PrimTexfamilySite06154BD9") as u32), 0x150), // keyed, List10
        (sv_core::sym!("PrimTexfamilySite06154D05") as u32, (sv_core::sym!("PrimTexfamilySite06154C9A") as u32), 0x158), // keyed, List10
        (sv_core::sym!("PrimTexfamilySite06154E88") as u32, (sv_core::sym!("PrimTexfamilySite06154E1D") as u32), 0x170), // keyed, List10
        (sv_core::sym!("PrimTexfamilySite06155173") as u32, (sv_core::sym!("PrimTexfamilySite061550F3") as u32), 0x178), // immediate
        (sv_core::sym!("PrimTexfamilySite06155286") as u32, (sv_core::sym!("PrimTexfamilySite06155206") as u32), 0xB198), // immediate
        (sv_core::sym!("PrimTexfamilySite061553C9") as u32, (sv_core::sym!("PrimTexfamilySite0615535E") as u32), 0x108), // zero key immediate / keyed List10
        (sv_core::sym!("PrimTexfamilySite061554E8") as u32, (sv_core::sym!("PrimTexfamilySite06155467") as u32), 0x110), // immediate
        (sv_core::sym!("PrimTexfamilySite061557BA") as u32, (sv_core::sym!("PrimTexfamilySite06155756") as u32), 0x138), // keyed, List10, indexed publication
        (sv_core::sym!("PrimTexfamilySite06155848") as u32, (sv_core::sym!("PrimTexfamilySite061556DB") as u32), 0x2D210), // immediate
        (sv_core::sym!("PrimTexfamilySite06155954") as u32, (sv_core::sym!("PrimTexfamilySite061558D3") as u32), 0x2D218), // immediate
        (sv_core::sym!("PrimTexfamilySite06155A60") as u32, (sv_core::sym!("PrimTexfamilySite061559DF") as u32), 0x2D220), // immediate
        (sv_core::sym!("PrimTexfamilySite06155B28") as u32, (sv_core::sym!("PrimTexfamilySite06155ABC") as u32), 0x2D228), // keyed, List10
        (sv_core::sym!("PrimTexfamilySite06155BE0") as u32, (sv_core::sym!("PrimTexfamilySite06155B74") as u32), 0x2D230), // keyed, List10
        (sv_core::sym!("PrimTexfamilySite06155EF8") as u32, (sv_core::sym!("PrimTexfamilySite06155E71") as u32), 0x180), // immediate
        (sv_core::sym!("PrimTexfamilySite06155FBA") as u32, (sv_core::sym!("PrimTexfamilySite06155F4E") as u32), 0x188), // keyed, List10
        (sv_core::sym!("PrimTexfamilySite0615610E") as u32, (sv_core::sym!("PrimTexfamilySite061560A2") as u32), 0xF0), // keyed, List10
    ]);

    #[test]
    fn water_view_census_keeps_distinct_backings_and_publications() {
        let mut alias_returns = std::collections::BTreeSet::new();
        let mut backing_returns = std::collections::BTreeSet::new();
        let mut publications = std::collections::BTreeSet::new();
        for &(alias, backing, cell) in WATER_VIEWS.iter() {
            assert!(alias_returns.insert(alias));
            assert!(backing_returns.insert(backing));
            assert!(publications.insert(cell));
            assert!(backing < alias && cell % 8 == 0);
        }
        assert_eq!(WATER_VIEWS.len(), 18);
    }

    #[test]
    fn water_and_depth_calls_keep_shared_texture_admission() {
        // Sampled G4 depth (+18h plane mode 1/2), and nonzero-key water roots.
        // The native views are materialized by row 252; no per-call arm is needed.
        for ret in [
            sv_core::sym!("PrimTexfamilySite038699AA"), sv_core::sym!("PrimTexfamilySite03869B2C"), // List08 depth/stencil routes
            sv_core::sym!("PrimTexfamilySite06155756"), sv_core::sym!("PrimTexfamilySite061560A2"), // keyed root publication, not alias returns
            sv_core::sym!("PrimTexfamilySite061549C0"), sv_core::sym!("PrimTexfamilySite06154ACA"), sv_core::sym!("PrimTexfamilySite061550C2"), sv_core::sym!("PrimTexfamilySite061551D5"), // standalone backings
            sv_core::sym!("PrimTexfamilySite06155436"), sv_core::sym!("PrimTexfamilySite061556AA"), sv_core::sym!("PrimTexfamilySite061558A2"), sv_core::sym!("PrimTexfamilySite061559AE"), sv_core::sym!("PrimTexfamilySite06155E40"),
        ] {
            assert!(return_admitted(0, PE + ret), "w2-08 return {ret:08X}");
        }
        // The former G4 Image arm (03869A0B) has no arm since p2/phg45.
        assert!(return_admitted(0, PE + sv_core::sym!("PrimTexfamilySite03869A0B")));
    }
}

// ---------------------------------------------------------------- r62-s62amb (row-189 census)
// Package r62-s62amb: row-189 callers that the shared primitives already serve, named with
// their contract so the census join and this owner agree. No per-callsite arm: every entry
// below goes through the generic path of its primitive. Static evidence (private IDA copy of
// retail.i64) and boot receipts are in target/wk-r62-s62amb/handoff.md. ELF VAs throughout.
//
// Stage 03C62300 InitAmbientMapSemantics: 03C627DD clears the list root/views, then
// 03C62844 calls AmbientTypedGridRootsCreate 01BC4E90 (preset dword 0D0B548C). Its
// stock-free order, observed through 01BC553C in the r60ambient / r61grid / r61wind boots:
//   01BC6540 key 0 roots 0D0B54E8 / 0D0B54F0 (WxW, 7 layers, fmt 0B, flags 0x88) and
//   0D0B5500 (fmt 1B, 5 mips) -> `root_record`; 01BCBCD0 0D0B54F8 (W/2, 7 layers, fmt 0A,
//   1 mip, flags 0x88, cfg 0 = Seed::Empty) -> fresh target initialisation through TEXBACK;
//   01BC6540 key 0x270025 0D0B5508 -> transient
//   STOCK here, native storage from keyedtarget `root_publish_bridge` at 01BC6691
//   ("keyedroot_publish ... published" at 01BC51C5).
//   01BC9780 views: on the native 0D0B54F8 / 0D0B5500 backings -> textureview entry ->
//   `texture_view_of_native`; on the transient 0D0B5508 backing -> stock CPU record queued in
//   TransientDeferredViewSlots 0E3D1F10 (no pool: 01BC9911 reaches 01BC9AD2 only for tag-2
//   +0x10 == 1, which the
//   native row-252 placement never writes), lowered by the row-252 placement drain.
//   01BCA490 views: 01BC54F6 on 0D0B5500 -> `sampled_view`; 01BC553C on 0D0B5508 -> stock
//   (receipt `backing_native=0`) queue arm 01BCA796 / 01BCAB30 into TransientAuxiliaryViewSlots
//   0E3D1F08 (01BCA77B reaches the 01BCA95C pool pop only for +0x10 == 1, same argument),
//   row-252 drain.
// Stage 0274FF50 (SnowTracks resources, inference): 027500B0 0275054C calls 01BCBCD0 only when
// 027507B0 left [state+0xC0] null; desc 4x4 fmt 1C, 1 mip, cfg {pixels, 64, 0, 0, 0}, flags 8
// -> `cpu_seed` Pixels(64) -> native image + inline view. REJECT/refusal never replays stock,
// so the stock 01BCC10C -> 01BCADB0 pool pops and the 01BCBC30 / 01BCC370 registry entries
// below it are unreachable from this caller.
/// (ELF return word, hooked sink, served by).
#[cfg_attr(not(test), allow(dead_code))]
static S62AMB_SERVED: std::sync::LazyLock<Vec<(u32, u32, &str)>> =
    std::sync::LazyLock::new(|| vec![
    (sv_core::sym!("PrimTexfamilySite01BC4F27") as u32, (sv_core::sym!("CreateRetailColorTargetBacking") as u32), "texfamily root_record (ambient array target 0D0B54E8)"),
    (sv_core::sym!("PrimTexfamilySite01BC4F7A") as u32, (sv_core::sym!("CreateRetailColorTargetBacking") as u32), "texfamily root_record (ambient array target 0D0B54F0)"),
    (sv_core::sym!("PrimTexfamilySite01BC5125") as u32, (sv_core::sym!("CreateRetailTextureBacking") as u32), "texfamily empty image (ambient half-res array 0D0B54F8)"),
    (sv_core::sym!("PrimTexfamilySite01BC5189") as u32, (sv_core::sym!("CreateRetailColorTargetBacking") as u32), "texfamily root_record (ambient 5-mip target 0D0B5500)"),
    (sv_core::sym!("PrimTexfamilySite01BC51C5") as u32, (sv_core::sym!("CreateRetailColorTargetBacking") as u32), "keyedtarget root_publish_bridge (transient 0D0B5508, key 0x270025)"),
    (sv_core::sym!("PrimTexfamilySite01BC5203") as u32, (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), "textureview -> texture_view_of_native (0D0B5530)"),
    (sv_core::sym!("PrimTexfamilySite01BC5244") as u32, (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), "textureview -> texture_view_of_native (0D0B5548)"),
    (sv_core::sym!("PrimTexfamilySite01BC5289") as u32, (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), "textureview -> texture_view_of_native (0D0B5550)"),
    (sv_core::sym!("PrimTexfamilySite01BC52CE") as u32, (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), "textureview -> texture_view_of_native (0D0B5558)"),
    (sv_core::sym!("PrimTexfamilySite01BC5313") as u32, (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), "textureview -> texture_view_of_native (0D0B5560)"),
    (sv_core::sym!("PrimTexfamilySite01BC5358") as u32, (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), "textureview -> texture_view_of_native (0D0B5568)"),
    (sv_core::sym!("PrimTexfamilySite01BC539D") as u32, (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), "transient queue 0E3D1F10 -> row-252 placement (0D0B5570)"),
    (sv_core::sym!("PrimTexfamilySite01BC53E2") as u32, (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), "transient queue 0E3D1F10 -> row-252 placement (0D0B5578)"),
    (sv_core::sym!("PrimTexfamilySite01BC5427") as u32, (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), "transient queue 0E3D1F10 -> row-252 placement (0D0B5580)"),
    (sv_core::sym!("PrimTexfamilySite01BC546C") as u32, (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), "transient queue 0E3D1F10 -> row-252 placement (0D0B5588)"),
    (sv_core::sym!("PrimTexfamilySite01BC54B1") as u32, (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), "transient queue 0E3D1F10 -> row-252 placement (0D0B5590)"),
    (sv_core::sym!("PrimTexfamilySite01BC54F6") as u32, (sv_core::sym!("PrimTexfamilyEntriesSite3") as u32), "texfamily sampled_view (0D0B5598)"),
    (sv_core::sym!("PrimTexfamilySite01BC553C") as u32, (sv_core::sym!("PrimTexfamilyEntriesSite3") as u32), "transient queue 0E3D1F08 -> row-252 placement (0D0B55A0)"),
    (sv_core::sym!("PrimTexfamilySite01BC9762") as u32, (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), "01BC9700 default alias of a native root -> texture_view_of_native"),
    (sv_core::sym!("PrimTexfamilySite01BCA79D") as u32, (sv_core::sym!("PrimTexfamilyEntriesSite3") as u32), "queue-arm insert 0E3D1F08 (fresh record) -> row-252 placement"),
    (sv_core::sym!("PrimTexfamilySite01BCAB37") as u32, (sv_core::sym!("PrimTexfamilyEntriesSite3") as u32), "queue-arm insert 0E3D1F08 (reused record) -> row-252 placement"),
    (sv_core::sym!("PrimTexfamilySite02750551") as u32, (sv_core::sym!("CreateRetailTextureBacking") as u32), "texfamily cpu_seed 4x4 fmt 1C, 64 bytes (SnowTracks fallback)"),
]);

#[cfg(test)]
mod s62amb_tests {
    use super::*;

    #[test]
    fn only_ambient_texback_arms_first_use_for_the_same_array() {
        let d = Desc {
            w: 128, h: 128, cnt: 7, kind: 1, fmt: 0x0a, tile: 0,
            samples: 0, mips: 1, f11: 0, f13: 0,
        };
        let ambient = sv_core::sym!("PrimTexfamilySite01BC5125");
        for ret in [ambient - 1, ambient, ambient + 1, sv_core::sym!("PrimTexfamilySite01BC3EC9")] {
            {
                let _target = TargetArm::texback(ret);
                assert_eq!(fresh_target_class(&d), ret == ambient);
            }
            assert!(!fresh_target_class(&d));
        }
    }

    #[test]
    fn return_admitted_callers_are_not_existing_arms() {
        // Return-gated entries (01BC6540 / 01BCBCD0 / 01BCA490 and the keyed-root publication,
        // which reuses `return_admitted`) must keep admitting these callers. 01BC9780 is gated by
        // backing ownership, not by return word.
        let mut seen = std::collections::BTreeSet::new();
        for &(ret, sink, _) in S62AMB_SERVED.iter() {
            assert!(seen.insert(ret), "duplicate s62amb return {ret:08X}");
            assert!((ret as usize) < 0x08F6_A000);
            match sink {
                s if [(sv_core::sym!("CreateRetailColorTargetBacking") as u32), (sv_core::sym!("CreateRetailTextureBacking") as u32), (sv_core::sym!("PrimTexfamilyEntriesSite3") as u32)].contains(&s) => assert!(
                    EXISTING_ARM_RETURNS.binary_search(&ret).is_err(),
                    "{ret:08X} is listed as an existing arm"
                ),
                s if s == (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32) => {}
                _ => panic!("unexpected s62amb sink {sink:08X}"),
            }
        }
        assert_eq!(S62AMB_SERVED.len(), 22);
    }

    #[test]
    fn snowtracks_fallback_is_one_tight_rgba8_seed() {
        // 02750436..02750453: desc {4, 4, 1, kind 1, fmt 1C, tile 0, 1 mip}; 03881430 sizes the
        // CPU span linearly (4 * 4 * 32 bits = 64 bytes); cfg {src 0275052E, len 02750531},
        // cfg+0x10..+0x24 zeroed at 02750535 / 0275053A.
        let d = Desc { w: 4, h: 4, cnt: 1, kind: 1, fmt: 0x1c, tile: 0, samples: 0, mips: 1, f11: 0, f13: 0 };
        assert!(desc_valid(&d));
        assert_eq!(seed_contract(&d, [0x1000, 64, 0, 0, 0], 32), Seed::Pixels((0x1000, 64)));
    }
}

// ---- r62-s5ba: row-189 stage 03C5BA00 voxel texture (generic admission, no arm) ----
// `063D78B0` (two objects per `063D7D60` call, 03C5BAD6 / 03C5BC5C) builds a 3D texture next to its
// mode-1 voxel grid (`startup_prim_grid_roots::s5ba_voxel_shape`):
// * return `0x01BC_E045` (`01BCDFD0` call 01BCE040 -> `01BCBCD0`): tag 0, desc {W,H,D, kind 3, fmt 0x2A,
//   tile 0, samples 0, mips 1, f11 0, f13 0} (01BCE006..01BCE028), a3 1, cfg null, flags 0x188 (inline
//   view), init 1, clear = zeroed 16 bytes, existing = `[obj+38h]` (zero for a fresh object). Generic
//   `return_admitted` + `cpu_seed` (cfg null -> `Seed::Empty`) -> `build_backing`, 3D R32 image.
// * return `0x063D_7983` (`063D797E` -> `01BC9780`): request `PrimaryCompanionViewRequestSeed` {2, mip 0,
//   mips 15, layer 0}, layers 0xFFF, type 10 (3D), fmt 0, prior `[obj+40h]`: generic sampled view of the
//   native backing (mips clamp to 1). Release `063D7AF0`: view via `01BCBAB0`/`08521AA0`, backing via
//   `00C87990`. Neither return is in `EXISTING_ARM_RETURNS`.
// ---- end r62-s5ba ----

/// Return word of the `01BCBCD0` call inside `08D4E930` (`08D4E9F5`). `08D4E930` reaches it only
/// when its stack arg `a9` is 0, which only the five `sub_64A02C0` per-owner decoration texture
/// layers pass (`064A0893/064A09F0/064A0B57/064A0CBE/064A0E1D`, return words site+5); the other
/// caller `0643DD8F` stores 1 there and skips the backing call. The return word therefore names
/// exactly those five producers.
static DECORATION_OWNER_TEXTURE_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PrimTexfamilySite08D4E9FD"));

/// `08D4E930` engine formats for class 0..3 (BC1, BC3, BC5, BC7) and the sRGB-ish bit.
#[cfg(test)]
fn decoration_class_format(class: u8, bit: u8) -> Option<u8> {
    match class {
        0 => Some(0x47 + bit),
        1 => Some(0x4D + bit),
        2 => Some(0x53),
        3 => Some(0x62 | bit),
        _ => None,
    }
}

/// The record description `08D4E930` writes (`+0 W, +2 H, +4 depth 1, +6 kind 1, +7 format,
/// +10 mips`) is one square 2D block-compressed image; anything else is not a decoration layer.
fn decoration_owner_texture_desc(d: &Desc) -> bool {
    matches!(d.fmt, 0x47 | 0x48 | 0x4D | 0x4E | 0x53 | 0x62 | 0x63)
        && d.kind == 1 && d.cnt == 1 && d.samples == 0
        && d.w == d.h && d.w.is_power_of_two() && d.mips >= 1
}

/// Native image of one per-owner decoration texture layer, keyed by its record (the `08D4E930`
/// description, which is also what the texfamily registry keys the returned backing by). The
/// stock backing aliases the manager's transient pyramid through `cfg` (`a10`); the native image
/// owns its own memory and ignores `cfg`, which stock still stores into the record at +32..+64.
/// The content (decoration blend + compression, stock writes `record+48`) stays zero until a
/// native pass writes the image.
unsafe fn admit_decoration_owner_texture(image: usize, a: &BackingArgs) -> Result<(u32, usize)> {
    unsafe {
        let d = read_desc(a.desc);
        if a.existing != 0 || a.tag != 0 || !decoration_owner_texture_desc(&d) {
            return Ok((STOCK, 0));
        }
        let mut b = *a;
        b.cfg = 0; // borrowed transient pyramid: not storage of this image
        b.storage_borrowed = false;
        let result = build_fresh_backing(image, &b, None, None, false)?;
        if result.0 == DONE {
            static LOGGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            if !LOGGED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                sv_core::startup_guard_log::log_now(&format!(
                    "SkylineVice decoration owner texture: record {:#x} fmt {:#x} {}x{} mips {}",
                    a.desc, d.fmt, d.w, d.h, d.mips));
            }
        }
        Ok(result)
    }
}

/// These producers pass a borrowing contract to ConfigureRetailTextureBackingAndLayout
/// (`01BCC4E0`, cfg+0x10), not a CPU upload (cfg+0). The contract belongs to the
/// producer even if its handle resolves to NULL. Do not let a failed resolution
/// fall through to the generic empty-native-image arm.
fn is_borrowed_texture_caller(ret: usize) -> bool {
    // 0184DDFE has two cfg setup paths. Both carry a borrowed owner span
    // (0184DB70 common storage and 0184DD7D handle-backed storage).
    [sv_core::sym!("PrimTexfamilyFrameTextureReturn"), sv_core::sym!("PrimTexfamilySite03005995"), sv_core::sym!("PrimTexfamilySite03FB04DF"), sv_core::sym!("PrimTexfamilySite081A249D"), sv_core::sym!("PrimTexfamilySite08D4E9FD")].contains(&ret)
}

/// Return word of `0184DDFE call 01BCBCD0` in the regular-frame texture owner `0184DAF0`. Both of
/// its cfg arms (fixed 512x1024 and per-owner geometry) hand the engine's streaming placement
/// `{address cfg+0x10, span cfg+0x18}` with no seed data (cfg+0/+8 zero). The only writers and
/// readers of that placement are the frame passes, which reach the root through the native
/// view owners, so the native image owns its own memory and the placement is held as a lease
/// (`PlacementRegistry`) until the last native image reference is dropped.
static FRAME_TEXTURE_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PrimTexfamilyFrameTextureReturn"));

/// Admission of the frame-texture root over borrowed storage. `(STOCK, 0)` replays stock (null
/// placement, unsupported recipe, or an allocation failure) with the claim released again;
/// REJECT stops on an aliasing conflict instead of mailing a second image over a live lease.
unsafe fn admit_frame_texture(image: usize, a: &BackingArgs) -> Result<(u32, usize)> {
    unsafe {
        if a.existing != 0 || a.tag != 0 || a.desc == 0 || a.cfg == 0 {
            return Ok((STOCK, 0));
        }
        let (seed, seed_len): (u64, u64) = (rd(a.cfg), rd(a.cfg + 8));
        let (address, span): (u64, u64) = (rd(a.cfg + 16), rd(a.cfg + 24));
        if seed != 0 || seed_len != 0 || address == 0 || span == 0 {
            return Ok((STOCK, 0)); // null placement is not a blank image (stock keeps its path)
        }
        let lease = match crate::host_services::placement_claim_exclusive(address, span, address) {
            Ok(l) => l,
            Err(e) => {
                eprintln!("texfamily frame texture: {e:#}");
                return Ok((REJECT, 0));
            }
        };
        let mut b = *a;
        b.storage_borrowed = true;
        let frame_formats = FrameFormats::for_desc(read_desc(a.desc));
        let result = build_fresh_backing_with_formats(image, &b, None,
            Some(BorrowedPlacement { address, lease }), false, frame_formats);
        if sv_frame::startup_witness_trace::enabled() {
            if let Ok((DONE, backing)) = &result {
                sv_frame::startup_witness_trace::emit("g14", (*FRAME_TEXTURE_RETURN) as u32,
                    "frame_texture_placement_publish", format_args!("backing={backing:#x} address={address:#x} span={span:#x} lease_id={} lease_generation={}",
                        lease.id, lease.generation));
            }
        }
        result
    }
}

fn borrowed_texture_status(native_shell: bool) -> u32 {
    // Foreign/fresh shells still use stock (including its original failure continuations).
    // A native shell cannot be sent through stock backing/descriptor retirement.
    if native_shell { REJECT } else { STOCK }
}

#[cfg(test)]
mod borrowed_texture_tests {
    use super::*;

    #[test]
    fn producer_contract_does_not_depend_on_the_pointer_or_on_an_adjacent_site() {
        for ret in [sv_core::sym!("PrimTexfamilyFrameTextureReturn"), sv_core::sym!("PrimTexfamilySite03005995"), sv_core::sym!("PrimTexfamilySite03FB04DF"), sv_core::sym!("PrimTexfamilySite081A249D"), sv_core::sym!("PrimTexfamilySite08D4E9FD")] {
            assert!(is_borrowed_texture_caller(ret));
            assert!(!is_borrowed_texture_caller(ret - 5));
            assert!(!is_borrowed_texture_caller(ret + 1));
        }
        assert!(!is_borrowed_texture_caller(sv_core::sym!("PrimTexfamilyCurveTableReturn")));
        // Direct slab reconfigure enters 01BCC4E0 without passing this hook.
        assert!(!is_borrowed_texture_caller(sv_core::sym!("PrimTexfamilySite03006263")));
        assert_eq!(borrowed_texture_status(false), STOCK);
        assert_eq!(borrowed_texture_status(true), REJECT);
    }
}

#[cfg(test)]
mod frame_format_tests {
    use super::*;

    const MOVIE: Desc = Desc { w: 3840, h: 2160, cnt: 1, kind: 1, fmt: 0x1d,
        tile: 0xff, samples: 0, mips: 1, f11: 0, f13: 3 };

    #[test]
    fn frame_format_list_admits_only_the_rgba8_unorm_srgb_pair() {
        use vk::Format as F;
        let pair = FrameFormats::for_desc(MOVIE).unwrap();
        assert_eq!(pair.0, [F::R8G8B8A8_UNORM, F::R8G8B8A8_SRGB]);
        assert!(pair.allows(pair.0[0], pair.0[1]));
        assert!(pair.allows(pair.0[1], pair.0[0]));
        assert!(!pair.allows(pair.0[1], F::R8G8B8A8_UINT));
        assert!(!pair.allows(pair.0[1], F::B8G8R8A8_UNORM));
        for d in [Desc { fmt: 0x57, ..MOVIE }, Desc { fmt: 0x1e, ..MOVIE },
            Desc { kind: 3, ..MOVIE }, Desc { mips: 2, ..MOVIE }] {
            assert_eq!(FrameFormats::for_desc(d), None);
        }
        let (mut mip, mut slice, mut n, mut fmt) = (0, 0, 0xfff, 0x1c);
        assert_eq!(view_bits(&MOVIE, &mut mip, &mut slice, &mut n, &mut fmt), (u32::MAX, u16::MAX));
        assert_eq!((mip, slice, n, fmt), (0, 0, 1, 0x1c));
    }

    #[test]
    fn device_creates_4k_srgb_image_with_unorm_attachment_and_srgb_sample() -> Result<()> {
        use vk::Format as F;
        // Independent Linux/Windows Vulkan fixture: no title or WSI.
        unsafe {
            let entry = ash::Entry::load()?;
            let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_2);
            let inst = entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None)?;
            let result = (|| {
                let phys = inst.enumerate_physical_devices()?.into_iter().max_by_key(|&p|
                    inst.get_physical_device_properties(p).device_type == vk::PhysicalDeviceType::DISCRETE_GPU)
                    .context("no Vulkan physical device")?;
                let family = inst.get_physical_device_queue_family_properties(phys).iter()
                    .position(|f| f.queue_flags.contains(vk::QueueFlags::GRAPHICS)).context("no graphics queue")? as u32;
                let queues = [vk::DeviceQueueCreateInfo::default().queue_family_index(family).queue_priorities(&[1.0])];
                let dev = inst.create_device(phys, &vk::DeviceCreateInfo::default().queue_create_infos(&queues), None)?;
                let result = (|| {
                    let native = make_image_on_device(&inst, phys, &dev, &MOVIE, false,
                        FrameFormats::for_desc(MOVIE))?.context("no 4K mutable movie image")?;
                    assert_eq!(native.format, F::R8G8B8A8_SRGB);
                    assert!(make_view(&native, standalone_color_range(), Role::ColorAttachment,
                        Some(F::R8G8B8A8_UNORM))?.is_some());
                    assert!(make_view(&native, standalone_color_range(), Role::Sampled, None)?.is_some());
                    let err = make_view(&native, standalone_color_range(), Role::ColorAttachment,
                        Some(F::R8G8B8A8_UINT)).err().context("UINT view was not refused")?.to_string();
                    assert!(err.contains("R8G8B8A8_UINT") && err.contains("R8G8B8A8_SRGB"));
                    let immutable = make_image_on_device(&inst, phys, &dev, &MOVIE, false, None)?
                        .context("no 4K immutable movie image")?;
                    assert!(make_view(&immutable, standalone_color_range(), Role::ColorAttachment,
                        Some(F::R8G8B8A8_UNORM)).is_err());
                    Ok(())
                })();
                dev.destroy_device(None);
                result
            })();
            inst.destroy_instance(None);
            result
        }
    }
}

// ---------------------------------------------------------------- s589tex census pin (r62)
/// Package s589tex (row-189 stage `03C589F0`, r62): every texture/target/view call of
/// `064149E0` BuildVolumeTextureAndGridResourceBank reaches an existing shared owner. Nothing here
/// changes admission; the table pins the static census (capstone over the original ELF, checked in
/// IDA 9.3) so that a later deny-list entry or shape gate change that would drop one of these
/// callers back to the console path fails a test. Arms:
/// R0 `01BC6540` key 0 -> `WHICH_ROOT`/`root_record` (native backing + root record);
/// RK `01BC6540` key != 0 -> stock transient arm (planner node via `040D4180`, no console storage)
///    plus the keyedtarget publication at `01BC6691` (witnessed r61grid-165804 for 064150B7..06415775);
/// V0 `01BC9780` over an R0 root -> `texture_view_of_native` (vtable 0A295F50);
/// VK `01BC9780` over an RK root -> stock deferred node in `0E3D1F10` (row-252 placement / late arm);
/// S0 `01BCA490` over an R0 root -> `sampled_view`; SK over an RK root -> stock deferred node in `0E3D1F08`.
/// The depth-format branches (`[root+0x13]` in {0x14,0x24,0x37,0x76} -> request +0x18 = 1) are
/// unreachable: every root format at these sites is an immediate in the description dword.
#[cfg(test)]
mod s589tex_census {
    use super::*;

    const R0: u8 = 0;
    const RK: u8 = 1;
    const V0: u8 = 2;
    const VK: u8 = 3;
    const S0: u8 = 4;
    const SK: u8 = 5;

    /// (ELF return word, arm) for all 162 calls of 064149E0 into 01BC6540/01BC9780/01BCA490.
    static ROWS: std::sync::LazyLock<Vec<(u32, u8)>> =
    std::sync::LazyLock::new(|| vec![
        (sv_core::sym!("PrimTexfamilySite06414D9C") as u32, R0), (sv_core::sym!("PrimTexfamilySite06414DFF") as u32, V0), (sv_core::sym!("PrimTexfamilySite06414E62") as u32, R0), (sv_core::sym!("PrimTexfamilySite06414EC5") as u32, V0), (sv_core::sym!("PrimTexfamilySite06414F28") as u32, R0), (sv_core::sym!("PrimTexfamilySite06414F8B") as u32, V0),
        (sv_core::sym!("PrimTexfamilySite06414FEE") as u32, R0), (sv_core::sym!("PrimTexfamilySite06415051") as u32, V0), (sv_core::sym!("PrimTexfamilySite064150B7") as u32, RK), (sv_core::sym!("PrimTexfamilySite0641511A") as u32, VK), (sv_core::sym!("PrimTexfamilySite06415180") as u32, RK), (sv_core::sym!("PrimTexfamilySite064151E3") as u32, VK),
        (sv_core::sym!("PrimTexfamilySite06415249") as u32, RK), (sv_core::sym!("PrimTexfamilySite064152AC") as u32, VK), (sv_core::sym!("PrimTexfamilySite06415312") as u32, RK), (sv_core::sym!("PrimTexfamilySite06415375") as u32, VK), (sv_core::sym!("PrimTexfamilySite064153DB") as u32, RK), (sv_core::sym!("PrimTexfamilySite0641543E") as u32, VK),
        (sv_core::sym!("PrimTexfamilySite064155DC") as u32, RK), (sv_core::sym!("PrimTexfamilySite0641563F") as u32, VK), (sv_core::sym!("PrimTexfamilySite064156A2") as u32, RK), (sv_core::sym!("PrimTexfamilySite06415705") as u32, VK), (sv_core::sym!("PrimTexfamilySite06415775") as u32, RK), (sv_core::sym!("PrimTexfamilySite064157D8") as u32, VK),
        (sv_core::sym!("PrimTexfamilySite06415A03") as u32, RK), (sv_core::sym!("PrimTexfamilySite06415A78") as u32, VK), (sv_core::sym!("PrimTexfamilySite06415AC0") as u32, SK), (sv_core::sym!("PrimTexfamilySite06415C8C") as u32, RK), (sv_core::sym!("PrimTexfamilySite06415D02") as u32, VK), (sv_core::sym!("PrimTexfamilySite06415D4F") as u32, SK),
        (sv_core::sym!("PrimTexfamilySite06415F08") as u32, RK), (sv_core::sym!("PrimTexfamilySite06415F72") as u32, VK), (sv_core::sym!("PrimTexfamilySite06415FB3") as u32, SK), (sv_core::sym!("PrimTexfamilySite06416038") as u32, RK), (sv_core::sym!("PrimTexfamilySite0641609B") as u32, VK), (sv_core::sym!("PrimTexfamilySite0641620C") as u32, RK),
        (sv_core::sym!("PrimTexfamilySite06416270") as u32, VK), (sv_core::sym!("PrimTexfamilySite064162CF") as u32, RK), (sv_core::sym!("PrimTexfamilySite06416333") as u32, VK), (sv_core::sym!("PrimTexfamilySite06416392") as u32, RK), (sv_core::sym!("PrimTexfamilySite064163F5") as u32, VK), (sv_core::sym!("PrimTexfamilySite06416463") as u32, R0),
        (sv_core::sym!("PrimTexfamilySite064164C6") as u32, V0), (sv_core::sym!("PrimTexfamilySite064166B4") as u32, R0), (sv_core::sym!("PrimTexfamilySite06416722") as u32, V0), (sv_core::sym!("PrimTexfamilySite06416774") as u32, S0), (sv_core::sym!("PrimTexfamilySite064167E2") as u32, R0), (sv_core::sym!("PrimTexfamilySite0641684A") as u32, V0),
        (sv_core::sym!("PrimTexfamilySite064168BF") as u32, R0), (sv_core::sym!("PrimTexfamilySite0641692D") as u32, V0), (sv_core::sym!("PrimTexfamilySite0641697F") as u32, S0), (sv_core::sym!("PrimTexfamilySite064169ED") as u32, R0), (sv_core::sym!("PrimTexfamilySite06416A55") as u32, V0), (sv_core::sym!("PrimTexfamilySite06416AC7") as u32, R0),
        (sv_core::sym!("PrimTexfamilySite06416B27") as u32, V0), (sv_core::sym!("PrimTexfamilySite06416C03") as u32, R0), (sv_core::sym!("PrimTexfamilySite06416C74") as u32, V0), (sv_core::sym!("PrimTexfamilySite06416CDB") as u32, R0), (sv_core::sym!("PrimTexfamilySite06416D3E") as u32, V0), (sv_core::sym!("PrimTexfamilySite06416D8B") as u32, S0),
        (sv_core::sym!("PrimTexfamilySite06416DEE") as u32, RK), (sv_core::sym!("PrimTexfamilySite06416E51") as u32, VK), (sv_core::sym!("PrimTexfamilySite06416EBB") as u32, RK), (sv_core::sym!("PrimTexfamilySite06416F1E") as u32, VK), (sv_core::sym!("PrimTexfamilySite06416F81") as u32, RK), (sv_core::sym!("PrimTexfamilySite06416FE4") as u32, VK),
        (sv_core::sym!("PrimTexfamilySite064171B9") as u32, VK), (sv_core::sym!("PrimTexfamilySite06417219") as u32, RK), (sv_core::sym!("PrimTexfamilySite0641727D") as u32, VK), (sv_core::sym!("PrimTexfamilySite0641735E") as u32, VK), (sv_core::sym!("PrimTexfamilySite064173BE") as u32, RK), (sv_core::sym!("PrimTexfamilySite06417422") as u32, VK),
        (sv_core::sym!("PrimTexfamilySite06417482") as u32, RK), (sv_core::sym!("PrimTexfamilySite064174E6") as u32, VK), (sv_core::sym!("PrimTexfamilySite06417546") as u32, RK), (sv_core::sym!("PrimTexfamilySite064175AA") as u32, VK), (sv_core::sym!("PrimTexfamilySite06417694") as u32, VK), (sv_core::sym!("PrimTexfamilySite064176F4") as u32, RK),
        (sv_core::sym!("PrimTexfamilySite06417758") as u32, VK), (sv_core::sym!("PrimTexfamilySite064177FB") as u32, R0), (sv_core::sym!("PrimTexfamilySite06417833") as u32, R0), (sv_core::sym!("PrimTexfamilySite06417884") as u32, V0), (sv_core::sym!("PrimTexfamilySite064178AF") as u32, S0), (sv_core::sym!("PrimTexfamilySite064178E1") as u32, V0),
        (sv_core::sym!("PrimTexfamilySite0641790C") as u32, S0), (sv_core::sym!("PrimTexfamilySite06417965") as u32, RK), (sv_core::sym!("PrimTexfamilySite064179C9") as u32, VK), (sv_core::sym!("PrimTexfamilySite06417A54") as u32, RK), (sv_core::sym!("PrimTexfamilySite06417AB8") as u32, VK), (sv_core::sym!("PrimTexfamilySite06417B1B") as u32, RK),
        (sv_core::sym!("PrimTexfamilySite06417B7E") as u32, VK), (sv_core::sym!("PrimTexfamilySite06417BE1") as u32, RK), (sv_core::sym!("PrimTexfamilySite06417C44") as u32, VK), (sv_core::sym!("PrimTexfamilySite06417CA7") as u32, RK), (sv_core::sym!("PrimTexfamilySite06417D0A") as u32, VK), (sv_core::sym!("PrimTexfamilySite06417D6D") as u32, RK),
        (sv_core::sym!("PrimTexfamilySite06417DD0") as u32, VK), (sv_core::sym!("PrimTexfamilySite06417E33") as u32, RK), (sv_core::sym!("PrimTexfamilySite06417E96") as u32, VK), (sv_core::sym!("PrimTexfamilySite06417EFC") as u32, RK), (sv_core::sym!("PrimTexfamilySite06417F5F") as u32, VK), (sv_core::sym!("PrimTexfamilySite06418260") as u32, RK),
        (sv_core::sym!("PrimTexfamilySite064182CA") as u32, VK), (sv_core::sym!("PrimTexfamilySite0641832A") as u32, RK), (sv_core::sym!("PrimTexfamilySite0641838D") as u32, VK), (sv_core::sym!("PrimTexfamilySite064183ED") as u32, RK), (sv_core::sym!("PrimTexfamilySite06418450") as u32, VK), (sv_core::sym!("PrimTexfamilySite064184B0") as u32, RK),
        (sv_core::sym!("PrimTexfamilySite06418513") as u32, VK), (sv_core::sym!("PrimTexfamilySite06418570") as u32, RK), (sv_core::sym!("PrimTexfamilySite064185D3") as u32, VK), (sv_core::sym!("PrimTexfamilySite06418641") as u32, R0), (sv_core::sym!("PrimTexfamilySite064186AB") as u32, V0), (sv_core::sym!("PrimTexfamilySite064186F0") as u32, S0),
        (sv_core::sym!("PrimTexfamilySite06418753") as u32, R0), (sv_core::sym!("PrimTexfamilySite064187B6") as u32, V0), (sv_core::sym!("PrimTexfamilySite06418816") as u32, R0), (sv_core::sym!("PrimTexfamilySite06418880") as u32, V0), (sv_core::sym!("PrimTexfamilySite064188C5") as u32, S0), (sv_core::sym!("PrimTexfamilySite06418928") as u32, R0),
        (sv_core::sym!("PrimTexfamilySite0641898B") as u32, V0), (sv_core::sym!("PrimTexfamilySite064189EE") as u32, RK), (sv_core::sym!("PrimTexfamilySite06418A58") as u32, VK), (sv_core::sym!("PrimTexfamilySite06418A99") as u32, SK), (sv_core::sym!("PrimTexfamilySite06418B07") as u32, R0), (sv_core::sym!("PrimTexfamilySite06418B6A") as u32, V0),
        (sv_core::sym!("PrimTexfamilySite06418BD3") as u32, RK), (sv_core::sym!("PrimTexfamilySite06418C3D") as u32, VK), (sv_core::sym!("PrimTexfamilySite06418C7F") as u32, SK), (sv_core::sym!("PrimTexfamilySite06418CE5") as u32, RK), (sv_core::sym!("PrimTexfamilySite06418D48") as u32, VK), (sv_core::sym!("PrimTexfamilySite06418DA8") as u32, R0),
        (sv_core::sym!("PrimTexfamilySite06418E19") as u32, V0), (sv_core::sym!("PrimTexfamilySite06418E5E") as u32, S0), (sv_core::sym!("PrimTexfamilySite06418EA5") as u32, S0), (sv_core::sym!("PrimTexfamilySite06418F0F") as u32, R0), (sv_core::sym!("PrimTexfamilySite06418F79") as u32, V0), (sv_core::sym!("PrimTexfamilySite06418FBC") as u32, S0),
        (sv_core::sym!("PrimTexfamilySite06419025") as u32, RK), (sv_core::sym!("PrimTexfamilySite0641908F") as u32, VK), (sv_core::sym!("PrimTexfamilySite064190D0") as u32, SK), (sv_core::sym!("PrimTexfamilySite06419136") as u32, RK), (sv_core::sym!("PrimTexfamilySite06419199") as u32, VK), (sv_core::sym!("PrimTexfamilySite064191F8") as u32, R0),
        (sv_core::sym!("PrimTexfamilySite06419241") as u32, V0), (sv_core::sym!("PrimTexfamilySite06419294") as u32, R0), (sv_core::sym!("PrimTexfamilySite064192F7") as u32, V0), (sv_core::sym!("PrimTexfamilySite0641936B") as u32, R0), (sv_core::sym!("PrimTexfamilySite064193C2") as u32, R0), (sv_core::sym!("PrimTexfamilySite06419425") as u32, V0),
        (sv_core::sym!("PrimTexfamilySite06419498") as u32, RK), (sv_core::sym!("PrimTexfamilySite064194FB") as u32, VK), (sv_core::sym!("PrimTexfamilySite06419549") as u32, V0), (sv_core::sym!("PrimTexfamilySite06419577") as u32, S0), (sv_core::sym!("PrimTexfamilySite064195BD") as u32, V0), (sv_core::sym!("PrimTexfamilySite064195E7") as u32, S0),
        (sv_core::sym!("PrimTexfamilySite0641962D") as u32, V0), (sv_core::sym!("PrimTexfamilySite06419657") as u32, S0), (sv_core::sym!("PrimTexfamilySite0641969D") as u32, V0), (sv_core::sym!("PrimTexfamilySite064196C7") as u32, S0), (sv_core::sym!("PrimTexfamilySite0641970D") as u32, V0), (sv_core::sym!("PrimTexfamilySite06419738") as u32, S0),
    ]);

    /// Key-0 root descriptions (return, kind, format, count, mips, f13). Extents are runtime
    /// (config `+0x140/+0x1F8/+0x1FC`, cube edge 32..64, `[rbp-0xA8]/2`); 64x64 stands in.
    static KEY0_ROOTS: std::sync::LazyLock<Vec<(u32, u8, u8, u16, u8, u8)>> =
    std::sync::LazyLock::new(|| vec![
        (sv_core::sym!("PrimTexfamilySite06414D9C") as u32, 3, 0x1a, 0x44, 1, 0), (sv_core::sym!("PrimTexfamilySite06414E62") as u32, 3, 0x18, 0x44, 1, 0),
        (sv_core::sym!("PrimTexfamilySite06414F28") as u32, 3, 0x1a, 0x44, 1, 0), (sv_core::sym!("PrimTexfamilySite06414FEE") as u32, 3, 0x18, 0x44, 1, 0),
        (sv_core::sym!("PrimTexfamilySite06416463") as u32, 3, 0x2a, 0x40, 1, 0), (sv_core::sym!("PrimTexfamilySite064166B4") as u32, 1, 0x2a, 1, 1, 0),
        (sv_core::sym!("PrimTexfamilySite064167E2") as u32, 1, 0x18, 1, 1, 0), (sv_core::sym!("PrimTexfamilySite064168BF") as u32, 1, 0x2a, 1, 1, 0),
        (sv_core::sym!("PrimTexfamilySite064169ED") as u32, 1, 0x18, 1, 1, 0), (sv_core::sym!("PrimTexfamilySite06416AC7") as u32, 1, 0x29, 1, 1, 0),
        (sv_core::sym!("PrimTexfamilySite06416C03") as u32, 1, 0x2a, 1, 1, 0), (sv_core::sym!("PrimTexfamilySite06416CDB") as u32, 1, 0x18, 1, 1, 0),
        (sv_core::sym!("PrimTexfamilySite064177FB") as u32, 2, 0x11, 6, 1, 0x10), (sv_core::sym!("PrimTexfamilySite06417833") as u32, 2, 0x11, 6, 1, 0x10),
        (sv_core::sym!("PrimTexfamilySite06418641") as u32, 3, 0x2a, 8, 1, 0), (sv_core::sym!("PrimTexfamilySite06418753") as u32, 1, 0x23, 1, 1, 0),
        (sv_core::sym!("PrimTexfamilySite06418816") as u32, 3, 0x2a, 8, 1, 0), (sv_core::sym!("PrimTexfamilySite06418928") as u32, 1, 0x23, 1, 1, 0),
        (sv_core::sym!("PrimTexfamilySite06418B07") as u32, 1, 0x1a, 1, 1, 0), (sv_core::sym!("PrimTexfamilySite06418DA8") as u32, 1, 0x2a, 6, 1, 0),
        (sv_core::sym!("PrimTexfamilySite06418F0F") as u32, 1, 0x18, 6, 1, 0), (sv_core::sym!("PrimTexfamilySite064191F8") as u32, 2, 0x1a, 6, 1, 0x10),
        (sv_core::sym!("PrimTexfamilySite06419294") as u32, 1, 0x1a, 1, 1, 0), (sv_core::sym!("PrimTexfamilySite0641936B") as u32, 1, 0x0a, 1, 5, 0x10),
        (sv_core::sym!("PrimTexfamilySite064193C2") as u32, 1, 0x0a, 1, 1, 0),
    ]);

    #[test]
    fn every_row_is_admitted_by_return() {
        assert_eq!(ROWS.len(), 162);
        let mut seen = std::collections::HashSet::new();
        for &(ret, arm) in ROWS.iter() {
            assert!(seen.insert(ret), "{ret:08X} twice");
            assert!(arm <= SK);
            assert!(return_admitted(0, ret as usize + PE), "{ret:08X} not admitted");
        }
        let roots: Vec<u32> = ROWS.iter().filter(|r| r.1 == R0).map(|r| r.0).collect();
        assert_eq!(roots, KEY0_ROOTS.iter().map(|r| r.0).collect::<Vec<_>>());
        assert_eq!(ROWS.iter().filter(|r| r.1 == RK).count(), 42);
        assert_eq!(ROWS.iter().filter(|r| matches!(r.1, V0 | S0)).count(), 44);
        assert_eq!(ROWS.iter().filter(|r| matches!(r.1, VK | SK)).count(), 51);
    }

    #[test]
    fn key0_roots_and_their_views_lower() {
        for &(ret, kind, fmt, cnt, mips, f13) in KEY0_ROOTS.iter() {
            let d = Desc { w: 64, h: 64, cnt, kind, fmt, tile: 0xff, samples: 0, mips, f11: 0, f13 };
            assert!(desc_valid(&d) && !is_depth_class(&d) && !in_gate_set(fmt), "{ret:08X}");
            assert!(engine_format_to_vk_mapped(fmt, 0).is_some(), "{ret:08X} format {fmt:#x}");
            let (w, h) = (d.w as u32, d.h as u32);
            let z = if kind == 3 { cnt as u32 } else { 1 };
            assert!(mips as u32 <= mip_chain(w, h, z) && (kind != 2 || cnt % 6 == 0), "{ret:08X}");
            // Inline view (flag 8 of 0x88) and the request types used by 064149E0 (0 and 6).
            assert!(vk_view_type(view_type_kind(&d, 0).0).is_some(), "{ret:08X}");
            if kind == 2 {
                assert_eq!(vk_view_type(view_type_kind(&d, 6).0), Some(vk::ImageViewType::TYPE_2D_ARRAY));
            }
        }
    }
}

// ---- w2-00 (wave 2, package w2-00): census pins for the row-180 deferred-tiled initializer ----
/// `041FD000` (row 180: `064D2A90 > 0252BD20 > 041FCF00 > 041FD000`; also re-entered from
/// `RunRetailInstallStageTwo` 041E3465/041E34B7 through 041FCF00). Static (capstone of eboot.elf +
/// IDA 9.3 private copy), no runtime change: every texture-family row is served by the shared
/// owners, which admit by the deny list (`EXISTING_ARM_RETURNS`) and route views by backing identity.
/// RK `01BC6540` key != 0 -> stock transient arm (planner node `040D4180`, no console storage) +
///    keyedtarget publication at `01BC6691` (`root_publish_bridge`, same deny list);
/// R0 `01BC6540` key 0 -> `root_record` (fresh, or `root_reinit` for the live cell on re-entry);
/// V0 `01BC9780` over R0 -> `texture_view_of_native`; VK `01BC9780` / SK `01BCA490` over a keyed
///    (RK or `0386A690`) root -> stock deferred node in `0E3D1F10` / `0E3D1F08`, drained natively by
///    the row-252 placement (`041FDD03` plane selectors 1/2: sampled role, r27-t9);
/// KV `01BC9780` over a `0386A690` root (owner-named 041FEFE8/0BE/196/276/4C0/6C6): native iff that
///    root is (keyedtarget key != 0, or texfamily `01BC7E10` for the key-0 loop arm);
/// RL `01BCBAB0` (+0xA guard `release_guard`) / RD `08521AA0` (rawview retire -> textureview_late /
///    poolviews / raw): prior-view retirement in the 041FF2FB loop, reachable only on re-entry with a
///    live `0B9AACB0`/`0B9AACD0` root and `[cfg+0x138] != 0`; any caller.
/// UR `01BC9780` at 041FFDDB/041FFFCB: unreachable while the scaled-target arm owns its root
///    (041FFD6B/041FFF5B site-patched, statuses 1/3 resume with RAX = 0 -> `je 041FFDE7/041FFFD7`).
/// All views use request seed `09AB0C60` {2, 0, 15, 0}, layers 0xFFF; no format here is in the
/// depth set `0x80010000100000 | 0x76`, so request `+0x18` stays 0 except the 041FDD03 companions.
#[cfg(test)]
mod w2_00_census {
    use super::*;

    const RK: u8 = 0;
    const R0: u8 = 1;
    const V0: u8 = 2;
    const VK: u8 = 3;
    const SK: u8 = 4;
    const KV: u8 = 5;
    const RL: u8 = 6;
    const RD: u8 = 7;
    const UR: u8 = 8;

    /// (ELF return word, arm) for every texture-family package row of 041FD000.
    static ROWS: std::sync::LazyLock<Vec<(u32, u8)>> =
    std::sync::LazyLock::new(|| vec![
        (sv_core::sym!("PrimTexfamilySite041FD336") as u32, RK), (sv_core::sym!("PrimTexfamilySite041FD3AA") as u32, VK), (sv_core::sym!("PrimTexfamilySite041FD419") as u32, RK), (sv_core::sym!("PrimTexfamilySite041FD489") as u32, VK), (sv_core::sym!("PrimTexfamilySite041FD4F8") as u32, RK),
        (sv_core::sym!("PrimTexfamilySite041FD568") as u32, VK), (sv_core::sym!("PrimTexfamilySite041FD703") as u32, RK), (sv_core::sym!("PrimTexfamilySite041FD775") as u32, VK), (sv_core::sym!("PrimTexfamilySite041FD7D8") as u32, RK), (sv_core::sym!("PrimTexfamilySite041FD84A") as u32, VK),
        (sv_core::sym!("PrimTexfamilySite041FD8AD") as u32, RK), (sv_core::sym!("PrimTexfamilySite041FD91F") as u32, VK), (sv_core::sym!("PrimTexfamilySite041FD982") as u32, RK), (sv_core::sym!("PrimTexfamilySite041FD9F2") as u32, VK), (sv_core::sym!("PrimTexfamilySite041FDD5D") as u32, SK),
        (sv_core::sym!("PrimTexfamilySite041FDDCF") as u32, VK), (sv_core::sym!("PrimTexfamilySite041FDE02") as u32, VK), (sv_core::sym!("PrimTexfamilySite041FDFA1") as u32, RK), (sv_core::sym!("PrimTexfamilySite041FE011") as u32, VK), (sv_core::sym!("PrimTexfamilySite041FE080") as u32, RK),
        (sv_core::sym!("PrimTexfamilySite041FE0F0") as u32, VK), (sv_core::sym!("PrimTexfamilySite041FE15F") as u32, RK), (sv_core::sym!("PrimTexfamilySite041FE1CF") as u32, VK), (sv_core::sym!("PrimTexfamilySite041FE248") as u32, RK), (sv_core::sym!("PrimTexfamilySite041FE2B8") as u32, VK),
        (sv_core::sym!("PrimTexfamilySite041FE331") as u32, RK), (sv_core::sym!("PrimTexfamilySite041FE3A1") as u32, VK), (sv_core::sym!("PrimTexfamilySite041FE41A") as u32, RK), (sv_core::sym!("PrimTexfamilySite041FE48A") as u32, VK), (sv_core::sym!("PrimTexfamilySite041FEA4F") as u32, R0),
        (sv_core::sym!("PrimTexfamilySite041FEAB3") as u32, V0), (sv_core::sym!("PrimTexfamilySite041FEB19") as u32, RK), (sv_core::sym!("PrimTexfamilySite041FEB7D") as u32, VK), (sv_core::sym!("PrimTexfamilySite041FEBE0") as u32, R0), (sv_core::sym!("PrimTexfamilySite041FEC44") as u32, V0),
        (sv_core::sym!("PrimTexfamilySite041FECAA") as u32, RK), (sv_core::sym!("PrimTexfamilySite041FED0E") as u32, VK), (sv_core::sym!("PrimTexfamilySite041FED74") as u32, RK), (sv_core::sym!("PrimTexfamilySite041FEDD8") as u32, VK), (sv_core::sym!("PrimTexfamilySite041FEE43") as u32, RK),
        (sv_core::sym!("PrimTexfamilySite041FEEA7") as u32, VK), (sv_core::sym!("PrimTexfamilySite041FEF12") as u32, RK), (sv_core::sym!("PrimTexfamilySite041FEF76") as u32, VK), (sv_core::sym!("PrimTexfamilySite041FF04C") as u32, KV), (sv_core::sym!("PrimTexfamilySite041FF122") as u32, KV),
        (sv_core::sym!("PrimTexfamilySite041FF1FA") as u32, KV), (sv_core::sym!("PrimTexfamilySite041FF2DA") as u32, KV), (sv_core::sym!("PrimTexfamilySite041FF42D") as u32, RL), (sv_core::sym!("PrimTexfamilySite041FF532") as u32, KV), (sv_core::sym!("PrimTexfamilySite041FF5EB") as u32, RL),
        (sv_core::sym!("PrimTexfamilySite041FF72E") as u32, KV), (sv_core::sym!("PrimTexfamilySite041FF808") as u32, R0), (sv_core::sym!("PrimTexfamilySite041FF870") as u32, V0), (sv_core::sym!("PrimTexfamilySite041FF919") as u32, RD), (sv_core::sym!("PrimTexfamilySite041FF930") as u32, RD),
        (sv_core::sym!("PrimTexfamilySite041FFDE0") as u32, UR), (sv_core::sym!("PrimTexfamilySite041FFFD0") as u32, UR),
    ]);

    /// Root descriptions (return, key, dimension byte, format, layers/depth, flags pushed).
    /// Extents are runtime (config `+0x140/+0x1F8/+0x1FC`, optional `[0B3D2150]` callback); 64x64
    /// stands in. Mips 1, samples 0, tile 0xFF, f11/f13 0 at every site.
    static ROOTS: std::sync::LazyLock<Vec<(u32, u32, u8, u8, u16, u16)>> =
    std::sync::LazyLock::new(|| vec![
        (sv_core::sym!("PrimTexfamilySite041FD336") as u32, 0x0046_0046, 1, 0x3e, 1, 0x88), (sv_core::sym!("PrimTexfamilySite041FD419") as u32, 0x0096_003e, 1, 0x10, 1, 0x88),
        (sv_core::sym!("PrimTexfamilySite041FD4F8") as u32, 0x0096_0046, 1, 0x2a, 1, 0x88), (sv_core::sym!("PrimTexfamilySite041FD703") as u32, 0x0046_0046, 1, 0x2a, 1, 0x88),
        (sv_core::sym!("PrimTexfamilySite041FD7D8") as u32, 0x0046_0046, 1, 0x39, 1, 0x88), (sv_core::sym!("PrimTexfamilySite041FD8AD") as u32, 0x0046_0046, 1, 0x39, 1, 0x88),
        (sv_core::sym!("PrimTexfamilySite041FD982") as u32, 0x0050_0046, 3, 0x2a, 13, 0x88), (sv_core::sym!("PrimTexfamilySite041FDFA1") as u32, 0x0055_003e, 1, 0x2a, 1, 0x88),
        (sv_core::sym!("PrimTexfamilySite041FE080") as u32, 0x0046_0046, 1, 0x3e, 1, 0x88), (sv_core::sym!("PrimTexfamilySite041FE15F") as u32, 0x004e_004e, 1, 0x3d, 1, 0x88),
        (sv_core::sym!("PrimTexfamilySite041FE248") as u32, 0x0055_0046, 1, 0x2a, 1, 0x88), (sv_core::sym!("PrimTexfamilySite041FE331") as u32, 0x0055_0046, 1, 0x3e, 1, 0x88),
        (sv_core::sym!("PrimTexfamilySite041FE41A") as u32, 0x0055_004e, 1, 0x3d, 1, 0x88), (sv_core::sym!("PrimTexfamilySite041FEA4F") as u32, 0, 1, 0x3e, 1, 0x88),
        (sv_core::sym!("PrimTexfamilySite041FEB19") as u32, 0x0050_004f, 1, 0x3e, 1, 0x88), (sv_core::sym!("PrimTexfamilySite041FEBE0") as u32, 0, 1, 0x3e, 1, 0x88),
        (sv_core::sym!("PrimTexfamilySite041FECAA") as u32, 0x0050_004f, 1, 0x3e, 1, 0x88), (sv_core::sym!("PrimTexfamilySite041FED74") as u32, 0x0050_004f, 1, 0x39, 1, 0x88),
        (sv_core::sym!("PrimTexfamilySite041FEE43") as u32, 0x0050_004f, 1, 0x2a, 1, 0x188), (sv_core::sym!("PrimTexfamilySite041FEF12") as u32, 0x0050_004f, 1, 0x3e, 1, 0x188),
        (sv_core::sym!("PrimTexfamilySite041FF808") as u32, 0, 1, 0x3e, 1, 0x188),
    ]);

    /// Root factory returns owned by the row-180 scaled-target arm (the UR rows' roots).
    static SCALED_ROOT_RETURNS: std::sync::LazyLock<[u32; 2]> =
    std::sync::LazyLock::new(|| [(sv_core::sym!("Row180ScaledTargetsAnchorsSite20") as u32), (sv_core::sym!("Row180ScaledTargetsAnchorsSite23") as u32)]);

    #[test]
    fn rows_are_admitted_except_the_scaled_target_views() {
        assert_eq!(ROWS.len(), 57); // w2-00: 67 package rows = 57 here + 9 raw views (keyedtarget census) + 0420003F (postdrain)
        let mut seen = std::collections::HashSet::new();
        for &(ret, arm) in ROWS.iter() {
            assert!(seen.insert(ret), "{ret:08X} twice");
            assert!(arm <= UR);
            assert!(return_admitted(0, ret as usize + PE), "{ret:08X} not admitted");
        }
        for ret in SCALED_ROOT_RETURNS.iter().copied() {
            assert!(!return_admitted(0, ret as usize + PE), "{ret:08X} must stay with the scaled-target arm");
        }
        let roots: Vec<u32> = ROWS.iter().filter(|r| matches!(r.1, RK | R0)).map(|r| r.0).collect();
        assert_eq!(roots, ROOTS.iter().map(|r| r.0).collect::<Vec<_>>());
        let count = |a: u8| ROWS.iter().filter(|r| r.1 == a).count();
        assert_eq!((count(RK), count(R0), count(V0), count(VK), count(SK), count(KV)), (18, 3, 3, 20, 1, 6));
        assert_eq!((count(RL), count(RD), count(UR)), (2, 2, 2));
    }

    #[test]
    fn key0_roots_and_their_views_lower() {
        for &(ret, key, kind, fmt, cnt, flags) in ROOTS.iter().filter(|r| r.1 == 0) {
            let d = Desc { w: 64, h: 64, cnt, kind, fmt, tile: 0xff, samples: 0, mips: 1, f11: 0, f13: 0 };
            assert!(desc_valid(&d) && !is_depth_class(&d) && !in_gate_set(fmt), "{ret:08X}");
            assert!(engine_format_to_vk_mapped(fmt, 0).is_some(), "{ret:08X} format {fmt:#x}");
            assert!(flags & 0x60 == 0 && flags & 8 != 0 && key == 0, "{ret:08X}: no clear colour read, inline view");
            assert!(vk_view_type(view_type_kind(&d, 0).0).is_some(), "{ret:08X}");
        }
    }

    #[test]
    fn keyed_roots_pass_the_keyedtarget_recipe() {
        for &(ret, key, kind, fmt, cnt, flags) in ROOTS.iter().filter(|r| r.1 != 0) {
            let mut desc = [0u8; 14];
            desc[0..2].copy_from_slice(&64u16.to_le_bytes());
            desc[2..4].copy_from_slice(&64u16.to_le_bytes());
            desc[4..6].copy_from_slice(&cnt.to_le_bytes());
            desc[6] = kind;
            desc[7] = fmt;
            desc[8] = 0xff;
            desc[10] = 1;
            let mut backing = [0u8; 0x48];
            backing[0x38..0x46].copy_from_slice(&desc);
            // Stock keyed arm: usage = flags | 0x20 (colour attachment) on a colour root.
            let recipe = crate::startup_prim_keyedtarget::TextureRecipe::from_backing(desc, backing, flags | 0x20)
                .unwrap_or_else(|e| panic!("{ret:08X}: {e:#}"));
            assert_eq!((recipe.dimension, recipe.engine_format), (kind, fmt));
            let (first, last) = (key & 0xffff, key >> 16);
            assert!(first != 0 && first <= last, "{ret:08X} pass interval");
            let m = sv_vkcore::vk_formats::engine_format_to_vk(fmt, 0).unwrap_or_else(|| panic!("{ret:08X} {fmt:#x}"));
            let i = vk::ComponentSwizzle::IDENTITY;
            assert_eq!([m.swizzle.r, m.swizzle.g, m.swizzle.b, m.swizzle.a], [i; 4], "{ret:08X}");
        }
    }
}

// ---------------------------------------------------------------- w2-07 census pin (r62 wave 2)
/// Package w2-07 (row-180 root `064D2A90 > 06325480 DeclareRetailSrDenoisingEffects > 063263F0`, the
/// C08 SR/denoising resource builder): all 21 texture-view calls of `063263F0` into `01BC9780` /
/// `01BCA490` already reach caller-agnostic owners. No admission or arm changes; this table pins the
/// static census (private IDA 9.3 copy of retail.i64, ELF VAs) so a later deny-list entry fails a test.
/// `063263F0` runs only if `byte [0B3F3DD4] == 1` (`063263F0` head); the staged PE keeps the stock
/// `mov word [0B3F3DD4], 0x0101` at `063254DF` (`attach_ps5_sr_enable` is not composed), so it is live.
/// Every view takes `RDI = [wrapper+8]` (the backing) of the producer listed. Producers:
/// RZ `01BC6540` key 0 (`xor edi,edi`) -> `root_record` (native backing) -> view V0 = `texture_view_of_native`;
/// RK `01BC6540` key != 0 (constant pass keys stored at `06326C67..06326D7C`, `8B006F` / `4C004B`
///    immediates) -> stock transient arm + keyedtarget `root_publish_bridge` (`01BC6691`, return-gated) ->
///    view VK = stock record queued in `0E3D1F10` (pool pop `01BC9AD2` only for tag-2 `+0x10 == 1`,
///    never written by the native row-252 placement) -> row-252 drain / textureview late arm;
/// KT `0386A690` key != 0 -> keyedtarget transient texture (see the w2-07 block there) -> VK;
/// CB `01BC7E10` (tag 0, flags 0xA8, clear = zeroed 16 bytes, existing = prior aux `+8`) -> `create_backing`,
///    then `01BC71C0` -> `target_view` (colour, 2D), then V0 (`01BC9780`) and S0 (`01BCA490` ->
///    `sampled_view`) on `[aux+8]`. The `01BCA490` request sets `+0x1B = 1`; neither `01BCA490`,
///    `01BCABF0` nor `01BCADB0` has a `+1Bh` operand, so it does not select another descriptor kind.
#[cfg(test)]
mod w2_07_census {
    use super::*;

    const RZ: u8 = 0;
    const RK: u8 = 1;
    const KT: u8 = 2;
    const CB: u8 = 3;

    /// (site, view return, sink, producer kind, producer return word, [01BC7E10 return for CB]).
    static ROWS: std::sync::LazyLock<Vec<(u32, u32, u32, u8, u32, u32)>> =
    std::sync::LazyLock::new(|| vec![
        (sv_core::sym!("PrimTexfamilySite06326F0A") as u32, (sv_core::sym!("PrimTexfamilySite06326F0F") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), KT, (sv_core::sym!("PrimTexfamilySite06326E9A") as u32), 0),
        (sv_core::sym!("PrimTexfamilySite0632709F") as u32, (sv_core::sym!("PrimTexfamilySite063270A4") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), RK, (sv_core::sym!("PrimTexfamilySite0632702D") as u32), 0),
        (sv_core::sym!("PrimTexfamilySite063271BC") as u32, (sv_core::sym!("PrimTexfamilySite063271C1") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), RK, (sv_core::sym!("PrimTexfamilySite0632714A") as u32), 0),
        (sv_core::sym!("PrimTexfamilySite063272C2") as u32, (sv_core::sym!("PrimTexfamilySite063272C7") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), RK, (sv_core::sym!("PrimTexfamilySite06327252") as u32), 0),
        (sv_core::sym!("PrimTexfamilySite063273E0") as u32, (sv_core::sym!("PrimTexfamilySite063273E5") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), KT, (sv_core::sym!("PrimTexfamilySite06327370") as u32), 0),
        (sv_core::sym!("PrimTexfamilySite0632750F") as u32, (sv_core::sym!("PrimTexfamilySite06327514") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), RK, (sv_core::sym!("PrimTexfamilySite0632749F") as u32), 0),
        (sv_core::sym!("PrimTexfamilySite0632768F") as u32, (sv_core::sym!("PrimTexfamilySite06327694") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), RK, (sv_core::sym!("PrimTexfamilySite06327623") as u32), 0),
        (sv_core::sym!("Row180C08ReadersCallsSite2") as u32, (sv_core::sym!("PrimTexfamilySite06328061") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), RZ, (sv_core::sym!("PrimTexfamilySite06327FF1") as u32), 0),
        (sv_core::sym!("Row180C08ReadersCallsSite4") as u32, (sv_core::sym!("PrimTexfamilySite06328136") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), RZ, (sv_core::sym!("PrimTexfamilySite063280C6") as u32), 0),
        (sv_core::sym!("PrimTexfamilySite06328282") as u32, (sv_core::sym!("PrimTexfamilySite06328287") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), RK, (sv_core::sym!("PrimTexfamilySite06328210") as u32), 0),
        (sv_core::sym!("Row180C08ReadersCallsSite8") as u32, (sv_core::sym!("PrimTexfamilySite06328421") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), CB, (sv_core::sym!("PrimTexfamilySite06328394") as u32), (sv_core::sym!("PrimTexfamilySite06328356") as u32)),
        (sv_core::sym!("Row180C08ReadersCallsSite9") as u32, (sv_core::sym!("PrimTexfamilySite0632849D") as u32), (sv_core::sym!("PrimTexfamilyEntriesSite3") as u32), CB, (sv_core::sym!("PrimTexfamilySite06328394") as u32), (sv_core::sym!("PrimTexfamilySite06328356") as u32)),
        (sv_core::sym!("PrimTexfamilySite06328594") as u32, (sv_core::sym!("PrimTexfamilySite06328599") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), RZ, (sv_core::sym!("PrimTexfamilySite06328523") as u32), 0),
        (sv_core::sym!("PrimTexfamilySite0632870C") as u32, (sv_core::sym!("PrimTexfamilySite06328711") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), CB, (sv_core::sym!("PrimTexfamilySite0632868A") as u32), (sv_core::sym!("PrimTexfamilySite0632864C") as u32)),
        (sv_core::sym!("PrimTexfamilySite063287A9") as u32, (sv_core::sym!("PrimTexfamilySite063287AE") as u32), (sv_core::sym!("PrimTexfamilyEntriesSite3") as u32), CB, (sv_core::sym!("PrimTexfamilySite0632868A") as u32), (sv_core::sym!("PrimTexfamilySite0632864C") as u32)),
        (sv_core::sym!("PrimTexfamilySite063288A1") as u32, (sv_core::sym!("PrimTexfamilySite063288A6") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), RZ, (sv_core::sym!("PrimTexfamilySite0632882F") as u32), 0),
        (sv_core::sym!("PrimTexfamilySite063289C3") as u32, (sv_core::sym!("PrimTexfamilySite063289C8") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), RK, (sv_core::sym!("PrimTexfamilySite06328952") as u32), 0),
        (sv_core::sym!("PrimTexfamilySite06328F37") as u32, (sv_core::sym!("PrimTexfamilySite06328F3C") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), RK, (sv_core::sym!("PrimTexfamilySite06328ECF") as u32), 0),
        (sv_core::sym!("PrimTexfamilySite06329091") as u32, (sv_core::sym!("PrimTexfamilySite06329096") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), RK, (sv_core::sym!("PrimTexfamilySite0632901B") as u32), 0),
        (sv_core::sym!("PrimTexfamilySite06329165") as u32, (sv_core::sym!("PrimTexfamilySite0632916A") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), RZ, (sv_core::sym!("PrimTexfamilySite063290F9") as u32), 0),
        (sv_core::sym!("PrimTexfamilySite06329239") as u32, (sv_core::sym!("PrimTexfamilySite0632923E") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), RZ, (sv_core::sym!("PrimTexfamilySite063291CD") as u32), 0),
    ]);

    /// Key-0 / CB descriptions (producer return, fmt): `{w, h, 1, kind 1, fmt, tile FF, samples 0,
    /// mips 1, f11 0, f13 0}` from the dword stores `0xFFkk01` at `[rbx+0B6h]` before each call.
    /// Extents are runtime (scaled render size); 64x64 stands in.
    static KEY0_ROOTS: std::sync::LazyLock<Vec<(u32, u8)>> =
    std::sync::LazyLock::new(|| vec![
        (sv_core::sym!("PrimTexfamilySite06327FF1") as u32, 0x57), (sv_core::sym!("PrimTexfamilySite063280C6") as u32, 0x57), (sv_core::sym!("PrimTexfamilySite06328356") as u32, 0x2A), (sv_core::sym!("PrimTexfamilySite06328523") as u32, 0x2A),
        (sv_core::sym!("PrimTexfamilySite0632864C") as u32, 0x2A), (sv_core::sym!("PrimTexfamilySite0632882F") as u32, 0x2A), (sv_core::sym!("PrimTexfamilySite063290F9") as u32, 0x39), (sv_core::sym!("PrimTexfamilySite063291CD") as u32, 0x39),
    ]);

    #[test]
    fn w2_07_producers_and_return_gated_views_are_admitted() {
        let image = 0x7_0000_0000usize;
        let at = |ret: u32| image + PE + ret as usize;
        let mut seen = std::collections::BTreeSet::new();
        for &(site, ret, sink, kind, producer, backing) in ROWS.iter() {
            assert!(seen.insert(site) && ret == site + 5, "{site:08X}");
            match kind {
                // root_record (key 0) and root_publish_bridge (key != 0) both use return_admitted.
                RZ | RK => assert!(return_admitted(image, at(producer)), "{producer:08X}"),
                // 01BC7E10 (backing) and 01BC71C0 (aux colour view) are return-gated.
                CB => assert!(return_admitted(image, at(producer)) && return_admitted(image, at(backing))),
                KT => {} // keyedtarget TEXTURE_RETURNS / next2 extra (pinned in keyedtarget's w2-07 block)
                _ => unreachable!(),
            }
            if sink == (sv_core::sym!("PrimTexfamilyEntriesSite3") as u32) {
                assert_eq!(kind, CB);
                assert!(return_admitted(image, at(ret)), "{ret:08X}");
            }
        }
        assert_eq!(ROWS.len(), 21);
        // w2-07 handoff: 9 views over keyed 01BC6540 roots, 2 over 0386A690 keyed textures.
        assert_eq!(ROWS.iter().filter(|r| r.3 == RK).count(), 9);
        assert_eq!(ROWS.iter().filter(|r| r.3 == KT).count(), 2);
    }

    #[test]
    fn w2_07_key0_backings_and_their_views_lower() {
        for &(ret, fmt) in KEY0_ROOTS.iter() {
            let d = Desc { w: 64, h: 64, cnt: 1, kind: 1, fmt, tile: 0xff, samples: 0, mips: 1, f11: 0, f13: 0 };
            assert!(desc_valid(&d) && !is_depth_class(&d) && !in_gate_set(fmt), "{ret:08X}");
            assert!(engine_format_to_vk_mapped(fmt, 0).is_some(), "{ret:08X} format {fmt:#x}");
            // Request seeds {2, 0, 15, 0} / word_9D1B6DA: type 0 -> inferred 2D.
            assert_eq!(vk_view_type(view_type_kind(&d, 0).0), Some(vk::ImageViewType::TYPE_2D), "{ret:08X}");
        }
    }
}
// ---------------------------------------------------------------- end w2-07

/// Legacy descriptor pools popped by stock `01BCADB0` (CPU tables created by the native
/// device stage as stock 0851A3B4..0851A4DB does, r145; no native owner reads them). The
/// texture path (`req+0x19 != 1`) traps at `01BCB387` when the free index `[0E3BEC50]` equals
/// `[0E3BEC44]` (pool exhausted); the buffer path (`req+0x19 == 1`) traps at `01BCB390` when
/// `[0E3BECA0]` equals `[0E3BEC94]` (01BCAE33..01BCAE48, 01BCB234..01BCB240).
static TEXTURE_POOL_FREE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("g_texAliasPoolFreeListHead"));
static TEXTURE_POOL_END: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PrimTexfamilyTexturePoolEnd"));
static BUFFER_POOL_FREE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("g_LegacyBufferDescriptorPoolFreeIndex"));
static BUFFER_POOL_END: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PrimTexfamilyBufferPoolEnd"));
/// Return word of `03006321`'s `call 01BCADB0`: the one publication the native view serves.
static NORMALIZED_INLINE_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PublishNormalizedInlineTextureView"));

/// Return words of the two `call 01BCADB0` sites in the stock deferred-view drain of `0852FE10`
/// (`0853028F` list `0E3D1F08` edx=0, `08530898` list `0E3D1F10` edx=1). Row 252 replaces that
/// whole slot body (`0852FEF2` .. `08530BC3`) when its native placement is published, so these
/// callers run only when the placement hook returned status 3 (the stock planner-NULL class
/// `0852FEFC`) and a discovery boot continued past it: no native image exists for the queued
/// backings and none may be fabricated here.
static TRANSIENT_SLOT_COUNT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailTransientRendererSlotCount"));
static DRAIN_F08_VIEW_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailTransientDrainF08ViewReturn"));
static DRAIN_F10_VIEW_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailTransientDrainF10ViewReturn"));

/// `(list ELF VA symbol)` of a drain caller: the deferred list whose node the call realizes.
fn drain_view_list(ret_elf: usize) -> Option<usize> {
    if ret_elf == (*DRAIN_F08_VIEW_RETURN) {
        Some(sv_core::sym!("MenuWitnessR56MenuN5Operand0E3D1F08"))
    } else if ret_elf == (*DRAIN_F10_VIEW_RETURN) {
        Some(sv_core::sym!("MenuWitnessR56MenuN5Operand0E3D1F10"))
    } else {
        None
    }
}

/// Read-only: the queued deferred-view node of `backing` in list `list_elf` as `(slot, node,
/// record)`. Slot headers are 0x50 bytes (`0852FE73`), the node list sentinel sits at `+0x28`,
/// nodes hold `next` at `+8` and the view record at `+0x10`, whose `+8` is its backing.
unsafe fn queued_view_node(image: usize, list_elf: usize, backing: usize) -> Option<(usize, usize, usize)> {
    unsafe {
        let base: usize = rd(g(image, list_elf));
        let slots: u64 = rd(g(image, (*TRANSIENT_SLOT_COUNT)));
        walk_queue(base, slots, backing)
    }
}

/// Pure walk of [`queued_view_node`] over the slot array at `base`.
unsafe fn walk_queue(base: usize, slots: u64, backing: usize) -> Option<(usize, usize, usize)> {
    unsafe {
        if base == 0 || base & 7 != 0 || slots == 0 || slots > 64 {
            return None;
        }
        for slot in 0..slots as usize {
            let sentinel = base + 0x50 * slot + 0x28;
            let mut node: usize = rd(sentinel + 8);
            let mut guard = 0;
            while node != 0 && node != sentinel && node & 7 == 0 && guard < 0x10000 {
                let record: usize = rd(node + 0x10);
                if record != 0 && record & 7 == 0 && rd::<usize>(record + 8) == backing {
                    return Some((slot, node, record));
                }
                node = rd(node + 8);
                guard += 1;
            }
        }
        None
    }
}

#[cfg(test)]
mod r77_drain_view_tests {
    use super::*;

    #[test]
    fn drain_callers_are_admitted_distinct_and_map_to_their_lists() {
        assert_eq!((*DRAIN_F08_VIEW_RETURN), 0x0853_0294);
        assert_eq!((*DRAIN_F10_VIEW_RETURN), 0x0853_089D);
        let image = 0x400000;
        for ret in [(*DRAIN_F08_VIEW_RETURN), (*DRAIN_F10_VIEW_RETURN)] {
            assert!(return_admitted(image, image + PE + ret), "{ret:08X}");
            assert_ne!(ret, (*NORMALIZED_INLINE_RETURN));
        }
        assert_eq!(drain_view_list((*DRAIN_F08_VIEW_RETURN)), Some(sv_core::sym!("MenuWitnessR56MenuN5Operand0E3D1F08")));
        assert_eq!(drain_view_list((*DRAIN_F10_VIEW_RETURN)), Some(sv_core::sym!("MenuWitnessR56MenuN5Operand0E3D1F10")));
        assert_eq!(drain_view_list((*NORMALIZED_INLINE_RETURN)), None);
    }

    #[test]
    fn queue_walk_finds_the_record_by_backing_across_slots() {
        // Two 0x50-byte slot headers; slot 1 holds two nodes, the second one is the target.
        let mut slots = vec![0u64; 2 * 10 + 8];
        let base = slots.as_mut_ptr() as usize;
        let mut nodes = vec![[0u64; 8]; 2];
        let mut records = vec![[0u64; 4]; 2];
        let (n0, n1) = (nodes[0].as_mut_ptr() as usize, nodes[1].as_mut_ptr() as usize);
        let (r0, r1) = (records[0].as_mut_ptr() as usize, records[1].as_mut_ptr() as usize);
        let sentinel0 = base + 0x28;
        let sentinel1 = base + 0x50 + 0x28;
        unsafe {
            wr::<usize>(sentinel0 + 8, sentinel0); // slot 0 empty
            wr::<usize>(sentinel1 + 8, n0);
            wr::<usize>(n0 + 8, n1);
            wr::<usize>(n0 + 0x10, r0);
            wr::<usize>(r0 + 8, 0x1000);
            wr::<usize>(n1 + 8, sentinel1);
            wr::<usize>(n1 + 0x10, r1);
            wr::<usize>(r1 + 8, 0x2000);
            assert_eq!(walk_queue(base, 2, 0x2000), Some((1, n1, r1)));
            assert_eq!(walk_queue(base, 2, 0x1000), Some((1, n0, r0)));
            assert_eq!(walk_queue(base, 2, 0x3000), None);
            assert_eq!(walk_queue(0, 2, 0x2000), None);
            assert_eq!(walk_queue(base, 65, 0x2000), None);
        }
    }
}

/// Stock-drain caller of `01BCADB0` with no native placement (see [`DRAIN_F08_VIEW_RETURN`]).
/// Before r145 the stock body would have popped the never-created `0E3BEC30` pool (INT 41 at
/// `01BCB387`) and this path returned NULL instead. r145: the native device stage creates the
/// pool as stock does, so that prediction no longer holds; the case is described once and the
/// stock body runs (its descriptor is a CPU store into the pool that no native owner reads).
unsafe fn drain_view_without_placement(image: usize, frame: *mut u64, ret_elf: usize, list_elf: usize) -> u32 {
    unsafe {
        let backing = arg(frame, F_RDI) as usize;
        let request = arg(frame, F_RSI) as usize;
        let queued = queued_view_node(image, list_elf, backing);
        let (kind, stride, count): (u16, u16, u32) = (rd(backing + 16), rd::<u16>(backing + 12) & 0xFFF, rd(backing + 8));
        let detail = format!(
            "row-252 drain view with no native placement (placement hook status 3 then discovery skip of INT41 0852FEFC): \
             backing={backing:#x} kind={kind:#06x} stride={stride} count={count} deferred={} tag2={} native={} \
             queued(slot,node,record)={queued:x?} mode={} req_ty={} req_b24={}",
            is_deferred(backing), tag2_entry(backing).is_some(), resolve_backing(image, backing).is_some(),
            arg(frame, F_RDX) as u32, rd::<u8>(request + 0x19), rd::<u8>(request + 0x18));
        sv_core::startup_guard_log::observe_once("texfamily row-252 drain view without native placement", ret_elf as u64, || {
            format!("ret={ret_elf:08X} {detail}; stock 01BCADB0 runs")
        });
        STOCK
    }
}

/// Arguments the native half cannot serve (cut rework rule 4): the stock primitive runs unchanged
/// and the case is described once per (which, check, shape key). Since `224086e` the legacy
/// descriptor pools exist natively, so the stock pool pop and descriptor words are plain CPU code.
/// `ret_elf` is the caller's return word, for the log only.
fn decline(which: u32, ret_elf: usize, check: &'static str, key: u64, detail: impl FnOnce() -> String) -> u32 {
    sv_core::startup_guard_log::observe_once("texfamily arguments not served natively, stock runs",
        (u64::from(which) << 56) ^ (fxhash(check) << 24) ^ key,
        || format!("which={which} caller ELF {ret_elf:08X}: {check} ({})", detail()));
    STOCK
}

/// Small stable hash for observe keys (not security relevant).
fn fxhash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)) & 0xFFFF_FFFF
}

/// Shape key of a backing description for [`decline`]: one line per distinct
/// (kind, format, mips, flags) shape rather than per caller.
unsafe fn shape_key(a: &BackingArgs) -> u64 {
    let d = unsafe { read_desc(a.desc) };
    u64::from(d.kind) | u64::from(d.fmt) << 4 | u64::from(d.mips) << 12 | u64::from(a.flags as u16) << 20
        | u64::from(a.existing != 0) << 37 | u64::from(a.cfg != 0) << 38
}

/// A `01BC7E10` / `01BCBCD0` / `01BC6540` call whose arguments the native half does not serve:
/// stock runs. If `existing` is a backing of this owner, its native generation is retired first
/// (same path as the engine's own free), so the registry never answers for a shell that stock
/// re-describes; `01BCBAB0` (`release_guard`) then skips the pool release of its retired token.
unsafe fn backing_stock(image: usize, which: u32, ret_elf: usize, a: &BackingArgs, check: &'static str) -> u32 {
    let existing_native = a.existing != 0 && resolve_backing(image, a.existing).is_some();
    let status = decline(which, ret_elf, check, unsafe { shape_key(a) }, || unsafe {
        let d = read_desc(a.desc);
        format!("desc w={} h={} cnt={} kind={} fmt={:#x} tile={:#x} samples={} mips={} f11={:#x} f13={:#x} \
                 flags={:#x} a3={} init={} tag={:#x} cfg={:#x} existing={:#x} existing_native={existing_native}",
            d.w, d.h, d.cnt, d.kind, d.fmt, d.tile, d.samples, d.mips, d.f11, d.f13,
            a.flags, a.a3, a.init_a5, a.tag, a.cfg, a.existing)
    });
    if existing_native {
        retire_backing(image, a.existing);
    }
    status
}

unsafe fn texture_backing_stock(image: usize, ret_elf: usize, a: &BackingArgs, check: &'static str) -> u32 {
    unsafe { backing_stock(image, WHICH_TEXTURE_BACKING, ret_elf, a, check) }
}

/// Vulkan exhaustion while creating a backing (the only failure result the native half keeps):
/// the primitive's own stock failure result. Stock `01BCC11E` frees the shell (fresh or the
/// existing one being re-described, `003A4CA0`) and returns NULL. A fresh native shell is not
/// allocated before the image, so only an existing native shell is retired and freed here.
fn vulkan_exhausted(e: &anyhow::Error) -> bool {
    matches!(e.downcast_ref::<vk::Result>().copied(),
        Some(vk::Result::ERROR_OUT_OF_HOST_MEMORY | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
            | vk::Result::ERROR_TOO_MANY_OBJECTS | vk::Result::ERROR_FRAGMENTED_POOL))
}

unsafe fn backing_failure_null(image: usize, a: &BackingArgs) -> usize {
    if a.existing != 0 && resolve_backing(image, a.existing).is_some() {
        retire_backing(image, a.existing);
        let free: unsafe extern "sysv64" fn(usize) =
            unsafe { std::mem::transmute(g(image, sv_core::sym!("DeferredGraphRecordsDeferredGraphRecordsAnchor6"))) };
        unsafe { free(a.existing) };
    }
    0
}

/// Witness name for why `build_backing` declined a lowered seed/empty image (mirrors the
/// `prepare_backing` / `rebuild_backing` gates, reads only).
unsafe fn backing_decline_reason(image: usize, a: &BackingArgs) -> &'static str {
    unsafe {
        if a.existing != 0 {
            if resolve_backing(image, a.existing).is_none() {
                return "existing-backing-not-native";
            }
            let inline: usize = rd(a.existing + 40);
            if inline != 0 && inline != a.existing + 96 {
                return "existing-inline-view-not-native";
            }
            if a.flags & 8 != 0 && inline == 0 {
                return "existing-backing-missing-inline-view";
            }
        }
        let d = read_desc(a.desc);
        if a.cfg != 0 && !a.storage_borrowed && !(rd::<u64>(a.cfg) == 0 && rd::<u64>(a.cfg + 16) == 0) {
            return "cfg-borrowed-storage-without-producer-contract";
        }
        if a.flags & 0x60 != 0 && a.clear == 0 {
            return "clear-colour-pointer-null";
        }
        let table_entry: u32 = rd(g(image, (*FORMAT_BITS)) + 4 * (d.fmt as usize).wrapping_sub(1));
        if d.fmt == 0 || bytes_per_element(d.fmt, table_entry) == 0 || linear_elements(&d).is_none() {
            return "format-table-or-size";
        }
        if d.samples != 0 || d.kind > 3 || d.mips == 0 {
            return "image-shape-not-lowered";
        }
        if !is_depth_class(&d) && engine_format_to_vk_mapped(d.fmt, 0).is_none() && scaleform_target_format(d.fmt).is_none() {
            return "engine-format-not-in-vk-table";
        }
        if is_depth_class(&d) && depth_vk(d.fmt).is_none() {
            return "depth-format-not-lowered";
        }
        "vk-format-features-or-allocation-or-inline-view"
    }
}


// ---------------------------------------------------------------- depth usage (r78 -> r205)
//
// The regular callback's zero-key factories (05307B86 colour, 05307ECE depth) call
// `CreateKeyedRenderTargetAndView` 0386A690. Its colour arm (flags | 0x28) calls
// 01BC7E10 (return 0386A788) + 01BC71C0 (0386A7B9); its depth arm (flags 0x48,
// `a7 & 0x40`, 0386A740) calls 01BC7E10 (return 0386A863) with the caller's flags
// unchanged in R9 + BuildDepthTargetView 01BCA250 (0386A89A). The depth description
// is engine format 0x14 with option word 1 and no render-target gate bit (+0x0D = 0),
// so the desc alone does not classify it as a depth plane; the 0x40 usage bit does
// (stock probe stock-r7: the view record is the depth class 0A398D78 over backing
// 0A398C50, 3840x2160). r205: that classification is an argument rule of the colour
// target backing primitive (usage 0x40 + a depth-table format), not a return word.
thread_local! {
    static DEPTH_USAGE_LANE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

struct DepthUsageLane;
impl DepthUsageLane {
    fn enter() -> Self {
        DEPTH_USAGE_LANE.with(|c| c.set(true));
        DepthUsageLane
    }
}
impl Drop for DepthUsageLane {
    fn drop(&mut self) {
        DEPTH_USAGE_LANE.with(|c| c.set(false));
    }
}

fn depth_usage_lane(d: &Desc) -> bool {
    DEPTH_USAGE_LANE.with(|c| c.get()) && depth_vk(d.fmt).is_some()
}

/// Usage bit 0x40 of a `01BC7E10` / `01BC6540` target backing: the keyed-target depth arm's
/// selector (0386A740), passed through unchanged to the backing constructor.
const USAGE_DEPTH_TARGET: u32 = 0x40;

#[cfg(test)]
mod r78_regular_depth_lane {
    use super::*;

    #[test]
    fn cube_capable_2d_needs_square_six_layers_single_sample() {
        assert!(cube_capable_2d(1, 0, 256, 256, 6));
        assert!(cube_capable_2d(1, 0, 256, 256, 12));
        assert!(cube_capable_2d(2, 0, 64, 64, 6));
        assert!(!cube_capable_2d(1, 0, 256, 128, 6));
        assert!(!cube_capable_2d(1, 0, 256, 256, 5));
        assert!(!cube_capable_2d(1, 1, 256, 256, 6));
        assert!(!cube_capable_2d(3, 0, 256, 256, 6));
    }

    #[test]
    fn depth_usage_classifies_only_depth_formats_inside_the_lane() {
        // 05307E9E: w,h, cnt 1, kind 1, fmt 0x14, tile 0xFF, samples 0, mips 1, +0B = 1, +0D = 0.
        let depth = Desc { w: 1920, h: 1080, cnt: 1, kind: 1, fmt: 0x14, tile: 0xff, samples: 0, mips: 1, f11: 1, f13: 0 };
        let color = Desc { fmt: 0x1c, f11: 0, ..depth };
        assert!(!is_depth_class(&depth), "the regular depth desc has no render-target gate bit");
        assert!(!depth_usage_lane(&depth));
        {
            let _lane = DepthUsageLane::enter();
            assert!(depth_usage_lane(&depth));
            assert!(!depth_usage_lane(&color));
        }
        assert!(!depth_usage_lane(&depth), "lane ends with the backing call");
        assert_eq!(USAGE_DEPTH_TARGET, 0x40);
        // Every depth class maps through the shared table only.
        assert_eq!(depth_vk(0x28), Some(vk::Format::D32_SFLOAT));
        assert_eq!(depth_vk(0x37), Some(vk::Format::D16_UNORM));
        assert_eq!(depth_vk(0x76), Some(vk::Format::D16_UNORM_S8_UINT));
        assert!(has_stencil(vk::Format::D16_UNORM_S8_UINT) && !has_stencil(vk::Format::D32_SFLOAT));
        // The lane's image format is the engine depth class (D32 + S8) of the shared table.
        assert_eq!(sv_vkcore::vk_formats::engine_depth_attachment_to_vk(0x14).map(|m| m.format), Some(vk::Format::D32_SFLOAT_S8_UINT));
    }

    #[test]
    fn stencil_sample_requires_one_valid_2d_subresource() -> Result<()> {
        let r = ViewRange {
            view_type: vk::ImageViewType::TYPE_2D,
            first_mip: 1,
            mips: 1,
            first_layer: 2,
            layers: 1,
        };
        let range = stencil_range(r, 2, 3)?;
        assert_eq!(range.aspect_mask, vk::ImageAspectFlags::STENCIL);
        assert_eq!((range.base_mip_level, range.level_count), (1, 1));
        assert_eq!((range.base_array_layer, range.layer_count), (2, 1));
        for invalid in [
            ViewRange { view_type: vk::ImageViewType::TYPE_2D_ARRAY, ..r },
            ViewRange { first_mip: u32::MAX, ..r },
            ViewRange { first_layer: 3, ..r },
            ViewRange { mips: 0, ..r },
            ViewRange { layers: 0, ..r },
            ViewRange { mips: 2, ..r },
            ViewRange { layers: 2, ..r },
        ] {
            assert!(stencil_range(invalid, 3, 3).is_err(), "{invalid:?}");
        }
        Ok(())
    }

    #[test]
    fn stencil_siblings_are_owned_once_per_image_mip_and_layer() -> Result<()> {
        use ash::vk::Handle;
        let cache = StencilSamples::default();
        let depth = vk::ImageView::from_raw(1);
        let owned = Mutex::new(vec![depth]);
        let r = ViewRange {
            view_type: vk::ImageViewType::TYPE_2D,
            first_mip: 0,
            mips: 1,
            first_layer: 0,
            layers: 1,
        };
        let first = stencil_range(r, 2, 2)?;
        assert!(cache.get_or_create(first, &owned, || bail!("view allocation failed")).is_err());
        assert_eq!(*owned.lock().unwrap(), vec![depth]);
        for (mip, layer, id) in [(0, 0, 2), (1, 0, 3), (0, 1, 4)] {
            let range = stencil_range(ViewRange { first_mip: mip, first_layer: layer, ..r }, 2, 2)?;
            let expected = vk::ImageView::from_raw(id);
            assert_eq!(cache.get_or_create(range, &owned, || Ok(expected))?, expected);
            assert_eq!(cache.get_or_create(range, &owned, || panic!("duplicate view"))?, expected);
        }
        assert_eq!(owned.lock().unwrap().len(), 4);
        let next = StencilSamples::default();
        let next_owned = Mutex::new(Vec::new());
        let next_view = vk::ImageView::from_raw(5);
        assert_eq!(next.get_or_create(first, &next_owned, || Ok(next_view))?, next_view);
        assert_eq!(*next_owned.lock().unwrap(), vec![next_view]);
        Ok(())
    }

    #[test]
    fn texfamily_view_aspect_preserves_stencil_only_for_combined_attachments() {
        use ash::vk::ImageAspectFlags as Aspect;
        let combined = vk::Format::D32_SFLOAT_S8_UINT;
        assert_eq!(super::view_aspect(true, super::Role::DepthAttachment, combined), Aspect::DEPTH | Aspect::STENCIL);
        assert_eq!(super::view_aspect(true, super::Role::DepthAttachment, vk::Format::D32_SFLOAT), Aspect::DEPTH);
        assert_eq!(super::view_aspect(true, super::Role::Sampled, combined), Aspect::DEPTH);
        assert_eq!(super::view_aspect(false, super::Role::ColorAttachment, vk::Format::R8G8B8A8_UNORM), Aspect::COLOR);
    }
}

// ---------------------------------------------------------------- r78 Scaleform texture targets
//
// `MaterializeRetailScaleformTextureBacking` (01A1AFD0) builds every Scaleform texture plane. With
// no thread render context it takes its own texture arm `01A1B2F9 call 01BCBCD0` (return
// `01A1B2FE`) for render targets too (stock with a context uses `01A1B271` CreateColorTargetBacking).
// Probed stock creations through this site (InitHAL step 7, 01A18C20 via 02F37B85): engine format
// 0x41 (A8) at the output extent and two 0x57 (BGRA8 lane route) 2048x2048, all flags 0x128
// (inline sampled view + clear colour) with a colour alias at 01A1B334 (01BC71C0). The glyph cache
// (038B4D7B) and wrapped textures (005103A9) reach the same site later. Engine meaning of the two
// lane-routed codes, as the shared table (`sv_vkcore::vk_formats`) defines them:
// * 0x57: logical RGBA over native BGRA order. Its attachment route `engine_bgra_attachment_to_vk`
//   (B8G8R8A8_UNORM, identity) holds the same bytes as the sampled-only R8G8B8A8+BGRA mapping, so
//   sampled reads, CPU plane uploads and colour writes agree on one image.
// * 0x41: one 8-bit alpha channel; sampled as (0,0,0,R). The native image is R8_UNORM. A colour
//   attachment view is identity (spec requires it); the record carries `AlphaToRed`, and the reader
//   choke refuses to bind it as a colour target until a consumer routes alpha to R.
thread_local! {
    static SCALEFORM_TARGET_LANE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

struct ScaleformLane;
impl ScaleformLane {
    fn enter() -> Self {
        SCALEFORM_TARGET_LANE.with(|c| c.set(true));
        ScaleformLane
    }
}
impl Drop for ScaleformLane {
    fn drop(&mut self) {
        SCALEFORM_TARGET_LANE.with(|c| c.set(false));
    }
}

/// Native format of a lane-routed engine code, only inside the Scaleform materialize arm.
fn scaleform_target_format(code: u8) -> Option<(sv_vkcore::vk_formats::EngineVkFormat, AttachmentRoute)> {
    if !SCALEFORM_TARGET_LANE.with(|c| c.get()) {
        return None;
    }
    scaleform_lane_format(code)
}

/// Pure mapping (tested): 0x57 -> B8G8R8A8 identity; 0x41 -> R8 + (0,0,0,R), alpha route.
pub fn scaleform_lane_format(code: u8) -> Option<(sv_vkcore::vk_formats::EngineVkFormat, AttachmentRoute)> {
    match code {
        0x57 => sv_vkcore::vk_formats::engine_bgra_attachment_to_vk(0x57).map(|f| (f, AttachmentRoute::Identity)),
        0x41 => sv_vkcore::vk_formats::engine_format_to_vk(0x41, 0).map(|f| (f, AttachmentRoute::AlphaToRed)),
        _ => None,
    }
}

static SCALEFORM_MATERIALIZE_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("ScaleformMaterializeTextureBackingReturn"));

fn run(image: usize, frame: *mut u64, which: u32) -> Result<u32> {
    unsafe {
        // Existing-arm replay precedence only (phase-2 debt); every other call is admitted by
        // its arguments below.
        if replayed_by_existing_arm(image, frame, which) {
            return Ok(STOCK);
        }
        let ret_elf = (arg(frame, return_slot(which)) as usize).wrapping_sub(g(image, 0));
        let rax = |v: usize| *frame.add(F_RAX) = v as u64;
        match which {
            WHICH_ROOT => {
                let a = BackingArgs {
                    tag: arg(frame, F_RSI) as usize,
                    desc: arg(frame, F_RCX) as usize,
                    a3: 1,
                    flags: (arg(frame, F_STACK) as u32) | 0x88,
                    init_a5: 0,
                    plus76: 2,
                    clear: arg(frame, F_R8) as usize,
                    cfg: arg(frame, F_R9) as usize,
                    ptr32: arg(frame, F_STACK + 1) as usize,
                    existing: arg(frame, F_RDX) as usize,
                    storage_borrowed: false,
                };
                let key = arg(frame, F_RDI) as u32;
                if a.desc == 0 {
                    return Ok(STOCK);
                }
                let _target = TargetArm::enter();
                let _depth = (key == 0 && a.flags & USAGE_DEPTH_TARGET != 0).then(DepthUsageLane::enter);
                match root_record(image, &a, key) {
                    Ok((DONE, rec)) => { rax(rec); Ok(DONE) }
                    // key != 0: the transient arm is engine bookkeeping (row 252 / keyed publication).
                    Ok((STOCK, _)) if key != 0 => Ok(STOCK),
                    Ok((STOCK, _)) => Ok(backing_stock(image, which, ret_elf, &a, backing_decline_reason(image, &a))),
                    Ok((st, _)) => Ok(st), // REJECT: stock's own trap at the same allocation
                    Err(e) if vulkan_exhausted(&e) && a.existing == 0 => {
                        eprintln!("texfamily root caller ELF {ret_elf:08X}: {e:#}");
                        rax(0); // 01BC65DC -> 01BC6ABA: stock asserts (INT 41) then returns NULL
                        Ok(DONE)
                    }
                    Err(e) => {
                        eprintln!("texfamily root caller ELF {ret_elf:08X}: {e:#}");
                        Ok(backing_stock(image, which, ret_elf, &a, "native-image-error"))
                    }
                }
            }
            WHICH_COLOR_BACKING => {
                let _target = TargetArm::enter();
                let mut a = BackingArgs {
                    tag: arg(frame, F_RDI) as usize,
                    desc: arg(frame, F_RSI) as usize,
                    a3: arg(frame, F_RDX) as u8,
                    flags: arg(frame, F_R9) as u32,
                    init_a5: arg(frame, F_STACK) as u8,
                    plus76: arg(frame, F_RCX) as u16,
                    clear: arg(frame, F_STACK + 1) as usize,
                    cfg: arg(frame, F_R8) as usize,
                    ptr32: arg(frame, F_STACK + 2) as usize,
                    existing: arg(frame, F_STACK + 3) as usize,
                    storage_borrowed: false,
                };
                if a.desc == 0 {
                    return Ok(STOCK);
                }
                // Listed override (caller information the arguments do not carry): the C16
                // standalone colour publication cell and its prior wrapper.
                if let Some((cell, fmt)) = standalone_cell(image, frame) {
                    if let Some((status, backing)) = standalone_backing(image, cell, fmt, &a, ret_elf) {
                        if status == DONE { rax(backing); }
                        return Ok(status);
                    }
                }
                // Listed override: the shadow-cache tier builders alias one engine block across
                // three targets and record the alias set themselves; borrowed storage is only
                // known to be engine-private for this wrapper.
                if ret_elf == (*PLACED_TARGET_RETURN) {
                    a.storage_borrowed = borrowed_storage_cfg(&a);
                }
                // Shared seed rule (r209): 01BC7E10 configures through the same `01BCC4E0`
                // (`01BC8189..01BC818F`, rsi = the R8 cfg) as 01BCBCD0, so a CPU-seeded colour
                // backing is the same argument contract. Borrowed placed storage is not a seed.
                let mut independent_depth = false;
                let pixels = if a.storage_borrowed {
                    None
                } else {
                    match backing_cpu_seed(image, &a, ret_elf, Some(a.flags)) {
                        Seed::Empty => None,
                        Seed::IndependentDepth => {
                            // Do not pass an address or span to native image creation or shell
                            // publication. The usual depth target registration owns first-use init.
                            a.cfg = 0;
                            independent_depth = true;
                            None
                        }
                        Seed::Pixels(p) => Some(p),
                        Seed::Refused(check) => return Ok(backing_stock(image, which, ret_elf, &a, check)),
                    }
                };
                let _depth = (a.flags & USAGE_DEPTH_TARGET != 0).then(DepthUsageLane::enter);
                match build_backing(image, &a, pixels) {
                    Ok((DONE, p)) => {
                        if independent_depth && p != 0 {
                            let d = read_desc(a.desc);
                            let extent = u64::from(d.w) << 32 | u64::from(d.h);
                            sv_core::startup_guard_log::observe_once("texfamily independent re-described depth", extent, || {
                                format!("Scaleform re-described depth borrow served as an independent {}x{} image", d.w, d.h)
                            });
                        }
                        rax(p);
                        Ok(DONE)
                    }
                    Ok((STOCK, _)) => Ok(backing_stock(image, which, ret_elf, &a, backing_decline_reason(image, &a))),
                    Ok((st, _)) => Ok(st), // REJECT: stock's own trap at the same allocation
                    Err(e) if vulkan_exhausted(&e) => {
                        eprintln!("texfamily colour backing caller ELF {ret_elf:08X}: {e:#}");
                        rax(backing_failure_null(image, &a)); // the constructor frees the shell, returns NULL
                        Ok(DONE)
                    }
                    Err(e) => {
                        eprintln!("texfamily colour backing caller ELF {ret_elf:08X}: {e:#}");
                        Ok(backing_stock(image, which, ret_elf, &a, "native-image-error"))
                    }
                }
            }
            WHICH_TEXTURE_BACKING => {
                let a = BackingArgs {
                    tag: arg(frame, F_RDI) as usize,
                    desc: arg(frame, F_RSI) as usize,
                    a3: arg(frame, F_RDX) as u8,
                    flags: arg(frame, F_R8) as u32,
                    init_a5: arg(frame, F_R9) as u8,
                    plus76: 2,
                    clear: arg(frame, F_STACK_TAIL8) as usize,
                    cfg: arg(frame, F_RCX) as usize,
                    ptr32: 0,
                    existing: arg(frame, F_STACK_TAIL8 + 1) as usize,
                    storage_borrowed: false,
                };
                let ret = ret_elf;
                // Stock returns NULL before any console work for a null/invalid description
                // (01BCBCF2..01BCBF9F); that original failure path stays stock for every caller.
                if a.desc == 0 || !desc_valid(&read_desc(a.desc)) {
                    return Ok(STOCK);
                }
                // Listed override: Bink decoder planes (the decoder writes the borrowed staging
                // a decoded-frame owner uploads; the cfg does not say who writes it).
                if startup_bink_planes::bink_plane_caller(ret) {
                    match startup_bink_planes::admit_bink_plane(image, &a, read_desc(a.desc)) {
                        Ok((DONE, backing)) => { rax(backing); return Ok(DONE); }
                        Ok((REJECT, _)) => return Ok(REJECT),
                        Ok(_) => {},
                        Err(error) => sv_core::startup_guard_log::log_now(&format!("SkylineVice Bink plane: {error:#}")),
                    }
                    return Ok(texture_backing_stock(image, ret, &a, "bink-plane-staging-not-admitted"));
                }
                // Separate owners (behaviour unchanged in r205): borrowed-storage producers whose
                // contract belongs to the producer (frame-texture placement, streamed textures
                // 0133FEE0, the remaining borrowed callers).
                if ret == (*DECORATION_OWNER_TEXTURE_RETURN) {
                    // Per-owner decoration texture layer (sub_64A02C0 -> 08D4E930): native image.
                    let (st, p) = admit_decoration_owner_texture(image, &a)?;
                    if st == DONE {
                        rax(p);
                        return Ok(DONE);
                    }
                    if st == REJECT {
                        return Ok(REJECT);
                    }
                    // not lowerable: the borrowed-caller path below keeps its stock behaviour
                }
                if is_borrowed_texture_caller(ret) {
                    let native_shell = a.existing != 0 && resolve_backing(image, a.existing).is_some();
                    if ret == (*FRAME_TEXTURE_RETURN) && a.existing == 0 {
                        let (st, p) = admit_frame_texture(image, &a)?;
                        if st == DONE {
                            rax(p);
                        } else if st == STOCK {
                            return Ok(texture_backing_stock(image, ret, &a, "frame-texture-placement-not-admitted"));
                        }
                        return Ok(st);
                    }
                    let st = borrowed_texture_status(native_shell);
                    if st == STOCK && a.flags & 8 != 0 {
                        // 01BCC050: flag 8 continues into 01BCADB0 at 01BCC10C (legacy pool).
                        // The legacy descriptor pools exist now (startup_legacy_descriptor_pools),
                        // so the stock inline-view pop succeeds and the CPU record stays stock.
                        // r167: a streamed texture (03005995) gets its native image at its first
                        // 0133FEE0 completion (startup_streamed_texture); only a description the
                        // native owner cannot lower is recorded here.
                        let d = read_desc(a.desc);
                        let lowerable = ret == sv_core::sym!("PrimTexfamilySite03005995")
                            && crate::startup_streamed_texture::creation_lowerable(image, &d).is_ok();
                        if !lowerable {
                            sv_core::startup_guard_log::observe_once("texfamily streamed texture backing runs stock (no native image)",
                                ret as u64 ^ ((d.fmt as u64) << 32), || format!(
                                "caller ELF {ret:08X}: w={} h={} cnt={} kind={} fmt={:#x} mips={} flags={:#x} cfg={:#x}",
                                d.w, d.h, d.cnt, d.kind, d.fmt, d.mips, a.flags, a.cfg));
                        }
                    }
                    return Ok(st);
                }
                // Listed override: the Scaleform plane materializer's readers are the only proven
                // consumers of the lane-routed 0x41 (alpha via R) and 0x57 attachment images.
                let _lane = (ret == (*SCALEFORM_MATERIALIZE_RETURN)).then(ScaleformLane::enter);
                // Shared primitive, admitted by its arguments: an empty image or one tightly packed
                // CPU-seeded subresource (`cpu_seed`), fresh or re-described in place.
                let pixels = match cpu_seed(image, &a, ret) {
                    Seed::Empty => None,
                    Seed::IndependentDepth => unreachable!("re-described depth is a target backing seed"),
                    Seed::Pixels(p) => Some(p),
                    Seed::Refused(check) => return Ok(texture_backing_stock(image, ret, &a, check)),
                };
                let built = {
                    let _target = TargetArm::texback(ret);
                    build_backing(image, &a, pixels)
                };
                match built {
                    Ok((DONE, p)) => {
                        rax(p);
                        Ok(DONE)
                    }
                    // Stock traps (INT 41 / BUG) at the same tag-node allocation.
                    Ok((REJECT, _)) => Ok(REJECT),
                    Ok(_) => Ok(texture_backing_stock(image, ret, &a, backing_decline_reason(image, &a))),
                    Err(e) if vulkan_exhausted(&e) => {
                        // Stock 01BCC4E0 failure: 01BCC11E frees the shell and returns NULL.
                        eprintln!("texfamily texture backing for caller ELF {ret:08X}: {e:#}");
                        rax(backing_failure_null(image, &a));
                        Ok(DONE)
                    }
                    Err(e) => {
                        eprintln!("texfamily texture backing for caller ELF {ret:08X}: {e:#}");
                        Ok(texture_backing_stock(image, ret, &a, "native-image-or-upload-error"))
                    }
                }
            }
            WHICH_SAMPLED_VIEW => {
                let (b, r, e) = (arg(frame, F_RDI) as usize, arg(frame, F_RSI) as usize, arg(frame, F_RDX) as usize);
                if r == 0 {
                    return Ok(STOCK);
                }
                let (st, rec) = sampled_view(image, b, r, e)?;
                if st == DONE {
                    rax(rec);
                } else if st == STOCK && resolve_backing(image, b).is_some() && !is_deferred(b) {
                    let req = read_req(r);
                    decline(which, ret_elf, "sampled-view-not-lowered", u64::from(req.ty) | u64::from(req.fmt) << 8, || format!(
                        "backing={b:#x} existing={e:#x} request={req:?}"));
                }
                Ok(st)
            }
            WHICH_DEPTH_VIEW | WHICH_AUX_COLOR_VIEW => {
                let (b, r, e) = (arg(frame, F_RDI) as usize, arg(frame, F_RSI) as usize, arg(frame, F_RDX) as usize);
                if r == 0 {
                    return Ok(STOCK);
                }
                if which == WHICH_AUX_COLOR_VIEW
                    && resolve_backing(image, b).is_some_and(|bk| bk.image.standalone_color_view.is_some())
                {
                    // Standalone colour backing (any caller): keep the stock CPU wrapper work;
                    // 08517340 publishes the prepared native body.
                    return Ok(STOCK);
                }
                let (st, rec) = target_view(image, b, r, e, which == WHICH_DEPTH_VIEW)?;
                if st == DONE {
                    rax(rec);
                } else if st == STOCK && resolve_backing(image, b).is_some() && !is_deferred(b) {
                    let reason = target_view_stock_reason(image, b, r, which == WHICH_DEPTH_VIEW);
                    decline(which, ret_elf, reason.1, u64::from(reason.0), || format!("backing={b:#x} existing={e:#x} req_mip_slice_n_fmt={}", reason.2));
                }
                if st == STOCK && sv_frame::startup_witness_trace::enabled() {
                    // r26-s11: 0386A7B4 (which 4) replayed stock in the r25 witness boot with no reason
                    // recorded. Name why the native view declined, once per (which, caller, reason).
                    let reason = target_view_stock_reason(image, b, r, which == WHICH_DEPTH_VIEW);
                    let ret = sv_frame::startup_witness_trace::elf_va(image, arg(frame, F_STACK - 1) as usize);
                    if sv_frame::startup_witness_trace::first("texfamily_view_stock", (u64::from(which) << 40) | (u64::from(ret) << 8) | reason.0 as u64) {
                        sv_frame::startup_witness_trace::emit("g7", ret, "texfamily_view_stock_reason", format_args!(
                            "ret={ret:08X} which={which} reason={} backing={b:#x} req_mip_slice_n_fmt={}", reason.1, reason.2));
                    }
                }
                Ok(st)
            }
            WHICH_STANDALONE_COLOR_BODY => Ok(standalone_color_body(image, frame)),
            WHICH_NORMALIZED_VIEW => {
                // Listed override: the caller, not the descriptor helper, identifies the
                // publication slot (01BCADB0 returns a descriptor the caller stores wherever it
                // likes; only 03006321 stores it into the backing's own inline record +0x18).
                if ret_elf != (*NORMALIZED_INLINE_RETURN) {
                    // Every other caller's stock body pops a legacy descriptor pool. Stock
                    // `01BCC10C` (inline view of a stock-built 01BCBCD0 backing) is unreachable
                    // for admitted 01BCBCD0 callers now (r48-o1); the stock bodies of 01BC7E10
                    // (01BC8254), 01BC9780 (01BC9AD2/01BC9CA5), 01BCA490 (01BCA5F5/01BCA95C) and
                    // 08530xxx reach it only after their own primitive replayed stock.
                    let req = arg(frame, F_RSI) as usize;
                    if req == 0 {
                        return Ok(STOCK); // stock dereferences the request; keep its failure
                    }
                    if let Some(list_elf) = drain_view_list(ret_elf) {
                        if rd::<u8>(req + 0x19) != 1 {
                            return Ok(drain_view_without_placement(image, frame, ret_elf, list_elf));
                        }
                    }
                    let buffer = rd::<u8>(req + 0x19) == 1;
                    let (pool, free, end) = if buffer {
                        ("buffer pool 0E3BEC80 (INT 41 at 01BCB390)", (*BUFFER_POOL_FREE), (*BUFFER_POOL_END))
                    } else {
                        ("texture pool 0E3BEC30 (INT 41 at 01BCB387)", (*TEXTURE_POOL_FREE), (*TEXTURE_POOL_END))
                    };
                    let (free, end) = (rd::<u32>(g(image, free)), rd::<u32>(g(image, end)));
                    // r145: the native device stage creates both pools as stock
                    // 0851A3B4..0851A4DB does, so `free == end` no longer means "no
                    // owner"; it is a genuinely exhausted pool and stock's own assert
                    // (01BCB387 / 01BCB390) is the title's behaviour. Described once,
                    // stock runs.
                    if free == end {
                        let backing = arg(frame, F_RDI) as usize;
                        sv_core::startup_guard_log::observe_once("texfamily legacy descriptor pool exhausted", ret_elf as u64, || format!(
                            "ret={ret_elf:08X} {pool}; backing={backing:#x} backing_native={} req_ty={} free={free} end={end}; stock runs",
                            resolve_backing(image, backing).is_some(), rd::<u8>(req + 0x19)));
                    }
                    let backing = arg(frame, F_RDI) as usize;
                    if resolve_backing(image, backing).is_some() {
                        decline(which, ret_elf, "descriptor-of-native-backing-for-foreign-slot", u64::from(rd::<u8>(req + 0x19)), || format!(
                            "backing={backing:#x} req_ty={} req_fmt={:#x}", rd::<u8>(req + 0x19), rd::<u8>(req + 0x1A)));
                    }
                    if sv_frame::startup_witness_trace::enabled()
                        && sv_frame::startup_witness_trace::first("texfamily_pool_live", ret_elf as u64)
                    {
                        sv_frame::startup_witness_trace::emit("g9", ret_elf as u32, "texfamily_legacy_pool_live", format_args!(
                            "ret={ret_elf:08X} {pool} free={free} end={end}"));
                    }
                    return Ok(STOCK);
                }
                match normalized_inline_view(
                    image, arg(frame, F_RDI) as usize, arg(frame, F_RSI) as usize,
                    arg(frame, F_RDX) as u32,
                ) {
                    Ok((DONE, value)) => { rax(value); Ok(DONE) }
                    // An inline record this owner did not prepare, or a request it does not
                    // lower: the legacy pools exist (224086e), so the stock descriptor body runs.
                    Ok(_) => Ok(decline(which, ret_elf, "normalized-inline-view-not-lowered", arg(frame, F_RDX), || format!(
                        "backing={:#x} request={:#x} mode={}", arg(frame, F_RDI), arg(frame, F_RSI), arg(frame, F_RDX) as u32))),
                    Err(e) => {
                        eprintln!("texfamily normalized inline view: {e:#}");
                        Ok(decline(which, ret_elf, "normalized-inline-view-error", 0, || format!("{e:#}")))
                    }
                }
            }
            WHICH_STATE_BLOCK => {
                let (b, mips, slices, flags) = (arg(frame, F_RDI) as usize, arg(frame, F_RSI) as u32, arg(frame, F_RDX) as u32, arg(frame, F_RCX) as u8);
                // Admitted only while the unported device init has not published the id freelist.
                if b == 0 || rd::<u64>(g(image, (*REGISTRY_FREELIST))) != 0 {
                    if sv_frame::startup_witness_trace::enabled() {
                        // r26-s11: the 0E3B51E0 freelist gate. Value and receiver at the first stock replay per caller.
                        let ret = sv_frame::startup_witness_trace::elf_va(image, arg(frame, F_STACK - 1) as usize);
                        if sv_frame::startup_witness_trace::first("texfamily_state_gate", u64::from(ret)) {
                            sv_frame::startup_witness_trace::emit("g7", ret, "texfamily_state_block_gate", format_args!(
                                "ret={ret:08X} receiver={b:#x} freelist_0E3B51E0={:#x} mips={mips} slices={slices} flags={flags:#x}",
                                rd::<u64>(g(image, (*REGISTRY_FREELIST)))));
                        }
                    }
                    return Ok(STOCK);
                }
                let known = with_bank(image, |bank| bank.states.contains_key(&b));
                if !known {
                    let n = (mips as usize).saturating_mul(slices as usize);
                    if n == 0 || n > 0x10000 {
                        return Ok(STOCK);
                    }
                    let initial = rd::<u32>(g(image, (*STATE_TABLE)) + 4 * state_kind(flags) as usize) | 0x1000_0000;
                    let generation = GENERATION.fetch_add(1, Ordering::Relaxed);
                    with_bank(image, |bank| bank.states.insert(b, StateBlock { states: vec![initial; n], generation }));
                }
                rax(0);
                Ok(DONE)
            }
            _ => Ok(REJECT),
        }
    }
}

/// Thunk target: `frame` is the `_SAVE` register frame (see F_* indices).
/// Returns STOCK (replay the original bytes), DONE (RAX already stored in the frame; `ret`), or
/// REJECT (focused UD2; only where stock itself traps at the same point, e.g. an engine
/// allocator failure, or a separate owner's contract: borrowed producers, Bink planes).
///
/// # Safety
/// `image` is the mapped retail image and `frame` the live saved-register frame.
pub unsafe extern "sysv64" fn skylinevice_prim_texfamily(image: usize, frame: *mut u64, which: u32) -> u32 {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(image, frame, which))) {
        Ok(Ok(s)) => {
            if s == STOCK && sv_frame::startup_witness_trace::enabled() {
                let ret = sv_frame::startup_witness_trace::elf_va(image, unsafe { arg(frame, return_slot(which)) } as usize);
                if sv_frame::startup_witness_trace::first("texfamily_stock", (u64::from(which) << 32) | u64::from(ret)) {
                    // Why the owner declined, so the next boot needs no static guess:
                    // roots carry the factory key (non-zero = transient queue arm, published
                    // by the keyed-root hook), views carry whether their backing is in this
                    // owner's bank (false = queue arm of a transient backing), state blocks
                    // carry the id freelist word that gates the native arm.
                    let detail = match which {
                        WHICH_ROOT => format!(" key={:#x}", unsafe { arg(frame, F_RDI) } as u32),
                        WHICH_SAMPLED_VIEW | WHICH_DEPTH_VIEW | WHICH_AUX_COLOR_VIEW => format!(
                            " backing_native={}",
                            resolve_backing(image, unsafe { arg(frame, F_RDI) } as usize).is_some() as u8),
                        WHICH_STATE_BLOCK => format!(" freelist={:#x}", unsafe { rd::<u64>(g(image, (*REGISTRY_FREELIST))) }),
                        _ => String::new(),
                    };
                    sv_frame::startup_witness_trace::emit("g9", ret, "texfamily_stock_return", format_args!(
                        "ret={ret:08X} which={which} existing_arm_replay={}{detail}", replayed_by_existing_arm(image, frame, which) as u8));
                }
            }
            s
        }
        Ok(Err(e)) => {
            eprintln!("texfamily({which}): {e:#}");
            // r405: a texture alias pool refusal is stock's own int 41 at the same pop.
            if e.downcast_ref::<heap::HeapRefusal>().is_some() { REJECT } else { STOCK }
        }
        Err(_) => REJECT,
    }
}

/// Retire every native generation (views, then backings) for `image`; call before device teardown.
///
/// # Safety
/// `image` is the mapped retail image.
pub unsafe extern "sysv64" fn skylinevice_prim_texfamily_retire(image: usize, backing: usize) -> u32 {
    if backing == 0 {
        retire_all(image);
        1
    } else {
        retire_backing(image, backing) as u32
    }
}

/// 01BCBAB0 (descriptor release of a view record): r405, the record's `+0x18` word is a real
/// texture alias pool slot, so the stock release runs (answer false): its range test passes and it
/// pushes the slot (memset, free list) and zeroes `+0x18`. This guard only withdraws the native
/// view (live or orphan slot of `record`) from the registry and the bindless set first. A slot this
/// registry holds for a *different* record is never pushed (answer true: the stock tail only
/// zeroes the word), so a slot cannot reach the free list twice.
pub fn release_guard(image: usize, record: usize, token: usize) -> bool {
    if token == 0 || token % heap::SLOT_BYTES != 0 {
        return false;
    }
    with_bank(image, |b| {
        let owner = b.slots.live(token).or_else(|| b.slots.orphan(token));
        match owner {
            Some(o) if o.record == record => {
                detach(b, image, record, Detach::Stock);
                false
            }
            Some(o) => {
                sv_core::startup_guard_log::observe_once("texfamily release of a foreign slot", token as u64, || format!(
                    "01BCBAB0 record {record:#x} releases slot {token:#x} held for record {:#x}; stock push skipped", o.record));
                true
            }
            None => false,
        }
    })
}

/// Destructor retire cuts (EXISTING stock bodies replayed afterwards, which free the memory).
/// which 0: the 32/168/1056-byte sized-free entries 003A4C90 / 03645520 / 0306AA20, `ptr` = the
/// record being freed. which 1: the shared backing destructor body (002F2630 entry, covering the
/// deleting destructor 002F2490, the slot-0 thunk 0854E9F0 and the devirtualised `call 2F2630; free`
/// sequences) and the five inlined copies of that body (2EF1A0 x2, C8C3A0, C94A80, 626C080), `ptr` =
/// the backing; its records, state block and backing are retired. which 2: 01BCBAB0+0xA, `ptr` = the
/// record whose `+0x18` descriptor word is released; returns 1 when that word is a native token and
/// the stock pool release must be skipped (DONE jumps to 01BCBB6B), else 0. which 6 / 7 (S1 1.3.5):
/// the console storage branch of `ReleaseRetailBufferRoot` (00C957FA) / `ReleaseTextureBackingReference`
/// (00C87A17), `ptr` = the object (RBX); 0 replays the stock branch, 1 skips both console arms
/// (native object), 2 is the named refusal (see `startup_lifetime`). Selector 11
/// uses the same decision at 0330C5BA with the record in RDI. Selector 12
/// checks the keyed prior in RBX at 0386BC5A before loading its guest storage.
/// Selector 13 checks the owned typed grid storage at 002F0C1C after
/// 002F0BE0 retires the native root. Stock bucket release rejoins at 002F0C4E.
/// Selector 14 checks the prior color backing in RBX at 01BC7EFE. Like
/// selector 9, native ownership skips release and rejoins registration
/// (01BC811E here). A valid guest bucket replays the call at 01BC811B.
/// Selector 15 checks the unlinked backing in RDI at 03E935C2 after
/// lease retirement at 03E93563. A valid guest bucket keeps its tail call
/// at 03E935F1. Pool storage would require the segment owner at 03E935F3.
/// which 3 (w2-10):
/// 04167006 in `04166FA0`, `ptr` = the backing whose state block 01BCB3A0 just produced; see
/// `promote_states` (0 stock read, 1 native fill + epilogue, 2 UD2). All others return 0
/// (replay the stock window).
///
/// # Safety
/// `image` is the mapped retail image. For selector 2 and selectors 6 through 15,
/// a nonzero `ptr` must point to a readable guest record. Selectors 6 through
/// 15 refuse a null record without accessing the image.
pub unsafe extern "sysv64" fn skylinevice_prim_texfamily_free(image: usize, _frame: *mut u64, which: u32, ptr: usize) -> u32 {
    std::panic::catch_unwind(|| match which {
        0 => {
            with_bank(image, |b| detach(b, image, ptr, Detach::Freed));
            // 003A4C90 is also slot 1 of the raw-view vtable 0A295F50 (pool-view aliases, r41-h1).
            if let Err(error) = crate::startup_prim_poolviews::retire(image, ptr) {
                eprintln!("SkylineVice pool view retire at 003A4C90: {error:#}");
            }
            0
        }
        1 => {
            // S1 LP retire fan-out (count/stride shell, grid root, ambient shell, backing,
            // first-init queue), same owners and order as before.
            crate::startup_lifetime::retire_object(image, ptr, crate::startup_lifetime::RetireKind::Registration);
            0
        }
        6 => unsafe { crate::startup_lifetime::console_storage_bridge(image, crate::startup_lifetime::ConsoleSite::BufferRoot, ptr) },
        7 => unsafe {
            crate::startup_lifetime::console_storage_bridge(image, crate::startup_lifetime::ConsoleSite::TextureBackingReference, ptr)
        },
        8 => unsafe {
            crate::startup_lifetime::console_storage_bridge(image, crate::startup_lifetime::ConsoleSite::BufferWithVertexLayout, ptr)
        },
        9 => unsafe {
            crate::startup_lifetime::console_storage_bridge(image, crate::startup_lifetime::ConsoleSite::TextureBackingReuse, ptr)
        },
        10 => unsafe {
            crate::startup_lifetime::console_storage_bridge(image, crate::startup_lifetime::ConsoleSite::TransientTextureBackingReuse, ptr)
        },
        11 => unsafe {
            crate::startup_lifetime::console_storage_bridge(image, crate::startup_lifetime::ConsoleSite::CameraConstantRecordBacking, ptr)
        },
        12 => unsafe {
            crate::startup_lifetime::console_storage_bridge(image, crate::startup_lifetime::ConsoleSite::KeyedBufferPrior, ptr)
        },
        13 => unsafe {
            crate::startup_lifetime::console_storage_bridge(image, crate::startup_lifetime::ConsoleSite::TypedGridDefault, ptr)
        },
        14 => unsafe {
            crate::startup_lifetime::console_storage_bridge(image, crate::startup_lifetime::ConsoleSite::ColorBackingPrior, ptr)
        },
        15 => unsafe {
            crate::startup_lifetime::console_storage_bridge(image, crate::startup_lifetime::ConsoleSite::UnlinkedBacking, ptr)
        },
        2 if ptr != 0 => release_guard(image, ptr, unsafe { rd::<usize>(ptr + 0x18) }) as u32,
        3 if ptr != 0 => promote_states(image, ptr),
        4 if ptr != 0 => unsafe { promote_native_backing(image, ptr) },
        // r225: texture arm of 0133E600 (0133E6E3), ptr = the selected lane (r13). Always 0:
        // stock continues and reads [lane+0x18] (the staging span for a native image).
        5 if ptr != 0 => unsafe { cpu_lock::lock_cpu(image, ptr) },
        _ => 0,
    })
    .unwrap_or(0)
}

// ---------------------------------------------------------------- w2-15 census pin (r62 wave 2)
/// Package w2-15: water, terrain-page and water-pass texture calls served by the generic arms of this
/// family. No new arm. Static evidence: target/wk-r62-w2-15/handoff.md (private IDA copy).
/// * `062C8020` (WaterGridRoots): two key-0 `01BC6540` roots (062C8198, 062C8242; existing = old
///   [obj+210h]/[obj+220h]) -> `root_record`; their `01BC9780` views (062C81FC, 062C82A6) over
///   `[wrapper+8]` -> `texture_view_of_native` (format 0x39 is outside the 062C81CC depth skip set).
/// * `0643E0C0` terrain BC pages: `01BCBCD0` (0643E189, 0643E1C0; sibling 0643E152 is the same
///   recipe), cfg null -> `Seed::Empty` -> `build_backing`, inline view (flags 0x108).
/// * `0386E390` water pass target: `0386A690` with key `[BF69270]` (zero-fill, no writer) takes the
///   key-0 colour arm `01BC7E10` (0386A783) + aux colour view `01BC71C0` (0386A7B4); the `01BC9780`
///   view at 0386E559 is then over a native backing.
#[cfg(test)]
mod w2_15_census {
    use super::*;

    /// (ELF return word, hooked sink). 01BC9780 rows are gated by backing provenance, the rest by return.
    static ROWS: std::sync::LazyLock<Vec<(u32, u32)>> =
    std::sync::LazyLock::new(|| vec![
        (sv_core::sym!("PrimTexfamilySite062C8198") as u32, (sv_core::sym!("CreateRetailColorTargetBacking") as u32)), (sv_core::sym!("PrimTexfamilySite062C81FC") as u32, (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32)),
        (sv_core::sym!("PrimTexfamilySite062C8242") as u32, (sv_core::sym!("CreateRetailColorTargetBacking") as u32)), (sv_core::sym!("PrimTexfamilySite062C82A6") as u32, (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32)),
        (sv_core::sym!("PrimTexfamilySite0643E189") as u32, (sv_core::sym!("CreateRetailTextureBacking") as u32)), (sv_core::sym!("PrimTexfamilySite0643E1C0") as u32, (sv_core::sym!("CreateRetailTextureBacking") as u32)),
        (sv_core::sym!("PrimTexfamilyStandaloneBackingReturn") as u32, (sv_core::sym!("CreateColorTargetBacking") as u32)), (sv_core::sym!("PrimTexfamilyStandaloneAuxReturn") as u32, (sv_core::sym!("BuildAuxiliaryColorTargetView") as u32)), (sv_core::sym!("PrimTexfamilySite0386E55E") as u32, (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32)),
    ]);

    #[test]
    fn w2_15_rows_reach_the_generic_arms() {
        let image = 0x7_0000_0000usize;
        let mut seen = std::collections::BTreeSet::new();
        for &(ret, sink) in ROWS.iter() {
            assert!(seen.insert(ret), "duplicate w2-15 return {ret:#010x}");
            assert!(!is_borrowed_texture_caller(ret as usize));
            match sink {
                s if [(sv_core::sym!("CreateRetailColorTargetBacking") as u32), (sv_core::sym!("CreateRetailTextureBacking") as u32), (sv_core::sym!("CreateColorTargetBacking") as u32), (sv_core::sym!("BuildAuxiliaryColorTargetView") as u32)].contains(&s) => assert!(
                    return_admitted(image, image + PE + ret as usize),
                    "w2-15 return {ret:#010x} is not admitted"
                ),
                s if s == (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32) => {}
                _ => panic!("unexpected w2-15 sink {sink:#010x}"),
            }
        }
        assert_eq!(ROWS.len(), 9);
    }

    #[test]
    fn w2_15_descriptions_lower() {
        // 062C8150..062C817C (extent runtime): {W, H, 1, kind 1, fmt 0x39, tile FF, mips 1, f13 0}.
        let water = Desc { w: 240, h: 135, cnt: 1, kind: 1, fmt: 0x39, tile: 0xff, samples: 0, mips: 1, f11: 0, f13: 0 };
        // 0643E122..0643E13A: BC1 pages; 0386E4C0..0386E4E3: fmt 0x2A, f13 3.
        let page = Desc { fmt: 0x47, ..water };
        let pass = Desc { fmt: 0x2a, f13: 3, ..water };
        for d in [water, page, pass] {
            assert!(desc_valid(&d) && !is_depth_class(&d) && !in_gate_set(d.fmt), "{d:?}");
            assert!(engine_format_to_vk_mapped(d.fmt, 0).is_some(), "format {:#x}", d.fmt);
            assert!(linear_elements(&d).is_some());
            assert!(vk_view_type(view_type_kind(&d, 0).0).is_some());
        }
    }
}

// ---------------------------------------------------------------- r62-s569 (row 189 stage 03C56960)
/// r62-s569: row-189 stage `03C56960` callers of this family, by the arm that owns them.
/// Evidence: `target/wk-r62-s569/handoff.md` (private IDA copy, input sha256 8864ed04...;
/// boot `ps5-menu-r61grid-165804-menu.log.err` lines 3721..3800).
///
/// * `081D8040` (`03C57B90`, first init) builds one key-0 root at `081D8147`
///   (`01BC6540(0, 0, [D51BC18], desc{16x1x1, kind 0, fmt 0x18, mips 1}, clear 0, 0; 0x88, 0)`)
///   -> immediate arm `root_record` (native backing + root). `081D81B6` then views it through
///   `01BC9780` (format 0x18 is outside the 081D818E/081D81A2 skip set) -> the texture-view entry
///   serves a native immediate backing with `texture_view_of_native`; a non-lowered view traps
///   there, it never reaches stock.
/// * `01BC5640` (`081D8345`) declares nine keyed roots (`key 0x006E0015`) -> `root_record` keeps the
///   transient arm stock and `keyedtarget::root_publish_bridge` (`01BC6691`) publishes the native
///   image under the stock backing (observed `keyedroot_publish ... published` for all nine).
///   Its eight `01BCA490` views take the stock deferred arm (backing has an unplaced tag-2 node,
///   `[node+0x11] != 0xFF`): queued in `0E3D1F08`, lowered by the row-252 placement drain.
/// * `00C9582F` (`00C95770` -> `002F2630`) is the release of the prior bank-ring lanes at
///   `081D820D/0222/0238`, taken only when `[D51BD90] != 0` (written only by `081D82B1`, cleared by
///   `081E2C20`), i.e. on a re-init; the `002F2630` entry retire cut (`skylinevice_prim_texfamily_free`
///   which 1) owns it for every caller.
#[cfg(test)]
mod s569_row189_03c56960 {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Arm {
        /// `01BC6540` key 0: native `root_record` (admitted by return).
        ImmediateRoot,
        /// `01BC6540` key != 0: stock transient arm + native `root_publish_bridge` (admitted by return).
        KeyedRoot,
        /// `01BCA490` over a transient backing: stock deferred arm, row-252 drain (admitted by return).
        DeferredSampledView,
        /// `01BC9780` over a native immediate backing (admitted by backing provenance).
        NativeTextureView,
        /// `002F2630` entry retire cut (every caller).
        RetireCut,
    }

    /// (ELF return word, sink, arm).
    static S569_RETURNS: std::sync::LazyLock<Vec<(u32, u32, Arm)>> =
    std::sync::LazyLock::new(|| vec![
        (sv_core::sym!("PrimTexfamilySite081D814C") as u32, (sv_core::sym!("CreateRetailColorTargetBacking") as u32), Arm::ImmediateRoot),
        (sv_core::sym!("PrimTexfamilySite081D81BB") as u32, (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), Arm::NativeTextureView),
        (sv_core::sym!("PrimTexfamilySite00C95834") as u32, (sv_core::sym!("PrimTexfamilyRetiresSite41") as u32), Arm::RetireCut),
        (sv_core::sym!("PrimTexfamilySite01BC56C0") as u32, (sv_core::sym!("CreateRetailColorTargetBacking") as u32), Arm::KeyedRoot),
        (sv_core::sym!("PrimTexfamilySite01BC573C") as u32, (sv_core::sym!("CreateRetailColorTargetBacking") as u32), Arm::KeyedRoot),
        (sv_core::sym!("PrimTexfamilySite01BC57F5") as u32, (sv_core::sym!("CreateRetailColorTargetBacking") as u32), Arm::KeyedRoot),
        (sv_core::sym!("PrimTexfamilySite01BC584F") as u32, (sv_core::sym!("CreateRetailColorTargetBacking") as u32), Arm::KeyedRoot),
        (sv_core::sym!("PrimTexfamilySite01BC5981") as u32, (sv_core::sym!("CreateRetailColorTargetBacking") as u32), Arm::KeyedRoot),
        (sv_core::sym!("PrimTexfamilySite01BC5A02") as u32, (sv_core::sym!("CreateRetailColorTargetBacking") as u32), Arm::KeyedRoot),
        (sv_core::sym!("PrimTexfamilySite01BC5A83") as u32, (sv_core::sym!("CreateRetailColorTargetBacking") as u32), Arm::KeyedRoot),
        (sv_core::sym!("PrimTexfamilySite01BC5B04") as u32, (sv_core::sym!("CreateRetailColorTargetBacking") as u32), Arm::KeyedRoot),
        (sv_core::sym!("PrimTexfamilySite01BC5B85") as u32, (sv_core::sym!("CreateRetailColorTargetBacking") as u32), Arm::KeyedRoot),
        (sv_core::sym!("PrimTexfamilySite01BC579C") as u32, (sv_core::sym!("PrimTexfamilyEntriesSite3") as u32), Arm::DeferredSampledView),
        (sv_core::sym!("PrimTexfamilySite01BC58B8") as u32, (sv_core::sym!("PrimTexfamilyEntriesSite3") as u32), Arm::DeferredSampledView),
        (sv_core::sym!("PrimTexfamilySite01BC58DF") as u32, (sv_core::sym!("PrimTexfamilyEntriesSite3") as u32), Arm::DeferredSampledView),
        (sv_core::sym!("PrimTexfamilySite01BC5BCE") as u32, (sv_core::sym!("PrimTexfamilyEntriesSite3") as u32), Arm::DeferredSampledView),
        (sv_core::sym!("PrimTexfamilySite01BC5BF5") as u32, (sv_core::sym!("PrimTexfamilyEntriesSite3") as u32), Arm::DeferredSampledView),
        (sv_core::sym!("PrimTexfamilySite01BC5C1C") as u32, (sv_core::sym!("PrimTexfamilyEntriesSite3") as u32), Arm::DeferredSampledView),
        (sv_core::sym!("PrimTexfamilySite01BC5C43") as u32, (sv_core::sym!("PrimTexfamilyEntriesSite3") as u32), Arm::DeferredSampledView),
        (sv_core::sym!("PrimTexfamilySite01BC5C6A") as u32, (sv_core::sym!("PrimTexfamilyEntriesSite3") as u32), Arm::DeferredSampledView),
    ]);

    #[test]
    fn row189_s569_return_gated_callers_reach_the_primitive_owner() {
        let image = 0x7_0000_0000usize;
        let mut seen = std::collections::BTreeSet::new();
        for &(ret, sink, arm) in S569_RETURNS.iter() {
            assert!(seen.insert(ret), "duplicate s569 return {ret:#010x}");
            let gated = matches!(arm, Arm::ImmediateRoot | Arm::KeyedRoot | Arm::DeferredSampledView);
            if gated {
                assert!(sink == (sv_core::sym!("CreateRetailColorTargetBacking") as u32) || sink == (sv_core::sym!("PrimTexfamilyEntriesSite3") as u32));
                // Not claimed by an existing per-callsite arm: the primitive owner admits it.
                assert!(
                    return_admitted(image, image + PE + ret as usize),
                    "s569 return {ret:#010x} is not admitted"
                );
            }
        }
        assert_eq!(S569_RETURNS.len(), 20);
    }
}

// ---- w2-16: shared admission and shape pins (ELF return words) ----
#[cfg(test)]
mod w2_16_census {
    use super::*;

    #[test]
    fn generic_returns_keep_shadow_sampled_and_water_roots() {
        let image = 0x7_0000_0000usize;
        let admitted = [
            // Light shadow-cache tier returns to the sampled-view primitive.
            sv_core::sym!("PrimTexfamilySite01BC9000"), sv_core::sym!("PrimTexfamilySite01BC9042"), sv_core::sym!("PrimTexfamilySite01BC907A"), sv_core::sym!("PrimTexfamilySite01BC90B2"),
            sv_core::sym!("PrimTexfamilySite01BC9581"), sv_core::sym!("PrimTexfamilySite01BC95DD"), sv_core::sym!("PrimTexfamilySite01BC9639"), sv_core::sym!("PrimTexfamilySite01BC968C"),
            // Both the immediate and keyed arms share the root return.
            sv_core::sym!("PrimTexfamilySite062E0F80"),
            // CPU-linear texture backing and aux view precede the companion.
            sv_core::sym!("PrimTexfamilySite0399932B"), sv_core::sym!("PrimTexfamilySite0399935C"),
        ];
        for ret in admitted {
            assert!(return_admitted(image, g(image, ret)), "ELF {ret:08X}");
        }
        // These are not new arms: do not steal the low-capability cold bank.
        for ret in [sv_core::sym!("PrimTexfamilySite062B7295"), sv_core::sym!("PrimTexfamilySite062B748D")] {
            assert!(!return_admitted(image, g(image, ret)), "ELF {ret:08X}");
        }
    }

    #[test]
    fn water_companion_keeps_the_r16_float_2d_shape() {
        let desc = Desc {
            w: 256, h: 256, cnt: 1, kind: 1, fmt: 0x36, tile: 0xff,
            samples: 0, mips: 1, f11: 0, f13: 0x10,
        };
        assert!(desc_valid(&desc));
        assert_eq!(engine_format_to_vk_mapped(desc.fmt, 0).unwrap().format, vk::Format::R16_SFLOAT);
        let mut req = ViewReq {
            w0: 2, first_mip: 0, mips: 15, first_layer: 0, layers: 0xfff,
            w5: 0, b24: 0, ty: 0, fmt: 0,
        };
        normalize_view_request(&desc, &mut req);
        assert_eq!((req.first_mip, req.mips, req.first_layer, req.layers), (0, 1, 0, 1));
        assert_eq!(vk_view_type(view_type_kind(&desc, req.ty).0), Some(vk::ImageViewType::TYPE_2D));
    }
}

// ---------------------------------------------------------------- w2-11 census pin (wave 2)
// Package w2-11 (`target/census/wave2/pkg-w2-11.tsv`, 33 rows). Caller-agnostic primitive owners
// already serve 28 of them, so this block adds no runtime code and no caller gate. The table pins
// each row as (site, return, sink, owner). A later admission or deny-list change, or an installer
// window change, that sends one of these rows back to the console path then fails a test. The join
// reports them as `owner-unnamed` or `stock` only because it matches literal return words. Static
// evidence (private IDA copy of retail.i64, sha256 8864ed04..) is in
// `target/wk-r62-w2-11/handoff.md`. Addresses are ELF VAs.
//   MISC    014C9990 -> embedded-view cut 014C9BB4 (`prim_misc` structured_view; flags 8, selector
//           0x2D -> structured lane): 014CC721 stride 0x20 (pmt records), 064DA1D0 stride 0x50.
//   DRAW    0006E830 entry cut (`reader_draws` OP_DRAW_AUTO): classifies the bound state by identity.
//   SPAN    011F7180 entry cut (`startup_command_span` ROLLOVER): requires the authenticated live ctx,
//           no return gate. 0197B54F is a tail JMP, so it inherits its caller's return.
//   TEXBACK 01BCBCD0 generic arm: 01BC3E00 passes tag 0, flags 0x108, a zeroed cfg (Seed::Empty)
//           and null clear/existing. `return_admitted`: not an existing arm and not a borrowed,
//           wind or curve caller.
//   RELEASE 01BCBAB0 entry (rawview retire) + token skip at 01BCBABA (texfamily which 2).
//   DESTROY 08521AA0 entry (rawview retire: textureview_late / poolviews / raw aliases).
//   QUEUE   0852E140: CPU unlink of the 0E3D1F08 node, then 01BCBAB0 at 0852E237 (RELEASE owner) and
//           RetailTlsAllocatorFree. It performs no console operation itself.
//   DISPLAY 0417C020: interior SDL3 probe at 0417C02B..0417C104, with the close at 0417C77F nopped
//           (`attach_ps5_arena` DISPLAY_PROBE / DISPLAY_CLOSE). No return gate.
// Open rows, not pinned (see the handoff): 012096AF/01209719 (08526AE0/08527130 DCB-tail transient
// constants), 062A8D21 (00090520), 06495776 (0023F890 access 0x83) and 06495879 (000FC310).
#[cfg(test)]
mod w2_11_census {
    use super::*;

    const MISC: u8 = 0;
    const DRAW: u8 = 1;
    const SPAN: u8 = 2;
    const TEXBACK: u8 = 3;
    const RELEASE: u8 = 4;
    const DESTROY: u8 = 5;
    const QUEUE: u8 = 6;
    const DISPLAY: u8 = 7;

    /// (ELF site, ELF return word / next instruction, sink, owner).
    static SERVED: std::sync::LazyLock<Vec<(u32, u32, u32, u8)>> =
    std::sync::LazyLock::new(|| vec![
        (sv_core::sym!("PrimTexfamilySite014CC721") as u32, (sv_core::sym!("PrimTexfamilySite014CC726") as u32), (sv_core::sym!("CreateRetailStructuredBufferWithEmbeddedView") as u32), MISC),
        (sv_core::sym!("EnterRetailImAutoIndexDrawPreparation") as u32, (sv_core::sym!("PrimTexfamilySite0197B4D3") as u32), (sv_core::sym!("RendererDrawAuto") as u32), DRAW),
        (sv_core::sym!("PrimTexfamilySite0197B54F") as u32, (sv_core::sym!("PrimTexfamilySite0197B554") as u32), (sv_core::sym!("RolloverRendererCommandContext") as u32), SPAN),
        (sv_core::sym!("PostgroupSitesSitesBySinkSite44") as u32, (sv_core::sym!("PrimTexfamilySite01BC3EC9") as u32), (sv_core::sym!("CreateRetailTextureBacking") as u32), TEXBACK),
        (sv_core::sym!("PrimTexfamilySite02C2888F") as u32, (sv_core::sym!("PrimTexfamilySite02C28894") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), RELEASE),
        (sv_core::sym!("PrimTexfamilySite02C288BC") as u32, (sv_core::sym!("PrimTexfamilySite02C288C1") as u32), (sv_core::sym!("WalkDeferredTransientQueueAndReleaseDescriptors") as u32), QUEUE),
        (sv_core::sym!("ProbeRetailAdapterVideoOutDisplayState") as u32, (sv_core::sym!("PrimTexfamilySite0417BFEF") as u32), (sv_core::sym!("PopulateDisplayCapabilities") as u32), DISPLAY),
        (sv_core::sym!("PrimTexfamilySite062A8E9A") as u32, (sv_core::sym!("PrimTexfamilySite062A8E9F") as u32), (sv_core::sym!("RendererDrawAuto") as u32), DRAW),
        (sv_core::sym!("PrimTexfamilySite062A90AF") as u32, (sv_core::sym!("PrimTexfamilySite062A90B4") as u32), (sv_core::sym!("RolloverRendererCommandContext") as u32), SPAN),
        (sv_core::sym!("Row180C28recWindowsSite3") as u32, (sv_core::sym!("PrimTexfamilySite064DA1D5") as u32), (sv_core::sym!("CreateRetailStructuredBufferWithEmbeddedView") as u32), MISC),
        (sv_core::sym!("PrimTexfamilySite06F66C2B") as u32, (sv_core::sym!("PrimTexfamilySite06F66C30") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), RELEASE),
        (sv_core::sym!("PrimTexfamilySite06F66CA5") as u32, (sv_core::sym!("PrimTexfamilySite06F66CAA") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), RELEASE),
        (sv_core::sym!("PrimTexfamilySite06F66D1F") as u32, (sv_core::sym!("PrimTexfamilySite06F66D24") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), RELEASE),
        (sv_core::sym!("PrimTexfamilySite06F66D99") as u32, (sv_core::sym!("PrimTexfamilySite06F66D9E") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), RELEASE),
        (sv_core::sym!("PrimTexfamilySite06F66E13") as u32, (sv_core::sym!("PrimTexfamilySite06F66E18") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), RELEASE),
        (sv_core::sym!("PrimTexfamilySite06F66E8D") as u32, (sv_core::sym!("PrimTexfamilySite06F66E92") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), RELEASE),
        (sv_core::sym!("PrimTexfamilySite06F66F07") as u32, (sv_core::sym!("PrimTexfamilySite06F66F0C") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), RELEASE),
        (sv_core::sym!("PrimTexfamilySite06F66F81") as u32, (sv_core::sym!("PrimTexfamilySite06F66F86") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), RELEASE),
        (sv_core::sym!("PrimTexfamilySite06F66FFB") as u32, (sv_core::sym!("PrimTexfamilySite06F67000") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), RELEASE),
        (sv_core::sym!("PrimTexfamilySite06F68223") as u32, (sv_core::sym!("PrimTexfamilySite06F68228") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), DESTROY),
        (sv_core::sym!("PrimTexfamilySite06F6823A") as u32, (sv_core::sym!("PrimTexfamilySite06F6823F") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), DESTROY),
        (sv_core::sym!("PrimTexfamilySite06F68251") as u32, (sv_core::sym!("PrimTexfamilySite06F68256") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), DESTROY),
        (sv_core::sym!("PrimTexfamilySite06F68268") as u32, (sv_core::sym!("PrimTexfamilySite06F6826D") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), DESTROY),
        (sv_core::sym!("PrimTexfamilySite06F6827F") as u32, (sv_core::sym!("PrimTexfamilySite06F68284") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), DESTROY),
        (sv_core::sym!("PrimTexfamilySite06F68296") as u32, (sv_core::sym!("PrimTexfamilySite06F6829B") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), DESTROY),
        (sv_core::sym!("PrimTexfamilySite06F682AD") as u32, (sv_core::sym!("PrimTexfamilySite06F682B2") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), DESTROY),
        (sv_core::sym!("PrimTexfamilySite06F682C4") as u32, (sv_core::sym!("PrimTexfamilySite06F682C9") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), DESTROY),
        (sv_core::sym!("PrimTexfamilySite06F682DB") as u32, (sv_core::sym!("PrimTexfamilySite06F682E0") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), DESTROY),
    ]);

    #[test]
    fn w2_11_rows_reach_their_shared_owner() {
        assert_eq!(SERVED.len(), 28, "pkg-w2-11 served rows (33 total, 5 open)");
        let mut last = 0;
        for &(site, ret, sink, owner) in SERVED.iter() {
            assert!(site > last, "sorted and unique: {site:#x}");
            assert_eq!(ret, site + 5, "near call/jmp at {site:#x}");
            let expected = match owner {
                MISC => (sv_core::sym!("CreateRetailStructuredBufferWithEmbeddedView") as u32),
                DRAW => crate::startup_reader_draws::OP_DRAW_AUTO,
                SPAN => (sv_core::sym!("RolloverRendererCommandContext") as u32),
                TEXBACK => (sv_core::sym!("CreateRetailTextureBacking") as u32),
                RELEASE => (sv_core::sym!("PrimRawviewRelease") as u32),
                DESTROY => crate::startup_prim_rawview::DEFERRED_VIEW_DESTROY,
                QUEUE => (sv_core::sym!("WalkDeferredTransientQueueAndReleaseDescriptors") as u32),
                DISPLAY => (sv_core::sym!("PopulateDisplayCapabilities") as u32),
                _ => unreachable!(),
            };
            assert_eq!(sink, expected, "{site:#x} owner {owner}");
            last = site;
        }
        assert_eq!(SERVED.iter().filter(|r| r.3 == RELEASE).count(), 10);
        assert_eq!(SERVED.iter().filter(|r| r.3 == DESTROY).count(), 9);
    }

    #[test]
    fn w2_11_texture_backing_caller_takes_the_generic_empty_arm() {
        let ret = sv_core::sym!("PrimTexfamilySite01BC3EC9");
        assert!(return_admitted(0, ret + PE), "01BC3E00 must stay admitted");
        assert!(!is_borrowed_texture_caller(ret));
        // 01BC3E86..01BC3EBA: cfg is a zeroed stack block (source 0, borrowed 0) -> empty image.
        let d = Desc { w: 64, h: 64, cnt: 1, kind: 1, fmt: 0x1c, tile: 0xff, samples: 0, mips: 1, f11: 0, f13: 0 };
        assert_eq!(seed_contract(&d, [0; 5], 32), Seed::Empty);
    }
}
// ---------------------------------------------------------------- end w2-11

// ---------------------------------------------------------------- w2-10
// w2-10: lazy storage promotion `04166FA0` (`+0x0E |= 0x100`, then 01BCB3A0 at 04167001 and a fill
// of every subresource state with `0x10000001`, 04167023..04167202). Static (private IDA copy of
// the retail ELF); not witnessed in a boot.

/// State word `04166FA0` stores into every subresource of the block it just (re)allocated
/// (immediate `0x10000001` in its fill loop, same lane layout as the 01BCB3A0 fill).
const PROMOTED_STATE: u32 = 0x1000_0001;

/// `04166FA0` entry, before registry allocation. Match the live backing and its state block under
/// the same bank lock. A stock backing keeps the original prologue and the older interior cut.
unsafe fn promote_native_backing(image: usize, backing: usize) -> u32 {
    with_bank(image, |bank| unsafe {
        let Some(native) = bank.backings.get(&backing) else { return STOCK };
        if is_deferred(backing) {
            return STOCK;
        }
        let flags: u16 = rd(backing + 0x0e);
        if flags & 0x100 != 0 {
            return DONE;
        }
        if flags & 0xe0 == 0 {
            if rd::<u16>(backing + 0x12) != 0 {
                return REJECT;
            }
            let Some(states) = bank.states.get_mut(&backing) else { return REJECT };
            if states.generation != native.generation || states.states.is_empty() {
                return REJECT;
            }
            states.states.fill(PROMOTED_STATE);
        }
        wr::<u16>(backing + 0x0e, flags | 0x100);
        DONE
    })
}

/// which 3 of [`skylinevice_prim_texfamily_free`]: cut at `04167006` (the `RendererResourceRegistry`
/// read right after `call 01BCB3A0`). With the id freelist unpublished the 01BCB3A0 call took this
/// owner's native state-block arm, which writes no registry id (`+0x12`) and no registry slot, so the
/// stock read `[[0E7BBC58] + 8*[rbx+0x12] - 8]` has no engine meaning. Same gate as that arm:
/// 0 = freelist published, stock allocated the block, replay the stock read and fill;
/// 1 = native block re-initialised to `0x10000001` (the stock fill), rejoin the epilogue `04167208`;
/// 2 = the native arm did not record this backing (its own STOCK replay hit the unported
/// registry), focused UD2.
fn promote_states(image: usize, backing: usize) -> u32 {
    if unsafe { rd::<u64>(g(image, (*REGISTRY_FREELIST))) } != 0 {
        return STOCK;
    }
    let promoted = with_bank(image, |bank| {
        bank.states.get_mut(&backing).map(|block| block.states.fill(PROMOTED_STATE)).is_some()
    });
    if promoted { DONE } else { REJECT }
}

/// w2-10 pins: census rows (ELF call site, return word) served by this owner and its view
/// companions without a per-callsite arm. Caller-agnostic admission (`return_admitted`) is the
/// whole contract; these rows only must never land in `EXISTING_ARM_RETURNS`.
#[cfg(test)]
mod w2_10_served {
    use super::*;

    /// `01BCB3A0` state block from the serialized buffer-root fix-up `00ABE330` (`00ABE56A`:
    /// rsi=1, rdx=1, r8=0; no registry read follows, 00ABE57F..00ABE58E only publishes the aux).
    static STATE_BLOCK: std::sync::LazyLock<Vec<(u32, u32)>> =
    std::sync::LazyLock::new(|| vec![(sv_core::sym!("PostgroupSitesSitesBySinkSite21") as u32, (sv_core::sym!("PrimTexfamilySite00ABE57F") as u32))]);
    /// `01BC7390` (C16 nested, 02F2DB00 -> 02F2F0B3/02F2F0D3): views over the three keyed
    /// `01BC6540` roots (01BC74B0 / 01BC74FA / 01BC787C, ph_g4 `C16_NESTED`). Keys are non-zero,
    /// so the backings carry a tag-2 planner node: `is_deferred` -> stock queues the request in
    /// 0E3D1F08 (01BCA490) / 0E3D1F10 (01BC9780) with no pool pop; the row-252 drain resolves
    /// them against the ph_g4 G4 mip bank (`PlacedView::G4StorageMips`).
    static C16_NESTED_VIEWS: std::sync::LazyLock<Vec<(u32, u32)>> =
    std::sync::LazyLock::new(|| vec![
        (sv_core::sym!("PrimTexfamilySite01BC7553") as u32, (sv_core::sym!("PrimTexfamilySite01BC7558") as u32)), (sv_core::sym!("PrimTexfamilySite01BC7578") as u32, (sv_core::sym!("PrimTexfamilySite01BC757D") as u32)), (sv_core::sym!("PrimTexfamilySite01BC75C5") as u32, (sv_core::sym!("PrimTexfamilySite01BC75CA") as u32)),
        (sv_core::sym!("CallCreateC16FirstStorageMipAlias") as u32, (sv_core::sym!("PrimTexfamilySite01BC7613") as u32)), (sv_core::sym!("PrimTexfamilySite01BC7636") as u32, (sv_core::sym!("PrimTexfamilySite01BC763B") as u32)), (sv_core::sym!("PrimTexfamilySite01BC7662") as u32, (sv_core::sym!("PrimTexfamilySite01BC7667") as u32)),
        (sv_core::sym!("PrimTexfamilySite01BC7683") as u32, (sv_core::sym!("PrimTexfamilySite01BC7688") as u32)), (sv_core::sym!("PrimTexfamilySite01BC76AF") as u32, (sv_core::sym!("PrimTexfamilySite01BC76B4") as u32)), (sv_core::sym!("PrimTexfamilySite01BC76D0") as u32, (sv_core::sym!("PrimTexfamilySite01BC76D5") as u32)),
        (sv_core::sym!("PrimTexfamilySite01BC76FC") as u32, (sv_core::sym!("PrimTexfamilySite01BC7701") as u32)), (sv_core::sym!("PrimTexfamilySite01BC7720") as u32, (sv_core::sym!("PrimTexfamilySite01BC7725") as u32)), (sv_core::sym!("PrimTexfamilySite01BC774F") as u32, (sv_core::sym!("PrimTexfamilySite01BC7754") as u32)),
        (sv_core::sym!("PrimTexfamilySite01BC7773") as u32, (sv_core::sym!("PrimTexfamilySite01BC7778") as u32)), (sv_core::sym!("PrimTexfamilySite01BC77A2") as u32, (sv_core::sym!("PrimTexfamilySite01BC77A7") as u32)), (sv_core::sym!("PrimTexfamilySite01BC77C6") as u32, (sv_core::sym!("PrimTexfamilySite01BC77CB") as u32)),
        (sv_core::sym!("PrimTexfamilySite01BC77F5") as u32, (sv_core::sym!("PrimTexfamilySite01BC77FA") as u32)), (sv_core::sym!("PrimTexfamilySite01BC781D") as u32, (sv_core::sym!("PrimTexfamilySite01BC7822") as u32)), (sv_core::sym!("PrimTexfamilySite01BC78D8") as u32, (sv_core::sym!("PrimTexfamilySite01BC78DD") as u32)),
        (sv_core::sym!("PrimTexfamilySite01BC7906") as u32, (sv_core::sym!("PrimTexfamilySite01BC790B") as u32)), (sv_core::sym!("PrimTexfamilySite01BC7939") as u32, (sv_core::sym!("PrimTexfamilySite01BC793E") as u32)), (sv_core::sym!("PrimTexfamilySite01BC7964") as u32, (sv_core::sym!("PrimTexfamilySite01BC7969") as u32)),
    ]);
    /// `032F1560` (RenderRow181WaterCallback -> 032F1480): two 512x512 fmt 0x1C flags 0x1A8
    /// `0386A690` targets (032F15E8 key 0; 032F1672 key `[0BF68ED0]`), each followed by a
    /// `01BC9780` view with seed `{2,0,15,0}`, layers 0xFFF, request fmt 0x1C (= backing fmt).
    /// Key 0: texfamily backing at 0386A783 -> `texture_view_of_native`; key != 0: keyedtarget
    /// publishes (032F1677 admitted) and the view is deferred (row-252 / late arm).
    static WATER_VIEWS: std::sync::LazyLock<Vec<(u32, u32)>> =
    std::sync::LazyLock::new(|| vec![(sv_core::sym!("PrimTexfamilySite032F1628") as u32, (sv_core::sym!("PrimTexfamilySite032F162D") as u32)), (sv_core::sym!("PrimTexfamilySite032F16AF") as u32, (sv_core::sym!("PrimTexfamilySite032F16B4") as u32))]);

    #[test]
    fn w2_10_rows_are_admitted_by_return_word() {
        let image = 0x1_0000_0000usize;
        for &(site, ret) in STATE_BLOCK.iter().chain(C16_NESTED_VIEWS.iter()).chain(WATER_VIEWS.iter()) {
            assert_eq!(ret, site + 5, "call rel32 site {site:08X}");
            assert!(return_admitted(image, image + PE + ret as usize), "{ret:08X} must reach the owner");
        }
        assert_eq!(C16_NESTED_VIEWS.len(), 21);
        // The stock 0386A690 key-0 constructors behind WATER_VIEWS are admitted too.
        for ret in [sv_core::sym!("PrimTexfamilyStandaloneBackingReturn"), sv_core::sym!("PrimTexfamilyStandaloneAuxReturn")] {
            assert!(return_admitted(image, image + PE + ret));
        }
        // ...and so are the three C16 root factories (their ph_g4 arm is gone, p2/phg45).
        for ret in [(sv_core::sym!("PrimTexfamilySite01BC74B5") as u32), (sv_core::sym!("PrimTexfamilySite01BC74FF") as u32), (sv_core::sym!("PrimTexfamilySite01BC7881") as u32)] {
            assert!(EXISTING_ARM_RETURNS.binary_search(&ret).is_err());
        }
    }

    #[test]
    fn w2_10_promotion_follows_the_state_block_gate() {
        assert_eq!(PROMOTED_STATE, 0x1000_0001);
        // Only the freelist cell is read: place a fake image so that cell is a local qword.
        let cell = Box::leak(Box::new(0u64)) as *mut u64 as usize;
        let image = cell.wrapping_sub(PE + (*REGISTRY_FREELIST));
        let backing = 0x7000_0000usize;
        assert_eq!(promote_states(image, backing), REJECT, "native arm must have recorded the block");
        with_bank(image, |b| b.states.insert(backing, StateBlock { states: vec![0x1000_0005; 6], generation: 1 }));
        assert_eq!(promote_states(image, backing), DONE);
        assert_eq!(resolve_state(image, backing), Some(vec![PROMOTED_STATE; 6]));
        unsafe { *(cell as *mut u64) = 1 };
        assert_eq!(promote_states(image, backing), STOCK, "published freelist: stock block and fill");
    }
}

// ---------------------------------------------------------------- w2-09 (wave-2 census pin)
/// w2-09: wave-2 callers of this family that the shared owners already serve (no new arm).
/// Static evidence (private IDA copy, input sha256 8864ed04...): `target/wk-r62-w2-09/handoff.md`.
///
/// * `0386C1F0` WaterGridRoots (`0650C910 -> 02997A00 -> 02997FFA`, also `062C8AD5`): thirteen
///   `01BC6540` roots. Key 0 (`xor edi,edi`) at `0386C68D` / `0386C770` (loop of two, desc
///   `{W/2, H/2, 1, kind 1, fmt 0x2A, tile 0xFF, 1 mip}`, flags 0x88, ptr32 `&128.0f`) and
///   `0386CF28` (same format, extent from `0x9AB2840/0x9AB9200` rounding) -> `root_record`.
///   Keys `0x7A007A` / `0x7A0067` / `0x670067` / `0x7A0062` (formats 1A/18/36/22/2A/31) -> stock
///   transient arm + `keyedtarget::root_publish_bridge`; placement by the row-252 drain.
///   The two `01BCA490` views (`0386C6F5` / `0386C7E0`) read `[root+8]` of the key-0 roots, request
///   `{2, 0, 15, 0, 0xFFF}` (`word 09D1B6C4` = `02 0F`) -> `sampled_view` of a native backing.
/// * `01BC7A80` (depth-pyramid companion, `02997890 -> 029979DA`): the `01BCA490` / `01BC9780` loop
///   `01BC7B73..01BC7BE1` follows the root at `01BC7B33`. Phase 2 (family 'world') deleted the
///   companion arm: the root call runs stock, stock stores it at `[0B3EFC98]` (`01BC7B3C`) and the
///   view calls reach this owner by their arguments.
/// * `08D4E930` (`0643D8A0 -> 0643DD8F`): `0643DD88` stores 1 into stack arg 0 (`[r14+58h]`), so
///   `08D4EA52 cmp byte [r14+58h],0; jz 08D4EAC4` never reaches the `01BCA490` call at `08D4EACE`
///   from this caller (no backing is built either: `08D4E9CA` skips `01BCBCD0`).
/// * `002F0BE0` DestroyRetailTypedGridRootDefault `002F0C51 -> 002F2630`: the entry retire cut
///   (`skylinevice_prim_texfamily_free` which 1) for every caller.
#[cfg(test)]
mod w2_09_census {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Arm {
        /// `01BC6540` key 0 -> `root_record` (admitted by return).
        ImmediateRoot,
        /// `01BC6540` key != 0 -> stock transient arm + `root_publish_bridge` (admitted by return).
        KeyedRoot,
        /// `01BCA490` over a key-0 native root -> `sampled_view` (admitted by return).
        NativeSampledView,
        /// View loop over the depth-pyramid root `01BC7B33`, which runs stock since phase 2
        /// (family 'world'): the root and its views reach this owner by their arguments.
        CompanionViews,
        /// Unreachable from the census caller (branch above).
        Unreachable,
        /// `002F2630` entry retire cut.
        RetireCut,
    }

    /// (ELF return word, sink, arm, root key, engine format).
    static ROWS: std::sync::LazyLock<Vec<(u32, u32, Arm, u32, u8)>> =
    std::sync::LazyLock::new(|| vec![
        (sv_core::sym!("PrimTexfamilySite0386C323") as u32, (sv_core::sym!("CreateRetailColorTargetBacking") as u32), Arm::KeyedRoot, 0x007A_007A, 0x1a),
        (sv_core::sym!("PrimTexfamilySite0386C3B8") as u32, (sv_core::sym!("CreateRetailColorTargetBacking") as u32), Arm::KeyedRoot, 0x007A_0067, 0x1a),
        (sv_core::sym!("PrimTexfamilySite0386C44D") as u32, (sv_core::sym!("CreateRetailColorTargetBacking") as u32), Arm::KeyedRoot, 0x007A_007A, 0x1a),
        (sv_core::sym!("PrimTexfamilySite0386C692") as u32, (sv_core::sym!("CreateRetailColorTargetBacking") as u32), Arm::ImmediateRoot, 0, 0x2a),
        (sv_core::sym!("PrimTexfamilySite0386C6FA") as u32, (sv_core::sym!("PrimTexfamilyEntriesSite3") as u32), Arm::NativeSampledView, 0, 0x2a),
        (sv_core::sym!("PrimTexfamilySite0386C775") as u32, (sv_core::sym!("CreateRetailColorTargetBacking") as u32), Arm::ImmediateRoot, 0, 0x2a),
        (sv_core::sym!("PrimTexfamilySite0386C7E5") as u32, (sv_core::sym!("PrimTexfamilyEntriesSite3") as u32), Arm::NativeSampledView, 0, 0x2a),
        (sv_core::sym!("PrimTexfamilySite0386CA7D") as u32, (sv_core::sym!("CreateRetailColorTargetBacking") as u32), Arm::KeyedRoot, 0x007A_0067, 0x36),
        (sv_core::sym!("PrimTexfamilySite0386CB12") as u32, (sv_core::sym!("CreateRetailColorTargetBacking") as u32), Arm::KeyedRoot, 0x007A_007A, 0x18),
        (sv_core::sym!("PrimTexfamilySite0386CBA9") as u32, (sv_core::sym!("CreateRetailColorTargetBacking") as u32), Arm::KeyedRoot, 0x007A_0067, 0x22),
        (sv_core::sym!("PrimTexfamilySite0386CC43") as u32, (sv_core::sym!("CreateRetailColorTargetBacking") as u32), Arm::KeyedRoot, 0x0067_0067, 0x22),
        (sv_core::sym!("PrimTexfamilySite0386CF2D") as u32, (sv_core::sym!("CreateRetailColorTargetBacking") as u32), Arm::ImmediateRoot, 0, 0x2a),
        (sv_core::sym!("PrimTexfamilySite0386CFAB") as u32, (sv_core::sym!("CreateRetailColorTargetBacking") as u32), Arm::KeyedRoot, 0x007A_0062, 0x2a),
        (sv_core::sym!("PrimTexfamilySite0386D029") as u32, (sv_core::sym!("CreateRetailColorTargetBacking") as u32), Arm::KeyedRoot, 0x007A_0062, 0x2a),
        (sv_core::sym!("PrimTexfamilySite0386D0BE") as u32, (sv_core::sym!("CreateRetailColorTargetBacking") as u32), Arm::KeyedRoot, 0x007A_0062, 0x31),
        (sv_core::sym!("PrimTexfamilySite01BC7BB7") as u32, (sv_core::sym!("PrimTexfamilyEntriesSite3") as u32), Arm::CompanionViews, 0, 0x29),
        (sv_core::sym!("PrimTexfamilySite01BC7BD2") as u32, (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), Arm::CompanionViews, 0, 0x29),
        (sv_core::sym!("PrimTexfamilySite08D4EAD3") as u32, (sv_core::sym!("PrimTexfamilyEntriesSite3") as u32), Arm::Unreachable, 0, 0),
        (sv_core::sym!("PrimTexfamilySite002F0C56") as u32, (sv_core::sym!("PrimTexfamilyRetiresSite41") as u32), Arm::RetireCut, 0, 0),
    ]);
    /// Return word of the depth-pyramid root call (`01BC7B33`), stock since phase 2.
    static COMPANION_ROOT_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("DepthPyramidCompanionPrepareSite18"));

    #[test]
    fn w2_09_rows_reach_their_shared_owner() {
        let image = 0x7_0000_0000usize;
        let mut seen = std::collections::BTreeSet::new();
        for &(ret, sink, arm, key, fmt) in ROWS.iter() {
            assert!(seen.insert(ret), "duplicate w2-09 return {ret:#010x}");
            match arm {
                Arm::ImmediateRoot | Arm::KeyedRoot | Arm::NativeSampledView => {
                    assert!(sink == (sv_core::sym!("CreateRetailColorTargetBacking") as u32) || sink == (sv_core::sym!("PrimTexfamilyEntriesSite3") as u32));
                    assert_eq!(arm == Arm::KeyedRoot, key != 0, "{ret:#010x}");
                    assert!(return_admitted(image, image + PE + ret as usize), "{ret:#010x} not admitted");
                    assert!(OWNER_FORMATS.contains(&fmt), "{ret:#010x} format {fmt:#x}");
                }
                Arm::CompanionViews => assert!(return_admitted(image, image + PE + ret as usize)
                    && ret > (*COMPANION_ROOT_RETURN as u32) && ret < (sv_core::sym!("DepthPyramidCompanionPrepareSite6") as u32)),
                Arm::Unreachable | Arm::RetireCut => {}
            }
        }
        // Phase 2: the companion arm is gone; the root call reaches the shared owner.
        assert!(return_admitted(image, image + PE + (*COMPANION_ROOT_RETURN as u32) as usize));
        assert_eq!(ROWS.len(), 19);
    }

    /// Formats of the rows above, all inside this owner's colour code set.
    const OWNER_FORMATS: &[u8] = &[0x18, 0x1a, 0x22, 0x2a, 0x31, 0x36];

    #[test]
    fn w2_09_key0_water_roots_and_views_lower() {
        // 64x64 stands in for the runtime water extent (`0386D1F0` / `0386D140`, halved).
        let d = Desc { w: 64, h: 64, cnt: 1, kind: 1, fmt: 0x2a, tile: 0xff, samples: 0, mips: 1, f11: 0, f13: 0 };
        assert!(desc_valid(&d) && !is_depth_class(&d) && !in_gate_set(d.fmt));
        assert!(engine_format_to_vk_mapped(d.fmt, 0).is_some());
        // Request `{2, 0, 15, 0, 0xFFF}`, type 0: the default 2D view of the root.
        assert!(vk_view_type(view_type_kind(&d, 0).0).is_some());
    }
}

// w2-06: BuildTrailMapShadowTargets (02750D50). Evidence, not runtime admission.
#[cfg(test)]
mod w2_06_trailmap {
    use super::*;

    #[derive(Clone, Copy)]
    enum Root {
        DoubleR8,      // 02750FD3 -> [0CDE6B00], texfamily, 4 mips
        BaseRg8,       // 02750EC9 -> [0CDE6AE8], texfamily, 8 mips
        BaseRg8Single, // 02750EF8 -> [0CDE6AF0], texfamily
        BaseRgba8,     // 02750F96 -> [0CDE6B10], texfamily
        KeyedRg8,      // 02750F2B -> [0CDE6AF8], keyedextra, key 000F000E
        ScratchR8,     // 027516BF / 027517CE / 02751CA2, texfamily, 64x64
        KeyedRgba16f,  // 02751A58 -> [0CDE7008], keyedtarget, key 0011000E
        QuarterRg16f,  // 02751B54 -> [0CDE7018], key zero -> texfamily
    }
    use Root::*;

    static SAMPLED: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PrimTexfamilyEntriesSite3"));
    static TEXTURE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("ConstructTextureViewOfExistingBacking"));

    // (ELF site, return, sink, backing provenance, base mip).
    static W2_06_SERVED: std::sync::LazyLock<Vec<(u32, u32, u32, Root, u32)>> =
    std::sync::LazyLock::new(|| vec![
        (sv_core::sym!("PrimTexfamilySite02751043") as u32, (sv_core::sym!("PrimTexfamilySite02751048") as u32), (*SAMPLED as u32), DoubleR8, 0),
        (sv_core::sym!("PrimTexfamilySite02751074") as u32, (sv_core::sym!("PrimTexfamilySite02751079") as u32), (*TEXTURE as u32), DoubleR8, 0),
        (sv_core::sym!("PrimTexfamilySite027510A9") as u32, (sv_core::sym!("PrimTexfamilySite027510AE") as u32), (*SAMPLED as u32), DoubleR8, 1),
        (sv_core::sym!("PrimTexfamilySite027510D3") as u32, (sv_core::sym!("PrimTexfamilySite027510D8") as u32), (*TEXTURE as u32), DoubleR8, 1),
        (sv_core::sym!("PrimTexfamilySite02751108") as u32, (sv_core::sym!("PrimTexfamilySite0275110D") as u32), (*SAMPLED as u32), DoubleR8, 2),
        (sv_core::sym!("PrimTexfamilySite02751132") as u32, (sv_core::sym!("PrimTexfamilySite02751137") as u32), (*TEXTURE as u32), DoubleR8, 2),
        (sv_core::sym!("PrimTexfamilySite02751167") as u32, (sv_core::sym!("PrimTexfamilySite0275116C") as u32), (*SAMPLED as u32), DoubleR8, 3),
        (sv_core::sym!("PrimTexfamilySite02751195") as u32, (sv_core::sym!("PrimTexfamilySite0275119A") as u32), (*TEXTURE as u32), DoubleR8, 3),
        (sv_core::sym!("PrimTexfamilySite027511E4") as u32, (sv_core::sym!("PrimTexfamilySite027511E9") as u32), (*SAMPLED as u32), BaseRg8, 0),
        (sv_core::sym!("PrimTexfamilySite02751215") as u32, (sv_core::sym!("PrimTexfamilySite0275121A") as u32), (*TEXTURE as u32), BaseRg8, 0),
        (sv_core::sym!("PrimTexfamilySite0275124A") as u32, (sv_core::sym!("PrimTexfamilySite0275124F") as u32), (*SAMPLED as u32), BaseRg8, 1),
        (sv_core::sym!("PrimTexfamilySite02751274") as u32, (sv_core::sym!("PrimTexfamilySite02751279") as u32), (*TEXTURE as u32), BaseRg8, 1),
        (sv_core::sym!("PrimTexfamilySite027512A9") as u32, (sv_core::sym!("PrimTexfamilySite027512AE") as u32), (*SAMPLED as u32), BaseRg8, 2),
        (sv_core::sym!("PrimTexfamilySite027512D3") as u32, (sv_core::sym!("PrimTexfamilySite027512D8") as u32), (*TEXTURE as u32), BaseRg8, 2),
        (sv_core::sym!("PrimTexfamilySite02751308") as u32, (sv_core::sym!("PrimTexfamilySite0275130D") as u32), (*SAMPLED as u32), BaseRg8, 3),
        (sv_core::sym!("PrimTexfamilySite02751332") as u32, (sv_core::sym!("PrimTexfamilySite02751337") as u32), (*TEXTURE as u32), BaseRg8, 3),
        (sv_core::sym!("PrimTexfamilySite02751367") as u32, (sv_core::sym!("PrimTexfamilySite0275136C") as u32), (*SAMPLED as u32), BaseRg8, 4),
        (sv_core::sym!("PrimTexfamilySite02751391") as u32, (sv_core::sym!("PrimTexfamilySite02751396") as u32), (*TEXTURE as u32), BaseRg8, 4),
        (sv_core::sym!("PrimTexfamilySite027513C6") as u32, (sv_core::sym!("PrimTexfamilySite027513CB") as u32), (*SAMPLED as u32), BaseRg8, 5),
        (sv_core::sym!("PrimTexfamilySite027513F0") as u32, (sv_core::sym!("PrimTexfamilySite027513F5") as u32), (*TEXTURE as u32), BaseRg8, 5),
        (sv_core::sym!("PrimTexfamilySite02751425") as u32, (sv_core::sym!("PrimTexfamilySite0275142A") as u32), (*SAMPLED as u32), BaseRg8, 6),
        (sv_core::sym!("PrimTexfamilySite0275144F") as u32, (sv_core::sym!("PrimTexfamilySite02751454") as u32), (*TEXTURE as u32), BaseRg8, 6),
        (sv_core::sym!("PrimTexfamilySite02751484") as u32, (sv_core::sym!("PrimTexfamilySite02751489") as u32), (*SAMPLED as u32), BaseRg8, 7),
        (sv_core::sym!("PrimTexfamilySite027514B2") as u32, (sv_core::sym!("PrimTexfamilySite027514B7") as u32), (*TEXTURE as u32), BaseRg8, 7),
        (sv_core::sym!("PrimTexfamilySite02751501") as u32, (sv_core::sym!("PrimTexfamilySite02751506") as u32), (*SAMPLED as u32), BaseRg8Single, 0),
        (sv_core::sym!("PrimTexfamilySite0275152F") as u32, (sv_core::sym!("PrimTexfamilySite02751534") as u32), (*TEXTURE as u32), BaseRg8Single, 0),
        (sv_core::sym!("PrimTexfamilySite0275157E") as u32, (sv_core::sym!("PrimTexfamilySite02751583") as u32), (*SAMPLED as u32), BaseRgba8, 0),
        (sv_core::sym!("PrimTexfamilySite027515AC") as u32, (sv_core::sym!("PrimTexfamilySite027515B1") as u32), (*TEXTURE as u32), BaseRgba8, 0),
        (sv_core::sym!("PrimTexfamilySite027515FB") as u32, (sv_core::sym!("PrimTexfamilySite02751600") as u32), (*SAMPLED as u32), KeyedRg8, 0),
        (sv_core::sym!("PrimTexfamilySite02751629") as u32, (sv_core::sym!("PrimTexfamilySite0275162E") as u32), (*TEXTURE as u32), KeyedRg8, 0),
        (sv_core::sym!("PrimTexfamilySite0275175F") as u32, (sv_core::sym!("PrimTexfamilySite02751764") as u32), (*TEXTURE as u32), ScratchR8, 0),
        (sv_core::sym!("PrimTexfamilySite02751866") as u32, (sv_core::sym!("PrimTexfamilySite0275186B") as u32), (*TEXTURE as u32), ScratchR8, 0),
        (sv_core::sym!("PrimTexfamilySite02751AAE") as u32, (sv_core::sym!("PrimTexfamilySite02751AB3") as u32), (*SAMPLED as u32), KeyedRgba16f, 0),
        (sv_core::sym!("PrimTexfamilySite02751ADC") as u32, (sv_core::sym!("PrimTexfamilySite02751AE1") as u32), (*TEXTURE as u32), KeyedRgba16f, 0),
        (sv_core::sym!("PrimTexfamilySite02751C25") as u32, (sv_core::sym!("PrimTexfamilySite02751C2A") as u32), (*SAMPLED as u32), QuarterRg16f, 0),
        (sv_core::sym!("PrimTexfamilySite02751C53") as u32, (sv_core::sym!("PrimTexfamilySite02751C58") as u32), (*TEXTURE as u32), QuarterRg16f, 0),
        (sv_core::sym!("PrimTexfamilySite02751D4A") as u32, (sv_core::sym!("PrimTexfamilySite02751D4F") as u32), (*TEXTURE as u32), ScratchR8, 0),
    ]);

    #[test]
    fn trailmap_shared_view_owners_keep_37_sites() {
        let image = 0x7_0000_0000usize;
        let mut last_site = 0;
        let mut counts = [0; 4]; // immediate sampled/texture, deferred sampled/texture
        for &(site, ret, sink, root, mip) in W2_06_SERVED.iter() {
            assert!(last_site < site);
            last_site = site;
            assert_eq!(site + 5, ret);
            let texture = match sink {
                s if s == (*SAMPLED as u32) => {
                    assert!(return_admitted(image, image + PE + ret as usize), "{ret:08X}");
                    false
                }
                s if s == (*TEXTURE as u32) => true, // immediate backing provenance, or the List10 queue
                _ => panic!("unexpected w2-06 sink {sink:08X}"),
            };
            // W=512 is the minimum configured side (09AAFCD0 * 09C7BD04).
            let (side, fmt, root_mips, f13, deferred) = match root {
                DoubleR8 => (1024, 0x3d, 4, 0x10, false),
                BaseRg8 => (512, 0x31, 8, 0, false),
                BaseRg8Single => (512, 0x31, 1, 0, false),
                BaseRgba8 => (512, 0x1c, 1, 0x10, false),
                KeyedRg8 => (512, 0x31, 1, 0, true),
                ScratchR8 => (64, 0x3d, 1, 0x10, false),
                KeyedRgba16f => (512, 0x0a, 1, 0x10, true),
                QuarterRg16f => (128, 0x22, 1, 0x10, false),
            };
            let d = Desc {
                w: side, h: side, cnt: 1, kind: 1, fmt, tile: 0xff, samples: 0,
                mips: root_mips, f11: 0, f13,
            };
            // 09AADB60 and the companion seed both select 2. The companion requests
            // 15 mips and inherits type; every backing there has exactly one mip.
            let mut r = ViewReq {
                w0: 2, first_mip: mip, mips: if matches!(root, ScratchR8) { 15 } else { 1 },
                first_layer: 0, layers: 0xfff, w5: 0, b24: 0,
                ty: if matches!(root, ScratchR8) { 0 } else { 4 }, fmt: 0,
            };
            assert!(desc_valid(&d) && !is_depth_class(&d));
            assert!(u32::from(root_mips) <= mip_chain(side.into(), side.into(), 1));
            let mapped = if deferred {
                sv_vkcore::vk_formats::sampled_recipe_format_to_vk(fmt, r.w0)
            } else {
                engine_format_to_vk_mapped(fmt, 0)
            }.unwrap();
            assert!(is_identity(mapped.swizzle), "w2-06 nonidentity row at {site:08X}");
            assert_eq!(vk_view_type(view_type_kind(&d, r.ty).0), Some(vk::ImageViewType::TYPE_2D));
            normalize_view_request(&d, &mut r);
            assert_eq!((r.first_mip, r.mips, r.first_layer, r.layers, r.fmt), (mip, 1, 0, 1, fmt));
            counts[(deferred as usize) * 2 + texture as usize] += 1;
        }
        assert_eq!(W2_06_SERVED.len(), 37);
        assert_eq!(counts, [15, 18, 2, 2]);
    }
}

// ---- w2-17 (wave-2 package w2-17): census pin, no admission change ----
/// Wave-2 package w2-17 (`target/census/wave2/pkg-w2-17.tsv`, 32 open sites). Every served row
/// reaches an existing caller-agnostic primitive owner; this table pins that so a later deny-list
/// entry, shape gate or owner removal that drops one of them back to the console path fails here.
/// Evidence: `target/wk-r62-w2-17/handoff.md` (private IDA copy of retail.i64, sha256 8864ed04...).
/// ELF VAs. `ret` is the stock return word (site + 5); for `02F3695B` (tail `jmp`) the constructor
/// sees the outer return `064D7EEC` instead.
#[cfg(test)]
mod w2_17_census {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Arm {
        /// `014C9990` flag 8 (`0x8`/`0x108`): prim_misc factory cut `014C9BB4` (native alias, any caller).
        Structured,
        /// `02F38DC0` named-scope shell: `attach_ps5_row180_named_scopes` graph row
        /// (outer return `064D7EEC`, hash `F87E20C3`, kind 2, policy 1, cell `0BEFBC68`).
        NamedScope,
        /// `02C1F370` shell `0CC56588`: `startup_seeded_uniform` (cut `02C1F3B7`, return `03113ECC`).
        SeededUniform,
        /// `01BCA490` over a stock transient (keyed) backing: return-gated texfamily replays stock,
        /// stock queues the record in `0E3D1F08` (no pool pop: `+0x10 != 1`), row-252 drain lowers it.
        DeferredSampledView,
        /// `01BC9780` over a transient backing: textureview entry -> stock queue `0E3D1F10`
        /// (pre-placement, row-252 drain) or `textureview_late` (post-placement).
        TransientTextureView,
        /// `01BC9780` over the `062C5FB0` root: key 0 -> texfamily `01BC7E10` native backing
        /// (via `0386A788`) -> `texture_view_of_native`; key != 0 -> keyedtarget `062C60C9` +
        /// transient view arm. Both caller-agnostic.
        NativeOrTransientView,
        /// `0386A650` -> `0386A676 call 0386A690`: keyedtarget `KEY650_OUTER_RETURNS` (`03864D36`).
        KeyedDepth650,
        /// `0386A690` key != 0 in `03869E00`: stock transient arm (`040D4180` CPU node) and the
        /// display-context owner publishes the native image at `03FD0D0D` (`startup_display_context`).
        DisplayContext,
        /// `040D4180` direct: CPU heap backing + tag-2 planner node; row-252 materialises natively.
        TransientNode,
        /// `01356D80`: rawview_pool array cut `0135712D` (every direct caller reaches it).
        RawViewArray,
        /// Not closed; see the handoff.
        Open,
    }
    use Arm::*;

    /// (site, return or 0 for open rows, sink, arm).
    static ROWS: std::sync::LazyLock<Vec<(u32, u32, u32, Arm)>> =
    std::sync::LazyLock::new(|| vec![
        (sv_core::sym!("PrimTexfamilySite022EDB77") as u32, 0, (sv_core::sym!("RecordResourceAccessBookkeeping") as u32), Open),
        (sv_core::sym!("Row180P4CensusAnchorsSite21") as u32, (sv_core::sym!("PrimTexfamilySite02F322E7") as u32), (sv_core::sym!("CreateRetailStructuredBufferWithEmbeddedView") as u32), Structured),
        (sv_core::sym!("Row180P4CensusAnchorsSite22") as u32, (sv_core::sym!("PrimTexfamilySite02F3232C") as u32), (sv_core::sym!("CreateRetailStructuredBufferWithEmbeddedView") as u32), Structured),
        (sv_core::sym!("Row180NamedScopesRow180NamedScopesSite69") as u32, (sv_core::sym!("PrimTexfamilySite02F36960") as u32), (sv_core::sym!("ConstructRetailNamedRecordRegistryShell") as u32), NamedScope),
        (sv_core::sym!("CallInitializeStage3SeededConstantBacking") as u32, (sv_core::sym!("SeededUniformProducerReturn") as u32), (sv_core::sym!("InitializeRetailCountStrideBufferBacking") as u32), SeededUniform),
        (sv_core::sym!("CallInitializeStage3Unseeded16ByteBacking") as u32, 0, (sv_core::sym!("InitializeRetailCountStrideBufferBacking") as u32), Open),
        (sv_core::sym!("PostgroupSitesSitesBySinkSite41") as u32, (sv_core::sym!("PrimTexfamilySite0330786D") as u32), (sv_core::sym!("CreateRetailStructuredBufferWithEmbeddedView") as u32), Structured),
        (sv_core::sym!("PrimTexfamilySite0386497A") as u32, (sv_core::sym!("PrimTexfamilySite0386497F") as u32), (sv_core::sym!("PrimTexfamilyEntriesSite3") as u32), DeferredSampledView),
        (sv_core::sym!("PrimTexfamilySite038649C8") as u32, (sv_core::sym!("PrimTexfamilySite038649CD") as u32), (sv_core::sym!("PrimTexfamilyEntriesSite3") as u32), DeferredSampledView),
        (sv_core::sym!("PrimTexfamilySite03864B53") as u32, (sv_core::sym!("PrimTexfamilySite03864B58") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), TransientTextureView),
        (sv_core::sym!("PrimTexfamilySite03864B96") as u32, (sv_core::sym!("PrimTexfamilySite03864B9B") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), TransientTextureView),
        (sv_core::sym!("PrimTexfamilySite03864BD9") as u32, (sv_core::sym!("PrimTexfamilySite03864BDE") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), TransientTextureView),
        (sv_core::sym!("PrimTexfamilySite03864C1C") as u32, (sv_core::sym!("PrimTexfamilySite03864C21") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), TransientTextureView),
        (sv_core::sym!("PrimTexfamilySite03864C5F") as u32, (sv_core::sym!("PrimTexfamilySite03864C64") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), TransientTextureView),
        (sv_core::sym!("PrimTexfamilySite03864CA2") as u32, (sv_core::sym!("PrimTexfamilySite03864CA7") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), TransientTextureView),
        (sv_core::sym!("PrimTexfamilySite03864CE5") as u32, (sv_core::sym!("PrimTexfamilySite03864CEA") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), TransientTextureView),
        (sv_core::sym!("Row180C26AnchorsAnchor20") as u32, (sv_core::sym!("PrimTexfamilySite03864D36") as u32), (sv_core::sym!("Row180PhG5AnchorsAnchor330") as u32), KeyedDepth650),
        (sv_core::sym!("CreateRetailC62DisplayFirstStripRoot") as u32, (sv_core::sym!("PrimTexfamilySite03869EAD") as u32), (sv_core::sym!("PrimKeyedtargetTexture") as u32), DisplayContext),
        (sv_core::sym!("CreateRetailC62DisplayFirstGridRoot") as u32, (sv_core::sym!("PrimTexfamilySite03869F00") as u32), (sv_core::sym!("PrimKeyedtargetTexture") as u32), DisplayContext),
        (sv_core::sym!("CreateRetailC62DisplaySecondGridRoot") as u32, (sv_core::sym!("PrimTexfamilySite03869F49") as u32), (sv_core::sym!("PrimKeyedtargetTexture") as u32), DisplayContext),
        (sv_core::sym!("CreateRetailC62DisplayFirstHalfExtentRoot") as u32, (sv_core::sym!("PrimTexfamilySite03869FBB") as u32), (sv_core::sym!("PrimKeyedtargetTexture") as u32), DisplayContext),
        (sv_core::sym!("CreateRetailC62DisplaySecondHalfExtentRoot") as u32, (sv_core::sym!("PrimTexfamilySite0386A00B") as u32), (sv_core::sym!("PrimKeyedtargetTexture") as u32), DisplayContext),
        (sv_core::sym!("CreateRetailC62DisplayPackedHalfExtentRoot") as u32, (sv_core::sym!("PrimTexfamilySite0386A05B") as u32), (sv_core::sym!("PrimKeyedtargetTexture") as u32), DisplayContext),
        (sv_core::sym!("PrimTexfamilySite0386F0AD") as u32, (sv_core::sym!("PrimTexfamilySite0386F0B2") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), TransientTextureView),
        (sv_core::sym!("PrimTexfamilySite0386F149") as u32, (sv_core::sym!("PrimTexfamilySite0386F14E") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), TransientTextureView),
        (sv_core::sym!("PrimTexfamilySite0386F1F3") as u32, (sv_core::sym!("PrimTexfamilySite0386F1F8") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), TransientTextureView),
        (sv_core::sym!("Row181RiverAnchorsSite10") as u32, (sv_core::sym!("PrimTexfamilySite062C6107") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), NativeOrTransientView),
        (sv_core::sym!("RawviewPoolAnchorsAnchor73") as u32, (sv_core::sym!("PrimTexfamilySite084E33AC") as u32), (sv_core::sym!("RawviewPoolMaskedBodySite30") as u32), RawViewArray),
        (sv_core::sym!("PrimTexfamilySite08D4E530") as u32, (sv_core::sym!("PrimTexfamilySite08D4E535") as u32), (sv_core::sym!("InitTransientTextureBackingNode") as u32), TransientNode),
        (sv_core::sym!("PrimTexfamilySite08D4E5A7") as u32, (sv_core::sym!("PrimTexfamilySite08D4E5AC") as u32), (sv_core::sym!("InitTransientTextureBackingNode") as u32), TransientNode),
        (sv_core::sym!("PrimTexfamilySite08D4E61B") as u32, (sv_core::sym!("PrimTexfamilySite08D4E620") as u32), (sv_core::sym!("InitTransientTextureBackingNode") as u32), TransientNode),
        (sv_core::sym!("PrimTexfamilySite08D4E71B") as u32, (sv_core::sym!("PrimTexfamilySite08D4E720") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), TransientTextureView),
    ]);

    #[test]
    fn w2_17_rows_reach_their_primitive_owner() {
        let image = 0x7_0000_0000usize;
        let mut seen = std::collections::BTreeSet::new();
        for &(site, ret, sink, arm) in ROWS.iter() {
            assert!(seen.insert(site), "w2-17 site {site:08X} twice");
            // Open rows carry no return constant: the census join treats a named return word as
            // owner evidence, so an unserved caller must not be spelled out here.
            assert_eq!(ret, if arm == Open { 0 } else { site + 5 }, "w2-17 {site:08X}");
            match arm {
                DeferredSampledView => {
                    assert_eq!(sink, (sv_core::sym!("PrimTexfamilyEntriesSite3") as u32));
                    // Return-gated: the texfamily entry must keep admitting it (STOCK then
                    // comes from `sampled_view` declining a non-native backing).
                    assert!(return_admitted(image, image + PE + ret as usize), "{ret:08X} not admitted");
                }
                TransientTextureView | NativeOrTransientView => assert_eq!(sink, (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32)),
                TransientNode => assert_eq!(sink, (sv_core::sym!("InitTransientTextureBackingNode") as u32)),
                DisplayContext => assert_eq!(sink, (sv_core::sym!("PrimKeyedtargetTexture") as u32)),
                KeyedDepth650 => assert_eq!(sink, (sv_core::sym!("Row180PhG5AnchorsAnchor330") as u32)),
                Structured => assert_eq!(sink, (sv_core::sym!("CreateRetailStructuredBufferWithEmbeddedView") as u32)),
                SeededUniform => assert_eq!(sink, (sv_core::sym!("InitializeRetailCountStrideBufferBacking") as u32)),
                NamedScope => assert_eq!(sink, (sv_core::sym!("ConstructRetailNamedRecordRegistryShell") as u32)),
                RawViewArray => assert_eq!(sink, (sv_core::sym!("RawviewPoolMaskedBodySite30") as u32)),
                Open => {}
            }
        }
        // 062C5FB0 key 0: 0386A690's colour arm reaches 01BC7E10 with return 0386A788; that
        // generic (non-standalone) caller must stay admitted for the native immediate view.
        assert!(return_admitted(image, image + PE + (*STANDALONE_BACKING_RETURN)));
        assert_eq!(ROWS.len(), 32);
        assert_eq!(ROWS.iter().filter(|r| r.3 == Open).count(), 2);
    }
}
// ---- end w2-17 ----

// ---- w2-13: wave-2 package w2-13 (menu-ui, post-group, rows 183/252) ----
// Rows of `target/census/wave2/pkg-w2-13.tsv` that an existing caller-agnostic owner already serves.
// No admission change and no per-callsite arm. The table pins the static census so that a later
// deny-list entry, shape gate or cut move that drops one of these callers back to the console path
// fails a test. Evidence: `target/wk-r62-w2-13/handoff.md` (private IDA copy, input sha256 8864ed04...).
// ELF VAs throughout. The open rows of the package are listed in the handoff only, without hex
// constants, so the census join keeps them open.
#[cfg(test)]
mod w2_13_served {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Owner {
        /// `01BC6540` key 0: generic `return_admitted` -> `root_record` (native backing + root).
        RootRecord,
        /// `01BC6540` key != 0: stock transient arm + keyedtarget `root_publish_bridge` (`return_admitted`).
        KeyedRootBridge,
        /// `01BC6540` whose key is 0 or keyed by cascade index (`01BC63C8` cmovz): either arm above.
        RootEither,
        /// `01BC9780` textureview entry: native immediate -> `texture_view_of_native`, row-252 placed
        /// transient -> LATE, unplaced transient -> stock CPU record queued in `0E3D1F10`.
        TextureViewEntry,
        /// `01BCBCD0` generic `return_admitted` -> `cpu_seed` (PNG pixels, flag 8 inline view).
        TextureBackingSeed,
        /// Inside `01BC5CB0`; the row-179 luminance arm at `01BC5E6A` serves its only caller and
        /// resumes at `01BC5EEC`, past the view call (native) or traps (guard).
        LuminanceArm,
        /// `014C9990` flag 8: the `014C9BB4` structured-view cut (`prim_misc`, every caller).
        StructuredFactoryCut,
        /// `01BCBAB0` entry (texfamily `release_guard` at +0xA, rawview retire hook).
        ReleaseEntry,
        /// `08521AA0` entry (rawview retire hook, textureview_late, poolviews).
        DeferredDestroyEntry,
        /// `011F7180` entry (`skylinevice_command_span`, dispatch by entry, never by caller).
        RolloverEntry,
        /// `0006E830` entry (`skylinevice_reader_draw` OP_DRAW_AUTO).
        DrawAutoEntry,
        /// `01989580` entry (reader choke SELECT).
        SelectEntry,
        /// `08517340` reached only from `08530B9E`, inside the row-252 planner cut
        /// `0852FEF2..08530BC3` (native placement, or INT 41/UD2; never the stock final-view drain).
        Row252Placement,
    }
    use Owner::*;

    /// (site, return, sink, owner).
    static SERVED: std::sync::LazyLock<Vec<(u32, u32, u32, Owner)>> =
    std::sync::LazyLock::new(|| vec![
        (sv_core::sym!("PrimTexfamilySite01967F26") as u32, (sv_core::sym!("PrimTexfamilySite01967F2B") as u32), (sv_core::sym!("RolloverRendererCommandContext") as u32), RolloverEntry),
        (sv_core::sym!("PrimTexfamilySite01967FDA") as u32, (sv_core::sym!("PrimTexfamilySite01967FDF") as u32), (sv_core::sym!("RolloverRendererCommandContext") as u32), RolloverEntry),
        (sv_core::sym!("PrimTexfamilySite0196808A") as u32, (sv_core::sym!("PrimTexfamilySite0196808F") as u32), (sv_core::sym!("RolloverRendererCommandContext") as u32), RolloverEntry),
        (sv_core::sym!("PrimTexfamilySite01BC5EDD") as u32, (sv_core::sym!("PrimTexfamilySite01BC5EE2") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), LuminanceArm),
        (sv_core::sym!("PrimTexfamilySite01BC60FD") as u32, (sv_core::sym!("PrimTexfamilySite01BC6102") as u32), (sv_core::sym!("CreateRetailColorTargetBacking") as u32), RootRecord),
        (sv_core::sym!("PrimTexfamilySite01BC6160") as u32, (sv_core::sym!("PrimTexfamilySite01BC6165") as u32), (sv_core::sym!("CreateRetailColorTargetBacking") as u32), KeyedRootBridge),
        (sv_core::sym!("PrimTexfamilySite01BC61C1") as u32, (sv_core::sym!("PrimTexfamilySite01BC61C6") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), TextureViewEntry),
        (sv_core::sym!("PrimTexfamilySite01BC61F2") as u32, (sv_core::sym!("PrimTexfamilySite01BC61F7") as u32), (sv_core::sym!("CreateRetailColorTargetBacking") as u32), KeyedRootBridge),
        (sv_core::sym!("PrimTexfamilySite01BC6253") as u32, (sv_core::sym!("PrimTexfamilySite01BC6258") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), TextureViewEntry),
        (sv_core::sym!("PrimTexfamilySite01BC628C") as u32, (sv_core::sym!("PrimTexfamilySite01BC6291") as u32), (sv_core::sym!("CreateRetailColorTargetBacking") as u32), KeyedRootBridge),
        (sv_core::sym!("PrimTexfamilySite01BC62ED") as u32, (sv_core::sym!("PrimTexfamilySite01BC62F2") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), TextureViewEntry),
        (sv_core::sym!("PrimTexfamilySite01BC631E") as u32, (sv_core::sym!("PrimTexfamilySite01BC6323") as u32), (sv_core::sym!("CreateRetailColorTargetBacking") as u32), KeyedRootBridge),
        (sv_core::sym!("PrimTexfamilySite01BC637F") as u32, (sv_core::sym!("PrimTexfamilySite01BC6384") as u32), (sv_core::sym!("ConstructTextureViewOfExistingBacking") as u32), TextureViewEntry),
        (sv_core::sym!("PrimTexfamilySite01BC63F8") as u32, (sv_core::sym!("PrimTexfamilySite01BC63FD") as u32), (sv_core::sym!("CreateRetailColorTargetBacking") as u32), RootEither),
        (sv_core::sym!("PrimTexfamilySite01BC644C") as u32, (sv_core::sym!("PrimTexfamilySite01BC6451") as u32), (sv_core::sym!("CreateRetailColorTargetBacking") as u32), RootRecord),
        (sv_core::sym!("PrimTexfamilySite02BC0C3A") as u32, (sv_core::sym!("PrimTexfamilySite02BC0C3F") as u32), (sv_core::sym!("CreateRetailStructuredBufferWithEmbeddedView") as u32), StructuredFactoryCut),
        (sv_core::sym!("PostgroupSitesSitesBySinkSite45") as u32, (sv_core::sym!("PrimTexfamilySite041E47D8") as u32), (sv_core::sym!("CreateRetailTextureBacking") as u32), TextureBackingSeed),
        (sv_core::sym!("PrimTexfamilySite0449907D") as u32, (sv_core::sym!("PrimTexfamilySite04499082") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), ReleaseEntry),
        (sv_core::sym!("PrimTexfamilySite04499507") as u32, (sv_core::sym!("PrimTexfamilySite0449950C") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), DeferredDestroyEntry),
        (sv_core::sym!("PrimTexfamilySite0647FA64") as u32, (sv_core::sym!("PrimTexfamilySite0647FA69") as u32), (sv_core::sym!("RendererDrawAuto") as u32), DrawAutoEntry),
        (sv_core::sym!("PrimTexfamilySite0647FCEC") as u32, (sv_core::sym!("PrimTexfamilySite0647FCF1") as u32), (sv_core::sym!("RolloverRendererCommandContext") as u32), RolloverEntry),
        (sv_core::sym!("PrimTexfamilySite06493EE9") as u32, (sv_core::sym!("PrimTexfamilySite06493EEE") as u32), (sv_core::sym!("PrepareSelectedRenderTargets") as u32), SelectEntry),
        (sv_core::sym!("PrimTexfamilySite064951A0") as u32, (sv_core::sym!("PrimTexfamilySite064951A5") as u32), (sv_core::sym!("RendererDrawAuto") as u32), DrawAutoEntry),
        (sv_core::sym!("PrimTexfamilySite06495412") as u32, (sv_core::sym!("PrimTexfamilySite06495417") as u32), (sv_core::sym!("RolloverRendererCommandContext") as u32), RolloverEntry),
        (sv_core::sym!("PrimTexfamilySite08517478") as u32, (sv_core::sym!("PrimTexfamilySite0851747F") as u32), (sv_core::sym!("BuildColorTargetViewDescriptor") as u32), Row252Placement),
    ]);

    /// `01BC6090` description (`01BC60CC..01BC60E9`): 256x256, 1 layer, kind 1 (2D), tile 0xFF,
    /// 1 mip, f13 0x10; only the format byte (`+7`) changes per call. (return, key-0 format).
    static KEY0_ROOTS: std::sync::LazyLock<Vec<(u32, u8)>> =
    std::sync::LazyLock::new(|| vec![(sv_core::sym!("PrimTexfamilySite01BC6102") as u32, 0x10), (sv_core::sym!("PrimTexfamilySite01BC63FD") as u32, 0x22), (sv_core::sym!("PrimTexfamilySite01BC6451") as u32, 0x36)]);
    /// Keyed (0x80005 / 0x280004 / 0x310004) roots and the format their four views read back.
    static KEYED_ROOTS: std::sync::LazyLock<Vec<(u32, u8)>> =
    std::sync::LazyLock::new(|| vec![
        (sv_core::sym!("PrimTexfamilySite01BC6165") as u32, 0x22), (sv_core::sym!("PrimTexfamilySite01BC61F7") as u32, 0x22), (sv_core::sym!("PrimTexfamilySite01BC6291") as u32, 0x0a), (sv_core::sym!("PrimTexfamilySite01BC6323") as u32, 0x0a), (sv_core::sym!("PrimTexfamilySite01BC63FD") as u32, 0x22),
    ]);

    fn water_desc(fmt: u8) -> Desc {
        Desc { w: 256, h: 256, cnt: 1, kind: 1, fmt, tile: 0xff, samples: 0, mips: 1, f11: 0, f13: 0x10 }
    }

    #[test]
    fn served_rows_are_unique_and_follow_their_call() {
        assert_eq!(SERVED.len(), 25);
        assert!(SERVED.windows(2).all(|w| w[0].0 < w[1].0));
        for &(site, ret, _, owner) in SERVED.iter() {
            // 08517478 is the 7-byte RIP load of RendererResourceRegistry; every other row a near call.
            let len = if owner == Row252Placement { 7 } else { 5 };
            assert_eq!(ret, site + len, "{site:08X}");
        }
    }

    #[test]
    fn return_gated_rows_reach_the_generic_primitive_arm() {
        let image = 0x7_0000_0000usize;
        for &(_, ret, sink, owner) in SERVED.iter() {
            if ![(sv_core::sym!("CreateRetailColorTargetBacking") as u32), (sv_core::sym!("CreateRetailTextureBacking") as u32)].contains(&sink) {
                continue;
            }
            assert!(return_admitted(image, image + PE + ret as usize), "{ret:08X} not admitted");
            assert!(EXISTING_ARM_RETURNS.binary_search(&ret).is_err(), "{ret:08X} is an existing arm");
            if sink == (sv_core::sym!("CreateRetailTextureBacking") as u32) {
                // Not a borrowed/frame/curve/wind producer: the generic `cpu_seed` arm owns it.
                let ret = ret as usize;
                assert_eq!(owner, TextureBackingSeed);
                assert!(!is_borrowed_texture_caller(ret) && ret != (*FRAME_TEXTURE_RETURN));
            }
        }
        // The luminance arm's own returns keep precedence over the primitive (01BC5E6A / 01BC600E).
        for ret in [(sv_core::sym!("PrimTexfamilySite01BC5E6F") as u32), (sv_core::sym!("PrimTexfamilySite01BC6013") as u32)] {
            assert!(EXISTING_ARM_RETURNS.binary_search(&ret).is_ok());
        }
    }

    #[test]
    fn water_roots_lower_and_their_views_skip_the_depth_branch() {
        for &(ret, fmt) in KEY0_ROOTS.iter() {
            let d = water_desc(fmt);
            assert!(desc_valid(&d) && !is_depth_class(&d) && !in_gate_set(fmt), "{ret:08X}");
            assert!(engine_format_to_vk_mapped(fmt, 0).is_some(), "{ret:08X} format {fmt:#x}");
            // 01BC9700 default alias (request type 0) of the root.
            assert!(vk_view_type(view_type_kind(&d, 0).0).is_some(), "{ret:08X}");
        }
        for &(ret, fmt) in KEYED_ROOTS.iter() {
            assert!(sv_vkcore::vk_formats::engine_format_to_vk(fmt, 0).is_some(), "{ret:08X} format {fmt:#x}");
            // 01BC6191..01BC61B3 (and the three copies): bit test 0x80010000100000 or 0x76 sets the
            // depth request byte. Neither water format is in that set.
            assert!(!in_gate_set(fmt), "{ret:08X}");
        }
        let both: Vec<u32> = KEY0_ROOTS.iter().chain(KEYED_ROOTS.iter()).map(|r| r.0).collect();
        for &(_, ret, sink, owner) in SERVED.iter() {
            if sink == (sv_core::sym!("CreateRetailColorTargetBacking") as u32) {
                assert!(both.contains(&ret), "{ret:08X} has no recorded shape ({owner:?})");
            }
        }
    }

    #[test]
    fn upstream_cuts_cover_their_interior_rows() {
        // Luminance arm 01BC5E6A rejoins 01BC5EEC: the view call 01BC5EDD is inside the skipped span.
        assert!(((sv_core::sym!("Row179LuminancePyramidRow179LuminancePyramidAnchor1") as u32)..(sv_core::sym!("Row179LuminancePyramidRow179LuminancePyramidSite2") as u32)).contains(&(sv_core::sym!("PrimTexfamilySite01BC5EDD") as u32)));
        // Row-252 planner cut 0852FEF2 rejoins 08530BC3; the only call into 08517340 from the drain
        // (08530B9E) is inside it, and the empty-pool branch 0852FE83 jumps past 08530BC3.
        assert!(((sv_core::sym!("renderer_call_plan_transient_resources") as u32)..(sv_core::sym!("Row252PlacementRejoin") as u32)).contains(&(sv_core::sym!("BuildRetailDeferredColorAttachment") as u32)));
        assert!(sv_core::sym!("PrimTexfamilySite0852FE89") as u32 + 0xD4C > (sv_core::sym!("Row252PlacementRejoin") as u32));
    }

    #[test]
    fn startup_texture_png_seed_is_one_tight_subresource() {
        // 041E4795..041E47CE: cfg {[img+18h] pixels, [img+24h] span, 0, 0, 0} (the qword at +1Dh
        // stores zero), flags 8, tag 0, existing 0. The loader 085465D0 sizes the span with 03881430
        // (linear). Representative RGBA8 extent; the real extent is the PNG's.
        let d = Desc { w: 64, h: 32, cnt: 1, kind: 1, fmt: 0x1c, tile: 0, samples: 0, mips: 1, f11: 0, f13: 0 };
        assert_eq!(seed_contract(&d, [0x1000, 64 * 32 * 4, 0, 0, 0], 32), Seed::Pixels((0x1000, 64 * 32 * 4)));
    }
}
// ---- end w2-13 ----

#[cfg(all(test, feature = "fixture-support"))]
#[path = "startup_prim_texfamily_sf_tests.rs"]
mod r78_scaleform_targets;

#[cfg(all(test, feature = "fixture-support"))]
#[path = "entity_assets_texture_tests.rs"]
mod entity_assets_texture_tests;

#[cfg(test)]
#[path = "streamed_resource_tests.rs"]
mod streamed_resource_tests;

#[cfg(all(test, feature = "fixture-support"))]
#[test]
fn streamed_view_solid_cube_uses_the_same_block_and_retires_with_generation() {
    use crate::{startup_reader_chokes::resolve_sampled_shape, test_device};
    let _serial = test_device::serial();
    test_device::register();
    let gpu = test_device::dev();
    let image = 0x5701_9200;
    let shell = [0usize; 24];
    let backing = shell.as_ptr() as usize;
    let record = backing + 0x60;
    let desc = Desc { w: 4, h: 4, cnt: 1, kind: 1, fmt: 77, tile: 5, samples: 0, mips: 1, f11: 0, f13: 0 };
    let img = make_sampled_image_on_device(&gpu.instance, gpu.physical, &gpu.device, &desc,
        vk::Format::BC3_UNORM_BLOCK, vk::ComponentMapping::default()).unwrap().unwrap();
    let native = Arc::new(NativeBacking { image: Arc::new(img), desc, generation: 1, clear: [0.0; 4] });
    let block = [255, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, 0];
    publish_solid_cube(image, &native, &block, |_, dst, first, levels, whole| {
        assert_eq!((dst.layers, first, levels.len(), whole), (6, 0, 1, true));
        assert_eq!(levels[0], [255, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, 0].repeat(6));
        Ok(())
    }).unwrap();
    streamed_register_view(image, backing, record, &desc, None);
    streamed_publish(image, backing, native.clone(), StreamedState {
        valid: true, dropped_levels: 0, uploaded_from: 0, uploads: 1, view: vk::ImageView::null(),
    });
    let cube = Arc::downgrade(&native.image.solid_cube.get().unwrap().0);
    let resolve = |request| resolve_sampled_shape(image, record, request).unwrap().unwrap();
    let (held, ty) = resolve(true);
    assert_eq!(ty, Some(vk::ImageViewType::CUBE));
    assert_eq!(resolve(false).1, Some(vk::ImageViewType::TYPE_2D));
    assert!(invalidate_streamed_content(image, backing));
    retire_backing(image, backing);
    drop(native);
    assert!(cube.upgrade().is_some());
    drop(held);
    assert!(cube.upgrade().is_none());
}

#[cfg(all(test, feature = "fixture-support"))]
#[test]
fn streamed_view_type_follows_the_cached_suffix_and_its_generation() {
    use crate::startup_reader_chokes::{NativeBinding, resolve_binding_with_view_type};
    use crate::test_device;

    let _serial = test_device::serial();
    test_device::register();
    let gpu = test_device::dev();
    let image = 0x5701_9000;
    let shell = [0usize; 24];
    let backing = shell.as_ptr() as usize;
    let record = backing + 0x60;
    let desc = Desc { w: 64, h: 64, cnt: 32, kind: 1, fmt: 0x62, tile: 5, samples: 0, mips: 7, f11: 0, f13: 0 };
    let img = make_sampled_image_on_device(
        &gpu.instance, gpu.physical, &gpu.device, &desc, vk::Format::BC7_UNORM_BLOCK, vk::ComponentMapping::default(),
    ).unwrap().expect("BC7 array");
    let native = Arc::new(NativeBacking { image: Arc::new(img), desc, generation: 1, clear: [0.0; 4] });
    let state = StreamedState {
        valid: true, dropped_levels: 1, uploaded_from: 2, uploads: 1, view: vk::ImageView::null(),
    };
    streamed_register_view(image, backing, record, &desc, None);
    streamed_publish(image, backing, native.clone(), state);
    assert_eq!(view_type_of(image, record), None);
    let resolve = || {
        let (binding, ty) = resolve_binding_with_view_type(image, record).unwrap().expect("resident stream");
        assert_eq!(ty, Some(vk::ImageViewType::TYPE_2D_ARRAY));
        let NativeBinding::Image { owner, view, range, .. } = binding else { panic!("expected image") };
        assert_eq!(owner, STREAMED_OWNER);
        assert_eq!((range.base_mip_level, range.level_count, range.layer_count), (2, 5, 32));
        view
    };
    let view = resolve();
    assert_eq!(resolve(), view);
    assert_eq!(native.image.streamed_sampled_views.lock().unwrap().len(), 1);
    let (entry, snapshot) = streamed_binding_snapshot(image, record).unwrap();
    assert!(invalidate_streamed_content(image, backing));
    streamed_register_view(image, backing, record, &PlaceholderShape::D2.desc(), None);
    let (held, ty) = streamed_binding_finish_typed(image, entry, snapshot, false).unwrap().unwrap();
    assert_eq!((held.view, ty), (view, vk::ImageViewType::TYPE_2D_ARRAY));
    assert!(Arc::ptr_eq(&held.image, &native.image));
    retire_backing(image, backing);
    assert!(streamed_binding_snapshot(image, record).is_none());
}

#[cfg(test)]
mod aux_flag_tests {
    use super::*;

    #[test]
    fn embedded_aux_record_has_no_separate_block_bit() {
        // Mirrors build_backing's embedded-record write at backing+96: +0x10 = flags, then low byte = tk.
        let mut backing = [0u8; 128];
        let p = backing.as_mut_ptr() as usize;
        let rec = p + 96;
        unsafe {
            wr::<u16>(rec + 16, EMBEDDED_AUX_FLAGS);
            wr::<u8>(rec + 16, 0x11);
            assert_eq!(rd::<u8>(rec + 0x11) & 2, 0);
            assert_eq!(rd::<u8>(rec + 0x11), 0);
            assert_eq!(rd::<u8>(rec + 0x10), 0x11);
        }
        assert_eq!(EMBEDDED_AUX_FLAGS, 20);
    }

    #[test]
    fn separately_allocated_view_record_keeps_stock_seed() {
        assert_eq!(separate_view_flags(false), 0x0214);
        assert_eq!(separate_view_flags(true), 0x0314);
        assert_eq!(separate_view_flags(false) >> 8 & 2, 2);
        assert_eq!(separate_view_flags(true) >> 8 & 2, 2);
    }
}

#[cfg(test)]
mod decoration_owner_texture_tests {
    use super::*;

    /// `sub_64A02C0` call sites of `08D4E930` (+5 = return words into the caller).
    const CALL_SITES: [usize; 5] = [0x064A_0893, 0x064A_09F0, 0x064A_0B57, 0x064A_0CBE, 0x064A_0E1D];

    fn desc(fmt: u8, size: u16) -> Desc {
        Desc { w: size, h: size, cnt: 1, kind: 1, fmt, tile: 0xFF, samples: 0,
            mips: size.trailing_zeros() as u8 + 1, f11: 0, f13: 0 }
    }

    #[test]
    fn class_and_bit_lower_to_bc_vulkan_formats() {
        use vk::Format as F;
        let cases = [
            (0, 0, 0x47, F::BC1_RGBA_UNORM_BLOCK), (0, 1, 0x48, F::BC1_RGBA_SRGB_BLOCK),
            (1, 0, 0x4D, F::BC3_UNORM_BLOCK), (1, 1, 0x4E, F::BC3_SRGB_BLOCK),
            (2, 0, 0x53, F::BC5_UNORM_BLOCK), (3, 0, 0x62, F::BC7_UNORM_BLOCK),
            (3, 1, 0x63, F::BC7_SRGB_BLOCK),
        ];
        for (class, bit, fmt, vkf) in cases {
            assert_eq!(decoration_class_format(class, bit), Some(fmt));
            assert!(decoration_owner_texture_desc(&desc(fmt, 256)), "{fmt:#x}");
            assert_eq!(sv_vkcore::vk_formats::engine_format_to_vk(fmt, 0).unwrap().format, vkf);
        }
        assert_eq!(decoration_class_format(4, 0), None);
    }

    #[test]
    fn mips_follow_the_size_and_shape_is_square_2d_bc() {
        assert_eq!(desc(0x47, 256).mips, 9);
        assert_eq!(desc(0x62, 4).mips, 3);
        assert!(decoration_owner_texture_desc(&desc(0x47, 1024)));
        assert!(!decoration_owner_texture_desc(&Desc { h: 128, ..desc(0x47, 256) }));
        assert!(!decoration_owner_texture_desc(&Desc { cnt: 6, ..desc(0x47, 256) }));
        assert!(!decoration_owner_texture_desc(&Desc { kind: 2, ..desc(0x47, 256) }));
        assert!(!decoration_owner_texture_desc(&Desc { samples: 1, ..desc(0x47, 256) }));
        assert!(!decoration_owner_texture_desc(&Desc { mips: 0, ..desc(0x47, 256) }));
        assert!(!decoration_owner_texture_desc(&desc(0x1c, 256)), "not a BC layer format");
        assert!(!decoration_owner_texture_desc(&desc(0x47, 100)), "not a power of two");
    }

    #[test]
    fn only_the_backing_call_inside_08d4e930_is_admitted() {
        let ret = *DECORATION_OWNER_TEXTURE_RETURN;
        assert_eq!(ret, 0x08D4_E9FD);
        assert!(ret != 0 && ret != sv_core::sym!("PrimTexfamilyFrameTextureReturn"));
        // The five producers are 5-byte calls of 08D4E930 whose return words are not this word.
        for site in CALL_SITES {
            assert_ne!(site + 5, ret);
        }
        let anchors = [sv_core::sym!("PrimTexfamilyBorrowedCfgAnchorsAnchor33"), sv_core::sym!("PrimTexfamilyBorrowedCfgAnchorsAnchor34"),
            sv_core::sym!("PrimTexfamilyBorrowedCfgAnchorsAnchor35"), sv_core::sym!("PrimTexfamilyBorrowedCfgAnchorsAnchor36"),
            sv_core::sym!("PrimTexfamilyBorrowedCfgAnchorsAnchor37")];
        assert_eq!(anchors.map(|a| a as usize), CALL_SITES);
        // The hook sees 08D4E9FD; the shared-owner fallbacks stay on their original predicate.
        assert!(is_borrowed_texture_caller(ret));
        assert!(!is_borrowed_texture_caller(ret + 5));
    }
}

#[cfg(test)]
mod placeholder_tests {
    use super::*;

    #[test]
    fn checkerboard_is_opaque_magenta_and_black_in_cells() {
        let (edge, cell) = (PLACEHOLDER_EDGE, PLACEHOLDER_CELL);
        let texels = placeholder_checkerboard(edge, cell, 1);
        assert_eq!(texels.len() as u32, edge * edge * 4);
        let at = |x: u32, y: u32| -> [u8; 4] { texels[((y * edge + x) * 4) as usize..][..4].try_into().unwrap() };
        assert_eq!(at(0, 0), [0xFF, 0, 0xFF, 0xFF]);
        assert_eq!(at(cell - 1, cell - 1), [0xFF, 0, 0xFF, 0xFF]);
        assert_eq!(at(cell, 0), [0, 0, 0, 0xFF]);
        assert_eq!(at(0, cell), [0, 0, 0, 0xFF]);
        assert_eq!(at(cell, cell), [0xFF, 0, 0xFF, 0xFF]);
        assert!(texels.chunks_exact(4).all(|t| t[3] == 0xFF && t[1] == 0 && t[0] == t[2]));
        // Slices (faces, layers, depth) alternate per cell as well.
        let volume = placeholder_checkerboard(edge, cell, edge);
        assert_eq!(volume.len() as u32, edge * edge * edge * 4);
        assert_eq!(&volume[(cell * edge * edge * 4) as usize..][..4], &[0, 0, 0, 0xFF]);
    }

    #[test]
    fn placeholder_descriptions_match_their_view_shape() {
        use PlaceholderShape as S;
        for shape in [S::D2, S::D2Array, S::Cube, S::D3] {
            let d = shape.desc();
            assert!(desc_valid(&d), "{shape:?}");
            assert_eq!((d.w as u32, d.h as u32, d.mips, d.fmt), (PLACEHOLDER_EDGE, PLACEHOLDER_EDGE, 1, 0x1c));
        }
        assert_eq!(S::of(&S::Cube.desc()), Some(S::Cube));
        assert_eq!(S::of(&S::D3.desc()), Some(S::D3));
        assert_eq!(S::of(&S::D2.desc()), Some(S::D2));
        assert_eq!(S::Cube.view_type(), vk::ImageViewType::CUBE);
        assert_eq!(S::D2Array.view_type(), vk::ImageViewType::TYPE_2D_ARRAY);
        // Multisampled and 1D descriptions have no streamed view shape.
        assert_eq!(S::of(&Desc { samples: 2, ..S::D2.desc() }), None);
        assert_eq!(S::of(&Desc { kind: 0, ..S::D2.desc() }), None);
    }

    /// The three placeholder images and their sampled views on a real device, under the
    /// validation layer when installed: 2D (with 2D and 2D-array views), cube, 3D.
    #[cfg(feature = "fixture-support")]
    #[test]
    fn placeholder_images_and_views_create_without_validation_messages() {
        use crate::test_device;
        use std::sync::atomic::Ordering as O;
        let gpu = test_device::dev();
        let before = test_device::MESSAGES.load(O::SeqCst);
        for shape in [PlaceholderShape::D2, PlaceholderShape::D2Array, PlaceholderShape::Cube, PlaceholderShape::D3] {
            let native = make_sampled_image_on_device(
                &gpu.instance, gpu.physical, &gpu.device, &shape.desc(), vk::Format::R8G8B8A8_UNORM, vk::ComponentMapping::default(),
            )
            .unwrap()
            .unwrap_or_else(|why| panic!("{shape:?}: {why}"));
            let expect = match shape {
                PlaceholderShape::Cube => (6, 1, true),
                PlaceholderShape::D3 => (1, PLACEHOLDER_EDGE, false),
                _ => (1, 1, false),
            };
            assert_eq!((native.layers, native.extent.depth, native.cube_compatible), expect, "{shape:?}");
            let range = ViewRange { view_type: shape.view_type(), first_mip: 0, mips: 1, first_layer: 0, layers: native.layers };
            let (view, _) = make_view(&native, range, Role::Sampled, None).unwrap().expect("view");
            assert_ne!(view, vk::ImageView::null());
            let slices = native.layers * native.extent.depth;
            assert_eq!(placeholder_checkerboard(PLACEHOLDER_EDGE, PLACEHOLDER_CELL, slices).len() as u32, PLACEHOLDER_EDGE * PLACEHOLDER_EDGE * slices * 4);
            drop(native); // views, image and memory are released with the last lease
        }
        // A served cube (t1333i 64x64x6 BC7, 7 levels) and its cube view.
        let cube = Desc { w: 64, h: 64, cnt: 6, kind: 2, fmt: 0x62, tile: 5, samples: 0, mips: 7, f11: 0, f13: 0 };
        let native = make_sampled_image_on_device(&gpu.instance, gpu.physical, &gpu.device, &cube, vk::Format::BC7_UNORM_BLOCK, vk::ComponentMapping::default())
            .unwrap()
            .unwrap();
        let range = ViewRange { view_type: vk::ImageViewType::CUBE, first_mip: 2, mips: 5, first_layer: 0, layers: 6 };
        assert!(make_view(&native, range, Role::Sampled, None).unwrap().is_some());
        drop(native);
        eprintln!("placeholder fixture: validation layer active = {}", gpu.validation);
        if gpu.validation {
            assert_eq!(test_device::MESSAGES.load(O::SeqCst), before, "validation messages");
        }
    }
}
