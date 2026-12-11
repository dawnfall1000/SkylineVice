//! Authored, not yet executed. Included from `worklists.rs`.

use super::*;

fn light(z0: f32, z1: f32) -> SortedLight {
    SortedLight {
        z_minus_r: z0,
        z_plus_r: z1,
        flags124: 0,
        scalar338: 0.0,
        byte3c2: 0,
        key: 0,
        engine_slot: -1,
        override_p: false,
        flags128: 0,
        aux_word: 0,
    }
}

fn keyed(key: u64, p: bool) -> SortedLight {
    SortedLight {
        key,
        override_p: p,
        ..light(0.0, 0.0)
    }
}

fn input(m: f32, lights: &[SortedLight]) -> SortedWorklistInput<'_> {
    SortedWorklistInput {
        max_z_plus_r: m,
        lights,
    }
}

fn low(b: &[u8; BINS_COPY_BYTES], bin: usize) -> u16 {
    u16::from_le_bytes([b[bin * 4], b[bin * 4 + 1]])
}

fn high(b: &[u8; BINS_COPY_BYTES], bin: usize) -> u16 {
    u16::from_le_bytes([b[bin * 4 + 2], b[bin * 4 + 3]])
}

fn footer(b: &[u8; BINS_COPY_BYTES]) -> u16 {
    u16::from_le_bytes([b[0x1000], b[0x1001]])
}

#[test]
fn bins_length_is_exactly_0x1002() {
    let bins = build_depth_bins(&input(1.0, &[])).unwrap();
    assert_eq!(bins.len(), 0x1002);
    assert_eq!(BINS_COPY_BYTES, 0x1002);
    assert_eq!(BINS_FOOTER_OFFSET, 0x1000);
}

#[test]
fn empty_list_publishes_init_bins_and_footer() {
    let bins = build_depth_bins(&input(1024.0, &[])).unwrap();
    for b in 0..DEPTH_BIN_COUNT {
        assert_eq!(low(&bins, b), 384);
        assert_eq!(high(&bins, b), 0);
    }
    assert_eq!(footer(&bins), 0x6400);
}

#[test]
fn bins_inclusive_ranges_and_ordinals() {
    // M = 1024 -> inv exact, bin(x) == trunc(x) for 0 <= x < 1024.
    let lights = [light(10.0, 20.0), light(15.0, 30.0)];
    let bins = build_depth_bins(&input(1024.0, &lights)).unwrap();
    assert_eq!((low(&bins, 9), high(&bins, 9)), (384, 0));
    assert_eq!((low(&bins, 10), high(&bins, 10)), (0, 0));
    assert_eq!((low(&bins, 14), high(&bins, 14)), (0, 0));
    assert_eq!((low(&bins, 15), high(&bins, 15)), (0, 1));
    assert_eq!((low(&bins, 20), high(&bins, 20)), (0, 1)); // inclusive upper
    assert_eq!((low(&bins, 21), high(&bins, 21)), (1, 1));
    assert_eq!((low(&bins, 30), high(&bins, 30)), (1, 1)); // inclusive upper
    assert_eq!((low(&bins, 31), high(&bins, 31)), (384, 0));
}

#[test]
fn bin_clamps() {
    assert_eq!(depth_bin(0.5, 1.0), 512);
    assert_eq!(depth_bin(1.0, 1.0), 1023);
    assert_eq!(depth_bin(2.0, 1.0), 1023);
    assert_eq!(depth_bin(0.0, 1.0), 0);
    assert_eq!(depth_bin(-3.0, 1.0), 0);
    assert_eq!(depth_bin(0.999, 1.0), 1022);
    assert_eq!(depth_bin(1.0, 0.25), 256);
}

#[test]
fn bin_nan_follows_sse_second_operand_and_cvtt_indefinite() {
    // min(1.0, NaN) -> NaN (second operand); cvttss2si(NaN) = i32::MIN -> clamp 0.
    assert_eq!(sse_min(1.0, f32::NAN).is_nan(), true);
    assert_eq!(sse_min(f32::NAN, 1.0), 1.0);
    assert_eq!(cvttss2si(f32::NAN), i32::MIN);
    assert_eq!(depth_bin(f32::NAN, 1.0), 0);
    assert_eq!(sse_max(f32::NAN, 1.0), 1.0);
    assert_eq!(sse_max(1.0, f32::NAN).is_nan(), true);
    // Equality returns the second operand (distinguishable by sign of zero).
    assert!(sse_min(0.0, -0.0).is_sign_negative());
    assert!(sse_max(-0.0, 0.0).is_sign_positive());
}

