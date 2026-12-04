//! Pipeline providers for the water draws on the menu path (r54-p7; o2 rows of
//! `census/r53-gates-g3.tsv`). ELF VAs; PE RVA = VA + 0x10000. Static evidence (Capstone on the
//! retail ELF, `tools/census/r54_p7_water_checks.py`); nothing here has been observed live.
//!
//! # The draws, as the engine issues them
//!
//! Every water draw runs the shared trio: `BindRenderConfigurationToContext` (`0197A7F0`, native
//! arm in `startup_config_bind`) -> `00920E20` (SH range, console half) -> the reader-draw entry
//! (`startup_reader_draws`). The effects are served by the native registry
//! (`startup_row180_passtables`), so `ctx+121D8` holds a native `PassHandle`.
//!
//! | pass | effect cell | selector cell | record cell | bind | draw | stages |
//! |---|---|---|---|---|---|---|
//! | ShallowWaterSim v27 `QuadMaskDrawDisturbers` | `0B1775F8` | `0A8FBB36` | `0B177690` | `0615780E` | `061578F1` `00074A50(ctx, 6, r14d, 0)`, no vertex stream (`ctx+123C0 = 0`) | VS 2606 / PS 2918 |
//! | ShallowWaterSim v39 `SampleFromHigherResGrid` | `0B1775F8` | `0A8FBB36` | `0B177698` | `02498FDB` | `024990DE` `00074A50(ctx, 6, 1, 0)`, no vertex stream | VS 2607 / PS 2919 |
//! | ShallowWaterSim v44 `SurfaceWaveDisturbers` | `0B17B5B0` | `0B17B5B8` | `0B17B5C8` | `02496745` | `024967C5` `0008DF30(ctx, [rbp-2200], 0, 0)`, stream `rbx`, index object `r12` | VS 2608 / PS 2920 |
//! | water_shading_surface_detail v0 | `0B3D3920` | `0A90D17C` | `0B3D3950` (null -> `011DE090`) | `0134B412` | `0134B461` `00074A50(ctx, 22, [0B3D37CC], 0)`, primitive 5, recipe `[0B3D3818]`, stream `[0B3D3810]` | VS 6805 / PS 6865 |
//!
//! Technique hashes: ShallowWaterSim `F26C5B5A` (both selector cells), surface detail `86023E32`
//! (`startup_row180_passtables::check_water_readers`).
//!
//! # What the provider does
//!
//! Identity by pointer only: the retained effect object and selector the title loads at the bind
//! site, then `bound_pass_is(effect, selector, variation, pass)`; the registry name, technique
//! hash and linked stage ordinals are checked against the mounted FXDB. Stages lower through
//! sv-shader with the shared policy (`startup_sv_pixel_binding::lower_pass_stage`), are
//! reflected, and are joined to the engine slots with `sv_shader::reflect::bind_map` (the
//! `ResourcePath -> SlotKey::dword` join; VS = stage 0, PS = stage 1 as for every native pass,
//! see `startup_native_pass_slots`). Render state comes from the engine interner tables exactly as
//! in `startup_reader_pipelines`. Each stage gets its own descriptor set (VS 0, PS 1) and push
//! span (VS first), relocated in the SPIR-V.
//!
//! # Typed refusals (each names the pass, its bind and draw sites)
//!
//! * a stage that sv-shader does not lower (PS 2918: `v_interp_mov_f32` attribute read flat and
//!   interpolated; owner p12);
//! * reflected bindings no engine slot serves (`bind_map` unserved), runtime arrays;
//! * a push field the engine state cannot fill: `buffer_stride_N` (the view stride is not carried
//!   by `NativeBinding`) and direct user dwords that are not descriptor-table pointer roots;
//! * vertex input other than the authored fetches of the bound declaration;
//! * render state outside the decoded subsets of `startup_reader_pipelines`.
//!
//! The provider never draws stock and never reads console words.
#![allow(dead_code)]

use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex};

use sv_shader::reflect::{self, BindMap, EngineSlot, EngineTable, Reflection, SamplerParams, SlotPlan};
use sv_shader::{BindingDetail, DescKind, Lowered, Stage};

use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use crate::startup_native_pass_slots::{NATIVE_STAGE_PIXEL, NATIVE_STAGE_VERTEX};
use crate::startup_output::startup_row180_passtables::owned_effect_readiness;
use crate::startup_reader_chokes::{self as chokes, Lease, NativeBinding};
use crate::startup_reader_draws::{
    self as draws, BufferSlice, DrawCall, NativePipeline, PipelineRequest, SlotKey, SlotTarget, Table,
};
use crate::startup_reader_pipelines::{authored_vertex_inputs, blend_state, depth_stencil_state, raster_cull, rectangles};

const PE_SHIFT: usize = 0x10000;

// ---- renderer context (same fields as startup_reader_pipelines / startup_reader_draws)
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
const CTX_STREAM_COUNT: usize = 0x123C0;
const CTX_STREAM_WORDS: usize = 0x123C8;
const CTX_BLEND_CONSTANTS: usize = 0x121C0;
// ---- interner tables (startup_reader_pipelines)
const COLOR_TABLE: usize = 0x0E38_9002;
const COLOR_RECORD: usize = 0x44;
const DEPTH_TABLE: usize = 0x0E38_5E9A;
const DEPTH_RECORD: usize = 0x18;
const RASTER_TABLE: usize = 0x0E38_4CFC;
const RASTER_RECORD: usize = 0x10;
const POOL_IDS: usize = 0x200;
const MAX_STREAMS: usize = 8;
const MAX_STREAM_BYTES: usize = 64 << 20;

