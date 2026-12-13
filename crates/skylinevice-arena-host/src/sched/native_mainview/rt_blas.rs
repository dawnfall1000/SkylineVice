//! Static raster snapshot of the ordered geometry rows selected by 064060F0.
//! Instance placement stays outside the BLAS. The reconstruction preserves
//! each selected row's ordinal and its local triangle order for hit lookups.
use anyhow::{Context, Result, ensure};
use std::mem::{size_of, size_of_val};
use sv_rt::{
    startup_rt_baked::{Prepared, reconstruct},
    startup_rt_build_seam::{IDENTITY, IndexTriple, Input, Raster, Row, Winding, Xyz},
    startup_rt_scene::{GeometryKey, Mutability},
};

#[derive(Clone, Copy)]
pub(super) struct Part<'a> {
    pub(super) positions: &'a [[f32; 3]],
    pub(super) triangles: &'a [[u32; 3]],
    pub(super) opaque: bool,
    pub(super) reversed: bool,
}

impl<'a> Part<'a> {
    fn raster(&self) -> Result<Raster<'a>> {
        let vertex_count = u32::try_from(self.positions.len()).context("too many RT positions")?;
        let count = u32::try_from(self.triangles.len()).context("too many RT triangles")?;
        ensure!(vertex_count != 0 && count != 0, "empty RT geometry row");
        ensure!(
            self.positions.iter().flatten().all(|v| v.is_finite()),
            "nonfinite RT position"
        );
        ensure!(
            self.triangles.iter().flatten().all(|&i| i < vertex_count),
            "RT triangle outside local vertex range 0..{vertex_count}"
        );

        const { assert!(cfg!(target_endian = "little")) };
        // SAFETY: Both borrowed slices contain fully initialized, padding-free
        // three-element arrays of 32-bit scalars. The byte views are read-only,
        // span exactly those slices and retain the same input lifetime.
        let (vertices, indices) = unsafe {
            (
                std::slice::from_raw_parts(
                    self.positions.as_ptr().cast(),
                    size_of_val(self.positions),
                ),
                std::slice::from_raw_parts(
                    self.triangles.as_ptr().cast(),
                    size_of_val(self.triangles),
                ),
            )
        };
        Ok(Raster {
            vertices,
            vertex_offset: 0,
            vertex_stride: size_of::<[f32; 3]>(),
            vertex_count,
            xyz: Xyz::Float32x3,
            indices,
            index_triple_count: count,
            primitive_count: count,
            index: IndexTriple::U32,
            opaque: self.opaque,
            // 013659AD selects callback 5-113 for descriptor bit 2.
            // It exchanges v6 and v8 at +140h/+148h, leaving v7 intact.
            winding: if self.reversed {
                Winding::SwapFirstAndLast
            } else {
                Winding::AsStored
            },
            transform: IDENTITY,
        })
    }
}

pub(super) fn prepare(
    key: GeometryKey,
    revision: u64,
    material: u32,
    parts: &[Part<'_>],
) -> Result<Prepared> {
    ensure!(
        key.generation != 0 && revision != 0,
        "missing RT geometry generation or revision"
    );
    ensure!(!parts.is_empty(), "empty RT geometry set");
    u32::try_from(parts.len()).context("too many RT geometry rows")?;
    let mut raster = Vec::new();
    raster.try_reserve_exact(parts.len())?;
    for (ordinal, part) in parts.iter().enumerate() {
        raster.push(
            part.raster()
                .with_context(|| format!("RT geometry row {ordinal}"))?,
        );
    }
    // reconstruct checks cumulative index/vertex limits and copies both
    // streams into Prepared before any borrowed engine storage is released.
    reconstruct(&Row {
        key,
        revision,
        material,
        raster: &raster,
        input: Input::Reconstructed {
            mutability: Mutability::Static,
            slot_transform: IDENTITY,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sv_rt::startup_rt_baked::ConversionMode;

    const KEY: GeometryKey = GeometryKey {
        object: 0x1234,
        generation: 7,
    };
    const PART: Part<'static> = Part {
        positions: &[[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]],
        triangles: &[[2, 0, 1]],
        opaque: false,
        reversed: false,
    };

    #[test]
    fn ccw_callback_exchanges_outer_corners_without_changing_hit_order() -> Result<()> {
        let first = Part {
            triangles: &[[0, 1, 2], [2, 0, 1]],
            ..PART
        };
        let second = Part {
            reversed: true,
            ..first
        };
        let prepared = prepare(KEY, 11, 42, &[first, second])?;
        let g = prepared.geometry();
        assert_eq!(g.triangles, [[1, 2, 3], [3, 1, 2], [6, 5, 4], [5, 4, 6]]);
        let remap = g.baked.unwrap();
        assert_eq!(remap.source_geometries, [0, 0, 1, 1]);
        assert_eq!(remap.source_primitives, [0, 1, 0, 1]);
        assert_eq!(remap.opaque, [false; 4]);
        Ok(())
    }

    #[test]
    fn mixed_rows_retain_local_primitive_ids_and_winding() -> Result<()> {
        let prepared = {
            let positions = [[1., 1., 2.], [2., 1., 2.], [2., 2., 2.], [1., 2., 2.]];
            let first = Part {
                positions: &positions,
                triangles: &[[0, 1, 2], [2, 3, 0]],
                opaque: true,
                reversed: false,
            };
            prepare(KEY, 11, 42, &[first, PART])?
        };
        assert_eq!(prepared.mode, ConversionMode::EngineGeometryReconstructed);
        let g = prepared.geometry();
        assert_eq!((g.key, g.revision, g.material), (KEY, 11, 42));
        assert_eq!(g.mutability, Mutability::Static);
        // The shared join reserves vertex zero for inactive slots.
        assert_eq!(g.positions[1], [1., 1., 2.]);
        assert_eq!(&g.positions[5..], PART.positions);
        assert_eq!(g.triangles, [[1, 2, 3], [3, 4, 1], [7, 5, 6]]);
        let remap = g.baked.unwrap();
        assert_eq!(remap.opaque, [true, true, false]);
        assert_eq!(remap.source_geometries, [0, 0, 1]);
        assert_eq!(remap.source_primitives, [0, 1, 0]);
        Ok(())
    }

    #[test]
    fn missing_identity_and_empty_inputs_fail() {
        let missing = GeometryKey {
            generation: 0,
            ..KEY
        };
        assert!(prepare(missing, 1, 0, &[PART]).is_err());
        assert!(prepare(KEY, 0, 0, &[PART]).is_err());
        assert!(prepare(KEY, 1, 0, &[]).is_err());
        for empty in [
            Part {
                positions: &[],
                ..PART
            },
            Part {
                triangles: &[],
                ..PART
            },
        ] {
            assert!(prepare(KEY, 1, 0, &[PART, empty]).is_err());
        }
    }

    #[test]
    fn rows_cannot_reference_the_next_part_or_hide_nonfinite_vertices() {
        let invalid = Part {
            triangles: &[[1, 2, 3]],
            ..PART
        };
        assert!(prepare(KEY, 1, 0, &[invalid, PART]).is_err());
        for value in [f32::NAN, f32::INFINITY] {
            let mut positions = PART.positions.to_vec();
            positions.push([0., value, 0.]);
            let bad = Part {
                positions: &positions,
                ..PART
            };
            assert!(prepare(KEY, 1, 0, &[bad]).is_err());
        }
    }
}
