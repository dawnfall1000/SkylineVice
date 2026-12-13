//! Title boundary for the class-6 store relocation callbacks (TxdStore,
//! DwdStore and DrawableStore, worker call at ELF 08AE5506) and their eager
//! sampled views.
//!
//! TXD (08BFA4F0): every member texture reaches the eager view cut; the
//! scope requires created == member count.
//!
//! DWD (08BDD970 -> functor 00AA6E40 -> 00AA6790 per drawable -> 00AA7C90):
//! CPU objects stay stock. The GPU halves the placement creates are:
//! * textures of each drawable's embedded TXD (shader group +0x08, 00AC3720
//!   -> 00AC3900) and of the shader group's resource-texture list (+0x30,
//!   00AC3900 directly): the same eager cuts at 00AC41E4 / 00AC428B as the
//!   TXD store, owned here per texture record;
//! * vertex/index/raw buffers of every geometry (01356D80 inline pool cut
//!   0135712D, 01357CF0 cut 01357E72, 084E59A0 -> 01375960): owned by
//!   `startup_rawview_pool`, which reports each class-6 backed root to this
//!   scope through [`scoped_class6_buffer`]; a class-6 root that would take
//!   the stock console encoding stops instead.
//! The DWD scope statically maps the textures reachable from the serialized
//! dictionary before stock relocation runs (the floor) and refuses to finish
//! unless each of them was created natively and nothing in the scope failed.
//!
//! Drawable (RetailDrawableStore 0E792598, vtable 0A2B8B48): the resource
//! root is one drawable, laid out like a DWD dictionary entry. The scope is
//! the DWD scope over that single root: the same per-drawable floor walk
//! ([`drawable_texture_floor`]), the same texture cuts and the same class-6
//! buffer-root accounting.

use sv_stream_bridge::startup_stream_nodes::startup_allocation_store::{
    PlainAllocation, classify_allocation_store,
};
use sv_stream_bridge::startup_stream_nodes::startup_txd_pins::{
    PinnedDictionary, StoreKind, pin_dictionary,
};
use sv_stream_bridge::startup_txd_layout::{TxdLayout, TxdSourceDesc, plan_txd_layout};
use crate::startup_txd_view::{TxdSampledView, resolve_txd_sampled_view};
use crate::startup_txd_views::{TxdDictionaryIdentity, TxdViewIdentity, create_startup_txd_view};
use sv_stream_bridge::stream_upload::{EagerTextureDesc, EagerTextureKind, EagerTextureMip};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroUsize;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::OnceLock;

static BASE_FORMATS_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RenderConfigurationFormatMap") + 0x10000);
static AUX_VTABLE_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailTextureSampledAuxiliaryVtable") + 0x10000);
const STOCK_VIEW: usize = usize::MAX;

struct DictionaryScope {
    image: usize,
    identity: TxdDictionaryIdentity,
    pins: PinnedDictionary,
    expected: usize,
    created: usize,
    failed: bool,
    /// DWD: textures statically reachable from the serialized dictionary,
    /// mapped to whether this scope created their native view.
    floor: BTreeMap<usize, bool>,
    /// DWD: every texture record admitted natively in this scope.
    textures: BTreeSet<usize>,
    /// Class-6 backed buffer roots owned natively by `startup_rawview_pool`.
    buffers: usize,
    buffer_bytes: u64,
    /// Generic: texture records left stock (failed native step), and the
    /// count of those plus of records outside the scope's rows.
    stock_textures: BTreeSet<usize>,
    foreign_textures: BTreeSet<usize>,
    /// Generic: class-6 buffer roots the owner refused, left to its status.
    stock_buffers: usize,
    stock_buffer_bytes: u64,
}

thread_local! {
    static DICTIONARY: RefCell<Option<DictionaryScope>> = const { RefCell::new(None) };
    static PLAIN_ALLOCATION: RefCell<Option<PlainAllocation>> = const { RefCell::new(None) };
}

impl DictionaryScope {
    fn span(&self, address: usize, len: usize, cpu: bool) -> Result<*const u8> {
        self.pins.span(address, len, cpu)
    }

    fn cpu_record<const N: usize>(&self, address: usize) -> Result<[u8; N]> {
        let record = self.span(address, N, true)?;
        // Stock mutates these title records between calls. Copy metadata
        // inside this call and never retain a Rust slice over the CPU objects.
        Ok(unsafe { record.cast::<[u8; N]>().read_unaligned() })
    }

    fn texture(&self, address: usize) -> Result<[u8; 0x60]> {
        if self.pins.kind != StoreKind::Txd {
            // 00AA7C90 relocates the entry (00AC3720) or list slot before the
            // leaf constructor 00AC3900. Nested drawables (00AA7200 ->
            // 00AA7C90) add records beyond the static floor; each must still
            // be a CPU record of this generation with class-6 source bytes.
            ensure!(
                !self.textures.contains(&address),
                "texture {address:#x} is placed twice in {:?} {:#x}",
                self.pins.kind,
                self.identity.stream_id
            );
            return self.cpu_record(address);
        }
        let root = self.cpu_record::<0x3a>(self.identity.object.get())?;
        let members = word(&root, 0x30);
        ensure!(
            half(&root, 0x38) as usize == self.expected,
            "TXD member count changed"
        );
        let entries = self.span(members, self.expected * 8, true)?;
        let is_member = (0..self.expected).any(|index| {
            // 08BFA63F relocates the current entry before calling the leaf
            // constructor. Later entries may still be serialized addresses.
            unsafe { entries.add(index * 8).cast::<usize>().read_unaligned() == address }
        });
        ensure!(is_member, "texture is outside the current TXD dictionary");
        self.cpu_record(address)
    }
}

fn half(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(bytes[offset..offset + 2].try_into().unwrap())
}

fn dword(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

fn word(bytes: &[u8], offset: usize) -> usize {
    usize::from_le_bytes(bytes[offset..offset + 8].try_into().unwrap())
}

/// Serialized-generation reads for the static DWD walk.
pub(crate) trait SerializedImage {
    fn word(&self, address: usize) -> Result<u64>;
    fn half(&self, address: usize) -> Result<u16>;
    fn relocate(&self, serialized: u64) -> Option<usize>;
}

struct PinReader<'a>(&'a PinnedDictionary);

impl SerializedImage for PinReader<'_> {
    fn word(&self, address: usize) -> Result<u64> {
        let at = self.0.span(address, 8, true)?;
        Ok(unsafe { at.cast::<u64>().read_unaligned() })
    }

    fn half(&self, address: usize) -> Result<u16> {
        let at = self.0.span(address, 2, true)?;
        Ok(unsafe { at.cast::<u16>().read_unaligned() })
    }

    fn relocate(&self, serialized: u64) -> Option<usize> {
        self.0.relocate(serialized)
    }
}

#[derive(Clone, Copy)]
struct DrawableWord {
    serialized: u64,
    expected: u64,
}

impl DrawableWord {
    fn parse(value: &str) -> Option<Self> {
        let hex = |s: &str| u64::from_str_radix(s.strip_prefix("0x").unwrap_or(s), 16).ok();
        let (address, value) = value.split_once('=')?;
        let serialized = hex(address)?;
        (serialized >> 28 == 5 && serialized & 7 == 0).then_some(Self { serialized, expected: hex(value)? })
    }

    fn lookup(self, image: &impl SerializedImage) -> Option<(usize, Option<u64>, Option<u64>)> {
        let address = image.relocate(self.serialized)?;
        if image.word(address).ok()? != self.expected {
            return None;
        }
        // Adjacent serialized words can occupy distinct relocation rows.
        let neighbor = |at: u64| {
            if at >> 28 != 5 { return None; }
            image.word(image.relocate(at)?).ok()
        };
        Some((address, neighbor(self.serialized - 8), neighbor(self.serialized + 8)))
    }
}

