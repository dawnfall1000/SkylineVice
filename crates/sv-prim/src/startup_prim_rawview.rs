//! Native raw/typed buffer views for the retail raw-view constructor
//! `0135DB40` (ELF VA; PE RVA = VA + 0x10000).
//!
//! Stock contract (original ELF, private IDA copy, static):
//! `0135DB40(RDI=root, RSI=&mut {first:u32,count:u32,selector:u32}, RDX=prior view) -> RAX view`.
//! * Null root asserts at `0135E038` (INT 41) and continues.
//! * Immediate arm (root+0x10 bit 2 set, or no tag-2 entry in root+0x30, or
//!   tag-2 entry +0x11 == 0xFF): reuses `prior` after `01BCBAB0(prior)` or
//!   allocates a 0x20-byte record (vtable `0A295F50`), stores +08 root,
//!   +10 type 0x14, +12/+16 = -1, clamps the recipe in place and calls
//!   `0135E150`, which takes a slot from the legacy pool `0E3BEC80`
//!   (INT 41 `0135E49C` on exhaustion), stores it at view+0x18 and encodes a
//!   16-byte buffer descriptor through `0135FE50`. Descriptor failure frees
//!   the record (`003A4CA0`) and returns null.
//! * Deferred arm (tag-2 entry +0x11 != 0xFF): same record/clamp, calls
//!   `0135E150` only if the entry is materialized (+0x10 == 1), then appends
//!   a 0x40-byte record {view, first, count, selector} to the `0E3D1F10`
//!   list for slot entry+0x11 (or rewrites existing records of `prior`).
//!   The `0852FE10` drain (`0853093B -> 0135E150`) materializes it later;
//!   `08521AA0` unlinks and destroys a deferred view.
//!
//! Admission (r205, renderer cut rework phase 1) is by the primitive's engine
//! arguments only, never by caller identity:
//! * the root resolves in ANY native root registry ([`resolve_root`]: the
//!   registered owners in registration order, then the `startup_prim_misc`
//!   roots, then the `startup_rawview_pool` placed roots; first hit wins), and
//! * the clamped `{first, count, selector}` maps to a storage-buffer range the
//!   owner can express ([`shape`]: verified `vk_formats` element for typed
//!   views, 32-bit stock offset, range inside the backing and the device's
//!   `maxStorageBufferRange`). A typed view carries its Vulkan format as
//!   metadata; the `VkBufferView` is made by the consumer (`startup_texel_views`)
//!   only when the format reports `UNIFORM_TEXEL_BUFFER` and the element count
//!   is within `maxTexelBufferElements`.
//! The stock view record is always created by stock (allocator, reuse, clamp,
//! deferred queue). For an admitted view only the descriptor call (`0135DC79`
//! immediate, `0135E0BD` materialized) is replaced: guest view+0x18 stays null
//! and the native range is keyed by the stock view record. A deferred,
//! not-yet-materialized view runs stock as a subroutine and publishes after it.
//! Anything else (root in no registry, a shape the owner cannot express) runs
//! stock unchanged (the legacy buffer pool exists natively since `224086e`) and
//! is recorded once through `observe_once` with the root fields and the caller
//! return word (log only). Only unreadable guest memory stops.
//! Replacement (`RDX` prior view): stock releases the prior record through
//! `01BCBAB0` (`0135DEBB` immediate, `0135E089` deferred) before reusing it;
//! the shared release cut retires its native view there.
//! The shared entry thunk still gives the typed-grid immediate pair
//! (`startup_prim_typedgrid` DIRECT/INDIRECT_ADMISSIONS, returns `01BC508A` /
//! `01BC50AA`) first refusal: phase-2 debt of that module.

use crate::device_service::with_startup_device;
use sv_frame::startup_frame_commands::{FrameCommands, FrameGeneration};
use sv_vkcore::vk_formats::engine_format_to_vk;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

pub const ELF_TO_PE: usize = 0x10000;
pub const RAW_VIEW_ENTRY: u32 = 0x0135_DB40;
pub const DEFERRED_VIEW_DESTROY: u32 = 0x0852_1AA0;
static VIEW_VTABLE_ELF: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PrimRawviewGlobal0A295F50"));
static BITS_PER_FORMAT_ELF: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailEngineSelectorStrideBits"));
const VIEW_TYPE_RAW: u8 = 0x14;
/// Root kinds whose explicit selector is a byte width (bitset 0x308000080000).
const WIDTH_SELECTOR_KINDS: u64 = 0x3080_0008_0000;

