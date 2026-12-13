//! r167: native owner of streamed world textures (mip streaming).
//!
//! Title path (probe run r167a): `ProcessRetailDeferredStreamingReleases` 002EDA50 ->
//! `CreateRetailStreamingTextureBacking` 03004DA0 creates the backing at 03005990
//! (`01BCBCD0`, return 03005995) with a placement in the streamed window and no texels;
//! the title then queues file reads into those pages. When the carrying lane has retired, the
//! second loop of 002EDA50 installs the pages in the backing and calls
//! `RebuildRetailStreamedTextureView` 0133FEE0(backing, request) (four callers, all in this path:
//! 002EDEEE, 002EE879, 0300521C, 030053C0). At that call the backing record (0x80 bytes, vtable
//! 0A398C50) holds the resident texture: +8 u32 element count, +12 u16 (& 0xFFF bytes per
//! element), +16 flags (0x981), +24 data address (texels present), +40 inline view (= +0x60),
//! +56 the 16-byte description, +0x54 total bytes. The bytes are one complete console surface
//! chain for exactly that description (checked offline with the general surface planner: its
//! footprint equals count * bytes for every r167a record but format 0x0B). The byte after the
//! engine format is the console tile mode: small textures carry mode 5, larger and array ones
//! mode 9 (SW_64KB_S). Layout and detile go through the shared TXD path (`plan_txd_layout` /
//! `detile_mip`), so mode 9 is served as soon as that path admits it (branch r169/tile9); until
//! then a mode-9 texture gets its native image without content (observed once, never refused).
//!
//! Ownership (decision, r167): the CPU record stays stock (its inline view is a stock console
//! descriptor that no native consumer reads). The native image is created and published in the
//! texfamily backing registry (`resolve_backing`) keyed by the stock record at the FIRST
//! 0133FEE0 call with texels, not at 03005995: the 01BCBCD0 hook runs before stock and has no
//! record address to key by when stock creates the record, and creating here means a published
//! image always holds texels. A later call with a different description (not observed) replaces
//! the native backing. A call with zero bytes (03004DA0 ~0300519x..030053C0, pages released)
//! marks the image's content invalid and reads nothing. The texels are detiled and copied into
//! upload staging inside the hook: the title may release the pages later without telling us.
//! Release: the texfamily destructor retire cut at 002F2630 / 002F2490 (`free` which 1), which
//! 002EDA50 (002F2490, 002F2630 x2), 03004DA0 (002F2490 x2) and 00C87990 (devirtualised
//! `call 2F2630`) all reach.

use crate::startup_prim_texfamily::{self as tex, Desc, StreamedState};
use anyhow::{Context, Result, ensure};
use sv_stream_bridge::startup_surface_layout::txd_storage_geometry;
use sv_stream_bridge::startup_txd_layout::{TxdLayout, TxdSourceDesc, plan_txd_layout};

const PE: usize = 0x10000;

// Fixed-size telemetry: no retained asset names, pointers or error strings. Counters are
// process cumulative and saturating; callers compare snapshots around a scene lifecycle.
use std::sync::atomic::{AtomicU64, Ordering};
static CALLS: AtomicU64 = AtomicU64::new(0);
static RELEASES: AtomicU64 = AtomicU64::new(0);
static LAYOUT_FAILURES: AtomicU64 = AtomicU64::new(0);
static ALLOCATION_FAILURES: AtomicU64 = AtomicU64::new(0);
static READ_FAILURES: AtomicU64 = AtomicU64::new(0);
static UPLOAD_FAILURES: AtomicU64 = AtomicU64::new(0);
static UPLOADED_MIPS: AtomicU64 = AtomicU64::new(0);
static UPLOADED_BYTES: AtomicU64 = AtomicU64::new(0);

fn count(counter: &AtomicU64, amount: u64) {
    let _ = counter.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| Some(n.saturating_add(amount)));
}

/// Upload requests accepted by the existing queue, not GPU completions. File I/O completion,
/// publication and last GPU use remain distinct events. Snapshot fields are individually atomic,
/// not a transaction across concurrent producers. No counter reset races with live requests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StreamedUploadStats {
    pub calls: u64,
    pub content_releases: u64,
    pub layout_failures: u64,
    pub allocation_failures: u64,
    pub source_read_failures: u64,
    pub upload_failures: u64,
    pub submitted_mips: u64,
    pub submitted_bytes: u64,
}

pub fn upload_stats() -> StreamedUploadStats {
    StreamedUploadStats {
        calls: CALLS.load(Ordering::Relaxed),
        content_releases: RELEASES.load(Ordering::Relaxed),
        layout_failures: LAYOUT_FAILURES.load(Ordering::Relaxed),
        allocation_failures: ALLOCATION_FAILURES.load(Ordering::Relaxed),
        source_read_failures: READ_FAILURES.load(Ordering::Relaxed),
        upload_failures: UPLOAD_FAILURES.load(Ordering::Relaxed),
        submitted_mips: UPLOADED_MIPS.load(Ordering::Relaxed),
        submitted_bytes: UPLOADED_BYTES.load(Ordering::Relaxed),
    }
}

/// The backing record fields read at 0133FEE0 (offsets in the 0x80-byte record).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StreamedRecord {
    pub vptr: usize,
    pub count: u32,
    pub element_bytes: u16,
    pub flags: u16,
    pub data: usize,
    pub inline_view: usize,
    pub desc: Desc,
    pub total: u32,
}

fn u16_at(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}
fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}
fn u64_at(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().unwrap())
}

/// The 16-byte engine description (same layout as `read_desc`).
pub fn decode_desc(b: &[u8]) -> Desc {
    Desc {
        w: u16_at(b, 0),
        h: u16_at(b, 2),
        cnt: u16_at(b, 4),
        kind: b[6],
        fmt: b[7],
        tile: b[8],
        samples: b[9],
        mips: b[10],
        f11: u16_at(b, 11),
        f13: b[13],
    }
}

impl StreamedRecord {
    pub fn decode(b: &[u8; 0x80]) -> Self {
        Self {
            vptr: u64_at(b, 0) as usize,
            count: u32_at(b, 8),
            element_bytes: u16_at(b, 12) & 0xFFF,
            flags: u16_at(b, 16),
            data: u64_at(b, 24) as usize,
            inline_view: u64_at(b, 40) as usize,
            desc: decode_desc(&b[56..72]),
            total: u32_at(b, 0x54),
        }
    }

    /// `count * (bytes per element)`: the resident chain's byte size (0 = pages released).
    pub fn bytes(&self) -> u64 {
        u64::from(self.count) * u64::from(self.element_bytes)
    }
}

/// The 32-byte request passed to 0133FEE0 (a `ViewReq`): dword 0 = 2, +8 = 15 mips,
/// +0x10 = 0xFFF layers, +0x14 = number of top levels of the full texture the resident chain
/// omits (0, 1 or 3 in r167a), +0x1C = 0x10.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StreamedRequest {
    pub op: u32,
    pub first_mip: u32,
    pub mips: u32,
    pub layers: u32,
    pub dropped_levels: u32,
}

impl StreamedRequest {
    pub fn decode(b: &[u8; 32]) -> Self {
        Self { op: u32_at(b, 0), first_mip: u32_at(b, 4), mips: u32_at(b, 8), layers: u32_at(b, 0x10), dropped_levels: u32_at(b, 0x14) }
    }
}

/// Which of the four stock calls returned to `ret_elf` (ELF VA of the return word).
pub fn caller_index(ret_elf: usize) -> Option<usize> {
    caller_returns().iter().position(|&r| r == ret_elf)
}

pub fn caller_returns() -> [usize; 4] {
    use sv_core::sym;
    [
        sym!("StreamedTextureViewCallDeferredReleaseA") + 5,
        sym!("StreamedTextureViewCallDeferredReleaseB") + 5,
        sym!("StreamedTextureViewCallCreateBackingA") + 5,
        sym!("StreamedTextureViewCallCreateBackingB") + 5,
    ]
}

/// Storage geometry of an engine format through the title's base format table
/// (`RenderConfigurationFormatMap`, the lookup the TXD path uses).
pub fn storage_geometry(hw_format: u32) -> Option<(u32, [u32; 2])> {
    txd_storage_geometry(u8::try_from(hw_format).ok()?)
}

/// Creation flags of a streamed backing (03005990: r8 = 8) and request dword 0 of its view
/// rebuild (0133FEE0: 2): the TXD sampled-view precondition `(texture flags, selector) ==
/// (0x8, 2)` is fed with these, since a streamed record has no TXD texture +0xE / +0x4C.
pub const STREAMED_VIEW_FLAGS: u16 = 0x8;
pub const STREAMED_VIEW_SELECTOR: u16 = 2;

