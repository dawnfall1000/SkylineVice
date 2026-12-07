//! Retail Bink CPU plane placement and its Vulkan texture-backing producer.
//!
//! The decoder receives the stock allocation address separately from the
//! texture shell. The GPU image never aliases that CPU allocation. Its
//! uploaded version must be supplied by a decoded-frame owner, not from
//! uninitialized memory here.

use super::{BackingArgs, DONE, Desc, NativeBacking, STOCK, build_fresh_backing, rd, with_bank};
use ash::vk;
use std::sync::Arc;
use sv_stream_bridge::startup_stream_scratch::startup_allocation_store::{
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
    // The title still owns the scratch generation through its streaming handle.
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
    (physical_staging(staging.source.address, staging.source.bytes) == Some(staging.source))
        .then_some((native, staging))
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
    fn bink_backing_has_two_exact_producer_return_words() {
        for site in [*IMMEDIATE_RETURN, *DEFERRED_RETURN] {
            assert!(bink_plane_caller(site));
            assert!(!bink_plane_caller(site - 5));
            assert!(!bink_plane_caller(site + 1));
        }
    }
}
