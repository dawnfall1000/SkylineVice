use super::*;

const ID: [[f32; 4]; 3] = [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.]];
fn mul(m: [[f32; 3]; 3], v: [f32; 3]) -> [f32; 3] {
    m.map(|r| r[0] * v[0] + r[1] * v[1] + r[2] * v[2])
}
fn close(a: [f32; 3], b: [f32; 3]) {
    for (a, b) in a.into_iter().zip(b) {
        assert!((a - b).abs() < 1e-5, "{a} != {b}");
    }
}
#[test]
fn identity_and_local_mesh_origin_are_preserved() {
    let t = EntityTransform::from_affine_rows(ID).unwrap();
    assert_eq!(t.model_rows(), [ID[0], ID[1], ID[2], [0., 0., 0., 1.]]);
    close(t.transform_point([0., 0., 0.]).unwrap(), [0., 0., 0.]);
    close(t.transform_point([2., -3., 4.]).unwrap(), [2., -3., 4.]);
    assert!(!t.mirrored());
}
#[test]
fn position_is_resolved_absolute_not_terrain_snapped() {
    let t = EntityTransform::from_basis_and_position(
        [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
        [10., 20., -7.],
    )
    .unwrap();
    close(t.transform_point([0., 0., 0.]).unwrap(), [10., 20., -7.]);
    close(t.transform_point([1., 2., 3.]).unwrap(), [11., 22., -4.]);
}
#[test]
fn basis_vectors_are_columns_not_rows() {
    let t = EntityTransform::from_basis_and_position(
        [[0., 2., 0.], [-3., 0., 0.], [0., 0., 4.]],
        [5., 6., 7.],
    )
    .unwrap();
    assert_eq!(
        t.affine_rows(),
        [[0., -3., 0., 5.], [2., 0., 0., 6.], [0., 0., 4., 7.]]
    );
    close(t.transform_point([1., 2., 3.]).unwrap(), [-1., 8., 19.]);
}
#[test]
fn noncommuting_rotations_use_outer_times_inner() {
    // Exact quarter-turn bases; no Euler units or order are implied by this API.
    let x =
        EntityTransform::from_affine_rows([[1., 0., 0., 0.], [0., 0., -1., 0.], [0., 1., 0., 0.]])
            .unwrap();
    let z =
        EntityTransform::from_affine_rows([[0., -1., 0., 0.], [1., 0., 0., 0.], [0., 0., 1., 0.]])
            .unwrap();
    close(
        z.compose(&x)
            .unwrap()
            .transform_point([0., 1., 0.])
            .unwrap(),
        [0., 0., 1.],
    );
    close(
        x.compose(&z)
            .unwrap()
            .transform_point([0., 1., 0.])
            .unwrap(),
        [-1., 0., 0.],
    );
}
#[test]
fn composition_includes_parent_translation_without_repivoting() {
    let a = EntityTransform::from_affine_rows([
        [2., 0., 0., 10.],
        [0., 3., 0., 20.],
        [0., 0., 4., 30.],
    ])
    .unwrap();
    let b =
        EntityTransform::from_affine_rows([[1., 0., 0., 1.], [0., 1., 0., 2.], [0., 0., 1., 3.]])
            .unwrap();
    close(
        a.compose(&b)
            .unwrap()
            .transform_point([2., 3., 4.])
            .unwrap(),
        a.transform_point(b.transform_point([2., 3., 4.]).unwrap())
            .unwrap(),
    );
}
#[test]
fn nonuniform_scale_uses_inverse_transpose() {
    let t = EntityTransform::from_affine_rows([
        [2., 0., 0., 90.],
        [0., 3., 0., 80.],
        [0., 0., 4., 70.],
    ])
    .unwrap();
    close(mul(t.normal_rows(), [1., 1., 1.]), [0.5, 1. / 3., 0.25]);
}
#[test]
fn sheared_normal_stays_orthogonal_to_tangent() {
    let t =
        EntityTransform::from_affine_rows([[2., 1., 0., 4.], [0., 3., 1., 5.], [0., 0., 4., 6.]])
            .unwrap();
    let n = mul(t.normal_rows(), [1., -1., 0.]);
    let tangent = [3., 3., 0.]; // A * [1,1,0]
    assert!((n[0] * tangent[0] + n[1] * tangent[1] + n[2] * tangent[2]).abs() < 1e-5);
}
#[test]
fn reflected_scale_reports_winding_and_keeps_normal_sign() {
    let t =
        EntityTransform::from_affine_rows([[-2., 0., 0., 0.], [0., 3., 0., 0.], [0., 0., 4., 0.]])
            .unwrap();
    assert!(t.mirrored());
    close(mul(t.normal_rows(), [1., 0., 0.]), [-0.5, 0., 0.]);
}
#[test]
fn invalid_inputs_return_errors_not_identity_fallbacks() {
    let mut m = ID;
    m[1] = m[0];
    assert_eq!(
        EntityTransform::from_affine_rows(m),
        Err(TransformError::Singular)
    );
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut m = ID;
        m[2][3] = bad;
        assert_eq!(
            EntityTransform::from_affine_rows(m),
            Err(TransformError::NonFinite)
        );
    }
    let mut m = ID;
    m[0][0] = f32::from_bits(1);
    assert_eq!(
        EntityTransform::from_affine_rows(m),
        Err(TransformError::Unrepresentable)
    );
}
#[test]
fn small_invertible_scale_is_not_arbitrarily_refused() {
    let t = EntityTransform::from_affine_rows([
        [1e-12, 0., 0., 0.],
        [0., 2e-12, 0., 0.],
        [0., 0., 3e-12, 0.],
    ])
    .unwrap();
    assert!(t.normal_rows().iter().flatten().all(|v| v.is_finite()));
}
#[test]
fn point_and_composition_overflow_are_explicit() {
    let t = EntityTransform::from_affine_rows([
        [f32::MAX, 0., 0., 0.],
        [0., 1., 0., 0.],
        [0., 0., 1., 0.],
    ])
    .unwrap();
    assert_eq!(
        t.transform_point([2., 0., 0.]),
        Err(TransformError::Unrepresentable)
    );
    assert_eq!(
        t.transform_point([f32::NAN, 0., 0.]),
        Err(TransformError::NonFinite)
    );
    assert_eq!(t.compose(&t), Err(TransformError::Unrepresentable));
}
