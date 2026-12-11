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

#[test]
fn full_homogeneous_model_matches_independent_matrix_product() {
    // Deliberately nonsymmetric, including local translation: catches a transpose,
    // reversed composition, or treating translation as a fourth basis vector.
    let outer = EntityTransform::from_affine_rows([
        [0., -3., 1., 13.],
        [2., 1., 0., -7.],
        [0., 0., 4., 5.],
    ])
    .unwrap();
    let inner =
        EntityTransform::from_affine_rows([[1., 2., 0., -4.], [0., 1., 0., 3.], [0., 0., -2., 6.]])
            .unwrap();
    let a = outer.model_rows();
    let b = inner.model_rows();
    let expected: [[f32; 4]; 4] =
        std::array::from_fn(|r| std::array::from_fn(|c| (0..4).map(|k| a[r][k] * b[k][c]).sum()));
    let composed = outer.compose(&inner).unwrap();
    assert_eq!(composed.model_rows(), expected);
    for p in [
        [0., 0., 0.],
        [1., 0., 0.],
        [0., 1., 0.],
        [0., 0., 1.],
        [2., -5., 7.],
    ] {
        let hp = [p[0], p[1], p[2], 1.];
        let projected = expected.map(|r| r.into_iter().zip(hp).map(|(x, y)| x * y).sum::<f32>());
        assert_eq!(projected[3], 1.);
        close(
            composed.transform_point(p).unwrap(),
            [projected[0], projected[1], projected[2]],
        );
    }
}

#[test]
fn off_center_mesh_is_not_recentred_and_explicit_mesh_local_offset_is_composed() {
    let entity = EntityTransform::from_affine_rows([
        [0., -3., 0., 10.],
        [2., 0., 0., 20.],
        [0., 0., 4., -7.],
    ])
    .unwrap();
    // Bounds center is deliberately nonzero; the helper never inspects bounds.
    close(entity.transform_point([2., 3., 4.]).unwrap(), [1., 24., 9.]);
    close(
        entity.transform_point([0., 0., 0.]).unwrap(),
        [10., 20., -7.],
    );
    let mesh_local = EntityTransform::from_affine_rows([
        [1., 0., 0., -2.],
        [0., 1., 0., -3.],
        [0., 0., 1., -4.],
    ])
    .unwrap();
    // Only the explicit supplied correction changes which local point is at position.
    close(
        entity
            .compose(&mesh_local)
            .unwrap()
            .transform_point([2., 3., 4.])
            .unwrap(),
        [10., 20., -7.],
    );
}

#[test]
fn rotated_nonuniform_signed_scales_preserve_normal_tangent_duality() {
    // Synthetic resolved affine fixtures, not a new title entity schema. Exact
    // quarter-turn + shear times signed scale; all 128 bases are invertible.
    let mut cases = 0;
    for sx in [-4., -0.5, 0.5, 4.] {
        for sy in [-3., -1., 1., 3.] {
            for sz in [-2., 2.] {
                for shear in [-0.75, -0.25, 0.25, 0.75] {
                    let rows = [
                        [0., -sy, -shear * sz, 9.],
                        [sx, shear * sy, 0., -13.],
                        [0., 0., sz, 17.],
                    ];
                    let transform = EntityTransform::from_affine_rows(rows).unwrap();
                    let linear = rows.map(|r| [r[0], r[1], r[2]]);
                    let normal = transform.normal_rows();
                    // A^T * N = I, independent of any chosen normal/tangent pair.
                    for i in 0..3 {
                        for j in 0..3 {
                            let v: f32 = (0..3).map(|k| linear[k][i] * normal[k][j]).sum();
                            assert!((v - if i == j { 1. } else { 0. }).abs() < 2e-6);
                        }
                    }
                    let n = mul(normal, [1., -2., 1.]);
                    for tangent in [[2., 1., 0.], [1., 1., 1.]] {
                        let t = mul(linear, tangent);
                        let dot: f32 = n.into_iter().zip(t).map(|(a, b)| a * b).sum();
                        assert!(dot.abs() < 1e-5, "normal={n:?}, tangent={t:?}");
                    }
                    assert_eq!(transform.mirrored(), sx * sy * sz < 0.);
                    cases += 1;
                }
            }
        }
    }
    assert_eq!(cases, 128);
}

#[test]
fn normal_data_is_translation_independent_and_recomputed_after_composition() {
    let a =
        EntityTransform::from_affine_rows([[2., 1., 0., 0.], [0., 3., 0., 0.], [0., 0., -4., 0.]])
            .unwrap();
    let b = EntityTransform::from_affine_rows([
        [2., 1., 0., 1000.],
        [0., 3., 0., -2000.],
        [0., 0., -4., 3000.],
    ])
    .unwrap();
    assert_eq!(a.normal_rows(), b.normal_rows());
    let c = a.compose(&b).unwrap();
    assert!(!c.mirrored()); // two reflections cancel
    assert_ne!(c.normal_rows(), a.normal_rows());
    let linear = c.affine_rows().map(|r| [r[0], r[1], r[2]]);
    let n = mul(c.normal_rows(), [1., -1., 0.]);
    let t = mul(linear, [1., 1., 0.]);
    assert!(n.into_iter().zip(t).map(|(a, b)| a * b).sum::<f32>().abs() < 1e-5);
}

#[test]
fn zero_scale_and_nonfinite_basis_or_position_are_explicit_errors() {
    for axis in 0..3 {
        let mut rows = ID;
        rows[axis][axis] = 0.;
        assert_eq!(
            EntityTransform::from_affine_rows(rows),
            Err(TransformError::Singular)
        );
    }
    for lane in 0..12 {
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut rows = ID;
            rows[lane / 4][lane % 4] = bad;
            assert_eq!(
                EntityTransform::from_affine_rows(rows),
                Err(TransformError::NonFinite)
            );
        }
    }
    assert_eq!(
        EntityTransform::from_basis_and_position(
            [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
            [0., f32::NAN, 0.]
        ),
        Err(TransformError::NonFinite)
    );
}

#[test]
fn underflow_is_not_silently_zeroed_and_extreme_uniform_scales_are_supported() {
    let small = EntityTransform::from_affine_rows([
        [1e-30, 0., 0., 0.],
        [0., 1e-30, 0., 0.],
        [0., 0., 1e-30, 0.],
    ])
    .unwrap();
    assert_eq!(
        small.transform_point([1e-30, 0., 0.]),
        Err(TransformError::Unrepresentable)
    );
    assert_eq!(small.compose(&small), Err(TransformError::Unrepresentable));
    let large = EntityTransform::from_affine_rows([
        [1e30, 0., 0., 0.],
        [0., 1e30, 0., 0.],
        [0., 0., 1e30, 0.],
    ])
    .unwrap();
    close(
        small
            .compose(&large)
            .unwrap()
            .transform_point([1., 2., 3.])
            .unwrap(),
        [1., 2., 3.],
    );
}