/// Sampled Vulkan format and component mapping of a streamed texture: the TXD sampled mapping
/// (`resolve_txd_sampled_view`), as streamed textures are sampled-only resident chains.
///
/// Two streamed formats outside the TXD set come from the same base table rows
/// (`RenderConfigurationFormatMap` 09E8DF00 + 8 * (fmt - 2): base format, routing word) and the
/// shared `vk_formats` table: 0x5B = (0x82, 0xF2E), the sRGB twin of 0x57 (base 0x38, same
/// 0xF2E routing: B and R exchanged), stored like 0x1D (base 0x82); 0x60 = (0xB4, 0x3AC), the
/// signed twin of BC6H 0x5F (base 0xB3, same 0x3AC routing: alpha one), 16-byte 4x4 blocks.
/// Inference from the table rows, not a traced stock selector call. 0x0B = (0x41, 0xFAC) stays unmapped: with the eight
/// bytes per texel the shared table gives it, the planner's footprint of the r167a 128x4 record
/// is not 0x1000 bytes, so its storage geometry is not established.
pub fn sampled_view(fmt: u8) -> Result<crate::startup_txd_view::TxdSampledView> {
    use ash::vk::{ComponentMapping, ComponentSwizzle as C, Format as F};
    match fmt {
        0x60 => Ok(crate::startup_txd_view::TxdSampledView {
            format: F::BC6H_SFLOAT_BLOCK,
            components: ComponentMapping { r: C::R, g: C::G, b: C::B, a: C::ONE },
        }),
        0x5b => Ok(crate::startup_txd_view::TxdSampledView {
            format: F::R8G8B8A8_SRGB,
            components: ComponentMapping { r: C::B, g: C::G, b: C::R, a: C::A },
        }),
        _ => crate::startup_txd_view::resolve_txd_sampled_view(fmt, STREAMED_VIEW_FLAGS, STREAMED_VIEW_SELECTOR),
    }
}

/// Kinds/formats the native owner can serve: 2D/arrays and full-allocation 3D surfaces,
/// single sample, a sampled mapping and verified storage geometry. Volumes use the shared
/// planner's slab equations (covered by the Kyty tiler oracle), never array-layer arithmetic.
/// A cube view needs six square faces. Check the allocation separately:
/// a sparse record cannot use a complete allocation's face strides.
pub fn lowerable(d: &Desc, hw_format: u32) -> Result<(), &'static str> {
    if d.kind == 2 && (d.w != d.h || d.cnt != 6 || d.tile != 5) {
        return Err("expected a square, six-face tiled cube");
    }
    if !matches!(d.kind, 1..=3) || d.samples != 0 {
        return Err("unsupported texture kind or sample count");
    }
    if sampled_view(d.fmt).is_err() {
        return Err("engine format has no TXD sampled mapping");
    }
    if storage_geometry(hw_format).is_none() {
        return Err("no verified storage geometry for the base format");
    }
    Ok(())
}

/// The console surface layout of the resident chain through the shared TXD planner; its source
/// span must equal `bytes` (one complete chain for exactly this description).
pub fn plan(d: &Desc, hw_format: u32, bytes: u64) -> Result<TxdLayout> {
    if d.kind == 2 {
        lowerable(d, hw_format).map_err(anyhow::Error::msg)?;
        return cube_surface(d, hw_format, bytes);
    }
    let source = TxdSourceDesc {
        kind: d.kind,
        hw_format: u8::try_from(hw_format)?,
        tile_mode: d.tile,
        width: u32::from(d.w),
        height: u32::from(d.h),
        depth_or_layers: u32::from(d.cnt.max(1)),
        mip_levels: u32::from(d.mips),
        footprint: usize::try_from(bytes)?,
    };
    let layout = plan_txd_layout(source).map_err(anyhow::Error::msg)?;
    ensure!(
        layout.source_bytes as u64 == bytes,
        "planned source span {:#x} differs from the record's {bytes:#x} bytes",
        layout.source_bytes
    );
    Ok(layout)
}

fn tiled_cube(d: &Desc, hw_format: u32) -> Result<TxdLayout> {
    sv_stream_bridge::startup_txd_layout::plan_txd_surface(TxdSourceDesc {
        kind: d.kind, hw_format: u8::try_from(hw_format)?, tile_mode: d.tile,
        width: d.w.into(), height: d.h.into(), depth_or_layers: d.cnt.into(),
        mip_levels: d.mips.into(), footprint: 0,
    }).map_err(anyhow::Error::msg)
}

fn cube_surface(d: &Desc, hw_format: u32, bytes: u64) -> Result<TxdLayout> {
    let layout = tiled_cube(d, hw_format)?;
    let span = layout.source_bytes as u64;
    // The large streaming pool rounds allocations above 24 4-KiB
    // pages to 64 KiB. Smaller exact records use the payload length.
    ensure!(bytes == span || (span > 24 * 4096 && bytes == span.next_multiple_of(65536)),
        "cube span {span:#x} incompatible with record {bytes:#x}");
    Ok(layout)
}

/// The description of the chain that remains when the top `k` levels of `d` are gone.
pub fn reduced_desc(d: &Desc, k: u32) -> Option<Desc> {
    if k >= u16::BITS { return None; }
    let mips = u32::from(d.mips).checked_sub(k).filter(|&m| m >= 1)?;
    let mut r = *d;
    r.w = (d.w >> k).max(1);
    r.h = (d.h >> k).max(1);
    r.mips = mips as u8;
    Some(r)
}

/// Layout of the resident chain and the number `k` of top levels of the description that the
/// stored chain does not contain at all (level `L` of the texture is level `L - k` of the
/// layout).
///
/// `k == 0` is the r172 shape: the record's `count * bytes` spans the whole chain although the
/// top `dropped` levels are unbacked. `k > 0`: `CreateRetailStreamingTextureBacking` 03004DA0
/// (0300605x..030060Dx) moved data address, count, element size and totals (+8, +12, +24, +84,
/// +88, +92) of a freshly created smaller backing into the texture's record and released the
/// donor; the record keeps the full description, so its bytes are one complete chain for the
/// description without its top `k` levels (boot t1333i: nine such records, each matching
/// exactly one `k <= dropped`, e.g. 512x512 BC1 8 levels with 0xB000 bytes = the 256x256
/// 7-level chain). `k` is found by footprint: `dropped` first, then every smaller `k`; several
/// matching `k` are accepted only when they place every resident level identically.
pub fn plan_resident(d: &Desc, hw_format: u32, bytes: u64, dropped: u32) -> Result<(TxdLayout, u32)> {
    if d.kind == 2 {
        // RebuildRetailStreamedTextureView 01342938..01342A35:
        // kind 2 with bit 12 clear describes the resident dimensions at
        // base mip zero. This applies before AND after a storage move.
        // Count * element size bounds the read, it does not select face stride.
        ensure!(dropped < 15 && dropped < u32::from(d.mips), "cube has no resident mip");
        if dropped == 0 || d.f11 & 0x1000 != 0 {
            return Ok((plan(d, hw_format, bytes)?, 0));
        }
        lowerable(d, hw_format).map_err(anyhow::Error::msg)?;
        ensure!(u32::from(d.w) >> dropped != 0, "cube base level exceeds extent");
        let reduced = reduced_desc(d, dropped).context("empty reduced cube")?;
        let layout = match cube_surface(&reduced, hw_format, bytes) {
            Ok(layout) => layout,
            Err(_) => {
                // Initial reservations still advertise the full footprint.
                // Validate that bound separately and read only resident spans.
                let full = plan(d, hw_format, bytes)?;
                let resident = tiled_cube(&reduced, hw_format)?;
                ensure!(resident.source_bytes <= full.source_bytes, "cube exceeds reservation");
                resident
            }
        };
        return Ok((layout, dropped));
    }
    // Equal footprints do NOT prove volume storage identity: a reduced thick mip-tail
    // allocation can occupy the same block as the original yet use different tail origins.
    // Until the title supplies the allocation's actual base level, admit volumes only at D=0.
    ensure!(d.kind != 3 || dropped == 0, "partially resident volume allocation base level is not established");
    let whole = match plan(d, hw_format, bytes) {
        Ok(layout) => return Ok((layout, 0)),
        Err(error) => error,
    };
    if d.kind == 3 {
        return Err(whole.context("reduced-allocation volume chain layout is not established"));
    }
    let mips = u32::from(d.mips);
    let last = dropped.min(mips.saturating_sub(1));
    let mut hits: Vec<(TxdLayout, u32)> = (1..=last)
        .rev()
        .filter_map(|k| Some((plan(&reduced_desc(d, k)?, hw_format, bytes).ok()?, k)))
        .collect();
    if hits.is_empty() {
        return Err(whole.context(format!("no chain without 1..={last} top levels has {bytes:#x} bytes either")));
    }
    let resident = dropped.min(mips);
    let (first, k0) = hits.remove(0);
    for (other, k) in &hits {
        let same = (resident..mips).all(|level| first.mips.get((level - k0) as usize) == other.mips.get((level - k) as usize));
        ensure!(
            same,
            "{bytes:#x} bytes fit the chain without {k0} and without {k} top levels, which place the resident levels differently"
        );
    }
    Ok((first, k0))
}

fn hw_format(image: usize, fmt: u8) -> Option<u32> {
    let index = usize::from(fmt).checked_sub(2)?;
    let at = image + PE + sv_core::sym!("RenderConfigurationFormatMap") + 8 * index;
    // SAFETY: the title's immutable format table (the TXD path reads the same rows).
    Some(unsafe { (at as *const u32).read_unaligned() })
}

/// 01BCBCD0 called from 03005995 (fresh streamed backing): whether it will get a native image.
/// Used only for the observation line; stock creates the record either way.
pub fn creation_lowerable(image: usize, d: &Desc) -> Result<(), &'static str> {
    lowerable(d, hw_format(image, d.fmt).ok_or("no base format")?)
}

