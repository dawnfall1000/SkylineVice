# Kyty audio removal — consolidated verification

**December 10, 2026 · Task `t_b596449b` · Verdict: NOT ACCEPTED for full-test / all-platform / title-audio parity.**

The verification/reporting phase is complete; the larger acceptance criteria are not. Passing builds, mathematical tests and consumed device queues must not be relabelled audible title playback. Every configured target and CTest case is indexed in [the target matrix](verification-targets.md); machine evidence is in [verification-results.json](verification-results.json).

## December 11 supplemental output verification

A new [calibrated digital-output receipt](qa-resume-t_03397fcb.json) closes the **48 kHz stereo legacy AudioOut output/volume observability** portion of AR-04. The live default SPDIF endpoint was muted with endpoint gain −96 dB. An independent WASAPI control at that state remained below the existing `1e-5` signal floor; the negative run correctly exits 1. This is a new observation, not proof of the endpoint settings during December 10's recordings.

With explicitly temporary quiet −30 dB endpoint gain and mute disabled, the independent control and native `sv-audio`/SDL3 output each measure **0.000632459** amplitude at 997 Hz in both channels. Measured master-quarter gain is **0.250000**; per-channel quarter/half gains are **0.250000 / 0.500000**; master mute produces zero captured signal. Every native invocation ran one passing device test. The original −96 dB/muted state was restored and read back; the default endpoint was unchanged. No microphone or physical-speaker audibility measurement is involved.

Reproduce using the QA venv with `numpy`, `soundcard`, `psutil`, `pycaw` and their dependencies:

```powershell
$env:CARGO_TARGET_DIR = '<private-existing-audio-cache>'
$env:CARGO_BUILD_JOBS = '1'
cargo test --locked -p sv-audio --test device_loopback --no-run
# Substitute the exact executable emitted by Cargo; this flag temporarily changes
# only the existing default endpoint's volume/mute and restores them in finally.
python tools/kyty/audio-qa-calibrated-output.py --binary <device_loopback.exe> --output <private-output> --temporary-endpoint-db -30
# Omitting the flag leaves endpoint settings untouched. On the observed muted
# endpoint this exits 1: a correct negative control, not a playback pass.
```

The witness was built and run at `0c60a3b4`; the subsequent Python type annotation is nonfunctional. Production audio/bridge/base sources remain identical to `6242b5df`. Fresh audio library tests pass **104/0/3 ignored**; explicit AR-01 still fails with **236117 frames / 5.354127 seconds** queued. Fresh source/boundary/migration/removal/vendor checks pass. No full workspace, other-platform, physical hotplug or title boot was rerun. The new `device_loopback` Cargo target adds one default-ignored device test; **the December 10 counts below describe that snapshot, not the new target inventory**. Raw unnormalized loopback remains local, not in the published evidence.

AR-04 remains open for actual-title import invocation/audio/lip-sync, acoustic output and guest-TLS teardown; digital legacy volume proof is no longer an unavailable subcase. All other unresolved issues and overall NOT ACCEPTED verdict remain. Historical results below are retained rather than rewritten as new executions.

## Revision, integration and evidence authority

The final combined **runtime source verified is `6242b5df621103a8a70121a9c0883abfcd5aeb53`** on `wt/t_b596449b`. All three parent handoffs are ancestors:

| Parent | Integrated revision | Evidence retained |
|---|---|---|
| Architecture/API migration | `284ca90c2ffc998f98b6fccc5d9d86406e02f601` | [Current architecture](README.md), [API/configuration migration](api-migration.md), changelog, executing-base/AWC corrections |
| Audio regression | `4b90c88bfa3a5855b2a15d2f086c3dc8a387fad8` | [20-scenario/15-risk/11-difference report](audio-regression-t_775454b6.md), its [JSON](audio-regression-t_775454b6.json), original raw logs |
| Clean builds/full suites | `79da360889f5b6337c36b2a51086506520887dc6` | [Build report](build-test-verification.md), [146 command records](build-test-results.json), [configured inventory](build-configuration-inventory.json) |

The consolidation introduces no runtime algorithm change beyond the integrated AR-02 repair. New report/documentation commits after the verified source do not constitute fresh clean builds. Command-start revision and tracked status are retained; later commands see documentation-only edits, not uncommitted runtime changes. The final publication commit is identified in the Kanban handoff.

