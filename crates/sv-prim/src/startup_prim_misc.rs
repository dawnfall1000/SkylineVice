//! Native owner of the engine buffer-view family: ELF 014C9990 (structured
//! child + embedded view), 02C1F370 (CPU-initialised buffer backing + view) and
//! its allocating wrapper 02C16D50.
//!
//! Where the cut is. All three primitives still carry engine meaning at their
//! entry: element count, stride, kind bits, CPU payload, usage flags. Their CPU
//! half (object shell, `+0x18` CPU backing, flag stores, the transient-registry
//! record from 01BCB3A0) is title data that engine code reads, so it stays
//! stock. The console half starts at the view constructor: a slot from the
//! legacy AGC descriptor pool `0E3BEC80` plus the buffer descriptor words
//! (base, stride, num_records, format) written into it. That half is replaced
//! here by a native record keyed by the auxiliary view object, with `aux+0x18`
//! left null (the shared destructor 02F2630 already tolerates a null slot).
//!
//! Reference semantics are ELF 014CA270 (typed/structured/raw view over a
//! backing, with the stock validation), 02C1F370 (flag-0 read view) and
//! 01375960 (flag-2 range view). The descriptor-word writes and pool pop are
//! the only parts not reproduced. Validation (format tables, element size,
//! alignment) is evaluated against the title's own tables through the guest
//! pure functions `MapRetailBufferViewFormat` (01342F90) and 01364420.
//!
//! Vulkan: large raw/structured/typed views are storage-buffer ranges, never
//! texel buffers (Vulkan spec, "Buffer Views"/"Storage Buffer": maxStorageBufferRange).
//! A VkBufferView is created lazily for a typed view only after
//! `vkGetPhysicalDeviceFormatProperties` reports UNIFORM_TEXEL_BUFFER and the
//! element count is within maxTexelBufferElements (spec "Format Features",
//! "Buffer Views").

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Context, Result, bail, ensure};
use ash::{Device, Instance, vk};

use crate::device_service::with_startup_device;
use sv_vkcore::vk_buffers::OwnedBuffer;

const PE_SHIFT: usize = 0x10000;

// ELF VAs of the title tables/functions used by the stock validation.
// ClearFormatNumericConversionTable, u64[0xB7]
// ClearAliasFormatTable, 10-byte rows
// bits per engine format, u32[fmt - 1]
// MapRetailBufferViewFormat(int, u32) -> u64
// (out*, fmt, swizzle) -> 0 on success

const CONVERSION_LEN: usize = 0xB7;
const ALIAS_ROWS: usize = 0x3D;
const BITS_LEN: usize = 0x7F;

/// Native statuses. A thunk maps 0 to the original stock instruction.
pub const STOCK: u32 = 0;
pub const NATIVE: u32 = 1;
pub const STOP: u32 = 2;

/// CPU fields of the engine buffer object (the `014C9990`/`02C1F370` object).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Object {
    /// `+0x08` element count.
    pub count: u32,
    /// `+0x0C & 0xFFF` stride in bytes.
    pub stride: u32,
    /// `+0x10` kind/flag word (bits 7..12 kind, bit 2 owns its CPU backing).
    pub kind_word: u32,
    /// `+0x18` CPU backing.
    pub backing: usize,
}

impl Object {
    fn logical_bytes(&self) -> Option<u64> {
        // Stock multiplies in 32 bits; do not silently use a wrapped size.
        self.count.checked_mul(self.stride).map(u64::from)
    }
}

/// How the engine describes the view; the descriptor words are not reproduced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    Structured,
    Raw,
    /// Engine format code (09E8DF00 row) and its AGC view-format id.
    Typed { code: u8, agc: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    pub layout: Layout,
    pub byte_offset: u64,
    pub byte_len: u64,
    pub stride: u32,
    /// Stock descriptor with a null base (allowed only by the soft arms).
    pub unbacked: bool,
}

/// The title tables and pure format functions used by the stock validation.
pub struct Tables<'a> {
    pub conversion: &'a [u64],
    pub alias: &'a [u8],
    pub bits: &'a [u32],
    pub map_format: &'a dyn Fn(i32, u32) -> u64,
    pub validate: &'a dyn Fn(u32, u32) -> u32,
}

impl Tables<'_> {
    /// `ClearAliasFormatTable[10 * (n & 63) + 3] << ClearAliasFormatTable[10 * (n & 63)]`
    /// for conversion index `id`; None when the table row is absent (> 0x3C).
    fn element(&self, id: u32) -> Result<Option<(u32, u32)>> {
        let Some(&entry) = self.conversion.get(id as usize) else {
            bail!("format id {id:#x} outside the conversion table");
        };
        let n = entry as u32;
        if n > 0x3C {
            return Ok(None);
        }
        let row = 10 * (n & 0x3F) as usize;
        let (shift, base) = (
            *self.alias.get(row).context("alias row")?,
            *self.alias.get(row + 3).context("alias row")?,
        );
        let bytes = u32::from(base).checked_shl(u32::from(shift)).context("alias shift")?;
        Ok(Some((bytes, bytes.min(4))))
    }
}

/// Port of the validation in ELF 014CA270 (`sub_14CA270(aux, obj, range)`).
/// `Ok(None)` is the stock failure (the caller's INT 41 path stays reachable).
pub fn plan_buffer_view(obj: &Object, range: [u32; 3], t: &Tables<'_>) -> Result<Option<Plan>> {
    let [first, count, fmt_override] = range;
    let kind_word = obj.kind_word;
    let v5 = kind_word & 0x1F80;
    // v10/v11: kind word and per-element stride.
    let (v10, v11) = if fmt_override != 0 {
        let idx = (kind_word >> 7) & 0x3F;
        let v11 = if idx <= 0x2D && (0x3080_0008_0000u64 >> idx) & 1 != 0 {
            fmt_override
        } else if (fmt_override as u8 as i8) <= 0 {
            0
        } else {
            let slot = usize::from(fmt_override as u8 - 1);
            t.bits.get(slot).context("bits table")? >> 3
        };
        (kind_word, v11)
    } else {
        (kind_word & 0xFFFF, obj.stride & 0xFFF)
    };
    let backing = obj.backing;
    let v13 = first << (2 * u32::from(v5 == 0x1380));
    let unbacked = backing == 0;

    // Lanes of the stock decision: (layout, v14 flags, v15 swizzle, v16 fmt id,
    // v17 num_records, v18 stride field, v19 min element, typed code).
    struct Lane {
        layout: Layout,
        v14: u64,
        v15: u32,
        v16: u32,
        v17: u32,
        v18: u32,
        v19: u32,
    }
    let lane = if v10 & 0x1F00 == 0x1600 {
        let mut v14 = u64::from(unbacked) << 33;
        if v11 == 0 {
            v14 += 3;
        }
        Lane { layout: Layout::Structured, v14, v15: 0x204, v16: 5, v17: count, v18: v11, v19: 1 }
    } else if v10 & 0x1F80 == 0x1380 {
        let v14 = if unbacked { 0x2_0000_0003 } else { 3 };
        let v17 = obj.count.wrapping_mul(obj.stride & 0xFFF);
        Lane { layout: Layout::Raw, v14, v15: 4, v16: 5, v17, v18: 1, v19: 1 }
    } else {
        let code = if fmt_override != 0 {
            fmt_override as u8
        } else {
            let idx = ((kind_word >> 7) & 0x3F) as u8;
            if idx == 45 { 0 } else { idx }
        };
        let mapped = (t.map_format)(i32::from(code), 2);
        let v16 = mapped as u32;
        let v15 = (mapped >> 32) as u32;
        if v16 > 0xB6 {
            return Ok(None);
        }
        let mut v18 = 0;
        let mut v19 = 0;
        if let Some((bytes, min)) = t.element(v16)? {
            v18 = bytes; // stock reuses the element byte count as the stride field
            v19 = min;
        }
        if v16 > 0x4D {
            return Ok(None);
        }
        Lane {
            layout: Layout::Typed { code, agc: v16 },
            v14: u64::from(unbacked) << 33,
            v15,
            v16,
            v17: count,
            v18,
            v19,
        }
    };

    // LABEL_12: element size and alignment checks against the title tables.
    let (v20, v21) = match t.element(lane.v16)? {
        None => (0, 0),
        Some((bytes, min)) => {
            if lane.v19 < min {
                return Ok(None);
            }
            (bytes, min)
        }
    };
    let low14 = lane.v14 as u32;
    if lane.v18 & v21.wrapping_sub(1) != 0
        || (lane.v18 != 0 && v20 > lane.v18)
        || ((low14 | lane.v18) == 0 && v20 != lane.v17)
    {
        return Ok(None);
    }
    let byte_offset = u64::from(v11.wrapping_mul(v13));
    let soft = lane.v14 & 0x2_0000_0000 != 0;
    if unbacked {
        if !soft {
            return Ok(None);
        }
    } else if (backing as u64).wrapping_add(byte_offset) & u64::from(lane.v19.wrapping_sub(1)) != 0 {
        return Ok(None);
    }
    if (t.validate)(lane.v16, lane.v15) != 0 {
        return Ok(None);
    }
    let stride = match lane.layout {
        Layout::Structured | Layout::Raw => {
            if matches!(lane.layout, Layout::Raw) { 1 } else { v11 }
        }
        Layout::Typed { .. } => v20,
    };
    let byte_len = match lane.layout {
        Layout::Raw => u64::from(lane.v17),
        _ => u64::from(lane.v17) * u64::from(stride.max(1)),
    };
    Ok(Some(Plan { layout: lane.layout, byte_offset, byte_len, stride, unbacked }))
}

/// Flag-0 read view of 02C1F370 (`PublishColdRetailImReadView`): the whole
/// logical backing, element stride `stride`. A zero-sized object has no view.
pub fn plan_read_view(obj: &Object) -> Option<Plan> {
    let bytes = obj.logical_bytes()?;
    if bytes == 0 || obj.backing == 0 {
        return None;
    }
    Some(Plan { layout: Layout::Structured, byte_offset: 0, byte_len: bytes, stride: obj.stride, unbacked: false })
}

/// Flag-2 range view of 01375960: `range = [first, count, _]` elements over
/// the backing; the AGC id follows the stride (2 -> 0xB, 4 -> 0x14, else 5).
pub fn plan_range_view(obj: &Object, range: [u32; 3]) -> Option<Plan> {
    let stride = obj.stride;
    if stride == 0 {
        return None;
    }
    let total = obj.count.checked_mul(stride)?;
    let offset = u64::from(range[0]) * u64::from(stride);
    let len = u64::from(range[1]) * u64::from(stride);
    if range[0] == u32::MAX || range[1] == u32::MAX || offset + len > u64::from(total) {
        return None;
    }
    Some(Plan { layout: Layout::Structured, byte_offset: offset, byte_len: len, stride, unbacked: obj.backing == 0 })
}

// ---------------------------------------------------------------------------
// Engine format -> Vulkan, from the title tables 09E8DF00 / 09E8DC40
// (target/census/row252-formats.tsv, rows "base+view").
// ---------------------------------------------------------------------------

/// Vulkan format for a typed buffer-view engine format code, or None when the
/// code is a selector/hole in the title tables (or has no Vulkan equivalent).
pub fn engine_format_to_vk(code: u8) -> Option<vk::Format> {
    use vk::Format as F;
    Some(match code {
        0x02 => F::R32G32B32A32_SFLOAT,
        0x03 => F::R32G32B32A32_UINT,
        0x04 => F::R32G32B32A32_SINT,
        0x06 => F::R32G32B32_SFLOAT,
        0x07 => F::R32G32B32_UINT,
        0x08 => F::R32G32B32_SINT,
        0x0A => F::R16G16B16A16_SFLOAT,
        0x0B => F::R16G16B16A16_UNORM,
        0x0C => F::R16G16B16A16_UINT,
        0x0D => F::R16G16B16A16_SNORM,
        0x0E => F::R16G16B16A16_SINT,
        0x10 => F::R32G32_SFLOAT,
        0x11 => F::R32G32_UINT,
        0x12 => F::R32G32_SINT,
        0x14 | 0x28 | 0x29 => F::R32_SFLOAT,
        0x15 | 0x18 => F::A2B10G10R10_UNORM_PACK32,
        0x16 => F::A2B10G10R10_SNORM_PACK32,
        0x19 => F::A2B10G10R10_UINT_PACK32,
        0x1A => F::B10G11R11_UFLOAT_PACK32,
        0x1C | 0x57 => F::R8G8B8A8_UNORM,
        0x1D | 0x5B => F::R8G8B8A8_SRGB,
        0x1E => F::R8G8B8A8_UINT,
        0x1F => F::R8G8B8A8_SNORM,
        0x20 => F::R8G8B8A8_SINT,
        0x22 => F::R16G16_SFLOAT,
        0x23 => F::R16G16_UNORM,
        0x24 => F::R16G16_UINT,
        0x25 => F::R16G16_SNORM,
        0x26 => F::R16G16_SINT,
        0x2A => F::R32_UINT,
        0x2B => F::R32_SINT,
        0x31 => F::R8G8_UNORM,
        0x32 => F::R8G8_UINT,
        0x33 => F::R8G8_SNORM,
        0x34 => F::R8G8_SINT,
        0x36 => F::R16_SFLOAT,
        0x37 | 0x38 | 0x76 => F::R16_UNORM,
        0x39 => F::R16_UINT,
        0x3A => F::R16_SNORM,
        0x3B => F::R16_SINT,
        0x3D | 0x41 => F::R8_UNORM,
        0x3E => F::R8_UINT,
        0x3F => F::R8_SNORM,
        0x40 => F::R8_SINT,
        0x43 => F::E5B9G9R9_UFLOAT_PACK32,
        0x55 => F::R5G6B5_UNORM_PACK16,
        0x56 => F::A1R5G5B5_UNORM_PACK16,
        0x73 => F::B4G4R4A4_UNORM_PACK16,
        0x7F => F::R4G4_UNORM_PACK8,
        _ => return None,
    })
}

// ---------------------------------------------------------------------------
// Registry and Vulkan resources
// ---------------------------------------------------------------------------

pub struct Gpu<'a> {
    pub instance: &'a Instance,
    pub physical: vk::PhysicalDevice,
    pub device: &'a Device,
}

struct PatchWords {
    frame: sv_frame::FrameGeneration,
    bytes: Arc<[u8]>,
}