/// Read the serialized generation before the stock placement callback at
/// 08AE5506. A missing row or unreadable word has no effect on placement.
fn trace_drawable_word(pins: &PinnedDictionary) {
    static FILTER: OnceLock<Option<DrawableWord>> = OnceLock::new();
    let Some(filter) = FILTER.get_or_init(|| {
        DrawableWord::parse(&std::env::var("SKYLINEVICE_TRACE_DRAWABLE_WORD").ok()?)
    }) else { return };
    let Some((address, previous, next)) = filter.lookup(&PinReader(pins)) else { return };
    let show = |word: Option<u64>| word.map_or_else(|| "-".to_owned(), |v| format!("{v:#018x}"));
    sv_core::startup_guard_log::log_now(&format!(
        "SkylineVice pre-placement drawable word stream ID {:#x} order {} kind {} object {:#x} relocated {address:#x} serialized {:#x} offset {:#x} previous {} word {:#018x} next {}",
        pins.stream_id, pins.order, store_label(pins.kind), pins.object, filter.serialized,
        filter.serialized - 0x5000_0000, show(previous), filter.expected, show(next)
    ));
}

/// pgDictionary<T> (DwdStore root vtable 0A1DF960, TXD 0A2BB9C0): +0x30 entries, +0x38 u16 count.
const DICTIONARY_ENTRIES: usize = 0x30;
const DICTIONARY_COUNT: usize = 0x38;
/// rmcDrawable shader group pointer, relocated at 00AA7C90 (`a1 + 16`).
const DRAWABLE_SHADER_GROUP: usize = 0x10;
/// Shader group embedded TXD (`v13 + 8`, members placed via 00AC3720).
const GROUP_TXD: usize = 0x08;
/// Shader group null-terminated resource-texture list (`v13 + 48`, 00AC3900).
const GROUP_RESOURCE_TEXTURES: usize = 0x30;
/// Bound on the stock zero-terminated list walk; the title has no count.
const RESOURCE_LIST_LIMIT: usize = 0x1000;

/// Read and rebase one serialized pointer field exactly as the stock
/// fix-up does: zero stays null, an unmatched value is the stock INT 41.
fn follow(image: &impl SerializedImage, field: usize, what: &str) -> Result<Option<usize>> {
    let serialized = image.word(field)?;
    if serialized == 0 {
        return Ok(None);
    }
    image
        .relocate(serialized)
        .map(Some)
        .with_context(|| format!("DWD {what} {serialized:#x} at {field:#x} is outside its relocation rows"))
}

fn insert_floor(texture: usize, floor: &mut BTreeSet<usize>) -> Result<()> {
    ensure!(floor.insert(texture), "DWD texture {texture:#x} is reachable twice");
    Ok(())
}

/// Textures the stock placement reaches through one drawable's shader group
/// (00AA7C90: embedded TXD members via 00AC3720, resource-texture list via
/// 00AC3900), read from the still-serialized generation. Shared by the DWD
/// dictionary walk (per entry) and the Drawable store (its root).
pub(crate) fn drawable_texture_floor(
    image: &impl SerializedImage,
    drawable: usize,
    floor: &mut BTreeSet<usize>,
) -> Result<()> {
    let Some(group) = follow(image, drawable + DRAWABLE_SHADER_GROUP, "shader group")? else {
        return Ok(());
    };
    if let Some(txd) = follow(image, group + GROUP_TXD, "embedded TXD")? {
        let members = usize::from(image.half(txd + DICTIONARY_COUNT)?);
        if members != 0 {
            let array = follow(image, txd + DICTIONARY_ENTRIES, "embedded TXD members")?
                .context("DWD embedded TXD member array is null with a nonzero count")?;
            for member in 0..members {
                if let Some(texture) = follow(image, array + 8 * member, "embedded texture")? {
                    insert_floor(texture, floor)?;
                }
            }
        }
    }
    if let Some(list) = follow(image, group + GROUP_RESOURCE_TEXTURES, "resource texture list")? {
        let mut terminated = false;
        for slot in 0..RESOURCE_LIST_LIMIT {
            let Some(texture) = follow(image, list + 8 * slot, "resource texture")? else {
                terminated = true;
                break;
            };
            insert_floor(texture, floor)?;
        }
        ensure!(terminated, "DWD resource texture list at {list:#x} is not terminated");
    }
    Ok(())
}

/// Textures the stock DWD placement reaches through each drawable's shader
/// group, computed from the still-serialized generation before 00AA6E40
/// runs. Nested drawables of the GPU extension (00AA7200 -> 00AA7C90) are
/// not part of the floor; the scope admits them dynamically.
pub(crate) fn dwd_texture_floor(image: &impl SerializedImage, root: usize) -> Result<BTreeSet<usize>> {
    let mut floor = BTreeSet::new();
    let count = usize::from(image.half(root + DICTIONARY_COUNT)?);
    if count == 0 {
        return Ok(floor);
    }
    let entries = follow(image, root + DICTIONARY_ENTRIES, "drawable array")?
        .context("DWD drawable array is null with a nonzero count")?;
    for index in 0..count {
        let Some(drawable) = follow(image, entries + 8 * index, "drawable")? else {
            continue;
        };
        drawable_texture_floor(image, drawable, &mut floor)?;
    }
    Ok(floor)
}

/// The Drawable store's floor: the per-drawable walk over its one root.
pub(crate) fn single_drawable_texture_floor(image: &impl SerializedImage, root: usize) -> Result<BTreeSet<usize>> {
    let mut floor = BTreeSet::new();
    drawable_texture_floor(image, root, &mut floor)?;
    Ok(floor)
}

unsafe fn open_dictionary(
    image: *const u8,
    store: *const u8,
    node: *const u8,
    descriptor: *const u8,
) -> Result<Option<DictionaryScope>> {
    let Some(pins) = (unsafe { pin_dictionary(image, store, node, descriptor) })? else {
        return Ok(None);
    };
    trace_drawable_word(&pins);
    let identity = TxdDictionaryIdentity {
        object: pins.object,
        stream_id: pins.stream_id,
        order: pins.order,
    };
    let walked = match pins.kind {
        StoreKind::Txd => Ok(BTreeSet::new()),
        StoreKind::Dwd => dwd_texture_floor(&PinReader(&pins), pins.object.get()),
        StoreKind::Drawable => single_drawable_texture_floor(&PinReader(&pins), pins.object.get()),
        // No store layout: nothing is predicted; the primitives admit on demand.
        StoreKind::Generic { .. } => Ok(BTreeSet::new()),
    };
    let floor: BTreeMap<usize, bool> = walked
        .with_context(|| {
            format!("{:?} stream ID {:#x} order {} root {:#x}", pins.kind, pins.stream_id, pins.order, pins.object)
        })?
        .into_iter()
        .map(|texture| (texture, false))
        .collect();
    Ok(Some(DictionaryScope {
        image: image.addr(),
        identity,
        expected: match pins.kind {
            StoreKind::Txd => pins.expected,
            StoreKind::Dwd | StoreKind::Drawable | StoreKind::Generic { .. } => floor.len(),
        },
        pins,
        created: 0,
        failed: false,
        floor,
        textures: BTreeSet::new(),
        buffers: 0,
        buffer_bytes: 0,
        stock_textures: BTreeSet::new(),
        foreign_textures: BTreeSet::new(),
        stock_buffers: 0,
        stock_buffer_bytes: 0,
    }))
}