#[test]
fn cvttss2si_semantics() {
    assert_eq!(cvttss2si(1.9), 1);
    assert_eq!(cvttss2si(-1.9), -1);
    assert_eq!(cvttss2si(3.0e9), i32::MIN);
    assert_eq!(cvttss2si(-3.0e9), i32::MIN);
    assert_eq!(cvttss2si(f32::INFINITY), i32::MIN);
    assert_eq!(cvttss2si(-2147483648.0), i32::MIN);
}

#[test]
fn reciprocal_then_multiply_order() {
    // Reference implemented independently inside the test.
    let m = 3.0f32;
    let inv = 1.0f32 / m;
    for k in 0..=3000u32 {
        let x = k as f32 * 0.001;
        let n = x * inv;
        let mn = if 1.0f32 < n { 1.0 } else { n };
        let t = 1024.0f32 * mn;
        let expect = (t as i32).clamp(0, 1023) as usize;
        assert_eq!(depth_bin(x, inv), expect, "x={x}");
    }
    // Boundary: x == M normalizes to ~1 and lands in the last bin, and
    // build_depth_bins uses the reciprocal path end to end.
    let lights = [light(0.0, 3.0)];
    let bins = build_depth_bins(&input(3.0, &lights)).unwrap();
    assert_eq!(low(&bins, 0), 0);
    assert_eq!(high(&bins, 1023), 0);
    assert_eq!(low(&bins, 1023), 0);
}

#[test]
fn half_rounds_toward_zero() {
    assert_eq!(f32_to_f16_toward_zero(1.0), 0x3C00);
    assert_eq!(f32_to_f16_toward_zero(f32::from_bits(0x3F80_1FFF)), 0x3C00);
    assert_eq!(f32_to_f16_toward_zero(f32::from_bits(0x3F80_2000)), 0x3C01);
    assert_eq!(f32_to_f16_toward_zero(-f32::from_bits(0x3F80_1FFF)), 0xBC00);
    assert_eq!(f32_to_f16_toward_zero(0.0), 0x0000);
    assert_eq!(f32_to_f16_toward_zero(-0.0), 0x8000);
    assert_eq!(f32_to_f16_toward_zero(65504.0), 0x7BFF);
    assert_eq!(f32_to_f16_toward_zero(65520.0), 0x7BFF);
    assert_eq!(f32_to_f16_toward_zero(1.0e9), 0x7BFF);
    assert_eq!(f32_to_f16_toward_zero(f32::INFINITY), 0x7C00);
    assert_eq!(f32_to_f16_toward_zero(f32::NEG_INFINITY), 0xFC00);
    assert_eq!(f32_to_f16_toward_zero(f32::from_bits(0x3380_0000)), 0x0001); // 2^-24
    assert_eq!(f32_to_f16_toward_zero(f32::from_bits(0x3300_0000)), 0x0000); // 2^-25
    assert_eq!(f32_to_f16_toward_zero(6.0e-8), 0x0001);
    let nan = f32_to_f16_toward_zero(f32::NAN);
    assert_eq!(nan & 0x7C00, 0x7C00);
    assert_ne!(nan & 0x03FF, 0);
}

#[test]
fn footer_is_f16_of_m_little_endian() {
    let bins = build_depth_bins(&input(f32::from_bits(0x3F80_1FFF), &[])).unwrap();
    assert_eq!(&bins[0x1000..0x1002], &[0x00, 0x3C]);
}

#[test]
fn flag_a_predicate_ordered_nan() {
    let mut l = light(0.0, 0.0);
    l.flags124 = 0x1000;
    l.scalar338 = 0.5;
    assert!(flag_a_predicate(&l));
    l.scalar338 = 0.0;
    assert!(!flag_a_predicate(&l));
    l.scalar338 = -1.0;
    assert!(!flag_a_predicate(&l));
    l.scalar338 = f32::NAN;
    assert!(!flag_a_predicate(&l));
    l.scalar338 = 1.0;
    l.flags124 = 0xFFFF_EFFF;
    assert!(!flag_a_predicate(&l));
}

