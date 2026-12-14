//! Native byte offsets for the five optional lane arrays at item+0C..1C.
//! CS 619 loads the first offset at PC 21CC and stores a dword at 23A8..23AC.

use super::batch::{Prepared, Record};
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;

const SLOTS: [usize; 5] = [0x28, 0x30, 0x38, 0x40, 0x48];

#[derive(Default)]
pub(super) struct Layout {
    pub(super) offsets: Vec<u32>,
    pub(super) bytes: u32,
    pub(super) counts: Vec<u32>,
}

pub(super) fn build(mem: &dyn TitleMemory, batch: &Prepared) -> Result<Layout> {
    layout(mem, &batch.records)
}

fn layout(mem: &dyn TitleMemory, records: &[Record]) -> Result<Layout> {
    let mut output = Layout::default();
    let slots = records.len().checked_mul(SLOTS.len()).context("lane slot count overflow")?;
    output.offsets.try_reserve_exact(slots)?;
    // Only the CPU layout builder sees the original ranges. Store exclusive end
    // and packed offset by start address, with one entry per nonempty allocation.
    let mut ranges = BTreeMap::<usize, (usize, u32)>::new();
    output.counts.try_reserve_exact(records.len())?;
    for record in records {
        // 028C7032..7058 scales the source count by repetitions. 028C7B30
        // publishes that count, so no additional phase multiplier is needed.
        record.engine_record.checked_add(0x23).context("lane count address overflow")?;
        let lanes = mem.u32_at(record.engine_record + 0x20)?;
        output.counts.push(lanes);
        record.owner.checked_add(0x4f).context("lane slot address overflow")?;
        for slot in SLOTS {
            let start = usize::try_from(mem.u64_at(record.owner + slot)?)?;
            if start == 0 {
                output.offsets.push(u32::MAX);
                continue;
            }
            if lanes == 0 {
                output.offsets.push(output.bytes);
                continue;
            }

            let bytes = lanes.checked_mul(4).context("lane array size overflow")?;
            let end = start.checked_add(bytes as usize).context("lane array range overflow")?;
            // Existing ranges are disjoint. Only the last start below end needs
            // checking, including when a new range starts before an existing one.
            if let Some((&other, &(other_end, offset))) = ranges.range(..end).next_back() {
                if other == start && other_end == end {
                    output.offsets.push(offset);
                    continue;
                }
                ensure!(
                    other_end <= start,
                    "overlapping lane arrays {start:#x}..{end:#x} and {other:#x}..{other_end:#x}"
                );
            }
            let offset = output.bytes;
            output.bytes = offset.checked_add(bytes).context("lane output size overflow")?;
            ranges.insert(start, (end, offset));
            output.offsets.push(offset);
        }
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    fn record(mem: &mut FakeMemory, owner: usize, lanes: u32, slots: [u64; 5]) -> Result<Record> {
        let engine_record = owner + 0x100;
        mem.put_u32(engine_record + 0x20, lanes)?;
        for (field, address) in SLOTS.into_iter().zip(slots) {
            mem.put_u64(owner + field, address)?;
        }
        Ok(Record { owner, engine_record, source: 0, payload: 0, kind: 0, first_lane: 0 })
    }

    #[test]
    fn sparse_arrays_pack_in_record_order_and_share_exact_aliases() -> Result<()> {
        let mut mem = FakeMemory::default();
        let a = record(&mut mem, 0x10000, 3, [0, 0x8000, 0, 0x7000, 0x8000])?;
        let b = record(&mut mem, 0x20000, 3, [0x7000, 0, 0x700c, 0, 0])?;
        let result = layout(&mem, &[a, b])?;
        let absent = u32::MAX;
        assert_eq!(result.offsets, [absent, 0, absent, 12, 0, 12, absent, 24, absent, absent]);
        assert_eq!(result.bytes, 36);
        Ok(())
    }

    #[test]
    fn present_empty_arrays_keep_the_cursor_without_claiming_ranges() -> Result<()> {
        let mut mem = FakeMemory::default();
        let a = record(&mut mem, 0x10000, 1, [0x7000, 0, 0, 0, 0])?;
        let b = record(&mut mem, 0x20000, 0, [0, 0x7000, 0x8000, 0, 0])?;
        let result = layout(&mem, &[a, b])?;
        assert_eq!(&result.offsets[5..], &[u32::MAX, 4, 4, u32::MAX, u32::MAX]);
        assert_eq!(result.bytes, 4);
        Ok(())
    }

    #[test]
    fn conflicting_ranges_in_either_order_are_rejected() -> Result<()> {
        let mut mem = FakeMemory::default();
        for (start, lanes) in [(0x7004, 2), (0x6ffc, 2), (0x7000, 1), (0x6ffc, 4)] {
            let a = record(&mut mem, 0x10000, 2, [0x7000, 0, 0, 0, 0])?;
            let b = record(&mut mem, 0x20000, lanes, [start, 0, 0, 0, 0])?;
            assert!(layout(&mem, &[a, b]).is_err());
        }
        Ok(())
    }

    #[test]
    fn rejects_array_size_address_and_packed_offset_overflow() -> Result<()> {
        let mut mem = FakeMemory::default();
        for (lanes, first, second) in [
            (u32::MAX, 0x7000, 0),
            (1, u64::MAX - 2, 0),
            (0x2000_0000, 0x1_0000_0000, 0x2_0000_0000),
        ] {
            let a = record(&mut mem, 0x10000, lanes, [first, second, 0, 0, 0])?;
            assert!(layout(&mem, &[a]).is_err());
        }
        Ok(())
    }
}
