# Coherent RT uplift and scene lifetime seam

## Scope and pins

This handoff replaces the incompatible dormant-RT base on coherent runtime
`7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542`. It selectively carries RT-only
owners from `2a62b4f8`, checked conversion `71a44096`, and prior conversion receipt
`7b25a207`. It does **not** merge those histories or their inherited host geometry,
renderer-context mirror, debug-blit, or old `native_rtupdate` implementation.

Historical design/validation documents in this directory describe their own
pinned older branch. Their job installation, env toggles and previous GPU results
are **not evidence for this revision**. This document and `coherent-verification.json`
are the current source/interface receipt.

Implemented, privately compile-checked, independently reviewed; **no tests, GPU
submissions, windows, title boot, real scene rendering or live fallback were run
by this task**. Downstream integration/QA owns those acceptance gates.

## Exact parent interface and registration

1. Keep the existing no-mirror renderer. Add this module declaration to the host
   module root (parent owns that shared file):

   ```rust
   #[path = "sched/native_rt_scene.rs"]
   mod native_rt_scene;
   ```

   The exact new host module is compiled independently by
   `tests/native_rt_scene_seam.rs` without changing the shared host root here.
   `sv-rt` is already added to host Cargo dependencies.

2. After native device creation, create **one** `NativeRtScene::new(instance,
   physical, device, enabled_shader_features, max_frames)` on the renderer owner
   thread. It uses existing `startup_rt_scene::Registry`,
   `Completion::External`, the shared device-address allocator and shared
   `FrameCommands`, not another registry or title labels. The constructor is
   unsafe because device/queue identity and destruction order belong to the host.

3. Before any producer title reads or symbol dereferences, call
   `sv_rt::native_rt_scene::collect_selected(features, selected, |caps| { ... })`.
   `selected` is the actual native pass/scene requirement. An unselected pass
   does not invoke the producer. A selected unsupported device returns a named
   error **before** producer invocation. It does not silently waive selected
   GI/RT work. Coherent device init deliberately does not apply the historical
   `SKYLINEVICE_RT=0` override helper.

4. The parent collects its existing same-generation world-list/raster publications,
   actual material decisions and transforms inside that producer. Feed existing
   `startup_rt_build_seam::{Row,Raster}` to
   `startup_rt_baked::{prepare_bvh4,reconstruct}`. Assemble
   `SceneInput { geometries: Vec<SceneGeometry>, instances: Vec<SceneInstance> }`.
   Each `SceneGeometry` contains the existing `Prepared`, a source/material lease
   (`Arc<dyn Send + Sync>`) and explicit `Surface` contract. `GeometryKey.generation`
   is allocation identity; `Row.revision` is source content/mapping/material identity.
   Material/mapping/transform changes must advance revision even at the same address.
   No new scene loader, geometry representation or title-pointer cache is introduced.

5. In the native RT update body (jobs 37/78), after list publication and before its
   actual trace consumers, call `NativeRtScene::record(&mut FrameCommands,
   &mut UploadQueue, SceneKey, &SceneInput, consumer_stages)`. Pass the same native
   ordered queue/device as upload and the active frame recorder. The owner attaches
   `Frame::lease()` to that **active** frame generation before submission. It returns
   a coherent `SceneLease` (view plus resource/source leases), not bare descriptor
   handles. Every later recording using that view must retain its snapshot through
   its own last native completion. The current record's final fence must cover all
   build and trace commands. It is not safe to split build and later consumers onto
   unrelated queues without a new synchronization/completion contract.

6. Call `NativeRtScene::poll` every frame, **including unselected frames**, and before
   another record. Only real `Pending`/`Retired` submits commit new BLAS cache entries;
   only actual `Retired` receipts advance completion. Unknown/error receipts propagate
   without releasing resources; submitted-then-Aborted is an error, never retirement.
   The host also retains a backup resource lease per submitted receipt, covering a
   failed shared-retain operation. A record error requires the caller to abort/reset
   the command buffer, not submit it. Poll/resolve before starting the next registry
   record. This module does not manufacture success for failed submissions.

7. At producer release use `evict(GeometryKey)`; at scene replacement use
   `clear_scene()`. Frame leases keep already accepted GPU work alive. Withdrawal
   changes a Registry publication identity: a pending frame committed afterwards
   cannot resurrect its recorded cache replacements. Idle eviction is available
   through `evict_idle(now, idle)`. Clear external `PublishedScene` publications too.
   `PublishedScene::acquire` snapshots descriptors and leases together; the legacy
   `RtScene::view` is admission-only, not a resource lifetime acquisition.

8. Destruction: resolve/abort pending CPU recording, wait for the real device/queue
   completion, release frame/consumer publications, then RT owners, then shared
   allocator/device. A `SceneLease` does not itself keep a Vulkan device alive.

**Hook plan only:** parent integrates the native job callback and lifecycle calls
above into its current dispatcher/device teardown and supplies actual 1.002 named
producer identities from the existing list pipeline. Do not copy the historical
hardcoded 1.0 scene globals, begin/end render-phase code, old installer arms, or
`native_rtupdate` into this runtime. This seam has no title-memory reads, so there
are no unresolved scene globals to resolve inside it. No shared installer or current
geometry/light/post module is edited by this task.

## Conversion and material limits

- BVH4 conversion preserves explicit baked→raster permutation, sparse primitive
  domain, explicit primitive→index mapping, independently recovered winding,
  local/slot transforms, source geometry/primitive IDs, opacity and source instance IDs.
  It rebuilds Vulkan AS from triangles, never copies console AS nodes.
