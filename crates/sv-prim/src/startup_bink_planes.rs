//! Retail Bink CPU plane placement and its Vulkan texture-backing producer.
//!
//! The decoder receives the stock allocation address separately from the
//! texture shell. The GPU image never aliases that CPU allocation. Its
//! uploaded version must be supplied by a decoded-frame owner, not from
//! uninitialized memory here.

use super::{BackingArgs, DONE, Desc, NativeBacking, STOCK, build_fresh_backing, rd, with_bank};
use anyhow::Context;
use ash::vk;
use std::sync::Arc;
use sv_stream_bridge::startup_stream_nodes::startup_allocation_store::{
    PhysicalStaging, physical_staging,
};

static IMMEDIATE_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PrimTexfamilySite03FB04DF"));
static DEFERRED_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PrimTexfamilySite081A249D"));

pub(super) fn bink_plane_caller(ret: usize) -> bool {
    ret == *IMMEDIATE_RETURN || ret == *DEFERRED_RETURN
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BinkPlaneStaging {
    pub source: PhysicalStaging,
    pub row_pitch: usize,
}

fn row_pitch(d: Desc, bytes: usize) -> Option<usize> {
    // 081A00B0 reserves height * align_up(width, 256). Keep the decoder's
    // padded pitch distinct from the visible R8 Vulkan extent.
    let pitch = (usize::from(d.w) + 255) & !255;
    if !(d.w != 0
        && d.h != 0
        && d.kind == 1
        && d.fmt == 0x3d
        && d.cnt == 1
        && d.mips == 1
        && d.samples == 0
        && (d.tile == 0 || d.tile == 1)
        && d.f11 == 0
        && !super::is_depth_class(&d)
        && pitch * usize::from(d.h) == bytes)
    {
        return None;
    }
    let mapped = super::engine_format_to_vk_mapped(d.fmt, 0)?;
    (mapped.format == vk::Format::R8_UNORM).then_some(pitch)
}

pub(super) unsafe fn admit_bink_plane(
    image: usize,
    a: &BackingArgs,
    d: Desc,
) -> anyhow::Result<(u32, usize)> {
    if a.tag != 0
        || a.existing != 0
        || a.a3 != 2
        || a.init_a5 != 1
        || a.flags != 0x108
        || a.cfg == 0
        || unsafe {
            rd::<u64>(a.cfg) != 0 || rd::<u64>(a.cfg + 8) != 0 || rd::<u32>(a.cfg + 0x20) != 0
        }
    {
        return Ok((STOCK, 0));
    }
    let (address, bytes): (usize, usize) = unsafe { (rd(a.cfg + 0x10), rd(a.cfg + 0x18)) };
    let (Some(row_pitch), Some(source)) = (row_pitch(d, bytes), physical_staging(address, bytes))
    else {
        return Ok((STOCK, 0));
    };
    let mut args = *a;
    args.storage_borrowed = true;
    // Do not seed at allocation. The initial storage contains no decoded frame.
    // The title owns the staging allocation through its streaming handle; the
    // native plane only records its address and size (r152).
    let result = unsafe { build_fresh_backing(image, &args, None, None, false) }?;
    if let (DONE, backing) = result {
        with_bank(image, |bank| {
            bank.bink_planes
                .insert(backing, BinkPlaneStaging { source, row_pitch });
        });
    }
    Ok(result)
}

/// The exact native texture and CPU staging generation selected by the title.
/// A decoded-frame consumer must prove writer quiescence before copying rows,
/// and retain the image in the upload and draw submissions separately.
pub fn resolve_bink_plane(
    image: usize,
    backing: usize,
) -> Option<(Arc<NativeBacking>, BinkPlaneStaging)> {
    let (native, staging) = with_bank(image, |bank| {
        Some((
            bank.backings.get(&backing)?.clone(),
            *bank.bink_planes.get(&backing)?,
        ))
    })?;
    // r152: keyed by the title's staging address and size; the title owns
    // the allocation, the codec completion bounds every read of it.
    Some((native, staging))
}

// Output cells written by 0133D230 before the engine copies +0 and +8
// into the stock decoder layout. +0x18 is stock's texel count * element
// size (tight bytes), not the mapped padded span.
#[derive(Debug, Eq, PartialEq)]
struct DecoderMap {
    pitch: u32,
    slice: u32,
    logical_bytes: u32,
}

fn map_fields(desc: Desc, bytes: usize, promised_pitch: usize) -> Option<DecoderMap> {
    let pitch = row_pitch(desc, bytes)?;
    if pitch != promised_pitch {
        return None;
    }
    let height = u32::from(desc.h);
    let pitch = u32::try_from(pitch).ok()?;
    Some(DecoderMap {
        pitch,
        slice: pitch.checked_mul(height)?,
        logical_bytes: u32::from(desc.w).checked_mul(height)?,
    })
}

/// The five original mapper calls in 004F6CE0 share the same 0x40-byte
/// map record. For native Bink planes, publish the *real* CPU reservation;
/// the console-image address in the texture shell remains null. The title
/// publishes the resulting row descriptors and registers them with Bink.
/// Neither a successful map nor that registration denotes a decoded frame.
///
/// # Safety
/// Live original callsite inputs, with the `texfamily` thunk's spill frame.
pub unsafe fn map_decoder_plane(image: usize, frame: *mut u64, movie: usize, set: usize, plane: usize) -> u32 {
    use super::{F_RAX, F_RDI, REJECT, resolve_backing, wr};
    let mapped = unsafe { *frame.add(F_RDI) as usize };
    let backing = unsafe { rd::<usize>(mapped + 0x30) };
    if resolve_backing(image, backing).is_none() {
        return STOCK;
    }
    let result = (|| unsafe {
        let count = rd::<u32>(movie + 0x58) as usize;
        anyhow::ensure!((1..=3).contains(&count) && set < count && plane < 5 &&
            rd::<u8>(movie + 0x198) == 0 && rd::<u32>(mapped + 0x38) == 0 &&
            rd::<u8>(mapped + 0x3c) == 2, "unexpected stock row selector");
        let roots = rd::<usize>(movie + 0x160);
        let addresses = rd::<usize>(movie + 0x170);
        let slot = 5 * set + plane;
        anyhow::ensure!(roots != 0 && addresses != 0 &&
            slot < rd::<u16>(movie + 0x168) as usize && slot < rd::<u16>(movie + 0x178) as usize &&
            rd::<usize>(roots + 8 * slot) == backing && rd::<u32>(movie + 0x78 + 80 * set + 16 * plane) != 0,
            "missing or mismatched decoder plane row");
        let (native, staging) = resolve_bink_plane(image, backing).context("no live native Bink plane")?;
        anyhow::ensure!(rd::<usize>(addresses + 8 * slot) == staging.source.address,
            "engine CPU address does not match the plane's title staging address");
        let fields = map_fields(native.desc, staging.source.bytes, staging.row_pitch).context("unexpected decoder plane pitch")?;
        wr::<u32>(mapped + 8, fields.pitch);
        wr::<u32>(mapped + 12, fields.slice);
        wr::<u32>(mapped + 0x18, fields.logical_bytes);
        wr::<usize>(mapped, staging.source.address);
        *frame.add(F_RAX) = 1;
        Ok::<(), anyhow::Error>(())
    })();
    match result {
        Ok(()) => DONE,
        Err(err) => {
            sv_core::startup_guard_log::log_now(&format!(
                "SkylineVice Bink decoder plane map refused: movie={movie:#x} set={set} plane={plane} backing={backing:#x}: {err:#}"));
            REJECT
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LUMA: Desc = Desc {
        w: 3840,
        h: 2160,
        cnt: 1,
        kind: 1,
        fmt: 0x3d,
        tile: 0,
        samples: 0,
        mips: 1,
        f11: 0,
        f13: 0,
    };
    const CHROMA: Desc = Desc {
        w: 1920,
        h: 1080,
        ..LUMA
    };

    #[test]
    fn bink_plane_pitch_keeps_chroma_padding_out_of_the_image_extent() {
        assert_eq!(row_pitch(LUMA, 0x7e9000), Some(3840));
        assert_eq!(row_pitch(CHROMA, 0x21c000), Some(2048));
        assert_eq!(row_pitch(CHROMA, 1920 * 1080), None);
        assert_eq!(row_pitch(Desc { fmt: 0x2f, ..LUMA }, 0x7e9000), None);
        assert_eq!(row_pitch(Desc { mips: 2, ..LUMA }, 0x7e9000), None);
    }

    #[test]
    fn stock_decoder_gets_the_padded_row_pitch_not_the_visible_width() {
        assert_eq!(map_fields(LUMA, 0x7e9000, 3840), Some(DecoderMap {
            pitch: 3840, slice: 0x7e9000, logical_bytes: 3840 * 2160,
        }));
        assert_eq!(map_fields(CHROMA, 0x21c000, 2048), Some(DecoderMap {
            pitch: 2048, slice: 0x21c000, logical_bytes: 1920 * 1080,
        }));
        assert_eq!(map_fields(CHROMA, 0x21c000, 1920), None);
        assert_eq!(map_fields(CHROMA, 0x21bfff, 2048), None);
    }

    #[test]
    fn bink_backing_has_two_exact_producer_return_words() {
        for site in [*IMMEDIATE_RETURN, *DEFERRED_RETURN] {
            assert!(bink_plane_caller(site));
            assert!(!bink_plane_caller(site - 5));
            assert!(!bink_plane_caller(site + 1));
        }
    }
}
