//! Pipeline provider for the lowered reader draws (`startup_reader_draws`,
//! target/handoff-reader-pipelines.md).
//!
//! ELF VAs; PE RVA = VA + 0x10000. Static evidence plus a real-device fixture;
//! no title edge here has been observed.
//!
//! One registered [`PipelineProvider`] that turns a title draw's *program
//! identity* into a native Vulkan pipeline:
//!
//! 1. **Identity.** The linked pass at `ctx+121D8` is located in the retained
//!    runtime effects (`+C68` technique words, `+C78` pass objects, the same
//!    selection as `011DE090`) and joined with the mounted FXDB to
//!    `(effect, technique, pass)`, then to the stage pair `(VS, PS)` with the
//!    FNV fingerprints of each stage's header and code ([`ProgramPair`]).
//! 2. **Lowering registry.** [`Program`] lists the pairs that have a verified
//!    decoder in the crate: `SF_Solid`, `SF_TexTG` (`startup_ui_material`) and
//!    `im/default_pos_cpv` (`startup_callback_render`). Each lowers once per
//!    pair and [`Variant`] to SPIR-V, is audited ([`audit_spirv`]: entry points,
//!    capabilities, and the Wave64 policy, no subgroup operation may reach a
//!    32-lane device unless the lowering declares itself wave-width agnostic)
//!    and is cached.
//! 3. **Pipelines.** `VkPipeline` per `(ProgramPair, RenderState)`; the layout
//!    (descriptor set + push ranges) per program. Viewport and scissor are
//!    dynamic. Render state comes from the engine's interned tables.
//! 4. **Recording.** The provider returns a `NativePipeline`; the generic
//!    reader-draw entry binds, draws and retires it. A pass that is identified
//!    in a registered effect but has no lowering returns an error naming the
//!    exact pair: the draw hits the focused UD2 with that message.
//!
//! Engine state evidence (ELF VAs, Capstone-verified in
//! `test_ps5_reader_pipelines.py`): state flush `00129BB0` (vertex recipe
//! `ctx+121D0`, colour id u16 `+12228`, depth id u16 `+1221E`, raster id u8
//! `+1221C`, override record `ctx+121E0`), viewport `0012A7E8`, scissor
//! `0012A3F1`, stream record `0012A330..0012A3A0`, interner tables colour
//! `0E389002` (x0x44), depth/stencil `0E385E9A` (x0x18), raster `0E384CFC`
//! (x0x10, inferred from the store site `02F359C0`), retained `im` effect
//! `0E7BB868`, HAL effect cache `[HAL+0x1230]` rows 7 / 0 (`01A239E2`).
//!
//! Constants: `im` takes pending A bytes [0,64) and pending F bytes
//! [0x160,0x1A0) as one vertex push range (ISA: `s_buffer_load_dwordx16`,
//! `s_load_dwordx16 [F+0x160]`). The Scaleform SRT pointer layout is not
//! recoverable statically, so Scaleform constants and the sampler come from the
//! typed UI producer through [`publish_sf_inputs`]; a draw without them stops.

#![allow(dead_code)]

use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::startup_callback_render::lower_program as lower_im_program;
use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use crate::startup_reader_chokes::{self as chokes, Lease, NativeBinding};
use crate::startup_reader_draws::{
    self as draws, BufferSlice, DrawCall, NativePipeline, PipelineRequest, SlotKey, SlotTarget, SlotView, Table,
};
use crate::startup_ui_material::{
    UiFill, UiMaterialBranch, UiMaterialInput, UiTransformRows, lower_ui_program, resolve_ui_material,
};

const PE_SHIFT: usize = 0x10000;
// ---- engine cells (ELF VA)
static IM_EFFECT_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailEarlyImEffectOwner"));
static COLOR_TABLE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("ReaderPipelinesColorTable"));
const COLOR_RECORD: usize = 0x44;
static DEPTH_TABLE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("ReaderPipelinesDepthTable"));
const DEPTH_RECORD: usize = 0x18;
static RASTER_TABLE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("ReaderPipelinesRasterTable"));
const RASTER_RECORD: usize = 0x10;
const POOL_IDS: usize = 0x200;
const HAL_EFFECTS: usize = 0x1230;
const SF_SOLID_ROW: usize = 7;
const SF_TEX_ROW: usize = 0;
// ---- context fields
const CTX_VERTEX_RECIPE: usize = 0x121D0;
const CTX_STATE_OVERRIDE: usize = 0x121E0;
const CTX_VIEWPORT: usize = 0x121E8;
const CTX_SCISSOR: usize = 0x12200;
const CTX_WRITE_MASK: usize = 0x12210;
const CTX_STENCIL_REF: usize = 0x12218;
const CTX_RASTER_ID: usize = 0x1221C;
const CTX_DEPTH_ID: usize = 0x1221E;
const CTX_COLOR_ID: usize = 0x12228;
const CTX_STREAM_PTRS: usize = 0x122B0;
const CTX_STREAM_WORDS: usize = 0x123C8;
const CTX_STREAM_COUNT: usize = 0x123C0;
const CTX_BLEND_CONSTANTS: usize = 0x121C0;
const MAX_STREAM_BYTES: usize = 64 << 20;

unsafe fn rd<T: Copy>(p: usize) -> T {
    unsafe { (p as *const T).read_unaligned() }
}

// ------------------------------------------------------------------ identity

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Fingerprint {
    pub header: u64,
    pub code: u64,
}

/// A graphics program pair as the mounted FXDB publishes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ProgramPair {
    pub vertex: StageId,
    pub fragment: StageId,
    pub vertex_fp: Fingerprint,
    pub fragment_fp: Fingerprint,
}

pub(crate) fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn stage_fingerprint(readiness: &EffectReadiness, id: StageId) -> Result<Fingerprint> {
    let bytes = readiness.catalog().bytes();
    let program = readiness
        .stage(id)
        .and_then(|stage| stage.program.as_ref())
        .with_context(|| format!("stage {id:?} has no decoded program"))?;
    Ok(Fingerprint { header: fnv(&bytes[program.header.clone()]), code: fnv(&bytes[program.code.clone()]) })
}

/// `Lowered::fingerprint` is FNV-1a64 of the *decoded* code (`code[..code_len]`,
/// through the final `s_endpgm`); the mounted program range can carry trailing
/// bytes after it (r78: `scaleform_shaders_base2` VS 0-102 / 0-106). Accept the
/// lowering only if it is the hash of a dword-aligned prefix of the mounted code.
fn lowered_from_stage_code(readiness: &EffectReadiness, id: StageId, fingerprint: u64) -> Result<bool> {
    let bytes = readiness.catalog().bytes();
    let program = readiness
        .stage(id)
        .and_then(|stage| stage.program.as_ref())
        .with_context(|| format!("stage {id:?} has no decoded program"))?;
    let code = &bytes[program.code.clone()];
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for (n, &byte) in code.iter().enumerate() {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        if (n + 1) % 4 == 0 && hash == fingerprint {
            return Ok(true);
        }
    }
    Ok(false)
}

/// One ordinary per-vertex input, including every field needed by the pipeline key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct AuthoredVertexInput {
    pub location: u32,
    pub binding: u32,
    pub format: vk::Format,
    pub offset: u32,
    pub stride: u32,
}

