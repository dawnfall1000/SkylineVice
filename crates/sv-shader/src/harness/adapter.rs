//! The only file of the harness that touches x1's lowering API. Everything else (sga reader, SPIR-V checks,
//! interpreter, batch driver) is independent of it.
//!
//! INTEGRATION (x1): replace the body of `lower` with the call into the sv-shader pipeline described in
//! `target/r31-shader-api.md` (stage binary + FXDB layout -> SPIR-V + reflected layout + workgroup size). Until
//! then `lower` returns `Err`, and `lower_all` records `lower=api-not-wired` for every program while still
//! running the decode, opcode-gap and interpreter columns (which do not need the lowerer).
use super::sga::Stage;
use anyhow::{Result, bail};

pub struct LowerInput<'a> {
    pub stage: Stage,
    /// FXDB program key (stable identity of the stage binary).
    pub key: u64,
    /// `sgaProg` header bytes (resource/user-data layout metadata) and ISA bytes.
    pub header: &'a [u8],
    pub code: &'a [u8],
}

pub struct Lowered {
    pub spirv: Vec<u32>,
    /// One-line reflection summary (descriptor/push-constant layout) for the report; may be empty.
    pub reflection: String,
    pub workgroup: Option<[u32; 3]>,
}

pub fn lower(_inp: &LowerInput) -> Result<Lowered> {
    bail!("api-not-wired: connect harness::adapter::lower to x1's sv-shader entry point")
}
