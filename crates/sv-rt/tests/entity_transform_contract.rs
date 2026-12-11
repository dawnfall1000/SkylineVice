//! CPU-only cross-contract check against the real native RT geometry consumer.
#![cfg(all(windows, target_arch = "x86_64"))]

#[path = "../../skylinevice-arena-host/src/prim/entity_transform.rs"]
mod entity_transform;

use entity_transform::EntityTransform;
use std::collections::HashSet;
use sv_rt::{
    startup_rt_build_seam::{
        BakedDecoder, IndexTriple, Input, Primitive, Raster, Row, Winding, Xyz, join_batch,
    },
    startup_rt_scene::GeometryKey,
};

struct NoBakedInput;
impl BakedDecoder for NoBakedInput {
    fn decode(
        &self,
        _: &[u8],
        _: &mut dyn FnMut(Primitive) -> anyhow::Result<()>,
    ) -> anyhow::Result<()> {
        panic!("dynamic affine fixture must not decode a baked asset")
    }
}

#[test]
fn helper_rows_match_actual_rt_geometry_point_application() -> anyhow::Result<()> {
    let source = [[2_f32, -3., 4.], [-1., 5., 2.], [7., 1., -2.]];
    let vertices: Vec<u8> = source
        .iter()
        .flatten()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let indices: Vec<u8> = [0_u32, 1, 2]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
    let key = GeometryKey {
        object: 1,
        generation: 1,
    };
    // Nonsymmetric signed scale/shear plus translation. This calls the actual
    // Raster::transform consumer, not a copied implementation of `apply`.
    for rows in [
        [[0., -3., 1., 13.], [2., 1., 0., -7.], [0., 0., 4., 5.]],
        [[-2., 1., 0., -8.], [0., 3., 1., 2.], [0., 0., 0.5, -17.]],
    ] {
        let transform = EntityTransform::from_affine_rows(rows)?;
        let raster = [Raster {
            vertices: &vertices,
            vertex_offset: 0,
            vertex_stride: 12,
            vertex_count: 3,
            xyz: Xyz::Float32x3,
            indices: &indices,
            index_triple_count: 1,
            primitive_count: 1,
            index: IndexTriple::U32,
            opaque: true,
            winding: Winding::AsStored,
            transform: transform.affine_rows(),
        }];
        let row = Row {
            key,
            revision: 1,
            material: 0,
            raster: &raster,
            input: Input::Dynamic,
        };
        let joined = join_batch(&[row], &HashSet::from([key]), &NoBakedInput)?.unwrap();
        let geometry = joined[0].geometry();
        assert_eq!(geometry.positions.len(), 4); // slot zero is the seam's inactive sentinel
        assert_eq!(geometry.triangles, &[[1, 2, 3]]);
        for (local, actual) in source.into_iter().zip(&geometry.positions[1..]) {
            assert_eq!(transform.transform_point(local)?, *actual);
        }
    }
    Ok(())
}
