//! Private USER2+1288 projection for the verified VS6348/PS6175 pair.
//! No other pass may treat this as the complete engine constant record.
use super::{tile_pixel_curve, tile_pixel_tail, tile_planes};
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result};

/// Keep an unavailable PS6175 projection separate from the CS2705/6 result.
/// A new reset creates a distinct snapshot even for an unchanged grid.
pub(super) type Snapshot = std::sync::Arc<Result<[u8; 0x218]>>;

pub(super) fn capture(m: &dyn TitleMemory, grid: super::tile_mask_receipt::Grid) -> Snapshot {
    std::sync::Arc::new((|| {
        let binding = super::range81_targets::scene_color_binding(m.global_ptr(0x0bf1_a3a0)?)
            .context("F11 scene colour unavailable")?;
        let crate::startup_reader_chokes::NativeBinding::Image { extent, .. } = binding else {
            anyhow::bail!("F11 scene colour is a buffer");
        };
        let vertex = super::tile_common::project_vertex(
            m,
            m.global(0x0b9a_ae60),
            [extent.width, extent.height],
        )?;
        grid.check_vertex(&vertex)?;
        project(m, crate::native_geometry::title_mem::guest_tls(), &vertex)
    })())
}

fn cascade(m: &dyn TitleMemory, tls: Option<usize>) -> Result<u32> {
    // 036A5427..54AF. JBE also skips the TLS load for unordered values.
    if !(m.f32_at(m.global(0x0d6f_f544))? > 0.001) || m.u8_at(m.global(0x0d6f_f57c))? & 64 == 0 {
        return Ok(0);
    }
    let flags = m.u8_at(
        tls.and_then(|t| t.checked_sub(0xf0))
            .context("F11 missing guest TLS")?,
    )?;
    let bank = (m.u32_at(m.global(0x0bed_0a50))? ^ u32::from(flags & 6 != 0)) as i32;
    let at = m
        .global(0x0be8_5980)
        .checked_add_signed(bank as isize * 0x3360 + 0x61b0)
        .context("F11 cascade address")?;
    Ok(u32::from(m.u16_at(at)? & 1))
}

fn extra(m: &dyn TitleMemory, mode: u32) -> Result<u32> {
    // 036A5633..568E plus 036A60AF and 036C049A.
    if m.u8_at(m.global(0x0be7_780c))? != 1
        || (mode | u32::from(m.u8_at(m.global(0x0c16_7119))?)) & 1 == 0
    {
        return Ok(0);
    }
    let p = m.global_ptr(0x0be7_79f8)?;
    if p == 0 {
        return Ok(0);
    }
    let at = |offset| p.checked_add(offset).context("F11 auxiliary row overflow");
    if m.u64_at(m.u64_at(at(8)?)? as usize)? == 0 {
        return Ok(0);
    }
    if m.u32_at(at(0xac)?)? | m.u32_at(at(0x9c)?)? == 0 {
        let q = m.u64_at(at(0xd8)?)? as usize;
        if q == 0
            || m.u32_at(
                q.checked_add(0x114)
                    .context("F11 auxiliary child overflow")?,
            )? == 0
        {
            return Ok(0);
        }
    }
    Ok(u32::from(m.u8_at(m.global(0x0be7_7800))?) << 4)
}

fn flags(m: &dyn TitleMemory, shift: u32) -> Result<u32> {
    // 036A55FE..562F uses addition before the ORs at 036A60DC..6169.
    let mode = u32::from(m.u8_at(m.global(0x0c16_711a))?);
    let base = shift + 2 * u32::from(m.u32_at(m.global(0x0b9a_aea4))? == 0) + 4 * mode;
    Ok(base | extra(m, mode)? | (u32::from(m.u8_at(m.global(0x0bf0_31b8))?) << 5) | 8)
}

