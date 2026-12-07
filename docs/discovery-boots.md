# Discovery boots

Purpose: boot the title to presentation without stopping at every unimplemented console operation, then trace which producers the title actually reaches. A discovery boot is a survey tool. It never replaces a native owner, and nothing it sinks or stubs counts as coverage. Normal boots keep the strict stop behavior.

Sources: `tools/title-startup/ps5-survey.js`, `tools/title-startup/ps5-survey-run.ps1`, `crates/skylinevice-arena-host/src/abi/startup_null_sink.rs`; worker handoffs `target/wk-r68-nullsink/handoff.md` and `target/wk-r68-agcsink/handoff.md`.

## Switches

| Switch | Effect |
|---|---|
| `SKYLINEVICE_NULL_SINK=1` | Arms the DLL's vectored handler and reporter thread and exports `SKYLINEVICE_NULL_SINK_ENABLED=1`. The launcher then forces survey discovery mode. |
| `SKYLINEVICE_AGC_SINK=<tsv>` | Seeds `sink=yes` cells at DLL init (works on its own, without debugger sinks). Census: `target/wk-r68-agcsink/agc-cells.tsv` (device-state cells of `InitializeAgcDeviceState`, ELF `08517CA0-0851D9A5`). Seeds `0E3BF120` (0x180), `0E3BF138` (0x88) and `0E3BEE18` (0x700, GPU label banks: the sink only lets startup continue and logs readers, nothing produces the labels). Cells are hex with or without `0x`; `align` defaults to 8 and must be a power of two; rows aligned above 64 KiB are skipped. |
| `ps5-survey-run.ps1` | When `SKYLINEVICE_NULL_SINK=1`, injects `dx @$ps5SurveyDiscovery()` right after `.scriptload ps5-survey.js`, so discovery mode does not depend on resolving a DLL symbol. |

## What discovery mode changes

- **Null sink (debugger side).** A first-chance read/write AV with fault below `nullLimit` whose single unscaled base register is 0 is traced back to the producing load (`mov r64,[rip+disp]` global, or `mov r64,[r2+disp]` field). If the cell is 0, the survey allocates a 1 MiB block (`.dvalloc`), stores it in the cell, sets the register and resumes at the same IP (`SURVEY_NULL_SINK`; `SURVEY_NULL_SINK_REUSE` when another thread won the race). After 256 blocks or for any other shape it falls back to the normal logic.
- **Touch tracing (DLL side).** Registered blocks and seeded cells are guarded with `PAGE_GUARD`. The vectored handler logs each distinct (range, RIP) once as `SkylineVice null sink touch: cell ... read at ELF ...` and continues. The reporter thread re-arms guards about once per second. Debugger ABI exports: `SKYLINEVICE_NULL_SINK_ENABLED` and `SKYLINEVICE_NULL_SINKS` (count plus 256 entries of `{cell, base, len, site_elf, kind}`).
- **RPCS3-style stub returns.** For terminal UD2, execute-AV, undecodable-AV and unsupported stops, and for null-pointer AVs the sink cannot back (pointer from a call result or computation), the survey returns from the current function with `rax=0`, restoring the caller's frame (`leave` of the `rbp` frame). Each site is logged once as `SURVEY_STUB_RETURN`, so every stub is an addressed TODO.
- **Raised caps.** Event cap 300 becomes 100000 and the distinct-site AV streak cap rises to 1000, so the title stays alive to draw later frames.
- **Stall handling.** A stall logs `SURVEY_STALL_CONTINUE` with the waiting IP and the title resumes. The launcher re-arms its idle timer on that line. The watchdog runs without `--kill` in discovery boots, so it reports but does not end the title.

## How to use the output

1. Boot with `SKYLINEVICE_NULL_SINK=1` (optionally with `SKYLINEVICE_AGC_SINK`) until the title presents frames.
2. Collect `SURVEY_NULL_SINK`, `SURVEY_STUB_RETURN`, `SURVEY_STALL_CONTINUE` and `null sink touch` lines. Each names an engine site that needs a real producer or a real reader.
3. Walk each site back to its engine-side producer (see AGENTS.md, "Map first") and implement the native owner. Then rerun without the sink and confirm the site no longer fires.

Limits: kernel-mode touches of guarded pages fail with `STATUS_GUARD_PAGE_VIOLATION` instead of raising an exception. Symbol resolution needs the DLL exports visible to cdb. The linear producer walk ignores jump targets between producer and fault. Verified offline only (unit tests, mock-CDB test), then used in boots r68 onward.
