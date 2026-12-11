# Boot state and blockers, 2026-12-10 (kanban t_c5d819b3)

Two boots were run for this report at 09:09 and 09:12 on the existing plan `r435b`
(branch `integ/r267` at `b45cb058`; nothing was rebuilt). Evidence is under `target/` (gitignored):
`diag-c5d8*.out`, `ps5-kyty-diag-c5d8*.log(.err)`, window captures in `target/diag-c5d8-shots/`.

## Result in one paragraph

The first startup screen and the intro already work on `integ/r267`. Both boots showed, in the real
window: the landing screen (dark backdrop, CONTINUE prompt), the full 450-frame intro movie at a
flat 30 fps, and the title's loading artwork. The boot stops about 53 s after launch, in the first
in-world frames, which is past the menu and the intro. `main` is 127 commits behind
`integ/r267` and was not booted; work must start from `integ/r267`.

Not checked here: audio (nobody listened), and whether the landing screen is missing text (see
blocker 6).

## What this project is

- A native PC runtime for the PS5 retail build of the title (PPSA38500, package 1.002). The title's
  original ELF runs under the vendored KytyPS5 (`third_party/KytyPS5`, pinned `d3e3251`, patches in
  `tools/kyty/patches`).
- The renderer, GPU memory, streamed memory and its I/O, and input are replaced by Rust code
  (workspace in `crates/`, main cdylib `skylinevice-arena-host`, Vulkan + SDL3). Python installers
  in `tools/title-startup/installers` patch the title at named sites; the patch set is exported as
  a plan (`.svkp`) that Kyty applies at load.
- Rules and scope: `AGENTS.md`. Status log: `PROGRESS.md` (the `integ/r267` copy is current).

## Where to work

| Item | Value |
|---|---|
| Integration branch | `integ/r267`, worktree `D:/SkylineVice-wt/integ` (now `3ebbb308`) |
| `main` | `461e7a9d`, behind; another session keeps uncommitted edits in `D:/SkylineVice` |
| Shared build output | `D:/SkylineVice/target/wk-r57` (integrator only; workers use `D:/SkylineVice-wt/r197-u16lanes/target`) |
| `target/` and `_decomp/` in the integ worktree | junctions to the main tree: never `rm -rf` them |

An orchestrator session is live on `integ/r267`: it merged `r436/altout` and committed docs while
this report was being written. Coordinate with it before building or booting there.

## Commands

All from `D:/SkylineVice-wt/integ` in git-bash. `unset PYTHONPATH PYTHONHOME` first.

Build + attach + audit, no boot (last pass: `target/r435b-gate.txt`, 08:00 today; not rerun for
this report):

```bash
bash tools/boot/stage-gate.sh --label <name>
```

Full cycle (merge branches, gate, tests, plan export, 200 s unattended boot, summary):

```bash
SKYLINEVICE_NATIVE_JOBS=1 bash tools/boot/integrate-boot.sh <prefix> "<branches>" "<crate:filter ...>"
```

Boot an existing plan only (this is what was run today, verified working):

```bash
SKYLINEVICE_NATIVE_JOBS=1 BOOT_SECS=170 SHOT_AT=60 bash tools/boot/boot-only.sh <prefix> r435b
```

- Input is scripted (`tools/boot/input-advance-landing.txt`, presses Cross every 2 s from 6 s).
- Package default `G:/PS5DumpV1-002/EP1004-PPSA38500_00-GRANDTHEFTAUTO00-A0102-V0102.pkg`
  (`SKYLINEVICE_PKG` overrides).
- Output: `target/<prefix>.out` if redirected, `target/ps5-kyty-<prefix>.log` (Kyty, fault
  context), `.log.err` (our DLL), `target/<prefix>-frame.png` (title frame at `SHOT_AT`).
- Window pictures: `computer_use(action="capture", app="kyty_emulator", mode="vision")` while the
  process is alive.
- `SKYLINEVICE_NATIVE_JOBS=1` is required. Without it the boot stops earlier (blocker 2).
- Details: `docs/howto/boot-howto.md`. Boot gate rule: run
  `py -3.12 tools/census/boundary_coverage.py` and own the uncovered edges before a new boot
  (`AGENTS.md`, "Boot gate").

## Boot sequence as observed (plan r435b, native jobs on)

| Time after launch (approximate) | Stage | Evidence |
|---|---|---|
| under 20 s | Window and swapchain 1866x1050, title renders 3840x2160 | log lines 12, 17 |
| ~20 s | Landing screen: backdrop + CONTINUE | `1-landing.png`, `1b-landing-title-frame.png` |
| ~30-48 s | Intro Bink movie, 450 frames, 30 fps flat | `2-intro.png`, 450 `bink_frame_upload` lines |
| ~48 s | Loading artwork, ~28 fps | `3-loading.png` |
| ~48-51 s | World content loads (1141 native textures in one asset, ~400 effects served) | `.log.err` |
| 51 s | First world render jobs through the native frame graph; unowned job types skipped | `render-job prologue native` |
| ~53 s | **Stop**: access violation at ELF `05308D8F`, read of `0x1221C` | `diag-c5d8-nj.out` |

