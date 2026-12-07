//! sv-awc: offline PS5 retail AWC parser and native Opus stem decoder.
//!
//! CPU-only development tool. It reproduces the engine's AWC header walk
//! (ELF 0x0837CD30) and the voice group builder's page/packet framing
//! (ELF 0x0078A8B0), and decodes each stem natively (pure-Rust Opus) to prove
//! that a bank read from the local dump satisfies every contract of the
//! engine voice -> AJM DecodeSplit -> AudioOut2 path before a boot.
//! Title bytes are read from the user's dump at run time; none are embedded.

pub mod awc;
pub mod scan;
pub mod stems;
pub mod wav;