#[test]
fn patch_words_require_the_exact_recording_and_count() {
    use sv_frame::FrameGeneration;
    let frame = FrameGeneration::synthetic(1, 23);
    let list = PatchWords { frame, bytes: Arc::from([1u8; 12]) };
    assert!(Arc::ptr_eq(&list.for_draw(frame, 3).unwrap(), &list.bytes));
    assert!(list.for_draw(frame, 2).is_err());
    assert!(list.for_draw(FrameGeneration::synthetic(2, 23), 3).is_err());
    assert!(list.for_draw(FrameGeneration::synthetic(1, 24), 3).is_err());
}

impl PatchWords {
    fn for_draw(&self, frame: sv_frame::FrameGeneration, count: u32) -> Result<Arc<[u8]>> {
        ensure!(self.frame == frame && self.bytes.len() as u64 == u64::from(count) * 4,
            "water patch list recorded {:?} bytes={} requested {frame:?} count={count}", self.frame, self.bytes.len());
        Ok(self.bytes.clone())
    }
}

// Commit only after cmd_copy_buffer succeeds. Any subsequent region
// copy to this allocation invalidates the previous work-list snapshot.
pub(crate) fn note_recorded_copy(
    image: usize, object: usize, buffer: vk::Buffer, frame: Option<sv_frame::FrameGeneration>,
    words: Option<Arc<[u8]>>,
) -> Result<()> {
    let mut state = OWNER.lock().ok().context("misc buffer view owner lock poisoned")?;
    if let Some(root) = state.as_mut().filter(|o| o.image == image)
        .and_then(|o| o.roots.get_mut(&object)).filter(|r| r.buffer.handle() == buffer)
    {
        root.patch_words = frame.zip(words).map(|(frame, bytes)| PatchWords { frame, bytes });
    }
    Ok(())
}

pub fn patch_work_words(
    image: usize, view: usize, frame: sv_frame::FrameGeneration, count: u32,
) -> Result<Arc<[u8]>> {
    let state = OWNER.lock().ok().context("misc buffer view owner lock poisoned")?;
    let owner = state.as_ref().filter(|o| o.image == image).context("water patch list owner")?;
    let alias = owner.views.get(&view).context("water patch work alias")?;
    ensure!(alias.plan.byte_offset == 0 && u64::from(count)*4 <= alias.plan.byte_len,
        "work list exceeds current patch alias");
    let root = owner.roots.get(&alias.obj).context("water patch work root")?;
    root.patch_words.as_ref().with_context(|| format!("no 01345209 work copy for root {:#x} generation {}", alias.obj, root.generation))?
        .for_draw(frame, count)
}

mod vertex_tag;

struct VertexProof {
    generation: u64,
    revision: u64,
    bytes: u64,
}

struct Root {
    vertex_proof: Option<VertexProof>,
    mode7: Option<mode7::Lane>,
    patch_words: Option<PatchWords>,
    generation: u64,
    buffer: Arc<OwnedBuffer>,
    size: u64,
    /// Prefix actually written before publication, not allocation capacity.
    initialized_bytes: u64,
    content_revision: u64,
    aliases: usize,
    // s686: a mapped count/stride root belongs to the engine shell, not its first alias.
    count_store: Option<CountStore>,
    // BE44DB8 owns an independently updated CPU prefix in each stock lane.
    rotating_prefix: Option<(usize, usize)>, // (initialized bytes, persistent host mapping)
}

struct View {
    generation: u64,
    obj: usize,
    plan: Plan,
    format: Option<vk::Format>,
    buffer_view: Option<vk::BufferView>,
    leases: u32,
}

/// A bound alias as the future recorder sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Descriptor {
    pub buffer: Option<vk::Buffer>,
    pub offset: u64,
    pub range: u64,
    /// Engine element pitch from this exact structured alias, independent of its byte range.
    pub element_stride: Option<u32>,
    pub format: Option<vk::Format>,
    pub layout: Layout,
    pub generation: u64,
}

/// Snapshot of the native allocation and the engine's initialized alias range.
/// The consumer determines shader interpretation and orders GPU accesses.
#[derive(Clone)]
pub struct InitializedView {
    pub buffer: Arc<OwnedBuffer>,
    pub plan: Plan,
    pub root_generation: u64,
    pub alias_generation: u64,
    pub content_revision: u64,
}

fn check_initialized_view(plan: Plan, size: u64, initialized_bytes: u64) -> Result<()> {
    ensure!(!plan.unbacked && plan.byte_len != 0, "initialized view: unbacked or empty alias");
    let end = plan.byte_offset.checked_add(plan.byte_len).context("initialized view: alias range overflow")?;
    ensure!(end <= size, "initialized view: alias exceeds native root");
    ensure!(end <= initialized_bytes, "initialized view: alias exceeds initialized prefix");
    Ok(())
}

/// Exact storage allocation lease. Logical alias removal never requires a later
/// address-keyed `release`: dropping this value releases the captured allocation.
#[derive(Clone)]
pub struct OwnedStructuredRead {
    buffer: Arc<OwnedBuffer>,
    root_generation: u64,
    alias_generation: u64,
    content_revision: u64,
    bytes: u64,
    sinks: StructuredReadSinks,
}

impl OwnedStructuredRead {
    pub fn buffer(&self) -> &Arc<OwnedBuffer> { &self.buffer }
    pub fn root_generation(&self) -> u64 { self.root_generation }
    pub fn alias_generation(&self) -> u64 { self.alias_generation }
    pub fn content_revision(&self) -> u64 { self.content_revision }
    pub fn offset(&self) -> u64 { 0 }
    pub fn bytes(&self) -> u64 { self.bytes }
    pub fn stride(&self) -> u32 { 80 }
    pub fn sinks(&self) -> StructuredReadSinks { self.sinks }
}

/// The producer supplies the real native secondary-recording selection; this
/// enum neither reads nor manufactures the title's console TLS context.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StructuredReadSinks { Primary, PrimaryAndSecondary }

pub struct ViewOwner {
    image: usize,
    roots: BTreeMap<usize, Root>,
    views: BTreeMap<usize, View>,
}

static OWNER: Mutex<Option<ViewOwner>> = Mutex::new(None);
// The owner can be dropped when its last alias leaves while Arc snapshots live.
// Publication identities therefore must not reset with the owner.
static READ_GENERATION: AtomicU64 = AtomicU64::new(1);

/// Extra owners of auxiliary views retire with the shared destructor cut (`002F272C`).
static AUX_RETIRE_HOOK: std::sync::OnceLock<fn(usize, usize)> = std::sync::OnceLock::new();

pub fn register_aux_retire_hook(hook: fn(usize, usize)) {
    let _ = AUX_RETIRE_HOOK.set(hook);
}

fn is_exhaustion(error: &anyhow::Error) -> bool {
    matches!(
        error.root_cause().downcast_ref::<vk::Result>().copied(),
        Some(
            vk::Result::ERROR_OUT_OF_HOST_MEMORY
                | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                | vk::Result::ERROR_TOO_MANY_OBJECTS
        )
    ) || format!("{error:#}").contains("ERROR_OUT_OF")
}

fn alias_root_usage() -> vk::BufferUsageFlags {
    // A later rawview can select typed reads or writes after allocation
    // (water patch USER4+10h/+B0h). Check format support at view creation.
    // Copy-on-write replacements must keep the original usage contract.
    vk::BufferUsageFlags::STORAGE_BUFFER
        | vk::BufferUsageFlags::TRANSFER_SRC
        | vk::BufferUsageFlags::TRANSFER_DST
        | vk::BufferUsageFlags::VERTEX_BUFFER
        | vk::BufferUsageFlags::INDEX_BUFFER
        | vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER
        | vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER
}

impl ViewOwner {
    /// Only the pool opts in, immediately after uploading these bytes. A new
    /// alias of an existing root has its own generation and uploads nothing.
    pub(crate) fn note_vertex_upload(&mut self, object: usize, placement: Option<u64>, data: &[u8]) {
        let Some(root) = self.roots.get_mut(&object) else { return };
        if placement.is_some_and(|generation| generation != root.generation) {
            return;
        }
        root.vertex_proof = (root.size == data.len() as u64
            && root.initialized_bytes == root.size
            && root.count_store.is_none() && root.rotating_prefix.is_none()
            && vertex_tag::excludes_rotation(data))
            .then_some(VertexProof {
                generation: root.generation,
                revision: root.content_revision,
                bytes: root.size,
            });
    }

    pub(crate) fn vertex_excludes_rotation(
        &self, object: usize, backing: &crate::startup_prim_rawview::RootBacking, bytes: u64,
    ) -> bool {
        let Some(root) = self.roots.get(&object) else { return false };
        let Some(proof) = &root.vertex_proof else { return false };
        // owned_backing uses the address of the live allocation as its generation.
        let allocation = Arc::as_ptr(&root.buffer);
        proof.generation == root.generation && proof.revision == root.content_revision
            && proof.bytes == bytes && root.size == bytes && root.initialized_bytes == bytes
            && backing.size == bytes && backing.base == 0 && backing.buffer == root.buffer.handle()
            && backing.generation == allocation.addr() as u64
            && std::ptr::addr_eq(allocation, Arc::as_ptr(&backing.lease))
    }

    pub(crate) fn invalidate_vertex_upload(&mut self, object: Option<usize>, buffer: vk::Buffer) {
        // The CPU copy entry carries only a backing. The ordinary copy path has
        // the destination object and can look up the allocation directly.
        let root = match object {
            Some(object) => self.roots.get_mut(&object).filter(|r| r.buffer.handle() == buffer),
            None => self.roots.values_mut().find(|r| r.buffer.handle() == buffer),
        };
        if let Some(root) = root {
            root.vertex_proof = None;
            root.content_revision = READ_GENERATION.fetch_add(1, Ordering::Relaxed);
        }
    }

    pub fn new(image: usize) -> Self {
        Self { image, roots: BTreeMap::new(), views: BTreeMap::new() }
    }

    pub fn live_views(&self) -> usize {
        self.views.len()
    }