const VS: vk::ShaderStageFlags = vk::ShaderStageFlags::VERTEX;
const FS: vk::ShaderStageFlags = vk::ShaderStageFlags::FRAGMENT;

unsafe fn rd<T: Copy>(p: usize) -> T {
    unsafe { (p as *const T).read_unaligned() }
}

// ------------------------------------------------------------------- claims

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum WaterPass {
    QuadMaskDrawDisturbers,
    SampleFromHigherResGrid,
    SurfaceWaveDisturbers,
    SurfaceDetail,
}

/// Draw call shape the engine issues at the draw site.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DrawShape {
    /// `00074A50(ctx, vertices, instances, 0)` with no vertex stream bound (`ctx+123C0 = 0`).
    Vertexless { vertices: u32 },
    /// `0008DF30` with a stream and an index object.
    Indexed,
    /// `00074A50(ctx, vertices, instances, 0)` over the bound stream.
    Streamed { vertices: u32 },
}

pub(crate) struct Claim {
    pub pass: WaterPass,
    pub effect: &'static str,
    pub technique_hash: u32,
    pub variation: usize,
    pub effect_cell: usize,
    pub selector_cell: usize,
    pub record_cell: usize,
    pub bind_site: usize,
    pub draw_site: usize,
    pub stages: (u32, u32),
    pub draw: DrawShape,
}

pub(crate) const CLAIMS: [Claim; 4] = [
    Claim {
        pass: WaterPass::QuadMaskDrawDisturbers,
        effect: "ShallowWaterSim",
        technique_hash: 0xF26C_5B5A,
        variation: 27,
        effect_cell: 0x0B17_75F8,
        selector_cell: 0x0A8F_BB36,
        record_cell: 0x0B17_7690,
        bind_site: 0x0615_780E,
        draw_site: 0x0615_78F1,
        stages: (2606, 2918),
        draw: DrawShape::Vertexless { vertices: 6 },
    },
    Claim {
        pass: WaterPass::SampleFromHigherResGrid,
        effect: "ShallowWaterSim",
        technique_hash: 0xF26C_5B5A,
        variation: 39,
        effect_cell: 0x0B17_75F8,
        selector_cell: 0x0A8F_BB36,
        record_cell: 0x0B17_7698,
        bind_site: 0x0249_8FDB,
        draw_site: 0x0249_90DE,
        stages: (2607, 2919),
        draw: DrawShape::Vertexless { vertices: 6 },
    },
    Claim {
        pass: WaterPass::SurfaceWaveDisturbers,
        effect: "ShallowWaterSim",
        technique_hash: 0xF26C_5B5A,
        variation: 44,
        effect_cell: 0x0B17_B5B0,
        selector_cell: 0x0B17_B5B8,
        record_cell: 0x0B17_B5C8,
        bind_site: 0x0249_6745,
        draw_site: 0x0249_67C5,
        stages: (2608, 2920),
        draw: DrawShape::Indexed,
    },
    Claim {
        pass: WaterPass::SurfaceDetail,
        effect: "water_shading_surface_detail",
        technique_hash: 0x8602_3E32,
        variation: 0,
        effect_cell: 0x0B3D_3920,
        selector_cell: 0x0A90_D17C,
        record_cell: 0x0B3D_3950,
        bind_site: 0x0134_B412,
        draw_site: 0x0134_B461,
        stages: (6805, 6865),
        draw: DrawShape::Streamed { vertices: 22 },
    },
];

impl Claim {
    fn label(&self) -> String {
        format!(
            "water {:?} ({} v{}, VS {} / PS {}, bind {:08X}, draw {:08X})",
            self.pass, self.effect, self.variation, self.stages.0, self.stages.1, self.bind_site, self.draw_site
        )
    }
}

/// The claim whose retained effect and selector the bound pass belongs to (pointer identity).
pub(crate) unsafe fn claim_for(image: usize, pass: usize) -> Option<&'static Claim> {
    if image == 0 || pass == 0 {
        return None;
    }
    CLAIMS.iter().find(|claim| unsafe {
        let effect = rd::<usize>(image + PE_SHIFT + claim.effect_cell);
        let selector = rd::<u8>(image + PE_SHIFT + claim.selector_cell) as usize;
        draws::bound_pass_is(effect, selector, claim.variation, pass)
    })
}

// ------------------------------------------------------------------ prepare

/// One lowered and reflected stage.
pub(crate) struct StagePlan {
    pub id: StageId,
    pub lowered: Arc<Lowered>,
    pub reflection: Reflection,
}

pub(crate) struct Prepared {
    pub vertex: StagePlan,
    pub fragment: StagePlan,
}

