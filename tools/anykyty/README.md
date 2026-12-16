# AnyKyty reference runs

[AnyKyty](https://github.com/simnJS/AnyPS5/tree/AnyKyty) is AnyPS5's relinker and system libraries with the Kyty GPU core. It runs PPSA38500 1.002 in game on this machine (RTX 5080, 64 GB): the title draws its 3D world through its own console renderer, so it is the stock reference beyond the loading screen that plain Kyty never reached (it died on the title watchdog). SkylineVice uses it for evidence only: which renderer paths and console calls run in world, with counts, at the canonical ELF addresses. The product renderer stays at the engine boundary.

## Profiling slow reference frames

Apply patches 0003 through 0006 in order with `git apply` in the AnyKyty tree and rebuild with `build-win.cmd`. The reuse and replay diagnostics ran in city-ab1. The city-ab2 build includes the settings warning fix, label polling comparison and stamp failure counts.

For city-ab2 use `KYTY_AB=30:KYTY_FAST_LABEL_POLL`, `KYTY_AB_START=1460`, `KYTY_AB_SETTLE=6` and `KYTY_DCC_REUSE_PROFILE=1` in measure mode. A uses the original 1 ms host retry interval and B uses 100 Âµs. Both arms still wait for the comparison to pass. The start present was chosen to exclude the workload transition near present 1340 in city-ab1. Confirm this on the new capture. Read `[kyty-dcc-stamp]` to distinguish failures constructing an alias stamp from failures reusing one.

* Set `KYTY_DCC_REUSE_PROFILE=1` for per-thread summaries after 65,536 checks. Read retry and post-resolve counts separately. Clear failure reasons overlap the other counts.
* Use `KYTY_AB=40:KYTY_REPLAY_GPU_PAGE_READS` and `KYTY_AB_SETTLE=8` in measure mode to alternate replay in the same process. Delay the comparison until gameplay with `KYTY_AB_START`. Replay defaults on. Check phase transitions and output before interpreting `tools/kyty_ab_report.py` from the external tree.
* The unpatched trace-free baseline for city-measure1 frames 1900â€“1999 was 1.296 FPS with zero compiles. Match draw and dispatch counts before comparing separate runs.

Run `py -3.12 -B tools/anykyty/ab_windows.py RUN.log frames.jsonl` from the project root. For a settled interval between presents N and M the tool uses completed frames N+1 through M and checks their total time against the log. In city-ab1 all ten phases matched. Only the last pair had nearly identical work with no compiles (about 3,345 draws and 3,300 dispatches per frame). Replay on delivered 1.235 FPS and off 1.333 FPS in that pair. The earlier phases included a 35-second stall and a large scene change. Repeat on a steady scene and verify output before changing the default.

## Setup (outside the repository, on G:)

### Local pass-through import samples

Apply `0007-import-args.patch` after the earlier CallTrace patches and rebuild libc. Run `bash tools/anykyty/run2.sh --log-imports import-check 180` for all libraries handled by the import tracer. The original handler receives control after register restoration. Every ten seconds the writer refreshes `import-check.calls.sites` and `import-check.calls.args.tsv`. The latter contains a count and the first six SysV integer register values sampled per import and return address. Only the first invocation supplies the register snapshot. Unused registers are not necessarily arguments. No pointers are dereferenced and no return values are recorded. Keep the samples local. The bounded site table can miss sites under saturation.

An Engine Map anchor locates code or data. It does not imply a call through the import tracer. Internal jumps, data and unexecuted sites have no import samples unless the path also enters a traced import.

After shutdown, join the last complete pair of files from a single capture. The writer refreshes both files periodically, so a live copy can straddle two updates. The local join checks matching counts and only labels call instructions decoded from the original function start to the exact return address. A tail transfer can intervene between this call and the import.

```powershell
py -3.12 -B tools/anykyty/import_samples.py G:/gta6-run/city-import1.calls.sites G:/gta6-run/city-import1.calls.args.tsv > target/city-import1-samples.tsv
py -3.12 -B tools/anykyty/import_coverage.py target/city-import1-samples.tsv community-site/data/import-coverage.json
```

Only the second file is public. It stores the build hash and triples of call-site VA, containing function VA and call count. The city-import1 snapshot covers 42 libraries and 21,737 import/return-address pairs. Of these, 21,460 decoded in the title, 238 came from other modules and 39 had no mapped function. Four pairs shared call instructions with another import, leaving 21,456 distinct title sites. The map contains 927 named entries with matching site or producer evidence.

Generate bounded stock Kyty probes for internal code using `py -3.12 -B tools/kyty/trace/map_probes.py target/map-probes`. Supply one generated file per stock capture using [svtrace](../../docs/howto/kyty-trace.md). The index distinguishes planned probes from non-executable data. Validate the install report and captured events before crediting a hit. Each probe samples at most one hit with a caller chain. At interior sites the registers are machine state, not necessarily arguments.

After a fresh single-shard run, join its installer log and events with `py -3.12 -B tools/kyty/trace/map_probe_hits.py target/map-probes/index.tsv target/map-probes/map-0000.txt TRACE/probes.jsonl RUN.log.err > hits.tsv`. Substitute the actual shard and capture paths. The report separates installation status from observation. A zero means no event was captured. A one records the first hit only. Aliases share evidence. Keep the original trace local.

| Step | Location | Notes |
| --- | --- | --- |
| Source | `G:/ak`, branch `AnyKyty` plus local branch `gta6-local` | [base-commits.txt](base-commits.txt): tip `37c9239f` with #1029 and its two follow-ups reverted (simnJS/AnyPS5#1033: device lost at the first gameplay frame on NVIDIA) and [0001-calltrace-per-site-counts.patch](0001-calltrace-per-site-counts.patch) |
| Toolchain | `G:/tools` | WinLibs GCC 15.2.0 r7, LLVM 21.1.8 (clang only), Ninja 1.13.1, as the AnyKyty CI. [build-win.cmd](build-win.cmd) uses a clean `PATH`: the llvm-mingw `ld` on the user `PATH` breaks the Kyty sub-project link |
| Game files | `G:/gta6-app0` | [extract_pkg.py](extract_pkg.py) with `pkgfs`: 580 GB unpacked. `levels_concat.rpf` and `core_bvh8_concat.rpf` are symlinks to the byte-identical 1.0 copies on F: (24 sampled ranges each). Five encrypted `sce_sys` entries are not extracted; the title boots without them |
| Input ELF | `G:/gta6-in` | `tools/unwrap_self.py` of AnyPS5 on eboot.bin and the two `sce_module` prx. The eboot unwraps to SHA-256 `8864ed04...`, the canonical IDA ELF |
| Conversion | `G:/gta6-run/app.exe` | `relinker --windows --trace-imports --patches relinker-patches.toml`; [relinker-patches.toml](relinker-patches.toml) jumps over the title frame watchdog fatal at `0847C54C` |
| Run | [run2.sh](run2.sh), [press.sh](press.sh) | `APS5_PAD_INPUT_FILE` drives the pad. `APS5_TRACE_CALLS` + `APS5_TRACE_CALLS_FILE` write the import counts and, with the local patch, `<file>.sites`: calls per import and return address |

PE RVA = ELF VA + `0x10000` (the relinker manifest records `output_rva 0x848c54c` for `va 0x847c54c`).

## First results (2026-12-14)

- Cold first run: legal and privacy screens need menu navigation, then about 12 minutes of first-time shader compiles to the first world frame; 0.2-4 fps while compiling. The warm second run reaches the 3D scene about 2 minutes after launch. 30 fps in the front end.
- [tools/census/live_agc_sites.py](../census/live_agc_sites.py) joins a `.sites` file with `target/rdecomp/agc-callsites.tsv`, the function map and the r54 coverage table. Run r2 (world): 944 live import call sites in 241 functions. 612 of them are in the static AGC call-site map of 2,445; 332 are not, because they call import wrappers that tail-jump to the PLT (for example `RetailComputeContextDispatch 002272E0` into `sceAgcCbDispatch`, 209 such sites). The static census must follow those wrappers.
- Static reachability (10 call levels) from the 416 uncovered r54 entries reaches a live console call for 327 entries (1,720 of 2,320 uncovered sites). That bound is loose: shared leaf wrappers are reachable from nearly every entry. Site-exact liveness of the uncovered entries needs per-site counting, not reachability.

### Compare the city trace to a staged renderer

From the repository root in PowerShell 7.4 or newer, run the following against the default converted and staged images.

```powershell
py -3.12 -B tools/census/boundary_coverage.py > target/dispatch-uncovered.tsv 2> target/dispatch-census.log
if ($LASTEXITCODE) { throw "boundary census failed" }
py -3.12 -B tools/anykyty/join_boundary.py target/dispatch-uncovered.tsv > target/dispatch-join.tsv
```

Check both PE hashes in the log. The join keeps every run5final executing entry and compares exact caller, call site and callee triples. New sites are separate from surviving sites. A sampled instruction pointer establishes body execution. Stack samples can be stale. Producer links are backwalk leads and need review against current registrations.
### Guest flush attribution

Apply [0008](0008-guest-flush-profile.patch) after 0007 and rebuild with build-win.cmd. Use the launcher mode `measure` and inspect `mean_flush_counts` from frame_window.py. `flush_profile_frames` counts frames carrying all five counters. Old profiles have zero coverage.

* `guest_flush_forced` and `guest_flush_idle` count callbacks that call the scheduler with forced and coalescible requests respectively. A call may have no pending work. Compare actual queue submissions separately in `mean_submits_by.guest_flush`.
* `guest_flush_coalesced` counts callbacks folded into a later request. `guest_flush_no_successor` and `guest_flush_limit` explain idle requests that still ran in pipelined mode. The latter two overlap the idle count. Do not sum them into it.

### Thread timing in city-ab2

The `mean_thread_stage_ms` fields in frame_window.py and ab_windows.py use only frames with a thread profile. Workers overlap, so adding their times overstates frame duration. Across the four settled city-ab2 phases (166 frames), the guest spent 467-495 ms per frame in label waits. Execute was idle for 277-287 ms, resolve spent 187-196 ms resolving work and execute spent 74-80 ms in the image heap. There were 210-219 guest flush submissions per frame. The shorter retry interval did not reduce label wait time in either pair. Separate forced flushes from idle submissions before changing coalescing or synchronization.

### GPU fault capture

For a suspected GPU stall or device loss, run `bash tools/anykyty/run2.sh --gpu-faults city-fault1 600 measure`. The launcher enables per-operation markers with `KYTY_GPU_BREADCRUMBS=1` and sets `KYTY_HANG_SNAPSHOT_DIR` to `G:/gta6-run/city-fault1.gpu-faults`. Add `--dry-run` before the run name to inspect settings without creating the directory. All modes clear both inherited settings unless you pass `--gpu-faults`. Leave markers off for baseline timing.

Look for `device-lost-*-tick*.txt` or `stall-*-tick*.txt` beside one another in that directory. Match the tick and scheduler with the run log. The last observed marker narrows the search but cannot identify the cause by itself. A process that exits before the reporter runs can leave the directory empty. Keep raw reports local.

### Reference performance and capture modes

Apply 0001 then [0002](0002-bounded-stack.patch) to the pinned G:/ak tree. Build the patched libc target `core/libs/libs/libc.prx` with the PATH from build-win.cmd. The local run directory uses a junction to that build. Pass the desired mode as the third argument in Git Bash, for example `bash tools/anykyty/run2.sh city-play 1800 play`. The time argument only bounds the launcher observation loop. It leaves the game running.

| Mode | Import sites | Stack samples | Frame profile |
|---|---|---|---|
| play (default) | off | off | off |
| measure | off | off | wall times, GPU timestamps disabled |
| imports (alias for --log-imports) | all traced libraries, counts and first integer arguments per site | off | off |
| sites | graphics libraries | off | off |
| sample | on | every 20 ms, up to 8 threads and 16 KiB each | off |
| full | on | every 5 ms, up to 512 threads and 256 KiB each | on |

Omitting the mode selects play and clears inherited import tracing, stack sampling and frame profiling settings. Use `bash tools/anykyty/run2.sh --dry-run --log-imports` to inspect capture settings. Choose either the flag or a positional mode. Unset APS5_STACK_SAMPLE_MS to stop sampling. A value of zero selects 2 ms. The sampler copies a bounded stack snapshot, resumes the thread, then filters return addresses. The bounds APS5_STACK_SAMPLE_KIB and APS5_STACK_THREADS_PER_TICK default to 256 and 512. The lighter mode rotates through thread IDs and can miss short calls or deep producers. Compare samples only with the same settings.

For a matched city segment run `py -3.12 -B tools/anykyty/frame_window.py G:/gta6-run/_FrameProfile/2026-12-14_17-10-52/frames.jsonl --first 3818 --end 4217`. These 400 completed run5 frames averaged 1.323 FPS with p90 876.881 ms and p99 1237.430 ms. Per frame there were 1813 draws, 3097 dispatches, 219.5 guest flush submissions and 257.3 ms GPU busy. The guest spent 626.4 ms waiting for labels. Execute spent 354.2 ms idle, 100.1 ms in the image heap and 7.1 ms waiting for compilation. Thread times overlap. Match save, camera, cache state, work counts and defects before attributing changes to tracing. This is a baseline only.

### Forced flush measurement

The local city-flush1 capture from 2026-12-15_10-57-25 used patch 0008 in measure mode with import logging off. These inclusive windows overlapped a Rust build, so they establish which path ran and cannot establish a speedup.

| Frames | FPS | Draws/frame | Dispatches/frame | Forced flushes/frame | Guest label wait ms/frame | Execute idle ms/frame |
|---|---:|---:|---:|---:|---:|---:|
| 1327-1366 | 1.728 | 1849 | 2779.1 | 218.95 | 484.9 | 281.3 |
| 1438-1477 | 0.924 | 1873 | 2751.8 | 218.00 | 932.5 | 579.4 |

Neither window recorded idle flushes, coalescing, shader compilation, skipped operations or null images. The idle coalescer cannot affect these forced calls. Guest wait and execute idle overlap. Patch 0009 counts the seven producer decisions separately. Compare against completed submissions across a long window because callbacks can cross a frame boundary. Closing this capture exceeded the two-second GPU drain allowance and the process exited.

## Flo PSVI observer

The [flo/kyty fork](https://git.disroot.org/flo/kyty) contains both KytyPS5 and the PSVI Rust backend. The Windows adapter targets commit `cc30493d5bd46942f0da94cc418c7bcfe1abe700` and PSVI ABI 8. The fork is GPL-2.0-only. Keep its header, library and capture data local. The adapter only enables observation. The existing AnyKyty command processor owns execution, labels and presentation.

Start from AnyKyty `f1f55135c36dc2cc46abc8d270e799f05924e16d` with patches 0001 through 0009 applied. Run from PowerShell in SkylineVice. The installer clones the pinned fork if missing, builds its default release library, applies 0010 and copies its matching header. The tested toolchain was stable MSVC 1.98.1. The no-default-features build failed because upstream still references render-only modules.

```powershell
./tools/anykyty/install-flo.ps1 -Fork G:/sv-flo-kyty -AnyKyty G:/ak
./tools/anykyty/build-win.cmd
& 'C:/Program Files/Git/bin/bash.exe' tools/anykyty/run2.sh --psvi G:/sv-flo-kyty/target/release/psvi_ffi.dll reference 300
```

Add `--log-imports` before the run name for a matching call-site census. Without `--psvi` the launcher clears inherited PSVI settings. Confirm `[anypsvi] ABI 8 observer active` in the run log. The observer receives the original span before EOP splitting, graphics and compute queue IDs, six exposed dwords per released rewind, full shader registrations, CP flips and suspend points. It reads through the same backing alias as replay, then tries a no-fault private mapping copy. Read the five-second PSVI summaries for faults and command-tail mismatches. The shutdown line reports cumulative totals after queue drain. Import snapshots refresh independently and may end earlier.

City-flo1 used direct virtual reads only and ended with eight segment errors. City-flo2 used backing reads and drained 38,690 events with no segment errors. City-flo3 added full shader records and drained 26,537 events with zero dropped events, unmatched releases, segment errors, unsupported operations or unknown opcodes. These windows differed. Some sampled tails changed before verification. Do not equate scanned draws with GPU completion or joins by count with event identity.

### Per-event command spans

Install patch 0011 with `install-flo.ps1`, rebuild the driver and launch with both switches. The trace works independently of import sampling.

```bash
bash tools/anykyty/run2.sh --psvi G:/sv-flo-kyty/target/release/psvi_ffi.dll --trace-spans city-span1 300
```

After closing the title, decode the local file from the SkylineVice root. The writer buffers rows. The last line can be partial during capture.

```powershell
py -3.12 -B tools/anykyty/psvi_spans.py G:/gta6-run/city-span1.psvi-spans.tsv --log G:/gta6-run/city-span1.log > target/city-span1-decoded.tsv
```

The sequence orders only submissions and releases forwarded to the observer. The original guest return PC enters at the public DCB, ACB and rewind APIs. Nested submit scopes restore the outer caller. Releases expose six words and have no explicit queue argument. Their zero queue column does not establish a graphics queue. Unknown origins stay unresolved. The decoder verifies the pinned ELF and finds the call ending at the observed return PC. The resulting producer is the immediate function containing that call. Draw ownership inside a span, indirect children and GPU completion require separate evidence. Keep addresses, threads and raw records local.

### Image heap phase measurement

Apply [0012](0012-heap-phases.patch) after 0011 and rebuild with build-win.cmd. In measure mode, frame_window.py reports heap_profile_frames and mean_heap_counts for complete records. Timings are microseconds per frame summed across rebind calls. Each interval rounds down to whole microseconds. The enclosing execute/image_heap stage uses milliseconds and includes instrumentation overhead.

* heap_update_us covers change collection and image updates. heap_changes counts incoming change records before filtering.
* heap_retry_us covers discovery and retry through the retry barrier accounting point. heap_resolves counts texture resolution attempts.
* heap_pending_us covers repointing, requeue, pending work and descriptor writes. heap_pending counts entries after requeue. heap_rebind_calls counts invocations.

The pre-0012 capture 2026-12-15_11-06-25, frames 1240 through 1292, averaged 0.947 FPS and 117.79 ms of execute/image_heap per frame. Of 215.74 forced callbacks per frame, producer decisions averaged 135.87 host waits and 62.60 rewinds. These are counts, not time shares. The local G:/ak tree also splits the earlier DCC address and extent miss classification into consecutive checks. Clean patch replay retains the nested check from 0006. Both paths classify address changes first.

### External label polling on Windows

Apply [0013](0013-external-label-poll.patch) after 0012 and rebuild. With KYTY_FAST_LABEL_POLL=1 the external predicate path requests a 100 microsecond high-resolution waitable timer. A queue notification can now be deferred until that wait ends. Timer creation or arming failure falls back to the condition variable. The default and GPU notification-only paths retain their existing waits.

In measure mode, frame_window.py reports label_profile_frames and mean_label_counts. Compare label_external_us and label_notify_us per frame alongside their respective counts. label_timer_count counts signalled timer returns within external waits. Older frames are excluded from these means. Partial counter sets fail validation.

An isolated Windows probe on December 15 alternated 500 uncontended SleepConditionVariableCS timeouts (1 ms) with 500 timer waits (100 us, unlock and relock included). Median and p95 were 15.043 and 15.723 ms for the condition variable and 0.521 and 0.549 ms for the timer. No notifications were sent. Process timer resolution and workload can change these values. Measure matched frames before drawing conclusions about FPS.

### Per-operation timing

`frame_window.py` and `ab_windows.py` include `mean_us_per_label_wait`
and `heap_per_rebind`. Each mean divides the accumulated cost by the
number of operations in frames with complete counters. A missing key
means there were no observations. Heap timings cover phases, including
their bookkeeping. They cannot isolate the cost of one texture lookup.

For the alternate save in the 2026-12-15_16-32-15 profile, presents
5310–5359 averaged 1005.48 ms. External waits averaged 456.18 us over
1732.46 calls per frame with zero timer signals. Notification waits
averaged 1437.53 us over 16.9 calls per frame. The image heap averaged
6165.94 rebinds per frame. Each rebind averaged 7.95 resolution attempts,
10.24 us in retry and 13.30 us in pending work. Guest and execute times
overlap. These data describe the reference workload and do not measure a
speedup.

## Comparing live scene inputs

Use the same save and camera for timing comparisons. Start each runner separately.
After the executable has loaded, record the same fixed fields from PowerShell.

```powershell
py -3.12 -B tools/anykyty/scene_window.py reference (Get-Process app).Id target/reference-scene.tsv --count 300
py -3.12 -B tools/anykyty/scene_window.py native (Get-Process kyty_emulator).Id target/native-scene.tsv --count 300
```

The sampler validates the executable name and two pinned instruction windows before
reading. It opens a read-only process handle, defaults to one sample per second and
refuses to overwrite a capture. It never writes guest memory or samples the GPU
buffer. On the reference conversion the ELF base is the main module plus 0x10000.
On the pinned native runner it is 0x900000000.

The direct engine counter at E7C53BC is independent of the native recording epoch
and of the reference present number. Match phases by the actual scene and sampled
inputs. Discard rows with crossed_frame set for within-frame comparisons. A stable
counter does not guarantee atomicity. UI is the ordered fade at AF0AD7C. Blur is
the PO-25 scalar at BF0D460. Neither proves scene visibility. X and Y select the
first lighting pair. The three-vertex mode and selector feed the argument reset.
Guest recipe counts and view presence can both be zero on the native path because
the CPU and Vulkan registries own those objects. Compare against the live
SKYLINEVICE_DIAG_RSF_INPUTS audit before calling them missing.

## Paired classifier capture

Use the reviewed local relink and its actual PE base. The generator checks
the file hash and adds the relink's 0x10000 text shift. Start CDB with the
game from the run directory using the usual play environment and a private
pad file. Late attachment interrupted a title wait in City126.

```powershell
$root = (Get-Location).Path
$cdb = Join-Path (Get-AppxPackage Microsoft.WinDbg).InstallLocation 'amd64/cdb.exe'
py -3.12 -B tools/anykyty/classifier_capture.py G:/gta6-run/app.exe 0x3f0000 target/classifier.cdb
if ($LASTEXITCODE) { throw 'Unreviewed app' }
$env:APS5_PAD_INPUT_FILE = (New-TemporaryFile).FullName
$env:KYTY_FRAME_PROFILE = 'off'
Push-Location G:/gta6-run
try {
    'qd' | & $cdb -pd -G -y C:\Windows\System32 -cf "$root/target/classifier.cdb" -logo "$root/target/classifier.log" G:\gta6-run\app.exe
} finally { Pop-Location }
py -3.12 -B tools/anykyty/classifier_report.py target/classifier.log
```

CDB detaches after four hits per stage. The game continues running. Keep
the log local. Compare hit counts, distinct contexts, nonzero records and
resolved indices in the summary. Labels use native slot numbers for lookup
in the engineering notes. The reader probes the running hash tables before
reading any record, since ID assignments can differ even on the same build.
These samples describe the inputs before dispatch. They cannot establish
GPU completion, frame rate or the state in unobserved contexts.
