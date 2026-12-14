//! Pipeline providers for the menu draw passes that reach the lowered reader
//! draws (`startup_reader_draws`, target/handoff-menu-providers.md).
//!
//! ELF VAs; PE RVA = VA + 0x10000. Static evidence only (Capstone over the
//! original ELF, the mounted FXDB through `EffectReadiness`); no title edge in
//! this module has been observed.
//!
//! Claimed passes (identity = the retained effect's published pass object):
//!
//! * `SF_Solid`  of `scaleform_shaders_base_text` (effect row 7 of the HAL effect cache)
//! * `SF_TexTG`  of `scaleform_shaders_base`      (effect row 0)
//! * `default_pos_cpv` of `im` (retained effect `0E7BB868`, technique byte `0E7BB870`)
//!
//! What each provider takes from the engine, and where it was proven:
//!
//! * **Pass identity** `011DE090(effect, ctx, selector, variation)` and its inlined copy
//!   at `01A23A3B..01A23A77` select `objects[(techniques[selector] >> 15 & 0x1FF) + variation]`
//!   from effect `+C78`. The match is `bound_pass_is` against the FXDB technique ordinal.
//!   The Scaleform material path reads its effect from the HAL cache `[HAL+0x1230][row]`
//!   (`01A239E2`, row from the table at `09EBBF90`: material row 676 -> 7, row 0 -> 0).
//! * **State flush** `00129BB0` fixes the fields every draw reads: vertex recipe
//!   `ctx+121D0`, interned colour id u16 `+12228`, depth/stencil id u16 `+1221E`, raster id u8
//!   `+1221C`; when `ctx+121E0` is set its record carries them at `+10/+18/+1A/+1C`.
//!   Tables (interner store sites): colour `0135D6B2..D6D7` -> `0E389002 + id*0x44`
//!   (slot 0 = key bytes 4..11, write mask nibble of `ctx+12210`); depth/stencil
//!   `02F346D5..` -> `0E385E9A + id*0x18`; raster `02F359C4..` -> `0E384CFC + id*0x10`
//!   (inferred from the store site, unwitnessed).
//! * **Viewport / scissor** `0012A7E8` (dirty bit 27) reads x,y at `ctx+121E8`, w,h at
//!   `+121F0`, min/max depth at `+121F8/+121FC`, rounds `(v + 0.5)` toward zero; `0012A3F1`
//!   (bit 28) reads scissor x,y,w,h at `+12200/04/08/0C`. The native draw leaves the dirty
//!   bits pending, so the fields are live at the draw. Same arithmetic as
//!   `startup_ui_draw::ui_rectangles` (negative-height viewport, engine Y up).
//! * **Vertex input** `ctx+121D0` is the engine vertex declaration record built by `0252B590`
//!   (vtable `0A295D80`, words at `[+0x118]`); on the Scaleform path it comes from the
//!   VS descriptor through `01A240A4 -> 0252B410` (r52-u4, `startup_menu_vertex_decl.rs`).
//!   Inputs resolve by engine semantic. Stream 0 = `[ctx+122B0]` record (`+18` base address,
//!   `+8` records) with `[ctx+123C8]` = `offset << 32 | stride` (`0012A330..0012A3A0`,
//!   `01A21205`; transient allocator `000FC310` writes the same fields).
//! * **Constants.** `im`: pending A block bytes `[0,64)` and pending F block bytes
//!   `[0x160,0x1A0)` go to the vertex push range `[0,128)` (ISA: `s_buffer_load_dwordx16`
//!   from A, `s_load_dwordx16 [F+0x160]`). The Scaleform SRT pointer layout cannot be
//!   recovered statically (the PS chases a pointer at `SRT+8`, the VS reads rows at `SRT+0`),
//!   so Scaleform constants and the sampler come from the typed UI producer through
//!   [`publish_sf_draw`]; a draw without one stops. The F entries are `Unused` for it.

#![allow(dead_code)]

use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::startup_callback_render::lower_program as lower_im_program;
use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_sv_pixel_binding::binder::{self, FixedGraphics, SvRoute};
use crate::startup_ui_shader_fuse::{MenuPrograms, UiProgram};
use crate::startup_reader_chokes::{self as chokes, Lease, NativeBinding};
use crate::startup_reader_draws::{
    self as draws, BufferSlice, DrawCall, NativePipeline, PipelineRequest, SlotKey, SlotTarget, SlotView, Table,
};
use crate::startup_ui_material::{
    UiFill, UiMaterialBranch, UiMaterialInput, UiTransformRows, lower_ui_program, resolve_ui_material,
};

#[path = "startup_menu_im_rects.rs"]
pub(crate) mod im_rects;

const PE_SHIFT: usize = 0x10000;
// ---- engine cells (ELF VA)
static IM_EFFECT_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailEarlyImEffectOwner"));
static IM_TECHNIQUE_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailEarlyImDefaultPosCpvTechnique"));
pub(crate) const COLOR_TABLE: usize = 0x0E38_9002;
pub(crate) const COLOR_RECORD: usize = 0x44;
pub(crate) const DEPTH_TABLE: usize = 0x0E38_5E9A;
pub(crate) const DEPTH_RECORD: usize = 0x18;
pub(crate) const RASTER_TABLE: usize = 0x0E38_4CFC;
pub(crate) const RASTER_RECORD: usize = 0x10;
pub(crate) const POOL_IDS: usize = 0x200;
/// HAL effect cache (`01A239E2`) and the effect rows of the two Scaleform materials.
pub(crate) const HAL_EFFECTS: usize = 0x1230;
const SF_SOLID_ROW: usize = 7;
pub(crate) const SF_TEX_ROW: usize = 0;
// ---- context fields (state flush 00129BB0 / viewport 0012A7E8 / scissor 0012A3F1)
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Kind {
    SfSolid,
    SfTex,
    Im,
    /// `0x1005` SF_VertexEAlpha (`scaleform_shaders_base`, HAL row 0).
    SfVertex,
    /// `0x100e` SF_BatchVertexCxformEAlpha (`scaleform_shaders_base2`, HAL row 2).
    SfBatch,
    /// `0x40006` SF_TexTGCxformEAlphaDither (`scaleform_shaders_base`, HAL row 0).
    SfDither,
}

impl Kind {
    /// Index into `MENU_TECHNIQUES` for the three variant passes.
    fn variant(self) -> Option<usize> {
        match self {
            Kind::SfVertex => Some(0),
            Kind::SfBatch => Some(1),
            Kind::SfDither => Some(2),
            _ => None,
        }
    }
    fn is_scaleform(self) -> bool {
        !matches!(self, Kind::Im)
    }
}

/// Typed inputs of one `0x1005`/`0x100e`/`0x40006` draw, published by the UI
/// producer for the next draw on `ctx` (consumed by it). Each field is `None`
/// until the producer has proven it; the provider refuses a draw that lacks a
/// field its pass reads (r29-v5 focused stop, see `variant_inputs`).
#[derive(Clone)]
pub(crate) struct VariantDraw {
    /// Effective two clip rows (x, y, w): `0x1005` and `0x40006` only.
    pub position: Option<[[f32; 4]; 2]>,
    /// Two generated UV rows: `0x40006` only.
    pub uv: Option<[[f32; 4]; 2]>,
    /// Cxform add and multiply rows: `0x40006` only (`0x100e` reads its own table).
    pub cxform: Option<[[f32; 4]; 2]>,
    /// Integer dither layer scalar (fragment push `[96,100)`): `0x40006` only.
    pub dither_layer: Option<i32>,
    /// Effective sampler of the fill plane: `0x40006` only.
    pub sampler: vk::Sampler,
    pub lease: Lease,
}

/// Typed Scaleform draw inputs published by the UI producer for the next draw
/// on `ctx` (position rows, UV rows and fill colour as the material owner
/// derived them; `sampler` is the effective sampler of the sampled plane).
#[derive(Clone)]
pub(crate) struct SfDraw {
    pub position: [[f32; 4]; 2],
    pub uv: [[f32; 4]; 2],
    pub rgba: [f32; 4],
    pub sampler: vk::Sampler,
    pub lease: Lease,
}

struct PipelineSet {
    device: Device,
    pipeline: vk::Pipeline,
    layout: vk::PipelineLayout,
    set_layout: vk::DescriptorSetLayout,
}
impl Drop for PipelineSet {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_pipeline(self.pipeline, None);
            self.device.destroy_pipeline_layout(self.layout, None);
            if self.set_layout != vk::DescriptorSetLayout::null() {
                self.device.destroy_descriptor_set_layout(self.set_layout, None);
            }
        }
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct PipelineKey {
    kind: Kind,
    color: vk::Format,
    depth: vk::Format,
    blend: ([u8; 8], u8),
    depth_stencil: [u8; 24],
    cull: vk::CullModeFlags,
    topology: vk::PrimitiveTopology,
    stride: u32,
    position: (vk::Format, u32),
    /// Baked from ctx+121C0 (blend constants) and ctx+12218 (stencil reference):
    /// the recorder only sets viewport and scissor dynamically.
    blend_constants: [u32; 4],
    stencil_reference: u32,
    /// Vertex-fetch format/offset of shader locations 1 and 2 (`UNDEFINED`
    /// when unused), resolved by engine semantic from the declaration.
    attrs: [(vk::Format, u32); 2],
}

