# Ray-tracing producers: audit for the Vulkan attachment

Audit date 2026-12-10, tree `main` at `461e7a9d`. Read-only: no engine or runtime code was changed.

Addresses are PS5 retail ELF virtual addresses (PE RVA = VA + 0x10000). Function names are the
labels in `_decomp-text/ps5-retail/names.tsv`; the eboot is stripped, so none is an original symbol.
Tags: **[V]** re-read for this audit (pseudo-C dump `target/pseudoc`, source files, installer
imports), **[P]** taken from an earlier static map and not re-derived here, **[I]** inference.

## 1. Answer in one page

The engine has no "producer" class or interface with virtual methods. Its ray-tracing producers are
plain functions that fill scene records and call into a console acceleration-structure library. They
fall into five groups:

| # | Producer group | Emits | Entry points |
|---|---|---|---|
| P1 | Scene records | Per-scene object with lanes, queues, settings | `AllocateRtSceneRecord` 03D318E0; creators 0642EF70, `CreateRetailMainRtScenes` 064583C0, 02F2DB00 |
| P2 | Per-frame scene population | Queue items `{object, sort key, key}`; lane storage | 06438B50, 01990E00, 0149AF40 -> 014A23E0, `ProvisionAccelerationBucketStorage` 014A2AA0 |
| P3 | Geometry | 0x30-byte triangle rows (vertex/index pointers, counts, stride, formats) | `WriteRetailTriangleGeometryBuildRow` 02C22A80, `RegisterRetailRtGeometrySet` 064060F0, 06411A80, 064126B0, BB32 read 06401496 |
| P4 | Instances and build decisions | Instance/LOD selection, transforms, deformation rows, build/refit/compact queues | `UpdateRetailRtSceneInstances` 063F6350, `BuildRetailBlasConfigurationAndCompaction` 01366FC0 |
| P5 | Build recording and publication | Build, finalize, compact commands; scene bound to consumer passes | `RecordRendererAccelerationStructureBuilds` 063F4480; `BindRetailRtSceneResources` 06405850, `BindRetailRtScenePassInputs` 06414250 |

All five are driven per frame by `RunRetailRendererFrameWithRtUpdate` 032325E0.

The only backend that consumes them in the retail title is Sony's statically linked PSR library
(08F28AC0..08F638F0), which builds RDNA2 BVH4/BVH8 structures with 515 compute programs and is
reached through context vtable slots +0x2E8 / +0x2F0 / +0x2F8. There is no `sceRaytracing`-style
import. That backend is replaced, not ported (project rule: console BVH builders get native owners).

The Vulkan side already exists as `crates/sv-rt` (BLAS/TLAS registry, ray-query kernels) and is
**not wired**: no crate depends on `sv-rt` [V], and its installers emit no detours. What is missing
is the adapter layer between the engine records of P2-P5 and `sv_rt::startup_rt_scene::Registry`.
Section 6 lists the exact sites.

The DXR reference is the Scarlett (Xbox Series) build of the same engine, section 5.

## 2. Producers in detail

### P1. Scene records

- `AllocateRtSceneRecord(a1..a4, cap, lanes, per_lane_caps)` 03D318E0 takes the next record from the
  static array `g_rtSceneList` 0BDB4710 (stride 0x460, object = record + 0x10, count
  `dword_BDB4714`). Per-lane capacity defaults to 0x8000 when the caller passes none. [V]
- Three cells hold records of this class [P]:
  - `0BE779F8`: created by 0642EF70 from settings-apply 041BC090. 1 lane, or 33 when the RT knob is
    on (`lanes = 32 * byte_C167119 + 1`); per-lane capacity 3072 or 8000.
  - `0BED1BF8` (`g_laserLightManager_candidate`): created by `CreateRetailMainRtScenes` with
    `AllocateRtSceneRecord(8193, 8193, 8200, 8196, 0, 4, 0)`, 4 lanes, lanes 2 and 3 capped at 256
    and 64. [V]
  - `0BE7EEE0`: created by `BuildCascadeShadowTargetsAndGeometry` 02F2DB00 at 02F2F2F7.
