# Native audio migration — t_69241f05

> Implementation-phase snapshot. Current architecture: [native PCL / SDL3](README.md). Current executed results and outstanding gates: [QA verification](verification.md). Historical NOT RUN statements below describe that phase, not later QA.

## Implementation

All **61 audited imports and 122 direct call/jump sites** now route to the native Rust owner. The 24 output imports and 37 AJM/ACM/AvPlayer/Voice imports move together through `attach_ps5_native_audio.py`; the original 24 IAT indices are preserved. Regenerate the plan and use its matching arena DLL and rebuilt Kyty bridge. Stale plans fail the bridge's 61-name preflight; there is no silent fallback.

| Library | Imports | Native owner |
|---|---:|---|
| AudioOut | 5 | `guest`, `legacy`, SDL3 |
| AudioOut2 | 19 | `guest`, `out2`, SDL3 |
| AJM | 13 | `ajm`, real `opus-pure` and `nanomp3-core` decoders |
| ACM | 6 | `acm`, CPU FFT and partitioned convolution |
| AvPlayer | 15 | `avplayer`, FFmpeg demux/decode, title-owned s16/NV12 frames |
| Voice | 3 | `voice`, lifecycle/port bookkeeping |

`sv_audio_services.rs` forwards the service APIs through arena SysV exports. No duplicate no-mangle definitions remain. The DLL also exports Win64 normal-host `skylinevice_native_audio_initialize` and `skylinevice_native_audio_shutdown`.

Removed Kyty's audio lifecycle initialization and `InitAudio_1` / `InitVoice_1` registrations. The launcher preview uses FFmpeg instead of Kyty AJM, retaining SDL3 playback. Controller rumble retains its existing SDL fallback instead of the retired audio-haptics helper; native title haptics belong to `sv-audio` / `sv-input`.

The subsequent deletion phase removed the retired production layer, its eight internal test sources, CMake targets and audio-only OpenAL Soft/LibAtrac9/C Opus dependencies. SDL3 and FFmpeg remain for live consumers. See [removal report](removal-status.md) for build evidence and remaining QA.

## Lifecycle and threading

- Bridge initialization happens after attachment, outside the loader lock, before title execution. Dry-run attachment does not initialize audio.
- Native media workers use Kyty **kernel pthread** hooks, so title file callbacks have guest TLS. The mount resolver comes from the base filesystem, not the retired audio layer.
- In-flight AvPlayer calls retain `Arc<Player>`; close removes the opaque handle before callbacks. Lifecycle transitions reject conflicting reentry without holding a mutex across callbacks/joins. Events remain on calling title threads.
- Normal `KytyClose` shuts native audio down before `RuntimeLinker::Clear`. A guest-capable cleanup thread is used when the caller has no guest TLS, because media buffers have title allocator callbacks.
- Shutdown closes media, blocks new SDL streams, retires output contexts/legacy ports and waits for submissions, destroys streams, removes the event watch, then releases its single SDL audio-subsystem reference. Explicit initialize can restart it. No audio teardown runs in DLL/TLS destructors or fatal handlers.
- No-plan Kyty no longer provides title audio. Preserve a separate stock executable if an old audio reference is needed.

## Runtime codec deployment

AvPlayer needs the FFmpeg **7.x x64 shared ABI**: `avformat-61.dll`, `avcodec-61.dll`, `avutil-59.dll`, `swresample-5.dll`, `swscale-8.dll`. Kyty's static FFmpeg does not supply these DLLs.

`tools/kyty/stage-native-audio.ps1 -Source <DLL-directory> -Destination <arena-directory>/audio-codecs` preflights the complete x64 PE set, copies it and verifies SHA-256 hashes, writing `manifest.json`. `run-kyty.ps1 -Ffmpeg <DLL-directory>` stages it and exports `SV_FFMPEG_DIR`; later launches can reuse the staged directory. No developer-specific source path is compiled into the runtime, no DLL is added to git, and missing codecs stop launch rather than fabricate playback.

Five real local DLLs were staged and hash-verified in private `target/debug/audio-codecs`. Their presence/hash is deployment evidence, **not playback evidence**.

