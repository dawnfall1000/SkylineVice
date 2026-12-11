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
//! * `01A1B580`, direct-decode arm (no conversion/resize intermediate and shell +0x48
//!   bits 0/2 clear): `01A1B700 -> 01A1C240` maps each plane through the HAL map context
//!   (vptr `0A3E5BE0`; slot 2 = `01A1C240`, slot 3 = unmap `0050A590`). `01A1C240` fills one 32-byte
//!   ImageData plane per map (`+0` w/h, `+8` pitch, `+10h` size, `+18h` data pointer) from the console map
//!   `MapHairKeyBankWriteSource` (`0133D230`, call `01A1C5B2`) whose input is `desc+30h = backing`,
//!   `+38h = subresource (zero at this callsite)`, `+3Ch = 2` and whose outputs are `desc+0 = CPU pointer`,
//!   `+8 = pitch`, `+0Ch = slice pitch`, `+18h = backing+8 * fmt`. The pointer is the backing's console
//!   address (`backing+0x18`); a texfamily backing leaves it null, so stock maps nothing (returns 0 and the
//!   caller's failure path runs).
//! * Decoder `01A1B743`: `call [src_vtable+0x48](src, ImageData*, convert_fn, 0)` where `src = [shell+0x30]`
//!   is the Scaleform image source and `convert_fn = [[shell+0x58]+0x10]`. It writes pixels only through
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
//! served, except kind 10 where the stock fallback has no safe CPU allocation rule. Borrowed backing
//! ownership (`shell+0x48 bit 2`) is unaffected: the existing-backing arm never
//! reaches `01A1C240`, and a borrowed (non-texfamily) backing is not in the registry so it replays stock.
//!
//! The RawImage fallback uses `raw_update` after the engine has finished producing ImageData.
//! It copies used rows from verified CPU planes, including mip chains; glyph writers upload only
//! their rectangles. Unsupported native converter/layout paths stop at the producer, not inside AGC.
//! Map-loop levels are taken from the stock loop, not the legacy descriptor's constant subresource zero.

#[path = "startup_ui_raw_image.rs"]
mod raw_update;

use anyhow::{ensure, Context, Result};
use ash::vk;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use crate::startup_prim_texfamily::{
    publish_upload_layout, resolve_backing, tracked_upload_layout, NativeBacking,
};
use crate::stream_upload::with_eager_texture_upload;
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
const GLYPH_RECT: usize = 0x01C3_4714;
const ATLAS_RECTS: usize = 0x08EE_288B;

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

/// Software row rule for the uncompressed Scaleform formats in the stock
/// helper `08EDB780`, plus the mapped FP32 producer's independent contract.
pub(crate) fn engine_row_bytes(format_dword: u32, width: u32) -> Option<u32> {
    let f = format_dword & 0xFFF;
    match f {
        9 | 100 | 101 | 200 | 201 => Some(width),
        1 | 2 => width.checked_mul(4),
        // Retail extension: 005103A4 -> 09EF8C78. The decoder at
        // 01A1C8F0 writes four FP32 channels (16 * source.width).
        10 => width.checked_mul(16),
        3 | 4 => Some(width.checked_mul(3)?.checked_add(3)? & !3),
        21 => width.checked_mul(2),
        _ => None,
    }
}

/// Verify the HAL's software format and row callback, independent of the
/// shared engine-selector -> Vulkan mapping. 09EF8BD0, stride 24 (+0/+4/+8).
fn sf_descriptor(format: u32, selector: u8, converter: usize) -> bool {
    matches!(
        (format, selector, converter),
        (1, 0x1c, 0x01A1D5F0)
            | (2, 0x57, 0x01A1D5F0)
            | (3, 0x1c, 0x08EF0510)
            | (4, 0x57, 0x08EF0510)
            | (9, 0x41, 0x01A1D5F0)
            | (10, 0x02, 0x01A1D5F0)
            | (21, 0x1c, 0x08EF0720 | 0x08F0A520)
            | (50, 0x47, 0x01A1D5F0)
            | (51, 0x4a, 0x01A1D5F0)
            | (52, 0x4d, 0x01A1D5F0)
            | (53, 0x62, 0x01A1D5F0)
            | (101, 0x1c, 0x08EF0790)
            | (200, 0x3d, 0x01A1D5F0)
    )
}

