# Audio-only verification — t_775454b6

## Verdict and revision

**Partial verification with reproduced failures; not audio parity acceptance.** Both requested inputs were available. Tested source: `4be3820a8fd139ef51b352271a5df89311e8a92e` (includes final removal/QA baseline `5cce4d74`). Subsequent report-only commits do not change the tested source. Full-workspace/C++/platform builds belong to the sibling build lane; this lane built and exercised `sv-audio` in an initially empty private target.

Native routing is established statically for all **61 imports / 122 direct sites**, and the Rust owner exercised actual **WASAPI** output. It is **not established by an actual title run**. “PCL” is the audit’s inferred label for engine PCM through the native Rust owner, not a separately identified API. No title boot, renderer-gate bypass, microphone capture or Windows default-endpoint change occurred here.

Key outcomes:
- **104 unit tests pass; 3 explicitly ignored by default.** Each required media/device fixture was invoked explicitly. The known-bug probe was also invoked explicitly and failed as expected; its failure remains a failure, not a green ignored-test count.
- **88 legacy PCM/rate cases**, **16 AudioOut2 PCM/channel/order cases** with real per-case queue-consumption checks, **four configured route transitions**, and a **33,750-grain** physical soak pass.
- Soak: **181.316879 s** nominal 180 s; zero measured physical underruns/stalls/refused puts; Push p50/p95/p99/max **0.732 / 10.481 / 32.308 / 73.651 ms**. These are Push execution costs, not end-to-end sound latency.
- Bounded resource observation: **+647,168 private bytes / 0 handles** after warmup, 739 samples; clean normal shutdown and restart consumption pass. Not a heap-profiler or guest teardown certificate.
- **AR-01 remains a real failure:** a 44.1k AudioOut2 side stream accumulates **236,117 frames / 5.354127 seconds** of backlog after 59.952 virtual seconds.
- **AR-02 fixed:** off-rate side-stream failed puts were invisible. Mono/stereo refusal and pause/resume tests failed before and pass after the diagnostic repair.
- **AR-03 retained:** one dummy paused-clock timing failure, then a passing exact-binary retry. The failed run is not replaced or hidden.
- Physical attenuation/actual-title audibility and lip-sync, true hotplug, hardware speaker isolation/controller audio remain **not certified**.

## Environment, provenance and capabilities

- **platform:** Windows-11-10.0.26200-SP0
- **machine:** AMD64
- **start:** 2026-12-10T19:32:56+0100
- **finish:** 2026-12-10T19:37:20+0100
- **rustc:** 1.98.1 (48a229cea 2026-09-01)
- **cargo:** 1.98.1 (797e8a9bc 2026-08-05)
- **sdl:** sdl3 0.23.0 / sdl3-sys 0.7.3 / SDL 3.4.20
- **driver:** wasapi
- **default_endpoint:** SPDIF-Schnittstelle (USB SPDIF Adapter), 2 channels, reported hardware rate 96kHz; native context 48kHz
- **build:** Initially empty private audio-only Cargo target, Debug; no shared boot DLL writes
- **system:** Windows 11 build 26200; no title/device selection changes; no microphone captured

Build was `cargo test --locked -p sv-audio --no-run`, private `target/audio-regression/cargo`, serialized CMake and four Cargo jobs. The final harness rebuilds before selecting binaries, requires a committed audio source/harness tree, hashes test executables/media/DLLs, rejects duplicate binaries and zero-test runs, bounds every process, and requires actual post-warmup samples for a resource-soak result. Existing linker CRT warnings are retained in logs; no warning-free build claim. FFmpeg 7.x x64 shared DLLs were loaded read-only from the implementation lane, and generated AAC/video MP4, 44.1k MP3 and 48k Opus assets from prior QA were hash-recorded. No game media is packaged in this artifact.

