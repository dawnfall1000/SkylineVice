//! CPU-only regular-grid terrain conversion; no renderer, texture or title-memory access.
//!
//! No mock heightfield existed upstream. This module supplies an explicit input contract and
//! a synthetic CPU fixture, not a reconstruction of retail terrain/job 72. Coordinates and UVs
//! are caller data: no implicit axis swap, unit scale, world extent, UV flip or camera transform.
//! See `docs/engine/cpu-terrain-conversion.md` for source references and integration limits.

use std::fmt;

/// Borrowed row-major height grid. Samples include both outer edges; there are
/// `(columns - 1) * (rows - 1)` cells. Holes, skirts and LOD stitching are not implied.
///
/// `position(c,r) = origin + c*column_step + r*row_step + heights[r*columns+c]*height_axis`.
/// Heights are scalar displacements, NOT normalized texture values or absolute world Z.
/// To use absolute Z heights, set origin.z=0 and height_axis=[0,0,1] explicitly.
/// Axis vectors can encode any handedness, units and height scale. They must be independent.
/// Independence uses an exact-zero f64 determinant, not a conditioning tolerance.
/// UVs use the same affine expression with two-component steps; callers choose tiling/flip.
#[derive(Clone, Copy, Debug)]
pub struct TerrainGrid<'a> {
    pub columns: u32,
    pub rows: u32,
    pub heights: &'a [f32],
    pub origin: [f32; 3],
    pub column_step: [f32; 3],
    pub row_step: [f32; 3],
    pub height_axis: [f32; 3],
    pub uv_origin: [f32; 2],
    pub uv_column_step: [f32; 2],
    pub uv_row_step: [f32; 2],
    pub winding: Winding,
}

/// Object-space order, not a promise about post-projection Vulkan front faces.
/// Normals follow the emitted triangles. Neither choice implies that a title axis is up.
/// To face along height_axis, choose ColumnCrossRow when (column x row).height_axis
/// is positive, otherwise RowCrossColumn. No automatic winding reversal is performed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Winding {
    /// Flat triangles face column_step cross row_step.
    ColumnCrossRow,
    /// Reverse each triangle: flat normals face row_step cross column_step.
    RowCrossColumn,
}

/// Explicit interleaved CPU layout: stride 32, position @0, normal @12, UV @24.
/// All attributes are f32: R32G32B32_SFLOAT, R32G32B32_SFLOAT, R32G32_SFLOAT.
/// This is NOT the retail 24-byte immediate/VT page vertex (which has packed color, no normal).
/// Integration must supply a matching engine declaration/material; none is installed here.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TerrainVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
}

/// Inclusive axis-aligned bounds over emitted f32 positions, in the supplied world basis.
/// repr(C), min @0, max @12, size 24. No sentinel empty-bounds representation is used.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TerrainBounds {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct TerrainMesh {
    pub vertices: Vec<TerrainVertex>,
    /// Triangle list, exactly six indices per cell; 4-byte u32 / Vulkan UINT32.
    /// Diagonal connects (column+1,row) to (column,row+1). No primitive restart.
    pub indices: Vec<u32>,
    pub bounds: TerrainBounds,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TerrainError {
    TooFewSamples,
    CountOverflow,
    HeightCount { expected: usize, actual: usize },
    NonFiniteInput,
    DependentAxes,
    NonFiniteOutput,
    DegenerateTriangle { triangle: usize },
    RoundedOrientationLost { triangle: usize },
    DegenerateNormal { vertex: usize },
    AllocationFailed,
}

impl fmt::Display for TerrainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "terrain conversion: {self:?}")
    }
}
impl std::error::Error for TerrainError {}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f64; 3] {
    std::array::from_fn(|i| f64::from(a[i]) - f64::from(b[i]))
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}
fn reserved<T>(count: usize) -> Result<Vec<T>, TerrainError> {
    let mut out = Vec::new();
    out.try_reserve_exact(count)
        .map_err(|_| TerrainError::AllocationFailed)?;
    Ok(out)
}

