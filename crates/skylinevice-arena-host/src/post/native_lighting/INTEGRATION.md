# Integrated native lighting parent hooks

Task `t_733921fd`; private branch `wt/t_733921fd`, coherent base
`7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542`.

This is **implemented callable integration of the supported owners**, not installed
world rendering, a GPU parity result, or permission to admit unsupported selected
branches. All production modules are now registered once in `mod.rs`. The parent
must use the factory below in its **existing MainView registry**, implement its
existing-frame recording bridge, and supply actual world inputs. No loader,
resource registry, console context, default camera, dummy image or installation
list was added. The old `native_passes()` adapter is intentionally a fail-closed
fallback, not a second functioning lighting installation.

## Incorporated ownership / authority

The branch includes GPU `52b9303656eb5e574832fc35eb213b86e7c16d47`, CPU
`87f3fea6baf8b5abd6b46859b6df2661b43b6600`, shadow
`c304c231e2c0a1f27aec7965c8b57969036b091e`, source-index closure `c65dd5cd`,
scene13 service `11c1175e`, task0 `c1fda494`/equivalent `9a803cf3`, and numerical
recipe `8bde027c`/equivalent `8d7a9ad6`. These are incorporated histories, not
files copied from a legacy mirror. The only integration-authored changes are
under `post/native_lighting/**`; prerequisites retain their own narrow shared
backend/scene-service extensions.

Read `docs/engine/native-firstframe-lightpost-contracts/README.md` first, then
`contracts/README.md`, `contracts/cpu-numeric/README.md`, `GPU-RECORDERS.md`,
`cpu-handoff.md`, and `cascade_record/delivery.md`. Earlier checkpoints are not
current blocker lists. In particular:

* inline062F6D30 gathers; CPU-only062FBA30 sorts, with the original sort ABI;
*512-byte N1 records are not the0x1002 bins transfer or either0x30 flag set;
* mixed resource scalar30 is independent; numeric34 is preserved;
* infiniteRR is **exclusive** current-nonzero CS273 shade / previous-nonzero
  CS272 clear / neither, not clear-then-shade; count constant is+0x0C;
* enabled scene RT/GI and the RT-laser manager selection are **different gates**;
* shadow init121/122, mandatory123 then124, actual counts/list producers and
 18 indirect consumers are not substitutes for one another;
* scene13 source selection, allocation publication and image-content epoch are
  separate. The actual content writer is CS280 USER2+130, not a common-buffer
  upload or a label.

## Exact parent API

All following paths are relative to `native_lighting`; APIs are crate-visible.
Concrete declarations are in `integration.rs` and `integration_cpu.rs`.

```rust
// Parent-owned existing native scene/resource services implement:
light_resources::SourceResources<integration_cpu::LightResource>
// lookup_resident / resolve_view / resource2_snapshot; exact signatures in
// cpu-handoff.md. Clone retains real ownership, not a naked native handle.

integration_cpu::prepare_cpu(
    frame: interface::FrameIdentity,
    camera: light_numeric::Camera,
    scene_resource_identity: u64,
    gather: worklists::SortedGather<integration_cpu::LightResource>,
    history: &worklists::LightHistory,
    actual_readers: Vec<interface::SelectedPass>,
    visibility: stage_transform::NumericVisibility,
    ring: &mut sv_prim::bind_tables::FrameRing,
) -> anyhow::Result<integration_cpu::CpuFrame>

integration::Scene13Plan::prepare(
    owner: Arc<record::PreparedLighting>,
    rec: &Recording<'_>, queue_family: u32,
    source: sv_frame::startup_scene_registry::Scene13SourceLease,
    output: cascade_record::OutputPublication,
) -> anyhow::Result<integration::Scene13Plan>

integration::Scene13Plan::sampling(&self)
    -> Arc<cascade_record::reveal_adapter::RevealSamplingInput>

integration::PreparedFrame::prepare(
    selection: integration::Selection,
    cpu: Option<integration_cpu::CpuFrame>,
    operations: Vec<(integration::Site, integration::Operation)>,
    dependencies: Vec<record::ProducerDependency>,
    scene13: Option<integration::Scene13Plan>,
) -> anyhow::Result<integration::PreparedFrame>

integration::PreparedFrame::publish_shared(
    &self, tables: &mut sv_prim::bind_tables::BindTables,
    slots: record::uploads::LightPublishSlots,
    footer_readers: &[interface::SelectedPass],
) -> anyhow::Result<()>

trait integration::SelectedFrameHooks: Send + Sync {
    fn record_lighting(
        &self, hook: integration::Hook,
        ctx: &mut sv_frame::frame_graph::JobCtx<'_>,
    ) -> anyhow::Result<integration::HookReceipt>;
}

native_lighting::native_passes_for(
    owner: Arc<dyn native_lighting::SelectedFrameHooks>,
) -> Vec<Arc<dyn sv_frame::frame_graph::NativePass>>
```

