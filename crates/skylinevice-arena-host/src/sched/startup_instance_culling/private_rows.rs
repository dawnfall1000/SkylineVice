//! 028C733B/028C736C allocate private [X,1,0,0] rows outside the shared
//! pair list. Freeze X after 06497460 has finished its CPU adjustments.
//! Owner and record addresses only identify the snapshot on the CPU.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;

struct Span {
    record: usize,
    counts: Vec<u32>,
}

pub(super) struct PrivateRows(BTreeMap<usize, Span>);

impl PrivateRows {
    pub(super) fn len(&self) -> usize {
        self.0.len()
    }

    pub(super) fn groups(&self, owner: usize, record: usize, segment: u32) -> Result<u32> {
        let span = self.0.get(&owner)
            .with_context(|| format!("no private mesh arguments for owner={owner:#x}"))?;
        ensure!(span.record == record,
            "private mesh owner={owner:#x} record={record:#x} captured={:#x}", span.record);
        span.counts.get(segment as usize).copied().with_context(|| {
            format!("private mesh owner={owner:#x} segment={segment} outside {} rows", span.counts.len())
        })
    }
}

fn check_span(base: usize, bytes: usize) -> Result<()> {
    ensure!(base != 0 && base.checked_add(bytes).is_some(),
        "invalid private mesh span base={base:#x} bytes={bytes:#x}");
    Ok(())
}

fn rows(base: usize, count: u32, stride: usize) -> Result<impl Iterator<Item = usize>> {
    let bytes = (count as usize).checked_mul(stride).context("private mesh size overflow")?;
    check_span(base, bytes)?;
    Ok((0..count as usize).map(move |i| base + i * stride))
}

// 06497514/06498205 stop at the first phase match. A shared owner or an
// owner for another table there does not expose a later private candidate.
fn first_owner(mem: &dyn TitleMemory, object: usize, phase: u32) -> Result<Option<usize>> {
    if object == 0 {
        return Ok(None);
    }
    check_span(object, 0x335)?;
    if mem.u8_at(object + 0x334)? & 4 != 0 {
        return Ok(None);
    }
    // The producer stores only the first 23 pointers in the inline array.
    let count = mem.u32_at(object + 0x2b0)?.min(23);
    for i in 0..count as usize {
        let owner = mem.u64_at(object + 0x160 + 8 * i)? as usize;
        if owner == 0 {
            continue;
        }
        check_span(owner, 0xa5)?;
        let control = mem.u32_at(owner + 0xa0)?;
        if control >> 25 == phase && control & 0x0180_0000 == 0 {
            return Ok(Some(owner));
        }
    }
    Ok(None)
}

