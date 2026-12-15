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
//! * groups: `a2, a3, a4` of `00920B80` or the first 12 bytes of the grid root at `08543148`.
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
use sv_prim::bind_tables::{BindTables, SlotClass};
use sv_prim::startup_prim_rawview::RootBacking;
use sv_frame::FrameGeneration;
use sv_frame::renderer_context::{DispatchItem, SelectedProgram};
use crate::startup_native_pass_slots::{engine_semantic_id, link_compute_stage};
use crate::startup_output::startup_row180_passtables::native_compute_stage;
use crate::startup_reader_chokes::{ImageUse, Lease, Recording};
use crate::startup_reader_draws::{ComputeBinds, DescriptorResource, DescriptorWrite, SlotKey, StorageUse};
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
    capture: Option<crate::native_geometry::mesh_route::model_material::CaptureMaterial>,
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

/// (image, effect, stage, capture owner, per-dispatch component signature; empty = all-Float default).
type RouteKey = (usize, &'static str, StageId, bool, binder::CompSignature);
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

/// Take ownership only of the exact one-dword claims we can map to a compute
/// descriptor. The live binding must still supply a nonzero stride at every dispatch.
fn claim_compute_strides(plan: &mut BindPlan) -> Result<Vec<(u32, u32)>> {
    let mut strides = Vec::new();
    let mut served = Vec::new();
    for stage in &plan.stages {
        ensure!(stage.flags == vk::ShaderStageFlags::COMPUTE, "unexpected compute-item stage {:?}", stage.flags);
        for (field, at) in &stage.strides {
            let binding = stride_binding(plan, field)
                .with_context(|| format!("stride field {field} has no planned binding"))?;
            strides.push((*at, binding));
            served.push(format!("push stride {field} (1 dword at {at}): only its typed buffer owner supplies it"));
        }
    }
    plan.owner_claims.retain(|(stage, text)| *stage != vk::ShaderStageFlags::COMPUTE || !served.contains(text));
    ensure!(plan.owner_claims.is_empty(), "bindings no engine slot serves: {:?}", plan.owner_claims);
    Ok(strides)
}

fn build_route(
    image: usize, name: &'static str, ready: &Arc<EffectReadiness>, id: StageId, capture: bool, comps: &binder::CompSignature,
) -> Result<Arc<Route>> {
    ensure!(id.family == 5, "{name}: stage {}-{} is not compute", id.family, id.ordinal);
    let enabled = enabled_features()?;
    let pass = PassStages::Compute(id);
    let mut stages = binder::lower_pass_with(ready, &pass, enabled, comps)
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
    let planner = if capture { binder::plan_with_inline } else { binder::plan };
    let mut plan = planner(&user, &keys, &[stage.program()])
        .with_context(|| format!("{name} CS {}: binder join", id.ordinal))?;
    let capture = if capture {
        ensure!(enabled.runtime_descriptor_array() && enabled.sampled_image_array_non_uniform_indexing(),
            "meshlet capture requires sampled image array indexing");
        Some(crate::native_geometry::mesh_route::model_material::claim_capture(
            &user, &mut plan, &stage.program(), id.ordinal)?)
    } else { None };
    let strides = claim_compute_strides(&mut plan)
        .with_context(|| format!("{name} CS {}: compute binding ownership", id.ordinal))?;
    ensure!(
        !plan
            .bindings
            .iter()
            .any(|b| matches!(b.source, Source::GlobalSamplers | Source::GlobalSamplerCount)),
        "{name} CS {}: reads the global sampler bank (no compute-item bank owner)",
        id.ordinal
    );
    Ok(Arc::new(Route { name, id, stage, plan, keys, strides, capture, gpu: Mutex::new(None) }))
}

fn route(image: usize, name: &'static str, ready: &Arc<EffectReadiness>, id: StageId) -> Result<Arc<Route>> {
    route_for(image, name, ready, id, false, &binder::CompSignature::default())
}

/// Routes of a new component signature are lowered on first use and cached like the default.
fn route_for(
    image: usize, name: &'static str, ready: &Arc<EffectReadiness>, id: StageId, capture: bool, comps: &binder::CompSignature,
) -> Result<Arc<Route>> {
    let key = (image, name, id, capture, comps.clone());
    {
        let routes = ROUTES.lock().ok().context("compute-item routes poisoned")?;
        if let Some(known) = routes.as_ref().and_then(|m| m.get(&key)) {
            return known.clone().map_err(anyhow::Error::msg);
        }
    }
    let built = build_route(image, name, ready, id, capture, comps).map_err(|e| format!("{e:#}"));
    let mut routes = ROUTES.lock().ok().context("compute-item routes poisoned")?;
    routes
        .get_or_insert_with(HashMap::new)
        .insert(key, built.clone());
    built.map_err(anyhow::Error::msg)
}

/// Build the same cached compute route and device pipeline the item recorder
/// consumes. No descriptor sets, pushes or command-buffer work are implied.
pub(crate) fn prewarm(
    image: usize, name: &'static str, ready: &Arc<EffectReadiness>, id: StageId,
) -> Result<()> {
    let route = route(image, name, ready, id)?;
    // build_gpu queries the pool again. Release its lock before construction.
    let device = crate::vk_device::with_startup_device(|_, _, device| Ok(device.clone()))?;
    gpu(&route, &device).map(drop)
}

/// Resolve one capture block's descriptors on the default (all-Float) route, then select the
/// route of the block's component signature (lowered on first use) for its bound views.
/// The returned signature selects the same route in [`record_capture`].
pub(crate) fn prepare_capture(
    image: usize, name: &'static str, ready: &Arc<EffectReadiness>, id: StageId,
    mem: &crate::native_geometry::title_mem::ImageMemory, set: usize, effect: usize,
    vertex: Result<crate::startup_reader_draws::BufferSlice>, material: Result<(u8,Vec<u8>)>,
    slots: crate::native_geometry::meshlet_slots::Inputs<'_>,
) -> Result<(ComputeBinds, binder::CompSignature)> {
    let base = route_for(image, name, ready, id, true, &binder::CompSignature::default())?;
    let owner = base.capture.as_ref().context("missing capture plan")?;
    let (device, limits) = crate::vk_device::with_startup_device(|instance, physical, device| {
        Ok((device.clone(), unsafe { instance.get_physical_device_properties(physical) }.limits))
    })?;
    let mut plan = base.plan.clone();
    let sampler = owner.sampler_writes(image, &device);
    let texture = material.and_then(|(index, bytes)| {
        let user = owner.material_user(index)?;
        ensure!(user == 12, "capture material scalar USER{user}, expected 12");
        owner.writes(image, mem, set, effect, bytes, &mut plan, &limits)
    });
    let inline = vertex.and_then(|slice| {
        plan.bind_inline_buffers(|b, dword| {
            ensure!(dword == 8, "capture vertex USER{dword}");
            crate::native_geometry::inline_vertex::check_descriptor(&slice, b.ty, &limits)?;
            Ok(slice.clone())
        })
    });
    let vertex_ready = inline.is_ok();
    let mut writes = Vec::new();
    let mut shared = slots.resolve(&plan);
    let mut status = Vec::new();
    let mut failed = false;
    for (label, result) in [("sampler", sampler), ("material", texture), ("vertex", inline),
        ("slots", shared.as_mut().map(|b| std::mem::take(&mut b.writes)).map_err(|e| anyhow::anyhow!("{e:#}")))] {
        match result {
            Ok(items) => {
                status.push(format!("{label}=ready"));
                writes.extend(items);
            }
            Err(error) => {
                failed = true;
                status.push(format!("{label}={error:#}"));
            }
        }
    }
    if !vertex_ready {
        status.push("pipeline=needs vertex span".into());
    }
    ensure!(!failed, "{}", status.join(", "));
    let mut binds = shared?;
    // The views this block binds decide the declared component types (VUID-vkCmdDispatch-format-07753).
    let mut views = binder::bound_views(&writes);
    views.extend(binds.natives.iter().filter_map(|(_, binding, native)| binder::BoundView::of_native(*binding, native)));
    let comps = binder::component_signature(&plan, &[base.stage.program()], &views)
        .with_context(|| format!("CS {} component signature", id.ordinal))?;
    let route = if comps.is_empty() {
        base.clone()
    } else {
        let variant = route_for(image, name, ready, id, true, &comps)
            .with_context(|| format!("CS {} component variant {comps:?}", id.ordinal))?;
        binder::specialize(&mut plan, &[base.stage.program()], &[variant.stage.program()])?;
        sv_core::startup_guard_log::observe_once("meshlet capture component variant", log_key(name, id), || {
            format!("{name} CS {} component signature {comps:?}", id.ordinal)
        });
        variant
    };
    binder::check_components(&plan, &views).with_context(|| format!("CS {} bound views", id.ordinal))?;
    // Layouts require a verified inline span. Never cache a frame's resource
    // leases on the route. Only the immutable pipeline survives the block.
    gpu_with_plan(&route, &device, &plan).with_context(|| format!("pipeline ({})", status.join(", ")))?;
    ensure!(writes.len() == plan.bindings.len() && plan.bindings.iter().all(|b|
        writes.iter().filter(|w| w.set == 0 && w.binding == b.binding && w.ty == b.ty).count() == 1
    ), "CS {} incomplete or duplicate capture descriptors", id.ordinal);
    binds.writes = writes;
    Ok((binds, comps))
}

#[path = "tessellation_flush.rs"]
mod tessellation_flush;
pub(crate) use tessellation_flush::{reset_tessellation_indirect, tessellation_indirect};

pub(crate) struct CaptureFlush {
    route: Arc<Route>,
    binds: ComputeBinds,
    values: [u32; 4],
    bank: [Arc<crate::startup_meshlet_resources::StartupMeshletBuffer>; 4],
}

impl CaptureFlush {
    pub(crate) fn prepare(image: usize, cursor: u32) -> Result<Option<Self>> {
        let (name, ready, id) = crate::startup_meshlet_tessellation::tessellation_flush_route(image)?;
        if cursor & 15 != 15 {
            return Ok(None);
        }
        Self::group(image, route(image, name, &ready, id)?, cursor & !15, 16).map(Some)
    }

    fn group(image: usize, route: Arc<Route>, first: u32, count: u32) -> Result<Self> {
        let (binds, values, bank) = tessellation_flush::prepare(image, &route.plan, first, count)?;
        Ok(Self { route, binds, values, bank })
    }

    /// 000AF89D..000B18B6. The prior compute barrier already made the
    /// bin, indirect and geometry writes visible to their next consumers.
    pub(crate) fn list_tail(image: usize, cursor: u32) -> Result<()> {
        let count = cursor & 15;
        if count == 0 {
            return Ok(());
        }
        let (name, ready, id) = crate::startup_meshlet_tessellation::tessellation_flush_route(image)?;
        Self::group(image, route(image, name, &ready, id)?, cursor - count, count)?.record(image)
    }

    pub(crate) fn record(self, image: usize) -> Result<()> {
        let recorded = record_route(image, &self.route, self.binds, &|dword| {
            self.values.get(dword.checked_sub(2)?).copied()
        }, DispatchGroups::Direct([1, 1, 1]), &mut |work| {
            crate::startup_reader_chokes::try_with_recording(image, &mut |rec| {
                tessellation_flush::record_flush(image, rec, &self.bank, self.values, work)
            })
        })?;
        ensure!(recorded, "missing CS674 recording");
        sv_core::startup_guard_log::observe_once("meshlet flush recorded", 674, || {
            format!("CS674 first bin={} bins={} groups=1", self.values[1], self.values[0] & 0xffff)
        });
        Ok(())
    }
}

pub(crate) fn record_capture(
    image: usize, name: &'static str, ready: &Arc<EffectReadiness>, id: StageId,
    binds: ComputeBinds, comps: &binder::CompSignature, bin: u32, first: u32, count: u32,
) -> Result<()> {
    ensure!(bin < 16 && (1..=32).contains(&count), "invalid capture bin {bin} or groups {count}");
    let route = route_for(image, name, ready, id, true, comps)?;
    // ELF 003130C2 writes two adjacent values. The linked third scalar
    // addresses the single rebased material record at index zero.
    let values = [0x44d3_c400 + bin, first, 0];
    let recorded = record_route(image, &route, binds, &|dword| {
        values.get(dword.checked_sub(10)?).copied()
    }, DispatchGroups::Direct([count, 1, 1]), &mut |work| {
        crate::startup_reader_chokes::try_with_recording(image, &mut |rec| {
            rec.key.context("missing material recording generation")?;
            work(rec)
        })
    })?;
    ensure!(recorded, "no live material recording");
    Ok(())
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
unsafe fn build_gpu(device: &Device, route: &Route, plan: &BindPlan) -> Result<Gpu> {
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
    let code = binder::relocated_modules(plan, &programs)?;
    let (_, words) = code.first().context("missing relocated compute module")?;
    let layouts = unsafe { binder::create_layouts(device, plan)? };
    let module = unsafe { device.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(words), None)? };
    if lowered.required_subgroup_size.is_some() {
        let enabled = crate::vk_device::try_shader_device()
            .map(|(_, enabled)| enabled)
            .context("renderer pool busy while checking subgroupSizeControl")?;
        enabled
            .check_subgroup_size_control()
            .with_context(|| format!("{} CS {}", route.name, route.id.ordinal))?;
    }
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
    let result = unsafe { device.create_compute_pipelines(sv_vkcore::pipeline_cache::handle(&device), &[info], None) };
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
    gpu_with_plan(route, device, &route.plan)
}

fn gpu_with_plan(route: &Route, device: &Device, plan: &BindPlan) -> Result<Arc<Gpu>> {
    let mut slot = route.gpu.lock().ok().context("compute-item gpu slot poisoned")?;
    if let Some(gpu) = slot.as_ref() {
        ensure!(gpu.device.handle() == device.handle(), "compute-item pipeline belongs to another device");
        return Ok(gpu.clone());
    }
    let built = Arc::new(unsafe { build_gpu(device, route, plan)? });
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

const INDIRECT_BYTES: u64 = std::mem::size_of::<vk::DispatchIndirectCommand>() as u64;

enum DispatchGroups {
    Direct([u32; 3]),
    Indirect { root: usize, backing: RootBacking },
}

impl std::fmt::Debug for DispatchGroups {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Direct(groups) => write!(f, "{groups:?}"),
            Self::Indirect { root, backing } => write!(f, "indirect root {root:#x} generation {}", backing.generation),
        }
    }
}

