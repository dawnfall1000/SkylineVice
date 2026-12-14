# Brief D: job 82 depth pyramid route (phase C of RenderFrameLightingAndWeatheringTail 0315CB80)

## Diagnosis (orchestrator)

- Job 82 (`0315CB80`, thunk 0315CB70) runs natively only through its wet-update route (`sched/.../water_jobs.rs:330`, wired at `abi/startup_frame_graph_jobs_facade.rs:301`). Its stock body also calls `BuildSceneDepthPyramid(0)` 01352640 at source line ~2191 of the Hex-Rays body (wave-1 site `03160113`) under the gate `((u16)[job+0x5E00] ^ 0xFF) & 0x28 == 0` (bits 3 and 5 of the phase flags both set). In the stock AnyKyty city run this pyramid ran every frame (console sites 013530E0 x726 and 01352B80 x363 over ~121 frames). Spec: `docs/engine/boundary-coverage/live-anykyty/specs/F10-job82-lighting-tail.md` section C.
- The native depth pyramid owner `sched/depth_pyramid.rs` (+ `depth_pyramid_images.rs`) only follows job 65 (`JOB65 = 0x02E33460`; header: "This producer does not claim either scheduler job"). So in world the job-82 pyramid is never built natively, and its consumers (SR, depth processing, cascade work, volumetrics) would read a stale pyramid.

## Change

Add the job-82 route: extend `depth_pyramid.rs` with a `JOB82 = 0x0315_CB70` (verify the queued function VA the frame graph sees for type 82: thunk 0315CB70 vs body 0315CB80, and key the route exactly as the job table does) whose list/candidate selection reproduces the 0315CB80 gate above (`u16[phase+0x5E00]`, bits 3 and 5), and call it from the job-82 native route in `water_jobs.rs` in stock order: depth pyramid (phase C) before the wet/water epoch update (phase G). Reuse the existing pyramid recording (effect `g_DepthPyramidEffect`, per-mip dispatch, technique selection at depth_pyramid.rs:115); do not duplicate it. Keep the job-65 path unchanged.

## Verify (director runs)

`cargo test --release -p skylinevice-arena-host depth_pyramid` plus your focused test for the job-82 gate (flags with bits 3 and 5 set / not set).

Rules: `docs/engine/boundary-coverage/WORKER-COMMON.md`.
