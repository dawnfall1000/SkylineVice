//! Convert mounted readiness or an extracted sgaProg header into a lowering input.
use crate::api::{ComputeIn, Stage, StageInput, StageKey};
use anyhow::{Context, Result, bail, ensure};
use sv_effects::startup_effect_readiness::{
    EffectReadiness, PassStages, Reflection, StageId, StageProgram, reflect_stage_header_admitting_trinity,
};

fn mounted_program(readiness: &EffectReadiness, id: StageId) -> Result<&StageProgram> {
    readiness
        .stage(id)
        .with_context(|| format!("stage {}-{} is not mounted", id.family, id.ordinal))?
        .program
        .as_ref()
        .with_context(|| {
            format!(
                "stage {}-{} is an intentional retail skip",
                id.family, id.ordinal
            )
        })
}

/// Stage-only compatibility entry point. Use `pass_stage_input` for linked pixels.
pub fn stage_input(
    readiness: &EffectReadiness,
    id: StageId,
    wave32: bool,
) -> Result<StageInput<'_>> {
    mounted_input(readiness, id, Some(wave32), vec![])
}

/// Build the stage ABI for one verified pass, including its actual pixel interpolants.
pub fn pass_stage_input<'a>(
    readiness: &'a EffectReadiness,
    pass: &PassStages,
    id: StageId,
) -> Result<StageInput<'a>> {
    let links = match pass {
        PassStages::Graphics {
            fragment: Some(pixel),
            interpolants,
            ..
        } if *pixel == id => interpolants
            .iter()
            .map(|link| (link.fragment_input.0, link.vertex_output.map(|v| v.0)))
            .collect(),
        PassStages::Graphics { vertex, .. } if *vertex == id => vec![],
        PassStages::Compute(compute) if *compute == id => vec![],
        _ => bail!("stage {}-{} is not in this pass", id.family, id.ordinal),
    };
    mounted_input(readiness, id, None, links)
}

fn mounted_input(
    readiness: &EffectReadiness,
    id: StageId,
    wave32: Option<bool>,
    links: Vec<(u32, Option<u32>)>,
) -> Result<StageInput<'_>> {
    let bytes = readiness.catalog().bytes();
    let program = mounted_program(readiness, id)?;
    let code = bytes
        .get(program.code.clone())
        .context("stage code outside the catalog")?;
    let input = from_reflection(
        id,
        program.binary_type,
        wave32,
        bytes,
        code,
        &program.reflection,
        links,
    )?;
    if let Some(stage) = readiness.stage(id) {
        let extension = bytes.get(stage.extension.clone()).context("stage extension outside the catalog")?;
        crate::fetch::contract(&input, Some(extension))?;
    }
    Ok(input)
}

/// Offline equivalent of the pass adapter. `vertex_header` must come from the selected
/// pass's vertex stage, not an arbitrary producer of the same semantic names.
pub fn extracted_stage_input<'a>(
    key: StageKey,
    header: &[u8],
    code: &'a [u8],
    vertex_header: Option<(u32, &[u8])>,
) -> Result<StageInput<'a>> {
    let id = StageId {
        family: key.family,
        ordinal: key.ordinal,
    };
    let (binary_type, r) = extracted_reflection(id, header)?;
    let links = if key.family == 1 {
        let (ordinal, header) =
            vertex_header.context("pixel stage needs its pass's vertex header")?;
        let (_, vertex) = extracted_reflection(StageId { family: 0, ordinal }, header)?;
        r.inputs
            .iter()
            .map(|input| {
                let output = vertex
                    .outputs
                    .iter()
                    .find(|output| output.semantic() == input.semantic());
                (input.0, output.map(|v| v.0))
            })
            .collect()
    } else {
        ensure!(vertex_header.is_none(), "unexpected paired vertex stage");
        vec![]
    };
    from_reflection(id, binary_type, None, header, code, &r, links)
}

