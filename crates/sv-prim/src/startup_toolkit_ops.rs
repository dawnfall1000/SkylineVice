//! PR5: clear / fill / copy and surface-metadata lowering of the statically
//! linked Agc::Toolkit (62 compute/graphics programs, bank built at ELF
//! 0x00001340). Under the replace-at-producer rule no Toolkit program is
//! ported: every engine-side Toolkit operation either becomes a native
//! Vulkan transfer/clear, a barrier, or nothing (HTILE/DCC/CMASK/FMASK/VRS
//! metadata does not exist on native images).
//!
//! Three layers:
//!   1. `PROGRAMS`: the classified catalog of all 62 programs (a metadata-only,
//!      b data work, c unknown) with live/dead reach from the retail ELF.
//!   2. `lower_*`: native lowerings of the operations, on the active ordered
//!      recording (`startup_reader_chokes::Recording`), with image layout
//!      tracking through the reader-choke tracker.
//!   3. The `RecordDefaultClearDraw` (ELF 0x022EDE80) owner: the engine-level
//!      fullscreen clear of the bound targets, entered by
//!      `ClearRetailBoundRenderTargets` (8 callers) and by
//!      `PrepareSelectedRenderTargets` (0x0198A2C7).
//!
//! Evidence and limits are in target/handoff-toolkit-ops.md. Nothing here is a
//! witness of a title run.
#![allow(dead_code)]

use crate::startup_reader_chokes::{self as chokes, ImageRole, ImageUse, NativeBinding, Recording};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::sync::atomic::{AtomicU64, Ordering};

pub const STOCK: u32 = 0;
pub const NATIVE: u32 = 1;
pub const STOP: u32 = 2;

// ------------------------------------------------------------------ catalog

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    /// (a) metadata only: barrier / no-op / layout transition on PC.
    Metadata,
    /// (b) real data work: clear / fill / copy / blit or a small compute.
    Data,
    /// (c) unknown operands.
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// Referenced by engine code outside the bank constructor.
    Live,
    /// Only the bank constructor (0x1340/0x1F5E) and its cell stores reference it.
    Dead,
}

pub struct Program {
    pub name: &'static str,
    /// Cell holding the program object pointer (ELF VA).
    pub cell: u32,
    pub class: Class,
    pub reach: Reach,
    /// Native lowering (a tag the handoff expands).
    pub lowering: &'static str,
}

macro_rules! prog {
    ($n:expr, $c:expr, $k:ident, $r:ident, $l:expr) => {
        Program { name: $n, cell: $c, class: Class::$k, reach: Reach::$r, lowering: $l }
    };
}