**Clean versus incremental:** the build lane's second-empty-target Windows Debug/Release builds remain the clean-build evidence. Consolidation incrementally rebuilt and reran the affected full Rust/all-target/all-feature surfaces and complete explicit audio harness from this worktree using the completed parents' private caches. This is not a second clean checkout/build of the combined revision, and does not touch the live boot DLL. The audio test executables retain paths under the completed audio parent's private target, but the harness rebuilds them from this consolidation worktree before execution and records this worktree's revision and resulting hashes; the target-directory name is not the tested-source revision. Cargo jobs=1 serializes workspace builds; the existing audio harness uses its own target. Original failed SDL/MSBuild race logs are retained.

Git-tree comparisons verify that vendored C++, bridge, community site, root manifests/lockfile and standalone build fixes are identical to the build parent's tested source. The only Rust-source difference from that lane is `sv-audio`'s refusal-accounting repair and regression fixtures; those are precisely the surfaces rebuilt/rerun here. Thus C++/site/standalone results below are **inherited, source-identical**, not falsely described as rerun C++/site/standalone builds on the combined SHA. C++ source tree is `e18df908eb28c78d910d253850b989217ff1f612`, also identical at clean-build revision `556585bd` and tested fix `68f3b59a`. The archive contains `integration-proof.json`.

This report and its JSON **supersede** the earlier `verification.md`/`verification-results.json` checkpoints from `5cce4d74`. Those snapshots remain in git and in the parent evidence. In particular: current metadata is **20 packages / 66 targets**, not the build lane's pre-`device_routes` 65; the 20/30-second Release shader-compute timeout is resolved, not a current sixth Release failure. All older measurements remain labelled by revision rather than averaged together.

## Architecture and scope

The stock title mixer/graph produces PCM; its **61 imports / 122 direct callsites** are redirected atomically through arena SysV facades into native `sv-audio`. SDL3 owns playback; native Rust AJM MP3/Opus, CPU ACM and FFmpeg 7.x AvPlayer provide the codec/DSP/media services. The executing base supplies guest TLS/pthreads, mounts and files, **not the deleted title audio provider**. “PCL” is the task's label for this native PC layer; no separately identified PCL library/API is asserted.

The deleted Kyty production layer, registrations, nine targets and exclusive OpenAL Soft/LibAtrac9/C Opus dependencies remain absent. SDL3/FFmpeg have live unrelated base consumers and remain. Unchanged console import signatures are not compatible aliases of the deleted internal C++ APIs or AnyPS5-era `sv-av` host endpoints. See [migration guidance](api-migration.md) for exact exports, missing microphone/NGS2/Audio3d replacements, settings lifetime and absolute FFmpeg-path deployment.

## Build/test status on the consolidated source