/// Hook body at the entry of 0133FEE0 (`skylinevice_streamed_texture_view`). Never refuses:
/// stock 0133FEE0 continues unchanged afterwards.
pub unsafe fn on_view(image: usize, backing: usize, request: usize, ret: usize) -> Result<()> {
    count(&CALLS, 1);
    ensure!(image != 0 && backing != 0 && request != 0, "missing 0133FEE0 arguments");
    let ret_elf = ret.wrapping_sub(image + PE);
    if caller_index(ret_elf).is_none() {
        sv_core::startup_guard_log::observe_once("streamed texture view caller", ret_elf as u64, || {
            format!("0133FEE0 called from {ret_elf:#010x} (not one of the four streaming callers); served the same way")
        });
    }
    let mut raw = [0u8; 0x80];
    sv_core::startup_title_memory::read_title_memory(backing as *const u8, &mut raw)?;
    let mut rq = [0u8; 32];
    sv_core::startup_title_memory::read_title_memory(request as *const u8, &mut rq)?;
    let record = StreamedRecord::decode(&raw);
    let request = StreamedRequest::decode(&rq);
    ensure!(
        record.vptr == image + PE + sv_core::sym!("PrimTexfamilyBackingVtable"),
        "0133FEE0 record {backing:#x} vptr {:#x} is not the texture backing class",
        record.vptr
    );
    let bytes = record.bytes();
    if bytes == 0 {
        // Pages released (03004DA0 zeroes +8/+84/+92 and +12 & 0xFFF): drop the content.
        if tex::invalidate_streamed_content(image, backing) {
            count(&RELEASES, 1);
            sv_core::startup_guard_log::observe_once("streamed texture content released", 1, || {
                format!("backing {backing:#x} (caller {ret_elf:#010x}): zero bytes, native content invalid")
            });
        }
        return Ok(());
    }
    let d = record.desc;
    let hw = hw_format(image, d.fmt).unwrap_or(0);
    if d.kind == 2 {
        static TRACE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if *TRACE.get_or_init(|| std::env::var("SKYLINEVICE_CUBE_TRACE").as_deref() == Ok("1")) {
            use std::hash::{DefaultHasher, Hash, Hasher};
            let mut key = DefaultHasher::new();
            (&raw[56..70], bytes, request.dropped_levels).hash(&mut key);
            sv_core::startup_guard_log::observe_once("0133FEE0 streamed cube", key.finish(), || {
                let (prefix, stop) = readable_prefix(record.data, bytes as usize, |at| {
                    // SAFETY: VirtualQuery only inspects mapping metadata. The output is a
                    // writable, correctly sized C structure containing only integer fields.
                    let mut info = std::mem::MaybeUninit::<MemoryBasicInformation>::uninit();
                    let size = std::mem::size_of::<MemoryBasicInformation>();
                    let got = unsafe { VirtualQuery(at as *const u8, info.as_mut_ptr(), size) };
                    if got != size {
                        return None;
                    }
                    let info = unsafe { info.assume_init() };
                    Some((info.base_address, info.region_size, info.state, info.protect))
                });
                format!(
                    "caller={ret_elf:#010x} backing={backing:#x} desc={d:?} fmt={:#x} hw={hw:#x} dropped={} bytes={bytes:#x} readable_prefix={prefix:#x} stop={stop} +08={:#x} +0c={:#x} element_bytes={:#x} +10={:#x} +18={:#x} +54={:#x} +58={:#x} +5c={:#x}",
                    d.fmt, request.dropped_levels, record.count, u16_at(&raw, 12), record.element_bytes,
                    record.flags, record.data, record.total, u32_at(&raw, 0x58), u32_at(&raw, 0x5c)
                )
            });
        }
    }
    // A sampled slot naming this texture gets the placeholder of its shape whenever the texels
    // are not held natively; the placeholder is made here, never at bind time.
    let unserved = |why: String| {
        // Never expose an older real image behind a failed replacement. Existing upload/draw
        // leases retain the withdrawn generation; subsequent content gets a fresh image.
        tex::invalidate_streamed_content(image, backing);
        tex::streamed_register_view(image, backing, record.inline_view, &d, Some(why));
        if let Some(shape) = tex::PlaceholderShape::of(&d) {
            if let Err(error) = tex::ensure_placeholder(image, shape) {
                sv_core::startup_guard_log::observe_once("placeholder texture error", shape as u64, || format!("{error:#}"));
            }
        }
    };
    if let Err(why) = lowerable(&d, hw) {
        sv_core::startup_guard_log::observe_once("streamed texture without a native image", u64::from(d.fmt) << 8 | u64::from(d.kind), || {
            format!("fmt {:#x} (base {hw:#x}) kind {} {}x{}x{}: {why}; placeholder", d.fmt, d.kind, d.w, d.h, d.cnt)
        });
        unserved(why.to_string());
        return Ok(());
    }
    let sampled = sampled_view(d.fmt)?;
    let mips = u32::from(d.mips);
    // Reject an unverified layout BEFORE allocating a device image. Unsupported content is
    // explicitly unserved, not a repeatedly allocated, permanently empty real resource.
    let base_level = if d.kind == 2 {
        request.first_mip.max(request.dropped_levels)
    } else {
        request.dropped_levels
    };
    let (layout, skipped) = match plan_resident(&d, hw, bytes, base_level) {
        Ok(planned) => planned,
        Err(error) => {
            count(&LAYOUT_FAILURES, 1);
            // The console layout is not proven. Withdraw native content; never upload guesses.
            sv_core::startup_guard_log::observe_once("streamed texture without content (layout not served)", u64::from(d.fmt) << 8 | u64::from(d.tile), || {
                format!(
                    "backing {backing:#x}: desc w {} h {} cnt {} kind {} fmt {:#x} tile mode {} samples {} mips {} f11 {:#x} f13 {:#x}, base format {hw:#x}, {bytes:#x} bytes, dropped levels {}: {error:#}; no native content published",
                    d.w, d.h, d.cnt, d.kind, d.fmt, d.tile, d.samples, d.mips, d.f11, d.f13, request.dropped_levels
                )
            });
            unserved(format!("layout not served ({error:#})"));
            return Ok(());
        }
    };
    if skipped != 0 {
        sv_core::startup_guard_log::observe_once("streamed texture reduced chain", u64::from(d.fmt) << 16 | u64::from(skipped) << 8 | u64::from(request.dropped_levels), || {
            format!(
                "backing {backing:#x}: {}x{}x{} fmt {:#x} mips {} tile mode {}: record capacity {bytes:#x}, resident chain {:#x} bytes, skipped {skipped} levels (first mip {}, dropped {})",
                d.w, d.h, d.cnt, d.fmt, d.mips, d.tile, layout.source_bytes, request.first_mip, request.dropped_levels
            )
        });
    }
    // 0133FEE0 is a content-publication producer, never a draw-time lookup. Its record may
    // move or replace texels without changing shape or even source address. With no proved
    // source-content revision, use copy-on-publication: withdraw aliases and upload current
    // resident bytes into a fresh native generation. Old recorded readers retain their leases.
    // This also means UNDEFINED upload barriers never discard an in-flight generation.
    tex::invalidate_streamed_content(image, backing);
    let allocated = tex::streamed_backing_for(image, backing, &d, sampled.format, sampled.components)
        .map_err(|error| {
            count(&ALLOCATION_FAILURES, 1);
            unserved(format!("allocation failed ({error:#})"));
            error
        })?;
    let (native, fresh) = match allocated {
        Ok(pair) => pair,
        Err(reason) => {
            count(&ALLOCATION_FAILURES, 1);
            sv_core::startup_guard_log::observe_once("streamed texture native image unavailable", u64::from(d.fmt) << 8 | u64::from(d.mips), || {
                format!("backing {backing:#x} fmt {:#x} -> {:?} {}x{}x{} mips {}: {reason}; placeholder",
                    d.fmt, sampled.format, d.w, d.h, d.cnt, d.mips)
            });
            unserved(reason);
            return Ok(());
        }
    };
    let previous = if fresh { None } else { tex::streamed_state(image, backing) };
    if record.data == 0 {
        count(&READ_FAILURES, 1);
        unserved("nonempty streamed texture has no source data address".to_owned());
        anyhow::bail!("streamed backing {backing:#x} has {bytes:#x} bytes but no data address");
    }
    // r172: only levels >= D are resident; count*bytes is the size of the WHOLE chain, whose top
    // D levels lie in address space the title never backed. Upload the newly resident levels
    // (those below what is already uploaded), reading only their source spans.
    let step = residency(previous, base_level, mips);
    let mut first = step.upload.end; // lowest level read successfully so far
    let mut source = Vec::new();
    if !step.upload.is_empty() {
        source.try_reserve_exact(layout.source_bytes)?;
        source.resize(layout.source_bytes, 0);
        // Smallest levels first: a failure keeps every level above it contiguous with the
        // already uploaded ones.
        for level in step.upload.clone().rev() {
            match read_level(&layout, level - skipped, record.data, &mut source) {
                Ok(()) => first = level,
                Err((at, len, error)) => {
                    count(&READ_FAILURES, 1);
                    let pages = first_unreadable_page(at, len);
                    sv_core::startup_guard_log::observe_once("streamed texture data unreadable", u64::from(d.fmt) << 8 | u64::from(d.tile), || {
                        format!(
                            "{error:#}: backing {backing:#x} caller {ret_elf:#010x} desc w {} h {} cnt {} kind {} fmt {:#x} tile mode {} mips {} \
                             dropped levels {} level {level} span {at:#x}+{len:#x} (chain {bytes:#x} at {:#x}); {pages}; level {level} and above not published",
                            d.w, d.h, d.cnt, d.kind, d.fmt, d.tile, d.mips, request.dropped_levels, record.data
                        )
                    });
                    break;
                }
            }
        }
    }
    let uploaded = first..step.upload.end;
    if !uploaded.is_empty() {
        let chain = detile_levels(&layout, uploaded.start - skipped..uploaded.end - skipped, &source)?;
        drop(source);
        if d.kind == 2 && d.cnt == 6 {
            static TRACE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
            if *TRACE.get_or_init(|| std::env::var("SKYLINEVICE_TRACE_CUBE_UPLOAD").as_deref() == Ok("1")) {
                use std::fmt::Write;
                let mut line = format!(
                    "SkylineVice streamed cube pre-upload backing={backing:#x} image={:?} mip:bytes_per_layer:equal_to_face0",
                    native.image.image
                );
                for (level, bytes) in uploaded.clone().zip(&chain) {
                    if let Some((size, mask)) = cube_face_equality(bytes) {
                        let _ = write!(line, " {level}:{size}:{mask:#04x}");
                    } else {
                        let _ = write!(line, " {level}:invalid");
                    }
                }
                sv_core::startup_guard_log::log_now(&line);
            }
        }
        let upload = tex::streamed_upload().ok_or_else(|| {
            count(&UPLOAD_FAILURES, 1);
            unserved("native streamed texture uploader unavailable".to_owned());
            anyhow::anyhow!("native streamed texture uploader unavailable")
        })?;
        if let Err(error) = upload(image, &native.image, uploaded.start, &chain, uploaded.start == 0) {
            count(&UPLOAD_FAILURES, 1);
            unserved(format!("upload failed ({error:#})"));
            return Err(error.context(format!("streamed texture upload for backing {backing:#x}")));
        }
        if uploaded == (0..1) && solid_cube_source(&d, sampled.format, &chain) {
            tex::publish_solid_cube(image, &native, &chain[0], upload)?;
        }
        count(&UPLOADED_MIPS, chain.len() as u64);
        for bytes in &chain { count(&UPLOADED_BYTES, bytes.len() as u64); }
    }
    let state = after_call(previous, base_level, mips, uploaded.start.min(step.upload.end));
    tex::streamed_publish(image, backing, native, state);
    tex::streamed_register_view(image, backing, record.inline_view, &d, None);
    // The same texture needs the placeholder once its pages are released or while no level
    // is resident.
    if let Some(shape) = tex::PlaceholderShape::of(&d) {
        if let Err(error) = tex::ensure_placeholder(image, shape) {
            sv_core::startup_guard_log::observe_once("placeholder texture error", shape as u64, || format!("{error:#}"));
        }
    }
    sv_core::startup_guard_log::observe_once("streamed texture uploaded", u64::from(d.fmt) << 8 | u64::from(d.tile), || {
        format!(
            "first {:#x} mode {} call: backing {backing:#x} {}x{}x{} mips {} chain {bytes:#x} bytes, dropped levels {}, uploaded levels {uploaded:?}, sampled levels {:?} (caller {ret_elf:#010x})",
            d.fmt, d.tile, d.w, d.h, d.cnt, d.mips, request.dropped_levels, state.sampled_levels(mips)
        )
    });
    Ok(())
}

