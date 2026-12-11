# Entity model and normal transform helper

Task `t_174d6f18`; implementation branch `wt/t_174d6f18`, based on `461e7a9d`.
This delivers a pure CPU helper and focused tests, **not an integrated world draw**.
The final render loop, world-input entry points, title constants, asset loading,
and camera publications are unchanged.

## Upstream contracts consulted

The following documents are on upstream work branches, not necessarily this
older documentation baseline. Read their original files or `git show` them;
do not assume absence here means a new world interface should be invented.

- Recon: `wt/t_c1fa884f:docs/ingame-recon.md` (commit `767e93f7`), sections 0/7.
  The title owns entity placement and supplies engine records. There is no
  `WorldState`, `set_world` or representative mock-entity list.
- Renderer core/validation: completion handoff of `t_13332477` on `t_c4499361`;
  window, device and title-driven frame loop already exist.
- World entry: `wt/t_e3ff938e:docs/engine/renderer-world-interface.md` (commit
  `91105b38`), sections Geometry items and Transforms/camera/textures/depth.
  Engine constants remain authoritative; no second coordinate conversion may
  be synthesized. Its `world-draw-path/implementation-status.md` records that
  real world drawing is still unverified.
- Camera: `wt/t_955b2f33:docs/howto/camera-and-controls.md` (commit `9dbf4a23`),
  sections Where the matrices come from and Not verified. The native publisher
  consumes title T/P/K blocks, not a camera reconstructed from entity matrices.
- Assets/placeholders: `t_7431bf82` completion handoff on `t_c4499361` (commit
  `87307702`), `docs/engine/ps5-streamed-texture-assets.md`. Placeholders are
  textures with matching view shape, not invented entity meshes/pivots.
- Concrete native affine contract available in this tree:
  `crates/sv-rt/src/startup_rt_build_seam.rs::Raster::transform`, `apply`
  (lines 299–300 at the base), and its `apply(slot, apply(geometry, p))`
  composition (line 401). `crates/sv-rt/src/startup_rt_scene.rs::instance_bytes`
  (lines 193–208) serializes `SceneInstance::rows` in row order, checks finite
  input and a nonzero f64 determinant. These establish the native affine
  representation used here; they do **not** establish title shader payloads.
- `docs/engine/native-renderer-spec/S4/spec.md`, MD-1 (`002E88C0`): title model
  operation receives world/aux matrices and packs per-material constants via
  transposition and AVX normalization. That packing has its own exact arithmetic
  requirement. This helper is **not** a replacement for that packed ABI.
- `docs/engine/native-renderer-spec/S2b/spec.md`: camera composition is A·B;
  camera publication byte layout is separately defined and untouched here.

## Established convention versus unresolved source semantics

| Concern | Contract used by the helper |
|---|---|
| Axes / handedness | Preserve source X/Y/Z verbatim. No axis swap, handedness conversion or assumption about which axis is up/forward. Named geographic/up conventions are not specified by the upstream entity interface. |
| Storage | `[[f32; 4]; 3]`, row-major affine, translation at `[0..3][3]`; optional homogeneous row `[0,0,0,1]`. |
| Multiplication | Column vectors: `p_world[r] = sum(model[r][k] * p_local[k]) + model[r][3]`. `outer.compose(inner)` means outer·inner, inner applied first. |
| Orientation / scale fields | Input is a resolved linear basis, with scale/shear already present, or an affine matrix. Basis vectors are **columns**, the world-space images of local unit X/Y/Z. No arbitrary entity-memory offsets are read. |
| Rotation units and Euler order | No Euler input accepted. There is no established unit/order contract to guess; the producer supplies its evaluated basis. Noncommuting rotation tests verify composition, not a fictional Euler schema. |
| Mesh origin | Preserve mesh-local zero: it maps to the supplied world translation. No bounds-center/footpoint pivot or baked asset correction is invented. Any verified mesh-local transform can be composed explicitly before the entity transform. |
| Position semantics | Translation is an already-resolved **absolute world position in the producer's coordinate space and units**. No height query, terrain snap, offset, unit conversion or camera-relative subtraction. A terrain-relative source must first be resolved by its established producer; this API cannot accept an unresolved height offset as a special mode. |
| Lighting | Normal matrix is inverse-transpose of the model's linear 3×3, excluding translation. Tangents use the ordinary linear matrix; consumer normalizes normals and orthogonalizes tangents as required by its shader contract. |
| Reflections | Negative determinant is supported; `mirrored()` exposes winding/tangent-handedness information. No hidden cull-state changes or sign multiplication of the normal matrix. |

Using the already-established evaluated affine representation makes preparation
possible without making up the missing authoring conventions. It does not claim
to discover the title's Euler units, mesh pivots or terrain attachment rules.

## Interface and use

