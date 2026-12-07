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
//! Native cuts: classify at the primitive entry on engine root/range/selector
//! ownership. For immediate views, replay through the guest allocator, reuse
//! and clamp, then replace the one descriptor call at `0135DC79`. For a
//! deferred view of an already natively placed backing (stock drain will not
//! run again), stock still builds and queues the guest CPU record. Both publish
//! a storage-buffer range keyed by (image, view record, backing generation).
//! Guest view+0x18 stays null; no pool slot or descriptor words are written.
//! Unclaimed roots replay stock unchanged.
//! The shared entry thunk gives the exact typed-grid immediate pair first refusal:
//! that owner publishes by its alias cell/generation since its guest root is null.
//! A null pointer alone must never trigger immediate native admission here.

use crate::device_service::with_startup_device;
use sv_frame::startup_frame_commands::{FrameCommands, FrameGeneration};
use sv_vkcore::vk_formats::engine_format_to_vk;
use anyhow::{Context, Result, bail, ensure};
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

fn resolve_root(image: usize, root: usize) -> Result<Option<RootBacking>> {
    let resolvers = registry()?.resolvers.clone();
    let mut found = None;
    for resolver in resolvers {
        if let Some(backing) = resolver(image, root) {
            ensure!(found.is_none(), "root {root:#x} claimed by two native owners");
            found = Some(backing);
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
const SPILL_RDX: usize = 0x30;

fn entry(image: usize, root: usize, recipe_at: usize, prior: usize) -> Result<u32> {
    ensure!(image != 0, "missing title image");
    // A prior native view is reused (or freed) by stock; its native range ends here.
    let prior_native = prior != 0 && registry()?.views.contains_key(&(image, prior));
    if root == 0 {
        // Stock null-root assertion 0135E038, unchanged (typed-grid arm runs first).
        ensure!(!prior_native, "null root with a native prior view");
        return Ok(STATUS_STOCK);
    }
    let result = if resolve_root(image, root)?.is_none() {
        // Stock owns this root and its validation/assert order. In particular,
        // do not walk a guest tag chain just because the common entry was hit.
        STATUS_STOCK
    } else {
        match schedule(root)? {
            Schedule::Deferred { materialized: false, .. } => {
                Recipe::read(recipe_at)?; // recipe must be readable before stock clamps it
                STATUS_LATE
            }
            // w2-01: Keep the real guest allocator, release and 32-bit clamp.
            // 0135DC79 (immediate) and 0135E0BD (tag-2 already materialized)
            // share the descriptor substitution. The latter also rejoins the
            // stock deferred-list insert/update on success.
            Schedule::Immediate | Schedule::Deferred { materialized: true, .. } => STATUS_STOCK,
        }
    };
    if prior_native {
        registry()?.views.remove(&(image, prior));
    }
    Ok(result)
}

fn late(image: usize, view: usize, root: usize, recipe_at: usize) -> Result<u32> {
    let Some(backing) = resolve_root(image, root)? else {
        bail!("native root {root:#x} vanished during the stock constructor");
    };
    publish(image, view, root, recipe_at, backing)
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

fn publish(image: usize, view: usize, root: usize, recipe_at: usize, backing: RootBacking) -> Result<u32> {
    ensure!(
        guest_view_matches(image, view, root)?,
        "stock raw arm returned an unexpected view record"
    );
    let recipe = Recipe::read(recipe_at)?; // clamped in place by stock
    let geometry = RootGeometry::read(root)?;
    let shape = shape(image, geometry, recipe)?;
    publish_shape(image, view, root, recipe, shape, backing)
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

// ---- r62-s5ba: row-189 stages 03C5BA00 / 03C59DE0 callers of this owner (by identity, no arm) ----
// Raw aliases served through `resolve_root` once their root is native at the `025D5B20` post-shell cut:
// `0x063D_79A5` (voxel grid, `[obj+30h]`, r62-s5ba); with the r62-s8dc rows: `0x03C5_BDE6` (0D82F218),
// `0x03C5_BE34` (0D82F210), `0x0386_DF80` (0D82F208), `0x03C5_A46C` (0D173B90), `0x0411_EE64` / `0x0411_EEE2` /
// `0x0411_EFB2` (`[obj+98h/B0h/90h]`). Retirement entries (`01BCBAB0` entry and `08521AA0`, any caller):
// `0x063D_7B47` / `0x063D_7BB1` (01BCBAB0) and `0x063D_7BF2` / `0x063D_7C05` (08521AA0) in `063D7AF0` (voxel object
// destructor: texture view `[obj+40h]`, raw alias `[obj+30h]`); `0x025D_2116` (01BCBAB0 prior reuse in
// `025D2050`, pool-view alias of `025D2340` / 03C5A265). The `063D75B0` rows are unreachable in row 189
// (their cells stay null: every `03F7A790` construction there passes `a8 = 0`).
// ---- end r62-s5ba ----

// w2-14: drain-created aliases do not live in the late texture/raw registries.
type PlacedViewRetirement = fn(usize, usize) -> Result<bool>;
static PLACED_VIEW_RETIREMENT: OnceLock<PlacedViewRetirement> = OnceLock::new();

pub fn register_placed_view_retirement(retire: PlacedViewRetirement) {
    let _ = PLACED_VIEW_RETIREMENT.set(retire);
}

// ---- w2-03: wave-2 package w2-03, water-slot teardown `041F0610` (served by identity, no arm) ----
// `041F0610` (callers `02997A00` at 02997FC9 under RenderRow181WaterCallback init case 2, `062C8AA0`
// re-create from the regular callback `0650BFB0` gated by `byte_BF6DB10 == 1`, `062C8AF0` from
// WaterSystem_ReleaseResources) releases the 27 water view/target slots `0B3D35B8..0B3D3778`. Their only
// writers are in WaterGridRoots_0386C1F0 (column 4), which runs after `041F0610` on both create paths, and the
// slots are bss (no file bytes, load7), so the first startup call skips every release on the null slot test.
// On re-create/teardown each slot takes one of two arms on its backing's tag-2 entry (`+0x11 == 0xFF`):
// `01BCBAB0` + sized free, or the out-of-line `08521AA0` tail; both entries carry the caller-agnostic retire
// cut (`skylinevice_prim_rawview_retire` -> textureview_late / poolviews / raw registry, plus the texfamily
// `01BCBABA` token skip). Slot `0B3D3640` is a CreateKeyedRenderTargetAndView wrapper (key 0x670067): its
// deferred arm `03E47AE0` is F18, whose `03E47B11` unlink cut replays stock for wrappers that are not
// native-only (the CPU 0E3D1F18 request unlink), then `C87990` -> `03E934C0` reaches the keyed-target retire cut
// at `03E93563` by backing identity. Columns: ELF return, sink, slot global, producer write in 0386C1F0.
#[cfg(test)]
mod w2_03_served {
    use super::*;

    static RELEASE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PrimRawviewRelease"));
    static F18_UNLINK: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("UiShaderFuseAnchorsSite6"));
    static SLOT_FIRST: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PrimRawviewGlobal0B3D35B8"));
    static SLOT_LAST: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PrimRawviewGlobal0B3D3778"));
    static PRODUCER: std::sync::LazyLock<(u32, u32)> = std::sync::LazyLock::new(|| ((sv_core::sym!("PrimRawviewSite0386C1F0") as u32), (sv_core::sym!("PrimRawviewSite0386D140") as u32))); // WaterGridRoots_0386C1F0 .. next function

    static SERVED: std::sync::LazyLock<Vec<(u32, u32, u32, u32)>> = std::sync::LazyLock::new(|| vec![
    ((sv_core::sym!("PrimRawviewSite041F065D") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D3600") as u32), (sv_core::sym!("PrimRawviewSite0386C69F") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F06DF") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D3670") as u32), (sv_core::sym!("PrimRawviewSite0386C785") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F0768") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D36B0") as u32), (sv_core::sym!("PrimRawviewSite0386C863") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F07D8") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D3608") as u32), (sv_core::sym!("PrimRawviewSite0386C69F") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F085A") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D3678") as u32), (sv_core::sym!("PrimRawviewSite0386C785") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F08E3") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D36B8") as u32), (sv_core::sym!("PrimRawviewSite0386C863") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F095A") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D3758") as u32), (sv_core::sym!("PrimRawviewSite0386CFC6") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F09D1") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D3768") as u32), (sv_core::sym!("PrimRawviewSite0386D044") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F0A48") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D3778") as u32), (sv_core::sym!("PrimRawviewSite0386D0D9") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F0ABF") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D35B8") as u32), (sv_core::sym!("PrimRawviewSite0386C2AE") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F0B36") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D35E8") as u32), (sv_core::sym!("PrimRawviewSite0386C3D3") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F0BAD") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D3650") as u32), (sv_core::sym!("PrimRawviewSite0386C468") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F0C24") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D36E8") as u32), (sv_core::sym!("PrimRawviewSite0386CBC4") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F0C9B") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D36F8") as u32), (sv_core::sym!("PrimRawviewSite0386CC5E") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F0D12") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D35C8") as u32), (sv_core::sym!("PrimRawviewSite0386C33E") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F0D89") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D3628") as u32), (sv_core::sym!("PrimRawviewSite0386CA03") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F0E00") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D3698") as u32), (sv_core::sym!("PrimRawviewSite0386CB2D") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F0E77") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D3638") as u32), (sv_core::sym!("PrimRawviewSite0386CA98") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F0EEE") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D35D8") as u32), (sv_core::sym!("PrimRawviewSite0386C506") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F0F5E") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D36C8") as u32), (sv_core::sym!("PrimRawviewSite0386C916") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F0FD8") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D36D8") as u32), (sv_core::sym!("PrimRawviewSite0386C971") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F1051") as u32), (sv_core::sym!("UiShaderFuseAnchorsSite6") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D3640") as u32), (sv_core::sym!("PrimRawviewSite0386C590") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F10CA") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D3748") as u32), (sv_core::sym!("PrimRawviewSite0386CF48") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F113A") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D3708") as u32), (sv_core::sym!("PrimRawviewSite0386CDCA") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F11B4") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D3718") as u32), (sv_core::sym!("PrimRawviewSite0386CD25") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F122E") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D3728") as u32), (sv_core::sym!("PrimRawviewSite0386CE28") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F12A8") as u32), (sv_core::sym!("PrimRawviewRelease") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D3738") as u32), (sv_core::sym!("PrimRawviewSite0386CE83") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F130F") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D3600") as u32), (sv_core::sym!("PrimRawviewSite0386C69F") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F1326") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D3670") as u32), (sv_core::sym!("PrimRawviewSite0386C785") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F133D") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D3608") as u32), (sv_core::sym!("PrimRawviewSite0386C69F") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F1354") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D3678") as u32), (sv_core::sym!("PrimRawviewSite0386C785") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F136B") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D36B8") as u32), (sv_core::sym!("PrimRawviewSite0386C863") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F1382") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D3758") as u32), (sv_core::sym!("PrimRawviewSite0386CFC6") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F1399") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D3768") as u32), (sv_core::sym!("PrimRawviewSite0386D044") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F13B0") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D3778") as u32), (sv_core::sym!("PrimRawviewSite0386D0D9") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F13C7") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D35B8") as u32), (sv_core::sym!("PrimRawviewSite0386C2AE") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F13DE") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D35E8") as u32), (sv_core::sym!("PrimRawviewSite0386C3D3") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F13F5") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D3650") as u32), (sv_core::sym!("PrimRawviewSite0386C468") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F140C") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D36E8") as u32), (sv_core::sym!("PrimRawviewSite0386CBC4") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F1423") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D36F8") as u32), (sv_core::sym!("PrimRawviewSite0386CC5E") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F143A") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D35C8") as u32), (sv_core::sym!("PrimRawviewSite0386C33E") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F1451") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D3628") as u32), (sv_core::sym!("PrimRawviewSite0386CA03") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F1468") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D3698") as u32), (sv_core::sym!("PrimRawviewSite0386CB2D") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F147F") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D3638") as u32), (sv_core::sym!("PrimRawviewSite0386CA98") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F1496") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D35D8") as u32), (sv_core::sym!("PrimRawviewSite0386C506") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F14AD") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D36C8") as u32), (sv_core::sym!("PrimRawviewSite0386C916") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F14C4") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D36D8") as u32), (sv_core::sym!("PrimRawviewSite0386C971") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F14DB") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D3748") as u32), (sv_core::sym!("PrimRawviewSite0386CF48") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F14F2") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D3708") as u32), (sv_core::sym!("PrimRawviewSite0386CDCA") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F1509") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D3718") as u32), (sv_core::sym!("PrimRawviewSite0386CD25") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F1520") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D3728") as u32), (sv_core::sym!("PrimRawviewSite0386CE28") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F1537") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D3738") as u32), (sv_core::sym!("PrimRawviewSite0386CE83") as u32)),
    ((sv_core::sym!("PrimRawviewSite041F154E") as u32), (sv_core::sym!("PrimRawviewDestroy") as u32), (sv_core::sym!("PrimRawviewGlobal0B3D36B0") as u32), (sv_core::sym!("PrimRawviewSite0386C863") as u32)),
    ]);

    #[test]
    fn water_teardown_rows_hit_identity_retire_entries() {
        let mut returns = std::collections::BTreeSet::new();
        let mut arms = std::collections::BTreeMap::<u32, (usize, usize, usize)>::new();
        for &(ret, sink, slot, write) in SERVED.iter() {
            assert!(returns.insert(ret), "duplicate w2-03 return {ret:08X}");
            assert!(((sv_core::sym!("PrimRawviewSite041F0610") as u32)..(sv_core::sym!("PrimRawviewSite041F1553") as u32)).contains(&ret));
            assert!(((*SLOT_FIRST as u32)..=(*SLOT_LAST as u32)).contains(&slot) && slot % 8 == 0);
            assert!((PRODUCER.0..PRODUCER.1).contains(&write));
            let arm = arms.entry(slot).or_default();
            if sink == (*RELEASE as u32) {
                arm.0 += 1;
            } else if sink == DEFERRED_VIEW_DESTROY {
                arm.1 += 1;
            } else if sink == (*F18_UNLINK as u32) {
                arm.2 += 1;
            } else {
                panic!("unexpected w2-03 sink {sink:08X}");
            }
        }
        // 26 view slots with one release and one deferred-destroy arm each, plus the keyed wrapper.
        assert_eq!(arms.len(), 27);
        for (slot, arm) in arms {
            let want = if slot == (sv_core::sym!("PrimRawviewGlobal0B3D3640") as u32) { (0, 0, 1) } else { (1, 1, 0) };
            assert_eq!(arm, want, "slot {slot:08X}");
        }
        assert_eq!(SERVED.len(), 53);
    }
}
// ---- end w2-03 ----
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

/// Entry classifier for `0135DB40`, after the typed-grid null-root arm.
/// 0 replay stock, 4 run stock then call [`skylinevice_prim_rawview_late`], else stop.
/// # Safety
/// `spill` is the `_SAVE` spill of the entry shim; `image` the live PE base.
pub unsafe extern "sysv64" fn skylinevice_prim_rawview_entry(image: usize, spill: usize) -> u32 {
    status("entry", || {
        entry(
            image,
            spill_word(spill, SPILL_RDI)?,
            spill_word(spill, SPILL_RSI)?,
            spill_word(spill, SPILL_RDX)?,
        )
    })
}

/// After the stock deferred arm returned `RAX=view` (non-null).
/// 1 return view, 3 destroy view through `08521AA0` and return null, else stop.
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
}


// ---- end w2-09 ----
