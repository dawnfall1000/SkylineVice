# Independent CPU terrain validation

Task `t_ebdaf8b6`, 2026-12-10, worktree `D:/SkylineVice/.worktrees/t_ebdaf8b6`,
branch `wt/t_ebdaf8b6`. Parent converter commit `6ff96861765363b2ac775d5d7a8ed61129b64e7c`
was cherry-picked as `f2573b60`. Toolchain: `rustc 1.98.1 (48a229cea 2026-09-01)`.

## Verdict

**PASS: the supplied synthetic CPU height grid converts according to its explicit contract.**
The parent's original nine tests executed successfully. Three independent tests and additional
bounds ABI assertions were added; all twelve pass both as a standalone Rust test binary and
through the registered `sv-core` module. No conversion defect was found in the exercised cases.
No production conversion logic changed.

**Not established: compatibility with a live retail terrain declaration or retail world
conventions.** This is not a title terrain/job-72 implementation or a rendered-world milestone.
The parent supplied a NEW opt-in synthetic fixture because no upstream mock heightfield existed.
Validation uses that fixture, not an alleged pre-existing mock world or saved world.

## Sources independently read

- `docs/engine/cpu-terrain-conversion.md` and the complete module/interface/test comments in
  `crates/sv-core/src/terrain_conversion.rs`.
- `wt/t_c1fa884f:docs/ingame-recon.md` (recon commit `767e93f7`), including §§0,6,7.
- Upstream renderer/core, camera, asset and world-input completion notes on `t_c4499361`, plus
  current parent steering and completion notes on `t_e9e78437` / `t_3304fc86`.
- `wt/t_e3ff938e:docs/engine/renderer-world-interface.md` (`91105b38` handoff): live engine
  records, root/declaration-selected geometry; no universal vertex ABI or `set_world`.
- Upstream `native_geometry/draw_ops.rs`: `IndexObject::vk_type` explicitly supports stride
  4 as `UINT32`; the engine object itself is still required by the real consumer.
- Upstream `native_geometry/pipeline_key.rs` / `mesh_draw.rs`: classic pipelines use the
  selected vertex declaration; mesh pipelines must not carry a classic vertex declaration.
- Existing `crates/skylinevice-arena-host/src/prim/startup_terrain_raster.rs`: stride 24,
  position/color/UV rectangle records for VT page rendering, not heightfield world geometry.
- `wt/t_46d57add:docs/engine/terrain-texture-contract-handoff.md` (`73fa3e75`): native terrain
  texture linkage and actual producer/consumer contracts remain separate from this CPU grid.

The first attempted asset-document lookup used the nonexistent filename
`docs/engine/mock-terrain-texture-contract.md` and returned git exit 128. It was corrected to
`terrain-texture-contract-handoff.md` and read successfully; no conclusion uses the failed lookup.

## Checks and representative results

| Requirement | Executed evidence |
|---|---|
| Counts/topology | Synthetic grid is 3 columns x 2 rows, hence 6 vertices, 2 cells, 4 triangles, 12 indices. Exact indices `[0,1,3,1,4,3,1,2,4,2,5,4]` pass. |
| Positions and height interpretation | Every sample checked, not just extrema. Positions are `(10,-6,5)`, `(12,-6,6)`, `(14,-6,7)`, `(10,-3,7)`, `(12,-3,8)`, `(14,-3,9)`. Confirms row-major order, 2/3-unit X/Y spacing, origin plus scalar Z displacement. |
| UV | Every sample checked: `(0,0)`, `(.5,0)`, `(1,0)`, `(0,1)`, `(.5,1)`, `(1,1)`. Alternative Y-up/height-scale-10/negative-V case also passes. |
| Winding and normals | All four smoke triangle crosses independently equal `(-3,-4,6)`; every emitted unit normal equals `(-3,-4,6)/sqrt(61)` within absolute `1e-6`. Reverse winding negates normals and reverses triangle order without moving positions/UVs/bounds. |
| Nonplanar smoothing | Independent 2x2 grid `[0,0,0,2]`, unit XY steps: face crosses `(0,0,1)` and `(-2,-2,1)`. Shared normals are `(-1,-1,1)/sqrt(3)`, not averages of unit face normals; isolated corner normals `(0,0,1)` and `(-2,-2,1)/3`. |
| Index validity/type | All exercised indices in range; compile-time `&[u32]` assertion and 4-byte size assertion. Large 257x257 case produces 66,049 vertices, 393,216 indices, maximum index 66,048, so no silent u16 narrowing. |
| More grid shapes | 60 configurations: rows 2..6, columns 2..7, both windings, varying signed heights. Check counts, index range, unique triangles, projected signed triangle area, shared-edge opposite orientation, no non-manifold edges, expected outer boundary count, normal length/direction, bounds containment. |
| Bounds | Smoke inclusive min `(10,-6,5)`, max `(14,-3,9)`. All positions contained. Negative flat and nonplanar cases verify zero-thickness and displaced bounds. `repr(C)`, size 24, alignment 4, min offset 0, max offset 12. |
| Vertex ABI | `repr(C)` stride 32, alignment 4, position offset 0, normal offset 12, UV offset 24. This is a P/N/UV format, NOT the stride-24 VT recipe. |
| Invalid/precision cases | Too few rows, wrong height count, overflowing dimensions, NaN/infinite input, dependent axes, f32 output overflow, collapsed edges and nonzero faces with lost projected winding all return the expected typed errors. |
| CPU independence | Standalone rustc test build has only this source file and std; execution uses no renderer, texture loader, GPU, savegame, title pointers, environment-dependent device setup or render loop. Cargo-filtered run also passes. |

