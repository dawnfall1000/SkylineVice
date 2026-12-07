//! Stock Bink framebuffer registration and decoded-frame receipt.
//!
//! The codec owns the CPU ring, including seeks and async slice joins. These
//! receipts own copies of completed rows, never pointers into a writable ring.
use crate::startup_prim_texfamily::{BinkPlaneStaging, resolve_backing, resolve_bink_plane};
use crate::startup_reader_chokes::{self as chokes, ImageRole, ImageUse, NativeBinding, Recording};
use crate::stream_upload::{FilledLease, UploadArena, with_eager_texture_upload};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, OnceLock};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct PlaneId {
    root: usize,
    generation: u64,
    staging: BinkPlaneStaging,
    width: usize,
    height: usize,
}

#[derive(PartialEq, Eq)]
struct Registration {
    movie: usize,
    sets: Vec<[Option<PlaneId>; 5]>,
    epoch: u64,
    wrote_set: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct DecodedFrame {
    pub movie: usize,
    pub hbink: usize,
    pub generation: u64,
    pub number: u32,
    pub set: usize,
    registration: u64,
}

pub(crate) struct PlaneUpload {
    pub(crate) binding: NativeBinding,
    pub(crate) staging: Arc<FilledLease>,
    pub(crate) bytes: usize,
}
struct Pending {
    frame: DecodedFrame,
    planes: Vec<PlaneUpload>,
}
#[derive(Default)]
struct Bank {
    registrations: HashMap<usize, Registration>,
    next: u64,
    registration_epoch: u64,
    pending: VecDeque<Pending>,
    last: HashMap<(usize, usize), DecodedFrame>,
}
static BANKS: OnceLock<Mutex<HashMap<usize, Bank>>> = OnceLock::new();
fn banks() -> &'static Mutex<HashMap<usize, Bank>> {
    BANKS.get_or_init(Mutex::default)
}

pub(super) unsafe fn rd<T: Copy>(p: usize) -> T {
    unsafe { (p as *const T).read_unaligned() }
}

unsafe fn registration(image: usize, movie: usize) -> Result<Option<Registration>> {
    let roots = unsafe { rd::<usize>(movie + 0x160) };
    if roots == 0 {
        return Ok(None);
    }
    let count = usize::from(unsafe { rd::<u16>(movie + 0x168) });
    ensure!(count <= 15, "unexpected Bink backing count {count}");
    let has_native = (0..count).any(|i| {
        let root = unsafe { rd::<usize>(roots + 8 * i) };
        root != 0 && resolve_backing(image, root).is_some()
    });
    if !has_native {
        return Ok(None);
    }
    let sets = unsafe { rd::<u32>(movie + 0x58) } as usize;
    let sources = unsafe { rd::<usize>(movie + 0x170) };
    ensure!(
        (1..=3).contains(&sets)
            && count == 5 * sets
            && sources != 0
            && count == usize::from(unsafe { rd::<u16>(movie + 0x178) })
            && unsafe { rd::<u8>(movie + 0x198) } == 0,
        "unexpected native Bink ring shape"
    );
    let mut ring = Vec::with_capacity(sets);
    for set in 0..sets {
        let mut row = [None; 5];
        for (plane, slot) in row.iter_mut().enumerate() {
            let at = movie + 0x70 + 80 * set + 16 * plane;
            if unsafe { rd::<u32>(at + 8) } == 0 {
                continue;
            }
            let i = set * 5 + plane;
            let root = unsafe { rd::<usize>(roots + 8 * i) };
            let (native, staging) = resolve_bink_plane(image, root).with_context(|| {
                format!("set {set} plane {plane}: missing native Bink reservation")
            })?;
            ensure!(
                unsafe { rd::<usize>(at) } == staging.source.address
                    && unsafe { rd::<usize>(sources + 8 * i) } == staging.source.address
                    && unsafe { rd::<u32>(at + 12) } as usize == staging.row_pitch,
                "set {set} plane {plane}: codec pointer/pitch differs from the native reservation"
            );
            *slot = Some(PlaneId {
                root,
                generation: native.generation,
                staging,
                width: usize::from(native.desc.w),
                height: usize::from(native.desc.h),
            });
        }
        ensure!(
            row[..3].iter().all(Option::is_some),
            "Bink ring is missing a Y/Cb/Cr plane"
        );
        ring.push(row);
    }
    for (a, first) in ring.iter().flatten().flatten().enumerate() {
        ensure!(
            !ring.iter().flatten().flatten().skip(a + 1).any(|p| {
                p.root == first.root || p.staging.source.address == first.staging.source.address
            }),
            "Bink ring aliases decoder storage across planes or sets"
        );
    }
    Ok(Some(Registration {
        movie,
        sets: ring,
        epoch: 0,
        wrote_set: None,
    }))
}