/// Mounted identity check: the registry name, technique hash and linked stage ordinals.
fn identify<'a>(ready: &'a EffectReadiness, claim: &Claim, selector: usize) -> Result<&'a PassStages> {
    let entry = ready.effect(claim.effect).with_context(|| format!("{} is not mounted", claim.effect))?;
    let technique = entry.techniques.get(selector).with_context(|| format!("selector {selector} outside {}", claim.effect))?;
    let hash = name_hash(&ready.catalog().bytes()[technique.name.clone()]);
    ensure!(hash == claim.technique_hash, "selector {selector} is technique {hash:08X}, not {:08X}", claim.technique_hash);
    let pass = entry.pass(selector, claim.variation).context("selected variation missing")?;
    let PassStages::Graphics { vertex, fragment: Some(fragment), .. } = &pass.stages else {
        bail!("selected pass is not a VS/PS pair");
    };
    ensure!(
        (vertex.family, vertex.ordinal, fragment.family, fragment.ordinal) == (0, claim.stages.0, 1, claim.stages.1),
        "linked stages {}-{} / {}-{} differ from the verified pair {:?}",
        vertex.family,
        vertex.ordinal,
        fragment.family,
        fragment.ordinal,
        claim.stages
    );
    Ok(&pass.stages)
}

fn plan_stage(ready: &EffectReadiness, pass: &PassStages, id: StageId, stage: Stage) -> Result<StagePlan> {
    let lowered = crate::startup_sv_pixel_binding::lower_pass_stage(ready, pass, id)
        .with_context(|| format!("sv-shader does not lower stage {}-{}", id.family, id.ordinal))?;
    ensure!(lowered.stage == stage, "stage {}-{} lowered as {:?}", id.family, id.ordinal, lowered.stage);
    ensure!(lowered.required_subgroup_size.is_none(), "stage {}-{} requires a fixed subgroup size", id.family, id.ordinal);
    let input = sv_shader::fxdb::pass_stage_input(ready, pass, id)?;
    let program = sv_shader::decode::decode_program_general(input.code)?;
    let reflection = reflect::reflect(&program, &input, &Default::default())
        .map_err(|error| anyhow::anyhow!("reflect stage {}-{}: {error}", id.family, id.ordinal))?;
    // bind_map numbers bindings by reflection order; the lowering must agree.
    ensure!(
        lowered.descriptors.len() == reflection.bindings.len()
            && lowered.descriptors.iter().zip(&reflection.bindings).enumerate().all(|(i, (d, b))| {
                d.set == 0 && d.binding == i as u32 && d.kind == b.kind && d.detail == BindingDetail::Single && !d.source.dynamic
            }),
        "stage {}-{}: lowered descriptors do not match the reflected bindings one to one (runtime arrays are not lowered here)",
        id.family,
        id.ordinal
    );
    Ok(StagePlan { id, lowered: Arc::new(lowered), reflection })
}

fn prepare(ready: &EffectReadiness, pass: &PassStages) -> Result<Prepared> {
    let PassStages::Graphics { vertex, fragment: Some(fragment), .. } = pass else { bail!("not a VS/PS pass") };
    let vertex = plan_stage(ready, pass, *vertex, Stage::Vertex)?;
    let fragment = plan_stage(ready, pass, *fragment, Stage::Pixel)?;
    for plan in [&vertex, &fragment] {
        crate::startup_sv_pixel_binding::check_enabled_features(&plan.lowered, Default::default())?;
    }
    Ok(Prepared { vertex, fragment })
}

// -------------------------------------------------------------- slot join

fn engine_slot(key: &SlotKey) -> EngineSlot {
    EngineSlot {
        stage: key.stage,
        table: match key.table {
            Table::A => EngineTable::A,
            Table::B => EngineTable::B,
            Table::C => EngineTable::C,
            Table::D => EngineTable::D,
            Table::F => EngineTable::F,
        },
        slot: key.slot,
        dword: key.dword,
    }
}

/// `bind_map` for both stages over the request's slot entries. Every bound slot gets a target;
/// a slot of a stage the program does not read is `Unused`.
pub(crate) fn join_slots(prepared: &Prepared, keys: &[SlotKey]) -> Result<(Vec<(SlotKey, SlotTarget)>, [BindMap; 2])> {
    let slots: Vec<EngineSlot> = keys.iter().map(engine_slot).collect();
    let maps = [
        reflect::bind_map(&prepared.vertex.reflection, NATIVE_STAGE_VERTEX, &slots)
            .map_err(|error| anyhow::anyhow!("VS {} slot join: {error}", prepared.vertex.id.ordinal))?,
        reflect::bind_map(&prepared.fragment.reflection, NATIVE_STAGE_PIXEL, &slots)
            .map_err(|error| anyhow::anyhow!("PS {} slot join: {error}", prepared.fragment.id.ordinal))?,
    ];
    for (map, plan) in maps.iter().zip([&prepared.vertex, &prepared.fragment]) {
        ensure!(
            map.unserved.is_empty(),
            "stage {}-{} reads resources no engine slot serves: {:?}",
            plan.id.family,
            plan.id.ordinal,
            map.unserved
        );
    }
    let mut targets = Vec::with_capacity(keys.len());
    for key in keys {
        let set = match key.stage {
            NATIVE_STAGE_VERTEX => 0,
            NATIVE_STAGE_PIXEL => 1,
            _ => {
                targets.push((*key, SlotTarget::Unused));
                continue;
            }
        };
        let plan = maps[set as usize].slots.iter().find(|(slot, _)| *slot == engine_slot(key)).map(|(_, plan)| plan);
        let target = match plan {
            Some(SlotPlan::Descriptor { binding, vk_type, shader_offset_ok, .. }) => SlotTarget::Descriptor {
                set,
                binding: *binding,
                ty: vk::DescriptorType::from_raw(*vk_type),
                sampler: vk::Sampler::null(),
                shader_offset_ok: *shader_offset_ok,
            },
            Some(SlotPlan::Unused) | None => SlotTarget::Unused,
        };
        targets.push((*key, target));
    }
    Ok((targets, maps))
}

