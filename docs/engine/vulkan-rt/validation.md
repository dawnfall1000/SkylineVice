# Vulkan ray tracing: validation report

Run 2026-12-10 for kanban `t_5e158745`, on branch `wt/t_5e158745` = slice (b) `adb5f5a9`
(which contains slice (a) `c41e67b9`, base `integ/r267` `b8e25a5d`) plus the changes listed in
section 4. Machine: NVIDIA GeForce RTX 5080, driver 621.47, Vulkan SDK 1.4.363.1
(`VK_LAYER_KHRONOS_validation`), rustc 1.98.1.

## 1. Result

| Area | Result |
|---|---|
| Build | Debug test build and release build of `skylinevice-arena-host` succeed |
| Unit tests | `sv-vkcore` 26 / 26, `sv-rt` 37 / 37, arena host 742 of 743 that ran; the remaining one needs the title dump and was not run. No regression from the slices |
| Registry on the GPU, validation layer with synchronization validation | Pass, zero messages: static geometry, moving instance, producer added and removed at runtime, empty scene, released address reused, refit, compaction, discarded recordings, eviction with frames in flight |
| TLAS descriptor binding, ray-query kernel, debug trace on the GPU | Pass, zero messages; the hit records match the expected instance ids and distances in every traced frame |
| Capability gating | Negotiation against the real driver enables; `SKYLINEVICE_RT=0` and a missing `VK_KHR_ray_query` refuse (unit tests and one check against the RTX 5080's own answers) |
| In the title | **Not run.** Device init, the job 37 / 78 body, the owner's receipts and the PNG from a boot are unverified |
| Defects | Two validation errors in the older SR kernel fixture (not part of the slices), fixed. Four review findings filed, none fixed (section 5) |

The acceptance check "zero validation errors with ray tracing enabled" of slices (a) and (b) is
met for the Vulkan code they added, on fixture devices. It is not met for the title path.

## 2. What was run

`CARGO_TARGET_DIR` was a private directory, except where noted. GPU runs were serial.

| # | Command | Result |
|---|---|---|
| 1 | `cargo test --no-run -p sv-vkcore -p sv-rt -p skylinevice-arena-host` | builds |
| 2 | `cargo build --release --locked -p skylinevice-arena-host` (shared worker cache) | builds. In a fresh target directory the release build stops in the `sdl3-sys` build script (cmake); the debug build does not. Known machine issue, not from the slices |
| 3 | `cargo test -p sv-vkcore --lib` | 26 passed. Includes `ray_tracing_negotiation_names_each_refusal`, `ray_tracing_env_override_and_accessors`, `device_address_buffers_get_their_own_pool_family` |
| 4 | `cargo test -p sv-rt --lib` | 37 passed, 2 ignored (the two GPU fixtures below) |
| 5 | `cargo test -p skylinevice-arena-host --lib` | 738 passed, 5 failed, 30 ignored. All five failures are missing inputs: four need the stage symbol file, one the title dump |
| 6 | The five again with `SKYLINEVICE_RUNTIME_SYMBOLS=D:/SkylineVice/target/stage/skylinevice_arena.svsym` | four pass. `spline_bake_mounted_binder_all_variations` needs `SKYLINEVICE_DUMP`; not run |
| 7 | Arena RT tests inside run 5: `native_rtupdate::job::tests::*` (2), `startup_rt_scene_read::tests::*` (3) | pass |
| 8 | `python tools/shaders/rt_shaders.py --check` | 5 pinned shaders, 0 problems |
| 9 | `rtx_scene` (older registry fixture, `Completion::Timeline`), layer on with synchronization validation | pass, layer log empty |
| 10 | `rtx_lifecycle` (new), `SKYLINEVICE_RT_FIXTURE_VALIDATION=sync` | pass, 0 messages |
| 11 | `rtx_lifecycle`, `SKYLINEVICE_RT_FIXTURE_VALIDATION=1`, and without the layer | pass |
| 12 | `rtx_lifecycle` negative control (`SKYLINEVICE_RT_FIXTURE_NEGATIVE=1`) | pass: the layer reported VUID-vkDestroyAccelerationStructureKHR-accelerationStructure-02442 until its duplicate limit of 10 |
| 13 | `cargo test -p sv-rt --test startup_rt_trace_fixture`, layer on with synchronization validation | `FIXTURE PASS`, but 2 validation errors (section 4). After the fix: pass, layer log empty |
| 14 | `cargo test -p sv-rt --test startup_rt_trace_srt_fixture` | 7 passed (CPU only) |
| 15 | `cargo test -p sv-rt --test startup_rt_sr_lower_fixture` | skipped by the fixture: no local program dump (`SR_PROGRAM_DIR`) |
| 16 | `python tools/restructure/arch-check.py` | fails on three edges that the slice (a) handoff already lists as older (`sv-core -> sv-pkgfs`, `sv-rt -> sv-core`, a `native_post` include) |

Layer setup for runs 9 and 13 (fixtures without a messenger of their own):
`VK_INSTANCE_LAYERS=VK_LAYER_KHRONOS_validation`, `VK_ADD_LAYER_PATH=D:\VulkanSDK\1.4.363.1\Bin`,
`VK_KHRONOS_VALIDATION_VALIDATE_SYNC=true`, `VK_KHRONOS_VALIDATION_DEBUG_ACTION=VK_DBG_LAYER_ACTION_LOG_MSG`,
`VK_KHRONOS_VALIDATION_LOG_FILENAME=<file>`. The same settings with the negative control wrote
5310 bytes of errors, so an empty file is a real "no message". `rtx_lifecycle` installs its own
debug messenger and fails on any warning or error.

The first attempt at run 5 in the shared worker cache
(`D:/SkylineVice-wt/r197-u16lanes/target`) failed to compile with unresolved items in `sv-effects`
and `sv-shader`: another worktree had rebuilt those crates from different sources. It compiled
unchanged in a private directory.

## 3. What the lifecycle fixture shows

`crates/sv-rt/src/startup_rt_lifecycle_fixture.rs`. It drives `Registry` as the arena owner does
(`Completion::External`, 14 BLAS operations per frame, a lease per committed frame that is
dropped when that frame's own fence has signalled) and traces every checked frame with the real
consumer path: `DebugTrace`, `startup_rt_bind`, the `bvh8` kernel. Camera at (0, -10, 0) looking
along +Y; 130560 rays per picture.

| Frame | Scenario | Registry | Picture |
|---|---|---|---|
| 1 | static cube, one instance | built 1 | 2304 hits, all instance 7, nearest 9.500 |
| 2 | same producer again | built 0, reused 1 | identical |
| 3 | instance moved to y = +3 | built 0, reused 1 | 1296 hits, nearest 12.500 |
| 4 | second producer added | built 1, reused 1, 2 instances | instances 7 and 9 |
| 5 | first producer removed and evicted | 1 registered | instance 9 only |
| 6 | every producer removed | 0 instances, TLAS 640 B | 0 hits of 130560 |
| 7 | the released address returns as another mesh, generation 2 | built 1 | instance 3, nearest 10.000 |
| 8 | deformed geometry | built 1 | nearest 10.000 |
| 9 | its positions pushed back by 2 | refit 1, built 0 | nearest 12.000 |
| 10-14 | static sheet of 18432 triangles | built, then compacted in the third frame after the build: 1144064 B to 311040 B | unchanged before, during and after the copy |
| churn, 48 frames | up to three submissions in flight and no wait between frames: instances move, the deformed geometry changes every frame, a producer comes and goes every three frames (evicted on removal), every seventh recording is discarded, idle geometry evicted after two frames, every fifth frame traced | built 10, refit 47 (a full rebuild after 32 refits), 6 discarded | the expected instance set in all 8 traced frames |

At the end: no lease outlives its fence, `vk_memory::retire_device` reports 0 live allocations,
and the number of `VkDeviceMemory` objects did not grow between churn frame 13 and the end (2:
one device-address block for every registry buffer, one host-visible block).

The negative control drops each lease at commit instead of at the fence. The layer then reports
acceleration structures destroyed while a pending command buffer uses them. So the layer was
live in these runs, and the lease is what keeps a frame's objects alive.

What the fixture does not cover: the arena owner itself (`RtSceneResources`, `FrameLedger`
against the real frame owner), the device opened by `try_open_pool`, the upload ring instance
the renderer shares with other owners, and baked geometry with per-triangle opacity (covered by
`rtx_scene`).

## 4. Defects found and fixed

Both are in code older than the slices (`startup_rt_trace`, the SR kernels, not wired into the
title) and were reported by the validation layer in run 13.

| Defect | Fix |
|---|---|
| `record_compute_barrier` asked for `SHADER_READ | TRANSFER_READ` whatever the destination stage; with the transfer stage that is VUID-vkCmdPipelineBarrier-dstAccessMask-02816 | `compute_barrier_access` picks the reads the destination stages support; unit test `compute_barrier_reads_match_the_destination_stage` |
| `sr_trace_rayquery.spv` uses `LocalSizeId`, the fixture device did not enable `maintenance4` (VUID-RuntimeSpirv-LocalSizeId-06434) | The fixture device enables it. The requirement is written at `required_device_extensions`. The renderer device does not enable `maintenance4` either: filed as follow-up 10, to be done before that kernel is wired |

Added for this validation: `rtx_lifecycle` (GPU fixture with its own messenger, a negative
control, a negotiation check against the real driver, and a compaction case).

## 5. Review findings, filed

Read: `startup_rt_scene.rs`, `startup_rt_scene_collect.rs`, `startup_rt_bind.rs`,
`startup_rt_debug_trace.rs`, `startup_rt_scene_publish.rs`, the arena owner, debug view and job,
the ray-tracing parts of `vk_device.rs`, and the retirement path in `renderer_resources.rs`.

Found in order:

- Acceleration structures, their storage, scratch, build inputs and attribute buffers are held
  by `Arc` from the frame's resources; the structure is destroyed before its buffer, the buffer
  before its memory range. A discarded frame drops only after its command buffer is reset. The
  TLAS storage pool and the scratch pool hand a buffer out again only when no frame holds it.
- Retirement waits for the device to be idle, then drops the debug view, the ledger, the leases
  and the registry, before the device.
- Every RT object is created behind `RayTracingCaps`, which exists only after negotiation. With
  ray tracing refused no extension is enabled, the owner slot stays `Unavailable` and the debug
  view is not created.

Filed (README limitation numbers in brackets); none is reachable with three producer geometries
and a healthy frame owner:

| # | Finding | Severity |
|---|---|---|
| F1 | `receipt` in `native_rtupdate/job.rs` maps an error from the frame owner's status query to "discarded"; the frame is then dropped at once. Today's error causes (key older than the abort history, failed submission, another owner) mean the recording is not executing. A cause that leaves it pending would be a use-after-free [14] | low now, must be settled before the stage runs in normal play |
| F2 | `RtSceneResources::sources` and the collector's generation table are never pruned [7] | none today, a leak with scene geometry (a6) |
| F3 | While the stage is gated off the ledger is not resolved: one frame and up to three leases stay allocated [12] | low |
| F4 | A deferred rebuild traces the previous BLAS with the new revision's attribute row [13] | low, wrong counts for one frame under budget pressure |

## 6. Not verified

| What | Why |
|---|---|
| Any run inside the title: capability log lines from device init, owner creation, `SKYLINEVICE_RT=0` on the real device path, the native begin / end of the type-37 phase, receipts from the real frame owner, the PNG | Boots are the orchestrator's, need the main tree's stage and build into the shared boot directory. The commands are in README.md |
| Whether job 37 / 78 is enqueued at all (O10) | needs a boot |
| A device without ray-tracing support | none on this machine; covered by the negotiation unit tests and `SKYLINEVICE_RT=0` |
| GPU-assisted validation of the ray-query shader | not enabled in these runs |
| `spline_bake_mounted_binder_all_variations`, `startup_rt_sr_lower_fixture`, the Python installer tests under `tools/title-startup/tests/rt` | need the title dump, the local program dump, or the ELF and PE of the main tree. `git diff b8e25a5d HEAD -- tools/title-startup` is empty: the slices changed no installer |
| Export and PE gates (`tools/boot/stage-gate.sh`) | need the main tree's stage |
| Frame time, build time, memory under a real scene | no real scene yet |
