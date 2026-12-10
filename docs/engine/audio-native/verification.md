# Native PCL / SDL3 audio verification

**Verdict: PARTIAL PASS; final parity approval is BLOCKED.** The clean Windows Rust builds and native audio regressions pass. The complete build/test/platform matrix does not pass, and no title playback, acoustic comparison or physical hot-plug result is claimed.

Task `t_03397fcb`, December 10, 2026. Source baseline: removal commit `e10dd7bd37232cb0f50cc3cd3837ba457fe19ed1` (including migration `17617bd1`). QA ran in the task's initially clean worktree, `wt/t_03397fcb`. Build directories were initially empty and private: `target/audio-qa/cargo`, `kyty-Release`, `kyty-Debug`, dependencies and pkgfs. Pinned dependency Git objects were optionally cloned from a local source cache; no old Rust/Kyty build objects or boot DLL were reused. Later incremental runs compiled the test-only corrections below.

Current architecture and downstream migration: [README](README.md). Machine-readable executed results: [verification-results.json](verification-results.json). Raw logs, generated test media and checks are retained in the workspace archive `target/audio-qa/evidence/audio-qa-evidence.zip`; the board attachment `audio-qa-results.zip` contains the machine-readable result JSON only. They are local QA data, not game assets.

## Build and suite results

| Check | Result | Evidence / qualification |
|---|---|---|
| `cargo build --locked --workspace --all-targets` | **PASS** | Fresh Debug workspace, including arena and test-target compilation; existing warnings remain. |
| Same with `--release` | **PASS** | Fresh Release workspace; not a warning-free claim. |
| Final `cargo test --locked -p sv-audio --lib` | **PASS** | 103 passed, 0 failed, 2 explicitly ignored in each of Debug and Release. Ignored real-media and dummy cases were run separately, not counted as default passes. |
| Explicit SDL dummy test | **PASS** | One test: cadence, pause/resume, legacy output, held-stream destruction, repeat shutdown and reinitialize. |
| Physical Windows WASAPI test | **PASS — API/device queue** | One opt-in test, detailed below. Not acoustic/title proof. |
| Explicit FFmpeg real-media test | **PASS** | Three invocations: generated AAC/MPEG-4 MP4, 44.1 kHz MP3 and 48 kHz Opus. Decode, audio/video buffers, pause/resume, seek, stop, close and title-buffer retirement checked. FFmpeg 7.x DLLs loaded; no conditional success/skip. |
| Full Rust workspace library suite, default inputs | **FAIL** | 1,267 passed, 7 failed, 40 ignored. Failures require local symbol sidecar, format census and mounted shader inputs. No production audio failure identified by this run. |
| Retry with existing external symbol/format/dump paths | **FAIL / ABORT** | `sv-prim` 153 passed, but arena fixed-address tests used an incompatible newer symbol sidecar and aborted after a poisoned LazyLock. Its partial counts are not a completed-suite pass. Do not copy arbitrary current sidecars into this baseline. |
| Fresh Kyty Windows Release executable | **PASS — linked** | `kyty_emulator.exe` linked with bridge and pkgfs. Not booted. |
| Kyty Windows workflow test-target build | **FAIL** | Eleven executables fail linking: missing `SvTrace::Flush`; save-data memory additionally has an unresolved `FileSystem::Mount` signature. See follow-up specifications below. Keep-going build retained all failures. |
| Kyty Release Windows workflow CTest filter | **FAIL — incomplete** | 15 passed, 11 Not Run because their binaries did not link; controller_settings **executed and passed**. No executed test in this selection failed. |
| Fresh Kyty Debug configured target build | **FAIL** | Shader IR `Value.h:180` asserts `sizeof(Inst) <= 120`; this toolchain gives 128 in Debug. Build stopped; not a complete Debug test run. |
| Optional Qt launcher | **BLOCKED** | Local `find_package(Qt6 6.10 ...)` probe fails: `Qt6Config.cmake` unavailable. No preview/ATRAC9 certification. |
| Linux/macOS | **NOT RUN** | This host is Windows; no macOS/Linux build runner is attached. Installed WSL distribution is Docker Desktop only. Upstream Kyty has Linux/macOS workflows, but the native AvPlayer integration is Windows x86-64 gated. No cross-platform parity claim. |
| Python audio boundary | **PASS** | Real retail ELF: 61 PLT/GOT identities, 122 direct sites and installer/facade boundary. |
| Migration checks, actual Debug/Release DLLs | **PASS** | All 63 required exports; exact bridge preflight; zero external retired-source references. |
| Removal source/build-graph check | **PASS** | Retired paths, nine targets and exclusive dependencies absent; SDL3/FFmpeg retained. |
| Pristine vendoring + all 12 patches | **PASS** | `vendor_kyty.py check`. Historical patch references are intentional. |
| General Python `tests/av` defaults | **FAIL** | 1/5 passed. Old AnyPS5 tests need retired provider CLI/submodule inputs; display test has a preflight signature mismatch; menu-provider test needs local ELF. The specialized new boundary check above passes. Do not describe this old general suite as green. |

