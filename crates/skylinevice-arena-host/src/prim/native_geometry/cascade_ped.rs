//! 05C4DE3F -> 00147360. Capture the selected component before the console
//! allocation. Pixel 1-1418 uses word seven as a byte offset into A49.
use super::*;

fn texture(m: &dyn TitleMemory, raw: u64) -> Result<u32> {
    let mut object = (raw & i64::MAX as u64) as usize;
    if object != 0 && raw >> 63 != 0 {
        let table = m.global_ptr(0x0E76_F230)?;
        ensure!(table != 0, "missing ped texture table");
        let entry = table
            .checked_add(16 * usize::from(m.u16_at(object + 6)?))
            .context("texture entry overflow")?;
        object = if m.u8_at(entry + 12)?.min(m.u8_at(entry + 14)?) == 0 {
            0
        } else {
            m.u64_at(entry)? as usize
        };
    }
    if object == 0 {
        return m.u32_at(m.global(0x0E3D_1CC8));
    }
    let record = m.u64_at(object.checked_add(0x28).context("texture view overflow")?)? as usize;
    ensure!(record != 0, "missing ped texture view {object:#x}");
    let address = m.u64_at(
        record
            .checked_add(0x18)
            .context("texture address overflow")?,
    )?;
    let heap = m.u64_at(m.global(0x0E79_11F8))?;
    let offset = address
        .checked_sub(heap)
        .context("texture outside T32 heap")?;
    ensure!(
        heap != 0 && offset % 32 == 0 && offset / 32 < u64::from(m.u32_at(m.global(0x0E38_40F8))?),
        "invalid T32 address {address:#x}"
    );
    Ok((offset / 32) as u32)
}

pub(super) fn capture(m: &dyn TitleMemory, object: usize, item: u32) -> Result<[u8; 48]> {
    let source = m.u64_at(object + 0x158)? as usize;
    let components = m.u64_at(object + 0x5c0)? as usize;
    ensure!(source != 0 && components != 0, "missing ped components");
    let flags = m.u64_at(source + 0x10)? as usize;
    ensure!(flags != 0, "missing ped flags");
    let index = item as usize;
    let flag = m.u8_at(
        flags
            .checked_add(index * 16 + 10)
            .context("ped flag overflow")?,
    )?;
    let row = components
        .checked_add(index * 128)
        .context("ped component overflow")?;
    row.checked_add(0x78).context("ped row overflow")?;
    let bits = u32::from(m.u8_at(row + 0x61)?);
    let mut out = [0; 48];
    // 00147671 INSERTQ duplicates byte zero into byte one. The two
    // shifted lanes are ORed into the first two packed fields.
    let words = [
        m.u32_at(row + 0x58)?,
        (m.u32_at(row + 0x54)? & 0xfcff_ffff) | ((bits & 1) << 25),
        (m.u32_at(row + 0x62)? & 0x00ff_ffff) | (u32::from(flag & 8) << 21) | ((bits & 6) << 24),
        m.u32_at(row + 0x68)?,
        m.u32_at(row + 0x6c)?,
        m.u32_at(row + 0x70)?,
        (bits >> 3) & 3,
        m.u32_at(row + 0x74)?,
        m.u32_at(row + 0x5c)?,
        texture(m, m.u64_at(row + 0x30)?)?,
        texture(m, m.u64_at(row + 0x38)?)?,
        texture(m, m.u64_at(row + 0x40)?)?,
    ];
    for (dst, word) in out.chunks_exact_mut(4).zip(words) {
        dst.copy_from_slice(&word.to_le_bytes());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;
    #[test]
    fn cascade_ped_selects_component_and_packs_flags() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u64(0x1158, 0x2000)?;
        m.put_u64(0x15c0, 0x3000)?;
        m.put_u64(0x2010, 0x4000)?;
        m.write(0x401a, &[8])?;
        m.write(0x3080, &[0; 128])?;
        m.write(0x30e1, &[0x1f, 1, 2, 3])?;
        m.write(0x30f4, &1234u32.to_le_bytes())?;
        m.write(m.g(0x0E3D_1CC8), &7u32.to_le_bytes())?;
        let row = capture(&m, 0x1000, 1)?;
        assert_eq!(&row[4..12], &[0, 0, 0, 2, 1, 2, 3, 7]);
        assert_eq!(&row[28..32], &1234u32.to_le_bytes());
        assert_eq!(&row[44..48], &7u32.to_le_bytes());
        Ok(())
    }
}
