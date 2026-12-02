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
use std::sync::{Arc, Mutex, atomic::{AtomicU64, Ordering}};

use crate::renderer_memory::with_startup_device;

pub(crate) const STOCK: u32 = 0;
pub(crate) const DONE: u32 = 1;
pub(crate) const REJECT: u32 = 2;

pub(crate) const WHICH_ROOT: u32 = 0; // 01BC6540
pub(crate) const WHICH_SAMPLED_VIEW: u32 = 1; // 01BCA490
pub(crate) const WHICH_DEPTH_VIEW: u32 = 2; // 01BCA250
pub(crate) const WHICH_STATE_BLOCK: u32 = 3; // 01BCB3A0
pub(crate) const WHICH_AUX_COLOR_VIEW: u32 = 4; // 01BC71C0
pub(crate) const WHICH_TEXTURE_BACKING: u32 = 5; // 01BCBCD0
pub(crate) const WHICH_COLOR_BACKING: u32 = 6; // 01BC7E10

const PE: usize = 0x10000;
const VT_BACKING: usize = 0x0A39_8C50;
const VT_ROOT: usize = 0x0A39_8DB8;
const VT_DEPTH: usize = 0x0A39_8D78;
const VT_COLOR: usize = 0x0A39_8CF8;
const VT_VIEW: usize = 0x0A39_8DE0;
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
// Same signature as `crate::startup_prim_formats::engine_format_to_vk` (published in
// target/prim-formats-api.md). Replace this module by that `use` when it lands.
pub(crate) mod formats {
    //! Integrated: the central title table (`crate::startup_prim_formats`),
    //! restricted to this owner's former non-block colour code set. Views are
    //! created without a component mapping, so codes whose title lane route is
    //! not identity (15/57/5B/41/73/7F) are refused (stock replay).
    pub(crate) use crate::startup_prim_formats::EngineVkFormat;

    const OWNER_CODES: &[u8] = &[0x02, 0x03, 0x04, 0x06, 0x07, 0x08, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e, 0x10, 0x11, 0x12, 0x14, 0x15, 0x16, 0x18, 0x19, 0x1a, 0x1c, 0x1d, 0x1e, 0x1f, 0x20, 0x22, 0x23, 0x24, 0x25, 0x26, 0x28, 0x29, 0x2a, 0x2b, 0x31, 0x32, 0x33, 0x34, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x3b, 0x3d, 0x3e, 0x3f, 0x40, 0x41, 0x43, 0x55, 0x56, 0x57, 0x5b, 0x73, 0x76, 0x7f];

    pub(crate) fn engine_format_to_vk(code: u8, view_mode: u8) -> Option<EngineVkFormat> {
        if view_mode != 0 || !OWNER_CODES.contains(&code) {
            return None;
        }
        crate::startup_prim_formats::engine_format_to_vk(code, view_mode)
            .filter(|m| {
                let i = ash::vk::ComponentSwizzle::IDENTITY;
                let c = m.swizzle;
                [c.r, c.g, c.b, c.a] == [i; 4]
            })
    }
}
use formats::engine_format_to_vk;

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

