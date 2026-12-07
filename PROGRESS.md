# SkylineVice progress

## Goal

Reach the actual PS5 retail main menu in a visible Windows window through normal title startup, with audible title audio and physical controller navigation through SDL3, on the Rust/Vulkan runtime. Keep rendering and memory replacements at their original engine producers, preserve title state and failure paths, and keep retail assets local. Save and reopen the relevant canonical PS5 IDA annotations. [Project instructions](AGENTS.md)

Rulings since 2026-12-02 that change the route, not the goal:

- Input no longer goes through AnyPS5. The native SDL3 owner `crates/sv-input` feeds the engine's own pad layer (user decision, 2026-12-03).
- The base PS5 tier is the bring-up order. The PS5 Pro tier is not dropped.
- Boots follow the map-first rule in [Boot rule](#boot-rule).

Terms used below: a *row* is one job of the 253-job startup group. A *gate* is a point on the menu path where title code would touch console-only state unless a native owner or a typed refusal handles it. A *witness row* is a gate that only a value read from a running boot can decide. Owners such as `r50-r1` are worker packages (round, then package).

## Current checkpoint: `r57stage-133757-menu` (December 4)

**The title reached the native Vulkan binder but not the menu.** The previous row-180 stall did not recur: worker `7f4c` reached the G5 terminal with `index == count == 0x578` ([boot log, lines 1304–1305](target/ps5-menu-r57stage-133757-menu.log#L1304)). Four distinct movie instances were published, all named `generic_movie`; none was tied to a menu draw ([identity evidence](target/r58-menu-movie-identity.md)). The controller was connected, not shown to navigate. There is no verified audible menu cue.

| Next acceptance check | Evidence so far | Still required |
| --- | --- | --- |
| Row 189: particle prerender buffer creation | First unskipped event was the empty legacy descriptor-pool guard at ELF `014CA5DB` ([line 1313](target/ps5-menu-r57stage-133757-menu.log#L1313)). Its [engine-side replacement](target/wk-r58-row189/handoff.md) is in `r57-menu`; the [sibling-caller regression](target/r58-parent-row189-siblings.log) passed. | On the integrated build, a real `081E776B` return with `al=1` before any debugger skip. The subsequent null writes in the old boot are not separate root causes. |
| Startup group and session | The main thread entered the group; its return was not observed. | Same thread and scheduler at `0449C70B` with `pending_b0=0`, then the stock session transition. [Offline log check](target/wk-r58-parent-typedgrid/verify_startup_return.py). |
| Actionable retail menu | The renderer created a Vulkan pipeline for `rage_bink` ([renderer log](target/ps5-menu-r57stage-133757-menu.log.err#L257)). | Correlate a selected, nonempty ordered draw with a recognizable submitted frame; observe a physical Cross press changing focus and audible title PCM. Do not count the Bink prepass, movie publication or an armed probe. |

R57 is a private integration worktree, not a merge into `main`. The pause and open items below are the earlier R54 snapshot, not instructions to redispatch completed work.

## Historical status as of 2026-12-04 11:20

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

## Task list to the menu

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

## Boot rule

1. Merge every finished branch, run the tests and the offline attach cycle, then boot once.
2. Every boot runs with the watchdog. A frozen window is detected by tooling, not reported by the user.
3. A stop is fixed as a class covering every caller of the same primitive, never just the crash site.

There is no time estimate. Phase C has been mapped statically but has not been observed in a boot.

## Verified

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

## Not gating the menu

Finished or running in parallel. Merge after the menu boot unless a walk shows one is on the path.

- Native ray tracing for the 32 BVH8 stages: r51-t1 built traversal only; no pass is replaced.
- Mesh-shader route for the 78 NGG stages: r51-t4 validated 49 output interfaces; no draw is wired.
- Wider `sv-shader` coverage: r52-v3 recovers 61 of 123 memory and I/O refusals and r52-v2 adds four packed-FP16 stages; r51-t3, t5 and r52-v5 are running.
- fireVolumes stencil pipeline builder (r51-s8): written, deliberately not armed.
- Overlay controller-remap and quality-knob pages (r52-u13): already present on the tip; the package added only a scan.
- Memory audit (r52-u12): one native release owner for the engine heap slabs, 24 of 33 rows closed.
- Map TXD `0x3A4D4` trace from the previous version of this page: only if D1 or D3 shows the menu uses it.
