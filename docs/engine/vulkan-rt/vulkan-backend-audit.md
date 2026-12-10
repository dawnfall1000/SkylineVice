# Vulkan backend: readiness for KHR ray tracing

Audit of the native Vulkan renderer with respect to hardware ray tracing: what exists, what the device
enables, and what has to be added before the engine's ray-tracing producers can be attached.

- **Audited tree:** branch `integ/r267` at `b8e25a5d` (2026-12-10), the current integration branch. Line
  numbers refer to that commit. `main` (`461e7a9d`) differs in `crates/sv-vkcore` (no `vk_memory.rs`, older
  `vk_device.rs`); `crates/sv-rt` is identical on both.
- **Method:** static reading only. No code was changed, nothing was built, booted or run. Statements about
  driver behaviour are from the Vulkan specification, not from a run on this machine.
- **Evidence outside git:** `target/wk-audit-rtmap/` (static map of the engine RT owner, 2026-12-09) is
  gitignored and cited only as a pointer.

## 1. Summary

1. The renderer device already negotiates `VK_KHR_acceleration_structure`, `VK_KHR_ray_tracing_pipeline`,
   `VK_KHR_deferred_host_operations` and `bufferDeviceAddress`, all optionally.
2. It does **not** enable `VK_KHR_ray_query`. Every native tracing kernel in the repository is a compute
   shader using `rayQueryEXT`, and nothing uses a ray-tracing pipeline. The enabled set and the consumers
   do not match; this is the first blocker.
3. The negotiated result is a local variable that is only printed. No owner can ask the device whether
   ray tracing is on.
4. `crates/sv-rt` holds a complete but unwired scene owner (BLAS/TLAS build, refit, compaction, retirement)
   and two ray-query kernels. The arena host does not depend on the crate.
5. The engine side is observed, not replaced: no installed hook feeds geometry or instances to a native
   acceleration structure.
6. The shared memory sub-allocator cannot hold buffers with a device address, so `sv-rt` allocates one
   `VkDeviceMemory` per buffer. That does not scale to a world scene.

## 2. Where the backend lives

| Area | File | Symbols |
|---|---|---|
| Instance, device, queue, feature negotiation | `crates/sv-vkcore/src/vk_device.rs` | `RendererPool::new` (380), `try_open_pool` (625), `DeviceExtras` (35), `EnabledShaderFeatures` (68), `DeviceServices` (269), `lock_renderer_pool` (17) |
| Device creation call and composition resources | `crates/skylinevice-arena-host/src/abi/renderer_resources.rs` | `open_renderer_pool` (91), `ArenaResources`, `DevicePlan::probe` (107) |
| Memory sub-allocator | `crates/sv-vkcore/src/vk_memory.rs` | `allocate` (658), `create_block` (776), `allocate_buffer` (810), `register_device` (416), `MemoryStats` (300) |
| Buffers | `crates/sv-vkcore/src/vk_buffers.rs` | `OwnedBuffer::allocate` (17), `allocate_limited` (33) |
| Upload ring and its submissions | `crates/sv-vkcore/src/vk_upload_ring.rs` | `UploadQueue::new` (385), `submit` (545), `timeline` (483), `collect` (493) |
| Formats | `crates/sv-vkcore/src/vk_formats.rs` | shared engine-format table |
| Bindless sampled-image set (descriptor indexing) | `crates/sv-prim/src/startup_bindless_heap.rs` | module doc (1-18) |
| RDNA2 ISA to SPIR-V | `crates/sv-shader/src` | `mem/model.rs` `ImageKind::Bvh` (685, 800-801, 866), `reflect.rs` (1575) |
| Frame submission | `crates/skylinevice-arena-host/src/startup_frame_output.rs` (755), `crates/sv-frame/src/startup_lane_tickets.rs` (861) | per-frame `queue_submit` |
| RT scene owner (unwired) | `crates/sv-rt/src/startup_rt_scene.rs` | `Registry` (153), `Registry::record` (514), `commit` (1005), `Geometry` (29), `SceneInstance` (50), `Frame::trace` (138) |
| RT tracing kernels (unwired) | `crates/sv-rt/src/startup_rt_trace.rs`, `startup_rt_bvh8.rs` | `SrKernels` (426), `required_device_extensions` (418), `bvh8::Pipeline` (161) |
| Standalone RT prototype (root crate, not the title path) | `src/gpu.rs`, `src/ray.rs`, `shaders/ray.rgen`, `ray.rmiss`, `ray.rchit`, `build.rs` | `verify` (`src/ray.rs` 351), `shader_table` (288) |

