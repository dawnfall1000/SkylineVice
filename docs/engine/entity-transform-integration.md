# Entity transform helper integration receipt

Task `t_8de9bc9a`, 2026-12-10. Implementation and independent verification are
combined on `wt/t_8de9bc9a` above baseline `461e7a9d`:

- `3d9ef5a2`: implementation replay of `5103c438`.
- `3088cde1`: independent verification replay of `eff609c2`.

Use these two commits, or the original implementation plus verification commits,
not both sets. On the newer renderer branch reconcile only the additive module
registration in host `src/lib.rs`; never replace that file from this older base.

## Callable contract

`skylinevice_arena_host::entity_transform::EntityTransform` is an asset-independent
checked CPU value. Constructors accept resolved affine rows (3x4) or basis
**columns** including scale plus resolved absolute position. Outputs are affine
rows, homogeneous model rows, inverse-transpose normal rows and reflection parity.
`outer.compose(inner)` applies `inner` first. All arithmetic operations return
typed errors for nonfinite, singular or unrepresentable values; no identity or
previous-entity substitution is performed.

The native RT affine contract supplies the matrix convention: row-major storage,
column-vector action, translation in the last column. Scale, shear and reflections
are retained. Mesh-local origin, source axes and absolute translation are preserved
without recentering, handedness conversion or terrain snapping. The lighting
consumer must normalize transformed normals and handle reflection parity according
to its winding/tangent ABI.

There is no established upstream mock entity list, Euler unit/order, terrain
attachment or mesh-pivot interface. Evaluated affine input avoids inventing these
semantics; unresolved authoring inputs remain explicitly unsupported. This helper
is not the title's S4 MD-1 packed material publication and must not overwrite those
constants or be uploaded as raw struct bytes. The entity-preparation integration
worker owns any subsequent verified consumer attachment, not this helper task.

Upstream recon, renderer core/world entry, camera, asset completion notes and
concrete affine consumer references are recorded in
[entity-transform-helper.md](entity-transform-helper.md). Detailed independent
validation and numerical limits are in
[entity-transform-verification.md](entity-transform-verification.md).

## Executed on the combined branch

```bash
mkdir -p target/entity-transform
rustc --edition 2024 --crate-name entity_transform --test -D warnings crates/skylinevice-arena-host/src/prim/entity_transform.rs -o target/entity-transform/tests.exe
target/entity-transform/tests.exe --test-threads=1
CARGO_TARGET_DIR="$HERMES_KANBAN_WORKSPACE/target/cargo" cargo test --locked -p sv-rt --test entity_transform_contract -- --test-threads=1
rustfmt --edition 2024 --check crates/skylinevice-arena-host/src/prim/entity_transform.rs crates/skylinevice-arena-host/src/prim/entity_transform_tests.rs crates/sv-rt/tests/entity_transform_contract.rs
git diff --check 461e7a9d..HEAD
```

Results: standalone **17 passed**, RT integration **18 passed**, including the
actual `join_batch`/`Raster::transform` geometry consumer. Formatting and whitespace
checks pass. RT compilation reports three pre-existing unnecessary-parentheses
warnings. The verification parent also executed the exact helper's full-host
suite (17 passed) and relevant existing viewport/RT tests (three passed); those
full-host checks were not repeated here.

Fixtures cover noncommuting rotation matrices and multiplication order, basis
columns, off-center meshes and explicit mesh-local offsets, absolute negative
position, uniform/nonuniform signed scale and shear, inverse-transpose duality,
reflection parity, nonfinite lanes, singular axes and arithmetic range errors.
Angles are not accepted, so degrees/radians do not apply.

Asset loading, world entry, camera publication and the shared render loop remain
unchanged. No title boot, GPU fixture, shader publication or rendered-world result
is claimed.