/// Observation sites of the Generic scope (stores without a store layout).
const GENERIC_SCOPE_SUMMARY: &str = "generic class-6 scope finished";
const GENERIC_TEXTURE_STOCK: &str = "generic class-6 scope texture left stock (native step failed)";
const GENERIC_TEXTURE_FOREIGN: &str = "generic class-6 scope texture outside the scope's rows (stock)";
const GENERIC_BUFFER_STOCK: &str = "generic class-6 scope buffer root left stock";

/// `Generic`: the store's ELF identity; otherwise the kind name.
fn store_label(kind: StoreKind) -> String {
    match kind {
        StoreKind::Generic { store, vtable } => format!("Generic store ELF {store:#x} vtable ELF {vtable:#x}"),
        owned => format!("{owned:?}"),
    }
}

/// Outcome of a buffer root placed while a class-6 relocation scope is open.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScopedBuffer {
    /// No scope, or the root's bytes are not class-6 staging of the scope.
    Unscoped,
    /// A native owner took the class-6 root; counted against the scope.
    Admitted,
    /// A class-6 root would leave the native owner: the scope fails.
    Refused,
}

/// `touches`: any byte in a class-6 span of the scope; `contained`: the
/// whole root lies in one class-6 span; `native`: a native alias exists.
fn scoped_buffer_decision(touches: bool, contained: bool, native: bool) -> ScopedBuffer {
    match (touches, contained && native) {
        (false, _) => ScopedBuffer::Unscoped,
        (true, true) => ScopedBuffer::Admitted,
        (true, false) => ScopedBuffer::Refused,
    }
}

fn classify_scoped_buffer(scope: &mut DictionaryScope, obj: usize, backing: usize, bytes: u64, native: bool) -> ScopedBuffer {
    let len = usize::try_from(bytes).unwrap_or(usize::MAX);
    let touches = backing != 0 && len != 0 && scope.pins.touches_class6(backing, len);
    let contained = touches && scope.pins.span(backing, len, false).is_ok();
    let decision = scoped_buffer_decision(touches, contained, native);
    if decision == ScopedBuffer::Admitted {
        scope.buffers += 1;
        scope.buffer_bytes += bytes;
    }
    if decision != ScopedBuffer::Refused {
        return decision;
    }
    let reason = if contained { "would take the stock console view" } else { "straddles its class-6 spans" };
    if let StoreKind::Generic { store, .. } = scope.pins.kind {
        // No store layout: the root keeps the owner's own status (stock).
        scope.stock_buffers += 1;
        scope.stock_buffer_bytes += bytes;
        sv_core::startup_guard_log::observe_once(
            GENERIC_BUFFER_STOCK,
            (store as u64) << 1 | u64::from(contained),
            || {
                format!(
                    "{} stream ID {:#x} order {}: class-6 buffer root {obj:#x} bytes {backing:#x}+{bytes:#x} {reason}, native alias {native}",
                    store_label(scope.pins.kind),
                    scope.identity.stream_id,
                    scope.identity.order,
                )
            },
        );
        return ScopedBuffer::Unscoped;
    }
    scope.failed = true;
    sv_core::startup_guard_log::log_now(&format!(
        "SkylineVice {:?} {:#x} generation {}: class-6 buffer root {obj:#x} bytes {backing:#x}+{bytes:#x} {}",
        scope.pins.kind,
        scope.identity.stream_id,
        scope.identity.order,
        reason
    ));
    ScopedBuffer::Refused
}

/// Called by the buffer-root owner (`startup_rawview_pool`) after deciding a
/// cut. `native` = the root now has a native alias over `backing`.
pub fn scoped_class6_buffer(obj: usize, backing: usize, bytes: u64, native: bool) -> ScopedBuffer {
    DICTIONARY.with_borrow_mut(|current| match current.as_mut() {
        Some(scope) => classify_scoped_buffer(scope, obj, backing, bytes, native),
        None => ScopedBuffer::Unscoped,
    })
}

/// Enter only around the completed worker relocation call at ELF 08AE5506.
/// 1 admits a native TXD, DWD, Drawable, Generic or plain-allocation scope;
/// 0 runs the stock relocation unscoped (CPU-only descriptors, and Generic
/// nodes that cannot be pinned, observed once); -1 stops a nested callback,
/// a node outside the current worker pool, or an owned (TXD/DWD/Drawable)
/// store whose generation is malformed: span counts beyond the node rows,
/// rows that differ from the descriptor, a zero/overflowing row, a root
/// outside the CPU rows, an empty TXD/DWD dictionary, or a floor walk that
/// hits the stock INT 41 (unmatched pointer), a duplicate texture or an
/// unterminated resource list. Each would make the native texture or buffer
/// owners read texels or buffer bytes from the wrong title span.
///
/// # Safety
/// The byte-checked bridge passes the live image, RDI, R15 and RDX. Stock
/// ordering must place the callback after the completed mounted-read receipt.
pub unsafe extern "sysv64" fn skylinevice_begin_startup_txd_views(
    image: *const u8,
    store: *const u8,
    node: *const u8,
    descriptor: *const u8,
) -> i32 {
    let result = catch_unwind(AssertUnwindSafe(|| {
        DICTIONARY.with_borrow_mut(|current| {
            ensure!(
                current.is_none() && PLAIN_ALLOCATION.with_borrow(Option::is_none),
                "nested streaming relocation callback"
            );
            if let Some(plain) = unsafe { classify_allocation_store(image, store, node, descriptor) }? {
                PLAIN_ALLOCATION.with_borrow_mut(|current| *current = Some(plain));
                return Ok(1);
            }
            let scope = unsafe { open_dictionary(image, store, node, descriptor) }?;
            let active = scope.is_some();
            *current = scope;
            Ok::<_, anyhow::Error>(i32::from(active))
        })
    }));
    match result {
        Ok(Ok(status)) => status,
        Ok(Err(error)) => {
            sv_core::startup_guard_log::log_now(&format!("SkylineVice streaming relocation scope: {error:#}"));
            -1
        }
        Err(_) => -1,
    }
}

/// Leave the scope after the original store callback and before its result
/// is published. 0: no scope (stock, unscoped). 1: complete. -1 only where a
/// native image or buffer of this generation would be left half-built when
/// the title retires the class-6 rows right after this call:
/// * TXD: a member texture without its native view (created < members);
/// * DWD/Drawable: a floor texture without its native view, or a texture
///   view creation that failed (its record keeps no native image);
/// * any owned scope: a class-6 buffer root the buffer owner refused
///   (`ScopedBuffer::Refused`, the root has no native alias over its bytes),
///   or a rejected backing request (the texture took an unported arm).
/// A Generic scope always finishes with 1 and logs one summary per store.
pub extern "sysv64" fn skylinevice_finish_startup_txd_views() -> i32 {
    if PLAIN_ALLOCATION.with_borrow_mut(Option::take).is_some() {
        return 1;
    }
    let Some(scope) = DICTIONARY.with_borrow_mut(Option::take) else {
        return 0;
    };
    finish_scope(&scope)
}

/// DWD textures the static map expects that never reached a native view.
fn missing_floor(floor: &BTreeMap<usize, bool>) -> Vec<usize> {
    floor.iter().filter(|(_, created)| !**created).map(|(texture, _)| *texture).collect()
}

