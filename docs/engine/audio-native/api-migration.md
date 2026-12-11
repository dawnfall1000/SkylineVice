# Audio API migration: retired Kyty layer → native PCL / SDL3

Source-checked against removal/QA revision `5cce4d74` on December 10, 2026. This is a migration guide, **not an audio-parity certificate**. [Current architecture](README.md) describes ownership; [QA verification](verification.md) records executed scenarios and outstanding gates. “PCL” names the native PC layer here, not a separately installed library or an API namespace.

## Choose the boundary you actually used

- **Title imports:** keep the title's original console ABI. The installer redirects the 61 audited PLT entries to arena `extern "sysv64"` exports, with native implementations in `sv-audio`. No title-side source rewrite is needed for those imports.
- **Old Kyty internal C++ callers:** the deleted `Libs::Audio` classes, headers and targets are **not source-compatible** with a replacement C++ library. Rewrite the caller around the native owner's operation, buffer ownership and lifetime; do not rename a namespace or cast an old handle. Non-audited console APIs are not implicitly implemented.
- **Native Rust integrations:** use `sv_audio::guest::owner()` and its `out2`, `legacy`, `settings`, `backend` and `stats` members as appropriate. These are repository APIs, not a promised stable plugin ABI. Guest structure layouts are local to `sv-audio/src/abi.rs` and the service modules.
- **Host embedding:** use the arena's Win64/C lifecycle exports, not a guest SysV export, for host initialization and shutdown. The matching bridge also supplies guest pthread and mount-resolution hooks.
- **AnyPS5-era `sv-av` users:** `skylinevice_audio_out*` and `skylinevice_audio_out2_*` are older endpoint APIs, **not aliases** of the new `skylinevice_native_audio_*` APIs. Their signatures, handles and push/pull models differ. No binary-compatible substitution is provided.

## Verified entry-point mappings

The following are exact source mappings, not claims of complete console semantic parity. Guest pointers must satisfy the original import contract. Do not mix handles between old and new implementations or between the legacy and AudioOut2 owners.

| Title import / former entry point | Arena export / native owner | Important constraint |
|---|---|---|
| `sceAudioOutOpen` | `skylinevice_native_audio_out_open` → `guest::audio_out_open` → `Owner.legacy` | Original SysV `(i32, i32, i32, u32, u32, u32) -> i32`; not the old host endpoint open ABI. |
| `sceAudioOutOutput` | `skylinevice_native_audio_out_output` → `guest::audio_out_output` | Legacy handle plus PCM pointer; blocking output, with null-pointer flush semantics. |
| `sceAudioOutClose` | `skylinevice_native_audio_out_close` → `guest::audio_out_close` | Closes a native legacy port only. |
| `sceAudioOutSetVolume` | `skylinevice_native_audio_out_set_volume` | Per-channel integer gains, unity 32768; separate from host master volume. |
| `sceAudioOut2PortSetAttributes` | `skylinevice_native_audio_out2_port_set_attributes` → `Owner.out2` | Copies the submitted PCM at attribute submission, before the title reuses its grain buffer. |
| `sceAudioOut2ContextAdvance` / `sceAudioOut2ContextPush` | `skylinevice_native_audio_out2_context_advance` / `skylinevice_native_audio_out2_context_push` | Keep context/port/user creation and destruction on the same owner. Blocking push uses real SDL queue backpressure or a sample-clock fallback. |
| `sceAjmBatchJobDecodeSplit` | `skylinevice_native_ajm_batch_job_decode_split` → `sv_audio::ajm` | Uses native AJM batch/buffer records, not an old C++ decoder object. Runtime Opus and MP3; not a general replacement for all old AJM codecs. |
| `sceAcm_FFT` / `sceAcm_ConvReverb_SharedInput` | `skylinevice_native_acm_fft` / `skylinevice_native_acm_conv_reverb_shared_input` → `sv_audio::acm` | Computes CPU DSP rather than the old success-only no-op; title packing/workspace assumptions still need validation. |
| `sceAvPlayerGetAudioData` | `skylinevice_native_avplayer_get_audio_data` → `sv_audio::avplayer` | Returns title-facing s16 frame data; does not open a playback device. Title playback reaches AudioOut separately. |
| `sceVoiceDeletePort` / `sceVoiceStart` / `sceVoiceGetBitRate` | `skylinevice_native_voice_delete_port` / `skylinevice_native_voice_start` / `skylinevice_native_voice_get_bit_rate` | Bookkeeping, not microphone capture or an implemented voice network. |
| Old emulator audio startup / teardown integration | `skylinevice_native_audio_initialize() -> i32` / `skylinevice_native_audio_shutdown()` | Host `extern "C"`, zero/nonzero initialization result; initialize after attachment, shut down before guest TLS/files are released. Not a source-compatible `Libs::Audio` replacement. |

