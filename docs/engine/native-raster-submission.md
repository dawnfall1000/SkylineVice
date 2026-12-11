# Native Vulkan raster submission — implementation and fixture

Task `t_b8d40a4a`, 2026-12-10. **This is a functioning native raster consumption service with real-device fixture evidence, not an observed title-world frame.** Normal title startup, the selected-save scene, and presentation into its actual final world target remain the existing integration/QA lane's work (`t_f72de62d`, `t_5d9de319`). No title was booted here.

## Revision and integration

The starting checkout `461e7a9d` is documentation-only relative to the runnable renderer. Merge baseline `d92820b8` incorporates geometry `ed3e0a2b` and its runtime ancestry for compilation and reuse. **Do not wholesale merge this branch into an independently integrated renderer. Cherry-pick this task's implementation/receipt commits**, reconciling the three small existing-file edits (`sv-prim/src/lib.rs`, `startup_reader_draws.rs`, host `native_geometry/mod.rs`). New files are isolated under `native_raster`, the host `submission.rs`, and fixture/runner paths.

That baseline contains the earlier engine-layout thread-context mirror. Its presence in ancestry is not approval. The new path never installs or reads that mirror, guest TLS renderer state, a console command buffer or a synthetic title context. Existing legacy material/item/list owners have **not** been re-cut by this change. The integration task must perform those native producer cuts rather than wrapping stock renderer calls in the new scope. Discovery's B0–B8 gates remain binding.

Resource task `t_d86dc2a5` finished separately at `fb136b7c` plus receipt `9ce02736`, on resolver baseline `f9b7c12d`. Those resource changes are not merged here. Their existing public `EntityAssetResolver` facade and documented coherent leases are compatible with this API; no duplicate scene loader, address cache, upload queue or resource registry was added.

## Implemented path

1. `sv_prim::native_raster::RasterPipeline::create` creates a real dynamic-rendering graphics pipeline from explicit vertex/fragment SPIR-V, vertex layout, topology, attachment formats, depth/stencil/raster/blend state, descriptor layout and push ranges. The call is unsafe: the producer supplies validated stage interfaces, actual enabled device capabilities and a device lifetime exceeding all pipeline/recording leases. It owns and cleans pipeline/layout/set layouts, temporary modules and partial pipeline failures. See `crates/sv-prim/src/native_raster/API.md` for the exact API.
2. `pipeline.prepare(DrawSpec)` checks shader-stage scope, vertex/index slices, UINT16/UINT32 index addressing, declared descriptors and counts, push-byte coverage, viewport/scissor and relevant limits. The resulting existing `NativeDraw` retains the pipeline Arc. Indexed vertex **values** plus base vertex remain the producer's obligation; checking the IB byte range does not prove vertex extrema.
3. `native_raster::record::record` accepts native colour/depth targets, rejects attachment feedback and conflicting descriptor layouts, requires real uploaded contents, reuses the shared image tracker and lease sink, and opens/closes dynamic rendering even on recorder error. It preserves STORE→LOAD/write dependencies through the shared tracker. Immutable mounted-TXD samples retain the existing owner-qualified eager-upload contract, not fabricated tracker state. Mixed/partial whole-image states remain named refusals rather than a guessed transition.
4. Host `native_geometry::submission::with_submission` installs only typed Rust-owned state for native producer calls. `native_geometry::submit` now records classic direct draws when such a producer is active, otherwise explicitly counts/logs a skip. The adapter checks the declared bound/quad index source and None/RectList expansion, derives target formats from the actual pipeline, clears only the first successfully recorded draw in a scope, and loads thereafter. Nested/unwound state is restored. The count named `submitted` means **command-buffer recording succeeded**, not queue submission, fence completion or visible pixels.
5. The existing generic reader's buffer barrier now includes destination `SHADER_STORAGE_WRITE`, preserving WAW dependencies as well as read-after-write dependencies for writable graphics storage descriptors.

Mesh/task, tessellation, geometry stages, ray tracing, indirect and compute operations are not disguised as classic raster draws. The new host adapter returns named errors for those operations. Existing dedicated mesh/compute owners remain separate. Baseline raster pipeline creation and the fixture request no ray-tracing features.

## Shader, camera and material boundary

Production shader source remains the user's local FXDB/RDNA2 programs, through the existing `sv_shader` lowerer. `Lowered::spirv` is the input representation this API accepts; it is **not** a new shader converter and does not replace title programs with the fixture GLSL. The existing mounted-pass binder must relocate/join stage reflection, semantic bindings and push data before pipeline creation. `create`'s structural scan is not a replacement for SPIR-V validation, feature checks or reflection.

The native producer supplies copied title model/camera constants and actual material resource bindings. This API never guesses engine handedness, T/P/K semantics or material policies. The new fixture uses an authored camera UBO and model push matrix to prove the native submission mechanics, **not the live title shader/camera join**. Per-live-pass title shader validation and that semantic join remain B4 acceptance.

## Resource and completion interface

