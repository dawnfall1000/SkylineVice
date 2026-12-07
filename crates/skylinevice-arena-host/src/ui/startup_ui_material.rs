//! Material selection at retail ELF 0x01a2043b, before 0x01a238b0
//! publishes console shader state. See 0x01a20123 for the retained fill.
//! Resolve the selector actually chosen by the title, including its override
//! and mask/clip branches, before selecting either native candidate here.
//! The pinned shader decoder resolves semantic 0x20900 as the only vertex
//! input of both programs. VSolid exports `[x', y', 0, 1]` at PC 0x108.
//! VTexTG exports that position and two generated UVs at PCs 0x120/0x128.
//! FTexTG interpolates the UVs and samples at PC 0x44. FSolid and FTexTG
//! both pack the output with FP16 RTZ before their attachment-0 export.
//! Obtain format and stride from the selected engine vertex recipe. Keep
//! target blend, stencil and masks from the actual renderer state.

use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};

use crate::startup_callback_render::{
    INPUT, LOCATION, NO_CONTRACTION, OUTPUT, Op, PUSH_CONSTANT, Spirv,
};
use crate::startup_effect_readiness::{EffectReadiness, PassStages, Reflection, StageId};

#[path = "startup_ui_menu_lower.rs"]
mod menu_lower;
use menu_lower::Variant as MenuVariant;

/// CPU identity only. None of these selectors shares the shader IO of
/// SF_Solid or SF_TexTG; finding a pass is not permission to record a draw.
#[derive(Clone, Copy)]
pub(crate) struct MenuTechnique {
    pub selector: u32,
    pub material_row: u16,
    pub hal_effect_row: u8,
    pub effect: &'static str,
    pub technique: &'static str,
    pub ordinal: usize,
    pub stages: [u32; 2],
    pub interface: MenuInterface,
}

/// Console-free binding contract of a resolved pass, read from the mounted
/// program headers and the fingerprinted ISA. It names the logical inputs the
/// live batch must supply; shader readiness does not resolve producer state.
/// Semantic words are `SemanticWord` values: low byte semantic, next byte
/// hardware mapping, high nibble a component-count candidate (an inference
/// from VSolid/VTexTG 0x20900 = float2 position; the live vertex recipe
/// decides the VkFormat).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct MenuInterface {
    pub vertex_inputs: &'static [u32],
    pub vertex_outputs: &'static [u32],
    pub fragment_inputs: &'static [u32],
    /// Vertex SRT dwords at user data 0 (direct resource 1); all three
    /// vertex programs also use direct resources 8 (user dword 4) and 10
    /// (user dword 6) exactly as SF_Solid/SF_TexTG do.
    pub vertex_srt_dwords: u16,
    /// Fragment SRT dwords: 0 means the fragment stage reads no table
    /// (vertex-colour pass); 5 is the SF_TexTG texture+sampler+constants table.
    pub fragment_srt_dwords: u16,
    /// What the live producer must still supply (the remaining witness).
    pub live: &'static [MenuLiveInput],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MenuLiveInput {
    /// Two position rows, as for SF_Solid/SF_TexTG (vertex SRT).
    PositionRows,
    /// Per-vertex colour and EAlpha attributes from the engine vertex recipe.
    VertexColorAttributes,
    /// Cxform multiply/add rows (fragment or vertex SRT) from the Scaleform
    /// batch constants; observed at 01A21276 ctx+125D8 only once reached.
    CxformConstants,
    /// Per-batch vec4 table indexed by VS106 from the factor's Z channel.
    BatchRows,
    /// Two generated-coordinate rows for VS48.
    TexGenRows,
    /// One sampled 2D texture and sampler (fragment SRT), from the 01A204F2
    /// binding receipt.
    SampledTexture,
    /// Fragment layer scalar plus the native 2D-array dither image; the
    /// shader's indirections are known, the live provider is not yet mapped.
    DitherState,
}