/// Resolve the generic lowerer's fetches against this pass's mounted extension and
/// the draw's authored (not compact Scaleform or console fetch) recipe. `lowered`
/// must come from `pass_stage_input` for this pass. This does not admit a draw:
/// the recorder still checks format support, live stream/index ranges, original
/// index values and firstInstance 0, and retains submitted streams.
pub(crate) fn authored_vertex_inputs(
    readiness: &EffectReadiness,
    pass: &PassStages,
    lowered: &sv_shader::Lowered,
    recipe_flags: u8,
    authored_words: &[u32],
    strides: &[u32],
) -> Result<Vec<AuthoredVertexInput>> {
    let PassStages::Graphics { vertex, .. } = pass else {
        bail!("authored vertex input requires a mounted graphics pass");
    };
    ensure!(
        lowered.stage == sv_shader::Stage::Vertex
            && lowered.key.family == vertex.family
            && lowered.key.ordinal == vertex.ordinal
            && lowered_from_stage_code(readiness, *vertex, lowered.fingerprint)?,
        "authored vertex input lowering does not match the mounted vertex stage"
    );
    let stage = readiness.stage(*vertex).context("missing mounted vertex stage")?;
    let extension = readiness.catalog().bytes().get(stage.extension.clone())
        .context("vertex stage extension outside the catalog")?;
    let resolved = sv_shader::fetch::resolve_slots(&lowered.vertex_fetches, extension)?;
    sv_shader::fetch::authored_attributes(&resolved, recipe_flags, authored_words, strides)?
        .into_iter()
        .map(|attribute| {
            let mapped = crate::vk_formats::engine_format_to_vk(attribute.engine_format, 0)
                .with_context(|| format!("no Vulkan mapping for vertex format {:#x}", attribute.engine_format))?;
            Ok(AuthoredVertexInput {
                location: attribute.location,
                binding: u32::from(attribute.binding),
                format: mapped.format,
                offset: attribute.offset,
                stride: strides[usize::from(attribute.binding)],
            })
        })
        .collect()
}

/// `(effect, technique, variation)` -> its linked graphics pair.
pub(crate) fn program_pair(readiness: &EffectReadiness, effect: &str, technique: &str, variation: usize) -> Result<ProgramPair> {
    let entry = readiness.effect(effect).with_context(|| format!("missing effect {effect}"))?;
    let tech = readiness.technique(entry, technique).with_context(|| format!("missing technique {effect}/{technique}"))?;
    let pass = entry.pass(tech.ordinal, variation).with_context(|| format!("missing pass {effect}/{technique}#{variation}"))?;
    let PassStages::Graphics { vertex, fragment: Some(fragment), .. } = &pass.stages else {
        bail!("{effect}/{technique}#{variation} is not a VS/PS pair");
    };
    Ok(ProgramPair {
        vertex: *vertex,
        fragment: *fragment,
        vertex_fp: stage_fingerprint(readiness, *vertex)?,
        fragment_fp: stage_fingerprint(readiness, *fragment)?,
    })
}

// ---------------------------------------------------------- lowering registry

/// Pairs with a verified decoder in the crate (the lowering registry). A new
/// lowered pass is one more arm here: `claim`, `lower`, `interface`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Program {
    SfSolid,
    SfTex,
    ImDefaultPosCpv,
}

/// Which retained effect object a claim is matched against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EffectSource {
    Cell,
    HalRow(usize),
}

struct Claim {
    program: Program,
    effect: &'static str,
    technique: &'static str,
    source: EffectSource,
    stages: (u32, u32),
}

const CLAIMS: [Claim; 3] = [
    Claim { program: Program::SfSolid, effect: "scaleform_shaders_base_text", technique: "SF_Solid", source: EffectSource::HalRow(SF_SOLID_ROW), stages: (188, 187) },
    Claim { program: Program::SfTex, effect: "scaleform_shaders_base", technique: "SF_TexTG", source: EffectSource::HalRow(SF_TEX_ROW), stages: (42, 87) },
    Claim { program: Program::ImDefaultPosCpv, effect: "im", technique: "default_pos_cpv", source: EffectSource::Cell, stages: (7, 14) },
];

/// Passes the crate already lowers through their own bespoke producers; they do
/// not reach the reader-draw entries, so the census labels them instead of
/// claiming them here.
const OWNED_ELSEWHERE: [(&str, &str, &str); 2] = [
    ("im", "CS_BLIT_COLOUR", "startup_regular_blit (mode 15, RECT_LIST producer)"),
    ("im", "technique 91 / pass 92", "startup_composition (rect-list, post-VS positions in push constants)"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum VertexLayout {
    /// Declaration semantic 0, engine format 0x10 (R32G32_SFLOAT), on the bound stride.
    ScaleformPosition,
    /// im declaration: stride 24, semantic 0 RGB32F @0, 24 RGBA8 @12 (uv @16 unread).
    ImRecord,
}

/// Program interface the Vulkan side needs, independent of the engine state.
pub(crate) struct Interface {
    pub set_bindings: &'static [(u32, vk::DescriptorType, vk::ShaderStageFlags)],
    pub push: &'static [(vk::ShaderStageFlags, u32, u32)],
    pub vertex: VertexLayout,
    /// Engine primitive code -> topology accepted by this program.
    pub primitives: &'static [(u8, vk::PrimitiveTopology)],
    /// Whether the SPIR-V is independent of the hardware wave width.
    pub wave_width_agnostic: bool,
}

const VS: vk::ShaderStageFlags = vk::ShaderStageFlags::VERTEX;
const FS: vk::ShaderStageFlags = vk::ShaderStageFlags::FRAGMENT;
const LIST_OR_STRIP: &[(u8, vk::PrimitiveTopology)] =
    &[(4, vk::PrimitiveTopology::TRIANGLE_LIST), (5, vk::PrimitiveTopology::TRIANGLE_STRIP)];
const STRIP: &[(u8, vk::PrimitiveTopology)] = &[(5, vk::PrimitiveTopology::TRIANGLE_STRIP)];

impl Program {
    pub(crate) fn interface(self) -> Interface {
        match self {
            // Verified in startup_ui_material::lower_ui_program: vertex push rows at 0 (+UV rows at 32),
            // SF_Solid reads RGBA at fragment byte 32; SF_TexTG samples set 0 binding 0.
            Program::SfSolid => Interface {
                set_bindings: &[],
                push: &[(VS, 0, 32), (FS, 32, 16)],
                vertex: VertexLayout::ScaleformPosition,
                primitives: LIST_OR_STRIP,
                wave_width_agnostic: true,
            },
            Program::SfTex => Interface {
                set_bindings: &[(0, vk::DescriptorType::COMBINED_IMAGE_SAMPLER, FS)],
                push: &[(VS, 0, 64)],
                vertex: VertexLayout::ScaleformPosition,
                primitives: LIST_OR_STRIP,
                wave_width_agnostic: true,
            },
            Program::ImDefaultPosCpv => Interface {
                set_bindings: &[],
                push: &[(VS, 0, 128)],
                vertex: VertexLayout::ImRecord,
                primitives: STRIP,
                wave_width_agnostic: true,
            },
        }
    }

    fn claim(self) -> &'static Claim {
        CLAIMS.iter().find(|c| c.program == self).expect("claim table covers every program")
    }

    fn lower(self, readiness: &EffectReadiness) -> Result<[Vec<u32>; 2]> {
        match self {
            Program::SfSolid => {
                let material = resolve_ui_material(
                    readiness,
                    UiMaterialInput::<()> {
                        branch: UiMaterialBranch::Ordinary,
                        fill_kind: 2,
                        selector: 0x80_0000,
                        position: UiTransformRows([[0.0; 4]; 2]),
                        fill: UiFill::Solid { bgra: [0; 4] },
                    },
                )?;
                lower_ui_program(&material.program)
            }
            Program::SfTex => {
                let material = resolve_ui_material(
                    readiness,
                    UiMaterialInput::<()> {
                        branch: UiMaterialBranch::Ordinary,
                        fill_kind: 5,
                        selector: 1,
                        position: UiTransformRows([[0.0; 4]; 2]),
                        fill: UiFill::SingleTexture { sampled: (), uv: UiTransformRows([[0.0; 4]; 2]) },
                    },
                )?;
                lower_ui_program(&material.program)
            }
            Program::ImDefaultPosCpv => lower_im_program(readiness),
        }
    }
}

/// Shader variant axis. The graphics programs lowered so far carry no wave
/// operation, so the only axis is the device subgroup size the audit ran
/// against (a program that needs a different lowering per width must key on it).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Variant {
    pub subgroup_size: u32,
}