## Audio scenario matrix

`crates/sv-audio/tests/device_regression.rs` is opt-in. It requires the actual `wasapi` driver, refuses dummy/disk substitution, checks successful real-stream creation and verifies that a known one-second queue drains. It checks consumption again after SDL reinitialize. The test deliberately emits only quiet synthetic tones. Device enumeration saw playback endpoints including a four-channel DualSense Edge, headset, SPDIF and display endpoint; enumeration alone does not establish their use or hardware output quality.

| Scenario | Result | What was actually verified |
|---|---|---|
| Init / repeated init / shutdown / repeated shutdown | **PASS** | Dummy lifecycle and physical-device open/close; no hang observed. |
| Reinitialize and playback after shutdown | **PASS** | Reopened real sink consumes a new known probe; 48,000 queued frames became 36,000 after 250 ms on the final run. |
| Supported legacy PCM formats | **PASS — API/conversion** | All eight format IDs: s16/f32 mono, stereo, 8-channel non-STD and STD. Each required a real sink and successful submission/drain/close. Not a speaker channel-identification test. |
| Sample rates | **PASS — representative matrix** | 8,000; 16,000; 22,050; 24,000; 32,000; 44,100; 48,000; 88,200; 96,000; 192,000; 384,000 Hz, all eight formats: **88 cases**. The API accepts other nonzero rates; this is not exhaustive over every integer rate. |
| Simultaneous mix | **PASS — API and mathematical tests** | 8-channel 48 kHz bed plus 36 ACN/SN3D mono object ports, and a concurrent 44.1 kHz legacy stream. Native unit tests separately check gain, reorder/downmix and spatial mathematics. No acoustic spatial-reference comparison. |
| Continuous streaming / cadence | **PASS — short fixture** | 2,000 context grains, 400 concurrent legacy blocks. Final context loop: **10.611064 s**, maximum observed blocking push **36.596 ms** under build load. Not a long-duration soak. |
| Long media, multi-minute playback, memory/handle soak | **NOT TESTED** | Two-second generated files and the short real-time fixture do not satisfy this scenario. |
| Pause/resume | **PASS — API/queue model** | Physical backend flag transitions and resumed submissions, dummy pacing, real-media held-frame gates and events. Residual queued audio is allowed to drain. Speaker silence/continuity not recorded. |
| Volume control | **PASS — numerical/API; physical attenuation UNVERIFIED** | Unit tests assert software/per-channel/master gain. Physical stream exercised master 0 and restore but no loopback/acoustic measurement of attenuation. |
| Underruns, stalls, refused puts | **PASS — bounded fixture** | Final physical run: **0 underruns, 0 stalls, 0 put failures**. This is not a title or stress/soak guarantee. |
| Physical default-device change / unplug-replug | **NOT TESTED** | Route-generation/no-device behavior has device-free coverage; no physical device switch was performed. |
| Threading / destruction under submission | **PASS — fixture** | Unit concurrency/retirement tests plus concurrent physical legacy/context output; media close/reentry tests. No race-detector certification. |
| Cleanup / leaks | **PASS — owned resources; system leaks UNVERIFIED** | Media title-allocation map empty after close; no registered live SDL streams left at physical shutdown; explicit restart works. No process heap/handle leak profiler or soak was run. |
| Actual title startup / intro / menu audibility and lip-sync | **BLOCKED** | Mandatory renderer preboot census in integ still reports **2,414 UNCOVERED edges / 274 entry points**. No boot, forced bypass, title screenshot or title audio capture was performed. |
| Pad speaker / DualSense audio haptics | **NOT TESTED on hardware** | Device recognition and routing math covered; enumeration is not transport/audibility proof. |