Device model: one logical device, one queue (`vk_device.rs` 692-694, first family with graphics, compute and
Win32 present, 659-673), Vulkan 1.3 required (650-653), discrete GPUs tried first (419-426). The device, the
queue and all owners sit behind a single mutex, `RENDERER_POOL` (13-21).

## 3. Extension and feature status

"Queried" means the feature struct is in the `vkGetPhysicalDeviceFeatures2` chain; "enabled" means it is in
the `VkDeviceCreateInfo` chain or extension list.

| Requirement | Status | Location | Note |
|---|---|---|---|
| Vulkan 1.3 instance and device | Required, hard failure otherwise | `vk_device.rs` 390, 650-653 | Satisfies the SPIR-V 1.4 and float-controls dependencies of the RT extensions. |
| `VK_KHR_acceleration_structure` + `accelerationStructure` | Queried and enabled when available | 701-706, 758, 766-770, 898-900, 906-907, 934-937 | Only the base feature bit. `descriptorBindingAccelerationStructureUpdateAfterBind` is not requested. |
| `VK_KHR_deferred_host_operations` | Enabled together with the above | 704, 898-900 | Extension only; no code uses deferred operations. |
| `VK_KHR_ray_tracing_pipeline` + `rayTracingPipeline` | Queried and enabled when available | 703, 759, 908-909, 934-937 | No consumer on the title path. Also a hard condition of `ray_enabled` (822), so a device with ray query but no RT pipeline gets no acceleration structures at all. |
| `VK_KHR_ray_query` + `rayQuery` | **Not queried, not enabled** | absent from `vk_device.rs` | Needed by `sr_trace_rayquery.comp`, `bvh8_rayquery.comp` (`GL_EXT_ray_query`). `startup_rt_trace.rs` 418-424 lists it as required. Only the test fixtures enable it, on their own devices (`startup_rt_scene_fixture.rs` 49-61, `tests/startup_rt_trace_fixture.rs` 55-69). |
| `bufferDeviceAddress` (1.2 core) | Enabled when supported | 818, 843 | Reported in the init log (986). The fixed renderer pool allocation gets `DEVICE_ADDRESS` (951-958). |
| Descriptor indexing (1.2 core) | Partly enabled when supported | 844-860 | `runtimeDescriptorArray`, sampled/storage image non-uniform indexing, `partiallyBound`, `updateUnusedWhilePending`, sampled-image update-after-bind. No storage-buffer or acceleration-structure update-after-bind. |
| `timelineSemaphore`, `synchronization2`, `dynamicRendering` | Required | 813-817, 842, 861-863 | The RT owner relies on the first two (`startup_rt_scene.rs` 216-219). |
| `maintenance4` (`maxBufferSize`) | Core in 1.3 | used at `startup_rt_scene.rs` 228, 267 | No action. |
| `VkPhysicalDeviceAccelerationStructurePropertiesKHR` | Not queried at device init | queried per registry at `startup_rt_scene.rs` 227-258 | Fine as long as one registry exists. |
| `VkPhysicalDeviceRayTracingPipelinePropertiesKHR` (handle size, alignment, recursion depth) | Not queried on the title path | only in `src/ray.rs` | Needed only if an RT pipeline is ever used. |
| `R32G32B32_SFLOAT` as AS vertex format | Checked by the registry | `startup_rt_scene.rs` 241-249 | Other engine position formats (16-bit, 10/11-bit) are not checked. |
| RT capability exposed to owners | **Missing** | `ray_enabled` is a local (819-822), printed at 986; not a field of `DeviceServices` (269-284) or `EnabledShaderFeatures` (68-79) | Compare `MeshShaderSupport` (140-182), which stores the result and a named refusal. |
| SPIR-V ray-query modules | Present as committed binaries | `crates/sv-rt/shaders/rt/*.spv`, `include_bytes!` at `startup_rt_trace.rs` 348, `startup_rt_bvh8.rs` 9 | No build step regenerates them; `sv-rt` has no `build.rs`. |
| SPIR-V RT pipeline stages (rgen, rmiss, rchit) | Root prototype only | `build.rs` 32-51 (`glslangValidator -V --target-env vulkan1.2`) | Not part of the arena host. |
| RDNA2 `image_bvh_intersect_ray` lowering | Refused by design | `sv-shader/src/mem/model.rs` 866, `reflect.rs` 1575 | The transformer rejects the stage; the trace is replaced by a hand-written kernel. |

