//! Row 181's two immutable authored UINT16 index buffers. The title still
//! assembles both sources and publishes their scalar counts.
//!
//! r39-f1: a native root also gets a CPU index object, which the producer
//! returns in place of the stock shell from 02C16D50. Its layout matches the
//! shell that 02C1F370 initializes: +08 count, +0C element word, +0E flags,
//! +10 kind. The console address +18 stays null, and so does the vtable,
//! because no stock destructor may free a host object. The title stores the
//! object in its own slot (02C170FC / 02C17180). The readers 06424BB2,
//! 062FA395 and 062FA412 then replay stock and pass it to the shared
//! instanced indexed emitter 00300190 through ctx+124C8 (062FD0EF,
//! 06424BB9). The native 00300190 entry (startup_menu_emitters ->
//! startup_reader_draws::instanced_index_entry) resolves the object through
//! [`reader_resolver`]. The stock state flush 00129BB0 (00129E9C) reads only
//! the +0C element word.

use crate::{
    sched::renderer_banks::with_startup_row181_indices,
    startup_reader_chokes::{self as chokes, NativeBinding},
    vk_buffers::OwnedBuffer,
    startup_frame_commands::{FrameCommands, FrameGeneration},
    startup_guard_log::effect_bridge_result,
};
use anyhow::{Context, Result, ensure};
use ash::vk::{self, Handle};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, Weak},
};

#[path = "startup_row181_scattering.rs"]
pub(crate) mod scattering;

const PE_SHIFT: usize = 0x10000;
const STRIDE: u32 = 2;
const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const STOCK_NULL: u32 = 2;
const TRAP: u32 = 3;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u32)]
pub(crate) enum Row181Index {
    Indices36 = 0,
    Indices42 = 1,
}

struct Recipe {
    slot: usize,
    count: u32,

    fingerprint: u64,
}

impl Row181Index {
    fn decode(selector: u32) -> Result<Self> {
        match selector {
            0 => Ok(Self::Indices36),
            1 => Ok(Self::Indices42),
            _ => anyhow::bail!("unknown row 181 index selector {selector}"),
        }
    }

    fn recipe(self) -> Recipe {
        match self {
            // ELF 02C170EF: 09C8D0C0[32], 09C82F00[32], imm64 0x0006000700050005.
            Self::Indices36 => Recipe {
                slot: sv_core::sym!("g_Row181IndexRoot36"),
                count: 36,

                fingerprint: 0xbfc4_c307_30f6_b775,
            },
            // ELF 02C17169: 09C8F980[32], 09C8EFE0[32], 09AC0350[16], imm32 0x00060002.
            Self::Indices42 => Recipe {
                slot: sv_core::sym!("g_Row181IndexRoot42"),
                count: 42,

                fingerprint: 0xc8d0_e0ee_0ba4_f1b0,
            },
        }
    }
}

struct Publication {
    buffer: Arc<OwnedBuffer>,
    /// Guest-visible CPU index object (see module docs); never freed.
    object: usize,
    retired: bool,
}

// ---- CPU index object (layout from 02C16E4B..02C16E65 and 02C1F43B..02C1F497)
const OBJECT_BYTES: usize = 0x60; // stock shell is 0x40 (02C16D85); padded
const OBJECT_COUNT: usize = 0x08; // u32, 02C1F44D
const OBJECT_ELEMENT: usize = 0x0C; // u16, low 12 bits = element bytes (02C1F464)
const OBJECT_FLAGS: usize = 0x0E; // u16, producer flags r8 = 2 (02C1F481)
const OBJECT_KIND: usize = 0x10; // u16, 0x1600 for flags 2 (02C1F492); bit 2 = owns console memory
const OBJECT_KIND_INDEX: u16 = 0x1600;
const PRODUCER_FLAGS: u16 = 2;

#[repr(C, align(16))]
struct CpuIndexObject([u8; OBJECT_BYTES]);

