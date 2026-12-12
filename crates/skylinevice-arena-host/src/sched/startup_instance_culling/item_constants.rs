//! 028C73B5 publishes the initialized block at owner+10h. Stock item+8
//! addresses it relative to the arena (028C7AEB). Native records use pair order.

use super::batch::Prepared;
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

// 028C73C2..73D6 initializes the whole block. 028C75C9 sets its last dword.
const BLOCK_BYTES: usize = 0x8c;
const ROW_BYTES: u32 = 24;

pub(super) fn build(mem: &dyn TitleMemory, batch: &Prepared) -> Result<Vec<u8>> {
    snapshot(mem, batch.records.iter().map(|record| record.owner))
}

fn byte_count(records: usize) -> Result<usize> {
    records
        .checked_mul(BLOCK_BYTES)
        .context("instance culling item constant size overflow")
}

fn snapshot(mem: &dyn TitleMemory, owners: impl ExactSizeIterator<Item = usize>) -> Result<Vec<u8>> {
    let len = byte_count(owners.len())?;
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(len)?;
    bytes.resize(len, 0);
    for (owner, block) in owners.zip(bytes.chunks_exact_mut(BLOCK_BYTES)) {
        let slot = owner.checked_add(0x10).context("item constant slot overflow")?;
        slot.checked_add(7).context("item constant pointer read overflow")?;
        let source = usize::try_from(mem.u64_at(slot)?)?;
        ensure!(source != 0, "missing item constant block for owner {owner:#x}");
        source.checked_add(BLOCK_BYTES - 1).context("item constant block overflow")?;
        mem.read(source, block)
            .with_context(|| format!("item constants owner={owner:#x} block={source:#x}"))?;
    }
    Ok(bytes)
}

/// Rebase the row arrays referenced at item+24h (028C7B43) to byte offsets
/// in one native upload. Each pair is [byte offset, count including sentinel].
pub(super) fn build_rows(mem: &dyn TitleMemory, batch: &Prepared) -> Result<(Vec<u32>, Vec<u8>)> {
    snapshot_rows(
        mem,
        batch.records.iter().map(|record| record.owner),
        super::inputs::read_array,
    )
}

fn snapshot_rows(
    mem: &dyn TitleMemory,
    owners: impl ExactSizeIterator<Item = usize>,
    mut read: impl FnMut(usize, &mut [u8]) -> Result<()>,
) -> Result<(Vec<u32>, Vec<u8>)> {
    let mut spans = Vec::new();
    let mut data = Vec::new();
    spans.try_reserve_exact(owners.len().checked_mul(2).context("item row span overflow")?)?;
    for owner in owners {
        // 028C71D5..71E1 sets the repeated count plus one. 028C7274 sets the pointer.
        owner.checked_add(0x5f).context("item row field overflow")?;
        let count = mem.u32_at(owner + 0x50)?;
        let address = usize::try_from(mem.u64_at(owner + 0x58)?)?;
        if count == 0 || address == 0 {
            spans.extend([u32::MAX, 0]);
            continue;
        }
        let bytes = count.checked_mul(ROW_BYTES).context("item row byte size overflow")?;
        let start = data.len();
        let offset = u32::try_from(start)?;
        let end = offset.checked_add(bytes).context("item row offset overflow")? as usize;
        // 028C7280..72B4 copies complete rows. 028C72D0..72D6 initializes
        // only the first 20 bytes of the sentinel, so leave its last dword zero.
        let initialized = bytes as usize - 4;
        address.checked_add(initialized).context("item row source range overflow")?;
        data.try_reserve(bytes as usize)?;
        data.resize(end, 0);
        read(address, &mut data[start..end - 4])
            .with_context(|| format!("item rows owner={owner:#x} source={address:#x}"))?;
        spans.extend([offset, count]);
    }
    Ok((spans, data))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn copies_complete_blocks_in_record_order_without_padding() -> Result<()> {
        let mut mem = FakeMemory::default();
        let mut a = [0x55; BLOCK_BYTES];
        let mut b = [0xaa; BLOCK_BYTES];
        a[0] = 1;
        a[0x8b] = 2;
        b[0] = 3;
        b[0x8b] = 4;
        mem.put_u64(0x10010, 0x30000)?;
        mem.put_u64(0x20010, 0x40000)?;
        mem.write(0x30000, &a)?;
        mem.write(0x40000, &b)?;
        let bytes = snapshot(&mem, [0x20000, 0x10000, 0x20000].into_iter())?;
        assert_eq!(bytes.len(), 3 * 0x8c);
        assert_eq!(&bytes[..0x8c], &b);
        assert_eq!(&bytes[0x8c..0x118], &a);
        assert_eq!(&bytes[0x118..], &b);
        assert!(snapshot(&mem, std::iter::empty())?.is_empty());
        Ok(())
    }

    #[test]
    fn missing_block_fails_the_snapshot() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_u64(0x10010, 0x30000)?;
        assert!(snapshot(&mem, [0x10000, 0x20000].into_iter()).is_err());
        Ok(())
    }

    #[test]
    fn rejects_size_and_pointer_overflows_before_reading() -> Result<()> {
        let mut mem = FakeMemory::default();
        assert!(byte_count(usize::MAX / BLOCK_BYTES + 1).is_err());
        assert!(snapshot(&mem, [usize::MAX].into_iter()).is_err());
        assert!(snapshot(&mem, [usize::MAX - 0x10].into_iter()).is_err());
        mem.put_u64(0x10010, u64::MAX - 0x8a)?;
        assert!(snapshot(&mem, [0x10000].into_iter()).is_err());
        Ok(())
    }

    #[test]
    fn row_offsets_skip_missing_arrays_and_leave_sentinel_tails_zero() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_u32(0x10050, 2)?;
        mem.put_u64(0x10058, 0x50000)?;
        mem.put_u32(0x20050, 4)?;
        mem.put_u64(0x30058, 0x60000)?;
        mem.put_u32(0x40050, 1)?;
        mem.put_u64(0x40058, 0x70000)?;
        let owners = [0x10000, 0x20000, 0x30000, 0x40000];
        let mut reads = Vec::new();
        let (spans, data) = snapshot_rows(&mem, owners.into_iter(), |address, out| {
            reads.push((address, out.len()));
            out.fill((address >> 16) as u8);
            Ok(())
        })?;
        assert_eq!(spans, [0, 2, u32::MAX, 0, u32::MAX, 0, 48, 1]);
        assert_eq!(reads, [(0x50000, 44), (0x70000, 20)]);
        assert_eq!(&data[..44], &[5; 44]);
        assert_eq!(&data[44..48], &[0; 4]);
        assert_eq!(&data[48..68], &[7; 20]);
        assert_eq!(&data[68..], &[0; 4]);
        Ok(())
    }

    #[test]
    fn row_ranges_are_checked_before_upload() -> Result<()> {
        let mut mem = FakeMemory::default();
        for (count, address) in [(u32::MAX, 0x50000), (1, u64::MAX - 10)] {
            mem.put_u32(0x10050, count)?;
            mem.put_u64(0x10058, address)?;
            assert!(snapshot_rows(&mem, [0x10000].into_iter(), |_, _| unreachable!()).is_err());
        }
        Ok(())
    }
}
