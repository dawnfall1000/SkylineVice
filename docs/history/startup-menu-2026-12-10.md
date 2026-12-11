# Startup menu check, 2026-12-10 (kanban t_0e11015a)

Tree: `integ/r267` at `3ebbb308` (includes `r436/altout`). Plan `t0e11a`. Evidence in
`target/t0e11-shots/` and `target/ps5-kyty-t0e11{a,b,s}.log(.err)` (gitignored).

## What was run

| Step | Command | Result |
|---|---|---|
| Boundary census | `py -3.12 tools/census/boundary_coverage.py` | 2,414 uncovered edges, unchanged; none on the path to the landing screen (it runs) |
| Gate | `bash tools/boot/integrate-boot.sh t0e11a "" "startup_frame_admission startup_alternate_output native_renderer_context"` | build ok, attach ok, 0 unresolved imports; tests 4 + 5 + 14 passed |
| Installer tests | `tests/ui/test_ps5_alternate_output.py`, `tests/sched/test_ps5_renderer_context_cuts.py` | pass |
| Boot a (default input) | part of the line above, `BOOT_SECS=170` | landing, intro 450/450 frames, loading, first in-world frames; ends ~90 s at the title watchdog `0847C55A` |
| Boot b (landing check) | `SV_INPUT_SCRIPT=tools/boot/input-landing-check.txt BOOT_SECS=70 SHOT_AT=30 bash tools/boot/boot-only.sh t0e11b t0e11a` | landing screen held until Cross at 42 s, then the intro started |
| Stock reference | `pwsh tools/boot/run-kyty.ps1 -Prefix t0e11s -Stock ...`, window capture at 95 s | landing screen with CONTINUE only |

## Findings

- The first screen (dark backdrop, `CONTINUE (X)`) is drawn at a flat 30 fps and matches unmodified
  Kyty with today's save data. The `SCREEN NARRATION (OFF)` item seen in the stock capture of
  2026-12-07 (`target/svtrace-stock2`) is absent in stock too now, so its absence is not a
  renderer defect. Which piece of state removed it (the save set installed on 2026-12-08 is the
  candidate) was not established.
- Input: the screen does not advance by itself (42 s without Cross), and advances on Cross. Square
  at 34 s had no visible effect, as expected with no narration item. The screen has no other
  navigation.
- `SKYLINEVICE_NATIVE_JOBS=1` is now the default in `tools/boot/boot-only.sh`.
- The `05308C40` stop (alternate-output callback on the null renderer context) is gone: the
  `r436/altout` owner ran (`observed alternate output selection`, `post-HDR UI records: bank 1: 12
  records, 4 drawn`).

## Open after this check (outside the startup menu)

- After the loading artwork the window is black at ~30 fps and the boot ends about 90 s after
  launch at the title watchdog `0847C55A`. Log: 39 `lease double release` observations at
  `002F2630`, 52 `unowned render job skipped`. Not diagnosed here.
- Audio was not listened to.
- One window capture during boot b returned 0x0 twice (capture tool, process alive); the title
  frame PNG of the same moment is the landing evidence for that boot.