| Surface | Result | Provenance / evidence / issue |
|---|---|---|
| Root Cargo all-target/all-feature builds, Debug and Release | **PASS, incremental** | 20 packages / 66 targets; 478.324s / 587.488s; `rust/combined-build-{debug,release}.log` |
| Full all-feature workspace suites, both profiles | **FAIL: each 1309 passed / 1 failed / 56 ignored** | 79 libtest/doc-test result summaries each; sole failure `recorded_mode5_thin_layout_matches_legacy` (missing real TXD inventory), BQ-01. These are not 79 distinct executed binaries. |
| Custom-main fixtures outside those summaries | **1 PASS / 1 SKIPPED per profile** | `startup_rt_trace_fixture`: actual `FIXTURE PASS`; `startup_rt_sr_lower_fixture`: exit-zero **SKIP**, missing `SR_PROGRAM_DIR` real dump. The skip is unavailable coverage, not PASS; BQ-06. |
| Default-feature suites / second-empty-target clean builds | **Inherited**, not separately repeated on combined source | Build-parent exact revision/report retained; final combined second-clean/default-only runs NOT_RUN (BQ-07). No second clean final-commit certification. |
| Arena linked DLL audio exports, both profiles | **PASS** | Successful combined builds precede each check; actual linked DLLs expose all 63 required exports. `rust/combined-exports-{debug,release}.log`, binary SHA-256 evidence. |
| Native bridge/pkgfs Kyty + Qt Debug/Release and no-bridge/no-pkgfs IPO Release | **PASS build/link/install, inherited** | All 54 configured test executables plus emulator/launcher; exact source-tree equality proved. Not a new final-branch C++ build claim. |
| Full CTest native Release / upstream-style IPO Release | **FAIL: each 74/79 pass, 5 fail** | Source-identical inherited 180-second-deadline runs; five failures: `shader_cfg`, `vdecsw`, `common`, `kernel_file_system`, `user_service`; BQ-02. |
| Full CTest Debug | **FAIL: 67/79 pass, 12 fail** | Same five plus `shader_recompiler_compute`, `graphics_pipeline_rasterization`, `virtual_memory_allocation`, `compute_meta_clear_classification`, `texture_cache_image_overlap`, `texture_cache_htile_clear`, `buffer_cache_ranges`; BQ-02. |
| 17 unregistered C++ fixtures, each configuration | **16 PASS / 1 TIMEOUT** | `launcher_game_views_tests` remains offscreen timeout, BQ-03. No interactive UI pass inferred. |
| Eight standalone manifests, both profiles | **PASS build/test commands, inherited** | BVH 4P/2I, overlay 9P, SDK fingerprints 2P; other default commands have zero tests. Zero/ignored coverage explicitly remains BQ-06. |
| Community site | **PASS, inherited** | Clean `npm ci --ignore-scripts`, `npm run check`, `npm run build`; no test script exists. |
| Native boundary, migration, removal, vendor/patch replay | **PASS, combined-source rerun** | Real ELF 61 imports/122 direct sites, no external retired sources, removal inventory/9 targets and 13-patch vendor comparison; `source/*.log`. |
| Historical general AV Python invocations | **FAIL / required-input gaps, inherited** | Adapter/provider, Opus arguments, display preflight, menu ELF inputs; individual command names in target matrix, BQ-05. Not a passing general AV suite. |
| Windows hosted CI image | **NOT RUN as hosted CI** | Local Windows x64 builds/IPO approximation only; no hosted image/sccache certification. |
| Configured Linux/macOS build/test/install/package | **BLOCKED / NOT RUN** | No matching runners/SDKs; exact workflow/options and capability evidence in build-parent report, BQ-04. Non-Windows native media/runtime parity is not supported/certified by these Windows runs. |

New audio harness: **8 passing invocations / 1 failing invocation, exit 1**. Default audio units are **104P / 0F / 3I**; the three ignored unit tests are explicitly exercised separately (AR-01 still fails). The 180-second physical fixture observes **33750 grains / 179.955969s**, zero measured underruns/stalls/refused puts; Push p50/p95/p99/max **7.699/10.015/10.857/41.056ms** (not output latency), **+249856 private bytes / 0 handles**, 766 samples. Four media invocations and 16 context-consumption/four configured-layout cases pass. The inherited audio harness was 7 PASS / 2 FAIL; today's passing dummy rerun does not erase its historical intermittency.

## All audio scenarios (20)

Statuses are deliberately scoped: API/queue/math/decoder results are not acoustic or title results. Evidence paths are relative to the consolidated ZIP's `evidence/` directory, except `parents/audio.zip:` (nested original audio artifact) and tracked documentation paths. Detailed procedures/expected outcomes remain in the linked audio report and consolidated JSON.

