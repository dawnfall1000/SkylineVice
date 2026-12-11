# Native audio owner (`crates/sv-audio`): what it closes

> Implementation-phase snapshot. Current architecture: [native PCL / SDL3](README.md). Current executed results and outstanding gates: [QA verification](verification.md). Historical NOT RUN statements below describe that phase, not later QA.

> Historical device-owner handoff for t_16a58e15. Migration t_69241f05 subsequently added the 37 codec/DSP/media/Voice imports, wired all 61 imports, and replaced process-lifetime SDL ownership with explicit initialize/shutdown. The current implementation, checks and unverified runtime risks are in [migration-status.md](migration-status.md). The device-only scope and dropped-service discussion below describe the earlier handoff, not the current provider set.

Follow-up to [`kyty-audio-audit.md`](kyty-audio-audit.md) for task `t_16a58e15`. The audit listed what the native side lacked to take over the title's device-layer audio from the executing base (KytyPS5). This page says what now exists for each item, what was dropped and why, and how to check it.

"PCL" is read as in the audit: the title engine's own PCM output, played by a native SDL3 owner in the Rust host. That reading is still unconfirmed by the task owner.

> **Historical output-owner implementation snapshot.** The complete native migration now also owns AJM, ACM, AvPlayer and Voice, with explicit shutdown/reinitialize. Use [migration status](migration-status.md) for the current lifecycle and verification limits.

## State

