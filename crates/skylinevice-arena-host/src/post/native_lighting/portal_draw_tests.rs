use super::*;
use crate::native_geometry::title_mem::FakeMemory;

const TLS: usize = 0x20000;
const BASE: usize = 0x40000;

const RETAIL: TransformConstants = TransformConstants {
    sign: 0x8000_0000,
    one: 1.0,
    neg_one: -1.0,
    half: 0.5,
    epsilon: f32::EPSILON,
};

fn record() -> PortalRecord {
    PortalRecord {
        axes: [[1.0, -2.0, 0.25, 7.0], [0.0, 3.0, -1.5, -4.0], [5.0, 0.5, 2.0, 0.125]],
        half: [2.0, 3.0, 0.75, 9.0],
        sign_key: KEEP_SIGN,
        extents: [-4.0, 2.0],
    }
}

/// The 062FB03D..08B packed sequence with explicit FMA intrinsics, all four lanes.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "fma")]
unsafe fn simd_row(d: f32, axis: [f32; 4]) -> [f32; 4] { unsafe {
    use std::arch::x86_64::*;
    let d = _mm_set1_ps(d);
    let one = _mm_set1_ps(1.0);
    let r = _mm_rcp_ps(d);
    let e = _mm_fmsub_ps(r, d, one); // vfmsub213ps d, r, one
    let r = _mm_fnmadd_ps(e, r, r); // vfnmadd132ps e, r, r
    let v = _mm_mul_ps(r, _mm_loadu_ps(axis.as_ptr()));
    let mut out = [0.; 4];
    _mm_storeu_ps(out.as_mut_ptr(), v);
    out
} }

fn bits(rows: &[[f32; 4]; 4]) -> Vec<u32> {
    rows.iter().flatten().map(|v| v.to_bits()).collect()
}

#[test]
fn transform_matches_the_packed_fma_sequence_bit_for_bit() {
    if !std::arch::is_x86_feature_detected!("fma") {
        return;
    }
    let r = record();
    let rows = transform(&r, &RETAIL);
    for axis in 0..3 {
        let expected = unsafe { simd_row(r.half[axis], r.axes[axis]) };
        assert_eq!(
            rows[axis].map(f32::to_bits),
            expected.map(f32::to_bits),
            "axis {axis}"
        );
    }
    // The refined reciprocal is within a few ulps of 1/d; lane 3 is the record's own lane.
    assert!((rows[0][0] - 0.5).abs() < 1e-6 && (rows[0][3] - 3.5).abs() < 1e-5);
    assert!((rows[2][3] - 0.125 / 0.75).abs() < 1e-6);
    // xmm3 = (-1, 0.5, inv_min, inv_min) with min(|-4|, |2|) = 2.
    assert_eq!(rows[3], [-1.0, 0.5, 0.5, 0.5]);
}

#[test]
fn transform_flips_only_the_x_denominator_unless_the_key_keeps_it() {
    let kept = transform(&record(), &RETAIL);
    for key in [0, 0xFFFC_FFFE, 0xFFFF_FFFF] {
        let flipped = transform(&PortalRecord { sign_key: key, ..record() }, &RETAIL);
        // vrcpps and both FMAs are odd in d: exactly the negated row.
        assert_eq!(flipped[0].map(f32::to_bits), kept[0].map(|v| (-v).to_bits()));
        assert_eq!(bits(&[flipped[1], flipped[2], flipped[3], [0.; 4]]), bits(&[kept[1], kept[2], kept[3], [0.; 4]]));
    }
    // The sign constant comes from the image: a zero mask disables the flip.
    let k = TransformConstants { sign: 0, ..RETAIL };
    let r = PortalRecord { sign_key: 0, ..record() };
    assert_eq!(bits(&transform(&r, &k))[..12], bits(&transform(&record(), &k))[..12]);
}