    /// Create the native alias of `aux` over the object's CPU backing. The
    /// root buffer is created with the first alias and shared with later ones.
    ///
    /// # Safety
    /// `backing` is the initialized prefix of the object's CPU backing and
    /// stays valid until the call returns; no device work reads the new root.
    /// A caller must arrange the first write to any uninitialized suffix.
    pub unsafe fn bind(
        &mut self,
        gpu: &Gpu<'_>,
        aux: usize,
        obj_addr: usize,
        obj: &Object,
        plan: Plan,
        backing: &[u8],
    ) -> Result<Descriptor> {
        if let Some(old) = self.views.get(&aux) {
            // An address hosts one live engine view: a bind on a bound address means the title
            // re-created the view there (its previous object was released on a path that does not
            // reach the 002F272C retire cut). The old alias is retired as that cut would do.
            let (old_gen, old_obj, old_layout, old_leases) = (old.generation, old.obj, old.plan.layout, old.leases);
            ensure!(
                old_leases == 0,
                "auxiliary view {aux:#x} re-created while a recorder holds its alias (gen {old_gen} obj {old_obj:#x})"
            );
            sv_core::startup_guard_log::observe_once("misc alias re-created", aux as u64, || {
                format!(
                    "auxiliary view {aux:#x} re-created without a retire (old gen {old_gen} obj {old_obj:#x} {old_layout:?}; \
                     new obj {obj_addr:#x} {:?} count {} stride {} kind {:#x}): old alias retired",
                    plan.layout, obj.count, obj.stride, obj.kind_word
                )
            });
            unsafe { self.retire(Some(gpu), aux) }?;
            // A surviving root (count/stride shell or other aliases) holds the old object's bytes.
            if !plan.unbacked && !backing.is_empty() {
                if let Some(root) = self.roots.get_mut(&obj_addr) {
                    if let Some(buffer) = Arc::get_mut(&mut root.buffer) {
                        unsafe { buffer.write_prefix(backing) }?;
                        root.initialized_bytes = backing.len() as u64;
                        root.content_revision = READ_GENERATION.fetch_add(1, Ordering::Relaxed);
                    } else if root.count_store.is_none() && root.rotating_prefix.is_none() {
                        // Mapped roots keep their persistent mapping and the prior no-rewrite
                        // policy; they are never admitted by acquire_structured_read.
                        // Existing recordings keep the old allocation; publish a fresh
                        // allocation rather than overwriting leased bytes or stopping stock.
                        let usage = alias_root_usage();
                        for view in self.views.values().filter(|v| v.obj == obj_addr) {
                            ensure!(view.buffer_view.is_none() && view.leases == 0,
                                "retained root has a live texel view or legacy counter-only alias lease");
                        }
                        if let Layout::Typed { code, .. } = plan.layout {
                            engine_format_to_vk(code).context("unverified replacement buffer format")?;
                        }
                        let memory = unsafe { gpu.instance.get_physical_device_memory_properties(gpu.physical) };
                        let mut buffer = unsafe { OwnedBuffer::allocate(gpu.device, &memory, root.size.max(4), usage,
                            vk::MemoryPropertyFlags::HOST_VISIBLE) }?;
                        unsafe { buffer.write_prefix(backing) }?;
                        root.buffer = Arc::new(buffer);
                        root.generation = READ_GENERATION.fetch_add(1, Ordering::Relaxed);
                        root.initialized_bytes = backing.len() as u64;
                        root.content_revision = READ_GENERATION.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
        }
        let format = match plan.layout {
            Layout::Typed { code, .. } => {
                Some(engine_format_to_vk(code).with_context(|| format!("unverified buffer-view format {code:#x}"))?)
            }
            _ => None,
        };
        let logical = obj.logical_bytes().context("object size overflows the stock width")?;
        ensure!(
            plan.unbacked || plan.byte_offset.checked_add(plan.byte_len).is_some_and(|end| end <= logical),
            "view range exceeds the object"
        );
        let generation = READ_GENERATION.fetch_add(1, Ordering::Relaxed);
        if !plan.unbacked {
            ensure!(backing.len() as u64 <= logical, "initialized prefix exceeds the object");
            if !self.roots.contains_key(&obj_addr) {
                let memory = unsafe { gpu.instance.get_physical_device_memory_properties(gpu.physical) };
                let limits = unsafe { gpu.instance.get_physical_device_properties(gpu.physical) }.limits;
                ensure!(
                    logical <= u64::from(limits.max_storage_buffer_range),
                    "object exceeds maxStorageBufferRange"
                );
                let usage = alias_root_usage();
                let mut buffer = unsafe {
                    OwnedBuffer::allocate(
                        gpu.device,
                        &memory,
                        logical.max(4),
                        usage,
                        vk::MemoryPropertyFlags::HOST_VISIBLE,
                    )
                }?;
                if !backing.is_empty() {
                    unsafe { buffer.write_prefix(backing) }?;
                }
                self.roots.insert(
                    obj_addr,
                    Root { vertex_proof: None, mode7: None, patch_words: None, generation, buffer: Arc::new(buffer), size: logical, initialized_bytes: backing.len() as u64, content_revision: generation, aliases: 0, count_store: None, rotating_prefix: None },
                );
            }
            self.roots.get_mut(&obj_addr).context("root")?.aliases += 1;
        }
        self.views.insert(aux, View { generation, obj: obj_addr, plan, format, buffer_view: None, leases: 0 });
        Ok(self.descriptor(aux)?)
    }

    fn acquire_structured_read(&self, aux: usize, expected_root: usize, initialized_bytes: u64, sinks: StructuredReadSinks) -> Result<OwnedStructuredRead> {
        let view = self.views.get(&aux).context("structured read: no native alias")?;
        ensure!(view.obj == expected_root, "structured read: auxiliary/root mismatch");
        let root = self.roots.get(&expected_root).context("structured read: no native root")?;
        ensure!(view.plan.layout == Layout::Structured && view.plan.stride == 80
            && !view.plan.unbacked && view.plan.byte_offset == 0
            && initialized_bytes > 0 && initialized_bytes % 80 == 0
            && view.plan.byte_len == initialized_bytes && root.size == initialized_bytes
            && root.initialized_bytes == initialized_bytes,
            "structured read: layout/stride/initialized range mismatch");
        ensure!(root.count_store.is_none() && root.rotating_prefix.is_none(),
            "structured read: mutable root requires its own access contract");
        Ok(OwnedStructuredRead { buffer: root.buffer.clone(), root_generation: root.generation,
            alias_generation: view.generation, content_revision: root.content_revision, bytes: initialized_bytes, sinks })
    }

    /// Initialize padding before partial stock field stores. Do not mark the
    /// GPU range ready until the stock write closes and refreshes the root.
    ///
    /// # Safety
    /// The caller owns a newly constructed lane with live, owned CPU backing.
    pub unsafe fn initialize_lane_padding(&self, child: usize, bytes: u64) {
        let Some(root) = self.roots.get(&child) else { return };
        if root.initialized_bytes != 0 || root.size != bytes
            || root.count_store.is_some() || root.rotating_prefix.is_some() {
            return;
        }
        let backing = unsafe { ((child + 0x18) as *const *mut u8).read_unaligned() };
        let owned = unsafe { ((child + 0x10) as *const u8).read() } & 4 != 0;
        if owned && !backing.is_null() {
            unsafe { backing.write_bytes(0, bytes as usize) };
        }
    }

    /// Lease the current allocation behind the selected alias. Alias identity
    /// survives copy-on-write refresh, but not teardown and address reuse.
    pub fn structured_lane(
        &self, child: usize, aux: usize, generation: u64, stride: u32, bytes: u64,
    ) -> Result<Arc<OwnedBuffer>> {
        let view = self.views.get(&aux).context("rotating lane alias retired")?;
        ensure!(view.obj == child && view.generation == generation, "rotating lane alias replaced");
        let root = self.roots.get(&child).context("rotating lane retired")?;
        ensure!(view.plan.layout == Layout::Structured && !view.plan.unbacked
            && view.plan.stride == stride && view.plan.byte_offset == 0 && view.plan.byte_len == bytes
            && root.size == bytes && root.initialized_bytes == bytes
            && root.count_store.is_none() && root.rotating_prefix.is_none(),
            "rotating lane layout or initialized range mismatch: \
             actual layout={:?} stride={} offset={:#x} len={:#x} root_size={:#x} \
             initialized_bytes={:#x} unbacked={} count_store={} rotating_prefix={}; \
             expected layout=Structured stride={stride} offset=0x0 len={bytes:#x} \
             root_size={bytes:#x} initialized_bytes={bytes:#x} unbacked=false \
             count_store=false rotating_prefix=false mode7={:?}",
            view.plan.layout, view.plan.stride, view.plan.byte_offset, view.plan.byte_len,
            root.size, root.initialized_bytes, view.plan.unbacked,
            root.count_store.is_some(), root.rotating_prefix.is_some(),
            root.mode7.as_ref().map(mode7::Lane::summary));
        Ok(root.buffer.clone())
    }

    /// Capture the alias and root together under the owner lock. Mesh resources
    /// from 028C7910 and 028C7920 may carry raw, typed or structured subranges.
    pub fn lease_initialized_view(&self, object: usize, aux: usize) -> Result<InitializedView> {
        let view = self.views.get(&aux).context("initialized view: no native alias")?;
        ensure!(view.obj == object, "initialized view: auxiliary/root mismatch");
        let root = self.roots.get(&object).context("initialized view: no native root")?;
        ensure!(
            root.rotating_prefix.is_none() && root.count_store.is_none(),
            "initialized view: externally mapped root requires its own access contract"
        );
        check_initialized_view(view.plan, root.size, root.initialized_bytes)?;
        Ok(InitializedView {
            buffer: Arc::clone(&root.buffer),
            plan: view.plan,
            root_generation: root.generation,
            alias_generation: view.generation,
            content_revision: root.content_revision,
        })
    }

    /// Resolve a typed descriptor that the engine handed out as an auxiliary
    /// alone. Recover the root from the same locked alias generation.
    pub fn initialized_texel_alias(&self, aux: usize) -> Result<InitializedView> {
        let view = self.views.get(&aux).context("texel alias is no longer live")?;
        ensure!(matches!(view.plan.layout, Layout::Typed { .. }) && view.format.is_some(),
            "texel alias lacks a typed format");
        self.lease_initialized_view(view.obj, aux)
    }

    /// Pin only the host-initialized span, excluding mutable mapped lanes.
    pub fn initialized_root(&self, object: usize, bytes: u64) -> Result<Option<InitializedView>> {
        let Some(root) = self.roots.get(&object) else { return Ok(None) };
        ensure!(root.rotating_prefix.is_none() && root.count_store.is_none(),
            "external mapping on initialized root");
        let plan = Plan { byte_offset: 0, byte_len: bytes, stride: 1, layout: Layout::Raw, unbacked: false };
        check_initialized_view(plan, root.size, root.initialized_bytes)?;
        Ok(Some(InitializedView { buffer: root.buffer.clone(), plan, root_generation: root.generation,
            alias_generation: root.generation, content_revision: root.content_revision }))
    }

    /// Whole native root of an engine object (not a possibly clipped alias):
    /// the buffer Arc (allocation identity and lease) and the logical size.
    pub fn root_buffer(&self, object: usize) -> Option<(Arc<OwnedBuffer>, u64)> {
        self.roots.get(&object).map(|root| (root.buffer.clone(), root.size))
    }

    pub fn descriptor(&self, aux: usize) -> Result<Descriptor> {
        let view = self.views.get(&aux).context("no native alias for this auxiliary view")?;
        let buffer = self.roots.get(&view.obj).map(|root| root.buffer.handle());
        Ok(Descriptor {
            buffer,
            offset: view.plan.byte_offset,
            range: view.plan.byte_len,
            element_stride: (view.plan.layout == Layout::Structured && view.plan.stride != 0)
                .then_some(view.plan.stride),
            format: view.format,
            layout: view.plan.layout,
            generation: view.generation,
        })
    }

    /// Re-copy the guest CPU backing into the native root before a GPU read.
    /// The engine has no dirty tracking for these objects; the recorder that
    /// consumes the alias calls this at its acquire point.
    ///
    /// # Safety
    /// No in-flight device read of the root; `backing` is the live CPU backing.
    pub unsafe fn refresh(&mut self, obj_addr: usize, backing: &[u8]) -> Result<()> {
        let root = self.roots.get_mut(&obj_addr).context("no native root for this object")?;
        ensure!(backing.len() as u64 == root.size, "backing length changed");
        unsafe { Arc::get_mut(&mut root.buffer).context("buffer retained by an active copy")?.write_prefix(backing) }?;
        root.initialized_bytes = backing.len() as u64;
        root.patch_words = None;
        root.content_revision = READ_GENERATION.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    /// Lazily create the texel view of a typed alias (VkBufferView, UNIFORM
    /// role). Refuses when the format lacks the feature or the element count
    /// exceeds `maxTexelBufferElements`; the storage range stays the fallback.
    ///
    /// # Safety
    /// `gpu` is the device that created the root.
    pub unsafe fn typed_buffer_view(&mut self, gpu: &Gpu<'_>, aux: usize) -> Result<Option<vk::BufferView>> {
        let view = self.views.get_mut(&aux).context("no native alias")?;
        let Layout::Typed { .. } = view.plan.layout else {
            return Ok(None);
        };
        if let Some(existing) = view.buffer_view {
            return Ok(Some(existing));
        }
        let (Some(format), Some(root)) = (view.format, self.roots.get(&view.obj)) else {
            return Ok(None);
        };
        let features =
            unsafe { gpu.instance.get_physical_device_format_properties(gpu.physical, format) }.buffer_features;
        let limits = unsafe { gpu.instance.get_physical_device_properties(gpu.physical) }.limits;
        let elements = view.plan.byte_len / u64::from(view.plan.stride.max(1));
        if !features.contains(vk::FormatFeatureFlags::UNIFORM_TEXEL_BUFFER)
            || elements > u64::from(limits.max_texel_buffer_elements)
        {
            return Ok(None);
        }
        // Uniform-texel descriptor only: restrict the view's usage (maintenance5, VUID-VkBufferViewCreateInfo-format-08779).
        let created = unsafe {
            sv_vkcore::vk_device::create_texel_buffer_view(
                &gpu.device,
                root.buffer.handle(),
                Some(root.buffer.usage()),
                format,
                view.plan.byte_offset,
                view.plan.byte_len,
                vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER,
            )
        }
        .context("create buffer view")?;
        view.buffer_view = Some(created);
        Ok(Some(created))
    }

    /// A recorder holds the alias until its submission completes.
    pub fn retain(&mut self, aux: usize) -> Result<Descriptor> {
        let view = self.views.get_mut(&aux).context("no native alias")?;
        view.leases += 1;
        self.descriptor(aux)
    }

    pub fn release(&mut self, aux: usize) -> Result<()> {
        let view = self.views.get_mut(&aux).context("no native alias")?;
        ensure!(view.leases > 0, "alias lease underflow");
        view.leases -= 1;
        Ok(())
    }

    /// Retire the alias, then its root when it was the last alias. Order and
    /// quiescence match the stock destructor 02F2630: alias before root, and
    /// never while a recorder holds a lease. Unknown `aux` is not ours (0).
    ///
    /// # Safety
    /// `gpu` is the device that created the resources; the GPU last-use of a
    /// leased alias is the lease release, so leased aliases are refused.
    pub unsafe fn retire(&mut self, gpu: Option<&Gpu<'_>>, aux: usize) -> Result<bool> {
        let Some(view) = self.views.get(&aux) else {
            return Ok(false);
        };
        ensure!(view.leases == 0, "auxiliary view retired while a recorder holds it");
        let obj = view.obj;
        if let (Some(handle), Some(gpu)) = (view.buffer_view, gpu) {
            unsafe { gpu.device.destroy_buffer_view(handle, None) };
        } else {
            ensure!(view.buffer_view.is_none(), "texel view needs the device to retire");
        }
        self.views.remove(&aux);
        if let Some(root) = self.roots.get_mut(&obj) {
            root.aliases -= 1;
            if root.aliases == 0 && root.count_store.is_none() {
                self.roots.remove(&obj);
            }
        }
        Ok(true)
    }
}

// ---------------------------------------------------------------------------
// Guest bridge
// ---------------------------------------------------------------------------

fn bridge(operation: &str, run: impl FnOnce() -> Result<u32>) -> u32 {
    match run() {
        Ok(status) => status,
        Err(err) => {
            eprintln!("[arena] misc buffer view {operation}: {err:#}");
            STOP
        }
    }
}

type MapFn = unsafe extern "sysv64" fn(i32, u32) -> u64;
type ValidateFn = unsafe extern "sysv64" fn(*mut u32, u32, u32) -> u64;

/// # Safety
/// `image` is the checked retail image: the table RVAs are readable and the
/// two functions are the verified pure leaf routines.
pub unsafe fn with_guest_tables<T>(image: *const u8, run: impl FnOnce(&Tables<'_>) -> Result<T>) -> Result<T> {
    // SAFETY: caller contract.
    let (conversion, alias, bits, map, validate) = unsafe {
        (
            std::slice::from_raw_parts(image.add(sv_core::sym!("ClearFormatNumericConversionTable") + PE_SHIFT).cast::<u64>(), CONVERSION_LEN),
            std::slice::from_raw_parts(image.add(sv_core::sym!("ClearAliasFormatTable") + PE_SHIFT), ALIAS_ROWS * 10),
            std::slice::from_raw_parts(image.add(sv_core::sym!("RetailEngineSelectorStrideBits") + PE_SHIFT).cast::<u32>(), BITS_LEN),
            std::mem::transmute::<*const u8, MapFn>(image.add(sv_core::sym!("MapRetailBufferViewFormat") + PE_SHIFT)),
            std::mem::transmute::<*const u8, ValidateFn>(image.add(sv_core::sym!("PrimMiscBodiesSite33") + PE_SHIFT)),
        )
    };
    let map_format = move |code: i32, a2: u32| unsafe { map(code, a2) };
    let validate = move |fmt: u32, swizzle: u32| {
        let mut out = [0u32; 2];
        unsafe { validate(out.as_mut_ptr(), fmt, swizzle) as u32 }
    };
    run(&Tables { conversion, alias, bits, map_format: &map_format, validate: &validate })
}

/// # Safety
/// `obj` is the live engine buffer object (0x40+ bytes) and `aux` its freshly
/// initialised auxiliary view object (`+8 == obj`, `+0x10 == 0x14`, `+0x18 == 0`).
unsafe fn read_object(obj: *const u8, aux: *const u8) -> Result<Object> {
    ensure!(!obj.is_null() && obj.addr() & 7 == 0, "missing/misaligned buffer object");
    ensure!(!aux.is_null() && aux.addr() & 7 == 0, "missing/misaligned auxiliary view");
    // SAFETY: caller contract.
    unsafe {
        ensure!(aux.add(8).cast::<usize>().read() == obj.addr(), "auxiliary view does not point at its object");
        ensure!(aux.add(0x10).read() == 0x14, "auxiliary view tag changed");
        ensure!(aux.add(0x18).cast::<usize>().read() == 0, "auxiliary view slot already published");
        Ok(Object {
            count: obj.add(8).cast::<u32>().read(),
            stride: u32::from(obj.add(0xC).cast::<u16>().read() & 0xFFF),
            kind_word: obj.add(0x10).cast::<u32>().read(),
            backing: obj.add(0x18).cast::<usize>().read(),
        })
    }
}

fn backing_slice<'a>(obj: &Object, initialized: Option<u64>) -> Result<&'a [u8]> {
    let logical = obj.logical_bytes().context("object size overflows the stock width")?;
    let bytes = initialized.map_or(logical, |prefix| prefix.min(logical));
    if obj.backing == 0 || bytes == 0 {
        return Ok(&[]);
    }
    // SAFETY: the caller proved this prefix initialized and the engine owns
    // (or retains) the backing for its logical size.
    Ok(unsafe { std::slice::from_raw_parts(obj.backing as *const u8, bytes as usize) })
}

fn finish_bind(
    image: *const u8,
    aux: *const u8,
    obj_ptr: *const u8,
    obj: Object,
    plan: Option<Plan>,
    initialized: Option<u64>,
) -> Result<u32> {
    finish_bind_with_policy(image, aux, obj_ptr, obj, plan, initialized, false)
}

fn finish_bind_with_policy(
    image: *const u8,
    aux: *const u8,
    obj_ptr: *const u8,
    obj: Object,
    plan: Option<Plan>,
    initialized: Option<u64>,
    rotating: bool,
) -> Result<u32> {
    let Some(plan) = plan else {
        return Ok(STOCK);
    };
    with_startup_device(|instance, physical, device| {
        let gpu = Gpu { instance, physical, device };
        let mut state = OWNER.lock().ok().context("misc buffer view owner lock poisoned")?;
        let owner = state.get_or_insert_with(|| ViewOwner::new(image.addr()));
        ensure!(owner.image == image.addr(), "title image changed");
        let mapping = owner.roots.get(&obj_ptr.addr()).and_then(|r| r.count_store);
        let backing = if let Some(mapping) = mapping {
            ensure!(obj.backing == mapping.host, "native count/stride host address changed");
            &[][..] // GPU and CPU already share this mapped allocation.
        } else { backing_slice(&obj, initialized)? };
        // SAFETY: the thunk runs on the title thread at the exact constructor cut.
        match unsafe { owner.bind(&gpu, aux.addr(), obj_ptr.addr(), &obj, plan, backing) } {
            Ok(_) => {
                if rotating {
                    owner.roots.get_mut(&obj_ptr.addr()).expect("backed ring view").rotating_prefix = Some((0, 0));
                }
                Ok(NATIVE)
            }
            Err(error) if is_exhaustion(&error) => {
                eprintln!("[arena] misc buffer view allocation refused: {error:#}");
                Ok(STOCK)
            }
            Err(error) => Err(error),
        }
    })
}

// s686 — owned, seeded allocation lane in 02C1F370. The ordinary constructor
// set the shell and registry fields before this cut; the stock view and caller
// still publish the original CPU records. No separate copy backs those views.
#[derive(Clone, Copy)]
struct CountStore {
    host: usize,
    index: bool,
}

const S686_SHIFT: usize = 0x10000;


// w2-20: wrappers with a program-specific span (not a caller-independent
// constant). Only their checked rope call chains join our exact-seed lane.



// w2-20: one allocation owner at 02C1F56E, no detours at these calls.
/// r78 sf-hal: the generated quad stream of the Scaleform mesh cache (02C16C50 ->
/// IndexBuffer_Create(144, 12, 0, span, 1, 0) -> 02C1F370) through the real count/stride
/// bridge on a real Vulkan device. Run with `--features fixture-support`; the Khronos
/// validation layer is enabled when installed and every message fails the test.
#[cfg(all(test, feature = "fixture-support"))]
mod r78_generated_quad_vulkan {
    use super::*;
    use ash::vk;
    use crate::test_device::Dev;
    use std::sync::atomic::Ordering;

    use crate::test_device::{MESSAGES, dev};

    /// The exact 1728-byte stack span of 02C16C50: 24 records of six 12-byte vertices
    /// {f32 x, f32 y, u8x4 instance} = quad (0,1),(0,0),(1,0),(0,1),(1,0),(1,1).
    fn generated_quads() -> Vec<u8> {
        let corners = [(0f32, 1f32), (0., 0.), (1., 0.), (0., 1.), (1., 0.), (1., 1.)];
        let mut out = Vec::with_capacity(1728);
        for instance in 0u32..24 {
            for (x, y) in corners {
                out.extend_from_slice(&x.to_le_bytes());
                out.extend_from_slice(&y.to_le_bytes());
                out.extend_from_slice(&(instance * 0x0101_0101).to_le_bytes());
            }
        }
        out
    }

    unsafe fn read_back(d: &Dev, buffer: vk::Buffer, len: u64) -> Vec<u8> {
        unsafe {
            let dev = &d.device;
            let staging = dev
                .create_buffer(&vk::BufferCreateInfo::default().size(len).usage(vk::BufferUsageFlags::TRANSFER_DST), None)
                .unwrap();
            let req = dev.get_buffer_memory_requirements(staging);
            let props = d.instance.get_physical_device_memory_properties(d.physical);
            let want = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
            let index = (0..props.memory_type_count)
                .find(|&i| req.memory_type_bits & (1 << i) != 0 && props.memory_types[i as usize].property_flags.contains(want))
                .unwrap();
            let memory = dev
                .allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(index), None)
                .unwrap();
            dev.bind_buffer_memory(staging, memory, 0).unwrap();
            let queue = dev.get_device_queue(0, 0);
            let pool = dev.create_command_pool(&vk::CommandPoolCreateInfo::default().queue_family_index(0), None).unwrap();
            let cmd = dev
                .allocate_command_buffers(
                    &vk::CommandBufferAllocateInfo::default().command_pool(pool).level(vk::CommandBufferLevel::PRIMARY).command_buffer_count(1),
                )
                .unwrap()[0];
            dev.begin_command_buffer(cmd, &vk::CommandBufferBeginInfo::default()).unwrap();
            // Host writes to the coherent source happen-before the submission (spec:
            // "Host Write Ordering Guarantees"); the copy's result is made host-visible
            // by the transfer -> host barrier before the fence wait.
            dev.cmd_copy_buffer(cmd, buffer, staging, &[vk::BufferCopy::default().size(len)]);
            let barrier = vk::MemoryBarrier::default()
                .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                .dst_access_mask(vk::AccessFlags::HOST_READ);
            dev.cmd_pipeline_barrier(
                cmd,
                vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::HOST,
                vk::DependencyFlags::empty(),
                &[barrier],
                &[],
                &[],
            );
            dev.end_command_buffer(cmd).unwrap();
            let fence = dev.create_fence(&vk::FenceCreateInfo::default(), None).unwrap();
            let cmds = [cmd];
            dev.queue_submit(queue, &[vk::SubmitInfo::default().command_buffers(&cmds)], fence).unwrap();
            dev.wait_for_fences(&[fence], true, u64::MAX).unwrap();
            let mapped = dev.map_memory(memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty()).unwrap();
            let out = std::slice::from_raw_parts(mapped.cast::<u8>(), len as usize).to_vec();
            dev.unmap_memory(memory);
            dev.destroy_fence(fence, None);
            dev.destroy_command_pool(pool, None);
            dev.destroy_buffer(staging, None);
            dev.free_memory(memory, None);
            out
        }
    }

    #[test]
    fn generated_quad_stream_is_a_native_vertex_buffer() {
        let _queue = crate::test_device::serial();
        crate::test_device::register();
        let d = dev();
        // Synthetic guest frames: the image is only an address base for the return words.
        let image = 0x7000_0000_0000usize;
        let parent = [0usize, image + S686_SHIFT + sv_core::sym!("CountStoreGeneratedQuadWrapperReturn")];
        let frame = [parent.as_ptr() as usize, image + S686_SHIFT + sv_core::sym!("CountStoreSurfaceIndexWrapperReturn")];
        let seed = generated_quads();
        let record = [seed.as_ptr() as usize, seed.len(), 0, 0];
        let mut saved = [0usize; 0x20];
        saved[0x18 / 8] = record.as_ptr() as usize;
        // Shell after the stock 02C1F370 stores: count 144, stride 12, flags 1, kind 0x1600.
        let mut object = [0u8; 0x40];
        object[8..12].copy_from_slice(&144u32.to_le_bytes());
        object[0xc..0xe].copy_from_slice(&12u16.to_le_bytes());
        object[0xe..0x10].copy_from_slice(&1u16.to_le_bytes());
        object[0x10..0x12].copy_from_slice(&0x1600u16.to_le_bytes());
        let status = unsafe {
            skylinevice_prim_misc_count_store(image, frame.as_ptr() as usize, saved.as_mut_ptr() as usize, object.as_ptr() as usize)
        };
        assert_eq!(status, NATIVE, "generated quad must take the native seed lane");
        let host = saved[0x40 / 8];
        assert!(host != 0 && host % 16 == 0);
        // SAFETY: the bridge returned its live coherent mapping of exactly 1728 bytes.
        assert_eq!(unsafe { std::slice::from_raw_parts(host as *const u8, seed.len()) }, &seed[..]);
        let (buffer, size, format, _lease) = count_store_parts(image, object.as_ptr() as usize).expect("native root");
        assert_eq!((size, format), (1728, None), "vertex stream, not an index view");
        assert_eq!(unsafe { read_back(d, buffer, size) }, seed, "device copy differs from the engine span");
        // A different wrapper (or none) is not this producer.
        let frame_other = [parent.as_ptr() as usize, image + S686_SHIFT + sv_core::sym!("CountStoreGeneratedQuadWrapperReturn")];
        let mut saved2 = [0usize; 0x20];
        saved2[0x18 / 8] = record.as_ptr() as usize;
        let object2 = object;
        let status = unsafe {
            skylinevice_prim_misc_count_store(image, frame_other.as_ptr() as usize, saved2.as_mut_ptr() as usize, object2.as_ptr() as usize)
        };
        assert_eq!(status, STOCK);
        retire_count_store(image, object.as_ptr() as usize);
        assert!(count_store_parts(image, object.as_ptr() as usize).is_none());
        let messages = MESSAGES.load(Ordering::SeqCst);
        eprintln!("validation layer {}: {messages} warnings/errors", if d.validation { "enabled" } else { "not installed" });
        assert_eq!(messages, 0);
    }
}

#[cfg(test)]
mod w2_20_count_store {
    use super::*;

    #[test]
    fn row181_seeded_count_stride_shapes() {
        // Each row pins the original post-call address, optional immediate
        // wrapper return, element count (None = live geometry), stride,
        // R9D flags and the stock kind word before ownership publication.
        let rows = [
            (sv_core::sym!("CountStorePedConstant3PrimaryReturn"), None, Some(3), 16, 4, 0x1600),
            (sv_core::sym!("CountStorePedConstant3SecondaryReturn"), None, Some(3), 16, 4, 0x1600),
            (sv_core::sym!("CountStorePedConstant1Return"), None, Some(1), 16, 4, 0x1600),
            (sv_core::sym!("CountStoreSharedRopeIndexReturn"), Some(sv_core::sym!("CountStoreRopeIndicesFirstWrapperReturn")), None, 2, 0x0A, 0x1601),
            (sv_core::sym!("CountStoreSharedRopeIndexReturn"), Some(sv_core::sym!("CountStoreRopeIndicesSecondWrapperReturn")), None, 2, 0x0A, 0x1601),
            (sv_core::sym!("CountStoreSharedRopeVertexReturn"), Some(sv_core::sym!("CountStoreRopeVerticesWrapperReturn")), None, 4, 9, 0x1601),
        ];
        for (ret, wrapper, count, stride, flags, kind) in rows {
            assert_eq!(count_store_shape(ret, wrapper), Some((count, stride, flags, kind)));
        }
        assert_eq!(count_store_shape(sv_core::sym!("CountStoreSharedRopeIndexReturn"), Some(sv_core::sym!("PrimMiscSite02C1CCDD"))), None);
        assert_eq!(count_store_shape(sv_core::sym!("CountStoreSharedRopeVertexReturn"), Some(sv_core::sym!("PrimMiscSite02522505"))), None);
        // r62 integration: w2-09 admits 02997A7C (w2-20 was written before w2-09 landed).
        assert_eq!(count_store_shape(sv_core::sym!("CountStoreWaterStaticRecordReturn"), None), Some((Some(25), 16, 0x104, 0x1601)));
        // r78 sf-hal generated quad stream: only through the 02C16D18 wrapper edge.
        assert_eq!(count_store_shape(sv_core::sym!("CountStoreSurfaceIndexWrapperReturn"), Some(sv_core::sym!("CountStoreGeneratedQuadWrapperReturn"))), Some((Some(144), 12, 1, 0x1600)));
        assert_eq!(count_store_shape(sv_core::sym!("CountStoreGeneratedQuadWrapperReturn"), None), None);
    }
}

fn count_store_shape(ret: usize, wrapper: Option<usize>) -> Option<(Option<u32>, u32, u16, u16)> {
    // Fixed count (None = live geometry count from the CPU shell), stride, flags, and stock
    // kind/format word before ownership bit 4.
    Some(match () {
        _ if ret == sv_core::sym!("CountStoreBillboardVerticesReturn") && wrapper.is_none() => (Some(8), 20, 9, 0x1600),
        _ if ret == sv_core::sym!("CountStoreBillboardIndicesReturn") && wrapper.is_none() => (Some(36), 2, 0x0a, 0x1600),
        _ if ret == sv_core::sym!("CountStoreShared192IndicesReturn") && wrapper.is_none() => (Some(192), 2, 0x0a, 0x1601),
        _ if ret == sv_core::sym!("CountStoreSurfaceIndexWrapperReturn") && wrapper == Some(sv_core::sym!("CountStoreSurfaceBaseVerticesWrapperReturn")) => (Some(12), 12, 1, 0x1600),
        _ if ret == sv_core::sym!("CountStoreSurfaceIndexWrapperReturn") && wrapper == Some(sv_core::sym!("CountStoreSurfaceBaseIndicesWrapperReturn")) => (Some(42), 2, 2, 0x1600),
        // r78 sf-hal: `02C16C50` (mesh-cache init 02C16B20, InitHAL step 6) builds the 24-instance
        // generated quad stream (6 vertices x {f32x2 corner, u8x4 instance index} = 12 bytes,
        // 1728-byte stack span) and calls IndexBuffer_Create(144, 12, 0, span, flags 1, 0) at 02C16D18.
        _ if ret == sv_core::sym!("CountStoreSurfaceIndexWrapperReturn") && wrapper == Some(sv_core::sym!("CountStoreGeneratedQuadWrapperReturn")) => (Some(144), 12, 1, 0x1600),
        // w2-14: water surface-detail strip. 02C17766 adds selector 0x0A to
        // an initially empty declaration (8 bytes); 02C17892 passes 22 such
        // vertices, flags 1, and a live, exactly sized stack seed. The stock
        // wrapper publishes the shell or destroys it on the false exit.
        _ if ret == sv_core::sym!("CountStoreSurfaceIndexWrapperReturn") && wrapper == Some(sv_core::sym!("CountStoreWaterSurfaceDetailWrapperReturn")) => (Some(22), 8, 1, 0x1600),
        // ---- w2-09 ----
        // `02997A00` (water setup, `0650C910 -> 02997A00`): `02997A77 call 02C1F370` builds the
        // static record `0B3D3858` (vtable `0A3DB3B0`) with RDI=0B3D3858, ESI=0x19, EDX=0x10, ECX=1,
        // R8={&[rsp+60h], 0x190, 0, 0}, R9D=0x104, [rsp]=0 -> kind 0x1601, no view (flag 8 clear).
        // Release: `062C8AF0 -> 0330C590` frees `+18` only with ownership bit 4, then tail-calls the
        // patched `002F2630` (retire cut, which 1) -- the s686 release contract.
        _ if ret == sv_core::sym!("CountStoreWaterStaticRecordReturn") && wrapper.is_none() => (Some(25), 16, 0x104, 0x1601),
        // ---- end w2-09 ----
        // ---- w2-15: 02C1D030 (row 180, caller 0252C4E4) seeds shell BDB0110 with 48 x 16 bytes
        // from the static span BDB0150 (written at 02C1D074..02C1D173; +0x20 of each 48-byte group
        // is the zero-filled BSS). Kind 1, flags 0x104 (no aux view), mode 0. ----
        _ if ret == sv_core::sym!("CountStoreDeferredC11Constant48Return") && wrapper.is_none() => (Some(48), 16, 0x104, 0x1601),
        // ---- w2b: `02C20B90` (sole caller `0252C4DF`, deferred tiled mode two) zero-fills the
        // static span `0BDAF8C0` (2048 bytes, loop `02C20BB4..BCD`) and seeds shell `0BDAF880` with
        // 128 x 16, kind 1, flags 0x104 (no aux view, no registry ID), `02C20BEF..C13`. Same shape
        // class as the w2-15 / w2-09 0x104 constant records; the span is exactly count * stride. ----
        _ if ret == sv_core::sym!("CountStoreDeferredTiledModeTwoConstant128Return") && wrapper.is_none() => (Some(128), 16, 0x104, 0x1601),
        // ---- w2-20: PED constants and authored rope geometry. The latter uses the live count
        // from the CPU shell; the span must agree exactly. ----
        _ if (ret == sv_core::sym!("CountStorePedConstant3PrimaryReturn") || ret == sv_core::sym!("CountStorePedConstant3SecondaryReturn")) && wrapper.is_none() => (Some(3), 16, 4, 0x1600),
        _ if ret == sv_core::sym!("CountStorePedConstant1Return") && wrapper.is_none() => (Some(1), 16, 4, 0x1600),
        _ if ret == sv_core::sym!("CountStoreSharedRopeIndexReturn") && (wrapper == Some(sv_core::sym!("CountStoreRopeIndicesFirstWrapperReturn")) || wrapper == Some(sv_core::sym!("CountStoreRopeIndicesSecondWrapperReturn"))) => (None, 2, 0x0a, 0x1601),
        _ if ret == sv_core::sym!("CountStoreSharedRopeVertexReturn") && wrapper == Some(sv_core::sym!("CountStoreRopeVerticesWrapperReturn")) => (None, 4, 9, 0x1601),
        _ => return None,
    })
}

/// Shared allocation cut at 02C1F56E. 0 replays the original multiply/test;
/// 1 resumes at 02C1F4B5 with RAX=host; 3 takes the original false exit.
/// # Safety
/// `frame` is the stock constructor frame; `saved` is the `_SAVE` spill
/// (R8 source span); `object` is stock R14. An admitted source is live through the call.
pub unsafe extern "sysv64" fn skylinevice_prim_misc_count_store(image: usize, frame: usize, saved: usize, object: usize) -> u32 {
    bridge("count/stride store", || unsafe {
        let frame_word = |base, offset| ((base + offset) as *const usize).read_unaligned();
        let elf = |address: usize| address.checked_sub(image + S686_SHIFT);
        let Some(ret) = elf(frame_word(frame, 8)) else { return Ok(STOCK) };
        let wrapper = if [
            sv_core::sym!("CountStoreSurfaceIndexWrapperReturn"),
            sv_core::sym!("CountStoreSharedRopeIndexReturn"),
            sv_core::sym!("CountStoreSharedRopeVertexReturn"),
        ].contains(&ret) {
            elf(frame_word(frame_word(frame, 0), 8))
        } else { None };
        let Some((count, stride, flags, kind)) = count_store_shape(ret, wrapper) else { return Ok(STOCK) };
        let source = frame_word(saved, 0x18); // saved R8
        let word = |at| ((object + at) as *const u16).read_unaligned();
        let actual = ((object + 8) as *const u32).read_unaligned();
        if actual == 0 || word(0xc) & 0xfff == 0 { return Ok(STOCK) }
        ensure!(count.is_none_or(|fixed| fixed == actual) && u32::from(word(0xc) & 0xfff) == stride
            && word(0xe) == flags && word(0x10) & !0x8040 == kind && frame_word(object, 0x18) == 0,
            "count/stride recipe changed at ELF {ret:08X}");
        let bytes = actual.checked_mul(stride).context("count/stride seed exceeds the stock size width")? as usize;
        let start = if source != 0 { frame_word(source, 0) } else { 0 };
        ensure!(start != 0 && start.checked_add(bytes).is_some() && frame_word(source, 0x10) == 0
            && frame_word(source, 8) == bytes,
            "count/stride seed changed at ELF {ret:08X}");
        // All admitted records carry a live static or stack seed. The s686 seeds are initialized;
        // w2-09 `02997A7C` hands the 400-byte stack span `[rsp+60h]` that 02997A00 has not written
        // yet (the stock memcpy in 02C1F370 copies the same indeterminate bytes).
        // w2-20: the stock constructor memcpy's the authored span, including any layout padding;
        // copy it raw into the mapping rather than materializing a Rust &[u8] over it.
        let bytes = bytes as u64;
        let built = with_startup_device(|instance, physical, device| {
            let memory = instance.get_physical_device_memory_properties(physical);
            let index = flags & 2 != 0;
            let mut buffer = OwnedBuffer::allocate(
                device, &memory, bytes,
                vk::BufferUsageFlags::STORAGE_BUFFER | vk::BufferUsageFlags::TRANSFER_SRC
                    | vk::BufferUsageFlags::TRANSFER_DST
                    | if index { vk::BufferUsageFlags::INDEX_BUFFER } else { vk::BufferUsageFlags::VERTEX_BUFFER }
                    // w2-09: neither vertex (1) nor index (2) flag (0x104 constant record): also UBO-bindable.
                    | if flags & 3 == 0 { vk::BufferUsageFlags::UNIFORM_BUFFER } else { vk::BufferUsageFlags::empty() },
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            )?;
            let mapped = buffer.map_coherent()?;
            let host = mapped as usize;
            ensure!(host & 15 == 0, "count/stride mapping does not meet the stock 16-byte alignment");
            // SAFETY: fresh host-coherent mapping of exactly `bytes`; the validated seed is live for
            // the call and cannot overlap it.
            std::ptr::copy_nonoverlapping(start as *const u8, mapped.cast::<u8>(), bytes as usize);
            let mut state = OWNER.lock().ok().context("misc buffer view owner lock poisoned")?;
            let owner = state.get_or_insert_with(|| ViewOwner::new(image));
            ensure!(owner.image == image && !owner.roots.contains_key(&object), "count/stride root already owned");
            let generation = READ_GENERATION.fetch_add(1, Ordering::Relaxed);
            owner.roots.insert(object, Root {
                vertex_proof: None,
                mode7: None,
                patch_words: None,
                generation, buffer: Arc::new(buffer), size: bytes, initialized_bytes: bytes, content_revision: generation, aliases: 0,
                count_store: Some(CountStore { host, index }), rotating_prefix: None,
            });
            Ok(host)
        });
        match built {
            Ok(host) => {
                ((saved + 0x40) as *mut usize).write_unaligned(host);
                Ok(NATIVE)
            }
            Err(error) if is_exhaustion(&error) => Ok(3),
            Err(error) => Err(error),
        }
    })
}

/// s686: the native buffer behind a seeded count/stride shell, as plain parts
/// (buffer, byte range, texel format for index shells, lease). The reader choke
/// (`startup_reader_chokes`) builds its binding from these, so this owner does not
/// depend on the reader module (the fixtures build this file standalone).
pub fn count_store_parts(
    image: usize,
    object: usize,
) -> Option<(vk::Buffer, vk::DeviceSize, Option<vk::Format>, Arc<OwnedBuffer>)> {
    let state = OWNER.lock().ok()?;
    let owner = state.as_ref().filter(|o| o.image == image)?;
    let root = owner.roots.get(&object)?;
    let store = root.count_store?;
    Some((root.buffer.handle(), root.size, store.index.then_some(vk::Format::R16_UINT), root.buffer.clone()))
}

/// Called from the existing shared backing destructor before stock frees the
/// shell. A recorded bind has its own Arc; aliases retain their own last use.
pub fn retire_count_store(image: usize, object: usize) {
    let removed = {
        let Ok(mut state) = OWNER.lock() else { return };
        let Some(owner) = state.as_mut().filter(|o| o.image == image) else { return };
        let Some(root) = owner.roots.get_mut(&object) else { return };
        if root.count_store.take().is_none() || root.aliases != 0 { return }
        owner.roots.remove(&object)
    };
    drop(removed);
}

/// Shared-owner entry for other primitive cuts (r41-h1 `startup_prim_poolviews`): bind the alias of
/// `aux` over the whole CPU backing of the engine object `obj` (one root buffer per object, shared
/// with this owner's aliases). Same statuses as the misc cuts: NATIVE, or STOCK on Vulkan exhaustion.
pub fn bind_alias(image: usize, aux: usize, obj: usize, object: Object, plan: Plan) -> Result<u32> {
    ensure!(image != 0 && aux != 0 && obj != 0, "missing image, alias or object");
    finish_bind(image as *const u8, aux as *const u8, obj as *const u8, object, Some(plan), None)
}

/// Retire an alias bound through [`bind_alias`] (same path as the shared destructor cut).
pub fn retire_alias(image: usize, aux: usize) -> Result<()> {
    // SAFETY: called under the engine's serialized release/free of `aux`.
    let status = unsafe { skylinevice_prim_misc_retire(image as *const u8, aux as *const u8) };
    ensure!(status != STOP, "misc alias {aux:#x} could not retire (leased or device error)");
    Ok(())
}

/// Cut at `014C9990 -> call 014CA270` (ELF 014C9BB4) with the stock arguments
/// (RDI = aux = `[obj+0x28]`, RSI = object, RDX = `{first, count, format}`).
/// 1 returns AL = 1 to the stock `test al, al`; 0 replays the stock call (its
/// pool-empty INT 41 and the caller's INT 41 at 014C9CC9 stay reachable); 2 traps.
///
/// # Safety
/// Arguments are the stock registers at the checked cut; `range` is readable.
pub unsafe extern "sysv64" fn skylinevice_prim_misc_bind_view(
    image: *const u8,
    aux: *const u8,
    obj: *const u8,
    range: *const u32,
) -> u32 {
    structured_view(image, aux, obj, range, None, 0)
}

/// The `014C9990` factory cut has the original `a4` source record in
/// `[rbp-0x50]`. Do not snapshot the uninitialized portion of an owned CPU
/// allocation. `014C9C70` wrote exactly `a4[1]` bytes, and only if `a4[0]`
/// was nonnull. Borrowed backing follows the existing retained-data contract.
///
/// # Safety
/// The arguments are the checked stock live-ins. If nonnull, `source_record`
/// is the live source record and contains two readable, initialized qwords.
pub unsafe extern "sysv64" fn skylinevice_prim_misc_bind_structured_factory(
    image: *const u8,
    aux: *const u8,
    obj: *const u8,
    range: *const u32,
    source_record: *const u64,
    frame: usize,
) -> u32 {
    structured_view(image, aux, obj, range, Some(source_record), frame)
}

#[path = "startup_prim_misc_row189_shell.rs"]
pub mod row189_shell;
pub use row189_shell::rotating_shell_binding;

#[path = "startup_prim_misc_backing_refresh.rs"]
pub mod backing_refresh;

pub mod mode7;
mod mode7_ranges;

fn structured_view(
    image: *const u8,
    aux: *const u8,
    obj: *const u8,
    range: *const u32,
    factory_source: Option<*const u64>,
    frame: usize,
) -> u32 {
    bridge("structured view", || {
        ensure!(!image.is_null() && !range.is_null() && range.addr() & 3 == 0, "bad view arguments");
        // SAFETY: stock stack range of three dwords; checked object/aux layout.
        let (object, range) = unsafe { (read_object(obj, aux)?, [range.read(), range.add(1).read(), range.add(2).read()]) };
        // SAFETY: the image is the title image; the guest functions are pure leaves.
        let plan = unsafe { with_guest_tables(image, |tables| plan_buffer_view(&object, range, tables)) }?;
        let initialized = if object.kind_word & 4 != 0 {
            factory_source.map(|source| {
                // SAFETY: 014C9990 already read this record on the path to the cut.
                if source.is_null() || unsafe { source.read_unaligned() } == 0 {
                    0
                } else {
                    unsafe { source.add(1).read_unaligned() }
                }
            })
        } else {
            None
        };
        let rotating = unsafe { row189_shell::matches_frame(image.addr(), frame) };
        if rotating {
            ensure!(obj.addr().checked_add(0x40) == Some(aux.addr())
                && initialized == Some(0) && object.count == 256 && object.stride == 20
                && object.kind_word as u16 == 0x168d
                && unsafe { obj.add(0xe).cast::<u16>().read() } == 8
                && plan.as_ref().is_none_or(|p| p.layout == Layout::Structured
                    && !p.unbacked && p.byte_offset == 0 && p.byte_len == row189_shell::BYTES as u64),
                "BE44DB8 structured child recipe changed");
        }
        finish_bind_with_policy(image, aux, obj, object, plan, initialized, rotating)
    })
}

/// Cut inside 02C1F370 at ELF 02C1F6AE (flag-0 read view, after the stock
/// auxiliary allocation; R14 = object, R15 = aux). 1 publishes the alias and
/// the thunk continues at the stock `[obj+0x28] = aux` store with R12B = 1.
///
/// # Safety
/// As [`skylinevice_prim_misc_bind_view`].
pub unsafe extern "sysv64" fn skylinevice_prim_misc_bind_read_view(
    image: *const u8,
    aux: *const u8,
    obj: *const u8,
) -> u32 {
    bridge("read view", || {
        ensure!(!image.is_null(), "missing title image");
        // SAFETY: checked object/aux layout.
        let object = unsafe { read_object(obj, aux)? };
        finish_bind(image, aux, obj, object, plan_read_view(&object), None)
    })
}

/// Cut at `01375740 -> call 01375960` (ELF 01375859; RDI = aux, RSI = backing
/// object, RDX = clipped `{first, count}`): flag-2 range view of 02C1F370 and
/// of 02F3F2A0. 1 skips the stock pool pop/descriptor writer.
///
/// # Safety
/// As [`skylinevice_prim_misc_bind_view`].
pub unsafe extern "sysv64" fn skylinevice_prim_misc_bind_range_view(
    image: *const u8,
    aux: *const u8,
    obj: *const u8,
    range: *const u32,
) -> u32 {
    bridge("range view", || {
        ensure!(!image.is_null() && !range.is_null() && range.addr() & 3 == 0, "bad view arguments");
        // SAFETY: stock stack range of two clipped dwords.
        let (object, range) = unsafe { (read_object(obj, aux)?, [range.read(), range.add(1).read(), 0]) };
        finish_bind(image, aux, obj, object, plan_range_view(&object, range), None)
    })
}

/// Cut in the shared destructor 02F2630 at ELF 02F272C (the join point that
/// clears `aux+0x18`; R13 = aux). Retires the native alias (and its root with
/// the last alias) before stock frees the auxiliary object and the shell.
/// 0 continues stock (also for every non-native auxiliary); 2 traps.
///
/// # Safety
/// `aux` is the auxiliary view being destroyed under the engine's serialized
/// teardown; the recorder has stopped issuing it.
pub unsafe extern "sysv64" fn skylinevice_prim_misc_retire(image: *const u8, aux: *const u8) -> u32 {
    // r23-p7: other aux owners (grid sampled views) end here too; their hook takes only leaf locks.
    if let Some(hook) = AUX_RETIRE_HOOK.get() {
        hook(image.addr(), aux.addr());
    }
    bridge("retire", || {
        // Lock order is renderer pool, then owner (as in the bind path): decide
        // under the owner lock alone whether the device is needed, then retake.
        let texel = {
            let state = OWNER.lock().ok().context("misc buffer view owner lock poisoned")?;
            match state.as_ref() {
                Some(owner) if owner.image == image.addr() => match owner.views.get(&aux.addr()) {
                    None => return Ok(STOCK),
                    Some(view) => view.buffer_view.is_some(),
                },
                _ => return Ok(STOCK),
            }
        };
        let finish = |gpu: Option<&Gpu<'_>>| -> Result<u32> {
            let mut state = OWNER.lock().ok().context("misc buffer view owner lock poisoned")?;
            let Some(owner) = state.as_mut() else {
                return Ok(STOCK);
            };
            // SAFETY: serialized teardown under the owner lock.
            unsafe { owner.retire(gpu, aux.addr()) }?;
            if owner.views.is_empty() {
                *state = None;
            }
            Ok(STOCK)
        };
        if texel {
            with_startup_device(|instance, physical, device| finish(Some(&Gpu { instance, physical, device })))
        } else {
            finish(None)
        }
    })
}

/// The alias a recorder resolves from an auxiliary view; None when `aux` is not
/// a native alias of this image. Keep the owner lock short: call
/// [`ViewOwner::retain`] through [`with_owner`] to hold the alias for a submission.
pub fn live_descriptor(image: usize, aux: usize) -> Result<Option<Descriptor>> {
    let state = OWNER.lock().ok().context("misc buffer view owner lock poisoned")?;
    match state.as_ref() {
        Some(owner) if owner.image == image && owner.views.contains_key(&aux) => Ok(Some(owner.descriptor(aux)?)),
        _ => Ok(None),
    }
}

/// Pin the initialized bytes of a host-authored engine root.
pub fn initialized_upload(image: usize, object: usize, bytes: u64) -> Result<Option<InitializedView>> {
    let state = OWNER.lock().ok().context("misc buffer view owner lock poisoned")?;
    let Some(owner) = state.as_ref().filter(|o| o.image == image) else { return Ok(None) };
    owner.initialized_root(object, bytes)
}

/// Actual whole backing of a copy endpoint, not a possibly clipped alias.
/// The owned buffer is created with both transfer usage bits. Return an Arc so
/// GPU work continues pinning the exact allocation if the object is recycled.
pub fn copy_root(image: usize, object: usize) -> Result<Option<(Arc<OwnedBuffer>, u64)>> {
    let state = OWNER.lock().ok().context("misc buffer view owner lock poisoned")?;
    Ok(state.as_ref().filter(|o| o.image == image).and_then(|owner| owner.root_buffer(object)))
}

/// Device teardown (renderer pool drop, device idle, pool lock held: do not
/// call `with_startup_device`). Texel views, then aliases, then roots.
pub fn retire_device(device: &ash::Device) -> bool {
    let mut state = OWNER.lock().unwrap_or_else(|e| e.into_inner());
    let Some(mut owner) = state.take() else { return false };
    for view in owner.views.values_mut() {
        if let Some(handle) = view.buffer_view.take() {
            unsafe { device.destroy_buffer_view(handle, None) };
        }
    }
    owner.views.clear();
    owner.roots.clear();
    true
}

/// Capture while the caller owns the real world CPU publication borrow. This
/// function reads only the native registry; it never defers guest pointers.
/// The result is a storage-buffer lease, not an alias-counter retain and not a
/// shader-access/barrier receipt. Clone it into each enabled recording sink.
pub fn acquire_structured_read(image: usize, aux: usize, expected_root: usize, initialized_bytes: u64, sinks: StructuredReadSinks) -> Result<OwnedStructuredRead> {
    with_owner(image, |owner| owner.acquire_structured_read(aux, expected_root, initialized_bytes, sinks))?
        .context("structured read: native owner unavailable")
}

pub fn with_owner<T>(image: usize, work: impl FnOnce(&mut ViewOwner) -> Result<T>) -> Result<Option<T>> {
    let mut state = OWNER.lock().ok().context("misc buffer view owner lock poisoned")?;
    match state.as_mut() {
        Some(owner) if owner.image == image => work(owner).map(Some),
        _ => Ok(None),
    }
}

/// Reader guard: 1 when `aux` carries a native alias (its `+0x18` is null by
/// design), 0 otherwise. Stock readers of `[aux+0x18]` use this to decide
/// between the native action and a focused trap.
pub extern "sysv64" fn skylinevice_prim_misc_is_native(image: *const u8, aux: *const u8) -> u32 {
    OWNER
        .lock()
        .ok()
        .and_then(|state| {
            state
                .as_ref()
                .map(|owner| u32::from(owner.image == image.addr() && owner.views.contains_key(&aux.addr())))
        })
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::Entry;

    #[test]
    fn retained_alias_reports_only_its_structured_plan_stride() {
        let mut owner = ViewOwner::new(1);
        for (aux, layout, stride, expected) in [
            (1, Layout::Structured, 16, Some(16)),
            (2, Layout::Structured, 64, Some(64)),
            (3, Layout::Structured, 0, None),
            (4, Layout::Raw, 16, None),
            (5, Layout::Typed { code: 1, agc: 2 }, 64, None),
        ] {
            // Same root and byte span for every alias. Neither determines the stride.
            owner.views.insert(aux, View {
                generation: aux as u64,
                obj: 0x2000,
                plan: Plan { layout, byte_offset: 64, byte_len: 128, stride, unbacked: false },
                format: None,
                buffer_view: None,
                leases: 0,
            });
            let alias = owner.retain(aux).unwrap();
            assert_eq!(alias.element_stride, expected);
            assert_eq!(alias, owner.descriptor(aux).unwrap());
            assert_eq!(alias.generation, aux as u64);
            owner.release(aux).unwrap();
        }
    }

    #[test]
    fn initialized_view_checks_both_root_and_prefix_ends() {
        let plan = Plan { layout: Layout::Raw, byte_offset: 8, byte_len: 12, stride: 4, unbacked: false };
        assert!(check_initialized_view(plan, 32, 20).is_ok());
        assert!(check_initialized_view(plan, 20, 20).is_ok());
        assert!(check_initialized_view(plan, 19, 20).is_err());
        assert!(check_initialized_view(plan, 32, 19).is_err());
    }

    #[test]
    fn initialized_view_rejects_empty_unbacked_and_wrapping_ranges() {
        let plan = Plan { layout: Layout::Typed { code: 1, agc: 2 }, byte_offset: 4, byte_len: 4, stride: 4, unbacked: false };
        assert!(check_initialized_view(plan, 8, 8).is_ok());
        assert!(check_initialized_view(Plan { byte_len: 0, ..plan }, 8, 8).is_err());
        assert!(check_initialized_view(Plan { unbacked: true, ..plan }, 8, 8).is_err());
        assert!(check_initialized_view(Plan { byte_offset: u64::MAX - 3, ..plan }, u64::MAX, u64::MAX).is_err());
    }

    #[test]
    fn model_geometry_alias_root_has_vertex_and_index_usage() {
        let usage = alias_root_usage();
        use vk::BufferUsageFlags as U;
        assert!(usage.contains(U::VERTEX_BUFFER | U::INDEX_BUFFER));
        assert!(usage.contains(U::UNIFORM_TEXEL_BUFFER | U::STORAGE_TEXEL_BUFFER));
        assert!(usage.contains(U::STORAGE_BUFFER | U::TRANSFER_SRC | U::TRANSFER_DST));
    }

    #[test]
    fn w2_14_water_surface_detail_uses_the_seeded_vertex_lane() {
        let rows = [
            (sv_core::sym!("CountStoreSurfaceIndexWrapperReturn"), Some(sv_core::sym!("CountStoreWaterSurfaceDetailWrapperReturn")), Some((Some(22), 8, 1, 0x1600))),
            (sv_core::sym!("CountStoreSurfaceIndexWrapperReturn"), Some(sv_core::sym!("PrimMiscSite02C17898")), None),
            (sv_core::sym!("CountStoreWaterSurfaceDetailWrapperReturn"), None, None),
        ];
        for (inner, outer, expected) in rows {
            assert_eq!(count_store_shape(inner, outer), expected);
        }
    }

    // Stand-ins for the title's pure functions/tables, covering only the codes
    // the tests use. Production reads the real tables from the image.
    fn conversion() -> Vec<u64> {
        let mut t = vec![0xFFu64; CONVERSION_LEN];
        t[5] = 1; // structured/raw id: 1-byte element
        t[0x14] = 2; // 4-byte element (R32)
        t[0x4D] = 3; // 16-byte element
        t
    }

    fn alias() -> Vec<u8> {
        let mut t = vec![0u8; ALIAS_ROWS * 10];
        // row n: element = base << shift
        for (n, (base, shift)) in [(1u8, 0u8), (1, 0), (4, 0), (16, 0)].into_iter().enumerate() {
            t[10 * n] = shift;
            t[10 * n + 3] = base;
        }
        t
    }

    fn bits() -> Vec<u32> {
        let mut t = vec![0u32; BITS_LEN];
        t[0x2A - 1] = 32; // R32_UINT
        t[0x03 - 1] = 128; // R32G32B32A32_UINT
        t
    }

    fn map(code: i32, _a2: u32) -> u64 {
        match code {
            0x2A => 0x0204_0000_0014,
            0x03 => 0x0FAC_0000_004D,
            _ => 0,
        }
    }

    fn validate(_fmt: u32, _swizzle: u32) -> u32 {
        0
    }

    fn with_tables<T>(run: impl FnOnce(&Tables<'_>) -> T) -> T {
        let (c, a, b) = (conversion(), alias(), bits());
        let m = |code, a2| map(code, a2);
        let v = |f, s| validate(f, s);
        run(&Tables { conversion: &c, alias: &a, bits: &b, map_format: &m, validate: &v })
    }

    fn object(count: u32, stride: u32, kind: u32, backing: usize) -> Object {
        Object { count, stride, kind_word: kind, backing }
    }

    // ---------------------------------------------------------------- w2-08
    #[test]
    fn structured_factory_0395_45b3_keeps_the_324_byte_element_width() {
        // 039545AE -> 014C9990: kind 2D, flags 8, count from [owner+2C].
        let count = 3;
        let obj = object(count, 0x144, (0x2d << 7) | 4, 0x1000);
        let plan = with_tables(|t| plan_buffer_view(&obj, [0, count, 0], t))
            .unwrap()
            .unwrap();
        assert_eq!(plan.layout, Layout::Structured);
        assert_eq!((plan.byte_offset, plan.byte_len, plan.stride), (0, 0x3cc, 0x144));
    }

    #[test]
    fn structured_plan_matches_the_stock_range_arithmetic() {
        // kind 0x2C << 7 == 0x1600, first = 0, count = 16 elements of 0x10 bytes
        let obj = object(16, 0x10, 0x1600, 0x1000);
        let plan = with_tables(|t| plan_buffer_view(&obj, [0, 16, 0], t)).unwrap().unwrap();
        assert_eq!(plan.layout, Layout::Structured);
        assert_eq!((plan.byte_offset, plan.byte_len, plan.stride), (0, 0x100, 0x10));
        let tail = with_tables(|t| plan_buffer_view(&obj, [4, 12, 0], t)).unwrap().unwrap();
        assert_eq!((tail.byte_offset, tail.byte_len), (0x40, 0xC0));
        // Zero stride is accepted by stock (v14 low bits 3: byte-unit descriptor).
        let obj = object(16, 0, 0x1600, 0x1000);
        let bytes = with_tables(|t| plan_buffer_view(&obj, [0, 16, 0], t)).unwrap().unwrap();
        assert_eq!((bytes.stride, bytes.byte_len), (0, 16));
    }

    // w2-18: these 014C9990 flag-0x108 constructors enter the shared view cut
    // (014C9BB4) with a stock shell and unseeded CPU allocation; no caller gate.
    #[test]
    fn w2_18_factory_rows_keep_their_distinct_view_layouts() {
        let typed = Layout::Typed { code: 0x2a, agc: 0x14 };
        let rows = [
            ((sv_core::sym!("CrendererInitAnchorsAnchor18") as u32), 256, 36, 0x2d, Layout::Structured),
            ((sv_core::sym!("PrimMiscSite0394ADA4") as u32), 450, 4, 0x2a, typed),
            ((sv_core::sym!("PrimMiscSite0394ADEB") as u32), 16, 4, 0x2a, typed),
        ];
        // The water counts are dynamic (*[owner+0x48] and *[owner+0x2d80]);
        // use distinct positive fixture values, not assumed live counts.
        for (site, count, stride, selector, layout) in rows {
            let obj = object(count, stride, (selector << 7) | 5, 0x4000);
            let plan = with_tables(|t| plan_buffer_view(&obj, [0, count, 0], t))
                .unwrap()
                .unwrap();
            assert_eq!(plan.layout, layout, "ELF site {site:08X}");
            assert_eq!(
                (plan.byte_offset, plan.byte_len, plan.stride, plan.unbacked),
                (0, u64::from(count) * u64::from(stride), stride, false),
                "ELF site {site:08X}"
            );
        }
    }

    #[test]
    fn raw_plan_uses_byte_units_and_scales_the_first_index() {
        let obj = object(64, 4, 0x1380, 0x2000);
        let plan = with_tables(|t| plan_buffer_view(&obj, [2, 0, 0], t)).unwrap().unwrap();
        assert_eq!(plan.layout, Layout::Raw);
        // v13 = first << 2, v11 = stride: offset = 4 * (2 << 2) = 32; length = 64*4
        assert_eq!((plan.byte_offset, plan.byte_len, plan.stride), (32, 256, 1));
    }

    #[test]
    fn null_backing_is_only_accepted_by_the_soft_arms() {
        let raw = object(64, 4, 0x1380, 0);
        assert!(with_tables(|t| plan_buffer_view(&raw, [0, 0, 0], t)).unwrap().unwrap().unbacked);
        let structured = object(16, 0x10, 0x1600, 0);
        assert!(with_tables(|t| plan_buffer_view(&structured, [0, 16, 0], t)).unwrap().unwrap().unbacked);
    }

    #[test]
    fn typed_plan_uses_the_title_tables_and_rejects_unmapped_formats() {
        // kind index 0x2A -> typed; element 4 bytes through MapRetailBufferViewFormat(0x2A)
        let obj = object(8, 4, 0x2A << 7, 0x4000);
        let plan = with_tables(|t| plan_buffer_view(&obj, [0, 8, 0], t)).unwrap().unwrap();
        assert_eq!(plan.layout, Layout::Typed { code: 0x2A, agc: 0x14 });
        assert_eq!((plan.byte_len, plan.stride), (32, 4));
        assert_eq!(engine_format_to_vk(0x2A), Some(vk::Format::R32_UINT));
        // Format 0 / 27 / 2D are selectors, not Vulkan formats.
        for code in [0u8, 0x27, 0x2D, 0x13, 0x7D] {
            assert_eq!(engine_format_to_vk(code), None, "{code:#x}");
        }
        // A misaligned typed base is a stock failure (alignment = min element size).
        let odd = object(8, 4, 0x2A << 7, 0x4002);
        assert!(with_tables(|t| plan_buffer_view(&odd, [0, 8, 0], t)).unwrap().is_none());
        // An engine format the title tables do not map is a stock failure.
        let obj = object(8, 4, 0x30 << 7, 0x4000);
        assert!(with_tables(|t| plan_buffer_view(&obj, [0, 8, 0], t)).unwrap().is_none());
    }

    #[test]
    fn format_table_matches_the_census() {
        let tsv_path = std::env::var_os("SKYLINEVICE_FORMAT_CENSUS").unwrap_or_else(|| {
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/census/row252-formats.tsv").into()
        });
        let tsv = std::fs::read_to_string(tsv_path).expect("row252-formats.tsv");
        let (mut mapped, mut block) = (0, 0);
        for row in tsv.lines().skip(1).map(|l| l.split('\t').collect::<Vec<_>>()) {
            if row[0] != "engine-format" {
                continue;
            }
            let code = u8::from_str_radix(row[1], 16).unwrap();
            let got = engine_format_to_vk(code);
            let name = row[9].split([' ', ';']).next().unwrap();
            if row[2] != "base+view" {
                assert_eq!(got, None, "{code:#x}");
            } else if name.starts_with("VK_FORMAT_BC") {
                // Block-compressed formats are texture-only: not valid buffer-view formats.
                assert_eq!(got, None, "{code:#x}");
                block += 1;
            } else {
                mapped += 1;
                assert_eq!(format!("VK_FORMAT_{:?}", got.unwrap()), name, "{code:#x}");
            }
        }
        assert_eq!((mapped, block), (57, 14));
    }

    #[test]
    fn read_and_range_plans() {
        let obj = object(10, 8, 0, 0x100);
        let read = plan_read_view(&obj).unwrap();
        assert_eq!((read.byte_offset, read.byte_len, read.stride), (0, 80, 8));
        assert!(plan_read_view(&object(0, 8, 0, 0x100)).is_none());
        assert!(plan_read_view(&object(10, 8, 0, 0)).is_none());
        let range = plan_range_view(&obj, [2, 3, 0]).unwrap();
        assert_eq!((range.byte_offset, range.byte_len), (16, 24));
        assert!(plan_range_view(&obj, [8, 3, 0]).is_none());
        assert!(plan_range_view(&obj, [u32::MAX, 1, 0]).is_none());
    }

    /// Standalone RTX device: nothing here touches the arena renderer pool.
    struct Device0 {
        _entry: Entry,
        instance: Instance,
        physical: vk::PhysicalDevice,
        device: Device,
    }

    impl Device0 {
        fn new() -> Self {
            unsafe {
                let entry = Entry::load().expect("vulkan loader");
                let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_1);
                let instance = entry
                    .create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None)
                    .expect("instance");
                let physical = instance
                    .enumerate_physical_devices()
                    .expect("devices")
                    .into_iter()
                    .find(|&d| {
                        let p = instance.get_physical_device_properties(d);
                        p.device_type == vk::PhysicalDeviceType::DISCRETE_GPU
                    })
                    .expect("a discrete GPU");
                let device = instance
                    .create_device(
                        physical,
                        &vk::DeviceCreateInfo::default().queue_create_infos(&[
                            vk::DeviceQueueCreateInfo::default().queue_family_index(0).queue_priorities(&[1.0]),
                        ]),
                        None,
                    )
                    .expect("device");
                Self { _entry: entry, instance, physical, device }
            }
        }

        fn gpu(&self) -> Gpu<'_> {
            Gpu { instance: &self.instance, physical: self.physical, device: &self.device }
        }

        /// Copy `len` bytes of `buffer` at `offset` through a device-side transfer into a
        /// host-visible staging buffer, wait on a fence, and return them.
        fn read_back(&self, buffer: vk::Buffer, offset: u64, len: u64) -> Vec<u8> {
            unsafe {
                let dev = &self.device;
                let staging = dev
                    .create_buffer(
                        &vk::BufferCreateInfo::default().size(len).usage(vk::BufferUsageFlags::TRANSFER_DST),
                        None,
                    )
                    .unwrap();
                let req = dev.get_buffer_memory_requirements(staging);
                let props = self.instance.get_physical_device_memory_properties(self.physical);
                let want = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
                let index = (0..props.memory_type_count)
                    .find(|&i| req.memory_type_bits & (1 << i) != 0 && props.memory_types[i as usize].property_flags.contains(want))
                    .expect("host visible memory");
                let memory = dev
                    .allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(index), None)
                    .unwrap();
                dev.bind_buffer_memory(staging, memory, 0).unwrap();
                let queue = dev.get_device_queue(0, 0);
                let pool = dev
                    .create_command_pool(&vk::CommandPoolCreateInfo::default().queue_family_index(0), None)
                    .unwrap();
                let cmd = dev
                    .allocate_command_buffers(
                        &vk::CommandBufferAllocateInfo::default()
                            .command_pool(pool)
                            .level(vk::CommandBufferLevel::PRIMARY)
                            .command_buffer_count(1),
                    )
                    .unwrap()[0];
                dev.begin_command_buffer(cmd, &vk::CommandBufferBeginInfo::default()).unwrap();
                dev.cmd_copy_buffer(cmd, buffer, staging, &[vk::BufferCopy::default().src_offset(offset).size(len)]);
                dev.end_command_buffer(cmd).unwrap();
                let fence = dev.create_fence(&vk::FenceCreateInfo::default(), None).unwrap();
                let cmds = [cmd];
                dev.queue_submit(queue, &[vk::SubmitInfo::default().command_buffers(&cmds)], fence).unwrap();
                dev.wait_for_fences(&[fence], true, u64::MAX).unwrap();
                let mapped = dev.map_memory(memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty()).unwrap();
                let out = std::slice::from_raw_parts(mapped.cast::<u8>(), len as usize).to_vec();
                dev.unmap_memory(memory);
                dev.destroy_fence(fence, None);
                dev.destroy_command_pool(pool, None);
                dev.destroy_buffer(staging, None);
                dev.free_memory(memory, None);
                out
            }
        }
    }