/// One call's residency step: which levels to upload now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResidencyStep {
    pub upload: std::ops::Range<u32>,
}

/// Levels newly resident at this call: `[D, already uploaded)`; nothing when D grew or stayed
/// (only the view range shrinks). Content uploaded earlier is kept (same backing, same texture).
pub fn residency(previous: Option<StreamedState>, dropped: u32, mips: u32) -> ResidencyStep {
    let uploaded_from = previous.filter(|s| s.valid).map_or(mips, |s| s.uploaded_from).min(mips);
    let d = dropped.min(mips);
    ResidencyStep { upload: d..uploaded_from.max(d) }
}

/// The source span of `level` for every layer: `(start, len)` relative to the chain base.
pub fn level_spans(layout: &TxdLayout, level: u32) -> Vec<(usize, usize)> {
    // Legacy inspection API: callers must supply a validated mip index. The producer uses
    // the fallible shared method directly, so invalid input never escapes its error path.
    layout.source_mip_spans(level).expect("validated streamed mip spans")
}

/// Highest source byte any of `levels` needs (exclusive), for the first layer.
pub fn read_end(layout: &TxdLayout, levels: std::ops::Range<u32>) -> usize {
    levels.map(|l| layout.mips[l as usize].source_offset + layout.mips[l as usize].source_bytes).max().unwrap_or(0)
}

/// Read one level's source spans (all layers) into `source`; failure = (address, len, error).
fn read_level(layout: &TxdLayout, level: u32, data: usize, source: &mut [u8]) -> std::result::Result<(), (usize, usize, anyhow::Error)> {
    let spans = layout.source_mip_spans(level).map_err(|why| (data, 0, anyhow::anyhow!(why)))?;
    for (start, len) in spans {
        let at = data.checked_add(start).ok_or_else(|| (data, len, anyhow::anyhow!("streamed source address overflow")))?;
        let dst = source.get_mut(start..start + len).ok_or_else(|| (at, len, anyhow::anyhow!("short streamed source staging")))?;
        if let Err(error) = sv_core::startup_title_memory::read_title_memory(at as *const u8, dst) {
            return Err((at, len, error));
        }
    }
    Ok(())
}

/// A single real block may supply all cube directions only when all 16 texels
/// agree. Collapse exact palette aliases only, never rely on rounding.
fn solid_cube_source(d: &Desc, format: ash::vk::Format, chain: &[Vec<u8>]) -> bool {
    use ash::vk::Format as F;
    if (d.kind, d.w, d.h, d.cnt, d.samples, d.mips) != (1, 4, 4, 1, 0, 1) {
        return false;
    }
    let [block] = chain else { return false };
    let (color, bc1) = match format {
        F::BC1_RGBA_UNORM_BLOCK | F::BC1_RGBA_SRGB_BLOCK if block.len() == 8 => (&block[..], true),
        F::BC3_UNORM_BLOCK | F::BC3_SRGB_BLOCK if block.len() == 16 => {
            let (a, b) = (block[0], block[1]);
            let bits = u64::from_le_bytes(block[..8].try_into().unwrap()) >> 16;
            // In the six-alpha mode the last two entries are fixed at 0 and 255.
            let alpha = |i: u32| match (bits >> (3 * i)) & 7 {
                6 if a == 0 => 0,
                7 if b == 255 => u64::from(a != b),
                0..=5 if a == b => 0,
                index => index,
            };
            if !(1..16).all(|i| alpha(i) == alpha(0)) {
                return false;
            }
            (&block[8..], false)
        }
        _ => return false,
    };
    let equal = color[..2] == color[2..4];
    let bits = u32::from_le_bytes(color[4..].try_into().unwrap());
    let entry = |i: u32| {
        let index = (bits >> (2 * i)) & 3;
        // With equal endpoints BC1 selector 3 is transparent, even for
        // black endpoints. BC3 always uses the four-color palette.
        if equal && !(bc1 && index == 3) { 0 } else { index }
    };
    (1..16).all(|i| entry(i) == entry(0))
}

/// Each bit names a tight layer whose bytes match layer zero exactly.
fn cube_face_equality(bytes: &[u8]) -> Option<(usize, u8)> {
    if bytes.is_empty() || bytes.len() % 6 != 0 {
        return None;
    }
    let size = bytes.len() / 6;
    let first = &bytes[..size];
    let mut mask = 1u8;
    for (index, face) in bytes.chunks_exact(size).enumerate().skip(1) {
        if face == first {
            mask |= 1 << index;
        }
    }
    Some((size, mask))
}

/// Detile `levels` (all layers each) into tight bytes (the TXD eager path's `detile_mip`).
pub fn detile_levels(layout: &TxdLayout, levels: std::ops::Range<u32>, source: &[u8]) -> Result<Vec<Vec<u8>>> {
    let layers = layout.array_layers;
    levels
        .map(|level| {
            let mip = &layout.mips[level as usize];
            let len = mip.tight_layer_bytes.checked_mul(layers as usize).context("mip size overflow")?;
            let mut out = Vec::new();
            out.try_reserve_exact(len)?;
            out.resize(len, 0);
            layout.detile_mip(source, level, 0, layers, &mut out).map_err(anyhow::Error::msg)?;
            Ok(out)
        })
        .collect()
}

#[repr(C)]
struct MemoryBasicInformation {
    base_address: usize,
    allocation_base: usize,
    allocation_protect: u32,
    partition_id: u16,
    region_size: usize,
    state: u32,
    protect: u32,
    kind: u32,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn VirtualQuery(address: *const u8, info: *mut MemoryBasicInformation, length: usize) -> usize;
}

/// Mapping evidence only. A readable page does not establish which face or mip it holds.
fn readable_prefix(
    address: usize,
    len: usize,
    mut query: impl FnMut(usize) -> Option<(usize, usize, u32, u32)>,
) -> (usize, &'static str) {
    const COMMIT: u32 = 0x1000;
    const READABLE: u32 = 0x02 | 0x04 | 0x08 | 0x20 | 0x40 | 0x80;
    const GUARD: u32 = 0x100;
    let Some(end) = address.checked_add(len) else { return (0, "overflow") };
    let mut at = address;
    for _ in 0..256 {
        if at == end {
            return (len, "record-end");
        }
        let Some((base, size, state, protect)) = query(at) else { return (at - address, "query-failed") };
        if state != COMMIT || protect & READABLE == 0 || protect & GUARD != 0 {
            return (at - address, "unreadable");
        }
        let Some(next) = base.checked_add(size).filter(|&next| base <= at && next > at) else {
            return (at - address, "invalid-region");
        };
        at = next.min(end);
    }
    (at - address, if at == end { "record-end" } else { "region-limit" })
}

