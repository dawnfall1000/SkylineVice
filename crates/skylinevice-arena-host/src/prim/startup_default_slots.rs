//! r53-z1: one native owner for the engine's 21 sampled default-texture slots and for every
//! stock reader of `(T# address - [0E7911F8]) >> 5` (ELF VAs; PE RVA = VA + 0x10000).
//!
//! Stock (docs/ps5-startup-default-textures.md, retail ELF): `01BC4120` constructs each default
//! through `01BC7E10(key, desc, 0, 2, source, usage 8)`. Usage bit 8 makes a 128-byte object: a
//! 96-byte backing (vtable `0A398C50`, refcount word `+0x46`) whose `+0x28` points at the
//! embedded sampled view at `+0x60`; the view's `+0x18` is the console T# address inside the
//! descriptor heap based at `[0E7911F8]`. 808 rip-relative reads of the slots and 233 reads of
//! the heap base (target/census/r53-default-slot-refs.json) all consume that one object shape:
//! null tests, `[[slot]+28h]+18h` descriptor-index arithmetic (`sub; shr 5`, e.g. `014C42AA`),
//! bind setters that borrow `[slot]+28h` (e.g. `0092A310`), and refcount release (`00C87990`).
//!
//! Native: `skylinevice_publish_default_texture` keeps uploading the Vulkan image (one owner,
//! `ArchiveStartup::composition.default_textures`). This module then publishes the stock CPU
//! shape of the same constructor call through the image-family registry
//! ([`tex::register_borrowed_inline_backing`]): the backing and inline view are real engine-heap
//! objects with the stock field values, and the view's `+0x18` is a registry token, never a
//! console descriptor. Every stock reader therefore keeps its own control flow; the heap index
//! it computes is a CPU dword that native binders resolve back to the exact view with
//! [`resolve_heap_index`]. No console descriptor word, heap slot, or GPU address is fabricated,
//! and the stock pool / descriptor heap is never touched.
//!
//! Failure stays stock-shaped: if the engine allocator or the registry refuses an input, the
//! slot stays null exactly as before this owner existed, and the refusal is logged.

use crate::startup_default_textures::DefaultTexture;
use crate::startup_prim_texfamily as tex;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::{Arc, Mutex};

const PE_SHIFT: usize = 0x10000;
/// `[0E7911F8]`: console descriptor heap base (null on PC; the stock arithmetic still subtracts it).
pub(crate) const HEAP_BASE: usize = 0x0E79_11F8;
/// Stock object layout used by every reader.
pub(crate) const BACKING_INLINE_VIEW: usize = 0x28;
pub(crate) const VIEW_DESCRIPTOR: usize = 0x18;
pub(crate) const SLOT_COUNT: usize = 21;

#[derive(Clone, Copy)]
struct Published {
    /// Slot ELF VA (no PE shift).
    slot: u32,
    backing: usize,
}

struct SlotState {
    image: usize,
    published: Vec<Published>,
}

static SLOTS: Mutex<Option<SlotState>> = Mutex::new(None);

unsafe fn guest<T: Copy>(image: usize, elf: usize) -> T {
    unsafe { ((image + PE_SHIFT + elf) as *const T).read_unaligned() }
}

/// The stock dword every heap-index reader computes from a view record (`014C42AE..42B9`).
pub(crate) fn stock_heap_index(descriptor: usize, heap_base: usize) -> u32 {
    (descriptor.wrapping_sub(heap_base) >> 5) as u32
}

/// Inputs of one stock `01BC7E10` default call, as the arena thunk hands them over.
pub(crate) struct DefaultCall {
    pub key: u64,
    pub descriptor: usize,
    pub reuse: u32,
    pub mode: u32,
    pub source: usize,
    pub usage: u32,
    /// Original outgoing stack arguments `[rsp+0,+8,+0x10,+0x18]`.
    pub outgoing: [usize; 4],
}