pub(crate) struct Lowered {
    pub program: Program,
    pub pair: ProgramPair,
    pub spirv: [Vec<u32>; 2],
    pub audit: [SpirvAudit; 2],
}

// -------------------------------------------------------------- SPIR-V audit

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SpirvAudit {
    pub version: u32,
    pub bound: u32,
    pub capabilities: Vec<u32>,
    /// (execution model, name)
    pub entries: Vec<(u32, String)>,
    /// `OpGroupNonUniform*` instructions (opcodes 333..=366) and OpGroup* ballots.
    pub subgroup_ops: usize,
    /// Subgroup BuiltIn decorations (SubgroupSize, SubgroupLocalInvocationId, masks, ...).
    pub subgroup_builtins: usize,
}

pub(crate) const MODEL_VERTEX: u32 = 0;
pub(crate) const MODEL_FRAGMENT: u32 = 4;

/// Walk the instruction stream and collect what the Wave64 policy and the
/// pipeline builder need. Structural errors are refused before any module is created.
pub(crate) fn audit_spirv(words: &[u32]) -> Result<SpirvAudit> {
    ensure!(words.len() >= 5 && words[0] == 0x0723_0203, "not a SPIR-V module");
    let mut audit = SpirvAudit { version: words[1], bound: words[3], ..SpirvAudit::default() };
    ensure!(words[4] == 0, "SPIR-V schema word must be zero");
    let mut at = 5;
    while at < words.len() {
        let count = (words[at] >> 16) as usize;
        let op = words[at] & 0xFFFF;
        ensure!(count != 0 && at + count <= words.len(), "truncated SPIR-V instruction at word {at}");
        let operands = &words[at + 1..at + count];
        match op {
            17 => audit.capabilities.push(operands[0]),
            15 => {
                ensure!(operands.len() >= 3, "short OpEntryPoint");
                let bytes: Vec<u8> = operands[2..].iter().flat_map(|w| w.to_le_bytes()).collect();
                let end = bytes.iter().position(|&b| b == 0).context("unterminated entry point name")?;
                audit.entries.push((operands[0], String::from_utf8_lossy(&bytes[..end]).into_owned()));
            }
            71 if operands.len() >= 3 && operands[1] == 11 => {
                // BuiltIn: SubgroupSize 36, NumSubgroups 38, SubgroupId 40, SubgroupLocalInvocationId 41, masks 4416..4421
                if matches!(operands[2], 36 | 38 | 40 | 41 | 4416..=4421) {
                    audit.subgroup_builtins += 1;
                }
            }
            333..=366 | 4421..=4431 => audit.subgroup_ops += 1,
            _ => {}
        }
        at += count;
    }
    ensure!(
        audit.entries.iter().all(|(_, name)| name == "main"),
        "unexpected entry point names {:?}",
        audit.entries
    );
    Ok(audit)
}

/// Wave64 -> 32-lane policy. A lowering that reads wave operations must declare
/// itself width-agnostic; otherwise its lane arithmetic would silently assume 64.
pub(crate) fn check_wave_policy(audit: &SpirvAudit, wave_width_agnostic: bool, subgroup_size: u32) -> Result<()> {
    ensure!(subgroup_size.is_power_of_two() && (4..=128).contains(&subgroup_size), "implausible subgroup size {subgroup_size}");
    if audit.subgroup_ops + audit.subgroup_builtins != 0 {
        ensure!(
            wave_width_agnostic,
            "lowered program uses {} subgroup ops / {} subgroup builtins under a 64-lane assumption; device subgroup size is {subgroup_size}",
            audit.subgroup_ops,
            audit.subgroup_builtins
        );
    }
    Ok(())
}

fn lower_pair(readiness: &EffectReadiness, program: Program, variant: Variant) -> Result<Lowered> {
    let claim = program.claim();
    let pair = program_pair(readiness, claim.effect, claim.technique, 0)?;
    ensure!(
        (pair.vertex.ordinal, pair.fragment.ordinal) == claim.stages,
        "{}/{} links stages ({}, {}), the registry was verified against {:?}",
        claim.effect,
        claim.technique,
        pair.vertex.ordinal,
        pair.fragment.ordinal,
        claim.stages
    );
    let spirv = program.lower(readiness)?;
    let audit = [audit_spirv(&spirv[0])?, audit_spirv(&spirv[1])?];
    ensure!(audit[0].entries == [(MODEL_VERTEX, "main".into())], "vertex module entry points {:?}", audit[0].entries);
    ensure!(audit[1].entries == [(MODEL_FRAGMENT, "main".into())], "fragment module entry points {:?}", audit[1].entries);
    for a in &audit {
        check_wave_policy(a, program.interface().wave_width_agnostic, variant.subgroup_size)?;
    }
    Ok(Lowered { program, pair, spirv, audit })
}

// -------------------------------------------------------------- render state

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct RenderState {
    pub color: vk::Format,
    pub depth: vk::Format,
    pub blend: ([u8; 8], u8),
    pub depth_stencil: [u8; 24],
    pub cull: vk::CullModeFlags,
    pub topology: vk::PrimitiveTopology,
    pub stride: u32,
    /// (location, format, offset)
    pub attributes: Vec<(u32, vk::Format, u32)>,
    /// Baked from ctx+121C0 (blend constants) and ctx+12218 (stencil reference).
    pub blend_constants: [u32; 4],
    pub stencil_reference: u32,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct PipelineKey {
    pub pair: ProgramPair,
    pub variant: Variant,
    pub state: RenderState,
}

struct EngineIds {
    recipe: usize,
    color: u16,
    depth: u16,
    raster: u8,
}

unsafe fn engine_ids(ctx: usize) -> EngineIds {
    unsafe {
        let record = rd::<usize>(ctx + CTX_STATE_OVERRIDE);
        if record != 0 {
            EngineIds {
                recipe: rd::<usize>(record + 0x10),
                color: rd::<u16>(record + 0x18),
                depth: rd::<u16>(record + 0x1A),
                raster: rd::<u8>(record + 0x1C),
            }
        } else {
            EngineIds {
                recipe: rd::<usize>(ctx + CTX_VERTEX_RECIPE),
                color: rd::<u16>(ctx + CTX_COLOR_ID),
                depth: rd::<u16>(ctx + CTX_DEPTH_ID),
                raster: rd::<u8>(ctx + CTX_RASTER_ID),
            }
        }
    }
}

/// Fixed-state records selected by the same interner IDs as the reader draws.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(crate) struct InternerState {
    pub color_key: [u8; COLOR_RECORD],
    pub depth_key: [u8; DEPTH_RECORD],
    pub raster_key: [u8; RASTER_RECORD],
    pub write_mask: u64,
    pub stencil_reference: u32,
    pub blend_constants: [u32; 4],
}

/// Read the interned keys before any context-dependent dynamic values.
/// Raster ids fit in one byte and are always below POOL_IDS.
unsafe fn interner_keys(
    image: usize,
    color: u16,
    depth: u16,
    raster: u8,
) -> Result<([u8; COLOR_RECORD], [u8; DEPTH_RECORD], [u8; RASTER_RECORD])> {
    ensure!(usize::from(color) < POOL_IDS && usize::from(depth) < POOL_IDS,
        "state id outside the interner pools: color {}, depth {}", color, depth);
    let at = |va: usize| image + PE_SHIFT + va;
    Ok(unsafe {
        (
            rd(at(*COLOR_TABLE) + usize::from(color) * COLOR_RECORD),
            rd(at(*DEPTH_TABLE) + usize::from(depth) * DEPTH_RECORD),
            rd(at(*RASTER_TABLE) + usize::from(raster) * RASTER_RECORD),
        )
    })
}

