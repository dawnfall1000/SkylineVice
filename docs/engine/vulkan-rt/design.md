# Vulkan ray tracing: attachment to the engine producers (first slice)

Design date 2026-12-10. Target tree: `integ/r267` at `b8e25a5d` (line numbers refer to it).

Inputs:

- Producer audit: `docs/engine/vulkan-rt-producers-audit.md` (branch `wt/t_ef8482cf`, `e480e505`).
  Its extension points are cited here as E1-E8, its open questions as Q1-Q10.
- Backend audit: `docs/engine/vulkan-rt/vulkan-backend-audit.md` (branch `wt/t_f6e66c6e`,
  `189b66ad`). Its gaps are cited as G1-G11.

Status of this document: sections 1-9 are the design (nothing was built or run when they were
written); section 10 records the implementation of steps a1-a5 and its deviations, section 11
that of steps b1-b2.
How to use the feature, its limitations and the follow-up list are in [README.md](README.md);
what was run on a GPU and what was found is in [validation.md](validation.md). As of 2026-12-10
the registry, descriptor and trace code has run on the RTX 5080 under the validation layer in
fixtures; nothing has run inside the title.
Design-time note: statements about `crates/sv-rt`,
`vk_device.rs`, `vk_memory.rs` and the frame graph were re-read in source for this design; engine
facts are taken from the producer audit with its own tags. Vulkan rules quoted here are from memory
of the specification and each one that an implementer relies on is listed in section 9 to be checked
against the spec (`vulkan-encyclopedia` workflow) before the code is written.

Addresses are PS5 retail ELF virtual addresses.

## 1. Decisions

