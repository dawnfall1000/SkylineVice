//! 001AD975..001ADA52 binds one slice of a lane's 32-bit caster indices.
use super::TitleMemory;
use anyhow::{Context, Result, ensure};

const SEMANTIC: u32 = 0x0BF6_EC40;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Indices {
    pub(super) base: usize,
    pub(super) count: u32,
    pub(super) slot: u16,
}

fn field<const N: usize>(m: &dyn TitleMemory, base: usize, offset: usize) -> Result<[u8; N]> {
    ensure!(base != 0, "missing caster index base for +{offset:#x}");
    let address = base
        .checked_add(offset)
        .context("caster index field address")?;
    address.checked_add(N).context("caster index field span")?;
    let mut bytes = [0; N];
    m.read_gpu_input(address, &mut bytes)?;
    Ok(bytes)
}

pub(super) fn select(
    m: &dyn TitleMemory,
    source: usize,
    lane: u32,
    slice: i32,
) -> Result<Option<Indices>> {
    let id = m.u16_at(m.global(SEMANTIC))?;
    if id == 0 || lane >= 4 {
        return Ok(None);
    }
    let flags = u32::from_le_bytes(field(m, source, 0xa0)?);
    let lanes = (flags >> 15) & 15;
    if flags & (1 << 22) == 0 || lanes & (1 << lane) == 0 {
        return Ok(None);
    }
    let record = usize::from_le_bytes(field(m, source, 0)?);
    if field::<1>(m, record, 0x88)?[0] & 2 == 0 {
        return Ok(None);
    }
    // 001AD9CB..E5 retains gaps between active lanes.
    let relative = (lane - lanes.trailing_zeros()) as usize;
    let start = usize::from_le_bytes(field(m, source, 0x28 + 8 * relative)?);
    if start == 0 {
        // The earlier 001A9500..9537 lane selection excludes null streams.
        return Ok(None);
    }
    let count = u32::from_le_bytes(field(m, record, 8)?);
    let bytes = (count as usize)
        .checked_mul(4)
        .context("caster index byte count")?;
    let offset = usize::try_from(slice)
        .context("caster slice precedes index stream")?
        .checked_mul(bytes)
        .context("caster slice offset overflow")?;
    let base = start
        .checked_add(offset)
        .context("caster index slice base overflow")?;
    base.checked_add(bytes)
        .context("caster index slice extent overflow")?;
    Ok(Some(Indices {
        base,
        count,
        slot: id >> 2,
    }))
}

// 06348E40 -> 0634B1AE..0634B232. These two bindings belong to the
// outer object, independently of the selected array and slice.
pub(super) fn visibility(m: &dyn TitleMemory, obj: usize, slot: u16) -> Result<Option<Indices>> {
    if m.u16_at(obj.checked_add(0x334).context("caster object")?)? & (1 << 10) == 0 {
        return Ok(None);
    }
    for (cell, offset) in [(0xe3d03ea, 0x308), (0xe3d03ec, 0x310)] {
        let id = m.u16_at(m.global(cell))?;
        if id != 0 && id >> 2 == slot {
            let count = m.u32_at(obj + 0x228)?;
            let base = m.u64_at(obj + offset)? as usize;
            ensure!(
                base != 0 && count != 0,
                "missing caster visibility stream A{slot}"
            );
            return Ok(Some(Indices { base, count, slot }));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;
    const SOURCE: usize = 0x20000;
    const RECORD: usize = 0x30000;
    const LANES: u32 = 0b1010 << 15;

    fn setup() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.write(m.g(SEMANTIC), &0x105u16.to_le_bytes())?;
        m.put_u64(SOURCE, RECORD as u64)?;
        m.put_u32(SOURCE + 0xa0, LANES | (1 << 22))?;
        m.put_u8(RECORD + 0x88, 2)?;
        m.put_u32(RECORD + 8, 3)?;
        m.put_u64(SOURCE + 0x28, 0x40000)?;
        m.put_u64(SOURCE + 0x38, 0x50000)?;
        Ok(m)
    }

    #[test]
    fn visibility_uses_live_ids_only_when_enabled() -> Result<()> {
        let mut m = setup()?;
        m.write(m.g(0xe3d03ea), &0x14cfu16.to_le_bytes())?;
        m.write(m.g(0xe3d03ec), &0x14d0u16.to_le_bytes())?;
        m.put_u32(SOURCE + 0x334, 0)?;
        assert_eq!(visibility(&m, SOURCE, 1331)?, None);
        m.put_u32(SOURCE + 0x334, 1 << 10)?;
        m.put_u32(SOURCE + 0x228, 5)?;
        m.put_u64(SOURCE + 0x308, 0x45000)?;
        m.put_u64(SOURCE + 0x310, 0x55000)?;
        assert_eq!(
            visibility(&m, SOURCE, 1331)?,
            Some(Indices {
                base: 0x45000,
                count: 5,
                slot: 1331
            })
        );
        assert_eq!(visibility(&m, SOURCE, 1332)?.unwrap().base, 0x55000);
        assert_eq!(visibility(&m, SOURCE, 1333)?, None);
        Ok(())
    }

    #[test]
    fn sparse_lanes_use_relative_addresses_and_full_slice_stride() -> Result<()> {
        let m = setup()?;
        assert_eq!(
            select(&m, SOURCE, 1, 0)?,
            Some(Indices {
                base: 0x40000,
                count: 3,
                slot: 0x41
            })
        );
        assert_eq!(
            select(&m, SOURCE, 3, 2)?,
            Some(Indices {
                base: 0x50018,
                count: 3,
                slot: 0x41
            })
        );
        for lane in [0, 2, 4, u32::MAX] {
            assert!(select(&m, SOURCE, lane, 0)?.is_none());
        }
        Ok(())
    }

    #[test]
    fn disabled_inputs_do_not_select_an_index_stream() -> Result<()> {
        let mut m = setup()?;
        m.put_u8(RECORD + 0x88, 0)?;
        assert!(select(&m, SOURCE, 1, 0)?.is_none());
        m.put_u8(RECORD + 0x88, 2)?;
        m.put_u32(SOURCE + 0xa0, LANES)?;
        assert!(select(&m, SOURCE, 1, 0)?.is_none());
        m.write(m.g(SEMANTIC), &[0, 0])?;
        assert!(select(&m, 0, 1, 0)?.is_none());
        Ok(())
    }

    #[test]
    fn slice_cannot_run_before_or_overflow_the_stream() -> Result<()> {
        let mut m = setup()?;
        assert!(select(&m, SOURCE, 1, -1).is_err());
        m.put_u64(SOURCE + 0x28, u64::MAX - 20)?;
        assert!(select(&m, SOURCE, 1, 1).is_err());
        assert!(select(&m, SOURCE, 1, 2).is_err());
        m.put_u32(RECORD + 8, u32::MAX)?;
        assert!(select(&m, SOURCE, 3, i32::MAX).is_err());
        Ok(())
    }
}