#[derive(Clone, Copy, Debug)]
struct PlaneLayout {
    row: usize,
    rows: usize,
    align: u64,
}

impl PlaneLayout {
    fn new(selector: u8, width: u32, height: u32) -> Result<Self> {
        let f = crate::vk_formats::engine_format_to_vk(selector, 0)
            .context("no shared engine format")?;
        ensure!(width != 0 && height != 0, "empty plane");
        let row = width.div_ceil(f.block_extent.width) as usize * f.bytes_per_block as usize;
        Ok(Self {
            row,
            rows: height.div_ceil(f.block_extent.height) as usize,
            align: u64::from(f.bytes_per_block),
        })
    }

    fn bytes(self) -> Result<usize> {
        self.row
            .checked_mul(self.rows)
            .context("plane size overflow")
    }
}

struct Pending {
    image: usize,
    backing: usize,
    native: std::sync::Arc<NativeBacking>,
    mip: u32,
    layer: u32,
    lease: WriteLease,
    site: usize,
    format: u32,
    source_pitch: usize,
    mapped_ptr: usize,
    rect: Option<vk::Rect2D>,
    glyph_updates: Vec<(vk::Rect2D, WriteLease, usize)>,
    glyph_only: bool,
}

impl Pending {
    fn diagnostic(&self) -> String {
        let extent = crate::stream_upload::image_mip_extent(self.native.image.extent, self.mip);
        format!(
            "ELF {:08X} backing={:#x} sf_fmt={:#x} engine_fmt={:#x} extent={}x{} pitch={} mip={}",
            self.site,
            self.backing,
            self.format,
            self.native.desc.fmt,
            extent.width,
            extent.height,
            self.source_pitch,
            self.mip
        )
    }
}

struct Layout {
    generation: u64,
    written: Vec<bool>, // layer * mips + mip
    last: Option<UploadPoint>,
}

