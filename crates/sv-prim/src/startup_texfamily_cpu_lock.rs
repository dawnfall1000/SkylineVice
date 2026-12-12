//! r225: CPU-lockable texfamily textures.
//!
//! The engine locks a rotating texture lane for CPU writes with `SelectRotatingRootChildByLiveSerial`
//! (`0133E600`). Its texture arm (`[lane+0x10] & 0x1F80 == 0x980`, `0133E6A5 -> 0133E6E3`) builds
//! the console surface layout of the lane's description (`0133EEE0`) and returns map cell `+0` =
//! `[lane+0x18] + slice * [layout+0x70] + [layout+0x98 + 48*mip]` (`0133EC47..0133EC57`, stored
//! at `0133E6BE`). On console `[lane+0x18]` is the texture's own (unified) memory. A texfamily
//! backing owns a device-local Vulkan image instead and leaves `+0x18` null.
//!
//! The port keeps texture memory device-local: CPU access goes through an explicit host staging
//! copy and an explicit upload. The lock hook at `0133E6E3` (every caller of the texture arm,
//! before stock reads `+0x18`) calls [`lock_cpu`]. For a backing with a native image this owns one
//! host staging span per backing (allocated once, sized and laid out by the shared console
//! surface planner `plan_txd_surface` for the description's tile mode), initialised from the
//! image's seed bytes at the stock subresource offsets, published at `backing+0x18`, and marks
//! the backing CPU-dirty. Stock then computes its own subresource pointer into the span. A backing
//! without a native image is untouched (stock continues as before).
//!
//! The render side uploads dirty spans with [`flush_cpu_locked`] at the start of every frame
//! recording: detile each level from the console layout to tight levels and upload every level and
//! layer (the whole image; uploading only the locked subresources is a later optimisation). A
//! backing is dirty only until the next flush (rotating lanes are re-locked every frame); a
//! backing locked once is uploaded once.
//!
//! Ownership of `+0x18`: the texfamily backing word `+0x10` never carries the stock "owns
//! storage" bit 2 (`write_entry_fields`: `a3 & 3 | init << 3 | 0x980`), so neither the stock
//! existing-backing arm of `01BC7E10` (`01BC7EF1 test cl,4`) nor the shared destructor body
//! `002F2630` (which never reads `+0x18`) frees the span. It is freed here on retirement, re-
//! description and image teardown, and `+0x18` is cleared while the backing is still live.

use super::{
    Desc, FORMAT_BITS, NativeImage, bytes_per_element, g, is_block_compressed, is_depth_class, rd,
    resolve_backing, wr,
};
use anyhow::{Context, Result};
use std::collections::{HashMap, HashSet};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use sv_vkcore::vk_upload_ring::UploadPoint;
use sv_stream_bridge::startup_txd_layout::{TxdLayout, TxdSourceDesc, plan_txd_surface};

const STAGING_ALIGN: usize = 256;

/// Host staging span on the Rust heap, zero-initialised and 256-byte aligned (the console row
/// alignment of the linear layout). The title writes through the published address.
struct HostSpan {
    ptr: NonNull<u8>,
    len: usize,
}

// SAFETY: the span is plain host memory; access is serialised by the lock/flush contract below.
unsafe impl Send for HostSpan {}

impl HostSpan {
    fn new(len: usize) -> Option<Self> {
        let layout = std::alloc::Layout::from_size_align(len.max(1), STAGING_ALIGN).ok()?;
        // SAFETY: nonzero size.
        let ptr = NonNull::new(unsafe { std::alloc::alloc_zeroed(layout) })?;
        Some(Self { ptr, len })
    }
    fn addr(&self) -> usize {
        self.ptr.as_ptr() as usize
    }
    fn bytes_mut(&mut self) -> &mut [u8] {
        // SAFETY: owned allocation of `len` bytes; only called before publication.
        unsafe { std::slice::from_raw_parts_mut(self.ptr.as_ptr(), self.len) }
    }
    /// Copy of the current bytes. The engine has finished writing the lane (see `flush`).
    fn snapshot(&self) -> Vec<u8> {
        let mut out = vec![0u8; self.len];
        // SAFETY: owned allocation of `len` bytes.
        unsafe { std::ptr::copy_nonoverlapping(self.ptr.as_ptr(), out.as_mut_ptr(), self.len) };
        out
    }
}

