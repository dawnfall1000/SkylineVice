//! Private F11 (BC56297B) projection for the two material tile compute passes.
//! Call only after tile_formats verifies the mounted shader hash. The other
//! bytes are padding, so this must never replace the shared constant record.
use super::tile_planes;
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Result, bail, ensure};

const COMMON: u32 = 0x0B9A_AE60;
const REDUCED: u32 = 0x0B9A_ABB8;
const FULL: u32 = 0x0BF6_DFC0;

pub(super) fn project(m: &dyn TitleMemory, record: usize) -> Result<[u8; 0xe0]> {
    ensure!(
        record == m.global(COMMON),
        "material F11 expected B9AAE60, got {record:#x}"
    );
    // 036A537B..53FF writes the mip extents relative to rsp+160.
    // CS2706 at 0048..0054 loads the second pair to clamp source coordinates.
    let reduced = tile_planes::dispatch_for(m, REDUCED).map(|(_, _, size)| size);
    let full = tile_planes::dispatch_for(m, FULL).map(|(_, _, size)| size);
    let (reduced, full) = match (reduced, full) {
        (Ok(a), Ok(b)) => (a, b),
        (a, b) => bail!("material F11 extents B9AABB8={a:?} BF6DFC0={b:?}"),
    };
    let mut payload = [0; 0xe0];
    for (dst, value) in payload[0x10..0x20]
        .chunks_exact_mut(4)
        .zip(reduced.into_iter().chain(full))
    {
        dst.copy_from_slice(&value.to_le_bytes());
    }
    // 036A663A clears rsp+23C. CS2705 at 193C..1948 reads this word only.
    payload[0xdc..0xe0].copy_from_slice(&0u32.to_le_bytes());
    Ok(payload)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        for (cell, view, mip, size) in [
            (REDUCED, 0x10000, 1, (24 << 16) | 40),
            (FULL, 0x20000, 2, (360 << 16) | 640),
        ] {
            let backing = view + 0x100;
            m.put_u64(m.global(cell), view as u64)?;
            m.put_u64(view + 8, backing as u64)?;
            m.put_u8(view + 0x12, mip << 1)?;
            m.put_u32(backing + 0x38, size)?;
        }
        Ok(m)
    }

    #[test]
    fn projects_only_mip_extents_and_mode() -> Result<()> {
        let m = fixture()?;
        let payload = project(&m, m.global(COMMON))?;
        let mut expected = [0; 0xe0];
        expected[0x10] = 20;
        expected[0x14] = 12;
        expected[0x18] = 160;
        expected[0x1c] = 90;
        assert_eq!(payload, expected);
        assert_eq!(&payload[0xdc..], &[0; 4]);
        Ok(())
    }

    #[test]
    fn rejects_stale_record_and_reports_both_missing_views() -> Result<()> {
        let mut m = fixture()?;
        assert!(project(&m, m.global(COMMON) + 8).is_err());
        m.put_u64(m.global(REDUCED), 0)?;
        m.put_u64(m.global(FULL), 0)?;
        let message = project(&m, m.global(COMMON)).unwrap_err().to_string();
        assert!(message.contains("B9AABB8=Err") && message.contains("BF6DFC0=Err"));
        Ok(())
    }
}
