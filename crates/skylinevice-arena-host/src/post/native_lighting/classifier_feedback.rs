//! Row 88 (0643AA30, called at 036A51C6). Pure selection and store decisions
//! for the classifier's GPU feedback. The caller owns locking and publication.
use super::title::{Addr, TitleRead};
use anyhow::{Context, Result, ensure};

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

/// Proposed ring changes only. A successful cursor selection is not evidence
/// of GPU completion. Keep a selected null root distinguishable from no lock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct FeedbackPlan {
    pub(super) shell: u64,
    pub(super) flags: u32,
    pub(super) rotated: u32,
    pub(super) write_lane: usize,
    pub(super) stamp: u32,
    pub(super) cursor: u32,
    pub(super) locked: bool,
    pub(super) read_root: Option<u64>,
    pub(super) write_view: u64,
}

fn field(base: u64, offset: u64, size: u64) -> Result<Addr> {
    ensure!(base != 0, "null classifier feedback base");
    let at = base.checked_add(offset).context("classifier feedback address overflow")?;
    at.checked_add(size - 1).context("classifier feedback span overflow")?;
    Ok(Addr::Ptr(at))
}

pub(super) fn plan(
    t: &dyn TitleRead,
    owner: u64,
    epoch: u32,
    serial: u32,
    secondary: bool,
) -> Result<FeedbackPlan> {
    let shell = t.u64(field(owner, 0xb0, 8)?)?;
    ensure!(shell != 0, "missing classifier feedback ring");
    let word = |offset| t.u32(field(shell, offset, 4)?);
    let flags = word(0x54)?;
    ensure!(flags & 8 == 0, "single-slot classifier feedback requires a GPU wait");
    let mut stamps = [word(0x40)?, word(0x44)?, word(0x48)?];
    let cursor = word(0x4c)?;
    let (rotated, write_lane) = select_lane(word(0x50)?, epoch, flags as u8);
    ensure!(write_lane < stamps.len(), "invalid classifier feedback write lane {write_lane}");

    // 0643AA30 stamps the destination before 0133CA50 selects the CPU
    // cursor. Never let a previous stamp make this frame's write look old.
    let stamp = serial.wrapping_mul(2) | 1;
    stamps[write_lane] = stamp;
    let (cursor, locked) = crate::native_terrain_vt::lock_cursor(stamps, cursor, flags, serial, secondary)?;
    let read_root = if locked {
        Some(t.u64(field(shell, 8 * u64::from(cursor % 3), 8)?)?)
    } else {
        None
    };
    // 0643BEE0 indexes the separate write views by the rotated lane.
    let write_view = t.u64(field(shell, 0x58 + 8 * write_lane as u64, 8)?)?;
    Ok(FeedbackPlan { shell, flags, rotated, write_lane, stamp, cursor, locked, read_root, write_view })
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
    use super::super::title::fake::FakeTitle;

    const OWNER: u64 = 0x10000;
    const SHELL: u64 = 0x20000;

    fn ring(stamps: [u32; 3], cursor: u32, old: u32, flags: u32) -> FakeTitle {
        let mut t = FakeTitle::default();
        t.put_u64(Addr::Ptr(OWNER + 0xb0), SHELL);
        for (i, value) in stamps.into_iter().chain([cursor, old, flags]).enumerate() {
            t.put_u32(Addr::Ptr(SHELL + 0x40 + 4 * i as u64), value);
        }
        t
    }

    #[test]
    fn fresh_stamp_guards_the_lock_without_touching_a_read_root() -> Result<()> {
        let mut t = ring([15, 0, 0], 0, 0x8000_0042, 0);
        t.put_u64(Addr::Ptr(SHELL + 0x58), 0);
        let p = plan(&t, OWNER, 5, 10, false)?;
        assert_eq!((p.rotated, p.write_lane, p.stamp), (0x8000_0050, 0, 21));
        assert_eq!((p.locked, p.cursor, p.read_root, p.write_view), (false, 0, None, 0));
        assert_eq!(t.u32(Addr::Ptr(SHELL + 0x40))?, 15);
        assert_eq!(t.u32(Addr::Ptr(SHELL + 0x50))?, 0x8000_0042);
        assert_eq!(plan(&t, OWNER, 5, 0x8000_000a, false)?.stamp, 21);
        Ok(())
    }

    #[test]
    fn worker_age_selects_prior_root_independently_of_write_view() -> Result<()> {
        let mut t = ring([15, 17, 0], 3, 0x8000_0041, 0);
        t.put_u64(Addr::Ptr(SHELL), 0);
        t.put_u64(Addr::Ptr(SHELL + 8), 0x40000);
        t.put_u64(Addr::Ptr(SHELL + 0x68), 0x50000);
        let primary = plan(&t, OWNER, 5, 10, false)?;
        assert_eq!((primary.cursor, primary.locked, primary.read_root), (3, true, Some(0)));
        let worker = plan(&t, OWNER, 5, 10, true)?;
        assert_eq!((worker.cursor, worker.locked, worker.read_root), (4, true, Some(0x40000)));
        assert_eq!((worker.write_lane, worker.write_view), (2, 0x50000));
        assert_eq!(t.u32(Addr::Ptr(SHELL + 0x4c))?, 3);
        Ok(())
    }

    #[test]
    fn rejects_bad_lanes_single_slot_and_unaddressable_ring_fields() {
        for (old, flags, reason) in [(3, 0, "write lane"), (0, 8, "GPU wait")] {
            let t = ring([0; 3], 0, old, flags);
            assert!(plan(&t, OWNER, 5, 10, false).unwrap_err().to_string().contains(reason));
        }
        let mut t = FakeTitle::default();
        for owner in [u64::MAX, u64::MAX - 0xb0] {
            assert!(plan(&t, owner, 5, 10, false).unwrap_err().to_string().contains("overflow"));
        }
        t.put_u64(Addr::Ptr(OWNER + 0xb0), u64::MAX - 0x54);
        assert!(plan(&t, OWNER, 5, 10, false).unwrap_err().to_string().contains("overflow"));
        t.put_u64(Addr::Ptr(OWNER + 0xb0), 0);
        assert!(plan(&t, OWNER, 5, 10, false).is_err());
    }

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