Implement that trait on the parent's **existing active-frame owner**. Obtain the
same selected transaction for the real `JobCtx`/world frame, use the existing
ranged recording/completion service, and call:

```rust
unsafe integration::PreparedFrame::record_hook(
    &mut self, hook: integration::Hook,
    rec: &mut Recording<'_>, image_key: usize, queue_family: u32,
    lighting_dependency: &mut dyn FnMut(&record::ProducerDependency, &Recording<'_>) -> Result<()>,
    legacy_dependency: &mut dyn FnMut(&legacy::LegacyProducer, &Recording<'_>) -> Result<()>,
) -> Result<integration::HookReceipt>
```

`HookReceipt` is noncloneable, with private construction: only the actual selected
transaction issues one. `commands()` is `Option<NonZeroU32>`; None is **source-off**,
not a recorded zero-command step. `frame()` identifies its actual selected frame.
A bridge without the real transaction must return an error, never a placeholder
receipt. No global current-frame/resource catalogue is introduced here.

The factory returns exactly the original order:

| Hook | PassId | range |
|---|---|---:|
| Legacy | MV-06 |68|
| Prepass | MV-07 |69|
| Tiled | MV-08 |70|
| Classification | MV-08 |70|
| Composite | MV-09 |71|
| Context | MV-15 |81|
| Reveal | MV-16 |82|

Both MV-08 owners must remain registered and in order. All factory callbacks run
so the transaction, not a resampled gate, verifies source-off hooks. They **do not**
claim GPU work for those hooks. Keep intervening GI/RT/main-view work in the
original parent pass order. Do not retain the old fallback vector alongside this
one: it refuses selected required outputs before emitting a partial reset.

For a parent already dispatching individual static sites, the underlying hook is
`unsafe PreparedFrame::record_next(&mut self, Site, &mut Recording, image_key,
queue_family, lighting_dependency_query, legacy_dependency_query) -> Result<StageReceipt>`.
A `Site` is `{range, sequence, substep}` from the original selected call path.
`Kind` is Legacy/Tiled/Initialize/Classify/Reveal/Directional/Processing.
`StageReceipt` has getters for site/kind/nonzero commands/real completion. Do not
copy artificial fixture site values as actual runtime offsets.

## Input capture, preparation and call order

1. Capture the parent's **actual world** view and selected scene-row identity,
   output/frame publication, title gates and complete `LightingSnapshot` once.
   `Selection` retains `frame`, CPU numeric `camera`, `globals`, `title`, independent
   `legacy`/`tiled`, `shadow`, `ray_path`, `gi_selected`, complete original
   `expected: Vec<(Site,Kind)>`, and named unsupported selections. Existing S3
   BindTables retain actual T/P/K and per-pass constants; the CPU axis/origin is
   not a fabricated replacement for GPU matrices. Never substitute loading gates,
   selector0, scene row0, or a fixed camera.