const VERTEX_EALPHA_IO: MenuInterface = MenuInterface {
    vertex_inputs: &[0x40900, 0x40d01, 0x21102],
    vertex_outputs: &[0x0, 0x101],
    fragment_inputs: &[0x0, 0x1],
    vertex_srt_dwords: 4,
    fragment_srt_dwords: 0,
    live: &[MenuLiveInput::PositionRows, MenuLiveInput::VertexColorAttributes],
};

const BATCH_VERTEX_CXFORM_EALPHA_IO: MenuInterface = MenuInterface {
    vertex_inputs: &[0x40900, 0x40d01, 0x21102],
    vertex_outputs: &[0x0, 0x101, 0x202, 0x303],
    fragment_inputs: &[0x0, 0x1, 0x2, 0x3],
    vertex_srt_dwords: 4,
    fragment_srt_dwords: 0,
    live: &[
        MenuLiveInput::PositionRows,
        MenuLiveInput::VertexColorAttributes,
        MenuLiveInput::BatchRows,
    ],
};

const TEXTG_CXFORM_EALPHA_DITHER_IO: MenuInterface = MenuInterface {
    vertex_inputs: &[0x40900, 0x20d01],
    vertex_outputs: &[0x0, 0x101, 0x202, 0x303],
    fragment_inputs: &[0x0, 0x1, 0x2, 0x3],
    vertex_srt_dwords: 4,
    fragment_srt_dwords: 5,
    live: &[
        MenuLiveInput::PositionRows,
        MenuLiveInput::VertexColorAttributes,
        MenuLiveInput::TexGenRows,
        MenuLiveInput::SampledTexture,
        MenuLiveInput::CxformConstants,
        MenuLiveInput::DitherState,
    ],
};

// 09EB9368 material-row keys, joined to the original init member's actual
// technique/pass arrays (target/census/r24-g10-materials.py).
pub(crate) const MENU_TECHNIQUES: [MenuTechnique; 3] = [
    MenuTechnique { selector: 0x1005, material_row: 32, hal_effect_row: 0,
        effect: "scaleform_shaders_base", technique: "SF_VertexEAlpha", ordinal: 32,
        stages: [54, 119],
        interface: VERTEX_EALPHA_IO },
    MenuTechnique { selector: 0x100e, material_row: 232, hal_effect_row: 2,
        effect: "scaleform_shaders_base2", technique: "SF_BatchVertexCxformEAlpha", ordinal: 32,
        stages: [106, 127],
        interface: BATCH_VERTEX_CXFORM_EALPHA_IO },
    MenuTechnique { selector: 0x40006, material_row: 16, hal_effect_row: 0,
        effect: "scaleform_shaders_base", technique: "SF_TexTGCxformEAlphaDither", ordinal: 16,
        stages: [48, 103],
        interface: TEXTG_CXFORM_EALPHA_DITHER_IO },
];