## Audit risk disposition

Every risk in audit section 6 remains distinguished from the checks that can actually establish it:

| Audit risk | Outcome |
|---|---|
| Blocking push is the title audio clock | Physical short-fixture pacing passes; actual title scheduling/skipped grains remain blocked. |
| Latency / lip-sync | Real queue drains, bounded push observed; **end-to-end latency and title lip-sync not measured**. 40 ms is configuration, not a result. |
| 256-frame grain versus device buffer / depth 2 | Native tests and physical 2,000-grain fixture pass; title Advance/Push counters not captured. |
| Two static SDL copies | Source checks establish no retired title provider and explicit native lifecycle; no OS-session tracing of the integrated title. Base trophy/preview may still use the base SDL copy. |
| Thread/lock ordering and port retirement | Unit concurrency/retirement + physical parallel stream pass; guest TLS cleanup on an actual title shutdown remains unverified. |
| Buffer lifetime | Attribute-copy tests pass; no deferred read substituted for title grain storage. |
| Ambisonic decode quality | Mathematical tests and real mixed submissions pass; OpenAL/console acoustic parity and HRTF are **not established**. |
| Output channel layout | Route/matrix tests pass and WASAPI consumption works; actual title settled layout and multichannel speaker mapping not measured. |
| 8-channel non-STD ordering | Unit matrix tests + all format submissions pass; no 7.1 speaker-isolation recording. |
| Sample format / conversion | PCM cases, AJM fixtures and FFmpeg AAC/MP3/Opus files pass; not every FFmpeg codec/container or clipping edge certified. |
| Device hot-plug | Mock route coverage only; physical unplug/replug not tested. |
| Haptics regression | Hardware output remains open. |
| Loss of a working reference | Patched no-plan executable intentionally has no title audio; preserve a separate pristine executable. No reference A/B was performed. |
| Platform paths | Native integration validated only on Windows x86-64; cross-platform Kyty workflow coverage absent. |
| Stale documentation/tests | New current architecture/migration/changelog; old pages explicitly historical. Legacy Python suite failures and protected AGENTS ownership sentence remain open. |

Additional migration risks: ACM spectrum/binary16/reverb layout assumptions remain title-unverified; synchronous AJM priority/timeouts and missing resample/gapless semantics remain known limits; package-backed AvPlayer without title callbacks is not certified; optional launcher ATRAC9/encoder delay not tested. Unit math, generated-media decoding and export parity do not close these risks.

## Small regressions corrected here

- **Test false failure:** audio-only MP3 decoded successfully but `ffmpeg_end_to_end` expected a PAUSE event triggered only after five *video* frames. The original MP3 run failed at that assertion. Pause/resume now triggers on either audio or video, checks both held-frame gates and explains short fixtures. AAC/video, MP3 and Opus explicit reruns pass.
- **False success prevention:** real-media test is now explicitly ignored by default and fails if explicitly run without its required environment. It no longer returns success while silently skipping missing codecs/media.
- Added real-device format/rate/mix/lifecycle coverage with real sink counts, device-queue consumption, bounded waits and no silent sample-clock-only pass. Independent read-only review identified these assertion improvements; final strengthened fixture was executed successfully.

No production audio algorithm was changed in this QA task. Broad test-build failures below were not hidden by weakening checks or changing unrelated renderer code.

## Required follow-ups / reproductions