    impl Drop for Device0 {
        fn drop(&mut self) {
            unsafe {
                self.device.destroy_device(None);
                self.instance.destroy_instance(None);
            }
        }
    }

    #[test]
    #[ignore = "offscreen Vulkan allocation; integration owner runs explicitly"]
    fn vertex_proof_matches_only_the_complete_unchanged_pool_upload() {
        let d = Device0::new();
        let gpu = d.gpu();
        let bytes = [0u8; 64];
        let obj = object(16, 4, 4, bytes.as_ptr() as usize);
        let plan = Plan { layout: Layout::Raw, stride: 4, byte_offset: 0, byte_len: 64, unbacked: false };
        let mut owner = ViewOwner::new(1);
        let desc = unsafe { owner.bind(&gpu, 0x1000, 0x2000, &obj, plan, &bytes) }.unwrap();
        let (buffer, size) = owner.root_buffer(0x2000).unwrap();
        let mut backing = crate::startup_prim_rawview::RootBacking {
            buffer: buffer.handle(), base: 0, size,
            generation: Arc::as_ptr(&buffer).addr() as u64, lease: buffer,
        };
        assert!(!owner.vertex_excludes_rotation(0x2000, &backing, size));
        owner.note_vertex_upload(0x2000, Some(desc.generation + 1), &bytes);
        assert!(!owner.vertex_excludes_rotation(0x2000, &backing, size));
        owner.note_vertex_upload(0x2000, Some(desc.generation), &bytes);
        assert!(owner.vertex_excludes_rotation(0x2000, &backing, size));
        assert!(!owner.vertex_excludes_rotation(0x2000, &backing, size - 4));
        backing.base = 4;
        assert!(!owner.vertex_excludes_rotation(0x2000, &backing, size));
        backing.base = 0;
        let lease = std::mem::replace(&mut backing.lease, Arc::new(()));
        assert!(!owner.vertex_excludes_rotation(0x2000, &backing, size));
        backing.lease = lease;
        owner.invalidate_vertex_upload(Some(0x2000), backing.buffer);
        assert!(!owner.vertex_excludes_rotation(0x2000, &backing, size));
        drop(backing);
        unsafe { owner.retire(Some(&gpu), 0x1000) }.unwrap();
    }