/// The one-line summary of a Generic scope.
fn generic_summary(scope: &DictionaryScope) -> String {
    format!(
        "{} stream ID {:#x} order {} root {:#x}: textures native {}, left stock {}, outside rows {}; class-6 buffers native {} ({:#x} bytes), left stock {} ({:#x} bytes)",
        store_label(scope.pins.kind),
        scope.identity.stream_id,
        scope.identity.order,
        scope.identity.object,
        scope.created,
        scope.stock_textures.len(),
        scope.foreign_textures.len(),
        scope.buffers,
        scope.buffer_bytes,
        scope.stock_buffers,
        scope.stock_buffer_bytes
    )
}

fn finish_scope(scope: &DictionaryScope) -> i32 {
    match scope.pins.kind {
        StoreKind::Generic { store, .. } => {
            sv_core::startup_guard_log::observe_once(GENERIC_SCOPE_SUMMARY, store as u64, || generic_summary(scope));
        }
        StoreKind::Txd => {
            if scope.failed || scope.created != scope.expected {
                eprintln!(
                    "SkylineVice TXD {:#x} generation {} created {} of {} views",
                    scope.identity.stream_id, scope.identity.order, scope.created, scope.expected
                );
                return -1;
            }
        }
        StoreKind::Dwd | StoreKind::Drawable => {
            let missing = missing_floor(&scope.floor);
            if scope.failed || !missing.is_empty() {
                sv_core::startup_guard_log::log_now(&format!(
                    "SkylineVice {:?} {:#x} generation {} root {:#x}: failed {}, created {} views (floor {}, missing {:x?}), class-6 buffers {} ({:#x} bytes)",
                    scope.pins.kind,
                    scope.identity.stream_id,
                    scope.identity.order,
                    scope.identity.object,
                    scope.failed,
                    scope.created,
                    scope.expected,
                    &missing[..missing.len().min(8)],
                    scope.buffers,
                    scope.buffer_bytes
                ));
                return -1;
            }
        }
    }
    1
}

struct Recipe {
    sampled: TxdSampledView,
    layout: TxdLayout,
    kind: u8,
    footprint: usize,
    source: *const u8,
}

/// Stock relocation predicate at 00AC3A03 and 00AC3A2A..4D. A texture
/// selecting this arm needs a generation-owned writer/reader/retirement
/// contract, not the sampled-view uploader below.
fn needs_txd_state_record(flags: u16) -> bool {
    flags & 0x00e0 != 0
        || ((flags & flags.wrapping_sub(1)) != 0
            && flags & 0x0200 == 0
            && u32::from(flags & 0xfd17).wrapping_sub(3) <= 0xffff_fffd)
}

/// Every refusal names the texture description it was given, so a stop on
/// a new texture shows which layout or format it carried.
fn recipe(scope: &DictionaryScope, image: *const u8, texture: &[u8; 0x60]) -> Result<Recipe> {
    let mut hw_format = None;
    recipe_checked(scope, image, texture, &mut hw_format)
        .with_context(|| describe_txd(texture, hw_format))
}

/// The plan's input fields read straight from the relocated texture record;
/// the hardware format only once the base-table lookup has been made.
fn describe_txd(texture: &[u8; 0x60], hw_format: Option<u32>) -> String {
    let footprint = (dword(texture, 8) as usize)
        .checked_mul(usize::from(half(texture, 0xc) & 0x0fff))
        .map_or_else(|| "overflow".to_owned(), |bytes| format!("{bytes:#x}"));
    let hw_format = hw_format.map_or_else(|| "unresolved".to_owned(), |hw| format!("{hw:#04x}"));
    format!(
        "TXD texture kind {} engine fmt {:#04x} hw fmt {hw_format} tile mode {} {}x{} depth/layers {} mips {} footprint {footprint}",
        texture[0x3e],
        texture[0x3f],
        texture[0x40],
        half(texture, 0x38),
        half(texture, 0x3a),
        half(texture, 0x3c),
        texture[0x42],
    )
}

fn recipe_checked(
    scope: &DictionaryScope,
    image: *const u8,
    texture: &[u8; 0x60],
    hw_format: &mut Option<u32>,
) -> Result<Recipe> {
    ensure!(image.addr() == scope.image, "TXD image owner changed");
    let flags = half(texture, 0xe);
    ensure!(
        !needs_txd_state_record(flags),
        "TXD flags {flags:#x} select an unserved generation-owned state record"
    );
    // Flags restrict the stock geometry call to retaining supplied backing.
    // +0x41 == 0 is the witnessed non-MSAA, no override path.
    ensure!(
        texture[0x41] == 0 && texture[0x10] & 4 == 0,
        "unsupported TXD backing flags"
    );
    let engine_format = texture[0x3f];
    let sampled = resolve_txd_sampled_view(engine_format, flags, half(texture, 0x4c))?;
    // The pinned stock base lookup at 01BCC554 uses this immutable table.
    // The sampled mapper has already bounded the engine format.
    let base_format = unsafe {
        image
            .add((*BASE_FORMATS_RVA) + 8 * usize::from(engine_format - 2))
            .cast::<u32>()
            .read_unaligned()
    };
    *hw_format = Some(base_format);
    let kind = texture[0x3e];
    let footprint = (dword(texture, 8) as usize)
        .checked_mul(usize::from(half(texture, 0xc) & 0x0fff))
        .context("TXD backing footprint overflow")?;
    let layout = plan_txd_layout(TxdSourceDesc {
        kind,
        hw_format: u8::try_from(base_format)?,
        tile_mode: texture[0x40],
        width: u32::from(half(texture, 0x38)),
        height: u32::from(half(texture, 0x3a)),
        depth_or_layers: u32::from(half(texture, 0x3c)),
        mip_levels: u32::from(texture[0x42]),
        footprint,
    })
    .map_err(anyhow::Error::msg)?;
    let source = scope.span(word(texture, 0x18), layout.source_bytes, false)?;
    Ok(Recipe {
        sampled,
        layout,
        kind,
        footprint,
        source,
    })
}

/// Gate the stock CPU geometry/backing call at ELF 00AC41E4. Return 1 to
/// execute the original call only on the borrowed backing arm, 0 outside
/// the scope, or -1 to stop before the title can take an unported arm.
///
/// # Safety
/// The bridge supplies the genuine texture and stock stack request.
pub unsafe extern "sysv64" fn skylinevice_check_startup_txd_backing(
    image: *const u8,
    texture: *const u8,
    request: *const u8,
) -> i32 {
    let result = catch_unwind(AssertUnwindSafe(|| {
        DICTIONARY.with_borrow_mut(|current| {
            let Some(scope) = current.as_mut() else {
                return Ok(0);
            };
            if !scope.pins.kind.is_owned() {
                return Ok(unsafe { generic_backing(scope, image, texture, request) });
            }
            let checked = unsafe { check_backing(scope, image, texture, request) };
            scope.failed |= checked.is_err();
            checked
        })
    }));
    match result {
        Ok(Ok(status)) => status,
        Ok(Err(error)) => {
            eprintln!("SkylineVice TXD backing: {error:#}");
            -1
        }
        Err(_) => -1,
    }
}

/// The borrowed-backing arm check shared by every scope kind.
///
/// # Safety
/// As [`skylinevice_check_startup_txd_backing`].
unsafe fn check_backing(
    scope: &DictionaryScope,
    image: *const u8,
    texture: *const u8,
    request: *const u8,
) -> Result<i32> {
    let texture = scope.texture(texture.addr())?;
    let recipe = recipe(scope, image, &texture)?;
    ensure!(!request.is_null(), "missing TXD backing request");
    let request = unsafe { request.cast::<[u8; 0x25]>().read_unaligned() };
    ensure!(
        word(&request, 0) == 0
            && word(&request, 8) == 0
            && word(&request, 0x10) == recipe.source.addr()
            && word(&request, 0x18) == recipe.footprint
            && dword(&request, 0x20) == 0
            && request[0x24] == 0,
        "unsupported TXD backing request"
    );
    Ok(1)
}