## 4. Existing ray-tracing code

### 4.1 Device layer

`try_open_pool` computes `ray_candidate` from the three extension names (701-706) and `ray_enabled` from that
plus `bufferDeviceAddress`, `accelerationStructure` and `rayTracingPipeline` (818-822). Nothing else in
`sv-vkcore` refers to ray tracing.

### 4.2 `crates/sv-rt` (dormant)

`src/lib.rs` 1-8 states the crate is unwired and carries `#![allow(dead_code)]`. No other crate's
`Cargo.toml` names `sv-rt`.

| Module | What it does | State |
|---|---|---|
| `startup_rt_scene.rs` | `Registry`: BLAS per engine geometry key and revision, static (`PREFER_FAST_TRACE` + `ALLOW_COMPACTION`) or deformed (`PREFER_FAST_BUILD` + `ALLOW_UPDATE`) (177-183); compaction via query pool and `COPY ... COMPACT` (646-691, 947-961); refit via `UPDATE` (789-805, 932-934); TLAS per frame (883-894, 979-986); attribute tables for hit fetch (61-72); timeline-based retirement (486-496, 1005-1014). | Complete for CPU-supplied meshes. Exercised only by `startup_rt_scene_fixture.rs` (test-only module). |
| `startup_rt_trace.rs` | `SrKernels`: compute pipelines for the SR tracer (two workgroup shapes) and a bilateral denoiser; descriptor pool of 64 sets (437, 522-533); `RtSceneView`, `resolve_hit`. | Kernel and binding layout exist. Ray generation, binning and VBuffer packing of the original passes are not recovered (module doc 18-24). |
| `startup_rt_bvh8.rs` | Ray-query traversal kernel for the 32 Trinity BVH8 programs. | "Unarmed" (line 1). Contract in `docs/engine/ps5-bvh8-rayquery.md`. |
| `startup_rt_build_seam.rs` | Typed join of engine build rows into `Geometry`. | Data model only; no guest read. |
| `startup_rt_scene_hooks.rs` | Observation scopes at engine RT entries. | Observe only (lines 1-3). |
| `startup_bvh_stream.rs` | Request model for baked BVH blobs. | Every decision returns `Stock` (lines 1-4). |
| `startup_rt_trace_srt.rs` | Static tables for effect 753 (`sr_tracing`) recorder sites. | Evidence tables. |

### 4.3 Arena host

| File | Role | Relation to Vulkan RT |
|---|---|---|
| `src/prim/startup_accel_pointer_slot.rs` | Owner of the acceleration-bucket pointer slot at `0148C511`. | Lines 38-45: makes no acceleration structure; the RT consumers are reached only with the RT knob on. |
| `src/sched/startup_row180_gpu_scratch.rs` | Native buffer for the engine's 64 MiB GPU scratch reservation (`063EF5E0`). | Adds `SHADER_DEVICE_ADDRESS` and a dedicated `DEVICE_ADDRESS` allocation when supported (201-242) so it can serve as build scratch. The only non-test site in the arena host that sets this usage (the stream decoder in `sv-stream-bridge/src/stream_decode.rs` 210 expects it from its caller). |
| `src/sched/startup_row180_billboard_blas.rs` | Decodes the BB32 billboard vertex/index records into the `sv_rt::Geometry` shape. | CPU only; does not call `sv-rt`. |
| `src/sched/startup_row180_bvh_callbacks.rs`, `startup_row180_bvh_markers.rs` | CPU declarations for the console BVH callback effect. | No Vulkan. |
| `src/vkcore/startup_sr_enable.rs` | Master enable byte for SR (`B3F3DD4`). | Gate only. |