2. Under the real producer exclusion interval, use `ProducerBorrow`, build-resolved
   original CPU sort/helpers, `GatherInputs`, and the existing native resource
   services. `gather_and_sort` produces the typed `SortedGather<LightResource>`.
   `scene_resource_identity` is the resource2 scene-owner identity captured in
   that interval; it is **not assumed equal to a scene-row pointer**. The parent
   preserves the real mapping between them. The generic CPU producer performs
   actual profile/override/scheduler-bank selection; the service supplies coherent
   retained slots, not a second selector.
3. Call `prepare_cpu`. It executes the real native N1 numerical producer,
   creates actual immutable numeric/bins/flag/proxy uploads, and derives CS124's
   remap directly from sorted resource0 acquisitions. `LightResource::Sampled`
   contains the same-generation `Access`; `Acceleration` contains real native
   publication/path/build completion/lease, never an AS-to-image cast. The batch
   retains resource1/resource2 even when CS124 does not read them. Pending history
   remains noncloneable, outside the queue-retained immutable `CpuPayload`.
4. Prepare actual selected shared `SelectedPipeline`, raster/legacy and shadow
   owners using the worker APIs. Bind reflected ResourcePaths, never assumed
   binding numbers. The complete actual numerical reader manifest must include
   CS273, PS344, CS124 **when selected**, and every actual shared reader; unknown
   readers cannot see N1. For a selected all-resource0-absent case, use the pinned
   no-array specialization, not dummy images. A zero-light CS124 without a real
   existing numeric-owner binding remains an error, not an omitted classifier.
5. Acquire scene13 **once** from the existing service and retain its selection
   identity and same target Arc. Mint a fresh content `OutputPublication` from
   the actual previous content epoch. Prepare the real CS280 output Access with
   that epoch and the source's STORAGE companion, then its actual tiled owner.
   Call `Scene13Plan::prepare`; use `sampling()` when preparing all18 reveals.
   It verifies the actual CS280 writable USER2+130 descriptor/binding, matching
   image/view/range/content/lease, not an extra unbound Access declaration.
6. The scene13 dependency is a **reservation**, not `after_write` on unrecorded
   commands. This solves full-batch preparation without inventing image readiness.
   The actual matching tiled owner's successful recording fulfills it, setting
   the real writer segment exactly once. `WrittenDependency::require` and
   retirement reject an unfulfilled promise. Each reveal must hold that exact
   sampling Arc; a stale earlier writer or another plan cannot bypass the join.
7. Prepare real argument owner/init/classification/processing/reveal/directional
   operations. Classification consumes the exact CpuPayload numerical slice and
   its remap identity. The init/classification/reveal owner, frame and exact PPPC
   Arc join before commands. Current quads, light counts and job bounds counts
   remain independent domains. Put init at its source range70 position, not at an
   invented submit point. Preserve source-selected repeated processing/mip work.
8. Call `PreparedFrame::prepare` with **all** operations and existing GI/RT service
   publications. It checks frozen source gates, complete actual reader set,
   count/range/lease joins, source order, GI/scene role+publication+completion+lease
   joins, and the same-frame CS280 source. `FrameRequirements.rt_laser_selected`
   comes from the actual laser manager; it is not inferred from global RT enable.
9. Only after that succeeds, optionally call `publish_shared`. Actual registration
   routes/slot classes/IDs are parent inputs; they must be obtained from the real
   semantic binder. This publishes both independent flags, bins and numeric data
   atomically after domain/alias preflight. Alternatively keep private bindings.
   The selected PS344 bins binding is checked against the exact0x1004 native
   UINT texel-view range, whose actual produced prefix is only0x1002. Numeric
   bindings are exact count×512 buffer/range/lease and stride512. Proxy136-byte
   uploads must be the actual bound storage input or source-proved vertex stream,
   not a fabricated requirement that the shader use vertex input bindings.