/// # Safety
/// `image` and `ctx` describe the live title image and draw context.
pub(crate) unsafe fn interner_state(image: usize, ctx: usize) -> Result<InternerState> {
    let ids = unsafe { engine_ids(ctx) };
    let (color_key, depth_key, raster_key) =
        unsafe { interner_keys(image, ids.color, ids.depth, ids.raster)? };
    Ok(unsafe { InternerState {
        color_key,
        depth_key,
        raster_key,
        write_mask: rd(ctx + CTX_WRITE_MASK),
        stencil_reference: rd(ctx + CTX_STENCIL_REF),
        blend_constants: rd(ctx + CTX_BLEND_CONSTANTS),
    } })
}

/// Fixed state for an engine producer with explicit ids and dynamic values.
///
/// # Safety
/// For in-range ids, `image` must be the live title image with readable interner tables.
pub(crate) unsafe fn interner_state_from_ids(
    image: usize,
    color: u16,
    depth: u16,
    raster: u8,
    write_mask: u64,
    stencil_reference: u32,
    blend_constants: [u32; 4],
) -> Result<InternerState> {
    let (color_key, depth_key, raster_key) = unsafe { interner_keys(image, color, depth, raster)? };
    Ok(InternerState {
        color_key,
        depth_key,
        raster_key,
        write_mask,
        stencil_reference,
        blend_constants,
    })
}

#[test]
fn explicit_interner_ids_reject_out_of_range_before_title_reads() {
    for (color, depth) in [(0x200, 11), (37, 0x200), (u16::MAX, u16::MAX)] {
        // SAFETY: each pair fails the pool check before the image is accessed.
        let error = unsafe { interner_state_from_ids(0, color, depth, 0, !0, 255, [1f32.to_bits(); 4]) }
            .unwrap_err();
        assert_eq!(
            error.to_string(),
            format!("state id outside the interner pools: color {color}, depth {depth}")
        );
    }
}

pub(crate) fn blend_state(slot: [u8; 8], context_mask: u8) -> Result<vk::PipelineColorBlendAttachmentState> {
    let [enable, src, dst, op, src_a, dst_a, op_a, mask] = slot;
    ensure!(enable <= 1 && (context_mask | mask) <= 15, "invalid blend enable or write mask");
    let state = vk::PipelineColorBlendAttachmentState::default()
        .color_write_mask(vk::ColorComponentFlags::from_raw(u32::from(mask & context_mask)))
        .blend_enable(enable == 1);
    if enable == 0 {
        return Ok(state);
    }
    let factor = |raw| -> Result<_> {
        use vk::BlendFactor as F;
        Ok(match raw {
            1 | 12 | 13 => F::ZERO,
            2 => F::ONE,
            3 => F::SRC_COLOR,
            4 => F::ONE_MINUS_SRC_COLOR,
            5 => F::SRC_ALPHA,
            6 => F::ONE_MINUS_SRC_ALPHA,
            7 => F::DST_ALPHA,
            8 => F::ONE_MINUS_DST_ALPHA,
            9 => F::DST_COLOR,
            10 => F::ONE_MINUS_DST_COLOR,
            11 => F::SRC_ALPHA_SATURATE,
            14 => F::CONSTANT_COLOR,
            15 => F::ONE_MINUS_CONSTANT_COLOR,
            _ => bail!("unsupported blend factor {raw}"),
        })
    };
    let operation = |raw| -> Result<_> {
        use vk::BlendOp as O;
        Ok(match raw {
            1 => O::ADD,
            2 => O::SUBTRACT,
            3 => O::REVERSE_SUBTRACT,
            4 => O::MIN,
            5 => O::MAX,
            _ => bail!("unsupported blend op {raw}"),
        })
    };
    Ok(state
        .src_color_blend_factor(factor(src)?)
        .dst_color_blend_factor(factor(dst)?)
        .color_blend_op(operation(op)?)
        .src_alpha_blend_factor(factor(src_a)?)
        .dst_alpha_blend_factor(factor(dst_a)?)
        .alpha_blend_op(operation(op_a)?))
}

pub(crate) fn depth_stencil_state(
    k: [u8; 24],
    depth: vk::Format,
    stencil_reference: u32,
) -> Result<vk::PipelineDepthStencilStateCreateInfo<'static>> {
    ensure!(
        k[..2].iter().all(|&b| b <= 1) && k[3] <= 1 && k[14] == 0 && k[15] == 0 && k[16..22] == [0; 6],
        "unsupported depth/stencil key"
    );
    ensure!(depth != vk::Format::UNDEFINED || (k[..2] == [0, 0] && k[3] == 0), "depth/stencil test lacks an attachment");
    let compare = |value: u8| -> Result<_> {
        ensure!((1..=8).contains(&value), "unsupported compare code {value}");
        Ok(vk::CompareOp::from_raw(i32::from(value) - 1))
    };
    let mut state = vk::PipelineDepthStencilStateCreateInfo::default()
        .depth_test_enable(k[0] != 0)
        .depth_write_enable(k[1] != 0)
        .stencil_test_enable(k[3] != 0);
    if k[0] != 0 {
        state = state.depth_compare_op(compare(k[2])?);
    }
    if k[3] != 0 {
        let op = |code| -> Result<_> {
            Ok(match code {
                1 => vk::StencilOp::KEEP,
                3 => vk::StencilOp::REPLACE,
                _ => bail!("unsupported stencil opcode {code}"),
            })
        };
        let face = vk::StencilOpState::default()
            .compare_mask(u32::from(k[4]))
            .write_mask(u32::from(k[5]))
            .reference(stencil_reference)
            .fail_op(op(k[6])?)
            .depth_fail_op(op(k[7])?)
            .pass_op(op(k[8])?)
            .compare_op(compare(k[9])?);
        state = state.front(face).back(face);
    }
    Ok(state)
}

pub(crate) fn raster_cull(key: [u8; 16]) -> Result<vk::CullModeFlags> {
    match key {
        [3, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0] => Ok(vk::CullModeFlags::NONE),
        [3, 3, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0] => Ok(vk::CullModeFlags::BACK),
        _ => bail!("unsupported raster key {key:02x?}"),
    }
}

/// Engine viewport/scissor words -> Vulkan (same arithmetic as `0012A87E` / `ui_rectangles`).
pub(crate) fn rectangles(pending_viewport: [f32; 6], pending_scissor: [i32; 4], extent: vk::Extent2D) -> Result<(vk::Viewport, vk::Rect2D)> {
    let [x, y, width, height, min_depth, max_depth] = pending_viewport;
    ensure!(
        pending_viewport.iter().all(|v| v.is_finite())
            && x >= 0.0
            && y >= 0.0
            && (0.0..=1.0).contains(&min_depth)
            && (0.0..=1.0).contains(&max_depth),
        "unsupported viewport {pending_viewport:?}"
    );
    let [x, y, width, height] = [x, y, width, height].map(|v| (v + 0.5).trunc());
    ensure!(
        width > 0.0 && height > 0.0 && x + width <= extent.width as f32 && y + height <= extent.height as f32,
        "viewport {x},{y} {width}x{height} exceeds target {extent:?}"
    );
    let viewport = vk::Viewport { x, y: y + height, width, height: -height, min_depth, max_depth };
    let [sx, sy, sw, sh] = pending_scissor;
    ensure!(sw >= 0 && sh >= 0, "negative scissor");
    let right = i64::from(extent.width);
    let bottom = i64::from(extent.height);
    let x0 = i64::from(sx).clamp(0, right);
    let y0 = i64::from(sy).clamp(0, bottom);
    let x1 = (i64::from(sx) + i64::from(sw)).clamp(x0, right);
    let y1 = (i64::from(sy) + i64::from(sh)).clamp(y0, bottom);
    Ok((
        viewport,
        vk::Rect2D {
            offset: vk::Offset2D { x: x0 as i32, y: y0 as i32 },
            extent: vk::Extent2D { width: (x1 - x0) as u32, height: (y1 - y0) as u32 },
        },
    ))
}

