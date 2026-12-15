//! `sv-shader`: the general RDNA2 (gfx10.3, PS5) ISA -> SPIR-V transformer — the shared primitive owner for every
//! title program the native renderer runs (VS / PS / CS and the geometry variants the inventory needs).
//!
//! Inputs are the stage bytes from the user's local dump plus the FXDB user-data / interface metadata
//! (`StageInput`); the output is SPIR-V plus the reflected descriptor / push-constant / IO layout and workgroup
//! size (`Lowered`). See `target/r31-shader-api.md` for the contract, the lowering model and the module owners.
//! Nothing here embeds shader payloads.
#![allow(dead_code)]
#![allow(clippy::too_many_arguments)]

pub mod alu;
pub mod api;
pub mod builder;
pub mod cfg;
pub mod cpu;
mod compute_exec;
mod dead_vcc;
pub mod ctx;
pub mod decode;
pub mod driver;
mod wind_probe;
pub use wind_probe::{WIND_PROBE_GROUPS, WIND_PROBE_WORDS};
pub const WIND_PROBE_NOTE: &str = "diagnostic wind lane storage";
pub const WIND_PROBE_BINDING: u32 = 32767;
pub mod exec;
pub mod fetch;
#[cfg(all(feature = "fxdb", windows, target_arch = "x86_64"))]
pub mod fxdb;
pub mod handlers;
pub mod harness;
pub mod io;
mod interlock;
pub mod mem;
pub mod ngg;
mod ngg_forms;
pub mod pcrel;
pub mod quadadj;
pub mod reflect;
pub mod regs;
pub mod sem;
pub mod sr;
pub mod vs_inputs;
#[cfg(all(feature = "toolkit", windows, target_arch = "x86_64"))]
pub mod toolkit;
pub mod structurize;
pub mod wave;

mod base_alu;
pub mod pk16;
pub mod post_mask;
pub mod temporal;
mod cf;
mod ps_flat;
mod varying_link;
pub use varying_link::{MIXED_VARYING_REFUSAL, lower_graphics_pair, lower_graphics_pair_with_reflection};
mod interp16;
mod movrels;
mod sgpr_uniform;
mod lane_uniform;
mod wave32_dpp;
mod wave64;

pub use api::*;
/// Shared instruction-support knowledge (operand fields, wave-op lists) of the SR lowering.
pub use sr::isa;
pub use driver::{coverage, decode};
pub use handlers::InstLower;

/// Lower one stage program. See the crate docs and `target/r31-shader-api.md`.
pub fn lower(input: &StageInput<'_>, opts: &Options) -> anyhow::Result<Lowered> {
    driver::lower(input, opts)
}

/// Lower against an engine-witnessed image type instead of falling back to
/// `Unknown` storage formats or inferred image numeric classes.
pub fn lower_with_reflection(
    input: &StageInput<'_>, opts: &Options, reflection: &reflect::ReflectOptions,
) -> anyhow::Result<Lowered> {
    driver::lower_with_reflection(input, opts, reflection)
}

#[cfg(test)]
mod tests;