Installers: `tools/title-startup/installers/rt/` holds `attach_ps5_rt_scene.py`, `_rt_scene_hooks.py`,
`_rt_trace.py`, `_rt_build_seam.py`, `_bvh_stream.py`, `_row180_bvh.py`, `_scene_retire.py`,
`_sr_enable.py`. A text search of `installers/abi/attach_ps5_arena.py` finds calls to `install_row180_bvh`
(4266), `install_row180_gpu_scratch` (4297), `install_scene_retire` (4650) and `install_accel_pointer_slot`
(4662). The scene-hook, trace, build-seam and BVH-stream installers are not referenced in that file.

### 4.4 Engine producers (from the committed static map)

- `docs/engine/renderer-decomp/README.md` item 7: every build, refit and compaction path converges on
  `RecordRendererAccelerationStructureBuilds 063F4480` through context-interface slots
  `+0x2E8/+0x2F0/+0x2F8`.
- `docs/engine/ps5-bvh8-rayquery.md` ("Engine boundary and remaining joins"): geometry ownership precedes
  console descriptor creation; leads are `063F4480`, `064060F0`, `01366FC0`; the vslots are already
  console-shaped and are not the cut.
- `crates/sv-frame/src/frame_graph/gate_tables.rs` 158, 179, 189-190 and
  `crates/skylinevice-arena-host/src/sched/native_mainview/passlist.rs` 92, 216-256 list the main-view rows
  that touch the RT scene (`PrepareRetailRtSceneResourceAccess`, `RecordRetailRtSceneComputePrep`,
  `BindRetailRtScenePassInputs`, ...).
- Quality knobs depending on the scene owner: `crates/sv-quality/src/startup_quality_knobs_table.inc.rs`
  12-16, `Dep::RtScene` at `startup_quality_knobs.rs` 82, 104. The only non-test capability source found is
  `Capabilities::default()` (`startup_quality_knobs_overlay.rs` 59, 66), so these knobs are declined today.

## 5. Capability detection and fallback today

- All RT extensions are optional. A device without them still opens; `ray_enabled` is false and the only
  trace is the init log line (986).
- There is no stored capability, no named refusal and no fallback path, because no consumer exists.
- Opt-out of the engine side is by engine state, not device state: the SR master byte
  (`startup_sr_enable.rs`) and the application RT knob described in `startup_accel_pointer_slot.rs` 43-45.
- The fixtures create their own devices and fail if the extensions are missing; they do not exercise the
  renderer's negotiation.

## 6. Gap list, in dependency order

Each item depends only on items above it.

**G1. Device negotiation (`vk_device.rs`, `try_open_pool`).**
- Add `khr::ray_query::NAME` and `PhysicalDeviceRayQueryFeaturesKHR` to the query chain and the create chain.
- Split the decision: acceleration structures need `VK_KHR_acceleration_structure`,
  `VK_KHR_deferred_host_operations`, `bufferDeviceAddress`, `accelerationStructure`; ray query adds
  `VK_KHR_ray_query` + `rayQuery`; the RT pipeline is a third, independent bit. Today the RT pipeline is a
  condition for everything (822).
- Decide whether `VK_KHR_ray_tracing_pipeline` stays enabled. No title-path consumer needs it; all engine
  trace stages are compute.
- Request `descriptorBindingAccelerationStructureUpdateAfterBind` only if the TLAS is to live in an
  update-after-bind set.

**G2. Stored capability (`DeviceServices` / `EnabledShaderFeatures`).**
- Store the outcome in the style of `MeshShaderSupport`: enabled with the limits owners need
  (`minAccelerationStructureScratchOffsetAlignment`, `maxInstanceCount`, `maxPrimitiveCount`,
  `maxGeometryCount`), or a named refusal. Log it once.