- `crates/sv-audio` is new. It owns contexts, users, ports, queue state, mixing, ambisonic decode, gain, channel layouts, pacing, haptics routing, legacy ports, diagnostics and the SDL3 device layer. It has no dependency on Kyty code or on other workspace crates.
- The arena DLL exports its 24 guest entry points as `skylinevice_native_audio_out_*` and `skylinevice_native_audio_out2_*` (`crates/skylinevice-arena-host/src/av/sv_audio_facade.rs`). The `native_` part keeps them apart from the old `sv-av` exports `skylinevice_audio_out_*` and `skylinevice_audio_out2_*`, which have a different ABI and are still in the DLL.
- The installer that redirects the title's 24 PLT entries (`tools/title-startup/installers/av/attach_ps5_native_audio.py`) is now wired into the attach plan by migration task `t_69241f05`. Existing generated plans are unchanged until regenerated. Runtime playback has not yet been verified; see [migration-status.md](migration-status.md) for the remaining scope and smoke-test prerequisites.
- Tested without a title boot: 66 Rust tests (65 device-free on a virtual clock, 1 against SDL's dummy audio driver in real time) and 6 Python boundary checks. It has not played the title's audio yet; that needs the migration task's boot.

## Gap list from the audit (section 5)

| # | Gap | Result | Where |
|---|---|---|---|
| 1 | No owner at the title boundary | Owner, 24 SysV exports and the PLT installer exist. The installer is not wired into the attach plan (migration task). | `guest.rs`, `sv_audio_facade.rs`, `attach_ps5_native_audio.py` |
| 2 | AudioOut2 state | Implemented: 16 contexts, channel and object port partitions, handle encoding, users (busy while in use), Advance/Push/queue level, attributes, error codes. | `out2.rs` |
| 3 | Fifth-order ambisonic decode | Implemented for stereo, 5.1 and 7.1 (ACN/SN3D 64..99, FuMa 0..15). Binaural is dropped, see below. | `ambisonic.rs` |
| 4 | Speaker array coefficient tables | Create, destroy and memory size are implemented; layouts are validated and kept. No table is written to title memory, see below. | `speaker_array.rs` |
| 5 | Software gain | Implemented: AudioOut2 per-channel gains, legacy per-channel volume (unity 32768), pad-speaker mix level, plus master, pad-speaker and vibration settings. | `mix.rs`, `out2.rs`, `legacy.rs` |
| 6 | 8-channel non-STD order | Implemented in the bed matrix, together with the downmix to 5.1 and stereo. | `layout.rs` |
| 7 | Blocking push with backpressure | Implemented against the real device queue, with the 200 ms stall recovery and a sample-clock fallback when there is no device. | `pacing.rs` |
| 8 | Port state and speaker info from the device, output setting | Implemented. `auto` follows the default device's channel count; a fixed output can be set. | `layout.rs`, `sdl.rs`, `settings.rs` |
| 9 | Audio haptics | Implemented two ways: PCM to a controller's own audio device, or a two-band envelope to the rumble motors. The device path is untested on hardware. | `haptics.rs` |
| 10 | Legacy port semantics | Implemented: port types, all eight formats, any sample rate, null-pointer flush, pad-speaker default mix level, blocking output. | `legacy.rs` |
| 11 | Diagnostics | Implemented: underruns, stalls, "not ready" answers, refused puts, streams opened, re-routes, peak, first audible grain, first call of each import. | `diag.rs`, `guest.rs` |
| 12 | AJM, ACM, AvPlayer, Voice | Dropped from this task, see below. | |

Rows of the audit's mapping table that were "adapter" or "missing" and are not in the list above:

| Feature | Result |
|---|---|
| Initialize, ResetParam, QueryMemory, ContextSetAttributes, Set3DLatency | Implemented. Context attributes are accepted and not interpreted; the 3D latency is stored and not applied. |
| Port attribute "position" | Implemented instead of dropped: the object is encoded as a point source and goes through the same decoder. The title does not use it; the axis convention (x right, y up, z front) is the executing base's assumption. |
| PCM copied at `PortSetAttributes` | Implemented. A port that is not fed for a grain is silent for that grain. |
| Pad-speaker fallback to the main output | Implemented (centre speaker on 5.1/7.1, both fronts at half power on stereo). |
| Pause and resume | Implemented as `SdlBackend::set_paused`. While paused nothing is queued and pushes keep real time on the sample clock. |
| Device hot-plug | SDL moves default-device streams. In addition the owner re-reads the device set (SDL event watch plus a 1 s poll), re-routes when the default device's channel class changes under `auto`, and looks for a controller audio device again. |
| Device enumeration | `sdl::playback_devices()`. Choosing a non-default output device is not implemented; neither side had it. |
| Resampling and format conversion | SDL audio streams. The mix runs at 48 kHz float; a channel port or legacy port at another rate gets its own stream. |

## Dropped, with reasons

- **Binaural (HRTF) rendering for headphones.** The audit marked it optional. It needs a measured HRIR set, which the repository does not have. Headphones get the stereo decode. Port state and speaker info still report a headphone route when that output is selected.
- **Speaker array coefficient tables in title memory.** The title imports `GetSpeakerArrayMemorySize`, `SpeakerArrayCreate` and `SpeakerArrayDestroy`, and neither coefficient getter. The buffer's console format is unknown and nothing reads it. The array record is kept by handle, and `SpeakerArray::decoder()` builds the ambisonic decoder for a horizontal array, so a reader can be served if one turns up. Decoders for 3D arrays are not built.
- **12-channel beds.** The title never opens one. A bed with an unusual channel count has its first 8 channels mapped straight and is logged once.
- **AJM, ACM, AvPlayer, Voice (37 imports).** They never open a device. Replacing them means runtime Opus and MP3 decoding behind the AJM batch ABI, a media player, and an FFT and convolution reverb that Kyty does not compute either. That is separate work from the output layer and needs its own scope decision. They stay on the executing base. The movie player's audio still reaches the native owner, because it plays through a legacy `sceAudioOut` port.
- **`reroute_counter` always 0.** Not kept. The counter now changes when the route really changes, which is what makes the title's re-route path (08386110) re-read the port state.
- **The old `sv-av` audio endpoints and witness.** Not extended. They stay dead code for the cleanup card.

## Behaviour worth knowing before the switch

- **Pacing.** A push queues one grain and waits until the device queue is back at the latency target (40 ms by default, whole grains, 2..16). Priming pushes return at once. `ContextAdvance` answers "not ready" from the real queue: grains beyond the target count against the queue depth. Kyty modelled the queue from wall-clock time instead.
- **One stream per context.** Bed, ambisonic bus and pad-speaker fallback are mixed in software into one stream in the output's layout. Kyty opened one stream per port and let SDL mix.
- **Output layout.** With `auto` the title is told TV (2 ch), sound bar (6 ch) or AV receiver (8 ch) from the default device's channel count, so it mixes its bed for the real layout. Kyty reported its config value. With 3D audio on, beds are reported as 8 channels and downmixed here.
- **3D audio is off by default**, matching Kyty's default. Whether the title feeds its ambisonic ports with the flag off is not known; the decoder runs whenever they are fed.
- **Downmix has no normalisation.** Centre and surrounds fold in at half power and the LFE is dropped on stereo. Loud material can exceed full scale; the device clips it.

## Settings

Read once from the environment; each has a setter on `sv_audio::guest::owner().settings` for the overlay.

| Variable | Values | Default |
|---|---|---|
| `SKYLINEVICE_AUDIO_OUTPUT` | `auto`, `tv`, `soundbar`, `avreceiver`, `headphones` | `auto` |
| `SKYLINEVICE_AUDIO_3D` | `0`, `1` | `0` |
| `SKYLINEVICE_AUDIO_LATENCY_MS` | 10..200 | 40 |
| `SKYLINEVICE_AUDIO_VOLUME` | 0..1 | 1 |
| `SKYLINEVICE_AUDIO_PADSPK_VOLUME` | 0..1 | 1 |
| `SKYLINEVICE_AUDIO_VIBRATION` | 0..1 | 1 |
| `SKYLINEVICE_AUDIO_HAPTICS` | `auto`, `device`, `rumble`, `off` | `auto` |
| `SKYLINEVICE_TRACE_AUDIO` | set | unset: each event is logged once |

## Verification

Run from the repository root. None of these opens a window or plays sound.

```
cargo test -p sv-audio                                   # 65 device-free tests
cargo test -p sv-audio -- --include-ignored sdl_dummy    # real SDL backend on the dummy driver, about 1.5 s
py -3.12 -B tools/title-startup/tests/av/test_ps5_native_audio.py
```

The Python check needs `PYTHONPATH=tools/title-startup;tools/title-startup/tests/guard` (or run it through `tests/run_gpu_free.py`).

What the tests cover: the title's exact contract (3 + 36 ports, depth 2, 256-frame grains) priming and then running one grain per period for 1000 grains; Advance and queue level; PCM copy and consumption; gains; attribute errors; ambisonic and point-source decode; bed downmix and reorder; pad-speaker and vibration routing; route change; no device and paused device; a port at another rate; ports replaced while another thread pushes; legacy formats, volume, cadence, flush and limits; decoder symmetry, speaker peaks and power; the PLT table against the retail ELF.

Manual check after the migration task wires the installer (one boot):

1. Log shows `[audio-native] first call:` lines for Initialize, ContextCreate, PortCreate, Advance and Push, one `opened Main stream` line and a `route:` line.
2. `AUDIO_NATIVE_FIRST_NONZERO_PCM` appears and the intro movie and menu are audible.
3. No `stall` line; `underrun` at most during loading hitches.
4. The frame-time graph stays as before. The audio thread blocks in the push, so a wrong pace would not show there directly, but a pile-up of "not ready" answers would show in the counters (`owner().stats.snapshot()`).
5. With a pad attached, vibration cues produce rumble.

## Notes for the migration task

- Wiring is two edits in `attach_ps5_arena.py`: append `NATIVE_AUDIO` (the module's `EXPORTS`) to the export name list and call `install_native_audio(...)` next to `install_native_ampr(...)`. The 24 `Plt_sceAudioOut*` rows are already in `retail-1.0-symbols.tsv`. `test_not_in_the_attach_plan_yet` in the Python check then has to be inverted.
- Move all 24 entries together. The two libraries share the pad-speaker and vibration routing, and a split would leave two owners holding device streams.
- Keep a switch back to Kyty while bringing it up: leaving the installer out of the plan is that switch.
- Stack alignment: Kyty marks its `PortCreate` to realign the stack because another title calls it misaligned. The Rust entry points assume SysV alignment. If this title does the same, the thunk has to align before the call.
- Kyty's own SDL3 copy stops opening audio once the PLT entries are redirected; only the DLL's copy holds a WASAPI session. The owner never quits the SDL audio subsystem.
- The rumble envelope is sent to pad port 0 through `sv_input::set_vibration` and shares the motors with `scePadSetVibration`. It only sends while the vibration port carries signal.

## Not established

- Anything that needs a boot: audible output, the bed channel count the title settles on, how often Advance answers "not ready", real latency.
- The controller audio-device path (4-channel DualSense endpoint) on hardware.
- Whether this title calls any of the 24 imports with a misaligned stack.
- How the native ambisonic decode sounds next to Kyty's OpenAL Soft render. There is no console capture to compare either against.
- The console's real values for the context memory size, the speaker-array memory size, the speaker `type` field and the pad-speaker default mix level. They are the values the executing base used.