struct State {
    readiness: Arc<EffectReadiness>,
    menu_programs: Option<MenuPrograms>,
    /// FXDB technique ordinals: SF_Solid, SF_TexTG, default_pos_cpv.
    ordinals: [usize; 3],
    hal: usize,
    sf_effects: Option<[usize; 2]>,
    pipelines: HashMap<PipelineKey, Arc<PipelineSet>>,
    constants: HashMap<usize, SfDraw>,
    /// Lowered stage pairs per menu pass, filled at registration so the first
    /// draw never lowers SPIR-V inside the frame.
    shaders: HashMap<Kind, Result<Shaders, String>>,
    // Lowered pairs by selector; claimed through `Kind::{SfVertex,SfBatch,SfDither}`.
    menu_variant_shaders: HashMap<u32, Arc<[Vec<u32>; 2]>>,
    variant_constants: HashMap<usize, VariantDraw>,
    /// r56-a6: each route with the pass identity its claim proves (`bound_pass_is` ordinal, variation 0).
    sv_routes: HashMap<Kind, Result<(SvRoute<PipelineKey>, crate::startup_menu_sv_routes::PassIdentity), String>>,
    sv_mode15: Option<Result<im_rects::ImRectRoute, String>>,
    // Keep this independent of the external a6 generic menu route migration.
    textured_sv: Option<TexturedSvRoute>,
}
static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with_state<R>(f: impl FnOnce(&mut State) -> Result<R>) -> Result<R> {
    let mut guard = STATE.lock().ok().context("menu provider lock poisoned")?;
    f(guard.as_mut().context("menu providers are not registered")?)
}

/// Register the three claims with the reader draw owner. `readiness` is the
/// mounted catalog with `im`, `scaleform_shaders_base` and `scaleform_shaders_base_text`.
pub(crate) fn register_menu_providers(readiness: Arc<EffectReadiness>) -> Result<()> {
    let ordinal = |effect: &str, technique: &str| -> Result<usize> {
        let e = readiness.effect(effect).with_context(|| format!("missing effect {effect}"))?;
        Ok(readiness.technique(e, technique).with_context(|| format!("missing technique {technique}"))?.ordinal)
    };
    let ordinals = [
        ordinal("scaleform_shaders_base_text", "SF_Solid")?,
        ordinal("scaleform_shaders_base", "SF_TexTG")?,
        ordinal("im", "default_pos_cpv")?,
    ];
    let mut menu_variant_shaders = HashMap::new();
    for material in crate::startup_ui_material::MENU_TECHNIQUES {
        match material.lower(&readiness) {
            Ok(stages) => { menu_variant_shaders.insert(material.selector, Arc::new(stages)); }
            Err(error) => eprintln!("[menu-providers] selector {:#x} (material {}, HAL row {}) {}/{}: {error:#}",
                material.selector, material.material_row, material.hal_effect_row, material.effect, material.technique),
        }
    }
    let menu_programs = match MenuPrograms::prepare(&readiness) {
        Ok(programs) => Some(programs),
        Err(error) => {
            eprintln!("[menu-providers] fused menu programs unavailable ({error:#}); lowering each pass from the mounted catalog");
            None
        }
    };
    let mut state = State {
        menu_programs,
        readiness,
        ordinals,
        hal: 0,
        sf_effects: None,
        pipelines: HashMap::new(),
        constants: HashMap::new(),
        shaders: HashMap::new(),
        menu_variant_shaders,
        variant_constants: HashMap::new(),
        sv_routes: HashMap::new(),
        sv_mode15: None,
        textured_sv: None,
    };
    let opt_in = std::env::var_os("SKYLINEVICE_SV_MENU_PASSES").is_some();
    if opt_in {
        state.sv_mode15 = Some(im_rects::ImRectRoute::prepare(&state.readiness, im_rects::ImRect::Mode15)
            .map_err(|error| format!("{error:#}")));
    }
    for (kind, effect, technique, vs, ps) in [
        (Kind::SfSolid, "scaleform_shaders_base_text", "SF_Solid", 188, 187),
        (Kind::SfVertex, "scaleform_shaders_base", "SF_VertexEAlpha", 54, 119),
        (Kind::SfBatch, "scaleform_shaders_base2", "SF_BatchVertexCxformEAlpha", 106, 127),
        (Kind::Im, "im", "default_pos_cpv", 7, 14),
    ] {
        if !opt_in && !(kind == Kind::SfSolid && std::env::var_os("SKYLINEVICE_SV_SF_SOLID").is_some()) {
            continue;
        }
        let prepared = (|| -> Result<_> {
            let pair = crate::startup_reader_pipelines::program_pair(&state.readiness, effect, technique, 0)?;
            ensure!((pair.vertex.family, pair.vertex.ordinal, pair.fragment.family, pair.fragment.ordinal) == (0, vs, 1, ps),
                "mounted {effect}/{technique} does not select verified stages {vs}/{ps}");
            use crate::startup_menu_sv_routes::{PassIdentity, require_binder_route};
            require_binder_route(effect, technique, 0)?;
            // The route is lowered for the technique *name*; the draw is admitted by the claim's
            // own ordinal source, so a drifted ordinal table cannot reach these modules.
            let route = SvRoute::for_identity(&state.readiness, PassIdentity::mounted(&state.readiness, effect, technique, 0)?, Default::default())?;
            let claim_ordinal = match kind {
                Kind::SfSolid => state.ordinals[0],
                Kind::Im => state.ordinals[2],
                _ => crate::startup_ui_material::MENU_TECHNIQUES[kind.variant().context("claim without a technique row")?].ordinal,
            };
            let claimed = PassIdentity::of_ordinal(&state.readiness, effect, claim_ordinal, 0)?;
            crate::startup_menu_sv_routes::admit(route.identity(), &claimed)?;
            Ok((route, claimed))
        })().map_err(|error| {
            let text = format!("{error:#}");
            eprintln!("[menu-providers] {kind:?} sv-shader route unavailable: {text}");
            text
        });
        state.sv_routes.insert(kind, prepared);
    }
    if opt_in {
        match TexturedSvRoute::prepare(&state.readiness, state.ordinals[1]) {
            Ok(route) => state.textured_sv = Some(route),
            Err(error) => eprintln!("[menu-providers] SF_TexTG keeping hand route: {error:#}"),
        }
    }
    // Lower every claimed pass now (device-free CPU work). A failure is the
    // same refusal the first draw would hit, so surface it at startup.
    for kind in [Kind::SfSolid, Kind::SfTex, Kind::Im, Kind::SfVertex, Kind::SfBatch, Kind::SfDither] {
        let prepared = lower(&state, kind).map_err(|error| {
            let reason = format!("{error:#}");
            eprintln!("[menu-providers] {kind:?} prelowering failed: {reason}");
            reason
        });
        state.shaders.insert(kind, prepared);
    }
    *STATE.lock().ok().context("menu provider lock poisoned")? = Some(state);
    draws::register_pipeline_provider(menu_provider)
}

/// Get a CPU-ready pair without claiming the guest pass or its fixed state.
pub(crate) fn prepared_menu_variant(selector: u32) -> Result<Arc<[Vec<u32>; 2]>> {
    with_state(|s| s.menu_variant_shaders.get(&selector).cloned().context("menu variant is not prepared"))
}

pub(crate) fn mode15_uses_sv_binder() -> bool {
    STATE.lock().ok().and_then(|state| state.as_ref().map(|s| s.sv_mode15.is_some())).unwrap_or(false)
}

pub(crate) unsafe fn record_mode15_binder(
    device: &Device, memory: &vk::PhysicalDeviceMemoryProperties,
    frame: crate::startup_frame_commands::RecordingFrame, format: vk::Format,
    viewport: vk::Viewport, scissor: vk::Rect2D, draw: &crate::startup_regular_pass::startup_regular_blit::RegularBlitDraw<'_>,
    vertices: &[u8], values: &[u8; 0x60],
) -> Result<Lease> {
    use crate::startup_regular_pass::startup_regular_blit::RegularBlitState;
    let expected = RegularBlitState::retail(u32::MAX);
    ensure!(draw.sample_mask & 1 == 1 && draw.blend == expected.blend && draw.raster.0 == expected.raster.0,
        "mode-15 binder requires the verified single-sample rectangle state");
    with_state(|state| {
        let route = state.sv_mode15.as_mut().context("missing mode-15 binder route")?.as_mut()
            .map_err(|error| anyhow::anyhow!("{error}"))?;
        unsafe { route.record(device, memory, frame, format, viewport, scissor, draw.blend.attachment()?,
            draw.blend_constants, vertices, values, None, None) }
    })
}