pub static PROGRAMS: std::sync::LazyLock<[Program; 62]> = std::sync::LazyLock::new(|| {
    [
        prog!(
            "cs_set_uint_c",
            sv_core::sym!("AgcToolkitCsSetUintCProgramCell") as u32,
            Data,
            Live,
            "fill_dwords"
        ),
        prog!(
            "cs_set_uint4_c",
            sv_core::sym!("AgcToolkitCsSetUint4CProgramCell") as u32,
            Data,
            Live,
            "fill_dwords"
        ),
        prog!(
            "cs_set_uint_mask_c",
            sv_core::sym!("AgcToolkitCsSetUintMaskCProgramCell") as u32,
            Data,
            Live,
            "fill_dwords(mask)=refused; metadata bits no-op"
        ),
        prog!(
            "cs_set_uint4_mask_c",
            sv_core::sym!("AgcToolkitCsSetUint4MaskCProgramCell") as u32,
            Data,
            Live,
            "fill_dwords(mask)=refused; metadata bits no-op"
        ),
        prog!(
            "cs_set_uint_fast_c",
            sv_core::sym!("AgcToolkitCsSetUintFastCProgramCell") as u32,
            Data,
            Dead,
            "fill_dwords"
        ),
        prog!(
            "cs_copybuffer_c",
            sv_core::sym!("AgcToolkitCsCopybufferCProgramCell") as u32,
            Data,
            Dead,
            "copy_buffer"
        ),
        prog!(
            "cs_copytexture1d_c",
            sv_core::sym!("AgcToolkitCsCopytexture1dCProgramCell") as u32,
            Data,
            Dead,
            "copy_image"
        ),
        prog!(
            "cs_copytexture1d_f2s_c",
            sv_core::sym!("AgcToolkitCsCopytexture1dF2sCProgramCell") as u32,
            Data,
            Dead,
            "compute (float to signed reinterpret)"
        ),
        prog!(
            "cs_copytexture1d_f2u_c",
            sv_core::sym!("AgcToolkitCsCopytexture1dF2uCProgramCell") as u32,
            Data,
            Dead,
            "compute (float to unsigned reinterpret)"
        ),
        prog!(
            "cs_copytexture1d_s2f_c",
            sv_core::sym!("AgcToolkitCsCopytexture1dS2fCProgramCell") as u32,
            Data,
            Dead,
            "compute (signed to float reinterpret)"
        ),
        prog!(
            "cs_copytexture1d_u2f_c",
            sv_core::sym!("AgcToolkitCsCopytexture1dU2fCProgramCell") as u32,
            Data,
            Dead,
            "compute (unsigned to float reinterpret)"
        ),
        prog!(
            "cs_copytexture2d_c",
            sv_core::sym!("AgcToolkitCsCopytexture2dCProgramCell") as u32,
            Data,
            Dead,
            "copy_image"
        ),
        prog!(
            "cs_copytexture2d_f2s_c",
            sv_core::sym!("AgcToolkitCsCopytexture2dF2sCProgramCell") as u32,
            Data,
            Dead,
            "compute (float to signed reinterpret)"
        ),
        prog!(
            "cs_copytexture2d_f2u_c",
            sv_core::sym!("AgcToolkitCsCopytexture2dF2uCProgramCell") as u32,
            Data,
            Dead,
            "compute (float to unsigned reinterpret)"
        ),
        prog!(
            "cs_copytexture2d_s2f_c",
            sv_core::sym!("AgcToolkitCsCopytexture2dS2fCProgramCell") as u32,
            Data,
            Dead,
            "compute (signed to float reinterpret)"
        ),
        prog!(
            "cs_copytexture2d_u2f_c",
            sv_core::sym!("AgcToolkitCsCopytexture2dU2fCProgramCell") as u32,
            Data,
            Dead,
            "compute (unsigned to float reinterpret)"
        ),
        prog!(
            "cs_copytexture3d_c",
            sv_core::sym!("AgcToolkitCsCopytexture3dCProgramCell") as u32,
            Data,
            Dead,
            "copy_image"
        ),
        prog!(
            "cs_copytexture3d_f2s_c",
            sv_core::sym!("AgcToolkitCsCopytexture3dF2sCProgramCell") as u32,
            Data,
            Dead,
            "compute (float to signed reinterpret)"
        ),
        prog!(
            "cs_copytexture3d_f2u_c",
            sv_core::sym!("AgcToolkitCsCopytexture3dF2uCProgramCell") as u32,
            Data,
            Dead,
            "compute (float to unsigned reinterpret)"
        ),
        prog!(
            "cs_copytexture3d_s2f_c",
            sv_core::sym!("AgcToolkitCsCopytexture3dS2fCProgramCell") as u32,
            Data,
            Dead,
            "compute (signed to float reinterpret)"
        ),
        prog!(
            "cs_copytexture3d_u2f_c",
            sv_core::sym!("AgcToolkitCsCopytexture3dU2fCProgramCell") as u32,
            Data,
            Dead,
            "compute (unsigned to float reinterpret)"
        ),
        prog!(
            "cs_copyrawtexture1d_c",
            sv_core::sym!("AgcToolkitCsCopyrawtexture1dCProgramCell") as u32,
            Data,
            Dead,
            "copy_image"
        ),
        prog!(
            "cs_copyrawtexture2d_c",
            sv_core::sym!("AgcToolkitCsCopyrawtexture2dCProgramCell") as u32,
            Data,
            Dead,
            "copy_image"
        ),
        prog!(
            "cs_copyrawtexture3d_c",
            sv_core::sym!("AgcToolkitCsCopyrawtexture3dCProgramCell") as u32,
            Data,
            Dead,
            "copy_image"
        ),
        prog!(
            "cs_cleartexture1d_c",
            sv_core::sym!("AgcToolkitCsCleartexture1dCProgramCell") as u32,
            Data,
            Live,
            "clear_image_range"
        ),
        prog!(
            "cs_cleartexture2d_c",
            sv_core::sym!("AgcToolkitCsCleartexture2dCProgramCell") as u32,
            Data,
            Live,
            "clear_image_range"
        ),
        prog!(
            "cs_cleartexture2d_frag0_c",
            sv_core::sym!("AgcToolkitCsCleartexture2dFrag0CProgramCell") as u32,
            Data,
            Live,
            "clear_image_range (all samples)"
        ),
        prog!(
            "cs_cleartexture2d_frag23_c",
            sv_core::sym!("AgcToolkitCsCleartexture2dFrag23CProgramCell") as u32,
            Unknown,
            Live,
            "paired with frag0: no-op after an equal frag0 clear, else refused"
        ),
        prog!(
            "cs_cleartexture2d_frag234567_c",
            sv_core::sym!("AgcToolkitCsCleartexture2dFrag234567CProgramCell") as u32,
            Unknown,
            Live,
            "paired with frag0: no-op after an equal frag0 clear, else refused"
        ),
        prog!(
            "cs_cleartexture3d_c",
            sv_core::sym!("AgcToolkitCsCleartexture3dCProgramCell") as u32,
            Data,
            Live,
            "clear_image_range"
        ),
        prog!(
            "cs_dcc_retile_32bpp_c",
            sv_core::sym!("AgcToolkitCsDccRetile32bppCProgramCell") as u32,
            Metadata,
            Live,
            "no-op (DCC retile)"
        ),
        prog!(
            "cs_dcc_retile_64bpp_c",
            sv_core::sym!("AgcToolkitCsDccRetile64bppCProgramCell") as u32,
            Metadata,
            Live,
            "no-op (DCC retile)"
        ),
        prog!(
            "cs_dcc_cleartopixel_c",
            sv_core::sym!("AgcToolkitCsDccCleartopixelCProgramCell") as u32,
            Metadata,
            Live,
            "no-op (DCC fast clear expanded; native clear is logical)"
        ),
        prog!(
            "cs_dcc_cleartopixel_frags_c",
            sv_core::sym!("ClearToPixelComputeProgram") as u32,
            Data,
            Live,
            "clear_image_range (all samples) when coverage is full; native target = contradiction"
        ),
        prog!(
            "cs_htile_fixup_c",
            sv_core::sym!("AgcToolkitCsHtileFixupCProgramCell") as u32,
            Metadata,
            Live,
            "no-op / memory barrier"
        ),
        prog!(
            "cs_htile_his_fixup_c",
            sv_core::sym!("AgcToolkitCsHtileHisFixupCProgramCell") as u32,
            Metadata,
            Live,
            "no-op / memory barrier"
        ),
        prog!(
            "cs_vrs_cmask_to_tex_c",
            sv_core::sym!("AgcToolkitCsVrsCmaskToTexCProgramCell") as u32,
            Metadata,
            Dead,
            "no-op (VRS image is a native image)"
        ),
        prog!(
            "cs_vrs_tex_to_htile_2bit_c",
            sv_core::sym!("AgcToolkitCsVrsTexToHtile2bitCProgramCell") as u32,
            Metadata,
            Dead,
            "no-op"
        ),
        prog!(
            "cs_vrs_tex_to_htile_4bit_c",
            sv_core::sym!("AgcToolkitCsVrsTexToHtile4bitCProgramCell") as u32,
            Metadata,
            Dead,
            "no-op"
        ),
        prog!(
            "cs_memset_uint_c",
            sv_core::sym!("AgcToolkitCsMemsetUintCProgramCell") as u32,
            Data,
            Dead,
            "fill_dwords"
        ),
        prog!(
            "cs_memset_uint3_c",
            sv_core::sym!("AgcToolkitCsMemsetUint3CProgramCell") as u32,
            Data,
            Dead,
            "fill_dwords"
        ),
        prog!(
            "cs_memset_uint3_rem_c",
            sv_core::sym!("AgcToolkitCsMemsetUint3RemCProgramCell") as u32,
            Data,
            Dead,
            "fill_dwords"
        ),
        prog!(
            "cs_memset_uint3_rem_unaligned_c",
            sv_core::sym!("AgcToolkitCsMemsetUint3RemUnalignedCProgramCell") as u32,
            Data,
            Dead,
            "fill_dwords"
        ),
        prog!(
            "cs_memset_uint4_c",
            sv_core::sym!("AgcToolkitCsMemsetUint4CProgramCell") as u32,
            Data,
            Dead,
            "fill_dwords"
        ),
        prog!(
            "cs_memset_uint4_rem_c",
            sv_core::sym!("AgcToolkitCsMemsetUint4RemCProgramCell") as u32,
            Data,
            Dead,
            "fill_dwords"
        ),
        prog!(
            "cs_memset_uint4_rem_unaligned_c",
            sv_core::sym!("AgcToolkitCsMemsetUint4RemUnalignedCProgramCell") as u32,
            Data,
            Dead,
            "fill_dwords"
        ),
        prog!(
            "vex_clear_vv",
            sv_core::sym!("DeferredClearVertexProgram") as u32,
            Data,
            Live,
            "default_clear_draw (clear attachments)"
        ),
        prog!(
            "pix_dummy_exp32gr_p",
            sv_core::sym!("AgcToolkitPixDummyExp32grPProgramCell") as u32,
            Metadata,
            Live,
            "omit fragment stage"
        ),
        prog!(
            "pix_dummy_exp32abgr_p",
            sv_core::sym!("AgcToolkitPixDummyExp32abgrPProgramCell") as u32,
            Metadata,
            Dead,
            "omit fragment stage"
        ),
        prog!(
            "pix_dummy_p",
            sv_core::sym!("AgcToolkitPixDummyPProgramCell") as u32,
            Metadata,
            Dead,
            "omit fragment stage"
        ),
        prog!(
            "pix_clear_p",
            sv_core::sym!("AgcToolkitPixClearPProgramCell") as u32,
            Data,
            Dead,
            "default_clear_draw"
        ),
        prog!(
            "pix_generateMipMaps_2d_p",
            sv_core::sym!("AgcToolkitPixGenerateMipMaps2dPProgramCell") as u32,
            Data,
            Dead,
            "blit chain (vkCmdBlitImage)"
        ),
        prog!(
            "pix_generateMipMaps_3d_p",
            sv_core::sym!("AgcToolkitPixGenerateMipMaps3dPProgramCell") as u32,
            Data,
            Dead,
            "blit chain (vkCmdBlitImage)"
        ),
        prog!(
            "pix_clear_32_abgr_p",
            sv_core::sym!("AgcToolkitPixClear32AbgrPProgramCell") as u32,
            Data,
            Dead,
            "default_clear_draw"
        ),
        prog!(
            "pix_clear_32_ar_p",
            sv_core::sym!("AgcToolkitPixClear32ArPProgramCell") as u32,
            Data,
            Dead,
            "default_clear_draw"
        ),
        prog!(
            "pix_clear_32_gr_p",
            sv_core::sym!("AgcToolkitPixClear32GrPProgramCell") as u32,
            Data,
            Dead,
            "default_clear_draw"
        ),
        prog!(
            "pix_clear_32_r_p",
            sv_core::sym!("AgcToolkitPixClear32RPProgramCell") as u32,
            Data,
            Dead,
            "default_clear_draw"
        ),
        prog!(
            "pix_clear_fp16_abgr_p",
            sv_core::sym!("AgcToolkitPixClearFp16AbgrPProgramCell") as u32,
            Data,
            Dead,
            "default_clear_draw"
        ),
        prog!(
            "pix_clear_sint16_abgr_p",
            sv_core::sym!("AgcToolkitPixClearSint16AbgrPProgramCell") as u32,
            Data,
            Dead,
            "default_clear_draw"
        ),
        prog!(
            "pix_clear_snorm16_abgr_p",
            sv_core::sym!("AgcToolkitPixClearSnorm16AbgrPProgramCell") as u32,
            Data,
            Dead,
            "default_clear_draw"
        ),
        prog!(
            "pix_clear_uint16_abgr_p",
            sv_core::sym!("AgcToolkitPixClearUint16AbgrPProgramCell") as u32,
            Data,
            Dead,
            "default_clear_draw"
        ),
        prog!(
            "pix_clear_unorm16_abgr_p",
            sv_core::sym!("AgcToolkitPixClearUnorm16AbgrPProgramCell") as u32,
            Data,
            Dead,
            "default_clear_draw"
        ),
    ]
});

