//! 0637BE10 in the range-54 caster jobs. Return the selected pool entry
//! before the billboard renderer prepares its draw.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

const TABLE: u32 = 0x0E77_DFA0;
const POOL: u32 = 0x0E77_DFB8;

fn field(ptr: usize, offset: usize, bytes: usize) -> Result<usize> {
    let at = ptr
        .checked_add(offset)
        .context("billboard field overflow")?;
    at.checked_add(bytes - 1)
        .context("billboard field span overflow")?;
    Ok(at)
}

pub(super) fn select(
    m: &dyn TitleMemory,
    tls: usize,
    proxy: usize,
    kind: u32,
    input: u32,
) -> Result<Option<usize>> {
    // 0637BFAF..C0B1. Filter the pass before reading a proxy handle.
    if !matches!((kind, input), (0 | 1 | 3, 1) | (0 | 3, 32)) {
        return Ok(None);
    }
    ensure!(proxy != 0, "missing caster billboard proxy");
    let id = m.u32_at(field(proxy, 0x13c, 4)?)?;
    if id < 0x10000 {
        return Ok(None);
    }
    let table = m.global_ptr(TABLE)?;
    ensure!(table != 0, "missing caster billboard table for {id:#x}");
    let slot = (id & 0xffff) as usize;
    if m.u16_at(field(table, 2 * slot, 2)?)? != (id >> 16) as u16 {
        return Ok(None);
    }
    let word = 8 * (slot >> 6);
    let mask = 1u64 << (slot & 63);
    if m.u64_at(field(table, 0x440 + word, 8)?)? & mask == 0 {
        return Ok(None);
    }
    if m.u64_at(field(table, 0x480 + word, 8)?)? & mask != 0
        && m.u8_at(tls.checked_sub(0xf0).context("caster billboard TLS")?)? & 6 == 0
    {
        return Ok(None);
    }
    let pool = m.global_ptr(POOL)?;
    if pool == 0 {
        return Ok(None);
    }
    Ok(Some(field(pool, slot * 0x10a0, 0x10a0)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const PROXY: usize = 0x10000;
    const ROOT: usize = 0x20000;
    const TLS: usize = 0x30000;
    const ENTRY: usize = 0x40000 + 127 * 0x10a0;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u32(PROXY + 0x13c, 0x1234_007f)?;
        m.put_u64(m.g(TABLE), ROOT as u64)?;
        m.write(ROOT + 2 * 127, &0x1234u16.to_le_bytes())?;
        m.put_u64(ROOT + 0x448, 1 << 63)?;
        m.put_u64(m.g(POOL), 0x40000)?;
        Ok(m)
    }

    #[test]
    fn pass_selection_and_worker_visibility() -> Result<()> {
        let mut m = fixture()?;
        for (kind, input) in [(0, 1), (1, 1), (3, 1), (0, 32), (3, 32)] {
            assert_eq!(select(&m, 0, PROXY, kind, input)?, Some(ENTRY));
        }
        for (kind, input) in [(1, 32), (2, 1), (3, 64), (0, 0)] {
            assert_eq!(select(&m, 0, 0, kind, input)?, None);
        }
        m.put_u64(ROOT + 0x488, 1 << 63)?;
        for byte in [0, 1, 2, 4, 6, 8] {
            m.put_u8(TLS - 0xf0, byte)?;
            assert_eq!(
                select(&m, TLS, PROXY, 3, 1)?,
                (byte & 6 != 0).then_some(ENTRY)
            );
        }
        Ok(())
    }

    #[test]
    fn generation_and_presence_precede_pool_lookup() -> Result<()> {
        let mut m = fixture()?;
        m.put_u64(m.g(POOL), u64::MAX)?;
        m.put_u32(PROXY + 0x13c, 0x1235_007f)?;
        assert_eq!(select(&m, TLS, PROXY, 3, 1)?, None);
        m.put_u32(PROXY + 0x13c, 0x1234_007f)?;
        m.put_u64(ROOT + 0x448, 1)?;
        assert_eq!(select(&m, TLS, PROXY, 3, 1)?, None);
        m.put_u64(ROOT + 0x448, 1 << 63)?;
        assert!(select(&m, TLS, PROXY, 3, 1).is_err());
        m.put_u64(m.g(POOL), 0)?;
        assert_eq!(select(&m, TLS, PROXY, 3, 1)?, None);
        m.put_u64(m.g(TABLE), 0)?;
        assert!(select(&m, TLS, PROXY, 3, 1).is_err());
        m.put_u32(PROXY + 0x13c, 0xffff)?;
        assert_eq!(select(&m, TLS, PROXY, 3, 1)?, None);
        Ok(())
    }
}