/// Convert all samples on the CPU, borrowing input and returning owned output.
/// Smooth normals are area-weighted sums of incident triangle crosses, normalized once.
/// Computation uses f64 intermediates; bounds and normal generation use the actual f32
/// positions emitted. Rounding-collapsed triangles are errors, never silently zero normals.
///
/// Errors include malformed/nonfinite input, dependent basis axes, nonrepresentable counts,
/// allocation failure, nonfinite output and collapsed geometry. No global state is changed.
/// No texture/GPU/world-input/render-loop dependency is needed to call this function.
pub fn convert_terrain(grid: &TerrainGrid<'_>) -> Result<TerrainMesh, TerrainError> {
    if grid.columns < 2 || grid.rows < 2 {
        return Err(TerrainError::TooFewSamples);
    }
    let count = u64::from(grid.columns) * u64::from(grid.rows);
    // Draw APIs have u32 counts; keep both vertex and index counts representable.
    let indices = u64::from(grid.columns - 1)
        .checked_mul(u64::from(grid.rows - 1))
        .and_then(|n| n.checked_mul(6))
        .ok_or(TerrainError::CountOverflow)?;
    if count > u64::from(u32::MAX) || indices > u64::from(u32::MAX) {
        return Err(TerrainError::CountOverflow);
    }
    let count = usize::try_from(count).map_err(|_| TerrainError::CountOverflow)?;
    let index_count = usize::try_from(indices).map_err(|_| TerrainError::CountOverflow)?;
    if grid.heights.len() != count {
        return Err(TerrainError::HeightCount {
            expected: count,
            actual: grid.heights.len(),
        });
    }
    if !grid
        .origin
        .iter()
        .chain(&grid.column_step)
        .chain(&grid.row_step)
        .chain(&grid.height_axis)
        .chain(&grid.uv_origin)
        .chain(&grid.uv_column_step)
        .chain(&grid.uv_row_step)
        .chain(grid.heights)
        .all(|x| x.is_finite())
    {
        return Err(TerrainError::NonFiniteInput);
    }
    let determinant = dot(
        cross(
            grid.column_step.map(f64::from),
            grid.row_step.map(f64::from),
        ),
        grid.height_axis.map(f64::from),
    );
    if determinant == 0.0 {
        return Err(TerrainError::DependentAxes);
    }

    let mut vertices = reserved(count)?;
    let mut indices = reserved(index_count)?;
    let mut normal_sums = reserved(count)?;
    normal_sums.resize(count, [0.0_f64; 3]);
    let mut bounds = TerrainBounds {
        min: [f32::INFINITY; 3],
        max: [f32::NEG_INFINITY; 3],
    };
    for r in 0..grid.rows {
        for c in 0..grid.columns {
            let height = grid.heights[r as usize * grid.columns as usize + c as usize];
            let position = std::array::from_fn(|i| {
                (f64::from(grid.origin[i])
                    + f64::from(c) * f64::from(grid.column_step[i])
                    + f64::from(r) * f64::from(grid.row_step[i])
                    + f64::from(height) * f64::from(grid.height_axis[i])) as f32
            });
            let uv = std::array::from_fn(|i| {
                (f64::from(grid.uv_origin[i])
                    + f64::from(c) * f64::from(grid.uv_column_step[i])
                    + f64::from(r) * f64::from(grid.uv_row_step[i])) as f32
            });
            if !position.iter().chain(&uv).all(|x| x.is_finite()) {
                return Err(TerrainError::NonFiniteOutput);
            }
            for i in 0..3 {
                bounds.min[i] = bounds.min[i].min(position[i]);
                bounds.max[i] = bounds.max[i].max(position[i]);
            }
            vertices.push(TerrainVertex {
                position,
                normal: [0.0; 3],
                uv,
            });
        }
    }
    for r in 0..grid.rows - 1 {
        for c in 0..grid.columns - 1 {
            let a = r * grid.columns + c;
            let b = a + 1;
            let d = a + grid.columns;
            for mut triangle in [[a, b, d], [b, d + 1, d]] {
                if grid.winding == Winding::RowCrossColumn {
                    triangle.swap(1, 2);
                }
                indices.extend_from_slice(&triangle);
            }
        }
    }
    for (number, tri) in indices.chunks_exact(3).enumerate() {
        let [a, b, c] = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
        let face = cross(
            sub(vertices[b].position, vertices[a].position),
            sub(vertices[c].position, vertices[a].position),
        );
        if dot(face, face) == 0.0 {
            return Err(TerrainError::DegenerateTriangle { triangle: number });
        }
        // A height graph has the same signed projected area for every triangle.
        // Reject nonzero-area faces that f32 quantization has flattened/flipped
        // in that projection, instead of silently changing the requested winding.
        let expected_sign = match grid.winding {
            Winding::ColumnCrossRow => determinant.signum(),
            Winding::RowCrossColumn => -determinant.signum(),
        };
        if dot(face, grid.height_axis.map(f64::from)) * expected_sign <= 0.0 {
            return Err(TerrainError::RoundedOrientationLost { triangle: number });
        }
        for index in [a, b, c] {
            for (dst, src) in normal_sums[index].iter_mut().zip(face) {
                *dst += src;
            }
        }
    }
    for (index, (vertex, sum)) in vertices.iter_mut().zip(normal_sums).enumerate() {
        let length = dot(sum, sum).sqrt();
        if length == 0.0 || !length.is_finite() {
            return Err(TerrainError::DegenerateNormal { vertex: index });
        }
        vertex.normal = sum.map(|v| (v / length) as f32);
    }
    Ok(TerrainMesh {
        vertices,
        indices,
        bounds,
    })
}