Capabilities are derived from repository code, not a guessed hardware list:
- `legacy.rs::format/open`: IDs 0/1/2 = s16 mono/stereo/eight-channel non-STD; 3/4/5 = corresponding f32; 6/7 = eight-channel s16/f32 STD. Rate zero is rejected, but there is **no finite rate allowlist**. Tested rates: **8,000; 16,000; 22,050; 24,000; 32,000; 44,100; 48,000; 88,200; 96,000; 192,000; 384,000 Hz**. This does not certify every nonzero integer rate accepted by the ABI.
- `out2.rs::data_format/port_create`: low nibble 0=f32, 1=s16; channel count in bits 8..15, STD flag 0x80. Tested complete intended 1/2/6/8-channel matrix at 48k with both representations and order flags. Other accepted channel counts are a logged first-eight fallback, **not complete 12/16-channel mapping**. Object ports require mono 48k. Off-rate channel streams exist but fail long-run boundedness (AR-01).
- `sdl.rs`: streams receive f32; SDL converts/resamples to the device. Default playback migration is delegated to SDL, with an audio-device event watch and one-second device-set poll. `Settings` selects Auto/TV/SoundBar/AVReceiver/Headphones; arbitrary non-default endpoint selection is absent. Route generation changes on output-class/3D changes, not guaranteed every same-layout endpoint switch.
- `ajm` supports native MP3/Opus, not every former Kyty codec. AvPlayer dynamically queries the installed FFmpeg decoder set. MP4-family/WebM/HLS classification is present; WebM restricts audio to Opus/Vorbis. Only the recorded AAC/MP3/Opus host files are executed here. No all-codecs/all-containers claim.
- No HRTF/HRIR, complete height-bed fold or console-format speaker-coefficient payload is implemented. Headphones use stereo decode; 3D defaults off; Set3DLatency stores values without imposing output delay. Unnormalized downmix can exceed full scale.

## Scenario procedures and results

Each scenario separates its expected behavior from the actual observation. Evidence filenames refer to the attached archive’s `final/` directory unless prefixed `inherited-`; `offrate-refusal-before.log` is retained from the RED run.

### S01 — Inputs and installed ownership: PASS_STATIC

- **Procedure:** Read the supplied audit and final removal code; run migration, removal and real-ELF boundary scripts.
- **Expected:** Both inputs exist; all audited imports owned natively and retired registration absent.
- **Observed:** Audit exists at 1d7f60e8 lineage; removal e10dd7bd and later QA 5cce4d74 are ancestors. 61 PLT/GOT identities and 122 direct sites verified; zero external retired-source references, nine targets absent. Runtime title invocation remains unproven.
- **Evidence:** `audio-boundary.log`, `migration-source.log`, `removal-source.log`

### S02 — Initialization, shutdown and restart: PASS_FIXTURE

- **Procedure:** Run real WASAPI fixture, dummy lifecycle and explicit post-shutdown queue probe.
- **Expected:** Native SDL reference releases once; reopen works and real frames drain.
- **Observed:** Real probe 48,000 -> 36,000 queued frames in 250 ms, both initial session and restart; zero registered streams remain at normal shutdown. Dummy retained-stream teardown/reinit passes on retry. Actual guest TLS/base teardown not executed.
- **Evidence:** `physical-soak.log`, `dummy.log`, `dummy-rerun.log`. **Issues:** AR-03, AR-04

### S03 — All defined legacy PCM format IDs: PASS_API

- **Procedure:** Submit quiet synthetic PCM for IDs 0..7 at eleven rates, null-flush, then close each.
- **Expected:** Each case creates a real sink and submits/drains without failed puts.
- **Observed:** 88 cases pass: signed s16 and f32 mono/stereo/eight-channel non-STD plus eight-channel STD. Aggregate counters zero stalls/refusals. No acoustic channel-isolation recording.
- **Evidence:** `physical-soak.log`, `units.log`

### S04 — Supported sample-rate domain: PARTIAL

- **Procedure:** Exercise rates 8000,16000,22050,24000,32000,44100,48000,88200,96000,192000,384000 Hz for all eight legacy formats; inspect rate validation.
- **Expected:** Rate-domain claims match source; representative conversion paths play through a device.
- **Observed:** All 88 representative cases pass. Legacy rejects zero but accepts arbitrary other u32 rates without a finite supported-rate list; not every integer rate was exercised and sink fallback prevents claiming all accepted rates work. Off-rate AudioOut2 has separate failing coverage.
- **Evidence:** `physical-soak.log`, `known-issue-AR-01.log`. **Issues:** AR-01

