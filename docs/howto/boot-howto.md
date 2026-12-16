# Boot how-to (Kyty base)

The title runs as the original ELF under the vendored KytyPS5 (`third_party/KytyPS5` + `tools/kyty/patches`). The Rust arena DLL is attached through a plan exported from the attached stock PE. Boots are unattended: input comes from `SV_INPUT_SCRIPT`, evidence from logs, a window PNG and svtrace probes. Who boots: the orchestrator, once per integrated batch. Workers do not build the shared tree, run tests or boot.

## Inspect a tree caster batch

With `SKYLINEVICE_GPU_BREADCRUMBS=1`, the caster recorder normally copies
one packet per suspect stage in each batch. Add
`SKYLINEVICE_DIAG_TREE_PACKETS=all` to capture buffers for every packet
using 0-6682 or 1-6423. Match the zero-based draw index and material to
the indirect rows in the same batch. Copies precede rendering. Readback
storage is bounded and older entries can be evicted. Leave this option
off for performance measurements.

City90 frame 438 completed marker 161. Readback 162 recorded two indirect
rows with five and six groups. Copies reached 185 before marker 186 failed
to complete. The default capture included material 1088294F2C0 and omitted
1088294F300. This bounds the incomplete batch without identifying which
draw or instruction lost the device.

## Pause on skipped world draws

Normal boots log omissions and continue. To inspect a live skip, set
`SV_DRAW_BREAK` to a case-sensitive substring such as `range54 proxy`,
`method=638a010`, `MV-07 pass`, or `job65 depth skipped`. Use `*` for all
instrumented sites. Run the normal staged plan with a fresh prefix in
PowerShell 7.4 or newer. For example, with an already verified plan named
`world` and its normal environment set, run

```powershell
$env:SV_DRAW_BREAK = 'range54 proxy'
$env:SV_DRAW_BREAK_SECONDS = '45'
$env:BOOT_SECS = '320'
& 'C:/Program Files/Git/bin/bash.exe' tools/boot/boot-only.sh inspect01 world
Remove-Item Env:SV_DRAW_BREAK, Env:SV_DRAW_BREAK_SECONDS
```

From another PowerShell terminal in the repo, run the commands individually.
Use the ticket printed by each wait in place of the example value.

```powershell
pwsh tools/boot/draw-break.ps1 -Prefix inspect01 -Action wait -TimeoutSeconds 180
pwsh tools/boot/draw-break.ps1 -Prefix inspect01 -Action status
pwsh tools/boot/draw-break.ps1 -Prefix inspect01 -Action step -Ticket 1234-1
pwsh tools/boot/draw-break.ps1 -Prefix inspect01 -Action wait
pwsh tools/boot/draw-break.ps1 -Prefix inspect01 -Action continue -Ticket 1234-2
```

Step resumes to the next distinct matching omission. Continue disarms
the session. The drawing worker waits at the omission while its stack is
live. Other threads, watchdogs and the launcher timeout keep running.
The default 30-second pause limit is clamped to 1 through 300 seconds.
A timeout or control I/O failure disarms further pauses. The observations
are rate limited to the first occurrence of up to 64 keys per site. Details
and acknowledgements live in `target/draw-breaks/<prefix>/<session>/`.
The controller signals a single live ticket. It cannot change a failed job
to success, retry GPU commands, reload code or restart an exited process.

## Inputs

| Input | Where | Note |
|---|---|---|
| Unwrapped retail ELF | `_decomp/ps5-retail/eboot.elf` | sha256 `8864ed04...`; the 1.002 package eboot equals it apart from the SELF magic |
| Stock converted PE | `target/ps5-boot-current/retail.exe` | attach input only; regenerated with AnyPS5, see [executing base](../design/executing-base.md) |
| Title package or dump | `SKYLINEVICE_PKG` (a `.pkg`), or `SKYLINEVICE_DUMP` | the two boot scripts still carry a machine-specific default package path; set the variable |
| Kyty build | `tools/kyty/build-kyty.ps1` | rebuild after any change to `tools/kyty/bridge` or the patch stack |
| Toolchain | `py -3.12`, `pwsh`, cargo (MSVC), LLVM `llvm-readobj` | `stage-gate.sh` finds `llvm-readobj` on `PATH` or in the WinGet LLVM-MinGW package, or take `LLVM_READOBJ` |

