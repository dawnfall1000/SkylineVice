//! Adapter from the mounted FXDB readiness (`sv_effects::startup_effect_readiness`) to `StageInput`.
//!
//! Field mapping (all ranges index `EffectCatalog::bytes()`):
//! * code = `StageProgram::code`, shader registers = the 8-byte (register, value) rows of
//!   `Reflection::shader_registers` (source order, duplicates kept);
//! * `user_sgprs = Reflection::user_data_dwords.end`: user data register k is SGPR k, so the lowered module loads
//!   s[0 .. end) from push dwords [0 .. end) even when the declared range starts above 0;
//! * stage from the FXDB family: 0 vertex, 1 pixel, 5 compute (other families are refused here until their stage
//!   role is verified);
//! * `wave32` is the caller's: the source wave size comes from the dispatch / stage registers whose decode x4 owns.
use crate::api::{ComputeIn, Stage, StageInput, StageKey};
use anyhow::{Context, Result, bail};
use sv_effects::startup_effect_readiness::{EffectReadiness, StageId};

pub fn stage_input<'a>(readiness: &'a EffectReadiness, id: StageId, wave32: bool) -> Result<StageInput<'a>> {
    let bytes = readiness.catalog().bytes();
    let stage = readiness.stage(id).with_context(|| format!("stage {}-{} is not mounted", id.family, id.ordinal))?;
    let program = stage.program.as_ref().with_context(|| format!("stage {}-{} is an intentional retail skip", id.family, id.ordinal))?;
    let r = &program.reflection;
    let kind = match id.family {
        0 => Stage::Vertex,
        1 => Stage::Pixel,
        5 => Stage::Compute,
        f => bail!("FXDB family {f} has no verified stage role for sv-shader"),
    };
    let regs = bytes
        .get(r.shader_registers.clone())
        .context("shader register rows outside the catalog")?
        .chunks_exact(8)
        .map(|row| (u32::from_le_bytes(row[0..4].try_into().unwrap()), u32::from_le_bytes(row[4..8].try_into().unwrap())))
        .collect();
    let code = bytes.get(program.code.clone()).context("stage code outside the catalog")?;
    Ok(StageInput {
        key: StageKey { family: id.family, ordinal: id.ordinal },
        stage: kind,
        code,
        wave32,
        user_sgprs: r.user_data_dwords.end,
        direct_user_dwords: r.direct_user_dwords,
        srt_dwords: r.srt_dwords,
        embedded_cb_dqw: r.embedded_constant_buffer_dqw,
        inputs: r.inputs.iter().map(|s| s.0).collect(),
        outputs: r.outputs.iter().map(|s| s.0).collect(),
        interpolants: vec![],
        shader_registers: regs,
        compute: r.compute.as_ref().map(|c| ComputeIn {
            workgroup: c.workgroup.map(u32::from),
            lds_dwords: c.lds_dwords,
            workgroup_id: c.workgroup_id,
            workitem_id_components: c.workitem_id_components,
            scratch_dwords_per_thread: u32::from(c.scratch_dwords_per_thread),
        }),
    })
}