pub const STATUS_STOCK: u32 = 0;
pub const STATUS_NATIVE: u32 = 1;
pub const STATUS_STOP: u32 = 2;
/// Native range/device-limit failure: immediate rejoins the stock free/null
/// branch; deferred destroys through `08521AA0` and returns null.
pub const STATUS_FAILURE: u32 = 3;
/// Entry only: run stock as a subroutine, then publish the late view.
pub const STATUS_LATE: u32 = 4;

// ------------------------------------------------------------ guest reads

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> isize;
    fn ReadProcessMemory(
        process: isize,
        address: *const u8,
        buffer: *mut u8,
        len: usize,
        read: *mut usize,
    ) -> i32;
}

fn read_guest<const N: usize>(address: usize) -> Result<[u8; N]> {
    ensure!(address != 0, "null guest pointer");
    let mut out = [0u8; N];
    let mut read = 0;
    // SAFETY: ReadProcessMemory validates readability; `out` is writable.
    let ok = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            address as *const u8,
            out.as_mut_ptr(),
            N,
            &mut read,
        )
    };
    ensure!(ok != 0 && read == N, "unreadable guest span {address:#x}");
    Ok(out)
}

fn u8_at(a: usize) -> Result<u8> {
    Ok(read_guest::<1>(a)?[0])
}
fn u16_at(a: usize) -> Result<u16> {
    Ok(u16::from_le_bytes(read_guest(a)?))
}
fn u32_at(a: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(read_guest(a)?))
}
fn u64_at(a: usize) -> Result<u64> {
    Ok(u64::from_le_bytes(read_guest(a)?))
}

/// Engine root (buffer backing) fields read by the stock constructor.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RootGeometry {
    pub count: u32,
    pub stride: u32,
    pub flags: u16,
}

impl RootGeometry {
    fn read(root: usize) -> Result<Self> {
        Ok(Self {
            count: u32_at(root + 8)?,
            stride: u32::from(u16_at(root + 0xc)?) & 0xfff,
            flags: u16_at(root + 0x10)?,
        })
    }
    fn kind(self) -> u32 {
        (u32::from(self.flags) >> 7) & 0x3f
    }
    fn width_selector(self) -> bool {
        let kind = self.kind();
        kind <= 0x2d && WIDTH_SELECTOR_KINDS & (1 << kind) != 0
    }
    fn is_raw_byte_kind(self) -> bool {
        self.flags & 0x1f80 == 0x1380 // kind 0x27
    }
    fn is_structured_kind(self) -> bool {
        self.flags & 0x1f00 == 0x1600 // kinds 0x2C/0x2D
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(C)]
pub struct Recipe {
    pub first: u32,
    pub count: u32,
    pub selector: u32,
}

impl Recipe {
    fn read(at: usize) -> Result<Self> {
        Ok(Self {
            first: u32_at(at)?,
            count: u32_at(at + 4)?,
            selector: u32_at(at + 8)?,
        })
    }
}

/// Tag-2 transient entry of root+0x30 (stock walk at `0135DCA9`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Schedule {
    Immediate,
    /// Deferred list slot (entry +0x11) and materialized flag (entry +0x10 == 1).
    Deferred { slot: u8, materialized: bool },
}

pub fn schedule(root: usize) -> Result<Schedule> {
    if u8_at(root + 0x10)? & 4 != 0 {
        return Ok(Schedule::Immediate);
    }
    let mut node = u64_at(root + 0x30)? as usize;
    let mut steps = 0;
    while node != 0 {
        let word = u64_at(node)?;
        if word & 7 == 2 {
            let slot = u8_at(node + 0x11)?;
            if slot == 0xff {
                return Ok(Schedule::Immediate);
            }
            return Ok(Schedule::Deferred {
                slot,
                materialized: u8_at(node + 0x10)? == 1,
            });
        }
        node = (word & !7) as usize;
        steps += 1;
        ensure!(steps < 4096, "root+0x30 tagged list does not terminate");
    }
    Ok(Schedule::Immediate)
}

// ------------------------------------------------------------ view shape