pub fn program_by_cell(cell: u32) -> Option<&'static Program> {
    PROGRAMS.iter().find(|p| p.cell == cell)
}

// ----------------------------------------------------------------- results

/// Outcome of one lowered operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lowered {
    /// Nothing to do on a native image: the reason names the missing metadata.
    NoOp(&'static str),
    /// A memory dependency stands in for the metadata fixup.
    Barrier,
    /// Commands were recorded.
    Recorded(&'static str),
}

static NOOPS: AtomicU64 = AtomicU64::new(0);
static BARRIERS: AtomicU64 = AtomicU64::new(0);
static RECORDED: AtomicU64 = AtomicU64::new(0);
static REFUSED: AtomicU64 = AtomicU64::new(0);

/// (no-ops, barriers, recorded, refused) since the last call.
pub fn take_stats() -> (u64, u64, u64, u64) {
    (
        NOOPS.swap(0, Ordering::Relaxed),
        BARRIERS.swap(0, Ordering::Relaxed),
        RECORDED.swap(0, Ordering::Relaxed),
        REFUSED.swap(0, Ordering::Relaxed),
    )
}

fn count(result: Result<Lowered>) -> Result<Lowered> {
    match &result {
        Ok(Lowered::NoOp(_)) => NOOPS.fetch_add(1, Ordering::Relaxed),
        Ok(Lowered::Barrier) => BARRIERS.fetch_add(1, Ordering::Relaxed),
        Ok(Lowered::Recorded(_)) => RECORDED.fetch_add(1, Ordering::Relaxed),
        Err(_) => REFUSED.fetch_add(1, Ordering::Relaxed),
    };
    result
}

// --------------------------------------------------------- metadata fixups

/// Metadata-only operations of the Toolkit. The deferred-op decoder
/// (ELF 0x000227E0) and the colour materializer (0x001945B0) call
/// `lower_metadata` where they would dispatch these programs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetadataOp {
    /// cs_htile_fixup_c (decoder 0x00038166, gated by state flag bit 29).
    HtileFixup,
    /// cs_htile_his_fixup_c (decoder 0x00036EAD).
    HtileHisFixup,
    /// cs_dcc_retile_32bpp_c / 64bpp_c (decoder 0x0003D36F / 0x000407CA).
    DccRetile { bytes_per_pixel: u8 },
    /// cs_dcc_cleartopixel_c (31DD2E0 with a nonzero element size).
    DccClearToPixel,
    /// Metadata byte/dword fills through 8F26510 / 2CF6030 / 31DD2E0: the
    /// destination is a CMASK/DCC/HTILE surface.
    MetadataFill,
    /// cs_vrs_* and the eliminate passes (statically dead in this title).
    VrsConvert,
    /// pix_dummy_*: a pixel stage that only exists because the console needs one.
    DummyPixelStage,
}

/// Native lowering of a metadata-only operation. `target` is the native image
/// it concerns (if any); `rec` the active recording. HTILE/DCC/CMASK/FMASK do
/// not exist on native images, so the image content is already logical: the
/// operation is a no-op, plus a conservative same-queue memory barrier for the
/// fixups that sit between a clear and its first reader.
pub fn lower_metadata(rec: Option<&mut Recording<'_>>, op: MetadataOp, target: Option<&NativeBinding>) -> Result<Lowered> {
    count((|| {
        let reason = match op {
            MetadataOp::HtileFixup | MetadataOp::HtileHisFixup => {
                // The decoder emits these after a depth clear; the barrier orders that
                // clear before the first reader, which is what the fixup guaranteed.
                if let (Some(rec), Some(NativeBinding::Image { role: ImageRole::Depth, lease, .. })) = (rec, target) {
                    (rec.retain)(lease.clone())?;
                    memory_barrier(rec);
                    return Ok(Lowered::Barrier);
                }
                "HTILE does not exist on a native depth image"
            }
            MetadataOp::DccRetile { bytes_per_pixel } => {
                ensure!(matches!(bytes_per_pixel, 4 | 8), "DCC retile of {bytes_per_pixel}-byte pixels is not a Toolkit program");
                "native images carry no DCC metadata"
            }
            MetadataOp::DccClearToPixel => "native clear is already logical (no DCC clear code to expand)",
            MetadataOp::MetadataFill => "native images carry no CMASK/FMASK/DCC/HTILE storage",
            MetadataOp::VrsConvert => "VRS rate images are native images; no HTILE/CMASK conversion",
            MetadataOp::DummyPixelStage => "native pipelines may omit the fragment stage",
        };
        Ok(Lowered::NoOp(reason))
    })())
}