/// Generic scope: the texture record if it lies in one of the scope's
/// class-5 rows and its texel source (+0x18, the field the native recipe
/// reads) starts in one of its class-6 rows. `None`: not this scope's.
fn generic_record(scope: &DictionaryScope, texture: usize) -> Option<[u8; 0x60]> {
    let record = scope.cpu_record::<0x60>(texture).ok()?;
    scope.pins.touches_class6(word(&record, 0x18), 1).then_some(record)
}

/// Generic scope: is `texture` already decided stock (left stock or not
/// ours)? Otherwise its record, to try the native path.
fn generic_admission(scope: &mut DictionaryScope, texture: usize) -> Option<[u8; 0x60]> {
    if scope.stock_textures.contains(&texture) || scope.foreign_textures.contains(&texture) {
        return None;
    }
    let record = generic_record(scope, texture);
    if record.is_none() {
        scope.foreign_textures.insert(texture);
        let StoreKind::Generic { store, .. } = scope.pins.kind else { unreachable!() };
        sv_core::startup_guard_log::observe_once(GENERIC_TEXTURE_FOREIGN, store as u64, || {
            format!(
                "{} stream ID {:#x} order {}: texture {texture:#x} record or texels outside the scope's rows",
                store_label(scope.pins.kind),
                scope.identity.stream_id,
                scope.identity.order
            )
        });
    }
    record
}

/// Generic scope: a native step failed for an admitted texture; it stays
/// stock-only and the scope continues.
fn generic_leave_stock(scope: &mut DictionaryScope, texture: usize, record: &[u8; 0x60], stage: &str, error: &str) {
    scope.stock_textures.insert(texture);
    let key = u64::from(record[0x3e])
        | u64::from(record[0x3f]) << 8
        | u64::from(record[0x40]) << 16
        | u64::from(record[0x41]) << 24
        | u64::from(half(record, 0xe)) << 32
        | u64::from(half(record, 0x4c) & 0x7fff) << 48
        | u64::from(stage == "view") << 63;
    sv_core::startup_guard_log::observe_once(GENERIC_TEXTURE_STOCK, key, || {
        format!(
            "{} stream ID {:#x} order {}: texture {texture:#x} {stage}: {error} ({}, flags {:#x}, selector {:#x})",
            store_label(scope.pins.kind),
            scope.identity.stream_id,
            scope.identity.order,
            describe_txd(record, None),
            half(record, 0xe),
            half(record, 0x4c)
        )
    });
}

fn panic_text(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|text| (*text).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "panic".to_owned())
}

/// Generic scope at 00AC41E4: 1 when the native path admits the texture's
/// borrowed backing, otherwise 0 (stock). Never -1.
///
/// # Safety
/// As [`skylinevice_check_startup_txd_backing`].
unsafe fn generic_backing(scope: &mut DictionaryScope, image: *const u8, texture: *const u8, request: *const u8) -> i32 {
    let Some(record) = generic_admission(scope, texture.addr()) else {
        return 0;
    };
    let checked = catch_unwind(AssertUnwindSafe(|| unsafe { check_backing(scope, image, texture, request) }));
    match checked {
        Ok(Ok(status)) => status,
        Ok(Err(error)) => {
            generic_leave_stock(scope, texture.addr(), &record, "backing", &format!("{error:#}"));
            0
        }
        Err(payload) => {
            generic_leave_stock(scope, texture.addr(), &record, "backing", &panic_text(&*payload));
            0
        }
    }
}

/// Generic scope at 00AC428B: the native token, or [`STOCK_VIEW`] so the
/// original view creation runs. Never the original failure (0).
///
/// # Safety
/// As [`skylinevice_create_startup_txd_view`].
unsafe fn generic_view(scope: &mut DictionaryScope, image: *const u8, texture: *const u8, request: *const u8) -> usize {
    let Some(record) = generic_admission(scope, texture.addr()) else {
        return STOCK_VIEW;
    };
    let created = catch_unwind(AssertUnwindSafe(|| unsafe { create(scope, image, texture, request) }));
    let error = match created {
        Ok(Ok(token)) => {
            scope.created += 1;
            scope.textures.insert(texture.addr());
            return token;
        }
        Ok(Err(error)) => format!("{error:#}"),
        Err(payload) => panic_text(&*payload),
    };
    generic_leave_stock(scope, texture.addr(), &record, "view", &error);
    STOCK_VIEW
}

unsafe fn create(
    scope: &DictionaryScope,
    image: *const u8,
    texture: *const u8,
    request: *const u8,
) -> Result<usize> {
    ensure!(
        !scope.failed && (scope.pins.kind != StoreKind::Txd || scope.created < scope.expected),
        "TXD generation is closed"
    );
    let fields = scope.texture(texture.addr())?;
    let Recipe {
        sampled,
        layout,
        kind,
        source,
        ..
    } = recipe(scope, image, &fields)?;
    ensure!(!request.is_null(), "missing TXD sampled request");
    let request = unsafe { request.cast::<[u8; 0x1c]>().read_unaligned() };
    let mip_levels = layout.mips.len() as u32;
    let stock_layers = match kind {
        2 => layout.array_layers / 6,
        _ => layout.array_layers,
    };
    ensure!(
        dword(&request, 0) == 2
            && dword(&request, 4) == 0
            && dword(&request, 8) == mip_levels
            && dword(&request, 0xc) == 0
            && dword(&request, 0x10) == stock_layers
            && dword(&request, 0x14) == 0
            && request[0x18..0x1c] == [0, 0, fields[0x3f], 0],
        "TXD sampled request is not the normalized full default"
    );
    let auxiliary = NonZeroUsize::new(word(&fields, 0x28)).context("missing TXD auxiliary")?;
    let aux = scope.cpu_record::<0x20>(auxiliary.get())?;
    ensure!(
        word(&aux, 0) == scope.image + (*AUX_VTABLE_RVA)
            && word(&aux, 8) == texture.addr()
            && word(&aux, 0x18) == 0,
        "TXD auxiliary is not the stock uncommitted sampled view"
    );
    let texture = NonZeroUsize::new(texture.addr()).context("null TXD texture")?;
    let identity = TxdViewIdentity {
        dictionary: scope.identity,
        texture,
        auxiliary,
    };

    // Kind 0 is the engine's 1D texture (one row), planned linear only.
    let kind = match (kind, layout.array_layers) {
        (0, 1) => EagerTextureKind::D1,
        (0, _) => EagerTextureKind::D1Array,
        (1, 1) => EagerTextureKind::D2,
        (1, _) => EagerTextureKind::D2Array,
        (2, 6) => EagerTextureKind::Cube,
        (2, _) => EagerTextureKind::CubeArray,
        (3, _) => EagerTextureKind::D3,
        _ => anyhow::bail!("unsupported TXD image kind"),
    };
    let extent = |[width, height, depth]: [u32; 3]| vk::Extent3D {
        width,
        height,
        depth,
    };
    let image = EagerTextureDesc {
        format: sampled.format,
        components: sampled.components,
        kind,
        extent: extent(layout.mips[0].extent),
        array_layers: layout.array_layers,
        mip_levels,
    };
    let range = vk::ImageSubresourceRange::default()
        .aspect_mask(vk::ImageAspectFlags::COLOR)
        .level_count(image.mip_levels)
        .layer_count(image.array_layers);

    // r152: `source` is the title's class-6 row, valid for this relocation
    // callback only. Detiling copies the tight bytes out here, and the Vulkan
    // uploader copies those into owned staging; nothing reads the row later.
    let source = unsafe { std::slice::from_raw_parts(source, layout.source_bytes) };
    let mut storage = Vec::with_capacity(layout.mips.len());
    let mut total = 0usize;
    for (level, mip) in layout.mips.iter().enumerate() {
        let len = mip
            .tight_layer_bytes
            .checked_mul(image.array_layers as usize)
            .context("TXD tight mip size overflow")?;
        total = total
            .checked_add(len)
            .context("TXD packed mip size overflow")?;
        ensure!(
            total <= source.len(),
            "TXD tight data exceeds its stock source footprint"
        );
        let mut bytes = Vec::new();
        bytes.try_reserve_exact(len)?;
        bytes.resize(len, 0);
        layout
            .detile_mip(source, level as u32, 0, image.array_layers, &mut bytes)
            .map_err(anyhow::Error::msg)?;
        storage.push(bytes);
    }
    let mips: Vec<_> = layout
        .mips
        .iter()
        .zip(&storage)
        .map(|(mip, bytes)| EagerTextureMip {
            extent: extent(mip.extent),
            bytes,
        })
        .collect();
    Ok(create_startup_txd_view(identity, image, range, &mips)?
        .0
        .get())
}

