//! Settings and TXD input for the legacy lighting item producer at 019850A0.
use super::{legacy::DICTIONARY_TEXTURE_HASH, worklists::sse_min};
use crate::{
    native_geometry::title_mem::TitleMemory,
    native_mainview::{lighting_dictionary, view_extent},
};
use anyhow::{Context, Result, ensure};

/// 0198511F..019851F3 and 01985304..01985389. The last vector uses the
/// selected GBuffer3 mip, independently of the size of the lighting targets.
pub(super) fn constants(m: &dyn TitleMemory, settings: usize) -> Result<[u32; 12]> {
    ensure!(settings != 0, "missing legacy lighting settings");
    settings
        .checked_add(0x83)
        .context("legacy lighting settings overflow")?;
    let f = |offset: usize| m.f32_at(settings + offset);
    let scale = f(0x64)?;
    let threshold = f(0x74)?;
    let value = m.f32_at(m.global(0x0D79_6DB0))?;
    let a = value * f(0x68)?;
    let b = ((value - threshold) * f(0x70)?) / (1. - threshold);
    let [width, height] = view_extent(m, m.global_ptr(0x0D6F_ABD8)?)?;
    Ok([
        f(0x60)?,
        7f32.mul_add(scale, -1.),
        (1f32 / 7.) / scale,
        f(0x6C)?,
        if a < 0. { 1. } else { 1. - sse_min(1., a) },
        if b < 0. { 0. } else { sse_min(1., b) },
        f(0x7C)?,
        f(0x80)?,
        width,
        height,
        1. / width,
        1. / height,
    ]
    .map(f32::to_bits))
}

/// 019851E3..019852B3 returns a texture object. Its read view is at +28h.
pub(super) fn texture(m: &dyn TitleMemory) -> Result<usize> {
    const MASK: u32 = 0x003F_FFFF;
    let index = m.u32_at(m.global(0x0AAA_BD3C))? & MASK;
    let index = if index == MASK { u32::MAX } else { index };
    let texture = lighting_dictionary(m, index, DICTIONARY_TEXTURE_HASH)?;
    ensure!(
        texture != 0,
        "legacy light TXD {DICTIONARY_TEXTURE_HASH:08X} missing"
    );
    texture
        .checked_add(0x2F)
        .context("legacy light TXD address overflow")?;
    let view = m.u64_at(texture + 0x28)? as usize;
    ensure!(view != 0, "legacy light TXD {texture:#x} missing read view");
    Ok(view)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const SETTINGS: usize = 0x10000;

    fn setup() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u64(m.g(0x0D6F_ABD8), 0x20000)?;
        m.put_u64(0x20008, 0x30000)?;
        m.put_u8(0x20012, 0xE5)?;
        m.put_u32(0x30038, (3 << 16) | 1027)?;
        m.put_f32(m.g(0x0D79_6DB0), 0.5)?;
        for (off, value) in [
            (0x60, 9.),
            (0x64, 1f32 / 7.),
            (0x68, 0.5),
            (0x6C, -3.),
            (0x70, 1.5),
            (0x74, 0.25),
            (0x7C, -0.),
            (0x80, 5.),
        ] {
            m.put_f32(SETTINGS + off, value)?;
        }
        Ok(m)
    }

    #[test]
    fn settings_keep_fused_residual_and_selected_mip() -> Result<()> {
        let m = setup()?;
        assert_eq!(
            constants(&m, SETTINGS)?,
            [
                9.,
                7f32.mul_add(1. / 7., -1.),
                1.,
                -3.,
                0.75,
                0.5,
                -0.,
                5.,
                256.,
                1.,
                1. / 256.,
                1.
            ]
            .map(f32::to_bits)
        );
        Ok(())
    }

    #[test]
    fn ramps_keep_unordered_second_operands() -> Result<()> {
        let mut m = setup()?;
        for (x, expected) in [(-2., [1., 0.]), (4., [0., 1.])] {
            m.put_f32(m.g(0x0D79_6DB0), x)?;
            assert_eq!(&constants(&m, SETTINGS)?[4..6], &expected.map(f32::to_bits));
        }
        m.put_f32(m.g(0x0D79_6DB0), f32::NAN)?;
        assert!(
            constants(&m, SETTINGS)?[4..6]
                .iter()
                .all(|&b| f32::from_bits(b).is_nan())
        );
        Ok(())
    }

    #[test]
    fn dictionary_walk_uses_wrapping_index_parent_then_fallback() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u32(m.g(0x0AAA_BD3C), 0xC000_0002)?;
        m.put_u32(m.g(0x0E79_23F0), 0x8000_0020)?;
        m.put_u64(m.g(0x0E79_23E8), 0x10000)?;
        m.put_u64(0x10040, 0x20000)?;
        m.put_u64(0x20010, 0x30000)?;
        m.put_u64(m.g(0x0E79_9740), 0x40000)?;
        for dict in [0x30000usize, 0x40000] {
            m.put_u64(dict + 0x20, (dict + 0x100) as u64)?;
            m.put_u32(dict + 0x28, 3)?;
            m.put_u64(dict + 0x30, (dict + 0x200) as u64)?;
            m.put_u32(dict + 0x104, DICTIONARY_TEXTURE_HASH)?;
            m.put_u32(dict + 0x108, u32::MAX)?;
            m.put_u64(dict + 0x208, (dict + 0x300) as u64)?;
            m.put_u64(dict + 0x328, (dict + 0x400) as u64)?;
        }
        assert_eq!(texture(&m)?, 0x30400);
        m.put_u32(m.g(0x0AAA_BD3C), 0x003F_FFFF)?;
        m.put_u32(m.g(0x0E79_23F0), 0x20)?;
        m.put_u64(0x1_0000_FFE0, 0x20000)?;
        assert_eq!(texture(&m)?, 0x30400);
        m.put_u64(0x20010, 0)?;
        assert_eq!(texture(&m)?, 0x40400);
        m.put_u64(0x40328, 0)?;
        assert!(texture(&m).is_err());
        Ok(())
    }
}
