//! PS6175 reads the tail of F11 via USER2+0x1288. The engine builds this
//! part of the rsp+0x160 record at 036A619C..036A631F and 036A6620..036A6631.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result};

fn scaled_pair(m: &dyn TitleMemory) -> Result<[u32; 2]> {
    // 036A619C / 036A6276 -> 036BF4F9 skips the bank lookup entirely.
    if m.u64_at(m.global(0x0B3F_0020))? == 0 {
        return Ok([0; 2]);
    }
    let index = m.u32_at(m.global(0x0B3E_FE5C))? as usize;
    let cell = m
        .global(0x0B3F_0030)
        .checked_add(8 * index)
        .context("F11 bank address overflow")?;
    let record = m.u64_at(cell)? as usize;
    // 036A6297 -> 036BF517 also bypasses the three float loads.
    if m.u64_at(
        record
            .checked_add(8)
            .context("F11 record address overflow")?,
    )? == 0
    {
        return Ok([0; 2]);
    }
    let scale = m.f32_at(m.global(0x0D79_AD90))?;
    Ok([
        (scale * m.f32_at(m.global(0x0A91_37AC))?).to_bits(),
        (scale * m.f32_at(m.global(0x0A91_37B0))?).to_bits(),
    ])
}

pub(super) fn project(m: &dyn TitleMemory, out: &mut [u8; 0x218]) -> Result<()> {
    let [x, y] = scaled_pair(m)?;
    let words = [
        // PC 0FD4 reads two scaled values.
        (0x1d8, x),
        (0x1dc, y),
        // PCs 1224 and 0A3C consume the original bit patterns.
        (0x1e4, m.u32_at(m.global(0x0A91_37B8))?),
        (0x1e8, m.u32_at(m.global(0x0A91_37BC))?),
        (0x1ec, m.u32_at(m.global(0x0B9A_AA00))?),
        // PC 4688 reads unsigned texture dimensions.
        (0x210, m.u32_at(m.global(0x0B3E_FEA8))?),
        (0x214, m.u32_at(m.global(0x0B3E_FEAC))?),
    ];
    for (offset, word) in words {
        out[offset..offset + 4].copy_from_slice(&word.to_le_bytes());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    struct Strict(FakeMemory);

    impl TitleMemory for Strict {
        fn global(&self, va: u32) -> usize {
            self.0.g(va)
        }

        fn read(&self, address: usize, out: &mut [u8]) -> Result<()> {
            for (i, dst) in out.iter_mut().enumerate() {
                *dst = *self
                    .0
                    .bytes
                    .get(&(address + i))
                    .with_context(|| format!("unavailable read at {address:#x}"))?;
            }
            Ok(())
        }

        fn write(&mut self, address: usize, bytes: &[u8]) -> Result<()> {
            self.0.write(address, bytes)
        }
    }

    #[test]
    fn both_zero_branches_skip_unavailable_inputs_and_keep_other_fields() -> Result<()> {
        let mut m = Strict(FakeMemory::default());
        for va in [
            0x0A91_37B8,
            0x0A91_37BC,
            0x0B9A_AA00,
            0x0B3E_FEA8,
            0x0B3E_FEAC,
        ] {
            m.put_u32(m.global(va), 0x1234_5678)?;
        }
        let check = |m: &Strict| -> Result<()> {
            let mut out = [0xa5; 0x218];
            project(m, &mut out)?;
            assert_eq!(out[0x1d8..0x1e0], [0; 8]);
            assert_eq!(out[0x1e0..0x1e4], [0xa5; 4]);
            assert_eq!(out[0x1ec..0x1f0], 0x1234_5678u32.to_le_bytes());
            assert_eq!(out[0x214..], 0x1234_5678u32.to_le_bytes());
            Ok(())
        };
        m.put_u64(m.global(0x0B3F_0020), 0)?;
        check(&m)?;
        m.put_u64(m.global(0x0B3F_0020), 1 << 32)?;
        m.put_u32(m.global(0x0B3E_FE5C), 3)?;
        m.put_u64(m.global(0x0B3F_0048), 0x2_0000_0000)?;
        m.put_u64(0x2_0000_0008, 0)?;
        check(&m)?;
        m.put_u64(0x2_0000_0008, 1 << 32)?;
        assert!(project(&m, &mut [0xa5; 0x218]).is_err());
        Ok(())
    }

    #[test]
    fn projects_only_pixel_reads_and_preserves_raw_bits() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u64(m.g(0x0B3F_0020), 1)?;
        m.put_u32(m.g(0x0B3E_FE5C), 2)?;
        m.put_u64(m.g(0x0B3F_0040), 0x20_000)?;
        m.put_u64(0x20_008, 1)?;
        m.put_f32(m.g(0x0D79_AD90), 1.5)?;
        m.put_f32(m.g(0x0A91_37AC), -2.0)?;
        m.put_f32(m.g(0x0A91_37B0), 0.25)?;
        m.put_u32(m.g(0x0A91_37B8), 0x7f81_2345)?;
        m.put_u32(m.g(0x0A91_37BC), 0x8000_0000)?;
        m.put_u32(m.g(0x0B9A_AA00), 0xdead_beef)?;
        m.put_u32(m.g(0x0B3E_FEA8), 2560)?;
        m.put_u32(m.g(0x0B3E_FEAC), 1440)?;

        let mut actual = [0xa5; 0x218];
        project(&m, &mut actual)?;
        let mut expected = [0xa5; 0x218];
        expected[0x1d8..0x1e0].copy_from_slice(&[0, 0, 0x40, 0xc0, 0, 0, 0xc0, 0x3e]);
        expected[0x1e4..0x1f0].copy_from_slice(&[
            0x45, 0x23, 0x81, 0x7f, 0, 0, 0, 0x80, 0xef, 0xbe, 0xad, 0xde,
        ]);
        expected[0x210..].copy_from_slice(&[0, 0x0a, 0, 0, 0xa0, 5, 0, 0]);
        assert_eq!(actual, expected);
        Ok(())
    }
}