/// Drop cached Vulkan pipelines and pending draw leases while the device is idle.
pub(crate) fn retire_device() -> bool {
    let state = STATE.lock().unwrap_or_else(|e| e.into_inner()).take();
    state.is_some()
}

/// The Scaleform renderer HAL (`[ring+0xFD0]`, `UiDirectDispatch.hal`); its
/// effect cache `[HAL+0x1230]` publishes both Scaleform effects.
pub(crate) fn set_scaleform_hal(hal: usize) -> Result<()> {
    with_state(|s| {
        s.hal = hal;
        Ok(())
    })
}

/// Explicit effect objects (solid = `scaleform_shaders_base_text`, textured =
/// `scaleform_shaders_base`) when the HAL is not known.
pub(crate) fn set_scaleform_effects(solid: usize, textured: usize) -> Result<()> {
    with_state(|s| {
        s.sf_effects = Some([solid, textured]);
        Ok(())
    })
}

/// Typed constants for the next Scaleform draw on `ctx` (consumed by it).
pub(crate) fn publish_sf_draw(ctx: usize, draw: SfDraw) -> Result<()> {
    with_state(|s| {
        s.constants.insert(ctx, draw);
        Ok(())
    })
}

fn sf_effects(state: &State) -> Option<[usize; 2]> {
    if let Some(explicit) = state.sf_effects {
        return Some(explicit);
    }
    if state.hal == 0 {
        return None;
    }
    unsafe {
        let array = rd::<usize>(state.hal + HAL_EFFECTS);
        (array != 0).then(|| [rd::<usize>(array + 8 * SF_SOLID_ROW), rd::<usize>(array + 8 * SF_TEX_ROW)])
    }
}

/// HAL effect cache row (`[HAL+0x1230][row]`); with explicit effects only the
/// textured (`scaleform_shaders_base`, row 0) effect is known.
fn hal_effect(state: &State, row: usize) -> Option<usize> {
    if state.hal == 0 {
        return (row == SF_TEX_ROW).then(|| state.sf_effects.map(|e| e[1])).flatten();
    }
    unsafe {
        let array = rd::<usize>(state.hal + HAL_EFFECTS);
        (array != 0).then(|| rd::<usize>(array + 8 * row))
    }
}

/// HAL effect row of the three variant passes (`MenuTechnique::hal_effect_row`).
fn variant_pass_is(state: &State, kind: Kind, pass: usize) -> bool {
    let Some(index) = kind.variant() else { return false };
    let tech = &crate::startup_ui_material::MENU_TECHNIQUES[index];
    hal_effect(state, usize::from(tech.hal_effect_row))
        .is_some_and(|effect| unsafe { draws::bound_pass_is(effect, tech.ordinal, 0, pass) })
}

/// Which menu pass, if any, is the linked pass bound at `request.pass`.
fn claim(state: &State, request: &PipelineRequest<'_>) -> Option<Kind> {
    unsafe {
        let im = rd::<usize>(request.image + PE_SHIFT + (*IM_EFFECT_CELL));
        if draws::bound_pass_is(im, state.ordinals[2], 0, request.pass) {
            return Some(Kind::Im);
        }
        if let Some([solid, tex]) = sf_effects(state) {
            if draws::bound_pass_is(solid, state.ordinals[0], 0, request.pass) {
                return Some(Kind::SfSolid);
            }
            if draws::bound_pass_is(tex, state.ordinals[1], 0, request.pass) {
                return Some(Kind::SfTex);
            }
        }
    }
    [Kind::SfVertex, Kind::SfBatch, Kind::SfDither]
        .into_iter()
        .find(|&kind| state.menu_variant_shaders.contains_key(&crate::startup_ui_material::MENU_TECHNIQUES[kind.variant().unwrap()].selector)
            && variant_pass_is(state, kind, request.pass))
}

// ------------------------------------------------------------ engine state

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

// The vertex input of every claimed pass comes from the engine declaration
// record at ctx+121D0 (`0252B590`), resolved by semantic: see
// `startup_menu_vertex_decl.rs` for the static proof (r52-u4). It is not a
// "stride + [offset, code]" recipe; the stride is the bound stream's.
#[path = "startup_menu_vertex_decl.rs"]
pub(crate) mod vertex_decl;
fn kind_inputs(kind: Kind) -> Result<&'static [crate::startup_menu_variant_layout::Input]> {
    use crate::startup_menu_variant_layout::{IM_POS_CPV, SF_POSITION, variant_inputs};
    let vs = match kind {
        Kind::SfSolid | Kind::SfTex => return Ok(SF_POSITION),
        Kind::Im => return Ok(IM_POS_CPV),
        Kind::SfDither => 48,
        Kind::SfVertex => 54,
        Kind::SfBatch => 106,
    };
    variant_inputs(vs).with_context(|| format!("no audited menu vertex contract for VS {vs}"))
}

/// Every row index VS106 will load must exist in the bound table: signed
/// truncation of `z * scale + bias` (separately rounded, as the lowered shader
/// does) for each of the four biases, over every vertex of the stream. The
/// factor is the UNORM8x4 `afactor` (semantic 25); `z` is its batch-index byte
/// (`MapVertexFormat` `00515DB4`: factor offset + 2). UNORM8 0 and 255 convert
/// exactly; any other byte must select the same row for its neighbouring f32
/// values too, so a one-ulp conversion difference cannot change the row.
fn check_batch_rows(
    stream: &[u8],
    stride: u32,
    factor: (vk::Format, u32),
    scale: f32,
    biases: [f32; 4],
    rows: u64,
) -> Result<()> {
    ensure!(
        factor.0 == vk::Format::R8G8B8A8_UNORM
            && factor.1.checked_add(4).is_some_and(|end| end <= stride),
        "batch row validation needs the UNORM8x4 factor, declaration has {:?}@{}", factor.0, factor.1
    );
    ensure!(rows > 0, "batch row table is empty");
    ensure!(stream.len() % stride as usize == 0, "partial batch vertex");
    for (vertex, chunk) in stream.chunks_exact(stride as usize).enumerate() {
        let z = crate::startup_sf_vertex_format::factor_z(chunk, factor)?;
        let byte = chunk[factor.1 as usize + 2];
        let candidates: &[f32] = if matches!(byte, 0 | 255) {
            &[z]
        } else {
            &[z, f32::from_bits(z.to_bits() - 1), f32::from_bits(z.to_bits() + 1)]
        };
        for bias in biases {
            let index = (z * scale) + bias;
            ensure!(
                index.is_finite() && index.trunc() >= 0.0 && (index.trunc() as u64) < rows,
                "batch vertex {vertex}: factor.z {z} selects row {index} outside the {rows}-row table"
            );
            ensure!(
                candidates.iter().all(|&c| ((c * scale) + bias).trunc() == index.trunc()),
                "batch vertex {vertex}: byte {byte} lands on a row boundary ({index}); UNORM rounding could select another row"
            );
        }
    }
    Ok(())
}

/// CPU bytes of vertex stream 0 for validation. A GPU-produced stream is
/// refused: its factor values cannot be checked before the draw.
unsafe fn cpu_stream_bytes(image: usize, ctx: usize, stride: u32) -> Result<Vec<u8>> {
    unsafe {
        let record = rd::<usize>(ctx + CTX_STREAM_PTRS);
        ensure!(record != 0 && rd::<u32>(ctx + CTX_STREAM_COUNT) == 1, "batch draw expects one vertex stream");
        ensure!(
            !matches!(chokes::resolve_binding(image, record), Ok(Some(_))),
            "batch vertex stream is GPU-produced; factor.z cannot be index-validated"
        );
        let offset = (rd::<u64>(ctx + CTX_STREAM_WORDS) >> 32) as usize;
        let address = rd::<usize>(record + 0x18);
        let bytes = (rd::<u32>(record + 0x8) as usize).checked_mul(stride as usize).context("vertex stream size overflow")?;
        ensure!(address != 0 && bytes != 0 && bytes <= MAX_STREAM_BYTES, "invalid CPU vertex stream {address:#x} x {bytes}");
        Ok(std::slice::from_raw_parts((address + offset) as *const u8, bytes).to_vec())
    }
}

