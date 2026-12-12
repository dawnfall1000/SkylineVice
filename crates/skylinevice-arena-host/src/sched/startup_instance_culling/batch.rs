//! CPU batch inputs for 024A01FE. Keep record identity in pair order and
//! lane numbering local to each (pass, technique) group.

use super::{Item, item_groups};
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::Result;

const PASS_OVERRIDE: u32 = 0x0BF6_EC42;
const TECHNIQUES: u32 = 0x0BF6_EC50;
const CAPACITIES: u32 = 0x09C8_9660;

pub(crate) struct Prepared {
    pub(crate) phase: u32,
    pub(crate) work: usize,
    pub(crate) table: usize,
    pub(crate) rows: Vec<u32>,
    pub(crate) groups: Vec<Group>,
    pub(crate) records: Vec<Record>,
    pub(crate) capacity: u32,
    pub(crate) argument_rows: u32,
    pub(crate) map_bytes: u32,
    pub(crate) selection_clear_words: u32,
    pub(crate) dispatch_setup: bool,
    pub(crate) schedule: Option<super::schedule::Schedule>,
    pub(crate) inputs: Option<super::inputs::Inputs>,
    pub(crate) phase_inputs: Option<super::phase_inputs::PhaseInputs>,
    pub(crate) mesh_lists: Option<super::mesh_lists::MeshLists>,
    pub(crate) mesh_views: Vec<Option<sv_prim::startup_prim_misc::InitializedView>>,
}

pub(crate) struct Group {
    pub(crate) pass: u32,
    pub(crate) technique: u8,
    pub(crate) items: Vec<Item>,
}

pub(crate) struct Record {
    pub(crate) owner: usize,
    pub(crate) source: usize,
    pub(crate) payload: usize,
    pub(crate) engine_record: usize,
    pub(crate) kind: u8,
    pub(crate) first_lane: u32,
}

pub(crate) fn prepare(mem: &dyn TitleMemory, phase_object: usize) -> Result<Option<Prepared>> {
    prepare_with(mem, phase_object, super::row_map::append)
}