## Exact commands and observed final results

Run in the validation worktree (Git Bash):

```bash
cd "$HERMES_KANBAN_WORKSPACE"
mkdir -p target/cpu-terrain
rustc --version
rustfmt --edition 2024 --check crates/sv-core/src/terrain_conversion.rs
rustc --edition 2024 --test -D warnings crates/sv-core/src/terrain_conversion.rs \
  -o target/cpu-terrain/terrain-smoke.exe
./target/cpu-terrain/terrain-smoke.exe --nocapture
CARGO_INCREMENTAL=0 CARGO_TARGET_DIR="$HERMES_KANBAN_WORKSPACE/target/cargo" \
  cargo test --locked -p sv-core --lib terrain_conversion -- --nocapture
git diff --check
```

Final executed receipt:
- rustfmt: exit 0.
- standalone rustc with warnings denied: exit 0.
- standalone execution: **12 passed, 0 failed, 0 ignored, 0 filtered out**, 0.09 s.
- Cargo build and execution: **12 passed, 0 failed, 0 ignored, 14 filtered out**, 0.10 s.
  The 14 other `sv-core` tests were intentionally not run.
- `git diff --check`: exit 0; Git only reports its normal LF-to-CRLF working-copy warning.

These are actual executions, not the parent's earlier metadata-only checks.
Only CPU tests were launched. No title boot, GPU fixture, texture loading, savegame loading or
window was started. No world-input, shared render loop or GPU allocation code was modified.

## Parent integration receipt (`t_e9e78437`)

Integrated both upstream changes into `wt/t_e9e78437`: converter `6ff96861` as
`0a63d2d2`, validation `d6ef392e` as `9772dac7`. The parent read the source, recon,
renderer interface and upstream completion notes, then repeated the exact standalone
and Cargo-filtered commands above in its own worktree. Observed results:

- rustfmt and standalone compilation with warnings denied: exit 0.
- standalone tests: **12 passed, 0 failed**, 0.08 s.
- `cargo test --locked -p sv-core --lib terrain_conversion -- --nocapture` with
  private `target/cargo`: **12 passed, 0 failed, 14 filtered out**, 0.10 s.
- `git diff 461e7a9d..HEAD --check`: exit 0; working tree clean before this receipt.

No production logic was altered during integration. Downstream validation card
`t_c3258f3e` can consume this branch directly; it need not reconstruct the missing
input prerequisite or cherry-pick the original implementation a second time.
The CPU fixture remains opt-in and does not create an alternate world/render loop.
The live-declaration limits below still apply.

## Compatibility limits and unresolved assumptions

1. Synthetic fixture choices are explicit right-handed XY/+Z with the stated units and UVs.
   None is recovered proof of the title's handedness, axes, height decoding or total world extent.
   The converter does not choose those for a retail caller. The alternate-axis case confirms
   it does not silently force Z-up; its negative-Y normals correctly follow the chosen winding.
2. The 32-byte layout is internally verified and expressible as float3/float3/float2. Actual
   renderer admission remains **conditional** on a matching engine declaration, material/shader,
   root buffer and lifetime. There is no live matching terrain declaration in this slice.
   Index stride 4 is supported in the inspected consumer, but no engine index object was built.
   No Vulkan pipeline or shader semantic compatibility was exercised or implied.
3. Object-space winding tests do not establish post-camera/projection/viewport front faces.
   No culling or lighting result was inspected. The AABB is the converter's explicit CPU format,
   not a claim that arbitrary retail culling records share its ABI.
4. Coverage is regular complete grids with one fixed diagonal, not retail holes, skirts, LOD
   seams, arbitrary topology, packed/compressed terrain or terrain virtual-texture records.
   Allocation failure and extreme nearly-dependent-basis conditioning were not fault-injected.
5. The original task's unqualified 'existing mock world / renderer compatible' premise cannot
   be certified by these tests. The corrected, implemented prerequisite is a clearly labelled
   CPU synthetic grid; actual retail geometry integration remains with the renderer stream.
   This validation is complete for the supplied converter and records that boundary explicitly.