- Geometry: acquire `startup_prim_rawview::resolve_root(image, engine_root)` (or the resource task's public resolver) once; carry `buffer/base/size/generation/lease` together into `BufferSlice`. Use checked ranges; do not resolve the root as its aux view, reupload static geometry at every draw, or acquire a second generation for its lease.
- Textures: acquire the resource task's coherent `StreamedBinding` snapshot; build the image `NativeBinding` from its view, format, subresource range and image Arc. `placeholder=true` is a diagnostic fallback, not scene acceptance. Keep the sampler owner as an extra lease for combined samplers or sampler arrays unless the owner registry already guarantees completion lifetime.
- Visibility: upload producers must register their layout/access under the **same executable namespace** before mutable image consumption. A naked image/view handle does not prove upload visibility. The native recorder refuses untracked sampled contents instead of invoking a legacy creation clear. Cross-queue use still requires actual semaphores/ownership transfers.
- Completion: reuse the active `Recording::retain` / `FrameCommands` owner. The existing recorder retains every buffer, image, descriptor pool, extra sampler owner and pipeline until that lane's fence. CPU unpublication may happen earlier; don't prematurely destroy the old generation. Multiple consuming lanes each retain their own leases.
- Targets: supply real target-registry bindings and selected pipeline formats; use STORE/LOAD for pass continuation. This service owns no swapchain or final-output selection. Integration must feed the title's lighting/post/composite/present path, not equate an offscreen debug target with a lit world frame.

## Reproduction and executed results

From this checkout in Git Bash, with a private build cache:

```bash
export CARGO_TARGET_DIR="$PWD/target/native-raster"
cargo test -p sv-prim native_raster --lib -- --nocapture
CMAKE_GENERATOR=Ninja cargo test -p skylinevice-arena-host --lib native_geometry::submission::tests -- --nocapture
# Real Vulkan work, opt-in. Requires the validation layer and shader tools; missing prerequisites fail.
pwsh -NoProfile -File tools/tests/run_native_raster.ps1
```

The runner compiles both authored GLSL stages with glslang for `vulkan1.3`, validates both modules with `spirv-val`, requires the ignored acceptance test to execute exactly once, and restores environment variables. SDK tool paths can be overridden with `SV_GLSLANG` / `SV_SPIRV_VAL`. `SV_RASTER_OUTPUT` selects the two-frame PPM; no original/generated title shader payload is shipped.

Executed on **NVIDIA GeForce RTX 5080** with Vulkan 1.3 dynamic rendering and synchronization2, `VK_LAYER_KHRONOS_validation` plus synchronization validation enabled:

- **28/28** native raster/target CPU regression tests passed.
- **4/4** host submission adapter CPU tests passed.
- Full `cargo check -p skylinevice-arena-host --tests` passed in the private cache (existing repository warnings remain).
- Real-device acceptance test passed: two 64×64 rendered frames, **28 exact RGBA assertions** covering interleaved XYZ/UV, UINT16 and UINT32 geometry, four texture quadrants/orientation, nonidentity model edges, near-before-far reverse-Z occlusion, and camera-only motion. Each draw uses the production prepared-draw and target-scope recorder. Two rendering scopes exercise preserved depth/colour STORE→LOAD hazards.
- Camera UBO leases remain alive after prepared packets are dropped, then expire after the fence/recording leases are released.
- **0 validation errors including teardown**. Three warnings are Vulkan loader naming-policy warnings for installed `GalaxyOverlayVkLayer`, `_VERBOSE` and `_DEBUG`, not draw/synchronization VUIDs. This is not a warning-free claim.
- glslang reports `11:16.6.0`; spirv-val reports `SPIRV-Tools v2026.4-0-gef96ed76`.

Raw logs, receipt and actual readback are attached to the task. The PNG is a nearest-neighbour enlargement of the side-by-side PPM for inspection: first frame left, camera-shifted frame right. It is labelled as a fixture, never a title screenshot. Independent Codex review of the core API and Claude review of the recorder/host/fixture found defects; fixes and focused regressions were applied and re-executed. No independent post-fix second review pass is claimed.

## Explicit remaining integration gates

No live title producer yet invokes `with_submission`; legacy callers therefore still skip rather than generate a fake successful draw. The integration owner must install native material/item/list producers, select actual uploaded resources and lower the corresponding title programs, preserve camera/model publications, and call this service without running stock console renderer bodies. Unknown meshlet selection, `0009B250`/`00301320` frontier, terrain and full lighting/post/present remain discovery's named gaps. Resolve the real scene's partial-mip/cube/volume/format needs with the resource owner; this whole-image baseline must not invent missing subresource state.

**Do not boot merely because this fixture passes.** Run the staged boundary coverage gate and close every milestone-reachable console frontier first. Normal selected-save startup, actual scene texture/geometry contents, camera correctness in title shaders, repeated load/unload, presentation and soak validation remain B0–B8 integration/QA acceptance, not results from this fixture.