Location: `crates/skylinevice-arena-host/src/prim/entity_transform.rs`, exported
as the host's `entity_transform` Rust module. No FFI export or new dependency.

```rust
let entity = EntityTransform::from_basis_and_position(
    basis_columns_including_scale,
    resolved_world_position,
)?;
// Alternatively use the established native affine rows directly:
let entity = EntityTransform::from_affine_rows(native_affine_rows)?;
let instance = entity.compose(&mesh_local_transform)?;
let model_3x4 = instance.affine_rows();
let model_4x4 = instance.model_rows();
let normal_3x3 = instance.normal_rows();
let flips_winding = instance.mirrored();
```

This is semantic CPU data, **not a GPU buffer layout**. A renderer integration
must identify the actual material constant semantic/consumer and serialize these
values only according to that consumer's verified row/column/padding contract.
Do not overwrite existing title model/normal constants or upload this Rust struct
as bytes. In particular S4 MD-1's normalized packed rows are not this matrix.
The existing RT row consumer can accept `affine_rows()` without reordering; no
existing RT call site was changed by this task.

`transform_point` is a checked CPU utility for preparation/verification. All
constructors, point application and composition return `Result` with typed
`TransformError`; no panic, identity substitution or preceding-entity fallback.
An integrator should propagate or explicitly log/skip an invalid entity at its
native operation, following the renderer's explicit unsupported-input behavior.
This must not become a guard in front of unrelated stock CPU code.

## Scale and numerical behavior

- Nonuniform scale, uniform scale, negative scale, rotation and invertible shear
  are supported. The basis is never normalized, so model scale is not lost.
- Nonfinite source matrix/point: `NonFinite`.
- Zero determinant (including zero scale/dependent basis vectors): `Singular`;
  no model/normal pair is published. There is no pseudoinverse fallback.
- Inverse-transpose uses f64 cofactor/determinant intermediates. No arbitrary
  determinant epsilon rejects small but invertible objects. It is not an exact
  symbolic determinant predicate or an S4 MD-1 bit-exact AVX implementation.
- Nonfinite f32 output or nonzero f64 output narrowing to zero:
  `Unrepresentable`. Checked composition/point application uses the same rule.
  Ordinary f32 rounding remains; composition validates/recomputes normals from
  the rounded output model rather than retaining stale normal data.
- `normal_rows()` is unnormalized linear information; zero-length input normals
  and tangent-frame generation are the lighting consumer's responsibility.
- Perspective/projective matrices, unresolved Euler/quaternion fields, terrain
  offsets, skinning, asset-specific pivot interpretation and packed shader
  publication are outside this input type, not silently approximated.

## Verification handoff

The implementation worker obeyed the project rule not to run Rust test binaries
or boot the title. **Both production helper and all unit-test code compile with
`-D warnings`** using the commands below (exit 0). Formatting completed via
`rustfmt --edition 2024` on the two new Rust files. No runtime test pass, full
host build or rendered placement is claimed.

Compile-only checks (run in this worktree):

```bash
mkdir -p target/entity-transform
rustc --edition 2024 --crate-name entity_transform --crate-type lib --emit metadata -D warnings crates/skylinevice-arena-host/src/prim/entity_transform.rs -o target/entity-transform/helper.rmeta
rustc --edition 2024 --crate-name entity_transform --test --emit metadata -D warnings crates/skylinevice-arena-host/src/prim/entity_transform.rs -o target/entity-transform/tests.rmeta
```

Independent execution is now complete in task `t_95a76d71`; see
[entity-transform-verification.md](entity-transform-verification.md) for the
commands, passing results, cross-consumer fixture and integration requirements.
The implementation-stage commands below remain useful for reproducing the check:

```bash
rustc --edition 2024 --crate-name entity_transform --test -D warnings crates/skylinevice-arena-host/src/prim/entity_transform.rs -o target/entity-transform/tests.exe
target/entity-transform/tests.exe --test-threads=1
# In the fully integrated host's existing test tooling:
cargo test --locked -p skylinevice-arena-host --lib entity_transform:: -- --test-threads=1
```

The 11 test cases cover identity/local origin, absolute negative-height
translation without terrain snapping, nonsymmetric column basis/row output,
noncommuting rotations/composition order, translated parent/local composition,
nonuniform inverse-transpose, shear normal/tangent orthogonality, reflected
winding/normal sign, singular/nonfinite/unrepresentable inputs, tiny invertible
scale and point/composition overflow. These are synthetic **affine contract
fixtures**, not nonexistent upstream mock entities.

Changed files: helper; adjacent `entity_transform_tests.rs`; three-line module
registration in host `src/lib.rs`; this document. No asset module, world entry
point, camera or shared render loop was edited. Integration needs only this
additive module declaration when reconciling against the newer renderer branch.
