# SkylineVice progress

## Goal

Reach the actual PS5 retail main menu in a visible Windows window through normal title startup, with audible title audio and physical controller navigation through SDL3. Run on the executing base (AnyPS5 today, KytyPS5 in progress) with the Rust/Vulkan renderer and native SDL3 input. Keep rendering and memory replacements at their original engine producers, preserve title state and failure paths, and keep retail assets local. Save and reopen the relevant canonical PS5 IDA annotations. [Project instructions](AGENTS.md)

**Status as of 2026-12-05 — the native renderer presents frames, but the main menu has yet to appear.** Frames are black: the startup group is still pending on the main thread at `0449D67D`/`0449D682` (event wait inside `0449D640`; see `target/wk-r61-group/handoff.md`). No menu, title audio or controller navigation is confirmed. Latest recorded boot: r70g (`target/ps5-menu-r70g-222250-menu.log`). [Stop log](#boot-log-r59-r70) · [Discovery boots](docs/discovery-boots.md) · [Boot how-to](docs/boot-howto.md) · [Executing base](docs/executing-base.md)

**Scope.** Only the renderer (resources, descriptors, views, command spans, shader/state, GPU memory) and input (native SDL3, `crates/sv-input`) are replaced at the engine. Everything else runs through the executing base: AnyPS5 today, switching to KytyPS5 (vendored at `third_party/KytyPS5`, pinned `d3e3251`, in progress; 730 imports, 475 real / 42 stub / 213 missing in Kyty).

**In flight (not in the integration branch):** KytyPS5 base switch (`target/wk-r72-kyty-core`, `wk-r72-kyty-net`, `wk-r71-kytybase`); script move from `target/` into `tools/boot`; windowed output (`target/wk-r71-windowed`) is integrated but not yet witnessed in a boot.

### Boot log (r59-r70)

Stops are as recorded in the worker handoffs and boot logs under `target/` (`ps5-menu-r6*-menu.log`, `r70*`). Addresses are ELF VAs.

| Boot | Stop or finding | Resolution |
|---|---|---|
| r59-r61 | Clip, ambient, grid and wind boots (logs `ps5-menu-r59clip`, `r60ambient`, `r61grid`, `r61wind`); stop details not re-derived here | Folded into the r62 integration (row 180-189/252 owners, wave-2 packages) |
| r62 | `03C67322` decal null (row 189; `shader-r63/registry/handoff.md`: not a shader failure, the effect registry was never asked for `vfx_proj_decal_*`; the native row-188 decal owner skipped it) | Effect-registry arm |
| r63 | `0299F01D` decal readers | Decal reader lowering and native decal compute dispatch owner (`wk-r65-decal`) |
| r64, r66c | Title frame-end watchdog kill at `0847C55A`. Not a renderer item (`wk-r65-hang`): r66c minidump shows the frame thread stalled 39 s in `NtWriteFile` on stderr | Stderr relay (`startup_stderr_relay.rs`) and heartbeat witness (`startup_heartbeat_witness.rs`) |
| r65 | `03C55BAF` triple (`025D3360`), outer return `03C55BB4` | 7 G5 caller arms (`wk-r66-triple`, `sched/startup_row180_ph_g5.rs`) |
| r67-r70 | Sampler table `0394D423` reads null `[0E3BECD0]` (survey stub return at `0394D423` in r70g) | Null sink and AGC sink discovery boots; AGC device-state census `wk-r68-agcsink` |
| r70g | Row-252 placement thunk restored twice | Double-restore fixed; boot continued to presentation |

Open frontier: pending startup group on the main thread (`0449D67D`/`0449D682`), the null sampler table `[0E3BECD0]` (sunk, not produced), unproduced AGC GPU label banks (`0E3BEE18`), menu UI draws (`wk-r65-menuui`, `wk-r66-menuui1/2`: partial, not boot-verified), and descriptor/shader classes tracked in `target/shader-r63/*` and `wk-r65-*`/`wk-r66-*`.

### Previous status (2026-12-02)

The 2026-12-02 checkpoint stopped in the first hair resource tail (`0x0647E376 → 0x040B98F0`) at the raw-view descriptor assertion `0x0135E49C` with 9 of 253 startup jobs pending. Later rounds got past it. The paused-at-user-request note and its time-box no longer apply. [Call-tree ledger](docs/ps5-menu-call-tree-frontier.md)

## Verified

- [x] Run normal retail startup and present game-driven Vulkan frames in the SDL3 window. Stream mounted local archive data into Vulkan-backed startup textures. [Retail boot status](README.md#retail-boot-status)
- [x] Finish post-effects startup job 179 through the original scheduler. [Boot trace](target/ps5-menu-regular-ui-footage-sweep.log#L1421)
- [x] In row 180, initialize the six-class geometry arena, retain four Vulkan samplers, and upload vertex and index data for all four meshes. [Geometry boot trace](target/ps5-menu-regular-ui-authored-geometry.log#L1529)
- [x] In row 180, register both deferred completion labels, publish nine deferred declarations, and create eight 1280×720 render targets with aliases. [Latest boot trace](target/ps5-menu-regular-ui-deferred-completion.log#L1544)
- [x] Observe two original UI movie instances that share the input-icon definition. Their display caches were empty at capture. Open SDL3 stereo playback at 48 kHz. [UI capture](target/ps5-menu-regular-ui-footage-sweep.log#L1355) · [Audio trace](target/ps5-menu-regular-ui-weathering-buffer.log#L702)
- [x] Save and reopen the canonical retail IDA database with 4,616 verified named addresses, including the dynamic and fixed descriptor banks and the deferred-lighting warmup. [IDA verification report](target/ida-ps5-boot-arena-verified.txt)
- [x] Save and reopen the canonical retail IDA database for the named-scope, SMH config and hair-tail batch. All 48 batch addresses matched their expected names or aliases, repeatable comments and ELF mappings; no menu observation was recorded. [Batch receipt](target/ida-ps5-hair-smh-verify.txt)
- [x] Resolve the live `deferred_to_gbuffer_fill` declaration assertion in row 180. Normal boot published selector `0x00` and seven semantic IDs, reached the original epilogue, and returned to ELF `0x02533CB2`. [Declaration and return](target/ps5-menu-regular-ui-gbuffer-fill-witness.log#L1432)
- [x] Publish both native G-buffer fill CPU recipes and witness the original return at ELF `0x0252FD6C` and next `0xB8`-byte allocation. This does not establish a draw or dispatch. [Recipe publication and return](target/ps5-menu-regular-ui-gbuffer-recipes.log#L1433)
- [x] Allocate the native ripple/puddle bank at the original child initializer and hit its stock continuation. The 1024² RG8, 512² RGBA8 and 1024² R8 images have six, six and one mip levels respectively. The CPU format reader, retirement and runtime guards were attached; the boot has not exercised those consumers. [Image publication and return](target/ps5-menu-regular-ui-ripple-targets.log#L1419)
- [x] Allocate the native dynamic descriptor bank at `0x02531862` and witness the original return at `0x0252FDDB`. Three focused range/ownership tests passed. [Bank publication and return](target/ps5-menu-regular-ui-row180-descriptor-banks.log#L1421)
- [x] Allocate two independent `0x1800`-byte deferred-lighting roots and their same-backing full-range aliases; witness the original continuation at `0x02522A47`. Later in row 180, allocate the fixed descriptor bank as two `0x30000`-byte buffers and hit `0x0252C082`. [Normal boot evidence](target/ps5-menu-regular-ui-deferred-lighting-buffers.log#L1422)
- [x] Attach the four native tiled `R32_UINT` producer pairs at the original call sites. In normal startup, witness the first three alias returns at ELF `0x041FD1EC`, `0x041FD260`, and `0x041FD2CE`. Allocation and publication do not establish an initialized buffer or a submitted GPU consumer. [Normal boot evidence](target/ps5-menu-regular-ui-tiled-buffers.log#L1425)
- [x] Attach the four row 180 raw-buffer pairs. The stock assertion at `0x0135E49C` was an unavailable raw-view descriptor pool, not a null root. In normal boot, native pairs 0 and 2 published 32-byte seeded buffers and same-backing aliases, including the first original return at `0x041FE6B0`. Pair 1 was not seen and the boot stopped before the unseeded pair 3 and the fixed-size typed pair. [Normal boot evidence](target/ps5-menu-regular-ui-tiled-raw-buffers.log#L1424)
- [x] Recreate both mode-two buffer/view pairs on the live index-zero CPU path, reach the original fixed typed alias return at `0x041FFBFE`, then publish native 640×360 and 320×180 packed-float images and their same-backing views. The tiled child returned to `0x0252C74D`; GPU use of these resources remains unverified. [Recreation trace](target/ps5-menu-regular-ui-mode2-recreation.log#L1431) · [Scaled targets and child return](target/ps5-menu-regular-ui-scaled-targets.log#L1431)
- [x] Verify the host A/V routes independently of retail startup: synthetic PCM reached SDL3 WASAPI postmix; the AudioOut2 stream closed cleanly after the host lifetime fix. Synthetic Windows D-pad input reached the pinned provider. Neither fixture establishes audible title PCM or physical menu navigation.
- [x] Verify real Windows IOCP reads above 4 GiB, short-read handling, and admission backpressure. A standalone RTX 5080 fixture read directly into bounded Vulkan staging leases and matched GPU readback, with timeline-based staging reuse. This does not establish a retail world transfer; the cancellation attempt completed normally because I/O won the race.

## Remaining

- [x] Local Git history exists (integration branch `integ/r62-menu`). Keep retail dumps, SDK files, generated outputs, and local IDA databases out of Git. Commit each verified batch.
- [ ] Lower the two hair resource tails and verify empty SMH frame maintenance. The first tail reaches a raw-view descriptor assertion; the second tail was not reached. Keep nonempty hair rendering guarded. The UINT16 lane registration and compute graph are attached but not yet witnessed. [Current stop](target/ps5-menu-regular-ui-smh-pe.log#L1516)
- [ ] Keep the separate ripple/puddle passes and G-buffer compute consumers guarded until their runtime lowering is established.
- [ ] Finish row 180 and the other pending jobs in the current startup group. Witness the main thread returning from the group at ELF `0x0449C70B`. [Startup phase trace](target/ps5-regular-ui-continuation.md#after-the-outer-startup-barrier)
- [ ] Witness initial-thread lifecycle stage 3 at ELF `0x01848C99` after the outer return, then follow the first menu asset the game actually submits through to rendering. The input-icon movie does not qualify.
- [ ] Display the recognizable retail main menu and leave it visible. Save a frame capture tied to a real title submission.
- [ ] Compare the title bed/object buffer peaks at AudioOut2 `ContextAdvance` with accepted SDL3 PCM for the same context on a normal boot. Then verify nonzero title PCM and audible output. With the menu visible, verify a physical controller press changes focus. [PCM witness](tools/title-startup/ps5-menu-audio-pcm-witness.cdb) · [Physical pad witness](tools/title-startup/ps5-menu-pad-witness.cdb)
- [ ] Trace retail map TXD `0x3A4D4` by the same worker node and allocation order through mount selection (`0x08AE5FCA`), offset translation (`0x0841660B`), transfer-arm selection (`0x08416B12`), store callback (`0x08AE5506`), view and first bind. The retained reference is not a payload read; the TxdStore virtual target from `0x011B6024` is a bare return, not the loader. The separate `0x3A508` control has verified raw archive spans and view publication, but no sampled bind was witnessed. Keep FIFO file receipts separate from GPU readiness. [Control trace](target/ps5-menu-regular-ui-txd-stage-seven.log#L1147)
- [ ] Save and reopen the final canonical IDA batch for the newly verified menu path and record the commit hashes and verification evidence here.

## Three-hour plan after resuming

Use one normal-boot owner and up to 20 workers on independent dependencies when useful. Batch ready changes on the startup path into one targeted build when practical. Capture the original continuation or the first new blocker in each run, preserve the original failure paths and lifetimes, and commit every verified batch. Leave unrelated renderer work parked.

| Elapsed | Work | Checkpoint |
| --- | --- | --- |
| **0–20 min** | Commit the source and docs baseline. Bring the `deferred_to_gbuffer_fill` fix and any ready changes on its immediate path into one build. | Record the commit hash and verify that normal startup gets past the last assertion. |
| **20–90 min** | Drive the active job to its original return and follow the scheduler through the remaining dependencies. | Verify the pending count drops below nine, then look for the main-thread return at `0x0449C70B`. |
| **90–150 min** | After the group returns, verify the next lifecycle phase and follow the first menu submission through to rendering. If the group is still blocked at 90 minutes, report the verified progress and exact blocker, and revise the estimate before spending the rest of the window. | Observe the next phase and a recognizable retail menu frame tied to an original title submission. |
| **150–180 min** | If the menu appears, leave it visible and capture it. Check SDL3 playback and one physical controller action. Save and reopen the relevant IDA annotations and commit the verified batch. | Record the menu capture, audio and input results, IDA verification, and commit hashes. |

Three hours is the time box. Completion requires the menu, audio, input, and IDA evidence above.