### S05 — AudioOut2 PCM/channel/order variants: PASS_API

- **Procedure:** Run device_routes for 1,2,6,8 channels x s16/f32 x STD/non-STD at 48k; hold only weak observations of actual context sinks.
- **Expected:** Each of 16 cases opens a live sink and a known queue drains, not sample-clock fallback.
- **Observed:** All 16 pass. Queued frames 1,920 or 2,144 -> 0 after 150 ms. Title inputs convert in CPU; actual SDL context stream remains 48k float in the bus layout. Values are queue-consumption proof, not exact acoustic samples.
- **Evidence:** `physical-context-formats-routes.log`, `units.log`

### S06 — Simultaneous playback and mixing: PASS_FIXTURE

- **Procedure:** Run 8-channel bed plus 36 ACN/SN3D mono ports in one context alongside a separate 44.1k legacy thread.
- **Expected:** All admitted grains submit, software accumulation/gains match numeric oracles, concurrent stream terminates.
- **Observed:** 33,750 context grains plus 400 concurrent legacy blocks complete. Unit gain/reorder/ambisonic tests pass. No reference spatial capture.
- **Evidence:** `physical-soak.log`, `units.log`. **Issues:** AR-04

### S07 — Long real-time streaming: PASS_BOUNDED

- **Procedure:** Set SV_AUDIO_SOAK_GRAINS=33750 and run opt-in physical fixture.
- **Expected:** 180 s nominal data advances at bounded real time without stalls/refused puts/underruns.
- **Observed:** Context loop 181.316879 s (0.7316% beyond nominal), 33,750 grains, zero underruns/stalls/failed puts. Total process case 196.47 s includes rate matrix and restart. This is generated PCM, not game archive streaming.
- **Evidence:** `physical-soak.log`, `execution.json`

### S08 — Long-media decode lifecycle: PASS_DECODER

- **Procedure:** Use actual FFmpeg 7.x DLLs and generated 180 s Opus with MIN_SAMPLES=8640000; explicitly run ignored media test.
- **Expected:** All samples returned; pause/resume, seek, stop, close and title-owned buffer retirement work.
- **Observed:** 9,001 audio frames, 8,640,000 samples/channel, nonzero s16; test passes. Decode is faster than real time and not physical long-file playback.
- **Evidence:** `media-long-opus.log`

### S09 — Pause and resume: MIXED

- **Procedure:** Pause actual output during grains 600..799, resume; independently run dummy 40-paused-grain timing and media gates.
- **Expected:** No new submissions while paused; residual device queue may drain; title clock stays real-time; held media gates obey pause.
- **Observed:** Physical/API and media checks pass. Dummy first run fails: 40 paused grains take 1.0275226 s versus 0.15..0.5 expected; exact binary retry passes. No threshold weakened; scheduling causality not established.
- **Evidence:** `physical-soak.log`, `dummy.log`, `dummy-rerun.log`, `units.log`. **Issues:** AR-03

### S10 — Volume and numerical conversion: PARTIAL

- **Procedure:** Exercise per-channel legacy/AudioOut2 gains, integer unity=32768, master mute/restore; inspect existing calibrated loopback.
- **Expected:** Numerical gain correct; physical attenuation requires measurable independent control/native signal.
- **Observed:** Numeric tests and mute/restore API pass. Earlier control 7.9245e-7/native 1.3633e-8 are below 1e-5 floor; physical attenuation and speaker silence NOT established. No new loopback certification claimed.
- **Evidence:** `units.log`, `physical-soak.log`, `inherited-loopback-measurements.json`. **Issues:** AR-04

### S11 — Configured output layout changes: PASS_SETTINGS

- **Procedure:** Run actual SDL context through explicit TV baseline -> SoundBar -> AvReceiver -> Headphones -> TV; restore Auto.
- **Expected:** Reopen native bus and publish correct channel class/reroute count.
- **Observed:** Four changes pass with bus channels 6/8/2/2 and title generation/reroute counts 1/2/3/4. Windows default endpoint never changed; this is not physical hotplug.
- **Evidence:** `physical-context-formats-routes.log`

