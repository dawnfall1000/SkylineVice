# Context-free title FXDB → native raster bridge

Task `t_7c316d3d`. Implementation prerequisite of `t_f72de62d`; independent live QA remains `t_5d9de319`.

**Implemented service, not installed title behavior. No tests, GPU work or title boot were executed by this worker.** The coherent runtime baseline merged into this private worktree is `38c22329` (code `984c0e8f`), not the legacy context-mirror geometry branch. No source was changed in the main/shared tree.

## Interface and ownership

`crates/skylinevice-arena-host/src/prim/native_geometry/world_raster.rs` supplies:

1. `DeviceInput`: actual logical/physical device, instance, enabled shader features, raster limits/features, sampler capabilities, nonzero native epoch and an owner lease that keeps **both instance and device alive**. An `ash::Device` clone alone is not an owner. Physical device/feature identity, synchronization and optimal-tiled, single-sample native targets are caller contracts.
2. `WorldPass::lower(image, &MaterialPlan<Arc<EffectReadiness>>, Technique, &DeviceInput)`: verifies the current opaque native pass publication, readiness Arc, effect ordinal and selected technique/pass; obtains the existing `NativePassLink`, lowers the real mounted stages with `binder::lower_pass`, checks enabled features and single-sample rasterization per stage, builds the shared slot/scalar plan and relocates descriptor bindings/push offsets. No native handle is dereferenced. A required subgroup width must equal the queried default width; this service does not silently omit an explicit different-width stage requirement.
3. `FixedInput` + `FixedTables`: explicit raster/depth/color **engine interner IDs**, stencil reference, eight write-mask nibbles and blend constants. `TitleFixedTables` reads the shared CPU state registry after its unsafe constructor's lifetime/synchronization contract is met. Existing state decoders are reused; no guest renderer context, console register image or implicit default supplies fixed state. Every ID/reference must match committed `MaterialState` (initialize inherited native fixed state explicitly).
4. `DrawInputs`: a native graphics `Snapshot`, `UserDataShadow`, typed stride values, typed inline-buffer ranges, a sampler snapshot, leased `GeometryPacket`, `ClassicVertexInput`, authored declaration words/flags/strides, viewport/scissor and actual native target `Scope`. Capture material state, tables, scalar and sampler publications together under the native owner's serialization. This module cannot prove a snapshot assembled from unrelated moments is coherent.
5. `WorldRaster::prepare`: joins the exact mounted VS fetches with the authored declaration, validates the source generation and count×stride span, decodes fixed state, validates native format features and builds/reuses a real `native_raster::RasterPipeline`. Produces real `DescriptorWrite`s and a complete `DrawSpec`, calls the pipeline's preparation checks and returns `PreparedWorld { submission }`.
6. Parent passes `prepared.submission` to the **existing** `native_geometry::submission::with_submission`, then invokes its native list/item draw operations. The existing adapter/recorder retains resources through recording completion and applies a target clear only to the first successful recorded draw in that scope. Returning `PreparedWorld` is not command recording, queue submission, GPU completion or visible pixels.

`prepare` may build on a miss: call it off the hot draw path or during native preparation. The lazy pipeline cache uses existing `GfxPipelineKey` identity plus exact vertex input/fixed state, attachment formats, mounted readiness/link and native device epoch. Its `PassVariantId.effect` is the opaque native pass identity (not a dereferenced stock effect); full write-mask bits are separate from the normalized key field. Allocation generation is checked in the geometry/layout **join**, not used to rebuild an identical immutable pipeline for every allocation. Cache ownership is capped at 4,096 entries; FIFO eviction drops only the cache reference, never outstanding draw leases. Call `retire()` on native device/renderer retirement.

## Resource join

- Actual linked `SlotKey`s resolve against the supplied snapshot through `bind_tables::resolve`. `NativeSlots` uses existing context-free record/inline resolvers, never legacy slot callbacks with a fabricated `ctx`. A caller may provide a typed `SlotResolver` for another established native owner. There is no new resource registry, filename loader or geometry upload path.
- Pending CPU constants are copied through `TitleMemory::read` into the **existing `FrameRing`** before constructing the native descriptor. They are never represented by console address words. Existing transient bindings preserve their ring-page leases. Missing, duplicate, null, default-address, stock or unresolved slots are named failures, not zero descriptors or fallback assets.
- A reflected packed-inline root is accepted only as a proved `(pass inline range, qword index)` mapped to an explicit native `InlineRoot`. Dynamic/offset variants and ambiguous ranges refuse. No packed console pointer is decoded. Inline owner claims are matched using their **original shader binding and stage**, while descriptor writes use relocated set-wide numbers.
- Buffer/image descriptors preserve their coherent native lease, offset, range, view/format and usage. Texel descriptors reuse the existing leased texel-view provider, with an explicit same-startup-device preflight. Nonzero shader-relative offsets have no inferred scalar producer and refuse.
- `SamplerBank::capture` snapshots all published native sampler specs under the existing registry lock and materializes equivalent native sampler objects. The snapshot carries image/epoch/spec identity; preparation refuses a changed publication. Bank arrays and count buffers are fully populated and retained. Shader-constant samplers become **mutable SAMPLER descriptors with explicit sampler-owner leases**, not silently omitted immutable bindings. Partial creation cleans up owned handles.
- The draw retains pipeline, readiness/link, samplers, buffers, images, views and ring slices. Targets remain in Rust-owned `Scope`; the shared recorder owns upload visibility, feedback rejection, barriers, STORE→LOAD and completion retention. No private image tracker or fake target is introduced.

