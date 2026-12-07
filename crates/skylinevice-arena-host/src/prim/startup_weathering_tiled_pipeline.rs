//! Pipeline provider for the 128 tiled Weathering recipes (r54-p9). Child of
//! `startup_weathering_tiled_draw`, which is a child of `startup_reader_draws`.
//!
//! ELF VAs; PE RVA = VA + `0x10000`. Static evidence only; no title edge is observed.
//!
//! # Contract
//!
//! The shared tiled draw primitive (`0006B7D0`, [`super::entry`]) reaches
//! `startup_reader_draws::select_pipeline` through the generic draw record. This provider claims
//! exactly the linked passes the weathering recipe gate registered ([`super::register_bank`]),
//! maps the pass to its [`Recipe::Tiled`] slot (`slot` and `slot + 64` are the two bank halves),
//! decodes the engine render state the same way `startup_reader_pipelines` does (interned colour,
//! depth/stencil and raster key tables addressed by the ids at `ctx+12228/1221E/1221C`, or the
//! override record `ctx+121E0`), and builds the pipeline through
//! [`PipelineCache::prepare_graphics`] (lowered sv-shader VS 69xx + PS 69xx pair, single sample).
//!
//! # What is deliberately not here
//!
//! The reflected modules read their resources through `USER[0]`/`USER[2]` paths
//! (`target/shader-cache/r52/lower-report.tsv`: VS 6954 binds `USER[2]+0x0`, `USER[2]+0x10` and the
//! `USER[0][0x1288]` constant array; the PS variants add up to 20 more). Joining each
//! `ResourcePath` to the engine slot that feeds the same user-data dword is the shared binder of
//! package r54-p5. The provider takes it through [`register_binder`]; with no binder the provider
//! refuses typed, naming the pass, slot and recipe, so the draw stops on the exact missing piece
//! instead of binding by guesswork.
//!
//! The draw has no colour output (`PS outputs = 0`): every PS writes storage images through
//! `USER[2]`. The pipeline's rendering info still has to match the render scope, so at most one
//! colour attachment (blend/write mask from engine colour slot 0) plus an optional depth/stencil
//! attachment is admitted; anything else is a typed refusal that lists the request.
use super::bank_slot;
use crate::startup_output::startup_full_effect_mount::startup_weathering_pipeline as prepared;
use crate::startup_output::startup_row180_weathering3::weathering_recipes::{Pipeline, PipelineCache, Recipe};
use crate::startup_reader_chokes::Lease;
use crate::startup_reader_draws::{NativePipeline, PipelineRequest, SlotKey, SlotTarget, register_pipeline_provider};
use crate::startup_reader_pipelines::{blend_state, depth_stencil_state, raster_cull, rectangles};
use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};
use std::sync::{Arc, Mutex};

const PE_SHIFT: usize = 0x10000;
// Interned state tables (`startup_reader_pipelines`: 0E389002 x0x44, 0E385E9A x0x18, 0E384CFC x0x10).
const COLOR_TABLE: usize = 0x0E38_9002;
const COLOR_RECORD: usize = 0x44;
const DEPTH_TABLE: usize = 0x0E38_5E9A;
const DEPTH_RECORD: usize = 0x18;
const RASTER_TABLE: usize = 0x0E38_4CFC;
const RASTER_RECORD: usize = 0x10;
const POOL_IDS: usize = 0x200;
// Context fields (state flush 00129BB0).
const CTX_BLEND_CONSTANTS: usize = 0x121C0;
const CTX_STATE_OVERRIDE: usize = 0x121E0;
const CTX_VIEWPORT: usize = 0x121E8;
const CTX_SCISSOR: usize = 0x12200;
const CTX_WRITE_MASK: usize = 0x12210;
const CTX_STENCIL_REF: usize = 0x12218;
const CTX_RASTER_ID: usize = 0x1221C;
const CTX_DEPTH_ID: usize = 0x1221E;
const CTX_COLOR_ID: usize = 0x12228;
/// Engine primitive codes with a verified Vulkan topology (`startup_reader_pipelines`).
const PRIMITIVES: &[(u8, vk::PrimitiveTopology)] = &[
    (4, vk::PrimitiveTopology::TRIANGLE_LIST),
    (5, vk::PrimitiveTopology::TRIANGLE_STRIP),
];

unsafe fn rd<T: Copy>(address: usize) -> T {
    unsafe { (address as *const T).read_unaligned() }
}