#[test]
fn inv_min_clamps_to_epsilon_and_uses_simd_operand_order() {
    // Both zero (and negative zero): 1 / epsilon.
    assert_eq!(inv_min(0.0, -0.0, &RETAIL), 8_388_608.0);
    // Below epsilon clamps; the smaller magnitude wins.
    assert_eq!(inv_min(-1e-9, 4.0, &RETAIL), 8_388_608.0);
    assert_eq!(inv_min(-0.25, 8.0, &RETAIL), 4.0);
    assert_eq!(inv_min(8.0, -0.25, &RETAIL), 4.0);
    // vmaxps returns its second operand on NaN (the original lane), vminss its second,
    // vmaxss its second (epsilon): a NaN extent selects the other or epsilon.
    assert_eq!(inv_min(f32::NAN, 0.5, &RETAIL), 2.0);
    assert_eq!(inv_min(0.5, f32::NAN, &RETAIL), 1.0 / f32::EPSILON);
    // Epsilon is an image constant.
    assert_eq!(inv_min(0.0, 0.0, &TransformConstants { epsilon: 0.25, ..RETAIL }), 4.0);
}

#[test]
fn portal_record_reads_axes_half_key_and_extents() -> Result<()> {
    let mut m = FakeMemory::default();
    let r = record();
    for (i, axis) in r.axes.iter().chain([&r.half]).enumerate() {
        for (lane, v) in axis.iter().enumerate() {
            m.put_f32(BASE + 0x40 + 16 * i + 4 * lane, *v)?;
        }
    }
    m.put_u32(BASE + 0x94, KEEP_SIGN)?;
    m.put_f32(BASE + 0xa4, -4.0)?;
    m.put_f32(BASE + 0xa8, 2.0)?;
    assert_eq!(PortalRecord::read(&m, BASE)?, r);
    Ok(())
}

fn row_bytes(m: &FakeMemory, index: usize) -> Vec<u8> {
    let mut b = vec![0; ROW_BYTES];
    m.read(m.g(ROWS) + index * ROW_BYTES, &mut b).unwrap();
    b
}

fn rows() -> [[f32; 4]; 4] {
    [[1.0, 2.0, 3.0, 4.0], [5.0, 6.0, 7.0, 8.0], [9.0, 10.0, 11.0, 12.0], [-1.0, 0.5, 13.0, 13.0]]
}

fn patch() -> Vec<u8> {
    rows().iter().flatten().flat_map(|v| v.to_bits().to_le_bytes()).collect()
}

#[test]
fn selector_zero_broadcasts_each_vector_and_all_masks() -> Result<()> {
    let mut m = FakeMemory::default();
    m.put_u8(TLS - tls::STACK, 0)?;
    m.put_u8(TLS - tls::LANE, 3)?;
    m.put_u64(TLS - tls::CTX, 0x50000)?;
    // Bytes outside +0xD0..0x110 are left alone.
    m.put_u32(m.g(ROWS) + 0xcc, 0xdead_beef)?;
    m.put_u32(m.g(ROWS) + 4 * ROW_BYTES + 0x110, 0x1234_5678)?;
    publish(&mut m, TLS, &rows(), 4)?;
    for index in 0..ROW_COUNT {
        assert_eq!(row_bytes(&m, index)[PATCH..PATCH + 64], patch()[..], "row {index}");
    }
    assert_eq!(m.u32_at(m.g(ROWS) + 0xcc)?, 0xdead_beef);
    assert_eq!(m.u32_at(m.g(ROWS) + 4 * ROW_BYTES + 0x110)?, 0x1234_5678);
    assert!(m.u32_at(m.g(ROWS) + 5 * ROW_BYTES + PATCH)? == 0, "no sixth row");
    for i in 0..14 {
        assert_eq!(m.u32_at(m.g(MASKS) + 4 * i)?, 4, "mask dword {i}");
    }
    assert_eq!(m.u8_at(m.g(MASKS) + 0x38)?, 4);
    assert_eq!(m.u8_at(m.g(MASKS) + 0x39)?, 0);
    assert_eq!(m.u64_at(0x50020)?, 1 << 40);
    Ok(())
}

