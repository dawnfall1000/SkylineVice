//! Job 36, RunParticleAmbientShellCompute tail (06426049..064263C6).
//! Preserve the semantic words and guest view records for the native binder.
use super::{
    draw_ops::groups_of_8,
    pipeline_key::{PassRow, pass_row},
    title_mem::TitleMemory,
};
use anyhow::{Context, Result, ensure};

const WRAPPER: u32 = 0x0BE4_5AE0;
const EFFECT: u32 = 0x0BE4_5370;
const TECHNIQUE: u32 = 0x0BE4_5378;
const READ_ID: u32 = 0x0BE4_53B2;
const WRITE_ID: u32 = 0x0BE4_53F4;

#[derive(Debug)]
pub(crate) struct BankPlan {
    pub wrapper: usize,
    pub backing: usize,
    pub extent: [u32; 2],
    pub dispatches: [Dispatch; 3],
}

#[derive(Debug)]
pub(crate) struct Dispatch {
    pub site: u32,
    pub pass: PassRow,
    pub groups: [u32; 3],
    /// Semantic ID, raw sampled view record, mip.
    pub reads: (u16, usize, u32),
    /// Semantic ID, raw storage view record, mip in stock binding order.
    pub writes: Vec<(u16, usize, u32)>,
}

pub(crate) fn plan(mem: &dyn TitleMemory) -> Result<BankPlan> {
    let wrapper = mem.global_ptr(WRAPPER)?;
    ensure!(wrapper != 0, "missing ambient bank wrapper BE45AE0");
    wrapper.checked_add(0x12).context("ambient wrapper overflow")?;
    let backing = mem.u64_at(wrapper + 8)? as usize;
    ensure!(backing != 0, "missing ambient bank backing at {wrapper:#x}");
    backing.checked_add(0x3b).context("ambient backing overflow")?;
    let mip = (mem.u8_at(wrapper + 0x12)? >> 1) & 15;
    let size = mem.u32_at(backing + 0x38)?;
    let extent = [(size & 0xffff) >> mip, (size >> 16) >> mip];
    let effect = mem.global_ptr(EFFECT)?;
    let technique = mem.u8_at(mem.global(TECHNIQUE))?;
    let view = |word, cell, level| -> Result<_> {
        Ok((mem.u16_at(mem.global(word))?, mem.global_ptr(cell)?, level))
    };
    // Pass record byte +5 selects the program at +1CD and +215. The
    // smaller passes shift before ceiling division, retaining zero groups.
    let groups = |shift: u32| {
        let [x, y] = extent.map(|n| groups_of_8(n.max(1) >> shift));
        [x, y, 1]
    };
    let dispatches = [
        Dispatch {
            site: 0x0642_61B6,
            pass: pass_row(mem, effect, technique, 19)?,
            groups: groups(0),
            reads: view(READ_ID, 0x0BE4_5B40, 0)?,
            writes: vec![
                view(0x0BE4_541C, 0x0BE4_5B18, 1)?,
                view(0x0BE4_541E, 0x0BE4_5B20, 2)?,
                view(0x0BE4_5420, 0x0BE4_5B28, 3)?,
                view(0x0BE4_5422, 0x0BE4_5B30, 4)?,
            ],
        },
        Dispatch {
            site: 0x0642_62AF,
            pass: pass_row(mem, effect, technique, 22)?,
            groups: groups(2),
            reads: view(READ_ID, 0x0BE4_5B58, 3)?,
            writes: vec![view(WRITE_ID, 0x0BE4_5B20, 2)?],
        },
        Dispatch {
            site: 0x0642_63A6,
            pass: pass_row(mem, effect, technique, 22)?,
            groups: groups(1),
            reads: view(READ_ID, 0x0BE4_5B50, 2)?,
            writes: vec![view(WRITE_ID, 0x0BE4_5B18, 1)?],
        },
    ];
    Ok(BankPlan { wrapper, backing, extent, dispatches })
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{pipeline_key::*, title_mem::FakeMemory};

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u64(m.g(WRAPPER), 0x10000)?;
        m.put_u64(0x10008, 0x20000)?;
        m.put_u8(0x10012, 0xe3)?;
        m.put_u32(0x20038, (71 << 16) | 131)?;
        m.put_u64(m.g(EFFECT), 0x30000)?;
        m.put_u8(m.g(TECHNIQUE), 7)?;
        m.put_u64(0x30000 + EFFECT_TECHNIQUE_WORDS, 0x40000)?;
        m.put_u32(0x40000 + 4 * 7, 3 << 15)?;
        m.put_u64(0x30000 + EFFECT_PASS_RECORDS, 0x50000)?;
        m.put_u64(0x30000 + EFFECT_PROGRAMS, 0x60000)?;
        for (offset, index) in [(0x1cd, 9u8), (0x215, 10)] {
            m.put_u8(0x50000 + 3 * 24 + offset, index)?;
            m.put_u64(0x60000 + 8 * usize::from(index), 0x70000 + u64::from(index))?;
        }
        m.write(m.g(READ_ID), &11u16.to_le_bytes())?;
        m.write(m.g(WRITE_ID), &12u16.to_le_bytes())?;
        for i in 0..4 {
            m.write(m.g(0x0BE4_541C + i * 2), &(20 + i as u16).to_le_bytes())?;
            m.put_u64(m.g(0x0BE4_5B18 + i * 8), 0x80000 + u64::from(i))?;
            m.put_u64(m.g(0x0BE4_5B40 + i * 8), 0x90000 + u64::from(i))?;
        }
        Ok(m)
    }

    #[test]
    fn selected_mip_and_pass_rows_drive_ordered_views() -> Result<()> {
        let bank = plan(&fixture()?)?;
        assert_eq!((bank.wrapper, bank.backing, bank.extent), (0x10000, 0x20000, [65, 35]));
        let [full, quarter, half] = bank.dispatches;
        assert_eq!((full.site, full.groups, full.pass.program), (0x064261B6, [9, 5, 1], 0x70009));
        assert_eq!(full.reads, (11, 0x90000, 0));
        assert_eq!(full.writes, [
            (20, 0x80000, 1), (21, 0x80001, 2), (22, 0x80002, 3), (23, 0x80003, 4),
        ]);
        assert_eq!((quarter.site, quarter.groups, quarter.pass.program), (0x064262AF, [2, 1, 1], 0x7000a));
        assert_eq!(quarter.reads, (11, 0x90003, 3));
        assert_eq!(quarter.writes, [(12, 0x80001, 2)]);
        assert_eq!((half.site, half.groups, half.pass), (0x064263A6, [4, 3, 1], quarter.pass));
        assert_eq!(half.reads, (11, 0x90002, 2));
        assert_eq!(half.writes, [(12, 0x80000, 1)]);
        Ok(())
    }

    #[test]
    fn reduction_keeps_zero_axes_and_requires_wrapper_and_backing() -> Result<()> {
        let mut m = fixture()?;
        m.put_u32(0x20038, (4 << 16) | 1)?;
        assert_eq!(plan(&m)?.dispatches.map(|d| d.groups), [[1, 1, 1], [0, 0, 1], [0, 1, 1]]);
        m.put_u64(0x10008, 0)?;
        assert!(plan(&m).is_err());
        m.put_u64(m.g(WRAPPER), 0)?;
        assert!(plan(&m).is_err());
        Ok(())
    }
}
