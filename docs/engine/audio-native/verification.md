# Native PCL / SDL3 audio verification

## Current verdict — continued QA, December 10, 2026

**PARTIAL PASS; not a title-audio or all-platform parity certificate.** The initially fresh Windows Rust builds and the configured full Rust **library** suites pass. Native output/mixing, codecs, shutdown/restart and a three-minute WASAPI output soak pass. Both Kyty configurations and the Release Qt launcher now build. Full CTest still fails; physical route verification failed and loopback is inconclusive. The initial checkpoint below is retained as history, **not the current status**.

| Current check | Result and measured evidence |
|---|---|
| Rust full library suites, Debug and Release, matching retail inputs | **PASS**: each **1,273 passed, 0 failed, 41 ignored**, across 20 binary results. `test-workspace-{debug,release}-final.log`. Not every ignored/integration/doc test was run. |
| Native audio unit tests, both profiles | **PASS**: 103 passed, 2 ignored; real-media and dummy cases separately executed. |
| Kyty full configured `kyty_tests`, standalone `svtrace_probe_tests`, emulator | **PASS — compile/link**, Debug and Release. `kyty-{debug,release}-qa-complete.log`; both helpers exit 0. |
| Full Release CTest, 20-second per-test deadline | **FAIL**: **73 passed / 6 failed / 79 total**. `ctest-release-complete.log`. All registered binaries now exist. |
| Full Debug CTest, same deadline | **FAIL**: **67 passed / 12 failed / 79 total**. `ctest-debug-complete.log`. |
| Narrower Windows workflow selection, Release | **PASS**: 26/26, `ctest-release-final.log`. Does not supersede full-suite failures. |
| Controller-settings fixture | **PASS — executed**, including both complete CTest runs. Not hardware haptics coverage. |
| Qt 6.10.3 Release launcher and two launcher fixtures | **PASS — compile/link/deploy only**. Qt was provisioned privately; final Release helper includes all three. Offscreen game-view execution exceeded 60 seconds with no output. Cheat runtime not established. Debug Qt not tested. |
| Three-minute real WASAPI output soak | **PASS — queue/resources**: **33,750 context grains**, **180.015940 s**, max observed push **52.876 ms**, **0 underruns / stalls / put failures**. Normal destroy/reinitialize and subsequent real queue-consumption probe pass. `soak-calibrated/device-soak.log`. |
| Memory/handle soak | **PASS — bounded process observation**, not leak-detector certification: after warmup private-byte growth **-114,688 bytes**, handle growth **-3**; limits 16 MiB / 10 handles. No sanitizer/heap-profiler or actual guest teardown result. |
| Full-length generated Opus, 180 seconds | **PASS — decoder/lifecycle**: **8,640,000 samples/channel**, 9,001 audio frames; close retires buffers. Decoder runs faster than real time; physical streaming is the separate soak. `long-media-final.log`. |
| Real default-device route change | **FAIL — verification attempt**: logs show TV/stereo -> AvReceiver/8-channel and one underrun, but required reroute count was not met. Prior default endpoint was restored. Not a two-transition or cable-unplug pass; this result alone does not diagnose a production defect. `device-change.log`. |
| Loopback / physical attenuation | **INCONCLUSIVE**: SPDIF peak ~3.53e-8, control 997 Hz ~7.92e-7, native ~1.36e-8; capture discontinuities reported. Values are below the strengthened **1e-5 signal floor**. Floating-point noise plus a relative ratio is not output proof. No acoustic/title certificate. |
| Vendored source reproducibility | **PASS**: pinned `d3e3251` plus **13 patches** reproduces the tree. |
| Actual title audio / lip-sync / guest shutdown | **NOT RUN**: mandatory renderer gate remains open in the captured census (2,414 edges / 274 entry points); no bypass or substitute host frame. |
| Linux/macOS, hardware controller audio, physical cable hot-plug | **NOT RUN**; corresponding runners/hardware operations were not available. Windows x86-64 results do not certify upstream portable workflows. |

### Repairs and scope