impl MenuTechnique {
    /// Resolve the exact mounted pass before lowering either stage.
    pub(crate) fn lower(self, readiness: &EffectReadiness) -> Result<[Vec<u32>; 2]> {
        let [vertex, fragment] = self.resolve(readiness)?;
        let bytes = readiness.catalog().bytes();
        let source = |id| -> Result<UiShaderSource<'_>> {
            let program = readiness.stage(id).and_then(|stage| stage.program.as_ref())
                .context("missing local Scaleform menu stage")?;
            Ok(UiShaderSource {
                id,
                header: &bytes[program.header.clone()],
                code: &bytes[program.code.clone()],
                reflection: &program.reflection,
            })
        };
        lower_ui_program(&UiMaterialProgram { vertex: source(vertex)?, fragment: source(fragment)? })
    }

    /// VS106 row-index parameters read from the mounted ISA: the factor.z scale
    /// literal (PC 0x68) and the four per-row biases (PC 0x200/208/210/218).
    /// Admits only the `0x100e` pass; the lowerer reads the same words.
    pub(crate) fn batch_index_params(self, readiness: &EffectReadiness) -> Result<(f32, [f32; 4])> {
        ensure!(self.selector == 0x100e, "selector {:#x} has no batch row table", self.selector);
        let [vertex, _] = self.resolve(readiness)?;
        let bytes = readiness.catalog().bytes();
        let program = readiness.stage(vertex).and_then(|stage| stage.program.as_ref())
            .context("missing local Scaleform batch vertex stage")?;
        let code = &bytes[program.code.clone()];
        ensure!(code.len() >= 0x21c, "Scaleform batch vertex code is truncated");
        let float = |pc| f32::from_bits(word(code, pc));
        Ok((float(0x68), [0x200, 0x208, 0x210, 0x218].map(float)))
    }

    pub(crate) fn resolve(self, readiness: &EffectReadiness) -> Result<[StageId; 2]> {
        let effect = readiness.effect(self.effect).context("Scaleform effect absent")?;
        let technique = readiness.technique(effect, self.technique).context("Scaleform technique absent")?;
        ensure!(technique.ordinal == self.ordinal, "Scaleform technique ordinal changed");
        let pass = effect.pass(self.ordinal, 0).context("Scaleform first pass absent")?;
        let PassStages::Graphics { vertex, fragment: Some(fragment), .. } = &pass.stages else {
            bail!("Scaleform first pass is not a VS/PS pair");
        };
        let expected = [StageId { family: 0, ordinal: self.stages[0] },
                        StageId { family: 1, ordinal: self.stages[1] }];
        ensure!(pass.ordinal == self.ordinal && [*vertex, *fragment] == expected,
            "Scaleform first pass or stage identity changed");
        ensure!(expected.iter().all(|&id| readiness.stage(id).and_then(|stage| stage.program.as_ref()).is_some()),
            "Scaleform stage has no mounted program");
        self.check_interface(readiness, expected)?;
        Ok(expected)
    }
}

impl MenuTechnique {
    /// Refuse when the mounted headers no longer match the recorded binding
    /// contract, so a changed FXDB cannot silently reuse a stale plan.
    fn check_interface(self, readiness: &EffectReadiness, ids: [StageId; 2]) -> Result<()> {
        let [vs, fs] = ids.map(|id| readiness.stage(id).and_then(|stage| stage.program.as_ref()));
        let (Some(vs), Some(fs)) = (vs, fs) else { bail!("Scaleform stage has no mounted program") };
        let words = |list: &[crate::startup_effect_readiness::SemanticWord]| -> Vec<u32> {
            list.iter().map(|word| word.0).collect()
        };
        let want = &self.interface;
        ensure!(
            words(&vs.reflection.inputs) == want.vertex_inputs
                && words(&vs.reflection.outputs) == want.vertex_outputs
                && words(&fs.reflection.inputs) == want.fragment_inputs
                && fs.reflection.outputs.is_empty()
                && vs.reflection.srt_dwords == want.vertex_srt_dwords
                && fs.reflection.srt_dwords == want.fragment_srt_dwords,
            "Scaleform stage interface changed for selector {:#x}",
            self.selector
        );
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum UiMaterialBranch {
    Ordinary,
    Mask,
    Clip,
    Other,
}

/// Effective two-row constants read by the position and TexTG programs.
/// Each row uses X, Y and W for `x * row.x + y * row.y + row.w`.
/// Supply the actual post-composition rows from the engine constant producer.
#[derive(Clone, Copy)]
pub(crate) struct UiTransformRows(pub [[f32; 4]; 2]);

pub(crate) enum UiFill<T> {
    /// BGRA bytes at fill +0x14, in increasing address order.
    Solid { bgra: [u8; 4] },
    /// One native texture/sampler resource owned by the fill path. The sample
    /// is implicit-LOD and uses the UV transform from the live batch.
    SingleTexture { sampled: T, uv: UiTransformRows },
}

pub(crate) struct UiMaterialInput<T> {
    pub branch: UiMaterialBranch,
    pub fill_kind: u32,
    pub selector: u32,
    pub position: UiTransformRows,
    pub fill: UiFill<T>,
}

pub(crate) enum UiMaterialBindings<T> {
    Solid { rgba: [f32; 4] },
    SingleTexture { sampled: T, uv: UiTransformRows },
}

pub(crate) struct UiShaderSource<'a> {
    pub id: StageId,
    pub header: &'a [u8],
    pub code: &'a [u8],
    pub reflection: &'a Reflection,
}

pub(crate) struct UiMaterialProgram<'a> {
    pub vertex: UiShaderSource<'a>,
    pub fragment: UiShaderSource<'a>,
}