// ----------------------------------------------------------- push contract

/// Push bytes of one stage. The `user` field holds the stage's user SGPRs; the lowering replaces
/// every descriptor access through a pointer root by a descriptor binding (INFERENCE from the
/// reflection provenance: roots are `Root::UserPointer`), so the root dwords are not read
/// numerically and are pushed as zero. Any other user dword, or a `buffer_stride_N` field
/// (the engine view stride is not carried by `NativeBinding`), is refused.
pub(crate) fn push_bytes(plan: &StagePlan) -> Result<Vec<u8>> {
    let lowered = &plan.lowered;
    let mut roots = BTreeSet::new();
    for descriptor in &lowered.descriptors {
        if matches!(descriptor.kind, DescKind::Sampler { static_words: Some(_) }) {
            continue;
        }
        roots.insert(u32::from(descriptor.source.user_sgpr));
        roots.insert(u32::from(descriptor.source.user_sgpr) + 1);
    }
    for field in &lowered.push.fields {
        match field.name.as_str() {
            "user" => {
                let extra: Vec<u32> = (0..field.dwords).filter(|d| !roots.contains(d)).collect();
                ensure!(
                    extra.is_empty() || (field.dwords == 1 && roots.is_empty()),
                    "stage {}-{}: user dwords {extra:?} are direct constants with no engine owner mapped",
                    plan.id.family,
                    plan.id.ordinal
                );
            }
            name => bail!(
                "stage {}-{}: push field {name} needs a value the engine slot state does not carry",
                plan.id.family,
                plan.id.ordinal
            ),
        }
    }
    Ok(vec![0; lowered.push.dwords as usize * 4])
}