/// Shader-side interpretation of the range. Buffers are storage-buffer
/// ranges, never `VkBufferView` texel views.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ViewClass {
    /// Byte-addressed (stock descriptor stride 1, record type 3).
    Raw,
    /// Structured elements of `stride` bytes (root kind 0x2C/0x2D).
    Structured { stride: u32 },
    /// Typed elements; `engine_format` is the title selector (09E8DF00 table).
    Typed {
        engine_format: u8,
        format: vk::Format,
        stride: u32,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ViewShape {
    /// Byte offset of the first element from the root data base.
    pub offset: u64,
    /// Byte length addressed by the stock descriptor (records x stride).
    pub range: u64,
    pub records: u32,
    pub class: ViewClass,
}

fn bits_per_element(image: usize, selector: u32) -> Result<u32> {
    // Stock reads dword 09E8DC40[selector - 1] for selector 1..=0x7f (signed byte > 0).
    let byte = selector as u8;
    if byte == 0 || byte >= 0x80 {
        return Ok(0);
    }
    u32_at(image + ELF_TO_PE + (*BITS_PER_FORMAT_ELF) + 4 * usize::from(byte - 1))
}

/// Element width used by the stock clamp and offset (`0135DC16..0135DC2C`).
fn element_width(image: usize, root: RootGeometry, selector: u32) -> Result<u32> {
    if selector == 0 {
        Ok(root.stride)
    } else if root.width_selector() {
        Ok(selector)
    } else {
        Ok(bits_per_element(image, selector)? >> 3)
    }
}

/// Mirrors `0135E150` geometry and `0135FE50` record/stride fields. The input
/// recipe is the already clamped one (stock clamps before both arms).
pub fn shape(image: usize, root: RootGeometry, recipe: Recipe) -> Result<ViewShape> {
    let width = element_width(image, root, recipe.selector)?;
    let shift = if root.is_raw_byte_kind() { 2 } else { 0 };
    // Stock computes the element offset in 32 bits (`shlx r12d`/`imul r12d`).
    let wide = (u64::from(recipe.first) << shift) * u64::from(width);
    let offset = u64::from((recipe.first << shift).wrapping_mul(width));
    ensure!(wide == offset, "stock 32-bit view offset wraps ({wide:#x})");
    let (records, class) = if recipe.selector == 1 {
        // 0135E464: descriptor {count, fmt 5, sel 4, stride 1}, type 3 (raw).
        (recipe.count, ViewClass::Raw)
    } else if root.is_raw_byte_kind() {
        // 0135E387: whole root in bytes, stride 1, type 3.
        (
            root.count
                .checked_mul(root.stride)
                .context("raw root byte size wraps")?,
            ViewClass::Raw,
        )
    } else if root.is_structured_kind() {
        // 0135E335: {count, fmt 5, sel 0x204, stride=width}; type 3 when width 0.
        if width == 0 {
            (recipe.count, ViewClass::Raw)
        } else {
            (recipe.count, ViewClass::Structured { stride: width })
        }
    } else {
        // 0135E284: MapRetailBufferViewFormat(selector or root kind, 2).
        let code = if recipe.selector != 0 {
            recipe.selector as u8
        } else {
            let kind = root.kind() as u8;
            if kind == 0x2d { 0 } else { kind }
        };
        // Mode 0 = the ordinary base-table route. The format is shader-side
        // interpretation metadata for a storage range; image feature bits in
        // `required_features` do not apply to a buffer range.
        let vk_format = engine_format_to_vk(code, 0)
            .with_context(|| format!("engine selector {code:#x} has no verified buffer format"))?;
        ensure!(
            vk_format.block_extent.width == 1 && vk_format.block_extent.height == 1,
            "engine selector {code:#x} is block-compressed, not a buffer element"
        );
        let stride = vk_format.bytes_per_block;
        ensure!(
            stride != 0 && (recipe.selector == 0 || stride == width),
            "engine selector {code:#x}: format width {stride} differs from table width {width}"
        );
        (
            recipe.count,
            ViewClass::Typed {
                engine_format: code,
                format: vk_format.format,
                stride,
            },
        )
    };
    let unit = match class {
        ViewClass::Raw => 1,
        ViewClass::Structured { stride } | ViewClass::Typed { stride, .. } => stride,
    };
    Ok(ViewShape {
        offset,
        range: u64::from(records) * u64::from(unit),
        records,
        class,
    })
}

// ------------------------------------------------------- native backings

/// Native storage behind a guest root, published by its placement/root owner.
#[derive(Clone)]
pub struct RootBacking {
    pub buffer: vk::Buffer,
    /// Byte offset of root data inside `buffer`.
    pub base: vk::DeviceSize,
    /// Logical byte length of the root, excluding the slab base and padding.
    pub size: vk::DeviceSize,
    /// Owner generation (e.g. row 252 placement generation).
    pub generation: u64,
    /// Lease on the real buffer/memory; retained per recording until its fence.
    pub lease: Arc<dyn Send + Sync>,
}

/// `(image, guest root) -> backing`. Registered by root owners; `None`
/// means "not mine" (stock keeps the root).
pub type RootResolver = fn(usize, usize) -> Option<RootBacking>;

/// Native replacement of a pool slot + 16-byte descriptor.
pub struct NativeRawView {
    pub image: usize,
    pub view_record: usize,
    pub root: usize,
    pub generation: u64,
    pub backing_generation: u64,
    pub recipe: Recipe,
    pub shape: ViewShape,
    pub buffer: vk::Buffer,
    /// Aligned descriptor offset; `shader_offset` bytes must be added in the
    /// shader when the stock offset is not `minStorageBufferOffsetAlignment`-aligned.
    pub offset: vk::DeviceSize,
    pub shader_offset: u32,
    pub range: vk::DeviceSize,
    lease: Arc<dyn Send + Sync>,
}

impl NativeRawView {
    pub fn descriptor(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.buffer)
            .offset(self.offset)
            .range(self.range)
    }
    /// Keep the backing alive through the recording's GPU completion.
    pub fn retain_for_recording(
        &self,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
    ) -> Result<()> {
        commands.retain(frame, Arc::clone(&self.lease))
    }
}

