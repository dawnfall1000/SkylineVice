//! Native source upload for the Scaleform menu texture lifecycle (package 10).
//!
//! Retail ELF VAs (PE RVA = VA + 0x10000). Static evidence only (Hex-Rays on a private copy of the
//! canonical DB plus a RELA read of the ELF); nothing here is an observed boot edge.
//!
//! Engine meaning
//! * `01A1BFC0` (manager vtable `0A3E59A8+18`) builds a 0xA0-byte CPU shell (vptr `0A3E5C50`; source +30,
//!   flags +44/+46, plane count +45, format descriptor +58, plane array +60, stride 0x30) and queues it
//!   through `01A1AB30 -> 01A1AFD0`. Plane `+0` is the image backing; `01A1B271/01A1B2F9` create it
//!   (`01BCBCD0` / `01BC7E10`, owned by `startup_prim_texfamily`) and `01A1B334` builds the `+0x18`
//!   colour alias (`01BC71C0`). `01A1B475 -> 01A1B580` is the source update.
//! * `01A1B580`, plain-memcpy converter arm (`[fmtdesc+0x10] == 01A1D5F0` and engine format not 28/61/65/87,
//!   shell +0x48 bit 2 clear): `01A1B700 -> 01A1C240` maps each plane through the HAL map context
//!   (vptr `0A3E5BE0`; slot 2 = `01A1C240`, slot 3 = unmap `0050A590`). `01A1C240` fills one 32-byte
//!   ImageData plane per map (`+0` w/h, `+8` pitch, `+10h` size, `+18h` data pointer) from the console map
//!   `MapHairKeyBankWriteSource` (`0133D230`, call `01A1C5B2`) whose input is `desc+30h = backing`,
//!   `+38h = subresource (mip + slice*mips)`, `+3Ch = 2` and whose outputs are `desc+0 = CPU pointer`,
//!   `+8 = pitch`, `+0Ch = slice pitch`, `+18h = backing+8 * fmt`. The pointer is the backing's console
//!   address (`backing+0x18`); a texfamily backing leaves it null, so stock maps nothing (returns 0 and the
//!   caller's failure path runs).
//! * Decoder `01A1B743`: `call [src_vtable+0x48](src, ImageData*, convert_fn, 0)` where `src = shell+0x30`
//!   is the Scaleform image source and `convert_fn = [shell+0x58]+0x10`. It writes pixels only through
//!   `ImageData.planes[i].data/pitch` into whatever pointer the map returned. Two concrete classes were
//!   decompiled: `0A2DCE00` slot 9 `08EF0C40` (raw/image-data copy, reads `[a1+0x28..]`, `a2` ImageData,
//!   `a3` converter) and `0A2DCBA0` slot 9 `01A1C8F0` (interpolated image; `a2+16` plane array, `+24`
//!   data, `+8` pitch). Further source classes (file-decoded images) were not enumerated; the contract
//!   that matters here (decoder touches only the plane pointers it is handed) holds for both.
//! * Commit: `01A1B7F2` calls unmap with `esi = 1` after a successful decode; `01A1B8DC` calls it with
//!   `esi = 0` (return word `01A1B8DF`) after a failed decode. Unmap `0050A590` only clears the context
//!   (`[ctx+0E0h/0E8h]` temp, `[ctx+8/10h]`, `[[ctx+8]+50h]`); it publishes nothing to the GPU because on
//!   console the map pointer *is* the backing memory.
//!
//! Native design: replace only the console half. The map call returns a pointer into a persistently
//! mapped Vulkan staging lease (`stream_upload::UploadArena`) sized to the packed mip layout; the unmap
//! entry seals the lease (`assume_filled`: the decoder has returned) and submits a copy to the texfamily
//! image on the shared upload timeline. A discarded map just drops the lease. The CPU object stock,
//! failure paths and unwind stay stock: the unmap hook always replays the original body afterwards and
//! the map hook returns `false` (the stock null-pointer result) whenever a native backing cannot be
//! served. Borrowed backing ownership (`shell+0x48 bit 2`) is unaffected: the existing-backing arm never
//! reaches `01A1C240`, and a borrowed (non-texfamily) backing is not in the registry so it replays stock.
//!
//! The RawImage fallback uses `raw_update` after the engine has finished producing ImageData.
//! Its native arm admits an initial full, single-plane upload in the proved byte-linear formats.
//! Unsupported native converter/layout/ordered rewrite paths stop at the update, not inside AGC.
//! Map-loop levels are taken from the stock loop, not the legacy descriptor's constant subresource zero.

