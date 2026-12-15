//! Pipeline providers for the water draws on the menu path (r54-p7; o2 rows of
//! `census/r53-gates-g3.tsv`). ELF VAs; PE RVA = VA + 0x10000. Static evidence (Capstone on the
//! retail ELF, `tools/census/r54_p7_water_checks.py`); nothing here has been observed live.
//!
//! # The draws, as the engine issues them
//!
//! Every water draw runs the shared trio: `BindRenderConfigurationToContext` (`0197A7F0`, native
//! arm in `startup_config_bind`) -> reader draw (`startup_reader_draws`). v27/v39 also publish
//! 1/2 scalar dwords through `00920E20` between the bind and draw. v44 and SurfaceDetail do not
//! call that writer and their mounted links allocate no scalar range. The effects are served by the native registry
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
//! hash and linked stage ordinals are checked against the mounted FXDB. The shared binder resolves
//! roots, fields and storage classes and builds the single relocated graphics layout. The provider
//! still owns the original draw shape, authored vertex fetches and retained stream slices.
//!
//! Surface Detail requires the global sampled-image bank; the binder refuses until its owner joins.
//! QuadMask needs the paired VS/PS lowering and a P0 provoking-vertex proof. Lowering in isolation
//! cannot satisfy it, even with compatible resource slots.
//!
//! The provider never draws stock and never reads console words.
#![allow(dead_code)]