pub(crate) struct UiMaterial<'a, T> {
    pub program: UiMaterialProgram<'a>,
    pub position: UiTransformRows,
    pub bindings: UiMaterialBindings<T>,
}

struct Technique {
    effect: &'static str,
    name: &'static str,
    pass: u64,
    stages: [(u32, u64, u64); 2],
}

// Retail relocation table 0x09ef8da8 → mounted sga_ps5_final_init.fxdb.
// Selector 0x800000 maps through material row 676 and recipe pair 433/389.
const SOLID: Technique = Technique {
    effect: "scaleform_shaders_base_text",
    name: "SF_Solid",
    pass: 0x1eca_3b8c_f28d_1319,
    stages: [
        (188, 0x27da_c175_6b3c_c602, 0x9bd3_9a00_6138_d796),
        (187, 0xcb1d_dd03_929d_8258, 0xbede_b201_9512_a0c5),
    ],
};

// Selector 1 maps through material row 0 and recipe pair 1/1.
const TEXTURE: Technique = Technique {
    effect: "scaleform_shaders_base",
    name: "SF_TexTG",
    pass: 0x2747_95b1_2483_d9d5,
    stages: [
        (42, 0xd779_6090_be61_bf63, 0x3509_3d78_773b_cb76),
        (87, 0x3bae_f315_937d_0d5e, 0xa92e_07b3_8d10_2895),
    ],
};

/// Return the exact local program and logical bindings for the live batch.
/// Variant, override, mask and clip behavior stays with the live producer.
pub(crate) fn resolve_ui_material<T>(
    readiness: &EffectReadiness,
    input: UiMaterialInput<T>,
) -> Result<UiMaterial<'_, T>> {
    ensure!(
        input.branch == UiMaterialBranch::Ordinary,
        "untranslated UI material branch {:?} at selector {:#x}",
        input.branch,
        input.selector
    );
    let (technique, bindings) = match (input.fill_kind, input.selector, input.fill) {
        (2, 0x800000, UiFill::Solid { bgra: [b, g, r, a] }) => {
            // vpshufd 0xc6 then binary32 scaling at 0x01a22133.
            let rgba = [r, g, b, a].map(|channel| f32::from(channel) * (1.0f32 / 255.0));
            (SOLID, UiMaterialBindings::Solid { rgba })
        }
        (5, 1, UiFill::SingleTexture { sampled, uv }) => {
            (TEXTURE, UiMaterialBindings::SingleTexture { sampled, uv })
        }
        _ => bail!(
            "untranslated UI fill kind {} selector {:#x}",
            input.fill_kind,
            input.selector
        ),
    };

    let (_, program) = verified_program(readiness, &technique)?;
    Ok(UiMaterial { program, position: input.position, bindings })
}

/// Same authored pass, header and code guards as the hand-lowered route.
pub(crate) fn verified_texture_pass(readiness: &EffectReadiness) -> Result<&crate::startup_effect_readiness::PassReadiness> {
    verified_program(readiness, &TEXTURE).map(|(pass, _)| pass)
}

/// PS 87's generated interface declares PARAM0 float4, but only interpolates
/// x/y (PCs 30..3c). Add the two unused components without changing XY.
pub(crate) fn lower_texture_vertex_for_binder(readiness: &EffectReadiness) -> Result<Vec<u32>> {
    let (_, program) = verified_program(readiness, &TEXTURE)?;
    lower_ui_vertex(program.vertex.code, true, true)
}