#[derive(Default)]
struct Registry {
    resolvers: Vec<RootResolver>,
    views: BTreeMap<(usize, usize), Arc<NativeRawView>>,
}

static REGISTRY: Mutex<Registry> = Mutex::new(Registry {
    resolvers: Vec::new(),
    views: BTreeMap::new(),
});
static GENERATION: AtomicU64 = AtomicU64::new(0);

fn registry() -> Result<std::sync::MutexGuard<'static, Registry>> {
    REGISTRY
        .lock()
        .map_err(|_| anyhow::anyhow!("raw-view registry lock poisoned"))
}

/// Register a native root owner (idempotent).
pub fn register_root_resolver(resolver: RootResolver) -> Result<()> {
    let mut reg = registry()?;
    if !reg.resolvers.iter().any(|r| std::ptr::fn_addr_eq(*r, resolver)) {
        reg.resolvers.push(resolver);
    }
    Ok(())
}

/// Built-in registries of `sv-prim`, asked after the registered owners.
/// `startup_prim_misc`: structured children and CPU-initialised backings bound
/// by the `014C9990`/`02C1F370` family; `startup_rawview_pool`: roots placed by
/// `01357CF0`/`01356D80`/`01375960`. Both key by the engine root object and
/// hold one host-visible `OwnedBuffer` per root (base 0, logical size).
const BUILTIN_RESOLVERS: [RootResolver; 2] = [misc_root, pool_root];

fn owned_backing(buffer: Arc<sv_vkcore::vk_buffers::OwnedBuffer>, size: u64) -> RootBacking {
    // The Arc is the allocation identity: the view's lease keeps it alive, so
    // its address cannot be reused while a view of it exists.
    let generation = Arc::as_ptr(&buffer).addr() as u64;
    RootBacking { buffer: buffer.handle(), base: 0, size, generation, lease: buffer }
}

fn misc_root(image: usize, root: usize) -> Option<RootBacking> {
    let (buffer, size) = crate::startup_prim_misc::copy_root(image, root).ok()??;
    Some(owned_backing(buffer, size))
}

fn pool_root(image: usize, root: usize) -> Option<RootBacking> {
    let (buffer, size) = crate::startup_rawview_pool::copy_root(image, root).ok()??;
    Some(owned_backing(buffer, size))
}

/// The single root front: every native root registry in a fixed order (the
/// registered owners in registration order, then [`BUILTIN_RESOLVERS`]); the
/// first hit wins. A second registry claiming the same root with another
/// buffer is recorded once, not refused. New registries plug in through
/// [`register_root_resolver`].
pub fn resolve_root(image: usize, root: usize) -> Result<Option<RootBacking>> {
    if root == 0 {
        return Ok(None);
    }
    let registered = registry()?.resolvers.clone();
    let mut found: Option<RootBacking> = None;
    for (index, resolver) in registered.iter().chain(BUILTIN_RESOLVERS.iter()).enumerate() {
        let Some(backing) = resolver(image, root) else { continue };
        match &found {
            None => found = Some(backing),
            Some(first) if first.buffer != backing.buffer || first.base != backing.base => {
                let (a, b) = (first.buffer, backing.buffer);
                sv_core::startup_guard_log::observe_once("raw-view root in two registries", root as u64, || {
                    format!("root {root:#x}: first owner buffer {a:?}, registry #{index} buffer {b:?}; first wins")
                });
            }
            Some(_) => {}
        }
    }
    Ok(found)
}

/// Lease of the native view for a guest view record; `None` if not native or
/// if its backing generation was replaced (the newer owner then resolves it).
pub fn acquire(image: usize, view_record: usize) -> Result<Option<Arc<NativeRawView>>> {
    let Some(view) = registry()?.views.get(&(image, view_record)).cloned() else {
        return Ok(None);
    };
    let live = resolve_root(image, view.root)?;
    // A keyed planner record may be freed and reallocated at the same guest
    // address with its generation counter restarted. The old view holds the
    // old VkBuffer alive, so a different handle cannot be the same allocation.
    if live.is_none_or(|b| b.generation != view.backing_generation || b.buffer != view.buffer) {
        return Ok(None);
    }
    ensure!(
        guest_view_matches(image, view_record, view.root)?,
        "native raw view {view_record:#x} no longer matches its guest record"
    );
    Ok(Some(view))
}