/// New synthetic CPU smoke input, NOT retail world data or the title's world extent.
/// Explicit fixture choices: right-handed X/Y plane, +Z displacement, 2/3 world units
/// per column/row, UV [0,1] across the full grid, front normal towards +Z.
/// A sloped plane makes axis/scale/normal mistakes observable, unlike a flat quad.
/// No runtime or world-input entry point consumes this fixture automatically.
pub mod smoke_fixture {
    use super::{TerrainGrid, Winding};
    pub const HEIGHTS: [f32; 6] = [0.0, 1.0, 2.0, 2.0, 3.0, 4.0];
    pub fn terrain() -> TerrainGrid<'static> {
        TerrainGrid {
            columns: 3,
            rows: 2,
            heights: &HEIGHTS,
            origin: [10.0, -6.0, 5.0],
            column_step: [2.0, 0.0, 0.0],
            row_step: [0.0, 3.0, 0.0],
            height_axis: [0.0, 0.0, 1.0],
            uv_origin: [0.0, 0.0],
            uv_column_step: [0.5, 0.0],
            uv_row_step: [0.0, 1.0],
            winding: Winding::ColumnCrossRow,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) {
        assert!((a - b).abs() < 1e-6, "{a} != {b}");
    }

    #[test]
    fn explicit_renderer_layout() {
        use std::mem::{align_of, offset_of, size_of};
        assert_eq!(size_of::<TerrainVertex>(), 32);
        assert_eq!(align_of::<TerrainVertex>(), 4);
        assert_eq!(offset_of!(TerrainVertex, position), 0);
        assert_eq!(offset_of!(TerrainVertex, normal), 12);
        assert_eq!(offset_of!(TerrainVertex, uv), 24);
        assert_eq!(size_of::<TerrainBounds>(), 24);
        assert_eq!(align_of::<TerrainBounds>(), 4);
        assert_eq!(offset_of!(TerrainBounds, min), 0);
        assert_eq!(offset_of!(TerrainBounds, max), 12);
        assert_eq!(size_of::<u32>(), 4);
    }

