//! Generic native owner of the scheduled compute-item dispatch `RecordScheduledItemComputeDispatch`
//! (`00920B80`, entry-cut to `skylinevice_menu_emit(DISPATCH)`), shared by every engine compute
//! item: the projected-decal readers (`03183847..`, `08542770`), the VFX triangle clip
//! (`082043C0`), the hair key-bank mip item (`02499A20`) and every other caller that selects a
//! native effect stage. Contract: `integ/r267:docs/engine/boundary-coverage/contracts/t_74ef6494.md`.
//!
//! # What a scheduled compute item is
//!
//! Not a queue record: it is the renderer context at the moment of `00920B80(ctx, gx, gy, gz)`.
//!
//! * program: `ctx+0x10` = the compute stage `+C60[row+5]` of the effect object the caller selected
//!   (inlined technique select, `08542770.c`: `ctx+0x10 = effect[396][cell[5]]`, technique cell at
//!   `ctx+74136`). The stage must be one the row-180 pass-table owner published
//!   ([`native_compute_stage`]); effects in [`STUBBED_EFFECTS`] publish zeroed stage shells, so the
//!   callers' inlined stage compare (`[stage+0xD0..0xE8]`, `+0xF0..0xF3`) reads a null pointer and
//!   takes its conservative "differs" arm.
//! * bindings: the ctx slot tables A/B (`0x40`), C/D (`0x39C0`), F (`0x5540`) and their pending
//!   cells, through `startup_reader_draws::classify_slot` (`compute_descriptors`), including
//!   images (`02499A20` mip chain) and the typed-buffer strides of the ctx-inline structured
//!   CPU binds (`082043C0`: `00933580(ctx, sem, ptr, 52*n, 52)`).
//! * user values: the compute mirror at `ctx+0x1E6A8` (16 dwords).
//! * groups: `a2, a3, a4` of `00920B80`.
//!
//! # Null renderer context (t_c2645562, t_44dcb2dd)
//!
//! In world the context is null (`docs/design/renderer-context.md`): every field above lives in
//! the native compute item of the current recording scope instead, built by the item entry cuts
//! through `startup_compute_item` (see that module's header for ownership and lifetime).
//! [`dispatch_item`] records one dispatch from an owned snapshot of that item: the **typed**
//! selected program (`SelectedProgram`: retained readiness + compute `StageId`, never a stage
//! address), the binds of the owner's `BindTables` compute domain
//! (`startup_reader_draws::compute_descriptors_native`), the user values from the item's user
//! dwords (a dword the program reads that the item never set is a refusal), on the calling
//! thread's active native frame recording, checked against the scope's frame generation. The
//! item stays (stock retains stage and binds across dispatches). [`dispatch`] with `ctx == 0`
//! (stock `00920B80` callers) dispatches the current scope's item the same way. With a context
//! (menu / decal routes) nothing changed.
//!
//! The stage is lowered by `sv-shader` (`binder::lower_pass`), joined with its FXDB slot link
//! (`link_compute_stage`) by the shared binder (`binder::plan`) and recorded as one native Vulkan
//! compute pipeline on the context's deferred recording.
//!
//! # Outcomes
//!
//! * stage not published by a native owner: `STOCK` (unchanged stock emitter).
//! * native stage whose program does not lower, whose plan or bindings cannot be served, or whose
//!   inputs are not native at dispatch: logged once by effect/stage, the dispatch is skipped
//!   (`NATIVE`, no work). Never a console fallthrough.
//! * `meshlet_culling` (`AggregateComputePassObjectFamily`, `063EE530`): its slot-C record is a
//!   console V# the caller writes into the ctx and its `a2` handle meaning is unrecovered; logged
//!   once and skipped.

use crate::startup_compute_item::{Admission, ItemCx, ItemTables, run_entry};
use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use sv_frame::FrameGeneration;
use sv_frame::renderer_context::{DispatchItem, SelectedProgram};
use crate::startup_native_pass_slots::{engine_semantic_id, link_compute_stage};
use crate::startup_output::startup_row180_passtables::native_compute_stage;
use crate::startup_reader_chokes::{ImageUse, Lease, Recording};
use crate::startup_reader_draws::{ComputeBinds, DescriptorResource, DescriptorWrite, SlotKey};
use crate::startup_sv_pixel_binding::binder::{self, BindPlan, Layouts, LoweredStage, PassUserData, Source};
use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const STOCK: u32 = 0;
const NATIVE: u32 = 1;
/// Compute mirror of the user-data setters (`startup_ctx_interface::Lane::Compute`).
const CTX_COMPUTE_MIRROR: usize = 0x1e6a8;
const CTX_STAGE: usize = 0x10;
const USER_DWORDS: usize = 16;