#[test]
fn flag_masks_are_distinct_and_positioned() {
    let mut lights = vec![light(0.0, 0.0); 70];
    // light 0: A only; light 1: B only; light 33: both; light 69: B only.
    lights[0].flags124 = 0x1000;
    lights[0].scalar338 = 1.0;
    lights[1].byte3c2 = 0x40;
    lights[33].flags124 = 0x1000;
    lights[33].scalar338 = 2.0;
    lights[33].byte3c2 = 0x40;
    lights[69].byte3c2 = 0xFF;
    lights[2].byte3c2 = 0xBF; // bit 0x40 clear
    let (a, b) = build_flags(&lights).unwrap();
    let mut ea = [0u32; 12];
    let mut eb = [0u32; 12];
    ea[0] = 1;
    ea[1] = 1 << 1;
    eb[0] = 1 << 1;
    eb[1] = 1 << 1;
    eb[2] = 1 << 5;
    assert_eq!(a, ea);
    assert_eq!(b, eb);
    assert_ne!(a, b);
}

#[test]
fn light_count_limit() {
    let full = vec![light(0.0, 0.0); 384];
    assert!(build_flags(&full).is_ok());
    let mut last = full.clone();
    last[383].byte3c2 = 0x40;
    let (_, b) = build_flags(&last).unwrap();
    assert_eq!(b[11], 1 << 31);
    let over = vec![light(0.0, 0.0); 385];
    assert_eq!(
        build_flags(&over).unwrap_err(),
        WorklistError::TooManyLights { count: 385 }
    );
    assert_eq!(
        build_depth_bins(&input(1.0, &over)).unwrap_err(),
        WorklistError::TooManyLights { count: 385 }
    );
    let h = LightHistory::new();
    assert!(h.prepare(&input(1.0, &over)).is_err());
    assert_eq!(h.version(), 0);
}

#[test]
fn current_slot_predicate_cases() {
    let base = light(0.0, 0.0); // slot -1, flags128 0 -> false
    assert!(!current_slot_predicate(&base));
    let mut l = base;
    l.override_p = true;
    assert!(current_slot_predicate(&l));
    let mut l = base;
    l.engine_slot = 5;
    assert!(current_slot_predicate(&l));
    let mut l = base;
    l.engine_slot = 0;
    assert!(current_slot_predicate(&l));
    let mut l = base;
    l.flags128 = 0x0020_0000;
    assert!(current_slot_predicate(&l));
    let mut l = base;
    l.flags128 = 2;
    assert!(current_slot_predicate(&l));
    let mut l = base;
    l.flags128 = 0xFFFF_FFFD; // neither 0x2 nor.. 0x200000 set -> still true via 0x200000
    assert!(current_slot_predicate(&l));
    let mut l = base;
    l.flags128 = 0x0000_0001;
    assert!(!current_slot_predicate(&l));
}

#[test]
fn slots_assign_sequentially_and_aux() {
    let h = LightHistory::new();
    let mut a = keyed(1, true);
    a.aux_word = 77;
    let b = keyed(2, false); // predicate false -> -1
    let mut c = keyed(3, false);
    c.engine_slot = 4; // true
    c.aux_word = 99; // ignored: p false
    let lights = [a, b, c];
    let p = h.prepare(&input(1.0, &lights)).unwrap();
    let s = &p.outputs().slots;
    assert_eq!(
        s[0],
        LightSlots {
            previous_slot: -1,
            current_slot: 0,
            aux_slot: 77
        }
    );
    assert_eq!(
        s[1],
        LightSlots {
            previous_slot: -1,
            current_slot: -1,
            aux_slot: -1
        }
    );
    assert_eq!(
        s[2],
        LightSlots {
            previous_slot: -1,
            current_slot: 1,
            aux_slot: -1
        }
    );
    assert_eq!(p.next_count(), 2);
}

#[test]
fn history_previous_and_flip() {
    let mut h = LightHistory::new();
    let f1 = [keyed(1, true), keyed(2, true)];
    let p1 = h.prepare(&input(1.0, &f1)).unwrap();
    // Prepare does not mutate.
    assert_eq!(h.version(), 0);
    assert_eq!(h.parity(), 0);
    assert_eq!(h.count(), 0);
    h.commit(p1).unwrap();
    assert_eq!(h.parity(), 1);
    assert_eq!(h.count(), 2);
    assert_eq!(h.version(), 1);

    let f2 = [keyed(2, true), keyed(9, true), keyed(1, false)];
    let p2 = h.prepare(&input(1.0, &f2)).unwrap();
    let s = &p2.outputs().slots;
    assert_eq!(s[0].previous_slot, 1);
    assert_eq!(s[1].previous_slot, -1);
    assert_eq!(s[2].previous_slot, 0);
    assert_eq!(s[2].current_slot, -1);
    h.commit(p2).unwrap();

    // Third frame reads only frame two's bank (key 1 stored as -1, key 3 absent).
    assert_eq!(h.previous_slot(1), -1);
    assert_eq!(h.previous_slot(2), 0);
    assert_eq!(h.previous_slot(9), 1);
    assert_eq!(h.previous_slot(3), -1);
}