Authoritative **complete mapping**, including all create/use/destroy entries, NIDs and GOT slots: [`attach_ps5_native_audio.py`](../../../tools/title-startup/installers/av/attach_ps5_native_audio.py). Implemented output signatures: [`sv_audio_facade.rs`](../../../crates/skylinevice-arena-host/src/av/sv_audio_facade.rs); service signatures: [`sv_audio_services.rs`](../../../crates/skylinevice-arena-host/src/av/sv_audio_services.rs); host signatures: [`sv_audio_lifecycle.rs`](../../../crates/skylinevice-arena-host/src/av/sv_audio_lifecycle.rs). The historical [callsite inventory](title-audio-callsites.tsv) is retail 1.0 evidence, not a replacement for the per-build symbol resolver.

### Native host controls

| Need | Verified Rust entry point | Behavior |
|---|---|---|
| Master / pad-speaker / vibration gain | `owner().settings.set_master_volume(f32)` / `set_pad_speaker_volume(f32)` / `set_vibration_intensity(f32)` | Finite values clamp to 0..1; non-finite values become unity. Does not replace title per-port gain. |
| Output class / 3D flag | `owner().settings.set_output(OutputSetting)` / `set_audio3d(bool)` | Changes increment the settings generation. An output class is **not a named-device selector**. |
| Queue target | `owner().settings.set_latency_ms(u32)` | Clamps to 10..200 ms, default 40; excludes downstream OS/device buffering. |
| Pause all output / query pause | `owner().backend.set_paused(bool)` / `paused()` | Drops new submissions while sample-clock pacing continues. Already queued sound drains; this is not an immediate mute or AvPlayer timeline pause. |
| Enumerate playback devices | `sv_audio::sdl::playback_devices()` | Enumeration exists; selecting an arbitrary named output does not. |

`owner()` above means `sv_audio::guest::owner()`. Settings are read from the environment only when that process-wide owner is first constructed. Shutdown/reinitialize does not recreate its `OnceLock` or reread environment values; use setters for live changes.

## Configuration migration

These mappings were checked against the deleted pre-removal `main.cpp`/launcher configuration and current [`settings.rs`](../../../crates/sv-audio/src/settings.rs). They migrate intent, not the old serialized enum or its integer representation.

| Removed CLI / configuration | Current setting | Difference / missing replacement |
|---|---|---|
| `--audio-output`, `audio_output` | `SKYLINEVICE_AUDIO_OUTPUT=tv`, `soundbar`, `avreceiver`, or `headphones` | Default is now `auto`, following the default device's channel class rather than a fixed TV configuration. Aliases: `stereo`, `5.1`, `7.1`. No named-device selection. |
| `--audio-3d`, `audio_3d_enabled` | `SKYLINEVICE_AUDIO_3D=1` (default `0`) | Native ambisonic speaker decode, **not OpenAL HRTF/binaural equivalence**. |
| `--mic`, `audio_input_device` | **No replacement** | Native title boundary does not include AudioIn/capture. Do not map it to an output or Voice option. |
| Removed launcher audio controls | Native environment/settings above | No automatic old-config migration or equivalent launcher audio panel is provided. Shared controller preferences remain independent. |

Additional native controls: `SKYLINEVICE_AUDIO_VOLUME`, `SKYLINEVICE_AUDIO_PADSPK_VOLUME`, `SKYLINEVICE_AUDIO_VIBRATION` (0..1, default 1), `SKYLINEVICE_AUDIO_LATENCY_MS` (10..200, default 40), `SKYLINEVICE_AUDIO_HAPTICS` (`auto`, `device`, `rumble`, `off`; default `auto`). `SKYLINEVICE_TRACE_AUDIO` enables verbose events when set; unset it for log-once behavior.

Example in PowerShell, before starting the process (add the normal dump/package/plan arguments for your installation):

```powershell
$env:SKYLINEVICE_AUDIO_OUTPUT = 'auto'
$env:SKYLINEVICE_AUDIO_LATENCY_MS = '40'
$env:SKYLINEVICE_AUDIO_VOLUME = '0.8'
pwsh tools/boot/run-kyty.ps1 -Ffmpeg C:/codecs/ffmpeg7-shared
```

