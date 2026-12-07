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
    lower_with(inp, false)
}

/// `single_sample_adjust_ballot`: r49-p3, see `crate::quadadj`.
pub fn lower_with(inp: &LowerInput<'_>, single_sample_adjust_ballot: bool) -> Result<Lowered> {
    lower_with_options(inp, crate::Options { single_sample_adjust_ballot, ..Default::default() })
}

pub fn lower_with_options(inp: &LowerInput<'_>, opts: crate::Options) -> Result<Lowered> {
    lower_with_reflection(inp, opts, &Default::default())
}

pub fn lower_with_reflection(
    inp: &LowerInput<'_>, opts: crate::Options, reflection: &crate::reflect::ReflectOptions,
) -> Result<Lowered> {
    #[cfg(all(feature = "fxdb", windows, target_arch = "x86_64"))]
    {
        let input =
            crate::fxdb::extracted_stage_input(inp.key, inp.header, inp.code, inp.vertex_header)?;
        crate::lower_with_reflection(
            &input,
            &crate::Options {
                debug_name: Some(inp.program_name.to_owned()),
                ..opts
            },
            reflection,
        )
    }
    #[cfg(not(all(feature = "fxdb", windows, target_arch = "x86_64")))]
    {
        let _ = (inp, opts, reflection);
        anyhow::bail!("offline FXDB lowering requires the fxdb feature on Windows x86_64")
    }
}

/// Keep the extracted vertex bytes paired with the fragment header used to build its links.
pub fn lower_pair(
    pixel: &LowerInput<'_>, vertex_code: &[u8], opts: crate::Options,
) -> Result<(crate::Lowered, crate::Lowered)> {
    #[cfg(all(feature = "fxdb", windows, target_arch = "x86_64"))]
    {
        let (ordinal, header) = pixel.vertex_header.ok_or_else(|| anyhow::anyhow!("missing paired VS header"))?;
        let vertex = crate::fxdb::extracted_stage_input(StageKey { family: 0, ordinal }, header, vertex_code, None)?;
        let ps = crate::fxdb::extracted_stage_input(pixel.key, pixel.header, pixel.code, pixel.vertex_header)?;
        crate::lower_graphics_pair(&vertex, &ps, &Default::default(), &crate::Options {
            debug_name: Some(pixel.program_name.to_owned()), ..opts
        })
    }
    #[cfg(not(all(feature = "fxdb", windows, target_arch = "x86_64")))]
    {
        let _ = (pixel, vertex_code, opts);
        anyhow::bail!("offline FXDB lowering requires the fxdb feature on Windows x86_64")
    }
}
