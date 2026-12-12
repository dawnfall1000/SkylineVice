# Discovery boots

> Status on the Kyty base: not the normal flow. The tooling below is AnyPS5-era (a cdb survey script on a relinked PE). Today a boot that must pass an unimplemented console operation is investigated with svtrace probes and the "Let the game's code run" rule (log once, stock continues); see [boot-howto.md](boot-howto.md) and [kyty-trace.md](kyty-trace.md). `run-kyty.ps1 -Survey/-Discovery` still exists but is optional and not exercised in the current cycle.

Purpose (unchanged): boot the title to presentation without stopping at every unimplemented console operation, then trace which producers the title actually reaches. A discovery boot is a survey tool. It never replaces a native owner, and nothing it sinks or stubs counts as coverage. Normal boots keep the strict stop behavior.

Sources: `tools/boot/ps5-survey.js`, `tools/boot/ps5-survey-run.ps1` (cdb), `crates/skylinevice-arena-host/src/abi/startup_null_sink.rs`.

## Switches

| Switch | Effect |
|---|---|
| `SKYLINEVICE_NULL_SINK=1` | Arms the DLL's vectored handler and reporter thread and exports `SKYLINEVICE_NULL_SINK_ENABLED=1`. The launcher then forces survey discovery mode. |
| `SKYLINEVICE_AGC_SINK=<tsv>` | Seeds `sink=yes` cells at DLL init (works without debugger sinks). Cells are hex with or without `0x`; `align` defaults to 8 and must be a power of two; rows aligned above 64 KiB are skipped. The device-state census used for it (`InitializeAgcDeviceState`, ELF `08517CA0-0851D9A5`) lived under `target/` and is not in the repository. |
| `ps5-survey-run.ps1` | When `SKYLINEVICE_NULL_SINK=1`, injects `dx @$ps5SurveyDiscovery()` right after `.scriptload ps5-survey.js`. |

## What discovery mode changes

- **Null sink (debugger side).** A first-chance read/write AV with fault below `nullLimit` whose single unscaled base register is 0 is traced back to the producing load (`mov r64,[rip+disp]` global, or `mov r64,[r2+disp]` field). If the cell is 0, the survey allocates a 1 MiB block, stores it in the cell, sets the register and resumes at the same IP (`SURVEY_NULL_SINK`). After 256 blocks or for any other shape it falls back to the normal logic.
- **Touch tracing (DLL side).** Registered blocks and seeded cells are guarded with `PAGE_GUARD`; each distinct (range, RIP) is logged once as `SkylineVice null sink touch: cell ... read at ELF ...`.
- **Stub returns.** For terminal UD2, execute-AV, undecodable-AV and unsupported stops, and for null-pointer AVs the sink cannot back, the survey returns from the current function with `rax=0` (`SURVEY_STUB_RETURN`), so every stub is an addressed TODO.
- **Raised caps and stalls.** Event cap 300 becomes 100000, the distinct-site AV streak cap 1000; a stall logs `SURVEY_STALL_CONTINUE` and the title resumes.

## How to use the output

1. Boot with `SKYLINEVICE_NULL_SINK=1` until the title presents frames.
2. Collect `SURVEY_NULL_SINK`, `SURVEY_STUB_RETURN`, `SURVEY_STALL_CONTINUE` and `null sink touch` lines; each names an engine site that needs a real producer or reader.
3. Use [Zword](zword.md) to check the original branch and walk each site back to its engine-side producer (AGENTS.md, "Map first") and implement the native owner, following [renderer-cut-rework.md](../design/renderer-cut-rework.md): one owner per primitive for every caller. Then rerun without the sink and confirm the site no longer fires.

Limits: kernel-mode touches of guarded pages fail with `STATUS_GUARD_PAGE_VIOLATION`; symbol resolution needs the DLL exports visible to cdb; the linear producer walk ignores jump targets between producer and fault.