fn guest_view_matches(image: usize, view: usize, root: usize) -> Result<bool> {
    Ok(u64_at(view)? as usize == image + ELF_TO_PE + (*VIEW_VTABLE_ELF)
        && u64_at(view + 8)? as usize == root
        && u8_at(view + 0x10)? == VIEW_TYPE_RAW
        && u64_at(view + 0x18)? == 0)
}

pub fn is_empty() -> bool {
    registry().map(|r| r.views.is_empty()).unwrap_or(true)
}

/// Drop every native view of `image` (device teardown); frame leases persist.
pub fn clear(image: usize) {
    if let Ok(mut reg) = registry() {
        reg.views.retain(|(i, _), _| *i != image);
    }
}

/// Device teardown: drop every native raw view (aliases of row-252/typed-grid
/// roots, so this runs before those roots). Frame leases persist.
pub fn retire_device() -> bool {
    let mut reg = REGISTRY.lock().unwrap_or_else(|e| e.into_inner());
    let live = !reg.views.is_empty();
    reg.views.clear();
    drop(reg);
    let live = crate::host_services::textureview_late_retire_device() | live;
    live
}

// ------------------------------------------------------------ operations

fn spill_word(spill: usize, offset: usize) -> Result<usize> {
    Ok(u64_at(spill + offset)? as usize)
}
const SPILL_RAX: usize = 0x40;
const SPILL_RDI: usize = 0x20;
const SPILL_RSI: usize = 0x28;
#[allow(dead_code)] // prior view: stock releases it through 01BCBAB0
const SPILL_RDX: usize = 0x30;

const SPILL_RETURN: usize = 0xd0; // entry RSP of the thunk: the caller's return address