use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::{EffectReadiness, PassStages};
use crate::startup_sv_pixel_binding::binder::{self, FixedGraphics, PassUserData, SvRoute};
use crate::startup_output::startup_row180_passtables::owned_effect_readiness;
use crate::startup_reader_chokes::{self as chokes, NativeBinding};
use crate::startup_reader_draws::{
    self as draws, BufferSlice, DrawCall, NativePipeline, PipelineRequest,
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
fn color_table() -> usize {
    sv_core::sym!("WaterDrawsColorTable_0E389002")
}
const COLOR_RECORD: usize = 0x44;
fn depth_table() -> usize {
    sv_core::sym!("WaterDrawsDepthTable_0E385E9A")
}
const DEPTH_RECORD: usize = 0x18;
fn raster_table() -> usize {
    sv_core::sym!("WaterDrawsRasterTable_0E384CFC")
}
const RASTER_RECORD: usize = 0x10;
const POOL_IDS: usize = 0x200;
const MAX_STREAMS: usize = 8;
const MAX_STREAM_BYTES: usize = 64 << 20;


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

pub(crate) static CLAIMS: std::sync::LazyLock<[Claim; 4]> = std::sync::LazyLock::new(|| [
    Claim {
        pass: WaterPass::QuadMaskDrawDisturbers,
        effect: "ShallowWaterSim",
        technique_hash: 0xF26C_5B5A,
        variation: 27,
        effect_cell: sv_core::sym!("g_ShallowWaterSimEffect"),
        selector_cell: sv_core::sym!("g_ShallowWaterSimTechniqueIndex"),
        record_cell: sv_core::sym!("WaterDrawsCell_0B177690"),
        bind_site: sv_core::sym!("WaterDrawsSite_0615780E"),
        draw_site: sv_core::sym!("WaterDrawsSite_061578F1"),
        stages: (2606, 2918),
        draw: DrawShape::Vertexless { vertices: 6 },
    },
    Claim {
        pass: WaterPass::SampleFromHigherResGrid,
        effect: "ShallowWaterSim",
        technique_hash: 0xF26C_5B5A,
        variation: 39,
        effect_cell: sv_core::sym!("g_ShallowWaterSimEffect"),
        selector_cell: sv_core::sym!("g_ShallowWaterSimTechniqueIndex"),
        record_cell: sv_core::sym!("WaterDrawsCell_0B177698"),
        bind_site: sv_core::sym!("WaterDrawsSite_02498FDB"),
        draw_site: sv_core::sym!("WaterDrawsSite_024990DE"),
        stages: (2607, 2919),
        draw: DrawShape::Vertexless { vertices: 6 },
    },
    Claim {
        pass: WaterPass::SurfaceWaveDisturbers,
        effect: "ShallowWaterSim",
        technique_hash: 0xF26C_5B5A,
        variation: 44,
        effect_cell: sv_core::sym!("WaterDrawsCell_0B17B5B0"),
        selector_cell: sv_core::sym!("WaterDrawsCell_0B17B5B8"),
        record_cell: sv_core::sym!("WaterDrawsCell_0B17B5C8"),
        bind_site: sv_core::sym!("WaterDrawsSite_02496745"),
        draw_site: sv_core::sym!("WaterDrawsSite_024967C5"),
        stages: (2608, 2920),
        draw: DrawShape::Indexed,
    },
    Claim {
        pass: WaterPass::SurfaceDetail,
        effect: "water_shading_surface_detail",
        technique_hash: 0x8602_3E32,
        variation: 0,
        effect_cell: sv_core::sym!("g_WaterShadingSurfaceDetailEffect"),
        selector_cell: sv_core::sym!("WaterDrawsCell_0A90D17C"),
        record_cell: sv_core::sym!("g_WaterSurfaceDetailRenderConfig"),
        bind_site: sv_core::sym!("WaterDrawsSite_0134B412"),
        draw_site: sv_core::sym!("WaterDrawsSite_0134B461"),
        stages: (6805, 6865),
        draw: DrawShape::Streamed { vertices: 22 },
    },
]);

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

#[derive(Default)]
struct State {
    /// r56-a6: keyed by the selector read at the draw too; a route is lowered for one pass only.
    routes: HashMap<(usize, WaterPass, usize), (Arc<EffectReadiness>, Result<SvRoute<(u64, StateKey)>, String>)>,
}
static STATE: Mutex<Option<State>> = Mutex::new(None);

/// Drop cached pipelines while the device is idle.
pub(crate) fn retire_device() -> bool {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(state) = guard.as_mut() else { return false };
    let mut had = false;
    for (_, route) in state.routes.values_mut() {
        if let Ok(route) = route {
            had |= route.retire_pipelines();
        }
    }
    had
}

const CTX_PASS: usize = 0x121D8;
const CTX_USER_REFS: usize = 0x1E6E8;

#[derive(Clone, Copy)]
struct ScalarWrite {
    pass: usize,
    base: u8,
    count: u8,
    words: [u32; 2],
}

// 00920E20's two water callers execute synchronously before their matching
// draw. A publication is consumed once and must match its exact ctx/pass.
thread_local! {
    static DRAW_SCALARS: std::cell::RefCell<HashMap<(usize, usize), ScalarWrite>> = Default::default();
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_water_scalar_range(
    image: usize, ctx: usize, words: usize, count: u32, first: u32,
) -> u32 {
    const STOCK: u32 = 0;
    const NATIVE: u32 = 1;
    const STOP: u32 = 2;
    if image == 0 || ctx == 0 { return STOP; }
    // SAFETY: the two checked callsites pass their live renderer context.
    let pass = unsafe { rd::<usize>(ctx + CTX_PASS) };
    DRAW_SCALARS.with_borrow_mut(|values| values.remove(&(image, ctx)));
    if !crate::startup_config_bind::pass_is_native(image, pass) { return STOCK; }
    let result = (|| -> Result<ScalarWrite> {
        let claim = unsafe { claim_for(image, pass) }.context("scalar callsite has another native pass")?;
        let expected = match claim.pass {
            WaterPass::QuadMaskDrawDisturbers => 1,
            WaterPass::SampleFromHigherResGrid => 2,
            _ => bail!("{} has no scalar range call", claim.label()),
        };
        ensure!(first == 0 && count == expected && words != 0, "{} changed scalar source/count/start", claim.label());
        let link = crate::startup_native_pass_slots::native_pass_link(image, pass)?.context("missing native water pass link")?;
        let user = PassUserData::from_link_bytes(link.user)?;
        let (base, range) = user.value_range.context("water pass has no scalar range")?;
        ensure!(base == 2 && u32::from(range) == count, "unexpected water scalar range {base}+{range}");
        // Stock would retire resident console blocks before overwriting these
        // qwords. The native arm owns no such references and may not drop one.
        for pair in base / 2..=(base + range - 1) / 2 {
            ensure!(unsafe { rd::<usize>(ctx + CTX_USER_REFS + 8 * usize::from(pair)) } == 0,
                "water scalar range overlaps a stock user-data allocation");
        }
        let mut scalar = ScalarWrite { pass, base, count: range, words: [0; 2] };
        for i in 0..usize::from(range) {
            scalar.words[i] = unsafe { rd(words + i * 4) };
        }
        Ok(scalar)
    })();
    match result {
        Ok(values) => {
            DRAW_SCALARS.with_borrow_mut(|pending| pending.insert((image, ctx), values));
            NATIVE
        }
        Err(error) => {
            eprintln!("[water-draws] scalar write for ctx={ctx:#x} pass={pass:#x}: {error:#}");
            STOP
        }
    }
}

// ---------------------------------------------------------------- provider

fn water_provider(request: &PipelineRequest<'_>, device: &Device) -> Result<Option<NativePipeline>> {
    let Some(claim) = (unsafe { claim_for(request.image, request.pass) }) else { return Ok(None) };
    provide(claim, request, device).with_context(|| claim.label()).map(Some)
}

fn provide(claim: &Claim, request: &PipelineRequest<'_>, device: &Device) -> Result<NativePipeline> {
    let (image, ctx) = (request.image, request.ctx);
    ensure!(ctx != 0, "no renderer context");
    let scalars = DRAW_SCALARS.with_borrow_mut(|pending| pending.remove(&(image, ctx)))
        .filter(|written| written.pass == request.pass);
    ensure!(
        crate::startup_config_bind::pass_is_native(image, request.pass),
        "bound pass {:#x} is not a native pass handle (the slot stage numbering is verified only for native passes)",
        request.pass
    );
    let effect = unsafe { rd::<usize>(image + PE_SHIFT + claim.effect_cell) };
    let selector = unsafe { rd::<u8>(image + PE_SHIFT + claim.selector_cell) } as usize;
    // r57: claim_for and this reread are separate snapshots; the route cache and the a6 identity
    // admission below are keyed by this one, so it must still name the bound pass.
    ensure!(
        unsafe { draws::bound_pass_is(effect, selector, claim.variation, request.pass) },
        "effect cell/selector {selector} no longer name bound pass {:#x}",
        request.pass
    );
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
    ensure!(claim.pass != WaterPass::QuadMaskDrawDisturbers,
        "PS 2918 requires paired VS 2606 and a proven stock P0 provoking vertex");
    let (_, route) = state.routes.entry((Arc::as_ptr(&ready) as usize, claim.pass, selector))
        .or_insert_with(|| (ready.clone(), SvRoute::from_pass(&ready, claim.effect, selector, claim.variation, pass, Default::default())
            .map_err(|e| format!("{e:#}"))));
    let route = route.as_mut().map_err(|e| anyhow::anyhow!("{e}"))?;
    let plan = unsafe { binder::plan_request(request, &route.stages)? };
    ensure!(plan.owner_claims.is_empty(), "water shader has unserved {:?}", plan.owner_claims);
    let values = |_: vk::ShaderStageFlags, d: u16| {
        let write = scalars?;
        let i = d.checked_sub(u16::from(write.base))?;
        (i < u16::from(write.count)).then(|| write.words[usize::from(i)])
    };
    for &(stage, dword) in &plan.value_dwords {
        ensure!(values(stage, dword).is_some(), "{stage:?} user dword {dword} lacks a matching 00920E20 publication");
    }

    // ---- vertex input
    let vs = &route.stages.iter().find(|stage| stage.flags == vk::ShaderStageFlags::VERTEX)
        .context("water draw without a mounted vertex stage")?.lowered;
    ensure!(vs.vertex_inputs.is_empty(), "VS {} has plain vertex inputs, not authored fetches", vs.key.ordinal);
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
    let color_key: [u8; COLOR_RECORD] = unsafe { rd(at(color_table()) + ids.color as usize * COLOR_RECORD) };
    let depth_key: [u8; 24] = unsafe { rd(at(depth_table()) + ids.depth as usize * DEPTH_RECORD) };
    let raster_key: [u8; 16] = unsafe { rd(at(raster_table()) + ids.raster as usize * RASTER_RECORD) };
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

    let bindings: Vec<_> = key.streams.iter().map(|&(binding, stride)|
        vk::VertexInputBindingDescription { binding, stride, input_rate: vk::VertexInputRate::VERTEX }).collect();
    let attributes: Vec<_> = key.attributes.iter().map(|&(location, binding, format, offset)|
        vk::VertexInputAttributeDescription { location, binding, format, offset }).collect();
    let stencil = match key.depth {
        vk::Format::S8_UINT | vk::Format::D16_UNORM_S8_UINT | vk::Format::D24_UNORM_S8_UINT |
            vk::Format::D32_SFLOAT_S8_UINT => key.depth,
        _ => vk::Format::UNDEFINED,
    };
    let fixed = FixedGraphics {
        vertex_bindings: &bindings,
        vertex_attributes: &attributes,
        topology: key.topology,
        raster: FixedGraphics::fill(key.cull, vk::FrontFace::COUNTER_CLOCKWISE),
        blend: &blends,
        blend_constants: key.blend_constants.map(f32::from_bits),
        depth: &depth,
        color_formats: &key.colors,
        depth_format: if key.depth == vk::Format::S8_UINT { vk::Format::UNDEFINED } else { key.depth },
        stencil_format: stencil,
        samples: vk::SampleCountFlags::TYPE_1,
        overestimate: false,
    };
    // Key and fixed state borrow separately, so a failed allocation never mutates the cache.
    let requested = route.identity().clone();
    route.finish_pipeline(device, &requested, &(vk::Handle::as_raw(device.handle()), key.clone()),
        &fixed, viewport, scissor, extra_vertex, plan, values)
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
                let stages = binder::lower_pass(ready, pass, Default::default())?;
                Ok(stages.iter().map(|stage| format!("{} {:?}", stage.lowered.key,
                    stage.lowered.descriptors.iter().map(binder::classify).collect::<Vec<_>>()))
                    .collect::<Vec<_>>().join("; "))
            })();
            (claim.pass, row.map_err(|error| format!("{error:#}")))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_native_pass_slots::cook_side_record;
    use crate::startup_reader_draws::{SlotKey, Table};
    use crate::startup_sv_pixel_binding::binder::{plan, StageProgram};
    use sv_shader::{BindingDetail, DescKind, Descriptor, Lowered, PushField, PushLayout, ResourcePath, Stage, StageKey, WaveModel};

    /// Raw (uncooked) ShallowWaterSim side record 6, the only table of v39 `SampleFromHigherResGrid`
    /// (mounted FXDB via `tools/census/r55_n1_pass_slots.py --effect ShallowWaterSim`):
    /// block 9 qwords, A0:1d970b17/k5, B2:f65fbd7a/k2, F6:a96b9cf4/k0, F7:07487391/k0, F8:f9af7960/k0.
    fn side6() -> Vec<u8> {
        let entries: [(u32, u8, u8, u16); 5] = [
            (0x1d97_0b17, 5, 0x04, 0),
            (0xf65f_bd7a, 2, 0x01, 2),
            (0xa96b_9cf4, 0, 0x04, 6),
            (0x0748_7391, 0, 0x04, 7),
            (0xf9af_7960, 0, 0x04, 8),
        ];
        let mut r = vec![0u8; 0x18];
        r[8..10].copy_from_slice(&9u16.to_le_bytes());
        r[0x0A] = 1; // A
        r[0x0B] = 1; // B
        r[0x0F] = 3; // F
        for (hash, kind, flags, dword) in entries {
            r.extend_from_slice(&hash.to_le_bytes());
            r.extend_from_slice(&[kind, flags]);
            r.extend_from_slice(&dword.to_le_bytes());
        }
        r
    }

    /// v39 `pass+0x50..+0x5B` from the census (`r55-n1-pass-slots.tsv`, ShallowWaterSim 39):
    /// table 1 only at user dword 0, no bank, scalar range 2+2, no inline ranges.
    const V39_USER: [u8; 12] = [0xFF, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0x02, 0x02, 0xFF, 0x00, 0xFF, 0x00];

    fn desc(binding: u32, kind: DescKind, chain: Vec<(u32, bool)>, byte: u32) -> Descriptor {
        Descriptor { set: 0, binding, kind, source: ResourcePath { user_sgpr: 0, chain, byte, dynamic: false }, writable: false, detail: BindingDetail::Single }
    }

    fn lowered(stage: Stage, family: u8, ordinal: u32, descriptors: Vec<Descriptor>) -> Lowered {
        Lowered {
            stage,
            key: StageKey { family, ordinal },
            spirv: vec![],
            workgroup: None,
            wave: WaveModel::Subgroup,
            required_subgroup_size: None,
            descriptors,
            push: PushLayout { dwords: 4, fields: vec![PushField { name: "user".into(), at: 0, dwords: 4 }] },
            vertex_inputs: vec![],
            vertex_fetches: vec![],
            inputs: vec![],
            outputs: vec![],
            uses_lds_dwords: 0,
            fingerprint: 0,
            notes: vec![],
            single_sample_contract: false,
            requires_fragment_quad_control: false,
        }
    }

    /// r55-n1 handoff item 3: a ShallowWaterSim graphics pass publishes engine table 1 only. Its block
    /// (user dword 0) is read by the vertex stage as well as the pixel stage, so slot ownership must
    /// follow the engine table index and the cooked field, never a VS=0 / PS=1 mapping.
    #[test]
    fn water_table_one_is_not_pixel_stage() {
        let mut misses = Vec::new();
        let mut ids = |class: u8, hash: u32| 4 * (1 + u16::from(class) + (hash & 0xFF) as u16);
        let table = cook_side_record(1, 6, &side6(), &mut ids, &mut misses).expect("v39 side 6 cooks");
        assert!(misses.is_empty());
        let keys = table.keys.clone();
        assert!(keys.iter().all(|k| k.stage == 1), "every key belongs to engine table 1: {keys:?}");
        assert_eq!(
            keys.iter().map(|k| (k.table, k.dword)).collect::<Vec<_>>(),
            vec![(Table::A, 0), (Table::B, 2), (Table::F, 6), (Table::F, 7), (Table::F, 8)],
            "cooked dwords are the engine table fields"
        );

        let user = PassUserData::from_link_bytes(V39_USER).expect("v39 layout");
        assert_eq!(user.tables, [None, Some(0), None, None]);
        assert_eq!(user.block_owner(0), Some(1));
        assert_eq!(user.value_range, Some((2, 2)));

        // VS reads the V# at field 0; PS reads the T# at field 2 and the F address at field 6.
        let vs = lowered(Stage::Vertex, 0, 2607, vec![desc(0, DescKind::StorageBuffer, vec![], 0)]);
        let image = DescKind::SampledImage { dim: sv_shader::ImageDim::D2, arrayed: false, ms: false, comp: sv_shader::Comp::Float };
        let ps = lowered(Stage::Pixel, 1, 2919, vec![desc(0, image, vec![], 0x10), desc(1, DescKind::StorageBuffer, vec![(0x30, false)], 0)]);
        let programs = [
            StageProgram { flags: vk::ShaderStageFlags::VERTEX, lowered: &vs, vertex_tables: vec![], user_end: 4 },
            StageProgram { flags: vk::ShaderStageFlags::FRAGMENT, lowered: &ps, vertex_tables: vec![], user_end: 4 },
        ];
        let bound = plan(&user, &keys, &programs).expect("table-1 block serves both stages");
        let owner = |flags: vk::ShaderStageFlags| -> Vec<(Table, u16, u8)> {
            bound.bindings.iter().filter(|b| b.stages.contains(flags)).filter_map(|b| b.slot).map(|k| (k.table, k.dword, k.stage)).collect()
        };
        assert_eq!(owner(vk::ShaderStageFlags::VERTEX), vec![(Table::A, 0, 1)], "the vertex stage is served by engine table 1");
        assert_eq!(owner(vk::ShaderStageFlags::FRAGMENT), vec![(Table::B, 2, 1), (Table::F, 6, 1)]);
        assert!(bound.owner_claims.is_empty(), "{:?}", bound.owner_claims);

        // The scalar range is value data with no pointer producer: it refuses until 00920E20 publishes.
        let mut values = bound.value_dwords.clone();
        values.sort_by_key(|&(f, d)| (f.as_raw(), d));
        assert_eq!(values, vec![(vk::ShaderStageFlags::VERTEX, 2), (vk::ShaderStageFlags::VERTEX, 3), (vk::ShaderStageFlags::FRAGMENT, 2), (vk::ShaderStageFlags::FRAGMENT, 3)]);
        assert!(bound.push(|_, _| None).is_err(), "unpublished scalars refuse before a pipeline is built");
        let published = bound.push(|_, d| (d >= 2).then(|| 0x100 + u32::from(d))).expect("published scalars");
        for (_, offset, bytes) in &published {
            assert_eq!(bytes.len(), 16, "stage block at {offset}");
            assert_eq!(&bytes[..8], &[0; 8], "table pointer dwords are not values");
            assert_eq!(&bytes[8..], &[0x02, 0x01, 0, 0, 0x03, 0x01, 0, 0]);
        }

        // A hardcoded VS=0 / PS=1 relabel leaves the vertex stage's block without an engine table:
        // the binder must refuse, not bind a neighbouring entry.
        let relabeled: Vec<SlotKey> = keys.iter().map(|k| SlotKey { stage: 0, ..*k }).collect();
        assert!(plan(&user, &relabeled, &programs).is_err());
    }
}
