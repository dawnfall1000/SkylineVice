# Kyty audio layer: inventory and map to a native SDL3 audio owner

Audit for task `t_6eeb75a5`, against `461e7a9d` (audio-relevant files are identical on `integ/r267` `b8e25a5d`). Static reading only: nothing was built, run or booted, and no code was changed.

> **Historical pre-migration audit.** The inventory and comparisons below describe `461e7a9d`, not the current tree. The retired layer and its audio-only dependencies have since been deleted. Current ownership, deployment and verification limits: [migration status](migration-status.md) and [removal report](removal-status.md).

## Findings first

- **"KyT" is KytyPS5**, the executing base vendored at `third_party/KytyPS5` (pinned `d3e3251`, patch stack `tools/kyty/patches/0001..0010`). Its audio code lives in namespace `Libs::Audio` under `third_party/KytyPS5/src/libs/`.
- **"PCL" does not exist in this repository.** No module, directory, crate, namespace or symbol carries that name. The only two hits for the string are in `docs/design/rsf-integration-design.md` and mean NVIDIA PC Latency, which is unrelated. This report reads "engine-native PCL over SDL3" as "the title engine's own PCM output, played by a native SDL3 owner in the Rust host", the same shape as `crates/sv-input` for pads. That reading is an inference and should be confirmed by the task owner. If "PCL" was meant as "PC layer", the result is the same design.
- **The native side today is `crates/sv-av`**, and its audio half is dead code under Kyty. It was written as an SDL3 endpoint for the AnyPS5 providers, which looked its exports up by name. Kyty never calls them. All title audio currently goes through Kyty's HLE and Kyty's own SDL3 copy.
- **The title's audio boundary is 61 imports with 122 call sites in 35 functions**, across six libraries. The full list is in [`title-audio-callsites.tsv`](title-audio-callsites.tsv).
- **The title does its own mixing and spatialisation.** It hands the system one 8-channel float bed, a 36-channel fifth-order ambisonic bus (as 36 mono object ports), one pad-speaker port and one vibration port, in 256-frame grains at 48 kHz. So the native owner needs no general mixer, but it does need an ambisonic decoder, which nothing in the repository provides.
- **Kyty's ACM is a no-op.** `sceAcm_FFT` and `sceAcm_ConvReverb_SharedInput` return success without writing any output. The title's convolution reverb and FFT results are therefore already wrong today; this is an existing defect, not a migration risk.

## 1. Kyty audio layer inventory

### Source files (`third_party/KytyPS5/src/libs/`)

| File | Lines | Role |
|---|---:|---|
| `libAudio.cpp` | 960 | NID registration for AudioPropagation, AudioOut, AudioOut2, AudioIn, VoiceQoS, VoiceChat, Ajm, Acm, AvPlayer and others (`InitAudio_1`, called from `libs.cpp:122`). |
| `audio.cpp` | 1163 | `class Audio`: 32 output and 8 input ports, each with its own `SDL_AudioStream`. Legacy `sceAudioOut*`, `sceAudioIn*`, `VoiceQoSInit`. Device open and close, per-channel volume, 8-channel reorder, 12-to-8 fold, blocking pacing, underrun counter. |
| `audio.h`, `audio_internal.h` | 282, 87 | Public ABI prototypes; internal port API (`AudioOutOpen/Close/HasDevice/Outputs`), format enum, output routing from `Config::GetAudioOutput()`. |
| `libAudio2.cpp` | 1089 | AudioOut2: 16 contexts, up to 32 channel ports and 512 object ports each, users, queue model (Advance reserves, Push commits), attributes, port state, speaker info, mastering stubs. Sits on top of `audio.cpp` ports. |
| `spatialRenderer.cpp/.h` | 243, 46 | Object and ambisonic bus renderer. OpenAL Soft loopback device, rendered synchronously to memory, then pushed to an `audio.cpp` port. HRTF when the configured output is headphones. |
| `audioSpeakerArray.cpp` | 285 | `sceAudioOut2SpeakerArray*` (VBAP and ambisonic coefficient tables). |
| `audio3d.cpp/.h` | 293, 50 | `sceAudio3d*`. Not imported by this title. |
| `ajm.cpp`, `ajm/*.h` | 1137 + 2096 | AJM codec service: contexts, instances, batch job builder; MP3, AAC and Opus through FFmpeg, ATRAC9 through LibAtrac9, a resampler. No device. |
| `acm.cpp/.h` | 217, 49 | ACM (compute module): context and batch bookkeeping only. FFT, IFFT, convolution reverb and panner jobs advance the batch cursor and compute nothing. |
| `avPlayer.cpp` | 2078 | AvPlayer: FFmpeg demux and decode, audio converted to s16 with swresample, frames returned to the title. No device. |
| `libVoice.cpp` | 366 | `sceVoice*` port bookkeeping. No device, no capture. |
| `ngs2.cpp/.h` | 4582, 89 | NGS2 synthesiser. Not imported by this title. |
| `dualSenseHaptics.cpp/.h`, `dualSenseBluetooth.cpp` | 436, 30, 467 | Pad-speaker and vibration PCM sent to a DualSense. Called from `audio.cpp` for port types 4 and 10. |
| `src/launcher/src/titleSound.cpp` | 106 | Launcher preview sound. Not part of the title run. |

