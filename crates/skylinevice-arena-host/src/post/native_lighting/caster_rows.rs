//! Range 54, 011EEE70. Per-slice shadow casters precede the MV-07 list at offset 20.
use super::title::{Addr, TitleRead, scene_flags_va};
use anyhow::{Context, Result, ensure};

const MANAGER: u32 = 0x0E6B_70A0;
const BANK: u32 = 0x0E6B_6FEC;
const ROWS: u32 = 0x0D4B_61A8;
// 011EF7F3..011F028C. 011EFF16 visits 13 before 011EFF46 visits 12.
const ORDER: [u32; 20] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 12, 14, 15, 16, 17, 18, 19,
];

#[derive(Debug, Clone, Copy)]
pub(super) struct List {
    pub(super) offset: u32,
    pub(super) address: u64,
    pub(super) count: i32,
    pub(super) entries: u64,
    pub(super) kind: u32,
    pub(super) pass: u32,
}

#[derive(Debug)]
pub(super) struct Rows {
    pub(super) camera_va: u32,
    pub(super) index: u32,
    pub(super) all: bool,
    pub(super) lists: [List; 20],
}

pub(super) fn select(
    t: &dyn TitleRead,
    phase: u64,
    slice: u32,
    parity: u32,
) -> Result<Option<Rows>> {
    ensure!(phase != 0, "null cascade caster phase");
    let mask = phase.checked_add(0x49f4).context("caster phase overflow")?;
    let selected = |i: u32| -> Result<bool> {
        let at = mask
            .checked_add(u64::from(i >> 3))
            .context("caster mask overflow")?;
        Ok(t.u8(Addr::Ptr(at))? & (1 << (i & 7)) != 0)
    };
    // 011EEEDB and 011EEF4D..EF80. Only selected jobs touch the table.
    if !selected(slice)? {
        return Ok(None);
    }
    let count = t.u32(Addr::Ptr(phase + 0x49d8))? as i32;
    let mut all = true;
    for i in 0..count {
        if !selected(i as u32)? {
            all = false;
            break;
        }
    }
    // 011EF108 selects the camera from the opposite scene bank.
    let camera_va = u32::try_from(
        i64::from(scene_flags_va(parity)) - 0x61b0 + 0x3f50 + 0x760 * i64::from(slice),
    )
    .context("caster camera outside image VA range")?;

    // 011EF4D1..EF4FD and 011EF6E2..EF7EB use the same bank and view
    // table as MV-07, but the phase supplies the view number here.
    let number = t.u32(Addr::Ptr(phase + 0xc))?;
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
    let bank = t.u32(Addr::Global(BANK))? as i32;
    let cell = i64::from(ROWS) + 0x548 * i64::from(bank) + 24 * i64::from(number) + 0x208 + 8;
    let base = t.u64(Addr::Global(
        u32::try_from(cell).context("caster table outside image VA range")?,
    ))?;
    ensure!(base != 0, "null caster lists bank={bank} view={number}");
    let start = base
        .checked_add(40 * 23 * u64::from(slice))
        .context("caster slice overflow")?;
    start
        .checked_add(40 * 20 - 1)
        .context("caster list span overflow")?;
    let mut lists = ORDER.map(|offset| List {
        offset,
        address: start + 40 * u64::from(offset),
        count: 0,
        entries: 0,
        kind: if offset < 16 { 0 } else { 3 },
        pass: match offset {
            0..=2 => 32,
            3..=5 => 64,
            _ => 1,
        },
    });
    for list in &mut lists {
        list.count = t.u32(Addr::Ptr(list.address + 28))? as i32;
        list.entries = t.u64(Addr::Ptr(list.address + 32))?;
    }
    Ok(Some(Rows {
        camera_va,
        index,
        all,
        lists,
    }))
}

#[cfg(test)]
mod tests {
    use super::super::title::fake::FakeTitle;
    use super::*;

    const PHASE: u64 = 0x10000;
    const BASE: u64 = 0x1_0000_0000;

    fn title(slice: u32) -> FakeTitle {
        let mut t = FakeTitle::default();
        t.put_u8(Addr::Ptr(PHASE + 0x49f4), 0x0f);
        t.put_u32(Addr::Ptr(PHASE + 0x49d8), 4);
        t.put_u32(Addr::Ptr(PHASE + 0xc), 2);
        t.put_u64(Addr::Global(MANAGER), 0x20000);
        t.put_u64(Addr::Ptr(0x20520), 0x30000);
        t.put_u32(Addr::Ptr(0x30058), 17);
        t.put_u32(Addr::Global(BANK), u32::MAX);
        t.put_u64(Addr::Global(ROWS - 0x308), BASE);
        for i in 0..20u64 {
            let list = BASE + 40 * (23 * u64::from(slice) + i);
            t.put_u32(Addr::Ptr(list + 28), (i as i32 - 1) as u32);
            t.put_u64(Addr::Ptr(list + 32), BASE + 0x2000 + i * 8);
        }
        t
    }

    #[test]
    fn disabled_slice_avoids_unpublished_inputs() -> Result<()> {
        let mut t = FakeTitle::default();
        t.put_u8(Addr::Ptr(PHASE + 0x49f4), 0b1101);
        assert!(select(&t, PHASE, 1, 0)?.is_none());
        Ok(())
    }

    #[test]
    fn caster_arguments_and_order_are_slice_local() -> Result<()> {
        let t = title(2);
        let rows = select(&t, PHASE, 2, 1)?.unwrap();
        assert!(rows.all);
        assert_eq!(rows.camera_va, 0x0be8_5980 + 0x3f50 + 2 * 0x760);
        assert_eq!(rows.index, 17);
        assert_eq!(rows.lists[0].count, -1);
        assert_eq!(rows.lists[0].address, BASE + 46 * 40);
        assert_eq!(rows.lists[12].offset, 13);
        assert_eq!(rows.lists[13].entries, BASE + 0x2000 + 12 * 8);
        assert_eq!(
            rows.lists.map(|l| l.kind),
            [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3, 3, 3, 3]
        );
        assert_eq!(
            rows.lists.map(|l| l.pass),
            [
                32, 32, 32, 64, 64, 64, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1
            ]
        );
        Ok(())
    }

    #[test]
    fn whole_target_gate_follows_signed_count_and_mask() -> Result<()> {
        let mut t = title(0);
        t.put_u8(Addr::Ptr(PHASE + 0x49f4), 0b1011);
        for (n, expected) in [(4, false), (2, true), (0, true), (-1, true)] {
            t.put_u32(Addr::Ptr(PHASE + 0x49d8), n as u32);
            let rows = select(&t, PHASE, 0, 0)?.unwrap();
            assert_eq!(rows.all, expected);
            assert_eq!(rows.camera_va, 0x0be8_5980 + 0x3360 + 0x3f50);
        }
        Ok(())
    }
}