// ------------------------------------------------------------ render state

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
            EngineIds { recipe: rd(record + 0x10), color: rd(record + 0x18), depth: rd(record + 0x1A), raster: rd(record + 0x1C) }
        } else {
            EngineIds {
                recipe: rd(ctx + CTX_VERTEX_RECIPE),
                color: rd(ctx + CTX_COLOR_ID),
                depth: rd(ctx + CTX_DEPTH_ID),
                raster: rd(ctx + CTX_RASTER_ID),
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct StateKey {
    colors: Vec<vk::Format>,
    depth: vk::Format,
    blend: Vec<([u8; 8], u8)>,
    depth_stencil: [u8; 24],
    stencil_reference: u32,
    blend_constants: [u32; 4],
    cull: vk::CullModeFlags,
    topology: vk::PrimitiveTopology,
    /// (binding, stride)
    streams: Vec<(u32, u32)>,
    /// (location, binding, format, offset)
    attributes: Vec<(u32, u32, vk::Format, u32)>,
}

fn topology(primitive: u8) -> Result<vk::PrimitiveTopology> {
    match primitive {
        4 => Ok(vk::PrimitiveTopology::TRIANGLE_LIST),
        5 => Ok(vk::PrimitiveTopology::TRIANGLE_STRIP),
        other => bail!("engine primitive {other:#x} is not lowered for the water passes"),
    }
}

/// Vertex streams: native buffer by owner identity, else the engine CPU record (uploaded).
unsafe fn stream_slice(image: usize, record: usize, offset: u64, stride: u32, vertices: u64) -> Result<BufferSlice> {
    ensure!(record != 0, "vertex stream has no record");
    if let Some(binding) = chokes::resolve_binding(image, record)? {
        let NativeBinding::Buffer { buffer, offset: base, range, shader_offset, lease, .. } = binding else {
            bail!("vertex stream record resolves to a native image");
        };
        ensure!(shader_offset == 0 && offset <= range, "native vertex stream with a shader offset or out-of-range offset");
        return Ok(BufferSlice { buffer, offset: base + offset, range: range - offset, lease });
    }
    unsafe {
        let address = rd::<usize>(record + 0x18);
        let records = u64::from(rd::<u32>(record + 0x8));
        ensure!(vertices <= records, "draw reads {vertices} vertices, the stream holds {records}");
        let bytes = (records * u64::from(stride)) as usize;
        ensure!(address != 0 && bytes != 0 && bytes <= MAX_STREAM_BYTES, "invalid CPU vertex stream {address:#x} x {bytes}");
        let data = std::slice::from_raw_parts((address + offset as usize) as *const u8, bytes).to_vec();
        draws::upload(image, &data, vk::BufferUsageFlags::VERTEX_BUFFER)
    }
}

// --------------------------------------------------------------- pipelines

struct Built {
    device: Device,
    pipeline: vk::Pipeline,
    layout: vk::PipelineLayout,
    sets: Vec<vk::DescriptorSetLayout>,
    samplers: Vec<vk::Sampler>,
}
impl Drop for Built {
    fn drop(&mut self) {
        unsafe {
            if self.pipeline != vk::Pipeline::null() {
                self.device.destroy_pipeline(self.pipeline, None);
            }
            if self.layout != vk::PipelineLayout::null() {
                self.device.destroy_pipeline_layout(self.layout, None);
            }
            for &set in &self.sets {
                self.device.destroy_descriptor_set_layout(set, None);
            }
            for &sampler in &self.samplers {
                self.device.destroy_sampler(sampler, None);
            }
        }
    }
}

fn descriptor_type(kind: &DescKind) -> vk::DescriptorType {
    vk::DescriptorType::from_raw(reflect::vk_descriptor_type(kind))
}

fn sampler_info(params: &SamplerParams) -> Result<vk::SamplerCreateInfo<'static>> {
    ensure!(
        params.anisotropy.is_none() && params.reduction == 0 && !params.unnormalized && !params.approximate,
        "static sampler {params:?} needs an unported sampler feature"
    );
    let address = |mode: i32| vk::SamplerAddressMode::from_raw(mode);
    Ok(vk::SamplerCreateInfo::default()
        .mag_filter(vk::Filter::from_raw(params.mag_filter))
        .min_filter(vk::Filter::from_raw(params.min_filter))
        .mipmap_mode(vk::SamplerMipmapMode::from_raw(params.mipmap_mode))
        .address_mode_u(address(params.address[0]))
        .address_mode_v(address(params.address[1]))
        .address_mode_w(address(params.address[2]))
        .mip_lod_bias(params.mip_lod_bias)
        .min_lod(params.min_lod)
        .max_lod(params.max_lod)
        .border_color(vk::BorderColor::from_raw(params.border_color)))
}

/// Rewrite descriptor set 0 to `set` and offset the push block members (the general lowerer emits
/// one push block and set 0; VS and PS share one pipeline layout).
fn relocate(lowered: &Lowered, set: u32, push_offset: u32) -> Result<Vec<u32>> {
    let mut code = lowered.spirv.clone();
    ensure!(code.len() >= 5 && code[0] == 0x0723_0203, "not a SPIR-V module");
    let mut at = 5;
    let mut instructions = Vec::new();
    let mut pointer_types = BTreeMap::new();
    let mut push_struct = None;
    while at < code.len() {
        let n = (code[at] >> 16) as usize;
        ensure!(n != 0 && n <= code.len() - at, "truncated SPIR-V instruction at word {at}");
        let op = code[at] & 0xFFFF;
        instructions.push((at, op, n));
        // OpTypePointer %id PushConstant %pointee
        if op == 32 && n == 4 && code[at + 2] == 9 {
            pointer_types.insert(code[at + 1], code[at + 3]);
        }
        // OpVariable %ptr %id PushConstant
        if op == 59 && n >= 4 && code[at + 3] == 9 {
            ensure!(push_struct.replace(code[at + 1]).is_none(), "multiple push blocks");
        }
        at += n;
    }
    let push_struct = push_struct.and_then(|ptr| pointer_types.get(&ptr).copied());
    let mut offsets = 0;
    for (at, op, n) in instructions {
        // OpDecorate %id DescriptorSet n
        if op == 71 && n == 4 && code[at + 2] == 34 {
            ensure!(code[at + 3] == 0, "descriptor set already relocated");
            code[at + 3] = set;
        // OpMemberDecorate %struct m Offset n
        } else if op == 72 && n == 5 && code[at + 3] == 35 && push_struct == Some(code[at + 1]) {
            code[at + 4] = code[at + 4].checked_add(push_offset).context("push offset overflow")?;
            offsets += 1;
        }
    }
    ensure!(lowered.push.dwords == 0 || offsets != 0, "push reflection has no SPIR-V member offsets");
    Ok(code)
}

struct Module<'a>(&'a Device, vk::ShaderModule);
impl Drop for Module<'_> {
    fn drop(&mut self) {
        unsafe { self.0.destroy_shader_module(self.1, None) };
    }
}