    #[test]
    fn mock_slope_positions_uvs_topology_normals_and_bounds() {
        let mesh = convert_terrain(&smoke_fixture::terrain()).unwrap();
        assert_eq!(mesh.vertices.len(), 6);
        assert_eq!(mesh.indices, [0, 1, 3, 1, 4, 3, 1, 2, 4, 2, 5, 4]);
        assert_eq!(
            mesh.bounds,
            TerrainBounds {
                min: [10.0, -6.0, 5.0],
                max: [14.0, -3.0, 9.0]
            }
        );
        assert_eq!(mesh.vertices[0].position, [10.0, -6.0, 5.0]);
        assert_eq!(mesh.vertices[5].position, [14.0, -3.0, 9.0]);
        assert_eq!(mesh.vertices[4].uv, [0.5, 1.0]);
        assert_eq!(mesh.vertices[5].uv, [1.0, 1.0]);
        // Independent analytic plane: normal = normalize((-1/2,-2/3,1)) = (-3,-4,6)/sqrt(61).
        let expected = [-3.0_f32, -4.0, 6.0].map(|v| v / 61.0_f32.sqrt());
        for v in &mesh.vertices {
            for i in 0..3 {
                close(v.normal[i], expected[i]);
                assert!(mesh.bounds.min[i] <= v.position[i] && v.position[i] <= mesh.bounds.max[i]);
            }
            close(v.normal.iter().map(|n| n * n).sum::<f32>(), 1.0);
        }
        assert!(
            mesh.indices
                .iter()
                .all(|&i| (i as usize) < mesh.vertices.len())
        );
    }

    #[test]
    fn winding_reverses_indices_and_normals_not_positions_or_uvs() {
        let mut grid = smoke_fixture::terrain();
        let a = convert_terrain(&grid).unwrap();
        grid.winding = Winding::RowCrossColumn;
        let b = convert_terrain(&grid).unwrap();
        assert_eq!(a.bounds, b.bounds);
        for (x, y) in a.indices.chunks_exact(3).zip(b.indices.chunks_exact(3)) {
            assert_eq!(x, [y[0], y[2], y[1]]);
        }
        for (x, y) in a.vertices.iter().zip(&b.vertices) {
            assert_eq!(x.position, y.position);
            assert_eq!(x.uv, y.uv);
            for i in 0..3 {
                close(x.normal[i], -y.normal[i]);
            }
        }
    }

    #[test]
    fn caller_controls_axes_height_scale_uv_flip_and_world_extent() {
        let mut grid = smoke_fixture::terrain();
        grid.origin = [0.0; 3];
        grid.column_step = [2.0, 0.0, 0.0];
        grid.row_step = [0.0, 0.0, 3.0];
        grid.height_axis = [0.0, 10.0, 0.0];
        grid.uv_origin = [0.0, 1.0];
        grid.uv_row_step = [0.0, -1.0];
        let mesh = convert_terrain(&grid).unwrap();
        assert_eq!(mesh.vertices[5].position, [4.0, 40.0, 3.0]);
        assert_eq!(mesh.vertices[5].uv, [1.0, 0.0]);
        assert_eq!(mesh.bounds.max, [4.0, 40.0, 3.0]);
        assert!(mesh.vertices.iter().all(|v| v.normal[1] < 0.0));
    }

    #[test]
    fn rejects_bad_counts_nonfinite_and_dependent_basis() {
        let base = smoke_fixture::terrain();
        let mut g = base;
        g.rows = 1;
        assert_eq!(convert_terrain(&g), Err(TerrainError::TooFewSamples));
        g = base;
        g.heights = &[];
        assert_eq!(
            convert_terrain(&g),
            Err(TerrainError::HeightCount {
                expected: 6,
                actual: 0
            })
        );
        g = base;
        g.columns = u32::MAX;
        g.rows = u32::MAX;
        assert_eq!(convert_terrain(&g), Err(TerrainError::CountOverflow));
        g = base;
        g.origin[0] = f32::NAN;
        assert_eq!(convert_terrain(&g), Err(TerrainError::NonFiniteInput));
        g = base;
        g.heights = &[0.0, 1.0, 2.0, 2.0, 3.0, f32::INFINITY];
        assert_eq!(convert_terrain(&g), Err(TerrainError::NonFiniteInput));
        g = base;
        g.height_axis = g.column_step;
        assert_eq!(convert_terrain(&g), Err(TerrainError::DependentAxes));
    }