/// Publish the stock object for sampled default `slot_elf` (`SAMPLED_DEFAULTS[i].guest_slot` minus
/// the PE shift) after the native upload completed. Writes the guest slot exactly as the NOPed
/// stock store at `01BC4487..` would have. Returns the backing address.
///
/// # Safety
/// `image` is the live title image; the call inputs are the guarded live stock arguments.
pub(crate) unsafe fn publish_default_slot(
    image: usize,
    slot_elf: u32,
    call: &DefaultCall,
    texture: &Arc<DefaultTexture>,
    format: vk::Format,
    extent: vk::Extent3D,
    layers: u32,
) -> Result<usize> {
    ensure!(image != 0, "missing image");
    let cell = image + PE_SHIFT + slot_elf as usize;
    ensure!(
        unsafe { (cell as *const u64).read_unaligned() } == 0,
        "default slot {slot_elf:#x} already published"
    );
    let mut guard = SLOTS
        .lock()
        .map_err(|_| anyhow::anyhow!("default slot owner poisoned"))?;
    let state = guard.get_or_insert_with(|| SlotState {
        image,
        published: Vec::new(),
    });
    if state.image != image {
        ensure!(
            state.published.is_empty(),
            "default slots already belong to image {:#x}",
            state.image
        );
        state.image = image;
    }
    ensure!(
        state.published.iter().all(|p| p.slot != slot_elf) && state.published.len() < SLOT_COUNT,
        "duplicate default slot {slot_elf:#x}"
    );
    let keep: Arc<dyn Send + Sync> = texture.clone();
    let backing = unsafe {
        tex::register_borrowed_inline_backing(
            image,
            tex::InlineBackingArgs {
                tag: call.key as usize,
                desc: call.descriptor,
                a3: call.reuse as u8,
                flags: call.usage,
                init_a5: call.outgoing[0] as u8,
                plus76: call.mode as u16,
                clear: call.outgoing[1],
                cfg: call.source,
                ptr32: call.outgoing[2],
                existing: call.outgoing[3],
            },
            tex::BorrowedImage {
                dev: texture.device().clone(),
                image: texture.image(),
                view: texture.sampled_view(),
                format,
                extent,
                layers,
                usage: vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST,
                keep,
            },
        )
    }
    .with_context(|| format!("default slot {slot_elf:#x} key {:016x}", call.key))?;
    unsafe { (cell as *mut u64).write_unaligned(backing as u64) };
    state.published.push(Published {
        slot: slot_elf,
        backing,
    });
    Ok(backing)
}

/// True when `backing` is the object this owner published into `slot_elf` for `image`.
/// Existing owners that treated a null slot as "native" accept this as native too.
pub(crate) fn is_default_backing(image: usize, slot_elf: u32, backing: usize) -> bool {
    backing != 0
        && SLOTS.lock().ok().is_some_and(|guard| {
            guard.as_ref().is_some_and(|state| {
                state.image == image
                    && state
                        .published
                        .iter()
                        .any(|p| p.slot == slot_elf && p.backing == backing)
            })
        })
        && tex::resolve_backing(image, backing).is_some()
}

/// Slot ELF VA of a published default backing (any slot), if `backing` is one.
pub(crate) fn default_slot_of(image: usize, backing: usize) -> Option<u32> {
    let guard = SLOTS.lock().ok()?;
    let state = guard.as_ref()?;
    (state.image == image)
        .then(|| {
            state
                .published
                .iter()
                .find(|p| p.backing == backing)
                .map(|p| p.slot)
        })
        .flatten()
}

/// Number of slots published for `image`.
pub(crate) fn published_count(image: usize) -> usize {
    SLOTS
        .lock()
        .ok()
        .and_then(|guard| {
            guard
                .as_ref()
                .filter(|s| s.image == image)
                .map(|s| s.published.len())
        })
        .unwrap_or(0)
}

