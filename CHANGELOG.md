# Changelog

## Unreleased

### Changed

- Title audio now uses the engine-native PC layer (`crates/sv-audio`, PCL in task terminology) over SDL3. The title mixer remains stock; all 61 output, codec, DSP, media and Voice imports are redirected together. Native AJM uses Rust Opus/MP3, ACM computes CPU DSP, and AvPlayer uses FFmpeg 7.x shared libraries.
- Audio has explicit normal-host initialize/shutdown/reinitialize, real-device queue pacing, channel conversion, gain, ambisonic decoding and controller routing.

### Removed

- Retired Kyty (`KyT`) audio implementation, registrations, internal tests/targets, dead audio options and exclusive OpenAL Soft/LibAtrac9/C Opus dependencies. SDL3 and FFmpeg remain required by live consumers. No-plan title audio is no longer available from the patched base.

### Migration and verification

- Rebuild matching arena/bridge/plan, replace old downstream internal C++ audio usage, and deploy FFmpeg 7.x x64 shared DLLs. See [architecture](docs/engine/audio-native/README.md) and [verified API/config migration](docs/engine/audio-native/api-migration.md). Old `--audio-output`/`--audio-3d` settings move to `SKYLINEVICE_AUDIO_OUTPUT`/`SKYLINEVICE_AUDIO_3D`; `--mic` has no replacement. Internal Kyty C++ and AnyPS5-era endpoint APIs are not binary/source-compatible aliases of the new SysV title facades.
- Consolidated QA retains the reproduced off-rate AudioOut2 queue-growth failure (AR-01), intermittent dummy pause timing (AR-03), full-suite failures and unavailable title/hardware/platform coverage. Off-rate refused-put diagnostics are fixed (AR-02); this does not repair queue growth. The protected `AGENTS.md` ownership sentence remains an approval-blocked documentation exception.
- Supplemental Windows digital-loopback QA verifies native 48 kHz stereo AudioOut against an independent WASAPI control, master/per-channel attenuation and mute. The temporary quiet endpoint gain/mute change is restored and checked. This closes a narrow output-observability gap, not actual-title/acoustic parity; the muted-endpoint negative control still correctly fails.
- See [executed QA results and blocked gates](docs/engine/audio-native/verification.md). Removal/build success does **not** certify full platform coverage, physical hot-plug, audible title playback or acoustic parity.