#[path = "startup_ui_raw_image.rs"]
mod raw_update;

use anyhow::{Result, ensure};
use ash::vk;
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

use crate::stream_upload::with_eager_texture_upload;
use crate::startup_prim_texfamily::{
    NativeBacking, publish_upload_layout, resolve_backing, tracked_upload_layout,
};
use crate::stream_upload::{
    AccessScope, ImageTarget, UploadArena, UploadCopy, UploadError, UploadPoint, UploadQueue,
    WriteLease,
};

pub(crate) const STOCK: u32 = 0;
pub(crate) const OK: u32 = 1; // map: AL = 1 (pointer/pitch published in the desc)
pub(crate) const FAIL: u32 = 2; // map: AL = 0, the stock failure result

const PE: usize = 0x10000;
const VT_MAP_CTX: usize = 0x0A3E_5BE0;
const VT_TEXTURE: usize = 0x0A3E_5C50;
const VT_TEXTURE_BUILD: usize = 0x0A3E_5D30;
/// Return word of the failing-decode unmap call `01A1B8DC` (`xor esi,esi`).
const RET_UNMAP_DISCARD: usize = 0x01A1_B8DF;
const RET_UNMAP_PUBLISH: usize = 0x01A1_B7F5;

// Saved-register frame written by the shared thunk prologue, qword indices.
const F_RDI: usize = 4;
const F_RSI: usize = 5;
const F_STACK: usize = 27; // first stack slot; the return address is index 26

unsafe fn rd<T: Copy>(p: usize) -> T {
    unsafe { (p as *const T).read_unaligned() }
}
unsafe fn wr<T: Copy>(p: usize, v: T) {
    unsafe { (p as *mut T).write_unaligned(v) }
}
fn g(image: usize, elf: usize) -> usize {
    image + elf + PE
}

/// Port of `sub_8EDB780` for the uncompressed Scaleform formats it handles without block tables:
/// bytes per texel row of an engine plane. `None` for everything else (compressed, unknown).
pub(crate) fn engine_row_bytes(format_dword: u32, width: u32) -> Option<u32> {
    let f = format_dword & 0xFFF;
    match f {
        9 | 100 | 101 | 200 | 201 => Some(width),
        1 | 2 => width.checked_mul(4),
        3 | 4 => Some(width.checked_mul(3)?.checked_add(3)? & !3),
        21 => width.checked_mul(2),
        _ => None,
    }
}

struct Pending {
    image: usize,
    backing: usize,
    native: std::sync::Arc<NativeBacking>,
    mip: u32,
    layer: u32,
    lease: WriteLease,
}

struct Layout {
    generation: u64,
    written: Vec<bool>, // layer * mips + mip
    last: Option<UploadPoint>,
}