impl DispatchGroups {
    fn indirect(root: usize, backing: RootBacking) -> Result<Self> {
        ensure!(backing.buffer != vk::Buffer::null(), "indirect root {root:#x} has no Vulkan buffer");
        ensure!(backing.base % 4 == 0, "unaligned indirect root {root:#x} offset {}", backing.base);
        ensure!(backing.size >= INDIRECT_BYTES && backing.base.checked_add(INDIRECT_BYTES).is_some(),
            "indirect root {root:#x} cannot supply a {INDIRECT_BYTES}-byte dispatch at offset {}", backing.base);
        Ok(Self::Indirect { root, backing })
    }

    fn empty(&self) -> bool {
        matches!(self, Self::Direct(groups) if groups.contains(&0))
    }

    fn within_limits(&self, limits: [u32; 3]) -> bool {
        match self {
            Self::Direct(groups) => groups.iter().zip(limits).all(|(&g, max)| g <= max),
            // The producer owns the counts. They remain device-side until the indirect fetch.
            Self::Indirect { .. } => true,
        }
    }
}

fn indirect_dependency(backing: &RootBacking) -> vk::BufferMemoryBarrier2<'static> {
    vk::BufferMemoryBarrier2::default()
        .src_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
        .src_access_mask(vk::AccessFlags2::SHADER_STORAGE_WRITE)
        .dst_stage_mask(vk::PipelineStageFlags2::DRAW_INDIRECT)
        .dst_access_mask(vk::AccessFlags2::INDIRECT_COMMAND_READ)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .buffer(backing.buffer)
        .offset(backing.base)
        .size(INDIRECT_BYTES)
}