## Verification actually performed

| Check | Result |
|---|---|
| `cargo build -p skylinevice-arena-host` (private debug target) | PASS |
| `CMAKE_BUILD_PARALLEL_LEVEL=1 CARGO_BUILD_JOBS=4 cargo build --locked --release -p skylinevice-arena-host` | PASS |
| `cargo check -p sv-audio --tests --locked` | PASS; test code compiled, not executed |
| `test_ps5_native_audio.py` | PASS: carrier/retail ELF, 61 PLT/GOT identities, 122 direct sites, emitted thunks, wrong-GOT preflight, facade declarations and real attach-plan call |
| `check_native_audio_migration.py --dll target/release/skylinevice_arena.dll` | PASS: **63 required DLL exports** (61 imports + 2 lifecycle), bridge preflight exactly matches installer, **zero external old-layer source references** |
| `tools/kyty/check-native-audio-consumers.py --reference-build <configured-Kyty-build>` | PASS: bridge, emulator, library registry and controller compiled to private clang-cl objects; spawn/join/resolve COFF exports checked |
| `git -c core.whitespace=cr-at-eol diff --check` | PASS; vendored CRLF retained |
| Shared codec staging | PASS: five real x64 DLLs copied/hash-verified |
| Full linked Kyty / optional Qt launcher build | NOT RUN; consumer translation units above compiled |
| Rust tests, audio devices, title playback/pause/resume/shutdown | **NOT RUN**; downstream integration/QA owns these |

The first fresh release SDL build hit the known parallel MSBuild/CMake `generate.stamp` race. Repeating with serialized CMake succeeded. Existing unrelated workspace warnings remain; this is not a warning-free whole-project claim.

## Regression cases added (not executed here)

AJM split/scatter decode, sideband extents, one-shot receipts, clear/reset, malformed/short split records; ACM FFT/reverb and malformed descriptor boundaries; AvPlayer concurrent/double close, short init structures, callback reentry, failed allocation without null-free, aligned FFmpeg layouts; output-context retirement and repeatable SDL shutdown/reinitialize. The real-media AvPlayer test requires `SV_FFMPEG_DIR` and `SV_AVPLAYER_TEST_MEDIA`; an unset media path must not be reported as a playback pass.

## Remaining verification and known limits

The implementation is ready for downstream removal and verification; **audio parity is not certified** by build/static checks.

1. Integration owner runs the renderer boundary-coverage gate before a normal, windowed, unattended title boot. This worker did not boot the title.
2. Rebuild Kyty and arena, regenerate the plan, stage FFmpeg, verify audible startup/intro/menu output and capture the actual window/audio. Nonzero PCM is not audibility.
3. Exercise title pause/resume and normal shutdown; confirm worker joins, stream destruction and SDL reference release without callback/submit races; confirm reinitialize separately.
4. Record actual device, 48 kHz grain cadence, settled channel layout, queue latency, gain, underrun/stall counters, reroute and haptics. Keep the output audit risks (stereo clipping/HRTF/controller hardware coverage).
5. ACM spectrum packing, binary16 interpretation and reverb workspace semantics are inferred, not console-verified. Unsupported metadata and paired FFT I/O return errors. Validate real title parameters/results, not only mathematical unit tests.
6. AJM runs synchronously at BatchStart: priority/timeouts are not asynchronous scheduling; resample/gapless controls and non-title codecs are not implemented. MP3 Layer III lacks free-format/Layer I/II support and needs real-stream regression coverage. Some error constants lack primary console evidence; see `ajm/abi.rs`.
7. Mount resolution returns a host filename. Package-backed AvPlayer sources must use title file callbacks or gain a package-aware base opener; a virtual member cannot be opened with a host-file path alone.
8. The launcher preview's FFmpeg ATRAC9 RIFF support and encoder-delay behavior need the optional launcher regression run.

`t_f4f902a9` removed the now-unreferenced layer and internal tests/build dependencies. `t_03397fcb` owns clean builds, playback regression and the final documentation/parity claim. This implementation handoff is not those runtime results.
