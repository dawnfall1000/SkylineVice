//! Verified CPU portion of the scheduled InstanceCulling batch. No guest
//! detour until the GPU buffer/texture contracts and completion are recovered.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Variant {
    Prop,
    Slod,
}

impl Variant {
    pub(crate) const WORKGROUP: [u32; 3] = [64, 1, 1];

    /// Admit only the exact identified pass-0 keys, not other variants of
    /// the same technique or an equal pass ordinal from another technique.
    pub(crate) fn from_stage(technique: u8, variation: u32, key: u64) -> Option<Self> {
        match (technique, variation, key) {
            (0, 0, 0xb1cb6dc5cf83a872) => Some(Self::Prop),
            (3, 0, 0x1d63f69627d8044a) => Some(Self::Slod),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Item {
    /// A native index into the batch's item table; never an AGC-relative VA.
    pub(crate) record_index: u32,
    /// `source+8`, copied to record+0x40 at 024A17D3.
    pub(crate) source_count: u32,
    /// item+0x94, added to state+8 at 024A2468 before the capacity gate.
    pub(crate) capacity_charge: u32,
    /// item+0x74 and item+0x50, reduced at 024A247E..024A24AB.
    pub(crate) range_start: u32,
    pub(crate) range_len: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Accumulators {
    pub(crate) charged: u32,
    pub(crate) min_start: u32,
    pub(crate) max_end: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Segment {
    pub(crate) variant: Variant,
    pub(crate) consumed: usize,
    pub(crate) state: Accumulators,
    /// A segment that consumed records but generated no groups does not
    /// dispatch or advance the scalar passed to the next dispatch.
    pub(crate) dispatch: Option<Dispatch>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Dispatch {
    pub(crate) groups: [u32; 3],
    pub(crate) first_lane: u32,
    pub(crate) next_lane: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PlanError {
    InvalidCapacity,
    Overflow,
    WorkListTooSmall,
}

// 024A24B3 converts the zero-extended dword to f32, then the retail scale
// at 09C7D530 is exactly 1/64. Round toward +infinity, not integral div_ceil:
// as an example, source_count=2^30+1 rounds down upon conversion to f32.
fn item_groups(source_count: u32) -> u32 {
    ((source_count as f32) * (1.0 / 64.0)).ceil() as u32
}

/// Plan one contiguous stock segment at 024A2439..024A26A9. The first
/// item exceeding the charge limit stays unconsumed. The engine's refill/
/// subsequent passes are separate and must not be inferred from this result.
/// The caller supplies already-owned storage for the native index list.
/// An error leaves that list untouched.
pub(crate) fn plan_segment(
    variant: Variant,
    items: &[Item],
    mut state: Accumulators,
    capacity: u32,
    first_lane: u32,
    work_list: &mut [u32],
) -> Result<Segment, PlanError> {
    if state.charged > capacity {
        return Err(PlanError::InvalidCapacity);
    }
    let mut consumed = 0;
    let mut groups = 0u32;
    for item in items {
        let charged = state
            .charged
            .checked_add(item.capacity_charge)
            .ok_or(PlanError::Overflow)?;
        if charged > capacity {
            break;
        }
        let end = item
            .range_start
            .checked_add(item.range_len)
            .ok_or(PlanError::Overflow)?;
        groups = groups
            .checked_add(item_groups(item.source_count))
            .ok_or(PlanError::Overflow)?;
        state = Accumulators {
            charged,
            min_start: state.min_start.min(item.range_start),
            max_end: state.max_end.max(end),
        };
        consumed += 1;
    }
    let next_lane = groups
        .checked_mul(Variant::WORKGROUP[0])
        .and_then(|lanes| first_lane.checked_add(lanes))
        .ok_or(PlanError::Overflow)?;
    let dest = work_list
        .get_mut(..groups as usize)
        .ok_or(PlanError::WorkListTooSmall)?;
    let mut at = 0;
    for item in &items[..consumed] {
        let end = at + item_groups(item.source_count) as usize;
        dest[at..end].fill(item.record_index);
        at = end;
    }
    Ok(Segment {
        variant,
        consumed,
        state,
        dispatch: (groups != 0).then_some(Dispatch {
            groups: [groups, 1, 1],
            first_lane,
            next_lane,
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const INITIAL: Accumulators = Accumulators {
        charged: 2,
        min_start: u32::MAX,
        max_end: 0,
    };

    fn item(index: u32, count: u32, charge: u32, start: u32, len: u32) -> Item {
        Item {
            record_index: index,
            source_count: count,
            capacity_charge: charge,
            range_start: start,
            range_len: len,
        }
    }

    #[test]
    fn exact_stage_identity_does_not_alias_pass_zero_or_other_variations() {
        let prop = 0xb1cb6dc5cf83a872;
        let slod = 0x1d63f69627d8044a;
        assert_eq!(Variant::from_stage(0, 0, prop), Some(Variant::Prop));
        assert_eq!(Variant::from_stage(3, 0, slod), Some(Variant::Slod));
        assert_eq!(Variant::from_stage(0, 0, slod), None);
        assert_eq!(Variant::from_stage(3, 1, slod), None);
    }

    #[test]
    fn dispatch_groups_count_list_entries_without_rounding_again() {
        let mut work = [99; 5];
        let s = plan_segment(
            Variant::Prop,
            &[
                item(7, 65, 3, 30, 2),
                item(8, 0, 1, 20, 1),
                item(4, 64, 2, 60, 2),
                item(5, 64, 1, 80, 2),
                item(3, 64, 0, 10, 2),
            ],
            INITIAL,
            8,
            128,
            &mut work,
        )
        .unwrap();
        assert_eq!(s.consumed, 3);
        assert_eq!(
            s.state,
            Accumulators {
                charged: 8,
                min_start: 20,
                max_end: 62
            }
        );
        assert_eq!(
            s.dispatch,
            Some(Dispatch {
                groups: [3, 1, 1],
                first_lane: 128,
                next_lane: 320
            })
        );
        assert_eq!(work, [7, 7, 4, 99, 99]);
        assert_eq!(item_groups((1 << 30) + 1), 1 << 24);
    }

    #[test]
    fn empty_is_not_a_dispatch_and_refusals_do_not_publish() {
        let mut work = [99; 2];
        let s = plan_segment(
            Variant::Slod,
            &[item(4, 0, 1, 5, 1)],
            INITIAL,
            3,
            1,
            &mut work,
        )
        .unwrap();
        assert_eq!(s.consumed, 1);
        assert_eq!(s.dispatch, None);
        assert_eq!(
            plan_segment(
                Variant::Slod,
                &[item(4, 129, 1, 5, 1)],
                INITIAL,
                3,
                1,
                &mut work
            ),
            Err(PlanError::WorkListTooSmall)
        );
        assert_eq!(
            plan_segment(
                Variant::Slod,
                &[item(4, 1, 1, 5, 1)],
                INITIAL,
                3,
                u32::MAX,
                &mut work
            ),
            Err(PlanError::Overflow)
        );
        assert_eq!(work, [99; 2]);
    }
}
