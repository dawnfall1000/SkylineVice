# CPU terrain → resource preparation contract

Validation task `t_c3258f3e`, 2026-12-10. Baseline: parent `t_e9e78437`,
commit `e8302813`, fast-forwarded into `wt/t_c3258f3e` before validation.

## Entry point and ownership

```rust
use sv_core::terrain_conversion::{convert_terrain, TerrainGrid, TerrainMesh, TerrainError};

fn prepare_cpu(grid: &TerrainGrid<'_>) -> Result<TerrainMesh, TerrainError> {
    convert_terrain(grid)
}
```

The input borrows heights for the duration of this call only. Output owns its vectors;
no input pointer, title pointer, camera, texture, GPU allocation or global state is retained.
Consume `vertices.as_slice()` and `indices.as_slice()`, not the bytes of `TerrainMesh` or
`Vec` headers. `TerrainMesh` and `TerrainGrid` are Rust API types, not C or GPU structs.
Only `TerrainVertex` and `TerrainBounds` have the explicit `repr(C)` layouts below.

The caller supplies a complete regular grid: `columns >= 2`, `rows >= 2`, exactly
`columns*rows` finite f32 heights, including the outermost edges. Row-major sample `(c,r)`
is element `r*columns+c`. Column, row and height vectors must be linearly independent;
they may be non-orthogonal, non-unit and encode either handedness. Heights are scalar
displacements, not implicit absolute Z or normalized texture samples. Decode any packed
source representation before calling. The caller must enforce its own size/memory budget.

## Coordinates, surface and UV conventions

For each sample, in the caller's coordinate frame:

```
P = origin + c*column_step + r*row_step + height[r*columns+c]*height_axis
UV = uv_origin + c*uv_column_step + r*uv_row_step
```

No implicit axis swap, unit scale, model/camera transform, half-texel correction, clamp or
V flip is applied. Use increments `1/(columns-1)` and `1/(rows-1)` for full-grid [0,1] UVs;
negative or larger steps implement flipping or tiling. Both UV components can depend on both
sample coordinates. Output positions are already in the supplied coordinate frame: do not
apply the basis twice during resource preparation.

Each cell's topological corners are `a=(c,r)`, `b=(c+1,r)`, `d=(c,r+1)`, `e=(c+1,r+1)`.
The diagonal is b–d. `ColumnCrossRow` emits `[a,b,d, b,e,d]`; `RowCrossColumn` swaps the last
two indices of each triangle. To face toward the height axis choose ColumnCrossRow when
`dot(cross(column_step,row_step),height_axis)>0`, otherwise RowCrossColumn. Normals follow
the selected winding, not an independently imposed up axis. They are area-weighted sums of
incident triangle cross products, normalized once per vertex. Reversing winding negates
normals without changing positions, UVs or bounds. These are object-space statements, not
a post-camera/projection/viewport front-face setting.

## Output layout

| Resource | Required interpretation |
|---|---|
| Vertex array | `Vec<TerrainVertex>`, exactly columns*rows entries in row-major order |
| Vertex stride/alignment | 32 bytes / 4 bytes |
| Position | offset 0: `[f32;3]`, float3 |
| Normal | offset 12: `[f32;3]`, float3 |
| UV | offset 24: `[f32;2]`, float2 |
| Index array | `Vec<u32>`, four bytes per element; triangle list, no restart |
| Index count | `6*(columns-1)*(rows-1)`; vertex/index counts both fit u32 |
| CPU bounds | `TerrainBounds`, 24 bytes / alignment 4, min float3 @0, max float3 @12 |

Bounds are inclusive componentwise minima/maxima over **all emitted f32 positions**,
including interior peaks/pits; each bound is attained by a vertex. Flat terrain can have a
zero-thickness extent. There is no empty-grid sentinel and this is not a retail culling-record
ABI. Intermediates are f64; bounds/normals use the rounded f32 positions actually returned.
Rounding-collapsed or projected-orientation-lost triangles are errors, not silently emitted.

## Resource-preparation checklist

1. Call the converter once for changed input, propagate typed errors, and publish nothing
   for an unsuccessful conversion. It returns no partial mesh. Bound input dimensions before
   allocating: output payload is `32*vertex_count + 4*index_count` bytes; conversion additionally
   keeps f64 normal sums. No chunking, backpressure, skirts, holes or LOD stitching is provided.
2. Use checked byte-length arithmetic over slice lengths. Preserve u32 indices (not u16).
   For a whole-mesh indexed draw, index count is `mesh.indices.len()`, first index 0 and base
   vertex 0; byte offsets belong to buffer binding, not first-index units. Index slice offset
   must be four-byte aligned. Slices contain native f32/u32 elements, not a portable disk format.