pub(super) fn project(
    m: &dyn TitleMemory,
    tls: Option<usize>,
    vertex: &[u8; 64],
) -> Result<[u8; 0x218]> {
    let mut out = [0; 0x218];
    out[..64].copy_from_slice(vertex);
    let shift = u32::from(m.u8_at(m.global(0x0a91_3754))?);
    let (_, _, [width, _]) = tile_planes::dispatch_for(m, 0x0b9a_ac10)?;
    // 036A549D..555E. PS6175 retains s92 across two later +50 reads.
    for (offset, word) in [
        (0x30, cascade(m, tls)?),
        (0x40, 1.0f32.to_bits()),
        (0x44, m.u32_at(m.global(0x0a91_3760))?),
        (0x48, m.u32_at(m.global(0x0a91_3758))?),
        (0x4c, m.u32_at(m.global(0x0a91_375c))?),
        (0x50, width.wrapping_shr(shift ^ 3)),
        (0x88, flags(m, shift)?),
    ] {
        out[offset..offset + 4].copy_from_slice(&word.to_le_bytes());
    }
    tile_pixel_curve::project(m, &mut out)?;
    tile_pixel_tail::project(m, &mut out)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;
    #[test]
    fn combined_projection_preserves_vertex_fields_and_shifted_mip() -> Result<()> {
        let mut m = FakeMemory::default();
        for g in [
            0x0d6f_f544,
            0x0b9a_aea4,
            0x0b9a_4a90,
            0x0a91_3724,
            0x0b9a_4aa8,
            0x0b9a_4aa4,
            0x0a91_37b8,
            0x0a91_37bc,
            0x0b9a_aa00,
            0x0b3e_fea8,
            0x0b3e_feac,
        ] {
            m.put_u32(m.g(g), 0)?;
        }
        m.put_u64(m.g(0x0b3f_0020), 0)?;
        for (g, v) in [(0x0a91_3760, 10), (0x0a91_3758, 20), (0x0a91_375c, 30)] {
            m.put_u32(m.g(g), v)?;
        }
        for (g, v) in [
            (0x0a91_3754, 2),
            (0x0c16_711a, 1),
            (0x0be7_780c, 0),
            (0x0bf0_31b8, 1),
            (0x0b9a_4b27, 0),
        ] {
            m.put_u8(m.g(g), v)?;
        }
        m.put_u64(m.g(0x0b9a_ac10), 0x10000)?;
        m.put_u64(0x10008, 0x20000)?;
        m.put_u8(0x10012, 2)?;
        m.put_u32(0x20038, 0x0010_0100)?;
        let data = project(&m, None, &[0x5a; 64])?;
        let word = |i: usize| u32::from_le_bytes(data[i..i + 4].try_into().unwrap());
        assert_eq!(word(0x30), 0);
        assert_eq!(word(0x3c), 0x5a5a5a5a);
        assert_eq!(
            [word(0x44), word(0x48), word(0x4c), word(0x50)],
            [10, 20, 30, 64]
        );
        assert_eq!(word(0x88), 40);
        Ok(())
    }
    #[test]
    fn tls_only_selects_a_bank_after_both_gates() -> Result<()> {
        let mut m = FakeMemory::default();
        for x in [0.001, f32::NAN] {
            m.put_f32(m.g(0x0d6f_f544), x)?;
            assert_eq!(cascade(&m, None)?, 0);
        }
        m.put_f32(m.g(0x0d6f_f544), 1.)?;
        m.put_u8(m.g(0x0d6f_f57c), 64)?;
        assert!(cascade(&m, None).is_err());
        m.put_u32(m.g(0x0bed_0a50), 1)?;
        for (bits, slot) in [(0, 1), (2, 0), (4, 0), (32, 1)] {
            m.put_u8(0x10000 - 0xf0, bits)?;
            m.put_u32(
                m.g(0x0be8_5980) + 0x61b0 + slot * 0x3360,
                0x80 + slot as u32,
            )?;
            assert_eq!(cascade(&m, Some(0x10000))?, slot as u32);
        }
        Ok(())
    }
    #[test]
    fn auxiliary_child_controls_flag_only_when_direct_counts_are_zero() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u8(m.g(0x0be7_780c), 1)?;
        m.put_u8(m.g(0x0c16_7119), 1)?;
        m.put_u8(m.g(0x0be7_7800), 1)?;
        m.put_u64(m.g(0x0be7_79f8), 0x10000)?;
        m.put_u64(0x10008, 0x20000)?;
        m.put_u64(0x20000, 1)?;
        m.put_u32(0x100ac, 0)?;
        m.put_u32(0x1009c, 1)?;
        assert_eq!(extra(&m, 0)?, 16);
        m.put_u32(0x1009c, 0)?;
        m.put_u64(0x100d8, 0x30000)?;
        for n in [0, 1] {
            m.put_u32(0x30114, n)?;
            assert_eq!(extra(&m, 0)?, 16 * n);
        }
        Ok(())
    }
}