fn verified_program<'a>(
    readiness: &'a EffectReadiness, technique: &Technique,
) -> Result<(&'a crate::startup_effect_readiness::PassReadiness, UiMaterialProgram<'a>)> {
    let bytes = readiness.catalog().bytes();
    let effect = readiness.effect(technique.effect).context("missing local UI effect")?;
    let pass = readiness.technique(effect, technique.name)
        .and_then(|technique| effect.pass(technique.ordinal, 0)).context("missing local UI technique")?;
    let PassStages::Graphics {
        vertex,
        fragment: Some(fragment),
        ..
    } = &pass.stages
    else {
        bail!("local UI pass lacks its graphics pair");
    };
    ensure!(
        fingerprint(&bytes[pass.record.clone()]) == technique.pass,
        "unexpected UI pass record"
    );

    let stage = |id: StageId, family, (ordinal, header, code)| -> Result<UiShaderSource<'_>> {
        ensure!(
            id == (StageId { ordinal, family }),
            "unexpected UI stage identity"
        );
        let program = readiness
            .stage(id)
            .and_then(|stage| stage.program.as_ref())
            .context("missing local UI stage program")?;
        let source = UiShaderSource {
            id,
            header: &bytes[program.header.clone()],
            code: &bytes[program.code.clone()],
            reflection: &program.reflection,
        };
        ensure!(
            fingerprint(source.header) == header && fingerprint(source.code) == code,
            "unexpected local UI program {id:?}"
        );
        Ok(source)
    };
    Ok((pass, UiMaterialProgram {
        vertex: stage(*vertex, 0, technique.stages[0])?,
        fragment: stage(*fragment, 1, technique.stages[1])?,
    }))
}

fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Vertex location 0 is the live packed position converted by vertex fetch to
/// float2. The caller supplies its actual VkFormat, binding and offset. Vertex
/// push constants contain two position rows at byte 0 and, for SF_TexTG, two
/// UV rows at byte 32. SF_Solid instead reads RGBA at byte 32 in the fragment
/// stage. SF_TexTG samples a normalized 2D view at set 0 binding 0 using the
/// effective sampler for the stock `image_sample_a` operation. Descriptor
/// mapping, view swizzle, and orientation belong to the live renderer.
pub(crate) fn lower_ui_program(program: &UiMaterialProgram<'_>) -> Result<[Vec<u32>; 2]> {
    if program.vertex.id.family == 0 && program.fragment.id.family == 1 {
        let variant = match (program.vertex.id.ordinal, program.fragment.id.ordinal) {
            (54, 119) => Some(MenuVariant::Vertex),
            (106, 127) => Some(MenuVariant::Batch),
            (48, 103) => Some(MenuVariant::Dither),
            _ => None,
        };
        if let Some(variant) = variant {
            return variant.lower(program);
        }
    }
    let textured = match (program.vertex.id, program.fragment.id) {
        (
            StageId {
                family: 0,
                ordinal: 188,
            },
            StageId {
                family: 1,
                ordinal: 187,
            },
        ) => false,
        (
            StageId {
                family: 0,
                ordinal: 42,
            },
            StageId {
                family: 1,
                ordinal: 87,
            },
        ) => true,
        _ => bail!("unsupported UI graphics stage pair"),
    };
    let technique = if textured { TEXTURE } else { SOLID };
    for (stage, (_, header, code)) in [&program.vertex, &program.fragment]
        .into_iter()
        .zip(technique.stages)
    {
        ensure!(
            fingerprint(stage.header) == header && fingerprint(stage.code) == code,
            "changed UI shader {:?}",
            stage.id
        );
    }
    Ok([
        lower_ui_vertex(program.vertex.code, textured, false)?,
        lower_ui_fragment(textured),
    ])
}

