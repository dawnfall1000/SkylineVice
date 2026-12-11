use super::*;

fn r(x: i32, y: i32, width: i32, height: i32) -> ScissorRect {
    ScissorRect {
        x,
        y,
        width,
        height,
    }
}

fn src(bounds: [f32; 4], width: i32, height: i32) -> ScissorSource {
    ScissorSource {
        bounds,
        width,
        height,
    }
}

#[test]
fn full_bounds_cover_dimensions() {
    let s = src([-1.0, -1.0, 1.0, 1.0], 100, 50);
    assert_eq!(scissor_from_source(&s), Ok(r(0, 0, 100, 50)));
    // Out-of-range finite values clamp to the same result.
    let s = src([-9.0, -9.0, 9.0, 9.0], 100, 50);
    assert_eq!(scissor_from_source(&s), Ok(r(0, 0, 100, 50)));
}

#[test]
fn center_point_is_x_y_width_height() {
    // t = 0.5 everywhere: start (50,25), end (51,26) -> extent (1,1).
    let s = src([0.0; 4], 100, 50);
    assert_eq!(scissor_from_source(&s), Ok(r(50, 25, 1, 1)));
}

#[test]
fn negative_extent_clamps_to_zero() {
    let s = src([1.0, -1.0, -1.0, -1.0], 100, 50);
    // x: start 100, end 1; y: start 50 (t3 = 1), end 50. Both clamp to 0.
    assert_eq!(scissor_from_source(&s), Ok(r(100, 50, 0, 0)));
}

#[test]
fn zero_and_signed_dimensions() {
    let s = src([-1.0, -1.0, 1.0, 1.0], 0, 0);
    assert_eq!(scissor_from_source(&s), Ok(r(0, 0, 0, 0)));
    // Negative width: end = -100, start = 0 -> extent clamps to 0.
    let s = src([-1.0, -1.0, 1.0, 1.0], -100, 50);
    assert_eq!(scissor_from_source(&s), Ok(r(0, 0, 0, 50)));
}

#[test]
fn dimension_rounds_through_f32() {
    // 16777217 -> 16777216.0; end = fma(1, 16777216, 1) rounds back to 2^24.
    let s = src([-1.0, -1.0, 1.0, 1.0], 16_777_217, 1);
    assert_eq!(scissor_from_source(&s).unwrap().x, 0);
    assert_eq!(scissor_from_source(&s).unwrap().width, 16_777_216);
}

#[test]
fn i32_extremes_in_conversion() {
    // i32::MAX rounds to 2^31 as f32: unrepresentable for CVTT.
    let s = src([-1.0, -1.0, 1.0, 1.0], i32::MAX, 10);
    assert_eq!(
        scissor_from_source(&s),
        Err(ScissorError::UnrepresentableConversion)
    );
    let s = src([-1.0, -1.0, 1.0, 1.0], 10, i32::MAX);
    assert_eq!(
        scissor_from_source(&s),
        Err(ScissorError::UnrepresentableConversion)
    );
    // i32::MIN is exactly representable; start = trunc(0 * dim) = 0 here.
    let s = src([-1.0, -1.0, 1.0, 1.0], i32::MIN, 10);
    assert_eq!(scissor_from_source(&s), Ok(r(0, 0, 0, 10)));
}

#[test]
fn nonfinite_bounds_rejected() {
    for lane in 0..4 {
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut b = [0.0f32; 4];
            b[lane] = bad;
            assert_eq!(
                scissor_from_source(&src(b, 10, 10)),
                Err(ScissorError::NonFiniteBounds { lane })
            );
        }
    }
}

#[test]
fn clamp_boundaries_are_exact() {
    let a = src([-1.0, -1.0, 1.0, 1.0], 64, 64);
    let inside = src(
        [
            f32::from_bits(0xBF7F_FFFF),
            -1.0,
            f32::from_bits(0x3F7F_FFFF),
            1.0,
        ],
        64,
        64,
    );
    assert_eq!(scissor_from_source(&a).unwrap().x, 0);
    // Just inside the clamp still produces a finite, in-range rect.
    assert!(scissor_from_source(&inside).is_ok());
    let beyond = src(
        [
            f32::from_bits(0xBF80_0001),
            -1.0,
            f32::from_bits(0x3F80_0001),
            1.0,
        ],
        64,
        64,
    );
    assert_eq!(scissor_from_source(&beyond), scissor_from_source(&a));
}

fn start_x_for(c0: f32) -> i32 {
    scissor_from_source(&src([c0, -1.0, 1.0, 1.0], 1_000_000, 1))
        .unwrap()
        .x
}

#[test]
fn start_mask_threshold_uses_ordered_ge_zero() {
    // Find the first c0 whose t0 + bias >= 0 using the same arithmetic.
    let bias = f32::from_bits(BOUNDS_LO_BIAS[0]);
    let pass = |c: f32| 0.0 <= c.mul_add(0.5, 0.5) + bias;
    let est = (-bias).mul_add(2.0, -1.0);
    let mut found = None;
    let base = est.to_bits();
    // Negative floats: larger bit pattern = more negative = smaller t0.
    for d in 0..512u32 {
        let c = f32::from_bits(base - 256 + d);
        let prev = f32::from_bits(base - 256 + d + 1);
        if pass(c) && !pass(prev) {
            found = Some((c, prev));
            break;
        }
    }
    let (at, below) = found.expect("threshold located");
    assert_eq!(start_x_for(below), 0);
    assert!(start_x_for(at) > 8000);
}