/// 08543148 uses the first argument triplet of the selected grid allocation.
/// Grid roots carry INDIRECT_BUFFER usage. Capture the generation before any
/// deferred job work, and transfer its lease to the recording at drain.
pub(crate) fn dispatch_item_indirect(cx: &ItemCx, root: usize) -> Result<()> {
    let backing = crate::startup_prim_grid_roots::resolve_root(cx.image, root)
        .with_context(|| format!("08543148 has no live indirect grid root {root:#x}"))?;
    dispatch_with_groups(cx, DispatchGroups::indirect(root, backing)?, None)
}

/// `ctx == 0` dispatch of the current scope's item (`cx`): an owned snapshot of the sticky item,
/// recorded on the scope's frame generation, at FIFO drain for JobServices.
pub(crate) fn dispatch_item(cx: &ItemCx, groups: [u32; 3]) -> Result<()> {
    dispatch_with_groups(cx, DispatchGroups::Direct(groups), None)
}

const HORIZON_FRAME: SlotKey = SlotKey { stage: 0, table: crate::startup_reader_draws::Table::A, slot: 150, dword: 80 };
const HORIZON_BYTES: u16 = 0x120;
const HORIZON_PROJECTION: SlotKey = SlotKey { stage: 1, table: crate::startup_reader_draws::Table::F, slot: 17, dword: 8 };
const PROJECTION_BYTES: u16 = 0x1e0;