pub(crate) unsafe fn ctx_rectangles(ctx: usize, extent: vk::Extent2D) -> Result<(vk::Viewport, vk::Rect2D)> {
    unsafe {
        let v: [f32; 6] = std::array::from_fn(|i| rd(ctx + CTX_VIEWPORT + 4 * i));
        let s: [i32; 4] = std::array::from_fn(|i| rd(ctx + CTX_SCISSOR + 4 * i));
        rectangles(v, s, extent)
    }
}

fn depth_aspects(format: vk::Format) -> (vk::Format, vk::Format) {
    use vk::Format as F;
    match format {
        F::UNDEFINED => (F::UNDEFINED, F::UNDEFINED),
        F::S8_UINT => (F::UNDEFINED, format),
        F::D16_UNORM_S8_UINT | F::D24_UNORM_S8_UINT | F::D32_SFLOAT_S8_UINT => (format, format),
        _ => (format, F::UNDEFINED),
    }
}

/// Vertex input for the program's layout from the engine declaration record
/// bound at ctx+121D0 (`0252B590`, resolved by semantic; r52-u4 proof in
/// `ui/startup_menu_vertex_decl.rs`). The stride is the bound stream's.
unsafe fn vertex_input(layout: VertexLayout, image: usize, record: usize, stride: u32) -> Result<(u32, Vec<(u32, vk::Format, u32)>)> {
    use crate::startup_menu_variant_layout::{IM_POS_CPV, SF_POSITION};
    use crate::startup_ui_menu_graphics::vertex_decl as decl;
    let declaration = unsafe { decl::read_declaration(image, record)? };
    let (inputs, formats): (&[_], &[_]) = match layout {
        VertexLayout::ImRecord => {
            ensure!(stride == 24, "im stream stride {stride}, the interned im layout is 24");
            (IM_POS_CPV, &[vk::Format::R32G32B32_SFLOAT, vk::Format::R8G8B8A8_UNORM])
        }
        VertexLayout::ScaleformPosition => (SF_POSITION, &[vk::Format::R32G32_SFLOAT]),
    };
    let resolved = decl::vertex_inputs(inputs, &declaration, stride)?;
    ensure!(
        resolved.iter().map(|i| i.format).eq(formats.iter().copied()),
        "{layout:?} declaration formats {resolved:?} differ from the lowered program's {formats:?}"
    );
    Ok((stride, resolved.into_iter().map(|i| (i.location, i.format, i.offset)).collect()))
}

// ------------------------------------------------------------------- pipelines

/// Descriptor-set layout and pipeline layout, once per program.
struct LayoutSet {
    device: Device,
    set_layout: vk::DescriptorSetLayout,
    layout: vk::PipelineLayout,
}
impl Drop for LayoutSet {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_pipeline_layout(self.layout, None);
            if self.set_layout != vk::DescriptorSetLayout::null() {
                self.device.destroy_descriptor_set_layout(self.set_layout, None);
            }
        }
    }
}

fn make_layouts(device: &Device, interface: &Interface) -> Result<LayoutSet> {
    let mut set = LayoutSet { device: device.clone(), set_layout: vk::DescriptorSetLayout::null(), layout: vk::PipelineLayout::null() };
    unsafe {
        if !interface.set_bindings.is_empty() {
            let bindings: Vec<_> = interface
                .set_bindings
                .iter()
                .map(|&(binding, ty, stages)| {
                    vk::DescriptorSetLayoutBinding::default().binding(binding).descriptor_count(1).descriptor_type(ty).stage_flags(stages)
                })
                .collect();
            set.set_layout =
                device.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings), None)?;
        }
        let ranges: Vec<_> = interface
            .push
            .iter()
            .map(|&(stage, offset, size)| vk::PushConstantRange::default().stage_flags(stage).offset(offset).size(size))
            .collect();
        let sets: Vec<_> = (set.set_layout != vk::DescriptorSetLayout::null()).then_some(set.set_layout).into_iter().collect();
        set.layout = device
            .create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default().set_layouts(&sets).push_constant_ranges(&ranges), None)
            .context("create pipeline layout")?;
    }
    Ok(set)
}

struct PipelineSet {
    device: Device,
    pipeline: vk::Pipeline,
    layouts: Arc<LayoutSet>,
}
impl Drop for PipelineSet {
    fn drop(&mut self) {
        unsafe { self.device.destroy_pipeline(self.pipeline, None) };
    }
}

fn build_pipeline(
    device: &Device,
    layouts: &Arc<LayoutSet>,
    lowered: &Lowered,
    key: &PipelineKey,
    blend: vk::PipelineColorBlendAttachmentState,
    depth: &vk::PipelineDepthStencilStateCreateInfo<'_>,
) -> Result<PipelineSet> {
    if crate::startup_witness_trace::enabled() {
        let text = format!("{key:?}");
        if crate::startup_witness_trace::first("reader_pipeline_key", crate::startup_witness_trace::key_of(&text)) {
            crate::startup_witness_trace::emit("g11", 0, "reader_pipeline_key", format_args!("key={text}"));
        }
    }
    let state = &key.state;
    unsafe {
        let vs = device.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&lowered.spirv[0]), None)?;
        let fs = match device.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&lowered.spirv[1]), None) {
            Ok(fs) => fs,
            Err(e) => {
                device.destroy_shader_module(vs, None);
                return Err(e.into());
            }
        };
        let stages = [
            vk::PipelineShaderStageCreateInfo::default().stage(VS).module(vs).name(c"main"),
            vk::PipelineShaderStageCreateInfo::default().stage(FS).module(fs).name(c"main"),
        ];
        let bindings = [vk::VertexInputBindingDescription { binding: 0, stride: state.stride, input_rate: vk::VertexInputRate::VERTEX }];
        let attributes: Vec<_> = state
            .attributes
            .iter()
            .map(|&(location, format, offset)| vk::VertexInputAttributeDescription { location, binding: 0, format, offset })
            .collect();
        let vertex = vk::PipelineVertexInputStateCreateInfo::default()
            .vertex_binding_descriptions(&bindings)
            .vertex_attribute_descriptions(&attributes);
        let assembly = vk::PipelineInputAssemblyStateCreateInfo::default().topology(state.topology);
        let viewport = vk::PipelineViewportStateCreateInfo::default().viewport_count(1).scissor_count(1);
        let raster = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .cull_mode(state.cull)
            .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
            .line_width(1.0);
        let sample_mask = [1u32];
        let multisample = vk::PipelineMultisampleStateCreateInfo::default()
            .rasterization_samples(vk::SampleCountFlags::TYPE_1)
            .sample_mask(&sample_mask);
        // r51-s9: every registry Program is hand-lowered today; an sv-shader arm
        // must return ShaderOrigin::SvShader here so its sample contract is checked.
        if let Err(error) = crate::startup_sv_pixel_binding::check_rasterization(
            &[crate::startup_sv_pixel_binding::ShaderOrigin::Hand("startup_reader_pipelines::Program::lower")],
            multisample.rasterization_samples,
        ) {
            device.destroy_shader_module(fs, None);
            device.destroy_shader_module(vs, None);
            return Err(error);
        }
        let blends = [blend];
        let color_blend = vk::PipelineColorBlendStateCreateInfo::default()
            .attachments(&blends)
            .blend_constants(state.blend_constants.map(f32::from_bits));
        let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&[vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR]);
        let formats = [state.color];
        let (depth_format, stencil_format) = depth_aspects(state.depth);
        let mut rendering = vk::PipelineRenderingCreateInfo::default()
            .color_attachment_formats(&formats)
            .depth_attachment_format(depth_format)
            .stencil_attachment_format(stencil_format);
        let info = vk::GraphicsPipelineCreateInfo::default()
            .stages(&stages)
            .vertex_input_state(&vertex)
            .input_assembly_state(&assembly)
            .viewport_state(&viewport)
            .rasterization_state(&raster)
            .multisample_state(&multisample)
            .depth_stencil_state(depth)
            .color_blend_state(&color_blend)
            .dynamic_state(&dynamic)
            .layout(layouts.layout)
            .push_next(&mut rendering);
        let result = device.create_graphics_pipelines(sv_vkcore::pipeline_cache::handle(&device), &[info], None);
        device.destroy_shader_module(fs, None);
        device.destroy_shader_module(vs, None);
        match result {
            Ok(p) => Ok(PipelineSet { device: device.clone(), pipeline: p[0], layouts: layouts.clone() }),
            Err((partial, e)) => {
                for p in partial {
                    device.destroy_pipeline(p, None);
                }
                Err(e).context("create reader pipeline")
            }
        }
    }
}

