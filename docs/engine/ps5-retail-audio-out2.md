# PS5 retail AudioOut2 playback

> **Historical AnyPS5-era implementation and trace evidence, not current integration instructions.** The current title imports route to `crates/sv-audio` (engine-native PCL over SDL3); Kyty's audio layer has been removed. Use [current architecture and migration](audio-native/README.md) and [QA verification](audio-native/verification.md). The old PRX build, fallback and debugger commands below apply only to that historical provider.

The pinned AnyPS5 provider owns the title-facing audio ABI, graph, mixing and timing. The Rust host supplies the SDL3 endpoint for the provider's main PCM mix.

The normal visible boot log records loading `libs/libSceAudioOut.prx`. The current retail import registry resolves both AudioOut2 and legacy AudioOut imports to that provider. The captured boot ends at the post-present guard and contains no AudioOut2 invocation or PCM trace. The following call targets were checked against the original retail ELF bytes. [Normal boot log](../../target/ps5-visible-boot.log) · [Retail import registry](../../target/ps5-boot-current/retail.registry.json)

| Retail ELF call site | Operation |
|---|---|
| `0x08385746 → 0x08F66F20` | `sceAudioOut2Initialize` |
| `0x083857D3 → 0x08F66F50` | `sceAudioOut2ContextCreate` |
| `0x0838761D`, `0x083876A3`, `0x08387735`, `0x083877EA → 0x08F66F10` | `sceAudioOut2PortSetAttributes` |
| `0x08387811 → 0x08F66FE0` | `sceAudioOut2ContextAdvance` |
| `0x04157D92 → 0x08F66FF0` | `sceAudioOut2ContextPush` |
| `0x083868A9 → 0x08F66FC0` | `sceAudioOut2ContextDestroy` |
| `0x08D55FDD → 0x08F66EA0`, `0x08D5719C → 0x08F66EB0` | Legacy AudioOut open and output on the optional frame-scheduler route |

The provider captures grains from the guest ports, folds the bed and object mix to stereo, and applies its gain and limiter. The main device callback consumes interleaved stereo float at 48 kHz. The bridge lets SDL3 call that same callback as the endpoint needs frames. SDL3 handles rate and channel conversion to the default Windows playback device. AnyPS5 continues to manage priming, blocking pushes, queue backpressure, underruns, and the controller routes. The legacy AudioOut calls and the controller endpoint still use the pinned provider's existing backend. [AnyPS5 context and mixer](../../external/AnyPS5/core/libs/prx/libSceAudioOut/src/AudioOut2Context.cpp)

## Integrate and verify