impl Drop for HostSpan {
    fn drop(&mut self) {
        let layout = std::alloc::Layout::from_size_align(self.len.max(1), STAGING_ALIGN).unwrap();
        // SAFETY: allocated with the same layout in `new`.
        unsafe { std::alloc::dealloc(self.ptr.as_ptr(), layout) };
    }
}

// Upload callbacks run outside STATE. A fresh revision per snapshot prevents
// an old callback from replacing a newer submission, including after address
// reuse or teardown. A relock immediately revokes both pending and submitted data.
enum LaneUpload<P> {
    Dirty,
    Pending(u64),
    Submitted(u64, P),
}

impl<P: Copy> LaneUpload<P> {
    fn snapshot(&mut self) -> u64 {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let revision = NEXT.fetch_add(1, Ordering::Relaxed);
        *self = Self::Pending(revision);
        revision
    }

    fn submitted(&mut self, revision: u64, frame: u64, point: P) {
        if matches!(self, Self::Pending(current) if *current == revision) {
            *self = Self::Submitted(frame, point);
        }
    }

    fn receipt(&self, generation: u64, expected: u64) -> Option<(u64, P)> {
        match self {
            Self::Submitted(frame, point) if generation == expected => Some((*frame, *point)),
            _ => None,
        }
    }
}

struct Staging {
    span: HostSpan,
    layout: TxdLayout,
    generation: u64,
    layers: u32,
    mips: u32,
    flushed: bool,
    upload: LaneUpload<UploadPoint>,
}

#[derive(Default)]
struct State {
    staged: HashMap<(usize, usize), Staging>,
    dirty: HashSet<(usize, usize)>,
    /// Tight seed bytes of a native image (02253D90 order), kept until its first lock.
    seeds: HashMap<(usize, usize), (u64, Arc<[u8]>)>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn state() -> MutexGuard<'static, Option<State>> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

fn with_state<T>(f: impl FnOnce(&mut State) -> T) -> T {
    f(state().get_or_insert_with(State::default))
}

/// Upload of tight levels (all layers per level, every level of the image) into a native image
/// whose previous content may be sampled by earlier queue work.
pub type CpuLockUpload = fn(usize, &Arc<NativeImage>, &[Vec<u8>]) -> Result<UploadPoint>;
static CPU_LOCK_UPLOAD: OnceLock<CpuLockUpload> = OnceLock::new();

pub fn register_cpu_lock_upload(upload: CpuLockUpload) {
    CPU_LOCK_UPLOAD.get_or_init(|| upload);
}

/// Submission dependency for the latest CPU-written contents of this exact
/// backing generation. This does not imply completion or cover initial seeds.
pub fn cpu_lock_receipt(image: usize, backing: usize, generation: u64) -> Option<(u64, UploadPoint)> {
    let guard = state();
    let lane = guard.as_ref()?.staged.get(&(image, backing))?;
    lane.upload.receipt(lane.generation, generation)
}

/// The console surface `0133EEE0` builds for `d` at the lock, through the shared planner.
/// Tile mode as the lock selects it: 9 when `[lane+0x43]` bit 12 is set (`0133E811`), else
/// `[lane+0x40]`; `0xFF` derives a mode (`0133E95C`) and is not staged. Volumes are not staged
/// (the lock's Z-slice addressing was not compared). `hw_format` is the base format of `d.fmt`.
pub(crate) fn surface_plan(d: &Desc, hw_format: u8) -> Result<TxdLayout, &'static str> {
    if d.samples != 0 {
        return Err("multisampled description");
    }
    if d.kind > 2 {
        return Err("volume lock slices are not mapped");
    }
    if is_depth_class(d) || is_block_compressed(d.fmt) {
        return Err("depth or block-compressed format");
    }
    let tile = if d.f11 & 0x1000 != 0 { 9 } else { d.tile };
    if tile == 0xFF {
        return Err("derived tile mode (0133E95C) not planned");
    }
    plan_txd_surface(TxdSourceDesc {
        kind: d.kind,
        hw_format,
        tile_mode: tile,
        width: u32::from(d.w),
        height: if d.kind == 0 { 1 } else { u32::from(d.h) },
        depth_or_layers: u32::from(d.cnt.max(1)),
        mip_levels: u32::from(d.mips),
        footprint: 0,
    })
}

