# Baked scene references → native Vulkan RT

## Scope and status

Implementation phase for `t_de95c756`, based on RT revision
`2a62b4f8957dc09d3c870502c7ee6b6a5f2f913d`. This extension is a **context-independent
conversion service**, not a new title hook, streaming loader or acceleration-structure
registry. Integrate its commits onto the coherent renderer tree; **do not merge the whole
inherited branch**, whose old thread-context mirror and unresolved 1.0 scene reads are not
approved for the current dump.

`cargo check -p sv-rt --tests`, the compile-only regression runner, the RT shader manifest,
two embedded SPIR-V validators and the full arena-host compile gate passed in this worker's
private target. Rust CPU tests and GPU/title work were **not executed**, per the worker
policy. The separately authored GPU oracle is not evidence of actual intersections until
QA executes it. [baked-scene-verification.json](baked-scene-verification.json) records exact
revision and evidence. No representative gameplay, BVH8 semantic conversion, live RT,
zero-VUID or raster-fallback acceptance is asserted by this implementation handoff.

Existing integration `t_f72de62d` and QA `t_5d9de319` own live joining and acceptance B0–B8.
The parent discovery contract is `b7d15150`,
`docs/engine/gameplay-producer-contracts/README.md` §5–8 on that branch. Its prepared
SARC0001-first-view scene is still the target; an authored quad is not a substitute.

## What the actual source format supplies

The user's “BHV” data are the local base/Pro `PSR_BVHL` BVH4/BVH8 carriers, not serialized
Vulkan acceleration structures. This task **does not claim complete hierarchy decoding**.
The proven and unproven parts are different:

| Part | Evidence and implementation | Limit |
|---|---|---|
| BVH4 header/domain | `bvh-convert::bvh4_prims::decode`, sampled base populate layout, `PSR_BVHL`, masked flags `0x200400ff == 0x20000068`; checked capacity/end/counts/64-byte leaf groups/reference start | Optional/other layouts return a named error, not guessed offsets |
| Geometry-local primitive references | Shader-derived geometry/pivot scans; reference locators/delta scans; per-reference opacity bit0; empty locators and spatial aliases | These are geometry-local IDs, **not** flattened index ordinals |
| Reference bit31 | Preserved by offline decoder, deliberately ignored by this adapter for triangle winding | Aliases can differ in bit31 without differing in triangle identity; it is not material alpha or winding |
| Engine geometry join | Caller supplies baked-ordinal → raster-ordinal permutation and explicit primitive → leased index-triple mapping | Counts, sorted mesh sizes and matching allocation shapes cannot prove the join |
| Positions and indices | Existing shared `Row/Raster` seam decodes Float32x3 / Float16x4 / Snorm16x4 and U8 / U16 / U32 indices to native float positions/u32 triangles | Source format/stride/offset and content generation must be independently proved by the engine adapter |
| Local/slot transforms | Explicit evaluated row-major 3×4 inputs, applied local then slot | No packed instance or transform payload is inferred |
| TLAS instances | Existing `SceneInstance` and Registry validate/use caller's world transforms, mask, custom ID and Vulkan flags | The actual title instance walk is not supplied by the opaque pack; source bit meanings must be proved upstream |
| BVH8 (Pro) | Existing code validates framing/directory/prefix/bounds and retains raw payload | Node/primitive/instance semantics remain unknown. No `Bvh8Decoder` has been invented |

The sampled offline raster comparison (`skylinevice-bvh-convert/tests/bvh4_raster_join.rs`)
is a geometry-domain lead, not a live material/winding/instance join. Some equal-sized
geometry assignments are ambiguous. This extension reuses that semantic decoder instead
of the older diagnostic A/B tail split or treating converter `BVHN` caches as packed PSR.
It does not package or extract title data, and it introduces no new addressable IDA finding.

## API and ownership

New module: `sv_rt::startup_rt_baked`.

- `PrimitiveMap { raster_geometry, index_triples }`: maps are indexed by **baked geometry
  ordinal**. `raster_geometry` is an explicit permutation of `row.raster` indices. Entry p
  selects the verified IB triple for source primitive p. The map length equals that source
  geometry's primitive domain. `u32::MAX` may denote an absent slot; a live reference to it
  fails, rather than wrapping or fetching another triangle.
- `prepare_bvh4(&Row { input: Input::Baked { packed, reservation, slot_transform }, ... },
  &maps) -> Result<Prepared>`: admits the sampled BVH4 reference layout, preserves sparse
  source slots and merges only consistent spatial aliases. Conflicting opacity/indices
  for a source ID fail the conversion transaction. Mode is `Bvh4ReferencesRebuilt`.
- `reconstruct(&Row { input: Input::Reconstructed { mutability: Static, slot_transform },
  ... }) -> Result<Prepared>`: explicitly uses all supplied decoded engine triangles when
  packed semantics are unavailable. It never silently retries malformed packed input.
  Mode is `EngineGeometryReconstructed`; IDs are **raster geometry/triangle ordinals**, not
  asserted to match packed IDs. This is the available BVH8 fallback, not Pro support
  being discarded or a claim that BVH8 itself was converted.