struct HorizonInputs {
    block: Arc<[u8]>,
    projection: Arc<[u8]>,
}

/// CS340 loads the frame descriptor at USER[2]+0x280, then reads two dwords
/// at s7+0x114. The producer rebases s7 to zero for this owned frame block.
/// PC 0x30 loads the camera P pointer at USER[4]+0x40 for reads at 0, 0x40 and 0xd0.
pub(crate) fn dispatch_horizon(cx: &ItemCx, groups: [u32; 3], block: Arc<[u8]>, projection: Arc<[u8]>) -> Result<()> {
    dispatch_with_groups(cx, DispatchGroups::Direct(groups), Some(HorizonInputs { block, projection }))
}

fn horizon_tables(tables: &BindTables, block: Arc<[u8]>, projection: Arc<[u8]>) -> Result<BindTables> {
    ensure!(block.len() == usize::from(HORIZON_BYTES), "CS340 frame block has {} bytes, expected 0x120", block.len());
    ensure!(projection.len() == usize::from(PROJECTION_BYTES), "CS340 projection block has {} bytes, expected 0x1e0", projection.len());
    let mut local = tables.clone();
    let compute = local.compute.as_mut().context("CS340 needs the job compute domain")?;
    compute.bind_owned_cpu(SlotClass::C0, (HORIZON_FRAME.slot << 2) | 1, block, HORIZON_BYTES)?;
    compute.bind_owned_cpu(SlotClass::C3, (HORIZON_PROJECTION.slot << 2) | 1, projection, PROJECTION_BYTES)?;
    Ok(local)
}

fn dispatch_with_groups(cx: &ItemCx, groups: DispatchGroups, horizon: Option<HorizonInputs>) -> Result<()> {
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
    if horizon.is_some() {
        ensure!(matches!(cx.tables, ItemTables::Job { .. }), "CS340 frame block needs job bind tables");
        ensure!(
            selected.name == "DistantObjects" && selected.source.technique == 6 && selected.source.variation == 0
                && selected.stage == (StageId { family: 5, ordinal: 340 }),
            "unexpected horizon program: {selected:?}"
        );
        for expected in [HORIZON_FRAME, HORIZON_PROJECTION] {
            ensure!(
                route.keys.contains(&expected) && route.plan.slots.iter().any(|(key, _)| *key == expected),
                "CS340 missing horizon input {expected:?}"
            );
        }
    }
    if groups.empty() {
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
            // Snapshot only at FIFO drain so preceding job publications are visible.
            // Relocated A150 and F17 belong only to this dispatch.
            let local = horizon.map(|inputs| horizon_tables(tables, inputs.block, inputs.projection)).transpose()?;
            let tables = local.as_ref().unwrap_or(tables);
            let binds = crate::startup_reader_draws::compute_descriptors_in(image, tables, &route.keys, &route.plan.slots)?;
            record_item(image, &route, binds, &item, groups, active)
        }),
    }
}

// 01352640 supplies four relocated pointer dwords and inverse extents. The
// pointer dwords have already been replaced by descriptors in the native ABI.
fn pyramid_push(layout: &sv_shader::PushLayout, first: bool, words: &[u32]) -> Result<Vec<u8>> {
    let count = if first { 8 } else { 6 };
    ensure!(
        layout.dwords == count && layout.fields.len() == 1
            && layout.field("user").is_some_and(|field| field.at == 0 && field.dwords == count),
        "unexpected depth pyramid push layout {layout:?}"
    );
    ensure!(words.len() == count as usize && words[..4] == [0; 4],
        "depth pyramid requires {count} words with four relocated pointers");
    Ok(words.iter().flat_map(|w| w.to_le_bytes()).collect())
}

fn pyramid_writes(plan: &BindPlan, writes: &[DescriptorWrite], limits: &vk::PhysicalDeviceLimits) -> Result<()> {
    use crate::startup_reader_chokes::NativeBinding;
    use ash::vk::DescriptorType as Ty;

    let mut supplied = writes.iter();
    for b in &plan.bindings {
        ensure!(b.stages == vk::ShaderStageFlags::COMPUTE, "non-compute binding {}", b.binding);
        if b.immutable.is_some() {
            ensure!(b.ty == Ty::SAMPLER, "unexpected immutable binding {}", b.binding);
            continue;
        }
        let write = supplied.next().with_context(|| format!("missing depth pyramid binding {}", b.binding))?;
        ensure!((write.set, write.binding, write.ty) == (0, b.binding, b.ty),
            "expected depth pyramid binding {} {:?}, got set {} binding {} {:?}",
            b.binding, b.ty, write.set, write.binding, write.ty);
        match (b.ty, &write.resource) {
            (Ty::STORAGE_BUFFER, DescriptorResource::Buffer(slice)) => {
                ensure!(
                    slice.buffer != vk::Buffer::null() && slice.range != 0
                        && slice.range <= u64::from(limits.max_storage_buffer_range)
                        && slice.offset.checked_add(slice.range).is_some()
                        && slice.offset % limits.min_storage_buffer_offset_alignment.max(1) == 0,
                    "invalid depth pyramid storage range at binding {}", b.binding
                );
            }
            (Ty::SAMPLED_IMAGE | Ty::STORAGE_IMAGE, DescriptorResource::Image { binding, .. }) => {
                binder::check_native(b, binding)?;
                let NativeBinding::Image { image, view, range, dimensions, .. } = binding else {
                    bail!("depth pyramid binding {} is not an image", b.binding);
                };
                ensure!(
                    *image != vk::Image::null() && *view != vk::ImageView::null()
                        && !range.aspect_mask.is_empty() && range.layer_count == 1
                        && range.base_array_layer < dimensions.1 && range.level_count > 0
                        && range.base_mip_level.checked_add(range.level_count).is_some_and(|end| end <= dimensions.0)
                        && (b.ty != Ty::STORAGE_IMAGE || range.level_count == 1),
                    "invalid depth pyramid view range {range:?} of {dimensions:?} at binding {}", b.binding
                );
            }
            _ => bail!("invalid depth pyramid resource at binding {} {:?}", b.binding, b.ty),
        }
    }
    ensure!(supplied.next().is_none(), "extra depth pyramid descriptor write");
    Ok(())
}