/// Slot mapping, push constants and leases of a variant draw. The focused stop:
/// any engine slot or typed input that the lowered program cannot name stops
/// with the dump the first live witness needs (r29-v5).
fn variant_inputs(
    state: &mut State,
    kind: Kind,
    request: &PipelineRequest<'_>,
    key: &PipelineKey,
) -> Result<(Vec<(SlotKey, SlotTarget)>, Vec<(vk::ShaderStageFlags, u32, Vec<u8>)>, Vec<Lease>)> {
    let index = kind.variant().context("not a variant pass")?;
    let tech = crate::startup_ui_material::MENU_TECHNIQUES[index];
    let draw = state.variant_constants.remove(&request.ctx).with_context(|| format!(
        "no typed variant draw published for {kind:?} selector {:#x} (UI producer must call publish_variant_draw); slots {:?}",
        tech.selector, request.slots
    ))?;
    let unknown = |key: &SlotKey, view: &SlotView| anyhow::anyhow!("unexpected {kind:?} slot {key:?} / {view:?}");
    let mut slots: Vec<(SlotKey, SlotTarget)> = Vec::new();
    let mut push: Vec<(vk::ShaderStageFlags, u32, Vec<u8>)> = Vec::new();
    let mut leases: Vec<Lease> = vec![draw.lease.clone()];
    let rows_of = |value: Option<[[f32; 4]; 2]>, what: &str| value.with_context(|| format!("{kind:?} draw lacks its {what}"));
    match kind {
        Kind::SfVertex => {
            push.push((vk::ShaderStageFlags::VERTEX, 0, f32_bytes(rows_of(draw.position, "clip rows")?.as_flattened())));
            for (slot_key, view) in request.slots {
                ensure!(slot_key.table == Table::F, "{}", unknown(slot_key, view));
                slots.push((*slot_key, SlotTarget::Unused));
            }
        }
        Kind::SfBatch => {
            let mut rows: Option<u64> = None;
            for (slot_key, view) in request.slots {
                let table_rows = match (slot_key.table, view) {
                    (Table::F, SlotView::Cpu { .. }) => None,
                    (Table::A | Table::C | Table::F, SlotView::Native(NativeBinding::Buffer { range, shader_offset, lease, .. })) => {
                        ensure!(*shader_offset == 0, "batch row table with a shader offset");
                        leases.push(lease.clone());
                        Some(*range / 16)
                    }
                    (Table::A | Table::C, SlotView::Cpu { len, .. }) => Some(*len as u64 / 16),
                    _ => bail!("{}", unknown(slot_key, view)),
                };
                match table_rows {
                    None => slots.push((*slot_key, SlotTarget::Unused)),
                    Some(count) => {
                        ensure!(rows.replace(count).is_none(), "{kind:?} has more than one candidate batch row table: {:?}", request.slots);
                        slots.push((*slot_key, SlotTarget::Descriptor {
                            set: 0, binding: 0, ty: vk::DescriptorType::STORAGE_BUFFER,
                            sampler: vk::Sampler::null(), shader_offset_ok: false,
                        }));
                    }
                }
            }
            let rows = rows.with_context(|| format!("{kind:?} has no batch row table slot: {:?}", request.slots))?;
            let (scale, biases) = tech_batch_params(state, tech)?;
            let stream = unsafe { cpu_stream_bytes(request.image, request.ctx, key.stride)? };
            check_batch_rows(&stream, key.stride, key.attrs[1], scale, biases, rows)?;
        }
        Kind::SfDither => {
            let position = rows_of(draw.position, "clip rows")?;
            let uv = rows_of(draw.uv, "UV rows")?;
            let cxform = rows_of(draw.cxform, "cxform rows")?;
            let layer = draw.dither_layer.context("dither draw lacks its layer scalar")?;
            ensure!(draw.sampler != vk::Sampler::null(), "dither draw lacks the fill sampler");
            let (mut fill, mut dither) = (0, 0);
            for (slot_key, view) in request.slots {
                let target = match (slot_key.table, view) {
                    (Table::F, _) => SlotTarget::Unused,
                    (Table::B, SlotView::Native(NativeBinding::Image { extent, range, lease, .. })) => {
                        leases.push(lease.clone());
                        // Dither: 64x64 array (texel mask 63, layer mask 31); fill: single layer.
                        if range.layer_count > 1 && extent.width == 64 && extent.height == 64 {
                            dither += 1;
                            SlotTarget::Descriptor { set: 0, binding: 1, ty: vk::DescriptorType::SAMPLED_IMAGE, sampler: vk::Sampler::null(), shader_offset_ok: false }
                        } else if range.layer_count == 1 {
                            fill += 1;
                            SlotTarget::Descriptor { set: 0, binding: 0, ty: vk::DescriptorType::COMBINED_IMAGE_SAMPLER, sampler: draw.sampler, shader_offset_ok: false }
                        } else {
                            bail!("{kind:?} image slot is neither the fill nor the 64x64 dither array: {slot_key:?} {extent:?} {range:?}")
                        }
                    }
                    _ => bail!("{}", unknown(slot_key, view)),
                };
                slots.push((*slot_key, target));
            }
            ensure!(fill == 1 && dither == 1, "{kind:?} bound {fill} fill and {dither} dither images: {:?}", request.slots);
            let mut block = f32_bytes(cxform.as_flattened());
            block.extend(f32_bytes(position.as_flattened()));
            block.extend(f32_bytes(uv.as_flattened()));
            push.push((vk::ShaderStageFlags::VERTEX, 0, block));
            push.push((vk::ShaderStageFlags::FRAGMENT, 96, layer.to_le_bytes().to_vec()));
        }
        _ => unreachable!(),
    }
    Ok((slots, push, leases))
}

fn tech_batch_params(state: &State, tech: crate::startup_ui_material::MenuTechnique) -> Result<(f32, [f32; 4])> {
    tech.batch_index_params(&state.readiness)
}

pub(crate) fn blend_state(slot: [u8; 8], context_mask: u8) -> Result<vk::PipelineColorBlendAttachmentState> {
    let [enable, src, dst, op, src_a, dst_a, op_a, mask] = slot;
    ensure!(enable <= 1 && (context_mask | mask) <= 15, "invalid menu blend enable or write mask");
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
            _ => bail!("unsupported menu blend factor {raw}"),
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
            _ => bail!("unsupported menu blend op {raw}"),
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
        "unsupported menu depth/stencil key"
    );
    ensure!(depth != vk::Format::UNDEFINED || (k[..2] == [0, 0] && k[3] == 0), "menu depth/stencil test lacks an attachment");
    let compare = |value: u8| -> Result<_> {
        ensure!((1..=8).contains(&value), "unsupported menu compare code {value}");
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
        for &code in &k[6..9] {
            ensure!((1..=8).contains(&code), "unsupported menu stencil opcode {code}");
        }
        let face = sv_prim::startup_state_registry::DepthStencilState::from_key(&k)?
            .to_vk()?
            .front
            .compare_op(compare(k[9])?)
            .reference(stencil_reference);
        state = state.front(face).back(face);
    }
    Ok(state)
}

#[test]
fn menu_stencil_wrap_preserves_reference_and_masks() -> Result<()> {
    let mut key = [0; 24];
    key[3..10].copy_from_slice(&[1, 0x7f, 0x3f, 1, 3, 7, 3]);
    key[22] = 1;
    let format = vk::Format::D24_UNORM_S8_UINT;
    let state = depth_stencil_state(key, format, 5)?;
    for face in [state.front, state.back] {
        assert_eq!(face.reference, 5);
        assert_eq!((face.compare_mask, face.write_mask), (0x7f, 0x3f));
        assert_eq!(face.compare_op, vk::CompareOp::EQUAL);
        assert_eq!(face.fail_op, vk::StencilOp::KEEP);
        assert_eq!(face.depth_fail_op, vk::StencilOp::REPLACE);
        assert_eq!(face.pass_op, vk::StencilOp::INCREMENT_AND_WRAP);
    }
    assert!(depth_stencil_state(key, vk::Format::UNDEFINED, 5).is_err());
    key[22] = 2;
    assert!(depth_stencil_state(key, format, 5).is_err());
    key[8] = 3;
    assert_eq!(depth_stencil_state(key, format, 5)?.front.pass_op, vk::StencilOp::REPLACE);
    key[8] = 9;
    assert!(depth_stencil_state(key, format, 5).is_err());
    Ok(())
}

pub(crate) fn raster_cull(key: [u8; 16]) -> Result<vk::CullModeFlags> {
    match key {
        [3, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0] => Ok(vk::CullModeFlags::NONE),
        [3, 3, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0] => Ok(vk::CullModeFlags::BACK),
        _ => bail!("unsupported menu raster key {key:02x?}"),
    }
}

