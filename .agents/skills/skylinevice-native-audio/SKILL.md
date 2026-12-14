---
name: skylinevice-native-audio
description: Use when migrating SkylineVice audio to native SDL3.
version: 1.0.0
author: Hermes Agent
license: MIT
metadata:
  hermes:
    tags: [skylinevice, audio, sdl3, migration]
    related_skills: [rust-patterns, skylinevice-retail-boot]
---

Start PS5 static work with Zword from the repository root (`docs/howto/zword.md`). Use `py -3.12 -B tools/zword/retail.py` with `lookup` for a site, `decompile` for a verified entry and `site` for original bytes. Follow the title caller to the audio buffer producer and the completion path. Check register assignments against the actual console import before naming a parameter.

## When to Use

Use for SkylineVice native audio routing, codecs, media lifecycle, deployment or verification.

# SkylineVice native audio boundary

## Ownership

Keep the title mixer stock. `crates/sv-audio` owns output, AJM decode, ACM DSP, Voice bookkeeping and AvPlayer media. SDL3 owns playback; codec/media services never open an output device. Do not equate moving AudioOut/AudioOut2 with removing the whole audio layer: the audited boundary has 61 imports, including 37 codec/DSP/media/Voice entries.

Read `docs/engine/audio-native/README.md` for current ownership, `api-migration.md` for source-checked downstream APIs/configuration, and `verification.md` for current measured coverage. Migration/removal status, the audit and initial device-owner report are implementation snapshots, not the current runtime verdict.

For documentation migrations, distinguish the unchanged guest SysV imports from deleted internal C++ APIs and AnyPS5-era `sv-av` host endpoints; similar export names are not ABI-compatible aliases. Cross-check exact mappings against the installer and arena facades, and old CLI/config fields against the pre-removal revision. Sweep executing-base and AWC docs as well as audio pages, preserve labeled historical evidence, and record protected instruction-file exceptions without bypassing denied approval. Settings are first-owner `OnceLock` state, not reread on restart. Direct FFmpeg launches need an absolute `SV_FFMPEG_DIR` or the normal DLL search path; only the runner automatically stages/selects `<arena>/audio-codecs`.

## Integration invariants

- Move all imports sharing handles together. Preserve original appended IAT indices; append new entries rather than reorder. Cross-check PLT bytes and GOT displacements against the real ELF and carrier, not names alone.
- Export dependency-crate APIs through arena SysV facades. Remove dependency `no_mangle` attributes when forwarding under the same name; verify the actual linked DLL export table, not a source search.
- Give AvPlayer workers guest TLS through the base kernel pthread hooks. A Rust host thread is not automatically guest-capable. Wire mount resolution before playback; package members need title file callbacks or a package-aware base opener, not only a translated filename.
- Keep title callbacks outside registry/lifecycle locks. Use opaque handle tables with in-flight `Arc` references, remove handles before close callbacks, validate advertised struct length before any field read, and align FFmpeg channel-layout storage explicitly.
- Initialize audio after attachment, outside the loader lock. Retire submissions, close/join media, destroy streams, remove event watches and release the SDL subsystem reference during normal shutdown before the base releases guest TLS/files. Never do WASAPI cleanup in DLL/TLS destructors or fatal handlers. Title allocators used by media teardown need guest TLS too.

## Retiring the base audio sources

Remove the audited production sources and internal tests together with CMake targets, CTest registrations, aggregate dependencies and **hidden `.github` workflow target/filter lists**. Remove only exclusive dependency pins/links: keep SDL3 and FFmpeg for base input/window/system sounds/video/font and launcher preview; native Rust Opus is distinct from the deleted C Opus transport dependency. Record deletion as the next vendoring patch after the consumer migration; historical patches must still replay, so preserve them. Compare pristine plus the entire series with `vendor_kyty.py check`.

When migrating controller fixtures away from the retired haptics helper, observe SDL's 16-bit motor values (8-bit scaled motor times 257), retain observation-window resets and compile/link the fixture. Do not equate fixture compilation with execution or hardware coverage. Preserve unrelated controller preference writes when removing launcher audio options. Review CRLF edits for accidentally interpreted string escapes and compile the optional Qt launcher during QA; XML parsing alone cannot establish that it builds.

Run `tools/kyty/check-native-audio-removal.py --build <private-Ninja-build>` and the migration checker after deletion. Its negative inventory intentionally retains retired names. Old ignored dependency Git checkouts may remain on existing installations: exclude them from vendored-source comparison rather than deleting another worktree's caches.

## Codec deployment

Stage the complete measured FFmpeg 7.x x64 DLL set using `tools/kyty/stage-native-audio.ps1`. Pass `run-kyty.ps1 -Ffmpeg <dir>` or a staged `SV_FFMPEG_DIR`; do not compile developer-specific paths into the runtime. Missing decoder libraries must cause a real error, never a successful fake playback result. Hash-verified DLL staging is not playback verification.

## Verification

GPU-free checks:

```
py -3.12 -B tools/title-startup/tests/av/test_ps5_native_audio.py
py -3.12 -B tools/title-startup/tests/av/check_native_audio_migration.py --dll <arena.dll>
python tools/kyty/check-native-audio-consumers.py --reference-build <configured-Kyty-build>
cargo check -p sv-audio --tests --locked
```