### Build targets and third-party dependencies (`third_party/KytyPS5/CMakeLists.txt`, `3rdparty/CMakeLists.txt`, `PINNED`)

| Target or dependency | Used for |
|---|---|
| `kyty_spatial_audio` (static: `spatialRenderer.cpp`, `audio3d.cpp`, `audioSpeakerArray.cpp`) | Keeps OpenAL headers private; linked into `kyty_emulator`. |
| `SDL3::SDL3-static` (submodule `fa2c02bb`) | Playback and recording streams. This is Kyty's own SDL3 copy inside `kyty_emulator.exe`. |
| `OpenAL::OpenAL` (openal-soft `b2c48f77`, all device backends disabled, source patched at configure time) | Loopback rendering for object and ambisonic audio. |
| `FFmpeg::ffmpeg` (`ext-ffmpeg-core` `9ac4cfd1`) | AJM MP3/AAC/Opus, AvPlayer. Also used by video decode, so it stays regardless. |
| `LibAtrac9` (`ec8899da`) | AJM ATRAC9, NGS2. |
| `opus` | DualSense Bluetooth speaker packets. |
| Test executables: `audio_out2_port_tests`, `audio_out_timing_tests`, `ajm_resample_tests`, `ngs2_sampler_tests`, `avplayer_file_tests`, `voice_tests`, `pad_haptics_tests` | Not built by default (`EXCLUDE_FROM_ALL`). |

### Our patches on Kyty audio (`tools/kyty/patches/`)

- `0001-kyty-core-hle-gaps.patch`: adds `sceAudioOutSetMixLevelPadSpk`, makes `sceAudioOutInit` and `sceAudioOut2Initialize` report "already initialised" on a second call, and gives AJM real context tracking. It also extends `tests/AudioOut2PortTests.cpp`.
- `0002-kyty-net-hle-gaps.patch`: touches `acm.cpp`.

### Behaviour that matters for a replacement

| Area | What Kyty does |
|---|---|
| Lifecycle | `Libs::Audio::Initialize` creates the `Audio` object at emulator start (`emulator.cpp:116`). SDL audio is initialised per port: `SDL_InitSubSystem(SDL_INIT_AUDIO)` on open, `SDL_QuitSubSystem` on close. |
| Device | Always `SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK`, one `SDL_OpenAudioDeviceStream` per port, push mode (no callback). SDL does resampling, format conversion and channel conversion to the device. |
| Formats | s16 or f32; 1, 2, 6, 8 or 12 channels. 12 is folded to 8 by adding the four height channels to front and back. Non-"STD" 8-channel PCM has side and back pairs swapped for SDL. |
| Volume | Per-channel integer volume (unity 32768), port mix level, AudioOut2 per-channel float gains, pad-speaker and vibration user settings. Applied in software before the SDL put. |
| Pacing | A blocking push waits while the SDL queue holds more than about 40 ms (clamped to 2..16 grains), sleeping 1 ms at a time. After 200 ms it clears the stream and starts over. A sample clock paces batches that have no audible device. |
| AudioOut2 queue | Modelled from wall-clock time, not from the device: `queued` drains one grain per grain period. A blocking Push sleeps until the modelled queue has room. |
| Threads | No audio thread of its own. Everything runs on the calling guest thread under `g_audioout2_state_mutex`, a per-context submission mutex and the `Audio` mutex. SDL's device thread is the only other thread. |
| Object audio | Objects with attribute 8 unset are point sources (position, spread). Objects with attribute 8 set are channels of a B-format bus: values 0..15 FuMa, 64..99 ACN/SN3D. The bus order is derived from the highest channel fed. Output is 2, 6 or 8 channels from `Config::GetAudioOutput()`. |
| Hot-plug | None in Kyty. It relies on SDL3 moving a default-device stream when the default device changes. `reroute_counter` is always 0. |
| Port state | Output route and channel count come from Kyty's config (TV 2ch, sound bar 6ch, AV receiver 8ch, headphones), not from the Windows device. |
| Capture | `sceAudioIn*` opens a named recording device from config, else returns silence. Not imported by this title. |