- Opaque BVH8 pack semantics remain opaque: deliberately use static
  `Input::Reconstructed` and label **engine-geometry reconstruction** with raster
  ordinal source IDs. This is not a packed BVH8 conversion claim.
- Scene admission refuses `AlphaTested` without actual UV/material/texture candidate
  evaluation. Nonopaque solid reference candidates in the authored diagnostic fixture
  are not an alpha-test implementation. Deformed reconstruction refuses until the
  shared native skinning/material/remap contract exists. No opaque fallback/flattening.
- Budget deferral may trace a previous BLAS. Its **complete old** geometry header,
  segment ranges, opacity, source-remap rows and producer leases are retained together;
  it is never paired with the current geometry's metadata. Instance transform/custom
  ID/material remain the explicit per-frame instance inputs, not inferred BLAS fields.

## Necessary shared support additions

Two shared support files were missing essential baseline APIs. Their exact additive
hunks were selected individually rather than replacing old files wholesale:

- `sv-vkcore/vk_memory.rs`: device-address pool family in existing allocator,
  `AddressMode`, `allocate_addressed`, `allocate_buffer_addressed`. Ordinary callers
  keep `AddressMode::None`; addressed blocks chain `DEVICE_ADDRESS` flags and never
  mix with ordinary memory. Existing dedicated/noncoherent/resource-tiling behavior
  remains. No per-buffer raw Vulkan memory allocator is introduced.
- `sv-vkcore/vk_device.rs`: negotiated AS + rayQuery limits/capability facade and
  device feature/extension chain, replacing unused ray-tracing-pipeline negotiation.
  Existing validation messenger and Vulkan memory-model device-scope feature are
  preserved. No automatic knob suppression. The historical offline env-probe helper
  is not applied by device initialization.

These are collision hotspots, reported on the board. Integrate both with this patch;
copying only conversion commits still does not compile. `Cargo.lock` contains the
corresponding local dependency graph updates only.

`SrKernels` is not installed here and its historical LocalSizeId/maintenance4
requirement remains explicitly documented in `startup_rt_trace.rs`. A parent that
selects it must satisfy that feature or rebuild the shader first; it is not served
by a debug output substitution.

## Authored verification and exact commands

Use a private `CARGO_TARGET_DIR`, never the shared `wk-r57`. Workers only compile;
**parent/QA** runs CPU and GPU commands below. The checker validates committed shader
manifest hashes internally (it no longer calls a missing `rt_shaders.py`). Each suite
requires one exact nonzero result; a zero-test Cargo success fails acceptance.

```bash
# Worker-allowed: manifest only, then both component and full host test compilation.
python -B tools/shaders/check_baked_rt.py --manifest-only
python -B tools/shaders/check_baked_rt.py --compile-only

# Parent/QA: six RT CPU suites plus the exact host-seam target.
python -B tools/shaders/check_baked_rt.py

# Parent/QA: same CPU suites + one exact ignored GPU oracle, synchronization validation.
python -B tools/shaders/check_baked_rt.py --gpu --vulkan-sdk D:/VulkanSDK/1.4.363.1

# Parent/QA: independent existing broader lifecycle/churn fixture (one exact test).
SKYLINEVICE_RT_FIXTURE_VALIDATION=sync cargo test -p sv-rt --lib \
  startup_rt_lifecycle_fixture::rtx_lifecycle -- --ignored --exact --nocapture --test-threads=1
```

Expected CPU suites: baked conversion **8**; native capability/material seam **3**;
source remap **4**; Registry helpers **6**; collector/receipt ledger **7**;
leased publication **2**; host seam **1**. Counts are authored-source counts, not
executed passes. The baked GPU test must run **once**, check >80 analytic hits and
>1000 analytic misses, >500 winding comparisons, >20 hits in each of two source
geometry domains, masks/camera/eviction and a pending-withdrawal rebuild; require
zero validation errors **including teardown**. Its compute consumer reads the actual
GPU instance/geometry tables and source remaps; raw GeometryIndex/PrimitiveId checks
are kept but are no longer the sole source-ID oracle. It covers nonzero instance
material distinct from BLAS material, nonzero source geometry, packed and identity
remap branches and old-metadata budget deferral against a distinct blocker.

The fixture is authored format-compatible hierarchy reference data, not a local
retail pack, loaded-save scene or in-game ray query. A live title consumer and actual
shader/resource contracts remain the parent's integration work.

## Independent review and corrections

Claude reviewed the main Registry/device/host lifetime seam; Codex independently
reviewed the Claude-authored GPU remap/fixture. Corrected findings: stale GPU fixture
revision ordering, missing checker dependency, distinguishable blocker/material/source
geometry coverage, per-BLAS segment bounds, reusable descriptor/range/dispatch rules,
withdrawal-before-commit resurrection, retain-failure backup lifetime and direct
Registry duplicate-key admission. Recompiled both complete test targets afterwards.
This records review plus applied corrections, not a second full independent pass or
runtime validation claim.

## Specification basis

Consulted official Vulkan Acceleration Structures, Synchronization and Memory
chapters, cached under `.Vulkan-Encyclopedia/docs/docs.vulkan.org/spec/latest/chapters/`:
`accelstructures.md`, `synchronization.md`, `memory.md`. Addressed memory uses the
shared allocator's flagged pool; AS build/copy/scratch dependencies and build→compute
read dependency remain explicit. Compute trace writes→source-remap reads, and
source-remap writes→host reads are explicit, with descriptor sets reset only after
the prior capture's native completion. Local source/ownership observations are not
specification guarantees. Cache excerpts and this revision's compile logs accompany
the handoff archive; shader validation is offline, not GPU execution.