    #[test]
    fn flat_grid_and_negative_heights_have_finite_normals_and_tight_bounds() {
        let mut g = smoke_fixture::terrain();
        g.heights = &[-2.0; 6];
        let m = convert_terrain(&g).unwrap();
        assert_eq!(m.bounds.min, [10.0, -6.0, 3.0]);
        assert_eq!(m.bounds.max, [14.0, -3.0, 3.0]);
        assert!(m.vertices.iter().all(|v| v.normal == [0.0, 0.0, 1.0]));
    }

    #[test]
    fn rejects_output_overflow_and_f32_collapsed_edges() {
        let mut g = smoke_fixture::terrain();
        g.column_step[0] = f32::MAX;
        assert_eq!(convert_terrain(&g), Err(TerrainError::NonFiniteOutput));
        g = smoke_fixture::terrain();
        g.origin = [1e30; 3];
        assert!(matches!(
            convert_terrain(&g),
            Err(TerrainError::DegenerateTriangle { .. })
        ));
    }

    #[test]
    fn rejects_nonzero_faces_with_rounding_lost_projected_winding() {
        let mut g = smoke_fixture::terrain();
        g.origin = [1e30, 0.0, 0.0];
        g.column_step = [1.0, 0.0, 1.0];
        g.row_step = [0.0, 1.0, 0.0];
        // X steps disappear, but Z steps survive: face cross is nonzero and
        // perpendicular to the height axis, so the grid's projected winding is lost.
        assert_eq!(
            convert_terrain(&g),
            Err(TerrainError::RoundedOrientationLost { triangle: 0 })
        );
    }

    // Independent validation cases: do not use the converter's cross/dot helpers
    // to derive expectations, so a shared axis/order mistake cannot self-validate.
    #[test]
    fn all_smoke_samples_and_triangle_faces_match_explicit_world_coordinates() {
        let mesh = convert_terrain(&smoke_fixture::terrain()).unwrap();
        let positions = [
            [10.0, -6.0, 5.0],
            [12.0, -6.0, 6.0],
            [14.0, -6.0, 7.0],
            [10.0, -3.0, 7.0],
            [12.0, -3.0, 8.0],
            [14.0, -3.0, 9.0],
        ];
        let uvs = [
            [0.0, 0.0],
            [0.5, 0.0],
            [1.0, 0.0],
            [0.0, 1.0],
            [0.5, 1.0],
            [1.0, 1.0],
        ];
        let _: &[u32] = &mesh.indices; // Compile-time index element contract.
        for (i, vertex) in mesh.vertices.iter().enumerate() {
            assert_eq!(vertex.position, positions[i]);
            assert_eq!(vertex.uv, uvs[i]);
        }
        for tri in mesh.indices.chunks_exact(3) {
            let [a, b, c] = [
                positions[tri[0] as usize],
                positions[tri[1] as usize],
                positions[tri[2] as usize],
            ];
            let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            assert_eq!(
                [
                    u[1] * v[2] - u[2] * v[1],
                    u[2] * v[0] - u[0] * v[2],
                    u[0] * v[1] - u[1] * v[0]
                ],
                [-3.0, -4.0, 6.0],
            );
        }
    }