#[test]
fn selector_one_writes_one_row_and_its_three_mask_bytes() -> Result<()> {
    let mut m = FakeMemory::default();
    m.put_u8(TLS - tls::STACK, 1)?;
    m.put_u8(TLS - tls::LANE, 2)?;
    m.put_u64(TLS - tls::COMPANION, 0x60000)?;
    m.put_u32(m.g(MASKS) + 4 * 3, 0x10)?;
    publish(&mut m, TLS, &rows(), 4)?;
    for index in 0..ROW_COUNT {
        let patched = row_bytes(&m, index)[PATCH..PATCH + 64] == patch()[..];
        assert_eq!(patched, index == 3, "row {index}");
    }
    for i in 0..15 {
        let expected = match i {
            3 => 0x14,
            8 | 13 => 4,
            _ => 0,
        };
        assert_eq!(m.u32_at(m.g(MASKS) + 4 * i)?, expected, "mask dword {i}");
    }
    assert_eq!(m.u64_at(0x60020)?, 1 << 40);
    Ok(())
}

#[test]
fn selector_two_writes_one_row_and_broadcasts_masks() -> Result<()> {
    let mut m = FakeMemory::default();
    m.put_u8(TLS - tls::STACK, 2)?;
    m.put_u8(TLS - tls::LANE, 1)?;
    m.put_u64(TLS - tls::CTX, 0x50000)?;
    m.put_u64(0x50020, 0x8000_0000_0000_0001)?;
    publish(&mut m, TLS, &rows(), 0x104)?;
    assert_eq!(row_bytes(&m, 3)[PATCH..PATCH + 64], patch()[..]);
    assert!(row_bytes(&m, 0).iter().all(|&b| b == 0));
    // The broadcast constant covers twelve dwords; the tails are immediates.
    for i in 0..12 {
        assert_eq!(m.u32_at(m.g(MASKS) + 4 * i)?, 0x104);
    }
    assert_eq!(m.u32_at(m.g(MASKS) + 0x30)?, 4);
    assert_eq!(m.u32_at(m.g(MASKS) + 0x34)?, 4);
    assert_eq!(m.u32_at(m.g(MASKS) + 0x38)?, 4);
    assert_eq!(m.u64_at(0x50020)?, 0x8000_0000_0000_0001 | 1 << 40);
    Ok(())
}

#[test]
fn snapshot_reads_the_patched_selected_row() -> Result<()> {
    let mut m = FakeMemory::default();
    m.put_u8(TLS - tls::STACK, 1)?;
    m.put_u8(TLS - tls::LANE, 1)?;
    m.write(m.g(0x0C03_6A9C), &((285u16 << 2) | 1).to_le_bytes())?;
    m.put_u32(m.g(ROWS) + 2 * ROW_BYTES, 0xabcd)?;
    publish(&mut m, TLS, &rows(), 4)?;
    let snap = row_snapshot(&m, TLS)?;
    assert_eq!(snap.len(), ROW_BYTES);
    assert_eq!(snap[..4], 0xabcdu32.to_le_bytes());
    assert_eq!(snap[PATCH..PATCH + 64], patch()[..]);
    // A different live semantic in that cell is a named refusal.
    m.write(m.g(0x0C03_6A9C), &(286u16 << 2).to_le_bytes())?;
    assert!(row_snapshot(&m, TLS).is_err());
    Ok(())
}

const DS: [u8; 24] = [1, 0, 4, 1, 8, 0, 1, 1, 1, 6, 1, 1, 1, 6, 0, 0, 0, 0, 8, 0, 0, 0, 1, 1];
const RS: [u8; 16] = [3, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0];

fn blend_key() -> [u8; 68] {
    let mut key = [0; 68];
    key[4..12].copy_from_slice(&[1, 2, 2, 1, 2, 2, 1, 0x0f]);
    for slot in 1..8 {
        key[4 + 8 * slot..12 + 8 * slot].copy_from_slice(&[0, 2, 1, 1, 2, 1, 1, 0x0f]);
    }
    key
}