Set `CARGO_TARGET_DIR` explicitly for every build and boot of a batch; the scripts default to `target/wk-r57`, a round name, not a policy. Run the scripts from the tree you want to boot: they resolve `ROOT` from their own location.

## One integration cycle

```bash
bash tools/boot/integrate-boot.sh <prefix> ["branch1 branch2"] ["crate:filter ..."]
```

It merges the named branches into the current branch, runs the stage gate, runs `cargo test --locked --release -p <crate> --lib <filter>` for each named filter (none by default), copies the arena DLL to `target/kyty-plan/<prefix>-arena.dll`, exports the plan `target/kyty-plan/<prefix>.svkp` with `tools/kyty/export_kyty_plan.py` (a first pass collects the unmapped `.svtext` references, a second pass accepts them), then hands over to `boot-only.sh`. Env: `BOOT_SECS` (200), `SHOT_AT` (190, seconds until the PNG trigger), `SKIP_BOOT=1` (stop after the plan), `SKYLINEVICE_PKG`, `CARGO_TARGET_DIR`, `SV_INPUT_SCRIPT` (default `tools/boot/input-advance-landing.txt`, advances the landing screen).

Logs: `target/<prefix>-gate.txt`, `target/<prefix>-plan.log`, `target/<prefix>-run.txt`, `target/ps5-kyty-<prefix>.log` (stdout) and `.log.err` (stderr, arena DLL output), `target/<prefix>-frame.png`.

## The steps separately

- **Gate** (no boot): `bash tools/boot/stage-gate.sh [--stage <dir>] --label <name>`. Builds `skylinevice-arena-host` (release), runs `attach_ps5_arena.py` on the stock PE, `tools/boot/stage_audit.py`, `llvm-readobj` on the staged PE and the DLL, and `tools/boot/check_loader.py <stage>`. Ends with `gates passed, boot skipped`; per-cycle logs in `<stage>/cycles/<label>/` (default stage `target/stage`). It runs no tests.
- **Boot only**: `bash tools/boot/boot-only.sh <prefix> [<plan-name>]` boots `target/kyty-plan/<plan-name>.svkp` with `<plan-name>-arena.dll` through `tools/boot/run-kyty.ps1` and prints a summary (bink frame count, refusals, last SkylineVice lines, host fault, thunk lookup, PNG). Extra env: `TRACE_DIR` + `TRACE_PROBES` switch svtrace probes on.
- **Launch directly**: `pwsh -NoProfile -File tools/boot/run-kyty.ps1 -Prefix <p> -Plan <svkp> -Arena <dll> -Pkg <pkg> -Elf _decomp/ps5-retail/eboot.elf [-TimeoutSeconds N] [-DryRun] [-Stock] [-Trace <dir> ...]`. `-Stock` runs plain Kyty with its own renderer: the ground-truth reference.
- **Probes**: svtrace on stock Kyty and on our build, see [kyty-trace.md](kyty-trace.md).
- **Startup-flow check**: `BOOT_SECS=70 SHOT_AT=10 bash tools/boot/flow-check.sh <prefix> <plan-name>` wraps `boot-only.sh` with the audio peak sampler (`tools/boot/audio-peak.ps1`), a 0.4 s progress log (intro frames uploaded, stderr lines) and a non-invasive cdb thread dump when the log stands still for `STALL_MS` (10 s) before the intro has finished. It prints intro frames and audio peak per second: a healthy intro is 450 frames in 15 s with sound for about 13 s, silence on the landing screen before it, loading music after it. Run one boot at a time with no build next to it (a parallel build drops the intro to 15-20 fps; the sampler follows the process name). With `SV_INPUT_SCRIPT=tools/boot/input-landing-check.txt` the landing screen is quiet for 40 s, so one thread dump there is expected.
- **Frame evidence**: `SKYLINEVICE_CAPTURE_TITLE_PNG` and `_TRIGGER_FILE` (boot-only sets both); `tools/boot/capture-window.ps1` screenshots the SDL3 window; [capture harness](vulkan-capture-harness.md).
- **Verify a boot log**: `py -3.12 -B tools/boot/verify_startup_return.py <log>` (exit 0 only when the startup group drained after row189 success, before any skip or stop).

