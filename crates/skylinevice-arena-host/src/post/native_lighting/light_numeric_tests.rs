use super::super::interface::{NumericLightN1, SortClosure, SortRow};
use super::*;
fn light(kind: u32) -> LightBytes {
    let mut l = LightBytes(Box::new([0; 976]));
    l.0[0x84..0x88].copy_from_slice(&kind.to_le_bytes());
    l.0[0x33c..0x340].copy_from_slice(&1f32.to_le_bytes());
    l
}
fn f(l: &mut LightBytes, at: usize, value: f32) {
    l.0[at..at + 4].copy_from_slice(&value.to_le_bytes());
}
fn u(l: &mut LightBytes, at: usize, value: u32) {
    l.0[at..at + 4].copy_from_slice(&value.to_le_bytes());
}
fn camera() -> Camera {
    Camera {
        axis: [0.0, 0.0, 1.0, 9.0],
        origin: [1.0, 2.0, 3.0, 99.0],
    }
}
fn proxy() -> ProxyInputs {
    ProxyInputs {
        radius: 2.0,
        sincos: Some([0.25, 0.75]),
        viewport_default_lane1: 1.0,
    }
}

#[test]
fn exact_struct_layouts() {
    assert_eq!(PROXY_TYPES, [1, 4, 32, 2]);
    assert_eq!(PROXY_VARIATIONS, [1, 5, 7, 3]);
    assert_eq!(PROXY_INDEX_ROOTS, [36, 36, 36, 42]);
    assert_eq!(size_of::<SortRow>(), 32);
    assert_eq!(size_of::<SortClosure>(), 48);
    assert_eq!(align_of::<SortClosure>(), 16);
    assert_eq!(size_of::<NumericLightN1>(), 512);
    assert_eq!(std::mem::offset_of!(NumericLightN1, scalar_30_u8), 0x30);
    assert_eq!(std::mem::offset_of!(NumericLightN1, words_34_4b), 0x34);
    assert_eq!(std::mem::offset_of!(NumericLightN1, scalar_4c_u8), 0x4c);
    assert_eq!(std::mem::offset_of!(NumericLightN1, scalar_60_u8), 0x60);
    assert_eq!(size_of::<ProxyRecord>(), 136);
}
#[test]
fn quantization_never_depends_on_descriptor_presence() {
    for (x, want) in [
        (2.0, 255),
        (-1.0, 0),
        (-0.0, 0),
        (0.0, 0),
        (0.5, 128),
        (1.0, 255),
        (f32::NAN, 0),
        (f32::INFINITY, 255),
        (f32::NEG_INFINITY, 0),
    ] {
        assert_eq!(quantize_scalar(x), want, "{x:?}");
    }
}
#[test]
fn dot_order_and_fourth_lane_are_not_changed() {
    let actual = projected_depth([16777216.0, -16777216.0, 1.0], [1.0, 1.0, 1.0, f32::NAN]);
    assert_eq!(actual, 1.0);
}
#[test]
fn type4_radius_uses_fma_and_max_second_operand() {
    let mut l = light(4);
    f(&mut l, 0x40, 2.0);
    f(&mut l, 0x70, 6.0);
    f(&mut l, 8, 13.0);
    assert_eq!(depth_interval(&l, camera()), [5.0, 15.0]);
    f(&mut l, 0x33c, 2.0);
    assert_eq!(depth_interval(&l, camera()), [0.0, 20.0]);
    f(&mut l, 0x33c, f32::NAN);
    assert!(depth_interval(&l, camera())[0].is_nan());
}
#[test]
fn half_expansion_covers_special_and_subnormal() {
    for (h, bits) in [
        (0, 0),
        (0x8000, 0x80000000),
        (0x3c00, 0x3f800000),
        (1, 0x33800000),
        (0x7c00, 0x7f800000),
        (0xfc00, 0xff800000),
    ] {
        assert_eq!(f16_to_f32(h).to_bits(), bits);
    }
    assert!(f16_to_f32(0x7e01).is_nan());
}
#[test]
fn high_flag_uses_both_ordered_predicates_and_ff_gate() {
    let mut l = light(1);
    l.0[0x80] = 0x80;
    l.0[0x302] = 2;
    l.0[0x300..0x302].copy_from_slice(&0x3800u16.to_le_bytes());
    assert_eq!(proxy_high_flag(&l), 0x80000000);
    l.0[0x300..0x302].copy_from_slice(&0x7e00u16.to_le_bytes());
    assert_eq!(proxy_high_flag(&l), 0);
    l.0[0x2f0..0x2f2].copy_from_slice(&0x0001u16.to_le_bytes());
    assert_eq!(proxy_high_flag(&l), 0x80000000);
    l.0[0x3c0] = 255;
    assert_eq!(proxy_high_flag(&l), 0);
    l.0[0x3c0] = 0;
    l.0[0x80] = 0;
    l.0[0x3c3] = 2;
    u(&mut l, 0x7c, 0x08000000);
    assert_eq!(proxy_high_flag(&l), 0x80000000);
}
#[test]
fn four_proxy_buckets_and_defined_lanes() {
    for (kind, bucket, tail) in [(1, 0, 1.0f32), (4, 1, 6.0), (32, 2, 0.0), (2, 3, 0.75)] {
        let mut l = light(kind);
        f(&mut l, 0, 4.0);
        f(&mut l, 4, 6.0);
        f(&mut l, 8, 13.0);
        f(&mut l, 0x70, 6.0);
        f(&mut l, 0x2c, 5.0);
        let (actual, r) = proxy_record(&l, camera(), 383, Some(0x1234), proxy()).unwrap();
        assert_eq!(actual, bucket);
        assert_eq!(r.words[0], 3f32.to_bits());
        assert_eq!(r.words[3], 383);
        assert_eq!(r.words[11], 0x1234);
        assert!(r.words[12..28].iter().all(|w| *w == 0));
        assert_eq!(r.words[28..31], [2f32.to_bits(); 3]);
        assert_eq!(r.words[31], tail.to_bits());
        assert_eq!(
            r.words[7],
            match kind {
                4 | 32 => 5f32.to_bits(),
                2 => 0.25f32.to_bits(),
                _ => 0,
            }
        );
    }
}
#[test]
fn no_type2_trig_guess_and_no_partial_numeric_success() {
    let l = light(2);
    assert!(matches!(
        proxy_record(&l, camera(), 384, None, proxy()),
        Err(NumericError::OrdinalOutOfRange(384))
    ));
    let mut p = proxy();
    p.sincos = None;
    assert!(matches!(
        proxy_record(&l, camera(), 0, None, p),
        Err(NumericError::MissingType2SinCos)
    ));
    let mut a = test_inputs::args();
    a.frame_half_index = 10;
    assert!(matches!(
        emit_numeric(&l, &a, &test_inputs::environment()),
        Err(NumericError::InvalidFrameHalf(10))
    ));
}