    #[test]
    #[ignore = "offscreen Vulkan allocation/readback; integration owner runs explicitly"]
    fn rotating_root_lifetime_padding_refresh_and_reuse() {
        let d = Device0::new();
        let gpu = d.gpu();
        let mut bytes = vec![0xabu8; 0x800];
        let mut child = [0usize; 8];
        child[2] = 4;
        child[3] = bytes.as_mut_ptr() as usize;
        let address = child.as_ptr() as usize;
        let obj = object(1, 0x800, 4, child[3]);
        let plan = Plan { layout: Layout::Structured, stride: 0x800, byte_offset: 0, byte_len: 0x800, unbacked: false };
        let mut owner = ViewOwner::new(1);
        let desc = unsafe { owner.bind(&gpu, 0x1000, address, &obj, plan, &[]) }.unwrap();
        unsafe { owner.initialize_lane_padding(address, 0x800) };
        assert!(bytes.iter().all(|&b| b == 0));
        assert!(owner.structured_lane(address, 0x1000, desc.generation, 0x800, 0x800).is_err());
        bytes[7] = 0x42;
        unsafe { owner.refresh(address, &bytes) }.unwrap();
        let lease = owner.structured_lane(address, 0x1000, desc.generation, 0x800, 0x800).unwrap();
        unsafe { owner.retire(Some(&gpu), 0x1000) }.unwrap();
        unsafe { owner.bind(&gpu, 0x1000, address, &obj, plan, &bytes) }.unwrap();
        assert!(owner.structured_lane(address, 0x1000, desc.generation, 0x800, 0x800).is_err());
        assert_eq!(d.read_back(lease.handle(), 0, 0x800), bytes);
        unsafe { owner.retire(Some(&gpu), 0x1000) }.unwrap();
    }

