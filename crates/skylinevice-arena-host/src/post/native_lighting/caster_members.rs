//! Member selection inside 0032AF00 after the child and job gates.
use super::*;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Selection {
    /// 0032B052: the item is its own member. `instances` is +90h, the count
    /// of 128-byte instance records at +88h and the 003324B0 `a19` count.
    Special { instances: u32 },
    Ordinary { members: Vec<(u32, usize)> },
}

impl Selection {
    /// 0032B052 with +90h == 0 falls straight into the common epilogue: no
    /// predicate, no 00330780, no draw. It is a no-op like an empty list.
    pub(super) fn empty(&self) -> bool {
        match self {
            Self::Ordinary { members } => members.is_empty(),
            Self::Special { instances } => *instances == 0,
        }
    }
}

/// One 24-byte 037B1660 entry at `*(item+190h)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    /// CPU structured buffer of 24-byte records bound at `word_C62C1AA`.
    pub(crate) records: u64,
    /// The byte 037B1660 stores at ctx+74268 for the draw and compares with
    /// the C58F290 pass scope.
    pub(crate) view: u8,
    /// Record count and the 003324B0 instance count (raw dword).
    pub(crate) count: u32,
    pub(crate) filter: u8,
    pub(crate) recheck: u8,
}

/// 037B1660: `n = item+18Ch`, entries at `*(item+190h)`, in stock order.
pub(super) fn entries(m: &dyn TitleMemory, item: usize) -> Result<Vec<Entry>> {
    let n = m.u32_at(item + 0x18c)?;
    if n == 0 {
        return Ok(Vec::new());
    }
    let base = m.u64_at(item + 0x190)? as usize;
    // Stock dereferences the array for every n > 0.
    ensure!(
        base != 0 && base.checked_add(24 * n as usize).is_some(),
        "missing 037B1660 entries {base:x} n={n} at {item:x}"
    );
    (0..n as usize)
        .map(|i| {
            let at = base + 24 * i;
            Ok(Entry {
                records: m.u64_at(at)?,
                view: m.u8_at(at + 8)?,
                count: m.u32_at(at + 12)?,
                filter: m.u8_at(at + 16)?,
                recheck: m.u8_at(at + 17)?,
            })
        })
        .collect()
}

pub(super) fn selected(m: &dyn TitleMemory, item: usize) -> Result<Selection> {
    if m.u8_at(item + 0x5d)? & 2 != 0 {
        return Ok(Selection::Special {
            instances: m.u32_at(item + 0x90)?,
        });
    }

    let list = m.u64_at(item + 0x70)? as usize;
    ensure!(list != 0, "missing ordinary member list at {item:#x}");
    let mut members = Vec::new();
    // 0032B2C3..0032B336, 0032B63E. The list index belongs to the call,
    // so two entries pointing at the same member are distinct selections.
    for index in 0..m.u32_at(list + 4)? {
        let slot = list
            .checked_add(8 + 8 * index as usize)
            .context("ordinary member slot overflow")?;
        let member = m.u64_at(slot)? as usize;
        ensure!(member != 0, "missing ordinary member {index} at {item:#x}");
        if m.u8_at(member.checked_add(0x8c).context("member flags overflow")?)? & 7 != 2 {
            continue;
        }
        // Even an invalid primary handle can reach 0032B4F0 with state 3
        // through 0032E55D. Leave virtual dispatch to the consumer.
        members.push((index, member));
    }
    Ok(Selection::Ordinary { members })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const ITEM: usize = 0x10000;
    const LIST: usize = 0x20000;
    const A: usize = 0x30000;
    const B: usize = 0x40000;
    const C: usize = 0x50000;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u64(ITEM + 0x70, LIST as u64)?;
        m.put_u32(LIST + 4, 4)?;
        for (index, ptr) in [C, B, A, C].into_iter().enumerate() {
            m.put_u64(LIST + 8 + 8 * index, ptr as u64)?;
        }
        m.put_u8(C + 0x8c, 0xfa)?;
        m.put_u8(B + 0x8c, 6)?;
        m.put_u8(A + 0x8c, 2)?;
        Ok(m)
    }

    #[test]
    fn ordinary_keeps_indices_order_and_duplicates() -> Result<()> {
        let mut m = fixture()?;
        assert_eq!(
            selected(&m, ITEM)?,
            Selection::Ordinary {
                members: vec![(0, C), (2, A), (3, C)],
            }
        );
        m.put_u8(C + 0x8c, 3)?;
        m.put_u8(A + 0x8c, 0)?;
        assert!(selected(&m, ITEM)?.empty());
        Ok(())
    }

    #[test]
    fn invalid_primary_handle_retains_eligible_members() -> Result<()> {
        let mut m = fixture()?;
        m.put_u32(ITEM + 0x30, 0x003f_ffff)?;
        m.put_u8(ITEM + 0x3c, 2)?;
        assert!(!selected(&m, ITEM)?.empty());
        Ok(())
    }

    #[test]
    fn special_selection_reads_instances_without_a_list() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u8(ITEM + 0x5d, 2)?;
        m.put_u32(ITEM + 0x90, 7)?;
        let selection = selected(&m, ITEM)?;
        assert_eq!(selection, Selection::Special { instances: 7 });
        assert!(!selection.empty());
        Ok(())
    }

    #[test]
    fn special_zero_instances_is_the_stock_no_op() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u8(ITEM + 0x5d, 2)?;
        let selection = selected(&m, ITEM)?;
        assert_eq!(selection, Selection::Special { instances: 0 });
        assert!(selection.empty(), "+90h == 0 is no pending entry");
        Ok(())
    }

    #[test]
    fn entries_follow_the_24_byte_layout() -> Result<()> {
        let mut m = FakeMemory::default();
        assert!(entries(&m, ITEM)?.is_empty());
        m.put_u32(ITEM + 0x18c, 2)?;
        assert!(entries(&m, ITEM).is_err(), "n > 0 needs the array");
        m.put_u64(ITEM + 0x190, LIST as u64)?;
        m.put_u64(LIST, 0x1234)?;
        m.put_u8(LIST + 8, 5)?;
        m.put_u32(LIST + 12, 3)?;
        m.put_u8(LIST + 16, 1)?;
        m.put_u8(LIST + 17, 1)?;
        m.put_u32(LIST + 24 + 12, 9)?;
        assert_eq!(
            entries(&m, ITEM)?,
            [
                Entry { records: 0x1234, view: 5, count: 3, filter: 1, recheck: 1 },
                Entry { records: 0, view: 0, count: 9, filter: 0, recheck: 0 },
            ]
        );
        Ok(())
    }
}