fn build(device: &Device, prepared: &Prepared, maps: &[BindMap; 2], key: &StateKey, blends: &[vk::PipelineColorBlendAttachmentState], depth: &vk::PipelineDepthStencilStateCreateInfo<'_>) -> Result<Built> {
    let mut out = Built {
        device: device.clone(),
        pipeline: vk::Pipeline::null(),
        layout: vk::PipelineLayout::null(),
        sets: Vec::new(),
        samplers: Vec::new(),
    };
    let stages = [(&prepared.vertex, VS), (&prepared.fragment, FS)];
    let mut push_ranges = Vec::new();
    let mut push_offset = 0u32;
    let mut offsets = [0u32; 2];
    for (index, ((plan, flags), map)) in stages.iter().zip(maps).enumerate() {
        let immutable: BTreeMap<u32, &SamplerParams> = map.immutable_samplers.iter().map(|(b, p)| (*b, p)).collect();
        let mut samplers = BTreeMap::new();
        for (&binding, params) in &immutable {
            let sampler = unsafe { device.create_sampler(&sampler_info(params)?, None)? };
            out.samplers.push(sampler);
            samplers.insert(binding, [sampler]);
        }
        let bindings: Vec<_> = plan
            .lowered
            .descriptors
            .iter()
            .map(|d| {
                let binding = vk::DescriptorSetLayoutBinding::default()
                    .binding(d.binding)
                    .descriptor_count(1)
                    .descriptor_type(descriptor_type(&d.kind))
                    .stage_flags(*flags);
                match samplers.get(&d.binding) {
                    Some(list) => binding.immutable_samplers(list),
                    None => binding,
                }
            })
            .collect();
        ensure!(
            plan.lowered.descriptors.iter().all(|d| !matches!(d.kind, DescKind::Sampler { static_words: Some(_) }) || samplers.contains_key(&d.binding)),
            "stage {}-{}: static sampler without immutable sampler parameters",
            plan.id.family,
            plan.id.ordinal
        );
        out.sets.push(unsafe { device.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings), None)? });
        let size = plan.lowered.push.dwords * 4;
        offsets[index] = push_offset;
        if size != 0 {
            push_ranges.push(vk::PushConstantRange::default().stage_flags(*flags).offset(push_offset).size(size));
            push_offset += size;
        }
    }
    out.layout = unsafe {
        device.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default().set_layouts(&out.sets).push_constant_ranges(&push_ranges), None)?
    };
    let vs_code = relocate(&prepared.vertex.lowered, 0, offsets[0])?;
    let fs_code = relocate(&prepared.fragment.lowered, 1, offsets[1])?;
    let vs = Module(device, unsafe { device.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&vs_code), None)? });
    let fs = Module(device, unsafe { device.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&fs_code), None)? });
    let shader_stages = [
        vk::PipelineShaderStageCreateInfo::default().stage(VS).module(vs.1).name(c"main"),
        vk::PipelineShaderStageCreateInfo::default().stage(FS).module(fs.1).name(c"main"),
    ];
    let streams: Vec<_> = key
        .streams
        .iter()
        .map(|&(binding, stride)| vk::VertexInputBindingDescription { binding, stride, input_rate: vk::VertexInputRate::VERTEX })
        .collect();
    let attributes: Vec<_> = key
        .attributes
        .iter()
        .map(|&(location, binding, format, offset)| vk::VertexInputAttributeDescription { location, binding, format, offset })
        .collect();
    let vertex = vk::PipelineVertexInputStateCreateInfo::default().vertex_binding_descriptions(&streams).vertex_attribute_descriptions(&attributes);
    let assembly = vk::PipelineInputAssemblyStateCreateInfo::default().topology(key.topology);
    let viewport = vk::PipelineViewportStateCreateInfo::default().viewport_count(1).scissor_count(1);
    let raster = vk::PipelineRasterizationStateCreateInfo::default()
        .polygon_mode(vk::PolygonMode::FILL)
        .cull_mode(key.cull)
        .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
        .line_width(1.0);
    let sample_mask = [1u32];
    let multisample = vk::PipelineMultisampleStateCreateInfo::default().rasterization_samples(vk::SampleCountFlags::TYPE_1).sample_mask(&sample_mask);
    crate::startup_sv_pixel_binding::check_rasterization(
        &[
            crate::startup_sv_pixel_binding::ShaderOrigin::SvShader(prepared.vertex.lowered.clone()),
            crate::startup_sv_pixel_binding::ShaderOrigin::SvShader(prepared.fragment.lowered.clone()),
        ],
        multisample.rasterization_samples,
    )?;
    let color_blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(blends).blend_constants(key.blend_constants.map(f32::from_bits));
    let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&[vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR]);
    let (depth_format, stencil_format) = match key.depth {
        vk::Format::UNDEFINED => (vk::Format::UNDEFINED, vk::Format::UNDEFINED),
        vk::Format::S8_UINT => (vk::Format::UNDEFINED, key.depth),
        vk::Format::D16_UNORM_S8_UINT | vk::Format::D24_UNORM_S8_UINT | vk::Format::D32_SFLOAT_S8_UINT => (key.depth, key.depth),
        other => (other, vk::Format::UNDEFINED),
    };
    let mut rendering = vk::PipelineRenderingCreateInfo::default()
        .color_attachment_formats(&key.colors)
        .depth_attachment_format(depth_format)
        .stencil_attachment_format(stencil_format);
    let info = vk::GraphicsPipelineCreateInfo::default()
        .stages(&shader_stages)
        .vertex_input_state(&vertex)
        .input_assembly_state(&assembly)
        .viewport_state(&viewport)
        .rasterization_state(&raster)
        .multisample_state(&multisample)
        .depth_stencil_state(depth)
        .color_blend_state(&color_blend)
        .dynamic_state(&dynamic)
        .layout(out.layout)
        .push_next(&mut rendering);
    match unsafe { device.create_graphics_pipelines(vk::PipelineCache::null(), &[info], None) } {
        Ok(pipelines) => out.pipeline = pipelines[0],
        Err((partial, error)) => {
            for p in partial.into_iter().filter(|p| *p != vk::Pipeline::null()) {
                unsafe { device.destroy_pipeline(p, None) };
            }
            bail!("create water pipeline: {error}");
        }
    }
    Ok(out)
}

// ------------------------------------------------------------------- state

type PreparedKey = (usize, WaterPass);

#[derive(Default)]
struct State {
    /// Lowering per mounted catalog and pass; a refusal is cached so a refused pass is not re-lowered per draw.
    prepared: HashMap<PreparedKey, std::result::Result<Arc<Prepared>, String>>,
    pipelines: HashMap<(u64, WaterPass, StateKey), Arc<Built>>,
}
static STATE: Mutex<Option<State>> = Mutex::new(None);

/// Drop cached pipelines while the device is idle.
pub(crate) fn retire_device() -> bool {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).as_mut().is_some_and(|state| {
        let had = !state.pipelines.is_empty();
        state.pipelines.clear();
        had
    })
}