/// Replace the eager sampled creation call at ELF 00AC428B. Zero selects
/// the original failure at 00AC4298; the stock caller stores a real native
/// token on success. MAX means this call was outside a checked TXD scope.
///
/// # Safety
/// The checked call supplies the current image, relocated title texture,
/// and the stock normalized stack request (original RDI and RSI).
pub unsafe extern "sysv64" fn skylinevice_create_startup_txd_view(
    image: *const u8,
    texture: *const u8,
    request: *const u8,
) -> usize {
    let result = catch_unwind(AssertUnwindSafe(|| {
        DICTIONARY.with_borrow_mut(|current| {
            let Some(scope) = current.as_mut() else {
                return Ok(STOCK_VIEW);
            };
            if !scope.pins.kind.is_owned() {
                return Ok(unsafe { generic_view(scope, image, texture, request) });
            }
            let token = unsafe { create(scope, image, texture, request) };
            if token.is_ok() {
                scope.created += 1;
                if scope.pins.kind != StoreKind::Txd {
                    scope.textures.insert(texture.addr());
                    if let Some(created) = scope.floor.get_mut(&texture.addr()) {
                        *created = true;
                    }
                }
            } else {
                scope.failed = true;
            }
            token
        })
    }));
    match result {
        Ok(Ok(token)) => token,
        Ok(Err(error)) => {
            eprintln!("SkylineVice TXD view for {texture:p}: {error:#}");
            0
        }
        Err(_) => 0,
    }
}

#[cfg(test)]
mod dwd_tests {
    use super::*;
    use std::collections::HashMap;

    /// Serialized generation: CPU region 0x5000_0000 maps to `CPU`, class 6
    /// 0x6000_0000 to `GPU`, as rows (region, base, bytes) at node+0x18.
    const CPU: usize = 0x1_0000_0000;
    const GPU: usize = 0x2_0000_0000;

    #[derive(Default)]
    struct Fake(HashMap<usize, u64>);

    impl Fake {
        fn ptr(&mut self, at: usize, serialized: u64) {
            self.0.insert(at, serialized);
        }
        fn count(&mut self, at: usize, value: u16) {
            self.0.insert(at, u64::from(value));
        }
    }

    impl SerializedImage for Fake {
        fn word(&self, address: usize) -> Result<u64> {
            ensure!((CPU..CPU + 0x1000).contains(&address), "outside CPU spans {address:#x}");
            Ok(self.0.get(&address).copied().unwrap_or(0))
        }
        fn half(&self, address: usize) -> Result<u16> {
            Ok(self.word(address)? as u16)
        }
        fn relocate(&self, serialized: u64) -> Option<usize> {
            sv_stream_bridge::startup_stream_nodes::startup_txd_pins::relocate_serialized(
                &[
                    sv_stream_bridge::startup_stream_nodes::startup_txd_pins::RelocationRow {
                        region: 0x5000_0000,
                        base: CPU,
                        bytes: 0x1000,
                    },
                    sv_stream_bridge::startup_stream_nodes::startup_txd_pins::RelocationRow {
                        region: 0x6000_0000,
                        base: GPU,
                        bytes: 0x2_0000,
                    },
                ],
                serialized,
            )
        }
    }

    #[test]
    fn drawable_word_requires_an_aligned_class_five_exact_match() {
        let mut image = Fake::default();
        image.ptr(CPU + 0x10, 0x500e_b7e5);
        image.ptr(CPU + 0x18, 0x7a18_8588_2ac9_748a);
        image.ptr(CPU + 0x20, 0x42);
        let filter = DrawableWord::parse("50000018=7a1885882ac9748a").unwrap();
        assert_eq!(filter.lookup(&image), Some((CPU + 0x18, Some(0x500e_b7e5), Some(0x42))));
        assert!(DrawableWord::parse("50000018=1").unwrap().lookup(&image).is_none());
        assert!(DrawableWord::parse("50001000=0").unwrap().lookup(&image).is_none());
        for invalid in ["50000019=0", "60000000=0", "150000000=0", "50000000=", "50000000"] {
            assert!(DrawableWord::parse(invalid).is_none());
        }
    }

    #[test]
    fn drawable_word_neighbors_stay_inside_cpu_rows() {
        let image = Fake::default();
        let first = DrawableWord::parse("0x50000000=0x0").unwrap();
        assert_eq!(first.lookup(&image), Some((CPU, None, Some(0))));
        let last = DrawableWord::parse("50000ff8=0").unwrap();
        assert_eq!(last.lookup(&image), Some((CPU + 0xff8, Some(0), None)));
    }

    /// Two drawables: the first has an embedded TXD with two members (one
    /// null slot in between) and a one-entry resource list; the second has
    /// no shader group. A null dictionary slot is skipped like 00AA6E40.
    fn dictionary() -> (Fake, usize) {
        let mut m = Fake::default();
        let root = CPU + 0x10;
        m.count(root + 0x38, 3);
        m.ptr(root + 0x30, 0x5000_0100);
        m.ptr(CPU + 0x100, 0x5000_0200); // drawable 0
        m.ptr(CPU + 0x108, 0); // null slot
        m.ptr(CPU + 0x110, 0x5000_0300); // drawable 1, no group
        m.ptr(CPU + 0x200 + 0x10, 0x5000_0400); // group
        m.ptr(CPU + 0x400 + 0x08, 0x5000_0500); // embedded TXD
        m.count(CPU + 0x500 + 0x38, 3);
        m.ptr(CPU + 0x500 + 0x30, 0x5000_0600);
        m.ptr(CPU + 0x600, 0x5000_0700);
        m.ptr(CPU + 0x610, 0x5000_0760);
        m.ptr(CPU + 0x400 + 0x30, 0x5000_0800); // resource list
        m.ptr(CPU + 0x800, 0x5000_0900);
        (m, root)
    }

    #[test]
    fn floor_follows_the_stock_embedded_txd_and_resource_list() {
        let (m, root) = dictionary();
        let floor = dwd_texture_floor(&m, root).unwrap();
        assert_eq!(
            floor.into_iter().collect::<Vec<_>>(),
            vec![CPU + 0x700, CPU + 0x760, CPU + 0x900]
        );
    }