## 2. The native side ("PCL"): what exists

There is no audio API by that name. What exists is `crates/sv-av`, re-exported with C names by `crates/skylinevice-arena-host/src/av/sv_av_facade.rs`.

| Item | File | What it supports | State under Kyty |
|---|---|---|---|
| SDL audio subsystem owner | `sv-av/src/audio_out2.rs` `prepare()` | Initialises SDL3 audio once from the display probe and keeps it for the process lifetime (WASAPI teardown from a TLS destructor can hang). | Runs if the display probe runs, but nothing uses it. |
| Pull-mode main mix endpoint | `audio_out2.rs` `skylinevice_audio_out2_open/start/close` | One stream, fixed 48 kHz stereo f32, default playback device. SDL calls a provider render callback for more frames. Starts paused. | Dead: no caller. |
| Push-mode ports | `sv-av/src/startup_audioout_adapter.rs` `skylinevice_audio_out_open/put/queued/clear/running/close` | 64 ports, s16 or f32, 1..8 channels, up to 384 kHz, default playback device. Queue depth query, clear, running query. | Dead: no caller. |
| PCM witness | `sv-av/src/audio_witness.rs` | Peak and silence diagnostics per port and for the main mix (`SKYLINEVICE_TRACE_WITNESS=1`). | Dead with its callers. |
| Opus container tool | `crates/sv-awc` | Offline AWC parser and pure-Rust Opus decode check (`opus-pure`). Development tool, not runtime. | Unaffected. |
| Pad rumble | `crates/sv-input` (`set_vibration`, `sv_input_pad_set_vibration`) | Two-motor rumble through SDL3 gamepad. | Live, but takes `scePadSetVibration` only, not audio-port haptics. |

SDL3 in the Rust host is `sdl3` 0.23.0 over `sdl3-sys` 0.7.3 (SDL 3.4.20), linked statically into `skylinevice_arena.dll`. Kyty links a second static SDL3 into the executable. The two copies do not share state.

Not present anywhere on the native side: volume or gain, channel reorder, more than 8 channels, ambisonic or object rendering, device enumeration or selection, hot-plug handling, pause and resume, pacing or backpressure for a blocking push, AudioOut2 handle and queue semantics, any codec, any call-site installer for audio.

Remaining references to the old AnyPS5 audio path, for cleanup: `tools/providers/audio-out-sdl3-anyps5.patch`, `tools/title-startup/tests/av/test_ps5_audioout_adapter.py`, `tools/title-startup/tests/av/test_ps5_ajm_opus_split.py`, `tools/restructure/arch-exports.tsv` (rows 24..33), `tools/census/census_join.py:553`, and the docs `docs/engine/ps5-retail-audio-out2.md` and `ps5-retail-ajm.md`, which still describe AnyPS5 as the provider.

## 3. Call sites

There are no includes or symbol references to Kyty audio from our Rust or Python code. The bridge (`tools/kyty/bridge`) does not touch audio. The only users of the Kyty audio layer are the title's own import calls, resolved by Kyty's linker through the NIDs in `libAudio.cpp` and `libVoice.cpp`.

Full list: [`title-audio-callsites.tsv`](title-audio-callsites.tsv) (library, import, NID, PLT stub, call site, containing function, module, Kyty status). Regenerate with `py -3.12 -I tools/census/audio_boundary.py D:/SkylineVice _decomp-text/ps5-retail/names.tsv <out.tsv>`. Addresses are retail 1.0 ELF VAs. The Kyty status column is the r71 baseline from `target/wk-r71-kytybound/boundary.tsv`; patch 0001 has since implemented `sceAudioOutSetMixLevelPadSpk`.

