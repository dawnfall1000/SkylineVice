# Vulkan ray tracing

## Live MainView integration

[Job 78 geometry capture](../boundary-coverage/world62.md#world72zl-rt-raster-inputs)
feeds [ordered model builds](../boundary-coverage/world62.md#world72zs-to-world72zw-vulkan-model-builds)
on the active MV-07 command buffer. The frame retains BLAS resources
through completion or discard. Visibility, layer admission and unresolved
geometry still prevent a traceable TLAS and world submission.

**Earlier coherent runtime handoff:** [coherent-uplift.md](coherent-uplift.md),
with [coherent-verification.json](coherent-verification.json).
Selective RT uplift and checked conversion compile on the no-mirror runtime;
no title hooks or old RT update globals are installed by this task.

---

## Historical branch snapshot — not current integration evidence

The remainder describes its explicitly pinned older branch. Its env switches,
job installation and historical GPU results do not describe the coherent uplift.

# Vulkan ray tracing: use, limits and follow-up work

For the later **context-independent BVH4 reference conversion / explicit geometry
reconstruction extension**, see [baked-scene-conversion.md](baked-scene-conversion.md).
Its implementation is compile-checked, with CPU/GPU fixtures authored for downstream QA;
this is not a claim that the live job below now contains scene geometry or a decoded BVH8.

State 2026-12-10, branch `wt/t_5e158745` (on `wt/t_3731e523` `adb5f5a9`, base `integ/r267` `b8e25a5d`).

- [design.md](design.md): the design (sections 1-9) and what slices (a) and (b) built (sections 10, 11).
- [validation.md](validation.md): what was run on 2026-12-10, the results and the defects found.
- [vulkan-backend-audit.md](vulkan-backend-audit.md): the backend before the slices.
- Producer side: `docs/engine/vulkan-rt-producers-audit.md`.

## What exists

The renderer device negotiates acceleration structures and ray query. A native owner
(`RtSceneResources`) builds bottom-level structures from the geometry the engine's producers
supply and a top-level structure every frame, inside the native body of render job 37 / 78. The
frame's top-level structure is published to trace consumers. An opt-in debug trace (`RT-DBG`)
shoots one ray per pixel at it and writes PNG pictures.

What it does not do yet: no engine ray-tracing effect uses it. The top-level structure contains
no engine instances (prerequisite B1), and only three producer geometries are built: the unit
box, the unit quad and the BB32 billboard shell (scene geometry needs prerequisite B2).

**Nothing of this has run inside the title.** The registry, the descriptor path, the trace
kernel and the debug trace ran on the RTX 5080 in GPU fixtures with the validation layer
(validation.md). The device-init path, the job body and the owner's receipts have only been
compiled and unit-tested.

## How to enable and use it

Ray tracing needs no switch: the device enables it when the driver offers
`VK_KHR_acceleration_structure`, `VK_KHR_deferred_host_operations`, `VK_KHR_ray_query`,
`bufferDeviceAddress`, and `R32G32B32_SFLOAT` as a build-input vertex format. The RT stage itself
runs only inside the native render-job dispatcher (`SKYLINEVICE_NATIVE_JOBS=1`, which
`tools/boot/boot-only.sh` sets).

| Variable | Effect |
|---|---|
| `SKYLINEVICE_RT=0` | Refuse ray tracing at device init. No extension is enabled, no owner, registry or memory exists. This is the unsupported path on RT hardware |
| `SKYLINEVICE_RT_STAGE=force` | Run the RT stage for any scene record, ignoring the engine RT knob and the queue test. Needed today, because the knob is off in normal play |
| `SKYLINEVICE_RT_LOG=1` | One line per recorded frame: geometries built / refit / compacted / reused / deferred, instances, TLAS bytes, lanes, registered BLAS, evictions, frames in flight |
| `SKYLINEVICE_RT_DEBUG_TRACE=1` | Arm the debug trace. Also forces the RT stage |
| `SKYLINEVICE_RT_DEBUG_TRACE_DIR=<absolute dir>` | Where the pictures go. Default `<temp>/skylinevice-rt-debug` |
| `SKYLINEVICE_RT_JOB=0` | Leave job 37 / 78 unowned (the dispatcher skips its body, as before the slices). Use it if a boot stops in the new begin / end of the type-37 render phase |

Log lines to expect (stderr of the title):

| Situation | Lines |
|---|---|
| Supported | `SkylineVice Vulkan ray tracing: enabled (accelerationStructure + rayQuery; maxInstanceCount ...)`, then at the first RT stage `SkylineVice RT scene: native owner created (BLAS budget 14/frame, ...)` and `first RT scene recorded in range 41: ...` |
| Refused | `SkylineVice Vulkan ray tracing: refused (<reason>); no acceleration structures are built ...` and `SkylineVice RT scene: no native owner (<reason>); the RT stage of render job 37/78 is skipped` |
| Stage gated off | `RT stage skipped: <reason> (population .., knob .., build enable ..; logged once per reason)` |
| Debug trace | `RT debug trace: armed ...`, `debug stage adds 3 synthetic instance(s) ...`, then per picture `RT debug trace: scene frame N, TLAS instances 3, rays 130560, hit H (pixels per instance custom index 0:.. 1:.. 2:..), ... wrote ...\rt-debug-NNNNNN.png` |

The debug picture is 480x272: one colour per instance, darker with distance and on back faces,
dark background where a ray misses, magenta for an invalid slot. One picture every 120 recorded
frames, at most 8 per session. The three shapes are the producers' real triangles; their
placement and the camera are the debug view's own, because the engine instances are not decoded.

### First title run (not done yet)

**Do not run this experimental job on the 1.002 dump as-is.** It reads the phase singleton
using a 1.0 address before checking RT capability or stage gates. `SKYLINEVICE_RT=0` disables
Vulkan RT negotiation but does not bypass that address read; `SKYLINEVICE_RT_JOB=0` leaves the
job unowned. Resolve and verify the job's runtime symbols on the selected dump before testing.
Boots are the orchestrator's (`AGENTS.md`); run `tools/census/boundary_coverage.py` on the exact
staged build and close uncovered milestone-path edges before booting. The commands below apply
only after those prerequisites.

```
# V3 + V4: supported path with the debug picture, validation layer on
export VK_ADD_LAYER_PATH='D:\VulkanSDK\1.4.363.1\Bin' VK_INSTANCE_LAYERS=VK_LAYER_KHRONOS_validation
export VK_KHRONOS_VALIDATION_DEBUG_ACTION=VK_DBG_LAYER_ACTION_LOG_MSG
export VK_KHRONOS_VALIDATION_LOG_FILENAME='D:\SkylineVice\target\<prefix>-vklayer.txt'
SKYLINEVICE_RT_LOG=1 SKYLINEVICE_RT_DEBUG_TRACE=1 \
SKYLINEVICE_RT_DEBUG_TRACE_DIR=D:/SkylineVice/target/rt-debug \
bash tools/boot/boot-only.sh <prefix> <plan>

# V1: unsupported path
SKYLINEVICE_RT=0 bash tools/boot/boot-only.sh <prefix> <plan>
```

Read first: does an `RT stage` or `first RT scene recorded` line appear at all? If neither does,
job 37 / 78 is not enqueued in that game state (open question O10) and nothing below it ran.

The layer variables above are the loader's own and reach every Vulkan instance of the process,
the executing base's included, so the layer log is not only ours. The renderer's own switch
(`SKYLINEVICE_VK_VALIDATION=1`, `docs/howto/vulkan-validation.md`) is on branch `wt/t_13332477`
and not on this one; use it once that branch is merged. An empty layer log file means the layer
ran and reported nothing; a missing file means it did not load.

### Without the title

```
export VK_ADD_LAYER_PATH='D:\VulkanSDK\1.4.363.1\Bin'
# registry lifecycle + descriptors + kernel + debug trace, synchronization validation on
SKYLINEVICE_RT_FIXTURE_VALIDATION=sync \
  cargo test -p sv-rt --lib rtx_lifecycle -- --include-ignored --nocapture
# negative control: proves the layer is live and that the frame lease is what keeps objects alive
SKYLINEVICE_RT_FIXTURE_NEGATIVE=1 SKYLINEVICE_RT_FIXTURE_VALIDATION=1 \
  cargo test -p sv-rt --lib rtx_lifecycle -- --include-ignored --nocapture
```

Use a private `CARGO_TARGET_DIR` for these: the shared worker cache is rebuilt by other
worktrees and returned stale crates during this validation. The other commands are in
validation.md section 2.

## Known limitations

Engine content

1. No engine instances in the TLAS (B1) and no scene geometry (B2). An engine effect cannot be
   served yet.
2. Deformed (skinned) geometry and baked-only `PSR_BVHL` geometry are skipped and counted. The
   baked packs are authoritative by project rule, so this is a gap, not a decision.
3. No engine consumer is installed. `skylinevice_rt_trace_admit` has no caller; the SR kernels in
   `startup_rt_trace` are not wired.
4. The RT quality knobs are not admitted (`Dep::RtScene` not published, step b3). The engine RT
   gates stay off.
5. Scene record, phase object and gate bytes are read at six retail 1.0 addresses that have no
   rows in `retail-1.0-symbols.tsv`. They are wrong on any other eboot (the boot target is the
   1.002 dump).
6. The non-RT parts of `RunRetailRendererFrameWithRtUpdate` 032325E0 and
   `BindRenderPhaseDefaultState` are not reproduced.

Renderer

7. Geometry is staged from CPU copies (`f32x3` positions, `u32` indices). Traced meshes exist
   twice. `RtSceneResources::sources` and the collector's generation table are never pruned:
   harmless with three producers, a leak once scene geometry arrives.
8. One BLAS build per command and at most 14 BLAS operations per frame (the upload ring takes 32
   copies per batch). More is deferred to later frames; a geometry without a BLAS is absent
   from the TLAS until then.
9. The TLAS is rebuilt every frame, never refitted. Deformed BLAS are refitted and rebuilt in
   full every 32 refits; the interval is fixed, not measured.
10. Compaction: static BLAS of at least 64 KiB whose compacted size saves at least one eighth.
    The thresholds are estimates.
11. Geometry not referenced for 600 recorded frames is evicted. The engine's release site is not
    wired (O3), and the scene teardown sites 063F0C80 / 064DAA70 are not cut: teardown happens
    only at device retirement.
12. While the RT stage is gated off, the owner does not look at the frame owner's receipts. The
    last recorded frame and up to three leases stay allocated until the stage runs again or the
    device retires.
13. A geometry whose rebuild is deferred traces its previous BLAS for that frame, but its row in
    the geometry attribute table already carries the new triangle and vertex counts.
14. A recording whose status query fails is treated as discarded (`native_rtupdate/job.rs`,
    `receipt`). Every failure cause known today means the recording did not run or finished long
    ago. A cause that leaves a submission pending would destroy objects under it.
15. The debug picture is a file, not on screen; it has no main-camera path, so it takes no
    picture once engine instances exist.
16. `sr_trace_rayquery.spv` needs the `maintenance4` feature, which the renderer device does not
    enable. `bvh8_rayquery.spv` does not rebuild byte-for-byte with the installed compiler.

## Follow-up work, by priority

P0: before anything is called integrated

| # | Work | Why |
|---|---|---|
| 1 | Title boots V1-V5 of design section 9, validation layer on, judged from the picture and the log | Nothing has run in the title. Answers O10 (is job 37 / 78 enqueued) and whether the new begin / end of the type-37 phase holds |
| 2 | Symbol rows for the six hardcoded addresses (`RetailRtSceneRecordStorage` 0BDB4720, count 0BDB4714, `RenderPhaseType37Instance` 0BEFFFE0, gate bytes 0BE77800 / 0C167119 / 0BDB7AE3), resolved through `sv-elfmap` | Limitation 5; wrong reads on the 1.002 eboot |
| 3 | Static decode B1: per queue item in 063F6350, the transform, id, mask, flags, LOD and geometry source. Then step a7 (instances) | Without instances the TLAS is empty for every engine consumer |
| 4 | Static decode B2: the 064060F0 build-row inputs and vertex formats. Then step a6 (scene geometry) | Same |

P1: first engine effect

| # | Work | Why |
|---|---|---|
| 5 | First engine consumer on the published scene (the laser pair of design section 5), with per-pass tmin, masks, alpha and hit packing (O7); publish `Dep::RtScene` with it (b3) | Material and hit handling live in the consumer programs: the engine has no hit shaders, so "hit-shader integration" here means these compute passes plus the instance / geometry attribute tables |
| 6 | Debug trace from the main-view camera, composited on screen | Lets a boot be judged against the raster frame (V4) |
| 7 | Deformed geometry from the shared native skinning output (O8) | Peds and vehicles are absent otherwise. The refit path itself is validated |
| 8 | Baked `PSR_BVHL` converter (O5), base `bvh4` and Pro `bvh8` packs | Project rule; also the Pro tier |
| 9 | Engine release site (O3) and scene teardown hooks; prune `sources` and generations | Limitations 7 and 11 |
| 10 | Enable `maintenance4` on the renderer device (or rebuild the SR kernel without `LocalSizeId`), then wire `startup_rt_trace` | Limitation 16; found by the validation layer |

P2: cost and quality

| # | Work | Why |
|---|---|---|
| 11 | Build BLAS from vertex and index buffers already on the GPU (G4) | Removes the second copy and the upload-ring limit behind the 14-per-frame budget |
| 12 | Batch BLAS builds into one command with partitioned scratch; size the budget from measurements | Limitation 8 |
| 13 | Refit or rebuild by measurement: trace cost after N refits against rebuild cost; consider TLAS refit for frames with an unchanged instance set | Limitation 9 |
| 14 | Compaction thresholds from real scene sizes; compaction for rebuilt deformed BLAS is not planned | Limitation 10. The copy path is validated (1144064 B to 311040 B on a 18432-triangle sheet) |
| 15 | Profile on the integrated workload: build and TLAS time per frame, memory (`MemoryStats`), frame-time graph | No timing exists. Design V3 asks for a flat graph over 2000 frames |
| 16 | Resolve receipts while the stage is gated off; distinguish "unknown" from "discarded"; make the attribute row follow the traced BLAS | Limitations 12-14 |
| 17 | Parity: there is no second RT backend in this tree. The reference points are the stock console result (captures from stock Kyty where it reaches the effect) and `_ref/Darner` for geometry-descriptor handling | Each engine effect needs its own goldens |
| 18 | A fixture device opened through the renderer's own negotiation (`try_open_pool`) | Design step a2 asked for it; the fixtures open their own device, so device init is only covered by a boot |
| 19 | Reproducible `bvh8_rayquery.spv`; add the RT fixtures and the validation switch to `tools/boot/integrate-boot.sh` | Tooling |