fn memory_barrier(rec: &mut Recording<'_>) {
    let barrier = vk::MemoryBarrier2::default()
        .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
        .src_access_mask(vk::AccessFlags2::MEMORY_WRITE)
        .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
        .dst_access_mask(vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE);
    unsafe {
        rec.device
            .cmd_pipeline_barrier2(rec.command, &vk::DependencyInfo::default().memory_barriers(&[barrier]));
    }
}

// -------------------------------------------------------------- buffer fill

/// A native buffer range (a storage-buffer alias, not a texel view).
#[derive(Clone, Copy, Debug)]
pub struct BufferRange {
    pub buffer: vk::Buffer,
    pub offset: vk::DeviceSize,
    pub size: vk::DeviceSize,
}

fn buffer_barrier(rec: &mut Recording<'_>, buffer: vk::Buffer, offset: u64, size: u64) {
    let barrier = vk::BufferMemoryBarrier2::default()
        .src_stage_mask(vk::PipelineStageFlags2::COPY | vk::PipelineStageFlags2::CLEAR)
        .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
        .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
        .dst_access_mask(vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .buffer(buffer)
        .offset(offset)
        .size(size);
    unsafe {
        rec.device
            .cmd_pipeline_barrier2(rec.command, &vk::DependencyInfo::default().buffer_memory_barriers(&[barrier]));
    }
}

/// Toolkit `memset`/`setUint` (ELF 0x031DD2E0): `count` dwords of a 1..=4 dword
/// pattern repeated with period `pattern.len()` (cell 0xE7C1EA8..0xE7C1EC0 and
/// the cs_memset_* family). `mask != 0` (the `*_mask_c` programs) is a
/// read-modify-write of metadata bits and is refused here.
pub fn fill_dwords(
    rec: &mut Recording<'_>,
    dst: &BufferRange,
    count_dwords: u64,
    pattern: &[u32],
    mask: u32,
) -> Result<Lowered> {
    count((|| {
        ensure!((1..=4).contains(&pattern.len()), "pattern of {} dwords (Toolkit takes 1..=4)", pattern.len());
        ensure!(mask == 0, "masked dword fill is a read-modify-write of metadata bits; not a native buffer operation");
        ensure!(dst.offset % 4 == 0, "fill destination offset {:#x} is not dword aligned", dst.offset);
        let bytes = count_dwords.checked_mul(4).context("fill size overflow")?;
        ensure!(bytes <= dst.size, "fill of {bytes:#x} bytes exceeds the {:#x}-byte range", dst.size);
        if bytes == 0 {
            return Ok(Lowered::NoOp("zero-length fill"));
        }
        if pattern.iter().all(|&w| w == pattern[0]) {
            unsafe { rec.device.cmd_fill_buffer(rec.command, dst.buffer, dst.offset, bytes, pattern[0]) };
        } else {
            // vkCmdUpdateBuffer: <= 65536 bytes, dword aligned. A chunk that is a
            // multiple of the period keeps the pattern phase across chunks.
            let period = pattern.len() as u64;
            let chunk_dwords = (16384 / period) * period;
            let mut done = 0u64;
            while done < count_dwords {
                let n = chunk_dwords.min(count_dwords - done);
                let mut data = Vec::with_capacity(n as usize * 4);
                for i in 0..n {
                    data.extend_from_slice(&pattern[((done + i) % period) as usize].to_le_bytes());
                }
                unsafe { rec.device.cmd_update_buffer(rec.command, dst.buffer, dst.offset + done * 4, &data) };
                done += n;
            }
        }
        buffer_barrier(rec, dst.buffer, dst.offset, bytes);
        Ok(Lowered::Recorded("fill_dwords"))
    })())
}

/// cs_copybuffer_c (statically dead in this title; included for completeness).
pub fn copy_buffer(rec: &mut Recording<'_>, src: &BufferRange, dst: &BufferRange, size: u64) -> Result<Lowered> {
    count((|| {
        ensure!(size <= src.size && size <= dst.size, "copy exceeds a range");
        ensure!(src.buffer != dst.buffer || src.offset + size <= dst.offset || dst.offset + size <= src.offset, "overlapping copy");
        unsafe {
            rec.device.cmd_copy_buffer(
                rec.command,
                src.buffer,
                dst.buffer,
                &[vk::BufferCopy { src_offset: src.offset, dst_offset: dst.offset, size }],
            );
        }
        buffer_barrier(rec, dst.buffer, dst.offset, size);
        Ok(Lowered::Recorded("copy_buffer"))
    })())
}

// -------------------------------------------------------------- image clear

/// Typed clear payload; the member must match the native format's numeric class.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ClearBits {
    Float([f32; 4]),
    Uint([u32; 4]),
    Sint([i32; 4]),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Numeric {
    Float,
    Uint,
    Sint,
}

/// Numeric class of a native colour format (by name; the table the title's
/// engine formats map onto is `vk_formats`).
pub fn numeric_class(format: vk::Format) -> Numeric {
    let name = format!("{format:?}");
    if name.contains("UINT") {
        Numeric::Uint
    } else if name.contains("SINT") {
        Numeric::Sint
    } else {
        Numeric::Float
    }
}

fn has_depth(format: vk::Format) -> bool {
    matches!(
        format,
        vk::Format::D16_UNORM
            | vk::Format::D32_SFLOAT
            | vk::Format::X8_D24_UNORM_PACK32
            | vk::Format::D16_UNORM_S8_UINT
            | vk::Format::D24_UNORM_S8_UINT
            | vk::Format::D32_SFLOAT_S8_UINT
    )
}

fn has_stencil(format: vk::Format) -> bool {
    matches!(
        format,
        vk::Format::S8_UINT | vk::Format::D16_UNORM_S8_UINT | vk::Format::D24_UNORM_S8_UINT | vk::Format::D32_SFLOAT_S8_UINT
    )
}

fn clear_value(bits: ClearBits) -> vk::ClearColorValue {
    match bits {
        ClearBits::Float(float32) => vk::ClearColorValue { float32 },
        ClearBits::Uint(uint32) => vk::ClearColorValue { uint32 },
        ClearBits::Sint(int32) => vk::ClearColorValue { int32 },
    }
}

/// Where a request is clipped: mips/layers are relative to the native view range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Subresources {
    pub first_mip: u32,
    pub last_mip: u32,
    pub first_layer: u32,
    pub last_layer: u32,
}