10. Run factory hooks at their normal source points. They call the **actual**
    worker recorders, not callbacks that report success without recording.
    Initialization issues `ArgumentsInitialized`; mandatory classification issues
    `ArgumentsProduced`; reveal consumes it for18 real indirect calls. GI/AS
    completion queries occur at tiled consumption, not prematurely in range68.

A selected required native correctness failure is an error. This integration
never guards stock CPU continuation on state shape, never executes original
console rendering, and never replaces an enabled service with a fallback shader.

## Completion, pending consumers, abort and lifetimes

The parent serializes the existing history owner from CPU prepare through
accept/abort. Concurrent/stale prepares are rejected by history identity/version;
they are not silently merged. Original title producer exclusion still applies
while original sort/helpers read CPU state.

Recorded pending outputs are private. A downstream **same-recording** consumer can
use the checked scoped hook without forcing an early submission:

```rust
unsafe PreparedFrame::with_pending_outputs<T>(
    &self, rec: &mut Recording<'_>, queue_family: u32,
    consume: impl FnOnce(&mut Recording<'_>, &[cascade_record::ShadowResult],
                        &[legacy::LegacyReceipt]) -> Result<T>,
) -> Result<T>
```

It checks actual writer segment/resource/content/family proofs before handing
views to source-ordered consumers. The unsafe callback retains consumer leases
and must not publish the data as globally ready or completed. This is explicitly
pending use, not a zero-work/completion receipt. Shared trackers must retain the
same normalized ranges for later RAW/WAR/WAW transitions.

Cross-segment shadow inputs need the **same actual writer command segment**, or
an actual `Retired` query on its original frame owner. Same FrameGeneration alone
is not enough: an accepted prefix can retain the generation while changing the
command buffer. `retire_shadow_dependencies(&mut self, &mut FrameCommands)` updates
init/argument/scene13 proof only after real retirement; failed queries preserve
receipts for retry. Foreign-family transfers stay unadmitted without their owner.

After every selected final submission has actually been accepted:

```rust
PreparedFrame::accept(&mut self, &mut FrameCommands, &mut LightHistory)
    -> Result<integration::AcceptedFrame>
```

This queries each real native completion token. Pending(final submitted) or
Retired is accepted; Recording(including accepted prefixes), Aborted and unknown
are not. It validates pending history before mutation, commits it exactly once,
returns pending infiniteRR count publication, and exposes escaped leased
shadow/legacy outputs only in `AcceptedFrame`. The parent applies that CPU count
publication once with the accepted source-state transaction. Acceptance is not a
claim the GPU has already completed; resource/descriptor/upload leases remain
owned by the actual native queue owner until retirement.

`abort(&mut self)` drops pending history and unsubmitted operations, clears
externally inaccessible outputs and poisons reuse. Unexpected recording errors
also poison the suffix; an encoded prefix is never reported as a successful
whole-frame result or replayed. Never rewind ring bytes, clear native tracker
state, retire a scene resource, or release frame-owner leases to undo such a
prefix. Scene13 logical retirement withdraws lookup while existing Arc leases
survive; recreation has a fresh allocation identity.

## Completion / admission matrix