- `Prepared::geometry() -> Geometry<'_>`: borrows native positions/u32 triangles and
  `BakedTriangleAttributes`. Feed this into the **existing** `Registry::record` alongside
  native `SceneInstance`s. The Registry's existing opacity partitioning/hit-remap table
  consumes source geometry/primitive IDs. This fixes the seam's previous loss of all
  per-triangle opacity and provenance through `baked: None` on static joined rows.

The caller must acquire the same-generation VB/IB/content snapshot from the real resource
owner, retain its leases during this synchronous copy, and prove material policy, mapping,
winding and transforms. No `fs:0`, guest context, command descriptor, console AS pointer,
filename loader or second geometry registry crosses the API. Input slices cannot outlive
the copy; `Prepared` owns its decoded data. Bump `revision` when content, mapping, material,
winding or baked-in local/slot transforms change. `key.generation` must follow the actual
resource lifetime, not a count/shape observation or an independent cache.

`Raster.winding` is explicit and applied to indices before transforms. Negative-determinant
transforms naturally reverse facing; no extra guessed winding correction occurs. Baked
reference bit0 supplies opacity; `Raster.opaque` supplies reconstruction/dynamic opacity.
Inactive sparse holes use the inactive vertex sentinel and are marked opaque so an
otherwise opaque mesh does not acquire a candidate segment just for holes.

**Deformed reconstruction is a named gap.** The Registry currently admits per-triangle
baked metadata only for Static geometry. This new API refuses Reconstructed/Deformed,
rather than flattening multiple source geometries to geometry0 or losing opacity.
The legacy `Input::Dynamic` seam remains baseline behavior and is not new deformed
source-remap support. Shared native skinning output and stable dynamic hit remaps must be
integrated before extending this path.

## Failures and bounds

Conversion is side-effect-free with respect to the GPU, source registry and raster path.
A failure returns an `anyhow::Error` chain with object, generation, revision and precise
format/mapping/range reason. The engine adapter must inspect/log the **full chain** (`{:#}`),
choose its existing bounded diagnostic path and use a deliberate reconstruction request
only where real geometry is available. Do not trap from this helper, publish a fake BLAS,
force success, mutate raster ownership or replay console work into an absent context.

Unknown layouts, truncated headers/leases, bad offsets/counts, missing/duplicate geometry
mappings, live missing primitive mappings, conflicting aliases, out-of-range indices,
nonfinite referenced vertices/transforms and excessive native conversions return errors.
Referenced invalid data are strict conversion failures, not silently invisible scene
content; this intentionally tightens the old seam's sentinel handling for invalid triangles.
Absent baked source slots are still inactive and preserve subsequent primitive IDs.

The native join has a conservative **estimated 256 MiB output/working-data budget per row**;
large rows must be split at the engine. Reference decoding separately bounds the header's
**capacity at 32 MiB**, not the whole padded lease. These are independent bounds, not a
claim that total process peak memory is 256 MiB. Source leases are externally owned. Source
indices are expanded; opaque vendor node memory is never passed to deserialization.

## Capability, lifetime and synchronization reuse

This task adds no optional Vulkan device extension and no mandatory RT dependency to raster.
Keep the existing `RayTracingSupport` negotiation (AS + deferred host operations + ray query,
buffer device address and float3 vertex build support). Unsupported/refused devices retain
the existing raster device path and must not construct an RT Registry. The raster parent
reported a separate real-device raster-only fixture without enabling RT; this is inherited
parent evidence, **not** a rerun or no-RT gameplay result here.

The existing Registry owns BLAS/TLAS, upload buffers, scratch and compaction/refit lifetimes.
`Registry::record` copies inputs to its existing upload owner and emits build/trace barriers
on the externally serialized queue. `Frame::lease()` must be retained through **every last
trace consumer**, using the shared frame/receipt owner; only call `commit` after successful
submission. Wait for the matching completion before releasing leases; discard/reset an
aborted command buffer before dropping its frame. Synchronously withdraw released engine
keys and call `evict`; do not clear resource-owner registries from this adapter. This task
adds no untracked asynchronous upload or alternate completion clock.

This reuse does not fix all baseline debt. In particular, deferred rebuilds can trace the
previous BLAS with current attribute metadata; gated-off receipts/source-cache pruning and
release hooks need integration attention. The baseline job also reads unresolved 1.0 scene
symbols before capability checks, so `SKYLINEVICE_RT=0` is **not alone** a safe live-title
fallback proof. See existing `README.md` limits and re-cut/resolve it before title use.

## Authored regression and commands

Run from the coherent worktree, private `CARGO_TARGET_DIR`, **serially under the QA owner**:

```bash
unset PYTHONPATH PYTHONHOME
# Workers: compiles all RT test targets; does not execute tests/GPU/title.
py -3.12 -B tools/shaders/check_baked_rt.py --compile-only
# QA: eight conversion CPU tests, fails if Cargo matches zero tests.
py -3.12 -B tools/shaders/check_baked_rt.py
# QA: CPU tests, validates embedded trace/raygen SPIR-V, then one GPU test.
py -3.12 -B tools/shaders/check_baked_rt.py --gpu \
  --vulkan-sdk D:/VulkanSDK/1.4.363.1
# Full inherited AS lifetime/refit/compaction/churn regression (separate run).
SKYLINEVICE_RT_FIXTURE_VALIDATION=sync cargo test -p sv-rt --lib \
  startup_rt_lifecycle_fixture::rtx_lifecycle -- --ignored --exact --nocapture --test-threads=1
```

The current inherited fixture rig selects an RTX5080, not every RT-capable device. Production
negotiation is broader. GPU acceptance requires the actual device and validation layer;
unavailable hardware is a failure to validate, not a skip counted as success. The runner
preserves an explicit `VK_LAYER_PATH`, adds the SDK `Bin` to `VK_ADD_LAYER_PATH`, clears the
destructive negative-control switch and forces synchronization validation. Logs and
`receipt.json` go to `target/native-rt-baked` (choose `--output` to retain independent runs).

CPU coverage: sparse slots, opacity-consistent aliases differing only in bit31, independent
winding, transforms, nonidentity geometry permutation/source remaps, malformed/truncated
prefixes, mapping/vertex/count failures, half/snorm decoding, U8/U16/U32 index expansion,
explicit reconstruction, deformed refusal and lease-padding versus payload capacity.

The new opt-in `rtx_baked_reconstruction` feeds **authored, format-compatible PSR references**
through `prepare_bvh4` → production Registry → native BLAS/TLAS → production ray-query kernel.
An independent analytic plane oracle checks sampled hit/miss, distance, instance identity,
opacity-segment/local-primitive partitions, local+slot+TLAS transforms, reversed winding,
instance masks, camera motion, reconstruction and registry eviction. The frame lease is held
through the capture fence. Validation remains alive through device teardown; errors fail,
all warnings are printed/countable. Fixture-global counters are serialized by a mutex.

**The GPU oracle does not read back the source-ID remap table**; CPU tests check the source
arrays, while GPU checks cover raw native segment/local IDs. A real semantic hit consumer
must validate GPU remap lookup, material/alpha, actual title geometry and instance transforms.
`SurfacePolicy::AlphaTested` remains an actionable refusal; confirm-all coverage is not alpha.

## Remaining live acceptance (not claimed)

1. Install the actual pre-AGC engine producer into this service, using same-generation resource
   leases and proved mappings/material/winding/transforms. Do not enable the old context mirror.
2. Resolve the baseline RT job symbols for 1.002; close every milestone boundary before boot.
3. Run the exact CPU/GPU fixtures above, inherited lifecycle fixture and raster-only fallback.
4. Exercise the prepared selected-save representative world scene through normal startup;
   record actual geometry IDs, native ray results and GPU hit-remap/material evidence, and
   compare independent known hits/misses/visibility with raster geometry. A quad fixture
   cannot complete this gate.
5. Pro/BVH8: either recover semantic node/primitive/instance payload or record explicit
   engine-geometry reconstruction of the same visible geometry. Preserve this quality tier.
6. Validate shutdown/load-unload/resize/per-lane completion and baseline deferred-metadata
   correctness; collect pictures, validation, generations and bounded-memory evidence.

## Specification reference

Consulted official Khronos refpages for `vkCmdBuildAccelerationStructuresKHR`,
`VkAccelerationStructureGeometryTrianglesDataKHR` and
`vkGetDeviceAccelerationStructureCompatibilityKHR` (2026-12-10; normalized cache under
`.Vulkan-Encyclopedia/docs/docs.vulkan.org/refpages/latest/refpages/source/`). Native builds
require explicit triangle/instance inputs, alignment, supported formats and synchronization;
compatibility queries concern serialized Vulkan structures and cannot validate PSR carriers.
The existing AS notes in `.Vulkan-Encyclopedia/notes/patterns/acceleration-structures.md`
separate SDK rules from historical fixture observations.

## Archive and reuse follow-up, 2026-12-12

The unpacked PS5 directory F:/GTAVIPS5 contains the matching retail SELF and shader archive. The static BVH inventory must resolve mounted pbdr, pbdd and pbft store membership and the corresponding decoded geometry before assigning a conversion key. The sampled BVH4 primitive references still require the engine geometry and winding join. Deformed geometry and per-frame instances have separate lifetimes. Retain the checked primitive order, partition and remap once per verified static source generation, then reuse the native BLAS across compatible instance updates. The current startup_bvh_stream model is observe-only. No retail cache hit or live scene conversion has been verified.

The Xbox reference at E:/vodka b419376, crates/larp-gpu/src/rt.rs, describes a rehydrate operation rebuilding from geometry descriptions. It does not establish a portable hierarchy encoding. Compare its geometry, transforms, instance-to-BLAS mapping and reuse decisions separately from packed node bytes. Do not copy its mask-zero fallback for unresolved structures.
