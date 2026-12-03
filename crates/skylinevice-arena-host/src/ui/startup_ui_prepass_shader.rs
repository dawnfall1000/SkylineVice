//! Runtime lowering of the mounted `im/CS_BLIT_COLOUR` pair selected by retail
//! mode 15 at ELF 0x0113cfd5. The separate render producer owns attachments,
//! fixed state, vertices and selection of the live constant source.

use anyhow::{Context, Result, bail, ensure};
use ash::vk;

use crate::startup_callback_render::{INPUT, LOCATION, OUTPUT, Op, PUSH_CONSTANT, Spirv};
use crate::startup_effect_readiness::{EffectReadiness, PassStages, SideSource, StageId};

pub(crate) const BLIT_COLOUR_VERTEX_STRIDE: u32 = 0x18;

pub(crate) fn blit_colour_attributes() -> [vk::VertexInputAttributeDescription; 3] {
    [
        vk::VertexInputAttributeDescription::default().format(vk::Format::R32G32B32_SFLOAT),
        vk::VertexInputAttributeDescription::default()
            .location(1)
            .offset(12)
            .format(vk::Format::R8G8B8A8_UNORM),
        vk::VertexInputAttributeDescription::default()
            .location(2)
            .offset(16)
            .format(vk::Format::R32G32_SFLOAT),
    ]
}

pub(crate) fn blit_colour_range() -> vk::PushConstantRange {
    vk::PushConstantRange::default()
        .stage_flags(vk::ShaderStageFlags::FRAGMENT)
        .size(16)
}

/// Extract the four words read by the pixel program from the chosen live
/// 96-byte constant source. The shader does not read the preceding words.
pub(crate) fn blit_colour_constants(source: &[u8; 0x60]) -> &[u8; 16] {
    source[0x20..0x30].try_into().unwrap()
}

/// Produce `[vertex, fragment]` SPIR-V from the actual mounted shader pair.
/// The fragment stage uses no descriptors. Its original SRT pointer resolves
/// the constant-buffer address, replaced by the 16-byte push binding above.
pub(crate) fn lower_blit_colour(readiness: &EffectReadiness) -> Result<[Vec<u32>; 2]> {
    let bytes = readiness.catalog().bytes();
    let im = readiness
        .effect("im")
        .context("missing mounted im effect")?;
    let technique = readiness
        .technique(im, "CS_BLIT_COLOUR")
        .context("missing mounted CS_BLIT_COLOUR")?;
    ensure!(
        technique.ordinal == 38 && technique.passes == (0x26..0x27),
        "unexpected CS_BLIT_COLOUR technique"
    );
    let pass = im
        .pass(technique.ordinal, 0)
        .context("missing CS_BLIT_COLOUR pass 0x26")?;
    let PassStages::Graphics {
        vertex,
        fragment: Some(pixel),
        interpolants,
    } = &pass.stages
    else {
        bail!("CS_BLIT_COLOUR requires a linked graphics pair");
    };
    ensure!(
        *vertex
            == (StageId {
                family: 0,
                ordinal: 4
            })
            && *pixel
                == (StageId {
                    family: 1,
                    ordinal: 33
                })
            && interpolants.len() == 1
            && interpolants[0].fragment_input.0 == 0
            && interpolants[0]
                .vertex_output
                .is_some_and(|output| output.0 == 0)
            && pass.ordinal == 0x26
            && pass.side_indices == [None, Some(9), None, None],
        "unexpected CS_BLIT_COLOUR shader linkage"
    );
    let Some(SideSource::Inline(side)) = im.side_records.get(9) else {
        bail!("missing CS_BLIT_COLOUR constant pointer recipe");
    };
    fingerprint(&bytes[pass.record.clone()], 0xe580_0126_6e8e_2dc2)?;
    fingerprint(&bytes[side.clone()], 0x4f7e_c871_527f_c4d3)?;
    let stage = |id, header_hash, code_hash| -> Result<_> {
        let stage = readiness
            .stage(id)
            .and_then(|stage| stage.program.as_ref())
            .context("missing CS_BLIT_COLOUR shader stage")?;
        fingerprint(&bytes[stage.header.clone()], header_hash)?;
        let code = &bytes[stage.code.clone()];
        fingerprint(code, code_hash)?;
        Ok(code)
    };
    let vs = stage(*vertex, 0x6e6e_2d3c_890b_0517, 0x1bb7_d28a_bc62_c3a2)?;
    let ps = stage(*pixel, 0x95f9_3301_3669_6b71, 0xe73e_afcb_cef7_f6c2)?;
    Ok([lower_vertex(vs)?, lower_pixel(ps)?])
}

fn fingerprint(bytes: &[u8], expected: u64) -> Result<()> {
    let actual = bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    ensure!(
        actual == expected,
        "changed mounted CS_BLIT_COLOUR bytes ({actual:016x})"
    );
    Ok(())
}