/// Effects whose `+C60` compute entries are published as zeroed stage shells
/// (`retain_effect_stubbed`) by every path that publishes them, including the effect registry.
/// Their compute stages are selected by inlined technique selects that compare stage objects
/// (`08542770`, `02499A20`, `082043C0`, `063EE530`, the decal readers).
pub(crate) const STUBBED_EFFECTS: [&str; 6] = [
    "vfx_proj_decal_hit_detection",
    "vfx_proj_decal_trail",
    "vfx_proj_decal_vbuffer",
    // g_VfxTriangleClipEffect 0D173B58 (InitVfxTriangleClipEffect 03C59DE0, literal at 09C68E55).
    "vfx_triangleClip",
    // AggregateComputePassObjectFamily 0BDB0488 (store after 03948FC0 at 0299420E).
    "meshlet_culling",
    // InitVolumeAtlasUtilsEffect 0299CE70 (store at 0299CF0C into 0BF04ED8): its +C60 stages are
    // copied into the hair key-bank mip item (item+1C8/+1D0) the native mip region selects by
    // its typed tuple; no Rust stage address goes into the title item.
    "volume_atlas_utils",
];

/// Effects whose items reach `00920B80` with inputs the owner cannot recover (logged, skipped).
const OUT_OF_SCOPE: [(&str, &str); 1] = [(
    "meshlet_culling",
    "063EE530 aggregate item: a2 handle unrecovered and its slot-C record is a console V# written into the ctx",
)];

/// Whether `name` must be published with zeroed compute stage shells.
pub(crate) fn stub_compute(name: &str) -> bool {
    STUBBED_EFFECTS.contains(&name)
}

/// CPU side of one program: lowered SPIR-V, bind plan, and the typed-buffer stride fields.
struct Route {
    name: &'static str,
    id: StageId,
    stage: LoweredStage,
    plan: BindPlan,
    keys: Vec<SlotKey>,
    /// `buffer_stride_N` push fields the plan kept: (absolute push dword, planned binding).
    strides: Vec<(u32, u32)>,
    gpu: Mutex<Option<Arc<Gpu>>>,
}

/// Device objects of one route; retired with the device ([`retire_device`]).
struct Gpu {
    device: Device,
    layouts: Layouts,
    pipeline: vk::Pipeline,
    max_groups: [u32; 3],
}

impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe { self.device.destroy_pipeline(self.pipeline, None) };
    }
}

struct PoolLease {
    device: Device,
    pool: vk::DescriptorPool,
}

impl Drop for PoolLease {
    fn drop(&mut self) {
        unsafe { self.device.destroy_descriptor_pool(self.pool, None) };
    }
}