/// Allocate the guest-visible CPU index object. It is intentionally leaked:
/// ctx+124C8 caches the pointer beyond retirement (the stock flush compares
/// it by identity and may read +0C), so no host lifetime can end it safely.
fn new_cpu_object(count: u32) -> usize {
    let mut bytes = [0u8; OBJECT_BYTES];
    bytes[OBJECT_COUNT..OBJECT_COUNT + 4].copy_from_slice(&count.to_le_bytes());
    bytes[OBJECT_ELEMENT..OBJECT_ELEMENT + 2].copy_from_slice(&(STRIDE as u16).to_le_bytes());
    bytes[OBJECT_FLAGS..OBJECT_FLAGS + 2].copy_from_slice(&PRODUCER_FLAGS.to_le_bytes());
    bytes[OBJECT_KIND..OBJECT_KIND + 2].copy_from_slice(&OBJECT_KIND_INDEX.to_le_bytes());
    Box::leak(Box::new(CpuIndexObject(bytes))) as *mut CpuIndexObject as usize
}

/// Reader registry, keyed by (image, CPU object). It sits outside the renderer
/// pool lock because the reader draw path resolves bindings while it records.
/// Weak: renderer teardown (IndexOwners::clear) ends every lease.
struct ReaderEntry {
    image: usize,
    object: usize,
    selector: u32,
    buffer: Weak<OwnedBuffer>,
    byte_len: u64,
    max_vertex: u16,
    retired: bool,
}
static READERS: Mutex<Vec<ReaderEntry>> = Mutex::new(Vec::new());

fn maximum_index(bytes: &[u8]) -> Result<u16> {
    let words = bytes.chunks_exact(2);
    ensure!(words.remainder().is_empty(), "partial row 181 UINT16 index");
    words
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .max()
        .context("empty row 181 index source")
}

impl ReaderEntry {
    fn matches_proxy(&self, image: usize, object: usize, count: u32) -> bool {
        !self.retired
            && self.image == image
            && self.object == object
            && matches!((self.selector, count), (0, 36) | (1, 42))
            && self.byte_len == u64::from(count) * u64::from(STRIDE)
    }
}

/// 062FA395 and 062FA412 select distinct immutable index roots. Acquire the
/// index bounds and their lease under one registry lock before retirement.
pub(crate) fn proxy_index(
    image: usize,
    object: usize,
    count: u32,
) -> Result<(crate::startup_reader_draws::BufferSlice, u32)> {
    let readers = READERS.lock().ok().context("row 181 index registry poisoned")?;
    let entry = readers
        .iter()
        .find(|e| e.matches_proxy(image, object, count))
        .with_context(|| format!("no live row 181 proxy indices for {object:#x}, count {count}"))?;
    let buffer = entry.buffer.upgrade().context("expired row 181 proxy indices")?;
    ensure!(buffer.size() == entry.byte_len, "row 181 proxy index size changed");
    let slice = crate::startup_reader_draws::BufferSlice {
        buffer: buffer.handle(),
        offset: 0,
        range: entry.byte_len,
        lease: buffer,
    };
    Ok((slice, u32::from(entry.max_vertex)))
}

#[cfg(test)]
mod proxy_index_tests {
    use super::*;

    #[test]
    fn maximum_uses_little_endian_words() -> Result<()> {
        assert_eq!(maximum_index(&[0xff, 0, 1, 1, 0, 1])?, 257);
        assert!(maximum_index(&[]).is_err());
        assert!(maximum_index(&[1, 0, 2]).is_err());
        Ok(())
    }

    #[test]
    fn proxy_indices_require_exact_live_publication() {
        let mut entry = ReaderEntry {
            image: 1,
            object: 2,
            selector: 0,
            buffer: Weak::new(),
            byte_len: 72,
            max_vertex: 7,
            retired: false,
        };
        assert!(entry.matches_proxy(1, 2, 36));
        assert!(!entry.matches_proxy(3, 2, 36));
        assert!(!entry.matches_proxy(1, 3, 36));
        entry.byte_len = 84;
        assert!(!entry.matches_proxy(1, 2, 36));
        assert!(!entry.matches_proxy(1, 2, 42));
        entry.selector = 1;
        assert!(entry.matches_proxy(1, 2, 42));
        entry.retired = true;
        assert!(!entry.matches_proxy(1, 2, 42));
    }
}