impl<T> UiMaterial<'_, T> {
    pub(crate) fn push_constant_ranges(&self) -> impl Iterator<Item = vk::PushConstantRange> {
        let textured = matches!(self.bindings, UiMaterialBindings::SingleTexture { .. });
        let vertex = vk::PushConstantRange::default()
            .stage_flags(vk::ShaderStageFlags::VERTEX)
            .size(if textured { 64 } else { 32 });
        let solid = (!textured).then(|| {
            vk::PushConstantRange::default()
                .stage_flags(vk::ShaderStageFlags::FRAGMENT)
                .offset(32)
                .size(16)
        });
        std::iter::once(vertex).chain(solid)
    }

    /// # Safety
    /// Use the active command buffer and a pipeline layout made with these
    /// ranges. The textured arm also needs its live combined sampler bound.
    pub(crate) unsafe fn record_push_constants(
        &self,
        device: &Device,
        command: vk::CommandBuffer,
        layout: vk::PipelineLayout,
    ) {
        let mut bytes = [0; 64];
        let write = |destination: &mut [u8], values: &[f32]| {
            for (slot, &value) in destination.chunks_exact_mut(4).zip(values) {
                slot.copy_from_slice(&value.to_le_bytes());
            }
        };
        write(&mut bytes[..32], self.position.0.as_flattened());
        match &self.bindings {
            UiMaterialBindings::Solid { rgba } => {
                write(&mut bytes[32..48], rgba);
                unsafe {
                    device.cmd_push_constants(
                        command,
                        layout,
                        vk::ShaderStageFlags::VERTEX,
                        0,
                        &bytes[..32],
                    );
                    device.cmd_push_constants(
                        command,
                        layout,
                        vk::ShaderStageFlags::FRAGMENT,
                        32,
                        &bytes[32..48],
                    );
                }
            }
            UiMaterialBindings::SingleTexture { uv, .. } => {
                write(&mut bytes[32..], uv.0.as_flattened());
                unsafe {
                    device.cmd_push_constants(
                        command,
                        layout,
                        vk::ShaderStageFlags::VERTEX,
                        0,
                        &bytes,
                    )
                };
            }
        }
    }
}

fn word(code: &[u8], pc: usize) -> u32 {
    u32::from_le_bytes(code[pc..pc + 4].try_into().unwrap())
}