#[derive(Default)]
struct State {
    pending: HashMap<usize, Vec<Pending>>,    // by map context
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
        old_layout: if written {
            vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
        } else {
            vk::ImageLayout::UNDEFINED
        },
        new_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
        // Order prior sampled reads and make earlier writes available before replacing pixels.
        before: if written {
            AccessScope {
                stages: vk::PipelineStageFlags2::ALL_COMMANDS,
                access: vk::AccessFlags2::MEMORY_WRITE,
            }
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
fn map(
    image: usize,
    frame: *mut u64,
    ctx: usize,
    level: u32,
    extent_at: *mut u64,
    base: u32,
) -> Result<u32> {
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
        let Some(nb) = resolve_backing(image, backing) else {
            return Ok(STOCK);
        };
        let fmt = rd::<u32>(ctx + 24);
        let code = nb.desc.fmt;
        // Stock derives the initial extent using ctx+0x10 before it writes
        // the requested base mip there. Use the actual incoming request.
        let extent = rd::<u64>(extent_at as usize);
        let (w, h) = base
            .checked_add(level)
            .filter(|&m| m < nb.image.mips && m < 32)
            .map(|m| {
                (
                    (nb.image.extent.width >> m).max(1),
                    (nb.image.extent.height >> m).max(1),
                )
            })
            .unwrap_or((extent as u32, (extent >> 32) as u32));
        let layout = PlaneLayout::new(code, w, h);
        let pitch = layout.as_ref().map(|l| l.row).ok();
        let mapped = (|| -> Result<()> {
            let ni = &nb.image;
            let mip = base
                .checked_add(level)
                .filter(|&m| m < ni.mips && m < 32)
                .context("mip outside image")?;
            // ctx+0x10 is not published until 01A1C790. Use its incoming
            // base argument, not stale context contents from an older map.
            ensure!(
                rd::<u32>(desc + 0x38) == 0 && ni.layers == 1 && ni.extent.depth == 1,
                "unexpected layer or map kind"
            );
            ensure!(
                !nb.image.depth
                    && nb.desc.samples == 0
                    && ni.usage.contains(vk::ImageUsageFlags::TRANSFER_DST),
                "not a single-sampled transfer-dst colour backing"
            );

            ensure!(
                fmt & !0x0010_0fff == 0
                    && matches!(
                        (fmt & 0xfff, code),
                        (1 | 3 | 21 | 101, 0x1c)
                            | (2 | 4, 0x57)
                            | (9, 0x41)
                            | (10, 0x02)
                            | (50, 0x47)
                            | (51, 0x4a)
                            | (52, 0x4d)
                            | (53, 0x62)
                            | (200, 0x3d)
                    ),
                "unverified mapped plane format"
            );
            let layout = layout?;
            let (bytes, align) = target(&nb, mip, 0, false).staging_layout()?;
            ensure!(
                layout.bytes()? == bytes && layout.align == align,
                "native block layout disagrees with engine plane"
            );
            ensure!(
                !with_state(|s| s
                    .pending
                    .get(&ctx)
                    .is_some_and(|v| v.iter().any(|p| p.backing == backing && p.mip == mip))),
                "duplicate mapped subresource"
            );
            let arena = with_uploads(|q| Ok(q.arena()))?;
            let mut lease = reserve(&arena, bytes, align)?;
            let row = u32::try_from(layout.row)?;
            let slice = u32::try_from(bytes)?;
            let mapped_ptr = lease.as_mut_ptr() as usize;
            // Only CPU-plane map outputs. No console addresses/descriptors
            // are created; the decoder intentionally receives native pitch.
            wr::<u32>(
                desc + 24,
                rd::<u32>(backing + 8).wrapping_mul(rd::<u16>(backing + 12) as u32 & 0xfff),
            );
            wr::<usize>(desc, mapped_ptr);
            wr::<u32>(desc + 8, row);
            wr::<u32>(desc + 12, slice);
            wr::<u64>(extent_at as usize, u64::from(w) | (u64::from(h) << 32));
            with_state(|s| {
                s.pending.entry(ctx).or_default().push(Pending {
                    image,
                    backing,
                    native: nb,
                    mip,
                    layer: 0,
                    lease,
                    site: 0x01A1C5B2,
                    format: fmt,
                    source_pitch: layout.row,
                    mapped_ptr,
                    rect: None,
                    glyph_updates: Vec::new(),
                    glyph_only: false,
                })
            });
            Ok(())
        })();
        if let Err(e) = mapped {
            eprintln!(
                "ui_texture map ELF 01A1C5B2: backing={backing:#x} sf_fmt={fmt:#x} engine_fmt={code:#x} extent={w}x{h} pitch={pitch:?} mip={base}+{level}: {e:#}"
            );
            // Stock's fallback RawImage allocator has no software row rule
            // for kind 10. Do not send that decoder to a zero-size plane.
            if fmt & 0xfff == 10 {
                return Ok(3);
            }
            return Ok(FAIL);
        }
        Ok(OK)
    }
}

/// Keep the software plane's byte span consistent with its native map.
/// The returned pitch/pointer and span now describe the same allocation.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_ui_texture_plane_size(
    ctx: usize,
    stock: usize,
    ptr: usize,
) -> usize {
    with_state(|s| {
        s.pending
            .get(&ctx)
            .and_then(|v| v.iter().find(|p| p.mapped_ptr == ptr))
            .map_or(stock, |p| p.lease.len())
    })
}