fn word(code: &[u8], pc: usize) -> u32 {
    u32::from_le_bytes(code[pc..pc + 4].try_into().unwrap())
}

fn lower_vertex(code: &[u8]) -> Result<Vec<u32>> {
    // At 0x10c the formatted fetch supplies v9:v11 (XYZ), at 0x184
    // v6:v7 (UV), and at 0x1d4 v0:v3 (RGBA). The retail producer
    // binds the 0x0e7bb878 declaration and writes three 24-byte records.
    // Native input assembly performs the verified per-vertex fetch and
    // dispatch instead of the console primitive/export lane prelude.
    let mut spv = Spirv::default();
    let float = spv.global(Op::TypeFloat, &[32]);
    let vec2 = spv.global(Op::TypeVector, &[float, 2]);
    let vec3 = spv.global(Op::TypeVector, &[float, 3]);
    let vec4 = spv.global(Op::TypeVector, &[float, 4]);
    let xyz = spv.variable(vec3, INPUT);
    let rgba = spv.variable(vec4, INPUT);
    let uv = spv.variable(vec2, INPUT);
    let position = spv.variable(vec4, OUTPUT);
    let color = spv.variable(vec4, OUTPUT);
    let texcoord = spv.variable(vec2, OUTPUT);
    spv.decorate(&[xyz, LOCATION, 0]);
    spv.decorate(&[rgba, LOCATION, 1]);
    spv.decorate(&[uv, LOCATION, 2]);
    spv.decorate(&[position, 11, 0]); // BuiltIn Position
    spv.decorate(&[color, LOCATION, 0]);
    spv.decorate(&[texcoord, LOCATION, 1]);
    let main = spv.begin_main();
    let xyz_value = spv.value(Op::Load, vec3, &[xyz]);
    let color_value = spv.value(Op::Load, vec4, &[rgba]);
    let uv_value = spv.value(Op::Load, vec2, &[uv]);
    ensure!(
        word(code, 0x40) & 0x1ff == 0xf2,
        "unsupported CS_BLIT_COLOUR W"
    );
    let w = spv.constant(float, 1.0f32.to_bits());
    let clip = spv.value(Op::CompositeConstruct, vec4, &[xyz_value, w]);
    spv.store(position, clip);
    spv.store(color, color_value);
    spv.store(texcoord, uv_value);
    Ok(spv.finish(main, false, &[xyz, rgba, uv, position, color, texcoord]))
}

fn lower_pixel(code: &[u8]) -> Result<Vec<u32>> {
    // Perspective center interpolation of parameter 0 (SPI_PS_INPUT_ENA
    // and ADDR both 2). Scalar PC 0x24 reads float4 at source byte 0x20;
    // PC 0x40..0x4c multiplies components, and PC 0x50..0x58 packs
    // RG and BA using FP16 RTZ and exports attachment 0. No image op.
    ensure!(
        word(code, 0x28) & 0x1f_ffff == 0x20
            && [0x40, 0x44, 0x48, 0x4c]
                .into_iter()
                .all(|pc| word(code, pc) >> 25 == 8)
            && [0x50, 0x54]
                .into_iter()
                .all(|pc| word(code, pc) >> 25 == 0x2f),
        "unsupported CS_BLIT_COLOUR pixel operation"
    );
    let mut spv = Spirv::default();
    let glsl = spv.glsl450();
    let float = spv.global(Op::TypeFloat, &[32]);
    let vec4 = spv.global(Op::TypeVector, &[float, 4]);
    let uint = spv.global(Op::TypeInt, &[32, 0]);
    let color = spv.variable(vec4, INPUT);
    let target = spv.variable(vec4, OUTPUT);
    spv.decorate(&[color, LOCATION, 0]);
    spv.decorate(&[target, LOCATION, 0]);
    let block = spv.global(Op::TypeStruct, &[vec4]);
    spv.decorate(&[block, 2]); // Block
    spv.member_offset(block, 0, 0);
    let constants = spv.variable(block, PUSH_CONSTANT);
    let rgba_ptr = spv.global(Op::TypePointer, &[PUSH_CONSTANT, vec4]);
    let member = spv.constant(uint, 0);
    let main = spv.begin_main();
    let pointer = spv.value(Op::AccessChain, rgba_ptr, &[constants, member]);
    let factor = spv.value(Op::Load, vec4, &[pointer]);
    let varying = spv.value(Op::Load, vec4, &[color]);
    let product = spv.value(Op::FMul, vec4, &[varying, factor]);
    let rounded = spv.round_half_rtz_rgba(glsl, float, uint, vec4, product);
    spv.store(target, rounded);
    Ok(spv.finish(main, true, &[color, target]))
}
