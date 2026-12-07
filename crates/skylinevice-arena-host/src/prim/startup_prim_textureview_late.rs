//! Late native views for retail `01BC9780` over a transient texture root that row 252
//! has already placed natively (ELF VA; PE RVA = VA + 0x10000).
//!
//! Gap closed (package r21-p1, sink `0E3D1F10`): callers such as `025D3DB9`, `0398B28C`
//! and `033E55CD` view a frame-graph transient (backing `+0x10 & 4 == 0`, tag-2 node in
//! `+0x30` with slot `+0x11 != 0xFF`, node `+0x10 != 1`). Stock leaves the descriptor
//! empty and queues a 0x40-byte node in `0E3D1F10[slot]`; the placement owner drains
//! that list once, so a view built after placement is never materialized.
//!
//! Contract (mirrors the raw-view late arm of `startup_prim_rawview`): the entry
//! classifies the call as LATE only when the root is placed natively
//! (`find_placed_transient(Guest{backing})` is an image) and the request is a lowered
//! color 2D recipe. The shim then runs the stock constructor as a subroutine, so the
//! guest record and the `0E3D1F10` queue keep stock lifetime and `08521AA0` teardown,
//! and calls `skylinevice_prim_textureview_late`, which publishes a storage image view
//! of the placed image keyed by `(image, guest view record)`. Guest `view+0x18` stays
//! null: no pool slot, no descriptor word. Readers use [`acquire`].
//! Unplaced roots, unsupported requests and non-transient roots replay stock unchanged.
//!
//! Role: `0E3D1F10` is the writable list (row 252 drains it with `ViewRole::Storage`);
//! the view is a STORAGE view and creation fails (record kept, no native view) when
//! the placed image lacks STORAGE usage. Nothing here is witnessed in a boot.

use crate::sched::row252_placement::{
    PlacedHandle, PlacedTransient, PlacedView, TransientKey, ViewRole,
    find_placed_transient, find_placed_view,
};
use crate::startup_reader_chokes::{ImageRole, Lease, NativeBinding};
use crate::startup_prim_rawview::{Schedule as RawSchedule, schedule};
use crate::startup_prim_textureview::{
    Backing, NativeView, Role, Schedule, Shape, create, normalize_kind,
};
use crate::vk_device::with_startup_device;
use crate::vk_formats::engine_format_to_vk;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

pub(crate) const STATUS_KEEP: u32 = 1;
pub(crate) const STATUS_STOP: u32 = 2;
// w2-01: failure after the stock deferred record/queue allocation.
const STATUS_NULL: u32 = 3;

struct LateView {
    backing: usize,
    generation: u64,
    native: Arc<NativeView>,
}

/// Leaf lock: never held across Vulkan, guest execution or another registry.
static VIEWS: Mutex<BTreeMap<(usize, usize), LateView>> = Mutex::new(BTreeMap::new());

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> isize;
    fn ReadProcessMemory(p: isize, a: *const u8, b: *mut u8, n: usize, r: *mut usize) -> i32;
}

fn read_guest<const N: usize>(address: usize) -> Result<[u8; N]> {
    ensure!(address != 0, "null guest pointer");
    let mut out = [0u8; N];
    let mut read = 0;
    // SAFETY: ReadProcessMemory validates readability; `out` is writable.
    let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), address as *const u8, out.as_mut_ptr(), N, &mut read) };
    ensure!(ok != 0 && read == N, "unreadable guest span {address:#x}");
    Ok(out)
}

/// The 14-byte image description copied to backing `+0x38` (texfamily `Desc` layout).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct BackingDesc {
    pub(crate) layers: u16,
    pub(crate) kind: u8,
    pub(crate) format: u8,
    pub(crate) samples: u8,
    pub(crate) mips: u8,
}

impl BackingDesc {
    pub(crate) fn from_bytes(b: &[u8; 0x0b]) -> Self {
        // b[0..] = backing+0x38: w(2) h(2) cnt(2) kind fmt tile samples mips
        Self { layers: u16::from_le_bytes([b[4], b[5]]), kind: b[6], format: b[7], samples: b[9], mips: b[10] }
    }
    fn read(backing: usize) -> Result<Self> {
        Ok(Self::from_bytes(&read_guest::<0x0b>(backing + 0x38)?))
    }
}

/// Match the CPU description to the actual color placement.
fn shape_for(
    desc: BackingDesc,
    placed_layers: u32,
    placed_mips: u32,
    placed_format: vk::Format,
    placed_depth: u32,
) -> Option<Shape> {
    let mapped = engine_format_to_vk(desc.format, 0)?;
    let layers = match desc.kind {
        1 if placed_depth == 1 && desc.samples <= 1 => desc.layers.max(1),
        // w2-01: 0424A7FA/A8FE/AB0C build kind-3 roots (Z at +4 in the
        // desc); 01BC9B26 infers a full-volume view (one Vulkan layer).
        3 if desc.samples == 0 && desc.layers != 0 && u32::from(desc.layers) == placed_depth => 1,
        _ => return None,
    };
    (desc.mips != 0
        && mapped.aspect == vk::ImageAspectFlags::COLOR
        && mapped.format == placed_format
        && u32::from(layers) == placed_layers
        && u32::from(desc.mips) == placed_mips)
        .then_some(Shape { engine_format: desc.format, mips: desc.mips, layers, force_array: false })
}