| ID / scenario | Status | Observation | Evidence / follow-up |
|---|---|---|---|
| S01 — Inputs and installed ownership | PASS_STATIC | 61 imports/122 direct sites; migration/removal/vendor gates pass. Actual title invocation not measured. | `source/boundary.log`, `source/migration.log`, `source/removal.log`, `source/vendor.log`; — |
| S02 — Initialization, shutdown and restart | PASS_FIXTURE | WASAPI queue 48000 -> 36000 frames in 250ms both before and after restart; dummy lifecycle passes this run. Guest TLS teardown is untested. | `audio/final/physical-soak.log`, `audio/final/dummy.log`; AR-03, AR-04 |
| S03 — All defined legacy PCM format IDs | PASS_API_ONLY | All 8 legacy PCM IDs at 11 rates: 88 real-stream-open/API cases. Per-case legacy acoustic output and drain were NOT asserted; consumption proof belongs to the separate 48k probe and 16 context cases. This corrects stronger wording in the inherited scenario report. | `audio/final/physical-soak.log`; AR-04 |
| S04 — Supported sample-rate domain | PARTIAL_FAIL_OFFRATE | Representative legacy rates 8k..384k pass API checks; arbitrary nonzero ABI rates are not exhaustive coverage. Off-rate AudioOut2 fails independently. | `audio/final/physical-soak.log`, `audio/final/known-issue-AR-01.log`; AR-01 |
| S05 — AudioOut2 PCM/channel/order variants | PASS_DEVICE_QUEUE | 16 AudioOut2 48k format/channel/order cases each verify actual sink queue consumption. No hardware speaker-isolation measurement. | `audio/final/physical-context-formats-routes.log`; AR-04 |
| S06 — Simultaneous playback and mixing | PASS_FIXTURE | 8-channel bed + 36 mono object ports, 33750 context grains and 400 concurrent legacy blocks; numerical mix/gain tests pass, not acoustic equality. | `audio/final/physical-soak.log`, `audio/final/units.log`; AR-04 |
| S07 — Long real-time streaming | PASS_BOUNDED | 33750 context grains in 179.955969s; physical measured underruns/stalls/refused puts all zero. Generated PCM, not title archive streaming. | `audio/final/physical-soak.log`; — |
| S08 — Long-media decode lifecycle | PASS_DECODER | Explicit 180s Opus returns 8640000 samples/channel and 9001 audio frames. Decode/lifecycle is not physical long-file playback. | `audio/final/media-long-opus.log`; — |
| S09 — Pause and resume | PASS_CURRENT_INTERMITTENCY_OPEN | Physical pause/resume, dummy and media gates pass now. Historical exact-source dummy failure (1.0275226s vs 0.15..0.5s) plus unchanged-binary passing retry remain; AR-03 not closed. | `audio/final/dummy.log`, `audio/final/physical-soak.log`, `parents/audio.zip:final/dummy.log`, `parents/audio.zip:final/dummy-rerun.log`; AR-03, AR-04 |
| S10 — Volume and numerical conversion | PARTIAL | Numeric/per-channel/master mute/restore checks pass; inherited loopback control/native signals are below 1e-5 floor. Physical attenuation/audibility remain inconclusive. | `audio/final/units.log`, `audio/final/physical-soak.log`, `parents/audio.zip:inherited-loopback-measurements.json`; AR-04 |
| S11 — Configured output layout changes | PASS_SETTINGS | TV -> SoundBar -> AvReceiver -> Headphones -> TV gives 4 configured transitions and 6/8/2/2 bus channels. Windows endpoint unchanged. | `audio/final/physical-context-formats-routes.log`; — |
| S12 — Physical default-device change / cable hotplug | FAIL_INHERITED_ATTEMPT_NOT_CERTIFIED | Earlier required two-reroute assertion failed with one layout transition and one underrun; retained, not repeated. Physical cable hotplug remains NOT_RUN. Configured layout changes do not replace this. | `parents/audio.zip:inherited-device-change.log`; AR-05 |
| S13 — Threading and in-flight retirement | PASS_FIXTURE | Unit concurrency/reentry/in-flight retirement and parallel real streams pass; no race-detector or actual guest TLS/callback teardown certificate. | `audio/final/units.log`, `audio/final/physical-soak.log`; AR-04 |
| S14 — Resource growth / clean exit | PASS_BOUNDED | 766 process samples; post-warmup private growth +249856 bytes, handle growth 0; normal shutdown/reinit and process exit pass. Not leak-detector certification. | `audio/final/process-observation.json`, `audio/final/physical-soak.log`; AR-04 |
| S15 — Latency and underrun telemetry | PARTIAL | Push p50/p95/p99/max=7.699/10.015/10.857/41.056ms across 33750 samples, not end-to-end sound latency. Physical counters zero; historical dummy underrun/timing failure retained. | `audio/final/physical-soak.log`, `parents/audio.zip:final/dummy.log`; AR-03, AR-04 |
| S16 — Off-rate AudioOut2 queue boundedness | FAIL | 236117 frames / 5.354126984s backlog after 59.952 virtual seconds; explicit ignored probe exits 101. No PCM queue clear/drop. | `audio/final/known-issue-AR-01.log`; AR-01 |
| S17 — Off-rate refusal diagnostics repair | FIXED_VERIFIED | AR-02 mono/stereo refusal accounting regression passes in 104-unit run; historical RED fails 0 vs expected1. Queue-growth AR-01 is NOT fixed. | `audio/final/units.log`, `parents/audio.zip:offrate-refusal-before.log`; AR-02 |
| S18 — Codecs and service behavior | PARTIAL | Explicit AAC/video MP4, 44.1k MP3, 48k Opus and long Opus decode/lifecycle pass; AJM/ACM/Voice unit checks pass. Title DSP packing, AJM resample/gapless, package callbacks, other codecs/containers and preview ATRAC9 remain unverified. | `audio/final/media-regression-mp4.log`, `audio/final/media-regression-mp3.log`, `audio/final/media-regression-opus.log`, `audio/final/media-long-opus.log`, `audio/final/units.log`; AR-04 |
| S19 — Actual title startup/audio/lip-sync/guest shutdown | NOT_RUN | No final normal title startup, native-import invocation trace, sound capture, lip-sync or guest shutdown evidence. Renderer-gate checkpoint is inherited, not a fresh census; no bypass or host fixture substitutes for title coverage. | `parents/audio.zip:inherited-boundary-coverage.log`; AR-04 |
| S20 — Unsupported/hardware-specific features | UNSUPPORTED_OR_NOT_TESTED | No arbitrary named-device selector, HRTF/HRIR, complete 12/16-channel height mapping, speaker coefficient payload or microphone replacement. Hardware controller sound/haptics and 7.1 speaker isolation NOT_RUN; non-Windows native media/platform runtime not certified. | `audio/final/units.log`, `docs/engine/audio-native/api-migration.md`; AR-04, AR-05, BQ-04 |