| Library | Imports | Call sites | Title functions that call it |
|---|---:|---:|---|
| libSceAudioOut2 | 19 | 41 | `InitializeRetailAjmAndAudioGraph` 08385720, `TitleAudioMixerFrame` 083870B0, audio thread loop 041579C0, output re-route 08386110, vibration port 08385F60, pad-speaker port 03EB84A0, teardown 08386660, speaker array 04055E80, port state reader 044DAE50 |
| libSceAudioOut (legacy) | 5 | 17 | `SetupRetailPadSpeakerAudioOutPort` 08386070, audio thread loop 041579C0 (non-AudioOut2 branch), teardown 08386660, movie player 08D55EB0 and 08D570C0 |
| libSceAjm | 13 | 32 | init 08385720, Opus voice decoder 00B099D0, ring refill 0078A8B0, context clear 0078A7A0, batch submit 00ADA510, receipt poll 00ADADD0, 08380210, 083804F0, 08381750, 023D3490, 000935C0, teardown 08386660 |
| libSceAcm | 6 | 11 | init 08385720, reverb 00789DA0, FFT 02737570, waits 02737070, 02121850, 0838E5F0, teardown 08386660 |
| libSceAvPlayer | 15 | 19 | 08D53620, 08D54860, 08D55150, 08D55EB0, 08D570C0 |
| libSceVoice | 3 | 2 | 0667F9C0, 067A2A00 (`sceVoiceStart` is imported but never called) |

Not imported by the title: libSceAudioIn, libSceAudio3d, libSceNgs2, `sceAudioOutInit`, `sceAudioOutOutputs`, `sceAudioOut2ContextGetQueueLevel`, `sceAudioOut2GetSpeakerArrayCoefficients`, the mastering calls.

### What the title asks for (from the ELF, constants read by `audio_boundary.py`)

| Object | Parameters |
|---|---|
| AudioOut2 context | `max_ports` 3, `max_object_ports` 36, `queue_depth` 2, `num_grains` 256, `flags` 1. Two context attributes (ids 2 and 1, one byte each). |
| Bed port | type 0 (main), 48 kHz, float, 8 channels non-STD order, flags 2. Re-created by 08386110 with the channel count the system reports (6 is turned into 8). |
| 36 object ports | type 0x100, 48 kHz, mono float. Each grain sets attribute 0 (PCM), attribute 8 = 64 + index (ACN channel 0..35, so a fifth-order ambisonic bus) and attribute 4 (spread). No position attribute is ever set. |
| Vibration port | type 6, 48 kHz, stereo float. |
| Pad-speaker port | type 3, 48 kHz, mono float. A legacy pad-speaker port also exists: `sceAudioOutOpen(user, 4, 0, 256, 48000, 3)` (mono float), volume 0x8000, mix level 0x8000. |
| Cadence | Thread 041579C0 mixes one 256-frame grain (`TitleAudioMixerFrame`), which sets all port PCM pointers and calls `ContextAdvance`; the loop then calls `ContextPush(ctx, 1)` (blocking). The blocking push is the title's only audio clock. |
| Movie player | Opens its own legacy port at 08D55FDD and pushes AvPlayer audio with `sceAudioOutOutput` at 08D5719C. |

## 4. API mapping

Status: **direct** means an existing `sv-av` function does it as is. **adapter** means SDL3 or `sv-av` has the capability and a native owner has to add console semantics around it. **missing** means nothing on the native side provides it.

### Output (libSceAudioOut2, libSceAudioOut)