type RouteKey = (usize, &'static str, StageId);
static ROUTES: Mutex<Option<HashMap<RouteKey, Result<Arc<Route>, String>>>> = Mutex::new(None);

/// Enabled shader features of the renderer device (CPU lowering policy).
fn enabled_features() -> Result<crate::vk_device::EnabledShaderFeatures> {
    let guard = crate::vk_device::lock_renderer_pool()?;
    let pool = guard
        .as_ref()
        .context("no renderer device for the compute-item lowering")?;
    Ok(pool.enabled_shader_features)
}

/// Planned binding of a reflected `buffer_stride_<local>` field of the single compute stage.
fn stride_binding(plan: &BindPlan, name: &str) -> Option<u32> {
    let local: u32 = name.strip_prefix("buffer_stride_")?.parse().ok()?;
    plan.stages
        .first()?
        .remap
        .iter()
        .find_map(|&(from, to)| (from == local).then_some(to))
}

fn build_route(image: usize, name: &'static str, ready: &Arc<EffectReadiness>, id: StageId) -> Result<Arc<Route>> {
    ensure!(id.family == 5, "{name}: stage {}-{} is not compute", id.family, id.ordinal);
    let enabled = enabled_features()?;
    let pass = PassStages::Compute(id);
    let mut stages = binder::lower_pass(ready, &pass, enabled)
        .with_context(|| format!("{name} CS {} does not lower", id.ordinal))?;
    ensure!(stages.len() == 1, "{name} CS {}: expected one compute stage", id.ordinal);
    let stage = stages.remove(0);
    ensure!(stage.flags == vk::ShaderStageFlags::COMPUTE, "{name}: lowered stage is not compute");
    ensure!(stage.lowered.workgroup.is_some(), "{name} CS {}: lowered program has no workgroup", id.ordinal);
    let entry = ready
        .effect(name)
        .with_context(|| format!("{name}: effect left the mounted readiness"))?;
    let link = link_compute_stage(ready, entry, name, id, &mut |class, hash| {
        engine_semantic_id(image, class, hash)
    })?;
    let user = PassUserData::from_link_bytes(link.user)?;
    let keys = link.keys();
    let plan = binder::plan(&user, &keys, &[stage.program()])
        .with_context(|| format!("{name} CS {}: binder join", id.ordinal))?;
    // A kept `buffer_stride_N` field is an owner claim the typed buffer owner serves at dispatch
    // (`ComputeBinds::strides`); every other claim is a binding no engine slot serves.
    let unserved: Vec<_> = plan
        .owner_claims
        .iter()
        .filter(|(_, what)| !what.starts_with("push stride"))
        .collect();
    ensure!(unserved.is_empty(), "{name} CS {}: bindings no engine slot serves: {unserved:?}", id.ordinal);
    ensure!(
        !plan
            .bindings
            .iter()
            .any(|b| matches!(b.source, Source::GlobalSamplers | Source::GlobalSamplerCount)),
        "{name} CS {}: reads the global sampler bank (no compute-item bank owner)",
        id.ordinal
    );
    let mut strides = Vec::new();
    for stage_plan in &plan.stages {
        for (field, at) in &stage_plan.strides {
            let binding = stride_binding(&plan, field)
                .with_context(|| format!("{name} CS {}: stride field {field} has no planned binding", id.ordinal))?;
            strides.push((*at, binding));
        }
    }
    Ok(Arc::new(Route { name, id, stage, plan, keys, strides, gpu: Mutex::new(None) }))
}

fn route(image: usize, name: &'static str, ready: &Arc<EffectReadiness>, id: StageId) -> Result<Arc<Route>> {
    let key = (image, name, id);
    {
        let routes = ROUTES.lock().ok().context("compute-item routes poisoned")?;
        if let Some(known) = routes.as_ref().and_then(|m| m.get(&key)) {
            return known.clone().map_err(anyhow::Error::msg);
        }
    }
    let built = build_route(image, name, ready, id).map_err(|e| format!("{e:#}"));
    let mut routes = ROUTES.lock().ok().context("compute-item routes poisoned")?;
    routes
        .get_or_insert_with(HashMap::new)
        .insert(key, built.clone());
    built.map_err(anyhow::Error::msg)
}

/// Reader-time check (projected decals): the program of `id` lowers and its plan is servable.
pub(crate) fn check_route(image: usize, name: &'static str, ready: &Arc<EffectReadiness>, id: StageId) -> Result<()> {
    route(image, name, ready, id).map(drop)
}

/// Preflight of a selected item program before any item mutation: the program lowers and its
/// reflected descriptor plan is one the generic recorder serves. A named refusal otherwise.
pub(crate) fn preflight(image: usize, program: &SelectedProgram) -> Result<()> {
    route(image, program.name, &program.ready, program.stage).with_context(|| format!("{program:?}: descriptor plan unsupported by the compute-item recorder"))?;
    Ok(())
}

pub(crate) fn float_modes_supported(spirv: &[u32], fp: &vk::PhysicalDeviceFloatControlsProperties<'_>) -> Result<()> {
    let mut at = 5;
    while at < spirv.len() {
        let word = spirv[at];
        let (count, opcode) = ((word >> 16) as usize, word & 0xffff);
        ensure!(count != 0 && at + count <= spirv.len(), "malformed SPIR-V");
        // OpExecutionMode %entry mode ... ; float controls are 4459..=4463 with a width operand.
        if opcode == 16 && count >= 4 && (4459..=4463).contains(&spirv[at + 2]) {
            let (mode, width) = (spirv[at + 2], spirv[at + 3]);
            let ok = match (mode, width) {
                (4459, 16) => fp.shader_denorm_preserve_float16 == vk::TRUE,
                (4459, 32) => fp.shader_denorm_preserve_float32 == vk::TRUE,
                (4459, 64) => fp.shader_denorm_preserve_float64 == vk::TRUE,
                (4460, 16) => fp.shader_denorm_flush_to_zero_float16 == vk::TRUE,
                (4460, 32) => fp.shader_denorm_flush_to_zero_float32 == vk::TRUE,
                (4460, 64) => fp.shader_denorm_flush_to_zero_float64 == vk::TRUE,
                (4461, 16) => fp.shader_signed_zero_inf_nan_preserve_float16 == vk::TRUE,
                (4461, 32) => fp.shader_signed_zero_inf_nan_preserve_float32 == vk::TRUE,
                (4461, 64) => fp.shader_signed_zero_inf_nan_preserve_float64 == vk::TRUE,
                (4462, 16) => fp.shader_rounding_mode_rte_float16 == vk::TRUE,
                (4462, 32) => fp.shader_rounding_mode_rte_float32 == vk::TRUE,
                (4462, 64) => fp.shader_rounding_mode_rte_float64 == vk::TRUE,
                (4463, 16) => fp.shader_rounding_mode_rtz_float16 == vk::TRUE,
                (4463, 32) => fp.shader_rounding_mode_rtz_float32 == vk::TRUE,
                (4463, 64) => fp.shader_rounding_mode_rtz_float64 == vk::TRUE,
                _ => false,
            };
            ensure!(ok, "float execution mode {mode} (width {width}) is not supported by this device");
        }
        at += count;
    }
    Ok(())
}

/// # Safety
/// `device` is the recording's device.
unsafe fn build_gpu(device: &Device, route: &Route) -> Result<Gpu> {
    let (limits, fp) = {
        let guard = crate::vk_device::lock_renderer_pool()?;
        let pool = guard.as_ref().context("missing renderer for the compute-item pass")?;
        ensure!(pool.device.handle() == device.handle(), "compute-item pass has a different Vulkan owner");
        let mut fp = vk::PhysicalDeviceFloatControlsProperties::default();
        let mut props = vk::PhysicalDeviceProperties2::default().push_next(&mut fp);
        unsafe { pool.owner.instance.get_physical_device_properties2(pool.physical, &mut props) };
        let limits = props.properties.limits;
        (limits, fp)
    };
    let lowered = &route.stage.lowered;
    let [x, y, z] = lowered.workgroup.context("lowered compute program has no workgroup")?;
    ensure!(
        x <= limits.max_compute_work_group_size[0]
            && y <= limits.max_compute_work_group_size[1]
            && z <= limits.max_compute_work_group_size[2]
            && u64::from(x) * u64::from(y) * u64::from(z) <= u64::from(limits.max_compute_work_group_invocations)
            && lowered.uses_lds_dwords.saturating_mul(4) <= limits.max_compute_shared_memory_size,
        "{} CS {} exceeds device workgroup/shared-memory limits",
        route.name,
        route.id.ordinal
    );
    float_modes_supported(&lowered.spirv, &fp)?;
    let programs = [route.stage.program()];
    let code = binder::relocated_modules(&route.plan, &programs)?;
    let (_, words) = code.first().context("missing relocated compute module")?;
    let layouts = unsafe { binder::create_layouts(device, &route.plan)? };
    let module = unsafe { device.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(words), None)? };
    let mut subgroup = lowered
        .required_subgroup_size
        .map(|size| vk::PipelineShaderStageRequiredSubgroupSizeCreateInfo::default().required_subgroup_size(size));
    let mut stage = vk::PipelineShaderStageCreateInfo::default()
        .stage(vk::ShaderStageFlags::COMPUTE)
        .module(module)
        .name(c"main");
    if let Some(subgroup) = subgroup.as_mut() {
        stage = stage.push_next(subgroup);
    }
    let info = vk::ComputePipelineCreateInfo::default()
        .stage(stage)
        .layout(layouts.pipeline_layout);
    let result = unsafe { device.create_compute_pipelines(vk::PipelineCache::null(), &[info], None) };
    unsafe { device.destroy_shader_module(module, None) };
    let pipeline = match result {
        Ok(handles) => handles[0],
        Err((partial, error)) => {
            for pipeline in partial {
                unsafe { device.destroy_pipeline(pipeline, None) };
            }
            return Err(error).with_context(|| format!("{} CS {} compute pipeline", route.name, route.id.ordinal));
        }
    };
    Ok(Gpu { device: device.clone(), layouts, pipeline, max_groups: limits.max_compute_work_group_count })
}