| Area | Implemented supported recorder / integration | Explicitly not admitted |
|---|---|---|
| CPU worklist/N1 | Actual gather/sort/helpers/numerics/planes/bins/flags/proxies/history, typed source resource selection; exact uploads now joined to actual GPU inputs | Unsupported host ISA/source bounds and unknown shared N1 readers return errors |
| Selected tiled | Actual checked compute, non-RT laser, infiniteRR exclusive shade/clear, mask/bounds, portal/proxy, native source ranges and real nonzero receipts | RT-laser selected nonempty work lacks its native scene-service recorder; never CS282 fallback |
| Scene RT/GI | Independent Base/BVH4, Trinity/BVH8 and GI publications retained and exact real completion inputs required | Missing enabled output/build receipt; wrong selected AS path; foreign-family transfer |
| Legacy | Actual separate3-vertex prepass,6×48-byte/item draws, optional third target and distinct target-specific mip chains | Selected legacy tail fullscreen; source vertex arithmetic/arm values must actually come from parent producer, not fabricated triangles |
| Classification/reveal | Exact init121/122→123→124→paired counts/list→selected130;800-byte25×32 args;18 actual indirect consumers; PPPC quads; two actual output images | Zero-light CS124 without real existing numeric-owner binding; zero-quad classification without a real existing plane-owner binding; unsupported source representations/device limits |
| Reveal source | Actual source13 leased primary/storage pair and bound CS280 content producer, fulfilled exact writer-segment promise, all18 same source Arc | Stale/foreign/unfulfilled content, clear/label/index upload mistaken for image production |
| Async-other / processing | Real Base/BVH8 directional selection and supported checked min/max/dilate/copy/mip compute hooks | Unproved selection/resource/queue variants are errors |
| Cascade prepass/composite | Source gates evaluated; missing selected owner rejected **before any frame command** | Per-cascade target/raster/setup owner and synchronous raster composite were not supplied by the three deliveries; no claims that existing caster jobs alone implement them |
| Range81 context | Actual frozen gate evaluated | Selected im/fullscreen/diverted path has no delivered full owner; cannot be skipped |
| Parent registration | `native_passes_for` implements actual seven-hook bridge, no new registry; old fallback refuses incomplete output | Real parent bridge/world capture must be installed by t_f72de62d; no installed/full T2/menu/world claim |

This is not a claim that the actual first-world frame chooses only admitted
paths. If its real snapshot selects an unadmitted row, the parent milestone is
blocked on that actual owner, not permitted to turn the gate off. No required
source fact is declared irrecoverable by this delivery. The matrix is executable
admission policy, not documentation-only completion of missing owners.

## Private verification / parent execution

See `integration-verification.json` for actual compilation paths/results and
`parent-fixtures.json` for the unified exact filters. No tests, original helpers,
new numerical kernels, GPU/window/audio/title or boot discovery were executed in
this integration run. Library and unit-test executable compilation/linking are
reported separately from behavior. Existing crate warnings remain.

Compile only, from this private worktree:

```bash
export CARGO_TARGET_DIR='D:/SkylineVice/.worktrees/t_733921fd/target/private-host'
export CMAKE_BUILD_PARALLEL_LEVEL=2
cargo check -p skylinevice-arena-host --lib --tests
cargo build -p skylinevice-arena-host --lib
cargo test -p skylinevice-arena-host --lib --no-run
```

Parent only, after integration into its private tree:

```powershell
& .\crates\skylinevice-arena-host\src\post\native_lighting\run-parent-fixtures.ps1 `
  -TargetDirectory <private-worktree>\target\lighting
# Optional original-source static fixtures, NOT GPU execution:
& .\crates\skylinevice-arena-host\src\post\native_lighting\run-parent-fixtures.ps1 `
  -TargetDirectory <private-worktree>\target\lighting -SourceShaderArchive <actual-shaders.rpf>
# Existing opt-in actual CS282 offscreen fixture, parent only:
& .\crates\skylinevice-arena-host\src\post\native_lighting\run-parent-fixtures.ps1 `
  -TargetDirectory <private-worktree>\target\lighting -RunGpuFixture `
  -DumpPath <actual-local-dump> -ValidationLayerPath <SDK-Bin>
```

The runner compiles fresh, then requires **exactly one passed test per filter**;
zero-match Cargo success is not success. The unified manifest includes the CPU
producer's66 exact filters, GPU/shadow regressions, and the new cross-component
contract/lifetime/history/source-order/negative fixtures. It does not claim that
CS282 execution proves CS124/proxy/legacy/shadow semantic parity. The parent still
owes actual selected integrated GPU/source-image witnesses and normal world-frame
validation after full source-path admission. Review child `t_049e452f` is the final
integrated cross-family gate; prior targeted findings were corrected, not an
assertion of a second full post-fix approval.
