//! Authored format-compatible data, NOT extracted title geometry or topology.
use super::*;
use crate::startup_rt_build_seam::{IDENTITY, IndexTriple, Raster, Winding, Xyz};
use crate::startup_rt_scene::{GeometryKey, Mutability};

pub(crate) fn packed_quad() -> Vec<u8> {
    // One leaf has primitive 0 in slot 0 and primitive 2 in slot 1.
    // Primitive 1 is absent. Reference 2 aliases primitive 0 with differing
    // bit31; the last reference is the empty locator. No hierarchy is invented.
    let end = 5 * 64 + 4 * 8;
    let mut bytes = vec![0u8; end];
    bytes[..8].copy_from_slice(b"PSR_BVHL");
    let mut put = |at: usize, value: u32| bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    for (at, value) in [
        (0x10, end as u32),
        (0x18, 0x22022068),
        (0x28, end as u32),
        (0x58, 5),
        (0x60, (end / 8) as u32),
        (0x68, 1),
        (0x6c, 1),
        (0x7c, 4),
        (0x8c, 40),
        (256, 0),
        (260, 1),
        (264, 2),
        (320, 0),
        (324, 1),
        (328, 2),
        (332, 0),
        (336, 1),
        (340, 3),
        (344, 1),
        (348, 0),
    ] {
        put(at, value);
    }
    bytes
}

pub(crate) fn quad_bytes() -> (Vec<u8>, Vec<u8>) {
    let positions = [
        [-0.5f32, 0., -0.5],
        [0.5, 0., -0.5],
        [0.5, 0., 0.5],
        [-0.5, 0., 0.5],
    ];
    let indices = [0u16, 1, 2, 0, 2, 3];
    (
        positions
            .into_iter()
            .flatten()
            .flat_map(f32::to_le_bytes)
            .collect(),
        indices.into_iter().flat_map(u16::to_le_bytes).collect(),
    )
}

pub(crate) fn raster<'a>(vertices: &'a [u8], indices: &'a [u8]) -> Raster<'a> {
    Raster {
        vertices,
        indices,
        vertex_offset: 0,
        vertex_stride: 12,
        vertex_count: 4,
        xyz: Xyz::Float32x3,
        index_triple_count: 2,
        primitive_count: 3,
        index: IndexTriple::U16,
        opaque: true,
        winding: Winding::AsStored,
        transform: [[1.5, 0., 0., 0.], [0., 1., 0., 1.], [0., 0., 1., 0.]],
    }
}

pub(crate) const KEY: GeometryKey = GeometryKey {
    object: 0xB4,
    generation: 7,
};
pub(crate) const SLOT: [[f32; 4]; 3] = [[1., 0., 0., 0.], [0., 1., 0., 1.], [0., 0., 1., 0.]];
pub(crate) const MAP: [u32; 3] = [1, u32::MAX, 0];

pub(crate) fn row<'a>(raster: &'a [Raster<'a>], packed: &'a [u8]) -> Row<'a> {
    Row {
        key: KEY,
        revision: 3,
        material: 11,
        raster,
        input: Input::Baked {
            packed,
            reservation: packed.len() as u64,
            slot_transform: SLOT,
        },
    }
}

#[test]
fn sparse_ids_alias_bit31_opacity_and_independent_winding_survive_join() {
    let packed = packed_quad();
    let (vertices, indices) = quad_bytes();
    let mut rasters = [raster(&vertices, &indices)];
    let maps = [PrimitiveMap {
        raster_geometry: 0,
        index_triples: &MAP,
    }];
    let prepared = prepare_bvh4(&row(&rasters, &packed), &maps).unwrap();
    assert_eq!(prepared.mode, ConversionMode::Bvh4ReferencesRebuilt);
    let geometry = prepared.geometry();
    assert_eq!(geometry.key, KEY);
    assert_eq!(
        (geometry.revision, geometry.material, geometry.mutability),
        (3, 11, Mutability::Static)
    );
    assert_eq!(geometry.positions[1], [-0.75, 2., -0.5]);
    assert_eq!(geometry.triangles, [[1, 3, 4], [0; 3], [1, 2, 3]]);
    let provenance = geometry.baked.unwrap();
    assert_eq!(provenance.opaque, [true, true, false]);
    assert_eq!(provenance.source_primitives, [0, 1, 2]);
    assert_eq!(provenance.source_geometries, [0, 0, 0]);
    rasters[0].winding = Winding::SwapFirstAndLast;
    let flipped = prepare_bvh4(&row(&rasters, &packed), &maps).unwrap();
    assert_eq!(flipped.geometry().triangles, [[4, 3, 1], [0; 3], [3, 2, 1]]);
}