fn gpu(route: &Route, device: &Device) -> Result<Arc<Gpu>> {
    let mut slot = route.gpu.lock().ok().context("compute-item gpu slot poisoned")?;
    if let Some(gpu) = slot.as_ref() {
        ensure!(gpu.device.handle() == device.handle(), "compute-item pipeline belongs to another device");
        return Ok(gpu.clone());
    }
    let built = Arc::new(unsafe { build_gpu(device, route)? });
    *slot = Some(built.clone());
    Ok(built)
}

/// Device teardown: drop every cached route (and with it its pipeline) while the device is idle.
pub(crate) fn retire_device() -> bool {
    let mut routes = ROUTES.lock().unwrap_or_else(|e| e.into_inner());
    routes.take().is_some_and(|m| !m.is_empty())
}

unsafe fn rd<T: Copy>(address: usize) -> T {
    unsafe { (address as *const T).read_unaligned() }
}

/// Stable log key of one (effect, stage).
fn log_key(name: &str, id: StageId) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in name.bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    h ^ (u64::from(id.family) << 56) ^ u64::from(id.ordinal)
}

/// Shared dispatch entry hook (`startup_menu_emitters::dispatch`, no scoped pass). `STOCK` = the
/// stage at `ctx+0x10` is not a native effect stage: the caller continues with the stock emitter.
/// `NATIVE` = recorded, no work, or skipped with a log-once line (never a console dispatch).
///
/// # Safety
/// `ctx` is the live renderer context of the calling thread; `image` the mapped title image.
pub(crate) unsafe fn dispatch(image: usize, ctx: usize, groups: [u32; 3]) -> Result<u32> {
    if ctx == 0 {
        // No renderer context: the item of the current recording scope (a named skip without one).
        if let Err(error) = run_entry(image, 0x0092_0B80, Admission::Consume, |cx| dispatch_item(cx, groups)) {
            sv_core::startup_guard_log::observe_once("compute-item null-context dispatch skipped", u64::from(groups[0]) << 32 | u64::from(groups[2]), || {
                format!("00920B80 without renderer context: dispatch {groups:?} skipped (no console context to fall through to): {error:#}")
            });
        }
        return Ok(NATIVE);
    }
    let stage = unsafe { rd::<usize>(ctx + CTX_STAGE) };
    let Some((name, ready, id, shell)) = native_compute_stage(image, stage) else {
        return Ok(STOCK);
    };
    if !admit(name, id, shell, groups) {
        return Ok(NATIVE);
    }
    if let Err(error) = unsafe { serve(image, ctx, name, &ready, id, groups) } {
        sv_core::startup_guard_log::observe_once("compute-item skipped", log_key(name, id), || {
            format!("{name} CS {} dispatch {groups:?} skipped (no console fallthrough): {error:#}", id.ordinal)
        });
    }
    Ok(NATIVE)
}