## Every audit risk (15)

Audit section 6 is mapped one-for-one; no risk is silently dropped. Evidence is reached through the scenario IDs above and explicit per-risk paths in JSON.

| ID / risk | Status | Evidence scenarios | Disposition / issue |
|---|---|---|---|
| R01 — The title's audio clock is the blocking push | PARTIAL | S06, S07, S15, S19 | Physical context clock bounded; actual title scheduling and skipped grains not captured.  / AR-04 |
| R02 — Latency | PARTIAL | S15, S19 | Measured Push cost is not end-to-end output latency; no intro lip-sync result.  / AR-04 |
| R03 — Grain size | PASS_FIXTURE | S05, S06, S07 | 256-frame/depth-two contract exercised, including virtual NOT_READY tests and actual queue consumption. / — |
| R04 — Two SDL3 copies | PASS_STATIC_ONLY | S01, S02, S19 | Retired title providers absent and explicit native lifecycle present; two static SDL copies still exist for unrelated base functions; no title OS-session trace.  / AR-04 |
| R05 — Thread and lock order | PASS_FIXTURE | S13, S19 | Concurrency/lifecycle fixtures pass; actual guest TLS callback teardown remains unverified.  / AR-04 |
| R06 — Buffer lifetime | PASS_UNIT | S13 | pcm_is_copied_when_set_and_consumed_by_the_push passes; no deferred stack-buffer read substituted. / — |
| R07 — Ambisonic decode quality | PARTIAL | S06, S20 | Numerical SH/decoder tests pass; no console/OpenAL acoustic parity; headphones use stereo decode, not HRTF.  / AR-04 |
| R08 — Channel layout | PARTIAL | S05, S11, S12, S19 | 16 input variants and four configured layouts pass; default-switch and actual title settled layout not certified.  / AR-04, AR-05 |
| R09 — 8-channel order | PASS_NUMERIC_ONLY | S03, S05, S20 | Non-STD side/back swap unit check passes; no physical 7.1 speaker-isolation measurement.  / AR-04 |
| R10 — Sample format | PARTIAL_FAIL_OFFRATE | S03, S04, S05, S16, S17, S18 | PCM and codec fixtures pass, but accepted off-rate AudioOut2 has reproducible unbounded queue; refused-put observability fixed.  / AR-01, AR-02 |
| R11 — Device hot-plug | NOT_CERTIFIED | S12 | Default SDL migration/event/poll path exists; prior physical verification failed, cable loss/recovery untested.  / AR-05 |
| R12 — Haptics regression | NOT_TESTED_HARDWARE | S20 | Controller routing/envelope math tested only; actual pad speaker and actuators not heard/measured.  / AR-05 |
| R13 — Loss of a working reference | NOT_COMPARED | S01, S19 | Patched no-plan executable intentionally has no title audio; no stock/native title A/B performed.  / AR-04 |
| R14 — Platform paths | WINDOWS_ONLY | S01, S18, S20 | Measured x86_64-pc-windows-msvc; no Linux/macOS runtime or backend results.  / BQ-04 |
| R15 — Stale documentation and tests | PARTIAL | S01 | Maintained current pages and changelog reflect native ownership; historical checkpoints are labelled. Protected AGENTS.md still assigns audio to the base (DOC-01), and historical Python invocations fail (BQ-05); zero-stale/full-test criteria are not satisfied.  / DOC-01, BQ-05 |