fn lower_ui_vertex(code: &[u8], textured: bool, binder_uv: bool) -> Result<Vec<u32>> {
    let mut spv = Spirv::default();
    let float = spv.global(Op::TypeFloat, &[32]);
    let vec2 = spv.global(Op::TypeVector, &[float, 2]);
    let vec4 = spv.global(Op::TypeVector, &[float, 4]);
    let uint = spv.global(Op::TypeInt, &[32, 0]);
    let xy = spv.variable(vec2, INPUT);
    let position = spv.variable(vec4, OUTPUT);
    spv.decorate(&[xy, LOCATION, 0]);
    spv.decorate(&[position, 11, 0]); // BuiltIn Position
    let uv_type = if binder_uv { vec4 } else { vec2 };
    let uv = textured.then(|| {
        let uv = spv.variable(uv_type, OUTPUT);
        spv.decorate(&[uv, LOCATION, 0]);
        uv
    });
    let row_count = if textured { 4 } else { 2 };
    let block = spv.global(Op::TypeStruct, &[vec4; 4][..row_count]);
    spv.decorate(&[block, 2]); // Block
    for member in 0..row_count as u32 {
        spv.member_offset(block, member, member * 16);
    }
    let constants = spv.variable(block, PUSH_CONSTANT);
    let row_ptr = spv.global(Op::TypePointer, &[PUSH_CONSTANT, vec4]);
    let main = spv.begin_main();
    let xy_value = spv.value(Op::Load, vec2, &[xy]);
    let mut registers = [0; 512];
    registers[256] = spv.value(Op::CompositeExtract, float, &[xy_value, 0]);
    registers[257] = spv.value(Op::CompositeExtract, float, &[xy_value, 1]);
    registers[258] = spv.constant(float, 0);
    ensure!(word(code, 0x64) & 0x1ff == 0xf2, "unexpected UI position W");
    registers[259] = spv.constant(float, 1.0f32.to_bits());
    let scalar_base = if textured { 20 } else { 16 };
    for member in 0..row_count {
        let index = spv.constant(uint, member as u32);
        let ptr = spv.value(Op::AccessChain, row_ptr, &[constants, index]);
        let row = spv.value(Op::Load, vec4, &[ptr]);
        for component in 0..4 {
            registers[scalar_base + 4 * member + component] =
                spv.value(Op::CompositeExtract, float, &[row, component as u32]);
        }
    }

    // The fingerprint guards the embedded fetch/primitive prelude. Only the
    // verified, separately rounded VMad/VMac span follows native vertex fetch.
    let position_pc = if textured { 0x120 } else { 0x108 };
    let mut pc = 0xf0;
    while pc < position_pc {
        let instruction = word(code, pc) as usize;
        let (dst, a, b, c) = if instruction >> 16 == 0xd541 {
            let args = word(code, pc + 4) as usize;
            pc += 8;
            (
                256 + (instruction & 255),
                args & 511,
                (args >> 9) & 511,
                (args >> 18) & 511,
            )
        } else if instruction >> 25 == 0x1f {
            let dst = 256 + ((instruction >> 17) & 255);
            pc += 4;
            (
                dst,
                instruction & 511,
                256 + ((instruction >> 9) & 255),
                dst,
            )
        } else {
            bail!("unsupported UI vertex arithmetic at {pc:#x}");
        };
        let [a, b, c] = [registers[a], registers[b], registers[c]];
        ensure!(
            a != 0 && b != 0 && c != 0,
            "unresolved UI transform operand"
        );
        let product = spv.value(Op::FMul, float, &[a, b]);
        spv.decorate(&[product, NO_CONTRACTION]);
        let sum = spv.value(Op::FAdd, float, &[product, c]);
        spv.decorate(&[sum, NO_CONTRACTION]);
        registers[dst] = sum;
    }
    let from_export = |pc| {
        word(code, pc + 4)
            .to_le_bytes()
            .map(|reg| registers[256 + usize::from(reg)])
    };
    let clip = spv.value(Op::CompositeConstruct, vec4, &from_export(position_pc));
    spv.store(position, clip);
    let mut interface = vec![xy, position];
    if let Some(uv) = uv {
        let [u, v, _, _] = from_export(0x128);
        let zero = registers[258];
        let components = [u, v, zero, zero];
        let coord = spv.value(Op::CompositeConstruct, uv_type, &components[..if binder_uv { 4 } else { 2 }]);
        spv.store(uv, coord);
        interface.push(uv);
    }
    Ok(spv.finish(main, false, &interface))
}

fn lower_ui_fragment(textured: bool) -> Vec<u32> {
    let mut spv = Spirv::default();
    let glsl = spv.glsl450();
    let float = spv.global(Op::TypeFloat, &[32]);
    let vec4 = spv.global(Op::TypeVector, &[float, 4]);
    let uint = spv.global(Op::TypeInt, &[32, 0]);
    let target = spv.variable(vec4, OUTPUT);
    spv.decorate(&[target, LOCATION, 0]);
    let mut interface = vec![target];
    let (main, rgba) = if textured {
        let uv_type = spv.global(Op::TypeVector, &[float, 2]);
        let uv = spv.variable(uv_type, INPUT);
        spv.decorate(&[uv, LOCATION, 0]);
        interface.push(uv);
        let image = spv.global(Op::TypeImage, &[float, 1, 0, 0, 0, 1, 0]); // sampled 2D
        let sampled = spv.global(Op::TypeSampledImage, &[image]);
        let descriptor = spv.variable(sampled, 0); // UniformConstant
        spv.decorate(&[descriptor, 34, 0]); // DescriptorSet
        spv.decorate(&[descriptor, 33, 0]); // Binding
        let main = spv.begin_main();
        let resource = spv.value(Op::Load, sampled, &[descriptor]);
        let coord = spv.value(Op::Load, uv_type, &[uv]);
        (
            main,
            spv.value(Op::ImageSampleImplicitLod, vec4, &[resource, coord]),
        )
    } else {
        let block = spv.global(Op::TypeStruct, &[vec4]);
        spv.decorate(&[block, 2]);
        spv.member_offset(block, 0, 32);
        let constants = spv.variable(block, PUSH_CONSTANT);
        let rgba_ptr = spv.global(Op::TypePointer, &[PUSH_CONSTANT, vec4]);
        let zero = spv.constant(uint, 0);
        let main = spv.begin_main();
        let ptr = spv.value(Op::AccessChain, rgba_ptr, &[constants, zero]);
        (main, spv.value(Op::Load, vec4, &[ptr]))
    };

    let rounded = spv.round_half_rtz_rgba(glsl, float, uint, vec4, rgba);
    spv.store(target, rounded);
    spv.finish(main, true, &interface)
}