    #[test]
    #[ignore = "offscreen Vulkan allocation/readback; integration owner runs explicitly"]
    fn world_structured_read_coherence_retirement_reuse_and_rollback() {
        let d = Device0::new();
        let gpu = d.gpu();
        let bytes = vec![0x31; 160];
        let obj = object(2, 80, 0, bytes.as_ptr() as usize);
        let plan = Plan { layout: Layout::Structured, stride: 80, byte_offset: 0, byte_len: 160, unbacked: false };
        let mut owner = ViewOwner::new(1);
        unsafe { owner.bind(&gpu, 0x1000, 0x2000, &obj, plan, &bytes) }.unwrap();
        assert!(owner.acquire_structured_read(0x1000, 0x3000, 160, StructuredReadSinks::PrimaryAndSecondary).is_err());
        assert!(owner.acquire_structured_read(0x1000, 0x2000, 80, StructuredReadSinks::PrimaryAndSecondary).is_err());
        let old = owner.acquire_structured_read(0x1000, 0x2000, 160, StructuredReadSinks::PrimaryAndSecondary).unwrap();
        let weak = Arc::downgrade(old.buffer());
        let before = Arc::strong_count(old.buffer());
        // Transaction abort after the first resource succeeds: no alias retain
        // counters, state edits or half-binding survive the failed second acquire.
        let aborted: Result<OwnedStructuredRead> = (|| {
            let first = owner.acquire_structured_read(0x1000, 0x2000, 160, StructuredReadSinks::PrimaryAndSecondary)?;
            ensure!(false, "second resource unavailable");
            Ok(first)
        })();
        assert!(aborted.is_err());
        assert_eq!(Arc::strong_count(old.buffer()), before);
        assert!(unsafe { owner.retire(Some(&gpu), 0x1000) }.unwrap());
        assert!(owner.acquire_structured_read(0x1000, 0x2000, 160, StructuredReadSinks::PrimaryAndSecondary).is_err());
        drop(owner); // Simulate the real last-alias OWNER reset too.
        let mut owner = ViewOwner::new(1);
        let replacement = vec![0x73; 160];
        unsafe { owner.bind(&gpu, 0x1000, 0x2000, &obj, plan, &replacement) }.unwrap();
        let new = owner.acquire_structured_read(0x1000, 0x2000, 160, StructuredReadSinks::PrimaryAndSecondary).unwrap();
        assert_ne!(old.root_generation(), new.root_generation());
        assert_ne!(old.alias_generation(), new.alias_generation());
        assert!(!Arc::ptr_eq(old.buffer(), new.buffer()));
        assert_eq!(d.read_back(old.buffer().handle(), 0, 160), bytes);
        assert_eq!(d.read_back(new.buffer().handle(), 0, 160), replacement);
        assert!(weak.upgrade().is_some());
        drop(old);
        assert!(weak.upgrade().is_none());
        drop(new);
        unsafe { owner.retire(Some(&gpu), 0x1000) }.unwrap();
    }