These specifications are routed to orchestration card `t_6fc55c0b`. Only the `default` local profile was available; no specialist follow-up cards were fabricated or assigned back to this same worker.

1. **Kyty test-link support:** run `tools/kyty/audio-qa-build.ps1 -Config Release -Glslang <exe>` then the Windows workflow CTest filter. Missing `SvTrace::Flush` breaks memory_tracker, archive_file, trophy_system, event_queue_lifetime, host_input, save_data_memory, png_enc, jpeg_dec, jpeg_enc, save_data_dialog and psml. Save-data memory also references an obsolete `FileSystem::Mount` signature. Supply the correct trace fixture support/signature under the vendoring patch rules, not a production no-op. No proof here that these are caused by audio deletion; current graph failure is real.
2. **Kyty Debug toolchain layout:** same script with `-Config Debug`. `src/graphics/shader/recompiler/ir/Value.h:180` fails `128 <= 120`. Establish Debug iterator/storage ABI and correct the build/layout contract; do not simply remove the assert.
3. **Clean suite prerequisites:** default `cargo test --workspace --lib --no-fail-fast -- --test-threads=1` requires matching `SKYLINEVICE_RUNTIME_SYMBOLS`, `SKYLINEVICE_FORMAT_CENSUS`, and mounted dump/shaders. A newer `wk-t7431` sidecar is incompatible with this baseline's fixed-address tests. Generate a matching sidecar and package repeatable test inputs. Migrate/quarantine explicitly historical AnyPS5 Python tests, fix the display preflight signature, and rerun full suites without pretending absent fixtures pass.
4. **Integration / hardware acceptance:** once the renderer milestone coverage gate is closed, rebuild matching bridge/arena/plan, stage FFmpeg, run unattended normal title startup, capture the actual window and output audio, compare intro/menu/lip-sync, pause/resume, normal guest shutdown and restart; then conduct real device switch, controller output and a multi-minute streaming/leak soak. No fixture result authorizes bypassing the preboot gate.
5. **Platform / docs capability:** provide Qt 6.10 development files and Linux/macOS build runners (or explicitly narrow supported-platform acceptance), and obtain approval to correct the stale protected AGENTS.md audio ownership sentence. This task did not bypass the protected-edit gate.

## Reproduction essentials

```powershell
$env:CARGO_TARGET_DIR = "$PWD/target/audio-qa/cargo"
$env:CMAKE_BUILD_PARALLEL_LEVEL = '1'
$env:CARGO_BUILD_JOBS = '4'
cargo build --locked --workspace --all-targets
cargo build --locked --release --workspace --all-targets
cargo test --locked -p sv-audio --lib -- --test-threads=1
cargo test --locked --release -p sv-audio --lib -- --test-threads=1
cargo test --locked -p sv-audio sdl_dummy -- --ignored --test-threads=1 --nocapture
cargo test --locked -p sv-audio --test device_regression -- --ignored --nocapture
# Generate synthetic media; use the MP3/Opus files too, one invocation each.
ffmpeg -f lavfi -i testsrc2=size=128x72:rate=25 -f lavfi -i sine=frequency=997:sample_rate=48000 -t 2 -c:v mpeg4 -c:a aac -ac 2 regression.mp4
$env:SV_FFMPEG_DIR = '<FFmpeg-7-x64-shared-directory>'
$env:SV_AVPLAYER_TEST_MEDIA = "$PWD/regression.mp4"
cargo test --locked -p sv-audio ffmpeg_end_to_end -- --ignored --test-threads=1 --nocapture
powershell -NoProfile -File tools/kyty/audio-qa-build.ps1 -Config Release -Glslang <exe>
# Expected to fail on the recorded unrelated test-link issues until repaired.
```

Commands above reproduce the tested cases; logs preserve the actual compiler/test output. The build helper selects the upstream **Windows workflow target list**, not every optional upstream C++ fixture, and keeps failures visible with Ninja `-k 0`. Run it in a separate PowerShell process; toolchain/environment changes intentionally remain in that process.