## Behavioral differences and unsupported coverage (11)

| ID / difference | Status | Scenarios / limitation |
|---|---|---|
| B01 — One mixed SDL stream per context instead of one per port | PASS_FIXTURE | S06, S07: Native mix observed through real SDL consumption, not acoustic equality. |
| B02 — Real-queue pacing replaces modeled wall-clock queue; explicit normal SDL shutdown replaces process lifetime | PASS_FIXTURE | S02, S07, S15: Guest teardown and end-to-end latency still need normal title run. |
| B03 — Default channel class replaces Kyty output configuration; native fixed user settings supported | PASS_SETTINGS | S11, S12: No arbitrary endpoint selection; same-layout endpoint migration not a guaranteed title reroute event. |
| B04 — Native ambisonics replace OpenAL; no binaural/HRTF; non-normalized downmix drops stereo LFE | PARTIAL | S06, S20: Potential loud-content clipping remains; no acoustic reference. |
| B05 — Speaker array lifetime/layout supported, no console coefficient payload or 12ch height fold | UNSUPPORTED | S20: Neither coefficient getter nor 12ch bed is used by audited title; not full API parity. |
| B06 — PCM controller transport or rumble envelope replaces old controller audio helper | NOT_TESTED_HARDWARE | S20: Routing math passes; controller sound/actuator output unverified. |
| B07 — Native AJM MP3/Opus decoder and synchronous batch scheduling | PARTIAL | S18: No asynchronous priority/timeout, resample/gapless or other-codec parity. |
| B08 — Native ACM now computes FFT/convolution, replacing earlier success-with-no-output | PASS_MATH_ONLY | S18: Real title spectrum/binary16/reverb layout assumptions not verified. |
| B09 — Native AvPlayer FFmpeg 7.x shared DLLs and guest worker/mount hooks | PARTIAL | S08, S18, S19: Generated host-file AAC/MP3/Opus pass; actual title callback/package media and TLS remain open. |
| B10 — Pause stops future queuing while residual device queue plays out | MIXED | S09, S10: Not immediate physical silence; dummy timing failure retained, no physical attenuation proof. |
| B11 — Audio3d default off; Set3DLatency stores values but does not apply output delay | PASS_STORAGE_ONLY | S18, S20: Latency API storage tests are not latency behavior parity. |

## Resolved regressions versus remaining failures

**Resolved with executed evidence (not retained as current blockers):**

- **AR-02:** genuine off-rate mono/stereo failed puts are counted; paused/deviceless submission is not a failure. The original RED and 104-test GREEN results are retained. This changes diagnostics, not off-rate duration/backpressure (AR-01).
- Audio-only MP3's pause test now triggers from audio as well as video; explicit media tests fail on missing inputs instead of returning a fake success. AAC/MP3/Opus and full-length Opus pass.
- Standalone trace linkage, save-data fixture Mount ABI and fixed 96-byte IR payload budget now build in both configurations; Qt development files were provisioned and both launchers compile/link/deploy.
- All 54 configured C++ test executables are built, including PSML/trace/optional launcher fixtures omitted by the old aggregate. The missing-executable NOT_RUN checkpoint is superseded.
- The Release shader-compute case passes with a 180-second deadline; the older 20/30-second timeout was a harness limit. Release remains **five**, not six, failed CTest cases. Debug retains its own shader-compute failure.
- Wave probe workspace/standalone ripscan lock repairs pass their build/test commands. Zero-test results remain zero behavioral coverage.
- Matching symbols (11,658 rows), real shaders and format census close the earlier incompatible/missing-input failures. The genuine retained TXD inventory is still absent. Serial Cargo jobs=1 resolves the clean SDL build race in a second empty target, without erasing initial failures.

**Outstanding observed failures:** AR-01; historical AR-03 intermittency (passing now, not characterized/closed); missing TXD input BQ-01; CTest BQ-02; Qt game-view BQ-03; four historical AV Python invocations BQ-05; failed inherited physical-reroute assertion AR-05. Their causality to audio removal is not established by this report. Failure reproduction is not converted into “expected PASS”.

