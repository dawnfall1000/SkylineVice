# Startup flow end to end, 2026-12-10 (kanban t_f0e8b7e2)

Tree: `integ/r267`. Plans `e2e1` (fresh build of `37aaf9b1`) and `e2eb` (same plus the title PNG
fix below). Evidence in `target/e2e*` and `target/ps5-kyty-e2e*.log(.err)` (gitignored).

## Result

Order on every boot that was not disturbed by the capture defect below: black startup frames,
landing screen (`CONTINUE (X)`, silent, waits for input), Cross, intro movie (450 frames in
15-18 s, sound for about 13 s), loading artwork with loading music. The movie cannot be skipped
(cross, circle, options, triangle, square every 2 s: still 450 frames in 15 s). No audio overlap:
the peak meter is 0 on the landing screen, falls to 0 between the movie and the loading music.

| Boot | Plan | Input | `SHOT_AT` | Observed |
|---|---|---|---|---|
| e2e1 | e2e1 | default | 22 | flow complete, but picture and sound froze about 16 s inside the intro (capture defect); no fault in 110 s |
| e2e2 | e2e1 | default | 14 | frozen from 13 s, ended at 43 s on the title watchdog `0847C55A` (capture defect) |
| e2e3, e2e4 | e2e1 | default | 10 | about 10 s freeze before the landing screen (capture defect), then flow complete |
| e2e5 | e2e1 | default | capture disabled | flow complete; intro at 15 fps under a parallel build by another task |
| e2e6, e2e7, e2e8 | e2e1 | default | 10 | frozen at the capture, ended about 30 s later at `08ADAB70` (title watchdog path) |
| e2e9 | e2e1 | default | 10 | frozen at the capture until the 45 s timeout; thread dump taken |
| e2ebA | e2eb | default | 10 | flow complete, capture saved at once; ended at 50 s on the ped sampler trap (below) |
| e2ebB | e2eb | default | 26 | flow complete, intro frame captured; ended at about 68 s on the same trap |
| e2ebC | e2eb | `input-landing-check.txt` | 30 | landing screen held 47 s in silence, Cross started the intro, loading followed; no fault in 75 s |
| e2ebD | e2eb | skip probe (five buttons) | 20 | intro not skipped (450 frames, 15 s), loading followed; no fault in 60 s |

Gate for both plans: `stage-gate.sh` passed (build, attach, audits, loader); tests
`startup_title_png` 2, `startup_frame_admission` 4, `startup_alternate_output` 5,
`native_renderer_context` 14, `startup_bink` 3: all passed.

## Fix: title PNG capture froze the title

`SKYLINEVICE_CAPTURE_TITLE_PNG` (what `SHOT_AT` triggers) did its readback on the frame thread.
The readback buffer took the last host-visible memory type, which on this GPU is device-local
(mapped video memory), and the conversion loop read that mapping byte by byte: 10 s to more than
30 s for one 3840x2160 frame. The frame-end clock stood still for that time; past 30 s the title's
own watchdog ended the boot. Thread dump of the frozen frame thread: `Pending::finish+0x3f5` under
`submit_and_present_primary` (`target/e2e9-stall.txt`).

Change (`crates/skylinevice-arena-host/src/abi/startup_title_png.rs`): the buffer prefers
host-cached system memory, the mapping is copied out in one block, and readback, PNG encoding and
the file write run on a thread of their own. After it: `saved title PNG` follows `recorded` at
once in four of four boots. A hitch of about 2 s in picture and sound remained around the capture
in e2ebB (cause not measured); captures are a diagnostic, a normal boot takes none.

Earlier boots that took a capture while the title was running (`SHOT_AT` below `BOOT_SECS`) were
affected by this; a watchdog stop shortly after a capture in an old log is this defect.

## Known issues after this check

1. In-world, outside the startup flow: with plan `e2eb` two of four boots ended 20-40 s after
   the intro at host pc `0x90FF7D40F`, the reject arm of the ped sampler reader thunk
   (`attach_ps5_row180_ped_sampler_readers.py`, replay target ELF `0636BC61`): a stock material
   packer read a sampler field (receiver `0x1017433aa0` + `0x38`) of a receiver that holds native
   ped samplers. Reproduce: `BOOT_SECS=75 SHOT_AT=10 bash tools/boot/flow-check.sh x e2eb`. The
   reader needs a native owner; not diagnosed further here. The four boots of plan `e2e1` that
   ran past loading did not reach it in 75-110 s; the earlier end on the watchdog `0847C55A` at
   about 90 s (boot t0e11a) was not seen again in these windows.
2. About 2 s hitch around a title PNG capture (see above).
3. Sound was measured with the session peak meter only. Nobody listened: right track and lip
   sync are not verified.
4. Frame pacing under load: with another task compiling, the intro ran at 15-22 fps and the
   window overlay showed an uneven frame-time graph. Boots without a build next to them played the 450 frames in 15-18 s.
5. Window captures by app name returned 0x0 several times while the process was alive; capture by
   pid and window id (from `list_windows`) worked.
6. The landing screen offers only Cross, so no other menu navigation exists to test.

## Commands

```bash
cd D:/SkylineVice-wt/integ
SKIP_BOOT=1 bash tools/boot/integrate-boot.sh <plan> "" "startup_title_png startup_frame_admission startup_alternate_output native_renderer_context startup_bink"
BOOT_SECS=75 SHOT_AT=26 bash tools/boot/flow-check.sh <prefix> <plan>                      # play through
SV_INPUT_SCRIPT=$PWD/tools/boot/input-landing-check.txt BOOT_SECS=75 SHOT_AT=30 bash tools/boot/flow-check.sh <prefix> <plan>   # landing waits for input
SV_INPUT_SCRIPT=$PWD/tools/boot/input-skip-probe.txt BOOT_SECS=60 SHOT_AT=20 bash tools/boot/flow-check.sh <prefix> <plan>      # skip attempt
```

"Clean build" here means every workspace crate rebuilt in the shared cargo directory
(`integrate-boot.sh` touches each `lib.rs`); an empty `CARGO_TARGET_DIR` cannot build `sdl3-sys`
on this machine.
