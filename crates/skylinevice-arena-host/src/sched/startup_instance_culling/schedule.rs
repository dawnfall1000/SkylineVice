//! Native index lists and capacity flush boundaries for 024A0420.
//! Dispatch ownership and the actual flush operations remain with the recorder.

use super::{Accumulators, Segment, Variant, batch::Prepared, item_groups, plan_segment};
use anyhow::{Context, Result, anyhow, ensure};

pub(crate) struct Schedule {
    pub(crate) indices: Vec<u32>,
    pub(crate) segments: Vec<ScheduledSegment>,
}

pub(crate) struct ScheduledSegment {
    pub(crate) group_index: usize,
    pub(crate) stage_ordinal: u32,
    /// Offset in native u32 record indices, not bytes or guest addresses.
    pub(crate) index_offset: usize,
    pub(crate) segment: Segment,
    pub(crate) flush_after: bool,
}

const INITIAL: Accumulators = Accumulators {
    charged: 0,
    min_start: u32::MAX,
    max_end: 0,
};

pub(crate) fn build(
    batch: &Prepared,
    mut resolve: impl FnMut(u8, u32) -> Result<(u32, u64)>,
) -> Result<Schedule> {
    let mut indices = Vec::new();
    let mut segments = Vec::new();
    let mut state = INITIAL;

    // 024A1A2E fills the first free slot. The forward scans at 024A2159
    // and 024A279A therefore use first-seen order for our seven distinct
    // keys on a fresh table, below the first resize at 13 entries.
    for (group_index, group) in batch.groups.iter().enumerate() {
        let mut pending = group.items.as_slice();
        if pending.is_empty() {
            continue;
        }
        let (stage_ordinal, key) = resolve(group.technique, group.pass)
            .with_context(|| format!("instance culling group {group_index}"))?;
        let variant = Variant::from_stage(group.technique, group.pass, key)
            .with_context(|| format!("unplanned instance culling technique {} pass {} CS {stage_ordinal} key {key:#018x}", group.technique, group.pass))?;

        // Size the index storage once per group. Reject lane wrap or an
        // individually impossible charge before allocating or retrying.
        let mut entries = 0u32;
        for item in pending {
            ensure!(
                item.capacity_charge <= batch.capacity,
                "instance culling record {} charge {} exceeds capacity {}",
                item.record_index,
                item.capacity_charge,
                batch.capacity
            );
            entries = entries
                .checked_add(item_groups(item.source_count))
                .context("instance culling group count overflow")?;
        }
        entries
            .checked_mul(Variant::WORKGROUP[0])
            .context("instance culling lane overflow")?;
        let mut offset = indices.len();
        let end = offset
            .checked_add(entries as usize)
            .context("instance culling list overflow")?;
        indices.try_reserve(entries as usize)?;
        indices.resize(end, 0);

        // 024A2358 resets lanes per group. Charges and the covered range
        // continue across group boundaries until a flush.
        let mut first_lane = 0;
        while !pending.is_empty() {
            let segment = plan_segment(
                variant,
                pending,
                state,
                batch.capacity,
                first_lane,
                &mut indices[offset..],
            )
            .map_err(|err| {
                anyhow!("instance culling group {group_index} at lane {first_lane}: {err:?}")
            })?;
            ensure!(
                segment.consumed != 0 || state.charged != 0,
                "instance culling group {group_index} cannot advance with empty capacity state"
            );
            pending = &pending[segment.consumed..];
            let flush_after = !pending.is_empty();
            segments.try_reserve(1)?;
            segments.push(ScheduledSegment {
                group_index,
                stage_ordinal,
                index_offset: offset,
                segment,
                flush_after,
            });
            if let Some(dispatch) = segment.dispatch {
                first_lane = dispatch.next_lane;
                offset += dispatch.groups[0] as usize;
            }
            // 024A246F stops before the first over-budget item. Even a
            // zero-consumption segment can flush the preceding group's state.
            // 0634E739/0634F158 reset shared state before retry at 024A2439.
            state = if flush_after { INITIAL } else { segment.state };
        }
    }
    if let Some(last) = segments.last_mut() {
        last.flush_after = true; // 024A287C
    }
    Ok(Schedule { indices, segments })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sched::startup_instance_culling::{Item, batch::Group};

    fn fixture(capacity: u32, groups: Vec<Group>) -> Prepared {
        Prepared {
            phase: 0,
            work: 0,
            table: 0,
            rows: vec![],
            groups,
            records: vec![],
            capacity,
            argument_rows: 0,
            map_bytes: 0,
            selection_clear_words: 0,
            dispatch_setup: false,
            schedule: None,
            inputs: None,
            phase_inputs: None,
            mesh_lists: None,
            mesh_views: Vec::new(),
        }
    }

    fn group(technique: u8, rows: &[(u32, u32, u32)]) -> Group {
        Group {
            technique,
            pass: 0,
            items: rows
                .iter()
                .map(|&(record_index, source_count, capacity_charge)| Item {
                    record_index,
                    source_count,
                    capacity_charge,
                    range_start: record_index * 10,
                    range_len: 4,
                })
                .collect(),
        }
    }

    fn resolve(technique: u8, pass: u32) -> Result<(u32, u64)> {
        assert_eq!(pass, 0);
        Ok(match technique {
            0 => (12, 0xb1cb6dc5cf83a872),
            3 => (13, 0x1d63f69627d8044a),
            _ => unreachable!(),
        })
    }

    #[test]
    fn charge_and_range_carry_but_lanes_restart_per_group() -> Result<()> {
        let batch = fixture(
            6,
            vec![group(3, &[(3, 65, 2)]), group(0, &[(1, 64, 4), (2, 1, 1)])],
        );
        let schedule = build(&batch, resolve)?;
        assert_eq!(schedule.indices, [3, 3, 1, 2]);
        let [a, b, c] = schedule.segments.as_slice() else {
            panic!("expected three segments")
        };
        assert_eq!((a.group_index, a.stage_ordinal, a.index_offset), (0, 13, 0));
        assert_eq!((b.group_index, b.stage_ordinal, b.index_offset), (1, 12, 2));
        assert_eq!(
            b.segment.state,
            Accumulators {
                charged: 6,
                min_start: 10,
                max_end: 34
            }
        );
        assert_eq!(b.segment.dispatch.unwrap().first_lane, 0);
        assert_eq!(c.index_offset, 3);
        assert_eq!(c.segment.dispatch.unwrap().first_lane, 64);
        assert_eq!(
            c.segment.state,
            Accumulators {
                charged: 1,
                min_start: 20,
                max_end: 24
            }
        );
        assert!(!a.flush_after && b.flush_after && c.flush_after);
        Ok(())
    }

    #[test]
    fn first_item_can_require_empty_flush_before_retry() -> Result<()> {
        let batch = fixture(3, vec![group(0, &[(0, 64, 3)]), group(3, &[(1, 65, 1)])]);
        let schedule = build(&batch, resolve)?;
        let [a, b, c] = schedule.segments.as_slice() else {
            panic!("missing empty flush")
        };
        assert_eq!(schedule.indices, [0, 1, 1]);
        assert_eq!(b.segment.consumed, 0);
        assert_eq!(b.segment.dispatch, None);
        assert_eq!(b.segment.state, a.segment.state);
        assert_eq!((b.group_index, b.index_offset, c.index_offset), (1, 1, 1));
        assert_eq!(c.segment.dispatch.unwrap().first_lane, 0);
        assert!(!a.flush_after && b.flush_after && c.flush_after);
        Ok(())
    }

    #[test]
    fn zero_capacity_allows_zero_charge() -> Result<()> {
        let batch = fixture(0, vec![group(0, &[(0, 0, 0), (1, 1, 0)])]);
        let schedule = build(&batch, resolve)?;
        assert_eq!(schedule.indices, [1]);
        assert_eq!(schedule.segments.len(), 1);
        assert_eq!(schedule.segments[0].segment.consumed, 2);
        assert!(schedule.segments[0].flush_after);
        Ok(())
    }

    #[test]
    fn oversized_charge_and_lane_overflow_are_unplannable() {
        assert!(build(&fixture(1, vec![group(0, &[(0, 1, 2)])]), resolve).is_err());
        assert!(build(&fixture(0, vec![group(0, &[(0, u32::MAX, 0)])]), resolve).is_err());
    }
}