**Untested/blocked is separate from failure:** title audibility/lip-sync/guest TLS teardown, independently observable acoustic attenuation and actual end-to-end latency (AR-04); cable hotplug/controller/7.1 speaker isolation (AR-05); Linux/macOS (BQ-04); ignored and absent-input custom fixtures/build-only examples (BQ-06); final-combined second clean/default-only reruns (BQ-07). Unsupported API/features are listed separately in S20/B05/B07/B11 and the migration guide.

## Follow-up issue register

`AR-*`, `BQ-*` and `DOC-01` are **report issue labels, not fabricated Kanban task IDs**. All open items are routed to the real orchestration card **`t_6fc55c0b`** (AR originals: comments 119/120), with this consolidation and `t_03397fcb` as downstream verification records. The registry gives exact reproduction/closure requirements; the orchestrator owns specialist assignment. No new self-assigned or nonexistent-profile cards were created.

| Label | Status | Closure / reproduction |
|---|---|---|
| AR-01 | OPEN_REPRODUCED | Off-rate AudioOut2 side queue grows without bounded duration/backpressure — cargo test --locked -p sv-audio offrate_stream_queue_stays_bounded -- --ignored --test-threads=1 --nocapture Correct per-rate frame contract, bounded queue, no silent clears/drops or slowing all 48k work. |
| AR-02 | FIXED | Failed put return values in off-rate side streams were discarded —   |
| AR-03 | INTERMITTENT_RETAINED | Paused dummy cadence exceeded existing deadline once — Repeat exact built sv_audio test binary sdl_dummy --ignored --test-threads=1 --nocapture under controlled idle/load conditions.  Historical failure retained; combined rerun passes, not closure. |
| AR-04 | OPEN_COVERAGE | Title/acoustic/end-to-end latency/guest-TLS proof missing — Independently observable output-loopback control and native tone; then normal title boot with matching final owner set, plan, bridge and FFmpeg. Capture intro/menu, lip-sync and clean guest shutdown. Signal above calibration floor, source attribution and actual normal-title/native import invocation. |
| AR-05 | OPEN_HARDWARE_VERIFICATION | Real default-route attempt did not satisfy two transitions; hardware hotplug/controller/multichannel proof absent — SV_AUDIO_SOAK_GRAINS=11250 SV_AUDIO_EXPECT_REROUTES=2 physical fixture with actual two verified endpoint transitions and restoration; separately test cable loss/recovery and 7.1/controller output. Correct title route updates where layouts differ, bounded recovery and measured continuity; distinguish same-layout endpoint identity from layout counter. |
| BQ-01 | OPEN_INPUT_FAILURE | Real retained TXD inventory is absent — Provide a genuine SKYLINEVICE_TXD_INVENTORY with >=28 qualifying recorded layouts, then rerun both full workspace suites; never synthesize rows or weaken the assertion. |
| BQ-02 | OPEN_TEST_FAILURES | Five Release / twelve Debug CTest cases fail — Use exact named cases/XML in build artifact; ctest --test-dir <parent-configured-tree> --output-on-failure --timeout 180 -j 1. No attribution to audio removal established. |
| BQ-03 | OPEN_TIMEOUT | Offscreen Qt launcher_game_views_tests times out — Run exact recorded extra-fixture command on a UI-capable runner and diagnose the event-loop deadline; 30-second bounded run is not a pass. |
| BQ-04 | BLOCKED_RUNNERS | Configured Linux/macOS build/test/install/package coverage unavailable — Supply actual Ubuntu24.04/LLVM23 and macos15/Xcode26/Qt runners and execute configured workflow. Windows approximation does not certify hosted CI. |
| BQ-05 | OPEN_HISTORICAL_INPUTS | Four historical Python AV invocations are not green — Supply old provider/PE/Opus inputs or deliberately migrate/retire the historical tests; do not silently omit failed CLI defaults. |
| BQ-06 | NOT_RUN_OPT_IN_COVERAGE | Ignored tests, zero-test utilities and build-only examples are not runtime passes — Use individual reasons in target matrix and ignored inventory to provision real inputs/hardware and explicitly execute required opt-in cases. |
| DOC-01 | BLOCKED_PROTECTED_EDIT_APPROVAL | AGENTS.md still incorrectly assigns audio to the executing base — Obtain approval for protected instruction-file ownership correction; prior approval timeout was not bypassed. Maintained architecture pages are correct, but zero-stale-reference criterion is not met. |
| BQ-07 | NOT_RUN_FINAL_COMBINED_CLEAN_AND_DEFAULT_RERUN | Combined revision was incrementally rebuilt, not built from a second empty target; final rerun uses all features, not a separately repeated default-feature suite — If strict final-commit clean/default acceptance is required, rerun in a new private empty target with Cargo jobs=1, matching real inputs and both profiles. Parent clean/default evidence is retained at its exact older revision. |