/// Page-by-page description of the first page of `[address, address + len)` that is not
/// committed and readable (MEM_COMMIT, readable protection, no guard). Failure path only.
fn first_unreadable_page(address: usize, len: usize) -> String {
    const PAGE: usize = 0x1000;
    const COMMIT: u32 = 0x1000;
    const READABLE: u32 = 0x02 | 0x04 | 0x08 | 0x20 | 0x40 | 0x80;
    const GUARD: u32 = 0x100;
    let end = address.saturating_add(len);
    let mut page = address & !(PAGE - 1);
    let mut readable = 0usize;
    while page < end {
        let mut info = unsafe { std::mem::zeroed::<MemoryBasicInformation>() };
        // SAFETY: plain query of the process address space.
        let got = unsafe { VirtualQuery(page as *const u8, &mut info, std::mem::size_of_val(&info)) };
        if got == 0 {
            return format!("first unreadable page {page:#x} (after {readable} readable pages): VirtualQuery failed");
        }
        if info.state != COMMIT || info.protect & READABLE == 0 || info.protect & GUARD != 0 {
            return format!(
                "first unreadable page {page:#x} (after {readable} readable pages): state {:#x} protect {:#x} type {:#x}, region {:#x}+{:#x}, allocation {:#x} (protect {:#x})",
                info.state, info.protect, info.kind, info.base_address, info.region_size, info.allocation_base, info.allocation_protect
            );
        }
        readable += 1;
        page += PAGE;
    }
    format!("all {readable} pages of the span are committed and readable now")
}

/// State after a call: D recorded, `uploaded_from` lowered to the levels uploaded now, the view
/// reset when the sampled range changed.
pub fn after_call(previous: Option<StreamedState>, dropped: u32, mips: u32, uploaded_from: u32) -> StreamedState {
    let base = previous.filter(|s| s.valid).unwrap_or(StreamedState { uploaded_from: mips, ..Default::default() });
    let mut next = StreamedState {
        valid: true,
        dropped_levels: dropped.min(mips),
        uploaded_from: base.uploaded_from.min(uploaded_from).min(mips),
        uploads: base.uploads + u32::from(uploaded_from < base.uploaded_from.min(mips)),
        view: base.view,
    };
    if next.sampled_levels(mips) != base.sampled_levels(mips) || !base.valid {
        next.view = ash::vk::ImageView::null();
    }
    next
}

/// State of a published image whose texels the shared detile path cannot serve.
pub fn empty_state(previous: Option<StreamedState>, dropped: u32, mips: u32) -> StreamedState {
    let base = previous.filter(|s| s.valid).unwrap_or(StreamedState { uploaded_from: mips, ..Default::default() });
    StreamedState { valid: false, dropped_levels: dropped.min(mips), view: ash::vk::ImageView::null(), ..base }
}

