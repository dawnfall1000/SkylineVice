# Entity transform integration — independently verified

Task `t_95a76d71`, 2026-12-10. Verified implementation `5103c438` (replayed as
`df6a9c75`) on baseline `461e7a9d`. **CPU affine contract passes; this is not a
rendered-world or packed shader-publication result.** No production helper defect
was found; this verification adds tests and documentation only.

## Interface and renderer use

- Helper: `crates/skylinevice-arena-host/src/prim/entity_transform.rs`, host Rust
  module `entity_transform`. No FFI, asset dependency or allocation.
- `from_affine_rows([[f32;4];3])` accepts resolved native affine rows.
  `from_basis_and_position([[f32;3];3], [f32;3])` accepts **basis columns including
  scale** and resolved absolute translation. Outputs: `affine_rows` (3x4),
  `model_rows` (4x4), `normal_rows` (3x3), `mirrored` (negative determinant).
- Row-major storage, column-vector action; translation is column 3, homogeneous
  last row `[0,0,0,1]`. `outer.compose(inner)` applies inner first. Local mesh zero
  maps to translation; off-center vertices stay off-center. Only an explicitly
  supplied mesh-local affine changes the local origin.
- Normal output is inverse-transpose of the linear model, **not normalized**;
  tangents use the ordinary linear model. Normalize in the lighting consumer;
  consume `mirrored()` for winding/tangent handedness under that consumer's ABI.
- RT `Raster::transform` accepts these rows unchanged: the new CPU integration
  test calls the actual `join_batch` geometry consumer and checks transformed
  vertices, not a copied implementation of `apply`. Source inspection also
  confirms `SceneInstance::rows` is serialized in row order by `instance_bytes`.
- **Do not upload the Rust struct or substitute these rows for title constants.**
  S4 MD-1 (`002E88C0`) has transposed/normalized packed arithmetic. Its byte layout
  and each shader semantic must govern publication; camera T/P/K is separate.

## Evidence and bounds of the upstream contract

Read against original upstream sources/completion notes, not assumed mock data:

| Source | Relevant contract |
|---|---|
| `wt/t_c1fa884f`, `767e93f7`, `docs/ingame-recon.md` §§0/7 | Title-owned placement and engine draw records; no `WorldState` or mock entity list |
| `t_13332477` completion on `t_c4499361` | Native device/window, title-driven shared frame loop |
| `wt/t_e3ff938e`, `91105b38`, `docs/engine/renderer-world-interface.md` §§Geometry items, Transforms; `world-draw-path/implementation-status.md` | Engine model/camera constants authoritative; no second model/coordinate conversion; world rendering remains unverified |
| `wt/t_955b2f33`, `9dbf4a23`, `docs/howto/camera-and-controls.md` | Title camera, separate T/P/K publisher; no native camera setter |
| `wt/t_7431bf82`, `87307702`, `docs/engine/ps5-streamed-texture-assets.md` §§lookup/Meshes | Existing streamed resource resolver, texture-only placeholders; no guessed mesh pivots |
| Local `sv-rt/startup_rt_build_seam.rs::apply`, `join_batch`; `startup_rt_scene.rs::instance_bytes`; S4 MD-1 and S2b specs | Native affine action/serialization versus distinct packed material/camera ABIs |

**Resolved integration decisions:** keep evaluated affine input; never infer up axis,
handedness conversion, Euler units/order, terrain attachment or mesh pivot. The
helper accepts no angles, so degrees/radians are **not applicable**. Exact
noncommuting X/Z quarter-turn bases test composition order without inventing an
Euler convention. Fixtures are synthetic affine entities, not claimed retail
mock entities. Absolute negative translation is preserved; unresolved terrain-
relative offsets are **unsupported inputs** and require their real producer to
resolve them first, not a snap added here.

Uniform/nonuniform signed scale and invertible shear are supported. Zero scale
and dependent bases return `Singular`; nonfinite basis/position/point returns
`NonFinite`; overflow or nonzero-to-zero narrowing returns `Unrepresentable`.
No identity/previous-entity fallback. Perspective transforms cannot be represented
by this 3x4 input type. Skinning, unresolved authoring transforms and packed shader
publication are not implemented. f64 cofactor arithmetic is not an exact symbolic
singularity predicate; ill-conditioned inputs have no promised error bound.

**Remaining consumer requirement:** identify the actual title producer and material
normal semantic/packing before installing this utility on a draw path. No new
consumer is attached here; no entity Euler/pivot/terrain convention is established
by the available upstream interfaces. This is a bounded integration requirement,
not permission to invent a parallel world input or overwrite title publications.

## Reproduction and executed results

Run from the checkout root in Git Bash; `target/cargo` is a private cache, not the
booted renderer's shared build directory. Rust toolchain: `rustc 1.98.1`.

```bash
mkdir -p target/entity-transform
rustc --edition 2024 --crate-name entity_transform --test -D warnings crates/skylinevice-arena-host/src/prim/entity_transform.rs -o target/entity-transform/tests.exe
target/entity-transform/tests.exe --test-threads=1
export CARGO_TARGET_DIR=target/cargo
cargo test --locked -p skylinevice-arena-host --lib entity_transform:: -- --test-threads=1
cargo test --locked -p sv-rt --test entity_transform_contract -- --test-threads=1
cargo test --locked -p skylinevice-arena-host --lib child_viewport::tests:: -- --test-threads=1
cargo test --locked -p sv-rt --lib startup_rt_scene_hooks::tests:: -- --test-threads=1
rustfmt --edition 2024 --check crates/skylinevice-arena-host/src/prim/entity_transform.rs crates/skylinevice-arena-host/src/prim/entity_transform_tests.rs crates/sv-rt/tests/entity_transform_contract.rs
git diff --check
```

All commands passed. Standalone: **17 passed**. Full host: **17 passed**, 598
filtered. RT contract: **18 passed** (same 17 plus one actual consumer check).
Existing viewport composition: **2 passed**; existing RT scope: **1 passed**.
Host build emits existing unused/FFI warnings and LNK4098; RT emits existing
parentheses warnings. No warning-free full build is claimed.

Six added helper tests strengthen full homogeneous multiplication, off-center
mesh/local-offset composition, normal translation independence/composed reflection,
all nonfinite lanes/zero axes, underflow/extreme scale, and **128** rotated/sheared
signed-nonuniform bases (`A^T N = I` and two normal/tangent orthogonality checks
per basis). Original noncommuting-order and negative-position cases also pass.
Logs: `target/entity-transform/cargo-{host,rt,existing-compose,existing-rt}.log`.

## Scope preservation and handoff

The diff against `461e7a9d` contains only the helper, adjacent tests, its additive
three-line `src/lib.rs` module declaration, these docs, and the new
`crates/sv-rt/tests/entity_transform_contract.rs` CPU test. Asset loading,
world-input engine entry points, camera publication and the final shared render
loop are unchanged. No title boot, GPU fixture, screenshot or in-game result is
claimed. Reconcile only the additive module declaration on the newer renderer
branch; do not replace that branch's `lib.rs` with this older baseline.