## Reading a stop

1. `boot-only.sh` summary: refusals (`refus`/`rejected` lines), the last `SkylineVice` lines, and `Unhandled host exception ... pc=0x...` with the guest fault context.
   The world draw report reads the full stderr lines, including slot outcomes beyond the short refusal excerpt. Run `py -3.12 -B tools/boot/world_draw_report.py target/ps5-kyty-<prefix>.log.err` with one or more logs to compare missing and resolved fields, geometry snapshots, logged material skips and distinct recorded effect/pass pairs. Check the original line for the initial error and the engine continuation. Recorded pairs alone establish neither GPU completion nor presentation.
2. Host pc inside our thunk section: `py -3.12 tools/boot/thunk-at.py <pc>` names the surrounding jumps (it reads `target/stage/retail.exe`; run from the repo root).
3. Map the guest PC to its original ELF VA. Use [Zword](zword.md) to look up the site, decompile the containing entry and check the original bytes against the installed cut. Resolve gaps via [pooled IDA queries](../../tools/ida/query/README.md). Queue new names and probe the site with svtrace on stock and on our build.
4. A dead `kyty_emulator` left holding a lock: `pwsh tools/boot/reap-kyty-zombies.ps1`.

## Environment switches

| Variable | Effect |
|---|---|
| `SV_INPUT_SCRIPT=<file>` | Scripted native input for unattended boots. |
| `SKYLINEVICE_NATIVE_JOBS=1` | Render jobs go through the native frame-graph dispatcher. `boot-only.sh` sets it by default (the stock per-job prologue faults at ELF `08BD2177` on the absent console context); `0` or `observe` overrides. |
| `SV_INPUT_SCRIPT=tools/boot/input-landing-check.txt` | Holds the landing screen for 42 s (Square at 34 s), then advances with Cross: use it to capture the landing screen and to check that it waits for input. |
| `SKYLINEVICE_WINDOW=windowed\|borderless` | Windowed (decorated, resizable; the title renders offscreen at its extent and the frame is blitted to the window with aspect-preserving letterbox) or the old full-extent borderless path. `boot-only.sh` sets `windowed`. |
| `SKYLINEVICE_WINDOW_SIZE=WxH` | Window size override. Default: largest 16:9 rectangle with each side at most half the work area. |
| `SKYLINEVICE_STDERR_RELAY=0` | Disable the stderr relay (`abi/startup_stderr_relay.rs`): by default stderr goes into a pipe drained in memory (cap 256 MiB, drops reported in-band) so a slow console cannot stall the frame-end clock and trip the title's 30 s watchdog (`0847C55A`). |
| `SKYLINEVICE_HEARTBEAT_WITNESS=<seconds>` | Off by default (12 s if set empty-valued). If the frame-end clock `0E0E75D0` has not advanced for that long, log the last native frame end, world CPU epochs, frame command milestones and cached completion ledger and write one minidump with all thread stacks. `SKYLINEVICE_HEARTBEAT_DUMP_DIR` selects the directory. Set `SKYLINEVICE_HEARTBEAT_DUMP=0` for reports without an in-process dump. Prefer this during shader warmup. City121 stopped inside the dump writer with heap users suspended. |
| `SKYLINEVICE_HEARTBEAT_STACKS=1` | On a plain Kyty launch with the witness enabled, run CDB in noninvasive, nonsuspending mode after a dump. Up to four local captures per launch. |
| `SKYLINEVICE_DEBUG_VIEW=scene` | Diagnostic only. Blit the raw BF1A3A0 scene colour onto the primary before presentation. The window and title PNG show the result without tone mapping. Check the log for `debug view scene` and the matching PNG submission. An absent, untracked or unsupported source leaves the primary unchanged. This bypasses normal composition and cannot verify gameplay presentation. Unset the variable for the normal path. |
| `SKYLINEVICE_CAPTURE_TITLE_PNG`, `_TRIGGER_FILE` | Title-extent frame capture (`SHOT_AT` seconds after the script starts). Both must be fresh absolute paths. The frame thread only waits for the frame fence; readback, encoding and the file write run on the `sv-title-png` thread, so the `saved title PNG` line can follow the `recorded` line by a second or two and a capture in the last moments of a boot may be lost. |
| `SKYLINEVICE_NULL_SINK`, `SKYLINEVICE_AGC_SINK` | Discovery only, see [discovery boots](discovery-boots.md). |

