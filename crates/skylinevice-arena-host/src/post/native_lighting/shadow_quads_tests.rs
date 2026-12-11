use super::*;
fn row() -> SceneQuad {
    SceneQuad {
        corners: [
            [-2.0, -1.0, 4.0, 2.0],
            [3.0, -1.0, 4.0, 2.0],
            [3.0, 2.0, 4.0, 2.0],
            [-2.0, 2.0, 4.0, 2.0],
        ],
    }
}
fn policy() -> QuadPolicy {
    QuadPolicy {
        camera_origin: [11.0, -5.0, 2.0, 0.0],
        scene_direction: [0.0, 0.0, 1.0, 0.0],
        cosine: 1.0,
        sine: 0.0,
    }
}
#[test]
fn shadow_ray_radius_uses_unscaled_squared_length_and_preserves_multiply_order() {
    let mixed = [0.35f32, -0.7, 1.3, 0.2];
    let inverse = refined_rsqrt(dot3(mixed, mixed));
    let expected = mixed.map(|v| (v * 3.0) * inverse);
    assert_eq!(
        expanded_ray(mixed, 3.0).map(f32::to_bits),
        expected.map(f32::to_bits)
    );
    let wrong = normalize(mul(mixed, 3.0));
    assert_ne!(
        expanded_ray(mixed, 3.0).map(f32::to_bits),
        wrong.map(f32::to_bits)
    );
}
#[test]
fn shadow_quad_four_numeric_planes_and_64_byte_upload() {
    let quad = build_quad(row(), policy());
    let encoded = bytes(&[quad]);
    assert_eq!(encoded.len(), 64);
    for p in quad.planes {
        let n = p.map(f32::from_bits);
        assert!(((n[0] * n[0] + n[1] * n[1]) + n[2] * n[2] - 1.0).abs() < 0.00001);
    }
    for i in 0..4 {
        let p = quad.planes[i].map(f32::from_bits);
        let v = row().corners[i];
        let origin = policy().camera_origin;
        let residual = (p[0] * (v[0] - origin[0]) + p[1] * (v[1] - origin[1]))
            + p[2] * (v[2] - origin[2])
            + p[3];
        assert!(residual.abs() < 0.00001);
    }
    assert_eq!(&encoded[..4], &quad.planes[0][0].to_le_bytes());
}
#[test]
fn shadow_quad_append_clamp_and_empty() {
    assert!(build_quads(&[], policy()).is_empty());
    let mut rows = vec![row(); 351];
    rows[0].corners[0][0] = -3.0;
    let quads = build_quads(&rows, policy());
    assert_eq!(quads.len(), 350);
    assert_eq!(quads[0], build_quad(rows[0], policy()));
    assert_eq!(quads[349], build_quad(rows[349], policy()));
    assert_eq!(bytes(&quads).len(), 22400);
}
#[test]
fn shadow_plane_nan_predicate_and_zero_radius_not_faked() {
    assert!(unordered_or_not_less(f32::NAN, 0.0));
    assert!(unordered_or_not_less(0.0, f32::NAN));
    assert!(!unordered_or_not_less(-1.0, 0.0));
    assert!(unordered_or_not_less(0.0, 0.0));
    let mut r = row();
    r.corners[1][3] = 0.0;
    assert!(
        build_quad(r, policy())
            .planes
            .into_iter()
            .flatten()
            .any(|w| f32::from_bits(w).is_nan())
    );
}
#[test]
fn shadow_source_selected_sincos_policy_and_origin() {
    fn identity(x: f32) -> (f32, f32) {
        (x, 1.0)
    }
    let p = select_policy([0.0; 4], [0.0; 4], true, 5, 0.25, 90.0, identity);
    let q = select_policy([0.0; 4], [0.0; 4], false, 5, 0.25, 90.0, identity);
    assert_eq!(q.sine, p.sine * 0.25);
    let mut packed = [0u8; 16];
    packed[0..4].copy_from_slice(&0.5f32.to_le_bytes());
    packed[4..8].copy_from_slice(&2.0f32.to_le_bytes());
    packed[12..14].copy_from_slice(&(-2i16).to_le_bytes());
    packed[14..16].copy_from_slice(&3i16.to_le_bytes());
    let origin = camera_origin(packed);
    assert_eq!(&origin[..2], &[-63.5, 98.0]);
}
