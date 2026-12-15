//! Row 88 (0643AA30, called at 036A51C6). Pure selection and store decisions
//! for the classifier's GPU feedback. The caller owns locking and publication.

/// 0643AA66..AA92 and 0643ABFA..AC33. Only a change of the 27-bit serial
/// on an initialized slot advances its lane. Keep the low nibble otherwise.
pub(super) fn select_lane(old: u32, serial: u32, flags: u8) -> (u32, usize) {
    let epoch = serial << 4;
    let lane = if old & 0x8000_0000 != 0 && (old ^ epoch) & 0x7fff_fff0 != 0 {
        let count = if flags & 8 != 0 { 1 } else { 3 };
        (old.wrapping_add(1) & 15) % count
    } else {
        old & 15
    };
    (epoch | lane | 0x8000_0000, lane as usize)
}

/// Optional stores leave the prior value untouched. The byte at aux+18C
/// is always written, including when the handle gate suppresses the mode.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct FeedbackUpdate {
    pub(super) owner_12c: Option<f32>,
    pub(super) aux_180: Option<u32>,
    pub(super) aux_18c: u8,
}

/// 0643AB48..8C and 0643AB9E. `threshold` is the prior aux+1B4[aux+18F].
/// Pass `None` only for a confirmed failed lock. An unavailable readback
/// implementation must be reported separately by the caller.
pub(super) fn update(
    sample: Option<f32>,
    threshold: f32,
    handle_active: bool,
    aux_188: u32,
    aux_1c1: u8,
) -> FeedbackUpdate {
    let (mode, bit) = match sample {
        Some(value) => {
            let delta = value - threshold;
            // VMINSS(1, delta) selects the second operand on unordered inputs.
            let min = if 1.0 < delta { 1.0 } else { delta };
            let mode = if delta < 0.0 || min == 0.0 { 1 } else { 4 };
            (mode, u8::from(value < 0.25))
        }
        None => (4, 1),
    };
    let write_mode = !handle_active || aux_188 == 5;
    FeedbackUpdate {
        owner_12c: sample,
        aux_180: write_mode.then_some(mode),
        aux_18c: if write_mode { bit & aux_1c1 } else { 0 },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unchanged_or_uninitialized_epoch_preserves_the_nibble() {
        assert_eq!(select_lane(0x8000_0042, 4, 8), (0x8000_0042, 2));
        assert_eq!(select_lane(0x8000_0042, 0x0800_0004, 0), (0x8000_0042, 2));
        assert_eq!(select_lane(0x0000_004e, 5, 0), (0x8000_005e, 14));
    }

    #[test]
    fn changed_epoch_wraps_the_nibble_before_lane_selection() {
        assert_eq!(select_lane(0x8000_0040, 5, 0), (0x8000_0051, 1));
        assert_eq!(select_lane(0x8000_0041, 5, 8), (0x8000_0050, 0));
        assert_eq!(select_lane(0x8000_0042, 5, 0), (0x8000_0050, 0));
        assert_eq!(select_lane(u32::MAX, 0, 0), (0x8000_0000, 0));
    }

    #[test]
    fn failed_lock_preserves_owner_sample_and_masks_the_default_bit() {
        assert_eq!(
            update(None, 0.5, false, 0, 0xff),
            FeedbackUpdate { owner_12c: None, aux_180: Some(4), aux_18c: 1 }
        );
        assert_eq!(update(None, 0.5, false, 0, 0xfe).aux_18c, 0);
    }

    #[test]
    fn active_handle_gates_aux_writes_but_preserves_the_sample() {
        assert_eq!(
            update(Some(0.125), 0.5, true, 4, 1),
            FeedbackUpdate { owner_12c: Some(0.125), aux_180: None, aux_18c: 0 }
        );
        assert_eq!(
            update(Some(0.125), 0.5, true, 5, 1),
            FeedbackUpdate { owner_12c: Some(0.125), aux_180: Some(1), aux_18c: 1 }
        );
    }

    #[test]
    fn mode_threshold_is_inclusive_and_quarter_threshold_is_strict() {
        for (sample, threshold, mode, bit) in [
            (0.25, 0.25, 1, 0),
            (0.25, 0.5, 1, 0),
            (0.125, 0.0, 4, 1),
            (-0.0, 0.0, 1, 1),
            (2.0, 0.0, 4, 0),
            (0.125, f32::NAN, 4, 1),
        ] {
            let result = update(Some(sample), threshold, false, 0, 1);
            assert_eq!((result.aux_180, result.aux_18c), (Some(mode), bit));
        }
    }

    #[test]
    fn unordered_sample_keeps_its_bits_and_fails_both_comparisons() {
        let nan = f32::from_bits(0x7fc0_1234);
        let result = update(Some(nan), 0.25, false, 0, 1);
        assert_eq!(result.owner_12c.unwrap().to_bits(), nan.to_bits());
        assert_eq!((result.aux_180, result.aux_18c), (Some(4), 0));
    }
}
