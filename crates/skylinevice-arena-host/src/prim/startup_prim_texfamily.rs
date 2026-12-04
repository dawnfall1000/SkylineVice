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
//! replayed stock. Nothing is written into console pools, and no guest slot is fabricated: a record's
//! descriptor pointer is a token owned by this registry (`TOKEN_MAGIC`).

use anyhow::{Context, Result, bail};
use ash::{Device, Instance, vk};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, atomic::{AtomicU64, Ordering}};

use crate::startup_postgroup_map::Lease;
use crate::vk_device::with_startup_device;

pub(crate) const STOCK: u32 = 0;
pub(crate) const DONE: u32 = 1;
pub(crate) const REJECT: u32 = 2;

pub(crate) const WHICH_ROOT: u32 = 0; // 01BC6540
pub(crate) const WHICH_SAMPLED_VIEW: u32 = 1; // 01BCA490
pub(crate) const WHICH_DEPTH_VIEW: u32 = 2; // 01BCA250
pub(crate) const WHICH_STATE_BLOCK: u32 = 3; // 01BCB3A0
pub(crate) const WHICH_AUX_COLOR_VIEW: u32 = 4; // 01BC71C0
pub(crate) const WHICH_TEXTURE_BACKING: u32 = 5; // 01BCBCD0
const WHICH_NORMALIZED_VIEW: u32 = 7; // 01BCADB0 (pool sink 01BCAE60)
pub(crate) const WHICH_COLOR_BACKING: u32 = 6; // 01BC7E10

const PE: usize = 0x10000;
const VT_BACKING: usize = 0x0A39_8C50;
const VT_ROOT: usize = 0x0A39_8DB8;
const VT_DEPTH: usize = 0x0A39_8D78;
const VT_COLOR: usize = 0x0A39_8CF8;
const VT_VIEW: usize = 0x0A39_8DE0;
const VT_TEXTURE_VIEW: usize = 0x0A29_5F50; // 01BC9780 record vtable
const ALLOCATOR_CELL: usize = 0x0E79_11A8;
const FORMAT_BITS: usize = 0x09E8_DC40; // dword per engine format-1
const STATE_TABLE: usize = 0x09E8_0880; // dword per resource state kind
const REGISTRY_FREELIST: usize = 0x0E3B_51E0; // qword; null until unported device init runs
pub(crate) const TOKEN_MAGIC: u32 = 0x3146_5854; // "TXF1"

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
// Same signature as `crate::vk_formats::engine_format_to_vk` (published in
// target/prim-formats-api.md). Replace this module by that `use` when it lands.
pub(crate) mod formats {
    //! Integrated: the central title table (`crate::vk_formats`),
    //! restricted to this owner's former non-block colour code set. Non-identity
    //! lane routes (15/57/5B/41/73/7F) are refused (stock replay), except the codes in
    //! `SWIZZLED_SAMPLED_CODES` (0x57), which sampled views serve with a component mapping.
    pub(crate) use crate::vk_formats::EngineVkFormat;

    const OWNER_CODES: &[u8] = &[0x02, 0x03, 0x04, 0x06, 0x07, 0x08, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e, 0x10, 0x11, 0x12, 0x14, 0x15, 0x16, 0x18, 0x19, 0x1a, 0x1c, 0x1d, 0x1e, 0x1f, 0x20, 0x22, 0x23, 0x24, 0x25, 0x26, 0x28, 0x29, 0x2a, 0x2b, 0x31, 0x32, 0x33, 0x34, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x3b, 0x3d, 0x3e, 0x3f, 0x40, 0x41, 0x43, 0x47, 0x55, 0x56, 0x57, 0x5b, 0x73, 0x76, 0x7f];

    pub(crate) fn engine_format_to_vk(code: u8, view_mode: u8) -> Option<EngineVkFormat> {
        if view_mode != 0 || !OWNER_CODES.contains(&code) {
            return None;
        }
        crate::vk_formats::engine_format_to_vk(code, view_mode)
            .filter(|m| is_identity(m.swizzle))
    }

    /// Title lane routes that are a pure channel permutation of an identity-class Vulkan format.
    /// Images of these codes are served only through *component-mapped sampled views* (the
    /// mapping is the shared-table swizzle); attachment/storage views of them are refused
    /// (stock replay). 0x57 = BGRA8 lane route (C08 `06327FEC`, stop r7-1a). 15/5B/41/73/7F keep
    /// being refused until a caller needs them and their readers are proven.
    const SWIZZLED_SAMPLED_CODES: &[u8] = &[0x57];

    /// Mapping-aware table lookup used by the image and view builders of this owner.
    pub(crate) fn engine_format_to_vk_mapped(code: u8, view_mode: u8) -> Option<EngineVkFormat> {
        if view_mode != 0 || !OWNER_CODES.contains(&code) {
            return None;
        }
        crate::vk_formats::engine_format_to_vk(code, view_mode)
            .filter(|m| is_identity(m.swizzle) || SWIZZLED_SAMPLED_CODES.contains(&code))
    }

    pub(crate) fn is_identity(c: ash::vk::ComponentMapping) -> bool {
        let i = ash::vk::ComponentSwizzle::IDENTITY;
        [c.r, c.g, c.b, c.a] == [i; 4]
    }

    pub(crate) fn same_swizzle(a: ash::vk::ComponentMapping, b: ash::vk::ComponentMapping) -> bool {
        [a.r, a.g, a.b, a.a] == [b.r, b.g, b.b, b.a]
    }
}
use formats::{engine_format_to_vk_mapped, is_identity, same_swizzle};