unsafe fn register(image: usize, movie: usize, hbink: usize) -> Result<()> {
    if hbink == 0 || unsafe { rd::<usize>(hbink + 0xb0) } != movie + 0x58 {
        return Ok(()); // 044764F0 did not register a framebuffer.
    }
    let Some(mut registration) = (unsafe { registration(image, movie)? }) else {
        return Ok(());
    };
    let mut all = banks()
        .lock()
        .map_err(|_| anyhow::anyhow!("Bink frames poisoned"))?;
    let bank = all.entry(image).or_default();
    if !bank
        .registrations
        .get(&hbink)
        .is_some_and(|old| old.movie == movie && old.sets == registration.sets)
    {
        bank.registration_epoch = bank
            .registration_epoch
            .checked_add(1)
            .context("Bink ring epoch overflow")?;
        registration.epoch = bank.registration_epoch;
        bank.last.retain(|(h, _), _| *h != hbink);
        bank.registrations.insert(hbink, registration);
    }
    Ok(())
}

pub(super) fn copy_rows(
    src: &[u8],
    dst: &mut [std::mem::MaybeUninit<u8>],
    width: usize,
    pitch: usize,
    height: usize,
) -> Result<()> {
    ensure!(
        pitch >= width
            && width > 0
            && height > 0
            && pitch.checked_mul(height) == Some(src.len())
            && width.checked_mul(height) == Some(dst.len()),
        "invalid completed Bink plane geometry"
    );
    for (src, dst) in src.chunks_exact(pitch).zip(dst.chunks_exact_mut(width)) {
        // Destination is disjoint mapped memory valid for `width` bytes.
        unsafe { std::ptr::copy_nonoverlapping(src.as_ptr(), dst.as_mut_ptr().cast(), width) };
    }
    Ok(())
}

unsafe fn snapshot(image: usize, id: PlaneId, arena: &UploadArena) -> Result<PlaneUpload> {
    let (native, current) =
        resolve_bink_plane(image, id.root).context("decoded plane was retired")?;
    ensure!(
        native.generation == id.generation && current == id.staging,
        "decoded plane generation changed"
    );
    let view = unsafe { rd::<usize>(id.root + 0x28) };
    let binding = chokes::resolve_binding(image, view)?
        .context("decoded plane has no native sampled view")?;
    let NativeBinding::Image {
        image: handle,
        role: ImageRole::Sampled,
        format: vk::Format::R8_UNORM,
        extent,
        usage,
        range,
        ..
    } = &binding
    else {
        anyhow::bail!("Bink plane is not an R8 sampled image");
    };
    ensure!(
        *handle == native.image.image
            && extent.width as usize == id.width
            && extent.height as usize == id.height
            && extent.depth == 1
            && usage.contains(vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::SAMPLED)
            && range.base_mip_level == 0
            && range.level_count == 1
            && range.base_array_layer == 0
            && range.layer_count == 1,
        "decoded plane view/backing mismatch"
    );
    let bytes = id
        .width
        .checked_mul(id.height)
        .context("Bink plane byte count overflow")?;
    let mut slice = arena.reserve(bytes, 4)?;
    unsafe {
        id.staging.source.with_completed_bytes(|src| {
            let dst = std::slice::from_raw_parts_mut(slice.as_mut_ptr().cast(), bytes);
            copy_rows(src, dst, id.width, id.staging.row_pitch, id.height)
        })??;
    }
    Ok(PlaneUpload {
        binding,
        bytes,
        staging: Arc::new(unsafe { slice.assume_filled() }),
    })
}

