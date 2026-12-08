# SkylineVice progress

## Goal

Reach the actual PS5 retail main menu in a visible Windows window through normal title startup, with audible title audio and physical controller navigation through SDL3. Run on the executing base (AnyPS5 today, KytyPS5 in progress) with the Rust/Vulkan renderer and native SDL3 input. Keep rendering and memory replacements at their original engine producers, preserve title state and failure paths, and keep retail assets local. Save and reopen the relevant canonical PS5 IDA annotations. [Project instructions](AGENTS.md)

**Status as of 2026-12-07 15:20 (integ/r77, Kyty base, 1.002 package) — the main menu has yet to appear.** Normal boot r77g (no discovery, `-Pkg G:/PS5DumpV1-002/...V0102.pkg`; the 1.002 package eboot equals the existing ELF `8864ed04…` apart from the SELF magic) drains the startup group, publishes lifecycle stage 3, and row-252 places the first post-group transient slot natively (493 resources, 1357 views, 10 aliased; `target/ps5-kyty-r77g.log.err` ~1005). The sampler table `[0E3BECD0]` is a native registry (r77/sampler). Current stop: every regular frame begin is refused because the title epoch (390) skips past the last native receipt (387) (`startup_output.rs:2231`); worker `r77/frameseq` owns it. Open: streaming-thread RPF9 mount vptr corruption (`target/wk-r77-stream/handoff.md`, not reproduced in r77a–g); two Storage-role `0x76` depth-plane requests lowered as read-only views (unproven).

**Status as of 2026-12-08 20:40 (integ/r77): the native renderer draws the landing screen, the full intro movie with audio and the title's loading screen (window capture `target/r188-shot31.png`, unattended boot, ~41 s from launch).** The title then loads world content: streamed textures (native owner at `0133FEE0`, resident mip levels only, tile modes 0/5/9 checked against a Kyty tiler oracle), the first world model (Drawable store scope), fragments and particle assets (generic class-6 scope, 1141 native textures in one particle asset), about 140 shader effects. Current stop: the row-180 primary UINT16 three-lane buffer needs a CPU-writable native backing (`06AAD200`, stock map `0133E600`); it is being moved to the shared rotating-bank / grid-root owners (branch `r197/u16lanes`). Changes of the day, in order: legacy descriptor pools created natively at the device stage; native libSceAmpr provider under the stock streaming allocator and lanes (the row-model scratch admission is gone); most state-shape guards removed (AGENTS.md "Let the game's code run"); render-buffer index `0E6B6FEC` honoured; frame cursor adoption; Timeline scheduler and the queued Scaleform route (`00507400` -> `00512B40`) run; engine sampler state used as published; effect name pointer at `+0xD08`; pipeline warm-up primitives (`08541150`, `025280D0`, `025242C0`) return empty for native effects. Open: no draw samples a streamed texture yet (pixels unverified), format `0x0B` unmapped, the frame runs at ~27 fps on the loading screen, stock Kyty itself dies on the title watchdog after the loading artwork (no reference beyond it).

**r152 (2026-12-08): stock streaming allocator over a native libSceAmpr provider.** The native streaming owner, AppApr bank, startup scratch admission and the header/payload/TXD-scatter/FXDB read lanes are retired; the title's AMPR stage `08544375..085443CE`, buddy allocator (`0E0EF0D0`, `04363C60`, `002ED3C0`), AppApr bank `06F65748` and every streamed read run as stock title code. Under them the title's 23 libSceAmpr / libkernel APR-execution PLT entries go to `sv_stream_bridge::ampr_provider` (Kyty `libAmpr.cpp` is the ABI reference; its GOT slots trap): one reserved `0x617000000` window, residency by commit/decommit in recorded order, AMM/APR engines with shared counters, APR reads on a bounded IOCP reaped before the lane completion write. Traps `002EDA8A`, `002EDB0A`, `0219A830`, `08AE8BC0` are gone. Native TXD/DWD views, Bink planes, the class-zero span and FXDB catalogs are keyed by the title's address and size. Also fixed: r154a stopped at `08543E68` because two hard-coded IAT offsets (font technique, slot 152) still pointed one import too far after imports were removed. [AMPR memory](docs/ps5-ampr-memory.md#native-ampr-provider-r152) · `target/wk-r152-stockstream/handoff.md`