| Kyty API or feature | Native equivalent | Status |
|---|---|---|
| SDL audio init and shutdown per port | `audio_out2::prepare` (init once, never quit) | direct, with a behaviour change (see risks) |
| `sceAudioOut2Initialize`, `ContextResetParam`, `ContextQueryMemory` | Constant returns (defaults 8 ports, depth 1, 256 grains; size `0x10000 + depth*0x590`) | adapter |
| `sceAudioOut2ContextCreate/Destroy` | Native context record; one SDL stream per context instead of one per port | adapter |
| `sceAudioOut2ContextSetAttributes` | Accept and ignore (Kyty does the same) | adapter |
| `sceAudioOut2UserCreate/Destroy` | Handle table; destroy returns busy while ports use it | adapter |
| `sceAudioOut2PortCreate/Destroy` | Port records with handle encoding and separate channel and object partitions | adapter |
| `sceAudioOut2PortSetAttributes`: PCM | Copy one grain per port at the call (the title reuses its buffers) | adapter |
| `sceAudioOut2PortSetAttributes`: gain | Per-channel float gain applied in the native mix | missing (no gain code) |
| `sceAudioOut2PortSetAttributes`: ambisonic channel (8), spread (4) | Fifth-order ACN/SN3D decode to the device layout | missing |
| `sceAudioOut2PortSetAttributes`: position (3) | Not used by this title | dropped, log once if seen |
| `sceAudioOut2ContextAdvance` | Queue slot reservation, `NOT_READY` when full | adapter |
| `sceAudioOut2ContextPush` (blocking) | Mix bed and decoded ambisonic bus to one buffer, `SDL_PutAudioStreamData`, block on `SDL_GetAudioStreamQueued` | adapter (`audio_out_put` and `audio_out_queued` exist; the blocking policy does not) |
| `sceAudioOut2PortGetState` | Route, channel count, volume, flags from the real device layout | adapter |
| `sceAudioOut2GetSpeakerInfo` | Speaker type, channel bits and angles from the real device layout | adapter |
| `sceAudioOut2GetSpeakerArrayMemorySize`, `SpeakerArrayCreate/Destroy` | Coefficient tables in title-provided memory | missing (port of `audioSpeakerArray.cpp` logic or a rewrite) |
| `sceAudioOut2Set3DLatency` | Store and ignore | adapter |
| `sceAudioOutOpen/Close` | `skylinevice_audio_out_open/close` (s16 or f32, 1..8 channels) | direct for formats 0..7; port-type routing is adapter |
| `sceAudioOutOutput` | `skylinevice_audio_out_put` plus pacing; a null pointer means flush | adapter |
| `sceAudioOutSetVolume` | Per-channel volume, unity 32768 | missing |
| `sceAudioOutSetMixLevelPadSpk` | Port mix level | missing |
| 8-channel side/back swap for non-STD layouts | Channel map before the put | missing |
| 12-channel fold to 8 | Not requested by this title | dropped |
| Resampling and format conversion | SDL3 audio stream | direct |
| Underrun counter (`DebugCounters::AudioUnderruns`) | Counter or log in the native owner | missing |
| Pad-speaker and vibration ports to DualSense haptics | SDL3 gamepad has rumble only; no audio-haptics path in `sv-input` | missing |
| Pad-speaker fallback to the main output when no DualSense is attached | Mix the port into the main stream | adapter |
| Device selection | Default device only on both sides | direct |
| Device hot-plug | SDL3 default-device migration on both sides | direct; `reroute_counter` stays 0 |
| Pause and resume | `SDL_PauseAudioStreamDevice` / `Resume`; no wrapper in `sv-av` beyond start | adapter |
| Routing config (TV, sound bar, AV receiver, headphones) | No native setting; should come from the device channel count plus an overlay option | missing |

### Services without a device (decide scope before migrating)

| Kyty API | Native equivalent | Status |
|---|---|---|
| AJM: Opus and MP3 decode, batch build, start, wait, clear | No runtime decoder. `sv-awc` proves a pure-Rust Opus decoder handles the title's banks offline. MP3 has no native candidate. | missing |
| ACM: context, batch start, wait | Bookkeeping only | adapter |
| ACM: FFT, convolution reverb | Kyty computes nothing. A native owner would have to implement both for the first time. | missing on both sides |
| AvPlayer (15 imports) | No native demux or decode | missing |
| Voice (3 imports) | Bookkeeping returns | adapter |

AJM, ACM, AvPlayer and Voice never open a device. "Kyty's audio layer" in the strict sense (device, mixing, routing, pacing) is AudioOut and AudioOut2 plus the spatial renderer and haptics hook: 24 imports and 58 call sites. Moving the four service libraries as well is a separate and much larger piece of work (codecs and a media player), and FFmpeg stays in the Kyty build for video decode either way.

## 5. Gaps on the native side

1. No owner at the title boundary: no installer redirects the 24 AudioOut and AudioOut2 PLT stubs (column `plt` in the TSV) to Rust. The AMPR provider (`tools/title-startup/installers/stream/attach_ps5_native_ampr.py`) is the existing pattern for a PLT-level owner.
2. AudioOut2 state: contexts, users, ports, handle encoding, Advance and Push queue semantics, error codes.
3. Fifth-order ambisonic decode (36 ACN/SN3D channels) to stereo, 5.1 and 7.1, plus binaural for headphones if parity with Kyty's HRTF mode is wanted.
4. Speaker array coefficient tables written into title memory.
5. Software gain: AudioOut2 per-channel gains, legacy per-channel volume, pad-speaker mix level.
6. Channel order conversion for 8-channel non-STD beds.
7. Blocking push with backpressure tied to the SDL queue, including the stall recovery (clear after 200 ms).
8. Port state and speaker info derived from the real output device, and a user setting for the output type.
9. Audio haptics: vibration port (stereo float PCM) and pad-speaker port have no native consumer.
10. Legacy port semantics: null-pointer flush, port types, movie player port.
11. Diagnostics: underrun count; the existing witness needs new call sites.
12. If the service libraries are in scope: runtime Opus and MP3 decode behind the AJM batch ABI, an AvPlayer replacement, and ACM FFT and convolution reverb.