- Record layout (full table: `target/wk-audit-rtmap/owner_fields.tsv`) [P]: per-lane vectors at
  +0x00 (aux cell pointers), +0x10 (lane records, 0x68 each; +0x18 backing, +0x28 console AS owner),
  +0x60 / +0x70 (shells), +0x80 (capacity); three 24-byte-item queues at +0x98 / +0xA8 / +0xB8
  (`{cap, count, ptr}`); +0xD8 linked record; +0x10C lane count; +0x114 flagged-item counter;
  settings blocks at +0x140 and +0x2B0.
- Settings that gate everything [P]: `byte_BE77800` = app settings +0x54D (scene population on);
  RT knob = app settings dword +0x548, mirrored into `C167119`, `C16711A`, `BE7780C`;
  `g_rendererAccelerationBuildEnabled` 0BDB7AE3; capability byte 0E7C2180 (BVH8 / Trinity effect
  variants); SR master enable `byte_B3F3DD4`.
- Lifetime: records are never freed. `ReleaseRetailRtSceneBackingBanks` 063F0C80 resets the count and
  `ShutdownRetailCRenderer` 064DAA70 clears the cells. [P]

### P2. Per-frame scene population

- `sub_628CB10` 0628CB10 is a scheduler callback (data ref 042F607A in registration function
  042CE490). It sets bit 0x10 in the TLS word at `[fs:0]-0xF0`, calls 06438B50 only when
  `byte_BE77800 == 1`, then clears the bit. [V]
- `sub_627B520` 0627B520 (data ref 042E950B) does the same around 0149AF40. [V]
- 06438B50, 01990E00 (caller 06258AD0) and 0149AF40 reset the record counters, call
  `ProvisionAccelerationBucketStorage` 014A2AA0, then enqueue visible objects through 014A23E0.
  Objects come from the visibility lists `xmmword_BE77080` / `BE770A0`; each has the drawable/model
  at +0x28 and a type at +0x30. [P]
- `ProvisionAccelerationBucketStorage` per lane: shell A (88 B + n x 96 B view records), shell B
  (64 B + n x format-57 elements), a storage size from `GetRetailAccelerationBucketStorageSizes`
  01375AE0 (flags: n = low 26 bits, mode = bits 26-27), an allocation through 02C22B80, a
  pointer-slot aux record (0148C4D0) and the lane record. [P]

### P3. Geometry

- Triangle row, 0x30 bytes, as written by `WriteRetailTriangleGeometryBuildRow` 02C22A80 [V]:

  | Offset | Size | Field | Value in the unit-geometry case |
  |---|---|---|---|
  | +0x00 | u64 | leading word | 1 |
  | +0x08 | ptr | vertex data | `[vertex wrapper + 0x18]` |
  | +0x10 | ptr | index data | `[index wrapper + 0x18]` |
  | +0x18 | u8 | vertex format | 6 (three f32) |
  | +0x19 | u8 | index format | 57 (u16) when wrapper stride field is 2, else 42 (u32) |
  | +0x1A | u16 | vertex stride | `[vertex wrapper + 0xC] & 0xFFF`, raised to 12 when below 13 |
  | +0x1C | u32 | vertex count | `[vertex wrapper + 8]` |
  | +0x20 | u32 | index count | `[index wrapper + 8]` |
  | +0x24 | u32 | zero | |
  | +0x28 | u64 | zero | no transform, no vertex offset in this case [I from Scarlett] |

  The row goes to `CreateRetailTriangleAccelerationStructureOwner` 01364A80 with flags `0x24000001`;
  the returned owner is stored at `[owner + 0x28]` and its size word feeds the 256-aligned backing
  allocation. Unit box (8 vertices, 36 indices) is 02C22960, unit quad (4, 6) is 063EF440.
- Scene geometry: `RegisterRetailRtGeometrySet` 064060F0 consumes 0x30-byte rows and produces
  0x28-byte PSR-prepared subrecords. It also admits baked blobs: magic `PSR_BVHL`, header decoded by
  `DecodePsrBvhHeader` 0148DDF0 (flag 0x10 nested, 0x40 size ready, 0x40000 Trinity). Callers:
  032335F2, four LOD sites in 063F6350, 06411A80 (`...WithViews`), 064126B0 (`...BatchItem`). [P]
