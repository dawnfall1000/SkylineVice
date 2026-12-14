//! 063497BD..06349813 and 06349BA2..06349C59 prepare 0x44 bytes for BF2B146.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

const HEAP: u32 = 0x0e79_11f8;
const COUNT: u32 = 0x0e38_40f8;

pub(super) fn capture(
    m: &dyn TitleMemory,
    record: usize,
    textures: [usize; 3],
) -> Result<[u8; 68]> {
    ensure!(
        record != 0 && record.checked_add(0x78).is_some(),
        "invalid billboard record"
    );
    let heap = m.u64_at(m.global(HEAP))?;
    let count = u64::from(m.u32_at(m.global(COUNT))?);
    ensure!(heap != 0 && count != 0, "missing billboard T32 heap");
    let mut words = [0u32; 17];
    for (i, object) in textures.into_iter().enumerate() {
        ensure!(
            object != 0 && object.checked_add(0x3c).is_some(),
            "invalid billboard texture {i}"
        );
        let view = m.u64_at(object + 0x28)? as usize;
        ensure!(
            view != 0 && view.checked_add(0x20).is_some(),
            "invalid billboard view {i}"
        );
        let address = m.u64_at(view + 0x18)?;
        let offset = address
            .checked_sub(heap)
            .with_context(|| format!("billboard texture {i} below T32 heap"))?;
        ensure!(
            offset % 32 == 0 && offset / 32 < count,
            "invalid billboard T32 address {address:#x} at {i}"
        );
        words[14 + i] = (offset / 32) as u32;
    }

    // VMOVDDUP at +6c, then VBLENDPS and VINSERTPS replace lanes zero and three.
    for (word, offset) in words
        .iter_mut()
        .zip([0x40, 0x44, 0x48, 0x50, 0x70, 0x6c, 0x74, 0x68, 0x5c, 0x60])
    {
        *word = m.u32_at(record + offset)?;
    }
    let width = m.u16_at(textures[0] + 0x38)?;
    let height = m.u16_at(textures[0] + 0x3a)?;
    ensure!(width.max(height) != 0, "empty billboard texture extent");
    let scale = 1.0 / f32::from(width.max(height));
    words[10] = (f32::from(width) * scale).to_bits();
    words[11] = (f32::from(height) * scale).to_bits();
    words[12] = u32::from(m.u16_at(record + 0x28)?);
    words[13] = u32::from(m.u8_at(record + 0x25)?);
    let mut row = [0; 68];
    for (field, word) in row.chunks_exact_mut(4).zip(words) {
        field.copy_from_slice(&word.to_le_bytes());
    }
    Ok(row)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const RECORD: usize = 0x10000;
    const TEXTURES: [usize; 3] = [0x20000, 0x30000, 0x40000];
    const BASE: u64 = 0x100000;

    fn setup() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u64(m.g(HEAP), BASE)?;
        m.put_u32(m.g(COUNT), 8)?;
        for (object, index) in TEXTURES.into_iter().zip([7, 0, 3]) {
            m.put_u64(object + 0x28, (object + 0x100) as u64)?;
            m.put_u64(object + 0x118, BASE + 32 * index)?;
        }
        m.put_u32(TEXTURES[0] + 0x38, (7 << 16) | 3)?;
        Ok(m)
    }

    #[test]
    fn preserves_payload_order_and_reciprocal_rounding() -> Result<()> {
        let mut m = setup()?;
        for offset in (0x40..0x78).step_by(4) {
            m.put_u32(RECORD + offset, offset as u32)?;
        }
        m.put_u32(RECORD + 0x24, 0xffff_ab00)?;
        m.put_u32(RECORD + 0x28, 0xffff_cdef)?;
        let row = capture(&m, RECORD, TEXTURES)?;
        let words: Vec<_> = row
            .chunks_exact(4)
            .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
            .collect();
        assert_eq!(
            words,
            [
                0x40,
                0x44,
                0x48,
                0x50,
                0x70,
                0x6c,
                0x74,
                0x68,
                0x5c,
                0x60,
                (3.0f32 * (1.0 / 7.0)).to_bits(),
                1f32.to_bits(),
                0xcdef,
                0xab,
                7,
                0,
                3
            ]
        );
        Ok(())
    }

    #[test]
    fn rejects_missing_or_out_of_heap_views() -> Result<()> {
        let mut m = setup()?;
        assert!(capture(&m, RECORD, [TEXTURES[0], 0, TEXTURES[2]]).is_err());
        for address in [BASE - 32, BASE + 1, BASE + 8 * 32] {
            m.put_u64(TEXTURES[2] + 0x118, address)?;
            assert!(capture(&m, RECORD, TEXTURES).is_err());
        }
        m.put_u64(TEXTURES[2] + 0x118, BASE)?;
        m.put_u64(TEXTURES[2] + 0x28, 0)?;
        assert!(capture(&m, RECORD, TEXTURES).is_err());
        Ok(())
    }
}
