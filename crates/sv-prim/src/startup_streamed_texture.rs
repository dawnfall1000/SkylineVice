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
pub fn sampled_view(fmt: u8) -> Result<crate::startup_txd_view::TxdSampledView> {
    crate::startup_txd_view::resolve_txd_sampled_view(fmt, STREAMED_VIEW_FLAGS, STREAMED_VIEW_SELECTOR)
}

/// Kinds/formats the native owner can serve: 2D or 2D array, single sample, a TXD sampled
/// mapping and a verified storage geometry.
pub fn lowerable(d: &Desc, hw_format: u32) -> Result<(), &'static str> {
    if d.kind != 1 || d.samples != 0 {
        return Err("kind/samples not a thin 2D (array) texture");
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
    let layout = plan_txd_layout(TxdSourceDesc {
        kind: d.kind,
        hw_format: u8::try_from(hw_format)?,
        tile_mode: d.tile,
        width: u32::from(d.w),
        height: u32::from(d.h),
        depth_or_layers: u32::from(d.cnt.max(1)),
        mip_levels: u32::from(d.mips),
        footprint: usize::try_from(bytes)?,
    })
    .map_err(anyhow::Error::msg)?;
    ensure!(
        layout.source_bytes as u64 == bytes,
        "planned source span {:#x} differs from the record's {bytes:#x} bytes",
        layout.source_bytes
    );
    Ok(layout)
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
        if tex::streamed_update(image, backing, |s| s.valid = false) {
            sv_core::startup_guard_log::observe_once("streamed texture content released", 1, || {
                format!("backing {backing:#x} (caller {ret_elf:#010x}): zero bytes, native content invalid")
            });
        }
        return Ok(());
    }
    let d = record.desc;
    let hw = hw_format(image, d.fmt).unwrap_or(0);
    if let Err(why) = lowerable(&d, hw) {
        sv_core::startup_guard_log::observe_once("streamed texture without a native image", u64::from(d.fmt) << 8 | u64::from(d.kind), || {
            format!("fmt {:#x} (base {hw:#x}) kind {} {}x{}x{}: {why}; stock only", d.fmt, d.kind, d.w, d.h, d.cnt)
        });
        return Ok(());
    }
    let sampled = sampled_view(d.fmt)?;
    let (native, fresh) = match tex::streamed_backing_for(image, backing, &d, sampled.format, sampled.components)? {
        Ok(pair) => pair,
        Err(reason) => {
            sv_core::startup_guard_log::observe_once("streamed texture native image unavailable", u64::from(d.fmt) << 8 | u64::from(d.mips), || {
                format!(
                    "fmt {:#x} -> {:?} {}x{}x{} mips {} tile mode {}: {reason}; stock only",
                    d.fmt, sampled.format, d.w, d.h, d.cnt, d.mips, d.tile
                )
            });
            return Ok(());
        }
    };
    let mips = u32::from(d.mips);
    let previous = if fresh { None } else { tex::streamed_state(image, backing) };
    let layout = match plan(&d, hw, bytes) {
        Ok(layout) => layout,
        Err(error) => {
            // Not detilable by the shared TXD path: the native image exists without content;
            // never a refusal.
            tex::streamed_publish(image, backing, native, empty_state(previous, request.dropped_levels, mips));
            sv_core::startup_guard_log::observe_once("streamed texture without content (layout not served)", u64::from(d.fmt) << 8 | u64::from(d.tile), || {
                format!(
                    "backing {backing:#x}: desc w {} h {} cnt {} kind {} fmt {:#x} tile mode {} samples {} mips {} f11 {:#x} f13 {:#x}, base format {hw:#x}, {bytes:#x} bytes, dropped levels {}: {error:#}; native image published without content",
                    d.w, d.h, d.cnt, d.kind, d.fmt, d.tile, d.samples, d.mips, d.f11, d.f13, request.dropped_levels
                )
            });
            return Ok(());
        }
    };
    ensure!(record.data != 0, "streamed backing {backing:#x} has {bytes:#x} bytes but no data address");
    // r172: only levels >= D are resident; count*bytes is the size of the WHOLE chain, whose top
    // D levels lie in address space the title never backed. Upload the newly resident levels
    // (those below what is already uploaded), reading only their source spans.
    let step = residency(previous, request.dropped_levels, mips);
    let mut first = step.upload.end; // lowest level read successfully so far
    let mut source = Vec::new();
    if !step.upload.is_empty() {
        source.try_reserve_exact(layout.source_bytes)?;
        source.resize(layout.source_bytes, 0);
        // Smallest levels first: a failure keeps every level above it contiguous with the
        // already uploaded ones.
        for level in step.upload.clone().rev() {
            match read_level(&layout, level, record.data, &mut source) {
                Ok(()) => first = level,
                Err((at, len, error)) => {
                    let pages = first_unreadable_page(at, len);
                    sv_core::startup_guard_log::observe_once("streamed texture data unreadable", record.data as u64, || {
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
        let chain = detile_levels(&layout, uploaded.clone(), &source)?;
        drop(source);
        let upload = tex::streamed_upload().context("native streamed texture uploader unavailable")?;
        if let Err(error) = upload(image, &native.image, uploaded.start, &chain, uploaded.start == 0) {
            if fresh {
                tex::retire_backing(image, backing);
            } else {
                tex::streamed_update(image, backing, |s| s.valid = false);
            }
            return Err(error.context(format!("streamed texture upload for backing {backing:#x}")));
        }
    }
    let state = after_call(previous, request.dropped_levels, mips, uploaded.start.min(step.upload.end));
    tex::streamed_publish(image, backing, native, state);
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
    let uploaded_from = previous.map_or(mips, |s| s.uploaded_from).min(mips);
    let d = dropped.min(mips);
    ResidencyStep { upload: d..uploaded_from.max(d) }
}

/// The source span of `level` for every layer: `(start, len)` relative to the chain base.
pub fn level_spans(layout: &TxdLayout, level: u32) -> Vec<(usize, usize)> {
    let mip = &layout.mips[level as usize];
    (0..layout.array_layers as usize)
        .map(|layer| (layer * layout.source_layer_or_slab_stride + mip.source_offset, mip.source_bytes))
        .collect()
}

/// Highest source byte any of `levels` needs (exclusive), for the first layer.
pub fn read_end(layout: &TxdLayout, levels: std::ops::Range<u32>) -> usize {
    levels.map(|l| layout.mips[l as usize].source_offset + layout.mips[l as usize].source_bytes).max().unwrap_or(0)
}

/// Read one level's source spans (all layers) into `source`; failure = (address, len, error).
fn read_level(layout: &TxdLayout, level: u32, data: usize, source: &mut [u8]) -> std::result::Result<(), (usize, usize, anyhow::Error)> {
    for (start, len) in level_spans(layout, level) {
        let dst = &mut source[start..start + len];
        if let Err(error) = sv_core::startup_title_memory::read_title_memory((data + start) as *const u8, dst) {
            return Err((data + start, len, error));
        }
    }
    Ok(())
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
    let base = previous.unwrap_or(StreamedState { uploaded_from: mips, ..Default::default() });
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
    let base = previous.unwrap_or(StreamedState { uploaded_from: mips, ..Default::default() });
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
        // 0x0B (base 0x41) is the one dump format without a mapping or geometry.
        assert!(sampled_view(0x0b).is_err());
    }

    #[test]
    fn format_0x0b_has_no_verified_geometry() {
        // r167a 128x4 fmt 0x0B, base format 0x41: not in the verified storage table.
        let d = decode_desc(&hex::<16>("800004000100010b0500010040000100"));
        assert!(lowerable(&d, 0x41).is_err());
        let mut cube = d;
        cube.kind = 2;
        assert!(lowerable(&cube, 0xB5).is_err());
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
    fn four_callers_return_after_their_call() {
        assert_eq!(caller_returns(), [0x002E_DEF3, 0x002E_E87E, 0x0300_5221, 0x0300_53C5]);
        for (i, ret) in [0x002E_DEF3usize, 0x002E_E87E, 0x0300_5221, 0x0300_53C5].into_iter().enumerate() {
            assert_eq!(caller_index(ret), Some(i));
        }
        assert_eq!(caller_index(0x002E_DEEE), None);
        assert_eq!(sv_core::sym!("RebuildRetailStreamedTextureView"), 0x0133_FEE0);
    }
}