#[derive(Default)]
struct State {
    pending: HashMap<usize, Vec<Pending>>, // by map context
    layouts: HashMap<(usize, usize), Layout>, // (image, backing)
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn state() -> MutexGuard<'static, Option<State>> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

fn with_state<T>(f: impl FnOnce(&mut State) -> T) -> T {
    f(state().get_or_insert_with(State::default))
}

fn with_uploads<T>(f: impl FnOnce(&mut UploadQueue) -> Result<T>) -> Result<T> {
    with_eager_texture_upload(|_, _, _, _, queue| f(queue))
}

fn target(nb: &NativeBacking, mip: u32, layer: u32, written: bool) -> ImageTarget {
    ImageTarget {
        image: nb.image.image,
        format: nb.image.format,
        base_extent: nb.image.extent,
        mip_levels: nb.image.mips,
        array_layers: nb.image.layers,
        mip,
        first_layer: layer,
        layer_count: 1,
        // Never-written subresources hold nothing worth keeping; written ones were left sampled.
        old_layout: if written { vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL } else { vk::ImageLayout::UNDEFINED },
        new_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
        // Order prior sampled reads and make earlier writes available before replacing pixels.
        before: if written {
            AccessScope { stages: vk::PipelineStageFlags2::ALL_COMMANDS, access: vk::AccessFlags2::MEMORY_WRITE }
        } else {
            AccessScope::NONE
        },
        after: AccessScope {
            stages: vk::PipelineStageFlags2::ALL_COMMANDS,
            access: vk::AccessFlags2::SHADER_SAMPLED_READ,
        },
        owner: nb.image.clone(),
    }
}

fn reserve(arena: &UploadArena, bytes: usize, align: u64) -> Result<WriteLease> {
    match arena.reserve(bytes, align) {
        Err(UploadError::Backpressure) => {
            with_uploads(|q| Ok(q.collect()?))?;
            Ok(arena.reserve(bytes, align)?)
        }
        other => Ok(other?),
    }
}

/// `01A1C5B2` (`call 0133D230`) inside `01A1C240`. `rdi` = map desc, `ctx` = RBX (the map context).
fn map(image: usize, frame: *mut u64, ctx: usize, level: u32, extent: u64, base: u32) -> Result<u32> {
    unsafe {
        let desc = *frame.add(F_RDI) as usize;
        if ctx == 0 || desc == 0 || rd::<usize>(ctx) != g(image, VT_MAP_CTX) {
            return Ok(STOCK);
        }
        let backing = rd::<usize>(desc + 0x30);
        if backing == 0 || rd::<u8>(desc + 0x3C) != 2 {
            return Ok(STOCK);
        }
        // Only texfamily backings are native; everything else keeps the stock console map.
        let Some(nb) = resolve_backing(image, backing) else { return Ok(STOCK) };
        let ni = &nb.image;
        // From here the stock map would have returned null (backing+0x18 is null): serve it or fail.
        // The stock descriptor carries zero for every iteration. The actual engine request
        // is the mapper's base and its loop level, and the plane dimensions use ctx+0x10.
        let Some(mip) = base.checked_add(level).filter(|&m| m < ni.mips && m < 32) else {
            eprintln!("ui_texture map {backing:#x}: level {base}+{level} outside image");
            return Ok(FAIL);
        };
        let layer = 0;
        if rd::<u32>(desc + 0x38) != 0 || base != rd::<u32>(ctx + 0x10) || ni.layers != 1 {
            eprintln!("ui_texture map {backing:#x}: unexpected native plane layer or mip origin");
            return Ok(FAIL);
        }
        let reason = (|| {
            if !ni.usage.contains(vk::ImageUsageFlags::TRANSFER_DST) {
                return Some("image lacks TRANSFER_DST");
            }
            if ni.extent.depth != 1 || layer >= ni.layers {
                return Some("not a 2D subresource");
            }
            None
        })();
        if let Some(r) = reason {
            eprintln!("ui_texture map {backing:#x}: {r}");
            return Ok(FAIL);
        }
        let tgt = target(&nb, mip, layer, false);
        let (bytes, align) = match tgt.staging_layout() {
            Ok(v) => v,
            Err(e) => {
                eprintln!("ui_texture map {backing:#x}: {e}");
                return Ok(FAIL);
            }
        };
        let width = (ni.extent.width >> mip).max(1);
        let height = (ni.extent.height >> mip).max(1);
        let fmt = rd::<u32>(ctx + 24);
        let Ok(slice_bytes) = u32::try_from(bytes) else {
            eprintln!("ui_texture map {backing:#x}: staging slice exceeds the engine pitch field");
            return Ok(FAIL);
        };
        let row = slice_bytes / height;
        // The engine sizes the plane itself (`01A1C240`: size = sub_8EDB780(fmt, w) * h); the staging
        // layout must be byte-identical or a decoder honouring that size would overrun / mis-stride.
        if extent != (u64::from(width) | (u64::from(height) << 32))
            || engine_row_bytes(fmt, width) != Some(row) || row as usize * height as usize != bytes
        {
            eprintln!("ui_texture map {backing:#x}: engine plane layout (fmt {fmt:#x}) differs from tight {row}x{height}");
            return Ok(FAIL);
        }
        let duplicate = with_state(|s| {
            s.pending.get(&ctx).is_some_and(|v| v.iter().any(|p| p.backing == backing && p.mip == mip && p.layer == layer))
        });
        if duplicate {
            eprintln!("ui_texture map {backing:#x}: repeated subresource {mip}/{layer} in one map cycle");
            return Ok(FAIL);
        }
        let arena = match with_uploads(|q| Ok(q.arena())) {
            Ok(a) => a,
            Err(e) => {
                eprintln!("ui_texture map {backing:#x}: {e:#}");
                return Ok(FAIL);
            }
        };
        let mut lease = match reserve(&arena, bytes, align) {
            Ok(l) => l,
            Err(e) => {
                eprintln!("ui_texture map {backing:#x}: staging {e:#}");
                return Ok(FAIL);
            }
        };
        let ptr = lease.as_mut_ptr() as usize;
        // Stock `0133D230` start/finish contract for the fields `01A1C240` and its callers read.
        wr::<u32>(desc + 24, rd::<u32>(backing + 8).wrapping_mul(rd::<u16>(backing + 12) as u32 & 0xFFF));
        wr::<usize>(desc, ptr);
        wr::<u32>(desc + 8, row);
        wr::<u32>(desc + 12, slice_bytes);
        with_state(|s| s.pending.entry(ctx).or_default().push(Pending { image, backing, native: nb, mip, layer, lease }));
        Ok(OK)
    }
}

/// Seal and submit the pending maps of `ctx`. The decoder has returned (single guest thread), so every
/// staging byte is initialised.
fn commit(ctx: usize) -> Result<Option<UploadPoint>> {
    let items = with_state(|s| s.pending.remove(&ctx));
    let Some(items) = items else { return Ok(None) };
    submit_items(items, false).map(Some)
}

fn submit_items(items: Vec<Pending>, fresh_only: bool) -> Result<UploadPoint> {
    with_uploads(|q| {
        q.collect()?;
        let mut keys = Vec::new();
        let mut copies = Vec::new();
        for p in items {
            ensure!(resolve_backing(p.image, p.backing).is_some_and(|live| live.generation == p.native.generation),
                "native texture backing changed during decode");
            let handle = p.native.image.image;
            let (written, previously_written, map_pending) = with_state(|s| {
                let layout = s.layouts.get(&(p.image, p.backing))
                    .filter(|l| l.generation == p.native.generation);
                let written = layout.and_then(|l| l.written.get((p.layer * p.native.image.mips + p.mip) as usize))
                    .copied().unwrap_or(false);
                let map_pending = fresh_only && s.pending.values().flatten().any(|other|
                    other.image == p.image && other.backing == p.backing && other.native.generation == p.native.generation);
                (written, layout.is_some(), map_pending)
            });
            // An eager submission must not use a layout that only exists in a
            // not-yet-submitted reader command buffer. The RawImage arm accepts
            // only a complete first upload, not any rewrite or pending map.
            let tracked = tracked_upload_layout(p.image, handle)?;
            if fresh_only {
                ensure!(!previously_written && !map_pending && tracked.is_none(),
                    "RawImage rewrite or concurrent CPU map needs an ordered upload");
            } else if let Some(layout) = tracked {
                ensure!(written && layout == vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                    "ui_texture rewrite does not own the tracked sampled layout");
            }
            let tgt = target(&p.native, p.mip, p.layer, written);
            keys.push((p.image, p.backing, p.native.generation, p.native.image.mips,
                p.native.image.layers, p.mip, p.layer, handle));
            // SAFETY: the decoder returned before unmap; nothing else holds the slice.
            copies.push(UploadCopy::Image(unsafe { p.lease.assume_filled() }, tgt));
        }
        let publish = |(image, backing, generation, mips, layers, mip, layer, handle), point| {
            let complete = with_state(|s| {
                let l = s.layouts.entry((image, backing)).or_insert_with(|| Layout {
                    generation,
                    written: vec![false; (mips * layers) as usize],
                    last: None,
                });
                if l.generation != generation {
                    *l = Layout { generation, written: vec![false; (mips * layers) as usize], last: None };
                }
                l.written[(layer * mips + mip) as usize] = true;
                l.last = Some(point);
                l.written.iter().all(|&written| written)
            });
            publish_upload_layout(image, handle, complete.then_some(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL))
        };
        let point = unsafe { q.submit(&mut copies) }?;
        for key in keys { publish(key, point)?; }
        Ok(point)
    })
}

/// `0050A590` entry (unmap). Native work first, then the stock body always runs (return 0 = replay).
fn unmap(image: usize, frame: *mut u64) -> Result<u32> {
    unsafe {
        let ctx = *frame.add(F_RDI) as usize;
        if ctx == 0 || !with_state(|s| s.pending.contains_key(&ctx)) {
            return Ok(STOCK);
        }
        let ret = *frame.add(F_STACK - 1) as usize;
        let flag = *frame.add(F_RSI) as u32;
        if ret == g(image, RET_UNMAP_DISCARD) && flag == 0 {
            abort_map(ctx);
        } else if ret == g(image, RET_UNMAP_PUBLISH) && flag == 1 {
            commit(ctx)?;
        } else {
            abort_map(ctx);
            anyhow::bail!("unverified unmap continuation {ret:#x} flag={flag}");
        }
        Ok(STOCK)
    }
}

/// `01A1A0F0` entry (plane release). A shell dying mid-map must not leave leases or layout state behind.
fn retire(image: usize, frame: *mut u64) -> Result<u32> {
    unsafe {
        let shell = *frame.add(F_RDI) as usize;
        if shell == 0 {
            return Ok(STOCK);
        }
        let vt = rd::<usize>(shell);
        if vt != g(image, VT_TEXTURE) && vt != g(image, VT_TEXTURE_BUILD) {
            return Ok(STOCK);
        }
        let count = rd::<u8>(shell + 0x45) as usize;
        let planes = rd::<usize>(shell + 0x60);
        if planes == 0 || count > 4 {
            return Ok(STOCK);
        }
        for i in 0..count {
            let backing = rd::<usize>(planes + 0x30 * i);
            if backing != 0 {
                discard_backing(image, backing);
            }
        }
    }
    Ok(STOCK)
}

fn discard_backing(image: usize, backing: usize) {
    with_state(|s| {
        for v in s.pending.values_mut() {
            v.retain(|p| !(p.image == image && p.backing == backing));
        }
        s.pending.retain(|_, v| !v.is_empty());
    });
}

/// Drop upload bookkeeping for a backing being retired by the texfamily owner (call from
/// `startup_prim_texfamily::retire_backing`). Pending slices are returned; the image itself lives on
/// through the `Arc` the in-flight copy holds.
pub(crate) fn retire_backing(image: usize, backing: usize) {
    discard_backing(image, backing);
    with_state(|s| {
        s.layouts.remove(&(image, backing));
    });
}

pub(crate) fn retire_all(image: usize) {
    with_state(|s| {
        s.pending.retain(|_, v| {
            v.retain(|p| p.image != image);
            !v.is_empty()
        });
        s.layouts.retain(|k, _| k.0 != image);
    });
}

/// What the (separate) bind worker needs: the last upload that wrote this backing and which
/// subresources hold data (all written subresources are in `SHADER_READ_ONLY_OPTIMAL`; others are
/// still `UNDEFINED`). Sampling a never-written mip is the binder's responsibility.
#[allow(dead_code)]
pub(crate) struct UploadState {
    pub(crate) point: UploadPoint,
    pub(crate) written: Vec<bool>,
    pub(crate) mips: u32,
}

#[allow(dead_code)]
pub(crate) fn upload_state(image: usize, backing: usize) -> Option<UploadState> {
    let nb = resolve_backing(image, backing)?;
    with_state(|s| {
        let l = s.layouts.get(&(image, backing))?;
        if l.generation != nb.generation {
            return None;
        }
        Some(UploadState { point: l.last?, written: l.written.clone(), mips: nb.image.mips })
    })
}

/// Number of staging slices currently held for a map context (diagnostics / fixtures).
#[allow(dead_code)]
pub(crate) fn pending_count(ctx: usize) -> usize {
    with_state(|s| s.pending.get(&ctx).map_or(0, Vec::len))
}

/// True once the upload timeline has passed `point` (polls the queue).
#[allow(dead_code)]
pub(crate) fn upload_complete(point: UploadPoint) -> bool {
    with_uploads(|q| {
        q.collect()?;
        Ok(q.is_complete(point))
    })
    .unwrap_or(false)
}

fn guarded(which: &str, f: impl FnOnce() -> Result<u32>) -> u32 {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(Ok(s)) => s,
        Ok(Err(e)) => {
            eprintln!("ui_texture {which}: {e:#}");
            3
        }
        Err(_) => 3,
    }
}