### S12 — Physical default-device change / cable hotplug: NOT_CERTIFIED

- **Procedure:** Review earlier bounded real-default switch attempt and source event-watch/poll route behavior.
- **Expected:** Two transitions, restored endpoint, bounded recovery and correct title counters; cable loss/recovery measured separately.
- **Observed:** Earlier attempt failed required reroute assertion, logged one layout transition and one underrun. Not repeated in this lane; physical cable changes unavailable. Current source relies on SDL default migration and reports layout generation only when output/audio3d class changes.
- **Evidence:** `inherited-device-change.log`, `units.log`. **Issues:** AR-05

### S13 — Threading and in-flight retirement: PASS_FIXTURE

- **Procedure:** Run port-replacement/push concurrency, shutdown-while-waiting, media close/reentry and real concurrent legacy/context output.
- **Expected:** No deadlock, double free or callback under lifecycle lock; in-flight resources retained until retirement.
- **Observed:** Unit concurrency tests and real concurrent streams pass; processes terminate within bounded deadlines. No race detector and no actual title guest TLS cleanup measured.
- **Evidence:** `units.log`, `physical-soak.log`. **Issues:** AR-04

### S14 — Resource growth / clean exit: PASS_BOUNDED

- **Procedure:** Sample physical fixture process every 250ms; compare 45..60s warm window to last 40 samples; destroy/reinitialize; check process exit.
- **Expected:** Private growth <16MiB; handles <10; no live SDL streams after owner teardown; no hang.
- **Observed:** 739 samples, +647,168 private bytes, zero handle growth, thread range 1..10, exit 0. Stream ownership checks pass. This is bounded observation, not leak-detector/sanitizer certification.
- **Evidence:** `process-observation.json`, `physical-soak.log`

### S15 — Latency and underrun telemetry: PARTIAL

- **Procedure:** Record each of 33,750 context Push durations plus max, real queue-consumption probes and stats.
- **Expected:** Bounded cadence and observable failures; actual end-to-end latency/lip-sync separately measured.
- **Observed:** Push ms p50=0.732 p95=10.481 p99=32.308 max=73.651; excludes PCM attribute/mix work before Push. Physical context/legacy counters zero; one dummy underrun occurred in failed timing run. Configured 40ms target rounds to whole grains; it is not measured end-to-end latency.
- **Evidence:** `physical-soak.log`, `dummy.log`, `units.log`. **Issues:** AR-03, AR-04

### S16 — Off-rate AudioOut2 queue boundedness: FAIL

- **Procedure:** Explicit ignored one-minute queue regression: full 256-frame 44.1k side grain on each 48k context tick.
- **Expected:** No clears/drops; side stream queue remains <=16 grains with correct rate/duration contract.
- **Observed:** 236,117 frames / 5.354127 seconds queued after 59.952 virtual seconds; all 2,880,000 frames submitted, zero clears. Main-context zero counters would miss this latency/memory growth. Title main/object ports use 48k; legacy movie rate path is independently paced.
- **Evidence:** `known-issue-AR-01.log`. **Issues:** AR-01

### S17 — Off-rate refusal diagnostics repair: FIXED

- **Procedure:** Add mono/stereo fake-sink refusal/pause/resume regression, execute before and after production helper change.
- **Expected:** A genuine failed put increments diagnostics; intentional pause does not; resumed frames accepted.
- **Observed:** Before: test exits 101, observed put_failures=0 expected=1. After: passes inside 104-test unit suite, both mono and stereo. Queue-growth AR-01 is not fixed by this diagnostic change.
- **Evidence:** `offrate-refusal-before.log`, `units.log`. **Issues:** AR-02

### S18 — Codecs and service behavior: PARTIAL