/// A pipeline keyed by the caller to the selected program and the actual
/// vertex layout, blend, coverage and attachment state. Retain it through the
/// same submitted frame as the mesh and resolved material bindings.
pub(crate) struct UiMaterialPipeline {
    device: Device,
    pipeline: vk::Pipeline,
}

impl UiMaterialPipeline {
    /// Build using locally lowered shader stages and caller-owned fixed state.
    /// The lowerer reads the selected headers and ISA and must preserve the
    /// affine rows, texture interpolation and the FP16 RTZ color export.
    /// Keep pipeline selection outside mask, clip and other unhandled branches.
    ///
    /// # Safety
    /// `state` must reference live Vulkan objects and a valid graphics layout
    /// for the lowerer's `main` entry points and caller's binding ABI. Include
    /// the draw's actual vertex layout, blend/masks, depth/stencil, and render
    /// target compatibility. Keep the device and pipeline live through all use.
    pub(crate) unsafe fn create(
        device: &Device,
        cache: vk::PipelineCache,
        state: vk::GraphicsPipelineCreateInfo<'_>,
        program: &UiMaterialProgram<'_>,
        lower: impl FnOnce(&UiMaterialProgram<'_>) -> Result<[Vec<u32>; 2]>,
    ) -> Result<Self> {
        // r51-s9: hand-lowered modules carry no sv-shader single-sample contract;
        // the check keeps this build site on the shared bind rule.
        unsafe {
            crate::startup_sv_pixel_binding::check_create_info(
                &[crate::startup_sv_pixel_binding::ShaderOrigin::Hand("startup_ui_material::lower_ui_program")],
                &state,
            )
        }?;
        let [vertex, fragment] = lower(program)?;
        let create_shader = |code: &[u32]| unsafe {
            device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(code), None)
                .context("create local UI shader module")
        };
        let vs = create_shader(&vertex)?;
        let fs = match create_shader(&fragment) {
            Ok(module) => module,
            Err(error) => {
                unsafe { device.destroy_shader_module(vs, None) };
                return Err(error);
            }
        };
        let stages = [
            vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::VERTEX)
                .module(vs)
                .name(c"main"),
            vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::FRAGMENT)
                .module(fs)
                .name(c"main"),
        ];
        let result = unsafe {
            let result = device.create_graphics_pipelines(cache, &[state.stages(&stages)], None);
            device.destroy_shader_module(fs, None);
            device.destroy_shader_module(vs, None);
            result
        };
        match result {
            Ok(pipelines) => Ok(Self {
                device: device.clone(),
                pipeline: pipelines[0],
            }),
            Err((partial, error)) => {
                for pipeline in partial {
                    unsafe { device.destroy_pipeline(pipeline, None) };
                }
                Err(error).context("create UI material pipeline")
            }
        }
    }

    pub(crate) fn handle(&self) -> vk::Pipeline {
        self.pipeline
    }
}

impl Drop for UiMaterialPipeline {
    fn drop(&mut self) {
        unsafe { self.device.destroy_pipeline(self.pipeline, None) };
    }
}