/// Record the producer's ordered depth reduction chain on job 65's recording.
/// Validate the entire chain before the first image transition or dispatch.
pub(crate) fn record_depth_pyramid(
    image: usize,
    frame: FrameGeneration,
    ready: &Arc<EffectReadiness>,
    passes: Vec<(StageId, Vec<DescriptorWrite>, Vec<u32>, [u32; 3])>,
) -> Result<()> {
    ensure!(!passes.is_empty(), "empty depth pyramid dispatch chain");
    let limits = crate::vk_device::with_startup_device(|instance, physical, _| {
        // SAFETY: the live renderer owns the physical device.
        Ok(unsafe { instance.get_physical_device_properties(physical) }.limits)
    })?;
    let mut prepared = Vec::with_capacity(passes.len());
    for (index, (id, writes, words, counts)) in passes.into_iter().enumerate() {
        let route = route(image, "depth_pyramid", ready, id)?;
        let lowered = &route.stage.lowered;
        ensure!(lowered.workgroup == Some([8, 8, 1]) && route.strides.is_empty(),
            "depth pyramid CS {} has unexpected workgroup or stride fields", id.ordinal);
        let bytes = pyramid_push(&lowered.push, index == 0, &words)
            .with_context(|| format!("depth pyramid CS {} push", id.ordinal))?;
        pyramid_writes(&route.plan, &writes, &limits)
            .with_context(|| format!("depth pyramid CS {} descriptors", id.ordinal))?;
        let groups = DispatchGroups::Direct(counts);
        ensure!(!groups.empty(), "depth pyramid CS {} empty groups {counts:?}", id.ordinal);
        prepared.push((route, writes, [(vk::ShaderStageFlags::COMPUTE, 0, bytes)], groups));
    }
    crate::startup_reader_chokes::with_recording(image, &mut |rec| {
        ensure!(rec.key == Some(frame), "depth pyramid recording changed: {:?} vs {frame:?}", rec.key);
        for (route, _, _, groups) in &prepared {
            let pipeline = gpu(route, rec.device)?;
            ensure!(groups.within_limits(pipeline.max_groups),
                "depth pyramid CS {} exceeds recording device limits", route.id.ordinal);
        }
        for (route, writes, push, groups) in &mut prepared {
            // SAFETY: the recorder supplies the live matching command buffer and
            // device. The validated writes retain their resources through record.
            unsafe { record(rec, image, route, writes, &[], push, groups) }
                .with_context(|| format!("record depth pyramid CS {}", route.id.ordinal))?;
        }
        Ok(())
    })
}