- Helpers that still see engine records: `PrepareRetailRtGeometrySourceRecords` 063F5E90,
  `PrepareRetailRtGeometryBackingReferences` 063F60E0, `WriteRetailRtSceneGeometryStreamReferences`
  06411ED0, `SelectRetailRtGeometryViewOrDefault` 064120C0 (0x80-byte view entries, white/black
  defaults). [P]
- Billboard shell (BB32): 06401496 reads the shell's vertex record `[shell+8]` and index record
  `[shell+0x10]`. Layout is documented in
  `crates/skylinevice-arena-host/src/sched/startup_row180_billboard_blas.rs`. [V]
- Baked packs (`*_bvh4`, `*_bvh8` RPF9 families) are streamed and admitted by
  `ResolveRetailEntityStreamingRequirementsAndBvhObject` 00351970. Offline converter:
  `crates/skylinevice-bvh-convert`.

### P4. Instances and build decisions

- `UpdateRetailRtSceneInstances` 063F6350 (567 KB of pseudo-C) walks the record queues, resolves each
  object to geometry sources and LOD variants, prepares instance state and budgets. It calls
  01366FC0 seven times, 01364A80 once (06404711) and 064060F0 four times. [P]
- `BuildRetailBlasConfigurationAndCompaction` 01366FC0 decides fresh build, reuse of an existing
  blob, copy or compaction, and fills the pending build and compaction queues. 13 call sites; the
  list is `Entry::Configure` in `crates/sv-rt/src/startup_rt_scene_hooks.rs`. [V list, P semantics]
- Deformed geometry: `RetailRtInstanceDeformationRows` 0BDB7A98 (16-byte rows, count 0BDB7A94) feed
  the `bvh_skinning` / `bvh_skinning_smh` / `instance_rotation_fixup` compute effects. [V in 063F4480]
- Instance ring: `g_rtInstanceRecordBlock0/1` 0E384120 / 0E384128, ready byte 0E384140, index
  0E384144. [P]
- **Not decoded:** the PS5 instance row layout (transform, id, mask, flags). Section 7, Q1.

### P5. Build recording and publication

- `RecordRendererAccelerationStructureBuilds` 063F4480 drains the prepared work in this order:
  deformation dispatch (vslot +0x168), build (+0x2E8, 063F5873), finalize (+0x2F8, 063F5894), second
  build (+0x2E8, 063F58CC), compaction (+0x2F0). It reads 16 geometry rows of 0x70 bytes per 0x710
  block; row +0 flags and +0x40 status steer the arrays. Called twice per frame, from 03235DA5 and
  0323677C. [V vtable offsets 744/752/760 and call sites; P ordering]
- Publication: `PublishRetailRtSceneForSelectedCamera` 064056A0 -> `BindRetailRtSceneResources`
  06405850 (three calls from 032325E0); pass side `PrepareRetailRtSceneResourceAccess` 064137D0,
  `RecordRetailRtSceneComputePrep` 06413A30, `RecordRetailRtSceneAuxiliaryCompute` 06413F30,
  `BindRetailRtScenePassInputs` 06414250, `BindRetailRtAuxiliaryPassViews` 064136C0. [P]

## 3. Data flow

```
settings 041BC090 ──> 0642EF70 / 064583C0 / 02F2DB00 ──> scene records (P1)
                                                              │
scheduler callbacks 0628CB10, 0627B520, 06258AD0              │   game-side, once per frame
   └─> 06438B50 / 0149AF40 / 01990E00                         │
         ├─> 014A2AA0  lane storage                           │
         └─> 014A23E0  enqueue visible objects ───────────────┤
                                                              ▼
render job type 37 / 78: RunRetailFrameRendererJob 011E6B30, command range 41
   └─> RunRetailRendererFrameWithRtUpdate 032325E0
         ├─ 063F6350  instances, LODs      ──> 064060F0 geometry rows ──> 01366FC0 build decisions
         ├─ lane loop 03232D54..03232E25   ──> 01364A80 per lane, result at [lane + 0x28]
         ├─ 063F4480  record skinning, build, finalize, compact   ──> PSR library ──> AGC commands
         └─ 064056A0 / 06405850  publish scene for the selected camera
                                                              ▼
consumer passes (compute, one console BVH node step per `MIMG 0xE5` instruction)
   shadowmask_bvh8, deferred_tiled laser shadows, indirect_light_probes_bvh8,
   indirect_diffuse_lighting_bvh8, sr_tracing_bvh8, GpuParticleCollision_bvh8
```

