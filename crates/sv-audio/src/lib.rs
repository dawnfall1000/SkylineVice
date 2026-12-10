//! sv-audio: native owner of the title's audio output, codec, DSP and media boundary.
//!
//! [`ajm`] owns runtime Opus/MP3 decode; [`acm`] owns CPU DSP; [`voice`] owns voice
//! bookkeeping. On Windows x86-64, `avplayer` owns FFmpeg media demux and decode.
//! All 61 audited imports are installed together; the arena supplies exported facades.
//!
//! The title mixes and spatialises its own audio and hands the system one channel bed, a
//! fifth-order ambisonic bus (36 mono object ports), a pad-speaker port and a vibration port
//! in 256-frame grains at 48 kHz. This crate owns what the console did below that boundary:
//! AudioOut2 contexts, users, ports and queue state ([`out2`]), legacy `sceAudioOut` ports
//! ([`legacy`]), the ambisonic decode ([`ambisonic`]), channel layouts and downmix
//! ([`layout`]), gain and sample conversion ([`mix`]), blocking-push pacing against the real
//! device queue ([`pacing`]), controller haptics and pad-speaker routing ([`haptics`]),
//! speaker array records ([`speaker_array`]), counters ([`diag`]) and the SDL3 device backend
//! with enumeration, hot-plug and pause/resume ([`sdl`]). [`guest`] holds the SysV entry
//! points for the 24 imports; the arena cdylib exports them.
//!
//! Everything except [`sdl`] and [`guest`] is device-free and runs against the [`backend`]
//! traits, so the queue, mix and pacing behaviour is unit-tested with a virtual clock.
//!
//! Map and gap list: `docs/engine/audio-native/kyty-audio-audit.md`; what this crate closes
//! and what it drops: `docs/engine/audio-native/native-audio-owner.md`.

pub mod abi;
pub mod acm;
pub mod ajm;
pub mod voice;
#[cfg(all(windows, target_arch = "x86_64"))]
pub mod avplayer;
pub mod ambisonic;
pub mod backend;
pub mod diag;
pub mod guest;
pub mod haptics;
pub mod layout;
pub mod legacy;
pub mod mix;
pub mod out2;
pub mod pacing;
pub mod sdl;
pub mod settings;
pub mod speaker_array;
pub mod testkit;

/// Internal mix rate. The title opens every port at 48 kHz; ports at another rate get their
/// own device stream and SDL resamples them.
pub const MIX_RATE: u32 = 48_000;