/// Records `vkCmdClearColorImage` over `sub` of a native colour image: the
/// lowering of cs_cleartexture{1d,2d,3d}_c and cs_cleartexture2d_frag0_c (a
/// Vulkan clear covers every sample). The image is left in
/// TRANSFER_DST_OPTIMAL for the reader-choke tracker.
pub fn clear_image_range(
    rec: &mut Recording<'_>,
    image_base: usize,
    binding: &NativeBinding,
    sub: Subresources,
    bits: ClearBits,
) -> Result<Lowered> {
    count((|| {
        let NativeBinding::Image { role, image, format, usage, range, .. } = binding else {
            bail!("clear of a native buffer binding");
        };
        ensure!(*role != ImageRole::Depth && !has_depth(*format) && !has_stencil(*format), "colour clear of a depth/stencil image");
        ensure!(usage.contains(vk::ImageUsageFlags::TRANSFER_DST), "native image lacks TRANSFER_DST");
        let class = numeric_class(*format);
        let ok = matches!(
            (class, bits),
            (Numeric::Float, ClearBits::Float(_)) | (Numeric::Uint, ClearBits::Uint(_)) | (Numeric::Sint, ClearBits::Sint(_))
        );
        ensure!(ok, "clear payload {bits:?} does not match {format:?} ({class:?})");
        ensure!(sub.first_mip <= sub.last_mip && sub.first_layer <= sub.last_layer, "reversed clear range {sub:?}");
        ensure!(
            sub.last_mip < range.level_count && sub.last_layer < range.layer_count,
            "clear range {sub:?} exceeds the view range (mips {}, layers {})",
            range.level_count,
            range.layer_count
        );
        let target = vk::ImageSubresourceRange {
            aspect_mask: vk::ImageAspectFlags::COLOR,
            base_mip_level: range.base_mip_level + sub.first_mip,
            level_count: sub.last_mip - sub.first_mip + 1,
            base_array_layer: range.base_array_layer + sub.first_layer,
            layer_count: sub.last_layer - sub.first_layer + 1,
        };
        chokes::use_image(rec, image_base, binding, ImageUse::ClearDst)?;
        unsafe {
            rec.device.cmd_clear_color_image(
                rec.command,
                *image,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                &clear_value(bits),
                &[target],
            );
        }
        Ok(Lowered::Recorded("clear_image_range"))
    })())
}

/// Pairing ledger for the EQAA fragment variants of `cs_cleartexture2d_*`.
/// `frag0` clears all samples natively; `frag23`/`frag234567` write the
/// additional fragments of the same clear. They lower to nothing only after an
/// equal `frag0` clear of the same image on the same recording; otherwise they
/// are refused (their operands cannot be proven equal).
#[derive(Default)]
pub struct FragmentLedger {
    last: Option<(vk::Image, Subresources, [u32; 4])>,
}

fn bits_words(bits: ClearBits) -> [u32; 4] {
    match bits {
        ClearBits::Float(v) => v.map(f32::to_bits),
        ClearBits::Uint(v) => v,
        ClearBits::Sint(v) => v.map(|x| x as u32),
    }
}

impl FragmentLedger {
    pub fn frag0(
        &mut self,
        rec: &mut Recording<'_>,
        image_base: usize,
        binding: &NativeBinding,
        sub: Subresources,
        bits: ClearBits,
    ) -> Result<Lowered> {
        let lowered = clear_image_range(rec, image_base, binding, sub, bits)?;
        if let NativeBinding::Image { image, .. } = binding {
            self.last = Some((*image, sub, bits_words(bits)));
        }
        Ok(lowered)
    }

    pub fn extra_fragments(&mut self, binding: &NativeBinding, sub: Subresources, bits: ClearBits) -> Result<Lowered> {
        count((|| {
            let NativeBinding::Image { image, .. } = binding else { bail!("fragment clear of a buffer") };
            match self.last {
                Some((last, s, w)) if last == *image && s == sub && w == bits_words(bits) => {
                    Ok(Lowered::NoOp("every sample already cleared by the equal frag0 clear"))
                }
                _ => bail!("extra-fragment clear without an equal preceding frag0 clear of the same range"),
            }
        })())
    }
}

/// cs_copytexture*_c / cs_copyrawtexture*_c with identical formats
/// (statically dead in this title; the f2s/f2u/s2f/u2f variants are not lowered).
pub fn copy_image_raw(
    rec: &mut Recording<'_>,
    image_base: usize,
    src: &NativeBinding,
    dst: &NativeBinding,
    mip: u32,
    layers: (u32, u32),
    extent: vk::Extent3D,
) -> Result<Lowered> {
    count((|| {
        let (NativeBinding::Image { image: si, format: sf, range: sr, .. }, NativeBinding::Image { image: di, format: df, range: dr, .. }) =
            (src, dst)
        else {
            bail!("image copy of a buffer binding");
        };
        ensure!(sf == df, "raw copy between {sf:?} and {df:?} needs a conversion program");
        ensure!(layers.0 <= layers.1 && layers.1 < sr.layer_count.min(dr.layer_count), "layer range exceeds the views");
        ensure!(mip < sr.level_count.min(dr.level_count), "mip exceeds the views");
        let aspect = if has_depth(*sf) { vk::ImageAspectFlags::DEPTH } else { vk::ImageAspectFlags::COLOR };
        ensure!(!has_stencil(*sf), "stencil images are copied per aspect by the caller");
        chokes::use_image(rec, image_base, src, ImageUse::TransferSrc)?;
        chokes::use_image(rec, image_base, dst, ImageUse::TransferDst)?;
        let region = |r: &vk::ImageSubresourceRange| vk::ImageSubresourceLayers {
            aspect_mask: aspect,
            mip_level: r.base_mip_level + mip,
            base_array_layer: r.base_array_layer + layers.0,
            layer_count: layers.1 - layers.0 + 1,
        };
        unsafe {
            rec.device.cmd_copy_image(
                rec.command,
                *si,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                *di,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                &[vk::ImageCopy::default().src_subresource(region(sr)).dst_subresource(region(dr)).extent(extent)],
            );
        }
        Ok(Lowered::Recorded("copy_image_raw"))
    })())
}

// ------------------------------------------- MaterializeColorTargetClear

/// Selection fields of a clear record as `00264050` / the caller of
/// `001945B0` normalise them (docs/history/ps5-clear-contract.md, "Selection, range
/// and sample writes"): first layer = bits [5,15] of the low word, layer count
/// = bits [21,31], first mip = bits [0,3], mip count = bits [16,19]; the final
/// indices are inclusive (first + count - 1). Static reading of the doc'd
/// extraction at 0x0002DD8D..0x0002DDA0; not witnessed on a nonempty record.
pub fn normalize_selection(word: u32) -> Result<Subresources> {
    let first_layer = (word >> 5) & 0x7ff;
    let layers = (word >> 21) & 0x7ff;
    let first_mip = word & 0xf;
    let mips = (word >> 16) & 0xf;
    ensure!(layers != 0 && mips != 0, "empty clear selection {word:#010x}");
    Ok(Subresources {
        first_mip,
        last_mip: first_mip + mips - 1,
        first_layer,
        last_layer: first_layer + layers - 1,
    })
}

