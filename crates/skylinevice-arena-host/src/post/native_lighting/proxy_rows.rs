//! PS344 inputs from 062FA06D..062FA32A. The two publications share a bank.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

fn bank_address(base: usize, bank: usize, stride: usize) -> Result<usize> {
    let address = bank
        .checked_mul(stride)
        .and_then(|offset| base.checked_add(offset))
        .context("proxy bank offset overflow")?;
    address
        .checked_add(stride)
        .context("proxy bank span overflow")?;
    Ok(address)
}

pub(super) fn capture(m: &dyn TitleMemory, bank: usize) -> Result<Option<(Vec<u8>, [u8; 128])>> {
    let table = bank_address(m.global(0x0B3E_FB60), bank, 16)?;
    // The title tests the shifted 32-bit byte count. Zero leaves both
    // previously published bindings alone.
    let bytes = (m.u32_at(table + 4)? << 4) as usize;
    if bytes == 0 {
        return Ok(None);
    }
    let source = m.u64_at(table + 8)? as usize;
    ensure!(source != 0, "missing PS344 proxy vectors");
    source
        .checked_add(bytes)
        .context("proxy vector span overflow")?;
    let mut vectors = Vec::new();
    vectors.try_reserve_exact(bytes)?;
    vectors.resize(bytes, 0);
    m.read_gpu_input(source, &mut vectors)?;

    let camera = bank_address(m.global(0x0DCC_8350), bank, 0x730)?;
    let a = m.f32_at(camera + 0x6d0)?;
    let b = m.f32_at(camera + 0x6d4)?;
    let first = if m.u8_at(camera + 0x714)? == 1 {
        let ratio = b / (b - a);
        [
            m.f32_at(camera + 0x6f0)?,
            m.f32_at(camera + 0x6f4)?,
            -a * ratio,
            -ratio,
        ]
    } else {
        // 062FB6BD shuffles E9 and EC. The low lanes are (y,z) - (x,w).
        let scale = m.f32_at(m.global(0x09C7_B784))?;
        [
            (m.f32_at(camera + 0x554)? - m.f32_at(camera + 0x550)?) * scale,
            (m.f32_at(camera + 0x558)? - m.f32_at(camera + 0x55c)?) * scale,
            a,
            b - a,
        ]
    };
    let mut constants = [0; 128];
    for (dst, value) in constants[..16].chunks_exact_mut(4).zip(first) {
        dst.copy_from_slice(&value.to_le_bytes());
    }
    m.read(
        bank_address(m.global(0x0B3E_FBA0), bank, 96)?,
        &mut constants[32..],
    )?;
    Ok(Some((vectors, constants)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn empty_bank_does_not_read_camera_or_republish() -> Result<()> {
        let mut m = FakeMemory::default();
        for count in [0, 0x1000_0000] {
            m.put_u32(m.g(0x0B3E_FB60) + 4, count)?;
            assert!(capture(&m, 0)?.is_none());
        }
        Ok(())
    }

    #[test]
    fn proxy_rows_follow_bank_and_both_camera_modes() -> Result<()> {
        let mut m = FakeMemory::default();
        let table = m.g(0x0B3E_FB60) + 16;
        m.put_u32(table + 4, 2)?;
        m.put_u64(table + 8, 0x4000)?;
        let records = std::array::from_fn::<_, 32, _>(|i| i as u8);
        m.write(0x4000, &records)?;
        m.write(m.g(0x0B3E_FBA0) + 96, &[0x5a; 96])?;
        let camera = m.g(0x0DCC_8350) + 0x730;
        m.put_f32(camera + 0x6d0, 2.)?;
        m.put_f32(camera + 0x6d4, 10.)?;
        m.put_f32(camera + 0x6f0, 3.)?;
        m.put_f32(camera + 0x6f4, 5.)?;
        for (i, v) in [1., 7., 8., 12.].into_iter().enumerate() {
            m.put_f32(camera + 0x550 + 4 * i, v)?;
        }
        m.put_f32(m.g(0x09C7_B784), 0.5)?;
        for (mode, expected) in [(1, [3f32, 5., -2.5, -1.25]), (2, [3., -2., 2., 8.])] {
            m.put_u8(camera + 0x714, mode)?;
            let (vectors, constants) = capture(&m, 1)?.unwrap();
            assert_eq!(vectors, records);
            for (bytes, value) in constants[..16].chunks_exact(4).zip(expected) {
                assert_eq!(bytes, value.to_le_bytes());
            }
            assert_eq!(&constants[16..32], &[0; 16]);
            assert_eq!(&constants[32..], &[0x5a; 96]);
        }
        Ok(())
    }
}