/// 01C34714: the glyph writer has obtained the mapped plane but has not
/// yet addressed its destination. XMM0 = u16{x,y,width,height}, RBX = source,
/// RCX = source pitch, and R14+0x20 = ImageData plane. Coordinates here are
/// byte columns because the mapped atlas is one byte per texel (format 9).
unsafe fn glyph_rect(
    image: usize,
    entry: usize,
    source: usize,
    pitch: usize,
    xywh: u64,
) -> Result<u32> {
    if entry == 0 {
        return Ok(STOCK);
    }
    let at = unsafe { rd::<usize>(entry + 0x20) };
    if at == 0 {
        return Ok(STOCK);
    }
    let plane = unsafe { raw_update::Plane::read(at) };
    let owned = with_state(|s| {
        s.pending.iter().find_map(|(&ctx, items)| {
            items
                .iter()
                .find(|p| p.image == image && p.mapped_ptr == plane.data)
                .map(|p| (ctx, p.backing, p.native.clone(), p.format, p.mip, p.layer))
        })
    });
    let Some((ctx, backing, native, format, mip, layer)) = owned else {
        return Ok(STOCK);
    };
    let [x, y, w, h] = std::array::from_fn(|i| ((xywh >> (16 * i)) & 0xffff) as u32);
    with_state(|s| {
        if let Some(p) = s
            .pending
            .get_mut(&ctx)
            .and_then(|v| v.iter_mut().find(|p| p.mapped_ptr == plane.data))
        {
            p.glyph_only = true;
        }
    });
    if h == 0 || w == 0 {
        return Ok(OK);
    } // stock has no rows to copy
    let update = (|| -> Result<()> {
        ensure!(
            format == 9 && native.desc.fmt == 0x41,
            "mapped glyph atlas is not A8"
        );
        let rect = vk::Rect2D {
            offset: vk::Offset2D {
                x: x as i32,
                y: y as i32,
            },
            extent: vk::Extent2D {
                width: w,
                height: h,
            },
        };
        let (bytes, align) = target(&native, mip, layer, true).rect_layout(rect)?;
        ensure!(
            x + w <= plane.width && y + h <= plane.height,
            "rectangle outside mapped plane"
        );
        let layout = PlaneLayout::new(native.desc.fmt, w, h)?;
        let size = pitch
            .checked_mul(h.saturating_sub(1) as usize)
            .and_then(|i| i.checked_add(layout.row))
            .context("glyph source span overflow")?;
        let src = raw_update::Plane {
            width: w,
            height: h,
            pitch,
            size,
            data: source,
        };
        let arena = with_uploads(|q| Ok(q.arena()))?;
        let mut lease = reserve(&arena, bytes, align)?;
        unsafe { raw_update::copy_rows(src, layout, lease.as_mut_ptr())? };
        with_state(|s| {
            s.pending
                .get_mut(&ctx)
                .and_then(|v| {
                    v.iter_mut().find(|p| {
                        p.mapped_ptr == plane.data
                            && p.backing == backing
                            && p.native.generation == native.generation
                    })
                })
                .map(|p| p.glyph_updates.push((rect, lease, pitch)))
        })
        .context("glyph map retired before recording")?;
        Ok(())
    })();
    update.with_context(|| format!("ELF {GLYPH_RECT:08X} backing={backing:#x} sf_fmt={format:#x} engine_fmt={:#x} extent={}x{} pitch={pitch} mapped_pitch={} rect={x},{y}+{w}x{h} mip={mip}", native.desc.fmt, plane.width, plane.height, plane.pitch))?;
    Ok(OK)
}

/// # Safety
/// Live R14/RBX/ECX/XMM0 of the verified glyph write edge.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_ui_texture_glyph_rect(
    image: usize,
    entry: usize,
    source: usize,
    pitch: usize,
    xywh: u64,
) -> u32 {
    guarded("glyph rectangle ELF 01C34714", || unsafe {
        glyph_rect(image, entry, source, pitch, xywh)
    })
}