// ---------------------------------------------------------------------- state

/// Typed Scaleform draw inputs published by the UI producer for the next draw
/// on `ctx` (consumed by it). Same shape as `startup_menu_providers::SfDraw`.
#[derive(Clone)]
pub(crate) struct SfInputs {
    pub position: [[f32; 4]; 2],
    pub uv: [[f32; 4]; 2],
    pub rgba: [f32; 4],
    pub sampler: vk::Sampler,
    pub lease: Lease,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Stats {
    pub lowerings: u32,
    pub pipelines_created: u32,
    pub pipeline_hits: u32,
    pub layouts_created: u32,
}

struct State {
    readiness: Arc<EffectReadiness>,
    variant: Variant,
    hal: usize,
    explicit_effects: HashMap<&'static str, usize>,
    lowered: HashMap<(Program, Variant), Arc<Lowered>>,
    layouts: HashMap<Program, Arc<LayoutSet>>,
    pipelines: HashMap<PipelineKey, Arc<PipelineSet>>,
    constants: HashMap<usize, SfInputs>,
    stats: Stats,
}
static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with_state<R>(f: impl FnOnce(&mut State) -> Result<R>) -> Result<R> {
    let mut guard = STATE.lock().ok().context("reader pipeline lock poisoned")?;
    f(guard.as_mut().context("reader pipelines are not registered")?)
}

/// Register the provider. `readiness` is the mounted catalog with `im`,
/// `scaleform_shaders_base` and `scaleform_shaders_base_text`; `subgroup_size`
/// is the device's reported subgroup size (the variant axis, default 32).
pub(crate) fn register_reader_pipelines(readiness: Arc<EffectReadiness>, subgroup_size: u32) -> Result<()> {
    for claim in &CLAIMS {
        program_pair(&readiness, claim.effect, claim.technique, 0)
            .with_context(|| format!("mounted catalog lacks {}/{}", claim.effect, claim.technique))?;
    }
    // Lower and audit every claimed program now (device-free CPU work) so the
    // first draw only builds the Vulkan pipeline for its render state.
    let variant = Variant { subgroup_size };
    let mut lowered = HashMap::new();
    for claim in &CLAIMS {
        match lower_pair(&readiness, claim.program, variant) {
            Ok(l) => {
                lowered.insert((claim.program, variant), Arc::new(l));
            }
            Err(error) => eprintln!("[reader-pipelines] {:?} prelowering failed: {error:#}", claim.program),
        }
    }
    *STATE.lock().ok().context("reader pipeline lock poisoned")? = Some(State {
        readiness,
        variant,
        hal: 0,
        explicit_effects: HashMap::new(),
        lowered,
        layouts: HashMap::new(),
        pipelines: HashMap::new(),
        constants: HashMap::new(),
        stats: Stats::default(),
    });
    draws::register_pipeline_provider(reader_pipeline_provider)
}

/// Drop cached modules, layouts and pipelines while the device is idle.
pub(crate) fn retire_device() -> bool {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).take().is_some()
}

pub(crate) fn stats() -> Result<Stats> {
    with_state(|s| Ok(s.stats))
}

/// Scaleform renderer HAL (`[ring+0xFD0]`); `[HAL+0x1230]` is its effect cache.
pub(crate) fn set_scaleform_hal(hal: usize) -> Result<()> {
    with_state(|s| {
        s.hal = hal;
        Ok(())
    })
}

/// Explicit retained effect object for a registered effect name (when no HAL is known).
pub(crate) fn set_effect_object(name: &str, object: usize) -> Result<()> {
    with_state(|s| {
        let claim = CLAIMS.iter().find(|c| c.effect == name).with_context(|| format!("no claim for effect {name}"))?;
        s.explicit_effects.insert(claim.effect, object);
        Ok(())
    })
}

pub(crate) fn publish_sf_inputs(ctx: usize, inputs: SfInputs) -> Result<()> {
    with_state(|s| {
        s.constants.insert(ctx, inputs);
        Ok(())
    })
}

pub(crate) fn clear_sf_inputs(ctx: usize) -> Result<()> {
    with_state(|s| {
        s.constants.remove(&ctx);
        Ok(())
    })
}

unsafe fn effect_object(state: &State, image: usize, claim: &Claim) -> usize {
    if let Some(&explicit) = state.explicit_effects.get(claim.effect) {
        return explicit;
    }
    unsafe {
        match claim.source {
            EffectSource::Cell => rd::<usize>(image + PE_SHIFT + *IM_EFFECT_CELL),
            EffectSource::HalRow(row) => {
                if state.hal == 0 {
                    return 0;
                }
                let array = rd::<usize>(state.hal + HAL_EFFECTS);
                if array == 0 { 0 } else { rd::<usize>(array + 8 * row) }
            }
        }
    }
}

/// Where the bound pass sits in a registered effect.
#[derive(Debug, Clone)]
pub(crate) struct Located {
    pub effect: &'static str,
    pub technique: usize,
    pub variation: usize,
}

/// Join the bound linked pass to its FXDB `(effect, technique, variation)` for
/// every registered effect object (011DE090 pass selection, all techniques).
unsafe fn locate(state: &State, image: usize, pass: usize) -> Option<Located> {
    let mut seen: Vec<usize> = Vec::new();
    for claim in &CLAIMS {
        let object = unsafe { effect_object(state, image, claim) };
        if object == 0 || seen.contains(&object) {
            continue;
        }
        seen.push(object);
        let entry = state.readiness.effect(claim.effect)?;
        for technique in &entry.techniques {
            for variation in 0..technique.passes.len() {
                if unsafe { draws::bound_pass_is(object, technique.ordinal, variation, pass) } {
                    return Some(Located { effect: claim.effect, technique: technique.ordinal, variation });
                }
            }
        }
    }
    None
}

fn claim_for(state: &State, located: &Located) -> Option<&'static Claim> {
    let entry = state.readiness.effect(located.effect)?;
    CLAIMS.iter().find(|claim| {
        claim.effect == located.effect
            && located.variation == 0
            && state.readiness.technique(entry, claim.technique).is_some_and(|t| t.ordinal == located.technique)
    })
}

fn describe_unlowered(state: &State, located: &Located) -> String {
    let bytes = state.readiness.catalog().bytes();
    let Some(entry) = state.readiness.effect(located.effect) else { return "unknown effect".into() };
    let technique = entry.techniques.get(located.technique);
    let name = technique.map(|t| String::from_utf8_lossy(&bytes[t.name.clone()]).into_owned()).unwrap_or_default();
    let mut text = format!("{}/{}(#{}) variation {}", located.effect, name, located.technique, located.variation);
    if let Some(pass) = entry.pass(located.technique, located.variation) {
        match &pass.stages {
            PassStages::Graphics { vertex, fragment, .. } => {
                let fp = |id: StageId| stage_fingerprint(&state.readiness, id).map(|f| format!("{:016x}/{:016x}", f.header, f.code)).unwrap_or_default();
                text += &format!(
                    ": VS {} [{}], PS {}",
                    vertex.ordinal,
                    fp(*vertex),
                    fragment.map(|f| format!("{} [{}]", f.ordinal, fp(f))).unwrap_or_else(|| "none (depth-only)".into())
                );
            }
            PassStages::Compute(id) => text += &format!(": compute stage {}", id.ordinal),
            PassStages::Unlowered(reason) => text += &format!(": unlowered ({reason})"),
        }
        for (e, t, owner) in OWNED_ELSEWHERE {
            if e == located.effect && (t == name || t.contains(&format!("pass {}", pass.ordinal))) {
                text += &format!(" (owned by {owner}, which does not reach the reader draw entries)");
            }
        }
    }
    text
}