/// Texel count of the linear mip chain (what stock stores at backing+8 as bytes/bytes-per-element,
/// but computed without the console tiling size). Inferred substitute; see handoff.
pub(crate) fn linear_elements(d: &Desc) -> Option<u64> {
    let mut total = 0u64;
    for m in 0..d.mips as u32 {
        let w = (d.w as u64 >> m).max(1);
        let h = (d.h as u64 >> m).max(1);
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
    views: Mutex<Vec<vk::ImageView>>,
}
impl Drop for NativeImage {
    fn drop(&mut self) {
        unsafe {
            for v in self.views.lock().unwrap().drain(..) {
                self.dev.destroy_image_view(v, None);
            }
            self.dev.destroy_image(self.image, None);
            self.dev.free_memory(self.memory, None);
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
pub(crate) fn resolve_state(image: usize, backing: usize) -> Option<Vec<u32>> {
    with_bank(image, |b| b.states.get(&backing).map(|s| s.states.clone()))
}
pub(crate) fn is_token(ptr: usize) -> bool {
    ptr != 0 && unsafe { rd::<u32>(ptr) } == TOKEN_MAGIC
}

/// Retire views before roots; the Vulkan objects die when the last `Arc` lease is dropped.
pub(crate) fn retire_backing(image: usize, backing: usize) -> bool {
    with_bank(image, |b| {
        b.records.retain(|_, r| r.backing != backing);
        b.states.remove(&backing);
        b.backings.remove(&backing).is_some()
    })
}
pub(crate) fn retire_record(image: usize, record: usize) -> bool {
    with_bank(image, |b| b.records.remove(&record).is_some())
}
pub(crate) fn retire_all(image: usize) {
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
    let mut g = BANKS.lock().unwrap_or_else(|e| e.into_inner());
    let Some(m) = g.as_mut() else { return false };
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
    let format = if depth {
        match depth_vk(d.fmt) {
            Some(f) => f,
            None => return Ok(None),
        }
    } else {
        match engine_format_to_vk(d.fmt, 0) {
            Some(f) => f.format,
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
            views: Mutex::new(Vec::new()),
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
            &vk::ImageViewCreateInfo::default().image(img.image).view_type(r.view_type).format(format).subresource_range(range),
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
    Box::new(Token {
        magic: TOKEN_MAGIC,
        role: role as u32,
        generation,
        backing: backing as u64,
        record: record as u64,
        view: view.as_raw(),
        id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
        pad: 0,
    })
}

// ---------------------------------------------------------------- backing construction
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
}

unsafe fn create_backing(image: usize, a: &BackingArgs) -> Result<(u32, usize)> {
    unsafe {
        // Replays: legacy re-initialisation, initial-data configuration, invalid description.
        if a.existing != 0 || a.cfg != 0 {
            return Ok((STOCK, 0));
        }
        let d = read_desc(a.desc);
        if !desc_valid(&d) {
            return Ok((STOCK, 0)); // stock returns NULL for the same input
        }
        if a.flags & 0x60 != 0 && a.clear == 0 {
            return Ok((STOCK, 0)); // stock dereferences the clear colour; keep its behaviour
        }
        let table_entry: u32 = rd(g(image, FORMAT_BITS) + 4 * (d.fmt as usize).wrapping_sub(1));
        let bpe = bytes_per_element(d.fmt, table_entry);
        let (Some(elements), true) = (linear_elements(&d), d.fmt != 0 && bpe != 0) else {
            return Ok((STOCK, 0));
        };
        let Some(native) = make_image(&d)? else { return Ok((STOCK, 0)) };
        let native = Arc::new(native);
        let size = 96 + if a.flags & 8 != 0 { 32 } else { 0 };
        // Inline sampled view (flag 8): validated and created before any guest write.
        let mut aux: Option<(Role, vk::ImageView, ViewRange, u8)> = None;
        if a.flags & 8 != 0 {
            let mut req = ViewReq { w0: a.plus76 as u32, first_mip: 0, mips: 0xF, first_layer: 0, layers: 0xFFF, w5: 0, b24: matches!(d.fmt, 20 | 36 | 55 | 118) as u8, ty: 0, fmt: 0 };
            normalize_view_request(&d, &mut req);
            let (ty, k4) = view_type_kind(&d, 0);
            let Some(vt) = vk_view_type(ty) else { return Ok((STOCK, 0)) };
            let scale = if matches!(vt, vk::ImageViewType::CUBE | vk::ImageViewType::CUBE_ARRAY) { 6 } else { 1 };
            let (fl, nl) = if vt == vk::ImageViewType::TYPE_3D { (0, 1) } else { (req.first_layer * scale, req.layers.max(1) * scale) };
            let r = ViewRange { view_type: vt, first_mip: req.first_mip, mips: req.mips.max(1), first_layer: fl, layers: nl };
            let Some((view, range)) = make_view(&native, r, Role::Sampled, None)? else { return Ok((STOCK, 0)) };
            aux = Some((Role::Sampled, view, range, (16 * ty) | k4));
        }
        let Some(p) = engine_alloc(image, size, 8) else { return Ok((STOCK, 0)) };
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
        // InitializeTargetResourceRegistryEntry, CPU part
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
        let mut clear = [0f32; 4];
        if a.flags & 0x60 != 0 {
            clear = rd(a.clear);
        }
        let generation = GENERATION.fetch_add(1, Ordering::Relaxed);
        let backing = Arc::new(NativeBacking { image: native.clone(), desc: d, generation, clear });
        // per-subresource state block (01BCB3A0 contents)
        let initial: u32 = rd::<u32>(g(image, STATE_TABLE) + 4 * state_kind(a.flags as u8) as usize) | 0x1000_0000;
        let slices = if d.kind == 3 { 1 } else { d.cnt.max(1) as usize };
        let states = vec![initial; d.mips as usize * slices];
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
            if rd::<u64>(existing) != g(image, VT_VIEW) as u64 {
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
            match engine_format_to_vk(req.fmt, 0) {
                Some(f) => Some(f.format),
                None => return Ok((STOCK, 0)),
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
            wr::<u64>(rec, g(image, VT_VIEW) as u64);
            wr::<u64>(rec + 8, 0);
            wr::<u16>(rec + 16, 532);
            wr::<u32>(rec + 18, u32::MAX);
            wr::<u16>(rec + 22, u16::MAX);
            wr::<u64>(rec + 24, 0);
            rec
        };
        // stock writes the mutated (clamped) request back
        req = work;
        write_req(req_p, &req);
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
unsafe fn target_view(image: usize, backing: usize, req_p: usize, existing: usize, depth: bool) -> Result<(u32, usize)> {
    unsafe {
        if backing == 0 || is_deferred(backing) {
            return Ok((STOCK, 0));
        }
        let Some(bk) = resolve_backing(image, backing) else { return Ok((STOCK, 0)) };
        let d = bk.desc;
        if depth != bk.image.depth {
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
        let role = if depth { Role::DepthAttachment } else { Role::ColorAttachment };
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

unsafe fn root_record(image: usize, a: &BackingArgs, key: u32) -> Result<(u32, usize)> {
    unsafe {
        if key != 0 || a.existing != 0 {
            return Ok((STOCK, 0)); // transient arm and root re-targeting stay guest bookkeeping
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
    0x0386BA4C, 0x0386E991, 0x0408F83B, 0x04091274, 0x041EA6E4, 0x041FFD70,
    0x041FFF60, 0x04236D08, 0x04236D39, 0x04236F8A, 0x04237047, 0x042371DC,
    0x04237299, 0x04237438, 0x042374F2, 0x04237DF8, 0x04237E29, 0x04238604,
    0x0423863B, 0x042386AF, 0x0423876C, 0x042388FB, 0x042389A7, 0x042389E9,
    0x04238FF2, 0x0423902F, 0x04239054, 0x0423907A, 0x04239482, 0x04239519,
    0x042395B4, 0x042397B4, 0x0423999D, 0x04239B6C, 0x04239C2E, 0x04239E0F,
    0x04249131, 0x062B7295, 0x062B748D, 0x062FF19D, 0x0643D7C7, 0x0643D851,
    0x0643DA2F, 0x064AE926, 0x064AEAF9, 0x064EF62E, 0x08B89402, 0x08B89437,
];

/// Admit only retail callers not owned by an existing arm. Host (Rust) or
/// scene-code thunk return words, e.g. ph_g4's Rust replay of 01BC6540,
/// are existing-owner replays and take stock.
fn caller_admitted(image: usize, frame: *mut u64, which: u32) -> bool {
    let slot = if which == WHICH_TEXTURE_BACKING { F_STACK_TAIL8 - 1 } else { F_STACK - 1 };
    let ret = unsafe { *frame.add(slot) } as usize;
    let Some(elf) = ret.checked_sub(image + PE) else { return false };
    // ELF text (.elf0) is 0..08F6A000; thunk/host return words are outside.
    elf < 0x08F6_A000 && EXISTING_ARM_RETURNS.binary_search(&(elf as u32)).is_err()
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
                let a = BackingArgs {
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
                };
                if a.desc == 0 {
                    return Ok(STOCK);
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
                };
                if a.desc == 0 {
                    return Ok(STOCK);
                }
                let (st, p) = create_backing(image, &a)?;
                if st == DONE {
                    rax(p);
                }
                Ok(st)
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
                let (st, rec) = target_view(image, b, r, e, which == WHICH_DEPTH_VIEW)?;
                if st == DONE {
                    rax(rec);
                }
                Ok(st)
            }
            WHICH_STATE_BLOCK => {
                let (b, mips, slices, flags) = (arg(frame, F_RDI) as usize, arg(frame, F_RSI) as u32, arg(frame, F_RDX) as u32, arg(frame, F_RCX) as u8);
                // Admitted only while the unported device init has not published the id freelist.
                if b == 0 || rd::<u64>(g(image, REGISTRY_FREELIST)) != 0 {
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
        Ok(Ok(s)) => s,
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