/// `startup_reader_chokes` resolver for the native CPU index objects. A
/// retired root resolves to nothing; the generic probe then reports its null
/// +18 as unresolved, so the draw stops instead of using a retired root.
pub(crate) fn reader_resolver(image: usize, record: usize) -> Option<NativeBinding> {
    let readers = READERS.lock().ok()?;
    let entry = readers
        .iter()
        .find(|e| e.image == image && e.object == record && !e.retired)?;
    let buffer = entry.buffer.upgrade()?;
    Some(NativeBinding::Buffer {
        owner: if entry.selector == 0 { "row181 indices 36" } else { "row181 indices 42" },
        buffer: buffer.handle(),
        offset: 0,
        range: entry.byte_len,
        shader_offset: 0,
        element_stride: Some(2),
        format: Some(vk::Format::R16_UINT),
        lease: buffer as chokes::Lease,
    })
}

// ---- deferred_tiled light-proxy draws (062FCD80 <- 062FA3B4/D8/FC/424)
/// Root record 062FA06D: [+0] retained effect, [+8] runtime technique byte.
static DEFERRED_TILED_ROOT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row181IndicesGlobal0B3EFA88"));
static DEFERRED_TILED_TECHNIQUE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row181IndicesGlobal0B3EFA90"));
/// TiledPixelTechnique variations (local FXDB, archive 0x40000). 062FA3B4 /
/// 062FA3D8 / 062FA3FC / 062FA424 select 1 / 5 / 7 / 3: the conservative
/// point, capsule and quad proxies over root 36 and the spot proxy over root 42.
const LIGHT_PROXIES: [(&str, &str); 9] = [
    ("vs_point_light_proxy", "ps_light_proxy"),
    ("vs_point_light_proxy_conservative", "ps_light_proxy_conservative"),
    ("vs_spot_light_proxy", "ps_light_proxy"),
    ("vs_spot_light_proxy_conservative", "ps_light_proxy_conservative"),
    ("vs_capsule_light_proxy", "ps_light_proxy"),
    ("vs_capsule_light_proxy_conservative", "ps_light_proxy_conservative"),
    ("vs_quad_light_proxy", "ps_light_proxy"),
    ("vs_quad_light_proxy_conservative", "ps_light_proxy_conservative"),
    ("vs_portal_volume", "ps_portal_volume"),
];

/// Typed stop until the upstream deferred_tiled producer supplies exact
/// attachments, bindings, and ordered recording to the sv-shader backend.
/// Returns Ok(None) for every other pass.
fn light_proxy_provider(
    request: &crate::startup_reader_draws::PipelineRequest<'_>,
    _device: &ash::Device,
) -> Result<Option<crate::startup_reader_draws::NativePipeline>> {
    let base = request.image + PE_SHIFT;
    // SAFETY: the reader draw path supplies the live mapped title image;
    // both cells are plain CPU fields of the deferred_tiled root record.
    let (effect, technique) = unsafe {
        (
            (base + (*DEFERRED_TILED_ROOT)) as *const usize,
            (base + (*DEFERRED_TILED_TECHNIQUE)) as *const u8,
        )
    };
    let (effect, technique) = unsafe { (effect.read_unaligned(), technique.read_unaligned()) };
    for (variation, (vs, ps)) in LIGHT_PROXIES.iter().enumerate() {
        // SAFETY: pointer identity walk of the retained effect, as 011DE090.
        if unsafe {
            crate::startup_reader_draws::bound_pass_is(effect, usize::from(technique), variation, request.pass)
        } {
            anyhow::bail!(
                "deferred_tiled TiledPixelTechnique variation {variation} ({vs} + {ps}, {:?}): \
                 missing upstream native raster/resource binding for the sv-shader backend",
                request.call
            );
        }
    }
    Ok(None)
}