The stop is `cmp [ctx+0x1221C], cl` in `FinishRetailAlternateOutputRenderCallback` (`05308C40`),
where `ctx = [fs:0]-0x28` is the console renderer context, which is null by design
(`docs/design/renderer-context.md`). It reproduced identically in r435b and in today's boot.

## Blockers, by priority

1. **[general boot] UI-only frame callback `05308C40` runs stock on the null renderer context.**
   Owner exists: branch `r436/altout`, merged into `integ/r267` as `4c97b5f4`, not built, not
   booted. Code: `crates/skylinevice-arena-host/src/ui/startup_alternate_output.rs`,
   `abi/startup_frame_admission.rs`, installer
   `tools/title-startup/installers/ui/attach_ps5_alternate_output.py`. Open points from its
   handoff (`target/wk-r436-altout/handoff.md`): transient mode 0 after the handoff drain has no
   offscreen UI colour (named refusal at cut K2); a non-empty deferred quad bank (`06E38DB0`) has
   no native owner and is skipped with a log line. Next action: gate, run its Rust tests, boot once.

2. **[general boot] Without `SKYLINEVICE_NATIVE_JOBS=1` the first render job faults.** Stock
   per-job prologue in `FrameMarkerWorkerThreadEntry` writes `[ctx+0x49067]` at ELF `08BD2177`
   (today's first boot, `diag-c5d8.out`). The native dispatcher
   (`crates/sv-frame/src/frame_graph/jobs.rs`,
   `abi/startup_frame_graph_jobs_facade.rs`, cut `08BD1FE9 -> 08BD23B0`) is default-off.
   Trivial fix available: export the variable in `tools/boot/boot-only.sh`, or make it the
   default. Not changed here because the integration tree is in use by another session.

3. **[general boot] 2,414 uncovered game-core -> renderer call edges into 274 entry points.**
   Each can be the next null-context stop. Largest: `ReleaseRetailBufferRoot 00C95770` (847 sites),
   `ReleaseTextureBackingReference 00C87990` (337), `RecordResourceAccessBookkeeping 0023F890`
   (194), `BindWeatheringVariantRenderConfig 0633D990` (64), `002CDFE0` (63),
   `CreateRetailTextureBacking 01BCBCD0` (44), `PrepareGeometryMeshletDispatch 00312A10` (38).
   Classified statically in `docs/engine/boundary-coverage/` (`join.tsv`, 681 rows: cpu-replay 259,
   new-owner 187, existing-owner 113, stock-ok 75); two chunks (plumbing-a, state-targets) were
   still open. Next action per its README: fold covered rows into the tool, group the rest into
   disjoint worker tasks, integrate, rerun the census, boot once.

4. **[general boot] World render passes have no native output yet.** Jobs of types 11, 13, 14, 15,
   16, 30, 62, 64, 65 and colour picker 45 are skipped as unowned (log: `unowned render job
   skipped`); C25 reports `dispatched 0`. The boot can therefore pass blocker 1 and still show no
   3D picture. Specs: `docs/engine/native-renderer-spec/` (S5 job table, S6b pass catalogue).

5. **[general boot] Earlier intermittent stops, not reproduced today.** Title frame watchdog
   (`0847C55A` in r434b after repeated `frame begin refused: startup frame requires the initial
   epoch and output slot`; `08BD3A40` in r432b/r433s). The r434b refusal was addressed by
   `b45cb058`; the watchdog needs a 30 s frame stall to fire, so any new stall shows up this way.

6. **[startup menu] Landing screen content not compared with stock in this run.** Our window shows
   the backdrop and CONTINUE only. Earlier notes describe the stock screen as a "screen narration"
   prompt with 12 text draws. Whether text is missing or the prompt differs with the installed save
   is unknown. Check: `pwsh tools/boot/run-kyty.ps1 -Stock ...` and compare captures; reference
   `docs/engine/ps5-r94b-user-identity-and-prompt.md`.

7. **[intro] No blocker found.** 450 of 450 frames decoded, uploaded and shown. Audio during the
   movie was not verified in this run (it was confirmed in r188 on 2026-12-08).

8. **[menu, later] There is no stock reference past the loading artwork.** Unmodified Kyty dies on
   the title watchdog there, so anything after loading (pause menu, in-game UI) has only static
   analysis as reference.

## Notes for the next worker

- Kanban worktrees are created from `main`, which cannot reproduce any of this. Base work on
  `integ/r267`.
- A boot that ends by timeout returns exit 127 from the launcher; judge it by the log.
- Leftover `kyty_emulator` processes: `pwsh tools/boot/reap-kyty-zombies.ps1`. None were left by
  today's runs.