#[test]
fn stock_keys_decode_to_the_portal_fixed_state() -> Result<()> {
    let s = decode_state(&DS, &RS, &blend_key())?;
    assert_eq!(s.depth.depth_test_enable, vk::TRUE);
    assert_eq!(s.depth.depth_write_enable, vk::FALSE);
    assert_eq!(s.depth.depth_compare_op, vk::CompareOp::LESS_OR_EQUAL);
    assert_eq!(s.depth.depth_bounds_test_enable, vk::FALSE);
    assert_eq!(s.depth.stencil_test_enable, vk::TRUE);
    for face in [s.depth.front, s.depth.back] {
        assert_eq!(face.compare_op, vk::CompareOp::NOT_EQUAL);
        assert_eq!((face.compare_mask, face.write_mask, face.reference), (8, 0, 8));
        assert_eq!([face.fail_op, face.pass_op, face.depth_fail_op], [vk::StencilOp::KEEP; 3]);
    }
    assert_eq!(s.raster.polygon_mode, vk::PolygonMode::FILL);
    assert_eq!(s.raster.cull_mode, vk::CullModeFlags::NONE);
    assert_eq!((s.raster.depth_bias_enable, s.raster.depth_clamp_enable), (vk::FALSE, vk::FALSE));
    assert_eq!(s.blend.blend_enable, vk::TRUE);
    assert_eq!(
        [s.blend.src_color_blend_factor, s.blend.dst_color_blend_factor, s.blend.src_alpha_blend_factor, s.blend.dst_alpha_blend_factor],
        [vk::BlendFactor::ONE; 4]
    );
    assert_eq!([s.blend.color_blend_op, s.blend.alpha_blend_op], [vk::BlendOp::ADD; 2]);
    assert_eq!(s.blend.color_write_mask, vk::ColorComponentFlags::RGBA);
    Ok(())
}

#[test]
fn a_writing_depth_key_or_overestimate_is_refused() {
    let mut ds = DS;
    ds[1] = 1;
    assert!(decode_state(&ds, &RS, &blend_key()).is_err());
    let mut ds = DS;
    ds[5] = 0xff;
    assert!(decode_state(&ds, &RS, &blend_key()).is_err());
    let mut rs = RS;
    rs[15] = 2;
    assert!(decode_state(&DS, &rs, &blend_key()).is_err());
}

#[test]
fn pipeline_attachments_follow_the_colour_cell() -> Result<()> {
    let blend = decode_state(&DS, &RS, &blend_key())?.blend;
    let (formats, blends) = attachment_formats(Some(vk::Format::R8_UNORM), blend);
    assert_eq!(formats, [vk::Format::R8_UNORM]);
    assert_eq!(blends.len(), 1);
    assert_eq!(blends[0].color_write_mask, vk::ColorComponentFlags::RGBA);
    let (formats, blends) = attachment_formats(None, blend);
    assert!(formats.is_empty() && blends.is_empty());
    Ok(())
}

#[test]
fn reflected_paths_map_to_the_four_portal_sources() {
    use sv_shader::ResourcePath;
    let chained = ResourcePath { user_sgpr: 2, chain: vec![(0x20, false)], byte: 0, dynamic: false };
    assert_eq!(source(&ResourcePath::user(0, 0x100)), Some(PortalSource::SampledDepth));
    assert_eq!(source(&ResourcePath::user(2, 0x10)), Some(PortalSource::Projection));
    assert_eq!(source(&chained), Some(PortalSource::Camera));
    assert_eq!(source(&ResourcePath::user(2, 0)), Some(PortalSource::Row285));
    // The proxy paths are not portal sources (AQ section 3).
    assert_eq!(source(&ResourcePath::user(2, 0x30)), None);
    assert_eq!(source(&ResourcePath { chain: vec![(0xb0, false)], ..chained.clone() }), None);
    assert_eq!(source(&ResourcePath { chain: vec![(0x20, true)], ..chained.clone() }), None);
    assert_eq!(source(&ResourcePath { dynamic: true, ..ResourcePath::user(2, 0) }), None);
}
