//! MV-07 inputs to the prepared list runner at 06450010 and 0645006C.
use super::title::{Addr, TitleRead};
use anyhow::{Context, Result, ensure};

const MANAGER: u32 = 0x0E6B_70A0;
const BANK: u32 = 0x0E6B_6FEC;
const ROWS: u32 = 0x0D4B_61A8;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Selection {
    pub(super) camera: u64,
    pub(super) index: u32,
    pub(super) list: u64,
    pub(super) count: i32,
    pub(super) entries: u64,
}

pub(super) fn select(t: &dyn TitleRead, view: u64, slice: u32) -> Result<Selection> {
    ensure!(view != 0, "null cascade view");
    // 0644F926, 0644F95E and 0645011B..012D advance both cursors together.
    let slice = u64::from(slice);
    let camera = view
        .checked_add(0xED0 + 0x760 * slice)
        .context("cascade camera overflow")?;

    // 0644FDDD..FDFA uses a signed bank but zero-extends the view number.
    let manager = t.u64(Addr::Global(MANAGER))?;
    ensure!(manager != 0, "null cascade manager");
    let owner = t.u64(Addr::Ptr(
        manager
            .checked_add(0x520)
            .context("cascade owner overflow")?,
    ))?;
    ensure!(owner != 0, "null cascade index owner");
    let index = t.u32(Addr::Ptr(
        owner.checked_add(0x58).context("cascade index overflow")?,
    ))?;
    let number = t.u32(Addr::Ptr(view + 0xC))?;
    let bank = t.u32(Addr::Global(BANK))? as i32;

    // 0644FF8E..FFA8 and 0645003A..006C. The table stores a pointer
    // at row +8. Each selected list is a 40-byte record in that allocation.
    let cell = i64::from(ROWS) + i64::from(bank) * 0x548 + i64::from(number) * 24 + 0x208 + 8;
    let base = t.u64(Addr::Global(
        u32::try_from(cell).context("cascade row outside image VA range")?,
    ))?;
    ensure!(
        base != 0,
        "null cascade list base bank={bank} view={number}"
    );
    let list = base
        .checked_add(40 * (20 + 23 * slice))
        .context("cascade list overflow")?;
    list.checked_add(39).context("cascade list span overflow")?;
    let count = t.u32(Addr::Ptr(list + 28))? as i32;
    let entries = t.u64(Addr::Ptr(list + 32))?;
    Ok(Selection {
        camera,
        index,
        list,
        count,
        entries,
    })
}

#[cfg(test)]
mod tests {
    use super::super::title::fake::FakeTitle;
    use super::*;

    const VIEW: u64 = 0x10000;
    const BASE: u64 = 0x1_0000_0000;
    const CELL: u32 = ROWS - 0x308; // bank -1, view 2

    fn title() -> FakeTitle {
        let mut t = FakeTitle::default();
        t.put_u64(Addr::Global(MANAGER), 0x20000);
        t.put_u64(Addr::Ptr(0x20520), 0x30000);
        t.put_u32(Addr::Ptr(0x30058), 17);
        t.put_u32(Addr::Ptr(VIEW + 12), 2);
        t.put_u32(Addr::Global(BANK), u32::MAX);
        t.put_u64(Addr::Global(CELL), BASE);
        t
    }

    #[test]
    fn signed_bank_and_per_slice_list_and_camera() -> Result<()> {
        let mut t = title();
        for (slice, offset, camera, count) in [
            (0, 0x320, 0xED0, 7),
            (1, 0x6B8, 0x1630, 0),
            (2, 0xA50, 0x1D90, -1),
        ] {
            let list = BASE + offset;
            let entries = if count > 0 { BASE + 0x2000 } else { 0 };
            t.put_u32(Addr::Ptr(list + 28), count as u32);
            t.put_u64(Addr::Ptr(list + 32), entries);
            assert_eq!(
                select(&t, VIEW, slice)?,
                Selection {
                    camera: VIEW + camera,
                    index: 17,
                    list,
                    count,
                    entries,
                }
            );
        }
        Ok(())
    }

    #[test]
    fn missing_roots_and_out_of_range_records_fail_before_reads() {
        for (at, value, reason) in [
            (Addr::Global(MANAGER), 0, "null cascade manager"),
            (Addr::Ptr(0x20520), 0, "null cascade index owner"),
            (Addr::Global(CELL), 0, "null cascade list base"),
            (Addr::Global(CELL), u64::MAX - 0x320, "list span overflow"),
        ] {
            let mut t = title();
            t.put_u64(at, value);
            assert!(
                select(&t, VIEW, 0)
                    .unwrap_err()
                    .to_string()
                    .contains(reason)
            );
        }
    }
}