/// Out-of-scope items are skipped; an unstubbed stage is served and named. `false` = skip.
fn admit(name: &'static str, id: StageId, shell: bool, groups: [u32; 3]) -> bool {
    if let Some((_, why)) = OUT_OF_SCOPE.iter().find(|(n, _)| *n == name) {
        sv_core::startup_guard_log::observe_once("compute-item out of scope", log_key(name, id), || {
            format!("{name} CS {} dispatch {groups:?} skipped: {why}", id.ordinal)
        });
        return false;
    }
    if !shell {
        // The effect was published with Rust stage addresses: the callers' inlined stage compare
        // read a Rust object at +0xD0. Serve the dispatch, name the effect for STUBBED_EFFECTS.
        sv_core::startup_guard_log::observe_once("compute-item unstubbed stage", log_key(name, id), || {
            format!("{name} CS {} reached 00920B80 without a zeroed stage shell; add it to STUBBED_EFFECTS", id.ordinal)
        });
    }
    true
}

/// `ctx == 0` dispatch of the current scope's item (`cx`): an owned snapshot of the sticky item,
/// recorded synchronously on this worker's active native recording, which must be the scope's
/// frame generation. `Err` = nothing recorded (the calling entry rolls back its own mutations; the
/// item itself is not consumed).
pub(crate) fn dispatch_item(cx: &ItemCx, groups: [u32; 3]) -> Result<()> {
    // t_9035cb1c finding 2: state found stale at entry was dropped; refuse by name first.
    if cx.stale().is_some() {
        cx.check_recording()?;
    }
    let item = cx.snapshot();
    let selected = item
        .selected
        .clone()
        .with_context(|| format!("dispatch {groups:?} of a compute item that selected no program"))?;
    if let Some((_, why)) = OUT_OF_SCOPE.iter().find(|(n, _)| *n == selected.name) {
        bail!("{selected:?} dispatch {groups:?} out of scope: {why}");
    }
    let route = route(cx.image, selected.name, &selected.ready, selected.stage)?;
    if groups.contains(&0) {
        // 00920B80 with an empty grid emits nothing.
        return Ok(());
    }
    ensure!(cx.active.is_some(), "compute item without an active native recording on this worker");
    // The item belongs to the recording of its first mutation; another one refuses by name and
    // drops the item (nothing consumed).
    let active = cx.check_recording()?;
    sv_frame::recording_scope::bind_frame(active)?;
    let image = cx.image;
    match cx.tables {
        ItemTables::Thread(key) => {
            let binds = crate::startup_reader_draws::compute_descriptors_native(image, key, &route.keys, &route.plan.slots)?;
            record_item(image, &route, binds, &item, groups, active)
        }
        // The job's JobServices tables: resolved and recorded when the job drains its FIFO
        // queue, after every publication queued before this dispatch (t_9035cb1c finding 4).
        ItemTables::Job { .. } => cx.read_tables(move |tables| {
            let binds = crate::startup_reader_draws::compute_descriptors_in(image, tables, &route.keys, &route.plan.slots)?;
            record_item(image, &route, binds, &item, groups, active)
        }),
    }
}