Lifecycle and threading:

- Population (P2) runs in scheduler callbacks on the game side; the build path (P3-P5) runs inside
  render-phase job type 37 (78 when its argument is nonzero) on the render-job worker
  (`FrameMarkerWorkerThreadEntry` 08BD10E0), in legacy command range 41. [V job body; I thread
  identity, from registration and spec S5, not from a live trace]
- The hand-off between the two is the scene record queues. No lock on them was identified [I]; the
  frame ordering (callbacks before render jobs) is what separates writer and reader.
- Build results are consumed in the same frame by passes in command ranges 63 and 69-75
  (`docs/engine/native-renderer-spec/S6b/spec.md`, group G11 and tier T3).
- "Dirty" signals are not a separate channel. They are the row flags and status words that 01366FC0
  and 063F4480 test (build, refit, compact, status bit 0x4000), plus the per-frame counter resets in
  P2.

Consumers that only gate on the scene record (`owner != 0 && [[owner+8]] != 0 && queue counts`):
0091B310, 02E39BA0, 0298FF80, `MainViewRenderPhase_ExecuteJob` 0369E590 (036A564F), 064389C0. Only
`sub_C90510` (00C91465) dereferences the aux cell, and it treats `[aux + 0x18]` as a console
descriptor-heap slot. [P]

## 4. State in this tree

Active (installed by `tools/title-startup/installers/abi/attach_ps5_arena.py`) [V]:

| File | What it owns |
|---|---|
| `crates/skylinevice-arena-host/src/prim/startup_accel_pointer_slot.rs`, `installers/prim/attach_ps5_accel_pointer_slot.py` | Native cell for the aux-record pool pop at 0148C511 |
| `installers/abi/attach_ps5_regular_pixel_arm.py` (symbol `AllocRetailAccelerationBucketStorageCall`, 014A2C83) | Size 0 gives a null lane backing instead of the allocator assert. Storage size is 0 because `PsrProgramsReady` 0E7C217D is never set on PC |
| `crates/skylinevice-arena-host/src/sched/startup_row180_billboard_blas.rs`, `installers/sched/attach_ps5_row180_billboard_readers.py` | BB32 geometry decoded into positions and triangles, then a named refusal |
| `crates/skylinevice-arena-host/src/sched/startup_row180_ph_g2.rs` | Unit box/quad: callers 02C22A52 and 063EF5BA are cut, so the row writer does not run |
| `sched/startup_row180_bvh_callbacks.rs`, `startup_row180_bvh_markers.rs`, `startup_bvh_skinning.rs`, `installers/rt/attach_ps5_row180_bvh.py` | Effect declarations and completion labels only, no dispatch |
| `post/startup_deferred_tiled_laser_fallback.rs` | The stock non-RT laser path (`CS_LaserLightShadowRaytracingFallback`) |
| `installers/rt/attach_ps5_scene_retire.py` | Scene-target retirement, unrelated to AS |

Present but unwired [V]:

- `crates/sv-rt` (no dependents): `startup_rt_scene.rs` (`Registry`, `Geometry`, `SceneInstance`,
  `SceneKey`, `Frame`, `TraceScene`), `startup_rt_build_seam.rs` (`Row`, `Raster`, `Input`,
  `BakedDecoder`, `SizeAnswer`, `join_batch`), `startup_rt_bvh8.rs` (`Pipeline`, `Ray`, `Hit`,
  `Policy`), `startup_rt_trace.rs` (`RtScene` trait, `RtSceneView`, `set_scene`, `SrKernels`,
  `skylinevice_rt_trace_admit`), `startup_rt_trace_srt.rs`, `startup_rt_sr_lower/`,
  `startup_bvh_stream.rs`, `startup_rt_scene_hooks.rs` (observation only).
