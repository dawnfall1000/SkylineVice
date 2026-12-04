//! Connect the offline inventory harness to the public transformer API.
use crate::{Lowered, StageKey};
use anyhow::Result;

pub struct LowerInput<'a> {
    pub key: StageKey,
    pub program_name: &'a str,
    /// `sgaProg` header bytes (resource/user-data layout metadata) and ISA bytes.
    pub header: &'a [u8],
    pub code: &'a [u8],
    pub vertex_header: Option<(u32, &'a [u8])>,
}

pub fn lower(inp: &LowerInput<'_>) -> Result<Lowered> {
    #[cfg(all(feature = "fxdb", windows, target_arch = "x86_64"))]
    {
        let input =
            crate::fxdb::extracted_stage_input(inp.key, inp.header, inp.code, inp.vertex_header)?;
        crate::lower(
            &input,
            &crate::Options {
                debug_name: Some(inp.program_name.to_owned()),
                ..Default::default()
            },
        )
    }
    #[cfg(not(all(feature = "fxdb", windows, target_arch = "x86_64")))]
    {
        let _ = inp;
        anyhow::bail!("offline FXDB lowering requires the fxdb feature on Windows x86_64")
    }
}