struct Candidate {
    shape: Shape,
    volume: bool,
    format: vk::Format,
    usage: vk::ImageUsageFlags,
    image: vk::Image,
    generation: u64,
    placed: crate::sched::row252_placement::PlacedTransient,
}

fn candidate(image: usize, backing: usize) -> Result<Option<Candidate>> {
    if image == 0 || backing == 0 {
        return Ok(None);
    }
    match schedule(backing)? {
        RawSchedule::Deferred { materialized: false, .. } => {}
        _ => return Ok(None),
    }
    let Some(placed) = find_placed_transient(image as *const u8, TransientKey::Guest { backing })? else {
        return Ok(None);
    };
    let PlacedHandle::Image { image: vk_image, format, layers, depth, mip_levels, usage, .. } = placed.handle else {
        return Ok(None);
    };
    let desc = BackingDesc::read(backing)?;
    let Some(shape) = shape_for(desc, layers, mip_levels, format, depth) else {
        return Ok(None);
    };
    ensure!(placed.generation != 0, "placement generation is zero");
    Ok(Some(Candidate {
        shape, volume: desc.kind == 3, format, usage, image: vk_image, generation: placed.generation, placed,
    }))
}

/// Entry classifier (called by `skylinevice_prim_textureview` for an unrouted backing).
/// True = LATE. Any error or unsupported recipe is "not mine": stock replays.
///
/// # Safety
/// `request` is the live 0x1C request of the stock call or null.
pub(crate) unsafe fn classify(image: usize, backing: usize, request: *mut [u8; 28], old: usize) -> Result<bool> {
    if request.is_null() {
        return Ok(false);
    }
    let Ok(Some(c)) = candidate(image, backing) else {
        return Ok(false);
    };
    let mut copy = unsafe { request.read_unaligned() };
    if normalize_kind(&mut copy, c.shape, Schedule::Deferred(0), c.volume).is_err() {
        return Ok(false);
    }
    // Stock reuses/rewrites `old`; its native range ends here and late republishes.
    if old != 0 {
        retire(image, old);
    }
    Ok(true)
}

/// After stock returned the guest view record: publish the native view beside it.
fn late(image: usize, view: usize, backing: usize, request_at: usize) -> Result<u32> {
    let Some(c) = candidate(image, backing)? else {
        return Ok(STATUS_KEEP); // placement vanished during stock: record stays stock
    };
    // Stock clamped the request in place; the dry run mirrors the entry's.
    let mut request = read_guest::<28>(request_at)?;
    let recipe = match normalize_kind(&mut request, c.shape, Schedule::Deferred(0), c.volume) {
        Ok(r) => r,
        Err(error) => {
            eprintln!("SkylineVice late texture view {view:#x}: {error:#}");
            return Ok(STATUS_KEEP);
        }
    };
    ensure!(
        u64::from_le_bytes(read_guest::<8>(view + 8)?) as usize == backing,
        "stock view record {view:#x} does not alias backing {backing:#x}"
    );
    let built = with_startup_device(|instance, physical, device| {
        create(
            instance,
            physical,
            device,
            Backing { image: c.image, format: c.format, usage: c.usage, shape: c.shape, lease: Arc::new(c.placed) },
            recipe,
            Role::Storage,
        )
    });
    match built {
        Ok(native) => {
            let replaced = VIEWS
                .lock()
                .map_err(|_| anyhow::anyhow!("late texture-view registry poisoned"))?
                .insert((image, view), LateView { backing, generation: c.generation, native });
            drop(replaced);
        }
        Err(error) if c.volume => {
            match error.downcast_ref::<vk::Result>().copied() {
                Some(vk::Result::ERROR_OUT_OF_HOST_MEMORY | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                    | vk::Result::ERROR_TOO_MANY_OBJECTS) => return Ok(STATUS_NULL),
                _ => return Err(error),
            }
        }
        Err(error) => eprintln!("SkylineVice late texture view {view:#x}: no native view: {error:#}"),
    }
    Ok(STATUS_KEEP)
}

/// Lease of the native view for a guest view record; `None` when not native or when
/// the placement generation changed (the newer placement then owns the view).
fn acquire(image: usize, view: usize) -> Result<Option<(Arc<NativeView>, PlacedTransient)>> {
    let Some((backing, generation, native)) = VIEWS
        .lock()
        .map_err(|_| anyhow::anyhow!("late texture-view registry poisoned"))?
        .get(&(image, view))
        .map(|v| (v.backing, v.generation, v.native.clone()))
    else {
        return Ok(None);
    };
    let live = find_placed_transient(image as *const u8, TransientKey::Guest { backing })
        .context("late texture-view placement lookup")?;
    Ok(live.filter(|p| p.generation == generation).map(|p| (native, p)))
}