- `installers/rt/attach_ps5_rt_scene.py`, `attach_ps5_rt_scene_hooks.py`,
  `attach_ps5_rt_build_seam.py`, `attach_ps5_rt_trace.py`, `attach_ps5_bvh_stream.py`,
  `attach_ps5_sr_enable.py`: byte checks or observation; none is imported by `attach_ps5_arena.py`.

Nothing builds a Vulkan acceleration structure from title data today.

## 5. Reference backends

- **PSR (PS5 retail, the only live consumer).** `docs/engine/renderer-decomp/chunk31.md`,
  `Renderer-Engine-Knowledge-PS5-Retail.md` section "Ray tracing, shadows, and indirect lighting".
  Useful for ordering and for what the engine hands over; its packets, scratch layout and node
  format are not inputs to the native path.
- **DXR (Scarlett build, offline reference only).** `Renderer-Engine-Knowledge-Series-1.0.2.1.md`
  section "Ray-tracing scene and geometry". Same engine structure with D3D12-shaped data: 48-byte
  geometry rows (same size as the PS5 row), BLAS owner pointer kept at owner +0x28 (same offset as
  PS5), 96-byte scene rows turned into 64-byte instance descriptors, flag mode 0x20 = refit, unit
  box/quad built at renderer start. Scarlett addresses do not carry over; identities must be
  re-proved on PS5.
- **Darner (`_ref/Darner`, read-only).** `crates/darner-gpu/src/dxr.rs`, `hwrt.rs`,
  `crates/darner-hle/src/modules/xboxbvh.rs`: builds host BLAS from builder-call geometry
  descriptors and never parses packed nodes.

## 6. Extension points for the Vulkan backend

What the Vulkan side consumes is fixed by `sv-rt`:

```rust
Registry::record(key: SceneKey, command, upload, geometries: &[Geometry], instances: &[SceneInstance],
                 trace_stages) -> Result<Frame>      // builds/refits BLAS, builds TLAS
Registry::commit(frame, last_use)                     // after successful submission only
Frame::trace() -> TraceScene { tlas, instances, geometries }
startup_rt_trace::set_scene(Arc<dyn RtScene>)         // what consumer passes read
```

The adapters that must be written, in dependency order:

| ID | Engine site | Engine data available there | Native side |
|---|---|---|---|
| E1 | Size query `014A2C7A` (call 01375AE0), and the alloc at 014A2C83 | lane capacity n and mode in `edi`, owner and lane on the stack frame | Answer from `vkGetAccelerationStructureBuildSizesKHR`; container `startup_rt_build_seam::SizeAnswer`. Today: null backing |
| E2 | Lane loop `03232D54..03232E25`, call 01364A80 at 03232DF8 | owner, lane, capacity, mode; result stored at `[lane + 0x28]` | Per-lane native owner object keyed `(owner, lane)`. Null result is handled by stock at 03232E00 [P] |
| E3 | Unit geometry: cuts at 02C22A52 / 063EF5BA | vertex and index wrappers (`a1[13]`, `a1[14]`), row layout of section 2 | `Geometry { positions, triangles }`, `Mutability::Static`, key = wrapper identity |
| E4 | Geometry registration 064060F0, 06411A80, 064126B0; BB32 at 06401496 | 0x30 rows, engine vertex/index records, baked `PSR_BVHL` blob when present | `build_seam::Row` / `Raster` -> `join_batch` -> `Geometry`; baked membership through a `BakedDecoder` (none implemented) |
| E5 | The 13 call sites of 01366FC0 and the instance walk in 063F6350 | object render record, LOD/view selection, transform, deformation rows | `SceneInstance { geometry, rows, id, mask, flags, material }`; `Mutability::Deformed` for skinned geometry |
| E6 | Calls to 063F4480 at 03235DA5 and 0323677C | scene record, camera/lane arrays, prepared work blocks | One `Registry::record` per scene per frame on the frame command buffer; the PSR library and vslots +0x2E8/+0x2F0/+0x2F8 never run |
| E7 | Publication 064056A0 / 06405850, pass inputs 06414250, aux cell read at 00C91465 | scene slot per camera | `set_scene` with the frame's `TraceScene`; native cell -> TLAS binding instead of a descriptor-heap index |
| E8 | Consumer passes (32 BVH8 compute programs, SR recorders in `startup_rt_trace::ENGINE_RECORDERS`) | pass-specific ray generation and hit use | `startup_rt_bvh8::Pipeline` per pass family; contract in `docs/engine/ps5-bvh8-rayquery.md` |