#[test]
fn reconstruction_is_explicit_and_never_uses_packed_metadata() {
    let (vertices, indices) = quad_bytes();
    let mut rasters = [raster(&vertices, &indices)];
    rasters[0].primitive_count = 2;
    let mut input = Row {
        key: KEY,
        revision: 4,
        material: 12,
        raster: &rasters,
        input: Input::Reconstructed {
            mutability: Mutability::Static,
            slot_transform: SLOT,
        },
    };
    let prepared = reconstruct(&input).unwrap();
    assert_eq!(prepared.mode, ConversionMode::EngineGeometryReconstructed);
    let geometry = prepared.geometry();
    assert_eq!(geometry.triangles, [[1, 2, 3], [1, 3, 4]]);
    assert_eq!(geometry.positions[1], [-0.75, 2., -0.5]);
    assert_eq!(geometry.baked.unwrap().opaque, [true, true]);
    assert!(prepare_bvh4(&input, &[]).is_err());
    input.input = Input::Dynamic;
    assert!(reconstruct(&input).is_err());
}

#[test]
fn malformed_or_unproved_inputs_produce_actionable_errors() {
    let mut packed = packed_quad();
    let (vertices, indices) = quad_bytes();
    let rasters = [raster(&vertices, &indices)];
    let maps = [PrimitiveMap {
        raster_geometry: 0,
        index_triples: &MAP,
    }];
    let failure = |p: &[u8], m: &[PrimitiveMap<'_>]| {
        prepare_bvh4(&row(&rasters, p), m)
            .err()
            .unwrap()
            .to_string()
    };
    assert!(failure(&packed, &[]).contains("incomplete"));
    assert!(
        format!(
            "{:#}",
            prepare_bvh4(&row(&rasters, &packed[..340]), &maps)
                .err()
                .unwrap()
        )
        .contains("generation=7")
    );
    packed[0x1a] |= 4; // optional layout absent from the sampled semantic decoder
    assert!(
        format!(
            "{:#}",
            prepare_bvh4(&row(&rasters, &packed), &maps).err().unwrap()
        )
        .contains("UnsupportedLayout")
    );
    packed = packed_quad();
    packed[340] = 2; // alias now disagrees about opacity, not just bit31
    assert!(
        format!(
            "{:#}",
            prepare_bvh4(&row(&rasters, &packed), &maps).err().unwrap()
        )
        .contains("conflicting baked aliases")
    );
    packed = packed_quad();
    let bad = [PrimitiveMap {
        raster_geometry: 0,
        index_triples: &[1, u32::MAX, 2],
    }];
    assert!(
        format!(
            "{:#}",
            prepare_bvh4(&row(&rasters, &packed), &bad).err().unwrap()
        )
        .contains("index lease")
    );
    let short = [PrimitiveMap {
        raster_geometry: 0,
        index_triples: &[0],
    }];
    assert!(failure(&packed, &short).contains("mapping length"));
    assert!(reconstruct(&row(&rasters, &packed)).is_err());
}

#[test]
fn invalid_indices_nonfinite_transforms_and_oversized_domains_fail_without_allocating() {
    let packed = packed_quad();
    let (mut vertices, mut indices) = quad_bytes();
    let maps = [PrimitiveMap {
        raster_geometry: 0,
        index_triples: &MAP,
    }];
    indices[..2].copy_from_slice(&99u16.to_le_bytes());
    let rasters = [raster(&vertices, &indices)];
    let error = prepare_bvh4(&row(&rasters, &packed), &maps).err().unwrap();
    assert!(format!("{error:#}").contains("invalid/nonfinite raster vertices"));
    indices[..2].copy_from_slice(&0u16.to_le_bytes());
    vertices[..4].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(prepare_bvh4(&row(&[raster(&vertices, &indices)], &packed), &maps).is_err());
    let mut rasters = [raster(&vertices, &indices)];
    rasters[0].primitive_count = u32::MAX;
    let enormous = Row {
        key: KEY,
        revision: 1,
        material: 0,
        raster: &rasters,
        input: Input::Reconstructed {
            mutability: Mutability::Static,
            slot_transform: IDENTITY,
        },
    };
    assert!(format!("{:#}", reconstruct(&enormous).err().unwrap()).contains("budget"));
    rasters[0].primitive_count = 3;
    rasters[0].transform[0][0] = f32::INFINITY;
    assert!(prepare_bvh4(&row(&rasters, &packed), &maps).is_err());
}