/// Record one resolved item dispatch on this worker's active recording, which must be `active`.
fn record_item(image: usize, route: &Arc<Route>, binds: ComputeBinds, item: &DispatchItem, groups: [u32; 3], active: FrameGeneration) -> Result<()> {
    let recorded = record_route(image, route, binds, &|dword| item.user_dword(dword), groups, &mut |work| {
        crate::startup_reader_chokes::try_with_recording(image, &mut |rec| {
            ensure!(rec.key == Some(active), "compute item state of recording {active:?} handed recording {:?}", rec.key);
            work(rec)
        })
    })?;
    ensure!(recorded, "compute item has no active native recording on this worker");
    Ok(())
}

/// # Safety
/// As [`dispatch`].
unsafe fn serve(
    image: usize,
    ctx: usize,
    name: &'static str,
    ready: &Arc<EffectReadiness>,
    id: StageId,
    groups: [u32; 3],
) -> Result<()> {
    let route = route(image, name, ready, id)?;
    if !unsafe { crate::startup_menu_emitters::compute_pending_state_ok(image, ctx)? } {
        // 00920C63 takes the no-packet return.
        return Ok(());
    }
    if groups.contains(&0) {
        return Ok(());
    }
    let mirror: [u32; USER_DWORDS] =
        std::array::from_fn(|k| unsafe { rd::<u32>(ctx + CTX_COMPUTE_MIRROR + 4 * k) });
    let binds = unsafe { crate::startup_reader_draws::compute_descriptors(image, ctx, &route.keys, &route.plan.slots)? };
    let recorded = record_route(image, &route, binds, &|dword| mirror.get(dword).copied(), groups, &mut |work| {
        crate::startup_output::deferred_recorder(image, ctx, work)
    })?;
    ensure!(recorded, "compute item has no active recording for this context");
    Ok(())
}

type RecordWork<'w> = dyn FnMut(&mut Recording<'_>) -> Result<()> + 'w;

