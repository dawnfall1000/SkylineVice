//! Native job owner of DrawRetailDirectIndexAuto (0001F280). The caller's
//! engine binds remain in the state block; only the command encoding is replaced.

use std::collections::{HashMap, hash_map::DefaultHasher};
use std::hash::{Hash, Hasher};
use std::sync::{Arc, LazyLock, Mutex, atomic::{AtomicU64, Ordering}};

use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};
use sv_prim::startup_resource_access::{Sink, declare};

use crate::native_mainview::services;
use crate::sched::startup_instance_culling::{ProxyArguments, ProxyCommand};
use crate::startup_effect_readiness::{EffectReadiness, PassStages};
use crate::startup_native_pass_slots::{engine_semantic_id, native_pass_link};
use crate::startup_reader_chokes::{self as chokes, NativeBinding, Targets};
use crate::startup_reader_draws::{self as draws, Classified, DrawCall, NativePipeline, PipelineRequest, SlotTarget, SlotView, Table};
use crate::startup_reader_pipelines::{self as state, InternerState};
use crate::startup_output::startup_row180_passtables::native_pass_identity;
use crate::startup_sv_pixel_binding::binder::{self, BindPlan, FixedGraphics, PassUserData, SvPipeline};
use crate::vk_device::{self, EnabledShaderFeatures};

use super::draw_ops::GeomOp;
use super::inline_vertex;
use super::mesh_draw::{self, MeshPass, MeshletHeader};
use super::title_mem::{ImageMemory, TitleMemory};
use super::vk_record::{self, OpResources};

#[path = "mesh_prewarm.rs"]
pub(crate) mod mesh_prewarm;
#[path = "mesh_samplers.rs"]
pub(super) mod mesh_samplers;
#[path = "mesh_frame_row.rs"]
pub(crate) mod mesh_frame_row;
#[path = "mesh_shared_buffer.rs"]
mod mesh_shared_buffer;
pub(crate) use mesh_shared_buffer::{resolve_bound_temporal, resolve_classifier_grid, resolve_tiled_grid};
#[path = "mesh_shared_texture.rs"]
mod mesh_shared_texture;
pub(crate) use mesh_shared_texture::publish_top_down_frame;
pub(crate) use mesh_shared_texture::{tiled_direct_image, tiled_volume};
pub(super) use mesh_shared_texture::{ShadowPair, resolve as shared_sampled_image};
pub(super) use mesh_shared_texture::resolve_bound as selected_sampled_image;
#[path = "mesh_ripple.rs"]
mod mesh_ripple;
#[path = "four_layer.rs"]
mod four_layer;
#[path = "four_layer_terrain.rs"]
mod four_layer_terrain;
#[path = "terrain_feedback_view.rs"]
mod terrain_feedback_view;
#[path = "model_material.rs"]
pub(crate) mod model_material;
#[path = "caster_push.rs"]
pub(super) mod caster_push;
#[path = "proxy_bank.rs"]
pub(super) mod proxy_bank;
#[path = "proxy_primary.rs"]
pub(super) mod proxy_primary;
#[path = "proxy_contract.rs"]
pub(super) mod proxy_contract;
#[cfg(test)]
#[path = "proxy_census.rs"]
mod proxy_census;
#[cfg(test)]
#[path = "model_census.rs"]
mod model_census;
#[cfg(test)]
#[path = "direct_census.rs"]
mod direct_census;

/// A mesh draw input with no native owner (an unresolved read slot or selector), found
/// before the draw records any command: the caller omits the draw by name and continues.
#[derive(Debug)]
pub(crate) struct DrawInputOmission(pub String);

impl std::fmt::Display for DrawInputOmission {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for DrawInputOmission {}

pub(crate) fn is_input_omission(error: &anyhow::Error) -> bool {
    error.chain().any(|cause| cause.is::<DrawInputOmission>())
}

// The job overlay may select an inline exposure record while the block is empty.
// Only the selected publication can prove the current 0091E330 row and its lease.
fn failed_temporal_input(
    key: draws::SlotKey,
    record: Option<usize>,
    model_or_proxy: bool,
    read_only_storage: impl FnOnce() -> bool,
    resolve: impl FnOnce(usize) -> Result<Option<NativeBinding>>,
) -> Result<Option<(usize, NativeBinding)>> {
    let Some(record) = record else { return Ok(None) };
    if !model_or_proxy || key.table != Table::A || !read_only_storage() {
        return Ok(None);
    }
    Ok(resolve(record)?.map(|binding| (record, binding)))
}

const HANDLED: u32 = 1; // attach_ps5_menu_emitters: return to the original caller.
const CTX_WORK: usize = 0x12124;
const TABLE_A: usize = 0x40;
const TECHNIQUE_TLS_OFFSET: usize = 2372; // E7: 002EBB00 selects effect+0xC68 with fs:-2372.
static MESHLET_SEMANTIC: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("VisibilityBufferSemanticCell2"));
static SKIPPED: AtomicU64 = AtomicU64::new(0);

#[derive(Default)]
struct PassLabel {
    handle: usize,
    effect: Option<&'static str>,
    technique: Option<usize>,
    pass: Option<usize>,
    stage: Option<(u8, u32, u64)>,
}

fn skip(label: &PassLabel, reason: &str) {
    SKIPPED.fetch_add(1, Ordering::Relaxed);
    let mut key = DefaultHasher::new();
    (label.handle, label.effect, label.technique, label.pass, reason).hash(&mut key);
    sv_core::startup_guard_log::observe_once("native-mesh-direct-auto-skip", key.finish(), || {
        format!("0001F280 mesh draw skipped: effect={} technique={:?} pass={:?} handle={:#x}: {reason}",
            label.effect.unwrap_or("<unregistered>"), label.technique, label.pass, label.handle)
    });
}

/// Host draw-enable decision for the thread render state block (registered with
/// `startup_reader_draws::register_draw_enable`; the arena calls [`register_draw_enable`] once).
/// Pure identity: the pass is matched by address in the passtables owner and never dereferenced
/// (a native `PassHandle` is 16 bytes; `+0x188` does not exist).
fn pass_draw_enabled(image: usize, pass: usize) -> Option<bool> {
    let (name, ready, effect, ordinal) = native_pass_identity(image, pass)?;
    let entry = ready.effect(name)?;
    if entry.ordinal != effect {
        return None;
    }
    let found = entry.passes.iter().find(|p| p.ordinal == ordinal)?;
    Some(stages_draw(&found.stages))
}

fn stages_draw(stages: &PassStages) -> bool {
    matches!(stages, PassStages::Graphics { .. })
}

/// Registers [`pass_draw_enabled`] as the block-scope draw-enable decision of classic draws.
/// Idempotent; to be called from the arena's registration (outside this file's ownership).
pub(crate) fn register_draw_enable() {
    draws::register_draw_enable(pass_draw_enabled);
}

/// 0009B250's inline producer must propagate failures to its own continuation.
pub(super) fn record_model(
    image: usize, ctx: usize, count: u32, work: Option<&super::model_work::ModelWork>,
    payload: Option<&super::material_bind::ModelPayload>,
    bins: Option<super::model_pass::Bins>,
) -> Result<()> {
    let mut label = PassLabel::default();
    ensure!(sv_frame::thread_render_state::current() == Some(ctx), "model mesh recording block");
    // SAFETY: active thread owns the block. The title marks work before the draw.
    unsafe {
        ((ctx + CTX_WORK) as *mut u8).write(1);
        label.handle = rd(ctx + draws::CTX_PASS);
    }
    record(image, ctx, count, &mut label, None, work, payload, bins)
        .with_context(|| {
            let material = payload
                .map(|payload| model_material::diagnostic(image, payload)).unwrap_or_default();
            format!("model mesh effect={:?} pass={:?} count={count} {material}", label.effect, label.pass)
        })
}

pub(crate) fn draw_direct_index_auto(image: usize, ctx: usize, count: u32) -> u32 {
    let mut label = PassLabel::default();
    // Fail closed on this arm even on panic: the stock command encoder cannot run on the block.
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<()> {
        ensure!(sv_frame::thread_render_state::current() == Some(ctx), "block is not installed on this thread");
        // SAFETY: this is the current thread's live state block. Preserve only the stock work byte.
        unsafe {
            ((ctx + CTX_WORK) as *mut u8).write(1);
            label.handle = rd(ctx + draws::CTX_PASS);
        }
        record(image, ctx, count, &mut label, None, None, None, None)
    }));
    match result {
        Ok(Ok(())) => {}
        Ok(Err(err)) => skip(&label, &format!("{err:#}")),
        Err(_) => skip(&label, "native mesh route panicked"),
    }
    HANDLED
}

unsafe fn rd<T: Copy>(p: usize) -> T {
    unsafe { (p as *const T).read_unaligned() }
}

#[derive(Debug, PartialEq, Eq)]
enum PassKind { Unregistered, Classic, Mesh }

fn pass_kind(fast_launch: Option<bool>) -> PassKind {
    match fast_launch {
        None => PassKind::Unregistered,
        Some(false) => PassKind::Classic,
        Some(true) => PassKind::Mesh,
    }
}

impl PassKind {
    fn admit(self) -> Result<()> {
        match self {
            Self::Mesh => Ok(()),
            Self::Classic => bail!("classic vertex stage, not fast-launch NGG"),
            Self::Unregistered => bail!("bound pass is not registered with native passtables"),
        }
    }
}

fn meshlet_slot(word: u16) -> Result<(u16, usize)> {
    let slot = word >> 2;
    ensure!(word != 0 && slot < 0x800, "invalid meshlet table-A semantic {word:#06x}");
    Ok((slot, TABLE_A + 8 * usize::from(slot)))
}

// 01BC4174 queries this class-zero semantic. Native startup retains the
// lookup result while the guest ID cell at 0E63A808 may remain empty.
const INSTANCE_RECORDS: u32 = 0x63D6_79FF;

fn instance_field(key: draws::SlotKey, semantic: impl FnOnce() -> u16) -> bool {
    if key.table != Table::A { return false; }
    let word = semantic();
    word != 0 && word >> 2 == key.slot
}

// Proxy passes 18/19 read the same rotating root as model and depth. Its
// table-A field varies by pass, so match the current semantic's slot.
pub(crate) fn first_frame_slot(mem: &dyn TitleMemory, model: bool, proxy: bool) -> Result<Option<u16>> {
    if !model && !proxy { return Ok(None); }
    let first = mem.u16_at(mem.global(0x0C03_6A94))?;
    Ok((first != 0).then_some(first >> 2))
}

// 033126F8 and 03312712 publish the engine key buffer and its class A
// semantic 1BA19C0E. PS2208, PS3656/7 and PS4044/5 read offset 32 within
// each 36-byte element. Match the live ID independently of the pass field.
fn renderer_key_source(mem: &dyn TitleMemory, slot: u16) -> Result<Option<(usize, usize)>> {
    let id = mem.u16_at(mem.global(0x0BF0_FEE2))?;
    if id == 0 || id >> 2 != slot {
        return Ok(None);
    }
    let obj = mem.global_ptr(0x0BF0_FEE8)?;
    ensure!(obj != 0 && obj.checked_add(0x2f).is_some(), "invalid renderer key object {obj:#x}");
    let aux = mem.u64_at(obj + 0x28)? as usize;
    ensure!(aux != 0, "missing renderer key alias at {obj:#x}");
    Ok(Some((obj, aux)))
}