fn set_reader_retired(image: usize, object: usize) -> Result<()> {
    let mut readers = READERS.lock().ok().context("row 181 index reader registry poisoned")?;
    for entry in readers.iter_mut().filter(|e| e.image == image && e.object == object) {
        entry.retired = true;
    }
    Ok(())
}

/// # Safety
/// `image` must be the pinned mapped PE with the selected pointer slot readable.
unsafe fn guest_slot(image: usize, recipe: &Recipe) -> Result<usize> {
    ensure!(image != 0, "missing row 181 title image");
    let slot = image
        .checked_add(PE_SHIFT + recipe.slot)
        .context("row 181 slot address overflow")?;
    // SAFETY: the bridge supplies a live mapped title image for the selected slot.
    Ok(unsafe { (slot as *const usize).read_unaligned() })
}

#[derive(Default)]
pub(crate) struct IndexOwners {
    roots: BTreeMap<(usize, Row181Index), Publication>,
    // Replacing a retired root must not free a backing still used by the GPU.
    superseded: Vec<Arc<OwnedBuffer>>,
}

impl IndexOwners {
    pub(crate) fn is_empty(&self) -> bool {
        self.roots.is_empty() && self.superseded.is_empty()
    }

    /// Clear at renderer teardown, after GPU idle and before device destruction.
    pub(crate) fn clear(&mut self) {
        self.roots.clear();
        self.superseded.clear();
    }
}

pub(crate) struct Row181IndexLease {
    buffer: Arc<OwnedBuffer>,
    pub(crate) index_count: u32,
}

impl Row181IndexLease {
    /// Bind at offset zero, using `vk::IndexType::UINT16`.
    pub(crate) fn buffer(&self) -> vk::Buffer {
        self.buffer.handle()
    }

    /// Keep the backing alive through abort or submission fence completion.
    pub(crate) fn retain_for_recording(
        &self,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
    ) -> Result<()> {
        commands.retain(frame, Arc::clone(&self.buffer) as Arc<dyn Send + Sync>)
    }
}

/// # Safety
/// `image` must be the pinned mapped PE with the selected pointer slot readable.
unsafe fn require_empty_guest_slot(image: usize, recipe: &Recipe) -> Result<()> {
    let guest = unsafe { guest_slot(image, recipe)? };
    ensure!(guest == 0, "row 181 index guest slot is already occupied");
    Ok(())
}

/// # Safety
/// As [`require_empty_guest_slot`]; the bridge serializes the slot writers.
/// Clears the guest slot that holds this root's CPU object. Native retirement
/// skips the stock destructor and its clear store (0699EE9D / 0699EEBA).
unsafe fn clear_guest_slot(image: usize, recipe: &Recipe, object: usize) -> Result<()> {
    let guest = unsafe { guest_slot(image, recipe)? };
    if guest == 0 {
        return Ok(());
    }
    ensure!(
        guest == object,
        "row 181 index guest slot holds {guest:#x}, not the native CPU object {object:#x}"
    );
    let slot = image + PE_SHIFT + recipe.slot;
    // SAFETY: same live slot as read above; the bridge serializes its writers.
    unsafe { (slot as *mut usize).write_unaligned(0) };
    Ok(())
}

fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)
    })
}