- Publish it to `sv-quality` (`publish_capabilities`, `startup_quality_knobs.rs` 953) so `Dep::RtScene` knobs
  follow the device.

**G3. Memory for device-address buffers (`vk_memory.rs`).**
- `create_block` (776-804) allocates without `VkMemoryAllocateFlagsInfo`. A buffer created with
  `SHADER_DEVICE_ADDRESS` must be bound to memory allocated with `DEVICE_ADDRESS`
  (VUID-vkBindBufferMemory-bufferDeviceAddress-03339), so such buffers cannot use the blocks.
- Add a device-address variant of the pool key (or allocate all linear blocks with the flag when the feature
  is on) and a matching `OwnedBuffer` path.
- Until then `Registry::buffer` (`startup_rt_scene.rs` 329-384) makes one `VkDeviceMemory` per buffer.

**G4. Buffer usage on build inputs.**
- `ACCELERATION_STRUCTURE_BUILD_INPUT_READ_ONLY_KHR | SHADER_DEVICE_ADDRESS` exists only on buffers the
  registry stages itself (173-174, 338).
- Native geometry buffers of the renderer (vertex/index owners in `sv-prim`, the streamed-geometry path) do
  not carry these flags, so a BLAS cannot be built from data already on the GPU. Either add the flags at
  those producers when G2 reports support, or accept a second CPU-staged copy of every traced mesh.
- `ACCELERATION_STRUCTURE_STORAGE_KHR` is set by the registry (392-395); nothing to add there.

**G5. Scratch.**
- The registry has a pooled scratch with a 64 MiB default budget (274, 298-327) and aligns the address
  (895-906). One scratch range is shared by all builds of a frame, with a barrier after each (962-965), so
  builds are strictly serial.
- For batched builds, give each build its own aligned sub-range and issue one
  `vkCmdBuildAccelerationStructuresKHR` call with all infos.
- Decide whether the engine's own 64 MiB reservation (`startup_row180_gpu_scratch.rs`) is the scratch or
  stays separate; two 64 MiB pools for one purpose is waste.

**G6. Wire `sv-rt` into the arena.**
- Add the crate dependency and a `Registry` (plus `SrKernels`) component in `ArenaResources`
  (`renderer_resources.rs` 122-130), created only when G2 reports support, retired in `PoolResources::retire`
  before the device.
- Give it the frame's command buffer, the upload queue (`ensure_upload_ring`, `vk_device.rs` 332-351) and the
  timeline value of the frame submission for `commit`.

**G7. Engine producers to the registry.**
- Replace at the producers named in section 4.4: geometry registration (`064060F0`, the BLAS configuration
  callers of `01366FC0`), instance update (`063F6350`), and the build recorder `063F4480`. The existing
  hooks observe only.
- Inputs must be engine records (positions, indices, transforms, masks, generations), as
  `startup_row180_billboard_blas.rs` already does for BB32.
- Baked BVH packs need the converter path (`crates/skylinevice-bvh-convert`, `BakedTriangleAttributes` at
  `startup_rt_scene.rs` 41-48).

**G8. Scene binding for consumers.**
- A TLAS binding (`ACCELERATION_STRUCTURE_KHR`) and the two attribute tables must reach every tracing pass.
  The bind builders and the bindless heap (`startup_bindless_heap.rs`) have no acceleration-structure slot.
- The engine's aux cell (`startup_accel_pointer_slot.rs`) needs a mapping to the native scene, not a console
  descriptor.

**G9. Trace stages.**
- For each engine pass with `image_bvh_intersect_ray` (12 `sr_tracing` stages, `startup_rt_trace.rs` 5-11; 32
  BVH8 programs, `ps5-bvh8-rayquery.md`), recover ray generation, policy and output packing, then dispatch
  the ray-query kernel in its place. `sv-shader` refuses these stages on purpose.
- Add a build step (or a documented command) for the `.spv` files in `crates/sv-rt/shaders/rt`; today a
  source edit does not rebuild them.