// Keep the readiness gate strict. The offline report distinguishes target 15
// (Trinity) and its opcode/ABI requirements from a nonzero embedded pointer,
// and names occupied direct resource kind 4 instead of treating it as SRT data.
fn extracted_reflection(id: StageId, header: &[u8]) -> Result<(u8, Reflection)> {
    // r47-n4: extracted (offline) stages admit the PS5 Pro target-15 header; the lowering decoder still refuses every
    // opcode it cannot decode exactly (e.g. MIMG 0xe5 BVH8), so admission never turns an unknown instruction into code.
    let err = match reflect_stage_header_admitting_trinity(id, header) {
        Ok(result) => return Ok(result),
        Err(err) => err,
    };
    let diagnose = || -> Option<String> {
        let at = |field: usize| -> Option<usize> {
            let rel = i64::from_le_bytes(header.get(field..field.checked_add(8)?)?.try_into().ok()?);
            let absolute = usize::try_from(i64::try_from(field).ok()?.checked_add(rel)?).ok()?;
            (rel != 0 && absolute >= 0x60 && absolute < header.len()).then_some(absolute)
        };
        match err.reason {
            "unsupported shader target or embedded code pointer" => {
                let target = u32::from_le_bytes(header.get(0x4c..0x50)?.try_into().ok()?);
                let pointer = u64::from_le_bytes(header.get(0x10..0x18)?.try_into().ok()?);
                Some(format!("stage {}-{} shader target {target}{} / embedded code pointer {pointer:#x}; only target 14 with an empty pointer is admitted",
                    id.family, id.ordinal, if target == 15 { " (Trinity)" } else { "" }))
            }
            "unsupported direct shader resource kind" => {
                let base = at(at(0x08)?)?;
                let kind = err.offset.checked_sub(base)? / 2;
                let reg = u16::from_le_bytes(header.get(err.offset..err.offset.checked_add(2)?)?.try_into().ok()?);
                let role = if kind == 4 { " (internal global table; needs a native producer)" } else { "" };
                Some(format!("stage {}-{} direct resource kind {kind}{role} at user-data dword {reg}", id.family, id.ordinal))
            }
            _ => None,
        }
    };
    match diagnose() {
        Some(context) => Err(anyhow::Error::new(err).context(context)),
        None => Err(err.into()),
    }
}

fn from_reflection<'a>(
    id: StageId,
    binary_type: u8,
    wave32: Option<bool>,
    bytes: &[u8],
    code: &'a [u8],
    r: &Reflection,
    interpolants: Vec<(u32, Option<u32>)>,
) -> Result<StageInput<'a>> {
    let kind = match id.family {
        0 => Stage::Vertex, // vertex-facing NGG; primitive export remains a checked refusal
        1 => Stage::Pixel,
        5 => Stage::Compute,
        f => bail!("FXDB family {f} has no verified stage role for sv-shader"),
    };
    let pairs = |range: std::ops::Range<usize>| -> Result<_> {
        let rows = bytes
            .get(range)
            .context("register rows outside stage metadata")?;
        ensure!(rows.len() % 8 == 0, "misaligned register rows");
        Ok(rows.chunks_exact(8).map(|row| {
            (
                u32::from_le_bytes(row[0..4].try_into().unwrap()),
                u32::from_le_bytes(row[4..8].try_into().unwrap()),
            )
        }))
    };
    let context: Vec<_> = pairs(r.context_registers.clone())?.collect();
    let specials = bytes
        .get(r.specials.clone())
        .context("specials outside stage metadata")?;
    let word = |at| {
        specials
            .get(at..at + 4)
            .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
    };
    let wave32 = match wave32 {
        Some(wave32) => wave32,
        None => crate::io::retail_wave32(
            binary_type,
            r.compute.as_ref().map(|c| c.dispatch_modifier),
            context
                .iter()
                .find(|(reg, _)| *reg == 0x1b6)
                .map(|(_, v)| *v),
            word(8).zip(word(12)),
        )?,
    };
    // PS context registers are in a distinct namespace; give that table priority
    // for the original SPI/CB state used by the IO handler.
    let mut regs: Vec<_> = if kind == Stage::Pixel {
        context.clone()
    } else {
        vec![]
    };
    regs.extend(pairs(r.shader_registers.clone())?);
    // r66 mesh: PA_CL_VS_OUT_CNTL (context 0x207) decides which POS1/POS2 exports are point size / layer / viewport /
    // clip-cull distances. Expose it for vertex-facing stages (no collision: the SH table of these stages ends at 0xcb).
    if kind == Stage::Vertex {
        for (reg, value) in &context {
            if *reg == crate::ngg::PA_CL_VS_OUT_CNTL && !regs.iter().any(|r| r.0 == *reg) {
                regs.push((*reg, *value));
            }
        }
    }
    // NGG stages: the VGT_SHADER_STAGES_EN special pair (passthrough/primgen bits) gates `ngg::prove` (r34-a1).
    // Context offset 0x2d5 does not collide with the SH-relative offsets of the shader table (0x80..0xcb).
    if kind == Stage::Vertex {
        if let (Some(reg), Some(value)) = (word(8), word(12)) {
            if reg == crate::ngg::VGT_SHADER_STAGES_EN && !regs.iter().any(|r| r.0 == reg) {
                regs.push((reg, value));
            }
        }
    }
    Ok(StageInput {
        key: StageKey {
            family: id.family,
            ordinal: id.ordinal,
        },
        stage: kind,
        code,
        wave32,
        // User dword k corresponds to physical SGPR k even if the range starts above zero.
        user_sgprs: r.user_data_dwords.end,
        direct_user_dwords: r.direct_user_dwords,
        srt_dwords: r.srt_dwords,
        embedded_cb_dqw: r.embedded_constant_buffer_dqw,
        inputs: r.inputs.iter().map(|s| s.0).collect(),
        outputs: r.outputs.iter().map(|s| s.0).collect(),
        interpolants,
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
