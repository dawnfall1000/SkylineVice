//! sv-av: SDL3 audio endpoints (AudioOut2 main mix and legacy AudioOut ports),
//! window display mode/desktop queries and SDL3 input feeding the AnyPS5
//! providers. Local dependency: sv-core only. No `no_mangle` here: the arena
//! cdylib keeps the exported C/sysv64 ABI as thin facade wrappers.
#![cfg(all(windows, target_arch = "x86_64"))]

pub mod audio_out2;
pub mod audio_witness;
pub mod display;
pub mod startup_audioout_adapter;
pub mod startup_input;