fn prepared_for(state: &mut State, ready: &Arc<EffectReadiness>, claim: &Claim, pass: &PassStages) -> Result<Arc<Prepared>> {
    let key = (Arc::as_ptr(ready) as usize, claim.pass);
    let entry = state
        .prepared
        .entry(key)
        .or_insert_with(|| prepare(ready, pass).map(Arc::new).map_err(|error| format!("{error:#}")));
    entry.clone().map_err(|error| anyhow::anyhow!("{error}"))
}

// ---------------------------------------------------------------- provider

fn water_provider(request: &PipelineRequest<'_>, device: &Device) -> Result<Option<NativePipeline>> {
    let Some(claim) = (unsafe { claim_for(request.image, request.pass) }) else { return Ok(None) };
    provide(claim, request, device).with_context(|| claim.label()).map(Some)
}

fn provide(claim: &Claim, request: &PipelineRequest<'_>, device: &Device) -> Result<NativePipeline> {
    let (image, ctx) = (request.image, request.ctx);
    ensure!(ctx != 0, "no renderer context");
    ensure!(
        crate::startup_config_bind::pass_is_native(image, request.pass),
        "bound pass {:#x} is not a native pass handle (the slot stage numbering is verified only for native passes)",
        request.pass
    );
    let effect = unsafe { rd::<usize>(image + PE_SHIFT + claim.effect_cell) };
    let selector = unsafe { rd::<u8>(image + PE_SHIFT + claim.selector_cell) } as usize;
    let (name, ready) = owned_effect_readiness(image, effect).context("effect object is not owned by the native registry")?;
    ensure!(name == claim.effect, "effect object is registered as {name}, not {}", claim.effect);
    let pass = identify(&ready, claim, selector)?;

    // ---- draw shape (engine state at the draw site)
    let streams = unsafe { rd::<u32>(ctx + CTX_STREAM_COUNT) } as usize;
    match (claim.draw, request.call) {
        (DrawShape::Vertexless { vertices }, DrawCall::Auto { vertex_count, .. }) => {
            ensure!(vertex_count == vertices && streams == 0, "vertexless draw has {vertex_count} vertices and {streams} streams");
        }
        (DrawShape::Indexed, DrawCall::Indexed { .. }) => ensure!(streams != 0, "indexed water draw without a vertex stream"),
        (DrawShape::Streamed { vertices }, DrawCall::Auto { vertex_count, .. }) => {
            ensure!(vertex_count == vertices && streams != 0, "streamed draw has {vertex_count} vertices and {streams} streams");
        }
        (shape, call) => bail!("draw call {call:?} does not match the engine draw {shape:?}"),
    }
    ensure!(streams <= MAX_STREAMS, "{streams} vertex streams");

    let mut guard = STATE.lock().ok().context("water provider lock poisoned")?;
    let state = guard.get_or_insert_with(State::default);
    let prepared = prepared_for(state, &ready, claim, pass)?;

    // ---- slots
    let keys: Vec<SlotKey> = request.slots.iter().map(|(key, _)| *key).collect();
    let (slots, maps) = join_slots(&prepared, &keys)?;
    let push = [push_bytes(&prepared.vertex)?, push_bytes(&prepared.fragment)?];

    // ---- vertex input
    let vs = &prepared.vertex.lowered;
    ensure!(vs.vertex_inputs.is_empty(), "VS {} has plain vertex inputs, not authored fetches", prepared.vertex.id.ordinal);
    let ids = unsafe { engine_ids(ctx) };
    let mut stream_strides = Vec::new();
    let mut attributes = Vec::new();
    if vs.vertex_fetches.is_empty() {
        ensure!(streams == 0 || claim.draw != (DrawShape::Vertexless { vertices: 6 }), "vertexless VS with bound streams");
    } else {
        let strides: Vec<u32> = (0..streams).map(|i| (unsafe { rd::<u64>(ctx + CTX_STREAM_WORDS + 8 * i) } & 0x3FFF) as u32).collect();
        let declaration = unsafe { crate::startup_ui_menu_graphics::vertex_decl::read_declaration(image, ids.recipe)? };
        let inputs = authored_vertex_inputs(&ready, pass, vs, declaration.flags, &declaration.words, &strides)?;
        for input in inputs {
            if !stream_strides.iter().any(|(b, _)| *b == input.binding) {
                stream_strides.push((input.binding, input.stride));
            }
            attributes.push((input.location, input.binding, input.format, input.offset));
        }
        stream_strides.sort_unstable();
    }

    // ---- render state (interner tables, as startup_reader_pipelines)
    ensure!(
        (ids.color as usize) < POOL_IDS && (ids.depth as usize) < POOL_IDS && (ids.raster as usize) < POOL_IDS,
        "state id outside the interner pools {:?}",
        (ids.color, ids.depth, ids.raster)
    );
    let at = |va: usize| image + PE_SHIFT + va;
    let color_key: [u8; COLOR_RECORD] = unsafe { rd(at(COLOR_TABLE) + ids.color as usize * COLOR_RECORD) };
    let depth_key: [u8; 24] = unsafe { rd(at(DEPTH_TABLE) + ids.depth as usize * DEPTH_RECORD) };
    let raster_key: [u8; 16] = unsafe { rd(at(RASTER_TABLE) + ids.raster as usize * RASTER_RECORD) };
    let write_mask = unsafe { rd::<u64>(ctx + CTX_WRITE_MASK) };
    ensure!(request.color_formats.len() <= 8, "more than 8 colour attachments");
    let mut blend_keys = Vec::new();
    let mut blends = Vec::new();
    for (k, format) in request.color_formats.iter().enumerate() {
        let slot: [u8; 8] = color_key[4 + 8 * k..12 + 8 * k].try_into().expect("8-byte blend slot");
        let mask = if *format == vk::Format::UNDEFINED { 0 } else { ((write_mask >> (4 * k)) & 0xF) as u8 };
        blends.push(blend_state(slot, mask)?);
        blend_keys.push((slot, mask));
    }
    let stencil_reference = unsafe { rd::<u32>(ctx + CTX_STENCIL_REF) };
    let blend_constants: [u32; 4] = unsafe { rd(ctx + CTX_BLEND_CONSTANTS) };
    let depth = depth_stencil_state(depth_key, request.depth_format, stencil_reference)?;
    let cull = raster_cull(raster_key)?;
    let (viewport, scissor) = unsafe {
        let v: [f32; 6] = std::array::from_fn(|i| rd(ctx + CTX_VIEWPORT + 4 * i));
        let s: [i32; 4] = std::array::from_fn(|i| rd(ctx + CTX_SCISSOR + 4 * i));
        rectangles(v, s, request.extent)?
    };
    let key = StateKey {
        colors: request.color_formats.to_vec(),
        depth: request.depth_format,
        blend: blend_keys,
        depth_stencil: depth_key,
        stencil_reference,
        blend_constants,
        cull,
        topology: topology(request.primitive)?,
        streams: stream_strides.clone(),
        attributes,
    };

    // ---- pipeline (cached per device, pass and state)
    let cache_key = (vk::Handle::as_raw(device.handle()), claim.pass, key.clone());
    let built = match state.pipelines.get(&cache_key) {
        Some(built) => built.clone(),
        None => {
            let built = Arc::new(build(device, &prepared, &maps, &key, &blends, &depth)?);
            eprintln!("[water-draws] pipeline created {:?} {:?}", claim.pass, key);
            state.pipelines.insert(cache_key, built.clone());
            built
        }
    };

    // ---- vertex streams
    let mut extra_vertex = Vec::new();
    for &(binding, stride) in &stream_strides {
        let index = binding as usize;
        ensure!(index < streams, "attribute binding {binding} outside the {streams} bound streams");
        let record = unsafe { rd::<usize>(ctx + CTX_STREAM_PTRS + 8 * index) };
        let word = unsafe { rd::<u64>(ctx + CTX_STREAM_WORDS + 8 * index) };
        ensure!((word & 0x3FFF) as u32 == stride, "stream {index} stride differs from the declaration");
        let vertices = match request.call {
            DrawCall::Auto { vertex_count, first_vertex, .. } => u64::from(vertex_count) + u64::from(first_vertex),
            // Indexed: the index values are not read on the CPU; bind the whole stream.
            DrawCall::Indexed { .. } => 0,
        };
        extra_vertex.push((binding, unsafe { stream_slice(image, record, word >> 32, stride, vertices)? }));
    }

    let mut push_ranges = Vec::new();
    let vs_bytes = prepared.vertex.lowered.push.dwords * 4;
    if !push[0].is_empty() {
        push_ranges.push((VS, 0, push[0].clone()));
    }
    if !push[1].is_empty() {
        push_ranges.push((FS, vs_bytes, push[1].clone()));
    }
    let lease: Lease = Arc::new((built.clone(), prepared.clone()));
    Ok(NativePipeline {
        pipeline: built.pipeline,
        layout: built.layout,
        set_layouts: built.sets.clone(),
        slots,
        viewport,
        scissor,
        push: push_ranges,
        lease,
        call: None,
        extra_vertex,
    })
}