/// Engine viewport/scissor words -> Vulkan (same arithmetic as `ui_rectangles`, 0012A87E).
pub(crate) fn menu_rectangles(
    pending_viewport: [f32; 6],
    pending_scissor: [i32; 4],
    extent: vk::Extent2D,
) -> Result<(vk::Viewport, vk::Rect2D)> {
    let [x, y, width, height, min_depth, max_depth] = pending_viewport;
    ensure!(
        pending_viewport.iter().all(|v| v.is_finite())
            && x >= 0.0
            && y >= 0.0
            && (0.0..=1.0).contains(&min_depth)
            && (0.0..=1.0).contains(&max_depth),
        "unsupported menu viewport {pending_viewport:?}"
    );
    let [x, y, width, height] = [x, y, width, height].map(|v| (v + 0.5).trunc());
    ensure!(
        width > 0.0 && height > 0.0 && x + width <= extent.width as f32 && y + height <= extent.height as f32,
        "menu viewport {x},{y} {width}x{height} exceeds target {extent:?}"
    );
    let viewport = vk::Viewport { x, y: y + height, width, height: -height, min_depth, max_depth };
    let [sx, sy, sw, sh] = pending_scissor;
    ensure!(sw >= 0 && sh >= 0, "negative menu scissor");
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

unsafe fn ctx_rectangles(ctx: usize, extent: vk::Extent2D) -> Result<(vk::Viewport, vk::Rect2D)> {
    unsafe {
        let v: [f32; 6] = [
            rd(ctx + CTX_VIEWPORT),
            rd(ctx + CTX_VIEWPORT + 4),
            rd(ctx + CTX_VIEWPORT + 8),
            rd(ctx + CTX_VIEWPORT + 12),
            rd(ctx + CTX_VIEWPORT + 16),
            rd(ctx + CTX_VIEWPORT + 20),
        ];
        let s: [i32; 4] = [rd(ctx + CTX_SCISSOR), rd(ctx + CTX_SCISSOR + 4), rd(ctx + CTX_SCISSOR + 8), rd(ctx + CTX_SCISSOR + 12)];
        menu_rectangles(v, s, extent)
    }
}

/// Stream 0 of the engine vertex table as a native slice (CPU bytes are uploaded).
unsafe fn stream_zero(image: usize, ctx: usize, stride: u32) -> Result<BufferSlice> {
    unsafe {
        let count = rd::<u32>(ctx + CTX_STREAM_COUNT);
        ensure!(count == 1, "menu draw expects one vertex stream, the context has {count}");
        let record = rd::<usize>(ctx + CTX_STREAM_PTRS);
        ensure!(record != 0, "vertex stream 0 has no record");
        let word = rd::<u64>(ctx + CTX_STREAM_WORDS);
        let (offset, record_stride) = (word >> 32, (word & 0x3FFF) as u32);
        ensure!(record_stride == stride, "stream stride {record_stride} disagrees with the vertex recipe stride {stride}");
        if let Ok(Some(NativeBinding::Buffer { buffer, offset: base, range, shader_offset, lease, .. })) =
            chokes::resolve_binding(image, record)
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

fn topology(primitive: u8, kind: Kind) -> Result<vk::PrimitiveTopology> {
    // Engine codes: 5 = strip (docs/history/ps5-im-untextured-program.md, 0012AD51 slot 1);
    // 4 = list (flush default slot 0, inference).
    Ok(match (kind, primitive) {
        (_, 5) => vk::PrimitiveTopology::TRIANGLE_STRIP,
        (Kind::SfSolid | Kind::SfTex | Kind::SfVertex | Kind::SfBatch | Kind::SfDither, 4) => vk::PrimitiveTopology::TRIANGLE_LIST,
        _ => bail!("menu pass {kind:?} with engine primitive {primitive:#x} is not lowered"),
    })
}

pub(crate) fn depth_aspects(format: vk::Format) -> (vk::Format, vk::Format) {
    use vk::Format as F;
    match format {
        F::UNDEFINED => (F::UNDEFINED, F::UNDEFINED),
        F::S8_UINT => (F::UNDEFINED, format),
        F::D16_UNORM_S8_UINT | F::D24_UNORM_S8_UINT | F::D32_SFLOAT_S8_UINT => (format, format),
        _ => (format, F::UNDEFINED),
    }
}

// ------------------------------------------------------------------ pipelines

struct Shaders {
    vs: Vec<u32>,
    fs: Vec<u32>,
    /// r51-s9: origin of both modules; `build_pipeline` enforces its sample contract.
    origin: crate::startup_sv_pixel_binding::ShaderOrigin,
}

use crate::startup_sv_pixel_binding::ShaderOrigin;

fn lower(state: &State, kind: Kind) -> Result<Shaders> {
    if let Some(index) = kind.variant() {
        let tech = &crate::startup_ui_material::MENU_TECHNIQUES[index];
        let pair = state.menu_variant_shaders.get(&tech.selector)
            .with_context(|| format!("selector {:#x} was not lowered at registration", tech.selector))?;
        return Ok(Shaders { vs: pair[0].clone(), fs: pair[1].clone(), origin: ShaderOrigin::Hand("startup_ui_menu_lower") });
    }
    if let Some(programs) = &state.menu_programs {
        let program = match kind {
            Kind::SfSolid => Some(UiProgram::Solid),
            Kind::SfTex => Some(UiProgram::TexTg),
            Kind::Im | Kind::SfVertex | Kind::SfBatch | Kind::SfDither => None,
        };
        if let Some(program) = program {
            let [vs, fs] = programs.words(program).clone();
            return Ok(Shaders { vs, fs, origin: ShaderOrigin::Hand("startup_ui_material::lower_ui_program") });
        }
    }
    let readiness: &EffectReadiness = &state.readiness;
    let [vs, fs] = match kind {
        Kind::SfSolid => {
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
            lower_ui_program(&material.program)?
        }
        Kind::SfTex => {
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
            lower_ui_program(&material.program)?
        }
        Kind::Im => lower_im_program(readiness)?,
        Kind::SfVertex | Kind::SfBatch | Kind::SfDither => unreachable!("variant passes return above"),
    };
    let origin = ShaderOrigin::Hand(match kind {
        Kind::Im => "startup_callback_render::lower_program",
        _ => "startup_ui_material::lower_ui_program",
    });
    Ok(Shaders { vs, fs, origin })
}

fn build_pipeline(device: &Device, kind: Kind, key: &PipelineKey, shaders: &Shaders, blend: vk::PipelineColorBlendAttachmentState, depth: &vk::PipelineDepthStencilStateCreateInfo<'_>) -> Result<PipelineSet> {
    if crate::startup_witness_trace::enabled() {
        let text = format!("{key:?}");
        if crate::startup_witness_trace::first("menu_pipeline_key", crate::startup_witness_trace::key_of(&text)) {
            crate::startup_witness_trace::emit("g11", 0, "menu_pipeline_key", format_args!("key={text}"));
        }
    }
    let mut set = PipelineSet {
        device: device.clone(),
        pipeline: vk::Pipeline::null(),
        layout: vk::PipelineLayout::null(),
        set_layout: vk::DescriptorSetLayout::null(),
    };
    unsafe {
        let layout_bindings: Vec<vk::DescriptorSetLayoutBinding> = match kind {
            Kind::SfTex => vec![vk::DescriptorSetLayoutBinding::default()
                .binding(0)
                .descriptor_count(1)
                .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                .stage_flags(vk::ShaderStageFlags::FRAGMENT)],
            Kind::SfDither => vec![
                vk::DescriptorSetLayoutBinding::default()
                    .binding(0)
                    .descriptor_count(1)
                    .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                    .stage_flags(vk::ShaderStageFlags::FRAGMENT),
                vk::DescriptorSetLayoutBinding::default()
                    .binding(1)
                    .descriptor_count(1)
                    .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE)
                    .stage_flags(vk::ShaderStageFlags::FRAGMENT),
            ],
            Kind::SfBatch => vec![vk::DescriptorSetLayoutBinding::default()
                .binding(0)
                .descriptor_count(1)
                .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                .stage_flags(vk::ShaderStageFlags::VERTEX)],
            _ => Vec::new(),
        };
        if !layout_bindings.is_empty() {
            set.set_layout = device
                .create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&layout_bindings), None)?;
        }
        let ranges: Vec<vk::PushConstantRange> = match kind {
            Kind::SfSolid => vec![
                vk::PushConstantRange::default().stage_flags(vk::ShaderStageFlags::VERTEX).size(32),
                vk::PushConstantRange::default().stage_flags(vk::ShaderStageFlags::FRAGMENT).offset(32).size(16),
            ],
            Kind::SfTex => vec![vk::PushConstantRange::default().stage_flags(vk::ShaderStageFlags::VERTEX).size(64)],
            Kind::Im => vec![vk::PushConstantRange::default().stage_flags(vk::ShaderStageFlags::VERTEX).size(128)],
            Kind::SfVertex => vec![vk::PushConstantRange::default().stage_flags(vk::ShaderStageFlags::VERTEX).size(32)],
            Kind::SfBatch => Vec::new(),
            Kind::SfDither => vec![
                vk::PushConstantRange::default().stage_flags(vk::ShaderStageFlags::VERTEX).size(96),
                vk::PushConstantRange::default().stage_flags(vk::ShaderStageFlags::FRAGMENT).offset(96).size(4),
            ],
        };
        let sets: Vec<vk::DescriptorSetLayout> = (set.set_layout != vk::DescriptorSetLayout::null()).then_some(set.set_layout).into_iter().collect();
        set.layout = device.create_pipeline_layout(
            &vk::PipelineLayoutCreateInfo::default().set_layouts(&sets).push_constant_ranges(&ranges),
            None,
        )?;
        let vs = device.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&shaders.vs), None)?;
        let fs = match device.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&shaders.fs), None) {
            Ok(fs) => fs,
            Err(e) => {
                device.destroy_shader_module(vs, None);
                return Err(e.into());
            }
        };
        let stages = [
            vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::VERTEX).module(vs).name(c"main"),
            vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::FRAGMENT).module(fs).name(c"main"),
        ];
        let bindings = [vk::VertexInputBindingDescription { binding: 0, stride: key.stride, input_rate: vk::VertexInputRate::VERTEX }];
        // Every kind, including im, from the declaration-derived key (r52-u4).
        let attributes: Vec<vk::VertexInputAttributeDescription> = {
            let mut list = vec![vk::VertexInputAttributeDescription { location: 0, binding: 0, format: key.position.0, offset: key.position.1 }];
            for (index, &(format, offset)) in key.attrs.iter().enumerate() {
                if format != vk::Format::UNDEFINED {
                    list.push(vk::VertexInputAttributeDescription { location: 1 + index as u32, binding: 0, format, offset });
                }
            }
            list
        };
        let vertex = vk::PipelineVertexInputStateCreateInfo::default()
            .vertex_binding_descriptions(&bindings)
            .vertex_attribute_descriptions(&attributes);
        let assembly = vk::PipelineInputAssemblyStateCreateInfo::default().topology(key.topology);
        let viewport = vk::PipelineViewportStateCreateInfo::default().viewport_count(1).scissor_count(1);
        let raster = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .cull_mode(key.cull)
            .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
            .line_width(1.0);
        let sample_mask = [1u32];
        let multisample = vk::PipelineMultisampleStateCreateInfo::default()
            .rasterization_samples(vk::SampleCountFlags::TYPE_1)
            .sample_mask(&sample_mask);
        if let Err(error) = crate::startup_sv_pixel_binding::check_rasterization(
            std::slice::from_ref(&shaders.origin),
            multisample.rasterization_samples,
        ) {
            device.destroy_shader_module(fs, None);
            device.destroy_shader_module(vs, None);
            return Err(error);
        }
        let blends = [blend];
        let color_blend = vk::PipelineColorBlendStateCreateInfo::default()
            .attachments(&blends)
            .blend_constants(key.blend_constants.map(f32::from_bits));
        let dynamic = vk::PipelineDynamicStateCreateInfo::default()
            .dynamic_states(&[vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR]);
        let formats = [key.color];
        let (depth_format, stencil_format) = depth_aspects(key.depth);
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
            .layout(set.layout)
            .push_next(&mut rendering);
        let result = device.create_graphics_pipelines(sv_vkcore::pipeline_cache::handle(&device), &[info], None);
        device.destroy_shader_module(fs, None);
        device.destroy_shader_module(vs, None);
        match result {
            Ok(p) => set.pipeline = p[0],
            Err((partial, e)) => {
                for p in partial {
                    device.destroy_pipeline(p, None);
                }
                return Err(e).context("create menu pipeline");
            }
        }
    }
    Ok(set)
}