- **Procedure:** Explicit actual AAC/video MP4, 44.1k MP3, 48k Opus and long Opus tests; AJM/ACM/Voice unit checks.
- **Expected:** Real decode, sample conversion and lifecycle work; unsupported services not reported passing.
- **Observed:** All four media runs and native unit suite pass. AJM supports MP3/Opus only and synchronous scheduling; resample/gapless semantics, real-title ACM packing/reverb, package-backed media callbacks, HLS/WebM/Vorbis and launcher ATRAC9 parity not certified.
- **Evidence:** `media-regression-mp4.log`, `media-regression-mp3.log`, `media-regression-opus.log`, `media-long-opus.log`, `units.log`. **Issues:** AR-04

### S19 — Actual title startup/audio/lip-sync/guest shutdown: NOT_RUN

- **Procedure:** Review pre-existing renderer gate output and require normal startup with matching arena/bridge/plan before recording title sound.
- **Expected:** Native provider is reached by actual title, audio captured, normal guest shutdown/restart succeeds.
- **Observed:** No title boot by this lane. Inherited gate capture reports 2,414 uncovered edges / 274 entry points; it is a prior checkpoint, not a fresh current census. Host fixtures never substitute for this requirement. PCL remains a label inferred as native engine PCM, not a verified separately named module.
- **Evidence:** `inherited-boundary-coverage.log`. **Issues:** AR-04

### S20 — Unsupported/hardware-specific features: UNSUPPORTED_OR_NOT_TESTED

- **Procedure:** Derive capabilities from layout/settings/owner/media source and inspect available devices.
- **Expected:** Dropped features and unavailable hardware tests remain explicit.
- **Observed:** No arbitrary non-default device selector, HRTF/HRIR, complete 12-channel/height-bed mapping or title-memory speaker coefficient tables. Controller speaker/audio-haptics transport and 7.1 speaker isolation not tested; enumeration alone is not use. Windows x64 only here.
- **Evidence:** `units.log`, `physical-soak.log`. **Issues:** AR-04, AR-05

## Complete audit risk map

All 15 rows of the supplied audit’s section 6 are mapped below. These are bounded dispositions, not a blanket PASS.

| Risk | Status | Scenarios | Disposition |
|---|---|---|---|
| R01 The title's audio clock is the blocking push | PARTIAL | S06, S07, S15, S19 | Physical context clock bounded; actual title scheduling and skipped grains not captured. |
| R02 Latency | PARTIAL | S15, S19 | Measured Push cost is not end-to-end output latency; no intro lip-sync result. |
| R03 Grain size | PASS_FIXTURE | S05, S06, S07 | 256-frame/depth-two contract exercised, including virtual NOT_READY tests and actual queue consumption. |
| R04 Two SDL3 copies | PASS_STATIC_ONLY | S01, S02, S19 | Retired title providers absent and explicit native lifecycle present; two static SDL copies still exist for unrelated base functions; no title OS-session trace. |
| R05 Thread and lock order | PASS_FIXTURE | S13, S19 | Concurrency/lifecycle fixtures pass; actual guest TLS callback teardown remains unverified. |
| R06 Buffer lifetime | PASS_UNIT | S13 | pcm_is_copied_when_set_and_consumed_by_the_push passes; no deferred stack-buffer read substituted. |
| R07 Ambisonic decode quality | PARTIAL | S06, S20 | Numerical SH/decoder tests pass; no console/OpenAL acoustic parity; headphones use stereo decode, not HRTF. |
| R08 Channel layout | PARTIAL | S05, S11, S12, S19 | 16 input variants and four configured layouts pass; default-switch and actual title settled layout not certified. |
| R09 8-channel order | PASS_NUMERIC_ONLY | S03, S05, S20 | Non-STD side/back swap unit check passes; no physical 7.1 speaker-isolation measurement. |
| R10 Sample format | PARTIAL_FAIL_OFFRATE | S03, S04, S05, S16, S17, S18 | PCM and codec fixtures pass, but accepted off-rate AudioOut2 has reproducible unbounded queue; refused-put observability fixed. |
| R11 Device hot-plug | NOT_CERTIFIED | S12 | Default SDL migration/event/poll path exists; prior physical verification failed, cable loss/recovery untested. |
| R12 Haptics regression | NOT_TESTED_HARDWARE | S20 | Controller routing/envelope math tested only; actual pad speaker and actuators not heard/measured. |
| R13 Loss of a working reference | NOT_COMPARED | S01, S19 | Patched no-plan executable intentionally has no title audio; no stock/native title A/B performed. |
| R14 Platform paths | WINDOWS_ONLY | S01, S18, S20 | Measured x86_64-pc-windows-msvc; no Linux/macOS runtime or backend results. |
| R15 Stale documentation and tests | PARTIAL | S01 | Current audio docs exist and historical audit is labelled; stale protected AGENTS ownership sentence and general legacy Python suite belong to consolidation/build siblings, not falsely certified here. |