/// Register the water providers. Each answers only for its claimed pass (pointer identity), so the
/// order relative to other providers does not matter.
pub(crate) fn register() -> Result<()> {
    draws::register_pipeline_provider(water_provider)
}

/// CPU-only census of the four passes against a mounted catalog (no device): lowering and the
/// reflected binding wants per stage. Development use; never on the frame path.
pub(crate) fn census(ready: &EffectReadiness) -> Vec<(WaterPass, std::result::Result<String, String>)> {
    CLAIMS
        .iter()
        .map(|claim| {
            let row = (|| -> Result<String> {
                let entry = ready.effect(claim.effect).context("effect not mounted")?;
                let selector = entry
                    .techniques
                    .iter()
                    .position(|t| name_hash(&ready.catalog().bytes()[t.name.clone()]) == claim.technique_hash)
                    .context("technique not mounted")?;
                let pass = identify(ready, claim, selector)?;
                let prepared = prepare(ready, pass)?;
                let want = |plan: &StagePlan| -> String {
                    plan.reflection.bindings.iter().map(|b| format!("{}:{:?}", b.origin.key(), b.want)).collect::<Vec<_>>().join(", ")
                };
                Ok(format!("VS [{}] PS [{}]", want(&prepared.vertex), want(&prepared.fragment)))
            })();
            (claim.pass, row.map_err(|error| format!("{error:#}")))
        })
        .collect()
}