    #[test]
    fn nonplanar_normals_are_area_weighted_not_flat_or_face_normal_averages() {
        let heights = [0.0, 0.0, 0.0, 2.0];
        let mut g = smoke_fixture::terrain();
        g.columns = 2;
        g.rows = 2;
        g.heights = &heights;
        g.origin = [0.0; 3];
        g.column_step = [1.0, 0.0, 0.0];
        g.row_step = [0.0, 1.0, 0.0];
        let m = convert_terrain(&g).unwrap();
        assert_eq!(m.indices, [0, 1, 2, 1, 3, 2]);
        assert_eq!(
            m.bounds,
            TerrainBounds {
                min: [0.0; 3],
                max: [1.0, 1.0, 2.0]
            }
        );
        // Face crosses are (0,0,1) and (-2,-2,1), of unequal area.
        let shared = [-1.0_f32, -1.0, 1.0].map(|x| x / 3.0_f32.sqrt());
        let expected = [
            [0.0, 0.0, 1.0],
            shared,
            shared,
            [-2.0 / 3.0, -2.0 / 3.0, 1.0 / 3.0],
        ];
        for (vertex, normal) in m.vertices.iter().zip(expected) {
            for i in 0..3 {
                close(vertex.normal[i], normal[i]);
            }
        }
        assert_eq!(heights, [0.0, 0.0, 0.0, 2.0]); // Borrowed input remains unchanged.
    }