/// Software atlas flush: the title gathered its 56-byte update records and
/// resolved their destination texture. Upload the real CPU rectangles before
/// the console mapper takes its lock; the caller retains queue cleanup.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_ui_texture_atlas_rects(
    image: usize,
    shell: usize,
    entry: usize,
    records: usize,
    source: usize,
) -> u32 {
    guarded("atlas rectangles ELF 08EE288B", || unsafe {
        atlas_rects(image, shell, entry, records, source)
    })
}

unsafe fn atlas_rects(
    image: usize,
    shell: usize,
    entry: usize,
    records: usize,
    source: usize,
) -> Result<u32> {
    let roots = unsafe { rd::<usize>(shell + 0x60) };
    if roots == 0 {
        return Ok(STOCK);
    }
    let backing = unsafe { rd::<usize>(roots) };
    let Some(native) = resolve_backing(image, backing) else {
        return Ok(STOCK);
    };
    let fmt = unsafe { rd::<usize>(shell + 0x58) };
    let fmt = if fmt == 0 {
        0
    } else {
        unsafe { rd::<u32>(fmt + 8) }
    };
    let base = unsafe { raw_update::Plane::read(source) };
    let count = unsafe { rd::<u32>(entry + 0x6c) } as usize;
    let diag = |pitch| {
        format!("ELF {ATLAS_RECTS:08X} backing={backing:#x} sf_fmt={fmt:#x} engine_fmt={:#x} extent={}x{} pitch={pitch}", native.desc.fmt, native.image.extent.width, native.image.extent.height)
    };
    (|| -> Result<()> {
        ensure!(
            count > 0
                && records != 0
                && records.checked_add(56 * count).is_some()
                && unsafe { rd::<u8>(shell + 0x45) } == 1
                && native.image.mips == 1
                && native.image.layers == 1
                && native.image.extent.depth == 1
                && fmt == 9
                && native.desc.fmt == 0x41
                && native
                    .image
                    .usage
                    .contains(vk::ImageUsageFlags::TRANSFER_DST),
            "unverified A8 atlas destination or record table"
        );
        for i in 0..count {
            let record = records + 56 * i;
            let src = unsafe { raw_update::Plane::read(record) };
            let update = (|| -> Result<()> {
                let [x, y, x1, y1]: [u32; 4] =
                    std::array::from_fn(|j| unsafe { rd(record + 32 + j * 4) });
                let w = x1.checked_sub(x).context("reversed x extent")?;
                let h = y1.checked_sub(y).context("reversed y extent")?;
                if w == 0 || h == 0 {
                    return Ok(());
                }
                ensure!(
                    unsafe { rd::<u32>(record + 48) } == 0,
                    "unexpected atlas plane"
                );
                let rect = vk::Rect2D {
                    offset: vk::Offset2D {
                        x: i32::try_from(x)?,
                        y: i32::try_from(y)?,
                    },
                    extent: vk::Extent2D {
                        width: w,
                        height: h,
                    },
                };
                let (bytes, align) = target(&native, 0, 0, true).rect_layout(rect)?;
                let src = atlas_source(base, src, w, h)?;
                let arena = with_uploads(|q| Ok(q.arena()))?;
                let mut lease = reserve(&arena, bytes, align)?;
                unsafe {
                    raw_update::copy_rows(
                        src,
                        PlaneLayout::new(native.desc.fmt, w, h)?,
                        lease.as_mut_ptr(),
                    )?;
                }
                submit_items(
                    vec![Pending {
                        image,
                        backing,
                        native: Arc::clone(&native),
                        mip: 0,
                        layer: 0,
                        lease,
                        site: ATLAS_RECTS,
                        format: fmt,
                        source_pitch: src.pitch,
                        mapped_ptr: 0,
                        rect: Some(rect),
                        glyph_updates: Vec::new(),
                        glyph_only: false,
                    }],
                    true,
                )?;
                Ok(())
            })();
            update.with_context(|| format!("{} record={i}", diag(src.pitch)))?;
        }
        Ok(())
    })()
    .with_context(|| diag(base.pitch))?;
    Ok(OK)
}