// 00924A0F..2C publishes E9DA8713 for both model and proxy readers.
// Reuse the CS624 snapshot in this recording. A stale receipt is an error
// and must never fall through to a fresh upload.
fn shared_frame_root<T>(
    mem: &dyn TitleMemory,
    slot: u16,
    model: bool,
    proxy: bool,
    first: impl FnOnce() -> Result<T>,
    extra: impl FnOnce() -> Result<Option<T>>,
    key: impl FnOnce(usize, usize) -> Result<T>,
) -> Result<Option<T>> {
    if !model && !proxy {
        return Ok(None);
    }
    if first_frame_slot(mem, model, proxy)? == Some(slot) {
        return first().map(Some);
    }
    if let Some(slice) = extra()? {
        return Ok(Some(slice));
    }
    renderer_key_source(mem, slot)?.map(|(obj, aux)| key(obj, aux)).transpose()
}

#[derive(Debug, PartialEq, Eq)]
enum RootStatus {
    Resolved,
    Absent,
    Error(String),
}

#[derive(Default)]
struct RootAttempts(Vec<(u16, RootStatus)>);

type SlotField = (Table, u16, u8, u16);

#[derive(Default)]
struct NullSlots {
    missing: Vec<SlotField>,
    resolved: Vec<SlotField>,
}

impl RootAttempts {
    // Keep only the outcome. The actual draw owns any successful slice and
    // receives the resolver's original error, including its context chain.
    fn record<T>(&mut self, slot: u16, result: Result<Option<T>>) -> Result<Option<T>> {
        let status = match &result {
            Ok(Some(_)) => RootStatus::Resolved,
            Ok(None) => RootStatus::Absent,
            Err(error) => RootStatus::Error(format!("{error:#}")),
        };
        if let Some((_, previous)) = self.0.iter_mut().find(|(s, _)| *s == slot) {
            *previous = status;
        } else {
            self.0.push((slot, status));
        }
        result
    }