#[test]
fn decoded_half_and_snorm_vertices_expand_u8_and_u32_indices() {
    for (xyz, index) in [
        (Xyz::Float16x4, IndexTriple::U8),
        (Xyz::Snorm16x4, IndexTriple::U32),
    ] {
        let coordinates = [[-1i16, -1i16], [1, -1], [1, 1], [-1, 1]];
        let mut vertices = Vec::new();
        for [x, z] in coordinates {
            for v in [x, 0, z, 0] {
                let encoded = if xyz == Xyz::Float16x4 {
                    if v < 0 {
                        0xb800u16
                    } else if v > 0 {
                        0x3800
                    } else {
                        0
                    }
                } else {
                    (v * 16384) as u16
                };
                vertices.extend_from_slice(&encoded.to_le_bytes());
            }
        }
        let indices = if index == IndexTriple::U8 {
            vec![0, 1, 2, 0, 2, 3]
        } else {
            [0u32, 1, 2, 0, 2, 3]
                .into_iter()
                .flat_map(u32::to_le_bytes)
                .collect()
        };
        let mut geometry = raster(&vertices, &indices);
        geometry.xyz = xyz;
        geometry.index = index;
        geometry.vertex_stride = 8;
        geometry.primitive_count = 2;
        let rasters = [geometry];
        let row = Row {
            key: KEY,
            revision: 1,
            material: 0,
            raster: &rasters,
            input: Input::Reconstructed {
                mutability: Mutability::Static,
                slot_transform: SLOT,
            },
        };
        let prepared = reconstruct(&row).unwrap();
        let geometry = prepared.geometry();
        assert_eq!(geometry.triangles, [[1, 2, 3], [1, 3, 4]]);
        assert!((geometry.positions[1][0] + 0.75).abs() < 0.0001);
        assert!((geometry.positions[1][2] + 0.5).abs() < 0.0001);
        assert_eq!(geometry.positions[1][1], 2.);
    }
}

#[test]
fn truncated_psr_headers_never_panic() {
    let packed = packed_quad();
    let (vertices, indices) = quad_bytes();
    let rasters = [raster(&vertices, &indices)];
    let maps = [PrimitiveMap {
        raster_geometry: 0,
        index_triples: &MAP,
    }];
    for end in 0..packed.len() {
        assert!(
            prepare_bvh4(&row(&rasters, &packed[..end]), &maps).is_err(),
            "prefix {end}"
        );
    }
}

#[test]
fn explicit_geometry_permutation_preserves_baked_source_ordinals() {
    let mut packed = vec![0u8; 416];
    packed[..8].copy_from_slice(b"PSR_BVHL");
    let mut put = |at: usize, value: u32| packed[at..at + 4].copy_from_slice(&value.to_le_bytes());
    for (at, value) in [
        (0x10, 416),
        (0x18, 0x22022068),
        (0x28, 416),
        (0x58, 6),
        (0x60, 52),
        (0x68, 2),
        (0x6c, 2),
        (0x7c, 4),
        (0x8c, 48),
        (256, 0),
        (260, 1),
        (264, 2),
        (320, 4),
        (324, 1),
        (328, 2),
        (384, 0),
        (388, 1),
        (392, 2),
        (396, 0),
        (400, 6),
        (404, 1),
        (408, 2),
        (412, 0),
    ] {
        put(at, value);
    }
    let (vertices, indices) = quad_bytes();
    let mut rasters = [raster(&vertices, &indices), raster(&vertices, &indices)];
    rasters[1].transform[0][3] = 3.;
    let maps = [
        PrimitiveMap {
            raster_geometry: 1,
            index_triples: &MAP,
        },
        PrimitiveMap {
            raster_geometry: 0,
            index_triples: &MAP,
        },
    ];
    let prepared = prepare_bvh4(&row(&rasters, &packed), &maps).unwrap();
    let geometry = prepared.geometry();
    let provenance = geometry.baked.unwrap();
    assert_eq!(
        [0, 2, 3, 5].map(|i| provenance.source_geometries[i]),
        [1, 1, 0, 0]
    );
    assert_eq!(
        [0, 2, 3, 5].map(|i| provenance.source_primitives[i]),
        [0, 2, 0, 2]
    );
    assert_eq!(geometry.triangles[0], [1, 3, 4]);
    assert_eq!(geometry.triangles[3], [5, 7, 8]);
    assert_eq!(geometry.positions[5], [2.25, 2., -0.5]);
    let duplicate = [maps[0], maps[0]];
    assert!(prepare_bvh4(&row(&rasters, &packed), &duplicate).is_err());
    let invalid = [
        PrimitiveMap {
            raster_geometry: 2,
            index_triples: &MAP,
        },
        maps[1],
    ];
    assert!(prepare_bvh4(&row(&rasters, &packed), &invalid).is_err());
}

#[test]
fn deformed_reconstruction_is_explicitly_unimplemented_and_padding_is_not_payload() {
    let packed = packed_quad();
    let (vertices, indices) = quad_bytes();
    let mut rasters = [raster(&vertices, &indices)];
    rasters[0].primitive_count = 2;
    let input = Row {
        key: KEY,
        revision: 1,
        material: 0,
        raster: &rasters,
        input: Input::Reconstructed {
            mutability: Mutability::Deformed,
            slot_transform: IDENTITY,
        },
    };
    assert!(format!("{:#}", reconstruct(&input).err().unwrap()).contains("shared skinning"));
    rasters[0].primitive_count = 3;
    let mut padded = packed.clone();
    padded.resize((32 << 20) + 1, 0);
    let maps = [PrimitiveMap {
        raster_geometry: 0,
        index_triples: &MAP,
    }];
    // The converter bounds the header's capacity, not unrelated lease padding.
    assert!(prepare_bvh4(&row(&rasters, &padded), &maps).is_ok());
}
