//! Generic pipeline provider for FXDB-lowered world material passes inside a native job scope
//! (wave te3ff, design `docs/design/renderer-thread-state.md`; map `docs/engine/world-draw-path/E11.md`).
//!
//! # When it claims
//!
//! Only for a draw whose renderer context is the native thread render state block
//! (`sv_frame::thread_render_state`), whose linked pass `ctx+0x121D8` is a `+C78` pass handle the
//! FXDB effect registry published (`startup_row180_passtables::native_pass_identity`, the
//! pass-keyed query over the same registry `owned_effect_readiness` answers for an effect object),
//! and whose stages are `PassStages::Graphics` with a vertex stage that is **not** a fast-launch NGG
//! program (`sv_shader::ngg::is_fast_launch`: those belong to the meshlet worker). Every other draw
//! is declined (`Ok(None)`); inside the block scope a declined or failed draw is skipped and logged
//! by the reader draw entry's block policy. It is registered as a *fallback* provider: every
//! dedicated provider (UI, terrain, water, decals, weathering) keeps precedence.
//!
//! # What it does (E11 section 1, steps 1-22)
//!
//! 1-2 pass identity -> registered effect, technique, variation, pass row; 3-4 `SvRoute::from_pass`
//! (`lower_pass`, reflection); 5-6 `binder::plan_request` (native pass link: user-data layout and
//! slot keys of the block's linked pass); 7-9 fixed state from the interner tables with the block's
//! state ids (`ctx+0x121E0` override record or `+0x121D0/+0x12228/+0x1221E/+0x1221C`), blend
//! (`+0x12210` write mask, `+0x121C0` constants), depth/stencil (`+0x12218` reference), raster,
//! viewport `+0x121E8` and scissor `+0x12200`; vertex input from the bound declaration
//! (`read_declaration` + `authored_vertex_inputs`) over the block's stream table (`+0x122B0` objects,
//! `+0x123C8` words, `+0x123C0` count); 10 `finish_pipeline` (pipelines cached per pass identity and
//! state key); 15 user values from the 16-dword user-data mirror `ctx+0x1E6A8` that every hardware
//! stage reads (`startup_sv_binder.rs` header, 0008F76D..0008FB60); 12-22 descriptor writes, read
//! barriers, the dynamic rendering scope and the draw are the reader draw path (`build_draw`,
//! `record_draw`).
//!
//! A creation failure is a skip (named reason), never a trap. No console word is read.

use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::startup_effect_readiness::{EffectReadiness, PassStages};
use crate::startup_output::startup_row180_passtables::native_pass_identity;
use crate::startup_reader_chokes::{self as chokes, NativeBinding};
use crate::startup_reader_draws::{self as draws, BufferSlice, DrawCall, NativePipeline, PipelineRequest};
use crate::startup_reader_pipelines::{authored_vertex_inputs, blend_state, depth_stencil_state, raster_cull, rectangles};
use crate::startup_sv_pixel_binding::binder::{self, FixedGraphics, SvRoute};

const PE_SHIFT: usize = 0x10000;

// ---- thread render state block (title layout of the engine-state fields)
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
const CTX_DEPTH_VIEW: usize = 0x12510;
/// 16-dword user-data mirror every hardware stage of the pass reads (0008F76D..0008FB60).
const CTX_USER_MIRROR: usize = 0x1E6A8;
const USER_DWORDS: u16 = 16;
/// `ctx+0x122B0[32]` / `ctx+0x123C8[32]` (E4 section 4).
const MAX_STREAMS: usize = 32;
const MAX_STREAM_BYTES: usize = 64 << 20;
// ---- engine buffer object (E4 section 2)
const OBJECT_COUNT: usize = 0x08;
const OBJECT_STRIDE: usize = 0x0C;
const OBJECT_DATA: usize = 0x18;
// ---- interner tables (same symbols as startup_water_draws / startup_reader_pipelines)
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
/// Pipeline creation attempts per (pass, state key) before the key is skipped without retrying.
const MAX_FAILURES: u32 = 3;

unsafe fn rd<T: Copy>(p: usize) -> T {
    unsafe { (p as *const T).read_unaligned() }
}

// ------------------------------------------------------------------- claims