    #[test]
    fn floor_refuses_the_stock_int41_duplicates_and_unterminated_lists() {
        let (mut m, root) = dictionary();
        m.ptr(CPU + 0x610, 0x7000_0000); // matches no relocation row: stock INT 41
        let error = dwd_texture_floor(&m, root).unwrap_err().to_string();
        assert!(error.contains("embedded texture 0x70000000"), "{error}");

        let (mut m, root) = dictionary();
        m.ptr(CPU + 0x800, 0x5000_0700); // list repeats a TXD member
        assert!(dwd_texture_floor(&m, root).unwrap_err().to_string().contains("reachable twice"));

        let (mut m, root) = dictionary();
        m.ptr(CPU + 0x400 + 0x30, 0x5000_0f00); // list runs off the CPU span
        for slot in 0..0x20 {
            m.ptr(CPU + 0xf00 + 8 * slot, 0x5000_0a00 + 0x10 * slot as u64);
        }
        assert!(dwd_texture_floor(&m, root).is_err());

        let (mut m, root) = dictionary();
        m.ptr(root + 0x30, 0);
        assert!(dwd_texture_floor(&m, root).unwrap_err().to_string().contains("drawable array is null"));
    }

    /// The Drawable store's root is drawable 0 of [`dictionary`] by
    /// itself: the same per-drawable walk, without the dictionary level.
    #[test]
    fn single_drawable_floor_is_the_per_drawable_walk() {
        let (m, root) = dictionary();
        let drawable = CPU + 0x200;
        let floor = single_drawable_texture_floor(&m, drawable).unwrap();
        assert_eq!(floor.into_iter().collect::<Vec<_>>(), vec![CPU + 0x700, CPU + 0x760, CPU + 0x900]);
        // The dictionary walk is the union of its entries' walks.
        let mut union = BTreeSet::new();
        drawable_texture_floor(&m, drawable, &mut union).unwrap();
        drawable_texture_floor(&m, CPU + 0x300, &mut union).unwrap();
        assert_eq!(union, dwd_texture_floor(&m, root).unwrap());
        // A drawable without a shader group has an empty floor.
        assert!(single_drawable_texture_floor(&m, CPU + 0x300).unwrap().is_empty());
        // The drawable root's dictionary-count offset (+0x38) is never read.
        let (mut m, _) = dictionary();
        m.count(drawable + 0x38, 0x7fff);
        assert_eq!(single_drawable_texture_floor(&m, drawable).unwrap().len(), 3);
        // Stock INT 41 on the shader group pointer: malformed owned scope.
        let (mut m, _) = dictionary();
        m.ptr(drawable + 0x10, 0x7000_0000);
        let error = single_drawable_texture_floor(&m, drawable).unwrap_err().to_string();
        assert!(error.contains("shader group 0x70000000"), "{error}");
    }

    #[test]
    fn empty_dictionary_has_no_floor() {
        let mut m = Fake::default();
        m.count(CPU + 0x38, 0);
        assert!(dwd_texture_floor(&m, CPU).unwrap().is_empty());
    }

    #[test]
    fn class6_buffers_must_end_native() {
        use ScopedBuffer::*;
        assert_eq!(scoped_buffer_decision(false, false, false), Unscoped);
        assert_eq!(scoped_buffer_decision(false, false, true), Unscoped);
        assert_eq!(scoped_buffer_decision(true, true, true), Admitted);
        // stock replay over class-6 staging, or a root straddling the spans
        assert_eq!(scoped_buffer_decision(true, true, false), Refused);
        assert_eq!(scoped_buffer_decision(true, false, true), Refused);
        // outside any scope the owner's status is untouched
        assert_eq!(scoped_class6_buffer(0x1000, GPU, 0x40, false), Unscoped);
    }

    #[test]
    fn finish_requires_every_floor_texture() {
        let mut floor: BTreeMap<_, _> = [(1usize, true), (2, false), (3, true)].into();
        assert_eq!(missing_floor(&floor), vec![2]);
        *floor.get_mut(&2).unwrap() = true;
        assert!(missing_floor(&floor).is_empty());
        // no scope open: the bridge's stock comparison (0 == 0) holds
        assert_eq!(skylinevice_finish_startup_txd_views(), 0);
    }
}

#[cfg(test)]
mod generic_tests {
    use super::*;
    use sv_stream_bridge::startup_stream_nodes::startup_txd_pins::RelocationRow;

    const FRAGMENT: StoreKind = StoreKind::Generic { store: 0x0e79_9630, vtable: 0x0a2b_8ec8 };
    /// Engine format 0x1c (R8G8B8A8_UNORM, hardware 0x38), 4x4, one mip,
    /// linear: 4 rows of a 256-byte pitch = 0x400 source bytes.
    const ENGINE_FORMAT: u8 = 0x1c;
    const SOURCE_BYTES: usize = 0x400;

    /// Title memory of one Generic generation (r184a fragment shape: two
    /// class-5 rows, one class-6 row) and the image's base format table.
    struct Title {
        cpu: Vec<u8>,
        cpu2: Vec<u8>,
        gpu: Vec<u8>,
        formats: Vec<u8>,
    }

    impl Title {
        fn new() -> Self {
            let mut formats = vec![0u8; 8 * 0x80];
            let at = 8 * usize::from(ENGINE_FORMAT - 2);
            formats[at..at + 4].copy_from_slice(&0x38u32.to_le_bytes());
            Title { cpu: vec![0u8; 0x800], cpu2: vec![0u8; 0x200], gpu: vec![0u8; 0x3b0 + SOURCE_BYTES], formats }
        }
        fn image(&self) -> *const u8 {
            self.formats.as_ptr().wrapping_sub(*BASE_FORMATS_RVA)
        }
        fn cpu(&self) -> usize {
            self.cpu.as_ptr().addr()
        }
        fn gpu(&self) -> usize {
            self.gpu.as_ptr().addr()
        }
        /// A sampled-view texture record at cpu+`at` whose texels start at gpu+`texels`.
        fn texture(&mut self, at: usize, texels: usize, flags: u16) -> usize {
            let source = self.gpu() + texels;
            let record = &mut self.cpu[at..at + 0x60];
            record[8..0xc].copy_from_slice(&(SOURCE_BYTES as u32).to_le_bytes());
            record[0xc..0xe].copy_from_slice(&1u16.to_le_bytes());
            record[0xe..0x10].copy_from_slice(&flags.to_le_bytes());
            record[0x18..0x20].copy_from_slice(&source.to_le_bytes());
            record[0x38..0x3a].copy_from_slice(&4u16.to_le_bytes());
            record[0x3a..0x3c].copy_from_slice(&4u16.to_le_bytes());
            record[0x3c..0x3e].copy_from_slice(&1u16.to_le_bytes());
            record[0x3e] = 1;
            record[0x3f] = ENGINE_FORMAT;
            record[0x40] = 0;
            record[0x42] = 1;
            record[0x4c..0x4e].copy_from_slice(&2u16.to_le_bytes());
            self.cpu() + at
        }
        fn scope(&self) -> DictionaryScope {
            let rows = vec![
                RelocationRow { region: 0x5000_0000, base: self.cpu(), bytes: self.cpu.len() },
                RelocationRow { region: 0x5000_0800, base: self.cpu2.as_ptr().addr(), bytes: self.cpu2.len() },
                RelocationRow { region: 0x6000_0000, base: self.gpu(), bytes: self.gpu.len() },
            ];
            let object = NonZeroUsize::new(self.cpu() + 0x10).unwrap();
            let pins = PinnedDictionary::from_rows(FRAGMENT, object, 0x40458, 8916, 0, rows, 2);
            DictionaryScope {
                image: self.image().addr(),
                identity: TxdDictionaryIdentity { object, stream_id: 0x40458, order: 8916 },
                pins,
                expected: 0,
                created: 0,
                failed: false,
                floor: BTreeMap::new(),
                textures: BTreeSet::new(),
                buffers: 0,
                buffer_bytes: 0,
                stock_textures: BTreeSet::new(),
                foreign_textures: BTreeSet::new(),
                stock_buffers: 0,
                stock_buffer_bytes: 0,
            }
        }
    }