## Behavioral differences and added service risks

| Difference | Status | Scenarios and limits |
|---|---|---|
| B01 One mixed SDL stream per context instead of one per port | PASS_FIXTURE | S06, S07: Native mix observed through real SDL consumption, not acoustic equality. |
| B02 Real-queue pacing replaces modeled wall-clock queue; explicit normal SDL shutdown replaces process lifetime | PASS_FIXTURE | S02, S07, S15: Guest teardown and end-to-end latency still need normal title run. |
| B03 Default channel class replaces Kyty output configuration; native fixed user settings supported | PASS_SETTINGS | S11, S12: No arbitrary endpoint selection; same-layout endpoint migration not a guaranteed title reroute event. |
| B04 Native ambisonics replace OpenAL; no binaural/HRTF; non-normalized downmix drops stereo LFE | PARTIAL | S06, S20: Potential loud-content clipping remains; no acoustic reference. |
| B05 Speaker array lifetime/layout supported, no console coefficient payload or 12ch height fold | UNSUPPORTED | S20: Neither coefficient getter nor 12ch bed is used by audited title; not full API parity. |
| B06 PCM controller transport or rumble envelope replaces old controller audio helper | NOT_TESTED_HARDWARE | S20: Routing math passes; controller sound/actuator output unverified. |
| B07 Native AJM MP3/Opus decoder and synchronous batch scheduling | PARTIAL | S18: No asynchronous priority/timeout, resample/gapless or other-codec parity. |
| B08 Native ACM now computes FFT/convolution, replacing earlier success-with-no-output | PASS_MATH_ONLY | S18: Real title spectrum/binary16/reverb layout assumptions not verified. |
| B09 Native AvPlayer FFmpeg 7.x shared DLLs and guest worker/mount hooks | PARTIAL | S08, S18, S19: Generated host-file AAC/MP3/Opus pass; actual title callback/package media and TLS remain open. |
| B10 Pause stops future queuing while residual device queue plays out | MIXED | S09, S10: Not immediate physical silence; dummy timing failure retained, no physical attenuation proof. |
| B11 Audio3d default off; Set3DLatency stores values but does not apply output delay | PASS_STORAGE_ONLY | S18, S20: Latency API storage tests are not latency behavior parity. |

## Fixes and reproducible follow-ups

Identifiers below are durable issues on this task, routed to existing orchestration **t_6fc55c0b**, comments **119/120**, and downstream consolidation **t_b596449b**. Only `default` is configured, so no fictitious specialist task/profile or self-assigned follow-up was created. The consolidation owner must retain these issue IDs and route implementation/hardware work; this verification phase is not final parity approval.

### AR-01 — OPEN_REPRODUCED: Off-rate AudioOut2 side queue grows without bounded duration/backpressure

- **reproduction:** cargo test --locked -p sv-audio offrate_stream_queue_stays_bounded -- --ignored --test-threads=1 --nocapture
- **expected:** Correct per-rate frame contract, bounded queue, no silent clears/drops or slowing all 48k work.
- **observed:** 236117 frames/5.354127s pending after 59.952 virtual seconds.
- **scope:** Larger duration-contract change, not the title main 48k path or legacy movie stream; routed rather than guessed.

### AR-02 — FIXED: Failed put return values in off-rate side streams were discarded

- **fix:** put_own_stream accounts actual refusals once per attempted grain; deliberately paused/deviceless sinks are not failures.
- **verification:** Before failed 0 vs 1; mono/stereo pause/resume refusal test now passes inside 104-unit run.