fn layers_of(d: &Desc) -> u32 {
    if d.kind == 3 { 1 } else { u32::from(d.cnt.max(1)) }
}

/// Place tight seed bytes (02253D90 order: per layer, levels in order; or mip 0 alone for one
/// layer) at the console subresource offsets of `layout`.
fn place_seed(layout: &TxdLayout, layers: u32, seed: &[u8], span: &mut [u8]) -> Result<(), &'static str> {
    let level_bytes: Vec<usize> = layout.mips.iter().map(|m| m.tight_layer_bytes).collect();
    let per_layer: usize = level_bytes.iter().sum();
    let levels = if seed.len() == per_layer * layers as usize {
        level_bytes.len()
    } else if layers == 1 && seed.len() == level_bytes[0] {
        1
    } else {
        return Err("seed length matches neither the tight chain nor the mip-0 span");
    };
    let mut offset = 0usize;
    for (level, &bytes) in level_bytes.iter().enumerate().take(levels) {
        let mut tight = Vec::with_capacity(bytes * layers as usize);
        for layer in 0..layers as usize {
            let at = layer * per_layer + offset;
            tight.extend_from_slice(seed.get(at..at + bytes).ok_or("short seed")?);
        }
        layout.retile_mip(&tight, level as u32, 0, layers, span)?;
        offset += bytes;
    }
    Ok(())
}

/// Tight levels (all layers per level) of a console-layout snapshot.
fn detile_levels(layout: &TxdLayout, layers: u32, mips: u32, bytes: &[u8]) -> Result<Vec<Vec<u8>>, &'static str> {
    (0..mips)
        .map(|level| {
            let mip = layout.mips.get(level as usize).ok_or("level out of range")?;
            let mut tight = vec![0u8; mip.tight_layer_bytes * layers as usize];
            layout.detile_mip(bytes, level, 0, layers, &mut tight)?;
            Ok(tight)
        })
        .collect()
}

