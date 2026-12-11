# Engine-native PCL / SDL3 audio

The title keeps its engine mixer and audio graph. **`crates/sv-audio` owns the native PC layer (PCL in the task terminology), with SDL3 playback.** PCL is not a separate library or public API in this tree. The retired Kyty (`KyT`) audio implementation, registrations, sources, tests, build targets and exclusive OpenAL Soft/LibAtrac9/C Opus dependencies have been removed. SDL3 and FFmpeg remain because live consumers need them.

## Architecture

```text
title audio graph / mixer / Bink PCM
  -> unchanged title AudioOut / AudioOut2 imports
  -> 61-entry atomic PLT install and arena SysV facades
  -> sv-audio: output contexts, grain copies, channel conversion / ambisonic decode,
               gains, real-queue pacing and controller routing
  -> SDL3 stream (float, default playback device) -> OS device

title AJM jobs -> sv-audio -> pure-Rust Opus / MP3 -> title PCM rings
title ACM jobs -> sv-audio -> CPU FFT / convolution -> title result buffers
title AvPlayer -> sv-audio -> FFmpeg 7.x demux/decode -> title s16 / NV12 buffers
title Voice imports -> sv-audio -> lifecycle / port bookkeeping
```

All 61 audited imports move together: AudioOut 5, AudioOut2 19, AJM 13, ACM 6, AvPlayer 15 and Voice 3. See [the boundary table](title-audio-callsites.tsv). Codec/media services do not open playback devices. The executing base supplies kernel pthread / guest TLS, mount resolution and files, not a second audio provider.

The title normally submits 256-frame, 48 kHz grains: a bed, 36 mono ACN/SN3D ambisonic ports, pad speaker and vibration. The native owner copies PCM at attribute submission, mixes a context into one float stream and blocks against its real queue. The default queue target is 40 ms, excluding OS/device buffering. Non-48 kHz channel/legacy ports have their own SDL-resampled streams. This is not a measured end-to-end latency claim.

## Lifetime

The bridge explicitly initializes native audio after attachment, outside the loader lock. Normal `KytyClose` shuts it down before unloading guest TLS/files: remove media handles, join guest-capable workers, retire output submissions, destroy streams, remove the SDL device watch, release the subsystem reference. Reinitialization is explicit. No WASAPI teardown runs from DLL/TLS destructors or fatal handlers.

SDL follows the default device. Native polling/event watches update route/device generations; `auto` reports the channel class of the default output. Selecting an arbitrary named output is not implemented. Pause drops new submissions while maintaining sample-clock pacing; previously queued audio drains, so it is not an instantaneous mute.

## Downstream migration

See [API and configuration migration](api-migration.md) for verified entry-point mappings, old CLI/config replacements, missing equivalents and behavioral differences.

1. Rebuild the **matching arena DLL and Kyty bridge** and regenerate the attach plan; do not combine an old plan/bridge with new exports. The bridge checks the complete 61-name boundary. Old output IAT positions are preserved.
2. Do not include/link deleted `Libs::Audio`, AJM/ACM/AvPlayer/Voice, spatial or DualSense audio transport headers/targets. There is no source-compatible replacement of their internal C++ API. Guest code retains its console import ABI, redirected by `attach_ps5_native_audio.py`; native host code uses `sv_audio` owners and the two host lifecycle exports. The old `skylinevice_audio_out*` exports in `sv-av` have a **different ABI** from `skylinevice_native_audio_out*`; they are not aliases.
3. Remove downstream OpenAL Soft, LibAtrac9 and C Opus build requirements **only if they were exclusive to this layer**. Keep SDL3 and FFmpeg. Apply all vendoring patches in order; old patches intentionally contain the layer that later patches delete.
4. Old Kyty microphone/output/3D CLI/config/launcher options no longer control title audio. Use the native settings below. Shared controller preferences remain independent.
5. Deploy FFmpeg **7.x x64 shared** libraries for native AvPlayer: `avformat-61.dll`, `avcodec-61.dll`, `avutil-59.dll`, `swresample-5.dll`, `swscale-8.dll`. Use `tools/kyty/stage-native-audio.ps1` or `run-kyty.ps1 -Ffmpeg <directory>`; no codec DLL is shipped in git. Kyty's static FFmpeg does not satisfy this ABI.
6. A no-plan executable from the patched tree no longer supplies title audio. Keep a separate pristine executable for historical comparison; omitting the new installer is **not** an audio fallback.

## Settings

Read from the environment at the first process-wide owner creation; setters on `sv_audio::guest::owner().settings` permit live changes. Shutdown/reinitialize does not reread the environment.

| Variable | Values / default |
|---|---|
| `SKYLINEVICE_AUDIO_OUTPUT` | `auto` (default), `tv`, `soundbar`, `avreceiver`, `headphones` |
| `SKYLINEVICE_AUDIO_3D` | `0` (default), `1` |
| `SKYLINEVICE_AUDIO_LATENCY_MS` | 10..200; default 40 |
| `SKYLINEVICE_AUDIO_VOLUME` | 0..1; default 1 |
| `SKYLINEVICE_AUDIO_PADSPK_VOLUME` | 0..1; default 1 |
| `SKYLINEVICE_AUDIO_VIBRATION` | 0..1; default 1 |
| `SKYLINEVICE_AUDIO_HAPTICS` | `auto` (default), `device`, `rumble`, `off` |
| `SKYLINEVICE_TRACE_AUDIO` | unset: log once; set: verbose events |

## Limits and verification

**Removal is not a parity certificate.** Use [QA verification](verification.md) for what actually ran and what remains blocked. [Migration status](migration-status.md), [removal status](removal-status.md), the [original audit](kyty-audio-audit.md) and [initial output-owner handoff](native-audio-owner.md) are dated implementation snapshots, not the current runtime verdict.

**Known measured failure:** off-rate AudioOut2 side streams accumulate excess queued duration (AR-01); the normal 48 kHz context and legacy rate-converted stream checks do not close this defect. Failed-put diagnostics were corrected (AR-02), not the queue-duration contract. Dummy pause timing remains intermittent (AR-03). See the consolidated [verification report](verification.md) for reproduction and coverage limits.

**Measured digital output:** the [December 11 supplemental receipt](qa-resume-t_03397fcb.json) verifies 48 kHz stereo legacy AudioOut signal and master/per-channel gain against independent WASAPI loopback, with exact endpoint-setting restoration. This does not certify speakers, other formats, hot-plug or actual title playback. Use `tools/kyty/audio-qa-calibrated-output.py` with the explicit opt-in `device_loopback` fixture; see the report for the quiet temporary-gain flag and negative control.

Known behavioral differences requiring care: stereo/5.1/7.1 ambisonic decode instead of OpenAL HRTF (no binaural HRIR), unnormalized stereo downmix can clip, coefficient arrays are not serialized into title memory, no 12-channel-bed implementation, AJM is synchronous with no resample/gapless scheduling controls, and ACM packing/workspace semantics still need title validation. Package-member AvPlayer needs title file callbacks or a package-aware opener. Controller audio haptics, real hot-plug, launcher ATRAC9 preview and title lip-sync require integration/hardware validation.
