//! Job 1, kind 1 arm of 063487D0. The pass lookup at 06349232
//! requires kind 3. Here the array selection goes through 001A8C70.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Result, ensure};

#[derive(Debug)]
pub(super) struct Array {
    pub proxy: usize,
    pub source: usize,
    pub record: usize,
    pub drawable: usize,
    pub selector: u32,
    pub flags: u32,
    pub slice: u32,
}

pub(super) fn select(
    m: &dyn TitleMemory,
    tls: usize,
    obj: usize,
    p: &[u8; 48],
) -> Result<Option<Array>> {
    if m.u8_at(obj + 0x335)? & 2 != 0
        || m.u32_at(obj + 0x228)? == 0
        || m.u8_at(obj + 0x2d0)? & 8 != 0
    {
        return Ok(None);
    }
    ensure!(
        p[0x29] == 1,
        "06348ECB unexpected cascade array mask {}",
        p[0x29]
    );
    let selector = if m.u8_at(tls - 0xd47)? != 0 || m.u32_at(tls - 0xd74)? == 5 {
        2
    } else {
        0
    };
    let lane = m.u8_at(tls - 0x144)?;
    let owner = m.u32_at(m.global(0xe6b4650) + 4 * usize::from(lane))?;
    let count = m.u32_at(obj + 0x2b0)?;
    for i in 0..count {
        let source = m.u64_at(obj + 0x160 + 8 * i as usize)? as usize;
        if source == 0 {
            continue;
        }
        let flags = m.u32_at(source + 0xa0)?;
        if flags >> 25 != owner || (flags >> 23) & 3 != selector {
            continue;
        }
        // 001A8D3B tests only the first matching row.
        let record = m.u64_at(source)? as usize;
        ensure!(record != 0, "null 001A8D3B record at {source:#x}");
        if m.u8_at(record + 0x88)? & 2 == 0 {
            return Ok(None);
        }
        let drawable = m.u64_at(obj + 8)? as usize;
        if drawable == 0 {
            return Ok(None);
        }
        return Ok(Some(Array {
            proxy: obj,
            source,
            record,
            drawable,
            selector,
            flags,
            slice: u32::from_le_bytes(p[4..8].try_into()?),
        }));
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;
    #[test]
    fn first_matching_record_controls_the_list() -> Result<()> {
        let mut m = FakeMemory::default();
        let obj = 0x20000;
        let tls = 0x10000;
        let mut p = [0; 48];
        p[0x29] = 1;
        m.put_u32(obj + 0x228, 1)?;
        m.put_u64(obj + 8, 0x50000)?;
        m.put_u32(obj + 0x2b0, 2)?;
        for i in 0..2 {
            let at = 0x30000 + 0x100 * i;
            m.put_u64(obj + 0x160 + 8 * i, at as u64)?;
            m.put_u64(at, at as u64 + 0x1000)?;
        }
        m.put_u8(0x31188, 2)?;
        assert!(select(&m, tls, obj, &p)?.is_none());
        m.put_u32(0x300a0, 1 << 25)?;
        assert_eq!(select(&m, tls, obj, &p)?.unwrap().source, 0x30100);
        m.put_u8(tls - 0xd47, 1)?;
        assert!(select(&m, tls, obj, &p)?.is_none());
        m.put_u32(0x301a0, 2 << 23)?;
        assert_eq!(select(&m, tls, obj, &p)?.unwrap().selector, 2);
        m.put_u8(obj + 0x2d0, 8)?;
        assert!(select(&m, tls, obj, &p)?.is_none());
        Ok(())
    }
}