Rules that constrain where these go:

- Do not set `PsrProgramsReady`. It also opens gates at 01367500, 01367B16, 06401B02, 064081AA,
  06408820 and inside the PSR record bodies, which would run console builder code. [P]
- Do not cut at the vslots +0x2E8 / +0x2F0 / +0x2F8: their arguments are already console-shaped.
- Under `docs/design/renderer-context.md` the renderer is replaced at the game-core call boundary.
  032325E0 and everything below it is renderer code, so E2-E7 are implemented as the native body of
  job type 37 / 78, not as thirteen separate call-site thunks. The game-side producers of P1 and P2
  keep running stock and remain the input.
- Required device features: Vulkan 1.2, `VK_KHR_acceleration_structure`, `VK_KHR_ray_query`,
  `VK_KHR_deferred_host_operations`, `bufferDeviceAddress`. No RT pipeline or SBT is used.

## 7. Open questions

1. **Instance row layout on PS5.** Transform, id, mask and flag fields written by 063F6350 are not
   decoded. The Scarlett 96-byte row is the lead. This blocks E5.
2. **Record 0 identity.** 032325E0 uses `RetailRtSceneRecordStorage` 0BDB4720 (list record 0).
   Whether that is the 0BE779F8 scene is inferred from creation order only.
3. **Lane meaning.** "Lane = pool slot for dynamic-geometry BLAS storage of capacity n" is an
   inference; the 33-lane case (1 + 32) with the RT knob on is not decoded.
4. **Behaviour with `PsrProgramsReady == 0`.** The failure paths of 01364A80, the gates in 01366FC0
   and 06401B02, and what 063F4480 does with error returns were not decompiled. They decide what
   stock does today between E1 and E6.
5. **Which settings are on in normal play.** `byte_BE77800` was 1 and the RT knob 0 in the one
   recorded boot (r229a). Base versus Pro (Trinity, BVH8) selection per pass is static only.
6. **Baked BVH.** No verified decoder from a packed `PSR_BVHL` primitive reference to engine
   vertex/index data exists, so baked geometry cannot yet be joined (E4).
7. **Row field +0x00 and +0x28.** Value 1 and 0 in the unit case; meaning for scene geometry
   (geometry count, transform pointer, vertex offset) is unverified.
8. **Thread and locking.** Thread identities in section 3 come from registration sites, not from a
   live trace.
9. **Consumer ray policy.** Per-pass tmin, masks, alpha handling and hit packing are open for all six
   families (`docs/engine/ps5-bvh8-rayquery.md`).
10. **Evidence that is not in git.** The scene-record map this audit relies on lives in
    `target/wk-audit-rtmap/` (gitignored), built against an older patch set (r229a). The handoffs
    cited by source comments (`target/handoff-rcb.md`, `handoff-w2-rt.md`, `handoff-sr-enable.md`,
    `handoff-bvh-stream.md`) no longer exist on disk.

## 8. Sources

- Pseudo-C re-read for this audit: `target/pseudoc/02/02C22A80.c`, `06/064583C0.c`, `03/03D318E0.c`,
  `06/0628CB10.c`, `06/0627B520.c`, `01/011E6B30.c`, `06/063F4480.c` (call sites and globals only).
- Names and comments: `_decomp-text/ps5-retail/names.tsv`, `comments.tsv`.
- Earlier static map: `target/wk-audit-rtmap/report.md` and its TSVs.
- `docs/engine/ps5-bvh8-rayquery.md`, `docs/engine/renderer-decomp/chunk31.md`,
  `docs/engine/native-renderer-spec/S5/spec.md`, `S6b/spec.md`,
  `docs/engine/renderer-boundary/subsystems.tsv`.
- `Renderer-Engine-Knowledge-PS5-Retail.md`, `Renderer-Engine-Knowledge-Series-1.0.2.1.md`.