    // build_draw stops on the first failure. Probe later roots only for the
    // diagnostic, with the same eligibility check and exact SlotKey lookup.
    // Multiple fields can read one root, but a plain descriptor sharing its
    // slot is still missing. Diagnostic slices are dropped immediately.
    fn inspect_null_slots<T>(
        &mut self,
        views: &[(draws::SlotKey, SlotView)],
        targets: &[(draws::SlotKey, SlotTarget)],
        mut resolve: impl FnMut(u16) -> Result<Option<T>>,
    ) -> NullSlots {
        let mut report = NullSlots::default();
        for (key, view) in views {
            if !matches!(view, SlotView::Null) { continue; }
            let Some((_, target)) = targets.iter().find(|(k, _)| k == key) else { continue };
            if *target == SlotTarget::Unused { continue; }
            let field = (key.table, key.slot, key.stage, key.dword);
            if key.table == Table::A && matches!(target, SlotTarget::ReadOnlyFrameRoot {
                ty: vk::DescriptorType::STORAGE_BUFFER | vk::DescriptorType::UNIFORM_BUFFER, ..
            }) {
                if !self.0.iter().any(|(s, _)| *s == key.slot) {
                    let _ = self.record(key.slot, resolve(key.slot));
                }
                if self.0.iter().any(|(s, status)| *s == key.slot && *status == RootStatus::Resolved) {
                    report.resolved.push(field);
                    continue;
                }
            }
            report.missing.push(field);
        }
        report
    }
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
struct Attachments {
    colors: Vec<vk::Format>,
    depth: vk::Format,
    stencil: vk::Format,
}

fn attachment_info(targets: &Targets) -> Result<(Attachments, vk::Extent2D, Vec<vk::Image>)> {
    let mut extent: Option<vk::Extent2D> = None;
    let mut layers = None;
    let mut images = Vec::new();
    let mut read = |b: &NativeBinding| -> Result<_> {
        let NativeBinding::Image { image, format, extent: e, range, .. } = b else { bail!("buffer attachment") };
        let mip = range.base_mip_level;
        ensure!(mip < 32, "invalid attachment mip {mip}");
        ensure!(layers.is_none_or(|n| n == range.layer_count), "mixed rendering attachment layer counts");
        layers = Some(range.layer_count);
        let w = (e.width >> mip).max(1);
        let h = (e.height >> mip).max(1);
        extent = Some(extent.map_or(vk::Extent2D { width: w, height: h }, |old| {
            vk::Extent2D { width: old.width.min(w), height: old.height.min(h) }
        }));
        images.push(*image);
        Ok((*format, range.aspect_mask))
    };
    let mut colors = Vec::new();
    for color in &targets.color {
        colors.push(match color {
            Some((_, b)) => read(b)?.0,
            None => vk::Format::UNDEFINED,
        });
    }
    while colors.last() == Some(&vk::Format::UNDEFINED) { colors.pop(); }
    let mut depth = vk::Format::UNDEFINED;
    let mut stencil = vk::Format::UNDEFINED;
    if let Some((_, b)) = &targets.depth {
        let (format, aspects) = read(b)?;
        if aspects.contains(vk::ImageAspectFlags::DEPTH) { depth = format; }
        if aspects.contains(vk::ImageAspectFlags::STENCIL) { stencil = format; }
    }
    Ok((Attachments { colors, depth, stencil }, extent.context("no bound native attachment")?, images))
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
struct ProgramKey {
    image: usize,
    device: vk::Device,
    readiness: usize,
    effect: usize,
    technique: usize,
    variation: usize,
    selection: mesh_draw::Selection,
    /// Bound non-Float views of the draw (empty: the default every prewarm lowers).
    comps: binder::CompSignature,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
struct PipelineKey {
    program: ProgramKey,
    state: InternerState,
    attach: Attachments,
    // Terrain tile and ripple counts vary between draws sharing a pass.
    // Descriptor counts, stage remaps and push offsets define the Vulkan layout.
    layout: binder::Signature,
}

pub(crate) struct Program {
    key: ProgramKey,
    // Keeps the readiness address in ProgramKey from being recycled.
    _ready: Arc<EffectReadiness>,
    pub(crate) pass: MeshPass,
    pub(super) bank_offsets: Option<(u32, u32)>,
    model_cull: Option<Arc<sv_shader::Lowered>>,
}

impl Program {
    /// Diagnostic identity (GPU breadcrumbs): effect/technique/variation/selection and the
    /// lowered stage keys of this mesh pass.
    pub(crate) fn describe(&self) -> String {
        format!(
            "effect={:#x} technique={:#x} variation={} selection={:?} stages=[{}]",
            self.key.effect,
            self.key.technique,
            self.key.variation,
            self.key.selection,
            self.pass.stages.iter().map(|s| format!("{:?}:{}", s.flags, s.lowered.key)).collect::<Vec<_>>().join(", ")
        )
    }
}

// Both the first lookup and cache hits return a reconstructed error. Preserve
// the draw policy before flattening the diagnostic and its context.
enum ProgramFailure {
    Omitted(String),
    Hard(String),
}

impl ProgramFailure {
    fn capture(error: anyhow::Error) -> Self {
        let message = format!("{error:#}");
        if is_input_omission(&error) {
            Self::Omitted(message)
        } else {
            Self::Hard(message)
        }
    }

    fn replay(&self) -> anyhow::Error {
        match self {
            Self::Omitted(message) => DrawInputOmission(message.clone()).into(),
            Self::Hard(message) => anyhow::anyhow!("{message}"),
        }
    }
}

#[derive(Default)]
struct Cache {
    billboard: HashMap<ProgramKey, Arc<billboard_cascade::Pair>>,
    prepared: HashMap<ProgramKey, (Arc<EffectReadiness>, MeshPass)>,
    // Negative results must pin the readiness identity just as successful programs do.
    programs: HashMap<ProgramKey, Result<Arc<Program>, (Arc<EffectReadiness>, ProgramFailure)>>,
    pipelines: HashMap<PipelineKey, Arc<SvPipeline>>,
}

static CACHE: LazyLock<Mutex<Cache>> = LazyLock::new(|| Mutex::new(Cache::default()));

pub(crate) fn retire_device() -> bool {
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let had_pipelines = !cache.pipelines.is_empty();
    *cache = Cache::default();
    had_pipelines
}

fn program(key: &ProgramKey, ready: &Arc<EffectReadiness>, entry: &crate::startup_effect_readiness::EffectReadinessEntry, enabled: EnabledShaderFeatures) -> Result<Arc<Program>> {
    let mut cache = CACHE.lock().ok().context("native mesh cache poisoned")?;
    let prepared = mesh_prewarm::take(&mut cache, key, ready);
    let program = cache.programs.entry(key.clone()).or_insert_with(|| {
        (|| -> Result<_> {
            let selected = entry.pass(key.technique, key.variation).context("missing mesh variation")?;
            let lower = || prepared.map_or_else(
                || mesh_draw::lower_mesh_variant_with(ready, &selected.stages, enabled, key.selection, &key.comps), Ok);
            let (pass, bank_offsets) = if key.selection == mesh_draw::Selection::Cleared {
                let offsets = proxy_contract::offsets(ready, entry, selected)?;
                let pass = lower()?;
                ensure!(pass.required_zero_user_bits.is_empty(), "cleared mesh was specialized for another selector");
                (pass, Some(offsets))
            } else if matches!(key.selection,mesh_draw::Selection::Proxy | mesh_draw::Selection::CasterList) {
                let offsets = proxy_contract::offsets(ready, entry, selected)?;
                let pass = lower()?;
                proxy_bank::indices(&pass.mesh().lowered, offsets)?;
                (pass, Some(offsets))
            } else {
                (lower()?, None)
            };
            let model_cull = if matches!(key.selection, mesh_draw::Selection::Model | mesh_draw::Selection::ModelBaseCube) {
                Some(Arc::new(crate::startup_meshlet_tessellation::lower_flush(key.image, 656, enabled)?))
            } else { None };
            Ok(Arc::new(Program { key: key.clone(), _ready: ready.clone(), pass, bank_offsets, model_cull }))
        })()
            .map_err(|why| (ready.clone(), ProgramFailure::capture(why)))
    });
    program.as_ref().map(Arc::clone).map_err(|(_, why)| why.replay())
}

#[path = "billboard_cascade.rs"]
pub(crate) mod billboard_cascade;

pub(super) fn wind_depth_stage(pass: usize) -> Option<(u32, u64)> {
    match pass {
        33 => Some((6680, 0x5169_2d65_7d10_28aa)),
        37 => Some((6682, 0xbfb6_5255_3ec2_3787)),
        _ => None,
    }
}

/// Resolve the same mounted variation and cache entry as a direct mesh draw.
/// No pass globals, renderer lock or active command buffer are needed here.
pub(crate) fn depth_program(
    device: vk::Device,
    enabled: EnabledShaderFeatures,
    plan: &super::world_material::MaterialPlan<Arc<EffectReadiness>>,
    selector: u8,
    relative: u32,
    caster: bool,
) -> Result<Arc<Program>> {
    let ready = &plan.readiness;
    let entry = ready.effect(plan.name).context("missing mounted depth effect")?;
    ensure!(entry.ordinal == plan.effect_ordinal, "depth effect ordinal changed");
    let pass = entry.pass(usize::from(selector), relative as usize).context("missing selected depth variation")?;
    ensure!(pass.ordinal == plan.pass_ordinal, "depth pass {} differs from selected {}", plan.pass_ordinal, pass.ordinal);
    let mut selection = mesh_draw::Selection::Direct;
    if caster && let PassStages::Graphics { vertex, fragment, .. } = &pass.stages {
        // 001AD5D0 array draws can select either integer list. The outer
        // bit 28 skips both, while bit 27 selects a list, never a direct ID.
        let input = sv_shader::fxdb::pass_stage_input(ready, &pass.stages, *vertex)?;
        if let Some(sel) = sv_shader::ngg::mesh_list_selector(&input)?
            && sel.mask == 1 << 28
            // VS6441 tests USER[10] at PC138 and reads the indexed
            // queue through USER[0]+20h at PC1F4 and PC22C.
            // VS6680 tests USER[10] at PC128 and loads the queue at PC1D4/20C.
            && (sel.user_dword == 8 || (sel.user_dword == 10
                && match (plan.name, pass.ordinal) {
                    ("trees_standard", 22) => vertex.ordinal == 6441
                        && sv_shader::fnv1a64(input.code) == 0x2fd6_8b68_42dc_074b,
                    ("trunk_wind", 33) => fragment.is_none() && vertex.family == 0
                        && wind_depth_stage(pass.ordinal) == Some((vertex.ordinal, sv_shader::fnv1a64(input.code))),
                    _ => false,
                }))
        {
            selection = mesh_draw::Selection::CasterList;
        }
    }
    let key = ProgramKey {
        image: plan.image,
        device,
        readiness: Arc::as_ptr(ready) as usize,
        effect: entry.ordinal,
        technique: usize::from(selector),
        variation: relative as usize,
        selection,
        comps: binder::CompSignature::default(),
    };
    program(&key, ready, entry, enabled)
}

/// The cached variant of `program` lowered for `comps` (first use lowers it).
fn component_variant(program: &Program, comps: binder::CompSignature, enabled: EnabledShaderFeatures) -> Result<Arc<Program>> {
    let ready = program._ready.clone();
    let entry = ready.effects().iter().find(|e| e.ordinal == program.key.effect)
        .context("component variant effect left the mounted readiness")?;
    let key = ProgramKey { comps, ..program.key.clone() };
    self::program(&key, &ready, entry, enabled)
}

/// Choose the program for the views `views` binds to `plan`: the default program when every view
/// matches it, otherwise its component variant with `plan` specialized to the variant's types.
/// The shared component check runs on the result; a mismatch refuses the draw by name.
fn component_program(
    enabled: EnabledShaderFeatures, program: &Program, plan: &BindPlan, views: &[binder::BoundView],
) -> Result<Option<(Arc<Program>, BindPlan)>> {
    let programs: Vec<_> = program.pass.stages.iter().map(|stage| stage.program()).collect();
    let comps = binder::component_signature(plan, &programs, views).context("mesh component signature")?;
    if comps.is_empty() || comps == program.key.comps {
        binder::check_components(plan, views).context("mesh bound views")?;
        return Ok(None);
    }
    let variant = component_variant(program, comps.clone(), enabled)
        .with_context(|| format!("mesh component variant {comps:?}"))?;
    let variant_programs: Vec<_> = variant.pass.stages.iter().map(|stage| stage.program()).collect();
    let mut plan = plan.clone();
    binder::specialize(&mut plan, &programs, &variant_programs)?;
    binder::check_components(&plan, views).context("mesh bound views")?;
    sv_core::startup_guard_log::observe_once("mesh component variant", program.key.effect as u64, || {
        format!("effect={} technique={} variation={} {:?} signature {comps:?}",
            program.key.effect, program.key.technique, program.key.variation, program.key.selection)
    });
    Ok(Some((variant, plan)))
}

pub(super) fn cascade_push(plan: &mut BindPlan, strides: &std::collections::BTreeMap<u32,u32>)
    -> Result<Vec<(vk::ShaderStageFlags,u32,Vec<u8>)>> {
    let stage = plan.stage(vk::ShaderStageFlags::MESH_EXT)?;
    let push = proxy_primary::pack(plan, 0, Some(0), |name, original| {
        let (_, binding) = stage.remap.iter().find(|(src,_)| *src == original)
            .context("missing cascade stride remap")?;
        strides.get(binding).copied().with_context(|| format!(
            "no stride for {name} binding {binding} slot {:?}, captured {strides:?}",
            plan.bindings.get(*binding as usize).and_then(|b| b.slot)))
    })?;
    proxy_primary::finish_push(plan, push)
}

pub(super) fn cascade_targets(views: &[(u64, NativeBinding)]) -> Result<Targets> {
    // 011F0577 binds only the selected +61B8 depth atlas. Its four vertical
    // bands share a single depth plane. The caller owns the clear and slice.
    if let [(id, depth)] = views {
        let NativeBinding::Image {
            role: chokes::ImageRole::Depth, format: vk::Format::D16_UNORM,
            image, view, extent, usage, range, dimensions: (1, 1), ..
        } = depth else { bail!("cascade caster requires a single D16 depth atlas") };
        ensure!(image != &vk::Image::null() && view != &vk::ImageView::null()
            && extent.width != 0 && extent.height != 0 && extent.depth == 1
            && usage.contains(vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT)
            && range.aspect_mask == vk::ImageAspectFlags::DEPTH
            && range.base_mip_level == 0 && range.level_count == 1
            && range.base_array_layer == 0 && range.layer_count == 1,
            "invalid cascade caster depth attachment {depth:?}");
        return Ok(Targets {
            color: std::array::from_fn(|_| None),
            depth: Some((*id as usize, depth.clone())),
        });
    }
    ensure!((2..=3).contains(&views.len()), "cascade attachment count {}", views.len());
    Ok(Targets {
        color: std::array::from_fn(|i| (i < 2).then(|| (views[i].0 as usize, views[i].1.clone()))),
        depth: views.get(2).map(|(id, b)| (*id as usize, b.clone())),
    })
}

pub(super) fn cascade_extent(targets: &Targets) -> Result<vk::Extent2D> {
    Ok(attachment_info(targets)?.1)
}

// A depth-only cascade cannot store stencil writes. With an unconditional
// stencil compare neither face can reject a fragment. Preserve the depth
// test and keep the original key on every stencil-capable attachment.
fn cascade_depth_key(mut key: [u8; 24], depth: vk::Format, stencil: vk::Format) -> [u8; 24] {
    if matches!(depth, vk::Format::D32_SFLOAT | vk::Format::D16_UNORM | vk::Format::X8_D24_UNORM_PACK32)
        && stencil == vk::Format::UNDEFINED && key[3] == 1 && key[14] == 0 && key[9] == 8
    {
        key[3] = 0;
    }
    key
}

/// Range 54 uses depth alone. MV-07 owns two colors and optional depth.
/// `writes` are the draw's resolved descriptors: their views select the component variant.
pub(super) fn cascade_pipeline(
    device: &Device, enabled: EnabledShaderFeatures, program: &Program,
    plan: &BindPlan, writes: &[draws::DescriptorWrite], state: InternerState, views: &[(u64, NativeBinding)],
) -> Result<Arc<SvPipeline>> {
    ensure!(program.key.device == device.handle(), "foreign cascade mesh program");
    let specialized = component_program(enabled, program, plan, &binder::bound_views(writes))?;
    let (program, plan) = match &specialized {
        Some((variant, plan)) => (&**variant, plan),
        None => (program, plan),
    };
    let targets = cascade_targets(views)?;
    let (attach, _, _) = attachment_info(&targets)?;
    let mut state = state;
    state.depth_key = cascade_depth_key(state.depth_key, attach.depth, attach.stencil);
    let key = PipelineKey { program: program.key.clone(), state, attach, layout: binder::signature(plan) };
    pipeline(device, enabled, key, &program.pass, plan)
}

/// Job 65 binds the combined depth/stencil view without colour attachments.
pub(super) fn depth_pipeline(
    device: &Device,
    enabled: EnabledShaderFeatures,
    program: &Program,
    plan: &BindPlan,
    writes: &[draws::DescriptorWrite],
    state: InternerState,
    format: vk::Format,
) -> Result<Arc<SvPipeline>> {
    ensure!(program.key.device == device.handle(), "depth mesh program belongs to another device");
    let specialized = component_program(enabled, program, plan, &binder::bound_views(writes))?;
    let (program, plan) = match &specialized {
        Some((variant, plan)) => (&**variant, plan),
        None => (program, plan),
    };
    ensure!(format == vk::Format::D32_SFLOAT_S8_UINT, "unsupported depth mesh format {format:?}");
    let key = PipelineKey {
        program: program.key.clone(),
        state,
        attach: Attachments { colors: vec![], depth: format, stencil: format },
        layout: binder::signature(plan),
    };
    pipeline(device, enabled, key, &program.pass, plan)
}

fn mesh_raster(device: &Device, key: [u8; 16]) -> Result<vk::PipelineRasterizationStateCreateInfo<'static>> {
    let raster = sv_prim::startup_state_registry::RasterState::from_key(&key)?;
    ensure!(key[0] == 3 && matches!(key[1], 1..=3) && key[2] <= 1 &&
        key[12] <= 1 && key[13..] == [1, 0, 0], "unsupported mesh raster key {key:02x?}");
    let info = raster.to_vk();
    ensure!(info.depth_bias_clamp.is_finite() && info.depth_bias_slope_factor.is_finite(),
        "nonfinite mesh depth bias");
    if raster.depth_clamp || info.depth_bias_clamp != 0.0 {
        let pool = crate::vk_device::lock_renderer_pool()?;
        let pool = pool.as_ref().context("missing mesh raster device")?;
        ensure!(pool.device.handle() == device.handle(), "mesh raster device changed");
        ensure!(!raster.depth_clamp || pool.core_features.depth_clamp != 0, "depthClamp unavailable");
        ensure!(info.depth_bias_clamp == 0.0 || pool.core_features.depth_bias_clamp != 0,
            "depthBiasClamp unavailable");
    }
    Ok(info)
}

fn pipeline(device: &Device, enabled: EnabledShaderFeatures, key: PipelineKey, pass: &MeshPass, plan: &BindPlan) -> Result<Arc<SvPipeline>> {
    build_cached(device, key, |fixed| {
        // SAFETY: the live device owns this mesh program and descriptor plan.
        unsafe { mesh_draw::build_pipeline(device, plan, pass, fixed, enabled) }
    })
}

fn build_cached(
    device: &Device, key: PipelineKey,
    build: impl FnOnce(&FixedGraphics<'_>) -> Result<SvPipeline>,
) -> Result<Arc<SvPipeline>> {
    {
        let cache = CACHE.lock().ok().context("native mesh cache poisoned")?;
        if let Some(pipeline) = cache.pipelines.get(&key) {
            return Ok(pipeline.clone());
        }
    }
    let state = &key.state;
    let attach = &key.attach;
    let blends = attach.colors.iter().enumerate().map(|(i, format)| {
        let slot = state.color_key[4 + 8 * i..12 + 8 * i].try_into().expect("eight-byte blend record");
        let mask = if *format == vk::Format::UNDEFINED { 0 } else { ((state.write_mask >> (4 * i)) & 0xF) as u8 };
        crate::startup_reader_pipelines::blend_state(slot, mask)
    }).collect::<Result<Vec<_>>>()?;
    let ds = crate::startup_reader_pipelines::depth_stencil_state(
        state.depth_key, if attach.depth != vk::Format::UNDEFINED { attach.depth } else { attach.stencil }, state.stencil_reference,
    )?;
    ensure!(!(ds.depth_test_enable != 0 || ds.depth_write_enable != 0) || attach.depth != vk::Format::UNDEFINED,
        "depth state without a depth aspect");
    ensure!(ds.stencil_test_enable == 0 || attach.stencil != vk::Format::UNDEFINED, "stencil state without a stencil aspect: depth={:?} key={:?}", attach.depth, state.depth_key);
    let fixed = FixedGraphics {
        vertex_bindings: &[], vertex_attributes: &[], topology: vk::PrimitiveTopology::TRIANGLE_LIST,
        raster: mesh_raster(device, state.raster_key)?,
        blend: &blends, blend_constants: state.blend_constants.map(f32::from_bits), depth: &ds,
        color_formats: &attach.colors, depth_format: attach.depth, stencil_format: attach.stencil,
        samples: vk::SampleCountFlags::TYPE_1,
        overestimate: false,
    };
    // Build without holding the route lock: the global sampler count can acquire the renderer pool.
    let built = Arc::new(build(&fixed)?);
    let mut cache = CACHE.lock().ok().context("native mesh cache poisoned")?;
    Ok(cache.pipelines.entry(key).or_insert(built).clone())
}

struct MeshletBinding {
    slot: u16,
    record: usize,
    root: usize,
    header: MeshletHeader,
    binding: NativeBinding,
}

/// Shared table-A identity for direct draws and job 65's placed meshlet views.
pub(crate) fn meshlet_location(mem: &dyn TitleMemory) -> Result<(u16, usize)> {
    meshlet_slot(mem.u16_at(mem.global(u32::try_from(*MESHLET_SEMANTIC)?))?)
}

fn meshlet_binding(image: usize, ctx: usize, mem: &ImageMemory) -> Result<MeshletBinding> {
    let (mesh_slot, offset) = meshlet_location(mem)?;
    let record = mem.u64_at(ctx + offset)? as usize;
    ensure!(record != 0, "meshlet table-A slot {mesh_slot} is null");
    // The slot holds the aux view, not the root. The raw-view owner takes the
    // CPU prefix at placement; class-6 staging need not remain live until draw.
    let snapshot = sv_prim::startup_rawview_pool::placed_view_snapshot(image, record)?
        .context("meshlet slot has no placed raw-view CPU header")?;
    let header = MeshletHeader::decode(&snapshot.bytes)?;
    ensure!(header.data_base() <= snapshot.range, "meshlet header's record array exceeds the view");
    Ok(MeshletBinding { slot: mesh_slot, record, root: snapshot.root, header, binding: snapshot.binding })
}

// VS2221 tests USER10 >> 29 and bit 27, then PC1F4..200 loads a single
// dword from USER2+560 at ((USER10 << 2) & 0x1ffffffc). The shared indirect
// row and this dword must agree. The shader never follows a nested queue.
fn lod_selection_row(arguments: ProxyArguments, word: u32) -> Option<u32> {
    let ProxyArguments::Shared(row) = arguments else { return None };
    let shift = word >> 29;
    (shift != 0 && row < (1 << 27) && word == (0x1800_0000 | (shift << 29) | row)).then_some(row)
}

fn check_lod_selection_range(row: u32, range: u64) -> Result<()> {
    let end = (u64::from(row) + 1) * 4;
    ensure!(end <= range, "LOD selection row {row:#x} requires {end:#x} bytes, got {range:#x}");
    Ok(())
}

fn record(image: usize, ctx: usize, count: u32, label: &mut PassLabel, primary: Option<proxy_primary::Primary>,
    work: Option<&super::model_work::ModelWork>, payload: Option<&super::material_bind::ModelPayload>,
    bins: Option<super::model_pass::Bins>) -> Result<()> {
    // Material selection precedes 00300380. Only its list arm owns CS656.
    let model_draw = work.is_some() || payload.is_some() || bins.is_some();
    ensure!(bins.is_none() || (primary.is_none() && work.is_none() && payload.is_some()),
        "tessellation requires its bound material and no visibility list");
    let env = services::job_env().context("mesh job environment")?;
    ensure!(env.image == image && env.tls >= TECHNIQUE_TLS_OFFSET, "mesh draw without a matching job image and TLS");
    let mem = ImageMemory::live().context("mesh title image")?;
    let selector = usize::from(mem.u8_at(env.tls - TECHNIQUE_TLS_OFFSET).context("technique selector")?);
    label.technique = Some(selector);
    let Some((name, ready, effect, ordinal)) = native_pass_identity(image, label.handle) else {
        return pass_kind(None).admit();
    };
    label.effect = Some(name);
    label.pass = Some(ordinal);
    // The same shared gate as the classic draws: a disabled pass records no Vulkan work.
    register_draw_enable();
    if !draws::block_draw_enabled(image, label.handle).context("mesh pass enable")? {
        return Ok(());
    }
    let entry = ready.effect(name).context("effect not found in mounted readiness")?;
    ensure!(entry.ordinal == effect, "registered effect ordinal changed");
    let technique = entry.techniques.get(selector).context("technique selector absent from readiness")?;
    let variation = ordinal.checked_sub(technique.passes.start).context("bound pass precedes the selected technique")?;
    let pass = entry.pass(selector, variation).context("bound pass outside the selected technique")?;
    ensure!(pass.ordinal == ordinal, "selected variation differs from bound pass");
    let PassStages::Graphics { vertex, fragment, .. } = &pass.stages else { bail!("bound pass is not graphics") };
    let input = sv_shader::fxdb::pass_stage_input(&ready, &pass.stages, *vertex).context("mounted mesh input")?;
    if let Some(draw) = primary {
        label.stage = Some((vertex.family, vertex.ordinal, sv_shader::fnv1a64(input.code)));
        let log = draw.branch_log();
        sv_core::startup_guard_log::observe_once(log.pass_tag, label.handle as u64, || {
            let scope = sv_frame::recording_scope::current_native_recording();
            let slot = scope.and_then(|s| s.frame).map(|key| key.slot());
            format!("{} pass selected before recording effect={name} stage={:x?} technique={selector} pass={ordinal} slot={slot:?} table={:#x} arguments={:x?} word={:#010x} vertex={:#x} scope={scope:?}",
                log.branch, label.stage, draw.table, draw.arguments, draw.word, draw.vertex)
        });
    }
    pass_kind(Some(sv_shader::ngg::is_fast_launch(&input))).admit()?;

    let link = native_pass_link(image, label.handle).context("mesh pass link")?.context("mesh pass has no FXDB link")?;
    ensure!(link.misses.is_empty(), "mesh pass has unregistered semantics: {:?}", link.misses);
    let user = PassUserData::from_link_bytes(link.user).context("mesh user data")?;
    let MeshletBinding { slot: mesh_slot, record: mesh_record, root: mesh_root, header, binding: mesh_binding } =
        meshlet_binding(image, ctx, &mem).with_context(|| {
            format!("meshlet location and record {:?}", meshlet_location(&mem).and_then(|(slot, offset)|
                Ok((slot, mem.u64_at(ctx + offset)?))))
        })?;
    let keys = link.keys();
    let targets = unsafe { chokes::current_targets(image, ctx) }.context("mesh attachment lookup")?;
    let (attach, extent, attachments) = attachment_info(&targets).context("mesh attachment formats and extent")?;
    let state = unsafe { state::interner_state(image, ctx) }.context("mesh fixed state")?;
    let (viewport, scissor) = unsafe { state::ctx_rectangles(ctx, extent) }.context("mesh viewport and scissor")?;
    // 00920EB1 stores linked graphics user dwords here. 1E248 is not this writer's mirror.
    let mirror: [u32; 16] = unsafe { rd(ctx + super::model_pass::USER_MIRROR) };
    let values = |_: vk::ShaderStageFlags, d: u16| mirror.get(usize::from(d)).copied();
    let lane = u8::try_from(unsafe { rd::<u32>(ctx + sv_frame::thread_render_state::CONTEXT_ID) })?;

    services::with_job_recording(&mut |rec| {
        let (enabled, instance) = {
            let guard = vk_device::lock_renderer_pool().context("mesh renderer lookup")?;
            let pool = guard.as_ref().context("missing renderer for mesh draw")?;
            ensure!(pool.device.handle() == rec.device.handle(), "job recording uses another device");
            (pool.enabled_shader_features, pool.owner.instance.clone())
        };
        let caps = enabled.mesh_shader().context("mesh device features")?;
        let loader = ash::ext::mesh_shader::Device::new(&instance, rec.device);
        let gradient = payload.map(|p| model_material::gradient_view(image, &mem, p)).transpose()?.flatten();
        let base_cube = gradient.as_ref().is_some_and(|v| v.cube);
        ensure!(!base_cube || work.is_some(), "interior cube gradient requires model list");
        // Cleared selects the single-buffer binding layout. The push below
        // retains the actual primary word even when it uses this layout.
        let lod_row = if name == "prop_batch_lod" && selector == 24 && ordinal == 24
            && label.stage == Some((0, 2221, 0x0ec6_fec9_6754_b40c))
            && let (Some(draw), None, Some(pixel)) = (primary, work, *fragment)
            && let Some(row) = lod_selection_row(draw.arguments, draw.word)
            && proxy_contract::material_word(&input) == Some(true)
            && proxy_contract::lod_pair(&input, &sv_shader::fxdb::pass_stage_input(&ready, &pass.stages, pixel)?)
        {
            Some(row)
        } else {
            None
        };
        let program_key = ProgramKey { image, device: rec.device.handle(), readiness: Arc::as_ptr(&ready) as usize,
            effect, technique: selector, variation, selection: match (primary, work) {
                (Some(draw), None) if (draw.word == 0 || lod_row.is_some()) && proxy_contract::cleared(&input).is_some() => {
                    let offsets = proxy_contract::offsets(&ready, entry, pass)?;
                    ensure!(proxy_contract::cleared(&input) == Some(offsets.0), "cleared mesh selection field mismatch");
                    mesh_draw::Selection::Cleared
                }
                (Some(_), None) => mesh_draw::Selection::Proxy,
                (None, Some(_)) if base_cube => mesh_draw::Selection::ModelBaseCube,
                (None, Some(_)) => mesh_draw::Selection::Model,
                (None, None) => mesh_draw::Selection::Direct,
                _ => bail!("conflicting mesh selection producers"),
            }, comps: binder::CompSignature::default() };
        let program = program(&program_key, &ready, entry, enabled).context("mesh program")?;
        let programs: Vec<_> = program.pass.stages.iter().map(|stage| stage.program()).collect();
        let mut plan = binder::plan_with_inline(&user, &keys, &programs).with_context(|| {
            let slots: Vec<_> = keys.iter().map(|key| (*key, unsafe { draws::block_slot_record(ctx, *key) })).collect();
            format!("mesh link {user:?} slot records {slots:x?}")
        })?;
        let fixed_samplers = mesh_samplers::claim(&user, &mut plan, &programs)
            .context("mesh fixed global sampler inputs")?;
        let mut read_keys = vec![mesh_root as u64];
        let mut extra = Vec::new();
        let model = if let Some(work) = work {
            let model = super::model_cull::prepare(image, rec, enabled, env.tls, work,
                program.model_cull.clone().context("missing model cull program")?, &mesh_binding, header.count)
                .context("00300380 forward culling inputs")?;
            extra = proxy_bank::bind_model(image, rec, &model.output, &mut plan, &program.pass.mesh().lowered, enabled)
                .context("model visibility bank")?;
            Some(model)
        } else { None };
        let material = payload.map(|payload| {
            model_material::claim(&mut plan, &program.pass, payload.kind).map(|layout| (layout, payload))
        }).transpose().context("model material layout")?;
        let terrain = if let Some(span) = bins {
            ensure!(matches!(material.as_ref(), Some((model_material::ModelMaterial::FourLayer(_), _))),
                "missing tessellation material for {name} pass {ordinal}");
            let frame = rec.key.context("missing terrain recording generation")?;
            let lease = crate::startup_compute_items::tessellation_indirect(
                image, frame, rec.command, span.first, span.count)?;
            extra.extend(super::terrain_banks::claim(image, &mut plan, &program.pass)?);
            let buffer = lease.binding().buffer;
            (rec.retain)(lease)?;
            Some((span, buffer))
        } else { None };
        let proxy_material = if primary.is_some() && proxy_contract::material_word(&input).is_some() {
            let source = super::material_bind::proxy_material_image(image, env.tls, ctx, label.handle)
                .context("proxy texture from prebuilt material")?;
            // Split the shared material/selection field before the list owner
            // detaches the mesh slot. Install actual images after automatic views.
            let layout = model_material::claim_proxy(&mut plan, &program.pass, !matches!(source.record, super::material_bind::ProxyRecord::Slod))?;
            Some((layout, source))
        } else { None };
        let rows = if let Some(draw) = primary {
            let rows = crate::sched::startup_instance_culling::proxy_rows(image, rec, draw.table, draw.arguments)
                .with_context(|| proxy_primary::diagnostic(ctx, &plan)).context("proxy frame and row lookup")?;
            let offsets = program.bank_offsets.context("missing proxy bank offsets")?;
            extra = if program_key.selection == mesh_draw::Selection::Cleared {
                if let Some(row) = lod_row {
                    check_lod_selection_range(row, rows.selection.range)?;
                }
                proxy_bank::bind_cleared(rec, &rows, &mut plan, &program.pass.mesh().lowered, offsets.0)
            } else {
                proxy_bank::bind(image, rec, &rows, &mut plan, &programs, &program.pass.mesh().lowered, enabled, offsets)
            }.with_context(|| proxy_primary::diagnostic(ctx, &plan)).context("proxy bank binding")?;
            read_keys.push(draw.vertex as u64);
            Some(rows)
        } else {
            ensure!(model_draw || plan.owner_claims.is_empty(), "sv-shader binder: unserved {:?}", plan.owner_claims);
            None
        };
        if !fixed_samplers.is_empty() {
            extra.extend(mesh_samplers::writes(image, rec.device, &fixed_samplers)
                .context("mesh fixed global sampler publication")?);
            sv_core::startup_guard_log::observe_once("mesh fixed global samplers", label.handle as u64, ||
                format!("pass={:#x} binding/slot/compare={fixed_samplers:?}", label.handle));
        }
        // Observe the cascade choice independently of the order of the other
        // fixed inputs. This is diagnostic only and never supplies a binding.
        if model_draw && plan.bindings.iter().any(|b| b.slot.is_some_and(|k|
            k.table == Table::B && k.slot == 261 && b.ty == vk::DescriptorType::SAMPLED_IMAGE)) {
            sv_core::startup_guard_log::observe_once("model cascade choice", label.handle as u64, ||
                mesh_shared_texture::cascade_diagnostic(&mem, image).unwrap_or_else(|e| format!("{e:#}")));
        }
        let mut top_down = None;
        let instance_id = std::cell::OnceCell::new();
        let mut missing_views = Vec::new();
        let mut views = Vec::with_capacity(keys.len());
        for key in &keys {
            let used = plan.slots.iter().any(|(slot, target)| slot == key && *target != SlotTarget::Unused);
            let mut selected_record = None;
            let view = if used {
                let mut live_record = None;
                let live = if key.table == Table::A && key.slot == mesh_slot {
                    Classified::View(SlotView::Native(mesh_binding.clone()))
                } else if key.table == Table::F && binder::read_only_frame_buffer(&plan, &programs, *key).is_some() {
                    // Same image, guest TLS and job block as the draw. build_draw
                    // copies the selected CPU row to a leased upload before returning.
                    unsafe { draws::classify_with_frame_row(image, ctx, *key, ||
                        mesh_frame_row::resolve(&mem, env.tls, *key))? }
                } else {
                    let (view, record) = if key.table == Table::A && let Some(frame) = rec.key {
                        unsafe { draws::classify_read_only_slot_with_record(image, ctx, *key, frame, ||
                            binder::read_only_storage_buffer(&plan, &programs, *key)) }
                    } else {
                        unsafe { draws::classify_slot_with_record(image, ctx, *key) }
                    };
                    live_record = record;
                    view
                };
                let live = if terrain.is_some() && matches!(live, Classified::View(SlotView::Null))
                    && let Some((record, view)) = super::meshlet_slots::scene_input(&mem, image, *key)?
                {
                    selected_record = Some(record);
                    Classified::View(view)
                } else { live };
                let sampled_kind = || {
                    let mut aliases = plan.bindings.iter().filter(|b| b.slot == Some(*key));
                    let first = aliases.next()?;
                    (first.ty == vk::DescriptorType::SAMPLED_IMAGE
                        && aliases.all(|a| a.ty == first.ty && a.kind == first.kind)).then_some(&first.kind)
                };
                match live {
                    // 00924D63 and 009349A4 share one 48-byte instance array.
                    // Resolve before the proxy push reads element strides.
                    Classified::View(SlotView::Null) if instance_field(*key, ||
                        *instance_id.get_or_init(|| engine_semantic_id(image, 0, INSTANCE_RECORDS)))
                        && binder::read_only_storage_buffer(&plan, &programs, *key) => {
                        let records = crate::startup_mode2_geometry::instance_records(image, rec.device.handle())
                            .with_context(|| format!("mesh instance records {key:?}"))?;
                        if let NativeBinding::Buffer { buffer, offset, range, element_stride, .. } = &records {
                            sv_core::startup_guard_log::observe_once("mesh instance records", u64::from(key.slot), ||
                                format!("63D679FF A{} buffer={buffer:?} offset={offset:#x} range={range:#x} stride={element_stride:?} frame={:?}",
                                    key.slot, rec.key));
                        }
                        SlotView::Native(records)
                    }
                    // The proxy mesh stage has a private queue-index block. A
                    // fragment alias still consumes the original engine row.
                    Classified::View(SlotView::Null) if (model_draw || rows.is_some()) && key.table == Table::A
                        && binder::read_only_frame_buffer(&plan, &programs, *key).is_some() => {
                        if let Some(cpu) = mesh_frame_row::resolve(&mem, env.tls, *key)? {
                            cpu
                        } else if let Some((record, view)) = mesh_shared_buffer::resolve(&mem, image, *key)? {
                            selected_record = Some(record);
                            view
                        } else {
                            SlotView::Null
                        }
                    }
                    // Preserve live publications. Select shared inputs only for empty sampled slots.
                    Classified::View(SlotView::Null) if (model_draw || rows.is_some()) && key.table == Table::B => {
                        let shared = match sampled_kind() {
                            Some(kind) => mesh_shared_texture::resolve(&mem, image, *key, kind, &mut top_down)
                                .with_context(|| format!("mesh shared texture {key:?}"))?,
                            None => None,
                        };
                        shared.unwrap_or(SlotView::Null)
                    }
                    Classified::View(view) => view,
                    // A read slot without a native view: the draw is omitted by name before any
                    // of its commands are recorded (AGENTS: independent world draws continue).
                    failed @ (Classified::Stock | Classified::Unresolved(_)) => {
                        let recovery = (|| -> Result<Option<SlotView>> {
                            if let Some((record, binding)) = failed_temporal_input(
                                *key, live_record, model_draw || rows.is_some(),
                                || binder::read_only_exposure_buffer(&plan, &programs, *key),
                                |record| mesh_shared_buffer::resolve_selected_exposure(image, *key, record),
                            )? {
                                selected_record = Some(record);
                                sv_core::startup_guard_log::observe_once("mesh inline exposure", u64::from(key.slot), ||
                                    format!("{key:?} selected={record:#x} binding={binding:?} frame={:?}", rec.key));
                                return Ok(Some(SlotView::Native(binding)));
                            }
                            if (model_draw || rows.is_some()) && key.table == Table::B {
                                if let (Some(record), Some(kind)) = (live_record, sampled_kind()) {
                                    return mesh_shared_texture::resolve_bound(&mem, image, *key, kind, record);
                                }
                            }
                            Ok(None)
                        })();
                        if let Ok(Some(view)) = recovery {
                            view
                        } else {
                            let why = if let Classified::Unresolved(why) = &failed { why.as_str() } else { "stock console view" };
                            let block = unsafe { draws::block_slot_record(ctx, *key) };
                            let selected = live_record.map_or_else(|| "none".to_owned(), |p| format!("{p:#x}"));
                            let detail = recovery.err().map(|e| format!(" (shared lookup: {e:#})")).unwrap_or_default();
                            missing_views.push(format!("{key:?} selected={selected} block={block:#x}: {why}{detail}"));
                            continue;
                        }
                    }
                }
            } else {
                SlotView::Null
            };
            if used && matches!(&view, SlotView::Native(NativeBinding::Buffer { .. })) {
                let record = selected_record.unwrap_or_else(|| unsafe { draws::block_slot_record(ctx, *key) });
                if record != mesh_record { read_keys.push(record as u64); }
            }
            views.push((*key, view));
        }
        if !missing_views.is_empty() {
            let resolved: Vec<_> = views.iter().filter(|(_, v)| !matches!(v, SlotView::Null)).map(|(k, _)| *k).collect();
            return Err(DrawInputOmission(format!("{} resolved={resolved:?}", missing_views.join(" | "))).into());
        }
        ensure!(views.iter().any(|(key, view)| key.table == Table::A && key.slot == mesh_slot
            && matches!(view, SlotView::Native(NativeBinding::Buffer { .. }))
            && plan.bindings.iter().any(|b| b.slot == Some(*key) && b.stages.contains(vk::ShaderStageFlags::MESH_EXT))),
            "mesh stage is not bound to the meshlet buffer in table A slot {mesh_slot}");

        let request = PipelineRequest { image, ctx, pass: label.handle, recipe: 0, primitive: 4,
            call: DrawCall::Auto { vertex_count: count, first_vertex: 0, instances: 1 }, index_type: None,
            color_formats: &attach.colors, depth_format: attach.depth, extent, slots: &views };
        // Component types are checked below, after the draw's signature selects its program.
        let mut plan = binder::bind_request_views_deferred(&request, &programs, plan)
            .with_context(|| format!("mesh bind views slot records {:?}", proxy_primary::records(ctx, &views)))?;
        let list_word = primary.map(|draw| draw.word).or(model.as_ref().map(|_| 0x1000_0000));
        let mut terrain_commands = Vec::new();
        let mesh_push = if let Some((span, buffer)) = terrain {
            let strides = model_material::terrain_strides(&plan)?;
            for (word, offset) in span.commands() {
                let constants = proxy_primary::pack_with_strides(&plan, word, Some(0), Some(strides),
                    |name, original| {
                        ensure!(matches!(original, 0 | 2), "unexpected terrain bank {name}");
                        Ok(4)
                    })?;
                terrain_commands.push((buffer, offset, constants));
            }
            let first = terrain_commands.first().context("missing terrain command")?;
            Some(proxy_primary::finish_push(&mut plan, first.2.clone())?)
        } else if let (None, Some(_)) = (list_word, material.as_ref()) {
            // Direct material meshes use the linked scalar and a private record at
            // byte zero. Resolve reflected stride fields from their live views.
            let push = if matches!(material.as_ref(), Some((model_material::ModelMaterial::FourLayer(_), _))) {
                let strides = model_material::terrain_strides(&plan)?;
                proxy_primary::push_terrain(ctx, &mut plan, &views, mirror[10], strides)
            } else {
                proxy_primary::push(ctx, &mut plan, &views, mirror[10], Some(0))
            };
            Some(push.context("direct model push constants")?)
        } else { list_word.map(|word| {
            if let Some((_, payload)) = material.as_ref() {
                model_material::push(&plan, word, payload.kind)
            } else {
                let parameter = if let Some((layout, source)) = proxy_material {
                    extra.extend(layout.bind(image, rec, enabled, &mem, &mut plan, source)
                        .with_context(|| format!("proxy material image {source:?}"))?);
                    sv_core::startup_guard_log::observe_once("proxy material image", label.handle as u64, ||
                        format!("{name} pass={ordinal} stage={} T32={:#x} bank[0] record={:x?} frame={:?}", vertex.ordinal, source.id, source.record, rec.key));
                    // The selected 1D view occupies index zero in this draw's
                    // private image bank. The engine's T32 ID stays untouched.
                    Some(0)
                } else {
                    None
                };
                proxy_primary::push(ctx, &mut plan, &views, word, parameter)
            }
        }).transpose().context("primary push constants")? };
        if let Some((layout, payload)) = material {
            extra.extend(layout.bind(image, ctx, rec, enabled, &mem, &mut plan, payload, gradient.as_ref()).context("model material views")?);
            if base_cube {
                sv_core::startup_guard_log::observe_once("model material base cube", label.handle as u64, ||
                    format!("{name} pass={ordinal} stage={} set={:#x} frame={:?}", vertex.ordinal, payload.set, rec.key));
            }
            sv_core::startup_guard_log::observe_once("model material views", label.handle as u64, ||
                format!("{name} pass={ordinal} stage={} layout={:?} bytes={} frame={:?}",
                    vertex.ordinal, payload.kind, payload.bytes.len(), rec.key));
        }
        let inline = inline_vertex::prepare(rec.device, inline_vertex::Draw { image, ctx, pass: request.pass }, &user, &mut plan).context("mesh inline descriptor")?;
        let push = match mesh_push { Some(push) => push, None => plan.push(values)? };
        let bank = if plan.bindings.iter().any(|b| b.source == binder::Source::GlobalSamplers) {
            let (_, sampler_caps) = binder::sampler_device(rec.device).context("mesh sampler device")?;
            Some(crate::startup_state_registry::sampler_bank(rec.device, &sampler_caps, image).context("mesh sampler bank")?)
        } else { None };
        // The views this draw binds decide its declared component types (VUID-*-format-07753).
        let mut bound = binder::slot_views(&plan, &views);
        bound.extend(binder::bound_views(&extra));
        let program = match component_program(enabled, &program, &plan, &bound)? {
            Some((variant, specialized)) => {
                plan = specialized;
                variant
            }
            None => program,
        };
        let key = PipelineKey {
            program: program.key.clone(), state: state.clone(), attach: attach.clone(), layout: binder::signature(&plan),
        };
        let pipeline = pipeline(rec.device, enabled, key, &program.pass, &plan).context("mesh graphics pipeline")?;
        let mut native = NativePipeline { pipeline: pipeline.pipeline, layout: pipeline.layouts.pipeline_layout,
            set_layouts: pipeline.set_layouts(), immutable_samplers: u32::try_from(pipeline.layouts.samplers.len())?,
            extra_descriptors: pipeline.sampler_writes(&plan, bank).context("mesh sampler descriptors")?, slots: plan.slots.clone(), viewport, scissor,
            push: vec![], lease: pipeline.clone(), call: None, extra_vertex: vec![] };
        native.extra_descriptors.extend(extra);
        inline_vertex::attach(&mut native, inline);
        // build_draw requests these only for empty ReadOnlyFrameRoot entries.
        // Resolve inside this recording, preserving each buffer's generation lease.
        let mut attempts = RootAttempts::default();
        let resolve_root = |slot: u16| -> Result<Option<draws::BufferSlice>> {
            if model_draw {
                let id = mem.u16_at(mem.global(0x0C03_6B28))?;
                if id != 0 && id >> 2 == slot {
                    return super::depth_lists::acquire_second_root(&mem).map(Some);
                }
            }
            let shared = shared_frame_root(&mem, slot, model_draw, rows.is_some(),
                || super::depth_lists::acquire_first_root(&mem),
                || crate::sched::startup_instance_culling::model_extra(image, rec, slot),
                |obj, aux| crate::startup_crenderer_init::key_buffer_slice(
                    image, rec.device.handle(), obj, aux,
                ).context("shared renderer key records"))?;
            let slice = match (shared, &model) {
                (None, Some(cull)) => {
                    crate::sched::startup_instance_culling::model_geometry_row(image, rec, slot, &cull.memory, &cull.limits)?
                },
                (None, None) if rows.is_some() || model_draw => {
                    crate::sched::startup_instance_culling::proxy_geometry_row(image, rec, slot)?
                }
                (other, _) => other,
            };
            Ok(slice)
        };
        let draw = unsafe { draws::build_draw(image, &request, native, None, &attachments, |slot| {
            let slice = attempts.record(slot, resolve_root(slot))?;
            if let Some(buffer) = &slice {
                let route = if model_draw { "model shared frame buffer" } else { "proxy shared frame buffer" };
                sv_core::startup_guard_log::observe_once(route, u64::from(slot), ||
                    format!("A{slot} bytes={} buffer={:?} frame={:?}", buffer.range, buffer.buffer, rec.key));
            }
            Ok(slice)
        }) }
            .with_context(|| {
                let NullSlots { missing, resolved } = attempts.inspect_null_slots(&views, &plan.slots, resolve_root);
                format!("mesh draw assembly missing (table, slot, stage, field) {missing:?} resolved {resolved:?} table A roots {:?}",
                    attempts.0)
            })?;
        let sets = unsafe { draws::prepare_draw_sets(rec, &draw) }.context("mesh descriptor sets")?;
        ensure!(sets.len() <= 1, "mesh route only binds descriptor set 0");
        let command = rows.as_ref().map(|r| r.command)
            .or_else(|| model.as_ref().map(|m| ProxyCommand::Indirect { buffer: m.indirect, offset: 0 }));
        let calls = if command.is_some() || terrain.is_some() {
            ensure!(sets.len() == 1, "primary mesh draw requires set zero");
            Vec::new()
        } else {
            let mesh = mesh_draw::draw_inputs(&plan, &pipeline, sets.first().copied(), &push, &program.pass, &header, &caps)?;
            vk_record::plan(&GeomOp::DirectIndexAuto { count }, pipeline.pipeline, &OpResources { mesh: Some(mesh), ..Default::default() })?
        };

        // The native S1 op carries the exact mesh access; declare_engine would decode it as a
        // stock OrderOnly declaration. Texture layouts use the same tracker as reader draws.
        for op in mesh_draw::read_declares(lane, &read_keys) {
            declare(image, Sink::Record(rec), op).context("mesh read declaration")?;
        }
        unsafe {
            draws::prepare_mesh_reads(rec, image, &draw).context("mesh read barriers")?;
            if let Some(model) = &model {
                model.dispatch(rec).context("CS656 model cull dispatch")?;
            }
            let _extent = chokes::begin_mesh_rendering(rec, image, ctx).context("mesh begin rendering")?;
            rec.device.cmd_set_viewport(rec.command, 0, &[viewport]);
            rec.device.cmd_set_scissor(rec.command, 0, &[scissor]);
            let result = if let Some((span, buffer)) = terrain {
                let layout = pipeline.layouts.pipeline_layout;
                rec.device.cmd_bind_pipeline(rec.command, vk::PipelineBindPoint::GRAPHICS, pipeline.pipeline);
                rec.device.cmd_bind_descriptor_sets(rec.command, vk::PipelineBindPoint::GRAPHICS, layout, 0, &sets, &[]);
                for (bank, offset, constants) in &terrain_commands {
                    for (flags, at, bytes) in constants {
                        rec.device.cmd_push_constants(rec.command, layout, *flags, *at, bytes);
                    }
                    loader.cmd_draw_mesh_tasks_indirect(rec.command, *bank, *offset, 1, 12);
                }
                sv_core::startup_guard_log::observe_once("model mesh indirect recorded", label.handle as u64, ||
                    format!("effect={name} pass={ordinal} stage={vertex:?} frame={:?} CS674 first={} bins={} indirect={buffer:?}",
                        rec.key, span.first, span.count));
                Ok(())
            } else if let Some(command) = command {
                let layout = pipeline.layouts.pipeline_layout;
                rec.device.cmd_bind_pipeline(rec.command, vk::PipelineBindPoint::GRAPHICS, pipeline.pipeline);
                rec.device.cmd_bind_descriptor_sets(rec.command, vk::PipelineBindPoint::GRAPHICS, layout, 0, &sets, &[]);
                for (flags, offset, bytes) in &push {
                    rec.device.cmd_push_constants(rec.command, layout, *flags, *offset, bytes);
                }
                match command {
                    ProxyCommand::Indirect { buffer, offset } =>
                        loader.cmd_draw_mesh_tasks_indirect(rec.command, buffer, offset, 1, 12),
                    ProxyCommand::Direct(groups) => loader.cmd_draw_mesh_tasks(rec.command, groups, 1, 1),
                }
                if let (Some(work), ProxyCommand::Indirect { buffer, .. }) = (work, command) {
                    sv_core::startup_guard_log::observe_once("model mesh indirect recorded", label.handle as u64, ||
                        format!("effect={name} pass={ordinal} stage={vertex:?} frame={:?} CS656 groups={} meshlets={} indirect={buffer:?}", rec.key, work.groups, work.count));
                }
                Ok(())
            } else {
                vk_record::execute(rec.device, Some(&loader), rec.command, &calls)
            };
            rec.device.cmd_end_rendering(rec.command);
            if result.is_ok() && crate::native_post::rsf_evidence::enabled() {
                use crate::native_post::rsf_evidence;
                for (_, target) in targets.color.iter().flatten() {
                    if let NativeBinding::Image { image, view, .. } = target {
                        rsf_evidence::attachment(rec.key, rec.command, *image, *view, scissor, rsf_evidence::MODEL);
                    }
                }
            }
            if result.is_ok() && payload.is_some() && command.is_none()
                && calls.iter().any(|call| matches!(call, vk_record::VkCall::DrawMeshTasks([x, y, z])
                    if *x != 0 && *y != 0 && *z != 0))
            {
                sv_core::startup_guard_log::observe_once("model mesh direct recorded", label.handle as u64, ||
                    format!("effect={name} pass={ordinal} stage={vertex:?} frame={:?} meshlets={}", rec.key, header.count));
            }
            if let (Some(draw), Some(rows)) = (primary, &rows) {
                proxy_primary::observed(label, draw, rows, rec);
            }
            result
        }
    }).context("mesh job frame recording")
}

#[cfg(test)]
mod tests {
    #[test]
    fn lod_selection_matches_the_shared_primary_word_only() {
        let shared = ProxyArguments::Shared(0x30a);
        assert_eq!(lod_selection_row(shared, 0x9800_030a), Some(0x30a));
        assert_eq!(lod_selection_row(ProxyArguments::Shared(0), 0x3800_0000), Some(0));
        assert_eq!(lod_selection_row(ProxyArguments::Shared(0x07ff_ffff), u32::MAX), Some(0x07ff_ffff));
        for word in [0, 0x1800_030a, 0x9800_030b, 0x9000_030a, 0x8800_030a] {
            assert_eq!(lod_selection_row(shared, word), None);
        }
        assert_eq!(lod_selection_row(ProxyArguments::Shared(0x0800_030a), 0x9800_030a), None);
        let private = ProxyArguments::Private { owner: 1, record: 2, segment: 1 };
        assert_eq!(lod_selection_row(private, 0x9800_030a), None);
    }

    #[test]
    fn lod_selection_requires_the_entire_indexed_dword() {
        for (row, end) in [(0, 4), (0x30a, 0xc2c), (0x07ff_ffff, 0x2000_0000)] {
            assert!(check_lod_selection_range(row, end - 1).is_err());
            assert!(check_lod_selection_range(row, end).is_ok());
            assert!(check_lod_selection_range(row, end + 4).is_ok());
        }
    }

    #[test]
    fn mesh_program_cache_preserves_omission_type_independently_of_message() {
        let omitted = anyhow::Error::new(DrawInputOmission("missing selector".into()));
        let hard = anyhow::anyhow!("missing selector");
        for (error, expected) in [(omitted, true), (hard, false)] {
            let failure = ProgramFailure::capture(error.context("lower variant"));
            for _ in 0..2 {
                let replay = failure.replay().context("mesh program");
                assert_eq!(format!("{replay:#}"), "mesh program: lower variant: missing selector");
                assert_eq!(is_input_omission(&replay), expected);
            }
        }
    }

    #[test]
    fn failed_mesh_temporal_uses_only_the_selected_read_only_record() -> Result<()> {
        let key = draws::SlotKey { stage: 0, table: Table::A, slot: 4, dword: 82 };
        let record = 0x10173bb3e0;
        for (slot, selected, shared, read) in [
            (key, None, true, true),
            (key, Some(record), false, true),
            (key, Some(record), true, false),
            (draws::SlotKey { table: Table::B, ..key }, Some(record), true, true),
        ] {
            assert!(failed_temporal_input(slot, selected, shared, || read, |_| panic!("unexpected lookup"))?.is_none());
        }
        let resolve = |selected| Ok((selected == record).then(|| NativeBinding::Buffer {
            owner: "temporal", buffer: vk::Buffer::null(), offset: 0, range: 16,
            shader_offset: 0, element_stride: None, format: None, lease: Arc::new(()),
        }));
        assert!(failed_temporal_input(key, Some(record + 0x60), true, || true, resolve)?.is_none());
        let (source, binding) = failed_temporal_input(key, Some(record), true, || true, resolve)?.unwrap();
        assert_eq!(source, record);
        assert!(matches!(binding, NativeBinding::Buffer { range: 16, .. }));
        Ok(())
    }

    #[test]
    fn wind_shadow_queue_and_direct_stages_are_distinct() {
        assert_eq!(wind_depth_stage(33), Some((6680, 0x5169_2d65_7d10_28aa)));
        assert_eq!(wind_depth_stage(37), Some((6682, 0xbfb6_5255_3ec2_3787)));
        assert_eq!(wind_depth_stage(34), None);
    }

    fn caster_atlas() -> NativeBinding {
        use ash::vk::Handle;
        NativeBinding::Image {
            owner: "keyedtarget", role: chokes::ImageRole::Depth,
            image: vk::Image::from_raw(1), view: vk::ImageView::from_raw(2),
            format: vk::Format::D16_UNORM,
            extent: vk::Extent3D { width: 1024, height: 4096, depth: 1 },
            usage: vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT | vk::ImageUsageFlags::SAMPLED,
            range: vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::DEPTH)
                .level_count(1).layer_count(1),
            dimensions: (1, 1), clear: None, lease: Arc::new(()),
        }
    }

    #[test]
    fn caster_has_no_color_or_stencil_and_uses_the_whole_atlas() -> Result<()> {
        let targets = cascade_targets(&[(17, caster_atlas())])?;
        assert!(targets.color.iter().all(Option::is_none));
        assert_eq!(targets.depth.as_ref().unwrap().0, 17);
        let (formats, extent, images) = attachment_info(&targets)?;
        assert!(formats.colors.is_empty());
        assert_eq!(formats.depth, vk::Format::D16_UNORM);
        assert_eq!(formats.stencil, vk::Format::UNDEFINED);
        assert_eq!(images.len(), 1);
        assert_eq!(extent, vk::Extent2D { width: 1024, height: 4096 });
        assert_eq!(cascade_extent(&targets)?, extent);
        Ok(())
    }

    #[test]
    fn single_cascade_target_requires_the_depth_view() {
        for case in 0..6 {
            let mut atlas = caster_atlas();
            let NativeBinding::Image { role, format, usage, range, .. } = &mut atlas else { unreachable!() };
            match case {
                0 => *role = chokes::ImageRole::Sampled,
                1 => *format = vk::Format::D32_SFLOAT,
                2 => *usage = vk::ImageUsageFlags::SAMPLED,
                3 => range.aspect_mask = vk::ImageAspectFlags::COLOR,
                4 => range.level_count = 2,
                _ => range.layer_count = 4,
            }
            assert!(cascade_targets(&[(17, atlas)]).is_err());
        }
    }

    #[test]
    fn cascade_bias_uses_engine_units_and_disables_depth_clipping() {
        let key = [3, 3, 1, 0, 0xa6, 0x9b, 0xc4, 0x3a, 0, 0, 0x68, 0x3f, 0, 1, 0, 0];
        let info = sv_prim::startup_state_registry::RasterState::from_key(&key).unwrap().to_vk();
        assert_eq!(info.cull_mode, ash::vk::CullModeFlags::BACK);
        assert_eq!(info.front_face, ash::vk::FrontFace::COUNTER_CLOCKWISE);
        assert_eq!(info.depth_bias_enable, ash::vk::TRUE);
        assert_eq!(info.depth_clamp_enable, ash::vk::TRUE);
        assert_eq!(info.depth_bias_constant_factor, 0.0);
        assert_eq!(info.depth_bias_slope_factor, 0.90625);
        assert_eq!(info.depth_bias_clamp.to_bits(), 0x3ac49ba6);
    }

    #[test]
    fn cascade_stencil_requires_unconditional_compare_and_depth_only_format() {
        use ash::vk::Format as F;
        let mut key = [0; 24];
        key[..10].copy_from_slice(&[1, 1, 7, 1, 255, 255, 1, 1, 3, 8]);
        let mut expected = key;
        expected[3] = 0;
        assert_eq!(super::cascade_depth_key(key, F::D32_SFLOAT, F::UNDEFINED), expected);
        for stencil in [F::UNDEFINED, F::D32_SFLOAT_S8_UINT] {
            assert_eq!(super::cascade_depth_key(key, F::D32_SFLOAT_S8_UINT, stencil), key);
        }
        key[9] = 3;
        assert_eq!(super::cascade_depth_key(key, F::D32_SFLOAT, F::UNDEFINED), key);
    }

    use super::*;

    #[test]
    fn pass_kind_refuses_classic_and_unregistered() {
        assert_eq!(pass_kind(None), PassKind::Unregistered);
        assert_eq!(pass_kind(Some(false)), PassKind::Classic);
        assert_eq!(pass_kind(Some(true)), PassKind::Mesh);
    }

    #[test]
    fn draw_enable_follows_stage_kind() {
        let id = crate::startup_effect_readiness::StageId { family: 0, ordinal: 0 };
        assert!(stages_draw(&PassStages::Graphics { vertex: id, fragment: None, interpolants: vec![] }));
        assert!(!stages_draw(&PassStages::Compute(id)));
        assert!(!stages_draw(&PassStages::Unlowered("middle family")));
        assert_eq!(pass_draw_enabled(1, 0x1000), None, "unowned pass is unknown");
    }

    #[test]
    fn slot_word_uses_table_a_and_drops_dirty_bits() {
        for dirty in 0..4 {
            assert_eq!(meshlet_slot(0x24 | dirty).unwrap(), (9, 0x88));
        }
        assert!(meshlet_slot(0).is_err());
        assert!(meshlet_slot(0x2000).is_err());
    }

    #[test]
    fn failed_mesh_draw_probes_only_unattempted_roots_and_keeps_plain_alias_missing() -> Result<()> {
        let key = |slot, dword| draws::SlotKey { stage: 0, table: Table::A, slot, dword };
        let storage = SlotTarget::ReadOnlyFrameRoot { binding: 0, ty: vk::DescriptorType::STORAGE_BUFFER };
        let uniform = SlotTarget::ReadOnlyFrameRoot { binding: 1, ty: vk::DescriptorType::UNIFORM_BUFFER };
        let descriptor = SlotTarget::Descriptor {
            set: 0, binding: 2, ty: vk::DescriptorType::STORAGE_BUFFER,
            sampler: vk::Sampler::null(), shader_offset_ok: false,
        };
        let targets = [
            (key(1, 0), storage),
            (key(2, 2), storage),
            (key(146, 4), uniform),
            (key(146, 6), storage),
            (key(146, 8), descriptor),
            (key(227, 10), storage),
            (key(227, 12), storage),
            (key(9, 14), SlotTarget::Unused),
            (key(11, 16), storage),
            (draws::SlotKey { table: Table::B, ..key(51, 18) }, storage),
            (key(12, 20), SlotTarget::ReadOnlyFrameRoot { binding: 3, ty: vk::DescriptorType::SAMPLED_IMAGE }),
        ];
        let views: Vec<_> = targets.iter().map(|(key, _)| {
            let view = if key.slot == 11 { SlotView::Cpu { ptr: 1, len: 8 } } else { SlotView::Null };
            (*key, view)
        }).collect();
        let mut attempts = RootAttempts::default();
        assert_eq!(attempts.record(1, Ok(Some(10)))?, Some(10));
        assert_eq!(attempts.record::<u16>(2, Ok(None))?, None);
        let mut calls = vec![];
        let report = attempts.inspect_null_slots(&views, &targets, |slot| {
            calls.push(slot);
            Ok((slot == 146).then_some(slot))
        });
        assert_eq!(calls, [146, 227]);
        assert_eq!(report.resolved, [(Table::A, 1, 0, 0), (Table::A, 146, 0, 4), (Table::A, 146, 0, 6)]);
        assert_eq!(report.missing, [
            (Table::A, 2, 0, 2), (Table::A, 146, 0, 8), (Table::A, 227, 0, 10),
            (Table::A, 227, 0, 12), (Table::B, 51, 0, 18), (Table::A, 12, 0, 20),
        ]);
        assert_eq!(attempts.0, [(1, RootStatus::Resolved), (2, RootStatus::Absent),
            (146, RootStatus::Resolved), (227, RootStatus::Absent)]);
        Ok(())
    }

    #[test]
    fn failed_mesh_draw_preserves_root_errors_and_continues_after_diagnostic_failures() {
        let keys = [2, 3, 3, 4].map(|slot| draws::SlotKey { stage: 0, table: Table::A, slot, dword: slot });
        let views = keys.map(|key| (key, SlotView::Null));
        let targets = keys.map(|key| (key, SlotTarget::ReadOnlyFrameRoot {
            binding: u32::from(key.slot), ty: vk::DescriptorType::STORAGE_BUFFER,
        }));
        let mut attempts = RootAttempts::default();
        let error = anyhow::anyhow!("stale").context("original root");
        let first = attempts.record::<u16>(2, Err(error)).unwrap_err();
        assert_eq!(first.root_cause().to_string(), "stale");
        let mut calls = vec![];
        let report = attempts.inspect_null_slots(&views, &targets, |slot| {
            calls.push(slot);
            ensure!(slot != 3, "diagnostic failure");
            Ok(Some(slot))
        });
        assert_eq!(calls, [3, 4]);
        assert_eq!(report.resolved, [(Table::A, 4, 0, 4)]);
        assert_eq!(attempts.0, [
            (2, RootStatus::Error("original root: stale".into())),
            (3, RootStatus::Error("diagnostic failure".into())),
            (4, RootStatus::Resolved),
        ]);
    }

    #[test]
    fn instance_records_follow_the_live_table_a_semantic_across_passes() {
        let field = draws::SlotKey { stage: 0, table: Table::A, slot: 143, dword: 10 };
        assert!(instance_field(field, || 0x23c));
        assert!(instance_field(draws::SlotKey { stage: 1, dword: 4, ..field }, || 0x23f));
        assert!(!instance_field(field, || 0x240));
        assert!(!instance_field(draws::SlotKey { slot: 0, ..field }, || 0));
        assert!(!instance_field(draws::SlotKey { table: Table::B, ..field }, || panic!("wrong table")));
    }

    #[test]
    fn renderer_key_source_uses_published_class_id_and_own_alias() -> Result<()> {
        let mut mem = crate::native_geometry::title_mem::FakeMemory::default();
        assert_eq!(renderer_key_source(&mem, 0)?, None);
        let id = mem.g(0x0BF0_FEE2);
        let cell = mem.g(0x0BF0_FEE8);
        mem.write(id, &(79u16 << 2).to_le_bytes())?;
        assert_eq!(renderer_key_source(&mem, 63)?, None);
        assert!(renderer_key_source(&mem, 79).is_err());
        mem.put_u64(cell, u64::MAX - 0x20)?;
        assert!(renderer_key_source(&mem, 79).is_err());
        mem.put_u64(cell, 0x44400)?;
        assert!(renderer_key_source(&mem, 79).is_err());
        mem.put_u64(0x44428, 0x55500)?;
        for dirty in 0..4 {
            mem.write(id, &((92u16 << 2) | dirty).to_le_bytes())?;
            assert_eq!(renderer_key_source(&mem, 79)?, None);
            assert_eq!(renderer_key_source(&mem, 92)?, Some((0x44400, 0x55500)));
        }
        Ok(())
    }

    #[test]
    fn shared_frame_root_prefers_the_rotating_root_and_preserves_receipt_errors() -> Result<()> {
        let mut mem = crate::native_geometry::title_mem::FakeMemory::default();
        mem.write(mem.global(0x0C03_6A94), &0x0248u16.to_le_bytes())?;
        let id = mem.g(0x0BF0_FEE2);
        let unexpected = |_, _| -> Result<u16> { panic!("unexpected key lookup") };
        for (model, proxy) in [(true, false), (false, true)] {
            // Even a colliding, incomplete key publication must not hide an earlier root.
            mem.write(id, &(146u16 << 2).to_le_bytes())?;
            assert_eq!(shared_frame_root(&mem, 146, model, proxy,
                || Ok(146), || panic!("rotating root has priority"), unexpected)?, Some(146));
            mem.write(id, &(145u16 << 2).to_le_bytes())?;
            assert_eq!(shared_frame_root(&mem, 145, model, proxy,
                || panic!("wrong root"), || Ok(Some(145)), unexpected)?, Some(145));
            let err = shared_frame_root::<u16>(&mem, 145, model, proxy,
                || panic!("wrong root"), || bail!("stale CS624 receipt"), unexpected).unwrap_err();
            assert_eq!(err.to_string(), "stale CS624 receipt");
            assert_eq!(shared_frame_root::<u16>(&mem, 147, model, proxy,
                || panic!("wrong root"), || Ok(None), unexpected)?, None);
        }
        assert_eq!(shared_frame_root::<u16>(&mem, 145, false, false,
            || panic!("direct draw"), || panic!("direct draw"), unexpected)?, None);
        Ok(())
    }

    #[test]
    fn shared_frame_root_leases_the_same_key_for_model_and_proxy_only() -> Result<()> {
        let mut mem = crate::native_geometry::title_mem::FakeMemory::default();
        mem.write(mem.g(0x0BF0_FEE2), &((79u16 << 2) | 3).to_le_bytes())?;
        mem.put_u64(mem.g(0x0BF0_FEE8), 0x44400)?;
        mem.put_u64(0x44428, 0x55500)?;
        for (model, proxy) in [(true, false), (false, true)] {
            let slice = shared_frame_root(&mem, 79, model, proxy,
                || panic!("wrong root"), || Ok(None), |obj, aux| Ok((obj, aux)))?;
            assert_eq!(slice, Some((0x44400, 0x55500)));
            let err = shared_frame_root::<u16>(&mem, 79, model, proxy,
                || panic!("wrong root"), || Ok(None), |_, _| bail!("stale renderer key")).unwrap_err();
            assert_eq!(err.to_string(), "stale renderer key");
        }
        assert_eq!(shared_frame_root::<u16>(&mem, 79, false, false,
            || panic!("direct draw"), || panic!("direct draw"), |_, _| panic!("direct draw"))?, None);
        Ok(())
    }

    #[test]
    fn first_frame_root_follows_live_model_and_proxy_semantic() -> Result<()> {
        let mut mem = crate::native_geometry::title_mem::FakeMemory::default();
        assert_eq!(first_frame_slot(&mem, false, false)?, None);
        let cell = mem.global(0x0C03_6A94);
        mem.write(cell, &0x0248u16.to_le_bytes())?;
        assert_eq!(first_frame_slot(&mem, false, true)?, Some(146));
        assert_eq!(first_frame_slot(&mem, true, false)?, Some(146));
        assert_eq!(first_frame_slot(&mem, false, false)?, None);
        mem.write(cell, &0x024fu16.to_le_bytes())?;
        assert_eq!(first_frame_slot(&mem, false, true)?, Some(147));
        mem.write(cell, &0u16.to_le_bytes())?;
        assert_eq!(first_frame_slot(&mem, false, true)?, None);
        Ok(())
    }

    #[test]
    fn changed_state_key_selects_another_pipeline() {
        let mut key = PipelineKey {
            layout: (vec![(2, vk::DescriptorType::SAMPLED_IMAGE, 16, vk::ShaderStageFlags::FRAGMENT, None)], vec![], vec![]),
            program: ProgramKey { image: 1, device: vk::Device::null(), readiness: 2, effect: 3, technique: 4, variation: 0, selection: mesh_draw::Selection::Direct, comps: binder::CompSignature::default() },
            attach: Attachments { colors: vec![vk::Format::R8G8B8A8_UNORM], depth: vk::Format::UNDEFINED, stencil: vk::Format::UNDEFINED },
            state: InternerState { color_key: [0; 0x44], depth_key: [0; 24], raster_key: [0; 16], write_mask: 15,
                stencil_reference: 0, blend_constants: [0; 4] },
        };
        let mut cache = HashMap::from([(key.clone(), 1)]);
        assert_eq!(cache.get(&key), Some(&1));
        for selection in [mesh_draw::Selection::ModelBaseCube, mesh_draw::Selection::Model, mesh_draw::Selection::Proxy, mesh_draw::Selection::Cleared] {
            key.program.selection = selection;
            assert_eq!(cache.get(&key), None);
        }
        key.program.selection = mesh_draw::Selection::Direct;
        key.layout.0[0].2 += 1;
        assert_eq!(cache.get(&key), None);
        key.layout.0[0].2 -= 1;
        assert_eq!(cache.get(&key), Some(&1));
        key.state.write_mask = 7;
        assert_eq!(cache.get(&key), None);
        assert_eq!(*cache.entry(key.clone()).or_insert(2), 2);
        assert_eq!(cache.len(), 2);
        // A draw binding a UINT view selects its own lowered program and pipeline.
        let uint = binder::CompSignature(vec![binder::CompHint {
            stage: vk::ShaderStageFlags::MESH_EXT.as_raw(), path: "USER[2]+0x40".into(), comp: sv_shader::Comp::Uint, storage: None,
        }]);
        let mut variant = key.clone();
        variant.program.comps = uint.clone();
        assert_eq!(cache.get(&variant), None);
        let programs = HashMap::from([(key.program.clone(), 1)]);
        assert_eq!(programs.get(&variant.program), None);
        let mut sint = variant.clone();
        sint.program.comps.0[0].comp = sv_shader::Comp::Sint;
        assert_ne!(sint, variant);
        variant.program.comps = binder::CompSignature::default();
        assert_eq!(cache.get(&variant), Some(&2));
    }
}