/// Engine-table values that fully determine one menu pipeline. The provider
/// builds this from the live draw context; a render-configuration producer
/// (interner time) can build the same from the interned tuple and call
/// [`prebuild_pipeline`], so the first draw finds the pipeline already built.
#[derive(Clone, Copy)]
pub(crate) struct PrebuildSpec {
    pub kind: Kind,
    pub color: vk::Format,
    pub depth: vk::Format,
    /// Colour record bytes 4..12 (slot 0 recipe) and the context write mask nibble.
    pub blend_slot: [u8; 8],
    pub write_mask: u8,
    pub depth_key: [u8; 24],
    pub raster_key: [u8; 16],
    /// Engine primitive code (5 strip, 4 list).
    pub primitive: u8,
    /// Engine vertex declaration record address (`ids.recipe`, `0252B590`).
    pub recipe: usize,
    /// PE image base (the record's vtable is image-relative).
    pub image: usize,
    /// Bound stream-0 stride (`ctx+123C8` low bits = batch `VertexFormat.Size`).
    pub stride: u32,
    pub blend_constants: [u32; 4],
    pub stencil_reference: u32,
}

/// The single derivation of a menu `PipelineKey` and its fixed-function state.
///
/// # Safety
/// `spec.recipe` must be a live engine declaration record (`0252B590`).
unsafe fn key_from_spec(
    spec: &PrebuildSpec,
) -> Result<(PipelineKey, vk::PipelineColorBlendAttachmentState, vk::PipelineDepthStencilStateCreateInfo<'static>)> {
    let kind = spec.kind;
    let blend = blend_state(spec.blend_slot, spec.write_mask)?;
    let depth = depth_stencil_state(spec.depth_key, spec.depth, spec.stencil_reference)?;
    let cull = raster_cull(spec.raster_key)?;
    // ctx+121D0 is the 0252B590 declaration record (startup_menu_vertex_decl.rs).
    let declaration = unsafe { vertex_decl::read_declaration(spec.image, spec.recipe)? };
    let stride = spec.stride;
    ensure!(kind != Kind::Im || stride == 24, "im stream stride {stride}, expected 24");
    let inputs = vertex_decl::vertex_inputs(kind_inputs(kind)?, &declaration, stride)
        .with_context(|| format!("{kind:?} vertex input"))?;
    let mut attrs = [(vk::Format::UNDEFINED, 0); 2];
    let mut position = None;
    for input in &inputs {
        match input.location {
            0 => position = Some((input.format, input.offset)),
            l @ 1..=2 => attrs[l as usize - 1] = (input.format, input.offset),
            l => bail!("{kind:?} has no vertex location {l}"),
        }
    }
    let position = position.context("menu pass without a position input")?;
    // Formats the specialized lowerings were written for (VS desc fmt 0x10 /
    // 0x1C; im 0x06 / 0x1C); anything else is a new contract.
    let want_position = if kind == Kind::Im { vk::Format::R32G32B32_SFLOAT } else { vk::Format::R32G32_SFLOAT };
    ensure!(position.0 == want_position, "{kind:?} position format {:?}, lowered for {want_position:?}", position.0);
    ensure!(
        attrs.iter().all(|&(f, _)| f == vk::Format::UNDEFINED || f == vk::Format::R8G8B8A8_UNORM),
        "{kind:?} colour/factor formats {attrs:?}, lowered for R8G8B8A8_UNORM"
    );
    let topology = topology(spec.primitive, kind)?;
    ensure!(kind != Kind::Im || topology == vk::PrimitiveTopology::TRIANGLE_STRIP, "im rectangle is a strip");
    let key = PipelineKey {
        kind,
        color: spec.color,
        depth: spec.depth,
        blend: (spec.blend_slot, spec.write_mask),
        depth_stencil: spec.depth_key,
        cull,
        topology,
        stride,
        position,
        blend_constants: spec.blend_constants,
        stencil_reference: spec.stencil_reference,
        attrs,
    };
    Ok((key, blend, depth))
}

/// Cached pipeline for `key`: build once (lowering was done at registration).
fn ensure_pipeline(
    state: &mut State,
    device: &Device,
    kind: Kind,
    key: &PipelineKey,
    blend: vk::PipelineColorBlendAttachmentState,
    depth: &vk::PipelineDepthStencilStateCreateInfo<'_>,
) -> Result<Arc<PipelineSet>> {
    if let Some(set) = state.pipelines.get(key) {
        return Ok(set.clone());
    }
    let shaders = state.shaders.get(&kind).context("menu shader kind was not prepared")?
        .as_ref().map_err(|reason| anyhow::anyhow!("{kind:?} shader prelowering failed: {reason}"))?;
    let set = Arc::new(build_pipeline(device, kind, key, shaders, blend, depth)?);
    // Witness line: the live key space the prebuild must cover (c8 / w1 parse this).
    eprintln!(
        "[menu-providers] pipeline created kind={kind:?} color={:?} depth={:?} blend={:02x?}/{:#x} cull={:?} topo={:?} stride={} position={:?} stencil_ref={}",
        key.color, key.depth, key.blend.0, key.blend.1, key.cull, key.topology, key.stride, key.position, key.stencil_reference
    );
    state.pipelines.insert(key.clone(), set.clone());
    Ok(set)
}

/// Build the pipeline for `spec` ahead of its first draw. Idempotent; refuses the
/// same unsupported states the provider would.
///
/// # Safety
/// `spec.recipe` must be a live interned recipe record; `device` the draw device.
pub(crate) unsafe fn prebuild_pipeline(device: &Device, spec: &PrebuildSpec) -> Result<()> {
    let (key, blend, depth) = unsafe { key_from_spec(spec)? };
    let mut guard = STATE.lock().ok().context("menu provider lock poisoned")?;
    let state = guard.as_mut().context("menu providers are not registered")?;
    ensure_pipeline(state, device, spec.kind, &key, blend, &depth).map(drop)
}