| # | Decision | Reason |
|---|---|---|
| D1 | The first slice traces with **ray query in compute shaders**. No ray tracing pipeline, no shader binding table. | Every engine consumer is a compute program that does traversal inline (`MIMG 0xE5`, one node step per instruction) and keeps ray generation and hit use in the same program. The engine has no hit, miss or callable shader concept, so there is nothing to put in an SBT. Both native kernels (`sr_trace_rayquery.comp`, `bvh8_rayquery.comp`) are already ray-query compute. |
| D2 | `VK_KHR_ray_tracing_pipeline` is no longer enabled, and is not a condition for anything. | No title-path consumer (backend audit G1, G10). Today it gates acceleration structures as well (`vk_device.rs` 822). |
| D3 | The producers are attached as the **native body of render job type 37 / 78** (`RunRetailFrameRendererJob` 011E6B30 -> `RunRetailRendererFrameWithRtUpdate` 032325E0), not as per-callsite thunks. Game-side producers P1 and P2 keep running stock and are the input. | `docs/design/renderer-context.md`: the renderer is replaced at the game-core call boundary. 032325E0 and everything below it is renderer code. |
| D4 | `sv_rt::startup_rt_scene::Registry` stays the single owner of BLAS, TLAS and their lifetime. It is extended, not replaced. | It already implements build, refit, compaction, attribute tables and timeline retirement. |
| D5 | First slice geometry is staged from CPU as `f32x3` positions and `u32` indices (the registry's existing input). Building from buffers already on the GPU (G4) is a later step. | Keeps one vertex format and one code path while the adapters are proven. Cost: a second copy of traced meshes, accepted for the first slice only. |
| D6 | TLAS is rebuilt every frame, never refitted. BLAS: static geometry is built once and compacted; deformed geometry is refitted, with a periodic full rebuild. | The instance set changes every frame (P2 resets its counters and re-enqueues visible objects), so an update-mode TLAS would be invalid whenever the count changes. |
| D7 | With ray tracing unsupported or refused, the engine RT gates stay off and the title runs the non-RT paths it already has. No software traversal. | G11; the stock non-RT laser path is already owned (`post/startup_deferred_tiled_laser_fallback.rs`). |
| D8 | `PsrProgramsReady` 0E7C217D is never set. | It opens console builder gates (producer audit section 6). |

## 2. Capability gating

### 2.1 Extension and feature chain

All in `crates/sv-vkcore/src/vk_device.rs`, `try_open_pool`.

| Tier | Extensions | Features | Needed for |
|---|---|---|---|
| Base (already required) | Vulkan 1.3 | `timelineSemaphore`, `synchronization2` | Registry retirement and barriers |
| `accel` | `VK_KHR_acceleration_structure`, `VK_KHR_deferred_host_operations` | `bufferDeviceAddress` (1.2 core), `accelerationStructure` | BLAS and TLAS |
| `ray_query` | `VK_KHR_ray_query` | `rayQuery` | All tracing in this design |

Changes to the existing code:

1. `ray_extensions` (701-705): replace `khr::ray_tracing_pipeline::NAME` with `khr::ray_query::NAME`.
2. Query chain (758-770): replace `PhysicalDeviceRayTracingPipelineFeaturesKHR` with
   `PhysicalDeviceRayQueryFeaturesKHR`.
3. Decision (819-822): replace the `ray_enabled` local with `RayTracingSupport::negotiate(...)`.
4. Create chain (898-937): push the acceleration-structure and ray-query feature structs with only
   `accelerationStructure` and `rayQuery` set. `VK_KHR_deferred_host_operations` is enabled only
   because `VK_KHR_acceleration_structure` requires it; no deferred operation is used (builds are
   device builds).
5. `descriptorBindingAccelerationStructureUpdateAfterBind` is not requested. The TLAS is written
   into a per-dispatch descriptor set (section 5), not the bindless update-after-bind set.

The two tiers are negotiated together in the first slice: acceleration structures without ray query
have no consumer, so `Enabled` requires both. The reasons stay separate so the log says which one
failed.

### 2.2 Runtime capability flag

New type next to `MeshShaderSupport` (`vk_device.rs` 140), same shape:

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RayTracingCaps {
    pub min_scratch_offset_alignment: u32,
    pub max_instance_count: u64,
    pub max_primitive_count: u64,
    pub max_geometry_count: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RayTracingSupport {
    Enabled(RayTracingCaps),
    Refused(&'static str),
}

impl RayTracingSupport {
    pub fn negotiate(
        accel_ext: bool, ray_query_ext: bool, buffer_address: bool,
        acceleration_structure: vk::Bool32, ray_query: vk::Bool32,
        float3_vertex_format: bool, caps: RayTracingCaps,
    ) -> Self;
}
```

- Stored as `EnabledShaderFeatures::ray_tracing`, read through
  `EnabledShaderFeatures::ray_tracing_support()` and `require_ray_tracing() -> Result<RayTracingCaps>`
  (mirrors `mesh_shader_support` / the meshlet `require` at 186-193).
- Refusal reasons (fixed strings): missing `VK_KHR_acceleration_structure`, missing
  `VK_KHR_ray_query`, `bufferDeviceAddress` off, `accelerationStructure` off, `rayQuery` off,
  `R32G32B32_SFLOAT` lacks `ACCELERATION_STRUCTURE_VERTEX_BUFFER_KHR`, a zero limit.
- User override: `SKYLINEVICE_RT=0` gives `Refused("disabled by SKYLINEVICE_RT=0")`. This is the
  switch for testing the unsupported path on RT hardware.
- Logged once at device init, replacing the `ray tracing {ray_enabled}` field of the line at 986.
- `Registry::new` takes `RayTracingCaps` instead of re-querying properties (227-258 move to the
  device layer). The format check moves with it.

### 2.3 Behaviour when unsupported

| Layer | Behaviour with `Refused` |
|---|---|
| `ArenaResources` | `rt_scene` component is `None`; no registry, no kernels, no memory. |
| Quality knobs | `Dep::RtScene` is not added to `Capabilities`; those knobs are declined with the device reason (`sv-quality`, `publish_capabilities` at `startup_quality_knobs.rs` 953). |
| Engine gates | The RT knob (app settings +0x548, mirrors `C167119`, `C16711A`, `BE7780C`) and SR master byte `B3F3DD4` are left at their off values. They are off today, so the title runs as it does now. |
| Job 37 / 78 native body | Runs its non-RT part only; the RT stage logs once (`sv_core::startup_guard_log::observe_once`) and returns. |
| Consumers | `skylinevice_rt_trace_admit` returns 0 (no scene registered), which is the existing contract. |

Nothing in the non-RT frame changes: no extension is required, and no buffer usage flag is added to
existing owners in the first slice (D5).

## 3. Producer output to Vulkan objects

### 3.1 Scene (P1) -> `SceneKey`

- One native scene per engine scene record. `SceneKey.owner = GeometryKey { object: record address,
  generation: creation ordinal }`, `SceneKey.frame` = renderer frame counter.
- First slice attaches only the record that 032325E0 uses, `RetailRtSceneRecordStorage` 0BDB4720
  (list record 0). The laser scene `0BED1BF8` and the cascade scene `0BE7EEE0` are separate domains
  and get their own keys later; they are not merged into one TLAS.
- Lane storage (E1, E2): the engine asks for a storage size per lane (01375AE0 at 014A2C7A) and
  stores an owner at `[lane + 0x28]` (01364A80 at 03232DF8). On PC neither exists as engine-visible
  memory. The native body does not call 01364A80. The alloc arm at 014A2C83 keeps returning a null
  backing for size 0 (existing behaviour, `attach_ps5_regular_pixel_arm.py`). `[lane + 0x28]` stays
  null: it is a console slot (rule "leave console slots null, key a native registry by the engine
  object"). The native lane state lives in `RtLaneTable`, keyed `(record, lane index)`.

### 3.2 Geometry (P3) -> BLAS

Source rows and where they are read:

| Source | Site | Decode | `Mutability` | Key |
|---|---|---|---|---|
| Unit box (8 v, 36 i), unit quad (4 v, 6 i) | E3: cuts at 02C22A52 / 063EF5BA (`startup_row180_ph_g2.rs`) | 0x30 row layout verified in the producer audit: positions `f32x3` at `[vertex wrapper + 0x18]`, stride `[+0xC] & 0xFFF`, indices u16 or u32 at `[index wrapper + 0x18]` | `Static` | vertex wrapper address |
| Billboard shell (BB32) | E4: 06401496 | already decoded to positions and triangles in `startup_row180_billboard_blas.rs` | `Static` | shell address |
| Scene geometry | E4: `RegisterRetailRtGeometrySet` 064060F0 inputs (0x30 rows), via 06411A80 / 064126B0 and the four LOD sites | `build_seam::Raster` (`Xyz::{Float32x3, Float16x4, Snorm16x4}`, `IndexTriple::{U32, U16, U8}`) -> `join_batch` -> `Geometry` | `Static`, or `Deformed` when the object has a row in `RetailRtInstanceDeformationRows` 0BDB7A98 | drawable/model pointer (`[object + 0x28]`) plus LOD index |
| Baked `PSR_BVHL` blob | E4, `ResolveRetailEntityStreamingRequirementsAndBvhObject` 00351970 | not available (Q6) | `Static` | out of the first slice; a geometry whose only source is a baked blob is skipped and counted in a log-once line |

Vertex and index buffer requirements (first slice, D5):

- Positions are decoded on the CPU to `[f32; 3]`, indices widened to `[u32; 3]`, both staged by the
  registry (`Registry::stage`) into buffers with
  `ACCELERATION_STRUCTURE_BUILD_INPUT_READ_ONLY_KHR | SHADER_DEVICE_ADDRESS | TRANSFER_DST`.
- BLAS geometry: `VK_GEOMETRY_TYPE_TRIANGLES_KHR`, `vertexFormat = R32G32B32_SFLOAT`,
  `vertexStride = 12`, `maxVertex = count - 1`, `indexType = UINT32`, no transform data (the
  geometry-local transform in `Raster::transform` is applied on the CPU by `join_batch`).
- One BLAS per engine geometry key. Geometries inside it: one, or two when baked attributes split
  opaque and non-opaque triangles (existing registry behaviour, 574-619).
- `VK_GEOMETRY_OPAQUE_BIT_KHR` comes from `Geometry::opaque`. Runtime geometry is non-opaque by
  default (`Joined::geometry` sets `opaque: false`); the unit box, unit quad and BB32 are opaque
  only if their consumer pass proves it (Q9). Until then they are non-opaque and the kernel's
  `Policy` decides candidate confirmation.
- Non-finite positions and out-of-range indices disable only their triangles (existing, 701-733).

Build flags (existing `policy`, 177-183, unchanged):

| `Mutability` | Flags |
|---|---|
| `Static` | `PREFER_FAST_TRACE | ALLOW_COMPACTION` |
| `Deformed` | `PREFER_FAST_BUILD | ALLOW_UPDATE` |

Compaction policy:

- Only `Static` BLAS are compacted. The compacted size is queried in the build's command buffer
  (`ACCELERATION_STRUCTURE_COMPACTED_SIZE_KHR`, existing 966-976) and read without waiting once the
  build's timeline value has completed (646-662).
- New: skip compaction when the uncompacted storage is below `COMPACT_MIN_BYTES` (64 KiB) or the
  saving is below 1/8 of the storage. This keeps unit geometry and billboards from costing a copy
  and a second allocation each.
- Compaction copies count against the per-frame BLAS operation budget (`max_blas_ops`), builds
  first. A geometry is usable uncompacted until its copy has been committed.
- The engine's own compaction and copy decisions (01366FC0) are not replayed; they describe console
  blobs.

Per-frame budgets: `max_blas_ops` (default 64) and the upload ring (32 MiB, 32 copies per batch).
Geometry that does not fit is deferred to the next frame in arrival order; its instances are left out
of that frame's TLAS and counted. The registry currently fails the whole `record` call when the
budget is exceeded (697-700); section 6 changes that to deferral.

### 3.3 Instances (P4) -> TLAS

Instance buffer: `VkAccelerationStructureInstanceKHR`, 64 bytes, written by `instance_bytes` (193-213),
staged with `ACCELERATION_STRUCTURE_BUILD_INPUT_READ_ONLY_KHR | SHADER_DEVICE_ADDRESS`, address
aligned to 16.

| Vulkan field | Source | Notes |
|---|---|---|
| `transform` (3x4, row major) | engine object-to-world matrix of the instance, transposed from the engine's four columns | Must be finite with nonzero determinant (existing check). The Scarlett build transposes four columns into a 3x4 matrix; PS5 layout is Q1. |
| `instanceCustomIndex` (24 bits) | ordinal of the instance in this frame's instance list | Unique per frame (the registry enforces it). The engine identity (object pointer, engine instance id) goes into the CPU-side `RtInstanceRecord` table at the same ordinal, so a hit resolves through `InstanceCustomIndex`. The engine's own id is not used directly because its width and uniqueness are not established (Q1). |
| `mask` (8 bits) | engine instance mask when decoded (Q1); `0xFF` until then | Consumers pass their cull mask to `rayQueryInitializeEXT`. The per-pass mask values are Q9. |
| `instanceShaderBindingTableRecordOffset` (24 bits) | always 0 | Unused with ray query (D1). |
| `flags` (8 bits) | engine flags mapped as on Scarlett: force-opaque wins over force-no-opaque, cull-disable wins over front-counterclockwise | The registry rejects opaque and no-opaque together. Engine flag bit 4 (adds `0xC0` on Scarlett) has no Vulkan meaning assigned; it is kept in `RtInstanceRecord::engine_flags`. |
| `accelerationStructureReference` | device address of the BLAS selected for the instance's geometry key | From the registry. |

Shader-visible tables per frame (existing `TraceScene`): `instances` (uvec4 per `InstanceId`: custom
id, material, geometry ordinal, flags) and `geometries` (uvec4 per BLAS ordinal plus segment and
remap rows). `SceneInstance::material` carries the engine material/shader id when the consumer needs
it, else 0.

TLAS build: `VK_GEOMETRY_TYPE_INSTANCES_KHR`, one geometry, `primitiveCount` = instance count,
flags `PREFER_FAST_BUILD` (changed from `PREFER_FAST_TRACE` at 892, because it is rebuilt every
frame). An empty scene builds a valid TLAS with zero instances (existing, 856-863); consumers then
miss everywhere.

Where the instances come from: the queue items `{object, sort key, key}` that P2 enqueues through
014A23E0 into the three queues at record +0x98 / +0xA8 / +0xB8, with the drawable at `[object + 0x28]`
and a type at `[object + 0x30]`. The stock walker of those queues is `UpdateRetailRtSceneInstances`
063F6350, which does not run in the native body. Its per-item logic (geometry source, LOD choice,
transform, mask, deformation) has to be re-expressed natively and is **not decoded yet** (Q1). This
is the one prerequisite that blocks a populated TLAS; see section 8, item B1.

## 4. Update model

### 4.1 Signals

The engine has no dirty channel. The native body derives the same decisions from engine state it can
read directly:

| Native decision | Signal |
|---|---|
| Scene exists | record cell non-null, `byte_BE77800 == 1` (population on) |
| RT stage runs this frame | `RayTracingSupport::Enabled`, RT knob on, record queue counts nonzero |
| Geometry is new | key not in `Registry::meshes` |
| Geometry changed topology | `GeometryKey.generation` differs. Generation is a native counter bumped when the drawable at that address is released (section 4.4), so a reused address is never mistaken for the old mesh |
| Geometry deformed this frame | object has a row in `RetailRtInstanceDeformationRows` 0BDB7A98 (count 0BDB7A94) this frame |
| Instance set | rebuilt from the queues every frame; nothing is carried over |

The stock row flags and status words that 01366FC0 and 063F4480 test (build, refit, compact, status
bit `0x4000`; Scarlett flag mode `0x20` = refit) are console-side bookkeeping written by renderer
code that no longer runs. They are not inputs.

### 4.2 BLAS: rebuild or refit

`Geometry::revision` drives the registry:

| Case | `revision` | Registry action (existing code) |
|---|---|---|
| Static, unchanged | same as stored | reuse; compact when the size is ready (626-691) |
| Static, new or new generation | new key | full build, compaction query |
| Deformed, same vertex count and identical indices | frame counter | `UPDATE` from the previous BLAS into a new one (789-805). Source and destination are different objects, so the previous frame's TLAS stays valid while in flight |
| Deformed, topology changed | frame counter | full build (the `update` filter fails) |
| Deformed, refit count reached `REFIT_REBUILD_INTERVAL` (32) | frame counter | full build. New: `Mesh::refits` counter; bounds quality loss from repeated updates |
| Deformed, no deformation row this frame | unchanged | reuse |

Deformed positions: the engine skins on the GPU for the console (`bvh_skinning`, `bvh_skinning_smh`,
`instance_rotation_fixup`). Those effects are not run. The first slice does not attach deformed
geometry at all (skinned objects are left out of the TLAS and counted); it needs a native skinning
output that both raster and BLAS input share, which is G4 work.

### 4.3 TLAS per frame

1. Collect: walk the scene queues, produce `Vec<Geometry>` (only keys referenced this frame) and
   `Vec<SceneInstance>`.
2. `Registry::record(key, command, upload, &geometries, &instances, COMPUTE_SHADER)` on the frame's
   command buffer, at the position of the stock `RecordRendererAccelerationStructureBuilds` calls
   (E6; stock calls it twice, 03235DA5 and 0323677C; natively one call at the first position, the
   second is a no-op).
3. Publish (E7): build an `RtSceneView` from `Frame::trace()` and store it in the scene slot that
   `set_scene` registered. Consumers in command ranges 63 and 69-75 of the same frame read it.
4. After the frame's `queue_submit` succeeds: `Registry::commit(frame, last_use)`.
5. If the frame is abandoned: drop the `Frame` and clear the published view; never commit.

New in the registry: TLAS storage is reused. A small pool of TLAS storage buffers sized to the
high-water instance capacity (rounded up to the next power of two) replaces the per-frame
allocation at 894; the acceleration-structure object is still created per frame on a pooled buffer
that no in-flight frame references.

### 4.4 Lifetime and deferred destruction

- Everything a frame uses (TLAS, its storage, instance and attribute buffers, build inputs, scratch,
  the BLAS it references, compaction sources) is held by `Arc` in the `Frame`. `commit` moves the
  frame into `in_flight` with its `last_use` value; `collect_completed` drops it when the timeline
  reaches that value. No handle is destroyed while a submitted command buffer can still use it.
- `last_use` is the completion-timeline value of the frame submission that contains the last
  consumer of that TLAS. The registry is constructed with the frame completion timeline installed
  by `install_completion_timelines` (`renderer_resources.rs` 120), not the upload-queue timeline.
  The frame path must hand that value to the RT owner after a successful submit; values are
  strictly increasing (asserted at 1006).
- Geometry eviction: when the engine releases a drawable, the adapter calls `Registry::evict(key)`
  and bumps the generation for that address. The `Mesh` leaves the map immediately; its BLAS is
  freed when the last in-flight frame holding it retires. The release signal is the streaming
  retirement of the drawable; the exact engine site is open (section 8, O3). Until it is wired,
  a mesh not referenced for `IDLE_EVICT_FRAMES` (600) is evicted, which bounds memory but is not
  the final rule.
- Scene teardown: `ReleaseRetailRtSceneBackingBanks` 063F0C80 and `ShutdownRetailCRenderer` 064DAA70
  clear the published view and drop the scene's registry entries. `PoolResources::retire` drops the
  RT owner before the device; `Registry::drop` waits for the last committed value (1017-1032).
- Descriptor sets of the trace kernels are allocated per dispatch from a per-frame pool that is
  reset only after that frame's timeline value has completed.

### 4.5 Memory

G3 lands before any scene geometry is attached, because the registry allocates one `VkDeviceMemory`
per buffer and the driver limit is 4096 allocations.

- `vk_memory::create_block` (776) gains a `device_address: bool` parameter that chains
  `VkMemoryAllocateFlagsInfo { DEVICE_ADDRESS }`. The pool key gains the same bit, so
  device-address blocks are a separate pool family and existing blocks are untouched.
- `vk_memory::allocate` / `allocate_buffer` gain a variant taking `AddressMode::{None, Device}`
  (new `allocate_buffer_addressed`); dedicated allocations chain the flag the same way.
- `Registry::buffer` (329-384) switches to `allocate_buffer_addressed`; `Buffer` holds a
  `MemoryAllocation` instead of a raw `vk::DeviceMemory`.
- Scratch: stays the registry's pool (64 MiB budget). The engine's 64 MiB reservation
  (`startup_row180_gpu_scratch.rs`, 063EF5E0) is not used as build scratch in the first slice; they
  are merged when batched builds (G5) are done.

## 5. Consumption path, first slice

Choice: ray query in a compute pipeline (D1).

What the engine's consumers expect, and how each expectation is met:

| Engine expectation | Ray query | RT pipeline + SBT |
|---|---|---|
| Traversal happens inside a compute dispatch with an authored workgroup (`32x1x1`, `64x1x1`, `8x8x1`, `8x4x1`, `4x8x1`) | Kernel is a compute shader with the same local size (specialization constants) | Ray generation shaders have no workgroup; lane assignment would have to be re-derived |
| Ray generation, binning and hit use stay in the pass's own program | Producer writes rays to a storage buffer, consumer reads hits from one; both remain compute stages | Would split each pass across rgen/chit/miss stages that the engine never had |
| Per-pass hit policy (closest, any-hit visibility, candidate confirmation) is a few branches | `bvh8::Policy` (`SurfacePolicy`, `Faces`, `Output`) as push constants | One hit group per policy and material class, SBT layout to maintain |
| No per-material shading at the hit; passes fetch attributes from tables afterwards | `TraceScene` tables indexed by `InstanceId` / `GeometryIndex` / `PrimitiveIndex` | SBT record offsets would carry nothing |
| Device support | `rayQuery` | `rayTracingPipeline`; a second feature for no gain |

Binding contract (existing `bvh8_rayquery.comp`): set 0, binding 0 `accelerationStructureEXT`,
binding 1 input rays (48-byte `Ray`: origin/tmin, direction/tmax, `active << 8 | mask`), binding 2
output hits (32-byte `Hit`: `t,u,v,status`, then `InstanceId, InstanceCustomIndex, GeometryIndex,
PrimitiveIndex`). The TLAS reaches consumers through `startup_rt_trace::set_scene` and
`RtSceneView`; the engine's aux cell (`startup_accel_pointer_slot.rs`, read at 00C91465) is not a
carrier, it stays a CPU cell.

Minimal trace for slice (b): **`RT-DBG`, an opt-in diagnostic pass over the real title TLAS.**

- Enabled by `SKYLINEVICE_RT_DEBUG_TRACE=1`; off the normal frame path otherwise.
- One primary ray per pixel of a reduced extent (480x270) from the title's main camera (the native
  camera snapshot of `sched/native_mainview/camera.rs`), `tmin = 0`, `tmax = far plane`, mask `0xFF`,
  closest surface, non-opaque candidates confirmed (geometric coverage).
- `bvh8::Pipeline` with local size `8x8x1` traces; a second small compute stage turns each `Hit` into
  a colour (hash of `InstanceCustomIndex`, shaded by `t`) in an image that the existing title PNG
  capture writes out (`SKYLINEVICE_CAPTURE_TITLE_PNG`).
- It reads only what a real consumer reads (scene view, kernel, tables), so it proves binding,
  synchronization and lifetime end to end, and its picture can be compared with the raster frame.

It is a validation tool, not an engine pass, and it does not claim game integration of any RT
effect. The first engine consumer after it is the laser closest-depth pair (`deferred_tiled`
programs 283/284 on the base tier, 285/286 on Trinity), as `docs/engine/ps5-bvh8-rayquery.md`
recommends; it needs the pass policy proven first (Q9) and is outside this slice.

## 6. New types, files and interfaces

### `crates/sv-vkcore`

| File | Change |
|---|---|
| `src/vk_device.rs` | `RayTracingCaps`, `RayTracingSupport` (+ `negotiate`, unit tests in the style of 602-614); `EnabledShaderFeatures::{ray_tracing_support, require_ray_tracing}`; negotiation changes of section 2.1 |
| `src/vk_memory.rs` | `AddressMode`, device-address block pool family, `allocate_buffer_addressed`; `MemoryStats` gains `device_address_blocks` |

### `crates/sv-rt`

| File | Change |
|---|---|
| `src/lib.rs` | remove "UNWIRED" note and the crate-level `dead_code` allow once wired |
| `src/startup_rt_scene.rs` | `Registry::new(.., caps: RayTracingCaps, ..)`; sub-allocated `Buffer`; `COMPACT_MIN_BYTES`, `REFIT_REBUILD_INTERVAL`, `Mesh::refits`; TLAS storage pool; `PREFER_FAST_BUILD` for TLAS; budget overflow defers geometry instead of failing: `record` returns `Frame` plus `Deferred { geometries: Vec<GeometryKey>, instances: u32 }` |
| `src/startup_rt_scene_collect.rs` (new) | `RtLaneTable`, `RtInstanceRecord { object, engine_id, engine_flags, lod }`, `SceneCollector` (owns the per-frame `Joined` meshes, instance list and generation counters), `SceneCollector::{begin, push_geometry, push_instance, finish}`. Pure data, no guest reads, unit-testable |
| `src/startup_rt_scene_publish.rs` (new) | `PublishedScene` implementing `startup_rt_trace::RtScene` (holds the current `RtSceneView` behind a mutex; `publish`, `clear`) |
| `src/startup_rt_debug_trace.rs` (new, slice b) | `DebugTrace` (`bvh8::Pipeline` + colour stage + ray/hit buffers), `DebugTrace::record` |
| `shaders/rt/rt_debug_rays.comp`, `rt_debug_shade.comp` (new, slice b) | camera ray generation into the 48-byte `Ray` layout; hit to colour |
| `build.rs` (new) | compiles `shaders/rt/*.comp` with `glslangValidator -V --target-env vulkan1.2` when the tool is present and checks the committed `.spv` is up to date; never a hard dependency of a normal build (closes the stale-binary risk, G9) |

### `crates/skylinevice-arena-host`

| File | Change |
|---|---|
| `Cargo.toml` | depend on `sv-rt` |
| `src/abi/renderer_resources.rs` | `ArenaResources::rt_scene: Option<RtSceneResources>`; created when `require_ray_tracing()` succeeds; retired first in `PoolResources::retire`; projected through `component_mut` |
| `src/rt/mod.rs`, `src/rt/startup_rt_scene_owner.rs` (new) | `RtSceneResources { registry, collector, published, pending: Option<Frame>, debug: Option<DebugTrace> }`; `record_frame`, `commit_frame(last_use)`, `abandon_frame` |
| `src/rt/startup_rt_scene_read.rs` (new) | The only file that reads guest memory for RT: `read_scene_record`, `read_queue_items`, `read_triangle_row` (0x30 layout), `read_unit_geometry`, later `read_instance` (B1). Layouts stay local to this file |
| `src/sched/native_rtupdate/{mod,job,passlist}.rs` (new) | Native body of job type 37 / 78, in the shape of `sched/native_mainview`. Passes: `RU-01` scene collect (E3, E4, E5), `RU-02` AS record (E6), `RU-03` publish (E7). `RU-xx` ids are provisional until the S5 spec assigns them |
| `src/sched/startup_row180_ph_g2.rs`, `startup_row180_billboard_blas.rs` | hand the decoded unit and BB32 geometry to `SceneCollector::push_geometry` instead of the named refusal |
| `src/startup_frame_output.rs` (755) | after a successful submit call `commit_frame(value)`; on abandon call `abandon_frame` |

### `crates/sv-frame`

| File | Change |
|---|---|
| `src/frame_graph/job_table.rs` | add the `JobRow` for job type 37 / 78 (`job_fn: 0x011E6B30`, range 41, contract `FG-RTUPDATE`). No row for these types was found in the table at `b8e25a5d` |
| `src/frame_graph/gates.rs` | `EngineGlobals` gains the RT gate bytes (`BE77800`, `C167119`, `0BDB7AE3`) if not already snapshotted |

### `crates/sv-quality`

`publish_capabilities(caps.with(Dep::RtScene))` only once slice (b) has a registered scene; until
then the knobs stay declined.

### Installers (`tools/title-startup/installers/rt/`)

- `attach_ps5_rt_scene.py`: becomes the installer for the job 37 / 78 native body and is imported by
  `installers/abi/attach_ps5_arena.py`. Install order: after the installers whose prologue bytes it
  checks (AGENTS.md "Install order").
- `attach_ps5_rt_scene_hooks.py`, `attach_ps5_rt_build_seam.py`: observation only; not installed.

### Environment switches

| Variable | Effect |
|---|---|
| `SKYLINEVICE_RT=0` | refuse ray tracing at device init |
| `SKYLINEVICE_RT_DEBUG_TRACE=1` | arm `RT-DBG` (slice b) |
| `SKYLINEVICE_RT_LOG=1` | per-frame one-line counts: geometries built / refit / compacted / deferred / skipped (baked, deformed), instances, TLAS bytes |

## 7. Implementation plan

Each step lists its check. Workers build with `cargo check` / `cargo build -p skylinevice-arena-host`
only; tests, fixtures and boots are run by the integrator.

### Slice (a): device enablement and acceleration structures from producers

| Step | Work | Depends on | Check |
|---|---|---|---|
| a1 | `RayTracingSupport` negotiation, ray query enabled, RT pipeline dropped, capability stored and logged, `SKYLINEVICE_RT=0` | none | unit tests for `negotiate`; init log shows `Enabled` with limits on the RTX 5080, `Refused` with the override |
| a2 | Device-address block pool in `vk_memory`; registry buffers sub-allocated | a1 | `vk_memory` unit tests; existing `startup_rt_scene_fixture` passes on a device opened through `RendererPool` instead of its own device |
| a3 | Registry changes: caps injection, TLAS storage pool, `PREFER_FAST_BUILD`, compaction thresholds, refit interval, deferral instead of failure | a2 | fixture cases: over-budget frame defers and completes over following frames; compaction skipped under threshold; TLAS storage reused |
| a4 | `sv-rt` wired: arena dependency, `RtSceneResources` in `ArenaResources`, commit/abandon from the frame path, `sv-rt/build.rs` | a3 | arena host builds; boot with RT knob off is unchanged (same frame picture, no new log lines except the capability line) |
| a5 | `SceneCollector`, `RtLaneTable`, `startup_rt_scene_read.rs` for scene record, queues and 0x30 rows; job 37 / 78 native body with `RU-01`/`RU-02`; unit box, unit quad and BB32 pushed as geometry | a4 | collector unit tests on captured row bytes; boot: `SKYLINEVICE_RT_LOG` shows the unit and billboard BLAS built once and reused, TLAS built each frame, zero validation errors |
| a6 | Scene geometry through the 064060F0 inputs (E4), static only; baked-only and deformed geometry skipped and counted | a5, prerequisite B2 | boot in-world: BLAS count grows with visible geometry, stays under budget, allocation count flat (`MemoryStats`) |
| a7 | Instances from the scene queues (E5) | a6, prerequisite B1 | boot in-world: instance count per frame matches the record queue counts minus counted skips |

Slice (a) is complete at a5 for "acceleration structures are built from real engine producers"
(unit and billboard geometry, empty or near-empty TLAS). a6 and a7 make the scene populated and
are blocked on the two static decodes in section 8; they are not worker tasks until those exist.

### Slice (b): TLAS binding and a minimal trace

| Step | Work | Depends on | Check |
|---|---|---|---|
| b1 | `PublishedScene`, `RU-03` publish, `set_scene` at owner creation, view cleared on abandon and teardown | a5 | `skylinevice_rt_trace_admit` returns 1 only in frames with a recorded scene |
| b2 | `DebugTrace`: ray generation from the native camera, `bvh8::Pipeline` dispatch, colour stage, per-frame descriptor pool, output to the title PNG capture | b1 | fixture: known camera and one box gives the expected hit mask; boot with `SKYLINEVICE_RT_DEBUG_TRACE=1`: PNG shows the traced silhouettes, zero validation errors |
| b3 | `Dep::RtScene` published to `sv-quality` | b1 | knob overlay shows the RT knobs admitted on RT hardware and declined with the device reason under `SKYLINEVICE_RT=0` |

With only a5 done, b2 shows unit geometry and billboards; with a7 it shows the scene.

## 8. Open questions

Resolved by this design:

| Question | Resolution |
|---|---|
| G1: keep `VK_KHR_ray_tracing_pipeline`? | No (D2). |
| G1: acceleration-structure update-after-bind? | Not requested; TLAS is bound per dispatch (2.1). |
| G5: engine 64 MiB scratch or registry scratch? | Registry scratch in the first slice; merge with batched builds later (4.5). |
| G4: GPU-direct build inputs or CPU staging? | CPU staging in the first slice (D5). |
| Q4: stock behaviour with `PsrProgramsReady == 0` | Not needed: 01364A80, 01366FC0 and 063F4480 do not run in the native body (D3). It matters only if job 37 / 78 is left stock, which this design does not do. |
| Where E2-E7 attach | One native job body, not call-site thunks (D3). |
| First consumer | Diagnostic `RT-DBG` over the real TLAS; first engine pass afterwards is the laser pair (section 5). |

Blocking prerequisites (static decompilation, to be done before the step named; they are diagnosis
work, not worker tasks):

| ID | What must be decoded | Blocks | Leads |
|---|---|---|---|
| B1 (Q1) | Per queue item, how 063F6350 obtains the instance transform, engine id, mask, flags, LOD selection and geometry source; and the PS5 instance row it writes | a7 | Scarlett: 96-byte row, four transform columns at +0..+0x3F, id (low 24) and mask (high byte) at +0x40, contribution and flags at +0x48 (`Renderer-Engine-Knowledge-Series-1.0.2.1.md` line 110). Instance ring `0E384120 / 0E384128`. 063F6350 pseudo-C in `target/pseudoc/06/063F6350.c` |
| B2 (Q7) | Meaning of row +0x00 (1 in the unit case) and +0x28 (0) for scene geometry; vertex formats other than 6 (`f32x3`) that reach 064060F0 | a6 | Scarlett 48-byte row; `build_seam::Xyz` already models `Float16x4` and `Snorm16x4` |

Open, not blocking the first slice:

| ID | Question | Effect |
|---|---|---|
| O1 (Q2) | Is list record 0 (0BDB4720) the `0BE779F8` scene? | Only the label of the first scene; the body uses whatever record 032325E0 uses. |
| O2 (Q3) | Lane meaning, and the 33-lane case with the RT knob on | `RtLaneTable` is keyed by lane index and does not interpret it. Needed before lane capacity is used as a budget. |
| O3 | Engine site that releases a drawable (exact eviction signal) | Idle eviction is used until known (4.4). |
| O4 (Q5) | Which RT settings are on in normal play; base versus Trinity per pass | Decides which consumer families to arm after the slice. |
| O5 (Q6) | Baked `PSR_BVHL` primitive decoder | Baked-only geometry is skipped and counted. Project rule: baked packs are authoritative and must be converted, so this is required before RT effects are called complete. |
| O6 (Q8) | Thread identity of job 37 / 78 and of the P2 callbacks | The collector reads the queues inside the render job, after the callbacks by frame order. If a live trace shows overlap, the queue read needs the engine's own ordering point. |
| O7 (Q9) | Per-pass tmin, masks, alpha and hit packing | Needed per engine consumer; not for `RT-DBG`. |
| O8 | Deformed geometry: shared native skinning output for raster and BLAS | Skinned objects are absent from the TLAS in the first slice. |
| O9 (Q10) | Scene-record layout evidence lives in gitignored `target/wk-audit-rtmap` (built against r229a) | The offsets used by `startup_rt_scene_read.rs` (queues at +0x98 / +0xA8 / +0xB8, lane count +0x10C, lane records 0x68 at +0x10) must be re-read from pseudo-C when that file is written, and the table committed under `docs/engine`. |
| O10 | Does the native frame-graph dispatcher see job type 37 / 78 enqueued during loading and in-world? | No `JobRow` exists today. If the job is not enqueued with the RT knob off, a5 needs the knob on to be exercised. |

## 9. Validation plan

Spec checks before coding (each is a rule this design relies on):

1. A buffer created with `SHADER_DEVICE_ADDRESS` must be bound to memory allocated with
   `VK_MEMORY_ALLOCATE_DEVICE_ADDRESS_BIT` (backend audit cites VUID-vkBindBufferMemory-bufferDeviceAddress-03339).
2. `VK_KHR_acceleration_structure` dependencies (`VK_KHR_deferred_host_operations`,
   `bufferDeviceAddress`, descriptor indexing) and `VK_KHR_ray_query` dependencies on a 1.3 device.
3. Scratch address alignment (`minAccelerationStructureScratchOffsetAlignment`) and that scratch
   ranges of builds in one command must not overlap.
4. `UPDATE` mode constraints: same geometry count, primitive counts, flags and index data as the
   source build; source built with `ALLOW_UPDATE`.
5. Compaction: source built with `ALLOW_COMPACTION`; compacted-size query valid only after the build
   has executed.
6. Access and stage masks for build input reads, AS writes and AS reads from a compute stage with
   ray query (`ACCELERATION_STRUCTURE_READ_KHR` at `COMPUTE_SHADER`).
7. Instance buffer alignment and the 24/8 bit packing of `VkAccelerationStructureInstanceKHR`.
8. Whether `R32G32B32_SFLOAT` as a vertex format must still be checked per device (the design keeps
   the check regardless).

Offline (no title), run by the integrator:

| Check | Command |
|---|---|
| Negotiation and memory unit tests | `cargo test -p sv-vkcore ray_tracing` and `cargo test -p sv-vkcore vk_memory` |
| Registry fixture on the renderer's own device negotiation | `cargo test -p sv-rt startup_rt_scene` |
| Collector and row decode on captured bytes | `cargo test -p sv-rt startup_rt_scene_collect` |
| Kernel fixtures | `cargo test -p sv-rt --test startup_rt_trace_fixture` |
| Shader binaries current | `cargo build -p sv-rt` with `glslangValidator` on PATH (build script reports drift) |

All GPU fixtures run serially with `SKYLINEVICE_VK_VALIDATION=1` and
`VK_ADD_LAYER_PATH=D:/VulkanSDK/1.4.363.1/Bin` (`docs/howto/vulkan-validation.md`); any validation
message fails the fixture.

Title boots (one per batch, unattended, `tools/boot/integrate-boot.sh` with
`SV_INPUT_SCRIPT=tools/boot/input-advance-landing.txt`; before each, `tools/census/boundary_coverage.py`):

| Boot | Settings | Pass condition |
|---|---|---|
| V1 unsupported path | `SKYLINEVICE_RT=0` | capability line says refused; frame picture and log otherwise identical to the pre-change baseline |
| V2 supported, RT knob off | default | capability enabled; no registry work; picture unchanged |
| V3 slice (a) | RT knob on, `SKYLINEVICE_RT_LOG=1`, validation on | BLAS built for unit and billboard geometry, TLAS built every frame, zero validation messages, `MemoryStats` allocation count stable over 2000 frames, frame-time graph flat |
| V4 slice (b) | V3 plus `SKYLINEVICE_RT_DEBUG_TRACE=1` | PNG of the traced image captured from the title; silhouettes line up with the raster frame of the same camera; zero validation messages |
| V5 lifetime | V4, run through a streaming transition (menu to world load) | no use-after-free validation message; BLAS count falls after eviction; no growth of in-flight frames |

Boots are judged from pictures (window capture and the title PNG) together with the log, not from
the log alone. RenderDoc capture of one V4 frame confirms the TLAS contents (instance count,
BLAS references) against the `SKYLINEVICE_RT_LOG` counts.

What these checks do not show: correctness of any engine RT effect. That needs a real consumer pass
with its own goldens (O7).

## 10. Implementation record: slice (a), steps a1-a5

Written 2026-12-10 with the implementation (kanban `t_3171fba4`, branch `wt/t_3171fba4`, on
`integ/r267` `b8e25a5d`). Sections 1-9 above are the design as written; this section records what
was built and every place it differs.

### 10.1 Status

| Step | State | Where |
|---|---|---|
| a1 | built | `sv-vkcore/src/vk_device.rs`: `RayTracingCaps`, `RayTracingProbe`, `RayTracingSupport`, `EnabledShaderFeatures::{ray_tracing_support, require_ray_tracing}`, `SKYLINEVICE_RT=0`, capability log line |
| a2 | built | `sv-vkcore/src/vk_memory.rs`: `AddressMode`, device-address pool family, `allocate_addressed`, `allocate_buffer_addressed`, `MemoryStats::device_address_blocks` |
| a3 | built | `sv-rt/src/startup_rt_scene.rs`: caps injection, sub-allocated buffers, `Completion`, TLAS storage pool, `PREFER_FAST_BUILD` TLAS, compaction thresholds, refit interval, deferral, idle eviction |
| a4 | built, see D-1 | `arena-host/src/rt/startup_rt_scene_owner.rs`, `abi/renderer_resources.rs` (`with_rt_scene`, retirement) |
| a5 | built, see D-5..D-8 | `sv-rt/src/startup_rt_scene_collect.rs`, `arena-host/src/rt/startup_rt_scene_read.rs`, `arena-host/src/sched/native_rtupdate/` |
| a6, a7 | not started | still blocked on B2 and B1 |

Verified: `cargo check -p skylinevice-arena-host --tests` and `cargo build -p skylinevice-arena-host`
succeed. Not run: any test, GPU fixture or title boot (worker rule). Nothing here has executed on a
GPU, and whether job 37 / 78 is enqueued at all (O10) is still unknown.

### 10.2 Deviations

| ID | Design | Built | Why |
|---|---|---|---|
| D-1 | 4.4 / a4: the registry is constructed with the frame completion timeline; `startup_frame_output.rs` calls `commit_frame(value)` / `abandon_frame` | `Completion::External`: the owner keeps a `FrameLedger` keyed by the recording's `FrameGeneration` and asks the frame owner for its status (`startup_output::frame_generation_status`) at the next visit. Submitted -> `commit` with the ledger's serial; aborted -> dropped without commit; retired -> `set_completed`, leases dropped. `startup_frame_output.rs` is not touched | The completion ledger's timelines carry engine stamps per lane, not one value per frame submission. `FrameCommands::generation_status` is the existing per-recording receipt and it distinguishes an aborted recording, which a commit must never follow. `Completion::Timeline` is kept for the fixture |
| D-2 | 3.2: `record` returns `Frame` plus `Deferred` | `Frame::deferred()` and `Frame::stats()` | Same data; the fixture call sites keep their shape |
| D-3 | 2.2: `negotiate` with seven positional arguments | `negotiate(RayTracingProbe)` | Same inputs, named |
| D-4 | section 6: add a `JobRow` for 011E6B30 and RT gate bytes to `EngineGlobals` | Neither. The gate bytes are read in `startup_rt_scene_read.rs` | `job_table.rs` is generated from the S5 TSV and the owner is keyed by function VA; the row only changes a log description. The gate bytes have one reader |
| D-5 | section 6: `attach_ps5_rt_scene.py` becomes the installer of the job body | No installer change | The owner is registered with the render-job dispatcher (`startup_frame_graph_jobs_facade.rs`), which already cuts every job body at 08BD23B0. It runs only with `SKYLINEVICE_NATIVE_JOBS=1` |
| D-6 | section 6: `native_rtupdate/{mod,job,passlist}.rs`, passes `RU-01`/`RU-02` | `mod.rs` and `job.rs`; the two stages are one function (`rt_stage`) | Two fixed stages need no pass list |
| D-7 | a5: unit and BB32 geometry pushed from `startup_row180_ph_g2.rs` | Unit box and quad are decoded at the two cut sites (02C22A52, 063EF5BA) into a table in `startup_rt_scene_read.rs`. BB32 is read by the job from the cell `g_RetailBillboard32VertexShell` 0BF2B008. The trap at 06401496 is unchanged | 06401496 lies inside 063F6350, which does not run in the native body, so that site cannot be the source |
| D-8 | 2.3: the job "runs its non-RT part only" | Native `BeginRenderPhaseJob`, range 41, RT stage, `EndRenderPhaseJob`. `BindRenderPhaseDefaultState`, the weak hook and the non-RT parts of 032325E0 are logged once and not reproduced | The non-RT parts of 032325E0 were never specified (138 KB of pseudo-C). Before this owner the dispatcher skipped the whole body, so nothing that ran before is lost |
| D-9 | 3.2: `max_blas_ops` default 64 | 14 in the arena owner | The upload ring refuses a batch above 32 copies; a frame stages two copies per new BLAS and three for the instance and attribute buffers |
| D-10 | 4.4: scene teardown at 063F0C80 and 064DAA70 | Only `PoolResources::retire` (device idle, then everything dropped) | The two engine sites are not cut today |
| D-11 | section 6: `sv-rt/build.rs` | Not added | It checks shader binaries; it belongs with the trace stages of slice (b) |
| D-12 | 4.1: stage runs when the RT knob is on and the queues are nonempty | Same, plus `SKYLINEVICE_RT_STAGE=force` (run for any scene record) and `SKYLINEVICE_RT_JOB=0` (leave the job unowned) | With the knob off in normal play nothing would exercise the path; the second switch isolates the new Begin/End if a boot stops there |

Also different from the text above: the stale-geometry rule under budget pressure. A geometry whose
rebuild is deferred keeps tracing its previous BLAS for that frame; only a geometry with no BLAS yet
is left out together with its instances.

### 10.3 Engine facts re-read for the implementation (O9)

From `target/pseudoc/03/032325E0.c` (the loop at `if ( dword_BDB4714 )`), recorded in the header of
`startup_rt_scene_read.rs`: record stride 0x460 from 0BDB4720; stock instance-update condition
`dword[+0x9C] | dword[+0xAC]` or `[[+0xD8] + 0x114]`; lane count `dword[+0x10C]`; lane capacity
`dword[+0x24] & 0x3FFFFFF`; lane mode `byte[+0x26C + lane] & 3`; lane records 0x68 bytes at
`qword[+0x18]` with the console owner at `+0x28`. The third queue count (`+0xBC`) was not re-read.
The scene record, `RenderPhaseType37Instance` 0BEFFFE0 and the three gate bytes are used as
retail 1.0 ELF addresses without rows in `retail-1.0-symbols.tsv`; they need rows before the
1.002 port.

### 10.4 Section 9 spec checks

Checked against the Vulkan SDK 1.4.363.1 registry (`validusage.json`, `vk.xml`), not from memory:

1. Confirmed: VUID-vkBindBufferMemory-bufferDeviceAddress-03339.
2. Confirmed: `VK_KHR_acceleration_structure` depends on (1.1 + descriptor indexing + buffer device
   address, or 1.2) and `VK_KHR_deferred_host_operations`; `VK_KHR_ray_query` on (SPIR-V 1.4 or 1.2)
   and `VK_KHR_acceleration_structure`.
3. Confirmed: scratch address multiple of `minAccelerationStructureScratchOffsetAlignment`
   (pInfos-03710); scratch ranges must not overlap among the `pInfos` of one command
   (scratchData-03704). The registry issues one build per command with a barrier between them.
4. Confirmed for the parts checked: update source built with `ALLOW_UPDATE` (pInfos-03667), same
   vertex format (pInfos-03763); scratch must not overlap the update source (scratchData-03705).
5. Confirmed: compaction source built with `ALLOW_COMPACTION` (src-03411, accelerationStructures-03431).
6. Confirmed: `ACCELERATION_STRUCTURE_READ` with a shader stage needs `rayQuery` enabled
   (dstAccessMask-03927 / 06256); `SHADER_READ` is valid at the build stage (07454).
7. Confirmed: instance data aligned to 16 bytes (pInfos-03715).
8. Confirmed: the vertex format check is a valid-usage rule (vertexFormat-03797); kept.

Two rules the design did not list: the acceleration-structure offset in its buffer must be a
multiple of 256 (offset-03734; the registry always uses offset 0), and the copy stage
`ACCELERATION_STRUCTURE_COPY` needs `rayTracingMaintenance1` (10752), so compaction copies are
synchronized at the build stage.

### 10.5 How to exercise

| What | Command |
|---|---|
| Negotiation and memory unit tests | `cargo test -p sv-vkcore ray_tracing` and `cargo test -p sv-vkcore device_address` |
| Registry rules without a GPU | `cargo test -p sv-rt --lib startup_rt_scene::tests` |
| Collector, lane table, receipts ledger | `cargo test -p sv-rt --lib startup_rt_scene_collect` |
| Guest reads and the stage gate | `cargo test -p skylinevice-arena-host startup_rt_scene_read` and `cargo test -p skylinevice-arena-host native_rtupdate` |
| Registry lifecycle, TLAS binding, kernel and debug trace on the GPU, with the validation layer | `SKYLINEVICE_RT_FIXTURE_VALIDATION=sync cargo test -p sv-rt --lib rtx_lifecycle -- --include-ignored --nocapture` with `VK_ADD_LAYER_PATH=D:\VulkanSDK\1.4.363.1\Bin` (validation.md section 3) |
| BLAS and TLAS on the GPU (RTX 5080) | `SKYLINEVICE_RT_FIXTURE_SPV=<spv> cargo test -p sv-rt --lib rtx_scene -- --include-ignored --nocapture`, shader compiled as `tools/title-startup/tests/rt/test_ps5_rt_scene.py --vulkan` does; for validation set `VK_INSTANCE_LAYERS=VK_LAYER_KHRONOS_validation` and `VK_ADD_LAYER_PATH=D:/VulkanSDK/1.4.363.1/Bin` (the fixture opens its own instance) |
| Title, supported path | boot with `SKYLINEVICE_NATIVE_JOBS=1 SKYLINEVICE_RT_STAGE=force SKYLINEVICE_RT_LOG=1`; expect the capability line, "native owner created", "first RT scene recorded" and one "RT scene frame" line per frame |
| Title, unsupported path | add `SKYLINEVICE_RT=0`; expect "ray tracing: refused (disabled by SKYLINEVICE_RT=0)" and "no native owner"; no registry, no memory |

## 11. Implementation record: slice (b), steps b1-b2

Written 2026-12-10 with the implementation (kanban `t_3731e523`, branch `wt/t_3731e523`, on
`wt/t_3171fba4` `c41e67b9`). Sections 1-9 are the design; this section records what was built and
where it differs.

### 11.1 Status

| Step | State | Where |
|---|---|---|
| Acceleration-structure descriptors | built | `sv-rt/src/startup_rt_bind.rs`: `tlas_layout_binding`, `write_tlas`, `TraceSets` (per-recording descriptor pool). `startup_rt_bvh8.rs` now takes `RayTracingCaps` and binds its TLAS through it |
| b1 publish | built | `sv-rt/src/startup_rt_scene_publish.rs` (`PublishedScene`), registered with `startup_rt_trace::set_scene` by `arena-host/src/rt/startup_rt_scene_owner.rs`; `native_rtupdate/job.rs` clears the view in every frame whose stage does not record |
| b2 `RT-DBG` | built, see E-1..E-4 | `sv-rt/src/startup_rt_debug_trace.rs` (`DebugTrace`, `Camera`, `debug_stage`, `shade`), `sv-rt/shaders/rt/rt_debug_rays.comp`, `arena-host/src/rt/startup_rt_debug_view.rs` |
| Shader build step | built, see E-5 | `tools/shaders/rt_shaders.py`, `sv-rt/shaders/rt/manifest.tsv`, `sv-rt/build.rs` |
| b3 `Dep::RtScene` | not done | see 11.4 |

Verified: `cargo check -p skylinevice-arena-host --tests` and `cargo build -p skylinevice-arena-host`
succeed; `rt_debug_rays.spv` compiles with glslangValidator and passes `spirv-val` (Vulkan SDK
1.4.363.1, target `vulkan1.2`); `tools/shaders/rt_shaders.py --check` reports 5 pinned shaders and
no problem; the build script was seen to warn on an edited source. Not run: any test, GPU
fixture or title boot (worker rule). **Nothing of slice (a) or (b) has executed on a GPU.** The
machine has an RTX 5080; the first run belongs to the integrator (11.5).

### 11.2 What the debug view shows

`SKYLINEVICE_RT_DEBUG_TRACE=1` (with `SKYLINEVICE_NATIVE_JOBS=1`). Once every 120 scene frames, at
most 8 times per session, the RT stage of job 37 / 78 records after the TLAS build:

1. `rt_debug_rays.comp` (8x8x1): one primary ray per pixel of a 480x272 grid into the 48-byte `Ray`
   layout;
2. the `bvh8::Pipeline` kernel (8x8x1, closest surface, both faces, candidates confirmed, mask
   `0xFF`) against the frame's TLAS, bound per dispatch through `startup_rt_bind`;
3. a barrier that hands the hit buffer to the host.

When the frame owner reports that recording as executed, the hit records are read on the CPU and
written as `rt-debug-<scene frame>.png` to `SKYLINEVICE_RT_DEBUG_TRACE_DIR` (absolute directory;
default `<temp>/skylinevice-rt-debug`): one colour per `InstanceCustomIndex`, darker with distance
and on back faces, a small step per triangle, dark background for a miss, magenta for an invalid
slot. One log line per picture gives rays, hits, pixels per instance, misses and the `t` range.

Disabled (default), or with ray tracing refused, none of it exists: no pipeline, buffer, descriptor
pool, instance or file. The only code that runs without the switch is the published-view
bookkeeping of b1, which records no command.

### 11.3 Deviations

| ID | Design | Built | Why |
|---|---|---|---|
| E-1 | Section 5: rays from the title's main camera | A debug stage: with no engine instances in the TLAS, one synthetic instance per producer geometry (unit box, unit quad, BB32 shell), each scaled to unit size on a row, seen by the debug view's own camera. With engine instances the stage is not added and no picture is taken (logged once) | The TLAS of slice (a) has no instances (B1), so a main-camera trace could only miss. The triangles traced are the producers'; the placement is not the engine's and the log says so. The main-camera path belongs with a7 |
| E-2 | Section 5: a second compute stage writes a colour image | The hit buffer is host-visible and the colouring is CPU code (`shade`) | The picture leaves through a file, so a GPU image would only add an image, a view and a copy |
| E-3 | Section 5: output through the existing title PNG capture | Own PNG files | The title capture reads the presented primary. Showing the debug picture there needs a composite step in the frame owner's present path, which is not touched without being able to run it. The debug view is therefore a file, not an on-screen overlay |
| E-4 | 4.4: per-frame descriptor pool reset on the frame's timeline value | `TraceSets`: one pool, reset by its user when the recording that used it is resolved by the frame owner's receipt (`Completion::External`, as D-1) | One capture is in flight at a time. A capture whose recording was discarded is not reused for a full interval (120 scene frames) |
| E-5 | Section 6: `build.rs` compiles with glslangValidator when present and compares | `tools/shaders/rt_shaders.py` compiles and writes `manifest.tsv` (source hash, SPIR-V hash, target env per shader); `build.rs` only checks the hashes and warns | The four existing binaries were built with two targets (`vulkan1.2` for `bvh8_rayquery`, `vulkan1.3` for the three SR shaders). Recompiled with the installed glslangValidator, the three SR binaries reproduce byte-for-byte and `bvh8_rayquery.spv` does not (6404 bytes against the committed 5404, so it was built or post-processed differently); a compile-and-compare step would warn about it on every build. The hash pin detects a stale binary without a compiler |
| E-6 | b1: view cleared "on abandon and teardown" | Cleared at the next visit of the RT stage (recorded frame resolved, stage gated off, stage failed, no recording) and at retire | The owner learns about an abandoned recording at its next visit (D-1). If job 37 / 78 stops being enqueued, the last view stays published; no installed consumer reads it outside that job |
| E-7 | none | `SKYLINEVICE_RT_DEBUG_TRACE=1` also runs the RT stage for any scene record (as `SKYLINEVICE_RT_STAGE=force`) | The debug view needs a recorded scene; one switch enables it |

With the debug view armed, the published `RtSceneView` contains the synthetic instances. No engine
consumer is installed (`attach_ps5_rt_trace.py` is not referenced by the arena installer), so
`skylinevice_rt_trace_admit` has no caller today.

### 11.4 Not done

- b3 (`Dep::RtScene` to `sv-quality`): admitting the RT knobs lets the overlay turn the engine RT
  gates on, and no native engine consumer exists yet. It should land with the first consumer.
- On-screen presentation of the debug picture (E-3) and the main-camera path (E-1).
- Fixture for `DebugTrace` on a GPU (design b2 check "known camera and one box gives the expected
  hit mask"): the CPU parts have unit tests; the GPU path has none.

### 11.5 Spec checks and how to exercise

Checked against the Vulkan SDK 1.4.363.1 registry (`validusage.json`):
VUID-VkWriteDescriptorSet-descriptorType-02382 (the acceleration-structure write carries
`VkWriteDescriptorSetAccelerationStructureKHR` with a matching count),
VUID-VkWriteDescriptorSetAccelerationStructureKHR-pAccelerationStructures-03579 / 03580 (top-level
only; no null handle without `nullDescriptor`), VUID-vkResetDescriptorPool-descriptorPool-00313
(pool reset only after all uses completed), VUID-VkDescriptorPoolSize-descriptorCount-00302,
VUID-VkMemoryBarrier2-dstAccessMask-03916 (`HOST_READ` needs the `HOST` stage).

| What | Command |
|---|---|
| Descriptor helpers, debug stage, camera block, colouring, published view (no GPU) | `cargo test -p sv-rt --lib startup_rt_bind`, `cargo test -p sv-rt --lib startup_rt_debug_trace`, `cargo test -p sv-rt --lib startup_rt_scene_publish` |
| Shader pins | `python tools/shaders/rt_shaders.py --check` |
| Debug view on the title | boot with `SKYLINEVICE_NATIVE_JOBS=1 SKYLINEVICE_RT_DEBUG_TRACE=1 SKYLINEVICE_RT_LOG=1 SKYLINEVICE_RT_DEBUG_TRACE_DIR=<abs dir>` and validation on (`SKYLINEVICE_VK_VALIDATION=1`, `VK_ADD_LAYER_PATH=D:/VulkanSDK/1.4.363.1/Bin`). Expect "RT debug trace: armed", "debug stage adds 3 synthetic instance(s)", then "RT debug trace: scene frame N, ... hit H ... wrote ...png" with H > 0 and three instance ids, and a picture with three coloured shapes (box, quad, shell) on a dark background; zero validation messages |
| Disabled | same boot without `SKYLINEVICE_RT_DEBUG_TRACE`: no "RT debug trace" line, no file; with `SKYLINEVICE_RT=0` in addition: "ray tracing: refused" and no owner |

Open for that first run: whether job 37 / 78 is enqueued at all (O10; without it nothing of the RT
stage runs), and whether the three producer geometries have been captured by the time the stage
runs (fewer instances are then shown until they are).