## Named limitations and remaining source contracts

- Only proved classic direct indexed raster. Mesh/NGG, raw pulling, no-input/dummy streams, indirect and compute stay outside this owner. Empty fetch declarations are not relabelled as classic input.
- Engine vertex formats `0x16` and `0x1A` explicitly refuse pending an enabled-feature/format proof; the common mapper is not allowed to substitute a format. All admitted attributes require real-device `VERTEX_BUFFER` support. Targets require native attachment support and enabled blends require `COLOR_ATTACHMENT_BLEND`; unused target slots do not blend.
- Unproved raster/depth/color flags, depth bounds, unsupported polygon/depth-clamp/conservative modes, static sampler comparison use, generic unsupplied push fields, unknown owner resources, scalar values, inline variants and shader-relative buffer offsets refuse by name. Unsupported static sampler encodings/features remain the existing binder's refusals; LOD-bias and mirror-clamp limits are additionally checked here.
- An effect remount/address reuse must not retain an old link: the existing pass-link cache now qualifies `(image, handle)` entries with weak readiness identity and replaces a changed publication. Lower/prepare also check current mounted identity and link publication. No new cache keeps old readiness alive by address alone.
- Index **values**/vertex extrema, exact material/model/camera semantics and authored declaration provenance remain the real producer's obligations. Buffer bounds and matching source tokens do not prove them.
- Parent must install the live list/material/item/camera producers, supply real mounted resources and final lighting/post targets, close fresh milestone coverage and run normal selected-save startup. This worker did not call a stock renderer, install a hook, run a live scene, validate title shaders on a device, capture pixels or prove presentation/soak. B0–B8 are not claimed closed.

## Verification and parent commands

Executed compile-only in the private worktree, using Visual Studio 18 Community's bundled Ninja on PATH and `CMAKE_GENERATOR=Ninja`:

```bash
cargo check -p skylinevice-arena-host --lib --target-dir D:/SkylineVice/.worktrees/t_7c316d3d/target/check
cargo check -p skylinevice-arena-host --tests --target-dir D:/SkylineVice/.worktrees/t_7c316d3d/target/check
git diff --check
```

All passed with existing repository warnings; not a warning-free claim. Exact logs/hashes are in this task's verification receipt/archive. A read-only independent Claude review identified original/relocated binding-claim mismatch, allocation-key cache growth, missing format checks, publication identity, sampler identity and texel-device checks. Those findings were addressed and the final library/test-target compilation repeated. No second independent post-fix review or test execution is claimed.

Authored **16 CPU bridge tests plus one pass-link publication regression**, compiled but **not run**. They cover stage relocation/coalescing, inline routing across stages and ambiguous/dynamic ranges, bank/static descriptor planning, explicit-zero versus missing scalars, typed stride values, unknown fields, fixed-state IDs/masks, format support refusals, pending-CPU copy/pinning, missing/duplicate/null resources, same-address native lease replacement and allocation-generation versus pipeline shape.

Parent regression commands (must assert nonzero/exact filtered test counts):

```bash
cargo test -p skylinevice-arena-host --lib native_geometry::world_raster::tests -- --nocapture
# Expect exactly 16 executed bridge tests, not merely exit zero.
cargo test -p skylinevice-arena-host --lib startup_native_pass_slots::tests -- --nocapture
# Expect 6 tests at this revision, including the new publication regression.
cargo test -p skylinevice-arena-host --lib native_geometry::world_material::tests -- --nocapture
cargo test -p skylinevice-arena-host --lib native_geometry::world_item::tests -- --nocapture
cargo test -p skylinevice-arena-host --lib native_geometry::submission::tests -- --nocapture
cargo test -p sv-prim native_raster --lib
pwsh -NoProfile -File tools/tests/run_native_raster.ps1
```

The last existing GPU fixture uses authored shaders, **not this title-pass bridge**. Parent acceptance must additionally exercise real selected title passes through `WorldPass` + `WorldRaster`, validate relocated SPIR-V, capture actual resource/scalar/vertex/target identities and exact visible geometry/depth/camera output, and retain validation through teardown. These paths are explicitly unexecuted here.

## Official Vulkan sources consulted

Fresh official chapters were cached locally under `.Vulkan-Encyclopedia/docs/docs.vulkan.org/spec/latest/chapters/`:

- `https://docs.vulkan.org/spec/latest/chapters/descriptorsets.html`: `VkDescriptorSetLayoutBinding` mutable versus immutable sampler bindings, sampler-object lifetime, layout binding/stage identity and push constant ranges/updates. This implementation deliberately writes leased mutable sampler descriptors.
- `https://docs.vulkan.org/spec/latest/chapters/fxvertex.html`: `VkVertexInputAttributeDescription`, VUID `format-00623` requires vertex-buffer format support; bindings/attributes/stride are explicit pipeline state.
- `https://docs.vulkan.org/spec/latest/chapters/pipelines.html`: dynamic-rendering attachment formats and VUID `renderPass-06062` prohibit blending for non-blendable formats. Format checks refuse unsupported state rather than approximate it.
- `https://docs.vulkan.org/spec/latest/chapters/shaders.html`: default subgroup-size contract and shader-stage execution requirements. Different required subgroup widths need an explicit stage-size-control extension of this service, not an ignored request.

The legacy `/spec/latest/man/html/` URL returned 404 and `/refpages/latest/refpages/source/` returned 403; the current official chapter paths above fetched successfully. Cached documentation is reference evidence; only the compile logs describe this revision's executed result.