fn prepare_with(
    mem: &dyn TitleMemory,
    phase_object: usize,
    mut append: impl FnMut(&dyn TitleMemory, u32, u8, usize, u32, &mut Vec<u32>) -> Result<()>,
) -> Result<Option<Prepared>> {
    let phase = mem.u32_at(phase_object + 8)?;
    let work = mem.u64_at(phase_object + 0x760)? as usize;
    let count = mem.u16_at(work + 0x196)?;
    if count == 0 {
        return Ok(None);
    }

    let table = mem.u64_at(work + 0x158)? as usize;
    let pairs = mem.u64_at(work + 0x160)? as usize;
    let capacity = if mem.u32_at(table + 0x20)? != 0 {
        let index = mem.u32_at(table + 4)? as usize;
        mem.u32_at(mem.global(CAPACITIES) + 4 * index)?
    } else {
        0
    };
    let mut batch = Prepared {
        phase,
        work,
        table,
        capacity,
        argument_rows: mem.u32_at(table + 0x1c)?,
        map_bytes: mem.u32_at(table + 0x70)?,
        // Both queues (024A0F71, 024A3436) select pass 10 for a live 32-byte setup record.
        dispatch_setup: mem.u64_at(table + 0x58)? != 0,
        // Both 024A0420 branches pass this scalar to meshlet_culling pass 11.
        selection_clear_words: if mem.u64_at(table + 0x50)? != 0 {
            mem.u32_at(table + 0x30)? >> 4
        } else {
            0
        },
        rows: Vec::new(),
        groups: Vec::new(),
        records: Vec::new(),
        schedule: None,
        inputs: None,
        phase_inputs: None,
        mesh_lists: None,
        mesh_views: Vec::new(),
    };

    for i in 0..usize::from(count) {
        let pair = pairs + i * 16;
        let payload = mem.u64_at(pair + 8)? as usize;
        if payload == 0 {
            continue;
        }
        let owner = mem.u64_at(pair)? as usize;
        let source = mem.u64_at(owner)? as usize;
        let flags = mem.u8_at(source + 0x88)?;
        let mode = mem.u8_at(owner + 0xa4)?;
        let base = mem.u32_at(owner + 0x74)?;
        // 024A1038..1061: row mapping is independent of later dispatch admission.
        if mode & 8 != 0 {
            append(mem, phase, flags, payload, base, &mut batch.rows)?;
        }
        if flags & 2 == 0 {
            continue;
        }
        let control = mem.u32_at(owner + 0xa0)?;
        if control & 0x40_0000 == 0 {
            continue;
        }
        let kind = mem.u8_at(mem.u64_at(owner + 8)? as usize + 8)?;
        if kind > 4 {
            continue;
        }

        // 024A1402..1443: the optional resource overrides both earlier choices.
        let mut pass = if flags & 4 != 0 {
            2
        } else if matches!(phase, 18 | 86) {
            3
        } else {
            0
        };
        if mode & 1 != 0 {
            pass = 1;
        }
        let k = (control >> 20) & 3;
        if k != 0 && mem.u16_at(mem.global(PASS_OVERRIDE))? != 0 && mem.u64_at(owner + 0x18)? != 0 {
            pass = 4 + u32::from(k == 2);
        }
        let technique = mem.u8_at(mem.global(TECHNIQUES) + usize::from(kind))?;
        let index = batch
            .groups
            .iter()
            .position(|g| (g.pass, g.technique) == (pass, technique))
            .unwrap_or_else(|| {
                batch.groups.push(Group {
                    pass,
                    technique,
                    items: Vec::new(),
                });
                batch.groups.len() - 1
            });
        let items = &mut batch.groups[index].items;
        let first_lane = items.last().map_or(0, |previous| {
            let start = batch.records[previous.record_index as usize].first_lane;
            start.wrapping_add(item_groups(previous.source_count).wrapping_mul(64))
        });
        items.push(Item {
            record_index: batch.records.len() as u32,
            source_count: mem.u32_at(source + 8)?,
            capacity_charge: mem.u32_at(owner + 0x94)?,
            range_start: base,
            range_len: mem.u32_at(owner + 0x50)?,
        });
        batch.records.push(Record {
            owner,
            source,
            payload,
            kind,
            first_lane,
            engine_record: mem.u64_at(owner + 0x60)? as usize,
        });
    }
    Ok(Some(batch))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const PHASE: usize = 0x10000;
    const WORK: usize = 0x20000;
    const TABLE: usize = 0x30000;
    const PAIRS: usize = 0x40000;

    fn fixture(count: u16) -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u32(PHASE + 8, 18)?;
        m.put_u64(PHASE + 0x760, WORK as u64)?;
        m.write(WORK + 0x196, &count.to_le_bytes())?;
        m.put_u64(WORK + 0x158, TABLE as u64)?;
        m.put_u64(WORK + 0x160, PAIRS as u64)?;
        m.put_u32(TABLE + 4, 3)?;
        m.put_u32(TABLE + 0x1c, 81)?;
        m.put_u32(TABLE + 0x70, 324)?;
        m.put_u32(m.g(CAPACITIES) + 12, 1234)?;
        m.write(m.g(TECHNIQUES), &[7, 8, 7, 9, 10])?;
        Ok(m)
    }

    fn pair(m: &mut FakeMemory, i: usize, flags: u8, mode: u8, kind: u8, k: u32) -> Result<usize> {
        let owner = 0x50000 + 0x1000 * i;
        let source = owner + 0x100;
        m.put_u64(PAIRS + 16 * i, owner as u64)?;
        m.put_u64(PAIRS + 16 * i + 8, (owner + 0x300) as u64)?;
        m.put_u64(owner, source as u64)?;
        m.put_u64(owner + 8, (owner + 0x200) as u64)?;
        m.put_u8(owner + 0x208, kind)?;
        m.put_u32(owner + 0xa0, 0x40_0000 | (k << 20))?;
        m.put_u8(owner + 0xa4, mode)?;
        m.put_u32(owner + 0x74, 44 + i as u32)?;
        m.put_u32(owner + 0x50, 12)?;
        m.put_u32(owner + 0x94, 24)?;
        m.put_u64(owner + 0x60, (owner + 0x400) as u64)?;
        m.put_u8(source + 0x88, flags)?;
        m.put_u32(source + 8, 65)?;
        Ok(owner)
    }

    #[test]
    fn dispatch_setup_depends_only_on_the_full_record_pointer() -> Result<()> {
        let mut m = fixture(1)?;
        assert!(!prepare(&m, PHASE)?.unwrap().dispatch_setup);
        m.put_u64(TABLE + 0x58, 0x1_0000_0000)?;
        assert!(prepare(&m, PHASE)?.unwrap().dispatch_setup);
        m.put_u64(TABLE + 0x58, 0)?;
        m.put_u64(TABLE + 0x50, 0x1_0000_0000)?;
        m.put_u32(TABLE + 0x30, 16)?;
        let batch = prepare(&m, PHASE)?.unwrap();
        assert!(!batch.dispatch_setup);
        assert_eq!(batch.selection_clear_words, 1);
        Ok(())
    }

    #[test]
    fn selection_clear_uses_only_complete_rows_with_a_target() -> Result<()> {
        let mut m = fixture(1)?;
        m.put_u32(TABLE + 0x30, 0x41f)?;
        assert_eq!(prepare(&m, PHASE)?.unwrap().selection_clear_words, 0);
        m.put_u64(TABLE + 0x50, 0x1_0000_0000)?;
        assert_eq!(prepare(&m, PHASE)?.unwrap().selection_clear_words, 65);
        m.put_u32(TABLE + 0x30, 15)?;
        assert_eq!(prepare(&m, PHASE)?.unwrap().selection_clear_words, 0);
        Ok(())
    }

    #[test]
    fn rows_precede_record_gates() -> Result<()> {
        let mut m = fixture(0)?;
        assert!(prepare(&m, PHASE)?.is_none());
        m = fixture(4)?;
        let owner = pair(&mut m, 0, 4, 8, 0, 0)?;
        let disabled = pair(&mut m, 1, 2, 0, 0, 0)?;
        m.put_u32(disabled + 0xa0, 0)?;
        pair(&mut m, 2, 2, 0, 5, 0)?;
        pair(&mut m, 3, 2, 8, 0, 0)?;
        m.put_u64(PAIRS + 3 * 16 + 8, 0)?;
        let batch = prepare_with(&m, PHASE, |_, phase, flags, payload, base, rows| {
            assert_eq!((phase, flags, payload, base), (18, 4, owner + 0x300, 44));
            rows.push(base);
            Ok(())
        })?
        .unwrap();
        assert_eq!(batch.rows, [44]);
        assert!(batch.records.is_empty() && batch.groups.is_empty());
        assert_eq!(batch.capacity, 0);
        Ok(())
    }

    #[test]
    fn pass_priority_and_group_local_lanes() -> Result<()> {
        let mut m = fixture(8)?;
        m.put_u32(TABLE + 0x20, 1)?;
        m.put_u8(m.g(PASS_OVERRIDE), 1)?;
        pair(&mut m, 0, 2, 0, 0, 0)?;
        pair(&mut m, 1, 6, 0, 0, 0)?;
        let owner = pair(&mut m, 2, 2, 0, 2, 0)?;
        m.put_u32(owner + 0x108, (1 << 30) + 1)?;
        pair(&mut m, 3, 6, 1, 0, 1)?;
        for (i, k) in [(4, 1), (5, 2)] {
            let owner = pair(&mut m, i, 6, 1, 0, k)?;
            m.put_u64(owner + 0x18, 1)?;
        }
        pair(&mut m, 6, 2, 0, 1, 0)?;
        pair(&mut m, 7, 2, 0, 0, 0)?;
        let batch = prepare(&m, PHASE)?.unwrap();
        assert_eq!((batch.phase, batch.work, batch.table), (18, WORK, TABLE));
        assert_eq!(
            (batch.capacity, batch.argument_rows, batch.map_bytes),
            (1234, 81, 324)
        );
        let keys: Vec<_> = batch.groups.iter().map(|g| (g.pass, g.technique)).collect();
        assert_eq!(keys, [(3, 7), (2, 7), (1, 7), (4, 7), (5, 7), (3, 8)]);
        let items = &batch.groups[0].items;
        assert_eq!(
            items.iter().map(|i| i.record_index).collect::<Vec<_>>(),
            [0, 2, 7]
        );
        assert_eq!(
            (
                items[1].capacity_charge,
                items[1].range_start,
                items[1].range_len
            ),
            (24, 46, 12)
        );
        let r = &batch.records[2];
        assert_eq!(
            (r.owner, r.source, r.payload, r.engine_record, r.kind),
            (owner, owner + 0x100, owner + 0x300, owner + 0x400, 2)
        );
        assert_eq!(r.first_lane, 128);
        assert_eq!(batch.records[6].first_lane, 0);
        assert_eq!(batch.records[7].first_lane, 128 + (1 << 30));
        m.put_u32(PHASE + 8, 86)?;
        assert_eq!(prepare(&m, PHASE)?.unwrap().groups[0].pass, 3);
        m.put_u32(PHASE + 8, 1)?;
        assert_eq!(prepare(&m, PHASE)?.unwrap().groups[0].pass, 0);
        Ok(())
    }
}