/// Map callsite `01A1C5B2`. Returns STOCK (replay `call 0133D230`), OK (AL=1) or FAIL (AL=0).
///
/// # Safety
/// `image` is the mapped retail image, `frame` the saved-register frame, `ctx` the live map context.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_ui_texture_map(
    image: usize, frame: *mut u64, ctx: usize, level: u32, extent: u64, base: u32,
) -> u32 {
    guarded("map", || map(image, frame, ctx, level, extent, base))
}

fn abort_map(ctx: usize) {
    // Drop after releasing the ledger lock. Lease drop takes the arena lock.
    let unpublished = with_state(|s| s.pending.remove(&ctx));
    drop(unpublished);
}

/// Shared false exit of 01A1C240. Stock did not expose a successful map, so
/// release all staging slices from partially successful iterations.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_ui_texture_abort_map(ctx: usize) {
    abort_map(ctx);
}

/// Unmap entry `0050A590`. Replay on success or discard; refuse other native completions.
///
/// # Safety
/// As for the map export.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_ui_texture_unmap(image: usize, frame: *mut u64) -> u32 {
    guarded("unmap", || unmap(image, frame))
}

/// Plane release entry `01A1A0F0`. Always STOCK.
///
/// # Safety
/// As for the map export.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_ui_texture_retire(image: usize, frame: *mut u64) -> u32 {
    guarded("retire", || retire(image, frame))
}