## 6. Risks and behavioural differences

| Risk | Detail |
|---|---|
| The title's audio clock is the blocking push | Thread 041579C0 has no other timer. If the native push returns too early the title mixes faster than real time and the queue grows; too late and it underruns. Kyty targets about 40 ms queued and uses a wall-clock queue model for AudioOut2. A native owner should pace on the real SDL queue, and the result has to be checked on a boot (audible output and the frame-time graph). |
| Latency | Kyty's 40 ms target plus SDL's device buffer. The old `sv-av` endpoint was pull mode with a 2048-frame scratch and no target. Whatever is chosen changes lip-sync for the intro movie and menu audio. |
| Grain size | The title uses 256 frames (5.33 ms). SDL device callbacks are usually 10 ms on WASAPI. Queue depth 2 means the title expects at most two grains outstanding; the native model must still report "not ready" correctly or the title skips grains. |
| Two SDL3 copies | Kyty's static SDL3 and the DLL's static SDL3 would both hold WASAPI sessions during a transition. After removal only the DLL copy opens audio. Kyty quits the audio subsystem on port close; the Rust side deliberately never quits it. |
| Thread and lock order | Kyty runs on the guest thread under three mutexes and holds the submission mutex across the sleep. Port destroy waits for an in-flight push. A native owner must keep that guarantee: 08386110 destroys and re-creates the bed port while the audio thread is running. |
| Buffer lifetime | Kyty copies PCM at `PortSetAttributes`. The title's grain buffers are stack arrays of the audio thread (041579C0 frame), reused every grain. Deferring the copy to Push reads the wrong grain. |
| Ambisonic decode quality | Sound placement for all 3D audio depends on the decoder. Kyty delegates to OpenAL Soft; whether the pinned OpenAL Soft decodes order 5 at full order was not checked. A native decoder will sound different from Kyty and has no console reference capture to compare against. |
| Channel layout | The title re-creates the bed with the channel count from `PortGetState` and `GetSpeakerInfo`. Reporting 8 channels to a stereo device leaves the downmix to SDL; reporting 2 makes the title mix stereo itself. The two give different balances. Kyty reports its config value, not the device. |
| 8-channel order | Getting the side/back swap wrong is silent on stereo devices and wrong on 7.1. |
| Sample format | Everything the title sends is f32 at 48 kHz except AvPlayer audio (s16 from Kyty's swresample) and AJM output (s16 into title rings). Values above 1.0 are not clipped by Kyty for float ports; SDL converts for the device. |
| Device hot-plug | Both sides rely on SDL3 default-device migration. Neither reports a re-route to the title, so the title never re-reads speaker info after a device change (08386110 checks `PortGetState` every loop and would react if it were reported). |
| Haptics regression | Removing Kyty's port routing removes DualSense audio haptics and pad-speaker output unless they are rebuilt. Kyty's own haptics path expects Kyty's controller layer, which `sv-input` already replaced, so it may not be working today either (not verified). |
| Loss of a working reference | Boot r188 has the intro movie with audible audio through Kyty. A native owner replaces a path that currently works, so it needs a switch to fall back to Kyty while it is brought up. |
| Platform paths | Windows x86-64 only on the Rust side (`#![cfg(all(windows, target_arch = "x86_64"))]`). Kyty's layer is portable; that is not needed here. |
| Stale documentation and tests | `docs/engine/ps5-retail-audio-out2.md`, `ps5-retail-ajm.md` and the two Python tests describe the AnyPS5 provider path that no longer runs. |

## Not established

- What "PCL" was meant to name (see the first section).
- Whether Kyty's pad-speaker and vibration routing reaches a controller in our runs.
- Whether the pinned OpenAL Soft decodes a fifth-order bus at full order.
- Runtime values: the bed channel count the title settles on, how often grains are skipped, the real queued latency. These need one traced boot and were out of scope here.
- Which title system owns the AvPlayer-based player at 08D53620..08D57A5C.