thread_local! {
    /// ELF return word of the `0135DB40` call in progress on this thread (log only).
    static CALLER: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

fn caller() -> u32 {
    CALLER.with(|c| c.get())
}

/// Stock-only case, recorded once per (caller, root shape): this is the list of
/// root producers and shapes without a native owner. 8 site shards keep the
/// 64-keys-per-site cap of `observe_once` from truncating the census.
fn observe_stock(why: &'static str, root: usize, detail: String) {
    const SITES: [&str; 8] = [
        "raw view stock/0", "raw view stock/1", "raw view stock/2", "raw view stock/3",
        "raw view stock/4", "raw view stock/5", "raw view stock/6", "raw view stock/7",
    ];
    let ret = caller();
    let fields = (|| -> Result<(u32, u32, u32, u64)> {
        Ok((u32_at(root + 8)?, u32::from(u16_at(root + 0xc)?), u32_at(root + 0x10)?, u64_at(root + 0x18)?))
    })();
    let (count, stride_word, kind_word, data) = fields.unwrap_or((0, 0, 0, 0));
    let key = (u64::from(ret) << 32) ^ (u64::from(kind_word) << 12) ^ u64::from(stride_word & 0xfff)
        ^ (why.len() as u64) << 60;
    let site = SITES[(key as usize ^ (ret as usize >> 3)) & 7];
    sv_core::startup_guard_log::observe_once(site, key, || {
        format!(
            "0135DB40 {why}: caller ELF {ret:08X} root {root:#x} count {count:#x} stride {:#x} kind {:#x} \
             (word +0x10 {kind_word:#x}) +0x18 {data:#x}; {detail}; stock view",
            stride_word & 0xfff,
            (kind_word >> 7) & 0x3f,
        )
    });
}

fn entry(image: usize, root: usize, recipe_at: usize, ret: usize) -> Result<u32> {
    ensure!(image != 0, "missing title image");
    let ret_elf = ret.checked_sub(image + ELF_TO_PE).and_then(|r| u32::try_from(r).ok()).unwrap_or(0);
    CALLER.with(|c| c.set(ret_elf));
    // The prior view (RDX) is released by stock through 01BCBAB0 (0135DEBB /
    // 0135E089) before reuse; the shared release cut retires its native view.
    if root == 0 {
        // Stock null-root assertion 0135E038, unchanged (typed-grid arm runs first).
        return Ok(STATUS_STOCK);
    }
    if resolve_root(image, root)?.is_none() {
        let recipe = Recipe::read(recipe_at).ok();
        observe_stock("root in no native registry", root, format!("recipe {recipe:x?}"));
        return Ok(STATUS_STOCK);
    }
    Ok(match schedule(root)? {
        Schedule::Deferred { materialized: false, .. } => {
            Recipe::read(recipe_at)?; // recipe must be readable before stock clamps it
            STATUS_LATE
        }
        // w2-01: Keep the real guest allocator, release and 32-bit clamp.
        // 0135DC79 (immediate) and 0135E0BD (tag-2 already materialized)
        // share the descriptor substitution. The latter also rejoins the
        // stock deferred-list insert/update on success.
        Schedule::Immediate | Schedule::Deferred { materialized: true, .. } => STATUS_STOCK,
    })
}

/// After the stock deferred arm built and queued `view`. The stock record is
/// kept in every case (status 1); it is native only when published.
fn late(image: usize, view: usize, root: usize, recipe_at: usize) -> Result<u32> {
    let Some(backing) = resolve_root(image, root)? else {
        observe_stock("root left its registry during the stock constructor", root, String::new());
        return Ok(STATUS_NATIVE);
    };
    match publish(image, view, root, recipe_at, backing)? {
        STATUS_STOCK => Ok(STATUS_NATIVE), // observed in publish; stock record stands
        status => Ok(status),
    }
}

/// # Safety
/// Invoked at the checked immediate descriptor call with the original
/// guest-allocated view, engine root and already clamped writable recipe.
pub unsafe extern "sysv64" fn skylinevice_prim_rawview_immediate(
    image: usize,
    view: usize,
    root: usize,
    recipe_at: usize,
) -> u32 {
    status("immediate", || {
        let Some(backing) = resolve_root(image, root)? else {
            return Ok(STATUS_STOCK);
        };
        publish(image, view, root, recipe_at, backing)
    })
}

/// `STATUS_NATIVE` published, `STATUS_STOCK` not expressible (observed; stock
/// encodes its own descriptor), `STATUS_FAILURE` only for a Vulkan failure.
fn publish(image: usize, view: usize, root: usize, recipe_at: usize, backing: RootBacking) -> Result<u32> {
    let recipe = Recipe::read(recipe_at)?; // clamped in place by stock
    if !guest_view_matches(image, view, root)? {
        observe_stock("view record not stock-shaped at the descriptor call", root, format!("view {view:#x}"));
        return Ok(STATUS_STOCK);
    }
    let geometry = RootGeometry::read(root)?;
    let shape = match shape(image, geometry, recipe) {
        Ok(shape) => shape,
        Err(why) => {
            observe_stock("shape not expressible", root, format!("recipe {recipe:x?}: {why:#}"));
            return Ok(STATUS_STOCK);
        }
    };
    match publish_shape(image, view, root, recipe, shape, backing)? {
        STATUS_FAILURE => {
            observe_stock(
                "range outside the backing or the device limit",
                root,
                format!("recipe {recipe:x?} offset {:#x} range {:#x}", shape.offset, shape.range),
            );
            Ok(STATUS_STOCK)
        }
        status => Ok(status),
    }
}

/// Native root owner of `root`, if any (the resolvers registered with this module).
pub fn native_root(image: usize, root: usize) -> Result<Option<RootBacking>> {
    resolve_root(image, root)
}

/// Drop the native view of `view` without touching guest memory (r41-h1 pool-view retirement).
pub fn forget(image: usize, view: usize) -> bool {
    registry().map(|mut reg| reg.views.remove(&(image, view)).is_some()).unwrap_or(false)
}

/// Drop views of an exact retiring root, after its resolver has been removed.
/// Recorded view/backing leases are independent of these registry entries.
pub fn forget_root(image: usize, root: usize) {
    let Ok(mut reg) = registry() else { return };
    let keys: Vec<_> = reg.views.iter().filter_map(|(key, view)|
        (key.0 == image && view.root == root).then_some(*key)).collect();
    let removed: Vec<_> = keys.iter().filter_map(|key| reg.views.remove(key)).collect();
    drop(reg);
    drop(removed);
}

/// Publish a view whose geometry another primitive owner derived from its own stock encoder
/// (`startup_prim_poolviews`: `025D1FC0` / `025D21D0`). Same record contract and device-limit
/// handling as the `0135E150` arm; `STATUS_FAILURE` when the range leaves the backing.
pub fn publish_shape(
    image: usize,
    view: usize,
    root: usize,
    recipe: Recipe,
    shape: ViewShape,
    backing: RootBacking,
) -> Result<u32> {
    ensure!(
        guest_view_matches(image, view, root)?,
        "view record {view:#x} does not match its raw-view contract"
    );
    let end = shape
        .offset
        .checked_add(shape.range)
        .context("raw view end wraps")?;
    let built = with_startup_device(|instance, physical, _device| {
        // SAFETY: physical belongs to instance.
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        if shape.range == 0 || end > backing.size {
            return Ok(None);
        }
        let Some(absolute_end) = backing.base.checked_add(end) else { return Ok(None); };
        let absolute = absolute_end - shape.range;
        let align = limits.min_storage_buffer_offset_alignment.max(1);
        let offset = absolute / align * align;
        let shader_offset = absolute - offset;
        if absolute_end - offset > u64::from(limits.max_storage_buffer_range) {
            return Ok(None);
        }
        Ok(u32::try_from(shader_offset).ok().map(|bias| (offset, bias)))
    });
    let (offset, shader_offset) = match built {
        Ok(Some(v)) => v,
        Ok(None) => {
            eprintln!(
                "SkylineVice raw view {view:#x}: range {:#x}+{:#x} exceeds backing {:#x} or device limit",
                shape.offset, shape.range, backing.size
            );
            return Ok(STATUS_FAILURE);
        }
        Err(error) => return Err(error),
    };
    let native = Arc::new(NativeRawView {
        image,
        view_record: view,
        root,
        generation: GENERATION.fetch_add(1, Ordering::Relaxed) + 1,
        backing_generation: backing.generation,
        recipe,
        shape,
        buffer: backing.buffer,
        offset,
        shader_offset,
        range: shape.range + u64::from(shader_offset),
        lease: backing.lease,
    });
    registry()?.views.insert((image, view), native);
    Ok(STATUS_NATIVE)
}


// w2-14: drain-created aliases do not live in the late texture/raw registries.
type PlacedViewRetirement = fn(usize, usize) -> Result<bool>;
static PLACED_VIEW_RETIREMENT: OnceLock<PlacedViewRetirement> = OnceLock::new();

pub fn register_placed_view_retirement(retire: PlacedViewRetirement) {
    let _ = PLACED_VIEW_RETIREMENT.set(retire);
}

fn retire(image: usize, view: usize) -> Result<u32> {
    // 08521AA0 is shared by raw and texture deferred views.
    let texture = crate::host_services::textureview_late_retire(image, view);
    // 01BCBAB0 also releases the slot of a reused 025D1EF0/025D2050 record (pool-view owner).
    let pool = crate::startup_prim_poolviews::retire(image, view)?;
    let raw = registry()?.views.remove(&(image, view)).is_some();
    let placed = match PLACED_VIEW_RETIREMENT.get() {
        Some(retire) => retire(image, view)?,
        None => false,
    };
    Ok(if raw || texture || pool || placed {
        STATUS_NATIVE
    } else {
        STATUS_STOCK
    })
}

fn status(op: &str, work: impl FnOnce() -> Result<u32>) -> u32 {
    match work() {
        Ok(status) => status,
        Err(error) => {
            eprintln!("SkylineVice raw view {op}: {error:#}");
            STATUS_STOP
        }
    }
}

/// Entry classifier for `0135DB40`, after the typed-grid arm.
/// 0 replay stock, 4 run stock then call [`skylinevice_prim_rawview_late`], else stop.
/// Admission is by the root and recipe only; the return word at spill+0xD0 is
/// kept for the stock-only log.
/// # Safety
/// `spill` is the `_SAVE` spill of the entry shim; `image` the live PE base.
pub unsafe extern "sysv64" fn skylinevice_prim_rawview_entry(image: usize, spill: usize) -> u32 {
    status("entry", || {
        entry(
            image,
            spill_word(spill, SPILL_RDI)?,
            spill_word(spill, SPILL_RSI)?,
            spill_word(spill, SPILL_RETURN)?,
        )
    })
}

/// After the stock deferred arm returned `RAX=view` (non-null).
/// 1 return the stock view (native when published), else stop. (3, destroy
/// through `08521AA0` and return null, is no longer produced: a range the
/// owner cannot express keeps the stock record.)
/// # Safety
/// `spill` holds the original RDI/RSI/RDX and the stock RAX.
pub unsafe extern "sysv64" fn skylinevice_prim_rawview_late(image: usize, spill: usize) -> u32 {
    status("late", || {
        late(
            image,
            spill_word(spill, SPILL_RAX)?,
            spill_word(spill, SPILL_RDI)?,
            spill_word(spill, SPILL_RSI)?,
        )
    })
}

/// `08521AA0` entry (deferred view destroy): retire before stock unlinks/frees.
/// 0 not native, 1 retired; both replay stock. Else stop.
/// # Safety
/// `view` is the guest record passed in RDI.
pub unsafe extern "sysv64" fn skylinevice_prim_rawview_retire(image: usize, view: usize) -> u32 {
    status("retire", || retire(image, view))
}

/// Owner-qualified reader guard: 0 not native, 1 native (use [`acquire`]), 2 error.
/// # Safety
/// `view` is a guest record pointer or null.
pub unsafe extern "sysv64" fn skylinevice_prim_rawview_status(image: usize, view: usize) -> u32 {
    status("status", || {
        Ok(if acquire(image, view)?.is_some() {
            STATUS_NATIVE
        } else {
            STATUS_STOCK
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guest_image(bits: &[(u8, u32)]) -> Vec<u8> {
        let mut g = vec![0u8; ELF_TO_PE + (*BITS_PER_FORMAT_ELF) + 0x200];
        for &(sel, b) in bits {
            let at = ELF_TO_PE + (*BITS_PER_FORMAT_ELF) + 4 * usize::from(sel - 1);
            g[at..at + 4].copy_from_slice(&b.to_le_bytes());
        }
        g
    }

    #[test]
    fn stock_shape_classes() {
        let g = guest_image(&[(1, 0x80), (0x2a, 0x20)]);
        let image = g.as_ptr() as usize;
        // Kind 0x27 raw root: whole root, offset first*4*width.
        let raw = RootGeometry { count: 64, stride: 4, flags: 0x27 << 7 };
        let s = shape(image, raw, Recipe { first: 2, count: 5, selector: 0 }).unwrap();
        assert_eq!((s.offset, s.range, s.class), (32, 256, ViewClass::Raw));
        // Kind 0x2C structured with authored stride.
        let st = RootGeometry { count: 10, stride: 48, flags: 0x2c << 7 };
        let s = shape(image, st, Recipe { first: 1, count: 3, selector: 0 }).unwrap();
        assert_eq!((s.offset, s.range, s.class), (48, 144, ViewClass::Structured { stride: 48 }));
        // Width-selector kind: explicit selector is a byte width.
        let s = shape(image, st, Recipe { first: 1, count: 3, selector: 16 }).unwrap();
        assert_eq!((s.offset, s.range), (16, 48));
        // Selector 1: 16-byte table width for the offset, raw byte records.
        let plain = RootGeometry { count: 8, stride: 16, flags: 0x3 << 7 };
        let s = shape(image, plain, Recipe { first: 1, count: 7, selector: 1 }).unwrap();
        assert_eq!((s.offset, s.range, s.class), (16, 7, ViewClass::Raw));
        // 32-bit stock offset wrap rejects.
        assert!(shape(image, st, Recipe { first: 0x0800_0000, count: 1, selector: 0 }).is_err());
    }

    /// r205 (d): the row-180 u16 lanes (03E8C1B0 selector 0, 025DBE00 selector 0xC) over a typed grid
    /// root of stride 2, word +0x10 = 0x1C89 (kind 0x39), 0x3598 elements (0x6B30 bytes).
    #[test]
    fn u16_lane_selectors_resolve_on_a_stride_two_root() {
        let g = guest_image(&[(0x0c, 64), (0x39, 16)]);
        let image = g.as_ptr() as usize;
        let lane = RootGeometry { count: 0x3598, stride: 2, flags: 0x1c89 };
        assert_eq!(lane.kind(), 0x39);
        // Stock clamps {0, ~0, sel} to the root before the descriptor call.
        let s = shape(image, lane, Recipe { first: 0, count: 0x3598, selector: 0 }).unwrap();
        assert_eq!(
            (s.offset, s.range, s.class),
            (0, 0x6b30, ViewClass::Typed { engine_format: 0x39, format: vk::Format::R16_UINT, stride: 2 })
        );
        let s = shape(image, lane, Recipe { first: 0, count: 0x6b30 / 8, selector: 0x0c }).unwrap();
        assert_eq!(
            (s.offset, s.range, s.class),
            (0, 0x6b30, ViewClass::Typed { engine_format: 0x0c, format: vk::Format::R16G16B16A16_UINT, stride: 8 })
        );
    }

    /// r205 (b): a root in no registry is stock (observed), regardless of the caller.
    #[test]
    fn unowned_roots_replay_stock_for_any_caller() {
        let g = guest_image(&[]);
        let image = g.as_ptr() as usize;
        let mut root = vec![0u8; 0x40];
        root[8..12].copy_from_slice(&16u32.to_le_bytes());
        root[0xc..0xe].copy_from_slice(&4u16.to_le_bytes());
        root[0x10..0x12].copy_from_slice(&(0x2au16 << 7).to_le_bytes());
        let recipe = [0u32, u32::MAX, 0];
        for ret in [0usize, image + ELF_TO_PE + 0x0135_6A40, usize::MAX] {
            let status = entry(image, root.as_ptr() as usize, recipe.as_ptr() as usize, ret).unwrap();
            assert_eq!(status, STATUS_STOCK);
        }
        assert!(resolve_root(image, 0).unwrap().is_none());
        assert!(resolve_root(image, root.as_ptr() as usize).unwrap().is_none());
    }
}