/// Write the stock tail publications of `01BC4DA3..4E50` from the published objects: the 1D
/// default's inline view pointer (qword) and six heap-index dwords computed with the stock
/// arithmetic. `pairs` is `(backing slot, consumer cell, is_view_pointer)` in stock order. Cells
/// stay zero (unchanged) when a backing is not this owner's.
///
/// # Safety
/// `image` is the live title image.
pub(crate) unsafe fn publish_tail_consumers(
    image: usize,
    pairs: &[(u32, u32, bool)],
) -> Result<usize> {
    let heap_base: usize = unsafe { guest(image, HEAP_BASE) };
    let mut written = 0;
    for &(slot, consumer, pointer) in pairs {
        let backing: usize = unsafe { guest(image, slot as usize) };
        if !is_default_backing(image, slot, backing) {
            continue;
        }
        let view: usize =
            unsafe { ((backing + BACKING_INLINE_VIEW) as *const usize).read_unaligned() };
        ensure!(
            view == backing + 0x60,
            "default slot {slot:#x} lost its inline view"
        );
        let cell = image + PE_SHIFT + consumer as usize;
        if pointer {
            unsafe { (cell as *mut u64).write_unaligned(view as u64) };
        } else {
            let descriptor: usize =
                unsafe { ((view + VIEW_DESCRIPTOR) as *const usize).read_unaligned() };
            ensure!(
                tex::is_token(descriptor),
                "default slot {slot:#x} view has no registry token"
            );
            unsafe { (cell as *mut u32).write_unaligned(stock_heap_index(descriptor, heap_base)) };
        }
        written += 1;
    }
    Ok(written)
}

/// What a stock heap-index dword names, for native binders (bind builders, constant-block owners).
#[derive(Clone)]
pub(crate) struct HeapIndexTarget {
    pub record: usize,
    pub backing: usize,
    pub token: usize,
    pub role: tex::Role,
    pub view: vk::ImageView,
    pub image: Arc<tex::NativeImage>,
    pub range: vk::ImageSubresourceRange,
    /// `Some(slot ELF VA)` when the view belongs to an engine default slot.
    pub default_slot: Option<u32>,
}

/// Resolve the dword a stock reader computed as `([view+18h] - [0E7911F8]) >> 5` back to the
/// registry view it came from. Exact inverse of the stock arithmetic over live tokens of `image`
/// (tokens are 16-aligned and 48 bytes, so at most one live token maps to an index unless the
/// 32-bit truncation aliases two distant tokens; that is refused, never guessed).
pub(crate) fn resolve_heap_index(image: usize, index: u32) -> Option<HeapIndexTarget> {
    resolve_descriptor_index(image, index, HEAP_BASE, 5)
}

/// Second heap form of the range-checked readers (`00DC746B`, `0148C140`): when the descriptor
/// address lies outside `[[0E7911F8], +[0E3840F8]*32]` they compute `(addr - [0E7911A0]) >> 4`.
pub(crate) const HEAP_BASE_16: usize = 0x0E79_11A0;

/// Generic inverse of `(addr - [base_cell]) >> shift` (shift 5 or 4) over live registry tokens.
pub(crate) fn resolve_descriptor_index(
    image: usize,
    index: u32,
    base_cell: usize,
    shift: u32,
) -> Option<HeapIndexTarget> {
    if !matches!(shift, 4 | 5) {
        return None;
    }
    let heap_base: usize = unsafe { guest(image, base_cell) };
    let hits = tex::records_with_token(image, |token| {
        (token.wrapping_sub(heap_base) >> shift) as u32 == index
    });
    let [(hit_record, token)] = hits.as_slice() else {
        if hits.len() > 1 {
            eprintln!(
                "SkylineVice heap index {index:#x}: {} live tokens alias; refused",
                hits.len()
            );
        }
        return None;
    };
    let (image_base, record, backing, role, view, img, range) = tex::resolve_token(*token)?;
    (image_base == image)
        .then(|| HeapIndexTarget {
            record,
            backing,
            token: *token,
            role,
            view,
            image: img,
            range,
            default_slot: default_slot_of(image, backing),
        })
        .filter(|t| t.record == *hit_record)
}

/// Forget published objects (renderer/device teardown). The engine teardown `084E5565..57E5`
/// releases the CPU objects through `00C87990`; the registry retires them with the image family.
pub(crate) fn retire(image: usize) {
    if let Ok(mut guard) = SLOTS.lock() {
        if guard.as_ref().is_some_and(|s| s.image == image) {
            *guard = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stock_index_matches_014c42ae() {
        // mov rdx,[rax+18h]; sub rdx,rcx; shr rdx,5; mov [rbx+0Ch],edx
        assert_eq!(stock_heap_index(0x1000, 0), 0x80);
        assert_eq!(stock_heap_index(0x10_0000_0020, 0x10_0000_0000), 1);
        assert_eq!(
            stock_heap_index(0xfc_0147_d4b0, 0),
            (0xfc_0147_d4b0usize >> 5) as u32
        );
    }
}
