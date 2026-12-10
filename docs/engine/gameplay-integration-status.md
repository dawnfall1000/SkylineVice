# Gameplay integration — partial, not gameplay accepted

## Current resume — source7cefa165

See **[gameplay-integration-resume.md](gameplay-integration-resume.md)** and `gameplay-integration-resume-verification.json` for the current source, exact executed tests/stage hashes and four linked implementation prerequisites. All three earlier prerequisite handoffs are integrated. Native list/profile/scissor services and the title-pass raster bridge compile;114 combined world-service tests,6 pass-link tests and30 effects tests pass. No concrete live scene sink, title boot or gameplay acceptance is claimed. Fresh coverage remains2,414 candidates/274 entries, including inside-cut false positives; the milestone gate is not closed. RT-only cherry-pick was aborted because its inherited base APIs are absent; selective native-base uplift is assigned.

## Historical first attempt — source984c0e8f

The results below are preserved historical evidence, not a claim that the latest source was used for its earlier GPU fixture or save preparation.

Task `t_f72de62d`, 2026-12-10. Runtime/code verified at **984c0e8f78ff0eeee53e8c3c8bb4a8d0b4e19aa2**, branch `wt/t_f72de62d`. Exact source, executable, DLL, fixture readback and log hashes are in `gameplay-integration-verification.json`.

**The requested gameplay scene has not been reached or rendered. No title boot was performed.** This is a staged, compiled integration plus tested context-independent material/item services, not an installed world producer chain. The boot coverage gate is still open; do not turn an offscreen fixture, successful hook return, prepared save or skipped pass into a gameplay claim.

## Integrated

Merged runnable runtime `b8e25a5d` into the documentation baseline; selectively applied discovery, resource/raster services, validation, selected-save launcher and constant-ring lifetime changes. Did **not** import the disallowed `thread_render_state` mirror, its stock renderer callbacks, or its debug-scene blit.

New host services:

- `native_geometry/world_material.rs`: explicit technique/pass selection over owner-published FXDB identities, copied material constants and texture references, native fixed-state changes and title epoch stamps. Opaque native pass handles are never dereferenced. Publications use existing S3 BindTables/FrameRing. Apply failure restores exactly touched bindings, pending/sampler/record metadata, dirty state and attempted stamps; committed fixed fields survive a refusal. A later *different* material regression detects stale-binding contamination. Ring allocations are never rewound.
- `native_geometry/world_item.rs`: classic indexed item acquisition from title group/index and coherent root leases. Keeps native generation with the vertex layout join, checks logical/range/alignment bounds, and fills existing raster DrawSpec geometry fields. Does not invent resources or upload them at draw time.
- `sv-prim/bind_tables/table.rs`: touched-slot checkpoint/restore used by the material transaction.

These services are compiled into the host and exercised by tests. **They have no installed live list/material/item hooks yet.** The material API uses explicit technique input, not a fabricated guest renderer context. The caller must supply proved vertex inputs/selection and shader state.

## Executed on this revision

| Check | Result |
|---|---|
| Material/item regressions | 27 passed |
| Native raster CPU / scoped host adapter | 28 / 4 passed |
| Independent TXD tiler oracle | 6 passed |
| Streamed-layout CPU / resource lifetime fixtures | 19 / 12 passed |
| Entity-asset fixtures | 10 top-level passed; one nested validation child also passed |
| Selected-save preparation / save-set tests | 16 / 9 passed |
| Release build, attach, stage audit and loader | Passed: 2,902 retarget rows; zero stock-byte, ELF-map or staged-patch mismatches; no unresolved armed imports |
| Real RTX5080 raster fixture | 1 acceptance test; two frames; 28 exact RGBA assertions; zero validation errors including teardown |

The raster run emitted **12 non-error validation messages**: three Galaxy overlay naming warnings and nine duplicate SDK layer-manifest warnings. It used authored fixture shaders, **not title world shaders**. Resource fixtures allocate real native images but are not actual scene streaming/soak witnesses. Existing compilation warnings remain.

Fresh staging output: `target/gameplay-stage`; logs and census: `target/gameplay-integration`. The staged PE SHA256 is `fc5af48d2deda930102f0b501949b6f50883b2b2f2f111543508f78c4c51f41a`.

## Gate that prevents a title boot

`tools/census/boundary_coverage.py` ran against this fresh staged PE: **2,414 UNCOVERED candidates across 274 renderer entries**. This includes known first-five-byte false positives (for example releases cut inside their bodies); it is **not** a count of 2,414 live missing owners. No complete milestone-reachability/inside-cut proof closes it.

The blocking native chain is still absent:

1. Opaque jobs 69/70/71 need native list/proxy dispatch, preserving list ordering, two-pass selectors, transforms, LOD/material decisions and batch scissor behavior. The reference path calls stock proxy slot 6 against a context mirror and is not approved. Its relocation census has 26 candidate slot-6 targets, not a proven live set. `0009B250`, `00301320`, technique-profile selection and active meshlet Path A remain unresolved producer contracts.
2. Join actual FXDB lowering/reflection, native slot/scalar values, model/camera publications and vertex declarations to RasterPipeline/DrawSpec. Existing `world_pass_provider` reads context offsets; no live producer invokes `with_submission`. The new material/item services do not close this join.
3. Required first-frame T2 lighting/shadows and T5 post outputs are not fully recorded. `native_lighting/passes.rs` has only tile-mask reset as a GPU NativeStep; other selected operations skip. `native_post/chain.rs` initializes recorder slots empty and refuses required missing outputs. These are execution gaps, not optional cosmetic features.
4. Terrain nonempty page processing and any enabled GI/RT dependencies must have native owners; do not disable the title's gates to obtain a picture.

Static references: `docs/design/renderer-context.md`, `docs/engine/gameplay-producer-contracts/README.md` (B0–B8), `docs/engine/boundary-coverage`, S6b minimum-pass specification. Decoder-only reference: `ed3e0a2b:docs/engine/world-draw-path` and `renderer-world-interface.md`. Their mirror-dependent execution is not merged or approved.

## Selected-save launch input

Executed current `prepare_save_launch.py` for unchanged **SARC0001**, 645,008 bytes, SHA256 `6c9429c841b8afd4e4eddc35b54523f7c8eb3da1c49c39d3da3c36c86add01bf`. Independently read back source/copy identity, user 1000, exactly one story directory and 12 copied profile-file hashes. Receipt stays under `target/gameplay-integration/save-prepared.json`. Save contents are private and are not attached.

**Prepared is not loaded.** Once native owners and the fresh coverage gate are closed, use `docs/howto/load-savegame.md` and the selected-save launch procedure in the producer-contracts document. Preserve normal title startup, native jobs and scripted landing input. Then capture title-side load/player readiness, real world rendering before/after camera-only input, resource generations, validation, repeated load/reload and exit. None of those witnesses exists for this revision.

## Separate unsupported source features

Streamed cube chains, D>0 volume-origin layouts, engine format 0x0B and ambiguous reduced footprints remain resource contract gaps. Material storage-relative scalar consumers, NGG/raw-pulling/active meshlet selection, no-input/dummy/null vertex stream shapes and unproved vertex formats remain outside the new classic item service. General indirect/mesh/compute submission and full lighting/post/RT conversion are not supplied by the classic raster fixture. If selected scene data requires any of them, acceptance remains unmet; no checkerboard or alternate primitive is a substitute.

## Reproduction

Use a private `CARGO_TARGET_DIR`, `CMAKE_GENERATOR=Ninja`, and add Visual Studio's bundled `Common7/IDE/CommonExtensions/Microsoft/CMake/Ninja` directory to PATH on this machine. A missing Ninja caused the first fresh-cache check to fail; adding the existing tool resolved it without sharing a live build cache.

```bash
cargo test -p skylinevice-arena-host --lib native_geometry::world_ -- --nocapture
cargo test -p sv-prim native_raster --lib
cargo test -p skylinevice-arena-host --lib native_geometry::submission::tests
cargo test -p sv-stream-bridge --test txd_tile_oracle -- --test-threads=1
cargo test -p sv-prim --lib startup_streamed_texture -- --test-threads=1
cargo test -p sv-prim --lib --features fixture-support streamed_resource_tests -- --nocapture --test-threads=1
cargo test -p sv-prim --lib --features fixture-support entity_assets -- --nocapture --test-threads=1
pwsh -NoProfile -File tools/tests/run_native_raster.ps1
py -3.12 -B tools/boot/test_prepare_save_launch.py
py -3.12 -B tools/boot/test_verify_save_set.py
# Build/attach/audit only; does not launch the title:
stage=D:/SkylineVice/.worktrees/t_f72de62d/target/gameplay-stage
bash tools/boot/stage-gate.sh --stage "$stage" --label gameplay-integration
py -3.12 -B tools/census/boundary_coverage.py D:/SkylineVice/target/ps5-boot-current/retail.exe "$stage/retail.exe"
```

Unset PYTHONPATH/PYTHONHOME before Python launcher/export steps. Use native `D:/...` paths for native Windows tools rather than Git Bash `/d/...`. Enable validation as documented in the resource/raster handoffs. Do not boot through the uncovered gate merely because these regression commands pass.
