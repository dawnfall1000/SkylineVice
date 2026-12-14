# Brief I: scene tail buffer is a native grid root

## Diagnosis

Boot live1f aborted the process: `memory allocation of 2753655090602 bytes failed` right after the `cascade-aux-row-370` line (`D:/SkylineVice/target/ps5-kyty-live1f.log.err`, last lines). `cascade_live.rs` (~1278) builds the 668CBC76 row with `vec![0; bytes]` where `bytes` comes from `tail_buffer()` decoding `*(buffer+0x28)` as a V#.

`0BF1A460` is created at `04236B30` (Hex-Rays line ~1601) by `CreateRetailTypedDisplayGridBuffer(count=(w*h)>>5, stride=4, kind=1, 0, flags=136, 0, tag=45, 0, prior)` = `025D58D0`, which is fully native (`prim/startup_prim_grid_roots.rs`): the engine record is rebuilt natively, `flags & 8` embeds an auxiliary view at `+0x40` with `+0x28` pointing at it and a **null descriptor slot** (no pool pop). So `*(buffer+0x28)` is the embedded view object, not a V#, and the data lives in the native root buffer, not title memory. B6 decision 2 (upload guest bytes) was wrong for this record.

## Change (`post/native_lighting/cascade_live.rs`)

1. Bind 668CBC76 (`USER[0]+0x110`) to the native grid root: `crate::startup_prim_grid_roots::dedicated_root(image, buffer)` with `buffer = [0BF1A460]`; bind the `RootBacking` buffer (whole `count * stride` range) as StorageBuffer, read access, with its existing synchronization (as `sched/native_mainview/water_raster.rs::indirect` uses `dedicated_root`). A G5 pooled or missing root refuses by name.
2. `buffer_stride_14` (CS121; CS122's equivalent local) = `u16[buffer+0xC] & 0xFFF` (the record stride field the native constructor stores, = 4). Delete `tail_buffer()`'s V# path and the CPU upload for this row.
3. Every CPU-row upload in `classifier()` that sizes a buffer from title data must check the size against `maxStorageBufferRange` (and the ring capacity) before allocating and refuse by name; never allocate an unchecked guest-derived size.

Worktree: `git -C D:/SkylineVice worktree add G:/sv-wt/I-tail -b w/I-tail integ/live1`. Rules: `docs/engine/boundary-coverage/WORKER-COMMON.md`.

Verify: `cargo test --release -p skylinevice-arena-host --lib -- cascade` plus tests: tail binding through a fake native root; stride from the record; oversized CPU row refused without allocating.