/// Facts of the native image behind a backing the lock needs (`None`: not a texfamily image).
#[derive(Clone, Copy, Debug)]
pub(crate) struct NativeFacts {
    pub generation: u64,
    pub desc: Desc,
    pub hw_format: Option<u8>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Lock {
    /// No native image: stock continues with the record as it is.
    NotNative,
    /// First lock of this image generation: span allocated and published at `+0x18`.
    Staged(usize),
    /// Later lock: the same span, marked dirty again.
    Relocked(usize),
    /// A native image the owner does not stage (reason); `+0x18` left as it is.
    Declined(&'static str),
}

/// State machine of [`lock_cpu`] with the registry facts supplied by the caller.
///
/// # Safety
/// `backing` addresses a live lane record (at least `0x20` bytes).
pub(crate) unsafe fn lock_with(image: usize, backing: usize, native: Option<NativeFacts>) -> Lock {
    let Some(native) = native else { return Lock::NotNative };
    let key = (image, backing);
    let mut current: usize = unsafe { rd(backing + 0x18) };
    with_state(|st| {
        if let Some(s) = st.staged.get_mut(&key) {
            if s.generation == native.generation && current == s.span.addr() {
                s.upload = LaneUpload::Dirty;
                st.dirty.insert(key);
                return Lock::Relocked(current);
            }
            // Re-described in place, or `+0x18` changed under us: the old span is stale.
            let old = st.staged.remove(&key).unwrap();
            if current == old.span.addr() {
                unsafe { wr::<u64>(backing + 0x18, 0) };
                current = 0;
            }
            st.dirty.remove(&key);
        }
        if current != 0 {
            return Lock::Declined("native backing already carries a +0x18 address");
        }
        let Some(hw) = native.hw_format else { return Lock::Declined("no base format for the engine format") };
        let layout = match surface_plan(&native.desc, hw) {
            Ok(layout) => layout,
            Err(why) => return Lock::Declined(why),
        };
        let Some(mut span) = HostSpan::new(layout.source_bytes) else {
            return Lock::Declined("host staging allocation failed");
        };
        let layers = layers_of(&native.desc);
        if let Some((generation, seed)) = st.seeds.remove(&key) {
            if generation == native.generation {
                if let Err(why) = place_seed(&layout, layers, &seed, span.bytes_mut()) {
                    sv_core::startup_guard_log::observe_once("texfamily cpu lock seed", backing as u64, || {
                        format!("texfamily CPU lock backing {backing:#x}: seed of {} bytes not placed ({why}); staging starts zeroed", seed.len())
                    });
                }
            }
        }
        let address = span.addr();
        unsafe { wr::<u64>(backing + 0x18, address as u64) };
        st.staged.insert(key, Staging {
            span,
            layout,
            generation: native.generation,
            layers,
            mips: u32::from(native.desc.mips),
            flushed: false,
            upload: LaneUpload::Dirty,
        });
        st.dirty.insert(key);
        Lock::Staged(address)
    })
}

/// Texture-arm hook of `0133E600` (`0133E6E3`, `r13` = the selected lane). Never refuses: stock
/// continues and computes the subresource pointer from `[lane+0x18]`.
///
/// # Safety
/// `backing` is the live lane record `0133E600` selected; `image` the mapped title.
pub unsafe fn lock_cpu(image: usize, backing: usize) -> u32 {
    if backing == 0 {
        return 0;
    }
    let native = resolve_backing(image, backing).map(|bk| NativeFacts {
        generation: bk.generation,
        desc: bk.desc,
        hw_format: hw_format(image, bk.desc.fmt),
    });
    match unsafe { lock_with(image, backing, native) } {
        Lock::Staged(address) => {
            super::invalidate_initial_content(image, backing);
            let d = native.unwrap().desc;
            let bpe = bytes_per_element(d.fmt, unsafe { rd(g(image, *FORMAT_BITS) + 4 * usize::from(d.fmt).wrapping_sub(1)) });
            eprintln!(
                "SkylineVice texfamily CPU lock: lane {backing:#x} {}x{} cnt {} kind {} fmt {:#x} tile {} mips {} \
                 (bpe {bpe}, usage word {:#06x}) staged {} console bytes at {address:#x}",
                d.w, d.h, d.cnt, d.kind, d.fmt, d.tile, d.mips, unsafe { rd::<u16>(backing + 14) },
                with_state(|st| st.staged.get(&(image, backing)).map_or(0, |s| s.span.len)),
            );
        }
        Lock::Declined(why) => {
            let d = native.unwrap().desc;
            sv_core::startup_guard_log::observe_once("texfamily cpu lock declined", backing as u64, || {
                format!(
                    "texfamily CPU lock lane {backing:#x} {}x{} cnt {} kind {} fmt {:#x} tile {} f11 {:#x} mips {} not staged: {why}; +0x18 left as it is",
                    d.w, d.h, d.cnt, d.kind, d.fmt, d.tile, d.f11, d.mips
                )
            });
        }
        Lock::NotNative | Lock::Relocked(_) => {}
    }
    0
}

/// Base format of an engine format code (`RenderConfigurationFormatMap[fmt-2]`, the table the
/// TXD path uses; for every non-depth code it equals the low dword the lock reads from
/// `09E8D850[fmt-2]`).
fn hw_format(image: usize, fmt: u8) -> Option<u8> {
    let index = usize::from(fmt).checked_sub(2)?;
    let at = g(image, sv_core::sym!("RenderConfigurationFormatMap")) + 8 * index;
    u8::try_from(unsafe { rd::<u32>(at) }).ok()
}

/// Seed bytes of a freshly (re)built native image, kept until its first CPU lock.
pub(crate) fn remember_seed(image: usize, backing: usize, generation: u64, seed: &[u8]) {
    with_state(|st| {
        st.seeds.insert((image, backing), (generation, Arc::from(seed)));
    });
}

/// `+0x18` of a native backing holds no console address: null, or this owner's staging span.
///
/// # Safety
/// `backing` addresses a live backing record.
pub(crate) unsafe fn console_address_is_native(image: usize, backing: usize) -> bool {
    let current: usize = unsafe { rd(backing + 0x18) };
    current == 0 || with_state(|st| st.staged.get(&(image, backing)).is_some_and(|s| s.span.addr() == current))
}

/// Retire the staging of a backing (destructor, re-description). With `live`, `+0x18` is cleared
/// when it still holds the span (the record is still mapped at these call sites).
///
/// # Safety
/// With `live`, `backing` addresses a mapped backing record.
pub(crate) unsafe fn retire(image: usize, backing: usize, live: bool) {
    let key = (image, backing);
    let old = with_state(|st| {
        st.dirty.remove(&key);
        st.seeds.remove(&key);
        st.staged.remove(&key)
    });
    if let Some(old) = old {
        if live && unsafe { rd::<usize>(backing + 0x18) } == old.span.addr() {
            unsafe { wr::<u64>(backing + 0x18, 0) };
        }
    }
}

/// Image teardown: drop every span of `image` without touching guest memory.
pub(crate) fn retire_image(image: usize) {
    with_state(|st| {
        st.staged.retain(|&(i, _), _| i != image);
        st.dirty.retain(|&(i, _)| i != image);
        st.seeds.retain(|&(i, _), _| i != image);
    });
}

/// Device teardown.
pub(crate) fn retire_device() {
    *state() = None;
}

/// One dirty staging span at flush time: tight levels detiled from a snapshot.
pub(crate) struct DirtySnapshot {
    pub image: usize,
    pub backing: usize,
    pub generation: u64,
    pub levels: Vec<Vec<u8>>,
    pub first_flush: bool,
    revision: u64,
}

/// Take (and clear) the dirty set of the images `select` accepts and snapshot each span.
pub(crate) fn take_dirty(select: impl Fn(usize) -> bool) -> Vec<Result<DirtySnapshot, (usize, &'static str)>> {
    with_state(|st| {
        let keys: Vec<_> = st.dirty.iter().copied().filter(|&(image, _)| select(image)).collect();
        keys.into_iter()
            .filter_map(|key @ (image, backing)| {
                st.dirty.remove(&key);
                let s = st.staged.get_mut(&key)?;
                let first_flush = !s.flushed;
                s.flushed = true;
                let revision = s.upload.snapshot();
                let bytes = s.span.snapshot();
                Some(
                    detile_levels(&s.layout, s.layers, s.mips, &bytes)
                        .map(|levels| DirtySnapshot { image, backing, generation: s.generation, levels, first_flush, revision })
                        .map_err(|why| (backing, why)),
                )
            })
            .collect()
    })
}

/// Render side, once per frame before its recorded work can sample the lanes: upload every
/// CPU-dirty staged image (whole image).
///
/// Rotating-buffer contract: the engine finishes writing lane N (its CPU callback) before the
/// frame that samples lane N is recorded, and does not write lane N again until that frame's
/// GPU work no longer needs it (the rotation by live serial in `0133E600`). The snapshot taken
/// here is therefore complete, and the upload is submitted on the renderer queue ahead of the
/// frame's own submission, which orders the copy before every sampling draw of the frame.
pub fn flush_cpu_locked(frame: u64) -> Result<usize> {
    let Some(upload) = CPU_LOCK_UPLOAD.get() else { return Ok(0) };
    let mut uploaded = 0;
    for item in take_dirty(|_| true) {
        let snap = match item {
            Ok(snap) => snap,
            Err((backing, why)) => {
                sv_core::startup_guard_log::observe_once("texfamily cpu lock flush", backing as u64, || {
                    format!("texfamily CPU lock lane {backing:#x}: staging not detiled ({why}); upload skipped")
                });
                continue;
            }
        };
        let Some(bk) = resolve_backing(snap.image, snap.backing).filter(|bk| bk.generation == snap.generation) else {
            continue; // retired or re-described since the lock
        };
        let point = upload(snap.image, &bk.image, &snap.levels)
            .with_context(|| format!("texfamily CPU lock upload of lane {:#x}", snap.backing))?;
        if let Some(lane) = state().as_mut()
            .and_then(|st| st.staged.get_mut(&(snap.image, snap.backing)))
            .filter(|lane| lane.generation == snap.generation)
        {
            lane.upload.submitted(snap.revision, frame, point);
        }
        if snap.first_flush {
            eprintln!(
                "SkylineVice texfamily CPU lock first flush: lane {:#x} frame {frame}: {} levels x {} layers uploaded ({} bytes)",
                snap.backing, snap.levels.len(), bk.image.layers,
                snap.levels.iter().map(Vec::len).sum::<usize>()
            );
        }
        uploaded += 1;
    }
    Ok(uploaded)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The description at ELF 02D60259 (stock `JOB_IM_DESCRIPTION`): 128x72, cnt 1, kind 1,
    /// fmt 0x29 (R32F), tile 0, samples 0, mips 7, zero +0B..+0D.
    const IM_LANE: Desc = Desc { w: 128, h: 72, cnt: 1, kind: 1, fmt: 0x29, tile: 0, samples: 0, mips: 7, f11: 0, f13: 0 };
    /// 09E8DC40[0x28] = 32 bits; RenderConfigurationFormatMap[0x27] = 0x16.
    const HW: u8 = 0x16;

    fn facts(generation: u64) -> Option<NativeFacts> {
        Some(NativeFacts { generation, desc: IM_LANE, hw_format: Some(HW) })
    }

    #[test]
    fn cpu_lock_receipt_matches_generation_and_expires_on_relock() {
        let mut upload = LaneUpload::Dirty;
        let revision = upload.snapshot();
        assert_eq!(upload.receipt(9, 9), None);
        upload.submitted(revision, 42, 123);
        assert_eq!(upload.receipt(9, 9), Some((42, 123)));
        assert_eq!(upload.receipt(9, 10), None);
        upload = LaneUpload::Dirty;
        assert_eq!(upload.receipt(9, 9), None);
        upload.submitted(revision, 42, 123);
        assert_eq!(upload.receipt(9, 9), None);
    }

    #[test]
    fn cpu_lock_receipt_rejects_late_upload_after_new_snapshot_or_reuse() {
        let mut upload = LaneUpload::Dirty;
        let old = upload.snapshot();
        upload = LaneUpload::Dirty;
        let newer = upload.snapshot();
        upload.submitted(old, 1, 100);
        assert_eq!(upload.receipt(7, 7), None);
        upload.submitted(newer, 2, 101);
        upload.submitted(old, 1, 100);
        assert_eq!(upload.receipt(7, 7), Some((2, 101)));
        let mut replacement = LaneUpload::Dirty;
        replacement.snapshot();
        replacement.submitted(newer, 2, 101);
        assert_eq!(replacement.receipt(7, 7), None);
    }

    #[test]
    fn im_lane_staging_is_the_0133eee0_surface() {
        let layout = surface_plan(&IM_LANE, HW).unwrap();
        assert_eq!(layout.source_bytes, 55552);
        let offsets: Vec<_> = layout.mips.iter().map(|m| m.source_offset).collect();
        assert_eq!(offsets, [18688, 9472, 4864, 2560, 1280, 512, 0]);
        let pitches: Vec<_> = layout.mips.iter().map(|m| m.source_pitch_bytes).collect();
        assert_eq!(pitches, [512, 256, 256, 256, 256, 256, 256]);
        // The seed rule's tight chain is the 49128 bytes 0x02D5FDE0 sizes.
        let (mip0, chain) = super::super::tight_seed_spans(&IM_LANE, 4).unwrap();
        assert_eq!((mip0, chain), (36864, 49128));
        assert_eq!(layout.mips.iter().map(|m| m.tight_layer_bytes).sum::<usize>(), 49128);
        // Not planned: derived tile, volume, MSAA.
        assert!(surface_plan(&Desc { tile: 0xFF, ..IM_LANE }, HW).is_err());
        assert!(surface_plan(&Desc { kind: 3, ..IM_LANE }, HW).is_err());
        assert!(surface_plan(&Desc { samples: 1, ..IM_LANE }, HW).is_err());
        // [lane+0x43] bit 12 selects SW_64KB_S (9) whatever +0x40 says.
        let wide = surface_plan(&Desc { f11: 0x1000, ..IM_LANE }, HW).unwrap();
        assert_eq!(wide.tile_bytes, 0x1_0000);
    }

    #[test]
    fn lock_state_machine() {
        let image = 0x7100_0000usize;
        let mut record = vec![0u64; 16];
        let backing = record.as_mut_ptr() as usize;
        unsafe {
            // No native image: untouched.
            assert_eq!(lock_with(image, backing, None), Lock::NotNative);
            assert_eq!(record[3], 0);
            assert!(take_dirty(|i| i == image).is_empty());
            // First lock: allocate, publish +0x18, dirty.
            let Lock::Staged(address) = lock_with(image, backing, facts(5)) else { panic!("not staged") };
            assert_eq!(record[3] as usize, address);
            assert_eq!(address % STAGING_ALIGN, 0);
            assert!(console_address_is_native(image, backing));
            // Second lock: the same span.
            assert_eq!(lock_with(image, backing, facts(5)), Lock::Relocked(address));
            assert_eq!(take_dirty(|i| i == image).len(), 1, "dirty once per flush");
            assert!(take_dirty(|i| i == image).is_empty(), "clean after the flush");
            // A foreign +0x18 is not ours.
            record[3] = 0xDEAD_0000;
            assert!(!console_address_is_native(image, backing));
            record[3] = address as u64;
            // Re-description (new generation): the old span is dropped and a new one published.
            let Lock::Staged(second) = lock_with(image, backing, facts(6)) else { panic!("not restaged") };
            assert_eq!(record[3] as usize, second);
            // Retirement clears +0x18 and frees the span.
            retire(image, backing, true);
            assert_eq!(record[3], 0);
            assert!(take_dirty(|i| i == image).is_empty());
            // A record carrying a console address is left as it is.
            record[3] = 0x1234_0000;
            assert!(matches!(lock_with(image, backing, facts(7)), Lock::Declined(_)));
            assert_eq!(record[3], 0x1234_0000);
        }
    }

    #[test]
    fn flush_detiles_every_level_from_the_seeded_span() {
        let image = 0x7200_0000usize;
        let mut record = vec![0u64; 16];
        let backing = record.as_mut_ptr() as usize;
        let layout = surface_plan(&IM_LANE, HW).unwrap();
        let seed: Vec<u8> = (0..49128u32).map(|i| (i % 251) as u8).collect();
        remember_seed(image, backing, 9, &seed);
        let Lock::Staged(address) = (unsafe { lock_with(image, backing, facts(9)) }) else { panic!() };
        // Mip 0 texel (x 1, y 1) sits at the stock offset 18688 + one 512-byte pitch + 4.
        let span = unsafe { std::slice::from_raw_parts(address as *const u8, 55552) };
        assert_eq!(&span[18688 + 512 + 4..][..4], &seed[(128 + 1) * 4..][..4]);
        // Level 6 (2x1 texels, two allocated rows) is first at offset 0; level 5 (4x2) at 512.
        assert_eq!(&span[..8], &seed[49120..49128]);
        assert_eq!(&span[512..528], &seed[49088..49104]);
        assert_eq!(&span[512 + 256..512 + 272], &seed[49104..49120]);
        // The engine writes one texel of level 3, the flush plan carries it in tight level 3.
        let level3 = layout.mips[3].source_offset;
        unsafe { (address as *mut u8).add(level3 + 256 + 8).write(0xEE) };
        let mut snaps = take_dirty(|i| i == image);
        assert_eq!(snaps.len(), 1);
        let snap = snaps.pop().unwrap().ok().unwrap();
        assert!(snap.first_flush);
        let sizes: Vec<_> = snap.levels.iter().map(Vec::len).collect();
        assert_eq!(sizes, [36864, 9216, 2304, 576, 128, 32, 8]);
        assert_eq!(snap.levels[3][16 * 4 + 8], 0xEE, "level 3 row 1 texel 2 byte 0");
        let mut expect = seed[..36864].to_vec();
        assert_eq!(snap.levels[0], expect);
        expect = seed[36864..36864 + 9216].to_vec();
        assert_eq!(snap.levels[1], expect);
        unsafe { retire(image, backing, true) };
        assert_eq!(record[3], 0);
    }
}