/// Native lowering of the logical content of `MaterializeColorTargetClear`
/// (ELF 0x001945B0): the engine's logical four-channel binary32 clear colour
/// (carried with the resource, stored at entry+0x6C+0x50*u16(entry+0x68)) over
/// the selected subresources of a native image. The fast-clear metadata half
/// (clear-code search 0x00/0x40/0x80/0xC0 via 08F26E00, DCC/CMASK/FMASK init,
/// the frag0/frag23 EQAA split) has no native counterpart and lowers to
/// nothing. Integer formats are refused: their logical value is the packed
/// tuple of 08F263F0, which this entry does not carry.
pub fn lower_materialize(
    rec: &mut Recording<'_>,
    image_base: usize,
    binding: &NativeBinding,
    selection_word: u32,
    logical: [f32; 4],
) -> Result<Lowered> {
    let sub = normalize_selection(selection_word)?;
    let NativeBinding::Image { format, .. } = binding else { bail!("materialize of a buffer binding") };
    ensure!(numeric_class(*format) == Numeric::Float, "logical binary32 clear colour into {format:?}: integer formats need the packed tuple");
    clear_image_range(rec, image_base, binding, sub, ClearBits::Float(logical))
}

// ---------------------------------------------------------- op boundary

/// The op boundary handed to the deferred-op decoder worker: one value per
/// Toolkit dispatch the decoder or the materializer would make. `lower_op`
/// is the only entry; unsupported combinations return `Err` (the caller takes
/// its focused trap, never a fabricated success).
pub enum ToolkitOp<'a> {
    Metadata { op: MetadataOp, target: Option<&'a NativeBinding> },
    Fill { dst: BufferRange, count_dwords: u64, pattern: &'a [u32], mask: u32 },
    ClearTexture { binding: &'a NativeBinding, sub: Subresources, bits: ClearBits },
    CopyBuffer { src: BufferRange, dst: BufferRange, size: u64 },
}

pub fn lower_op(rec: &mut Recording<'_>, image_base: usize, op: ToolkitOp<'_>) -> Result<Lowered> {
    match op {
        ToolkitOp::Metadata { op, target } => lower_metadata(Some(rec), op, target),
        ToolkitOp::Fill { dst, count_dwords, pattern, mask } => fill_dwords(rec, &dst, count_dwords, pattern, mask),
        ToolkitOp::ClearTexture { binding, sub, bits } => clear_image_range(rec, image_base, binding, sub, bits),
        ToolkitOp::CopyBuffer { src, dst, size } => copy_buffer(rec, &src, &dst, size),
    }
}

// ------------------------------------------------- default clear (draw) owner

/// Engine format bytes (view + 0x13) and the pixel program the stock draw
/// selects for them (ELF 0x022EDE80 switch; docs/history/ps5-default-clear-pipelines.md).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PixelKind {
    Int32,
    Uint32,
    Uint64,
    Unorm16,
    Snorm16,
    Ordinary,
    Multi4,
    MixedF16Uint16,
    Float32,
    Float64,
}

/// Same selection as `startup_default_clear::DefaultClearRecipes::select`
/// (cross-checked by the fixture). `formats[i]` is the engine format byte of
/// bound colour slot `i`, `None` when the slot is empty.
pub fn pixel_kind(mask: u8, formats: &[Option<u8>]) -> Option<PixelKind> {
    if formats.len() > 8 {
        return None;
    }
    let active_mask = ((1u16 << formats.len()) - 1) as u8;
    let single = if mask.is_power_of_two() {
        let format = formats.get(mask.trailing_zeros() as usize).copied().flatten()?;
        match format {
            0x0b | 0x23 | 0x38 => PixelKind::Unorm16,
            0x0d | 0x25 | 0x3a => PixelKind::Snorm16,
            0x10 => PixelKind::Float64,
            0x11 => PixelKind::Uint64,
            0x29 => PixelKind::Float32,
            0x2a | 0x3e => PixelKind::Uint32,
            0x2b => PixelKind::Int32,
            _ => PixelKind::Ordinary,
        }
    } else {
        PixelKind::Ordinary
    };
    Some(if (mask & active_mask) >= 2 {
        if formats.len() == 2 && matches!(formats[1], Some(0x39 | 0x3e)) {
            PixelKind::MixedF16Uint16
        } else {
            PixelKind::Multi4
        }
    } else {
        single
    })
}

/// `v_cvt_pkrtz_f16_f32` followed by widening: the ordinary/Multi4 pixel
/// programs export through two FP16 round-toward-zero packs.
pub fn f16_rtz(x: f32) -> f32 {
    let bits = x.to_bits();
    let sign = bits & 0x8000_0000;
    let abs = bits & 0x7fff_ffff;
    if abs >= 0x7f80_0000 {
        return x; // inf / NaN
    }
    if abs >= 0x477f_e000 {
        return f32::from_bits(sign | 0x477f_e000); // 65504, the largest finite f16
    }
    let e = (abs >> 23) as i32 - 127;
    if e < -24 {
        return f32::from_bits(sign);
    }
    if e < -14 {
        // f16 subnormal: multiples of 2^-24, truncated.
        let q = 2f32.powi(-24);
        let v = (f32::from_bits(abs) / q).trunc() * q;
        return f32::from_bits(sign | v.to_bits());
    }
    f32::from_bits(sign | (abs & !0x1fff))
}

/// The clear payload one selected slot receives from the four raw carriers.
/// Err = the stock pixel program's conversion is not reproduced for this
/// (program, native format) pair; the caller stops rather than guess.
pub fn carriers_to_bits(kind: PixelKind, format: vk::Format, carriers: [u32; 4]) -> Result<ClearBits> {
    let class = numeric_class(format);
    let lanes = match format {
        vk::Format::R32_UINT | vk::Format::R32_SINT | vk::Format::R32_SFLOAT => 1,
        vk::Format::R32G32_UINT | vk::Format::R32G32_SINT | vk::Format::R32G32_SFLOAT => 2,
        _ => 4,
    };
    match kind {
        PixelKind::Ordinary | PixelKind::Multi4 | PixelKind::Unorm16 | PixelKind::Snorm16 => {
            ensure!(class == Numeric::Float, "{kind:?} program exports normalised/float data; {format:?} is {class:?}");
            let v = carriers.map(f32::from_bits);
            Ok(ClearBits::Float(if matches!(kind, PixelKind::Ordinary | PixelKind::Multi4) { v.map(f16_rtz) } else { v }))
        }
        PixelKind::Float32 | PixelKind::Float64 => {
            ensure!(class == Numeric::Float && lanes == if kind == PixelKind::Float32 { 1 } else { 2 }, "{kind:?} into {format:?}");
            let mut v = [0f32; 4];
            for i in 0..lanes {
                v[i] = f32::from_bits(carriers[i]);
            }
            Ok(ClearBits::Float(v))
        }
        PixelKind::Uint32 | PixelKind::Uint64 => {
            ensure!(class == Numeric::Uint && lanes == if kind == PixelKind::Uint32 { 1 } else { 2 }, "{kind:?} into {format:?}");
            let mut v = [0u32; 4];
            v[..lanes].copy_from_slice(&carriers[..lanes]);
            Ok(ClearBits::Uint(v))
        }
        PixelKind::Int32 => {
            ensure!(class == Numeric::Sint && lanes == 1, "Int32 program into {format:?}");
            Ok(ClearBits::Sint([carriers[0] as i32, 0, 0, 0]))
        }
        PixelKind::MixedF16Uint16 => bail!("two-output F16/Uint16 program: the u16 pair pack of MRT1 is not reproduced"),
    }
}

// Guest layout (ELF; ctx = renderer context). Verified in IDA: RecordDefaultClearDraw
// 0x022EDE80 reads these directly (0x124D0 colour views, 0x1251C count).
const CTX_COLOR_VIEWS: usize = 0x124D0;
const CTX_DEPTH_VIEW: usize = 0x12510;
const CTX_COLOR_COUNT: usize = 0x1251C;
const CTX_DEPTH_STENCIL_STATE: usize = 0x1221E;
const CTX_STENCIL_VALUE: usize = 0x12218;
const VIEW_FORMAT_BYTE: usize = 0x13;
const MAX_COLOR: usize = 8;
/// PE image RVA = ELF VA + 0x10000. The four 16-bit state ids are written by the
/// title's startup (ClearStencil/ClearDepthWriteStencil/ClearDepthTest/ClearDisabled).
pub const PE_SHIFT: usize = 0x10000;
pub static ID_STENCIL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("ClearStencilStateId"));
pub static ID_DEPTH_WRITE_STENCIL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("ClearDepthWriteStencilStateId"));
pub static ID_DEPTH_TEST: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("ClearDepthTestStateId"));
pub static ID_DISABLED: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("WitnessR25WitnessGenG174"));