A fresh SDL build can race MSBuild/CMake regeneration of `generate.stamp` in either profile. `CMAKE_BUILD_PARALLEL_LEVEL=1` alone is insufficient: the Rust cmake crate forwards Cargo NUM_JOBS as an explicit `cmake --build --parallel N`, overriding that environment default. For a reproducible serialized retry use `CARGO_BUILD_JOBS=1` (or `cargo -j 1`) and a second empty private target directory; preserve the first failing log, distinguish clean retries from incremental repairs, and verify both profiles before reusing a shared cache. Never overwrite the orchestrator's boot DLL.

Workers compile tests but do not execute device fixtures/title boots. The integration owner runs tests and normal unattended title playback only after the renderer coverage gate. Require actual audio capture/audibility, pause/resume, queue/latency measurements, normal shutdown and reinitialize. A present export, nonzero PCM or an optional test skipped for missing media is not a playback pass.

For post-removal QA use `docs/engine/audio-native/verification.md` and the opt-in `sv-audio/tests/device_regression.rs`. Require the actual WASAPI driver, successful sink counts, known queued-frame consumption and another consumption probe after restart; sample-clock fallback alone can satisfy cadence with zero put failures. Run `ffmpeg_end_to_end -- --ignored` explicitly with both codec/media variables: audio-only files must trigger pause from audio frames, not a video-frame counter. Report default ignored tests separately from explicit runs. Keep system leak soak, physical hotplug, controller audio and actual title audibility open until independently measured.

A full Kyty workflow-target build may expose standalone trace support and save-data Mount ABI gaps. Patch 0013 supplies a no-session trace sink only to standalone fixtures/launcher (never emulator/core) and budgets the unchanged 96-byte IR payload independently of the MSVC Debug vector control block (32 versus 24 bytes). Preserve that fixed-payload assertion; an emulator link or passing controller fixture is not a full-suite result. Do not equate `kyty_tests` with all configured executables: it omits registered `psml_tests`, `svtrace_probe_tests`, optional launcher fixtures and unregistered standalone executables. Enumerate `*_tests.exe` executable rules from the configured Ninja graph, build the complete set, then run CTest and the unregistered binaries separately with bounded deadlines. The full `shader_recompiler_compute` fixture can take about 40 seconds on this host; use a 180-second CTest deadline and rerun before classifying a 20/30-second harness timeout as a production failure. Count missing executables as NOT_RUN, never passed. Local Windows success cannot certify Linux/macOS/Qt runtime coverage.

Audit off-rate AudioOut2 side streams separately from legacy rate-converted ports: the context clock remains 48 kHz, so blindly submitting a full grain into a lower-rate side stream grows its queue even while the main bus has zero stalls/underruns. Measure each side queue and failed-put accounting; boundedness alone must not be satisfied by silently dropping or clearing PCM. For physical port-format fixtures retain a weak reference to the actual context sink and assert known queued-frame consumption per case, not only successful stream creation. Label user-configured layout transitions separately from physical endpoint changes. Require post-warmup process samples before claiming a resource soak; missing psutil or an empty observation window is unavailable coverage, never PASS.

Inspect the actual default endpoint's master dB/scalar and mute before diagnosing below-floor loopback as an audio implementation defect. A muted endpoint at minimum gain can expose a tiny nonzero tone even through an independent WASAPI control. For explicit volume QA, use a quiet temporary endpoint gain under try/finally, restore the exact original dB and mute, read them back and verify the default endpoint is unchanged. Keep pycaw endpoint control and soundcard recording in separate processes to avoid COM apartment initialization conflicts. Verify native/control amplitude, master and asymmetric per-channel ratios plus an unchanged-muted negative control; publish only digital-output coverage, never physical-speaker or title parity, and retain raw unnormalized loopback locally. Use tools/kyty/audio-qa-calibrated-output.py with the opt-in device_loopback fixture for this narrow check.

Treat a near-zero loopback control as inconclusive, not as a valid reference merely because its FFT bin is nonzero. Retain the actual floating-point capture unnormalized, require an observable independent control and native tone, and distinguish queue/resource-soak passes from output/attenuation/audibility proof. Device reroute attempts must account for the actual number of transitions and verify restoration; one layout-change log does not satisfy two required reroutes. Runtime reports must supersede old checkpoints explicitly instead of retaining resolved build/dependency failures as current blockers. On sibling consolidation, regenerate Cargo metadata: a newly added integration fixture changes declared-target and ignored counts even when production code is unchanged. Separate clean-build evidence from incremental final-branch reruns and source-identical inherited C++/site results; preserve tree hashes and the exact tested source revision. Parse custom `harness=false` fixture output independently of libtest summaries: an exit-zero `SKIP: no local program dump` is unavailable coverage, not a pass, and successful custom-main fixtures are additional to the printed libtest/doc-test result count. Describe the 88 legacy format/rate cases as stream-open/API coverage unless per-case consumption was actually asserted; the separate 48 kHz queue probe and 16 AudioOut2 consumption cases do not prove every legacy case drains.