unsafe fn complete(image: usize, hbink: usize) -> Result<()> {
    let mut all = banks()
        .lock()
        .map_err(|_| anyhow::anyhow!("Bink frames poisoned"))?;
    let Some(bank) = all.get_mut(&image) else {
        return Ok(());
    };
    let Some(registered) = bank.registrations.get_mut(&hbink) else {
        return Ok(());
    };
    let movie = registered.movie;
    ensure!(
        unsafe { rd::<usize>(movie + 0x50) } == hbink
            && unsafe { rd::<usize>(hbink + 0xb0) } == movie + 0x58,
        "completed Bink codec lost its registered framebuffer"
    );
    let Some(written_set) = registered.wrote_set.take() else {
        // Stock advances the ring even on its no-writer finish. The
        // selected image retains its prior pixels; don't invent an upload
        // or compare that receipt's ordinal with the new stock ordinal.
        return Ok(()); // Codec finalized without calling a pixel writer.
    };
    // The writer targets the wrapped successor. Stock fixes seams on that
    // same row and publishes it before the completed frame number.
    let set = unsafe { rd::<u32>(movie + 0x6c) } as usize;
    ensure!(
        set == written_set,
        "Bink published set {set}, but its writer used {written_set}"
    );
    let ids = *registered
        .sets
        .get(set)
        .context("Bink published a ring index outside the registered sets")?;
    let number = unsafe { rd::<u32>(hbink + 0x10) };
    let generation = bank
        .next
        .checked_add(1)
        .context("Bink decode generation overflow")?;
    let frame = DecodedFrame {
        movie,
        hbink,
        generation,
        number,
        set,
        registration: registered.epoch,
    };
    let planes = with_eager_texture_upload(|_, _, _, _, queue| {
        let arena = queue.arena();
        ids.into_iter()
            .flatten()
            .map(|id| unsafe { snapshot(image, id, &arena) })
            .collect::<Result<Vec<_>>>()
    })?;
    bank.next = generation;
    bank.pending.push_back(Pending { frame, planes });
    Ok(())
}

pub(crate) fn record_upload(
    rec: &mut Recording<'_>,
    image: usize,
    plane: &PlaneUpload,
) -> Result<()> {
    let NativeBinding::Image {
        image: handle,
        extent,
        ..
    } = &plane.binding
    else {
        unreachable!()
    };
    let (buffer, offset) = plane.staging.flush_for_recording(rec.device)?;
    (rec.retain)(plane.staging.clone())?;
    chokes::use_image(rec, image, &plane.binding, ImageUse::TransferDst)?;
    // Tight R8 rows: Vulkan's zero row-length and image-height use the extent.
    let region = vk::BufferImageCopy::default()
        .buffer_offset(offset)
        .image_extent(*extent)
        .image_subresource(
            vk::ImageSubresourceLayers::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .layer_count(1),
        );
    unsafe {
        rec.device.cmd_copy_buffer_to_image(
            rec.command,
            buffer,
            *handle,
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            &[region],
        )
    };
    chokes::use_image(rec, image, &plane.binding, ImageUse::Sampled)
}

/// The renderer's ordered recorder drains all completions (including frames
/// the title elects not to display). Retention belongs to the real command slot.
pub(crate) fn drain(rec: &mut Recording<'_>, image: usize) -> Result<()> {
    let key = rec
        .key
        .context("Bink upload requires an owned frame recording")?;
    let mut all = banks()
        .lock()
        .map_err(|_| anyhow::anyhow!("Bink frames poisoned"))?;
    let Some(bank) = all.get_mut(&image) else {
        return Ok(());
    };
    while let Some(pending) = bank.pending.front() {
        for plane in &pending.planes {
            record_upload(rec, image, plane)?;
        }
        let f = pending.frame;
        let bytes = pending.planes.iter().map(|p| p.bytes).sum::<usize>();
        sv_core::startup_guard_log::log_now(&format!(
            "bink_frame_upload movie={:#x} hbink={:#x} decode_generation={} decoded_frame={} set={} planes={} bytes={bytes} recording={key:?}",
            f.movie,
            f.hbink,
            f.generation,
            f.number,
            f.set,
            pending.planes.len()
        ));
        if bank
            .registrations
            .get(&f.hbink)
            .is_some_and(|r| r.movie == f.movie && r.epoch == f.registration)
        {
            bank.last.insert((f.hbink, f.set), f);
        }
        bank.pending.pop_front();
    }
    Ok(())
}

pub(super) fn selected(
    image: usize,
    movie: usize,
    hbink: usize,
    set: usize,
    roots: [usize; 5],
) -> Result<(DecodedFrame, [Option<NativeBinding>; 5])> {
    let (frame, row) = {
        let all = banks()
            .lock()
            .map_err(|_| anyhow::anyhow!("Bink frames poisoned"))?;
        let bank = all.get(&image).context("no Bink frame bank")?;
        let reg = bank
            .registrations
            .get(&hbink)
            .context("unregistered Bink codec")?;
        ensure!(reg.movie == movie, "Bink codec belongs to another movie");
        let row = *reg
            .sets
            .get(set)
            .context("selected Bink ring set outside registration")?;
        let frame = *bank
            .last
            .get(&(hbink, set))
            .context("selected Bink ring set has no recorded decode completion")?;
        (frame, row)
    };
    let mut planes = std::array::from_fn(|_| None);
    for (p, id) in row.into_iter().enumerate() {
        ensure!(
            roots[p] == id.map_or(0, |id| id.root),
            "extracted Bink plane {p} does not match the decoder ring"
        );
        if let Some(id) = id {
            let (native, current) =
                resolve_bink_plane(image, id.root).context("sampling retired Bink plane")?;
            ensure!(
                native.generation == id.generation && current == id.staging,
                "sampled Bink generation changed"
            );
            let view = unsafe { rd::<usize>(id.root + 0x28) };
            planes[p] = Some(
                chokes::resolve_binding(image, view)?
                    .context("sampled Bink plane lost its view")?,
            );
        }
    }
    Ok((frame, planes))
}