unsafe fn rd<T: Copy>(p: usize) -> T {
    unsafe { (p as *const T).read_unaligned() }
}

/// Which aspects the stock clear draw writes, from the depth/stencil state id
/// the caller installed (ClearRetailBoundRenderTargets / PrepareSelectedRenderTargets).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DepthStencilWrites {
    pub depth: bool,
    pub stencil: bool,
}

pub fn writes_of_state(state: u16, stencil_id: u16, depth_stencil_id: u16, depth_test_id: u16, disabled_id: u16) -> Option<DepthStencilWrites> {
    if state == depth_stencil_id {
        Some(DepthStencilWrites { depth: true, stencil: true })
    } else if state == depth_test_id {
        Some(DepthStencilWrites { depth: true, stencil: false })
    } else if state == stencil_id {
        Some(DepthStencilWrites { depth: false, stencil: true })
    } else if state == disabled_id {
        Some(DepthStencilWrites { depth: false, stencil: false })
    } else {
        None
    }
}

/// Inputs of one RecordDefaultClearDraw call.
#[derive(Clone, Copy, Debug)]
pub struct DefaultClear {
    pub mask: u32,
    pub carriers: [u32; 4],
    pub depth: f32,
    pub stencil: u8,
    pub writes: DepthStencilWrites,
}

/// Native lowering of the stock fullscreen clear draw over native bindings.
/// `colors[slot]` is the native binding of each *selected* slot, `formats` the
/// engine format byte of every bound slot (for the pixel-program choice).
/// Clears use the whole view range; the stock draw is clipped by the engine
/// viewport/scissor, which the callers set to the full target immediately
/// before (BindRetailRenderTargetBacking: UpdateRetailViewportMatrices;
/// unverified at runtime).
pub fn lower_default_clear(
    rec: &mut Recording<'_>,
    image_base: usize,
    clear: &DefaultClear,
    formats: &[Option<u8>],
    colors: &[Option<NativeBinding>; MAX_COLOR],
    depth: Option<&NativeBinding>,
) -> Result<Lowered> {
    count((|| {
        let mut done = false;
        if clear.mask != 0 {
            let kind = pixel_kind(clear.mask as u8, formats).context("no pixel program for the selected slots")?;
            for slot in 0..MAX_COLOR {
                if clear.mask & (1 << slot) == 0 {
                    continue;
                }
                let binding = colors[slot].as_ref().with_context(|| format!("selected slot {slot} has no native binding"))?;
                let NativeBinding::Image { format, range, .. } = binding else { bail!("buffer in colour slot {slot}") };
                let bits = carriers_to_bits(kind, *format, clear.carriers)?;
                let sub = Subresources {
                    first_mip: 0,
                    last_mip: range.level_count - 1,
                    first_layer: 0,
                    last_layer: range.layer_count - 1,
                };
                clear_image_range(rec, image_base, binding, sub, bits).map(|_| ())?;
                done = true;
            }
        }
        if clear.writes.depth || clear.writes.stencil {
            let binding = depth.context("depth/stencil write selected without a native depth view")?;
            let NativeBinding::Image { image, format, usage, range, role, .. } = binding else { bail!("buffer in depth slot") };
            ensure!(*role == ImageRole::Depth, "depth slot holds a {role:?} binding");
            ensure!(usage.contains(vk::ImageUsageFlags::TRANSFER_DST), "native depth image lacks TRANSFER_DST");
            let mut aspect = vk::ImageAspectFlags::empty();
            if clear.writes.depth && has_depth(*format) {
                aspect |= vk::ImageAspectFlags::DEPTH;
            }
            if clear.writes.stencil && has_stencil(*format) {
                aspect |= vk::ImageAspectFlags::STENCIL;
            }
            if !aspect.is_empty() {
                chokes::use_image(rec, image_base, binding, ImageUse::ClearDst)?;
                // The tracker transitions all aspects of the image; a combined format must
                // be cleared in one call per aspect set that the transition covered.
                let sub = vk::ImageSubresourceRange { aspect_mask: aspect, ..*range };
                unsafe {
                    rec.device.cmd_clear_depth_stencil_image(
                        rec.command,
                        *image,
                        vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                        &vk::ClearDepthStencilValue { depth: clear.depth.clamp(0.0, 1.0), stencil: clear.stencil as u32 },
                        &[sub],
                    );
                }
                done = true;
            }
        }
        Ok(if done { Lowered::Recorded("default_clear") } else { Lowered::NoOp("no selected colour or depth/stencil write") })
    })())
}

// -------------------------------------------------------- guest bridge

/// Saved register block of the thunk (`_SAVE`): r11, r10, r9, r8, rdi, rsi,
/// rdx, rcx, rax, flags.
#[repr(C)]
struct Saved {
    r11: u64,
    r10: u64,
    r9: u64,
    r8: u64,
    rdi: u64,
    rsi: u64,
    rdx: u64,
    rcx: u64,
}

/// RecordDefaultClearDraw(ctx=rdi, mask=esi, carriers=rdx -> f32[4], depth=xmm0).
/// 0 = stock, 1 = native clear recorded (stock draw skipped), 2 = stop.
///
/// # Safety
/// `image` is the guest image base; `saved` the thunk's register block; the
/// guest context, view records and carriers are readable guest memory.
pub unsafe fn default_clear_draw(image: usize, saved: *const u64, depth: f32) -> Result<u32> {
    unsafe { clear_draw(image, saved, depth, false) }
}