- Audio-only MP3's pause test no longer depends on video frames; explicit missing real-media inputs fail rather than skip. Added bounded soak duration, reroute assertions and full long-file sample counting.
- Common assertions referenced `SvTrace::Flush` in standalone fixtures and launcher without a trace session. A fallback archive supplies that sink **only to standalone consumers**, never the emulator or core; consumers supplying real trace support retain it.
- Save-data fixture now matches the mount ABI and initializes fixture state before use.
- MSVC Debug's vector iterator proxy makes `Inst` 128 instead of 120 bytes. The compile-time check now enforces the unchanged **96-byte fixed payload**, excluding `sizeof(std::vector<Use>)`. Added operands/backend fields still fail the budget in both profiles; no renderer behavior was changed.
- Build helper includes the configured aggregate, standalone trace fixture and optional Qt fixtures. Vendoring patch `0013-audio-qa-build-support.patch` reproduces all four changed vendored files.
- Hardened loopback acceptance so near-zero control/native samples cannot pass through a permissive ratio. The 1e-5 floor is a verification prerequisite, not a physical audibility measurement. The existing capture is rejected by this criterion; it was not amplified/normalized into evidence.

No production audio algorithm changed in this QA phase. Initially empty private Rust/Kyty build trees were used; later repaired builds are incremental. A second clean checkout of the final QA changes has **not** been built.

### Remaining failure reproductions

Run `ctest --test-dir target/audio-qa/kyty-Release --output-on-failure --timeout 20 -j 1`. Failures: **shader_cfg** (mixed ordinary/P0 interpolation assertion), **vdecsw** (`!output.valid`), **common** (Windows `last_write_time` invalid parameter), **kernel_file_system** (mutex waiter progress), **user_service** (configuration expectations), **shader_recompiler_compute** (timeout). Debug additionally fails **graphics_pipeline_rasterization**, **virtual_memory_allocation** (small-fiber supplied-stack boundary), **compute_meta_clear_classification**, **texture_cache_image_overlap**, **texture_cache_htile_clear**, **buffer_cache_ranges**. Complete logs distinguish assertion/timeout/segfault. No causality to audio deletion is inferred.

Reproduce the route case with `SV_AUDIO_SOAK_GRAINS=11250`, `SV_AUDIO_EXPECT_REROUTES=2`, then explicitly run the device fixture while changing the real Windows default endpoint. A repeatable two-transition test with verified restoration and bounded recovery is still required. One observed layout transition cannot satisfy two required reroutes.

For long decode, generate a local tone with `ffmpeg -f lavfi -i sine=frequency=997:sample_rate=48000 -t 180 -c:a libopus -ac 2 long.opus`, set `SV_AVPLAYER_TEST_MEDIA` to that file and `SV_AVPLAYER_TEST_MIN_SAMPLES=8640000`, set `SV_FFMPEG_DIR` to the FFmpeg 7.x x64 shared DLL directory, then run `cargo test --locked -p sv-audio ffmpeg_end_to_end -- --ignored --test-threads=1 --nocapture`. This is decoder coverage, not real-time playback.

For the soak use `SV_AUDIO_SOAK_GRAINS=33750` and `cargo test --locked -p sv-audio --test device_regression -- --ignored --nocapture`. `tools/kyty/audio-qa-loopback.py <device_regression.exe> --output <private-dir>` additionally needs `numpy`, `psutil`, `soundcard`; it records playback loopback only, never a microphone. Its 35-second recording covers the initial probe/format cases, **not all 180 seconds** of context output. Process memory/handles are sampled for the whole run. Reject unobservable calibration rather than claiming attenuation or audibility.

Current audit disposition: short pacing becomes **180-second bounded pacing PASS**, system-leak observation becomes **bounded soak PASS**, long decode becomes **PASS**, real route-change verification is **FAIL**, and loopback attenuation remains **INCONCLUSIVE**. Every other risk in the complete historical matrix below remains open or bounded exactly as stated: in particular actual title clock/lip-sync, ACM/AJM semantics, acoustic ambisonics, multichannel speaker mapping, controller transport and guest TLS teardown are not certified.

Qt and Rust-fixture availability and the Debug compile/link failure from the first checkpoint are **resolved**, not current blockers. Full CTest/historical Python failures, actual title/hardware/platform coverage and the protected `AGENTS.md` ownership sentence remain unresolved. The instruction-file correction was denied by the approval mechanism and was not bypassed. Findings and reproductions are routed to orchestration card `t_6fc55c0b`; no nonexistent specialist cards or self-assigned follow-ups are claimed. **This task is not accepted while these criteria remain open.**

## Initial checkpoint — historical, superseded by current results above

**Initial verdict: PARTIAL PASS.** The following tables describe the first checkpoint only; unresolved risk explanations remain relevant, but resolved failures and initial counts are not the current result.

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