// --------------------------------------------------------------------- census

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CensusStatus {
    Lowered(Program),
    OwnedElsewhere(&'static str),
    Undecodable(String),
}

#[derive(Clone, Debug)]
pub(crate) struct CensusRow {
    pub effect: String,
    pub technique: String,
    pub pass: usize,
    pub vertex: StageId,
    pub fragment: Option<StageId>,
    pub status: CensusStatus,
}

/// Classify every graphics pass of the mounted catalog against the lowering registry.
pub(crate) fn census(readiness: &EffectReadiness) -> Vec<CensusRow> {
    let bytes = readiness.catalog().bytes();
    let mut rows = Vec::new();
    for effect in readiness.effects() {
        let effect_name = String::from_utf8_lossy(&bytes[effect.name.clone()]).into_owned();
        for technique in &effect.techniques {
            let technique_name = String::from_utf8_lossy(&bytes[technique.name.clone()]).into_owned();
            for variation in 0..technique.passes.len() {
                let Some(pass) = effect.pass(technique.ordinal, variation) else { continue };
                let PassStages::Graphics { vertex, fragment, .. } = &pass.stages else { continue };
                let lowered = CLAIMS.iter().find(|c| {
                    c.effect.eq_ignore_ascii_case(&effect_name) && c.technique.eq_ignore_ascii_case(&technique_name) && variation == 0
                });
                let owned = OWNED_ELSEWHERE.iter().find(|(e, t, _)| {
                    e.eq_ignore_ascii_case(&effect_name)
                        && (t.eq_ignore_ascii_case(&technique_name) || t.ends_with(&format!("pass {}", pass.ordinal)))
                });
                let status = if let Some(claim) = lowered {
                    CensusStatus::Lowered(claim.program)
                } else if let Some((_, _, owner)) = owned {
                    CensusStatus::OwnedElsewhere(owner)
                } else if fragment.is_none() {
                    CensusStatus::Undecodable("vertex-only pass, no lowering registered".into())
                } else {
                    CensusStatus::Undecodable("no verified decoder registered for this stage pair".into())
                };
                rows.push(CensusRow {
                    effect: effect_name.clone(),
                    technique: technique_name.clone(),
                    pass: pass.ordinal,
                    vertex: *vertex,
                    fragment: *fragment,
                    status,
                });
            }
        }
    }
    rows
}

// ------------------------------------------------------------------- provider

fn f32_bytes(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// Stream 0 of the engine vertex table as a native slice (CPU bytes are uploaded).
unsafe fn stream_zero(image: usize, ctx: usize, stride: u32, attributes: &[(u32, vk::Format, u32)]) -> Result<BufferSlice> {
    unsafe {
        let count = rd::<u32>(ctx + CTX_STREAM_COUNT);
        if count != 1 {
            let declaration = rd::<usize>(ctx + CTX_VERTEX_RECIPE);
            bail!("draw expects one vertex stream, got {count} for declaration record {declaration:#x}");
        }
        let record = rd::<usize>(ctx + CTX_STREAM_PTRS);
        ensure!(record != 0, "vertex stream 0 has no record");
        let word = rd::<u64>(ctx + CTX_STREAM_WORDS);
        let (offset, record_stride) = (word >> 32, (word & 0x3FFF) as u32);
        ensure!(record_stride == stride, "stream stride {record_stride} disagrees with the vertex recipe stride {stride}");
        #[cfg(not(reader_chokes_fixture))]
        if let Some(native) = crate::startup_row181_vertices::draw_stream_zero(image, record)? {
            ensure!(offset == 0 && stride == native.stride && attributes == [(0, native.format, 0)],
                "pipeline vertex layout does not match the row 181 vertex declaration");
            return Ok(native.slice());
        }
        if let Some(NativeBinding::Buffer { buffer, offset: base, range, shader_offset, lease, .. }) =
            chokes::resolve_binding(image, record)?
        {
            ensure!(shader_offset == 0, "native vertex stream with a shader offset");
            ensure!(offset <= range, "stream offset outside its native buffer");
            return Ok(BufferSlice { buffer, offset: base + offset, range: range - offset, lease });
        }
        let address = rd::<usize>(record + 0x18);
        let records = rd::<u32>(record + 0x8) as usize;
        let bytes = records.checked_mul(stride as usize).context("vertex stream size overflow")?;
        ensure!(address != 0 && bytes != 0 && bytes <= MAX_STREAM_BYTES, "invalid CPU vertex stream {address:#x} x {bytes}");
        let data = std::slice::from_raw_parts((address + offset as usize) as *const u8, bytes).to_vec();
        draws::upload(image, &data, vk::BufferUsageFlags::VERTEX_BUFFER)
    }
}

/// The registered provider. `Ok(None)` = not a pass of a registered effect.
/// An identified pass without a lowering is an error naming the program pair.
fn reader_pipeline_provider(request: &PipelineRequest<'_>, device: &Device) -> Result<Option<NativePipeline>> {
    let mut guard = STATE.lock().ok().context("reader pipeline lock poisoned")?;
    let Some(state) = guard.as_mut() else { return Ok(None) };
    ensure!(request.image != 0 && request.ctx != 0 || request.pass == 0, "reader pipeline provider without a context");
    let Some(located) = (unsafe { locate(state, request.image, request.pass) }) else { return Ok(None) };
    let Some(claim) = claim_for(state, &located) else {
        bail!("pass has no lowering: {}", describe_unlowered(state, &located));
    };
    let program = claim.program;
    let interface = program.interface();
    ensure!(
        request.color_formats.len() == 1 && request.color_formats[0] != vk::Format::UNDEFINED,
        "{program:?} exports one colour attachment, request has {:?}",
        request.color_formats
    );

    // ---- engine render state
    let ids = unsafe { engine_ids(request.ctx) };
    ensure!(
        (ids.color as usize) < POOL_IDS && (ids.depth as usize) < POOL_IDS && (ids.raster as usize) < POOL_IDS,
        "state id outside the interner pools {:?}",
        (ids.color, ids.depth, ids.raster)
    );
    let at = |va: usize| request.image + PE_SHIFT + va;
    let color_key: [u8; 0x44] = unsafe { rd(at(*COLOR_TABLE) + ids.color as usize * COLOR_RECORD) };
    let depth_key: [u8; 24] = unsafe { rd(at(*DEPTH_TABLE) + ids.depth as usize * DEPTH_RECORD) };
    let raster_key: [u8; 16] =
        unsafe { rd(at(*RASTER_TABLE) + ids.raster as usize * RASTER_RECORD) };
    // Slot 0 (key bytes 4..11); target 0 either way.
    let slot: [u8; 8] = color_key[4..12].try_into().unwrap();
    let write_mask = (unsafe { rd::<u64>(request.ctx + CTX_WRITE_MASK) } & 0xF) as u8;
    let blend = blend_state(slot, write_mask)?;
    let stencil_reference = unsafe { rd::<u32>(request.ctx + CTX_STENCIL_REF) };
    let blend_constants: [u32; 4] = unsafe { rd(request.ctx + CTX_BLEND_CONSTANTS) };
    let depth = depth_stencil_state(depth_key, request.depth_format, stencil_reference)?;
    let cull = raster_cull(raster_key)?;
    let bound_stride = (unsafe { rd::<u64>(request.ctx + CTX_STREAM_WORDS) } & 0x3FFF) as u32;
    let (stride, attributes) = unsafe { vertex_input(interface.vertex, request.image, ids.recipe, bound_stride)? };
    let topology = interface
        .primitives
        .iter()
        .find(|(code, _)| *code == request.primitive)
        .map(|(_, t)| *t)
        .with_context(|| format!("{program:?} with engine primitive {:#x} is not lowered", request.primitive))?;
    let (viewport, scissor) = unsafe { ctx_rectangles(request.ctx, request.extent)? };

    // ---- program, layout, pipeline (cached)
    let variant = state.variant;
    let lowered = match state.lowered.get(&(program, variant)) {
        Some(l) => l.clone(),
        None => {
            let l = Arc::new(lower_pair(&state.readiness, program, variant)?);
            state.stats.lowerings += 1;
            state.lowered.insert((program, variant), l.clone());
            l
        }
    };
    let key = PipelineKey {
        pair: lowered.pair,
        variant,
        state: RenderState {
            color: request.color_formats[0],
            depth: request.depth_format,
            blend: (slot, write_mask),
            depth_stencil: depth_key,
            cull,
            topology,
            stride,
            attributes,
            blend_constants,
            stencil_reference,
        },
    };
    let set = match state.pipelines.get(&key) {
        Some(set) => {
            state.stats.pipeline_hits += 1;
            set.clone()
        }
        None => {
            let layouts = match state.layouts.get(&program) {
                Some(l) => l.clone(),
                None => {
                    let l = Arc::new(make_layouts(device, &interface)?);
                    state.stats.layouts_created += 1;
                    state.layouts.insert(program, l.clone());
                    l
                }
            };
            let set = Arc::new(build_pipeline(device, &layouts, &lowered, &key, blend, &depth)?);
            state.stats.pipelines_created += 1;
            // Witness line: live render-state key space for the prebuild (c8 / w1 parse this).
            eprintln!("[reader-pipelines] pipeline created #{} {program:?} {:?}", state.stats.pipelines_created, key.state);
            state.pipelines.insert(key.clone(), set.clone());
            set
        }
    };

    // ---- slot mapping and constants
    let mut slots: Vec<(SlotKey, SlotTarget)> = Vec::new();
    let mut push: Vec<(vk::ShaderStageFlags, u32, Vec<u8>)> = Vec::new();
    let mut leases: Vec<Lease> = Vec::new();
    match program {
        Program::ImDefaultPosCpv => {
            let (mut a, mut f) = (None, None);
            for (key, view) in request.slots {
                match (key.table, view) {
                    (Table::A, SlotView::Cpu { ptr, len }) if a.is_none() => {
                        ensure!(*len >= 64, "im A constants are {len} bytes, the vertex shader reads 64");
                        a = Some(unsafe { std::slice::from_raw_parts(*ptr as *const u8, 64) }.to_vec());
                    }
                    (Table::F, SlotView::Cpu { ptr, len }) if f.is_none() => {
                        ensure!(*len >= 0x1A0, "im F block is {len} bytes, the vertex shader reads [0x160,0x1A0)");
                        f = Some(unsafe { std::slice::from_raw_parts((*ptr + 0x160) as *const u8, 64) }.to_vec());
                    }
                    _ => bail!("unexpected im slot {key:?} / {view:?} (only pending-CPU A and F)"),
                }
                slots.push((*key, SlotTarget::Unused));
            }
            let (mut block, b) = (a.context("im pass without its A constants")?, f.context("im pass without its F block")?);
            block.extend_from_slice(&b);
            push.push((VS, 0, block));
        }
        Program::SfSolid | Program::SfTex => {
            let inputs = state
                .constants
                .remove(&request.ctx)
                .context("no typed Scaleform inputs published for this draw (UI producer must call publish_sf_inputs)")?;
            let textured = program == Program::SfTex;
            let mut sampled = 0;
            for (key, view) in request.slots {
                let target = match (textured, key.table) {
                    (_, Table::F) => SlotTarget::Unused,
                    (true, Table::B) if matches!(view, SlotView::Native(NativeBinding::Image { .. })) => {
                        sampled += 1;
                        ensure!(inputs.sampler != vk::Sampler::null(), "Scaleform textured draw without its effective sampler");
                        SlotTarget::Descriptor {
                            set: 0,
                            binding: 0,
                            ty: vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                            sampler: inputs.sampler,
                            shader_offset_ok: false,
                        }
                    }
                    _ => bail!("unexpected {program:?} slot {key:?} / {view:?}"),
                };
                slots.push((*key, target));
            }
            ensure!(textured == (sampled == 1), "{program:?} bound {sampled} sampled images");
            leases.push(inputs.lease.clone());
            if textured {
                let mut block = f32_bytes(inputs.position.as_flattened());
                block.extend(f32_bytes(inputs.uv.as_flattened()));
                push.push((VS, 0, block));
            } else {
                push.push((VS, 0, f32_bytes(inputs.position.as_flattened())));
                push.push((FS, 32, f32_bytes(&inputs.rgba)));
            }
        }
    }
    let vertices = unsafe { stream_zero(request.image, request.ctx, stride, &key.state.attributes)? };
    let lease: Lease = Arc::new((set.clone(), lowered.clone(), leases));
    Ok(Some(NativePipeline {
        pipeline: set.pipeline,
        layout: set.layouts.layout,
        set_layouts: if set.layouts.set_layout == vk::DescriptorSetLayout::null() { Vec::new() } else { vec![set.layouts.set_layout] },
        immutable_samplers: 0,
        extra_descriptors: vec![],
        slots,
        viewport,
        scissor,
        push,
        lease,
        call: None,
        extra_vertex: vec![(0, vertices)],
    }))
}

/// Diagnostic: which `(effect, technique, pass)` and stage pair the linked `pass` is, and whether it is lowered.
pub(crate) fn explain_pass(image: usize, pass: usize) -> Result<Option<String>> {
    with_state(|s| {
        let Some(located) = (unsafe { locate(s, image, pass) }) else { return Ok(None) };
        Ok(Some(match claim_for(s, &located) {
            Some(claim) => format!("{} lowered as {:?}", describe_unlowered(s, &located), claim.program),
            None => format!("{} has no lowering", describe_unlowered(s, &located)),
        }))
    })
}

#[cfg(test)]
#[test]
fn world_fetch_formats_match_shared_vulkan_table_and_title_widths() {
    use sv_shader::fetch::{Fetch, FetchSource, authored_attributes};
    use vk::Format as F;

    let fetches = [Fetch { location: 0, source: FetchSource::EngineSemantic(0), components: 4 }];
    // E13.tsv: RetailEngineSelectorStrideBits (09E8DC40), indexed by selector - 1.
    for (selector, format, bits, alignment) in [
        (0x16, F::A2B10G10R10_SNORM_PACK32, 32, 4),
        (0x18, F::A2B10G10R10_UNORM_PACK32, 32, 4),
        (0x1a, F::B10G11R11_UFLOAT_PACK32, 32, 4),
        (0x1f, F::R8G8B8A8_SNORM, 32, 1),
        (0x28, F::R32_SFLOAT, 32, 4),
        (0x36, F::R16_SFLOAT, 16, 2),
        (0x37, F::R16_UNORM, 16, 2),
        (0x38, F::R16_UNORM, 16, 2),
        (0x3a, F::R16_SNORM, 16, 2),
        (0x3d, F::R8_UNORM, 8, 1),
        (0x3f, F::R8_SNORM, 8, 1),
    ] {
        let bytes = bits / 8;
        let words = [selector << 7];
        let attributes = authored_attributes(&fetches, 0, &words, &[bytes]).unwrap();
        let mapped = crate::vk_formats::engine_format_to_vk(attributes[0].engine_format, 0).unwrap();
        assert_eq!(mapped.format, format, "selector {selector:#x}");
        assert_eq!(mapped.bytes_per_block, bytes, "selector {selector:#x}");
        let error = authored_attributes(&fetches, 0, &words, &[bytes - alignment]).unwrap_err();
        assert!(error.to_string().contains(&format!("element bytes {bytes}, alignment {alignment}")));
    }
    assert!(crate::vk_formats::engine_format_to_vk(0x17, 0).is_none());
}

pub(crate) fn describe(call: DrawCall) -> &'static str {
    match call {
        DrawCall::Indexed { .. } => "indexed",
        DrawCall::Auto { .. } => "auto",
    }
}