## Deployment and lifetime changes

1. Rebuild the arena **and** Kyty bridge, regenerate the attach plan, and deploy them together. All 61 audited imports move atomically; the original 24 output IAT positions are preserved and service entries are appended. The bridge preflights the complete boundary. A stale/partial plan is not a fallback.
2. Apply the full ordered Kyty patch series. Patches 0011/0012 migrate consumers/remove the layer; 0013 adds QA build support. Earlier patches retain historical audio code intentionally so the series replays against the pinned upstream tree.
3. Remove exclusive OpenAL Soft, LibAtrac9 and C Opus dependencies and deleted test targets from downstream build/CI lists. Keep SDL3, FFmpeg and the native Rust Opus dependency. Do not replace removed NGS2/Audio3d/AudioIn APIs by similarly named native functions: this title's audited boundary does not cover them.
4. Supply FFmpeg **7.x x64 shared** libraries: `avformat-61.dll`, `avcodec-61.dll`, `avutil-59.dll`, `swresample-5.dll`, `swscale-8.dll`. Use `run-kyty.ps1 -Ffmpeg <directory>` or `tools/kyty/stage-native-audio.ps1 -Source <directory> -Destination <arena-directory>/audio-codecs`; the runner sets `SV_FFMPEG_DIR` and can reuse the staged directory. For launches outside the runner, set `SV_FFMPEG_DIR` to the **absolute** staged directory; relative values are rejected. If unset, the native loader uses the normal DLL search path, not an automatic `<arena>/audio-codecs` lookup. Static FFmpeg in Kyty is not this runtime ABI. No codec DLLs are committed.
5. Keep guest TLS, file callbacks and mount resolution alive until media workers join and title-allocated frames are freed. A plain Rust host thread is not automatically guest-capable. Use the bridge integration, not audio initialization in `DllMain` or TLS destructors. Stop title submissions before normal shutdown. Fatal termination deliberately does not attempt WASAPI cleanup.
6. The patched executable without a plan no longer implements title audio. For historical comparisons keep a separate pristine build; there is no “switch back to Kyty audio” flag in the removed layer.

## Behavioral differences and unresolved coverage

- Accepted off-rate AudioOut2 side streams have a reproduced queue-duration/backpressure failure (**AR-01**). Failed-put accounting is repaired (**AR-02**), but that is not a queue-growth fix; dummy pause timing remains intermittent (**AR-03**). Do not extend the passing 48 kHz bus or legacy output results to every rate accepted by the ABI.
- Real-queue pacing replaces the old AudioOut2 wall-clock queue model; absent output can still pace on a sample clock. A timely push is not proof of audible playback. The queue target is not an end-to-end latency measurement.
- Native ambisonic decode supports stereo/5.1/7.1, not a measured binaural HRIR equivalent; stereo downmix is unnormalized and can clip. No 12-channel bed or serialized speaker-coefficient table is implemented. Context attributes are accepted but not interpreted, and `Set3DLatency` is stored, not applied.
- AJM executes synchronously at BatchStart. Async priority/timeouts, resampling/gapless scheduling controls and non-title codecs are not equivalent to the removed provider. Native AJM Opus/MP3 support must not be confused with AvPlayer's FFmpeg codec support.
- ACM now writes results, but spectrum packing, binary16 and convolution workspace semantics remain inferred until validated on the title path. Unsupported metadata/filter variants and paired FFT I/O return errors instead of the removed provider's success-only no-op.
- Default-device routing has event/poll generation tracking, but real hot-plug and hardware controller speaker/audio-haptics parity still need independent validation. No replacement is claimed for the removed Bluetooth audio transport.
- AvPlayer package members need title file callbacks or a package-aware opener, not only a translated host filename. Launcher FFmpeg preview is separate from title audio and its ATRAC9/encoder-delay parity remains open.
- The current QA report does **not** certify actual-title audibility/lip-sync, acoustic gain parity or all configured platforms. It records inconclusive loopback, failed reroute verification and full CTest failures alongside successful queue/device/codec checks; do not turn those into passes in downstream release notes.
- **Protected instruction-file exception:** `AGENTS.md` still says audio uses the executing base. Its correction previously failed the approval gate; no workaround is applied here. The maintained architecture pages above state actual ownership. The integrating operator must approve that instruction-file correction separately.