fn f32_bytes(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

const TEX_EFFECT: &str = "scaleform_shaders_base";
/// SF_TexTG's own sv-shader owner. Its generic `MENU_PASSES` row stays refused:
/// this route serves the global sampler array only as one draw-uniform,
/// published slot (receipt from the op-10 scalar copy), not the stock bank.
struct TexturedSvRoute {
    route: SvRoute<PipelineKey>,
    /// r56-a6: the pass the draw claim proves (`bound_pass_is(effect, ordinals[1], 0, pass)`).
    claimed: crate::startup_menu_sv_routes::PassIdentity,
    pass_ordinal: usize,
    reported_fallback: bool,
}

impl TexturedSvRoute {
    fn prepare(readiness: &EffectReadiness, selector: usize) -> Result<Self> {
        use crate::startup_menu_sv_routes::{PassIdentity, admit};
        let pass = crate::startup_ui_material::verified_texture_pass(readiness)?;
        ensure!(selector == 0 && pass.ordinal == 0, "SF_TexTG is not the audited selector/pass 0/0");
        // Lowered for the technique *name*; admitted against the claim's own ordinal source,
        // and the verified pass record must be that same identity (stages, code and links).
        let lowered = PassIdentity::mounted(readiness, TEX_EFFECT, "SF_TexTG", 0)?;
        let claimed = PassIdentity::of_ordinal(readiness, TEX_EFFECT, selector, 0)?;
        admit(&lowered, &claimed)?;
        admit(&lowered, &PassIdentity::of_stages(readiness, TEX_EFFECT, selector, 0, &pass.stages)?)?;
        let vertex = crate::startup_ui_material::lower_texture_vertex_for_binder(readiness)?;
        let route = SvRoute::scaleform_textured(readiness, lowered, vertex)?;
        Ok(Self { route, claimed, pass_ordinal: pass.ordinal, reported_fallback: false })
    }

    fn pipeline(
        &mut self, readiness: &EffectReadiness, request: &PipelineRequest<'_>, device: &Device,
        key: &PipelineKey, blend: vk::PipelineColorBlendAttachmentState,
        depth: &vk::PipelineDepthStencilStateCreateInfo<'_>, viewport: vk::Viewport,
        scissor: vk::Rect2D, receipt: crate::startup_sf_publish::SamplerDraw, draw: &SfDraw,
    ) -> Result<NativePipeline> {
        use crate::startup_sf_publish::SAMPLER_DWORD;
        if crate::startup_config_bind::pass_is_native(request.image, request.pass) {
            let (effect, mounted, effect_ordinal, pass_ordinal) =
                crate::startup_output::startup_row180_passtables::native_pass_identity(request.image, request.pass)
                    .context("SF_TexTG request has no native pass owner")?;
            ensure!(effect == TEX_EFFECT && pass_ordinal == self.pass_ordinal
                && readiness.effect(TEX_EFFECT).is_some_and(|e| e.ordinal == effect_ordinal)
                && std::ptr::eq(readiness.catalog(), mounted.catalog()),
                "SF_TexTG native pass belongs to a different mounted effect or pass");
        }

        // The audited PS 87 takes its sole S# index from s4 (+08/+18).
        // Check the actual reflected join, not just the presence of that ordinal.
        let mut plan = unsafe { binder::plan_request(request, &self.route.stages)? };
        plan.set_draw_uniform_sampler(SAMPLER_DWORD, receipt.id, receipt.expected)?;
        let mut slots = plan.bindings.iter().filter_map(|b| b.slot.map(|slot| (slot, b.ty)));
        let image = match (slots.next(), slots.next()) {
            (Some((slot, vk::DescriptorType::SAMPLED_IMAGE)), None) if slot.table == Table::B => slot,
            _ => bail!("SF_TexTG binder does not read exactly its B image"),
        };
        ensure!(request.slots.iter().any(|(slot, view)| *slot == image && matches!(view,
            SlotView::Native(NativeBinding::Image { role: chokes::ImageRole::Sampled, .. }))),
            "SF_TexTG binder lacks the native sampled image");
        let mut rows = [0; 64];
        for (out, value) in rows.chunks_exact_mut(4).zip(draw.position.as_flattened().iter().chain(draw.uv.as_flattened())) {
            out.copy_from_slice(&value.to_le_bytes());
        }
        plan.set_ui_vertex_rows(rows)?;
        let bindings = [vk::VertexInputBindingDescription { binding: 0, stride: key.stride, input_rate: vk::VertexInputRate::VERTEX }];
        let attributes = [vk::VertexInputAttributeDescription {
            location: 0, binding: 0, format: key.position.0, offset: key.position.1,
        }];
        let blends = [blend];
        let formats = [key.color];
        let (depth_format, stencil_format) = depth_aspects(key.depth);
        let fixed = FixedGraphics {
            vertex_bindings: &bindings, vertex_attributes: &attributes, topology: key.topology,
            raster: FixedGraphics::fill(key.cull, vk::FrontFace::COUNTER_CLOCKWISE), blend: &blends,
            blend_constants: key.blend_constants.map(f32::from_bits), depth,
            color_formats: &formats, depth_format, stencil_format, samples: vk::SampleCountFlags::TYPE_1,
            overestimate: false,
        };
        let vertices = unsafe { stream_zero(request.image, request.ctx, key.stride)? };
        self.route.finish_pipeline(device, &self.claimed, key, &fixed, viewport, scissor, vec![(0, vertices)], plan,
            |stage, dword| (stage == vk::ShaderStageFlags::FRAGMENT && dword == SAMPLER_DWORD).then_some(receipt.id))
    }
}

/// The registered provider: claims the three menu passes, declines everything else.
fn menu_provider(request: &PipelineRequest<'_>, device: &Device) -> Result<Option<NativePipeline>> {
    let mut guard = STATE.lock().ok().context("menu provider lock poisoned")?;
    let Some(state) = guard.as_mut() else { return Ok(None) };
    let Some(kind) = claim(state, request) else { return Ok(None) };
    ensure!(request.color_formats.len() == 1 && request.color_formats[0] != vk::Format::UNDEFINED, "{kind:?} exports one colour attachment, request has {:?}", request.color_formats);
    ensure!(request.image != 0 && request.ctx != 0, "menu provider without a context");
    let ids = unsafe { engine_ids(request.ctx) };
    ensure!((ids.color as usize) < POOL_IDS && (ids.depth as usize) < POOL_IDS && (ids.raster as usize) < POOL_IDS, "state id outside the interner pools {:?}", (ids.color, ids.depth, ids.raster));
    let at = |va: usize| request.image + PE_SHIFT + va;
    let color_key: [u8; 0x44] = unsafe { rd(at(COLOR_TABLE) + ids.color as usize * COLOR_RECORD) };
    let depth_key: [u8; 24] = unsafe { rd(at(DEPTH_TABLE) + ids.depth as usize * DEPTH_RECORD) };
    let raster_key: [u8; 16] = unsafe { rd(at(RASTER_TABLE) + ids.raster as usize * RASTER_RECORD) };
    // Slot 0 unless the independent-blend flag (key byte 1) selects another target; target 0 is slot 0 either way.
    let slot: [u8; 8] = color_key[4..12].try_into().unwrap();
    let write_mask = (unsafe { rd::<u64>(request.ctx + CTX_WRITE_MASK) } & 0xF) as u8;
    let stencil_reference = unsafe { rd::<u32>(request.ctx + CTX_STENCIL_REF) };
    let blend_constants: [u32; 4] = unsafe { rd(request.ctx + CTX_BLEND_CONSTANTS) };
    let spec = PrebuildSpec {
        kind,
        color: request.color_formats[0],
        depth: request.depth_format,
        blend_slot: slot,
        write_mask,
        depth_key,
        raster_key,
        primitive: request.primitive,
        recipe: ids.recipe,
        image: request.image,
        stride: (unsafe { rd::<u64>(request.ctx + CTX_STREAM_WORDS) } & 0x3FFF) as u32,
        blend_constants,
        stencil_reference,
    };
    let key_result = unsafe { key_from_spec(&spec) };
    let (key, blend, depth) = match kind.variant() {
        None => key_result?,
        Some(index) => key_result.with_context(|| {
            let selector = crate::startup_ui_material::MENU_TECHNIQUES[index].selector;
            format!(
                "Scaleform variant {selector:#x} ctx={:#x} recipe={:#x} slots={:?} typed_inputs_published={}",
                request.ctx, ids.recipe, request.slots, state.variant_constants.contains_key(&request.ctx),
            )
        })?,
    };
    let (viewport, scissor) = unsafe { ctx_rectangles(request.ctx, request.extent)? };
    // ---- slot mapping and constants
    let mut slots: Vec<(SlotKey, SlotTarget)> = Vec::new();
    let mut push: Vec<(vk::ShaderStageFlags, u32, Vec<u8>)> = Vec::new();
    let mut leases: Vec<Lease> = Vec::new();
    match kind {
        Kind::Im => {
            let mut a = None;
            let mut f = None;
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
            push.push((vk::ShaderStageFlags::VERTEX, 0, block));
        }
        Kind::SfVertex | Kind::SfBatch | Kind::SfDither => {
            let (mapped, constants, held) = variant_inputs(state, kind, request, &key)?;
            slots = mapped;
            push = constants;
            leases = held;
        }
        Kind::SfSolid | Kind::SfTex => {
            let draw = state
                .constants
                .remove(&request.ctx)
                .context("no typed Scaleform constants published for this draw (UI producer must call publish_sf_draw)")?;
            let receipt = (kind == Kind::SfTex).then(|| crate::startup_sf_publish::take_sampler_draw(request))
                .flatten().filter(|receipt| {
                    // This is the draw's HAL, not the last globally stored HAL or an explicit fixture override.
                    let effects = unsafe { rd::<usize>(receipt.hal + HAL_EFFECTS) };
                    effects != 0 && unsafe { rd::<usize>(receipt.hal + 0x9BA0) == request.ctx
                        && rd::<usize>(effects + 8 * SF_TEX_ROW) == receipt.effect
                        && draws::bound_pass_is(receipt.effect, state.ordinals[1], 0, request.pass) }
                });
            if let (Some(route), Some(receipt)) = (&mut state.textured_sv, receipt) {
                match route.pipeline(&state.readiness, request, device, &key, blend, &depth,
                    viewport, scissor, receipt, &draw) {
                    Ok(mut pipeline) => {
                        pipeline.lease = Arc::new((pipeline.lease, draw.lease));
                        return Ok(Some(pipeline));
                    }
                    Err(error) if !route.reported_fallback => {
                        route.reported_fallback = true;
                        eprintln!("[menu-providers] SF_TexTG keeping hand route: {error:#}");
                    }
                    Err(_) => {}
                }
            }
            // The hand fragment needs no descriptor indexing. Prefer that same
            // published native slot here, retaining the existing authored fallback
            // only if the typed publication cannot be used.
            let sampler = receipt.and_then(|s| {
                let (_, caps) = binder::sampler_device(device).ok()?;
                crate::startup_state_registry::sampler_for_published_slot(device, &caps, request.image, s.id, &s.expected).ok()
            }).unwrap_or(draw.sampler);
            let mut sampled = 0;
            for (key, view) in request.slots {
                let target = match (kind, key.table) {
                    (_, Table::F) => SlotTarget::Unused,
                    (Kind::SfTex, Table::B) if matches!(view, SlotView::Native(NativeBinding::Image { .. })) => {
                        sampled += 1;
                        ensure!(sampler != vk::Sampler::null(), "Scaleform textured draw without its effective sampler");
                        SlotTarget::Descriptor {
                            set: 0,
                            binding: 0,
                            ty: vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                            sampler,
                            shader_offset_ok: false,
                        }
                    }
                    _ => bail!("unexpected {kind:?} slot {key:?} / {view:?}"),
                };
                slots.push((*key, target));
            }
            ensure!((kind == Kind::SfTex) == (sampled == 1), "{kind:?} bound {sampled} sampled images");
            leases.push(draw.lease.clone());
            if kind == Kind::SfSolid {
                push.push((vk::ShaderStageFlags::VERTEX, 0, f32_bytes(&draw.position.as_flattened())));
                push.push((vk::ShaderStageFlags::FRAGMENT, 32, f32_bytes(&draw.rgba)));
            } else {
                let mut block = f32_bytes(draw.position.as_flattened());
                block.extend(f32_bytes(draw.uv.as_flattened()));
                push.push((vk::ShaderStageFlags::VERTEX, 0, block));
            }
        }
    }
    if let Some(route) = state.sv_routes.get_mut(&kind) {
        let (route, claimed) = route.as_mut().map_err(|error| anyhow::anyhow!("{kind:?} sv-shader: {error}"))?;
        // Preserve the typed producer checks above. In particular the table
        // checked by check_batch_rows must be the one the generated VS reads.
        let plan = unsafe { binder::plan_request(request, &route.stages)? };
        plan.require_complete()?;
        if kind == Kind::SfBatch {
            let validated = slots.iter().find(|(_, target)| matches!(target, SlotTarget::Descriptor { .. }))
                .map(|(slot, _)| *slot);
            let read: Vec<_> = plan.bindings.iter().filter_map(|binding| binding.slot).collect();
            ensure!(validated.is_some_and(|slot| read == [slot]),
                "binder batch row table {read:?} differs from validated {validated:?}");
        }
        let vs = route.stages.iter().find(|stage| stage.flags == vk::ShaderStageFlags::VERTEX)
            .context("menu route has no vertex stage")?;
        let id = crate::startup_effect_readiness::StageId { family: vs.lowered.key.family, ordinal: vs.lowered.key.ordinal };
        let effect = match kind {
            Kind::SfSolid => "scaleform_shaders_base_text",
            Kind::SfVertex => "scaleform_shaders_base",
            Kind::SfBatch => "scaleform_shaders_base2",
            Kind::Im => "im",
            _ => bail!("no binder pass recipe for {kind:?}"),
        };
        let pass = crate::startup_sv_pixel_binding::pass_of(&state.readiness, effect, id)?;
        let declaration = unsafe { vertex_decl::read_declaration(request.image, ids.recipe)? };
        let bindings = [vk::VertexInputBindingDescription { binding: 0, stride: key.stride, input_rate: vk::VertexInputRate::VERTEX }];
        let attributes: Vec<_> = if vs.lowered.vertex_fetches.is_empty() {
            [(0, key.position), (1, key.attrs[0]), (2, key.attrs[1])].into_iter()
                .filter(|(_, (format, _))| *format != vk::Format::UNDEFINED)
                .map(|(location, (format, offset))| vk::VertexInputAttributeDescription { location, binding: 0, format, offset })
                .collect()
        } else {
            crate::startup_reader_pipelines::authored_vertex_inputs(&state.readiness, pass, &vs.lowered,
                declaration.flags, &declaration.words, &[key.stride])?.into_iter()
                .map(|a| vk::VertexInputAttributeDescription { location: a.location, binding: a.binding, format: a.format, offset: a.offset })
                .collect()
        };
        let blends = [blend];
        let formats = [key.color];
        let (depth_format, stencil_format) = depth_aspects(key.depth);
        let fixed = FixedGraphics {
            vertex_bindings: &bindings,
            vertex_attributes: &attributes,
            topology: key.topology,
            raster: FixedGraphics::fill(key.cull, vk::FrontFace::COUNTER_CLOCKWISE),
            blend: &blends,
            blend_constants: key.blend_constants.map(f32::from_bits),
            depth: &depth,
            color_formats: &formats,
            depth_format,
            stencil_format,
            samples: vk::SampleCountFlags::TYPE_1,
            overestimate: false,
        };
        let vertices = unsafe { stream_zero(request.image, request.ctx, key.stride)? };
        let mut pipeline = route.finish_pipeline(device, claimed, &key, &fixed, viewport, scissor,
            vec![(0, vertices)], plan, |_, _| None).with_context(|| format!("{kind:?} sv-shader route"))?;
        pipeline.lease = Arc::new((pipeline.lease, leases));
        return Ok(Some(pipeline));
    }
    let set = ensure_pipeline(state, device, kind, &key, blend, &depth)?;
    let vertices = unsafe { stream_zero(request.image, request.ctx, key.stride)? };
    let lease: Lease = Arc::new((set.clone(), leases));
    Ok(Some(NativePipeline {
        pipeline: set.pipeline,
        layout: set.layout,
        set_layouts: if set.set_layout == vk::DescriptorSetLayout::null() { Vec::new() } else { vec![set.set_layout] },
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

/// Draw call sanity shared with fixtures: the lowered strip/list draws only.
pub(crate) fn describe(call: DrawCall) -> &'static str {
    match call {
        DrawCall::Indexed { .. } => "indexed",
        DrawCall::Auto { .. } => "auto",
    }
}

pub(crate) fn clear_sf_draw(ctx: usize) -> Result<()> {
    with_state(|s| {
        s.constants.remove(&ctx);
        s.variant_constants.remove(&ctx);
        Ok(())
    })
}

/// Typed inputs for the next `0x1005`/`0x100e`/`0x40006` draw on `ctx`.
pub(crate) fn publish_variant_draw(ctx: usize, draw: VariantDraw) -> Result<()> {
    with_state(|s| {
        s.variant_constants.insert(ctx, draw);
        Ok(())
    })
}

pub(crate) unsafe fn scaleform_draw_matches(hal: usize, kind: Kind, pass: usize) -> Result<bool> {
    with_state(|s| {
        let effects = unsafe { rd::<usize>(hal + HAL_EFFECTS) };
        let (row, ordinal) = match kind {
            Kind::SfSolid => (SF_SOLID_ROW, s.ordinals[0]),
            Kind::SfTex => (SF_TEX_ROW, s.ordinals[1]),
            Kind::Im => return Ok(false),
            Kind::SfVertex | Kind::SfBatch | Kind::SfDither => {
                let tech = &crate::startup_ui_material::MENU_TECHNIQUES[kind.variant().unwrap()];
                (usize::from(tech.hal_effect_row), tech.ordinal)
            }
        };
        Ok(effects != 0 && unsafe {
            draws::bound_pass_is(rd::<usize>(effects + 8 * row), ordinal, 0, pass)
        })
    })
}
