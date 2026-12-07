//! Transformer entry point for the embedded retail Toolkit program bank.
//! Select a real engine pass before calling this. The output has no guest
//! object layout and must only be consumed by a native binding/recording path.

use crate::{Lowered, Options, StageKey, fxdb::extracted_stage_input, reflect::ReflectOptions};
use anyhow::{Context, Result, bail, ensure};
use ps5_shader_input::{ToolkitProgram, resolve_toolkit_program};
use std::path::Path;

fn key(program: &ToolkitProgram) -> Result<StageKey> {
    let family = match program.stage() {
        0 => 5,
        1 => 1,
        2 => 0,
        t => bail!("unsupported Toolkit stage type {t}"),
    };
    // Use the ELF cell, not a dense ordinal that could alias a mounted FXDB stage.
    Ok(StageKey {
        family,
        ordinal: program.cell(),
    })
}

/// Lower a selected Toolkit slot from the local dump using the same StageInput,
/// reflection and compiler path as a mounted FXDB stage. A graphics consumer
/// must supply the actual paired Toolkit vertex slot for each pixel stage.
/// Parser, decode, wave and reflection errors remain errors, never dummy code.
/// This does not publish guest cells, initialize the stock bank or create pipelines.
pub fn lower_toolkit_program(
    dump_root: impl AsRef<Path>,
    cell: u32,
    vertex_cell: Option<u32>,
    options: &Options,
    reflection: &ReflectOptions,
) -> Result<Lowered> {
    let program = resolve_toolkit_program(&dump_root, cell)
        .with_context(|| format!("Toolkit program at ELF {cell:08X}"))?;
    let stage_key = key(&program)?;
    ensure!(
        (stage_key.family == 1) == vertex_cell.is_some(),
        "Toolkit pixel stage needs its actual paired vertex stage; other stages do not"
    );
    let vertex = vertex_cell
        .map(|slot| resolve_toolkit_program(&dump_root, slot))
        .transpose()?;
    let link = if let Some(v) = &vertex {
        ensure!(
            key(v)?.family == 0,
            "paired Toolkit slot is not a vertex stage"
        );
        Some((v.cell(), v.header()))
    } else {
        None
    };
    let input = extracted_stage_input(stage_key, program.header(), program.code(), link)
        .with_context(|| format!("Toolkit reflection at ELF {cell:08X}"))?;
    crate::lower_with_reflection(&input, options, reflection)
        .with_context(|| format!("Toolkit lowering at ELF {cell:08X}"))
}