#[test]
fn end_blend_threshold_selects_one() {
    let bias = f32::from_bits(BOUNDS_HI_BIAS[1]);
    // end.x uses t2 = fma(c2, .5, .5) blended to 1.0 when 0 <= t2 + bias.
    let pass = |c: f32| 0.0 <= c.mul_add(0.5, 0.5) + bias;
    // Far side: c2 = 1 always blends to exactly dim (min with dim).
    let s = src([-1.0, -1.0, 1.0, -1.0], 1000, 1000);
    assert!(pass(1.0));
    assert_eq!(scissor_from_source(&s).unwrap().width, 1000);
    // c2 = 0 keeps t2 = 0.5: end = trunc(0.5*1000+1) = 501.
    let s = src([-1.0, -1.0, 0.0, -1.0], 1000, 1000);
    assert!(!pass(0.0));
    assert_eq!(scissor_from_source(&s).unwrap().width, 501);
}

#[test]
fn end_fma_truncation() {
    // z * dim + 1 with z = 0.5, dim = 3: 2.5 truncates to 2.
    let s = src([-1.0, -1.0, 0.0, -1.0], 3, 3);
    assert_eq!(scissor_from_source(&s).unwrap().width, 2);
}

#[test]
fn bit3_transitions() {
    let s = src([-1.0, -1.0, 1.0, 1.0], 100, 50);
    assert_eq!(batch_scissor_transition(0, 0, None), Ok(None));
    assert_eq!(batch_scissor_transition(8, 8, None), Ok(None));
    assert_eq!(
        batch_scissor_transition(0, 8, None),
        Err(ScissorError::MissingSource)
    );
    assert_eq!(
        batch_scissor_transition(0, 8, Some(&s)),
        Ok(Some(r(0, 0, 100, 50)))
    );
    assert_eq!(batch_scissor_transition(8, 0, None), Ok(Some(DEFAULT_RECT)));
    // Other bits (including bit0) are irrelevant.
    assert_eq!(batch_scissor_transition(1, 0xfff7, None), Ok(None));
    assert_eq!(
        batch_scissor_transition(7, 0x0f, Some(&s)),
        Ok(Some(r(0, 0, 100, 50)))
    );
    assert_eq!(DEFAULT_RECT, r(0, 0, 0x3fff, 0x3fff));
}

#[test]
fn end_restore_only_when_previous_bit3() {
    assert_eq!(batch_scissor_end(0), None);
    assert_eq!(batch_scissor_end(7), None);
    assert_eq!(batch_scissor_end(8), Some(DEFAULT_RECT));
    assert_eq!(batch_scissor_end(0xfff8), Some(DEFAULT_RECT));
}

#[test]
fn end_restore_preserves_incoming_pending() {
    let incoming = r(5, 6, 7, 8);
    let mut st = ScissorState::new(DEFAULT_RECT);
    st.set_pending(incoming);
    assert!(!st.apply_end(0));
    assert_eq!(st.pending(), incoming);
    assert!(st.apply_end(8));
    assert_eq!(st.pending(), DEFAULT_RECT);
}

#[test]
fn dirty_tracks_pending_vs_committed() {
    let mut st = ScissorState::new(DEFAULT_RECT);
    assert!(!st.dirty());
    assert!(st.set_pending(r(1, 2, 3, 4)));
    assert!(st.dirty());
    assert!(!st.set_pending(r(1, 2, 3, 4)));
    assert!(st.dirty());
    // Returning to the committed value clears dirty without a commit.
    assert!(st.set_pending(DEFAULT_RECT));
    assert!(!st.dirty());
    st.set_pending(r(9, 9, 9, 9));
    st.commit();
    assert!(!st.dirty());
    assert_eq!(st.committed(), r(9, 9, 9, 9));
}

#[test]
fn state_transitions_through_apply() {
    let s = src([-1.0, -1.0, 1.0, 1.0], 100, 50);
    let mut st = ScissorState::new(DEFAULT_RECT);
    assert_eq!(st.apply_transition(0, 0, None), Ok(false));
    assert!(!st.dirty());
    assert_eq!(st.apply_transition(0, 8, Some(&s)), Ok(true));
    assert!(st.dirty());
    assert_eq!(st.apply_transition(8, 8, Some(&s)), Ok(false));
    assert_eq!(
        st.apply_transition(0, 8, None),
        Err(ScissorError::MissingSource)
    );
    assert_eq!(st.pending(), r(0, 0, 100, 50));
    assert!(st.apply_end(8));
    assert!(!st.dirty());
}

#[test]
fn job_reset_predicate() {
    assert!(job_reset_default_scissor(0, 511));
    assert!(!job_reset_default_scissor(1, 511));
    assert!(!job_reset_default_scissor(0, 510));
    assert!(!job_reset_default_scissor(0, 0x1ff | 0x200));
    assert!(!job_reset_default_scissor(0xff, 512));
}
