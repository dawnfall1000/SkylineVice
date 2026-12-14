# Brief D, round 2: job 82 first block uses the CS316 binding layout

## Diagnosis

Boot live1a: `job82 depth pyramid refused ... technique=0 CS316 hash=b603f2eb5b521b5b ...: depth pyramid CS 316 descriptors: expected depth pyramid binding 0 SAMPLED_IMAGE, got set 0 binding 0 STORAGE_BUFFER` (`D:/SkylineVice/target/ps5-kyty-live1a.log.err`).

`sched/depth_pyramid.rs::record` always builds the first block in the CS329 layout (job 65, `CS_InitDepthPyramidWithCpuOcclusion3x3`): CA14DCC1 buffer, CAD86F76 buffer, rotating image, scene depth, four outputs. Job 82 selects the default technique, first block CS316 `CS_InitDepthPyramid3x3` (the same stage job 66 uses, world62.md table at line ~616). Reflection of the mounted programs (`G:/sv-target-workers/release/reflect_probe.exe target/shader-cache/r380/in/manifest.tsv <key>`):

| CS | key | bindings |
|---|---|---|
| 329 | 5b9c78569f44fdb7 | 0 SB USER[0]+0 (CA14DCC1), 1 SB USER[2]+0 (CAD86F76), 2 sampled USER[0]+0x10 (rotating), 3 sampled USER[2]+0x10 (scene depth), 4..7 storage USER[2]+0x50/0x90/0x30/0x70, 8 static sampler |
| 316 | 69cd1e7e5906bd49 | 0 sampled USER[2]+0x10 (scene depth), 1..4 storage USER[2]+0x50/0x90/0x30/0x70, 5 static sampler |
| 311 | 2e6799e00b1226df | 0 sampled USER[2]+0x10 (previous mip), 1..4 storage |

So CS316 has no buffers and no rotating input.

## Change

1. In `depth_pyramid.rs::record` choose the first-block layout from the selected stage: CS329 keeps today's writes; CS316 (default technique, `Block { input_mip: None, first: 0, .. }` with ordinal 316) gets no CA14DCC1/CAD86F76 constants and no rotating image.
2. In `depth_pyramid_images.rs::select` add the CS316 first-block layout: scene depth (`Input::Depth`) at binding 0, outputs at bindings 1..4 (same order as the later blocks: start = 1). Drive the choice by an explicit parameter (layout enum), not by guessing from `first`.
3. `capture_depth_inputs()` (job 65 rotating inputs) is required only for the CS329 layout; for CS316 do not call it, so job 82 does not depend on job 65 having run.
4. Push: `pyramid_push` asserts 8 dwords for the first block. Read the lowered push layout of CS316 (the route's `lowered.push`); if it is 8 dwords with the same four relocated pointer words + inverse extents (01352702 words), keep it; if it differs, size it from the layout and supply the same 01352702 words in order. If the layout is neither, stop and report the layout.

Worktree: `git -C D:/SkylineVice worktree add G:/sv-wt/D2-cs316 -b w/D2-cs316 integ/live1`. Rules: `docs/engine/boundary-coverage/WORKER-COMMON.md`.

Verify: `cargo test --release -p skylinevice-arena-host --lib depth_pyramid` plus focused tests: CS316 first-block writes are exactly [sampled depth@0, storage@1..4]; CS329 unchanged; job 82 path does not call the rotating capture.