#[test]
fn history_duplicate_last_wins_including_minus_one() {
    let mut h = LightHistory::new();
    // key 7: first gets slot 0, second (predicate false) -> -1 wins.
    let f = [keyed(7, true), keyed(7, false)];
    let p = h.prepare(&input(1.0, &f)).unwrap();
    assert_eq!(p.outputs().slots[0].current_slot, 0);
    assert_eq!(p.outputs().slots[1].current_slot, -1);
    h.commit(p).unwrap();
    assert_eq!(h.previous_slot(7), -1);

    // Reverse: -1 first, slot later wins.
    let f = [keyed(8, false), keyed(8, true)];
    let p = h.prepare(&input(1.0, &f)).unwrap();
    h.commit(p).unwrap();
    assert_eq!(h.previous_slot(8), 0);
}

#[test]
fn history_duplicates_read_old_bank_only() {
    let mut h = LightHistory::new();
    let p = h
        .prepare(&input(1.0, &[keyed(4, true), keyed(5, true)]))
        .unwrap();
    h.commit(p).unwrap();
    let f = [keyed(5, true), keyed(5, true)];
    let p = h.prepare(&input(1.0, &f)).unwrap();
    assert_eq!(p.outputs().slots[0].previous_slot, 1);
    assert_eq!(p.outputs().slots[1].previous_slot, 1);
    assert_eq!(p.outputs().slots[0].current_slot, 0);
}

#[test]
fn history_empty_commit_flips_and_resets() {
    let mut h = LightHistory::new();
    let p = h.prepare(&input(1.0, &[keyed(1, true)])).unwrap();
    h.commit(p).unwrap();
    assert_eq!(h.count(), 1);
    let p = h.prepare(&input(1.0, &[])).unwrap();
    h.commit(p).unwrap();
    assert_eq!(h.count(), 0);
    assert_eq!(h.parity(), 0);
    assert_eq!(h.version(), 2);
    assert_eq!(h.previous_slot(1), -1);
}

#[test]
fn history_abort_leaves_state_untouched() {
    let mut h = LightHistory::new();
    let p = h.prepare(&input(1.0, &[keyed(1, true)])).unwrap();
    h.commit(p).unwrap();
    let (v, par, c) = (h.version(), h.parity(), h.count());
    let p = h
        .prepare(&input(1.0, &[keyed(2, true), keyed(3, true)]))
        .unwrap();
    h.abort(p);
    assert_eq!((h.version(), h.parity(), h.count()), (v, par, c));
    assert_eq!(h.previous_slot(1), 0);
    assert_eq!(h.previous_slot(2), -1);
    // A failed prepare also leaves history untouched.
    let over = vec![keyed(4, true); 385];
    assert!(h.prepare(&input(1.0, &over)).is_err());
    assert_eq!((h.version(), h.parity(), h.count()), (v, par, c));
}

#[test]
fn history_stale_prepared_is_rejected() {
    let mut h = LightHistory::new();
    let pa = h.prepare(&input(1.0, &[keyed(1, true)])).unwrap();
    let pb = h.prepare(&input(1.0, &[keyed(2, true)])).unwrap();
    h.commit(pa).unwrap();
    let err = h.commit(pb).unwrap_err();
    assert_eq!(
        err,
        WorklistError::StalePrepared {
            expected: 0,
            found: 1
        }
    );
    // Rejected commit changed nothing.
    assert_eq!(h.version(), 1);
    assert_eq!(h.parity(), 1);
    assert_eq!(h.previous_slot(1), 0);
    assert_eq!(h.previous_slot(2), -1);
}

#[test]
fn history_rejects_another_owner_at_the_same_version() {
    let source = LightHistory::new();
    let mut other = LightHistory::new();
    let prepared = source.prepare(&input(1.0, &[keyed(1, true)])).unwrap();
    assert_eq!(
        other.commit(prepared).unwrap_err(),
        WorklistError::ForeignHistory
    );
    assert_eq!((other.parity(), other.version(), other.count()), (0, 0, 0));
}