/// Record one resolved item dispatch on this worker's active recording, which must be `active`.
fn record_item(image: usize, route: &Arc<Route>, binds: ComputeBinds, item: &DispatchItem, groups: DispatchGroups, active: FrameGeneration) -> Result<()> {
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
    let recorded = record_route(image, &route, binds, &|dword| mirror.get(dword).copied(), DispatchGroups::Direct(groups), &mut |work| {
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
    groups: DispatchGroups,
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
    let strides = stride_values(&route.strides, &binds.strides)?;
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
    let storage = binds.storage;
    run(&mut |rec| {
        // Owned constant copies the dispatch read stay alive until this recording retires
        // (t_47b44aa2 finding 1).
        for lease in &leases {
            (rec.retain)(lease.clone())?;
        }
        unsafe { record(rec, image, route, &mut writes, &storage, &push, &groups)? };
        match &groups {
            DispatchGroups::Indirect { root, backing } => {
                sv_core::startup_guard_log::observe_once("compute item indirect recorded", log_key(route.name, route.id), || {
                    format!("08543148 {} CS {} indirect root {root:#x} generation {} offset {} recorded on {:?}",
                        route.name, route.id.ordinal, backing.generation, backing.base, rec.key)
                });
            }
            DispatchGroups::Direct(counts) if route.name == "volume_atlas_utils" => {
                sv_core::startup_guard_log::observe_once("volume atlas mip recorded", log_key(route.name, route.id), || {
                    format!("{} CS {} groups {counts:?} recorded on {:?} bindings {:?}",
                        route.name, route.id.ordinal, rec.key, binds.natives)
                });
            }
            _ if !storage.is_empty() => {
                sv_core::startup_guard_log::observe_once("compute item native storage recorded", log_key(route.name, route.id), || {
                    format!("{} CS {} groups {groups:?} native storage {:?} recorded on {:?}",
                        route.name, route.id.ordinal,
                        storage.iter().map(|u| (u.binding, u.storage.access)).collect::<Vec<_>>(), rec.key)
                });
            }
            DispatchGroups::Direct(counts) if route.name == "vfx_triangleClip" => {
                sv_core::startup_guard_log::observe_once("triangle clip compute recorded", log_key(route.name, route.id), || {
                    format!("{} CS {} groups {counts:?} binding strides {:?} push strides {strides:?} recorded on {:?}",
                        route.name, route.id.ordinal, binds.strides, rec.key)
                });
            }
            _ => {}
        }
        Ok(())
    })
}

/// `(absolute push dword, stride)` for every kept stride field, from the typed buffer owner of
/// the binding it describes. A stride the owner does not know is a refusal, never a default.
fn stride_values(fields: &[(u32, u32)], live: &[(u32, u32)]) -> Result<Vec<(u32, u32)>> {
    fields
        .iter()
        .map(|&(at, binding)| {
            let stride = live
                .iter()
                .find(|(b, _)| *b == binding)
                .map(|&(_, s)| s)
                .with_context(|| format!("binding {binding}: no typed buffer owner supplies its stride (push dword {at})"))?;
            ensure!(stride != 0, "binding {binding}: zero stride");
            Ok((at, stride))
        })
        .collect()
}

/// Per-range dependencies of the class-1 native storage ranges, by declared access: before the
/// dispatch, any prior write (or read, for a written range) to this compute's storage access.
fn storage_barriers_before(uses: &[StorageUse]) -> Vec<vk::BufferMemoryBarrier2<'static>> {
    uses.iter()
        .map(|u| {
            let s = &u.storage;
            vk::BufferMemoryBarrier2::default()
                .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
                .src_access_mask(vk::AccessFlags2::MEMORY_WRITE)
                .dst_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
                .dst_access_mask(s.access.shader_access())
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .buffer(s.buffer)
                .offset(s.offset)
                .size(s.range)
        })
        .collect()
}

/// After the dispatch: each written range made visible to its declared consumer.
fn storage_barriers_after(uses: &[StorageUse]) -> Vec<vk::BufferMemoryBarrier2<'static>> {
    uses.iter()
        .filter(|u| u.storage.access.writes())
        .map(|u| {
            let s = &u.storage;
            vk::BufferMemoryBarrier2::default()
                .src_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
                .src_access_mask(vk::AccessFlags2::SHADER_STORAGE_WRITE)
                .dst_stage_mask(s.consumer.0)
                .dst_access_mask(s.consumer.1)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .buffer(s.buffer)
                .offset(s.offset)
                .size(s.range)
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
unsafe fn record(
    rec: &mut Recording<'_>,
    image: usize,
    route: &Arc<Route>,
    writes: &mut [DescriptorWrite],
    storage: &[StorageUse],
    push: &[(vk::ShaderStageFlags, u32, Vec<u8>)],
    groups: &DispatchGroups,
) -> Result<()> {
    // `Recording::dynamic_rendering` is the recorder's capability flag (the frame recorder always
    // sets it); native passes open and close their own rendering scope inside one call, so none is
    // open here (same as `prepare_compute_images`, r443a 0287118D). Refusing on it refused every
    // null-context item dispatch.
    let gpu = gpu(route, rec.device)?;
    ensure!(
        groups.within_limits(gpu.max_groups),
        "{} CS {}: group count {groups:?} exceeds device limits {:?}",
        route.name,
        route.id.ordinal,
        gpu.max_groups
    );
    if let DispatchGroups::Indirect { backing, .. } = groups {
        (rec.retain)(backing.lease.clone())?;
    }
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
                    // AA2: storage writes need an identity-swizzle view of the same image.
                    let view = sv_prim::startup_storage_views::descriptor_image_view(write.ty, *view)
                        .with_context(|| format!("compute image binding {}", write.binding))?;
                    images.push((
                        write.binding,
                        write.ty,
                        vk::DescriptorImageInfo { sampler: write.sampler, image_view: view, image_layout: layout },
                    ));
                }
                DescriptorResource::Sampler(lease) => {
                    ensure!(write.ty == vk::DescriptorType::SAMPLER && write.sampler != vk::Sampler::null(),
                        "invalid compute sampler at binding {}", write.binding);
                    (rec.retain)(lease.clone())?;
                    images.push((write.binding, write.ty,
                        vk::DescriptorImageInfo::default().sampler(write.sampler)));
                }
                _ => bail!("unsupported compute descriptor array at binding {}", write.binding),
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
        let storage_before = storage_barriers_before(storage);
        let storage_after = storage_barriers_after(storage);
        device.cmd_pipeline_barrier2(
            cb,
            &vk::DependencyInfo::default().memory_barriers(&[before]).buffer_memory_barriers(&storage_before),
        );
        device.cmd_bind_pipeline(cb, vk::PipelineBindPoint::COMPUTE, gpu.pipeline);
        if !sets.is_empty() {
            device.cmd_bind_descriptor_sets(cb, vk::PipelineBindPoint::COMPUTE, gpu.layouts.pipeline_layout, 0, &sets, &[]);
        }
        for (stages, offset, bytes) in push {
            device.cmd_push_constants(cb, gpu.layouts.pipeline_layout, *stages, *offset, bytes);
        }
        match groups {
            DispatchGroups::Direct([x, y, z]) => device.cmd_dispatch(cb, *x, *y, *z),
            DispatchGroups::Indirect { backing, .. } => {
                let barriers = [indirect_dependency(backing)];
                device.cmd_pipeline_barrier2(cb, &vk::DependencyInfo::default().buffer_memory_barriers(&barriers));
                device.cmd_dispatch_indirect(cb, backing.buffer, backing.base);
            }
        }
        device.cmd_pipeline_barrier2(
            cb,
            &vk::DependencyInfo::default().memory_barriers(&[after]).buffer_memory_barriers(&storage_after),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn horizon_dispatch_keeps_the_job_frame_binding_intact() -> Result<()> {
        use sv_prim::bind_tables::Bound;
        let mut job = BindTables::new(true);
        let saved: Arc<[u8]> = vec![3; 16].into();
        job.compute.as_mut().unwrap().bind_owned_cpu(SlotClass::C0, (150 << 2) | 1, saved.clone(), 16)?;
        job.compute.as_mut().unwrap().bind_owned_cpu(SlotClass::C3, (17 << 2) | 1, saved.clone(), 16)?;
        let block: Arc<[u8]> = vec![7; 0x120].into();
        let projection: Arc<[u8]> = vec![9; 0x1e0].into();
        let local = horizon_tables(&job, block.clone(), projection.clone())?;
        for (tables, frame, camera) in [(&job, &saved, &saved), (&local, &block, &projection)] {
            let domain = tables.compute.as_ref().unwrap();
            for (class, slot, expected) in [(SlotClass::C0, 150, frame), (SlotClass::C3, 17, camera)] {
                assert!(matches!(domain.get(class, slot), Some(Bound::OwnedCpu { bytes, .. }) if Arc::ptr_eq(bytes, expected)));
                assert_eq!(domain.pending_len(class, slot), Some(expected.len() as u16));
                assert!(tables.gfx.get(class, slot).unwrap().is_null());
            }
        }
        assert!(horizon_tables(&job, saved.clone(), projection.clone()).is_err());
        assert!(horizon_tables(&job, block.clone(), saved).is_err());
        assert!(horizon_tables(&BindTables::new(false), block, projection).is_err());
        Ok(())
    }

    #[test]
    fn depth_pyramid_push_preserves_inverse_extents_and_requires_relocated_words() -> Result<()> {
        let mut layout = sv_shader::PushLayout {
            dwords: 8,
            fields: vec![sv_shader::PushField { name: "user".into(), at: 0, dwords: 8 }],
        };
        let mut words = [0, 0, 0, 0, (1.0f32 / 512.).to_bits(), (1.0f32 / 256.).to_bits(),
            (1.0f32 / 1280.).to_bits(), (1.0f32 / 720.).to_bits()];
        let bytes = pyramid_push(&layout, true, &words)?;
        assert_eq!(bytes.len(), 32);
        assert_eq!(&bytes[28..], &words[7].to_le_bytes());
        assert!(pyramid_push(&layout, false, &words).is_err());
        layout.dwords = 6;
        layout.fields[0].dwords = 6;
        assert_eq!(pyramid_push(&layout, false, &words[..6])?, bytes[..24]);
        assert!(pyramid_push(&layout, false, &words).is_err());
        layout.fields[0].at = 1;
        assert!(pyramid_push(&layout, false, &words[..6]).is_err());
        layout.fields[0].at = 0;
        words[3] = 1;
        assert!(pyramid_push(&layout, false, &words[..6]).is_err());
        Ok(())
    }

    #[test]
    fn depth_pyramid_writes_check_order_ranges_and_skip_immutable_sampler() -> Result<()> {
        use ash::vk::Handle;
        use sv_shader::{BindingDetail, DescKind};
        let binding = |binding| binder::PlannedBinding {
            binding,
            ty: vk::DescriptorType::STORAGE_BUFFER,
            stages: vk::ShaderStageFlags::COMPUTE,
            slot: None,
            immutable: None,
            source: Source::Block { dword: 0, field: 0, class: binder::Class::Address8 },
            detail: BindingDetail::Single,
            kind: DescKind::StorageBuffer,
        };
        let sampler = binder::PlannedBinding {
            ty: vk::DescriptorType::SAMPLER,
            immutable: Some([0; 4]),
            source: Source::StaticSampler([0; 4]),
            kind: DescKind::Sampler { static_words: Some([0; 4]) },
            ..binding(2)
        };
        let plan = BindPlan::fixture(vec![binding(0), binding(1), sampler], vec![], vec![], vec![], vec![]);
        let write = |binding, offset| DescriptorWrite {
            set: 0, binding, ty: vk::DescriptorType::STORAGE_BUFFER, sampler: vk::Sampler::null(),
            resource: DescriptorResource::Buffer(crate::startup_reader_draws::BufferSlice {
                buffer: vk::Buffer::from_raw(1), offset, range: 128, lease: Arc::new(()),
            }),
        };
        let limits = vk::PhysicalDeviceLimits {
            min_storage_buffer_offset_alignment: 16, max_storage_buffer_range: 128, ..Default::default()
        };
        pyramid_writes(&plan, &[write(0, 0), write(1, 128)], &limits)?;
        assert!(pyramid_writes(&plan, &[write(1, 128), write(0, 0)], &limits).is_err());
        assert!(pyramid_writes(&plan, &[write(0, 0), write(1, 1)], &limits).is_err());
        assert!(pyramid_writes(&plan, &[write(0, 0)], &limits).is_err());
        assert!(pyramid_writes(&plan, &[write(0, 0), write(1, 128), write(2, 0)], &limits).is_err());
        Ok(())
    }

    #[test]
    fn compute_item_indirect_checks_the_exact_argument_range_and_retains_its_generation() {
        use ash::vk::Handle;
        let lease = Arc::new(());
        let backing = |handle, base, size| RootBacking {
            buffer: vk::Buffer::from_raw(handle), base, size, generation: 42, lease: lease.clone(),
        };
        for bad in [backing(0, 0, 32), backing(1, 2, 32), backing(1, 4, 11), backing(1, u64::MAX - 3, 32)] {
            assert!(DispatchGroups::indirect(0x1000, bad).is_err());
        }
        let groups = DispatchGroups::indirect(0x1000, backing(1, 16, 12)).unwrap();
        assert_eq!(Arc::strong_count(&lease), 2);
        assert!(!groups.empty());
        let DispatchGroups::Indirect { backing, .. } = &groups else { panic!() };
        let b = indirect_dependency(backing);
        assert_eq!((b.buffer, b.offset, b.size), (vk::Buffer::from_raw(1), 16, 12));
        assert_eq!(b.src_stage_mask, vk::PipelineStageFlags2::COMPUTE_SHADER);
        assert_eq!(b.src_access_mask, vk::AccessFlags2::SHADER_STORAGE_WRITE);
        assert_eq!(b.dst_stage_mask, vk::PipelineStageFlags2::DRAW_INDIRECT);
        assert_eq!(b.dst_access_mask, vk::AccessFlags2::INDIRECT_COMMAND_READ);
        drop(groups);
        assert_eq!(Arc::strong_count(&lease), 1);
    }

    #[test]
    fn native_storage_barriers_follow_the_declared_access() {
        use ash::vk::Handle;
        use crate::startup_reader_draws::Table;
        use sv_prim::bind_tables::{NativeStorage, StorageAccess};
        let indirect = (vk::PipelineStageFlags2::DRAW_INDIRECT, vk::AccessFlags2::INDIRECT_COMMAND_READ);
        let storage = |handle, access, consumer| {
            Arc::new(NativeStorage::new("test", vk::Buffer::from_raw(handle), 16, 64, Some(4), access, consumer, Arc::new(())).unwrap())
        };
        let use_of = |binding: u32, storage| StorageUse {
            key: SlotKey { stage: 5, table: Table::C, slot: binding as u16, dword: 0 },
            binding,
            ty: vk::DescriptorType::STORAGE_BUFFER,
            storage,
        };
        let none = (vk::PipelineStageFlags2::empty(), vk::AccessFlags2::empty());
        let uses = [
            use_of(0, storage(1, StorageAccess::Read, none)),
            use_of(1, storage(2, StorageAccess::Write, indirect)),
            use_of(2, storage(3, StorageAccess::ReadWrite, (vk::PipelineStageFlags2::VERTEX_SHADER, vk::AccessFlags2::SHADER_STORAGE_READ))),
        ];
        let before = storage_barriers_before(&uses);
        assert_eq!(before.len(), 3);
        assert_eq!(before[0].dst_access_mask, vk::AccessFlags2::SHADER_STORAGE_READ);
        assert_eq!(before[1].dst_access_mask, vk::AccessFlags2::SHADER_STORAGE_WRITE);
        assert_eq!(before[2].dst_access_mask, vk::AccessFlags2::SHADER_STORAGE_READ | vk::AccessFlags2::SHADER_STORAGE_WRITE);
        assert!(before.iter().all(|b| b.dst_stage_mask == vk::PipelineStageFlags2::COMPUTE_SHADER && (b.offset, b.size) == (16, 64)));
        let after = storage_barriers_after(&uses);
        assert_eq!(after.len(), 2, "read-only ranges need no release");
        assert_eq!((after[0].buffer, after[0].dst_stage_mask, after[0].dst_access_mask),
            (vk::Buffer::from_raw(2), indirect.0, indirect.1));
        assert_eq!(after[1].dst_stage_mask, vk::PipelineStageFlags2::VERTEX_SHADER);
        assert!(after.iter().all(|b| b.src_stage_mask == vk::PipelineStageFlags2::COMPUTE_SHADER
            && b.src_access_mask == vk::AccessFlags2::SHADER_STORAGE_WRITE));
        // Construction refusals: null buffer, empty range, written range without a consumer.
        assert!(NativeStorage::new("t", vk::Buffer::null(), 0, 4, None, StorageAccess::Read, none, Arc::new(())).is_err());
        assert!(NativeStorage::new("t", vk::Buffer::from_raw(1), 0, 0, None, StorageAccess::Read, none, Arc::new(())).is_err());
        assert!(NativeStorage::new("t", vk::Buffer::from_raw(1), 0, 4, None, StorageAccess::Write, none, Arc::new(())).is_err());
    }

    #[test]
    fn compute_item_direct_keeps_empty_grid_and_per_axis_limits() {
        let limits = [8, 4, 2];
        assert!(!DispatchGroups::Direct(limits).empty());
        assert!(DispatchGroups::Direct(limits).within_limits(limits));
        for axis in 0..3 {
            let mut counts = limits;
            counts[axis] = 0;
            assert!(DispatchGroups::Direct(counts).empty());
            counts[axis] = limits[axis] + 1;
            assert!(!DispatchGroups::Direct(counts).within_limits(limits));
        }
    }

    #[test]
    fn compute_item_stride_claim_requires_exact_stage_field_dword_and_live_owner() {
        let cs = vk::ShaderStageFlags::COMPUTE;
        let field = "buffer_stride_2";
        let claim = "push stride buffer_stride_2 (1 dword at 4): only its typed buffer owner supplies it";
        let fixture = || BindPlan::fixture(
            vec![], vec![],
            vec![binder::StagePlan {
                flags: cs, remap: vec![(2, 7)], push_offset: 0, push_dwords: 5,
                user: vec![], user_at: 0, strides: vec![(field.into(), 4)], meshlet_base: None,
            }],
            vec![(cs, claim.into())], vec![],
        );
        let mut plan = fixture();
        let fields = claim_compute_strides(&mut plan).unwrap();
        assert_eq!(fields, [(4, 7)]);
        plan.require_complete().unwrap();
        assert_eq!(stride_values(&fields, &[(7, 52)]).unwrap(), [(4, 52)]);
        assert!(stride_values(&fields, &[]).is_err());
        assert!(stride_values(&fields, &[(7, 0)]).is_err());
        assert!(stride_values(&fields, &[(2, 52)]).is_err());
        for extra in [
            (vk::ShaderStageFlags::VERTEX, claim.to_owned()),
            (cs, claim.replace("at 4", "at 5")),
            (cs, claim.replace(field, "buffer_stride_3")),
            (cs, "push stride without a reflected field".to_owned()),
        ] {
            let mut plan = fixture();
            plan.owner_claims.push(extra.clone());
            assert!(claim_compute_strides(&mut plan).is_err());
            assert_eq!(plan.owner_claims, [extra]);
        }
        let mut missing = fixture();
        missing.stages[0].remap.clear();
        assert!(claim_compute_strides(&mut missing).is_err());
        assert_eq!(missing.owner_claims.len(), 1);
        let mut absent = fixture();
        absent.stages[0].strides.clear();
        assert!(claim_compute_strides(&mut absent).is_err());
    }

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