    #[test]
    #[ignore = "offscreen Vulkan allocation/readback; integration owner runs explicitly"]
    fn world_structured_read_cow_preserves_old_bytes_and_mapped_root_policy() {
        let d = Device0::new();
        let gpu = d.gpu();
        let bytes = vec![0x31; 160];
        let obj = object(2, 80, 0, bytes.as_ptr() as usize);
        let plan = Plan { layout: Layout::Structured, stride: 80, byte_offset: 0, byte_len: 160, unbacked: false };
        let mut owner = ViewOwner::new(1);
        unsafe { owner.bind(&gpu, 0x1000, 0x2000, &obj, plan, &bytes) }.unwrap();
        unsafe { owner.bind(&gpu, 0x1100, 0x2000, &obj, plan, &bytes) }.unwrap();
        let old = owner.acquire_structured_read(0x1100, 0x2000, 160, StructuredReadSinks::PrimaryAndSecondary).unwrap();
        let replacement = vec![0x73; 160];
        unsafe { owner.bind(&gpu, 0x1000, 0x2000, &obj, plan, &replacement) }.unwrap();
        let new = owner.acquire_structured_read(0x1100, 0x2000, 160, StructuredReadSinks::PrimaryAndSecondary).unwrap();
        assert_eq!(old.alias_generation(), new.alias_generation(), "surviving alias is not rebuilt");
        assert_ne!(old.root_generation(), new.root_generation());
        assert_ne!(old.content_revision(), new.content_revision());
        assert_eq!(new.sinks(), StructuredReadSinks::PrimaryAndSecondary);
        assert_eq!(d.read_back(old.buffer().handle(), 0, 160), bytes);
        assert_eq!(d.read_back(new.buffer().handle(), 0, 160), replacement);
        drop(old);
        // Metadata fixture for the existing persistent-mapping guard: a root
        // carrying that role must NOT COW its allocation under a retained reader.
        owner.roots.get_mut(&0x2000).unwrap().count_store = Some(CountStore { host: obj.backing, index: false });
        let revision = owner.roots[&0x2000].content_revision;
        unsafe { owner.bind(&gpu, 0x1000, 0x2000, &obj, plan, &bytes) }.unwrap();
        assert!(Arc::ptr_eq(&owner.roots[&0x2000].buffer, new.buffer()));
        assert_eq!(owner.roots[&0x2000].content_revision, revision);
        assert!(owner.acquire_structured_read(0x1100, 0x2000, 160, StructuredReadSinks::Primary).is_err());
        drop(new);
        drop(owner);
    }

