//! Member selection inside 0032AF00 after the child and job gates.
use super::*;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Selection {
    // 0032B052 splits again on +90h. Neither path is an ordinary list,
    // including the zero-count alternative.
    Special { count: u32 },
    Ordinary { members: Vec<(u32, usize)> },
}

impl Selection {
    pub(super) fn empty(&self) -> bool {
        matches!(self, Self::Ordinary { members, .. } if members.is_empty())
    }
}

pub(super) fn selected(m: &dyn TitleMemory, item: usize) -> Result<Selection> {
    if m.u8_at(item + 0x5d)? & 2 != 0 {
        return Ok(Selection::Special {
            count: m.u32_at(item + 0x90)?,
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
    fn special_cases_remain_pending_without_a_list() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u8(ITEM + 0x5d, 2)?;
        for count in [0, 7] {
            m.put_u32(ITEM + 0x90, count)?;
            let selection = selected(&m, ITEM)?;
            assert_eq!(selection, Selection::Special { count });
            assert!(!selection.empty());
        }
        Ok(())
    }
}