/// # Safety
/// Only the byte-checked producer cuts (ELF 02C170EF / 02C17169) may call this.
/// `image` is the live mapped PE; `source` must be the initialized original
/// stack payload readable for `byte_len` bytes for this call. The bridge
/// checks the stock descriptor and arguments and serializes guest slot writers.
/// Returns 0 to replay stock, 1 for a native publication, 2 for a handled
/// stock-null failure (no new publication), or 3 to trap. On 2 the bridge
/// returns RAX=0 to the original continuation. On 1 it returns the CPU index
/// object from [`skylinevice_row181_index_object`], which carries no Vulkan
/// handle and no console address.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row181_indices(
    image: usize,
    selector: u32,
    source: *const u8,
    count: u32,
    stride: u32,
    byte_len: u32,
) -> u32 {
    effect_bridge_result("row 181 index upload", || {
        let kind = Row181Index::decode(selector)?;
        let recipe = kind.recipe();
        ensure!(
            count == recipe.count && stride == STRIDE && byte_len == recipe.count * STRIDE,
            "row 181 index shape changed: selector {selector}, count {count}, stride {stride}, bytes {byte_len}"
        );
        ensure!(image != 0, "missing row 181 title image");
        let len = byte_len as usize;
        ensure!(
            !source.is_null() && source.addr().checked_add(len).is_some(),
            "invalid row 181 index source span"
        );
        Ok(with_startup_row181_indices(|instance, physical, device, owners| {
            // SAFETY: the bridge supplies the mapped PE and readable payload,
            // and serializes against the title's slot writers.
            unsafe { require_empty_guest_slot(image, &recipe)? };
            let bytes = unsafe { std::slice::from_raw_parts(source, len) };
            let hash = fingerprint(bytes);
            ensure!(
                hash == recipe.fingerprint,
                "row 181 index input {selector} fingerprint {hash:016x} != {:016x}",
                recipe.fingerprint
            );
            let max_vertex = maximum_index(bytes)?;
            let key = (image, kind);
            ensure!(
                owners.roots.get(&key).is_none_or(|root| root.retired),
                "duplicate live row 181 index publication for image {image:#x}, selector {selector}"
            );
            let upload = || -> Result<OwnedBuffer> {
                // SAFETY: this is the live startup physical/logical device;
                // the new buffer has not yet been published or submitted.
                unsafe {
                    let memory = instance.get_physical_device_memory_properties(physical);
                    let mut buffer = OwnedBuffer::allocate(
                        device,
                        &memory,
                        u64::from(byte_len),
                        vk::BufferUsageFlags::INDEX_BUFFER,
                        vk::MemoryPropertyFlags::HOST_VISIBLE,
                    )?;
                    buffer.write_full(bytes)?;
                    Ok(buffer)
                }
            };
            let buffer = match upload() {
                Ok(buffer) => buffer,
                Err(error)
                    if matches!(
                        error.downcast_ref::<vk::Result>().copied(),
                        Some(
                            vk::Result::ERROR_OUT_OF_HOST_MEMORY
                                | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                                | vk::Result::ERROR_TOO_MANY_OBJECTS
                                | vk::Result::ERROR_MEMORY_MAP_FAILED
                        )
                    ) =>
                {
                    eprintln!(
                        "SkylineVice row 181 index {selector} image {image:#x}: allocation/upload failed: {error:#}"
                    );
                    return Ok(STOCK_NULL);
                }
                Err(error) => return Err(error),
            };
            let handle = buffer.handle().as_raw();
            let buffer = Arc::new(buffer);
            let object = new_cpu_object(count);
            {
                let mut readers = READERS
                    .lock()
                    .ok()
                    .context("row 181 index reader registry poisoned")?;
                readers.push(ReaderEntry {
                    image,
                    object,
                    selector,
                    buffer: Arc::downgrade(&buffer),
                    byte_len: u64::from(byte_len),
                    max_vertex,
                    retired: false,
                });
            }
            // Idempotent; the reader draw path resolves the CPU object by identity.
            chokes::register_resolver(reader_resolver)?;
            // Typed stop naming the unlowered light-proxy pipeline (r39-f1).
            crate::startup_reader_draws::register_pipeline_provider(light_proxy_provider)?;
            if let Some(previous) = owners.roots.insert(
                key,
                Publication {
                    buffer,
                    object,
                    retired: false,
                },
            ) {
                owners.superseded.push(previous.buffer);
            }
            eprintln!(
                "SkylineVice row 181 index {selector} image {image:#x}: published VkBuffer={handle:#x}, {count}x{stride}, FNV1a {hash:016x}, CPU object {object:#x}"
            );
            Ok(NATIVE)
        })?
        .unwrap_or(STOCK))
    })
    .unwrap_or(TRAP)
}