    #[test]
    fn device_roots_aliases_texel_views_and_ordered_retirement() {
        let d = Device0::new();
        let gpu = d.gpu();
        let props = unsafe { d.instance.get_physical_device_properties(d.physical) };
        let name = props.device_name_as_c_str().unwrap().to_string_lossy().into_owned();
        eprintln!("device: {name}");
        assert!(name.contains("RTX"), "expected the RTX device, got {name}");
        let bytes: Vec<u8> = (0..64u8).collect();
        let obj = object(16, 4, 0x2A << 7, bytes.as_ptr() as usize);
        let mut owner = ViewOwner::new(1);
        let plan = with_tables(|t| plan_buffer_view(&obj, [0, 16, 0], t)).unwrap().unwrap();
        let desc = unsafe { owner.bind(&gpu, 0x1000, 0x2000, &obj, plan, &bytes) }.unwrap();
        assert!(desc.buffer.is_some());
        assert_eq!((desc.offset, desc.range, desc.format), (0, 64, Some(vk::Format::R32_UINT)));
        // The root holds exactly the engine bytes (device-side copy, fence, readback).
        let root = owner.roots.get(&0x2000).unwrap();
        assert_eq!(root.size, 64);
        assert_eq!(d.read_back(desc.buffer.unwrap(), 0, 64), bytes);
        // Typed alias: texel view only because R32_UINT supports UNIFORM_TEXEL_BUFFER.
        let texel = unsafe { owner.typed_buffer_view(&gpu, 0x1000) }.unwrap();
        assert!(texel.is_some());
        assert_eq!(unsafe { owner.typed_buffer_view(&gpu, 0x1000) }.unwrap(), texel);
        // A bind on a bound address re-creates the alias (the old one is retired, new generation).
        let again = unsafe { owner.bind(&gpu, 0x1000, 0x2000, &obj, plan, &bytes) }.unwrap();
        assert!(again.generation > desc.generation);
        // A leased alias cannot retire, and cannot be re-created.
        owner.retain(0x1000).unwrap();
        assert!(unsafe { owner.retire(Some(&gpu), 0x1000) }.is_err());
        assert!(unsafe { owner.bind(&gpu, 0x1000, 0x2000, &obj, plan, &bytes) }.is_err());
        owner.release(0x1000).unwrap();
        assert!(owner.release(0x1000).is_err());
        // Refresh keeps the same buffer and length.
        let changed: Vec<u8> = bytes.iter().map(|b| b ^ 0xFF).collect();
        unsafe { owner.refresh(0x2000, &changed) }.unwrap();
        assert_eq!(d.read_back(again.buffer.unwrap(), 0, 64), changed);
        assert!(unsafe { owner.refresh(0x2000, &changed[..8]) }.is_err());
        // Alias retired before the root; unknown auxiliaries are not ours.
        assert!(!unsafe { owner.retire(Some(&gpu), 0xdead) }.unwrap());
        assert!(unsafe { owner.retire(Some(&gpu), 0x1000) }.unwrap());
        assert!(owner.roots.is_empty() && owner.views.is_empty());
    }

    #[test]
    fn device_large_raw_view_is_a_storage_range_not_a_texel_view() {
        let d = Device0::new();
        let gpu = d.gpu();
        let bytes = vec![7u8; 1 << 20];
        let obj = object(1 << 18, 4, 0x1380, bytes.as_ptr() as usize);
        let plan = with_tables(|t| plan_buffer_view(&obj, [0, 0, 0], t)).unwrap().unwrap();
        let mut owner = ViewOwner::new(1);
        let desc = unsafe { owner.bind(&gpu, 0x10, 0x20, &obj, plan, &bytes) }.unwrap();
        assert_eq!((desc.range, desc.format, desc.layout), (1 << 20, None, Layout::Raw));
        let seen = d.read_back(desc.buffer.unwrap(), 0, 1 << 20);
        assert!(seen.iter().all(|&b| b == 7));
        assert_eq!(unsafe { owner.typed_buffer_view(&gpu, 0x10) }.unwrap(), None);
        // Two aliases share the root; it dies with the last one.
        let range = plan_range_view(&obj, [4, 4, 0]).unwrap();
        owner.bind_second_alias_for_test(&gpu, 0x30, 0x20, &obj, range);
        unsafe { owner.retire(None, 0x10) }.unwrap();
        assert_eq!(owner.roots.len(), 1);
        unsafe { owner.retire(None, 0x30) }.unwrap();
        assert!(owner.roots.is_empty());
    }

    /// w2-15: the 02C1D030 seeded shell reaches the shared count/stride cut by its exact return word only.
    #[test]
    fn w2_15_seeded_shell_is_a_count_store_row() {
        assert_eq!(count_store_shape(sv_core::sym!("CountStoreDeferredC11Constant48Return"), None), Some((Some(48), 16, 0x104, 0x1601)));
        assert_eq!(count_store_shape(sv_core::sym!("CountStoreDeferredC11Constant48Return"), Some(sv_core::sym!("CountStoreSurfaceBaseVerticesWrapperReturn"))), None);
        assert_eq!(count_store_shape(sv_core::sym!("Row180PostdrainAnchorsAnchor35"), None), None);
        assert_eq!(count_store_shape(sv_core::sym!("PrimMiscSite02C1D1A1"), None), None);
    }

    /// w2b: `02C20B90` seeds its 128 x 16 constant shell through the shared count/stride cut.
    #[test]
    fn w2b_zero_seeded_constant_shell_is_a_count_store_row() {
        assert_eq!(count_store_shape(sv_core::sym!("CountStoreDeferredTiledModeTwoConstant128Return"), None), Some((Some(128), 16, 0x104, 0x1601)));
        assert_eq!(count_store_shape(sv_core::sym!("CountStoreDeferredTiledModeTwoConstant128Return"), Some(sv_core::sym!("CountStoreSurfaceBaseVerticesWrapperReturn"))), None);
        assert_eq!(count_store_shape(sv_core::sym!("Row180PostdrainAnchorsAnchor34"), None), None);
        assert_eq!(sv_core::sym!("Row180PostdrainAnchorsAnchor34") + 5, sv_core::sym!("CountStoreDeferredTiledModeTwoConstant128Return"));
    }

    /// w2-15: `014C9990` rows served by the `014C9BB4` factory cut (every caller, no entry hook).
    /// `03305734` (return 0x0330_5739): 1700 x 4, kind 1, flags 0x108, tag 0x27, null source.
    /// `029939D7` (return 0x0299_39DC): 1 x 16, kind 0, flags 8, tag 0x2D, 16-byte copied seed (only
    /// when the luminance window owner replays its region; see `startup_luminance_resources`).
    #[test]
    fn w2_15_structured_factory_rows_plan_natively() {
        let raw = object(1700, 4, (0x27 << 7) | 5, 0x1000);
        let plan = with_tables(|t| plan_buffer_view(&raw, [0, 1700, 0], t)).unwrap().unwrap();
        assert_eq!(plan.layout, Layout::Raw);
        assert_eq!((plan.byte_offset, plan.byte_len, plan.stride), (0, 1700 * 4, 1));
        let one = object(1, 16, (0x2d << 7) | 4, 0x1000);
        let plan = with_tables(|t| plan_buffer_view(&one, [0, 1, 0], t)).unwrap().unwrap();
        assert_eq!(plan.layout, Layout::Structured);
        assert_eq!((plan.byte_offset, plan.byte_len, plan.stride), (0, 16, 16));
    }

    impl ViewOwner {
        fn bind_second_alias_for_test(&mut self, gpu: &Gpu<'_>, aux: usize, obj_addr: usize, obj: &Object, plan: Plan) {
            let bytes = backing_slice(obj, None).unwrap();
            unsafe { self.bind(gpu, aux, obj_addr, obj, plan, bytes) }.unwrap();
        }
    }
}

// ---- w2-09: wave-2 census pin ----
// * `02997A77 -> 02C1F370` (return `0x0299_7A7C`): admitted by `count_store_shape` above.
// * `0401538A -> 014C9990` (return `0x0401_538F`, `040152E0 -> 04015320`, structured `0x20000 x 4`,
//   R8D 8 = flag-8 embedded view, kind 0x2A, prior `[0B3F3DC0]`): no entry hook, by design. The CPU
//   object/backing half stays stock; its embedded view is the `014C9BB4` factory cut
//   (`skylinevice_prim_misc_bind_structured_factory`, every caller), and the following sampled alias
//   (`040153BC`) is the row-180 C08 post arm (`startup_row180_c08_post`, return `040153C1`).
#[cfg(test)]
mod w2_09_census {
    #[test]
    fn w2_09_water_record_is_a_count_store() {
        assert_eq!(super::count_store_shape(sv_core::sym!("CountStoreWaterStaticRecordReturn"), None), Some((Some(25), 16, 0x104, 0x1601)));
        // 25 x 16 = the 0x190-byte span the caller hands in R8+8.
        assert_eq!(25 * 16, 0x190);
        assert_eq!(super::count_store_shape(sv_core::sym!("CountStoreWaterStaticRecordReturn"), Some(sv_core::sym!("CountStoreSurfaceBaseVerticesWrapperReturn"))), None);
    }
}
// ---- end w2-09 ----