3. A classic vertex declaration must select float3 @0, float3 @12, float2 @24 with stride 32,
   and a matching material/shader. The renderer's actual declaration-selected root path must
   own the buffer and its generation. Do not feed this layout to the existing **24-byte
   position/color/UV VT-page recipe**, or treat it as meshlet/NGG input. No matching retail
   declaration/material or root object is created by this converter.
4. Copy or retain the owned output until its consumer is done. If a later upload copies into
   an owned staging slice, the CPU mesh can be dropped after that copy; staging/native buffers
   must remain alive through their actual asynchronous last use. Never retain a naked pointer
   into a dropped/reallocated vector or publish Rust vector pointers as title resource records.
5. Store bounds with the mesh in the supplied coordinate frame; any later model transform
   requires a corresponding bounds transform and, for normals, the appropriate normal transform.
   Do not assume the CPU AABB can be copied into an arbitrary retail record.
6. Textures, GPU allocation/barriers/retirement, engine-root installation and render-loop
   scheduling remain separate owners. This contract does not add a second world-input interface.

The checklist describes what downstream resource preparation consumes; this task performs no
GPU operations. It was checked against `wt/t_e3ff938e`'s `renderer-world-interface.md` and
`native_geometry/draw_ops.rs`: the real consumer uses engine declarations/root leases and
explicitly maps index stride 4 to UINT32. That is format compatibility, not proof of a live
terrain draw. Camera and asset publications remain authoritative title records.

## Deterministic expectations and executed validation

The existing opt-in `smoke_fixture::terrain()` is a synthetic 3x2 grid, not retail data.
Its six heights are `[0,1,2,2,3,4]`, origin `(10,-6,5)`, column spacing 2 in X, row spacing
3 in Y, +Z displacement, UVs [0,1]. It produces six vertices, twelve indices and bounds
`(10,-6,5)..(14,-3,9)`. All positions/UVs and the analytic plane normal
`(-3,-4,6)/sqrt(61)` are asserted by the inherited checks.

This validation adds two independent tests rather than duplicating that implementation:

- **Oblique basis + sheared/tiled/flipped UVs:** six explicit positions lie on
  `-3*x-y+3*z=-9`, so every normal must be `(-3,-1,3)/sqrt(19)`. Column `(2,0,1)`,
  row `(1,3,0)`, height `(1,0,2)` exercise non-orthogonal, non-unit vectors. Explicit UV
  pairs exercise both UV components, nonzero origins and values outside [0,1].
- **Interior extrema:** 3x3 grids have only the center at +7 or -7, with all eight perimeter
  heights zero. Bounds must include Z=12 or Z=-2 respectively, not just corner heights;
  all positions/normals/UVs are finite, normals unit and upward, and each AABB face is attained.

The inherited twelve tests also cover negative-height flat terrain, nonplanar area-weighted
smoothing, 60 grid/winding topology configurations, unique complete triangles, in-range indices,
shared-edge orientation, ABI sizes/offsets, height scale/axis changes, bad inputs, f32 precision
loss and a 257x257 grid requiring indices beyond u16. No production defect was found and no
production converter logic was changed.

Reproduce from this worktree using Git Bash:

```bash
cd "$HERMES_KANBAN_WORKSPACE"
mkdir -p target/cpu-terrain
rustfmt --edition 2024 --check crates/sv-core/src/terrain_conversion.rs
rustc --edition 2024 --test -D warnings crates/sv-core/src/terrain_conversion.rs \
  -o target/cpu-terrain/terrain-smoke.exe
./target/cpu-terrain/terrain-smoke.exe --nocapture
CARGO_INCREMENTAL=0 CARGO_TARGET_DIR="$HERMES_KANBAN_WORKSPACE/target/cargo" \
  cargo test --locked -p sv-core --lib terrain_conversion -- --nocapture
git diff --check
```

Observed with rustc `1.98.1 (48a229cea 2026-09-01)`: rustfmt/compilation/diff checks exit 0;
standalone **14 passed, 0 failed** (0.08 s); Cargo **14 passed, 0 failed, 14 filtered**
(0.09 s). Only CPU test binaries ran. No window, texture load, GPU fixture or title boot ran.

## Evidence boundary

Read parent completion notes, the full converter and both CPU documents, recon
`wt/t_c1fa884f:docs/ingame-recon.md`, renderer-world interface, camera controls document,
streamed-texture assets document and upstream renderer/camera/asset/world-input handoffs on
`t_c4499361`. Those upstream sources define **no pre-existing mock heightfield or retail
height/UV/extent convention**. The parent resolved that prerequisite with explicit caller data
and the opt-in synthetic fixture tested here; its documented expectations are verified.
Actual retail terrain/job-72 binding still requires its producer/declaration/material, not
reverse-engineering this CPU converter. This CPU validation is not a rendered-world milestone.

Full original interface and earlier validation history:
`cpu-terrain-conversion.md`, `cpu-terrain-validation.md`.