fn atlas_source(
    base: raw_update::Plane,
    mut src: raw_update::Plane,
    w: u32,
    h: u32,
) -> Result<raw_update::Plane> {
    ensure!(
        base.pitch != 0 && base.pitch == src.pitch && base.data != 0,
        "invalid atlas source pitch"
    );
    let offset = src
        .data
        .checked_sub(base.data)
        .context("atlas source before plane")?;
    let (x, y) = (offset % base.pitch, offset / base.pitch);
    ensure!(
        base.pitch >= base.width as usize
            && x.checked_add(w as usize)
                .is_some_and(|end| end <= base.width as usize)
            && y.checked_add(h as usize)
                .is_some_and(|end| end <= base.height as usize),
        "glyph source rectangle outside software atlas"
    );
    src.size = base
        .size
        .checked_sub(offset)
        .context("glyph source after software atlas")?;
    src.width = w;
    src.height = h;
    Ok(src)
}

#[cfg(test)]
#[test]
fn raw_image_atlas_rect_rebases_padded_rows_without_reading_neighbors() -> Result<()> {
    let data = [1u8, 2, 3, 4, 0xee, 5, 6, 7, 8, 0xff, 9, 10, 11, 12];
    let base = raw_update::Plane {
        width: 4,
        height: 3,
        pitch: 5,
        size: data.len(),
        data: data.as_ptr() as usize,
    };
    let src = raw_update::Plane {
        data: base.data + 6,
        ..base
    };
    let mut dst = [0; 4];
    unsafe {
        raw_update::copy_rows(
            atlas_source(base, src, 2, 2)?,
            PlaneLayout::new(0x41, 2, 2)?,
            dst.as_mut_ptr(),
        )?;
    }
    assert_eq!(dst, [6, 7, 10, 11]);
    assert!(atlas_source(base, src, 4, 2).is_err());
    assert!(atlas_source(base, src, 1, 3).is_err());
    Ok(())
}

/// Seal and submit the pending maps of `ctx`. The decoder has returned (single guest thread), so every
/// staging byte is initialised.
fn commit(ctx: usize) -> Result<Option<UploadPoint>> {
    let items = with_state(|s| s.pending.remove(&ctx));
    let Some(items) = items else { return Ok(None) };
    if items.iter().any(|p| p.glyph_only) {
        ensure!(
            items.len() == 1,
            "{}: glyph update is not a single plane",
            items[0].diagnostic()
        );
        let mut p = items.into_iter().next().unwrap();
        let mut last = None;
        for (rect, lease, pitch) in p.glyph_updates.drain(..) {
            // Separate batches on the eager path preserve order even when
            // two queued glyph rectangles overlap in the same mip.
            last = submit_items(
                vec![Pending {
                    image: p.image,
                    backing: p.backing,
                    native: p.native.clone(),
                    mip: p.mip,
                    layer: p.layer,
                    lease,
                    site: GLYPH_RECT,
                    format: p.format,
                    source_pitch: pitch,
                    mapped_ptr: 0,
                    rect: Some(rect),
                    glyph_updates: Vec::new(),
                    glyph_only: false,
                }],
                false,
            )?;
        }
        return Ok(last);
    }
    submit_items(items, false)
}