**G10. Shader binding table and RT pipeline stages (optional).**
- Only needed if a pass is moved from compute ray query to an RT pipeline. `src/ray.rs` 169-330 is a working
  reference for pipeline creation, group handles and the SBT buffer (`SHADER_BINDING_TABLE_KHR |
  SHADER_DEVICE_ADDRESS`, handle alignment from `VkPhysicalDeviceRayTracingPipelinePropertiesKHR`).
- Nothing in the engine evidence requires it.

**G11. Fallback behaviour.**
- With G2 refusing: keep SR and the RT knobs off through the existing engine gates and decline the
  `Dep::RtScene` knobs with the device's reason. Do not add a software traversal.

## 7. Risks

**Allocation count.** `vk_memory.rs` 3-8 records `maxMemoryAllocationCount` 4096 on the target driver and
that per-resource allocations cost seconds per frame at retirement. The registry allocates per buffer: one
per BLAS storage, two per newly built geometry (inputs), one per compacted copy, and per frame one TLAS
storage plus three staged buffers (`startup_rt_scene.rs` 734-750, 864-882, 894). A world scene with thousands
of geometries will exceed the limit or stall. G3 has to land before G7.

**TLAS churn.** A new TLAS storage buffer and acceleration structure are created every `record` call (894).
Reusing storage sized for a capacity, or refitting, is not implemented.

**Upload ring limits.** `UploadLimits` is 32 MiB, 128 leases, 8 batches, 32 copies per batch
(`vk_device.rs` 341-346). The registry stages every position and index array through it in one `submit`
(909). Large meshes or many new geometries in one frame will not fit; `max_blas_ops` (default 64, 273)
bounds the count but not the bytes.

**CPU copies.** `Mesh` keeps the full index array and a per-vertex flag array on the CPU for every geometry
(108, 116) and compares indices on every reuse (630-631). Memory and per-frame cost grow with scene size.

**Single queue, single lock.** All device work is serialized by `RENDERER_POOL`. `Registry::record` requires
the same queue as the upload queue and an externally serialized command buffer (509-513), and calls
`upload.submit` inside (909), so a build is a queue submission made while the frame recorder holds the
lock. Long BLAS batches block every other renderer owner. `VK_KHR_deferred_host_operations` gives nothing
here: builds are device builds.

**Timeline contract.** `commit` asserts strictly increasing values (1006) and retirement reads one timeline
(491). The frame path has its own completion timelines (`install_completion_timelines`,
`renderer_resources.rs` 120) and the upload queue another (`vk_upload_ring.rs` 483). The value passed to
`commit` must cover the last trace that reads the TLAS, or buffers are freed while in use.

**Failed frames.** A recorded frame that is not submitted must be discarded together with its command
buffer (`startup_rt_scene.rs` 119-120, 1000-1004). The frame path's abandon handling
(`startup_frame_output.rs` 755) has to cover this.

**Vertex formats.** Only float3 positions are accepted (767-768). Engine geometry with packed positions
needs decoding first, on the CPU today.

**Descriptor pool.** `SrKernels` has 64 sets and resets the whole pool (`startup_rt_trace.rs` 437, 552-557);
the reset must wait for the last pending command buffer.

**Feature coupling.** Until G1 splits the decision, a driver that lacks only the RT pipeline loses
acceleration structures as well.

**Stale binaries.** The committed `.spv` files can drift from their `.comp` sources unnoticed.

**Tier scope.** The BVH8 programs belong to the Pro (Trinity) tier and are unarmed; the base tier selects
different programs (`ps5-bvh8-rayquery.md`, family table). Attaching one tier does not cover the other.

## 8. Not checked

- No build or test was run; the fixtures in `crates/sv-rt` were not executed for this audit.
- Whether the installed hooks listed in 4.3 execute in a boot was not observed.
- Which native vertex/index buffer owners would need the G4 flags was not enumerated per file.
- `DevicePlan::probe` (stream decode plan) was not read beyond its call site; it adds extensions through
  `DeviceExtras` and could be the place for G1 if the device layer is to stay consumer-neutral.
