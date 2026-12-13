//! 08210BA8..08210D49 builds the 64-byte CS1124 emitter mask before dispatch.
use crate::native_geometry::title_mem::{TitleMemory, tls};
use anyhow::{Context, Result, ensure};

const LANE_OWNER: u32 = 0x0E79_1228;
const LISTS: u32 = 0x0CDC_6930;

// Use the checked title-memory path for the indirect inputs of this GPU pass.
fn read<const N: usize>(m: &dyn TitleMemory, base: usize, offset: usize) -> Result<[u8; N]> {
    ensure!(base != 0, "null particle emitter input at +{offset:#x}");
    let address = base
        .checked_add(offset)
        .context("particle emitter address overflow")?;
    address
        .checked_add(N)
        .context("particle emitter span overflow")?;
    let mut bytes = [0; N];
    m.read_gpu_input(address, &mut bytes)?;
    Ok(bytes)
}

fn pointer(m: &dyn TitleMemory, cell: u32) -> Result<usize> {
    Ok(usize::from_le_bytes(read(m, m.global(cell), 0)?))
}

fn emitter(m: &dyn TitleMemory, handle: u32, worker: bool) -> Result<Option<usize>> {
    let generation = (handle >> 16) as u16;
    if generation == 0 {
        return Ok(None);
    }
    let id = (handle & 0x7fff) as usize;
    let (registry, records, present, pending, stride) = if handle & 0x8000 != 0 {
        (0x0E77_DFB0, 0x0E77_DFC8, 0x440, 0x480, 0x60f0)
    } else {
        (0x0E77_DFA8, 0x0E77_DFC0, 0x880, 0x900, 0x580)
    };
    let table = pointer(m, registry)?;
    if u16::from_le_bytes(read(m, table, 2 * id)?) != generation {
        return Ok(None);
    }
    let word = (id >> 6) * 8;
    let bit = 1u64 << (id & 63);
    if u64::from_le_bytes(read(m, table, present + word)?) & bit == 0
        || (!worker && u64::from_le_bytes(read(m, table, pending + word)?) & bit != 0)
    {
        return Ok(None);
    }
    let base = pointer(m, records)?;
    if base == 0 && id == 0 {
        return Ok(None);
    }
    ensure!(base != 0, "missing particle records for handle {handle:#x}");
    let record = base
        .checked_add(id * stride)
        .context("particle record overflow")?;
    Ok((u32::from_le_bytes(read(m, record, 0x370)?) == 1).then_some(record))
}

pub(crate) fn select(m: &dyn TitleMemory, tls: usize) -> Result<[u32; 16]> {
    let mut mask = [0; 16];
    let lane = usize::from(read::<1>(m, pointer(m, LANE_OWNER)?, 1)?[0]);
    let list = m
        .global(LISTS)
        .checked_add(lane * 16)
        .context("particle list overflow")?;
    let count = u32::from_le_bytes(read(m, list, 4)?);
    if count == 0 {
        return Ok(mask);
    }
    let entries = usize::from_le_bytes(read(m, list, 8)?);
    let flags = tls
        .checked_sub(tls::THREAD_FLAGS)
        .context("missing particle TLS")?;
    let worker = read::<1>(m, flags, 0)?[0] & 6 != 0;
    for i in 0..count as usize {
        let handle = u32::from_le_bytes(read(m, entries, i * 8 + 4)?);
        let Some(record) = emitter(m, handle, worker)? else {
            continue;
        };
        let slot = u32::from_le_bytes(read(m, record, 0x2dc + lane * 128)?);
        if slot != 0xffff {
            let word = mask.get_mut((slot >> 5) as usize).with_context(|| {
                format!("particle emitter {handle:#x} slot {slot} exceeds CS1124 mask")
            })?;
            *word |= 1u32 << (slot & 31);
        }
    }
    Ok(mask)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const TLS: usize = 0x20000;
    const TABLE: usize = 0x30000;
    const RECORD: usize = 0x50000 + 65 * 0x580;

    fn list(handles: &[u32]) -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u64(m.g(LANE_OWNER), 0x10000)?;
        m.put_u8(0x10001, 1)?;
        m.put_u32(m.g(LISTS) + 20, handles.len() as u32)?;
        m.put_u64(m.g(LISTS) + 24, 0x11000)?;
        for (i, &handle) in handles.iter().enumerate() {
            m.put_u32(0x11004 + 8 * i, handle)?;
        }
        m.put_u64(m.g(0x0E77_DFA8), TABLE as u64)?;
        m.put_u64(m.g(0x0E77_DFC0), 0x50000)?;
        m.write(TABLE + 130, &7u16.to_le_bytes())?;
        m.put_u64(TABLE + 0x888, 2)?;
        m.put_u32(RECORD + 0x370, 1)?;
        m.put_u32(RECORD + 0x35c, 31)?;
        Ok(m)
    }

    #[test]
    fn both_banks_lane_one_and_duplicate_entries() -> Result<()> {
        let mut m = list(&[0x70041, 0x9803f, 0x70041])?;
        m.put_u64(m.g(0x0E77_DFB0), 0x40000)?;
        m.put_u64(m.g(0x0E77_DFC8), 0x100000)?;
        m.write(0x40000 + 126, &9u16.to_le_bytes())?;
        m.put_u64(0x40440, 1 << 63)?;
        let record = 0x100000 + 63 * 0x60f0;
        m.put_u32(record + 0x370, 1)?;
        m.put_u32(record + 0x35c, 511)?;
        let mut expected = [0; 16];
        expected[0] = 1 << 31;
        expected[15] = 1 << 31;
        assert_eq!(select(&m, TLS)?, expected);
        Ok(())
    }

    #[test]
    fn pending_visibility_requires_worker_and_present_bit() -> Result<()> {
        let mut m = list(&[0x70041])?;
        m.put_u64(TABLE + 0x908, 2)?;
        assert_eq!(select(&m, TLS)?, [0; 16]);
        for flag in [2, 4] {
            m.put_u8(TLS - tls::THREAD_FLAGS, flag)?;
            assert_eq!(select(&m, TLS)?[0], 1 << 31);
        }
        m.put_u64(TABLE + 0x888, 0)?;
        assert_eq!(select(&m, TLS)?, [0; 16]);
        Ok(())
    }

    #[test]
    fn stale_inactive_and_unassigned_entries_leave_mask_clear() -> Result<()> {
        assert_eq!(select(&list(&[])?, 0)?, [0; 16]);
        assert_eq!(select(&list(&[65, 0x80041])?, TLS)?, [0; 16]);
        let mut m = list(&[0x70041])?;
        m.put_u32(RECORD + 0x370, 2)?;
        assert_eq!(select(&m, TLS)?, [0; 16]);
        m.put_u32(RECORD + 0x370, 1)?;
        m.put_u32(RECORD + 0x35c, 0xffff)?;
        assert_eq!(select(&m, TLS)?, [0; 16]);
        m.put_u32(RECORD + 0x35c, 512)?;
        assert!(select(&m, TLS).is_err());
        m.put_u64(m.g(LISTS) + 24, u64::MAX - 4)?;
        assert!(select(&m, TLS).is_err());
        Ok(())
    }
}