pub(super) fn capture(mem: &dyn TitleMemory, work: usize, table: usize) -> Result<PrivateRows> {
    check_span(work, 0x190)?;
    ensure!(table != 0, "missing private mesh argument table");
    let phase = mem.u32_at(work + 0x18c)?;
    let offset = (phase as usize).checked_mul(16).context("private mesh phase overflow")?;
    let mut spans = BTreeMap::new();
    // 06497492 and 064981C9 select the same phase in distinct input banks.
    for (bank, stride, field) in [(0x0bf0_3e58, 24, 8), (0x0bf0_41d8, 16, 0)] {
        let header = mem.global(bank).checked_add(offset).context("private mesh bank overflow")?;
        check_span(header, 16)?;
        let count = mem.u32_at(header + 4)?;
        if count == 0 {
            continue;
        }
        let list = mem.u64_at(header + 8)? as usize;
        for entry in rows(list, count, stride)? {
            let object = mem.u64_at(entry + field)? as usize;
            let Some(owner) = first_owner(mem, object, phase)? else { continue };
            if spans.contains_key(&owner) || mem.u64_at(owner + 0x80)? as usize != table
                || mem.u8_at(owner + 0xa4)? & 4 == 0
            {
                continue;
            }
            let record = mem.u64_at(owner + 0x88)? as usize;
            if record == 0 {
                continue;
            }
            let segments = mem.u32_at(owner + 0x50)?;
            let arguments = rows(record, segments, 16)?;
            let mut counts = Vec::new();
            counts.try_reserve_exact(segments as usize)?;
            for row in arguments {
                counts.push(mem.u32_at(row)?);
            }
            spans.insert(owner, Span { record, counts });
        }
    }
    Ok(PrivateRows(spans))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const WORK: usize = 0x10_000;
    const TABLE: usize = 0x20_000;
    const OBJECT: usize = 0x30_000;
    const OWNER: usize = 0x40_000;
    const RECORD: usize = 0x50_000;
    const PHASE: u32 = 7;

    fn inputs(first: &[usize], second: &[usize]) -> Result<FakeMemory> {
        let mut mem = FakeMemory::default();
        mem.put_u32(WORK + 0x18c, PHASE)?;
        for (va, list, items, stride, field) in [
            (0x0bf0_3e58, 0x60_000, first, 24, 8),
            (0x0bf0_41d8, 0x70_000, second, 16, 0),
        ] {
            let header = mem.global(va) + PHASE as usize * 16;
            mem.put_u32(header + 4, items.len() as u32)?;
            mem.put_u64(header + 8, list as u64)?;
            for (i, &object) in items.iter().enumerate() {
                mem.put_u64(list + stride * i + field, object as u64)?;
            }
        }
        Ok(mem)
    }

    fn owners(mem: &mut FakeMemory, object: usize, candidates: &[usize]) -> Result<()> {
        mem.put_u32(object + 0x2b0, candidates.len() as u32)?;
        for (i, &candidate) in candidates.iter().enumerate() {
            mem.put_u64(object + 0x160 + 8 * i, candidate as u64)?;
        }
        Ok(())
    }

    fn private(mem: &mut FakeMemory, owner: usize, record: usize) -> Result<()> {
        mem.put_u32(owner + 0xa0, PHASE << 25)?;
        mem.put_u8(owner + 0xa4, 4)?;
        mem.put_u64(owner + 0x80, TABLE as u64)?;
        mem.put_u64(owner + 0x88, record as u64)?;
        mem.put_u32(owner + 0x50, 2)
    }

    #[test]
    fn private_rows_freeze_both_strides_deduplicate_and_preserve_zero() -> Result<()> {
        let (other, second, record) = (OBJECT + 0x1000, OWNER + 0x1000, RECORD + 0x1000);
        let mut mem = inputs(&[0, OBJECT], &[OBJECT, other])?;
        owners(&mut mem, OBJECT, &[OWNER])?;
        owners(&mut mem, other, &[second])?;
        private(&mut mem, OWNER, RECORD)?;
        private(&mut mem, second, record)?;
        mem.put_u32(RECORD, 0)?;
        mem.put_u32(RECORD + 4, 1)?;
        mem.put_u32(RECORD + 16, 43)?;
        mem.put_u32(record, 57)?;
        let snapshot = capture(&mem, WORK, TABLE)?;
        assert_eq!(snapshot.len(), 2);
        mem.put_u32(RECORD + 16, 9)?;
        mem.put_u64(OWNER + 0x88, record as u64)?;
        assert_eq!(snapshot.groups(OWNER, RECORD, 0)?, 0);
        assert_eq!(snapshot.groups(OWNER, RECORD, 1)?, 43);
        assert_eq!(snapshot.groups(second, record, 0)?, 57);
        assert!(snapshot.groups(OWNER, RECORD, 2).is_err());
        assert!(snapshot.groups(OWNER, record, 0).is_err());
        assert!(snapshot.groups(OWNER, 0, 0).is_err());
        assert!(snapshot.groups(0, RECORD, 0).is_err());
        assert!(snapshot.groups(OWNER + 1, RECORD, 0).is_err());
        Ok(())
    }

    #[test]
    fn private_rows_stop_at_first_matching_owner_before_table_and_private_filters() -> Result<()> {
        let mut mem = inputs(&[0, OBJECT], &[])?;
        let (wrong_phase, masked, first) = (OWNER + 0x100, OWNER + 0x200, OWNER + 0x300);
        owners(&mut mem, OBJECT, &[0, wrong_phase, masked, first, OWNER])?;
        mem.put_u32(wrong_phase + 0xa0, (PHASE + 1) << 25)?;
        mem.put_u32(masked + 0xa0, PHASE << 25 | 0x0080_0000)?;
        private(&mut mem, first, RECORD)?;
        private(&mut mem, OWNER, RECORD + 0x100)?;
        let snapshot = capture(&mem, WORK, TABLE)?;
        assert_eq!(snapshot.len(), 1);
        assert!(snapshot.groups(first, RECORD, 0).is_ok());
        assert!(snapshot.groups(OWNER, RECORD + 0x100, 0).is_err());
        mem.put_u8(first + 0xa4, 8)?;
        assert_eq!(capture(&mem, WORK, TABLE)?.len(), 0);
        mem.put_u8(first + 0xa4, 12)?;
        mem.put_u64(first + 0x80, TABLE as u64 + 1)?;
        assert_eq!(capture(&mem, WORK, TABLE)?.len(), 0);
        mem.put_u64(first + 0x80, TABLE as u64)?;
        mem.put_u64(first + 0x88, 0)?;
        assert_eq!(capture(&mem, WORK, TABLE)?.len(), 0);
        Ok(())
    }

    #[test]
    fn private_rows_exclude_flagged_objects_and_unpublished_candidates() -> Result<()> {
        let mut mem = inputs(&[], &[OBJECT])?;
        private(&mut mem, OWNER, RECORD)?;
        let mut candidates = [0; 24];
        candidates[23] = OWNER;
        owners(&mut mem, OBJECT, &candidates)?;
        assert_eq!(capture(&mem, WORK, TABLE)?.len(), 0);
        candidates[22] = OWNER;
        owners(&mut mem, OBJECT, &candidates)?;
        mem.put_u8(OBJECT + 0x334, 4)?;
        assert_eq!(capture(&mem, WORK, TABLE)?.len(), 0);
        mem.put_u8(OBJECT + 0x334, 0)?;
        assert_eq!(capture(&mem, WORK, TABLE)?.len(), 1);
        mem.put_u32(OWNER + 0xa0, PHASE << 25 | 0x0100_0000)?;
        assert_eq!(capture(&mem, WORK, TABLE)?.len(), 0);
        Ok(())
    }

    #[test]
    fn private_rows_check_list_and_argument_spans_before_reads() -> Result<()> {
        let mut mem = inputs(&[OBJECT], &[])?;
        owners(&mut mem, OBJECT, &[OWNER])?;
        private(&mut mem, OWNER, usize::MAX - 16)?;
        assert!(capture(&mem, WORK, TABLE).is_err());
        private(&mut mem, OWNER, RECORD)?;
        let header = mem.global(0x0bf0_3e58) + PHASE as usize * 16;
        mem.put_u64(header + 8, u64::MAX - 8)?;
        assert!(capture(&mem, WORK, TABLE).is_err());
        mem.put_u64(header + 8, 0)?;
        assert!(capture(&mem, WORK, TABLE).is_err());
        Ok(())
    }
}