/// w2-01: C06 publishes the same record into the descriptor slot table with
/// or without a subsequent drain. Resolve the newer late generation first.
/// C06's F10 views are color storage images (e.g. 0631D3C0..D3D6, table D).
/// Neither owner puts a descriptor at guest record +0x18.
pub(crate) fn volume_binding(image: usize, record: usize) -> Result<Option<NativeBinding>> {
    let (root, view, format, range, role, lease): (_, _, _, _, _, Lease) =
        if let Some((view, root)) = acquire(image, record)? {
            (root, view.view, view.format, view.range, ViewRole::Storage, view)
        } else {
            let Some(placed) = find_placed_view(image as *const u8, record) else {
                return Ok(None);
            };
            let PlacedView::Image { view, format, range, .. } = placed.view else {
                return Ok(None);
            };
            (placed.backing.clone(), view, format, range, placed.role, Arc::new(placed))
        };
    let PlacedHandle::Image { image, extent, depth, usage, .. } = root.handle else {
        return Ok(None);
    };
    if range.aspect_mask != vk::ImageAspectFlags::COLOR || role != ViewRole::Storage
        || !usage.contains(vk::ImageUsageFlags::STORAGE)
    {
        return Ok(None);
    }
    let TransientKey::Guest { backing } = root.key else { return Ok(None) };
    // Do not admit unrelated 2D readers or confuse one-deep volumes with 2D.
    if u64::from_le_bytes(read_guest::<8>(record + 8)?) as usize != backing
        || BackingDesc::read(backing)?.kind != 3
    {
        return Ok(None);
    }
    Ok(Some(NativeBinding::Image {
        owner: "row252-volume-storage",
        role: ImageRole::Sampled, // shader texture, not an attachment; see usage below
        image, view, format, range,
        extent: vk::Extent3D { width: extent.width, height: extent.height, depth },
        usage: vk::ImageUsageFlags::STORAGE,
        clear: None,
        lease,
    }))
}

pub(crate) fn retire(image: usize, view: usize) -> bool {
    let removed = VIEWS.lock().unwrap_or_else(|e| e.into_inner()).remove(&(image, view));
    removed.is_some() // dropped outside the lock
}

pub(crate) fn retire_device() -> bool {
    let taken = std::mem::take(&mut *VIEWS.lock().unwrap_or_else(|e| e.into_inner()));
    !taken.is_empty()
}

fn word(spill: usize, offset: usize) -> Result<usize> {
    Ok(u64::from_le_bytes(read_guest::<8>(spill + offset)?) as usize)
}

/// After the stock deferred arm returned a non-null record in RAX.
/// 1 = return the view, 3 = stock unlink/free then return null, 2 = focused trap.
///
/// # Safety
/// `spill` is the `_SAVE` spill of the entry shim holding the original RDI/RSI and stock RAX.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_textureview_late(image: usize, spill: usize) -> u32 {
    std::panic::catch_unwind(|| {
        (|| late(image, word(spill, 0x40)?, word(spill, 0x20)?, word(spill, 0x28)?))().unwrap_or_else(|error| {
            eprintln!("SkylineVice late texture view: {error:#}");
            STATUS_STOP
        })
    })
    .unwrap_or(STATUS_STOP)
}

/// Reader guard: 1 when the guest record has a live native late view.
///
/// # Safety
/// `view` is a guest record pointer or null.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_textureview_late_status(image: usize, view: usize) -> u32 {
    match acquire(image, view) {
        Ok(Some(_)) => 1,
        Ok(None) => 0,
        Err(_) => 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn desc(kind: u8, fmt: u8, samples: u8, mips: u8, layers: u16) -> BackingDesc {
        let mut b = [0u8; 0x0b];
        b[4..6].copy_from_slice(&layers.to_le_bytes());
        b[6] = kind;
        b[7] = fmt;
        b[9] = samples;
        b[10] = mips;
        BackingDesc::from_bytes(&b)
    }

    #[test]
    fn desc_layout_matches_backing_plus_38() {
        let d = desc(1, 0x1c, 1, 6, 1);
        assert_eq!((d.kind, d.format, d.samples, d.mips, d.layers), (1, 0x1c, 1, 6, 1));
    }

    #[test]
    fn shape_requires_matching_placement() {
        let mapped = engine_format_to_vk(0x1c, 0).expect("0x1c is a verified color format");
        let d = desc(1, 0x1c, 1, 4, 1);
        let s = shape_for(d, 1, 4, mapped.format, 1).expect("matching placement");
        assert_eq!((s.engine_format, s.mips, s.layers), (0x1c, 4, 1));
        assert!(shape_for(d, 1, 3, mapped.format, 1).is_none(), "mip mismatch");
        assert!(shape_for(d, 2, 4, mapped.format, 1).is_none(), "layer mismatch");
        assert!(shape_for(desc(2, 0x1c, 1, 4, 1), 1, 4, mapped.format, 1).is_none(), "cube refused");
        assert!(shape_for(desc(1, 0x1c, 4, 4, 1), 1, 4, mapped.format, 1).is_none(), "msaa refused");
    }
}
