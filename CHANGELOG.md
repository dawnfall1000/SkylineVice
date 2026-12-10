# Changelog

## Unreleased

### Changed

- Title audio now uses the engine-native PC layer (`crates/sv-audio`, PCL in task terminology) over SDL3. The title mixer remains stock; all 61 output, codec, DSP, media and Voice imports are redirected together. Native AJM uses Rust Opus/MP3, ACM computes CPU DSP, and AvPlayer uses FFmpeg 7.x shared libraries.
- Audio has explicit normal-host initialize/shutdown/reinitialize, real-device queue pacing, channel conversion, gain, ambisonic decoding and controller routing.

### Removed

- Retired Kyty (`KyT`) audio implementation, registrations, internal tests/targets, dead audio options and exclusive OpenAL Soft/LibAtrac9/C Opus dependencies. SDL3 and FFmpeg remain required by live consumers. No-plan title audio is no longer available from the patched base.

### Migration and verification

- Rebuild matching arena/bridge/plan, replace old downstream internal C++ audio usage, and deploy FFmpeg 7.x x64 shared DLLs. See [architecture and migration notes](docs/engine/audio-native/README.md).
- See [executed QA results and blocked gates](docs/engine/audio-native/verification.md). Removal/build success does **not** certify full platform coverage, physical hot-plug, audible title playback or acoustic parity.