Use the normal arena Cargo build and the Windows AnyPS5 configure command with the repository's CMake include. The include applies the AudioOut2 bridge to a copy of the pinned provider sources in the build tree. Stage `target/arena-host/release/skylinevice_arena.dll` beside the retail executable and `target/anyps5-current-full/core/libs/libs/libSceAudioOut.prx` in that boot's `libs` directory. [Windows build and staging](../history/ps5-boot-architecture.md#reproduce-the-converted-image) · [Provider build include](../../tools/providers/anyps5-windows-providers.cmake) · [Rust endpoint](../../crates/skylinevice-arena-host/src/av/audio_out2.rs)

The arena prepares and retains SDL audio on the initial title thread at the normal display probe. The provider opens a paused endpoint at context creation, publishes its handle to the callback, then resumes it. It destroys the endpoint outside the context lock before freeing the callback context. If the SDL owner exits first, SDL joins the callbacks and releases device streams before the provider can close the retained callback handles. The existing provider fallback is used if the host or SDL3 endpoint is unavailable.

On the next normal boot, set `APS5_TRACE_AUDIOOUT2=1` and capture the first context creation, `SDL3 main playback opened`, first advance and push, and a summary with a nonzero mix peak. Check the caller and relocated imports at the sites above if the trace reaches the audio graph. If the stock endpoint is selected, capture whether context creation preceded the SDL3 display probe or the endpoint failed to open. Compare queue depth, underruns and dropped grains because the SDL3 endpoint can request a different callback size from SDL2's 512 frames. Audible title playback and teardown still require a live run.

The TXD slab-owner run opened SDL3 and passed title PCM pointers to AudioOut2. Over 12 pushes the unread mix went from 48 ms to 5 ms, with zero dropped grains and two additional primes. The provider reported a mix peak of `0.000` before the SDL callback, and the staged DLL's `AUDIOOUT2_SDL3_FIRST_NONZERO_PCM` marker never appeared. The provider trace rounds its peak to three decimal places. These results establish callback consumption and a quiet provider mix at trace precision, but not exact silence or its source. [Quiet-stage trace](../../target/ps5-menu-regular-ui-txd-slab-owner.log#L4547) · [Provider mixing and callback](../../external/AnyPS5/core/libs/prx/libSceAudioOut/src/AudioOut2Context.cpp)

The original path for `audio:/Core.Metadata.rpf` is called at ELF VAs `0x06F565BE` and `0x041E4C50`, both targeting `0x033E7570`. The latter runs before regular-renderer installation. The decoded path identifies a metadata request. Its resolution result is tested at `0x033E75C5`. For one optional observation of actual upstream stream activity on the next boot, arm `bp /1 retail+0x08397c7c ".echo TITLE_AUDIO_PCM_RING_READY;r eax;gc"`. This title-side branch admits the ring published at `0x0DD2ACE0` only with at least 513 buffered bytes. Its consumer converts signed 16-bit samples to float beginning at `0x08387D47`, ahead of port submission. The marker establishes readable title PCM on this route. The existing SDL3 peak marker establishes nonzero samples independently. [Install-stage trace](../../target/ps5-retail-post-install-ui-route.md)

## Bounded title-to-SDL3 PCM witness

The `smh-empty` boot opened SDL3 and reached AudioOut2 Advance and Push. At 127 and 305 pushes the provider reported `0.000` rounded peak, 42 ms unread, one prime, and no dropped grains. The capture has neither an exact title-buffer peak nor `AUDIOOUT2_SDL3_FIRST_NONZERO_PCM`. It does not show where the silence starts. [First Advance/Push](../../target/ps5-menu-regular-ui-smh-empty.log#L870) · [Provider summaries](../../target/ps5-menu-regular-ui-smh-empty.log#L1170)

Set `APS5_TRACE_AUDIOOUT2=1`. In the **private** normal `0x0 0x0` stage profile, insert this before its final `g`, after both `retail` and `skylinevice_arena` are mapped:

```text
$$><D:/SkylineVice/tools/boot/ps5-menu-audio-pcm-witness.cdb
```

Use this instead of the upstream ring/source witness for the same run (both reserve breakpoint 4083). The diagnostic reserves breakpoints 4083–4084 and debugger scratch `t0`–`t8`. It changes no title data or audio routing. Debugger stops can perturb timing; do not use this capture for underrun or latency measurements.

- `TITLE_AUDIO_ADVANCE_PCM` samples call-site hit 128, at PE RVA `0x08397811`, after the title sets the port attributes and immediately before it calls Advance. Groups 0–3 are the submitted bed pointer, up to 36 contiguous mono object grains (when enabled), mono pad speaker, and stereo type-6 pad data. Check the provider's context and port format logs for the expected 256-frame layout. Separate missing/disabled ranges (`UNAVAILABLE`) from measured silence.
- `AUDIOOUT2_SDL3_ACCEPTED_PCM` samples the first successful `SDL_PutAudioStreamData` return for the same context within the next eight refill submissions. It measures the exact queued 48 kHz stereo float chunk, after the provider's output callback, not after endpoint conversion or at the speakers. Queueing and priming can put a different grain in this chunk; compare the two observations by context and startup phase, not sample-for-sample. Check the existing provider summaries and `AUDIOOUT2_SDL3_FIRST_NONZERO_PCM` as independent window/first-nonzero observations.
- `abs_peak_bits` is the magnitude of the largest finite float, printed as IEEE-754 hex. Only a readable range with `abs_peak_bits=00000000` and `nonfinite=0` is measured digital silence. Nonzero bed/object PCM with a zero SDL chunk is not enough to assign a mixer fault; nonzero SDL PCM is evidence of stream acceptance, not audible playback. Pad-only nonzero data is not evidence of main-mix input.

The script checks instruction bytes before arming. SDL3 return RVAs `0x25328C` (`smh-empty`) and `0x2603CC` (checked release DLL) were verified offline in the refill path. If rebuilt code produces `AUDIOOUT2_SDL3_WITNESS_SITE_UNVERIFIED`, follow `skylinevice_audio_out2_open` to its refill callback in the staged DLL and locate the return from `SDL_PutAudioStreamData`. Confirm the buffer/byte/context registers are still `r14`/`ebp`/`poi(rsi+8)` before updating the private copy. If the title guard fails, do not bypass it. CDB fixture tests exercised the debugger commands, not retail audio. Actual title PCM and audibility still need a normal boot.

## Bink movie PCM is separate from AJM voice PCM

`0x081A1290` is the movie-request updater. A non-null movie shell at request slot `+8` and an armed byte at `+0x69C` only admit the update. They do not prove that the file opened, a sound track was selected, or a PCM buffer is ready. `0x02469F42` publishes the shell, `0x0246ADBD` arms the slot, and the movie open routines publish the decoder separately at shell `+0x50`.

The embedded Bink audio callbacks register a decoder-keyed private track ring at `0x02801CD2` and publish decoded bytes at `0x089DFE6E` / `0x089DFF6B`. The updater must match that decoder and find data in the private ring. Movie routing at `0x081A4370` can send PCM to movie voices instead of filling the mixer bed ring at `0x0DD2ACE0`. In bed mode, `0x081A47AA` publishes the copied bytes and `0x08387C71` checks availability in the mixer. This is separate from the AJM path, where `0x0078ACB9` queues DecodeSplit and `0x0078AB28` publishes to a voice-local ring.

In `r28-witness`, the movie request gate passed in all four samples. The global bed append was not observed, and six mixer samples saw zero available bytes. The mixer acquired a non-null graph entry after the first grain, but the provider saw zero input peaks across 39 ports. The request gate did not block those samples, and the provider was already receiving silence. The evidence does not distinguish an unopened or silent movie track from alternate movie routing, nor does it establish that menu voices failed to start. Use the `g13` movie, graph, and AJM result probes in `tools/boot/r25_witness_gen.py` to separate those cases in a normal boot that reaches the menu.
