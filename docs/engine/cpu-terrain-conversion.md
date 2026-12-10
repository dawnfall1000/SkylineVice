# CPU terrain conversion

Implementation task `t_3304fc86`, branch `wt/t_3304fc86`.

## Scope and evidence

The prerequisite **did not exist**: there was no mock height grid, documented mock extent, or
`set_world` contract in the research base (`461e7a9d`) or the upstream renderer handoff. The
latest owner steering on parent `t_e9e78437` asks to implement missing prerequisites rather
than push the task back. This change therefore supplies an opt-in CPU grid representation,
converter and clearly labelled synthetic smoke input. It does **not** substitute a mock
renderer for the running title, invent retail heights, install a terrain/job-72 owner, or
change any world-input entry point, GPU allocation, texture loader or render loop.

Sources inspected before implementation (upstream docs are not merged into this worktree):

- `wt/t_c1fa884f:docs/ingame-recon.md` §§0,6,7 (`767e93f7`): scene data arrives as live
  engine records, terrain VT and job-72/main-view work are incomplete, no world-state struct.
- `t_c4499361` completion handoffs for renderer core `t_13332477`, world-input/renderer
  `t_e3ff938e`, camera `t_955b2f33`, and assets `t_7431bf82`.
- `wt/t_e3ff938e:docs/engine/renderer-world-interface.md` (`91105b38`), particularly
  geometry items and transforms/camera: geometry has engine root/declaration-selected layouts;
  the title's model/camera publications stay authoritative. It does not expose a P/N/UV
  vertex ABI or a heightmap API to reuse.
- `wt/t_e3ff938e:crates/skylinevice-arena-host/src/prim/native_geometry/draw_ops.rs`,
  `IndexObject::vk_type`: index strides 2/4 map to UINT16/UINT32. Output here chooses u32
  explicitly, including grids with more than 65,536 vertices.
- `crates/skylinevice-arena-host/src/prim/startup_terrain_raster.rs`: the existing VT page
  representation is a **24-byte position/color/UV rectangle list**, not a world heightfield
  and not a position/normal/UV mesh. Its page coordinates and winding are not evidence of
  world terrain axes. This module does not repurpose that representation.
- `wt/t_955b2f33:docs/howto/camera-and-controls.md` (`9dbf4a23`): native side publishes
  title camera blocks, not independent camera/world transforms.
- `wt/t_46d57add:docs/engine/terrain-texture-contract-handoff.md` (`73fa3e75`): missing mock
  premise confirmed; texture bindings/leases are separate from CPU geometry conversion.

No title handedness, height encoding, UV convention or world extent was recovered by those
sources. **None is hardcoded as a retail fact.** Callers supply them explicitly as below.

## Resource-preparation handoff

The validated consumer checklist, ownership/byte-range rules and latest 14-test execution
receipt are in `terrain-resource-preparation-contract.md` (task `t_c3258f3e`). This complements
the interface below; it does not install a GPU resource or retail terrain binding.

## Callable interface

`crates/sv-core/src/terrain_conversion.rs`, exported as `sv_core::terrain_conversion`:

```rust
use sv_core::terrain_conversion::{convert_terrain, smoke_fixture, TerrainError, TerrainMesh};

fn cpu_smoke() -> Result<TerrainMesh, TerrainError> {
    let input = smoke_fixture::terrain(); // NEW synthetic grid, NOT title data
    convert_terrain(&input)
}
```

Real caller: construct `TerrainGrid<'a>` borrowing its existing `&[f32]` heights and provide
all coordinate/UV fields. Conversion returns owned vectors; input is not modified or retained.
No device, image, descriptor, file handle, camera, environment variable or global registry is
required. `sv-core` itself is currently Win64-gated; the self-contained source also compiles
as a standalone Rust library/test unit without any workspace dependency.

### Input conventions (explicit, no default)

- `columns`, `rows`: sample counts, both at least 2, both inclusive outer edges.
  Row-major sample index is `r*columns+c`. Dimensions must match the slice exactly.
- `P(c,r) = origin + c*column_step + r*row_step + height[r*columns+c]*height_axis`.
  Height is a scalar displacement; `height_axis` includes its scale/unit. It is not implicitly
  normalized, decoded from a texture, clamped, or interpreted as absolute Z.
- Column/row/height axes must have nonzero f64 determinant. This is an exact-zero check, not
  a conditioning threshold. Basis vectors need not be orthogonal or unit length.
- UV = `uv_origin + c*uv_column_step + r*uv_row_step`. Supply fractional increments for
  [0,1] coverage, larger increments for tiling, or negative increments for flipping.
  No half-texel offset or V flip is inserted.
- Each cell is split along `(c+1,r)` to `(c,r+1)`. With row-major corners `a,b,d,e`, emit
  `[a,b,d, b,e,d]` for `ColumnCrossRow`, reversing each triangle for `RowCrossColumn`.
  Flat normals point along column-cross-row or its negative respectively. To face toward
  `height_axis`, choose the former when `(column x row).height_axis > 0`, otherwise the
  latter. This is object-space order, **not** a post-projection Vulkan front-face promise.
- World extent comes from the actual emitted positions. No title/world-sized rectangle,
  unit conversion, camera recentering, seam sharing, skirts, holes or LOD stitching is assumed.