    fn backing_request(source: usize) -> [u8; 0x25] {
        let mut request = [0u8; 0x25];
        request[0x10..0x18].copy_from_slice(&source.to_le_bytes());
        request[0x18..0x20].copy_from_slice(&SOURCE_BYTES.to_le_bytes());
        request
    }

    fn view_request() -> [u8; 0x1c] {
        let mut request = [0u8; 0x1c];
        request[0..4].copy_from_slice(&2u32.to_le_bytes());
        request[8..0xc].copy_from_slice(&1u32.to_le_bytes());
        request[0x10..0x14].copy_from_slice(&1u32.to_le_bytes());
        request[0x1a] = ENGINE_FORMAT;
        request
    }

    fn with_scope<T>(work: impl FnOnce(&DictionaryScope) -> T) -> T {
        DICTIONARY.with_borrow(|current| work(current.as_ref().expect("scope open")))
    }

    #[test]
    fn generic_scope_admits_textures_in_its_rows_on_demand() {
        let mut title = Title::new();
        let inside = title.texture(0x100, 0x3b0, 0x8);
        DICTIONARY.with_borrow_mut(|current| *current = Some(title.scope()));
        let image = title.image();
        let request = backing_request(title.gpu() + 0x3b0);
        // No floor, no expected set: the record and its texels lie in the rows.
        assert_eq!(unsafe { skylinevice_check_startup_txd_backing(image, inside as *const u8, request.as_ptr()) }, 1);
        with_scope(|scope| {
            assert!(!scope.failed && scope.stock_textures.is_empty() && scope.foreign_textures.is_empty());
        });
        assert_eq!(skylinevice_finish_startup_txd_views(), 1);
    }

    #[test]
    fn textures_outside_the_rows_are_not_the_scopes() {
        let mut title = Title::new();
        // texels outside every class-6 row
        let outside_texels = title.texture(0x100, 0, 0x8);
        title.cpu[0x118..0x120].copy_from_slice(&0x1234_5000usize.to_le_bytes());
        let foreign_record = vec![0u8; 0x60];
        DICTIONARY.with_borrow_mut(|current| *current = Some(title.scope()));
        let image = title.image();
        let request = backing_request(0);
        let view = view_request();
        for texture in [outside_texels, foreign_record.as_ptr().addr()] {
            assert_eq!(unsafe { skylinevice_check_startup_txd_backing(image, texture as *const u8, request.as_ptr()) }, 0);
            assert_eq!(unsafe { skylinevice_create_startup_txd_view(image, texture as *const u8, view.as_ptr()) }, STOCK_VIEW);
        }
        with_scope(|scope| {
            assert_eq!(scope.foreign_textures.len(), 2);
            assert!(!scope.failed && scope.created == 0 && scope.stock_textures.is_empty());
        });
        assert_eq!(skylinevice_finish_startup_txd_views(), 1);
    }

    #[test]
    fn a_failing_native_step_leaves_the_texture_stock_and_the_scope_open() {
        let mut title = Title::new();
        // flags 0x20 select the generation-owned state record arm
        let state_record = title.texture(0x100, 0x3b0, 0x20);
        // valid backing, but no stock auxiliary (+0x28) at view creation
        let no_auxiliary = title.texture(0x200, 0x3b0, 0x8);
        DICTIONARY.with_borrow_mut(|current| *current = Some(title.scope()));
        let image = title.image();
        let request = backing_request(title.gpu() + 0x3b0);
        let view = view_request();
        assert_eq!(unsafe { skylinevice_check_startup_txd_backing(image, state_record as *const u8, request.as_ptr()) }, 0);
        assert_eq!(unsafe { skylinevice_create_startup_txd_view(image, state_record as *const u8, view.as_ptr()) }, STOCK_VIEW);
        assert_eq!(unsafe { skylinevice_check_startup_txd_backing(image, no_auxiliary as *const u8, request.as_ptr()) }, 1);
        assert_eq!(unsafe { skylinevice_create_startup_txd_view(image, no_auxiliary as *const u8, view.as_ptr()) }, STOCK_VIEW);
        with_scope(|scope| {
            assert!(!scope.failed);
            assert_eq!(scope.stock_textures.iter().copied().collect::<Vec<_>>(), vec![state_record, no_auxiliary]);
            assert_eq!(scope.created, 0);
        });
        // A texture left stock stays stock for the rest of the scope.
        assert_eq!(unsafe { skylinevice_check_startup_txd_backing(image, no_auxiliary as *const u8, request.as_ptr()) }, 0);
        assert_eq!(skylinevice_finish_startup_txd_views(), 1);
    }

    #[test]
    fn refused_buffer_roots_run_stock_in_a_generic_scope() {
        let title = Title::new();
        DICTIONARY.with_borrow_mut(|current| *current = Some(title.scope()));
        let gpu = title.gpu();
        // native alias over class-6 bytes: admitted
        assert_eq!(scoped_class6_buffer(0x1000, gpu, 0x100, true), ScopedBuffer::Admitted);
        // stock replay over class-6 staging, and a straddling root: stock
        assert_eq!(scoped_class6_buffer(0x2000, gpu + 0x100, 0x80, false), ScopedBuffer::Unscoped);
        assert_eq!(scoped_class6_buffer(0x3000, gpu + 0x700, 0x200, true), ScopedBuffer::Unscoped);
        // bytes outside the scope: unscoped as before
        assert_eq!(scoped_class6_buffer(0x4000, title.cpu(), 0x40, false), ScopedBuffer::Unscoped);
        with_scope(|scope| {
            assert!(!scope.failed);
            assert_eq!((scope.buffers, scope.buffer_bytes, scope.stock_buffers, scope.stock_buffer_bytes), (1, 0x100, 2, 0x280));
        });
        assert_eq!(skylinevice_finish_startup_txd_views(), 1);
    }

    #[test]
    fn generic_finish_succeeds_with_its_summary() {
        let title = Title::new();
        let mut scope = title.scope();
        scope.created = 3;
        scope.stock_textures.insert(1);
        scope.foreign_textures.extend([2, 3]);
        scope.buffers = 4;
        scope.buffer_bytes = 0x1000;
        scope.stock_buffers = 1;
        scope.stock_buffer_bytes = 0x80;
        assert_eq!(
            generic_summary(&scope),
            format!(
                "Generic store ELF 0xe799630 vtable ELF 0xa2b8ec8 stream ID 0x40458 order 8916 root {:#x}: textures native 3, left stock 1, outside rows 2; class-6 buffers native 4 (0x1000 bytes), left stock 1 (0x80 bytes)",
                title.cpu() + 0x10
            )
        );
        scope.failed = true; // never set by Generic paths; finish ignores it anyway
        assert_eq!(finish_scope(&scope), 1);
        // The owned kinds keep their refusals.
        let mut owned = title.scope();
        owned.pins = PinnedDictionary::from_rows(StoreKind::Drawable, owned.identity.object, 1, 2, 1, vec![], 0);
        owned.failed = true;
        assert_eq!(finish_scope(&owned), -1);
    }
}