/// Bind checks, push values (`user` = the item's user dword source) and the recording of one
/// routed compute dispatch on the recording `run` supplies (`Ok(false)` = no recording).
fn record_route(
    image: usize,
    route: &Arc<Route>,
    binds: ComputeBinds,
    user: &dyn Fn(usize) -> Option<u32>,
    groups: [u32; 3],
    run: &mut dyn FnMut(&mut RecordWork<'_>) -> Result<bool>,
) -> Result<bool> {
    for (key, binding, native) in &binds.natives {
        let planned = route
            .plan
            .bindings
            .iter()
            .find(|b| b.binding == *binding)
            .with_context(|| format!("{key:?}: no planned binding {binding}"))?;
        binder::check_native(planned, native).with_context(|| format!("{key:?}"))?;
    }
    let strides = stride_values(&route, &binds)?;
    let user_len = route.plan.stages.first().map_or(0, |s| s.user.len());
    let push = route
        .plan
        .push(|_, dword| {
            let dword = usize::from(dword);
            if dword < user_len {
                user(dword)
            } else {
                strides.iter().find(|(at, _)| *at as usize == dword).map(|&(_, s)| s)
            }
        })
        .with_context(|| format!("{} CS {} push values", route.name, route.id.ordinal))?;
    let mut writes = binds.writes;
    let leases = binds.leases;
    run(&mut |rec| {
        // Owned constant copies the dispatch read stay alive until this recording retires
        // (t_47b44aa2 finding 1).
        for lease in &leases {
            (rec.retain)(lease.clone())?;
        }
        unsafe { record(rec, image, route, &mut writes, &push, groups) }
    })
}

/// `(absolute push dword, stride)` for every kept stride field, from the typed buffer owner of
/// the binding it describes. A stride the owner does not know is a refusal, never a default.
fn stride_values(route: &Route, binds: &ComputeBinds) -> Result<Vec<(u32, u32)>> {
    route
        .strides
        .iter()
        .map(|&(at, binding)| {
            let stride = binds
                .strides
                .iter()
                .find(|(b, _)| *b == binding)
                .map(|&(_, s)| s)
                .with_context(|| format!("binding {binding}: no typed buffer owner supplies its stride (push dword {at})"))?;
            ensure!(stride != 0, "binding {binding}: zero stride");
            Ok((at, stride))
        })
        .collect()
}

unsafe fn record(
    rec: &mut Recording<'_>,
    image: usize,
    route: &Arc<Route>,
    writes: &mut [DescriptorWrite],
    push: &[(vk::ShaderStageFlags, u32, Vec<u8>)],
    groups: [u32; 3],
) -> Result<()> {
    // `Recording::dynamic_rendering` is the recorder's capability flag (the frame recorder always
    // sets it); native passes open and close their own rendering scope inside one call, so none is
    // open here (same as `prepare_compute_images`, r443a 0287118D). Refusing on it refused every
    // null-context item dispatch.
    let gpu = gpu(route, rec.device)?;
    ensure!(
        groups.into_iter().zip(gpu.max_groups).all(|(g, max)| g <= max),
        "{} CS {}: group count {groups:?} exceeds device limits {:?}",
        route.name,
        route.id.ordinal,
        gpu.max_groups
    );
    crate::startup_reader_draws::prepare_compute_images(rec, image, writes)?;
    let device = rec.device;
    (rec.retain)(gpu.clone() as Lease)?;
    let mut sets = Vec::new();
    if gpu.layouts.set_layout != vk::DescriptorSetLayout::null() {
        let mut sizes: Vec<vk::DescriptorPoolSize> = Vec::new();
        for write in writes.iter() {
            match sizes.iter_mut().find(|s| s.ty == write.ty) {
                Some(size) => size.descriptor_count += 1,
                None => sizes.push(vk::DescriptorPoolSize { ty: write.ty, descriptor_count: 1 }),
            }
        }
        if !gpu.layouts.samplers.is_empty() {
            let count = u32::try_from(gpu.layouts.samplers.len())?;
            match sizes.iter_mut().find(|s| s.ty == vk::DescriptorType::SAMPLER) {
                Some(size) => size.descriptor_count += count,
                None => sizes.push(vk::DescriptorPoolSize { ty: vk::DescriptorType::SAMPLER, descriptor_count: count }),
            }
        }
        ensure!(!sizes.is_empty(), "compute-item set layout without descriptor writes");
        let pool = unsafe {
            device.create_descriptor_pool(
                &vk::DescriptorPoolCreateInfo::default().max_sets(1).pool_sizes(&sizes),
                None,
            )?
        };
        (rec.retain)(Arc::new(PoolLease { device: device.clone(), pool }))?;
        sets = unsafe {
            device.allocate_descriptor_sets(
                &vk::DescriptorSetAllocateInfo::default()
                    .descriptor_pool(pool)
                    .set_layouts(&[gpu.layouts.set_layout]),
            )?
        };
        let mut buffers: Vec<(u32, vk::DescriptorType, vk::DescriptorBufferInfo)> = Vec::new();
        let mut texels: Vec<(u32, vk::DescriptorType, vk::BufferView)> = Vec::new();
        let mut images: Vec<(u32, vk::DescriptorType, vk::DescriptorImageInfo)> = Vec::new();
        for write in writes.iter() {
            ensure!(write.set == 0, "compute-item descriptor in set {}", write.set);
            match &write.resource {
                DescriptorResource::Buffer(slice) => {
                    (rec.retain)(slice.lease.clone())?;
                    buffers.push((
                        write.binding,
                        write.ty,
                        vk::DescriptorBufferInfo { buffer: slice.buffer, offset: slice.offset, range: slice.range },
                    ));
                }
                DescriptorResource::Texel(texel) => {
                    (rec.retain)(texel.lease.clone())?;
                    texels.push((write.binding, write.ty, texel.view));
                }
                DescriptorResource::Image { binding, layout_use } => {
                    let crate::startup_reader_chokes::NativeBinding::Image { view, lease, .. } = binding else {
                        bail!("buffer in a compute image descriptor (binding {})", write.binding)
                    };
                    (rec.retain)(lease.clone())?;
                    let layout = match layout_use {
                        ImageUse::ComputeStorageReadWrite | ImageUse::ComputeStorageWrite | ImageUse::Storage | ImageUse::ComputeSampledGeneral => {
                            vk::ImageLayout::GENERAL
                        }
                        _ => vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                    };
                    images.push((
                        write.binding,
                        write.ty,
                        vk::DescriptorImageInfo { sampler: write.sampler, image_view: *view, image_layout: layout },
                    ));
                }
                _ => bail!("compute item admits buffer, texel and image descriptors only (binding {})", write.binding),
            }
        }
        let mut updates = Vec::new();
        for (binding, ty, info) in &buffers {
            updates.push(
                vk::WriteDescriptorSet::default()
                    .dst_set(sets[0])
                    .dst_binding(*binding)
                    .descriptor_type(*ty)
                    .buffer_info(std::slice::from_ref(info)),
            );
        }
        for (binding, ty, view) in &texels {
            updates.push(
                vk::WriteDescriptorSet::default()
                    .dst_set(sets[0])
                    .dst_binding(*binding)
                    .descriptor_type(*ty)
                    .texel_buffer_view(std::slice::from_ref(view)),
            );
        }
        for (binding, ty, info) in &images {
            updates.push(
                vk::WriteDescriptorSet::default()
                    .dst_set(sets[0])
                    .dst_binding(*binding)
                    .descriptor_type(*ty)
                    .image_info(std::slice::from_ref(info)),
            );
        }
        unsafe { device.update_descriptor_sets(&updates, &[]) };
    }
    let before = vk::MemoryBarrier2::default()
        .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
        .src_access_mask(vk::AccessFlags2::MEMORY_WRITE)
        .dst_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
        .dst_access_mask(
            vk::AccessFlags2::SHADER_STORAGE_READ
                | vk::AccessFlags2::SHADER_STORAGE_WRITE
                | vk::AccessFlags2::UNIFORM_READ
                | vk::AccessFlags2::SHADER_SAMPLED_READ,
        );
    let after = vk::MemoryBarrier2::default()
        .src_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
        .src_access_mask(vk::AccessFlags2::SHADER_STORAGE_WRITE)
        .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
        .dst_access_mask(vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE);
    unsafe {
        let cb = rec.command;
        device.cmd_pipeline_barrier2(cb, &vk::DependencyInfo::default().memory_barriers(&[before]));
        device.cmd_bind_pipeline(cb, vk::PipelineBindPoint::COMPUTE, gpu.pipeline);
        if !sets.is_empty() {
            device.cmd_bind_descriptor_sets(cb, vk::PipelineBindPoint::COMPUTE, gpu.layouts.pipeline_layout, 0, &sets, &[]);
        }
        for (stages, offset, bytes) in push {
            device.cmd_push_constants(cb, gpu.layouts.pipeline_layout, *stages, *offset, bytes);
        }
        device.cmd_dispatch(cb, groups[0], groups[1], groups[2]);
        device.cmd_pipeline_barrier2(cb, &vk::DependencyInfo::default().memory_barriers(&[after]));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn float_mode_scan_rejects_unsupported_width() {
        // OpExecutionMode %1 DenormFlushToZero 32
        let spirv = [0x0723_0203, 0x0001_0600, 0, 8, 0, (4 << 16) | 16, 1, 4460, 32];
        let none = vk::PhysicalDeviceFloatControlsProperties::default();
        assert!(float_modes_supported(&spirv, &none).is_err());
        let ok = vk::PhysicalDeviceFloatControlsProperties::default().shader_denorm_flush_to_zero_float32(true);
        assert!(float_modes_supported(&spirv, &ok).is_ok());
    }

    #[test]
    fn stubbed_effects_cover_decals_and_item_effects() {
        for name in ["vfx_proj_decal_hit_detection", "vfx_proj_decal_trail", "vfx_proj_decal_vbuffer", "vfx_triangleClip", "meshlet_culling", "volume_atlas_utils"] {
            assert!(stub_compute(name), "{name}");
        }
        assert!(!stub_compute("ShallowWaterSim"));
        assert!(OUT_OF_SCOPE.iter().all(|(n, _)| stub_compute(n)));
    }

    #[test]
    fn null_context_dispatch_without_scope_or_program_is_a_named_skip() {
        use crate::startup_compute_item as item;
        use sv_frame::recording_scope::{BindOwner, Domain, Producer, ScopeRequest, with_native_recording};
        std::thread::spawn(|| {
            // No scope: NATIVE (never STOCK, there is no context to fall to), nothing created.
            assert_eq!(unsafe { dispatch(0x4000_0000, 0, [1, 1, 1]) }.unwrap(), NATIVE);
            let request = ScopeRequest {
                image: 0x4000_0000,
                frame: None,
                domain: Domain::Unspecified,
                bind_owner: BindOwner::ActiveFrame,
                producer: Producer::StockJob { fn_va: 0x0318_0380, serial: 1 },
            };
            with_native_recording(request, || {
                // In a scope but no program selected: an error for the entry, NATIVE for the cut.
                let err = item::run_entry(0x4000_0000, 0x0854_2770, item::Admission::Consume, |cx| dispatch_item(cx, [2, 1, 1])).unwrap_err();
                assert!(format!("{err:#}").contains("selected no program"), "{err:#}");
                assert_eq!(unsafe { dispatch(0x4000_0000, 0, [2, 1, 1]) }.unwrap(), NATIVE);
            });
        })
        .join()
        .unwrap();
    }

    #[test]
    fn log_keys_separate_stages() {
        let a = StageId { family: 5, ordinal: 1 };
        let b = StageId { family: 5, ordinal: 2 };
        assert_ne!(log_key("vfx_triangleClip", a), log_key("vfx_triangleClip", b));
        assert_ne!(log_key("vfx_triangleClip", a), log_key("meshlet_culling", a));
    }
}