/// Export body (`skylinevice_streamed_texture_view`): always continues into stock 0133FEE0.
pub unsafe extern "sysv64" fn skylinevice_streamed_texture_view(image: usize, backing: usize, request: usize, ret: usize) -> u32 {
    match std::panic::catch_unwind(|| unsafe { on_view(image, backing, request, ret) }) {
        Ok(Ok(())) => {}
        Ok(Err(error)) => {
            sv_core::startup_guard_log::observe_once("streamed texture view error", 0, || format!("{error:#}"));
        }
        Err(_) => sv_core::startup_guard_log::log_now("SkylineVice streamed texture view: panic (stock continues)"),
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solid_cube_checks_last_texel_and_exact_bc3_aliases() {
        let d = decode_desc(&hex::<16>("040004000100014d0500010040000100"));
        let solid = |block| solid_cube_source(&d, ash::vk::Format::BC3_UNORM_BLOCK, &[block]);
        let mut b = vec![0; 16];
        b[0] = 123;
        b[8] = 23;
        assert!(solid(b.clone()));
        b[7] = 1 << 5;
        assert!(!solid(b.clone()));
        b[1] = 123;
        b[15] = 3 << 6;
        assert!(!solid(b.clone()));
        b[10] = 23;
        assert!(solid(b.clone()));
        b[7] = 6 << 5;
        assert!(!solid(b.clone()));
        b[0] = 0;
        assert!(solid(b.clone()));
        b[0] = 255;
        b[1] = 255;
        b[7] = 7 << 5;
        assert!(solid(b));
    }

    #[test]
    fn solid_cube_bc1_keeps_transparent_black_distinct_and_requires_full_source() {
        let mut d = decode_desc(&hex::<16>("04000400010001470500010040000100"));
        let fmt = ash::vk::Format::BC1_RGBA_SRGB_BLOCK;
        let mut b = vec![0; 8];
        b[7] = 2 << 6;
        assert!(solid_cube_source(&d, fmt, &[b.clone()]));
        b[7] = 3 << 6;
        assert!(!solid_cube_source(&d, fmt, &[b.clone()]));
        b[4..].fill(255);
        assert!(solid_cube_source(&d, fmt, &[b.clone()]));
        assert!(!solid_cube_source(&d, fmt, &[]));
        assert!(!solid_cube_source(&d, fmt, &[b.clone(), b.clone()]));
        assert!(!solid_cube_source(&d, fmt, &[vec![0; 7]]));
        assert!(!solid_cube_source(&d, fmt, &[vec![0; 9]]));
        assert!(!solid_cube_source(&d, ash::vk::Format::BC3_UNORM_BLOCK, &[b.clone()]));
        assert!(!solid_cube_source(&d, ash::vk::Format::BC7_UNORM_BLOCK, &[vec![0; 16]]));
        d.mips = 2;
        assert!(!solid_cube_source(&d, fmt, &[b.clone()]));
        d.mips = 1;
        d.w = 3;
        assert!(!solid_cube_source(&d, fmt, &[b]));
    }

    #[test]
    fn streamed_cube_compares_entire_tight_faces_against_the_first() {
        let varied = [1, 2, 1, 3, 1, 2, 2, 1, 0, 2, 1, 2];
        assert_eq!(cube_face_equality(&varied), Some((2, 0b100101)));
        assert_eq!(cube_face_equality(&[1, 2, 3, 4, 5, 6]), Some((1, 1)));
        assert_eq!(cube_face_equality(&[9; 24]), Some((4, 0x3f)));
        assert_eq!(cube_face_equality(&[]), None);
        assert_eq!(cube_face_equality(&[9; 13]), None);
    }

    #[test]
    fn streamed_cube_prefix_clips_regions_and_stops_before_unreadable_pages() {
        let regions = |at| match at {
            0x1800 => Some((0x1000, 0x2000, 0x1000, 4)),
            0x3000 => Some((0x3000, 0x1000, 0x1000, 2)),
            0x4000 => Some((0x4000, 0x1000, 0x1000, 0x104)),
            _ => panic!("unexpected query {at:#x}"),
        };
        assert_eq!(readable_prefix(0x1800, 0x1900, regions), (0x1900, "record-end"));
        assert_eq!(readable_prefix(0x1800, 0x5000, regions), (0x2800, "unreadable"));
        assert_eq!(readable_prefix(0, 1, |_| Some((0, 1, 0x2000, 4))), (0, "unreadable"));
        assert_eq!(readable_prefix(usize::MAX, 1, regions), (0, "overflow"));
        assert_eq!(readable_prefix(0, 1024, |at| Some((at, 1, 0x1000, 4))), (256, "region-limit"));
    }

    fn hex<const N: usize>(s: &str) -> [u8; N] {
        let v: Vec<u8> = (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect();
        v.try_into().unwrap()
    }

    /// The probe captured the first 0x70 bytes of each 0x80-byte record; the decoder reads
    /// nothing beyond +0x58 (+0x54 total bytes), so the tail is zero-filled.
    fn record(s: &str) -> [u8; 0x80] {
        let captured = hex::<0x70>(s);
        let mut r = [0u8; 0x80];
        r[..0x70].copy_from_slice(&captured);
        r
    }

    /// Records copied from D:/SkylineVice/target/r167.out (probe `view`, first 0x70 bytes).
    const R512X32: &str = "508c390a0900000000000c001000080081090000000000000000000b080100000000000000000000e00126261000000090ae1b2610000000000200022000016209000a00508001004866f8b502004000ffffffff0000c0000000000000000000e08d390a090000008001262610000000";
    const R1024: &str = "508c390a09000000006001001000080081090000000000000000a003080100000000000000000000e012a3271000000080396c2710000000000400040100016209000900500001000000000002000000ffffffff000016000000000000000000e08d390a090000008012a32710000000";
    const RQ_DROP3: &str = "02000000000000000f00000000000000ff0f0000030000000000000010000000";
    const RQ_DROP0: &str = "02000000000000000f00000000000000ff0f0000000000000000000010000000";

    #[test]
    fn decodes_the_512x512x32_bc7_record() {
        let r = StreamedRecord::decode(&record(R512X32));
        assert_eq!(r.vptr, 0x9_0a39_8c50);
        assert_eq!((r.count, r.element_bytes, r.flags), (0xC0000, 0x10, 0x981));
        assert_eq!(r.bytes(), 0xC0_0000);
        assert_eq!(r.total, 0xC0_0000);
        assert_eq!(r.data, 0x108_0B00_0000);
        assert_eq!(r.inline_view, 0x10_2626_01E0);
        let d = r.desc;
        assert_eq!((d.w, d.h, d.cnt, d.kind, d.fmt, d.tile, d.samples, d.mips), (512, 512, 32, 1, 0x62, 9, 0, 10));
        // BC7 (base format 0xB5): lowerable. Tile mode 9 is served once the shared TXD planner
        // admits it (r169/tile9); until then the native image is published without content.
        assert!(lowerable(&d, 0xB5).is_ok());
        if let Ok(layout) = plan(&d, 0xB5, r.bytes()) {
            assert_eq!((layout.mips.len(), layout.array_layers, layout.source_bytes), (10, 32, 0xC0_0000));
        }
    }

    #[test]
    fn decodes_the_1024_bc7_record_with_three_dropped_levels() {
        let r = StreamedRecord::decode(&record(R1024));
        let d = r.desc;
        assert_eq!((d.w, d.h, d.cnt, d.kind, d.fmt, d.tile, d.mips), (1024, 1024, 1, 1, 0x62, 9, 9));
        assert_eq!(r.bytes(), 0x16_0000);
        assert_eq!(r.total, 0x16_0000);
        if let Ok(layout) = plan(&d, 0xB5, r.bytes()) {
            assert_eq!(layout.source_bytes, 0x16_0000); // mode 9 (r169/tile9)
        }
        let q = StreamedRequest::decode(&hex::<32>(RQ_DROP3));
        assert_eq!(q, StreamedRequest { op: 2, first_mip: 0, mips: 15, layers: 0xFFF, dropped_levels: 3 });
        assert_eq!(StreamedRequest::decode(&hex::<32>(RQ_DROP0)).dropped_levels, 0);
        // A wrong byte count is refused by the planner, never uploaded.
        assert!(plan(&d, 0xB5, r.bytes() - 0x1000).is_err());
        // Mode-5 records of r167a through the shared TXD planner: footprint == count * bytes.
        for (desc, hw, bytes) in [
            ("00020002010001630500080040000100", 0xB6, 0x5_6000u64), // 512x512 BC7 sRGB, 8 mips
            ("00010001010001620500070040000100", 0xB5, 0x1_6000),    // 256x256 BC7, 7 mips
            ("000400020100014e0500080040000100", 0xAE, 0xA_C000),    // 1024x512 BC3 sRGB, 8 mips
            ("00040004010001470500090040000100", 0xA9, 0xA_B000),    // 1024x1024 BC1, 9 mips
        ] {
            let d = decode_desc(&hex::<16>(desc));
            let layout = plan(&d, hw, bytes).unwrap_or_else(|e| panic!("{desc}: {e:#}"));
            assert_eq!((layout.mips.len(), layout.source_bytes as u64), (d.mips as usize, bytes), "{desc}");
        }
    }

    #[test]
    fn zero_size_record_reads_no_bytes() {
        // 03004DA0 zeroes +8, +84, +92 and the low 12 bits of +12 before calling 0133FEE0.
        let mut b = record(R1024);
        b[8..12].fill(0);
        b[12] = 0;
        b[13] &= 0xF0;
        b[84..88].fill(0);
        b[92..96].fill(0);
        let r = StreamedRecord::decode(&b);
        assert_eq!(r.bytes(), 0);
        assert_eq!(r.total, 0);
    }

    #[test]
    fn detiles_a_linear_rgba8_chain() {
        // 32x16 RGBA8 (base 0x38), mode 5, one level: the r167a 0x1000-byte record.
        let d = decode_desc(&hex::<16>("200010000100011c0500010040000100"));
        assert_eq!((d.w, d.h, d.fmt, d.tile, d.mips), (32, 16, 0x1c, 5, 1));
        let layout = plan(&d, 0x38, 0x1000).unwrap();
        let source: Vec<u8> = (0..0x1000u32).map(|i| i as u8).collect();
        let chain = detile_levels(&layout, 0..1, &source).unwrap();
        assert_eq!(chain.len(), 1);
        assert_eq!(chain[0].len(), 32 * 16 * 4);
        let mut expected = vec![0; 32 * 16 * 4];
        layout.detile_mip(&source, 0, 0, 1, &mut expected).unwrap();
        assert_eq!(chain[0], expected);
    }

    #[test]
    fn every_r167_dump_format_resolves_through_the_txd_sampled_mapping() {
        use ash::vk::Format as F;
        // (engine format, base format from RenderConfigurationFormatMap, expected Vulkan format)
        for (fmt, hw, want) in [
            (0x1cu8, 0x38u32, F::R8G8B8A8_UNORM),
            (0x47, 0xa9, F::BC1_RGBA_UNORM_BLOCK),
            (0x48, 0xaa, F::BC1_RGBA_SRGB_BLOCK),
            (0x4e, 0xae, F::BC3_SRGB_BLOCK),
            (0x53, 0xb1, F::BC5_UNORM_BLOCK),
            (0x62, 0xb5, F::BC7_UNORM_BLOCK),
            (0x63, 0xb6, F::BC7_SRGB_BLOCK),
        ] {
            assert_eq!(sampled_view(fmt).unwrap().format, want, "{fmt:#x}");
            let d = Desc { w: 256, h: 256, cnt: 1, kind: 1, fmt, tile: 5, samples: 0, mips: 9, f11: 0, f13: 0 };
            assert_eq!(lowerable(&d, hw), Ok(()), "{fmt:#x}");
        }
        // BC5 samples two channels (the TXD route), not RGBA.
        let bc5 = sampled_view(0x53).unwrap().components;
        assert_eq!((bc5.b, bc5.a), (ash::vk::ComponentSwizzle::ZERO, ash::vk::ComponentSwizzle::ONE));
        // 0x5B (base 0x82) comes from its base table row (streamed only); 0x0B (base 0x41)
        // has no established storage geometry.
        assert!(sampled_view(0x0b).is_err());
        let bgra = sampled_view(0x5b).unwrap();
        assert_eq!(bgra.format, F::R8G8B8A8_SRGB);
        let twin = sampled_view(0x57).unwrap().components;
        assert_eq!((bgra.components.r, bgra.components.g, bgra.components.b, bgra.components.a), (twin.r, twin.g, twin.b, twin.a));
        // 0x60 (base 0xB4): signed BC6H, routed and stored like 0x5F (t7431b: 256x256).
        let signed = sampled_view(0x60).unwrap();
        assert_eq!((signed.format, signed.components.a), (F::BC6H_SFLOAT_BLOCK, ash::vk::ComponentSwizzle::ONE));
        let d = Desc { w: 256, h: 256, cnt: 1, kind: 1, fmt: 0x60, tile: 5, samples: 0, mips: 7, f11: 0x4000, f13: 0 };
        assert_eq!(lowerable(&d, 0xB4), Ok(()));
        assert_eq!(plan(&d, 0xB4, 0x16000).unwrap().source_bytes, plan(&Desc { fmt: 0x5f, ..d }, 0xB3, 0x16000).unwrap().source_bytes);
        assert!(sampled_view(0x02).is_err());
    }

    #[test]
    fn cube_face_stride_uses_resident_dimensions_independent_of_reservation() {
        for (fmt, hw, stride, padded) in [(0x48, 0xaa, 0x2b000, 0x110000), (0x5f, 0xb3, 0x56000, 0x210000)] {
            let d = Desc { w: 512, h: 512, cnt: 6, kind: 2, fmt, tile: 5, samples: 0, mips: 10, f11: 0x4000, f13: 0 };
            let (layout, skip) = plan_resident(&d, hw, padded, 0).unwrap();
            assert_eq!((skip, layout.source_bytes, layout.source_layer_or_slab_stride), (0, 6 * stride, stride));
            assert_eq!(level_spans(&layout, 9), (0..6).map(|i| (i * stride, 4096)).collect::<Vec<_>>());
            let records = if fmt == 0x48 { [0x50000, 0x12000, 0x6000] } else { [0x90000, 0x30000, 0xc000] };
            for (i, bytes) in records.into_iter().enumerate() {
                let dropped = i as u32 + 1;
                let (small, skip) = plan_resident(&d, hw, bytes, dropped).unwrap();
                assert_eq!((skip, small.array_layers, small.mips.len()), (dropped, 6, 10 - dropped as usize));
                assert_eq!(small.mips[0].extent, [512 >> dropped, 512 >> dropped, 1]);
                assert!(small.source_bytes <= bytes as usize);
                assert!(plan_resident(&d, hw, bytes + 4096, dropped).is_err());
            }
            assert!(plan_resident(&d, hw, padded - 1, 0).is_err());
            for capacity in [padded, 6 * stride as u64] {
                let (sparse, base) = plan_resident(&d, hw, capacity, 3).unwrap();
                assert_eq!(base, 3);
                assert_eq!(sparse.source_bytes as u64, records[2]);
                let spans = level_spans(&sparse, 6);
                assert_eq!(spans.len(), 6);
                assert!(spans.iter().all(|(start, len)| start + len <= sparse.source_bytes));
            }
            let fixed = Desc { f11: d.f11 | 0x1000, ..d };
            let (full, base) = plan_resident(&fixed, hw, padded, 3).unwrap();
            assert_eq!((base, full.source_layer_or_slab_stride), (0, stride));
            assert!(plan_resident(&d, hw, padded, 15).is_err());
        }
    }

    #[test]
    fn format_0x5b_volume_and_cube_shapes_are_lowerable_but_0x0b_is_not() {
        // r167a 128x4 fmt 0x0B, base format 0x41: not in the verified storage table.
        let d = decode_desc(&hex::<16>("800004000100010b0500010040000100"));
        assert!(lowerable(&d, 0x41).is_err());
        assert_eq!(lowerable(&Desc { fmt: 0x5b, ..d }, 0x82), Ok(()));
        // BC7 uses the same tiler. The descriptor selects the base even on a full allocation.
        let cube = Desc { w: 64, h: 64, cnt: 6, kind: 2, fmt: 0x62, tile: 5, samples: 0, mips: 7, f11: 0x4000, f13: 0 };
        assert!(lowerable(&cube, 0xB5).is_ok());
        assert!(plan_resident(&cube, 0xB5, 0xc000, 0).is_ok());
        assert_eq!(plan_resident(&cube, 0xB5, 0xc000, 1).unwrap().0.mips[0].extent, [32, 32, 1]);
        assert!(lowerable(&Desc { cnt: 12, ..cube }, 0xB5).is_err());
        assert!(lowerable(&Desc { h: 32, ..cube }, 0xB5).is_err());
        let tail = Desc { w: 16, h: 16, mips: 5, ..cube };
        assert_eq!(plan_resident(&tail, 0xB5, 0x6000, 1).unwrap().0.mips[0].extent, [8, 8, 1]);
        // t7431a: the planner strides whole per-face chains; the 512x512x6 BC6H record with
        // three dropped levels had face 1's smallest level (chain + 0x56000) uncommitted.
        let big = Desc { w: 512, h: 512, cnt: 6, kind: 2, fmt: 0x5f, tile: 5, samples: 0, mips: 10, f11: 0x4000, f13: 0 };
        let layout = plan_txd_surface_bytes(&big, 0xB3);
        assert_eq!((layout.array_layers, layout.source_bytes), (6, 0x204000));
        assert_eq!(level_spans(&layout, 9)[1].0, 0x56000);
        // t1333i: 32x64x32 fmt 0x0A volume shape: served only at D=0 with exact allocation layout.
        let volume = Desc { w: 32, h: 64, cnt: 32, kind: 3, fmt: 0x0a, tile: 5, samples: 0, mips: 1, f11: 0, f13: 0 };
        assert!(lowerable(&volume, 0x47).is_ok());
        assert_eq!(tex::PlaceholderShape::of(&volume), Some(tex::PlaceholderShape::D3));
        assert_eq!(tex::PlaceholderShape::of(&cube), Some(tex::PlaceholderShape::Cube));
        assert_eq!(tex::PlaceholderShape::of(&Desc { cnt: 12, ..cube }), None);
        assert_eq!(tex::PlaceholderShape::of(&d), Some(tex::PlaceholderShape::D2));
        assert_eq!(tex::PlaceholderShape::of(&Desc { cnt: 32, ..d }), Some(tex::PlaceholderShape::D2Array));
    }

    fn plan_txd_surface_bytes(d: &Desc, hw: u8) -> TxdLayout {
        sv_stream_bridge::startup_txd_layout::plan_txd_surface(TxdSourceDesc {
            kind: d.kind,
            hw_format: hw,
            tile_mode: d.tile,
            width: u32::from(d.w),
            height: u32::from(d.h),
            depth_or_layers: u32::from(d.cnt),
            mip_levels: u32::from(d.mips),
            footprint: 0,
        })
        .unwrap()
    }

    /// Boot t1333i "tiled footprint differs from original record" lines: the record's bytes
    /// are the chain of the description without its top k levels, k <= dropped levels.
    #[test]
    fn reduced_chains_of_boot_t1333i_resolve_to_one_skip_count() {
        // (w, h, engine fmt, base fmt, mips, record bytes, dropped levels, expected k)
        for (w, h, fmt, hw, mips, bytes, dropped, k) in [
            (512u16, 512u16, 0x48u8, 0xaau32, 8u8, 0xb000u64, 3u32, 1u32),
            (512, 512, 0x47, 0xa9, 8, 0xb000, 3, 1),
            (512, 256, 0x63, 0xb6, 7, 0xc000, 3, 1),
            (512, 256, 0x62, 0xb5, 7, 0x4000, 3, 2),
            (256, 256, 0x50, 0xaf, 7, 0x3000, 1, 1),
            (512, 1024, 0x53, 0xb1, 8, 0x3000, 3, 3),
            (256, 256, 0x1c, 0x38, 7, 0x2000, 3, 3),
            (256, 256, 0x5f, 0xb3, 8, 0x6000, 1, 1),
            (512, 512, 0x4e, 0xae, 8, 0x2000, 3, 3),
        ] {
            let d = Desc { w, h, cnt: 1, kind: 1, fmt, tile: 5, samples: 0, mips, f11: 0x4000, f13: 0 };
            assert!(plan(&d, hw, bytes).is_err(), "{w}x{h} {fmt:#x}");
            let (layout, skipped) = plan_resident(&d, hw, bytes, dropped).unwrap_or_else(|e| panic!("{w}x{h} {fmt:#x}: {e:#}"));
            assert_eq!(skipped, k, "{w}x{h} {fmt:#x}");
            assert_eq!((layout.mips.len() as u32, layout.source_bytes as u64), (u32::from(mips) - k, bytes));
            // Level L of the texture is level L - k of the layout: same extent.
            let level = dropped.min(u32::from(mips) - 1);
            let m = &layout.mips[(level - k) as usize];
            assert_eq!((m.extent[0], m.extent[1]), ((u32::from(w) >> level).max(1), (u32::from(h) >> level).max(1)));
            // Resident levels detile from a source of exactly the record's bytes.
            let source = vec![0x5a; layout.source_bytes];
            let chain = detile_levels(&layout, dropped - k..u32::from(mips) - k, &source).unwrap();
            assert_eq!(chain.len() as u32, u32::from(mips) - dropped);
        }
    }

    #[test]
    fn whole_chain_keeps_skip_zero_and_a_foreign_size_is_refused() {
        // r172 shape: the whole 256x256 BC1 chain with one unbacked top level.
        let d = decode_desc(&hex::<16>("00010001010001470500070040000100"));
        let (layout, skipped) = plan_resident(&d, 0xA9, 0xB000, 1).unwrap();
        assert_eq!((skipped, layout.mips.len()), (0, 7));
        // A size that is no chain of this description for any k <= dropped.
        assert!(plan_resident(&d, 0xA9, 0xB000 - 0x1000, 1).is_err());
        // One 4 KiB block fits the 64x64 (k = 2) and the 32x32 (k = 3) chain, which place the
        // resident levels differently: not guessed. At D = 2 only k = 2 is a candidate.
        let ambiguous = plan_resident(&d, 0xA9, 0x1000, 3).map(|(_, k)| k).unwrap_err();
        assert!(format!("{ambiguous:#}").contains("place the resident levels differently"), "{ambiguous:#}");
        assert_eq!(plan_resident(&d, 0xA9, 0x1000, 2).unwrap().1, 2);
        // k never exceeds the dropped level count.
        assert!(plan_resident(&d, 0xA9, 0x1000, 1).is_err());
        assert_eq!(reduced_desc(&d, 7), None);
        let r = reduced_desc(&d, 2).unwrap();
        assert_eq!((r.w, r.h, r.mips), (64, 64, 5));
    }

    #[test]
    fn view_registration_follows_the_backing_lifecycle() {
        // GPU-free: no placeholder image exists, so an unserved view stays a stock view (None)
        // and a served view without a native image likewise; the registration is by address.
        let (image, backing, view) = (0x7_1671_0000usize, 0x10_3000_0180usize, 0x10_3000_01E0usize);
        let d = Desc { w: 64, h: 64, cnt: 6, kind: 2, fmt: 0x62, tile: 5, samples: 0, mips: 7, f11: 0, f13: 0 };
        assert!(tex::streamed_binding(image, view).unwrap().is_none());
        tex::streamed_register_view(image, backing, view, &d, Some("kind not served".into()));
        assert!(tex::streamed_binding(image, view).unwrap().is_none());
        assert!(tex::streamed_binding(image, backing).unwrap().is_none());
        // A null embedded view is never registered.
        tex::streamed_register_view(image, backing + 0x100, 0, &d, None);
        assert!(tex::streamed_binding(image, 0).unwrap().is_none());
        // Release of the backing (002F2630 retire cut) forgets the view.
        tex::retire_backing(image, backing);
        assert!(tex::streamed_binding(image, view).unwrap().is_none());
    }

    #[test]
    fn registry_lifecycle_create_upload_release() {
        // GPU-free: the streamed state of one backing through its lifecycle (the native image
        // itself is covered by the texfamily retire path that removes both together).
        let (image, backing) = (0x7_1670_0000usize, 0x10_2626_0180usize);
        assert_eq!(tex::streamed_state(image, backing), None);
        // Created by a view call whose layout is not served: published without content.
        tex::streamed_insert_state(image, backing, empty_state(None, 3, 9));
        let s = tex::streamed_state(image, backing).unwrap();
        assert_eq!((s.valid, s.dropped_levels, s.uploaded_from, s.uploads), (false, 3, 9, 0));
        // Upload request served: levels 3..9.
        let step = residency(Some(s), 3, 9);
        assert_eq!(step.upload, 3..9);
        let after = after_call(Some(s), 3, 9, 3);
        tex::streamed_insert_state(image, backing, after);
        assert_eq!(tex::streamed_state(image, backing).map(|s| (s.valid, s.uploaded_from, s.uploads)), Some((true, 3, 1)));
        // Pages released (zero-size call): content invalid, the image stays until release.
        assert!(tex::streamed_update(image, backing, |s| s.valid = false));
        assert_eq!(tex::streamed_state(image, backing).map(|s| (s.valid, s.uploads)), Some((false, 1)));
        // Backing release (002F2630 retire cut): the state goes with it.
        tex::retire_backing(image, backing);
        assert_eq!(tex::streamed_state(image, backing), None);
        assert!(!tex::streamed_update(image, backing, |s| s.valid = true));
    }

    /// r172a live shape: 1024x1024 BC7 sRGB, mode 9, 9 mips, D = 3. Only the first 64 KiB of
    /// the 0x160000-byte chain was committed; the resident levels 3..9 must fit in it.
    #[test]
    fn mode9_1024_bc7_with_three_dropped_levels_reads_only_the_committed_prefix() {
        let d = decode_desc(&hex::<16>("00040004010001630900090050000100"));
        assert_eq!((d.w, d.h, d.fmt, d.tile, d.mips), (1024, 1024, 0x63, 9, 9));
        let layout = plan(&d, 0xB6, 0x16_0000).unwrap();
        let step = residency(None, 3, 9);
        assert_eq!(step.upload, 3..9);
        let end = read_end(&layout, step.upload.clone());
        assert!(end <= 0x1_0000, "resident read {end:#x} exceeds the committed 64 KiB");
        for level in 3..9 {
            let spans = level_spans(&layout, level);
            assert_eq!(spans.len(), 1);
            assert!(spans[0].0 + spans[0].1 <= 0x1_0000, "level {level} {spans:x?}");
        }
        // The dropped top levels are the ones beyond the committed prefix.
        assert!(read_end(&layout, 0..3) > 0x1_0000);
    }

    /// r172a live shape: 256x256 BC1, mode 5, 7 mips, D = 1.
    #[test]
    fn mode5_256_bc1_with_one_dropped_level_skips_the_top_level() {
        let d = decode_desc(&hex::<16>("00010001010001470500070040000100"));
        assert_eq!((d.w, d.h, d.fmt, d.tile, d.mips), (256, 256, 0x47, 5, 7));
        let layout = plan(&d, 0xA9, 0xB000).unwrap();
        let step = residency(None, 1, 7);
        assert_eq!(step.upload, 1..7);
        let resident = read_end(&layout, 1..7);
        let top = &layout.mips[0];
        // The chain is stored smallest first: the top level is the last span of the chain.
        assert_eq!(top.source_offset + top.source_bytes, 0xB000);
        assert!(resident <= top.source_offset, "resident {resident:#x} overlaps the top level at {:#x}", top.source_offset);
        // Synthetic resident bytes detile for exactly levels 1..7.
        let source = vec![0x5a; layout.source_bytes];
        let chain = detile_levels(&layout, step.upload.clone(), &source).unwrap();
        assert_eq!(chain.len(), 6);
        assert_eq!(chain[0].len(), 128 / 4 * (128 / 4) * 8);
    }

    #[test]
    fn dropped_level_changes_upload_only_newly_resident_levels() {
        let mips = 9;
        // First call D = 3: levels 3..9.
        let s0 = after_call(None, 3, mips, residency(None, 3, mips).upload.start);
        assert_eq!((s0.uploaded_from, s0.sampled_levels(mips)), (3, 3..9));
        // D 3 -> 1: upload levels 1 and 2 only.
        let step = residency(Some(s0), 1, mips);
        assert_eq!(step.upload, 1..3);
        let s1 = after_call(Some(s0), 1, mips, 1);
        assert_eq!((s1.uploaded_from, s1.sampled_levels(mips), s1.uploads), (1, 1..9, 2));
        // D 1 -> 3: nothing uploaded, the view range shrinks.
        let step = residency(Some(s1), 3, mips);
        assert!(step.upload.is_empty());
        let s2 = after_call(Some(s1), 3, mips, step.upload.start);
        assert_eq!((s2.uploaded_from, s2.sampled_levels(mips), s2.uploads), (1, 3..9, 2));
        // Back to D 1: content of levels 1..3 is kept, nothing re-uploaded.
        assert!(residency(Some(s2), 1, mips).upload.is_empty());
        assert_eq!(after_call(Some(s2), 1, mips, 9).sampled_levels(mips), 1..9);
        // A partial read (level 4 unreadable while uploading 3..9 at D 3): only 5..9 uploaded,
        // the view starts at 5 although D is 3.
        let s = after_call(None, 3, mips, 5);
        assert_eq!(s.sampled_levels(mips), 5..9);
    }

    #[test]
    fn view_range_follows_resident_and_uploaded_levels() {
        let view = ash::vk::ImageView::null();
        let s = |d, from| StreamedState { valid: true, dropped_levels: d, uploaded_from: from, uploads: 1, view };
        assert_eq!(s(0, 0).sampled_levels(10), 0..10);
        assert_eq!(s(3, 0).sampled_levels(10), 3..10);
        assert_eq!(s(1, 4).sampled_levels(10), 4..10);
        assert_eq!(s(12, 0).sampled_levels(10), 10..10); // nothing resident: no view
        // A changed sampled range drops the cached view (a new one is made on request).
        let mut cached = s(3, 3);
        cached.view = ash::vk::Handle::from_raw(0x1234);
        assert_eq!(after_call(Some(cached), 3, 10, 10).view, cached.view);
        assert_eq!(after_call(Some(cached), 1, 10, 1).view, ash::vk::ImageView::null());
    }

    #[test]
    fn count_saturates_without_retaining_per_asset_state() {
        let counter = AtomicU64::new(u64::MAX - 1);
        count(&counter, 9);
        assert_eq!(counter.load(Ordering::Relaxed), u64::MAX);
    }

    #[test]
    fn invalid_content_never_reuses_uploaded_levels_or_a_cached_view() {
        let old = StreamedState { valid: false, uploaded_from: 1, uploads: 7,
            view: ash::vk::Handle::from_raw(0x1234), ..Default::default() };
        assert_eq!(residency(Some(old), 3, 9).upload, 3..9);
        let next = after_call(Some(old), 3, 9, 5);
        assert_eq!((next.uploaded_from, next.uploads, next.view), (5, 1, ash::vk::ImageView::null()));
        assert_eq!(next.sampled_levels(9), 5..9);
    }

    #[test]
    fn same_footprint_volume_tail_collision_is_not_accepted_as_residency_proof() {
        let full = Desc { w: 16, h: 16, cnt: 8, kind: 3, fmt: 0x0a, tile: 9,
            samples: 0, mips: 5, f11: 0, f13: 0 };
        let reduced = Desc { w: 8, h: 8, cnt: 4, mips: 4, ..full };
        let a = plan_txd_surface_bytes(&full, 0x47);
        let b = plan_txd_surface_bytes(&reduced, 0x47);
        assert_eq!(a.source_bytes, b.source_bytes);
        assert_ne!(a.mips[1].tail_origin, b.mips[0].tail_origin);
        assert!(plan_resident(&full, 0x47, a.source_bytes as u64, 1).is_err());
        assert!(plan_resident(&full, 0x47, a.source_bytes as u64, 0).is_ok());
    }

    #[test]
    fn full_allocation_volume_uses_all_depth_slabs_and_rejects_reduced_guessing() {
        use sv_stream_bridge::startup_txd_layout::plan_txd_surface;
        // RGBA16F and R16F volume shapes already seen in the title. Footprints come from
        // the existing surface planner, not fabricated runtime records.
        for (w, h, depth, fmt, hw) in [(32, 64, 32, 0x0a, 0x47), (256, 32, 8, 0x36, 0x0e)] {
            for tile in [0, 5, 9] {
                let desc = Desc { w, h, cnt: depth, kind: 3, fmt, tile, samples: 0, mips: 6, f11: 0, f13: 0 };
                assert!(lowerable(&desc, hw).is_ok());
                let layout = plan_txd_surface(TxdSourceDesc { kind: 3, hw_format: hw as u8, tile_mode: tile,
                    width: w as u32, height: h as u32, depth_or_layers: depth as u32, mip_levels: 6, footprint: 0 }).unwrap();
                let (same, skipped) = plan_resident(&desc, hw, layout.source_bytes as u64, 0).unwrap();
                assert!(plan_resident(&desc, hw, layout.source_bytes as u64, 2).is_err());
                assert_eq!(skipped, 0);
                assert_eq!(same.array_layers, 1);
                let spans = same.source_mip_spans(0).unwrap();
                assert!(!spans.is_empty());
                if tile == 0 { assert_eq!(spans.len(), depth as usize, "linear volume has one span per slice"); }
                let source = vec![0x6d; same.source_bytes];
                let chain = detile_levels(&same, 2..6, &source).unwrap();
                for (i, bytes) in chain.iter().enumerate() {
                    assert_eq!(bytes.len(), same.mips[i + 2].tight_layer_bytes);
                    assert!(bytes.iter().all(|&b| b == 0x6d));
                }
                assert!(plan_resident(&desc, hw, layout.source_bytes as u64 - 1, 2).is_err());
            }
        }
    }

    #[test]
    fn four_callers_return_after_their_call() {
        assert_eq!(caller_returns(), [0x002E_DEF3, 0x002E_E87E, 0x0300_5221, 0x0300_53C5]);
        for (i, ret) in [0x002E_DEF3usize, 0x002E_E87E, 0x0300_5221, 0x0300_53C5].into_iter().enumerate() {
            assert_eq!(caller_index(ret), Some(i));
        }
        assert_eq!(caller_index(0x002E_DEEE), None);
        assert_eq!(sv_core::sym!("RebuildRetailStreamedTextureView"), 0x0133_FEE0);
    }
}
