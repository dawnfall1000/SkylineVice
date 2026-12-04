//! The SR (`sr_tracing` / `sr_denoising` / tiled-upscale) compute lowering, moved verbatim from
//! `sv-rt::startup_rt_sr_lower` so the general transformer and sv-rt share one decoder and one semantics table.
//! sv-rt re-exports these modules; their behaviour is unchanged (same source, same tables).
pub use crate::{cpu, decode, sem};
pub mod interp;
pub mod isa;
pub mod plan;
pub mod spv;