    #[test]
    fn rectangular_topology_has_one_surface_no_holes_or_duplicate_triangles() {
        use std::collections::{BTreeMap, BTreeSet};
        for rows in 2..=6 {
            for columns in 2..=7 {
                let heights: Vec<_> = (0..rows * columns).map(|i| (i % 5) as f32 - 2.0).collect();
                for winding in [Winding::ColumnCrossRow, Winding::RowCrossColumn] {
                    let mut g = smoke_fixture::terrain();
                    g.rows = rows;
                    g.columns = columns;
                    g.heights = &heights;
                    g.winding = winding;
                    let mesh = convert_terrain(&g).unwrap();
                    assert_eq!(mesh.vertices.len(), (rows * columns) as usize);
                    assert_eq!(
                        mesh.indices.len(),
                        (6 * (rows - 1) * (columns - 1)) as usize
                    );
                    let mut triangles = BTreeSet::new();
                    let mut edges = BTreeMap::<(u32, u32), (usize, i32)>::new();
                    for tri in mesh.indices.chunks_exact(3) {
                        assert!(tri.iter().all(|&i| (i as usize) < mesh.vertices.len()));
                        let mut key = [tri[0], tri[1], tri[2]];
                        key.sort_unstable();
                        assert!(triangles.insert(key), "duplicate triangle");
                        let p = |i: u32| mesh.vertices[i as usize].position;
                        let (a, b, c) = (p(tri[0]), p(tri[1]), p(tri[2]));
                        let z_cross = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
                        assert_eq!(
                            z_cross,
                            if winding == Winding::ColumnCrossRow {
                                6.0
                            } else {
                                -6.0
                            }
                        );
                        for (a, b) in [(tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])] {
                            let entry = edges.entry((a.min(b), a.max(b))).or_default();
                            entry.0 += 1;
                            entry.1 += if a < b { 1 } else { -1 };
                        }
                    }
                    let mut boundary = 0;
                    for (uses, direction) in edges.values() {
                        match uses {
                            1 => boundary += 1,
                            2 => assert_eq!(
                                *direction, 0,
                                "shared edge must have opposite directions"
                            ),
                            _ => panic!("non-manifold edge used {uses} times"),
                        }
                    }
                    assert_eq!(boundary, 2 * (rows + columns - 2));
                    for v in &mesh.vertices {
                        close(v.normal.iter().map(|n| n * n).sum(), 1.0);
                        assert_eq!(v.normal[2] > 0.0, winding == Winding::ColumnCrossRow);
                        for axis in 0..3 {
                            assert!(
                                v.position[axis] >= mesh.bounds.min[axis]
                                    && v.position[axis] <= mesh.bounds.max[axis]
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn oblique_basis_preserves_explicit_positions_plane_normal_and_tiled_uvs() {
        let mut g = smoke_fixture::terrain();
        g.column_step = [2.0, 0.0, 1.0];
        g.row_step = [1.0, 3.0, 0.0];
        g.height_axis = [1.0, 0.0, 2.0];
        g.uv_origin = [2.0, -1.0];
        g.uv_column_step = [2.0, 0.25];
        g.uv_row_step = [-0.5, -3.0];
        let m = convert_terrain(&g).unwrap();
        // Independent oracle: all samples lie on -3*x-y+3*z = -9.
        // This checks a non-orthogonal, non-unit basis, not just axis permutations.
        let positions = [
            [10.0, -6.0, 5.0],
            [13.0, -6.0, 8.0],
            [16.0, -6.0, 11.0],
            [13.0, -3.0, 9.0],
            [16.0, -3.0, 12.0],
            [19.0, -3.0, 15.0],
        ];
        let uvs = [
            [2.0, -1.0],
            [4.0, -0.75],
            [6.0, -0.5],
            [1.5, -4.0],
            [3.5, -3.75],
            [5.5, -3.5],
        ];
        let normal = [-3.0_f32, -1.0, 3.0].map(|x| x / 19.0_f32.sqrt());
        for (i, v) in m.vertices.iter().enumerate() {
            assert_eq!(v.position, positions[i]);
            assert_eq!(v.uv, uvs[i]);
            close(
                -3.0 * v.position[0] - v.position[1] + 3.0 * v.position[2],
                -9.0,
            );
            for (actual, expected) in v.normal.into_iter().zip(normal) {
                close(actual, expected);
            }
        }
        assert_eq!(m.bounds.min, [10.0, -6.0, 5.0]);
        assert_eq!(m.bounds.max, [19.0, -3.0, 15.0]);
    }

    #[test]
    fn bounds_include_interior_peak_and_pit_not_only_outer_corners() {
        for center in [7.0, -7.0] {
            let heights = [0.0, 0.0, 0.0, 0.0, center, 0.0, 0.0, 0.0, 0.0];
            let mut g = smoke_fixture::terrain();
            g.rows = 3;
            g.heights = &heights;
            g.uv_row_step = [0.0, 0.5];
            let m = convert_terrain(&g).unwrap();
            assert_eq!(m.vertices.len(), 9);
            assert_eq!(m.indices.len(), 24);
            assert_eq!(m.vertices[4].position, [12.0, -3.0, 5.0 + center]);
            assert_eq!(m.vertices[4].uv, [0.5, 0.5]);
            assert_eq!(
                m.bounds.min,
                [10.0, -6.0, if center > 0.0 { 5.0 } else { -2.0 }]
            );
            assert_eq!(
                m.bounds.max,
                [14.0, 0.0, if center > 0.0 { 12.0 } else { 5.0 }]
            );
            for v in &m.vertices {
                assert!(
                    v.position
                        .iter()
                        .chain(&v.normal)
                        .chain(&v.uv)
                        .all(|x| x.is_finite())
                );
                close(v.normal.iter().map(|n| n * n).sum(), 1.0);
                assert!(v.normal[2] > 0.0);
                for axis in 0..3 {
                    assert!(m.bounds.min[axis] <= v.position[axis]);
                    assert!(v.position[axis] <= m.bounds.max[axis]);
                }
            }
            // Every claimed bound is attained, not merely a conservative envelope.
            for axis in 0..3 {
                assert!(
                    m.vertices
                        .iter()
                        .any(|v| v.position[axis] == m.bounds.min[axis])
                );
                assert!(
                    m.vertices
                        .iter()
                        .any(|v| v.position[axis] == m.bounds.max[axis])
                );
            }
        }
    }

    #[test]
    fn supports_more_than_u16_vertices() {
        let heights = vec![0.0; 257 * 257];
        let mut g = smoke_fixture::terrain();
        g.columns = 257;
        g.rows = 257;
        g.heights = &heights;
        let m = convert_terrain(&g).unwrap();
        assert_eq!(m.vertices.len(), 66049);
        assert_eq!(m.indices.len(), 393216);
        assert_eq!(m.indices.iter().copied().max(), Some(66048));
    }
}