## Documentation consistency

Reviewed maintained architecture, root README/index, executing-base notes, AWC guidance, native audio README, API/configuration migration, tools README and changelog against the actual facades/installer/settings. Current prose states native ownership, first-owner settings lifetime, retained SDL/FFmpeg consumers, no no-plan fallback, noncompatible old APIs, and missing feature/platform coverage. Migration/changelog now explicitly retain AR-01/03 and distinguish the AR-02 repair. `PROGRESS.md`'s old “with audio” observations are explicitly labelled pre-removal history, not current playback proof.

The tracked-Markdown sweep initially scanned 256 files and found 78 audio/base mentions; the raw matched lines and final focused checks are retained. Historical audit/implementation pages are deliberately labelled snapshots, not erased. A source/removal inventory can retain retired names as negative assertions, and earlier vendor patches must still replay.

**Zero stale current-architecture references is NOT confirmed:** protected `AGENTS.md` still assigns audio to the executing base. Its previous approval denial is preserved; no protected edit or alternate-path bypass was attempted. This is **DOC-01, BLOCKED_APPROVAL**, not a documentation PASS. The reviewed maintained architecture/migration/changelog pages themselves describe observed implementation and do not claim acoustic/title parity.

## Acceptance criteria

| Criterion | Verdict | Evidence / remaining gate |
|---|---|---|
| Parallel parent changes integrated | **PASS** | All three parent SHAs are ancestors; tree/blob comparisons and combined runtime reruns retained |
| Clean builds and tests pass on all configured platforms/targets | **NOT MET** | Local inherited clean builds pass; combined incremental builds pass. Full Rust/CTest remain failing; final combined second-clean/default-only reruns and Linux/macOS are unperformed. BQ-01..07 |
| Scenario/risk report with pass/fail/explicit gaps and follow-ups | **PASS — report delivered** | 20 scenarios, 15 audit risks, 11 differences; complete root/C++/CTest/standalone/platform/CLI inventory and exact evidence |
| Engine audio works through native PCL/SDL3 in the actual title | **NOT VERIFIED** | Real WASAPI fixture queues/codecs work, but AR-01 remains and normal title/attenuation/lip-sync/guest teardown evidence is absent. AR-01/03/04/05 |
| Docs/changelog reflect native architecture with no stale current references | **PARTIAL / NOT MET overall** | Maintained docs and changelog updated; protected AGENTS ownership exception DOC-01 remains |

**Release/parity acceptance remains withheld.** Completing this reporting card releases the pre-created downstream review/orchestration task; it does not approve the parent acceptance criteria.

## Evidence and reproduction

The consolidated evidence ZIP contains this report, target matrix/JSON, raw combined-revision command logs, process observations, integration-tree proofs, documentation-sweep results and the two original independently verified parent ZIPs. Parent archive integrity was rechecked with CRC and every manifest SHA-256 entry: build **340 entries / SHA-256 `311fa6701e508e8a83866872461ebfbc32fedeaaba979600adb811f104e44c0c`**; audio **26 entries / SHA-256 `1f93f0c0ae7892516aef501613ecfe501470a85eaefa40eaced56afc4dea6ce5`**. No codec DLL, generated media, game archive, title shader payload or raw system audio capture is packaged.

```powershell
# From the integrated checkout, with completed parent caches/real local inputs available:
python tools/kyty/verify-audio-consolidation.py source
python tools/kyty/verify-audio-consolidation.py rust
python tools/kyty/verify-audio-consolidation.py audio
# Each lane records exact commands, environment, source SHA, status and raw output.
# rust and audio currently return nonzero for retained failures; do not skip them to get green.
```

The source scripts and audio harness are tracked; absolute codec/media/cache paths used in this run are recorded. Missing paths require real provisioned inputs, not invented data. To use different locations, the generic build recorder and `audio-regression-run.py` accept the explicit source-documented workflow/arguments in the linked parent reports. The observed root export checks are accepted only alongside the corresponding successful build, not a stale cached DLL after a failed build.