/// # Safety
/// Only the producer bridge calls this, right after `prepare` returned 1, with
/// the same image and selector. Returns the live root's CPU index object for
/// the bridge to hand back in RAX, which the title stores in its slot. Returns
/// 0 (the bridge traps) if there is no live root.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row181_index_object(image: usize, selector: u32) -> usize {
    let result = (|| -> Result<usize> {
        let kind = Row181Index::decode(selector)?;
        ensure!(image != 0, "missing row 181 title image");
        Ok(with_startup_row181_indices(|_, _, _, owners| {
            Ok(owners
                .roots
                .get(&(image, kind))
                .filter(|root| !root.retired)
                .map_or(0, |root| root.object))
        })?
        .unwrap_or(0))
    })();
    match result {
        Ok(object) => {
            if object == 0 {
                eprintln!("SkylineVice row 181 index {selector}: no live native root after publication");
            }
            object
        }
        Err(error) => {
            eprintln!("SkylineVice row 181 index object {selector}: {error:#}");
            0
        }
    }
}

/// Reader admission for 06424BB2 (bind cache, root 36), 062FA395 (three
/// 062FCD80 light-proxy draws, root 36) and 062FA412 (fourth draw, root 42),
/// all in the per-frame deferred_tiled job 062F6D30 (frame job 0369E590).
/// 0 = replay stock: there is no native root, or the guest slot holds the live
/// root's CPU object, which the native 00300190 entry resolves. Nonzero = the
/// bridge traps: the root is retired, or the slot no longer holds its object.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row181_indices_status(image: usize, selector: u32) -> u32 {
    effect_bridge_result("guard row 181 index consumer", || {
        let kind = Row181Index::decode(selector)?;
        ensure!(image != 0, "missing row 181 title image");
        Ok(with_startup_row181_indices(|_, _, _, owners| {
            let Some(root) = owners.roots.get(&(image, kind)) else {
                return Ok(STOCK);
            };
            // SAFETY: the bridge supplies the live mapped title image.
            let guest = unsafe { guest_slot(image, &kind.recipe())? };
            if !root.retired && guest == root.object {
                return Ok(STOCK);
            }
            eprintln!(
                "SkylineVice row 181 index consumer refused: selector {selector} native root (retired={}) \
                 CPU object {:#x}, guest slot {guest:#x}; reader 06424BB2 / 062FA395 / 062FA412",
                root.retired, root.object
            );
            Ok(NATIVE)
        })?
        .unwrap_or(STOCK))
    })
    .unwrap_or(TRAP)
}

/// # Safety
/// The stock retirement cuts (ELF 0699EE8B / 0699EEA8) supply their live mapped
/// PE and selector 0 / 1 and serialize the corresponding guest slot writers.
/// Return 0 to replay stock, 1 for native ownership (including already
/// retired), or 3 to trap. Retired roots stay recognizable and their backing
/// stays alive until renderer teardown, even if the root is recreated.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_row181_indices(
    image: usize,
    selector: u32,
) -> u32 {
    effect_bridge_result("row 181 index retire", || {
        let kind = Row181Index::decode(selector)?;
        ensure!(image != 0, "missing row 181 title image");
        Ok(with_startup_row181_indices(|_, _, _, owners| {
            let Some(root) = owners.roots.get_mut(&(image, kind)) else {
                return Ok(STOCK);
            };
            // SAFETY: the bridge supplies and serializes the original live title slot.
            // The slot holds the CPU object (or is already clear); clear it as the
            // skipped stock store at 0699EE9D / 0699EEBA would.
            unsafe { clear_guest_slot(image, &kind.recipe(), root.object)? };
            if !root.retired {
                set_reader_retired(image, root.object)?;
                root.retired = true;
                let handle = root.buffer.handle().as_raw();
                eprintln!(
                    "SkylineVice row 181 index {selector} image {image:#x}: retired VkBuffer={handle:#x}"
                );
            }
            Ok(NATIVE)
        })?
        .unwrap_or(STOCK))
    })
    .unwrap_or(TRAP)
}
