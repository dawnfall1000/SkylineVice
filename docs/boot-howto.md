# Boot how-to

Boot scripts live under `tools/boot/` (a parallel worker is moving the remaining ones out of `target/`; treat `tools/boot/` as the location). Stage and cycle outputs stay under `target/`.

## Order of work

1. Offline attach and gates (no boot): `NO_BOOT=1 bash <stage>/cycle.sh <label>` runs build, attach, audit and loader gates and ends with `gates passed, boot skipped`. Inspect `cycles/<label>/{head.txt,audit.log,loader.log}` for the exact SHA, zero byte mismatches and no unresolved armed imports. `NO_BOOT` exits before `map_gate`; run `tools/census/map_gate.py` separately.
2. Menu boot: `pwsh -NoProfile -File tools/boot/r53-w1-boot.ps1 -Worktree <tree> -Stage <stage> -ProfilesDir <profiles> -Prefix <label> -Only menu`. The `menu` profile composes the cold1 reads with menu fragments `a1,a3,a4,a8,a10,n5` (`tools/boot/r56-menu-*.json`, `r53_w1_profiles.py`, verifier `r53_w1_verify.py`). `-PrepareOnly` generates and loader-verifies the profiles without booting. The script refuses to start while a `retail.exe` or `cdb.exe` runs.
3. Watchdog in a second shell: `py -3.12 -B tools/boot/boot_watchdog.py --batch <label>-menu --stall 75 --kill`. It binds to the real title process, not the preflight. Omit `--kill` for discovery boots.
4. Discovery boot: add `SKYLINEVICE_NULL_SINK=1` (and optionally `SKYLINEVICE_AGC_SINK=<tsv>`) to the environment. See [discovery boots](discovery-boots.md).
5. Coverage boot for indirect-target resolution: `tools/title-startup/coverage-capture.ps1` then `coverage_resolve.py`.

Boot once per integrated batch. Workers do not run boots or tests.

## Environment switches

| Variable | Effect |
|---|---|
| `SKYLINEVICE_WINDOW=windowed\|borderless` | Windowed (decorated, resizable; the title renders offscreen at its extent and the frame is blitted to the window with aspect-preserving letterbox) or the old full-extent borderless path. `borderless` is the fallback if windowed misbehaves. |
| `SKYLINEVICE_WINDOW_SIZE=WxH` | Window size override. Default: largest 16:9 rectangle with each side at most half the work area (3840x2160 gives 1920x1080). |
| `SKYLINEVICE_STDERR_RELAY=0` | Disable the stderr relay. By default (`abi/startup_stderr_relay.rs`) the process stderr handle is replaced by a pipe drained into memory, and a writer thread does the slow writes to the real handle. Reason: boot r66c stalled 39 s in `NtWriteFile` on stderr, which stopped the frame-end clock and tripped the title's own 30 s hang watchdog (`0847C55A`). Memory is capped (256 MiB); drops are reported in-band. |
| `SKYLINEVICE_HEARTBEAT_WITNESS=<seconds>` | Off by default (12 s if set empty-valued). If the frame-end clock `0E0E75D0` has not advanced for that long, log the last native frame end and write one minidump with all thread stacks, to name the stall before the 30 s kill. `SKYLINEVICE_HEARTBEAT_DUMP_DIR` selects the dump directory; `SKYLINEVICE_HEARTBEAT_PAUSE=1` additionally holds the engine pause bracket (diagnostic only). |
| `SKYLINEVICE_NULL_SINK`, `SKYLINEVICE_AGC_SINK` | Discovery only. |
| `SKYLINEVICE_CAPTURE_TITLE_PNG`, `_TRIGGER_FILE` | Title-extent frame capture (still title extent in windowed mode). |

Windowed-mode log lines to look for: `SkylineVice windowed output: window WxH ...`, `SkylineVice window swapchain WxH ...`. Handoff: `target/wk-r71-windowed/handoff.md` (not yet witnessed in a boot at time of writing).