fn submit_items(items: Vec<Pending>, reject_map_overlap: bool) -> Result<Option<UploadPoint>> {
    use crate::startup_reader_chokes as chokes;
    let mut eager = Vec::new();
    let mut rewrites = Vec::new();
    for p in items {
        let check = (|| -> Result<bool> {
            ensure!(
                resolve_backing(p.image, p.backing)
                    .is_some_and(|live| live.generation == p.native.generation),
                "native texture backing changed during decode"
            );
            if reject_map_overlap {
                ensure!(
                    !with_state(|s| s
                        .pending
                        .values()
                        .flatten()
                        .any(|other| other.image == p.image
                            && other.backing == p.backing
                            && other.native.generation == p.native.generation)),
                    "concurrent CPU map"
                );
            }
            Ok(tracked_upload_layout(p.image, p.native.image.image)?.is_some())
        })();
        if check.with_context(|| p.diagnostic())? {
            rewrites.push(p);
        } else {
            eager.push(p);
        }
    }
    let mut point = None;
    if let Some(first) = eager.first() {
        let diag = first.diagnostic();
        point = Some(submit_eager(eager).context(diag)?);
    }
    if let Some(first) = rewrites.first() {
        let image = first.image;
        let diagnostic = first.diagnostic();
        let mut items = Some(rewrites);
        let recorded = chokes::try_with_recording(image, &mut |rec| {
            let items = items.take().context("UI upload recorder called twice")?;
            // Whole-image reader ledger: never adopt a whole image when a
            // producer has only initialized some of its mip levels.
            for p in &items {
                ensure!(
                    tracked_upload_layout(image, p.native.image.image)?.is_some(),
                    "{}: tracked image disappeared before recording",
                    p.diagnostic()
                );
            }
            for p in items {
                let diag = p.diagnostic();
                (|| -> Result<()> {
                    let n = &p.native.image;
                    let write = chokes::NativeBinding::Image {
                        owner: "Scaleform CPU plane", dimensions: (n.mips, n.layers),
                        role: chokes::ImageRole::Sampled,
                        image: n.image,
                        view: vk::ImageView::null(),
                        format: n.format,
                        extent: n.extent,
                        usage: n.usage,
                        clear: None,
                        lease: n.clone(),
                        range: vk::ImageSubresourceRange::default()
                            .aspect_mask(vk::ImageAspectFlags::COLOR)
                            .level_count(n.mips)
                            .layer_count(n.layers),
                    };
                    // SAFETY: the title's decode completed before the commit.
                    let filled = Arc::new(unsafe { p.lease.assume_filled() });
                    let (buffer, offset) = filled.flush_for_recording(rec.device)?;
                    (rec.retain)(filled)?;
                    chokes::use_image(rec, image, &write, chokes::ImageUse::TransferDst)?;
                    let (origin, extent) = p.rect.map_or_else(
                        || {
                            (
                                vk::Offset3D::default(),
                                crate::stream_upload::image_mip_extent(n.extent, p.mip),
                            )
                        },
                        |r| {
                            (
                                vk::Offset3D {
                                    x: r.offset.x,
                                    y: r.offset.y,
                                    z: 0,
                                },
                                vk::Extent3D {
                                    width: r.extent.width,
                                    height: r.extent.height,
                                    depth: 1,
                                },
                            )
                        },
                    );
                    let region = vk::BufferImageCopy::default()
                        .buffer_offset(offset)
                        .image_subresource(
                            vk::ImageSubresourceLayers::default()
                                .aspect_mask(vk::ImageAspectFlags::COLOR)
                                .mip_level(p.mip)
                                .base_array_layer(p.layer)
                                .layer_count(1),
                        )
                        .image_offset(origin)
                        .image_extent(extent);
                    unsafe {
                        rec.device.cmd_copy_buffer_to_image(
                            rec.command,
                            buffer,
                            n.image,
                            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                            &[region],
                        )
                    };
                    chokes::use_image(rec, image, &write, chokes::ImageUse::Sampled)
                })()
                .context(diag)?;
            }
            Ok(())
        })
        .with_context(|| diagnostic.clone())?;
        if recorded {
            return Ok(point);
        }
        return submit_eager(items.context("recorder consumed upload without recording")?)
            .map(Some)
            .context(diagnostic);
    }
    Ok(point)
}