pub(super) fn ffi(
    action: &str,
    movie: usize,
    hbink: usize,
    work: impl FnOnce() -> Result<()>,
) -> u32 {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)) {
        Ok(Ok(())) => 1,
        result => {
            sv_core::startup_guard_log::log_now(&format!(
                "bink_{action}_refused movie={movie:#x} hbink={hbink:#x}: {result:?}"
            ));
            0
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_bink_native_cpu_planes(
    image: usize,
    movie: usize,
) -> u32 {
    let mut native = false;
    let status = ffi("direct_cache", movie, 0, || {
        let hbink = unsafe { rd::<usize>(movie + 0x50) };
        let current = unsafe { registration(image, movie)? };
        if let Some(current) = current {
            let all = banks()
                .lock()
                .map_err(|_| anyhow::anyhow!("Bink frames poisoned"))?;
            ensure!(
                all.get(&image)
                    .and_then(|b| b.registrations.get(&hbink))
                    .is_some_and(|r| r.movie == movie && r.sets == current.sets),
                "direct cache bypass has no matching registered native ring"
            );
            native = true;
        }
        Ok(())
    });
    if status == 0 { 2 } else { u32::from(native) }
}

pub(crate) fn retire_device() -> bool {
    let mut all = banks().lock().unwrap_or_else(|e| e.into_inner());
    let live = !all.is_empty();
    all.clear();
    live
}

/// Called after a stock slice writer returns, before its worker publishes
/// done. Multiple slices for the same next set coalesce into one marker.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_bink_wrote_video(image: usize, hbink: usize) -> u32 {
    ffi("video_writer", 0, hbink, || {
        let mut all = banks()
            .lock()
            .map_err(|_| anyhow::anyhow!("Bink frames poisoned"))?;
        let Some(reg) = all
            .get_mut(&image)
            .and_then(|b| b.registrations.get_mut(&hbink))
        else {
            return Ok(());
        };
        let ring = unsafe { rd::<usize>(hbink + 0xb0) };
        ensure!(
            ring == reg.movie + 0x58,
            "codec changed framebuffer during a native slice write"
        );
        let slot = unsafe { rd::<u32>(ring + 0x14) } as usize;
        ensure!(
            slot < reg.sets.len(),
            "out-of-range native Bink writer ring cursor"
        );
        let next = (slot + 1) % reg.sets.len();
        ensure!(
            reg.wrote_set.is_none_or(|written| written == next),
            "concurrent Bink writers target different ring sets"
        );
        reg.wrote_set = Some(next);
        Ok(())
    })
}

// ELF 004F6F1A, after the stock 044764F0 registration return.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_bink_register_ring(image: usize, movie: usize) -> u32 {
    let hbink = unsafe { rd::<usize>(movie + 0x50) };
    ffi("register_ring", movie, hbink, || unsafe {
        register(image, movie, hbink)
    })
}

// ELF 04478631 precedes the 0447863A clearing of the codec's in-flight flag.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_bink_complete(image: usize, hbink: usize) -> u32 {
    ffi("complete", 0, hbink, || unsafe { complete(image, hbink) })
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_bink_close(image: usize, hbink: usize) -> u32 {
    ffi("close", 0, hbink, || {
        let mut all = banks()
            .lock()
            .map_err(|_| anyhow::anyhow!("Bink frames poisoned"))?;
        if let Some(bank) = all.get_mut(&image) {
            bank.registrations.remove(&hbink);
            bank.last.retain(|(h, _), _| *h != hbink);
            // A completed snapshot must still be recorded if the decoder has
            // already closed; its Arc owns all the resources it needs.
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_tight_rows_and_refuses_bad_spans() {
        let source = [2, 4, 0xff, 8, 16, 0xff];
        let mut dst = [std::mem::MaybeUninit::uninit(); 4];
        assert!(copy_rows(&source, &mut dst, 2, 3, 3).is_err());
        assert!(copy_rows(&source, &mut dst, 3, 2, 2).is_err());
        copy_rows(&source, &mut dst, 2, 3, 2).unwrap();
        assert_eq!(dst.map(|b| unsafe { b.assume_init() }), [2, 4, 8, 16]);
    }
}