Window log lines to look for: `SkylineVice windowed output: window WxH ...`, `SkylineVice window swapchain WxH ...`.

## Not part of this flow

DynamoRIO, TTD and `tools/boot/coverage-capture.ps1`/`run-menu-batch.ps1` (cdb boots of an AnyPS5 stage) are not used: DynamoRIO must never be run on this machine, and observed edges now come from svtrace probes and the unattended Kyty boot. `tools/boot/r53-w1-boot.ps1` and the `r25`/`r5x` cdb witnesses belong to the AnyPS5 stage and are history.

## Verifying multi-scene RT submissions

Set `SKYLINEVICE_DIAG_RT_RECEIPTS=1` for one boot. Run
`py -3.12 -B tools/boot/rt_receipts.py target/ps5-kyty-city15.log.err`
with that boot's stderr log. Keep separate processes in separate files because owner and serial numbers restart.

The report pairs each submission with a later retirement using scene, serial, frame owner, epoch, slot and generation. A multi-scene frame must have at least two distinct submitted scenes and matching retirements for every parsed submission. Check incomplete records, duplicates, pending submissions and unmatched retirements before interpreting the count. Interrupted writes cannot establish completion. The report cannot infer an entirely missing scene or demonstrate that a shader consumed the structures.

City15 retired scenes 0 and 1 together at epochs 1514 and 1515. Two interrupted submission lines at the stop prevent a complete accounting of the final frame. The 3840 × 2160 capture at epoch 1444 was black and preceded both verified multi-scene frames.

## Numbered primary captures

Set `SKYLINEVICE_CAPTURE_TITLE_PNG_COUNT=4` before boot for four independent requests. The default is one. The renderer accepts 1 through 16 and requires all trigger and output paths to be absent on startup. Use a fresh run prefix. With prefix city19, the first trigger is `target/city19-frame.trigger` and the next is `target/city19-frame.2.trigger`. Each subsequent number precedes the final extension, including on the PNG. The launcher's SHOT_AT timer still creates only the first trigger.

Create each trigger with a short printable ASCII label after the desired checkpoint. Each request is claimed once in numerical order, including failed attempts. Wait for the saved PNG message and match its submission epoch with the world presentation trace. Keep captures local.

### Reading a stalled world frame

Set `SKYLINEVICE_HEARTBEAT_WITNESS=6` and point
`SKYLINEVICE_HEARTBEAT_DUMP_DIR` at an existing local directory for the
run. Leave `SKYLINEVICE_HEARTBEAT_PAUSE` off to preserve the normal timeout.
Keep the matching arena DLL and PDB with the dump for local stack decoding.
The one-time world present log only identifies the first present per route.

* Compare the last heartbeat epoch with the world CPU epochs. A submit
  return includes error returns. A receipt requires a validated present.
  A successful CPU tail follows pacing, advance and deferred releases.
  A zero means the witness has not observed that boundary.
* Command records show event order followed by owner, slot and generation.
  A segment reuses the frame key. Compare event order for repeated segments.
  Queue acceptance, fence completion and slot release are distinct. A busy
  snapshot or lost events limit what can be inferred.
* The completion ledger reports the cached counter frontier by lane.
  GPU counters can be ahead of that cache. The witness never refreshes
  timelines or releases owners. A busy ledger is not evidence of GPU delay.

The three samples are independent. Compare repeated reports with thread
stacks before attributing the stall to a specific wait. Minidumps may contain
private process data and stay local.

Kyty runs guest threads on custom stacks. A normal minidump can contain
their register contexts with a zero-length stack. In this case enable
`SKYLINEVICE_HEARTBEAT_STACKS=1` before the plain launch and include the
matching PDB directory in `_NT_SYMBOL_PATH`. The runner invokes CDB with
`-pvr` against its own child and writes
`target/ps5-kyty-<prefix>.log.heartbeat-<n>.txt` and a separate error log.
The launch timeout still applies. These stacks are sampled after the dump
while the title runs. Correlate thread IDs, CPU epochs and repeated reports.
A sample can race recovery or process exit. Wait for debugger output to
finish before reading the result. Keep stack logs and dumps local.