fn submit_eager(items: Vec<Pending>) -> Result<UploadPoint> {
    with_uploads(|q| {
        q.collect()?;
        let mut keys = Vec::new();
        let mut copies = Vec::new();
        for p in items {
            ensure!(
                resolve_backing(p.image, p.backing)
                    .is_some_and(|live| live.generation == p.native.generation),
                "native texture backing changed during decode"
            );
            let handle = p.native.image.image;
            let written = with_state(|s| {
                s.layouts
                    .get(&(p.image, p.backing))
                    .filter(|l| l.generation == p.native.generation)
                    .and_then(|l| {
                        l.written
                            .get((p.layer * p.native.image.mips + p.mip) as usize)
                    })
                    .copied()
                    .unwrap_or(false)
            });
            // If there is no active recording, the tracked layout was
            // submitted on this queue. Respect it even for a non-UI producer.
            let tracked = tracked_upload_layout(p.image, handle)?;
            ensure!(
                p.rect.is_none() || (p.format == 9 && p.native.desc.fmt == 0x41),
                "{}: first-use rectangle contract is only verified for glyph atlases",
                p.diagnostic()
            );
            // A glyph atlas allocates entries individually. Unwritten texels
            // stay undefined on first use; subsequent writes preserve the
            // defined glyph rectangles. `written` tracks the mip's layout,
            // not whether every texel has been written.
            let mut tgt = target(&p.native, p.mip, p.layer, written || tracked.is_some());
            if let Some(layout) = tracked {
                tgt.old_layout = layout;
            }
            keys.push((
                p.image,
                p.backing,
                p.native.generation,
                p.native.image.mips,
                p.native.image.layers,
                p.mip,
                p.layer,
                handle,
                tracked.is_some(),
            ));
            // SAFETY: the decoder returned before unmap; nothing else holds the slice.
            let filled = unsafe { p.lease.assume_filled() };
            copies.push(match p.rect {
                Some(rect) => UploadCopy::ImageRect(filled, tgt, rect),
                None => UploadCopy::Image(filled, tgt),
            });
        }
        let publish = |(image, backing, generation, mips, layers, mip, layer, handle, tracked),
                       point| {
            let complete = with_state(|s| {
                let l = s.layouts.entry((image, backing)).or_insert_with(|| Layout {
                    generation,
                    written: vec![false; (mips * layers) as usize],
                    last: None,
                });
                if l.generation != generation {
                    *l = Layout {
                        generation,
                        written: vec![false; (mips * layers) as usize],
                        last: None,
                    };
                }
                l.written[(layer * mips + mip) as usize] = true;
                l.last = Some(point);
                tracked || l.written.iter().all(|&written| written)
            });
            publish_upload_layout(
                image,
                handle,
                complete.then_some(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL),
            )
        };
        // Consecutive atlas rectangles may overlap and must be submitted in
        // order. If the finite queue is full, wait only on its oldest receipt
        // and retry the still-owned batch (submit has not consumed it).
        let point = loop {
            match unsafe { q.submit(&mut copies) } {
                Err(UploadError::Backpressure) if q.wait_for_oldest()? => continue,
                other => break other?,
            }
        };
        for key in keys {
            publish(key, point)?;
        }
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
        let release = [RET_UNMAP_PUBLISH, 0x08EF13D0, 0x036E4C5B, 0x08EF1E14];
        if (ret == g(image, RET_UNMAP_DISCARD) || ret == g(image, 0x08EF1B39)) && flag == 0 {
            abort_map(ctx);
        } else if flag == 1
            && (release.into_iter().any(|s| ret == g(image, s)) || ret == g(image, 0x08EF1B39))
        {
            commit(ctx)?;
        } else {
            let diagnostic = with_state(|s| {
                s.pending
                    .get(&ctx)
                    .and_then(|v| v.first())
                    .map(Pending::diagnostic)
            });
            abort_map(ctx);
            anyhow::bail!(
                "{}: unverified unmap 0050A590 continuation {ret:#x} flag={flag}",
                diagnostic.unwrap_or_default()
            );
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
        Some(UploadState {
            point: l.last?,
            written: l.written.clone(),
            mips: nb.image.mips,
        })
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
    image: usize,
    frame: *mut u64,
    ctx: usize,
    level: u32,
    extent_at: *mut u64,
    base: u32,
) -> u32 {
    guarded("map ELF 01A1C5B2", || {
        map(image, frame, ctx, level, extent_at, base)
    })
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