### Output and renderer layout

| Type | Contract |
|---|---|
| `TerrainVertex` | `repr(C)`, size/stride 32, alignment 4: position `[f32;3]` @0, normal `[f32;3]` @12, UV `[f32;2]` @24 |
| `TerrainMesh.vertices` | row-major, exactly columns*rows vertices; area-weighted smooth unit normals, matching emitted winding |
| `TerrainMesh.indices` | owned `Vec<u32>`, triangle list, 4-byte / UINT32, exactly 6*(columns-1)*(rows-1) indices; no restart |
| `TerrainBounds` | `repr(C)`, 24 bytes, inclusive componentwise min `[f32;3]` @0 and max `[f32;3]` @12 over all emitted positions |

A classic declaration for the explicit output layout uses R32G32B32_SFLOAT at 0/12 and
R32G32_SFLOAT at 24 with stride 32. The renderer already supports engine-declaration-selected vertex input
and u32 indices; **there is no universal retail vertex layout**. A downstream consumer must
provide a matching declaration/material and native root lifetime. This CPU task supplies no
such binding and makes no live retail compatibility or actual terrain draw claim. In
particular, **never pass these bytes to the existing stride-24 VT page recipe**.

Arithmetic uses f64 intermediates before emitting f32. Normals and bounds are calculated
from the emitted f32 positions, not an unrounded parallel mesh. Nonfinite values, count
arithmetic overflow, allocation failure, dependent axes, collapsed triangles, rounding-lost
projected orientation and unusable normal sums return typed `TerrainError`. Vertex/index
counts are limited to u32, with no silent narrowing to u16. There is no application memory
budget: callers must bound grid size; `try_reserve_exact` reports allocation failure rather
than providing streaming/backpressure. The converter keeps vertices, indices and f64 normal
sums in memory and performs no partitioning.

## Synthetic smoke terrain and assumptions

`smoke_fixture::terrain()` borrows six static heights `[0,1,2,2,3,4]`, 3 columns by 2 rows.
**Chosen fixture assumptions, not recovered title conventions:** right-handed X/Y plane,
+Z height displacement, origin `(10,-6,5)`, column step `(2,0,0)`, row step `(0,3,0)`, UVs
[0,1] across the grid, ColumnCrossRow winding. This gives an analytically checkable sloped
plane instead of a flat quad that hides height-axis errors.

Expected checks (assertions in Rust tests, not fabricated execution output): six vertices,
12 u32 indices `[0,1,3,1,4,3,1,2,4,2,5,4]`, bounds min `(10,-6,5)` and max `(14,-3,9)`,
normal `(-3,-4,6)/sqrt(61)` everywhere. Separate tests cover layout offsets, winding reversal,
Y-up/negative-V/height-scale changes, negative flat height, invalid/nonfinite inputs/counts,
f32 overflow/collapse/projected-winding loss and a 257x257 grid requiring indices above u16.

The unresolved integration question is the **actual retail terrain producer and declaration**,
not a converter default. Once recovered, pass its verified basis/UV conventions, or adapt its
non-grid topology separately. Do not silently interpret streamed VT page records as heights.

## Verification receipt and downstream commands

Run from this task's workspace. Completed successfully before handoff:

```bash
mkdir -p target/cpu-terrain
rustfmt --edition 2024 crates/sv-core/src/terrain_conversion.rs
rustfmt --edition 2024 --check crates/sv-core/src/terrain_conversion.rs
rustc --edition 2024 --crate-type lib --emit metadata -D warnings \
  crates/sv-core/src/terrain_conversion.rs -o target/cpu-terrain/converter.rmeta
rustc --edition 2024 --test --emit metadata -D warnings \
  crates/sv-core/src/terrain_conversion.rs -o target/cpu-terrain/converter-tests.rmeta
CARGO_INCREMENTAL=0 CARGO_TARGET_DIR="$HERMES_KANBAN_WORKSPACE/target/cargo" \
  cargo check --locked -p sv-core --tests
git diff --check
```

Production and test code type-check without warnings. `cargo check` returns success for the
integrated module and its tests. A read-only independent review verified the initial eight
tests' expected values and found no conversion logic bug; its documentation concerns were
addressed, and a ninth projected-orientation regression was added.

**Rust tests were authored and compile-checked, not executed by this implementation worker.**
The project's worker rule leaves test-binary execution to the integration/validation owner.
There was no build/boot of the renderer, no GPU fixture, and no title-world screenshot. The
pre-created validation child `t_ebdaf8b6` should execute the CPU-only checks after integration:

```bash
# Workspace registration, tests restricted to this module:
CARGO_TARGET_DIR="$HERMES_KANBAN_WORKSPACE/target/cargo" \
  cargo test --locked -p sv-core --lib terrain_conversion -- --nocapture
# Or entirely independent of the renderer/workspace dependencies:
rustc --edition 2024 --test -D warnings crates/sv-core/src/terrain_conversion.rs \
  -o target/cpu-terrain/terrain-smoke.exe
./target/cpu-terrain/terrain-smoke.exe --nocapture
```

Test execution, live renderer-declaration admission, retail terrain conversion and
render-loop wiring are **not verified by the compile checks**. The first is handed to the
existing validation lane; the latter three remain outside this CPU-only implementation.