/// Everything the fixed-function state of a tiled pipeline depends on (the cache key).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct RenderKey {
    colors: Vec<vk::Format>,
    depth: vk::Format,
    blend: ([u8; 8], u8),
    depth_stencil: [u8; 24],
    cull: vk::CullModeFlags,
    topology: vk::PrimitiveTopology,
    blend_constants: [u32; 4],
    stencil_reference: u32,
}

/// What the binder returns for one prepared tiled pipeline.
pub(crate) struct TiledBinding {
    pub slots: Vec<(SlotKey, SlotTarget)>,
    pub push: Vec<(vk::ShaderStageFlags, u32, Vec<u8>)>,
    pub lease: Lease,
}

/// The `ResourcePath -> engine slot` join (r54-p5). `pipeline.stages[i].lowered.descriptors`
/// names each stage's paths; the request carries the engine's bound slots.
pub(crate) type Binder = fn(&PipelineRequest<'_>, &Pipeline) -> Result<TiledBinding>;
static BINDER: Mutex<Option<Binder>> = Mutex::new(None);

pub(crate) fn register_binder(binder: Binder) -> Result<()> {
    *BINDER.lock().ok().context("tiled binder lock poisoned")? = Some(binder);
    Ok(())
}

struct State {
    image: usize,
    device: vk::Device,
    cache: PipelineCache<RenderKey>,
}
static STATE: Mutex<Option<State>> = Mutex::new(None);

/// Register the provider (idempotent). Call once the weathering shaders are published.
pub(crate) fn register() -> Result<()> {
    register_binder(sv_binder)?;
    register_pipeline_provider(provider)
}

/// The r54-p5 binder for the tiled stages (VS 69xx at `Recipe::Tiled`, PS 69xx): joins each reflected
/// `ResourcePath` to the engine slot of the linked pass through `startup_sv_binder::plan` and returns
/// the targets in the recipe pipeline's own per-stage set layout
/// ([`weathering_compute::join_stages`]). Typed refusals, never a guessed binding, for: the global
/// bank `USER[0]` arrays (no registry owner), static samplers (the recipe layouts create no
/// immutable samplers), a slot read by both stages (one target per key), and user value dwords
/// (`pass[+0x56]`, 0009B5AA, undecoded).
fn sv_binder(request: &PipelineRequest<'_>, pipeline: &Pipeline) -> Result<TiledBinding> {
    use crate::startup_output::startup_row180_weathering3::weathering_compute::join_stages;
    let user = unsafe { crate::startup_sv_pixel_binding::binder::PassUserData::read(request.pass) }
        .with_context(|| format!("tiled pass {:#x} user data", request.pass))?;
    let keys: Vec<SlotKey> = request.slots.iter().map(|(key, _)| *key).collect();
    let joined = join_stages(
        pipeline,
        &[vk::ShaderStageFlags::VERTEX, vk::ShaderStageFlags::FRAGMENT],
        &user,
        &keys,
    )
    .with_context(|| format!("tiled Weathering {:?} (linked pass {:#x})", pipeline.recipe, request.pass))?;
    for (key, view) in request.slots {
        let planned = joined.plan.bindings.iter().find(|b| b.slot == Some(*key));
        match (planned, view) {
            (Some(b), crate::startup_reader_draws::SlotView::Native(native)) => {
                crate::startup_sv_pixel_binding::binder::check_native(b, native).with_context(|| format!("{key:?}"))?;
            }
            (Some(b), crate::startup_reader_draws::SlotView::Cpu { .. }) => ensure!(
                matches!(b.ty, vk::DescriptorType::STORAGE_BUFFER | vk::DescriptorType::UNIFORM_BUFFER),
                "{key:?}: pending CPU constants cannot back a {:?} descriptor",
                b.ty
            ),
            _ => {}
        }
    }
    Ok(TiledBinding { slots: joined.slots, push: joined.push, lease: Arc::new(()) })
}

/// Device teardown: drop the cached pipelines before the device is destroyed.
pub(crate) fn retire() -> bool {
    STATE.lock().map(|mut state| state.take().is_some()).unwrap_or(false)
}

struct Keys {
    color: [u8; 0x44],
    depth: [u8; DEPTH_RECORD],
    raster: [u8; RASTER_RECORD],
}

/// Engine render-state keys of the draw (same decode as `startup_reader_pipelines::engine_ids`).
unsafe fn state_keys(image: usize, ctx: usize) -> Result<Keys> {
    let (color_id, depth_id, raster_id) = unsafe {
        let record = rd::<usize>(ctx + CTX_STATE_OVERRIDE);
        if record != 0 {
            (rd::<u16>(record + 0x18), rd::<u16>(record + 0x1A), rd::<u8>(record + 0x1C))
        } else {
            (rd::<u16>(ctx + CTX_COLOR_ID), rd::<u16>(ctx + CTX_DEPTH_ID), rd::<u8>(ctx + CTX_RASTER_ID))
        }
    };
    ensure!(
        usize::from(color_id) < POOL_IDS && usize::from(depth_id) < POOL_IDS && usize::from(raster_id) < POOL_IDS,
        "state id outside the interner pools {:?}",
        (color_id, depth_id, raster_id)
    );
    let at = |va: usize| image + PE_SHIFT + va;
    Ok(unsafe {
        Keys {
            color: rd(at(COLOR_TABLE) + usize::from(color_id) * COLOR_RECORD),
            depth: rd(at(DEPTH_TABLE) + usize::from(depth_id) * DEPTH_RECORD),
            raster: rd(at(RASTER_TABLE) + usize::from(raster_id) * RASTER_RECORD),
        }
    })
}

/// Pure: which attachments a tiled pipeline admits (see the module docs).
pub(crate) fn admit_attachments(colors: &[vk::Format]) -> Result<Option<vk::Format>> {
    match colors {
        [] => Ok(None),
        [one] if *one != vk::Format::UNDEFINED => Ok(Some(*one)),
        other => bail!("tiled Weathering pass admits at most one colour attachment, request has {other:?}"),
    }
}

pub(crate) fn topology(primitive: u8) -> Result<vk::PrimitiveTopology> {
    PRIMITIVES
        .iter()
        .find(|(code, _)| *code == primitive)
        .map(|(_, topology)| *topology)
        .with_context(|| {
            format!("tiled Weathering draw with engine primitive {primitive:#x}: only {PRIMITIVES:?} are lowered")
        })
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

fn provider(request: &PipelineRequest<'_>, device: &Device) -> Result<Option<NativePipeline>> {
    let Some(slot) = bank_slot(request.image, request.pass)? else {
        return Ok(None); // not one of the 128 registered tiled passes
    };
    let recipe = Recipe::Tiled(slot);
    let color = admit_attachments(request.color_formats)?;
    let topology = topology(request.primitive)?;
    let keys = unsafe { state_keys(request.image, request.ctx)? };
    let slot0: [u8; 8] = keys.color[4..12].try_into().expect("8 key bytes");
    let write_mask = (unsafe { rd::<u64>(request.ctx + CTX_WRITE_MASK) } & 0xF) as u8;
    let stencil_reference = unsafe { rd::<u32>(request.ctx + CTX_STENCIL_REF) };
    let blend_constants: [u32; 4] = unsafe { rd(request.ctx + CTX_BLEND_CONSTANTS) };
    let cull = raster_cull(keys.raster)?;
    let depth_state = depth_stencil_state(keys.depth, request.depth_format, stencil_reference)?;
    let blend = [blend_state(slot0, write_mask)?];
    let rectangles = {
        let viewport: [f32; 6] = unsafe { std::array::from_fn(|i| rd(request.ctx + CTX_VIEWPORT + 4 * i)) };
        let scissor: [i32; 4] = unsafe { std::array::from_fn(|i| rd(request.ctx + CTX_SCISSOR + 4 * i)) };
        rectangles(viewport, scissor, request.extent)?
    };
    let key = RenderKey {
        colors: color.into_iter().collect(),
        depth: request.depth_format,
        blend: (slot0, write_mask),
        depth_stencil: keys.depth,
        cull,
        topology,
        blend_constants,
        stencil_reference,
    };

    let pipeline: Arc<Pipeline> = {
        let mut guard = STATE.lock().ok().context("tiled pipeline cache poisoned")?;
        let reuse = matches!(guard.as_ref(), Some(state) if state.image == request.image);
        if !reuse {
            *guard = None;
            let recipes = prepared::recipes(request.image).with_context(|| format!("{recipe:?} recipes are not prepared"))?;
            *guard = Some(crate::vk_device::with_startup_device(|instance, physical, dev| {
                let mut subgroup = vk::PhysicalDeviceSubgroupProperties::default();
                let mut properties = vk::PhysicalDeviceProperties2::default().push_next(&mut subgroup);
                unsafe { instance.get_physical_device_properties2(physical, &mut properties) };
                let limits = properties.properties.limits;
                Ok(State {
                    image: request.image,
                    device: dev.handle(),
                    cache: PipelineCache::new(dev, subgroup.subgroup_size, limits, recipes),
                })
            })?);
        }
        let state = guard.as_mut().expect("state was just installed");
        ensure!(state.device == device.handle(), "tiled Weathering pipeline cache belongs to another device");
        let (depth_format, stencil_format) = depth_aspects(request.depth_format);
        let formats: Vec<vk::Format> = key.colors.clone();
        let mut rendering = vk::PipelineRenderingCreateInfo::default()
            .color_attachment_formats(&formats)
            .depth_attachment_format(depth_format)
            .stencil_attachment_format(stencil_format);
        let blends: Vec<_> = formats.iter().map(|_| blend[0]).collect();
        let color_blend = vk::PipelineColorBlendStateCreateInfo::default()
            .attachments(&blends)
            .blend_constants(blend_constants.map(f32::from_bits));
        let vertex = vk::PipelineVertexInputStateCreateInfo::default();
        let assembly = vk::PipelineInputAssemblyStateCreateInfo::default().topology(topology);
        let viewport = vk::PipelineViewportStateCreateInfo::default().viewport_count(1).scissor_count(1);
        let raster = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .cull_mode(cull)
            .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
            .line_width(1.0);
        let sample_mask = [1_u32];
        let multisample = vk::PipelineMultisampleStateCreateInfo::default()
            .rasterization_samples(vk::SampleCountFlags::TYPE_1)
            .sample_mask(&sample_mask);
        let dynamic = vk::PipelineDynamicStateCreateInfo::default()
            .dynamic_states(&[vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR]);
        let info = vk::GraphicsPipelineCreateInfo::default()
            .vertex_input_state(&vertex)
            .input_assembly_state(&assembly)
            .viewport_state(&viewport)
            .rasterization_state(&raster)
            .multisample_state(&multisample)
            .depth_stencil_state(&depth_state)
            .color_blend_state(&color_blend)
            .dynamic_state(&dynamic)
            .push_next(&mut rendering);
        unsafe { state.cache.prepare_graphics(recipe, key, info) }
            .with_context(|| format!("tiled Weathering {recipe:?} (linked pass {:#x})", request.pass))?
    };

    let binder = BINDER
        .lock()
        .ok()
        .context("tiled binder lock poisoned")?
        .with_context(|| {
            format!(
                "tiled Weathering {recipe:?} (linked pass {:#x}): pipeline is built but the ResourcePath -> engine slot binder \
                 (r54-p5, startup_sv_pixel_binding) is not registered",
                request.pass
            )
        })?;
    let TiledBinding { slots, push, lease } = binder(request, &pipeline)?;
    let (viewport, scissor) = rectangles;
    let set_layouts = pipeline.sets.clone();
    let (handle, layout) = (pipeline.pipeline, pipeline.layout);
    Ok(Some(NativePipeline {
        pipeline: handle,
        layout,
        set_layouts,
        immutable_samplers: 0,
        extra_descriptors: vec![],
        slots,
        viewport,
        scissor,
        push,
        lease: Arc::new((pipeline, lease)),
        call: None,
        extra_vertex: Vec::new(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attachments_are_none_or_one_defined_colour() {
        assert_eq!(admit_attachments(&[]).unwrap(), None);
        assert_eq!(admit_attachments(&[vk::Format::R8G8B8A8_UNORM]).unwrap(), Some(vk::Format::R8G8B8A8_UNORM));
        assert!(admit_attachments(&[vk::Format::UNDEFINED]).is_err());
        assert!(admit_attachments(&[vk::Format::R8G8B8A8_UNORM, vk::Format::R8G8B8A8_UNORM]).is_err());
    }

    #[test]
    fn only_list_and_strip_primitives_are_lowered() {
        assert_eq!(topology(4).unwrap(), vk::PrimitiveTopology::TRIANGLE_LIST);
        assert_eq!(topology(5).unwrap(), vk::PrimitiveTopology::TRIANGLE_STRIP);
        assert!(topology(0x13).is_err(), "quad list is not a tiled primitive");
    }
}
