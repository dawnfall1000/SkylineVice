//! 04016B60 projects pending rows onto the persistent BDAF8C0 constants.
//! The caller owns publication and any subsequent title state changes.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

const LIST: u32 = 0x0BDA_F870;
const COUNT: u32 = 0x0BDA_F878;
const SPAN: u32 = 0x0BDA_F8C0;
const SKIP: u32 = 0x0BDB_00C2;

/// The flag indicates that the scatter path ran, even for an empty list.
pub(super) fn project(m: &dyn TitleMemory) -> Result<([u8; 2048], bool)> {
    let mut bytes = [0; 2048];
    let start = m.global(SPAN);
    start.checked_add(bytes.len() - 1).context("BDAF8C0 span overflow")?;
    m.read(start, &mut bytes)?;
    if m.u8_at(m.global(SKIP))? != 0 {
        return Ok((bytes, false));
    }

    let count = usize::from(m.u16_at(m.global(COUNT))?);
    if count != 0 {
        let list = m.global_ptr(LIST)?;
        ensure!(list != 0, "04016B60 null list for {count} rows");
        // 04016BBD..04016C04. The u16 count bounds the stride product.
        // Check the final byte read before indexing the list.
        list.checked_add((count - 1) * 64 + 52).context("04016B60 list overflow")?;
        for i in 0..count {
            let row = list + i * 64;
            let index = m.u32_at(row + 4)? as usize;
            ensure!(index < bytes.len() / 32, "04016B60 row {i} destination {index} outside BDAF8C0");
            let dst = &mut bytes[index * 32..][..24];
            m.read(row + 16, &mut dst[..8])?;
            m.read(row + 32, &mut dst[8..16])?;
            m.read(row + 48, &mut dst[16..20])?;
            dst[20..24].copy_from_slice(&u32::from(m.u8_at(row + 52)?).to_le_bytes());
        }
    }
    Ok((bytes, true))
}

// Both 036A096B and 036A0A62 update the same shell before rebinding it
// at 036A0990 or 036A0A82. The skip byte suppresses the scatter, never
// the rebind. A recording takes a new immutable range even on a clean frame.
pub(super) fn publish(
    m: &mut dyn TitleMemory,
    tables: &mut sv_prim::bind_tables::BindTables,
    ring: &mut sv_prim::bind_tables::FrameRing,
    semantic: impl FnOnce(u8, u32) -> u16,
) -> Result<(u16, bool)> {
    use sv_prim::bind_tables::{Route, publish_transient};
    let id = m.u16_at(m.global(0x0BDB_00C0))?;
    // Clear the old publication and pending length first. Failed updates
    // must not expose a previous generation to dependent draws.
    if id != 0 {
        publish_transient(tables, Route::GraphicsOnly, ring, id, &[])?;
    }
    let (bytes, dirty) = project(m)?;
    if id != 0 {
        let expected = semantic(3, 0xE193_1323);
        ensure!(expected != 0 && id >> 2 == expected >> 2, "E1931323 semantic mismatch {id:#x} vs {expected:#x}");
        // The title issues the full copy at 04016CD6. Keep the 128 vec4s
        // together, without exposing a mutable shell across frames.
        publish_transient(tables, Route::GraphicsOnly, ring, id, &bytes)?
            .context("missing E1931323 constant publication")?;
    }
    if dirty {
        m.write(m.global(SPAN), &bytes)?;
        m.write(m.global(SKIP), &[1])?;
    }
    Ok((id, dirty))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const ROWS: usize = 0x20000;

    fn fixture(count: u16) -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.write(m.g(SPAN), &[0xa5; 2048])?;
        m.write(m.g(COUNT), &count.to_le_bytes())?;
        m.put_u64(m.g(LIST), ROWS as u64)?;
        Ok(m)
    }

    #[test]
    fn skip_ignores_invalid_list_and_zero_count_still_publishes() -> Result<()> {
        let mut m = fixture(1)?;
        m.put_u64(m.g(LIST), 0)?;
        m.put_u8(m.g(SKIP), 0x80)?;
        assert_eq!(project(&m)?, ([0xa5; 2048], false));
        m.put_u8(m.g(SKIP), 0)?;
        assert!(project(&m).is_err());
        m.write(m.g(COUNT), &0u16.to_le_bytes())?;
        assert_eq!(project(&m)?, ([0xa5; 2048], true));
        Ok(())
    }

    #[test]
    fn last_update_wins_preserving_holes_and_zero_extending_the_byte() -> Result<()> {
        let mut m = fixture(3)?;
        for (i, dst, tag) in [(0, 63, 1u8), (1, 0, 2), (2, 63, 3)] {
            let row = ROWS + i * 64;
            m.put_u32(row + 4, dst)?;
            m.write(row + 16, &[tag; 8])?;
            m.write(row + 32, &[tag + 10; 8])?;
            m.write(row + 48, &[tag + 20; 4])?;
            m.put_u32(row + 52, 0xffff_ff80 | u32::from(tag))?;
        }
        let mut expected = [0xa5; 2048];
        for (base, tag) in [(0, 2u8), (2016, 3)] {
            expected[base..base + 8].fill(tag);
            expected[base + 8..base + 16].fill(tag + 10);
            expected[base + 16..base + 20].fill(tag + 20);
            expected[base + 20..base + 24].copy_from_slice(&[0x80 | tag, 0, 0, 0]);
        }
        assert_eq!(project(&m)?, (expected, true));
        let mut original = [0; 2048];
        m.read(m.g(SPAN), &mut original)?;
        assert_eq!(original, [0xa5; 2048]);
        Ok(())
    }

    #[test]
    fn rejects_out_of_bounds_destination_and_wrapping_source_list() -> Result<()> {
        let mut m = fixture(2)?;
        for index in [64, u32::MAX] {
            m.put_u32(ROWS + 64 + 4, index)?;
            assert!(project(&m).is_err());
        }
        m.put_u64(m.g(LIST), u64::MAX - 64)?;
        assert!(project(&m).unwrap_err().to_string().contains("list overflow"));
        Ok(())
    }
}