/// The color-only caller of ClearRetailBoundRenderTargets has not entered the
/// stock clear-state scope yet. Its write flags, not the current depth state,
/// govern this operation. Use the same target resolution and ordered Vulkan
/// clear as the inner draw, before any stock registry access.
unsafe fn clear_draw(image: usize, saved: *const u64, depth: f32, color_only: bool) -> Result<u32> {
    let s = unsafe { &*(saved as *const Saved) };
    let ctx = s.rdi as usize;
    ensure!(ctx != 0, "null renderer context");
    let count = (unsafe { rd::<u32>(ctx + CTX_COLOR_COUNT) } as usize).min(MAX_COLOR);
    let mut mask = (s.rsi as u32) & ((1u32 << count) - 1);
    let mut colors: [Option<NativeBinding>; MAX_COLOR] = Default::default();
    let mut formats: Vec<Option<u8>> = Vec::with_capacity(count);
    let (mut native, mut stock) = (0, 0);
    for slot in 0..count {
        let view = unsafe { rd::<usize>(ctx + CTX_COLOR_VIEWS + 8 * slot) };
        if view == 0 {
            formats.push(None);
            if color_only {
                mask &= !(1 << slot); // The outer stock loop excludes missing wrappers.
            }
            continue;
        }
        formats.push(Some(unsafe { rd::<u8>(view + VIEW_FORMAT_BYTE) }));
        if mask & (1 << slot) == 0 {
            continue;
        }
        match chokes::resolve_attachment(image, view) {
            Some(binding) => {
                colors[slot] = Some(binding);
                native += 1;
            }
            None => stock += 1,
        }
    }
    let (writes, depth_view) = if color_only {
        (DepthStencilWrites { depth: false, stencil: false }, 0)
    } else {
        let stencil_id = unsafe { rd::<u16>(image + PE_SHIFT + *ID_STENCIL) };
        let both_id = unsafe { rd::<u16>(image + PE_SHIFT + *ID_DEPTH_WRITE_STENCIL) };
        let test_id = unsafe { rd::<u16>(image + PE_SHIFT + *ID_DEPTH_TEST) };
        let off_id = unsafe { rd::<u16>(image + PE_SHIFT + *ID_DISABLED) };
        let state = unsafe { rd::<u16>(ctx + CTX_DEPTH_STENCIL_STATE) };
        let writes = writes_of_state(state, stencil_id, both_id, test_id, off_id)
            .with_context(|| format!("depth/stencil state id {state:#x} is none of the four clear ids"))?;
        (writes, unsafe { rd::<usize>(ctx + CTX_DEPTH_VIEW) })
    };
    let mut depth_binding = None;
    if (writes.depth || writes.stencil) && depth_view != 0 {
        match chokes::resolve_attachment(image, depth_view) {
            Some(binding) => {
                depth_binding = Some(binding);
                native += 1;
            }
            None => stock += 1,
        }
    }
    if native == 0 {
        return Ok(STOCK);
    }
    ensure!(stock == 0, "clear mixes native and stock targets ({native} native, {stock} stock)");
    let carriers_ptr = s.rdx as usize;
    ensure!(carriers_ptr != 0, "null clear carriers");
    let carriers = [0usize, 4, 8, 12].map(|o| unsafe { rd::<u32>(carriers_ptr + o) });
    let clear = DefaultClear {
        mask,
        carriers,
        depth,
        stencil: if writes.stencil { unsafe { rd::<u8>(ctx + CTX_STENCIL_VALUE) } } else { 0 },
        writes,
    };
    let mut generation = 0u64;
    chokes::with_recording(image, &mut |rec| {
        generation = rec.frame;
        lower_default_clear(rec, image, &clear, &formats, &colors, depth_binding.as_ref()).map(|_| ())
    })?;
    sv_core::svtrace::emit("native.clear", |e| {
        // The hook owns RecordDefaultClearDraw (or the colour-only ToolkitOpsClear
        // arm, which reaches it through 022EDDAE). The stock AGC draw both replace is
        // record_default_clear_triangle, ELF 0x022EE37D = RecordDefaultClearDraw + 0x4FD
        // (IDA-Names-PS5-Retail.md); it has no runtime symbol of its own.
        let draw = sv_core::sym!("RecordDefaultClearDraw") as u64;
        e.site(if color_only { sv_core::sym!("ToolkitOpsClear") as u64 } else { draw })
            .replaces(draw + 0x4fd)
            .owner(if color_only { "toolkit.color_only_clear" } else { "toolkit.default_clear" })
            .u("mask", u64::from(clear.mask))
            .b("depth_write", clear.writes.depth)
            .b("stencil_write", clear.writes.stencil)
            .u("count", 3)
            .generation(generation);
        let first = (0..MAX_COLOR).find(|&slot| clear.mask & (1 << slot) != 0);
        if let Some(slot) = first {
            if let Some(NativeBinding::Image { image: target, format, extent, .. }) = colors[slot].as_ref() {
                e.target(vk::Handle::as_raw(*target), format.as_raw(), extent.width, extent.height);
            }
            if let Some(Some(view_format)) = formats.get(slot) {
                e.u("view_fmt", u64::from(*view_format));
            }
        }
    });
    Ok(NATIVE)
}

fn bridge(name: &str, f: impl FnOnce() -> Result<u32>) -> u32 {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(Ok(status)) => status,
        Ok(Err(error)) => {
            eprintln!("SkylineVice toolkit {name} stop: {error:#}");
            STOP
        }
        Err(_) => {
            eprintln!("SkylineVice toolkit {name} stop: panic");
            STOP
        }
    }
}

/// Thunk entry at ELF 0x022EDE80 (RecordDefaultClearDraw).
///
/// # Safety
/// See `default_clear_draw`.
pub unsafe extern "sysv64" fn skylinevice_toolkit_default_clear(
    image: usize, saved: *const u64, color_only: u32, depth: f32,
) -> u32 {
    bridge("default clear", || unsafe {
        match color_only {
            0 => default_clear_draw(image, saved, depth),
            1 => clear_draw(image, saved, depth, true),
            _ => bail!("invalid toolkit clear request {color_only}"),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_is_complete() {
        assert_eq!(PROGRAMS.len(), 62);
        for (i, p) in PROGRAMS.iter().enumerate() {
            assert_eq!(
                p.cell,
                sv_core::sym!("AgcToolkitCsSetUintCProgramCell") as u32 + 8 * i as u32,
                "{}",
                p.name
            );
        }
        assert_eq!(PROGRAMS.iter().filter(|p| p.reach == Reach::Live).count(), 18);
    }

    #[test]
    fn f16_truncates() {
        assert_eq!(f16_rtz(1.0), 1.0);
        assert_eq!(f16_rtz(0.0), 0.0);
        assert!(f16_rtz(0.3) <= 0.3 && f16_rtz(0.3) > 0.2998);
        assert_eq!(f16_rtz(1.0e9), 65504.0);
        assert_eq!(f16_rtz(1.0e-9), 0.0);
        assert_eq!(f16_rtz(-0.3), -f16_rtz(0.3));
    }
}