#[test]
fn reciprocal_boundary_and_signed_aux_word() {
    let x = f32::from_bits(0x3c6fffff);
    assert_eq!(depth_bin(x, 1.0f32 / 3.0f32), 5);
    assert_eq!(((x / 3.0f32) * 1024.0f32) as i32, 4);
    let mut l = keyed(1, true);
    l.override_p = true;
    l.aux_word = -1;
    let history = LightHistory::new();
    let prepared = history.prepare(&input(3.0, &[l])).unwrap();
    assert_eq!(prepared.outputs().slots[0].aux_slot, -1);
}

#[test]
fn version_exhaustion_does_not_partially_publish() {
    let mut history = LightHistory::new();
    history.version = u64::MAX;
    let prepared = history.prepare(&input(1.0, &[keyed(1, true)])).unwrap();
    assert_eq!(
        history.commit(prepared).unwrap_err(),
        WorklistError::HistoryVersionExhausted
    );
    assert_eq!(
        (history.parity(), history.version(), history.count()),
        (0, u64::MAX, 0)
    );
    assert_eq!(history.previous_slot(1), -1);
}

#[test]
fn depth_ranges_match_original_signed_gate_before_lower_clamp() {
    // ELF 062F75C6..763E: apply upper clamp; replace a normalized negative
    // by zero; signed lo <= max(hi,0) gate, then lower clamp and inclusive loop.
    let values = [
        f32::NEG_INFINITY,
        -2.0,
        -0.0,
        0.0,
        0.25,
        1.0,
        2.0,
        f32::INFINITY,
        f32::NAN,
    ];
    for lo in values {
        for hi in values {
            let raw = |x: f32| {
                let mut n = cvttss2si(1024.0 * sse_min(1.0, x)).min(1023);
                if x < 0.0 {
                    n = 0;
                }
                n
            };
            let (lo_raw, hi_raw) = (raw(lo), raw(hi));
            let expected = if lo_raw <= hi_raw.max(0) {
                Some((lo_raw.max(0) as usize, hi_raw.max(lo_raw.max(0)) as usize))
            } else {
                None
            };
            let (actual_lo, actual_hi) = (depth_bin(lo, 1.0), depth_bin(hi, 1.0));
            let actual = (actual_lo <= actual_hi).then_some((actual_lo, actual_hi));
            assert_eq!(actual, expected, "lo={lo:?} hi={hi:?}");
        }
    }
}

#[test]
fn prepared_outputs_match_standalone_kernels() {
    let mut lights = vec![light(10.0, 20.0), light(15.0, 30.0)];
    lights[1].byte3c2 = 0x40;
    let h = LightHistory::new();
    let p = h.prepare(&input(1024.0, &lights)).unwrap();
    assert_eq!(
        p.outputs().bins,
        build_depth_bins(&input(1024.0, &lights)).unwrap()
    );
    let (a, b) = build_flags(&lights).unwrap();
    assert_eq!(p.outputs().flags_a, a);
    assert_eq!(p.outputs().flags_b, b);
}

#[test]
fn unordered_far_preserves_early_gate_and_inclusive_end_clamp() {
    let safe = build_depth_bins(&input(1.0, &[light(0.5, f32::NAN)])).unwrap();
    assert_eq!((low(&safe, 0), high(&safe, 0)), (384, 0));
    let safe = build_depth_bins(&input(1.0, &[light(f32::NAN, 0.5)])).unwrap();
    assert_eq!(low(&safe, 0), 0);
    assert_eq!(low(&safe, 512), 0);
    assert_eq!(low(&safe, 513), 384);
    for (a, b) in [(0.0, f32::NAN), (f32::NAN, f32::NAN)] {
        let h = LightHistory::new();
        let p = h.prepare(&input(1.0, &[light(a, b)])).unwrap();
        assert_eq!(
            (low(&p.outputs().bins, 0), high(&p.outputs().bins, 0)),
            (0, 0)
        );
        assert_eq!(
            (low(&p.outputs().bins, 1), high(&p.outputs().bins, 1)),
            (384, 0)
        );
        h.abort(p);
        assert_eq!(h.version(), 0);
        assert_eq!(h.parity(), 0);
    }
}