**Previous status (2026-12-05) — the native renderer presents frames, but the main menu has yet to appear.** Frames are black: the startup group is still pending on the main thread at `0449D67D`/`0449D682` (event wait inside `0449D640`; see `target/wk-r61-group/handoff.md`). No menu, title audio or controller navigation is confirmed. Latest recorded boot: r70g (`target/ps5-menu-r70g-222250-menu.log`). [Stop log](#boot-log-r59-r70) · [Discovery boots](docs/discovery-boots.md) · [Boot how-to](docs/boot-howto.md) · [Executing base](docs/executing-base.md)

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
- [ ] Compare the title bed/object buffer peaks at AudioOut2 `ContextAdvance` with accepted SDL3 PCM for the same context on a normal boot. Then verify nonzero title PCM and audible output. With the menu visible, verify a physical controller press changes focus. [PCM witness](tools/boot/ps5-menu-audio-pcm-witness.cdb) · [Physical pad witness](tools/boot/ps5-menu-pad-witness.cdb)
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

## Progress log through 2026-12-04 (r54-r58, from main)

### Goal

Reach the actual PS5 retail main menu in a visible Windows window through normal title startup, with audible title audio and physical controller navigation through SDL3, on the Rust/Vulkan runtime. Keep rendering and memory replacements at their original engine producers, preserve title state and failure paths, and keep retail assets local. Save and reopen the relevant canonical PS5 IDA annotations. [Project instructions](AGENTS.md)

Rulings since 2026-12-02 that change the route, not the goal:

- Input no longer goes through AnyPS5. The native SDL3 owner `crates/sv-input` feeds the engine's own pad layer (user decision, 2026-12-03).
- The base PS5 tier is the bring-up order. The PS5 Pro tier is not dropped.
- Boots follow the map-first rule in [Boot rule](#boot-rule).

Terms used below: a *row* is one job of the 253-job startup group. A *gate* is a point on the menu path where title code would touch console-only state unless a native owner or a typed refusal handles it. A *witness row* is a gate that only a value read from a running boot can decide. Owners such as `r50-r1` are worker packages (round, then package).

### Current checkpoint: `r57stage-133757-menu` (December 4)

**The title reached the native Vulkan binder but not the menu.** The previous row-180 stall did not recur: worker `7f4c` reached the G5 terminal with `index == count == 0x578` ([boot log, lines 1304–1305](target/ps5-menu-r57stage-133757-menu.log#L1304)). Four distinct movie instances were published, all named `generic_movie`; none was tied to a menu draw ([identity evidence](target/r58-menu-movie-identity.md)). The controller was connected, not shown to navigate. There is no verified audible menu cue.

| Next acceptance check | Evidence so far | Still required |
| --- | --- | --- |
| Row 189: particle prerender buffer creation | First unskipped event was the empty legacy descriptor-pool guard at ELF `014CA5DB` ([line 1313](target/ps5-menu-r57stage-133757-menu.log#L1313)). Its [engine-side replacement](target/wk-r58-row189/handoff.md) is in `r57-menu`; the [sibling-caller regression](target/r58-parent-row189-siblings.log) passed. | On the integrated build, a real `081E776B` return with `al=1` before any debugger skip. The subsequent null writes in the old boot are not separate root causes. |
| Startup group and session | The main thread entered the group; its return was not observed. | Same thread and scheduler at `0449C70B` with `pending_b0=0`, then the stock session transition. [Offline log check](target/wk-r58-parent-typedgrid/verify_startup_return.py). |
| Actionable retail menu | The renderer created a Vulkan pipeline for `rage_bink` ([renderer log](target/ps5-menu-r57stage-133757-menu.log.err#L257)). | Correlate a selected, nonempty ordered draw with a recognizable submitted frame; observe a physical Cross press changing focus and audible title PCM. Do not count the Bink prepass, movie publication or an armed probe. |

R57 is a private integration worktree, not a merge into `main`. The pause and open items below are the earlier R54 snapshot, not instructions to redispatch completed work.

### Historical status as of 2026-12-04 11:20

Rounds 50–54 are merged into `restructure/r21` (tip `d4a8cec` plus a watchdog fix). The latest boot, `r54w1-cold1` (11:06), stalled on a black window. The user saw it before the watchdog reported it.

| Boot | Time | Frames | Stop | Cause | Fixed by |
| --- | --- | ---: | --- | --- | --- |
| r49 | 08:12 | 107 | `memset` from `0x0386F6EE` | Water-tile CPU view `[0x0BF68C60]` null | r50-r1 (merged) |
| r52-witness | 09:46 | 1,072 | hang | Our `cpu_view` locked its own mutex twice (`match` kept the guard alive) | integrator (merged) |
| r52-witness-b | 10:05 | — | AV `0x014C42AA` | Default texture slot `[0x0E769EF0]` null | r53-z1: owner for all 21 default slots (merged) |
| r53w1-cold1 | 10:30 | 182 | row 189, and `0x0113CCEE` on the frame thread | Our row-189 code read the bank-ring record one slot off; alias camera not admitted | r54-q1 (merged) |
| r54w1-cold1 | 11:06 | ~160 | stall, black window | See A1 | open |

What these boots established:

- Rows 181–188 complete (r53w1-cold1).
- The key lookup at `0x03C5E153` hits (`eax & 0x3FFFFF = 0x71`). That closes 251 census rows, from a single read.
- The engine's pad read reaches `sv-input` (r46, r52-witness-b, r53w1-cold1). No button press has been recorded yet.

Integration state at `d4a8cec`:

- Tests: arena 415 passed, `sv-shader` 144.
- Offline attach cycle: 3,861 retarget rows, 0 byte mismatches, 868 imports resolved against 917 exports.
- Shaders: 2,457 of 3,625 stages lower and pass `spirv-val`. 43 of the 45 stages on exactly selected menu passes lower; the two left need ray tracing and run only conditionally.

### Paused at user request (2026-12-04, ~11:40)

No title, debugger or worker is running. All workers in rounds 55 and 56 were stopped. Nothing from them is merged into `restructure/r21`, and none of their work has been tested.

**Integration branch.** `restructure/r21` is at `9c45c39`: rounds 50–54, plus the watchdog fix that follows the real title process. At this tip:

- arena tests: 415 passed;
- `sv-shader`: 144 passed;
- offline attach cycle `r54b`: 0 byte mismatches.

**Branches waiting for the next integration** (worktrees under `D:/SkylineVice-wt/`):

| Branch | State | Content |
| --- | --- | --- |
| `restructure/r55-n1` | finished, `be8abe0`, handoff | Native pass slot tables from the mounted effect database (D3). Before any native pass goes through the binder, apply `target/r55-n1-binder.patch`. Also apply `target/r55-n1-reader-draws-cooked.patch`: our `pass_slots` requires `[table+0x0E] == 0`, but every linked stock table has `1`, so every stock reader draw would be refused. |
| `restructure/r55-n3` | partial, `84f22d1`, handoff | Weathering reset cut done (its thunk reproduces the join values). The accumulate and classifier cuts stop with a typed refusal: there is no compute slot source and no owner for the global bank or the static samplers. The tiled binder is registered (D6). |
| `restructure/r55-n4` | finished, `2b0ea30`, handoff | Both save-data dialog aliases handle the retail mode-3 no-space notice and publish `FINISHED=3`. Both PRXs are built and their exports verified (C2). |
| `restructure/r55-n5` | interrupted, 1 commit, no handoff | Main-menu content ledger; the witness profile was not finished (D2). |
| `restructure/r55-n2` | interrupted; work in progress committed unchecked as `896652d` | Context-interface compute and water readback (D6) |
| `restructure/r55-n6` | interrupted; work in progress committed unchecked as `758437c` | Binder routing for the menu passes (D4). Water should go through the binder: per r55-n1, every ShallowWaterSim pass uses only table 1, so `join_slots`' table 0/1 = VS/PS reading is wrong. |
| `restructure/r56-a1` … `a10` | stopped early, no commits | Re-dispatch from `target/r56-packages.md` |

**Next session:**

1. Re-dispatch `r56-a1`. The row-180 G5 stall (A1) blocks the next boot.
2. Re-dispatch the rest of round 56.
3. `cargo check` the n2 and n6 work-in-progress commits.
4. Merge everything into one build, test it, run the offline attach cycle, then boot once with the watchdog.

There are 36 unapplied IDA queue files from rounds 50–56 (F2).

### Task list to the menu

Each phase ends at an observation. Every boot runs with `tools/boot/boot_watchdog.py --stall 75 --kill` beside it.

### A. Current stop: `r54w1-cold1` stall (black window)

- [ ] **A1. Row-180 G5 allocation loop.** The startup worker (tid `2c80`) sits in the loop at `0x064D8745`–`0x064D87C3`. Each pass allocates one `0x410`-byte and one `0x1000`-byte buffer through `0x014C9990`, both served by our `skylinevice_row180_ph_g5_cut`. The loop bound is the dword the loop compares against at `0x064D87BA`. The log shows index 1,185 for both sites and still counting. The thread was inside the NVIDIA driver mapping GPU memory, so every small buffer gets its own driver allocation. Whether the problem is the count or the per-allocation cost is not settled yet. Tasks:
  - read the bound and its writer;
  - suballocate G5 buffers from one pooled arena instead of one device allocation each;
  - check every other `ph_g5_cut` caller for the same per-call allocation.

  *r56-a1 stopped before committing; re-dispatch.* The boot ended without the group returning (`0x0449C70B` unobserved); the watchdog killed it at 11:10:47.
- [ ] **A2. Watchdog.** It now follows the real title process instead of the runner's short preflight copy (fixed 11:08). It still counts only `R25W` worker lines as progress, so a worker stuck in a long loop that only writes owner lines is detected late. Add owner lines to the progress check. *Stopped, re-dispatch: r56-a9.*

### B. Startup group returns

Exit: the main thread reaches `0x0449C70B`.

- [x] B1. Row 181: water, terrain, PED, river (r50–r52, r53w1-cold1).
- [x] B2. Rows 182–188 run cleanly (r53w1-cold1).
- [ ] B3. Row 189: record-offset fix and alias camera merged; not yet observed past it.
- [ ] B4. Rows 190–252: 95 witness rows from r52-u8. Row 238 depends on the camera flag `[0x0DCCA190]`. *Stopped, re-dispatch: r56-a3 (re-walk and probe profile).*
- [ ] B5. Command span: 21 rows open (r54-p10). Same-lane FIFO admission is merged. *Stopped, re-dispatch: r56-a4.*
- [ ] B5b. Gate master refresh through r56. *Stopped, re-dispatch: r56-a2.* Deferred tiled lighting arming: *r56-a5.* Menu-path host pipelines on `sv-shader` output: *r56-a6.*
- [ ] B6. Probes for the group return, per-row completion and the pending job count. These are armed in the cold1 profile but have not been reached.

### C. Lifecycle and menu admission (mapped statically by r54-p1, p2, p3)

Exit: session state `+0x7C` goes from 7 to 0, and `0x0449BF50(1,0)` runs at `0x0555ECBE`.

- [ ] **C1. First-boot flow.** The selector is the game-mode session `[0x0DCECDE8]`. Game state 13 → `0x03DAEDD0` → new-game request `americas://Story000/startContent?...NEWGAME` (taken when the save count `[0x0C31F5E8]` is 0). Witness reads are listed in `target/handoff-r54-p1.md`. *Stopped, re-dispatch: r56-a7 (one probe profile for C1–C4).*
- [ ] **C2. Save data.** The state-13 wait at `0x0449AF32` needs the boot save enumeration (`0x065901C0 → 0x06572760 → 0x0656D5B0`). AnyPS5 misreads the no-space dialog request at `+0x48`. *Done on `restructure/r55-n4`, unmerged.*
- [ ] C3. The stage-3 handshake at `0x01848C99` is not expected on first boot: the `+0x1B3` flag is 0 after construction. Confirm by witness.
- [ ] C4. The `0x050DB320` closure is CPU-only (r54-p3). Witness hits on `0x050DF3C0` and `0x050DFB80`.

### D. The menu frame

Exit: a saved frame of the recognizable menu, tied to a title submission.

- [x] D1. The UI root `0x01A1FFA0` is reached every regular frame from `0x0113D118`, whatever the game state. It needs records in the active ordered UI bank (published by `0x01751090`). Proven statically (r54-p1).
- [ ] **D2. Which record and movie is the main menu,** plus its load path and native owners. *`restructure/r55-n5`, unmerged.*
- [ ] **D3. Per-stage slot tables for native passes.** Without them every native-effect draw (water, terrain, shadow blit) refuses with a typed stop. *Done on `restructure/r55-n1`, unmerged.*
- [ ] **D4. Shader resource binder** (r54-p5, merged). Route the remaining menu passes through it and decode the value dwords. *Work in progress on `restructure/r55-n6`, unchecked.*
- [ ] D5. UI texture upload `0x01A1BE06` (merged, r54-p6). Still open: the TXD branch `0x00AC3A23` and the clip and transform context for nonempty Scaleform draws.
- [ ] D6. Weathering tiled draws: reset thunk, accumulate and classifier owners. *Done on `restructure/r55-n3`, unmerged.* Water compute through the context interface: *work in progress on `restructure/r55-n2`, unchecked.*
- [ ] D7. Possible vertex-recipe misread at `ctx+121D0` (r52-u1 risk), and the clip and transform context for Scaleform draws. *Stopped, re-dispatch: r56-a10.*

### E. Input and audio

Exit: a physical Cross press changes menu focus, and title PCM is nonzero and audible.

- [ ] E1. Cross press at the engine pad word (`0x08412660`). The probe is armed. It needs the controller on and a press in the focused window during a boot.
- [ ] E2. Menu music. All 24 stems decode natively (r52-u11). The engine decision that starts the cue is not found. *Stopped, re-dispatch: r56-a8.*

### F. Close-out

- [ ] F1. Frame capture tied to a title submission.
- [ ] F2. IDA batch for the r50–r55 queues (about 50 queue files are not yet applied): save and reopen.
- [ ] F3. Merge `restructure/r21` into `main`. Needs the user's go-ahead.
- [ ] F4. Copy evidence off the DrivePool volume. Needs a destination from the user.

### Boot rule

1. Merge every finished branch, run the tests and the offline attach cycle, then boot once.
2. Every boot runs with the watchdog. A frozen window is detected by tooling, not reported by the user.
3. A stop is fixed as a class covering every caller of the same primitive, never just the crash site.

There is no time estimate. Phase C has been mapped statically but has not been observed in a boot.

### Verified

Evidence here was re-read on 2026-12-04 and every linked file exists.

- [x] Normal retail startup presents game-driven Vulkan frames in the SDL3 window: 107 in r49. [r49 log](target/ps5-menu-r49-witness.log.err)
- [x] Row-181 generated meshes publish as native device-local buffers in R16G16B16A16_SFLOAT with stride 8. [r43](target/ps5-menu-r43-witness.log.err#L8311)
- [x] The native effect registry serves `rope_standard`, `ShallowWaterSim` and the later water effects. [r45](target/ps5-menu-r45-witness.log.err#L7426) · [r49](target/ps5-menu-r49-witness.log.err#L6575)
- [x] The water readback triple publishes native `0x400`-byte records. [r46](target/ps5-menu-r46-witness.log.err#L7567)
- [x] r49 ran past the r46 stop: it served `water_shading_surface_detail` and three later water effects, with no stop at `0x01BCB387`. [r49](target/ps5-menu-r49-witness.log.err#L6563)
- [x] With a gamepad bound, the engine's pad read (return site `0x08412402`) reaches `sv-input` and reads connected. This is not a button press. [r46](target/ps5-menu-r46-witness.log.err#L1284)
- [x] Arena tests: 373 passed, 0 failed, 31 ignored at `edb57f9` (round 48), the last run with a kept log. The figures for `22c8f11` (arena 373, `sv-shader` 130) are the session record and the integrating worker's report; no log was kept. [r48 log](target/wk-integ-r21/tests/r48/arena.log) · [r49 integration](target/handoff-r49-int.md)
- [x] `sv-shader` lowers 2,267 of 3,625 candidate stages and 229 of the 230-stage regression set. All 2,267 pass `spirv-val`.
- [x] The canonical IDA database holds the batches through round 51 (117 of 117 addresses verified on reopen) and was exported read-only afterwards. [Batch handoff](target/handoff-r51-t6.md) · [Names](IDA-Names-PS5-Retail.md) · [Engine knowledge](Renderer-Engine-Knowledge-PS5-Retail.md)

### Verified on 2026-12-02; the evidence logs are no longer on disk

Later boots pass through the same code, but the original witnesses cannot be re-read.

- Post-effects startup job 179 finishes through the original scheduler.
- Row 180: geometry arena, four samplers and four authored meshes; deferred completion labels, nine declarations and eight render targets; the `deferred_to_gbuffer_fill` declaration and both CPU recipes; ripple and puddle images; dynamic and fixed descriptor banks; deferred-lighting roots; tiled `R32_UINT` pairs; raw-buffer pairs; mode-two recreation and the scaled packed-float targets.
- Two UI movie instances sharing the input-icon definition, with empty display caches.
- Host fixtures, none involving the title: synthetic PCM to SDL3 postmix; IOCP reads above 4 GiB with short-read handling and backpressure; reads into Vulkan staging leases matching GPU readback.

### Not gating the menu

Finished or running in parallel. Merge after the menu boot unless a walk shows one is on the path.

- Native ray tracing for the 32 BVH8 stages: r51-t1 built traversal only; no pass is replaced.
- Mesh-shader route for the 78 NGG stages: r51-t4 validated 49 output interfaces; no draw is wired.
- Wider `sv-shader` coverage: r52-v3 recovers 61 of 123 memory and I/O refusals and r52-v2 adds four packed-FP16 stages; r51-t3, t5 and r52-v5 are running.
- fireVolumes stencil pipeline builder (r51-s8): written, deliberately not armed.
- Overlay controller-remap and quality-knob pages (r52-u13): already present on the tip; the package added only a scan.
- Memory audit (r52-u12): one native release owner for the engine heap slabs, 24 of 33 rows closed.
- Map TXD `0x3A4D4` trace from the previous version of this page: only if D1 or D3 shows the menu uses it.