/// Stage shape of the linked pass row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PassKind {
    Graphics { fast_launch_ngg: bool },
    Compute,
    Unlowered,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Claim {
    Claim,
    Decline(&'static str),
}

/// The claim truth table: block scope, a registered FXDB effect's pass, graphics stages, and a
/// classic (non fast-launch NGG) vertex stage.
pub(crate) fn claim(block: bool, registered: bool, kind: Option<PassKind>) -> Claim {
    if !block {
        return Claim::Decline("not a native job scope");
    }
    if !registered {
        return Claim::Decline("linked pass is not a pass of an effect the FXDB registry owns");
    }
    match kind {
        Some(PassKind::Graphics { fast_launch_ngg: false }) => Claim::Claim,
        Some(PassKind::Graphics { fast_launch_ngg: true }) => {
            Claim::Decline("fast-launch NGG vertex stage (meshlet worker)")
        }
        Some(PassKind::Compute) => Claim::Decline("compute pass"),
        Some(PassKind::Unlowered) | None => Claim::Decline("pass is not lowered natively"),
    }
}

fn pass_kind(ready: &EffectReadiness, stages: &PassStages) -> PassKind {
    match stages {
        PassStages::Graphics { vertex, .. } => PassKind::Graphics {
            // An unreadable stage input is not proven NGG; lowering then decides.
            fast_launch_ngg: sv_shader::fxdb::pass_stage_input(ready, stages, *vertex)
                .is_ok_and(|input| sv_shader::ngg::is_fast_launch(&input)),
        },
        PassStages::Compute(_) => PassKind::Compute,
        PassStages::Unlowered(_) => PassKind::Unlowered,
    }
}

/// `(technique, variation)` of pass row `ordinal` of `entry` (`EffectReadinessEntry::pass`).
fn technique_of(entry: &crate::startup_effect_readiness::EffectReadinessEntry, ordinal: usize) -> Option<(usize, usize)> {
    entry
        .techniques
        .iter()
        .enumerate()
        .find(|(_, t)| t.passes.contains(&ordinal))
        .map(|(technique, t)| (technique, ordinal - t.passes.start))
}

// ---------------------------------------------------------------- state

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct StateKey {
    colors: Vec<vk::Format>,
    depth: vk::Format,
    stencil: vk::Format,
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

/// One linked pass (registered effect readiness, effect ordinal, pass row).
type RouteKey = (usize, usize, usize);

struct Route {
    /// Keeps the readiness address of the key alive.
    ready: Arc<EffectReadiness>,
    name: &'static str,
    technique: usize,
    variation: usize,
    kind: PassKind,
    route: Option<std::result::Result<SvRoute<(u64, StateKey)>, String>>,
}

#[derive(Default)]
struct State {
    routes: HashMap<RouteKey, Route>,
    failures: HashMap<(RouteKey, (u64, StateKey)), u32>,
}
static STATE: Mutex<Option<State>> = Mutex::new(None);

/// Drop cached pipelines while the device is idle.
pub(crate) fn retire_device() -> bool {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(state) = guard.as_mut() else { return false };
    state.failures.clear();
    let mut had = false;
    for route in state.routes.values_mut() {
        if let Some(Ok(route)) = route.route.as_mut() {
            had |= route.retire_pipelines();
        }
    }
    had
}

struct EngineIds {
    recipe: usize,
    color: u16,
    depth: u16,
    raster: u8,
}

/// The block's state ids: the override record at `ctx+0x121E0` when set, else the live ids
/// (same reading as `startup_water_draws::engine_ids`).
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

fn topology(primitive: u8) -> Result<vk::PrimitiveTopology> {
    match primitive {
        4 => Ok(vk::PrimitiveTopology::TRIANGLE_LIST),
        5 => Ok(vk::PrimitiveTopology::TRIANGLE_STRIP),
        other => bail!("engine primitive {other:#x} is not lowered for world passes"),
    }
}

/// Element stride of an engine buffer object (`+0x0C & 0xFFF`, E4 section 2).
unsafe fn object_stride(object: usize) -> u32 {
    u32::from(unsafe { rd::<u16>(object + OBJECT_STRIDE) } & 0x0FFF)
}

/// Vertex stream: native buffer by owner identity, else the engine CPU data (uploaded).
unsafe fn stream_slice(image: usize, object: usize, offset: u64, stride: u32, vertices: u64) -> Result<BufferSlice> {
    ensure!(object != 0, "vertex stream has no engine buffer object");
    if let Some(binding) = chokes::resolve_binding(image, object)? {
        let NativeBinding::Buffer { buffer, offset: base, range, shader_offset, lease, .. } = binding else {
            bail!("vertex stream object resolves to a native image");
        };
        ensure!(shader_offset == 0 && offset < range, "native vertex stream with a shader offset or out-of-range offset");
        return Ok(BufferSlice { buffer, offset: base + offset, range: range - offset, lease });
    }
    unsafe {
        let address = rd::<usize>(object + OBJECT_DATA);
        let records = u64::from(rd::<u32>(object + OBJECT_COUNT));
        ensure!(vertices <= records, "draw reads {vertices} vertices, the stream holds {records}");
        let bytes = records * u64::from(stride);
        ensure!(offset < bytes, "stream offset {offset} outside {bytes} bytes");
        let bytes = (bytes - offset) as usize;
        ensure!(address != 0 && bytes <= MAX_STREAM_BYTES, "invalid CPU vertex stream {address:#x} x {bytes}");
        let data = std::slice::from_raw_parts((address + offset as usize) as *const u8, bytes).to_vec();
        draws::upload(image, &data, vk::BufferUsageFlags::VERTEX_BUFFER)
    }
}

// ---------------------------------------------------------------- provider

fn world_provider(request: &PipelineRequest<'_>, device: &Device) -> Result<Option<NativePipeline>> {
    if !draws::in_block_scope(request.ctx) {
        return Ok(None);
    }
    let Some((name, ready, effect_ordinal, ordinal)) = native_pass_identity(request.image, request.pass) else {
        return Ok(None);
    };
    let key: RouteKey = (Arc::as_ptr(&ready) as usize, effect_ordinal, ordinal);
    let mut guard = STATE.lock().ok().context("world pass provider lock poisoned")?;
    let state = guard.get_or_insert_with(State::default);
    if !state.routes.contains_key(&key) {
        let entry = ready
            .effects()
            .iter()
            .find(|e| e.ordinal == effect_ordinal)
            .with_context(|| format!("{name}: effect ordinal {effect_ordinal} left the mounted readiness"))?;
        let pass = entry.passes.get(ordinal).with_context(|| format!("{name}: no pass row {ordinal}"))?;
        let (technique, variation) =
            technique_of(entry, ordinal).with_context(|| format!("{name}: pass row {ordinal} belongs to no technique"))?;
        let kind = pass_kind(&ready, &pass.stages);
        state.routes.insert(key, Route { ready: ready.clone(), name, technique, variation, kind, route: None });
    }
    let route = state.routes.get_mut(&key).expect("route inserted above");
    if let Claim::Decline(_) = claim(true, true, Some(route.kind)) {
        return Ok(None);
    }
    let label = format!("{} technique {} variation {} (pass row {ordinal})", route.name, route.technique, route.variation);
    provide(request, device, key, route, &mut state.failures).with_context(|| label).map(Some)
}

fn provide(
    request: &PipelineRequest<'_>,
    device: &Device,
    key: RouteKey,
    route: &mut Route,
    failures: &mut HashMap<(RouteKey, (u64, StateKey)), u32>,
) -> Result<NativePipeline> {
    let (image, ctx) = (request.image, request.ctx);
    let ready = route.ready.clone();
    let entry = ready
        .effects()
        .iter()
        .find(|e| e.ordinal == key.1)
        .context("effect left the mounted readiness")?;
    let pass = &entry.passes.get(key.2).context("pass row left the mounted readiness")?.stages;
    if route.route.is_none() {
        route.route = Some(
            SvRoute::from_pass(&ready, route.name, route.technique, route.variation, pass, Default::default())
                .map_err(|e| format!("{e:#}")),
        );
    }
    let sv = route.route.as_mut().expect("route lowered above").as_mut().map_err(|e| anyhow::anyhow!("lowering: {e}"))?;
    let plan = unsafe { binder::plan_request(request, &sv.stages)? };
    ensure!(plan.owner_claims.is_empty(), "world pass has unserved {:?}", plan.owner_claims);
    // User values: the 16-dword mirror the title writes into the block (pointer dwords are zeroed
    // by the plan; only `plan.value_dwords` are read).
    let mirror: [u32; USER_DWORDS as usize] = std::array::from_fn(|k| unsafe { rd::<u32>(ctx + CTX_USER_MIRROR + 4 * k) });
    let values = move |_: vk::ShaderStageFlags, d: u16| (d < USER_DWORDS).then(|| mirror[usize::from(d)]);
    for &(stage, dword) in &plan.value_dwords {
        ensure!(values(stage, dword).is_some(), "{stage:?} user dword {dword} is outside the 16-dword user-data mirror");
    }

    // ---- vertex input: bound declaration over the block's stream table
    let streams = unsafe { rd::<u32>(ctx + CTX_STREAM_COUNT) } as usize;
    ensure!(streams <= MAX_STREAMS, "{streams} vertex streams");
    let vs = &sv.stages.iter().find(|stage| stage.flags == vk::ShaderStageFlags::VERTEX)
        .context("world draw without a lowered vertex stage")?.lowered;
    ensure!(vs.vertex_inputs.is_empty(), "VS {} has plain vertex inputs, not authored fetches", vs.key.ordinal);
    let ids = unsafe { engine_ids(ctx) };
    let objects: Vec<usize> = (0..streams).map(|i| unsafe { rd::<usize>(ctx + CTX_STREAM_PTRS + 8 * i) }).collect();
    let words: Vec<u64> = (0..streams).map(|i| unsafe { rd::<u64>(ctx + CTX_STREAM_WORDS + 8 * i) }).collect();
    let mut stream_strides = Vec::new();
    let mut attributes = Vec::new();
    if !vs.vertex_fetches.is_empty() {
        let strides: Vec<u32> = objects.iter().map(|&o| if o == 0 { 0 } else { unsafe { object_stride(o) } }).collect();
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

    // ---- fixed state (interner tables, block state ids)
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
    let depth_state = depth_stencil_state(depth_key, request.depth_format, stencil_reference)?;
    let cull = raster_cull(raster_key)?;
    let (viewport, scissor) = unsafe {
        let v: [f32; 6] = std::array::from_fn(|i| rd(ctx + CTX_VIEWPORT + 4 * i));
        let s: [i32; 4] = std::array::from_fn(|i| rd(ctx + CTX_SCISSOR + 4 * i));
        rectangles(v, s, request.extent)?
    };
    // The stencil attachment format must equal what `begin_rendering` binds in the block scope:
    // the selected depth view itself when it carries a stencil aspect (te3ff (d)).
    let depth_view = unsafe { rd::<usize>(ctx + CTX_DEPTH_VIEW) };
    let stencil = if depth_view != 0
        && chokes::resolve_attachment(image, depth_view).is_some_and(|binding| chokes::stencil_attachment_view(&binding))
    {
        request.depth_format
    } else {
        vk::Format::UNDEFINED
    };
    let state = StateKey {
        colors: request.color_formats.to_vec(),
        depth: request.depth_format,
        stencil,
        blend: blend_keys,
        depth_stencil: depth_key,
        stencil_reference,
        blend_constants,
        cull,
        topology: topology(request.primitive)?,
        streams: stream_strides.clone(),
        attributes,
    };

    // ---- vertex streams (binding = stream slot of the block's table)
    let mut extra_vertex = Vec::new();
    for &(binding, stride) in &stream_strides {
        let index = binding as usize;
        ensure!(index < streams, "attribute binding {binding} outside the {streams} bound streams");
        let offset = words[index] >> 32;
        let attribute_offset = state.attributes.iter().any(|&(_, b, _, o)| b == binding && o != 0);
        // Both an authored element offset and a stream base offset would place the element twice.
        ensure!(offset == 0 || !attribute_offset,
            "stream {index} has base offset {offset} and authored element offsets (ambiguous vertex layout)");
        let vertices = match request.call {
            DrawCall::Auto { vertex_count, first_vertex, .. } => u64::from(vertex_count) + u64::from(first_vertex),
            // Indexed: index values are not read on the CPU; bind the whole stream.
            DrawCall::Indexed { .. } => 0,
        };
        extra_vertex.push((binding, unsafe { stream_slice(image, objects[index], offset, stride, vertices)? }));
    }

    let cache_key = (vk::Handle::as_raw(device.handle()), state);
    let state = &cache_key.1;
    let bindings: Vec<_> = state.streams.iter().map(|&(binding, stride)|
        vk::VertexInputBindingDescription { binding, stride, input_rate: vk::VertexInputRate::VERTEX }).collect();
    let vertex_attributes: Vec<_> = state.attributes.iter().map(|&(location, binding, format, offset)|
        vk::VertexInputAttributeDescription { location, binding, format, offset }).collect();
    let fixed = FixedGraphics {
        vertex_bindings: &bindings,
        vertex_attributes: &vertex_attributes,
        topology: state.topology,
        cull: state.cull,
        front_face: vk::FrontFace::COUNTER_CLOCKWISE,
        blend: &blends,
        blend_constants: state.blend_constants.map(f32::from_bits),
        depth: &depth_state,
        color_formats: &state.colors,
        depth_format: if state.depth == vk::Format::S8_UINT { vk::Format::UNDEFINED } else { state.depth },
        stencil_format: state.stencil,
        samples: vk::SampleCountFlags::TYPE_1,
    };
    let failure = (key, cache_key.clone());
    if failures.get(&failure).is_some_and(|&n| n >= MAX_FAILURES) {
        bail!("pipeline creation for this pass and state key failed {MAX_FAILURES} times; skipped without retrying");
    }
    let requested = sv.identity().clone();
    match sv.finish_pipeline(device, &requested, &cache_key, &fixed, viewport, scissor, extra_vertex, plan, values) {
        Ok(pipeline) => Ok(pipeline),
        Err(error) => {
            *failures.entry(failure).or_default() += 1;
            Err(error)
        }
    }
}

/// `effect name technique t variation v (pass row o)` of an owned pass handle, for skip lines.
fn describe(image: usize, pass: usize) -> Option<String> {
    let (name, ready, effect_ordinal, ordinal) = native_pass_identity(image, pass)?;
    let entry = ready.effects().iter().find(|e| e.ordinal == effect_ordinal)?;
    Some(match technique_of(entry, ordinal) {
        Some((technique, variation)) => {
            format!("effect {name} technique {technique} variation {variation} (pass row {ordinal}, handle {pass:#x})")
        }
        None => format!("effect {name} pass row {ordinal} (handle {pass:#x})"),
    })
}

/// Register the world provider behind every dedicated provider, and the pass describer of the
/// block-scope skip lines.
pub(crate) fn register() -> Result<()> {
    draws::register_pass_describer(describe);
    draws::register_fallback_pipeline_provider(world_provider)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// te3ff (b): the provider claims a registered effect's classic graphics pass in block scope
    /// only; NGG vertex stages, compute passes, unlowered passes, unregistered effects and every
    /// draw outside a native job scope are declined.
    #[test]
    fn claim_truth_table() {
        let classic = Some(PassKind::Graphics { fast_launch_ngg: false });
        let ngg = Some(PassKind::Graphics { fast_launch_ngg: true });
        assert_eq!(claim(true, true, classic), Claim::Claim);
        assert!(matches!(claim(true, true, ngg), Claim::Decline(why) if why.contains("NGG")));
        assert!(matches!(claim(true, true, Some(PassKind::Compute)), Claim::Decline(why) if why.contains("compute")));
        assert!(matches!(claim(true, true, Some(PassKind::Unlowered)), Claim::Decline(_)));
        assert!(matches!(claim(true, false, classic), Claim::Decline(why) if why.contains("registry")));
        for (registered, kind) in [(true, classic), (true, ngg), (false, classic), (true, Some(PassKind::Compute))] {
            assert!(matches!(claim(false, registered, kind), Claim::Decline(why) if why.contains("native job scope")));
        }
    }

    #[test]
    fn world_topologies() {
        assert_eq!(topology(4).unwrap(), vk::PrimitiveTopology::TRIANGLE_LIST);
        assert_eq!(topology(5).unwrap(), vk::PrimitiveTopology::TRIANGLE_STRIP);
        assert!(topology(0x11).is_err() && topology(0x13).is_err());
    }

    /// The opaque world depth-stencil key (E-maps: 0x0101FFFF01070101 / 0x0803): depth test and
    /// write GREATER_OR_EQUAL, stencil ALWAYS / REPLACE with the block's reference.
    #[test]
    fn opaque_world_depth_stencil_key() {
        let mut key = [0u8; 24];
        key[..8].copy_from_slice(&0x0101_FFFF_0107_0101u64.to_le_bytes());
        key[8..10].copy_from_slice(&0x0803u16.to_le_bytes());
        let state = depth_stencil_state(key, vk::Format::D32_SFLOAT_S8_UINT, 0xFF).unwrap();
        assert_eq!((state.depth_test_enable, state.depth_write_enable, state.stencil_test_enable), (1, 1, 1));
        assert_eq!(state.depth_compare_op, vk::CompareOp::GREATER_OR_EQUAL);
        assert_eq!(state.front.compare_op, vk::CompareOp::ALWAYS);
        assert_eq!(state.front.pass_op, vk::StencilOp::REPLACE);
        assert_eq!(state.front.reference, 0xFF);
    }
}