// ---------------------------------------------------------------- pure engine math
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Desc {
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

pub(crate) unsafe fn read_desc(p: usize) -> Desc {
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
pub(crate) fn desc_valid(d: &Desc) -> bool {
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
pub(crate) fn is_depth_class(d: &Desc) -> bool {
    matches!(d.fmt, 20 | 40 | 55 | 118) && d.f13 & 2 != 0
}

fn depth_vk(fmt: u8) -> Option<vk::Format> {
    Some(match fmt {
        20 | 40 => vk::Format::D32_SFLOAT,
        55 => vk::Format::D16_UNORM,
        118 => vk::Format::D32_SFLOAT_S8_UINT,
        _ => return None,
    })
}

/// 1BCABF0 NormalizeTextureViewRequest. `req` = u32 words (+4 mip, +8 mips, +12 layer, +16 layers)
/// and bytes +24/+25/+26 as `[u8; 28]` little endian; returns (bits lo, bits hi).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ViewReq {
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
pub(crate) unsafe fn read_req(p: usize) -> ViewReq {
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
pub(crate) unsafe fn write_req(p: usize, r: &ViewReq) {
    unsafe {
        wr(p + 4, r.first_mip);
        wr(p + 8, r.mips);
        wr(p + 12, r.first_layer);
        wr(p + 16, r.layers);
        wr(p + 26, r.fmt);
    }
}

pub(crate) fn normalize_view_request(d: &Desc, r: &mut ViewReq) -> (u32, u16) {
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
pub(crate) fn view_bits(d: &Desc, mip: &mut u32, slice0: &mut u32, nslices: &mut u32, fmt: &mut u8) -> (u32, u16) {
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
pub(crate) fn root_bits(d: &Desc) -> (u32, u16, u8) {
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
pub(crate) fn view_type_kind(d: &Desc, req_ty: u8) -> (u8, u8) {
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
pub(crate) fn linear_elements(d: &Desc) -> Option<u64> {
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
pub(crate) fn bytes_per_element(fmt: u8, table_entry: u32) -> u32 {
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
        let released = crate::startup_postgroup_map::PLACEMENT
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .release_lease(self.address, self.lease);
        if crate::startup_witness_trace::enabled() {
            crate::startup_witness_trace::emit("g14", FRAME_TEXTURE_RETURN as u32,
                "frame_texture_placement_drop", format_args!("address={:#x} lease_id={} lease_generation={} released={released}",
                    self.address, self.lease.id, self.lease.generation));
        }
    }
}

pub(crate) struct NativeImage {
    dev: Device,
    pub image: vk::Image,
    memory: vk::DeviceMemory,
    pub format: vk::Format,
    pub extent: vk::Extent3D,
    pub mips: u32,
    pub layers: u32,
    pub depth: bool,
    pub usage: vk::ImageUsageFlags,
    /// Title lane route of the engine format as a component mapping (identity for most codes).
    /// Applied to sampled views only.
    pub swizzle: vk::ComponentMapping,
    views: Mutex<Vec<vk::ImageView>>,
    placement: Option<BorrowedPlacement>,
    /// Externally owned image (r53-z1 engine default slots): the lease keeps the owner's image,
    /// memory and sampled view alive; this record only destroys views it created itself.
    borrowed: Option<Arc<dyn Send + Sync>>,
}
impl Drop for NativeImage {
    fn drop(&mut self) {
        unsafe {
            for v in self.views.lock().unwrap().drain(..) {
                self.dev.destroy_image_view(v, None);
            }
            if self.borrowed.is_none() {
                self.dev.destroy_image(self.image, None);
                self.dev.free_memory(self.memory, None);
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    Sampled,
    DepthAttachment,
    ColorAttachment,
}

pub(crate) struct ViewRange {
    pub view_type: vk::ImageViewType,
    pub first_mip: u32,
    pub mips: u32,
    pub first_layer: u32,
    pub layers: u32,
}

pub(crate) struct NativeBacking {
    pub image: Arc<NativeImage>,
    pub desc: Desc,
    pub generation: u64,
    pub clear: [f32; 4],
}

/// Native replacement of the 01BCB3A0 per-subresource state block: one dword per mip*slice,
/// initial value `STATE_TABLE[kind] | 0x10000000` exactly as the stock fill loop writes it.
pub(crate) struct StateBlock {
    pub states: Vec<u32>,
    pub generation: u64,
}

static RETIRED: Mutex<Option<std::collections::HashSet<usize>>> = Mutex::new(None);

impl Drop for Token {
    fn drop(&mut self) {
        if let Ok(mut g) = RETIRED.lock() {
            g.get_or_insert_with(Default::default).insert(self as *const Token as usize);
        }
    }
}

#[repr(C, align(16))]
pub(crate) struct Token {
    pub magic: u32,
    pub role: u32,
    pub generation: u64,
    pub backing: u64,
    pub record: u64,
    pub view: u64,
    pub id: u64,
    pub pad: u64,
}

pub(crate) struct Record {
    pub role: Role,
    pub backing: usize,
    pub view: vk::ImageView,
    pub image: Arc<NativeImage>,
    pub range: ViewRange,
    token: Box<Token>,
}

#[derive(Default)]
struct Bank {
    backings: HashMap<usize, Arc<NativeBacking>>,
    records: HashMap<usize, Record>,
    states: HashMap<usize, StateBlock>,
}

static BANKS: Mutex<Option<HashMap<usize, Bank>>> = Mutex::new(None);
static GENERATION: AtomicU64 = AtomicU64::new(1);
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn with_bank<T>(image: usize, f: impl FnOnce(&mut Bank) -> T) -> T {
    let mut g = BANKS.lock().unwrap();
    f(g.get_or_insert_with(HashMap::new).entry(image).or_default())
}

pub(crate) fn resolve_backing(image: usize, backing: usize) -> Option<Arc<NativeBacking>> {
    with_bank(image, |b| b.backings.get(&backing).cloned())
}
/// Lookup for native consumers: the Vulkan view behind a guest view record (`+24` token owner).
pub(crate) fn resolve_view(image: usize, record: usize) -> Option<(Role, vk::ImageView, Arc<NativeImage>, vk::ImageSubresourceRange)> {
    with_bank(image, |b| {
        b.records.get(&record).map(|r| {
            let aspect = if r.role == Role::DepthAttachment || r.image.depth {
                vk::ImageAspectFlags::DEPTH
            } else {
                vk::ImageAspectFlags::COLOR
            };
            (
                r.role,
                r.view,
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
pub(crate) fn resolve_token(token: usize) -> Option<(usize, usize, usize, Role, vk::ImageView, Arc<NativeImage>, vk::ImageSubresourceRange)> {
    let (image, record, backing) = owner_of_token(token)?;
    let (role, view, img, range) = resolve_view(image, record)?;
    Some((image, record, backing, role, view, img, range))
}
/// (image base, record address, backing address) owning a live native token, else None.
pub(crate) fn owner_of_token(token: usize) -> Option<(usize, usize, usize)> {
    if token == 0 || token & 15 != 0 {
        return None;
    }
    let g = BANKS.lock().unwrap_or_else(|e| e.into_inner());
    for (&image, bank) in g.as_ref()?.iter() {
        for (&rec, r) in bank.records.iter() {
            if &*r.token as *const Token as usize == token {
                return Some((image, rec, r.backing));
            }
        }
    }
    None
}
/// Guard contract for `skylinevice_txd_view_edge`: None = not a texfamily token (txd/stock rules
/// apply); Some(1) = live native token matching (backing, record) (op 1 retires record + backing);
/// Some(-1) = stale/inconsistent (focused trap). Reads (op 0) answer 1, which the guard thunk
/// turns into the focused UD2 until a native binder is wired through `resolve_token`.
pub(crate) fn txd_guard(texture: usize, auxiliary: usize, token: usize, operation: u32) -> Option<i32> {
    let token_only = texture == 0 && auxiliary == 0;
    match owner_of_token(token) {
        Some((image, rec, backing)) => {
            if !token_only && (texture != backing || auxiliary != rec) {
                return Some(-1);
            }
            if operation == 1 {
                retire_record(image, rec);
                retire_backing(image, backing);
            }
            Some(1)
        }
        // Retired native tokens stay recognised (address set, never dereferenced) so a stale
        // reader traps instead of reading freed host memory as a console T#.
        // At the destructor (op 1) the cut at 002F2490 may already have retired the backing, so a
        // retired token only asks the stock body to skip its pool release (answer 1).
        None => RETIRED.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|set| set.contains(&token)).then_some(if operation == 1 { 1 } else { -1 }),
    }
}
pub(crate) fn resolve_state(image: usize, backing: usize) -> Option<Vec<u32>> {
    with_bank(image, |b| b.states.get(&backing).map(|s| s.states.clone()))
}
pub(crate) fn is_token(ptr: usize) -> bool {
    ptr != 0 && unsafe { rd::<u32>(ptr) } == TOKEN_MAGIC
}

// Shared-crate owners invalidate upload and binding state; isolated fixtures
// can exercise this registry without pulling in the frame and UI modules.
type RetirementObservers = (fn(usize, usize, vk::Image), fn(usize));
static RETIREMENT_OBSERVERS: OnceLock<RetirementObservers> = OnceLock::new();

pub(crate) fn register_retirement_observers(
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

pub(crate) fn register_initial_upload(upload: InitialUpload) {
    INITIAL_UPLOAD.get_or_init(|| upload);
}

const CURVE_TABLE_RETURN: usize = 0x03C5_847E;

/// CPU initial-data contract of `ConfigureRetailTextureBackingAndLayout` (`01BCC4E0`), as every
/// seeding producer fills it: `cfg+0` source, `cfg+8` byte length, `cfg+0x10/+0x18` (borrowed
/// storage address/span) zero, and the tail words `cfg+0x20` (dword) / `cfg+0x24` (byte) zero.
/// Stock copies the source into the console layout of the backing; the native owner uploads the
/// same bytes into the Vulkan image. Admitted for one tightly packed colour subresource (2D, one
/// mip, one layer, non-block, non-depth), which covers every producer verified so far:
/// river seed `0299DC8F` (1x1 fmt 1C, 0x80808080), water surface detail `041D9F8E` (1x1 fmt 1C,
/// 0x00008080, r48-o1) and the curve table `03C58479` (16 x rows fmt 0A, rows*128 bytes).
#[derive(Debug, PartialEq, Eq)]
enum Seed {
    /// No CPU seed (cfg null, or source and borrowed address both zero): an empty image.
    Empty,
    Pixels(CpuPixels),
    /// A seed the owner cannot express; the name of the failed check.
    Refused(&'static str),
}

/// Pure part of [`cpu_seed`]: `cfg` = the first five qwords, `table_entry` = `09E8DC40[fmt-1]`.
fn seed_contract(d: &Desc, cfg: [u64; 5], table_entry: u32) -> Seed {
    let [source, len, borrowed, span, tail] = cfg;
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
    if d.kind != 1 || d.mips != 1 || d.cnt != 1 || d.samples != 0 {
        return Seed::Refused("seed-not-single-2d-subresource");
    }
    if is_depth_class(d) || is_block_compressed(d.fmt) {
        return Seed::Refused("seed-format-class-not-lowered");
    }
    let bpe = bytes_per_element(d.fmt, table_entry) as u64;
    let tight = (d.w as u64) * (d.h as u64) * bpe;
    if bpe == 0 || len != tight {
        return Seed::Refused("seed-length-not-tight-mip0-span");
    }
    if (source as usize).checked_add(len as usize).is_none() {
        return Seed::Refused("seed-source-range-overflow");
    }
    Seed::Pixels((source as usize, len as usize))
}

unsafe fn cpu_seed(image: usize, a: &BackingArgs) -> Seed {
    if a.cfg == 0 {
        return Seed::Empty;
    }
    unsafe {
        let d = read_desc(a.desc);
        let cfg = [rd(a.cfg), rd(a.cfg + 8), rd(a.cfg + 0x10), rd(a.cfg + 0x18), rd(a.cfg + 0x20)];
        let table_entry: u32 = rd(g(image, FORMAT_BITS) + 4 * (d.fmt as usize).wrapping_sub(1));
        seed_contract(&d, cfg, table_entry)
    }
}

#[cfg(test)]
mod seed_contract_tests {
    use super::*;

    const ONE: Desc = Desc { w: 1, h: 1, cnt: 1, kind: 1, fmt: 0x1c, tile: 0xff, samples: 0, mips: 1, f11: 0, f13: 0 };

    #[test]
    fn water_surface_detail_and_river_seed_texels_are_one_tight_rgba8_texel() {
        // 041D9F4A..041D9F7B: {src, 4, 0, 0, 0 through +0x24}; 09E8DC40[0x1B] = 32 bits.
        assert_eq!(seed_contract(&ONE, [0x1000, 4, 0, 0, 0], 32), Seed::Pixels((0x1000, 4)));
        assert_eq!(seed_contract(&ONE, [0x1000, 4, 0, 0, 0xAB << 40], 32), Seed::Pixels((0x1000, 4)), "padding");
        assert_eq!(seed_contract(&ONE, [0x1000, 3, 0, 0, 0], 32), Seed::Refused("seed-length-not-tight-mip0-span"));
        assert_eq!(seed_contract(&ONE, [0x1000, 4, 0, 0, 1 << 32], 32), Seed::Refused("cfg-tail-words-nonzero"));
        assert_eq!(seed_contract(&ONE, [0x1000, 4, 0x2000, 4, 0], 32),
            Seed::Refused("cfg-borrowed-storage-without-producer-contract"));
        assert_eq!(seed_contract(&ONE, [0, 4, 0, 0, 0], 32), Seed::Empty);
        assert_eq!(seed_contract(&Desc { mips: 2, w: 2, h: 2, ..ONE }, [0x1000, 20, 0, 0, 0], 32),
            Seed::Refused("seed-not-single-2d-subresource"));
    }

    #[test]
    fn curve_table_rows_are_tight_rgba16f_rows() {
        let d = Desc { w: 16, h: 8, cnt: 1, kind: 1, fmt: 0x0a, tile: 0, samples: 0, mips: 1, f11: 0, f13: 0 };
        assert_eq!(seed_contract(&d, [0x1000, 1024, 0, 0, 0], 64), Seed::Pixels((0x1000, 1024)));
    }
}
/// Return word of `01BC7D11 call 01BC7E10` in the placed-target wrapper `01BC7C10`. Its only
/// callers, the light shadow-cache tier builders `04168BE0` (x3) and `0642DBC0` (x3), allocate one
/// block from the render-configuration bucket allocator (size/alignment from `03819340`) and pass
/// it as borrowed storage: cfg `{0, 0, block, span, 0, 1}` (stock `01BCC4E0` stores cfg+0x10 at
/// backing+0x18 and returns before any initial-data copy). The three targets of a tier alias the
/// block; the builder records the alias set itself in tag-2 entries after creation.
const PLACED_TARGET_RETURN: usize = 0x01BC_7D16;
/// Return word of `01BCA0EC call 01BCA250` in the per-subresource view builder `01BC9F70`, which
/// creates one 168-byte target-view record (vtable `0A398D78`) per mip x slice for every backing,
/// colour or depth. For a colour backing stock encodes the console target descriptor from the
/// registry id and backing+0x18 (`08517A80`).
const MULTI_VIEW_TARGET_RETURN: usize = 0x01BC_A0F1;
const CURVE_TABLE_ROWS: usize = 0x0D42_BCBC;

// 03C582D0 stores sixteen RGBA half-float texels per row, then rounds the
// allocated height to four rows. cfg+0/+8 is that CPU span; cfg+0x10 is
// deliberately zero (the alternate *borrowed* backing, not initial data).
fn curve_table_bytes(d: &Desc, rows: u32, length: usize) -> Option<usize> {
    let rows = rows.checked_add(3)? & !3;
    if !(1..=0x4000).contains(&rows)
        || *d != (Desc { w: 16, h: rows as u16, cnt: 1, kind: 1, fmt: 0x0a,
            tile: 0, samples: 0, mips: 1, f11: 0, f13: 0 })
    {
        return None;
    }
    let bytes = rows as usize * 128;
    (length == bytes).then_some(bytes)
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

#[cfg(test)]
mod curve_table_upload_tests {
    use super::*;

    #[test]
    fn checks_description_against_encoder_rows_and_exact_span() {
        let d = Desc { w: 16, h: 8, cnt: 1, kind: 1, fmt: 0x0a,
            tile: 0, samples: 0, mips: 1, f11: 0, f13: 0 };
        assert_eq!(curve_table_bytes(&d, 5, 1024), Some(1024));
        assert_eq!(curve_table_bytes(&d, 8, 1024), Some(1024));
        assert_eq!(curve_table_bytes(&d, 4, 1024), None);
        assert_eq!(curve_table_bytes(&d, 5, 1023), None);
        assert_eq!(curve_table_bytes(&d, 0, 0), None);
        assert_eq!(curve_table_bytes(&d, u32::MAX, 1024), None);
        assert_eq!(curve_table_bytes(&Desc { tile: 5, ..d }, 5, 1024), None);
        assert_eq!(curve_table_bytes(&Desc { fmt: 0x1c, ..d }, 5, 1024), None);
    }
}

pub(crate) fn register_upload_observers(layout: UploadLayout, publish: UploadPublish) {
    UPLOAD_OBSERVERS.get_or_init(|| (layout, publish));
}

pub(crate) fn tracked_upload_layout(image: usize, handle: vk::Image) -> Result<Option<vk::ImageLayout>> {
    UPLOAD_OBSERVERS.get().map_or(Ok(None), |(layout, _)| layout(image, handle))
}

/// The producer ended a same-queue transfer write. `None` means it wrote only
/// part of the image, so whole-image reader transitions are not valid yet.
pub(crate) fn publish_upload_layout(image: usize, handle: vk::Image, layout: Option<vk::ImageLayout>) -> Result<()> {
    UPLOAD_OBSERVERS.get().map_or(Ok(()), |(_, publish)| publish(image, handle, layout))
}

/// Retire views before roots; the Vulkan objects die when the last `Arc` lease is dropped.
pub(crate) fn retire_backing(image: usize, backing: usize) -> bool {
    let removed = with_bank(image, |b| {
        b.records.retain(|_, r| r.backing != backing);
        b.states.remove(&backing);
        b.backings.remove(&backing)
    });
    if let (Some(native), Some((retire, _))) = (&removed, RETIREMENT_OBSERVERS.get()) {
        retire(image, backing, native.image.image);
    }
    removed.is_some()
}
pub(crate) fn retire_record(image: usize, record: usize) -> bool {
    with_bank(image, |b| b.records.remove(&record).is_some())
}
pub(crate) fn retire_all(image: usize) {
    if let Some((_, retire)) = RETIREMENT_OBSERVERS.get() {
        retire(image);
    }
    let mut g = BANKS.lock().unwrap();
    if let Some(m) = g.as_mut() {
        if let Some(b) = m.get_mut(&image) {
            b.records.clear();
            b.states.clear();
            b.backings.clear();
        }
        m.remove(&image);
    }
}

/// Device teardown: every image, records before state blocks before backings.
pub(crate) fn retire_device() -> bool {
    let Some(mut m) = BANKS.lock().unwrap_or_else(|e| e.into_inner()).take() else { return false };
    if let Some((_, retire)) = RETIREMENT_OBSERVERS.get() {
        for &image in m.keys() {
            retire(image);
        }
    }
    let live = m.values().any(|b| !b.records.is_empty() || !b.states.is_empty() || !b.backings.is_empty());
    for b in m.values_mut() {
        b.records.clear();
    }
    for b in m.values_mut() {
        b.states.clear();
    }
    for b in m.values_mut() {
        b.backings.clear();
    }
    m.clear();
    live
}

fn find_memory_type(inst: &Instance, phys: vk::PhysicalDevice, bits: u32) -> Result<u32> {
    let p = unsafe { inst.get_physical_device_memory_properties(phys) };
    (0..p.memory_type_count)
        .find(|&i| bits & (1 << i) != 0 && p.memory_types[i as usize].property_flags.contains(vk::MemoryPropertyFlags::DEVICE_LOCAL))
        .context("no device-local memory type")
}

/// Native image for an engine description. Format features are queried; missing features take the
/// stock path (`Ok(None)`), never a default.
fn make_image(d: &Desc) -> Result<Option<NativeImage>> {
    if d.samples != 0 || d.kind > 3 || d.mips == 0 {
        return Ok(None);
    }
    let depth = is_depth_class(d);
    let (format, swizzle) = if depth {
        match depth_vk(d.fmt) {
            Some(f) => (f, vk::ComponentMapping::default()),
            None => return Ok(None),
        }
    } else {
        match engine_format_to_vk_mapped(d.fmt, 0) {
            Some(f) => (f.format, f.swizzle),
            None => return Ok(None),
        }
    };
    let (w, h) = (d.w as u32, if d.kind == 0 { 1 } else { d.h as u32 });
    let (z, layers) = if d.kind == 3 { (d.cnt.max(1) as u32, 1) } else { (1, d.cnt.max(1) as u32) };
    if d.mips as u32 > mip_chain(w, h, z) {
        return Ok(None);
    }
    with_startup_device(|inst, phys, dev| unsafe {
        let props = inst.get_physical_device_format_properties(phys, format);
        let f = props.optimal_tiling_features;
        if !f.contains(vk::FormatFeatureFlags::SAMPLED_IMAGE) {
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
        }
        let ci = vk::ImageCreateInfo::default()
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
        if inst
            .get_physical_device_image_format_properties(phys, format, image_type, vk::ImageTiling::OPTIMAL, usage, flags)
            .is_err()
        {
            return Ok(None);
        }
        let image = dev.create_image(&ci, None)?;
        let req = dev.get_image_memory_requirements(image);
        let alloc = find_memory_type(inst, phys, req.memory_type_bits).and_then(|ty| {
            dev.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(ty), None)
                .map_err(Into::into)
        });
        let memory = match alloc {
            Ok(m) => m,
            Err(_) => {
                dev.destroy_image(image, None);
                return Ok(None);
            }
        };
        if let Err(e) = dev.bind_image_memory(image, memory, 0) {
            dev.destroy_image(image, None);
            dev.free_memory(memory, None);
            bail!("bind image memory: {e}");
        }
        Ok(Some(NativeImage {
            dev: dev.clone(),
            image,
            memory,
            format,
            extent: vk::Extent3D { width: w, height: h, depth: z },
            mips: d.mips as u32,
            layers,
            depth,
            usage,
            swizzle,
            views: Mutex::new(Vec::new()),
            placement: None,
            borrowed: None,
        }))
    })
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

fn make_view(img: &Arc<NativeImage>, r: ViewRange, role: Role, fmt_override: Option<vk::Format>) -> Result<Option<(vk::ImageView, ViewRange)>> {
    let format = fmt_override.unwrap_or(img.format);
    if format != img.format {
        return Ok(None); // reinterpreting views need MUTABLE_FORMAT; not proven for any caller
    }
    // A non-identity lane route exists only as a sampled-view component mapping; attachment
    // views cannot carry one, so those keep the stock path.
    if !is_identity(img.swizzle) && role != Role::Sampled {
        return Ok(None);
    }
    let sampled_depth = img.depth && role == Role::Sampled;
    let aspect = if img.depth {
        if role == Role::DepthAttachment && format == vk::Format::D32_SFLOAT_S8_UINT {
            vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL
        } else {
            vk::ImageAspectFlags::DEPTH
        }
    } else {
        vk::ImageAspectFlags::COLOR
    };
    let _ = sampled_depth;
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
    img.views.lock().unwrap().push(view);
    Ok(Some((view, r)))
}

// ---------------------------------------------------------------- guest allocation
unsafe fn engine_alloc(image: usize, size: usize, align: usize) -> Option<usize> {
    unsafe {
        let cell: usize = rd(g(image, ALLOCATOR_CELL));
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
pub(crate) unsafe fn is_deferred(backing: usize) -> bool {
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

fn new_token(role: Role, backing: usize, record: usize, view: vk::ImageView, generation: u64) -> Box<Token> {
    use ash::vk::Handle;
    let t = Box::new(Token {
        magic: TOKEN_MAGIC,
        role: role as u32,
        generation,
        backing: backing as u64,
        record: record as u64,
        view: view.as_raw(),
        id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
        pad: 0,
    });
    if let Ok(mut g) = RETIRED.lock() {
        if let Some(set) = g.as_mut() {
            set.remove(&(&*t as *const Token as usize));
        }
    }
    t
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
        let table_entry: u32 = rd(g(image, FORMAT_BITS) + 4 * (d.fmt as usize).wrapping_sub(1));
        let bpe = bytes_per_element(d.fmt, table_entry);
        let (Some(elements), true) = (linear_elements(&d), d.fmt != 0 && bpe != 0) else {
            return Ok(None);
        };
        let Some(mut native) = make_image(&d)? else { return Ok(None) };
        native.placement = placement;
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
        if let Some((source, bytes)) = pixels {
            let upload = INITIAL_UPLOAD.get().context("native initial texture uploader unavailable")?;
            upload(image, &native, source, bytes)?;
        }
        Ok(Some(Prepared { d, native, aux, elements, bpe }))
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
        let initial: u32 = rd::<u32>(g(image, STATE_TABLE) + 4 * state_kind(a.flags as u8) as usize) | 0x1000_0000;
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

unsafe fn build_backing(image: usize, a: &BackingArgs, pixels: Option<CpuPixels>) -> Result<(u32, usize)> {
    unsafe {
        if a.existing != 0 {
            return rebuild_backing(image, a, pixels);
        }
        build_fresh_backing(image, a, pixels, None)
    }
}

unsafe fn build_fresh_backing(
    image: usize, a: &BackingArgs, pixels: Option<CpuPixels>, placement: Option<BorrowedPlacement>,
) -> Result<(u32, usize)> {
    unsafe {
        let Some(Prepared { d, native, aux, elements, bpe }) = prepare_backing(image, a, pixels, placement)? else { return Ok((STOCK, 0)) };
        let size = 96 + if a.flags & 8 != 0 { 32 } else { 0 };
        let Some(p) = engine_alloc(image, size, 8) else {
            if pixels.is_some() {
                if let Some((retire, _)) = RETIREMENT_OBSERVERS.get() {
                    retire(image, 0, native.image); // upload submitted, shell not published
                }
            }
            return Ok((STOCK, 0));
        };
        std::ptr::write_bytes(p as *mut u8, 0, size);
        wr::<u64>(p, g(image, VT_BACKING) as u64);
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
        let aux_record = aux.map(|(role, view, range, tk)| {
            let rec = p + 96;
            wr::<u64>(rec, g(image, VT_VIEW) as u64);
            wr::<u64>(rec + 8, p as u64);
            wr::<u16>(rec + 16, 532);
            wr::<u8>(rec + 16, tk);
            wr::<u32>(rec + 18, u32::MAX);
            wr::<u16>(rec + 22, u16::MAX);
            let tok = new_token(role, p, rec, view, generation);
            wr::<u64>(rec + 24, &*tok as *const Token as u64);
            wr::<u64>(p + 40, rec as u64);
            (rec, Record { role, backing: p, view, image: native.clone(), range, token: tok })
        });
        with_bank(image, |b| {
            b.backings.insert(p, backing);
            b.states.insert(p, StateBlock { states, generation });
            if let Some((rec, r)) = aux_record {
                b.records.insert(rec, r);
            }
        });
        Ok((DONE, p))
    }
}

/// Stock-call inputs of a `01BC7E10` constructor whose Vulkan image already has a native owner
/// (r53-z1: the 21 engine default slots built by `skylinevice_publish_default_texture`). Field
/// meaning is exactly [`BackingArgs`] for `WHICH_COLOR_BACKING`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct InlineBackingArgs {
    pub tag: usize,
    pub desc: usize,
    pub a3: u8,
    pub flags: u32,
    pub init_a5: u8,
    pub plus76: u16,
    pub clear: usize,
    pub cfg: usize,
    pub ptr32: usize,
    pub existing: usize,
}

/// A completed, externally owned sampled image (and its whole-resource view) to publish through
/// this registry. `keep` is the owner's lease; it outlives every record that borrows the image.
pub(crate) struct BorrowedImage {
    pub dev: Device,
    pub image: vk::Image,
    pub view: vk::ImageView,
    pub format: vk::Format,
    pub extent: vk::Extent3D,
    pub layers: u32,
    pub usage: vk::ImageUsageFlags,
    pub keep: Arc<dyn Send + Sync>,
}

/// Publish the stock CPU shape of a usage-8 `01BC7E10` backing (96-byte backing, vtable
/// `0A398C50`, `+40` -> inline sampled view at `+96`, view `+24` = this registry's token) for an
/// image another native owner already uploaded. Same guest writes as [`build_fresh_backing`],
/// without creating or uploading an image. Inputs outside the admitted default shape are refused
/// before any guest write. Returns the backing address.
///
/// # Safety
/// `image` is the title image base; `a.desc` / `a.cfg` / `a.clear` are the stock live inputs.
pub(crate) unsafe fn register_borrowed_inline_backing(
    image: usize, a: InlineBackingArgs, b: BorrowedImage,
) -> Result<usize> {
    unsafe {
        anyhow::ensure!(
            a.desc != 0 && a.existing == 0 && a.flags & 8 != 0 && a.flags & 0x60 == 0,
            "borrowed backing outside the inline-view default shape (flags {:#x}, existing {:#x})",
            a.flags, a.existing
        );
        let d = read_desc(a.desc);
        anyhow::ensure!(desc_valid(&d) && d.samples == 0 && d.mips == 1, "borrowed backing description {d:?}");
        let table_entry: u32 = rd(g(image, FORMAT_BITS) + 4 * (d.fmt as usize).wrapping_sub(1));
        let bpe = bytes_per_element(d.fmt, table_entry);
        let elements = linear_elements(&d).filter(|_| d.fmt != 0 && bpe != 0).context("borrowed backing element count")?;
        let mapped = engine_format_to_vk_mapped(d.fmt, 0).context("borrowed backing engine format")?;
        anyhow::ensure!(
            mapped.format == b.format && is_identity(mapped.swizzle),
            "borrowed image format {:?} does not match engine format {:#x}", b.format, d.fmt
        );
        let mut req = ViewReq { w0: a.plus76 as u32, first_mip: 0, mips: 0xF, first_layer: 0, layers: 0xFFF, w5: 0, b24: matches!(d.fmt, 20 | 36 | 55 | 118) as u8, ty: 0, fmt: 0 };
        normalize_view_request(&d, &mut req);
        let (ty, k4) = view_type_kind(&d, 0);
        let vt = vk_view_type(ty).context("borrowed backing inline view type")?;
        let scale = if matches!(vt, vk::ImageViewType::CUBE | vk::ImageViewType::CUBE_ARRAY) { 6 } else { 1 };
        let (fl, nl) = if vt == vk::ImageViewType::TYPE_3D { (0, 1) } else { (req.first_layer * scale, req.layers.max(1) * scale) };
        let range = ViewRange { view_type: vt, first_mip: req.first_mip, mips: req.mips.max(1), first_layer: fl, layers: nl };
        anyhow::ensure!(
            range.first_mip == 0 && range.first_layer == 0 && (vt == vk::ImageViewType::TYPE_3D || range.layers == b.layers),
            "borrowed inline view range does not cover the owner's whole view"
        );
        let native = Arc::new(NativeImage {
            dev: b.dev,
            image: b.image,
            memory: vk::DeviceMemory::null(),
            format: b.format,
            extent: b.extent,
            mips: 1,
            layers: b.layers,
            depth: false,
            usage: b.usage,
            swizzle: vk::ComponentMapping::default(),
            views: Mutex::new(Vec::new()),
            placement: None,
            borrowed: Some(b.keep),
        });
        let args = BackingArgs {
            tag: a.tag, desc: a.desc, a3: a.a3, flags: a.flags, init_a5: a.init_a5, plus76: a.plus76,
            clear: a.clear, cfg: a.cfg, ptr32: a.ptr32, existing: 0, storage_borrowed: false,
        };
        let size = 96 + 32;
        let p = engine_alloc(image, size, 8).context("engine allocator unavailable for default backing")?;
        let tag_node = if a.tag != 0 {
            match engine_alloc(image, 16, 16) {
                Some(n) => Some(n),
                None => anyhow::bail!("engine allocator refused the default backing tag node (backing {p:#x} leaked to the engine heap)"),
            }
        } else {
            None
        };
        std::ptr::write_bytes(p as *mut u8, 0, size);
        wr::<u64>(p, g(image, VT_BACKING) as u64);
        wr::<u16>(p + 60, 1);
        wr::<u8>(p + 66, 1);
        wr::<u32>(p + 62, 0x00FF_0001);
        wr::<u32>(p + 80, u32::MAX);
        if let Some(n) = tag_node {
            wr::<u64>(n, 5);
            wr::<u64>(n + 8, a.tag as u64);
            wr::<u64>(p + 48, n as u64);
        }
        wr::<u32>(p + 72, if a.ptr32 != 0 { rd(a.ptr32) } else { 0 });
        write_entry_fields(p, &args, elements, bpe);
        let generation = GENERATION.fetch_add(1, Ordering::Relaxed);
        let backing = Arc::new(NativeBacking { image: native.clone(), desc: d, generation, clear: [0.0; 4] });
        let states = initial_states(image, &args, &d);
        let rec = p + 96;
        wr::<u64>(rec, g(image, VT_VIEW) as u64);
        wr::<u64>(rec + 8, p as u64);
        wr::<u16>(rec + 16, 532);
        wr::<u8>(rec + 16, (16 * ty) | k4);
        wr::<u32>(rec + 18, u32::MAX);
        wr::<u16>(rec + 22, u16::MAX);
        let tok = new_token(Role::Sampled, p, rec, b.view, generation);
        wr::<u64>(rec + 24, &*tok as *const Token as u64);
        wr::<u64>(p + 40, rec as u64);
        let record = Record { role: Role::Sampled, backing: p, view: b.view, image: native, range, token: tok };
        with_bank(image, |bank| {
            bank.backings.insert(p, backing);
            bank.states.insert(p, StateBlock { states, generation });
            bank.records.insert(rec, record);
        });
        Ok(p)
    }
}

/// Live records of `image` whose token satisfies `pred` (the token is never dereferenced here).
/// Used by heap-index readers that only hold `(token - [0E7911F8]) >> 5`.
pub(crate) fn records_with_token(image: usize, mut pred: impl FnMut(usize) -> bool) -> Vec<(usize, usize)> {
    with_bank(image, |b| {
        b.records
            .iter()
            .map(|(&rec, r)| (rec, &*r.token as *const Token as usize))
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
    unsafe { rebuild_backing(image, a, None) }
}

unsafe fn rebuild_backing(image: usize, a: &BackingArgs, pixels: Option<CpuPixels>) -> Result<(u32, usize)> {
    unsafe {
        let p = a.existing;
        let Some(old) = resolve_backing(image, p) else { return Ok((STOCK, 0)) };
        if p & 7 != 0 || rd::<u64>(p) != g(image, VT_BACKING) as u64 {
            return Ok((STOCK, 0));
        }
        let inline: usize = rd(p + 40);
        if inline != 0 && !(inline == p + 96 && with_bank(image, |b| b.records.contains_key(&inline))) {
            return Ok((STOCK, 0)); // not this owner's inline view
        }
        if a.flags & 8 != 0 && inline == 0 {
            return Ok((STOCK, 0)); // stock dereferences the missing inline view; keep its behaviour
        }
        let Some(Prepared { d, native, aux, elements, bpe }) = prepare_backing(image, a, pixels, None)? else { return Ok((STOCK, 0)) };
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
            // 01BCBAB0(+40): the old descriptor is released and `[view+0x18]` zeroed.
            wr::<u64>(inline + 24, 0);
            if let Some((role, view, range, tk)) = aux {
                wr::<u64>(inline + 8, p as u64);
                wr::<u8>(inline + 16, tk);
                wr::<u32>(inline + 18, u32::MAX);
                wr::<u16>(inline + 22, u16::MAX);
                let tok = new_token(role, p, inline, view, generation);
                wr::<u64>(inline + 24, &*tok as *const Token as u64);
                new_record = Some(Record { role, backing: p, view, image: native.clone(), range, token: tok });
            }
        }
        with_bank(image, |b| {
            b.backings.insert(p, backing);
            b.states.insert(p, StateBlock { states, generation });
            match new_record {
                Some(r) => {
                    b.records.insert(inline, r);
                }
                None if inline != 0 => {
                    b.records.remove(&inline);
                }
                None => {}
            }
        });
        if let Some((retire, _)) = RETIREMENT_OBSERVERS.get() {
            retire(image, p, old.image.image);
        }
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
    unsafe { view_record(image, backing, req_p, existing, VT_VIEW, false) }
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
pub(crate) unsafe fn texture_view_of_native(image: usize, backing: usize, req_p: usize, existing: usize) -> Result<(u32, usize)> {
    unsafe { view_record(image, backing, req_p, existing, VT_TEXTURE_VIEW, true) }
}

/// True if `backing` is a live backing of this owner on the immediate arm.
///
/// # Safety
/// `backing` is a guest pointer or null.
pub(crate) unsafe fn is_native_immediate(image: usize, backing: usize) -> bool {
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
            if old != 0 && !(is_token(old) && with_bank(image, |b| b.records.contains_key(&existing))) {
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
                Some(f) if same_swizzle(f.swizzle, bk.image.swizzle) => Some(f.format),
                _ => return Ok((STOCK, 0)),
            }
        };
        let scale = if matches!(vt, vk::ImageViewType::CUBE | vk::ImageViewType::CUBE_ARRAY) { 6 } else { 1 };
        let (fl, nl) = if vt == vk::ImageViewType::TYPE_3D { (0, 1) } else { (work.first_layer * scale, work.layers.max(1) * scale) };
        let r = ViewRange { view_type: vt, first_mip: work.first_mip, mips: work.mips.max(1), first_layer: fl, layers: nl };
        let Some((view, range)) = make_view(&bk.image, r, Role::Sampled, fmt_override)? else { return Ok((STOCK, 0)) };
        let rec = if existing != 0 {
            existing
        } else {
            let Some(rec) = engine_alloc(image, 32, 16) else { return Ok((STOCK, 0)) };
            wr::<u64>(rec, g(image, vt_elf) as u64);
            wr::<u64>(rec + 8, 0);
            wr::<u16>(rec + 16, if write_type { 788 } else { 532 }); // stock seeds 0x0314 / 0x0214
            wr::<u32>(rec + 18, u32::MAX);
            wr::<u16>(rec + 22, u16::MAX);
            wr::<u64>(rec + 24, 0);
            rec
        };
        // stock writes the mutated (clamped) request back
        req = work;
        write_req(req_p, &req);
        if write_type && req.ty == 0 {
            wr::<u8>(req_p + 25, ty); // 01BC9780 stores the inferred dimension in the request
        }
        wr::<u64>(rec + 8, backing as u64);
        wr::<u8>(rec + 16, (16 * ty) | k4);
        wr::<u32>(rec + 18, lo);
        wr::<u16>(rec + 22, hi);
        let generation = bk.generation;
        let token = new_token(Role::Sampled, backing, rec, view, generation);
        wr::<u64>(rec + 24, &*token as *const Token as u64);
        with_bank(image, |b| b.records.insert(rec, Record { role: Role::Sampled, backing, view, image: bk.image.clone(), range, token }));
        Ok((DONE, rec))
    }
}

/// Depth (168 B, +24/+28 via the xor transform of 01BCA250) and aux colour (1056 B, direct bits of
/// 01BC71C0) views share one shape: header, backing reference, subresource bits, token in the body.
///
/// `multi_view`: the call comes from `01BC9F70` (`MULTI_VIEW_TARGET_RETURN`), which builds a 168-byte
/// target-view record for every subresource of colour backings too. For a colour-class native
/// image that record keeps its stock CPU shape (vtable, backing reference, subresource bits) and
/// carries a colour-attachment token; readers resolve the role from the token.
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
        if depth != bk.image.depth {
            return (4, "role-class-mismatch", req);
        }
        let (mut mip, mut s0, mut ns): (u32, u32, u32) = (rd(req_p), rd(req_p + 4), rd(req_p + 8));
        let mut fmt: u8 = rd(req_p + 12);
        let d = bk.desc;
        let _ = view_bits(&d, &mut mip, &mut s0, &mut ns, &mut fmt);
        if fmt != d.fmt {
            return (5, "format-differs-from-backing", req);
        }
        if d.kind != 1 {
            return (6, "not-2d", req);
        }
        (7, "existing-record-mismatch-or-alloc-or-view", req)
    }
}
unsafe fn target_view(image: usize, backing: usize, req_p: usize, existing: usize, depth: bool, multi_view: bool) -> Result<(u32, usize)> {
    unsafe {
        if backing == 0 || is_deferred(backing) {
            return Ok((STOCK, 0));
        }
        let Some(bk) = resolve_backing(image, backing) else { return Ok((STOCK, 0)) };
        let d = bk.desc;
        let colour_target_record = depth && multi_view && !bk.image.depth;
        if depth != bk.image.depth && !colour_target_record {
            return Ok((STOCK, 0)); // role/class mismatch (e.g. depth view of a colour-class image)
        }
        if existing != 0 {
            let vt = g(image, if depth { VT_DEPTH } else { VT_COLOR }) as u64;
            if rd::<u64>(existing) != vt || rd::<usize>(existing + 8) != backing {
                return Ok((STOCK, 0)); // stock would release/retarget the old backing reference
            }
        }
        let (mut mip, mut s0, mut ns): (u32, u32, u32) = (rd(req_p), rd(req_p + 4), rd(req_p + 8));
        let mut fmt: u8 = rd(req_p + 12);
        let (lo, hi) = view_bits(&d, &mut mip, &mut s0, &mut ns, &mut fmt);
        if fmt != d.fmt {
            return Ok((STOCK, 0));
        }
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
        let Some((view, range)) = make_view(&bk.image, r, role, None)? else { return Ok((STOCK, 0)) };
        let size = if depth { 168 } else { 1056 };
        let rec = if existing != 0 {
            existing
        } else {
            let Some(rec) = engine_alloc(image, size, 16) else { return Ok((STOCK, 0)) };
            init_header(rec, g(image, if depth { VT_DEPTH } else { VT_COLOR }), if depth { 0 } else { 1 });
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
        std::ptr::write_bytes((rec + 32) as *mut u8, 0, size - 32);
        let token = new_token(role, backing, rec, view, bk.generation);
        wr::<u64>(rec + 32, &*token as *const Token as u64);
        with_bank(image, |b| b.records.insert(rec, Record { role, backing, view, image: bk.image.clone(), range, token }));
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
        is_deferred(backing) || rd::<usize>(backing + 24) != 0 || read_desc(backing + 56) != bk.desc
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
        r.backing == backing && r.role == Role::Sampled && r.token.generation == bk.generation &&
        (&*r.token as *const Token as usize) == token && r.range.first_mip == 0 &&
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
    let token = new_token(Role::Sampled, backing, rec, view, bk.generation);
    let value = &*token as *const Token as usize;
    let mut pending = Some(Record { role: Role::Sampled, backing, view, image: bk.image.clone(), range, token });
    let published = with_bank(image, |bank| {
        if !bank.backings.get(&backing).is_some_and(|b| Arc::ptr_eq(b, &bk)) ||
            bank.records.contains_key(&rec) {
            return false;
        }
        if let Some(record) = pending.take() {
            bank.records.insert(rec, record);
            true
        } else {
            false
        }
    });
    // Any rejected record is dropped after releasing BANKS.
    // The guest continuation, not this bridge, stores the returned token at +0x18.
    Ok(if published { (DONE, value) } else { (REJECT, 0) })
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
        if root & 7 != 0 || rd::<u64>(root) != g(image, VT_ROOT) as u64 {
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
        init_header(rec, g(image, VT_ROOT), 0);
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

// ---------------------------------------------------------------- hook entry
unsafe fn arg(frame: *mut u64, i: usize) -> u64 {
    unsafe { *frame.add(i) }
}

/// Census owner rule (target/integ-prim-report.md): call sites already owned
/// by an existing per-callsite arm (call/return window patched in the
/// integrated stage, or an arm thunk returning into the retail word) keep
/// their stock contract; the primitive replays stock for them. ELF return VAs,
/// sorted; generated from the integrated PE vs ps5-boot-current.
/// 04249131 / 062FF19D / 041EA6E4 (former row-180 G3 frontiers, removed): the
/// indirect-lighting banks now reach this owner for those calls.
const EXISTING_ARM_RETURNS: &[u32] = &[
    0x00AC3A28, 0x01BC4466, 0x01BC44A6, 0x01BC44F0, 0x01BC4530, 0x01BC4577,
    0x01BC45BB, 0x01BC4606, 0x01BC464A, 0x01BC4695, 0x01BC46D9, 0x01BC4719,
    0x01BC4761, 0x01BC47A5, 0x01BC489C, 0x01BC48DB, 0x01BC4922, 0x01BC493F,
    0x01BC4A70, 0x01BC4AEC, 0x01BC4B37, 0x01BC4BB3, 0x01BC4C26, 0x01BC4C90,
    0x01BC4CFD, 0x01BC4D95, 0x01BC5E6F, 0x01BC6013, 0x01BC74B5, 0x01BC74FF,
    0x01BC7881, 0x01BC7B38, 0x02993754, 0x029937F5, 0x02993847, 0x02993B0E,
    0x02993F02, 0x02993F61, 0x029A2400, 0x029A24BD, 0x029A2514, 0x029A256F,
    0x029A25F3, 0x029A2647, 0x02F2E1EF, 0x02F2E2C8, 0x02F2E369, 0x02F2E443,
    0x02F2E578, 0x02F2E61C, 0x02F2E6C3, 0x02F2E76A, 0x02F2E811, 0x02F2E9F5,
    0x02F2EAC2, 0x02F2EBF3, 0x02F2EDC7, 0x02F2EE6B, 0x032FEF35, 0x03869A0B,
    0x0386BA4C, 0x0386E991, 0x0408F83B, 0x04091274, 0x041FFD70,
    0x041FFF60, 0x04236D08, 0x04236D39, 0x04236F8A, 0x04237047, 0x042371DC,
    0x04237299, 0x04237438, 0x042374F2, 0x04237DF8, 0x04237E29, 0x04238604,
    0x0423863B, 0x042386AF, 0x0423876C, 0x042388FB, 0x042389A7, 0x042389E9,
    0x04238FF2, 0x0423902F, 0x04239054, 0x0423907A, 0x04239482, 0x04239519,
    0x042395B4, 0x042397B4, 0x0423999D, 0x04239B6C, 0x04239C2E, 0x04239E0F,
    0x062B7295, 0x062B748D, 0x0643D7C7, 0x0643D851,
    0x0643DA2F, 0x064AE926, 0x064AEAF9, 0x064EF62E, 0x08B89402, 0x08B89437,
];

/// Admit only retail callers not owned by an existing arm. Host (Rust) or
/// scene-code thunk return words, e.g. ph_g4's Rust replay of 01BC6540,
/// are existing-owner replays and take stock. Since r46-m1 a thunk that
/// replays a relocated stock call and jumps back reaches the callee with the
/// original ELF return word (`attach_ps5_return_words`); every such 01BC6540
/// site in the integrated stage is listed in `EXISTING_ARM_RETURNS`, so the
/// arm keeps precedence.
fn caller_admitted(image: usize, frame: *mut u64, which: u32) -> bool {
    let slot = if which == WHICH_TEXTURE_BACKING { F_STACK_TAIL8 - 1 } else { F_STACK - 1 };
    return_admitted(image, unsafe { *frame.add(slot) } as usize)
}

/// Same rule for a bare return word (the keyed-root publication hook reads it
/// from the `01BC6540` frame instead of a saved-register frame).
pub(crate) fn return_admitted(image: usize, ret: usize) -> bool {
    let Some(elf) = ret.checked_sub(image + PE) else { return false };
    // ELF text (.elf0) is 0..08F6A000; thunk/host return words are outside.
    elf < 0x08F6_A000 && EXISTING_ARM_RETURNS.binary_search(&(elf as u32)).is_err()
}

/// These producers pass a borrowing contract to ConfigureRetailTextureBackingAndLayout
/// (`01BCC4E0`, cfg+0x10), not a CPU upload (cfg+0). The contract belongs to the
/// producer even if its handle resolves to NULL. Do not let a failed resolution
/// fall through to the generic empty-native-image arm.
fn is_borrowed_texture_caller(ret: usize) -> bool {
    // 0184DDFE has two cfg setup paths. Both carry a borrowed owner span
    // (0184DB70 common storage and 0184DD7D handle-backed storage).
    matches!(ret, 0x0184DE03 | 0x03005995 | 0x03FB04DF | 0x081A249D | 0x08D4E9FD)
}

/// Return word of `0184DDFE call 01BCBCD0` in the regular-frame texture owner `0184DAF0`. Both of
/// its cfg arms (fixed 512x1024 and per-owner geometry) hand the engine's streaming placement
/// `{address cfg+0x10, span cfg+0x18}` with no seed data (cfg+0/+8 zero). The only writers and
/// readers of that placement are the frame passes, which reach the root through the native
/// view owners, so the native image owns its own memory and the placement is held as a lease
/// (`PlacementRegistry`) until the last native image reference is dropped.
const FRAME_TEXTURE_RETURN: usize = 0x0184_DE03;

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
        let lease = match crate::startup_postgroup_map::PLACEMENT
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .claim_exclusive(address, span, address)
        {
            Ok(l) => l,
            Err(e) => {
                eprintln!("texfamily frame texture: {e:#}");
                return Ok((REJECT, 0));
            }
        };
        let mut b = *a;
        b.storage_borrowed = true;
        let result = build_fresh_backing(image, &b, None, Some(BorrowedPlacement { address, lease }));
        if crate::startup_witness_trace::enabled() {
            if let Ok((DONE, backing)) = &result {
                crate::startup_witness_trace::emit("g14", FRAME_TEXTURE_RETURN as u32,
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
        for ret in [0x0184DE03, 0x03005995, 0x03FB04DF, 0x081A249D, 0x08D4E9FD] {
            assert!(is_borrowed_texture_caller(ret));
            assert!(!is_borrowed_texture_caller(ret - 5));
            assert!(!is_borrowed_texture_caller(ret + 1));
        }
        assert!(!is_borrowed_texture_caller(CURVE_TABLE_RETURN));
        // Direct slab reconfigure enters 01BCC4E0 without passing this hook.
        assert!(!is_borrowed_texture_caller(0x03006263));
        assert_eq!(borrowed_texture_status(false), STOCK);
        assert_eq!(borrowed_texture_status(true), REJECT);
    }
}

/// Legacy descriptor pools popped by stock `01BCADB0` (sinks; no native owner fills them). The
/// texture path (`req+0x19 != 1`) traps at `01BCB387` when the free index `[0E3BEC50]` equals
/// `[0E3BEC44]`; the buffer path (`req+0x19 == 1`) traps at `01BCB390` when `[0E3BECA0]` equals
/// `[0E3BEC94]` (01BCAE33..01BCAE48, 01BCB234..01BCB240).
const TEXTURE_POOL_FREE: usize = 0x0E3B_EC50;
const TEXTURE_POOL_END: usize = 0x0E3B_EC44;
const BUFFER_POOL_FREE: usize = 0x0E3B_ECA0;
const BUFFER_POOL_END: usize = 0x0E3B_EC94;
/// Return word of `03006321`'s `call 01BCADB0`: the one publication the native view serves.
const NORMALIZED_INLINE_RETURN: usize = 0x0300_6321;

/// Typed refusal of an admitted caller: the stock body would reach a console sink (legacy
/// descriptor pool pop at `01BCADB0`, or console storage from the `0E7911A8` allocators in
/// `01BCC4E0`). Printed once per (which, caller, check); the thunk then takes its focused UD2.
fn refuse(which: u32, ret_elf: usize, check: &str, detail: std::fmt::Arguments<'_>) -> u32 {
    static SEEN: Mutex<Option<std::collections::HashSet<(u32, usize, String)>>> = Mutex::new(None);
    let first = SEEN
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(Default::default)
        .insert((which, ret_elf, check.to_owned()));
    if first {
        eprintln!("SkylineVice texfamily refusal: which={which} caller ELF {ret_elf:08X}: {check} ({detail})");
    }
    REJECT
}

/// Admitted `01BCBCD0` callers never fall to stock except where stock itself returns NULL before
/// any console work (null/invalid description) or the borrowed-storage producer contract without
/// an inline view (stock stores `cfg+0x10` and returns). Everything else stock would allocate
/// console storage and, with flag 8, pop the empty legacy pool at `01BCC10C` (r46 stop).
unsafe fn texture_backing_stock(image: usize, ret_elf: usize, a: &BackingArgs, check: &str) -> u32 {
    let detail = unsafe {
        let d = read_desc(a.desc);
        format!("desc w={} h={} cnt={} kind={} fmt={:#x} mips={} f13={:#x} flags={:#x} tag={:#x} cfg={:#x} existing={:#x} existing_native={}",
            d.w, d.h, d.cnt, d.kind, d.fmt, d.mips, d.f13, a.flags, a.tag, a.cfg, a.existing,
            a.existing != 0 && resolve_backing(image, a.existing).is_some())
    };
    refuse(WHICH_TEXTURE_BACKING, ret_elf, check, format_args!("{detail}"))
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
        if a.flags & 0x60 != 0 && a.clear == 0 {
            return "clear-colour-pointer-null";
        }
        let table_entry: u32 = rd(g(image, FORMAT_BITS) + 4 * (d.fmt as usize).wrapping_sub(1));
        if d.fmt == 0 || bytes_per_element(d.fmt, table_entry) == 0 || linear_elements(&d).is_none() {
            return "format-table-or-size";
        }
        if d.samples != 0 || d.kind > 3 || d.mips == 0 {
            return "image-shape-not-lowered";
        }
        if !is_depth_class(&d) && engine_format_to_vk_mapped(d.fmt, 0).is_none() {
            return "engine-format-not-in-vk-table";
        }
        if is_depth_class(&d) && depth_vk(d.fmt).is_none() {
            return "depth-format-not-lowered";
        }
        "vk-format-features-or-allocation-or-inline-view"
    }
}

fn run(image: usize, frame: *mut u64, which: u32) -> Result<u32> {
    unsafe {
        if !caller_admitted(image, frame, which) {
            return Ok(STOCK);
        }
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
                let (st, rec) = root_record(image, &a, key)?;
                if st == DONE {
                    rax(rec);
                }
                Ok(st)
            }
            WHICH_COLOR_BACKING => {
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
                if arg(frame, F_STACK - 1) as usize == g(image, PLACED_TARGET_RETURN) {
                    a.storage_borrowed = borrowed_storage_cfg(&a);
                }
                let (st, p) = create_backing(image, &a)?;
                if st == DONE {
                    rax(p);
                }
                Ok(st)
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
                let ret = arg(frame, F_STACK_TAIL8 - 1) as usize - g(image, 0);
                // Stock returns NULL before any console work for a null/invalid description
                // (01BCBCF2..01BCBF9F); that original failure path stays stock for every caller.
                if a.desc == 0 || !desc_valid(&read_desc(a.desc)) {
                    return Ok(STOCK);
                }
                if is_borrowed_texture_caller(ret) {
                    let native_shell = a.existing != 0 && resolve_backing(image, a.existing).is_some();
                    if ret == FRAME_TEXTURE_RETURN && a.existing == 0 {
                        let (st, p) = admit_frame_texture(image, &a)?;
                        if st == DONE {
                            rax(p);
                        } else if st == STOCK && a.flags & 8 != 0 {
                            return Ok(texture_backing_stock(image, ret, &a,
                                "frame-texture-placement-not-admitted-inline-view-would-pop-legacy-pool"));
                        }
                        return Ok(st);
                    }
                    let st = borrowed_texture_status(native_shell);
                    if st == STOCK && a.flags & 8 != 0 {
                        // 01BCC050: flag 8 continues into 01BCADB0 at 01BCC10C (legacy pool).
                        return Ok(texture_backing_stock(image, ret, &a,
                            "borrowed-shell-inline-view-would-pop-legacy-pool"));
                    }
                    return Ok(st);
                }
                if ret == CURVE_TABLE_RETURN {
                    let native_old = a.existing != 0 && resolve_backing(image, a.existing).is_some();
                    if a.existing != 0 && !native_old {
                        return Ok(texture_backing_stock(image, ret, &a, "existing-backing-not-native"));
                    }
                    let pixels = if a.tag == 0 && a.flags == 8 && a.a3 == 0 && a.init_a5 == 0 && a.cfg != 0
                        && rd::<u64>(a.cfg + 16) == 0
                    {
                        let source: usize = rd(a.cfg);
                        let d = read_desc(a.desc);
                        let rows: u32 = rd(g(image, CURVE_TABLE_ROWS));
                        let length: usize = rd(a.cfg + 8);
                        curve_table_bytes(&d, rows, length)
                            .filter(|&bytes| source != 0 && source.checked_add(bytes).is_some())
                            .map(|bytes| (source, bytes))
                    } else {
                        None
                    };
                    if let Some(pixels) = pixels {
                        match build_backing(image, &a, Some(pixels)) {
                            Ok((DONE, p)) => { rax(p); return Ok(DONE); }
                            Err(e) => {
                                eprintln!("texfamily CPU curve table upload: {e:#}");
                                if native_old { return Ok(REJECT); }
                                rax(0); // stock failed configuration returns NULL before publication
                                return Ok(DONE);
                            }
                            Ok(_) => {}
                        }
                    }
                    // A previously native shell cannot go through stock descriptor retirement, and a
                    // fresh one would allocate console storage and pop the legacy pool (flag 8).
                    return Ok(texture_backing_stock(image, ret, &a, if native_old {
                        "curve-table-rows-or-span-mismatch-on-native-shell"
                    } else {
                        "curve-table-rows-or-span-mismatch"
                    }));
                }
                // Shared primitive: an empty image or one CPU-seeded subresource (`cpu_seed`).
                let pixels = match cpu_seed(image, &a) {
                    Seed::Empty => None,
                    Seed::Pixels(p) => Some(p),
                    Seed::Refused(check) => return Ok(texture_backing_stock(image, ret, &a, check)),
                };
                match build_backing(image, &a, pixels) {
                    Ok((DONE, p)) => {
                        rax(p);
                        Ok(DONE)
                    }
                    Ok((REJECT, _)) => Ok(texture_backing_stock(image, ret, &a, "engine-allocator-failed-for-tag-node")),
                    Ok(_) => Ok(texture_backing_stock(image, ret, &a, backing_decline_reason(image, &a))),
                    Err(e) if pixels.is_some() && !(a.existing != 0 && resolve_backing(image, a.existing).is_some()) => {
                        // Stock 01BCC4E0 failure frees the shell and returns NULL (01BCC11E).
                        eprintln!("texfamily CPU seed upload for caller ELF {ret:08X}: {e:#}");
                        rax(0);
                        Ok(DONE)
                    }
                    Err(e) => {
                        eprintln!("texfamily backing for caller ELF {ret:08X}: {e:#}");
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
                }
                Ok(st)
            }
            WHICH_DEPTH_VIEW | WHICH_AUX_COLOR_VIEW => {
                let (b, r, e) = (arg(frame, F_RDI) as usize, arg(frame, F_RSI) as usize, arg(frame, F_RDX) as usize);
                if r == 0 {
                    return Ok(STOCK);
                }
                let multi_view = which == WHICH_DEPTH_VIEW
                    && arg(frame, F_STACK - 1) as usize == g(image, MULTI_VIEW_TARGET_RETURN);
                let (st, rec) = target_view(image, b, r, e, which == WHICH_DEPTH_VIEW, multi_view)?;
                if st == DONE {
                    rax(rec);
                } else if st == STOCK && crate::startup_witness_trace::enabled() {
                    // r26-s11: 0386A7B4 (which 4) replayed stock in the r25 witness boot with no reason
                    // recorded. Name why the native view declined, once per (which, caller, reason).
                    let reason = target_view_stock_reason(image, b, r, which == WHICH_DEPTH_VIEW);
                    let ret = crate::startup_witness_trace::elf_va(image, arg(frame, F_STACK - 1) as usize);
                    if crate::startup_witness_trace::first("texfamily_view_stock", (u64::from(which) << 40) | (u64::from(ret) << 8) | reason.0 as u64) {
                        crate::startup_witness_trace::emit("g7", ret, "texfamily_view_stock_reason", format_args!(
                            "ret={ret:08X} which={which} reason={} backing={b:#x} req_mip_slice_n_fmt={}", reason.1, reason.2));
                    }
                }
                Ok(st)
            }
            WHICH_NORMALIZED_VIEW => {
                // The caller, not the descriptor helper, identifies the publication slot.
                let ret_elf = (arg(frame, F_STACK - 1) as usize).wrapping_sub(g(image, 0));
                if ret_elf != NORMALIZED_INLINE_RETURN {
                    // Every other caller's stock body pops a legacy descriptor pool. Stock
                    // `01BCC10C` (inline view of a stock-built 01BCBCD0 backing) is unreachable
                    // for admitted 01BCBCD0 callers now (r48-o1); the stock bodies of 01BC7E10
                    // (01BC8254), 01BC9780 (01BC9AD2/01BC9CA5), 01BCA490 (01BCA5F5/01BCA95C) and
                    // 08530xxx reach it only after their own primitive replayed stock.
                    let req = arg(frame, F_RSI) as usize;
                    if req == 0 {
                        return Ok(STOCK); // stock dereferences the request; keep its failure
                    }
                    let buffer = rd::<u8>(req + 0x19) == 1;
                    let (pool, free, end) = if buffer {
                        ("buffer pool 0E3BEC80 (INT 41 at 01BCB390)", BUFFER_POOL_FREE, BUFFER_POOL_END)
                    } else {
                        ("texture pool 0E3BEC30 (INT 41 at 01BCB387)", TEXTURE_POOL_FREE, TEXTURE_POOL_END)
                    };
                    let (free, end) = (rd::<u32>(g(image, free)), rd::<u32>(g(image, end)));
                    if free == end {
                        let backing = arg(frame, F_RDI) as usize;
                        return Ok(refuse(which, ret_elf, "legacy-descriptor-pool-empty", format_args!(
                            "{pool}; backing={backing:#x} backing_native={} req_ty={} req_b24={} free={free} end={end}",
                            resolve_backing(image, backing).is_some(), rd::<u8>(req + 0x19), rd::<u8>(req + 0x18))));
                    }
                    if crate::startup_witness_trace::enabled()
                        && crate::startup_witness_trace::first("texfamily_pool_live", ret_elf as u64)
                    {
                        crate::startup_witness_trace::emit("g9", ret_elf as u32, "texfamily_legacy_pool_live", format_args!(
                            "ret={ret_elf:08X} {pool} free={free} end={end}"));
                    }
                    return Ok(STOCK);
                }
                match normalized_inline_view(
                    image, arg(frame, F_RDI) as usize, arg(frame, F_RSI) as usize,
                    arg(frame, F_RDX) as u32,
                ) {
                    Ok((st, value)) => {
                        if st == DONE { rax(value); }
                        Ok(st)
                    }
                    Err(e) => {
                        eprintln!("texfamily normalized inline view: {e:#}");
                        Ok(REJECT)
                    }
                }
            }
            WHICH_STATE_BLOCK => {
                let (b, mips, slices, flags) = (arg(frame, F_RDI) as usize, arg(frame, F_RSI) as u32, arg(frame, F_RDX) as u32, arg(frame, F_RCX) as u8);
                // Admitted only while the unported device init has not published the id freelist.
                if b == 0 || rd::<u64>(g(image, REGISTRY_FREELIST)) != 0 {
                    if crate::startup_witness_trace::enabled() {
                        // r26-s11: the 0E3B51E0 freelist gate. Value and receiver at the first stock replay per caller.
                        let ret = crate::startup_witness_trace::elf_va(image, arg(frame, F_STACK - 1) as usize);
                        if crate::startup_witness_trace::first("texfamily_state_gate", u64::from(ret)) {
                            crate::startup_witness_trace::emit("g7", ret, "texfamily_state_block_gate", format_args!(
                                "ret={ret:08X} receiver={b:#x} freelist_0E3B51E0={:#x} mips={mips} slices={slices} flags={flags:#x}",
                                rd::<u64>(g(image, REGISTRY_FREELIST))));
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
                    let initial = rd::<u32>(g(image, STATE_TABLE) + 4 * state_kind(flags) as usize) | 0x1000_0000;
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
/// REJECT (focused UD2).
///
/// # Safety
/// `image` is the mapped retail image and `frame` the live saved-register frame.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_texfamily(image: usize, frame: *mut u64, which: u32) -> u32 {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(image, frame, which))) {
        Ok(Ok(s)) => {
            if s == STOCK && crate::startup_witness_trace::enabled() {
                let slot = if which == WHICH_TEXTURE_BACKING { F_STACK_TAIL8 - 1 } else { F_STACK - 1 };
                let ret = crate::startup_witness_trace::elf_va(image, unsafe { arg(frame, slot) } as usize);
                if crate::startup_witness_trace::first("texfamily_stock", (u64::from(which) << 32) | u64::from(ret)) {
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
                        WHICH_STATE_BLOCK => format!(" freelist={:#x}", unsafe { rd::<u64>(g(image, REGISTRY_FREELIST)) }),
                        _ => String::new(),
                    };
                    crate::startup_witness_trace::emit("g9", ret, "texfamily_stock_return", format_args!(
                        "ret={ret:08X} which={which} caller_admitted={}{detail}", caller_admitted(image, frame, which) as u8));
                }
            }
            s
        }
        Ok(Err(e)) => {
            eprintln!("texfamily({which}): {e:#}");
            STOCK
        }
        Err(_) => REJECT,
    }
}

/// Retire every native generation (views, then backings) for `image`; call before device teardown.
///
/// # Safety
/// `image` is the mapped retail image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_texfamily_retire(image: usize, backing: usize) -> u32 {
    if backing == 0 {
        retire_all(image);
        1
    } else {
        retire_backing(image, backing) as u32
    }
}

/// 01BCBAB0 (descriptor release of a record that is being re-initialised): true when the record's
/// `+0x18` word is a native token (live and owned by `record`, or retired). A live token retires its
/// record; either way the stock pool release (bounds test -> INT41 on a non-pool word) must be
/// skipped and the stock tail `[record+0x18] = 0` run instead. Never dereferences the token.
pub(crate) fn release_guard(image: usize, record: usize, token: usize) -> bool {
    if token == 0 || token & 15 != 0 {
        return false;
    }
    let live = with_bank(image, |b| b.records.get(&record).is_some_and(|r| &*r.token as *const Token as usize == token));
    if live {
        return retire_record(image, record);
    }
    RETIRED.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|set| set.contains(&token))
}

/// Destructor retire cuts (EXISTING stock bodies replayed afterwards, which free the memory).
/// which 0: the 32/168/1056-byte sized-free entries 003A4C90 / 03645520 / 0306AA20, `ptr` = the
/// record being freed. which 1: the shared backing destructor body (002F2630 entry, covering the
/// deleting destructor 002F2490, the slot-0 thunk 0854E9F0 and the devirtualised `call 2F2630; free`
/// sequences) and the five inlined copies of that body (2EF1A0 x2, C8C3A0, C94A80, 626C080), `ptr` =
/// the backing; its records, state block and backing are retired. which 2: 01BCBAB0+0xA, `ptr` = the
/// record whose `+0x18` descriptor word is released; returns 1 when that word is a native token and
/// the stock pool release must be skipped (DONE jumps to 01BCBB6B), else 0. All others return 0
/// (replay the stock window).
///
/// # Safety
/// `image` is the mapped retail image; for `which == 2` `ptr` is a readable guest record.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_texfamily_free(image: usize, _frame: *mut u64, which: u32, ptr: usize) -> u32 {
    std::panic::catch_unwind(|| match which {
        0 => {
            retire_record(image, ptr);
            // 003A4C90 is also slot 1 of the raw-view vtable 0A295F50 (pool-view aliases, r41-h1).
            if let Err(error) = crate::startup_prim_poolviews::retire(image, ptr) {
                eprintln!("SkylineVice pool view retire at 003A4C90: {error:#}");
            }
            0
        }
        1 => {
            retire_backing(image, ptr);
            0
        }
        2 if ptr != 0 => release_guard(image, ptr, unsafe { rd::<usize>(ptr + 0x18) }) as u32,
        _ => 0,
    })
    .unwrap_or(0)
}