### AR-03 — INTERMITTENT_RETAINED: Paused dummy cadence exceeded existing deadline once

- **reproduction:** Repeat exact built sv_audio test binary sdl_dummy --ignored --test-threads=1 --nocapture under controlled idle/load conditions.
- **observed:** 40 paused grains took 1.0275226s vs 0.15..0.5; unchanged exact binary retry passes.
- **scope:** Do not widen thresholds without measuring scheduling/clock behavior; compiler load observed later is correlation only.

### AR-04 — OPEN_COVERAGE: Title/acoustic/end-to-end latency/guest-TLS proof missing

- **reproduction:** Independently observable output-loopback control and native tone; then normal title boot with matching final owner set, plan, bridge and FFmpeg. Capture intro/menu, lip-sync and clean guest shutdown.
- **expected:** Signal above calibration floor, source attribution and actual normal-title/native import invocation.
- **scope:** Existing renderer milestone not bypassed; no all-platform or actual-title certificate.

### AR-05 — OPEN_HARDWARE_VERIFICATION: Real default-route attempt did not satisfy two transitions; hardware hotplug/controller/multichannel proof absent

- **reproduction:** SV_AUDIO_SOAK_GRAINS=11250 SV_AUDIO_EXPECT_REROUTES=2 physical fixture with actual two verified endpoint transitions and restoration; separately test cable loss/recovery and 7.1/controller output.
- **expected:** Correct title route updates where layouts differ, bounded recovery and measured continuity; distinguish same-layout endpoint identity from layout counter.
- **observed:** Inherited one layout transition and one underrun, assertion failed. Four native setting changes pass but are not hardware transitions.

## Reproduction

Run from this committed checkout, using explicit absolute native Windows paths for Cargo target directories (the host shell is MSYS):

```powershell
python tools/kyty/audio-regression-run.py --target target/audio-regression/cargo --codecs <FFmpeg7-x64-DLL-dir> --media <generated-QA-media-dir> --output target/audio-regression/final
# Inputs: regression.mp4, regression.mp3, regression.opus, long.opus (180 s / 48 kHz).
# The current full harness exits nonzero for AR-01; it still runs subsequent cases.
# Do not remove AR-01 or silently skip unavailable media/device tests to make it green.
cargo test --locked -p sv-audio offrate_stream_queue_stays_bounded -- --ignored --test-threads=1 --nocapture
python -B tools/title-startup/tests/av/test_ps5_native_audio.py
python -B tools/title-startup/tests/av/check_native_audio_migration.py
python -B tools/kyty/check-native-audio-removal.py
```

The unit default suite contains three ignored tests: dummy output, required real-media case, and the known AR-01 regression probe. Their explicit results are recorded independently. Final raw execution has **seven passing invocations and two failing invocations** (AR-01 and initial dummy timing); the separate unchanged-binary dummy retry passes. No whole-harness-green claim.

## Artifact and downstream acceptance

`audio-regression-t_775454b6.json` contains the same 20 scenarios, 15 audit risks, 11 behavioral differences, five issues, exact executed commands/counts, binary/media/DLL SHA-256 values and measurement summary. The evidence ZIP includes raw logs, source build logs, process samples, a copied input audit, selected prior gate/route/loopback evidence and this report. It excludes generated media, game data, codec binaries and raw system loopback. `manifest.json` hashes the archive payload; packaging is CRC checked.

Independent read-only review accepted the production helper and identified false-pass risks in the first harness/physical test. The final revision adds per-case actual-sink consumption, a fixed initial layout, bounded NOT_READY retries, required process observations, an explicit known-failure invocation and rebuild/clean-source prerequisites. No same-card review is requested because the pre-created consolidation/review pipeline depends on this phase.

**Still required before acceptance:** AR-01 closure; resolve/characterize AR-03 without weakening tests; independently observable output/attenuation and actual title/lip-sync/guest teardown; true endpoint/hotplug/controller/multichannel coverage. Full build/platform and current-architecture documentation acceptance remain with the sibling/consolidation cards. This report does not certify those criteria.
