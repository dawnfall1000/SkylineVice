//! Native compute dispatch owner for the projected-decal hit-detection, trail and vbuffer passes
//! (effects `vfx_proj_decal_hit_detection`, `vfx_proj_decal_trail`, `vfx_proj_decal_vbuffer`).
//!
//! # Contract (static, retail ELF; see `target/wk-r65-decal/handoff.md`)
//!
//! Each reader of the three null legacy roots (`0CD80628/30/38`) selects a pass row through `+C68`
//! and `+C70`, loads the compute stage object `+C60[row+5]`, stores it at `ctx+0x10`
//! (`03183847..03183957`), publishes the pass row at `ctx+0x12198`, binds engine tables and constants
//! through the ctx user-data setters (`0023F890`, `001537B0`, ...) and finally calls the shared
//! compute dispatch `00920B80(ctx, groups, 1, 1)`.
//!
//! * **Root.** The legacy cells stay null (the existing null-cell guards depend on it). A reader
//!   thunk instead receives the address of the native effect object the row-180 pass-table owner
//!   publishes for the mounted declaration (`retain_effect_stubbed`): `+C68` technique words, `+C70`
//!   24-byte pass rows, `+C60` zeroed stage shells, `+C80` hashes, `+CF8` count. Stock code then runs
//!   unmodified up to the dispatch; no console stage object exists.
//! * **Dispatch.** `skylinevice_menu_emit(DISPATCH)` asks this owner before replaying stock. The shell
//!   at `ctx+0x10` names the exact mounted compute stage ([`native_compute_stage`]); the stage is
//!   lowered by `sv-shader` (`binder::lower_pass`), joined with its FXDB slot link
//!   (`link_compute_stage`) by the shared binder (`binder::plan`), and recorded as a native Vulkan
//!   compute pipeline. Buffers are the native owners' (`classify_slot` over the live ctx slot tables
//!   `ctx+0x40/+0x39C0/+0x5540`); user values come from the compute mirror at `ctx+0x1E6A8`.
//! * **Refusals.** A reader whose program does not lower, whose bindings the binder cannot serve, or
//!   that needs a graphics bind (`011DE090`) stays the named refusal it was. The check runs when the
//!   reader is reached ([`reader_root`]), so a refused program stops at its first instruction exactly
//!   as before. At dispatch every unserved input is a typed error (`STOP`), never a stock console
//!   dispatch.
//!
//! Not served here: typed-buffer strides (`BindPlan::stages[].strides`), image/sampler descriptors,
//! indirect dispatch, and the vbuffer graphics resolve pass (VS 6741 / PS 6792).

use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use crate::startup_native_pass_slots::{engine_semantic_id, link_compute_stage};
use crate::startup_output::startup_row180_effect_hooks::retain_effect_stubbed;
use crate::startup_output::startup_row180_passtables::native_compute_stage;
use crate::startup_reader_chokes::{Lease, Recording};
use crate::startup_reader_draws::{DescriptorResource, DescriptorWrite, SlotKey};
use crate::startup_sv_pixel_binding::binder::{self, BindPlan, Layouts, LoweredStage, PassUserData};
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

/// Registry names, indexed like `startup_projected_decals::EFFECTS`.
const NAMES: [&str; 3] = [
    "vfx_proj_decal_hit_detection",
    "vfx_proj_decal_trail",
    "vfx_proj_decal_vbuffer",
];
const HIT: usize = 0;
const TRAIL: usize = 1;
const VBUFFER: usize = 2;

const HIT_DETECTION: u32 = 0x70a0_e26e;
const TRAIL_UPDATE: u32 = 0x354e_aa70;
const TRAIL_MESH_INDICES: u32 = 0x1db0_c60c;
const TRAIL_REMOVAL: u32 = 0xdc0a_9e82;
const VBUFFER_CLASSIFY: u32 = 0xfadf_e20f;
const VBUFFER_RESOLVE: u32 = 0xe3a5_891e;

/// What a deep reader needs before it may see a native root: the compute passes (technique pass
/// indices) it can dispatch. `None` passes = the reader binds a graphics technique (`011DE090`).
struct Reader {
    site: u32,
    effect: usize,
    technique: u32,
    passes: Option<&'static [u16]>,
}

const fn reader(site: u32, effect: usize, technique: u32, passes: &'static [u16]) -> Reader {
    Reader { site, effect, technique, passes: Some(passes) }
}

/// The 28 readers of `startup_projected_decals::DEEP_READERS` (same sites, same order).
#[rustfmt::skip]
static READERS: std::sync::LazyLock<[Reader; 28]> = std::sync::LazyLock::new(|| [
    reader(sv_core::sym!("Row188189Row188189Anchor58") as u32, HIT, HIT_DETECTION, &[0]),
    reader(sv_core::sym!("Row188189Row188189Anchor59") as u32, HIT, HIT_DETECTION, &[1]),
    reader(sv_core::sym!("Row188189Row188189Anchor60") as u32, HIT, HIT_DETECTION, &[5]),
    reader(sv_core::sym!("Row188189Row188189Anchor61") as u32, HIT, HIT_DETECTION, &[6]),
    reader(sv_core::sym!("Row188189Row188189Anchor62") as u32, TRAIL, TRAIL_MESH_INDICES, &[21]),
    reader(sv_core::sym!("Row188189Row188189Anchor63") as u32, TRAIL, TRAIL_REMOVAL, &[22]),
    reader(sv_core::sym!("Row188189Row188189Anchor64") as u32, TRAIL, TRAIL_REMOVAL, &[23]),
    reader(sv_core::sym!("Row188189Row188189Anchor65") as u32, TRAIL, TRAIL_UPDATE, &[4]),
    // `10 + [rbp-0x68]`: the selected variation is a stack value, so all four must be servable.
    reader(sv_core::sym!("Row188189Row188189Anchor66") as u32, TRAIL, TRAIL_UPDATE, &[10, 11, 12, 13]),
    reader(sv_core::sym!("Row188189Row188189Anchor67") as u32, TRAIL, TRAIL_UPDATE, &[10, 11, 12, 13]),
    reader(sv_core::sym!("Row188189Row188189Anchor68") as u32, TRAIL, TRAIL_UPDATE, &[10, 11, 12, 13]),
    reader(sv_core::sym!("Row188189Row188189Anchor69") as u32, TRAIL, TRAIL_UPDATE, &[13]),
    reader(sv_core::sym!("Row188189Row188189Anchor70") as u32, TRAIL, TRAIL_UPDATE, &[15]),
    reader(sv_core::sym!("Row188189Row188189Anchor71") as u32, TRAIL, TRAIL_UPDATE, &[16]),
    reader(sv_core::sym!("Row188189Row188189Anchor72") as u32, TRAIL, TRAIL_UPDATE, &[19]),
    reader(sv_core::sym!("Row188189Row188189Anchor73") as u32, TRAIL, TRAIL_UPDATE, &[20]),
    reader(sv_core::sym!("Row188189Row188189Anchor74") as u32, TRAIL, TRAIL_UPDATE, &[18]),
    reader(sv_core::sym!("Row188189Row188189Anchor75") as u32, TRAIL, TRAIL_UPDATE, &[17]),
    // RenderProjDecalResolve through the technique binder 011DE090: a graphics bind, not served here.
    Reader { site: sv_core::sym!("Row188189Row188189Anchor76") as u32, effect: VBUFFER, technique: 0xec3b_22c2, passes: None },
    Reader { site: sv_core::sym!("Row188189Row188189Anchor77") as u32, effect: VBUFFER, technique: 0xec3b_22c2, passes: None },
    reader(sv_core::sym!("Row188189Row188189Anchor78") as u32, VBUFFER, VBUFFER_CLASSIFY, &[1]),
    reader(sv_core::sym!("Row188189Row188189Anchor79") as u32, VBUFFER, VBUFFER_CLASSIFY, &[2]),
    reader(sv_core::sym!("Row188189Row188189Anchor80") as u32, VBUFFER, VBUFFER_CLASSIFY, &[3]),
    reader(sv_core::sym!("Row188189Row188189Anchor81") as u32, VBUFFER, VBUFFER_CLASSIFY, &[4]),
    reader(sv_core::sym!("Row188189Row188189Anchor82") as u32, VBUFFER, VBUFFER_CLASSIFY, &[4]),
    reader(sv_core::sym!("Row188189Row188189Anchor83") as u32, VBUFFER, VBUFFER_RESOLVE, &[7]),
    reader(sv_core::sym!("Row188189Row188189Anchor84") as u32, VBUFFER, VBUFFER_RESOLVE, &[8]),
    reader(sv_core::sym!("Row188189Row188189Anchor85") as u32, VBUFFER, VBUFFER_RESOLVE, &[8]),
]);

/// CPU side of one program: lowered SPIR-V and its bind plan. Built once per mounted stage.
struct Route {
    name: &'static str,
    id: StageId,
    stage: LoweredStage,
    plan: BindPlan,
    keys: Vec<SlotKey>,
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

type RouteKey = (usize, usize, StageId);
static ROUTES: Mutex<Option<HashMap<RouteKey, Result<Arc<Route>, String>>>> = Mutex::new(None);

fn effect_index(name: &str) -> Option<usize> {
    NAMES.iter().position(|&n| n == name)
}

/// Enabled shader features of the renderer device (CPU lowering policy).
fn enabled_features() -> Result<crate::vk_device::EnabledShaderFeatures> {
    let guard = crate::vk_device::lock_renderer_pool()?;
    let pool = guard
        .as_ref()
        .context("no renderer device for the projected-decal compute lowering")?;
    Ok(pool.enabled_shader_features)
}

fn build_route(
    image: usize,
    effect: usize,
    ready: &Arc<EffectReadiness>,
    id: StageId,
) -> Result<Arc<Route>> {
    let name = NAMES[effect];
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
    ensure!(
        plan.owner_claims.is_empty(),
        "{name} CS {}: bindings no engine slot serves: {:?}",
        id.ordinal,
        plan.owner_claims
    );
    ensure!(
        plan.stages.iter().all(|s| s.strides.is_empty()),
        "{name} CS {}: typed buffer strides need an owner (push fields {:?})",
        id.ordinal,
        plan.stages.iter().map(|s| s.strides.clone()).collect::<Vec<_>>()
    );
    Ok(Arc::new(Route { name, id, stage, plan, keys, gpu: Mutex::new(None) }))
}

fn route(image: usize, effect: usize, ready: &Arc<EffectReadiness>, id: StageId) -> Result<Arc<Route>> {
    let key = (image, effect, id);
    {
        let routes = ROUTES.lock().ok().context("projected-decal routes poisoned")?;
        if let Some(known) = routes.as_ref().and_then(|m| m.get(&key)) {
            return known.clone().map_err(anyhow::Error::msg);
        }
    }
    let built = build_route(image, effect, ready, id).map_err(|e| format!("{e:#}"));
    let mut routes = ROUTES.lock().ok().context("projected-decal routes poisoned")?;
    routes
        .get_or_insert_with(HashMap::new)
        .insert(key, built.clone());
    built.map_err(anyhow::Error::msg)
}

/// The compute stage of `pass` of `technique` in the mounted effect.
fn pass_stage(ready: &EffectReadiness, effect: usize, technique: u32, pass: u16) -> Result<StageId> {
    let name = NAMES[effect];
    let entry = ready.effect(name).context("missing mounted decal effect")?;
    let bytes = ready.catalog().bytes();
    let row = entry
        .techniques
        .iter()
        .find(|row| crate::startup_effect_db::name_hash(&bytes[row.name.clone()]) == technique)
        .with_context(|| format!("{name}: technique {technique:#010x} absent"))?;
    let index = row.passes.start + usize::from(pass);
    ensure!(index < row.passes.end, "{name}: technique {technique:#010x} has no pass {pass}");
    match entry.passes.get(index).map(|p| &p.stages) {
        Some(PassStages::Compute(id)) => Ok(*id),
        Some(PassStages::Unlowered(reason)) => bail!("{name} pass {pass} is unlowered: {reason}"),
        _ => bail!("{name} pass {pass} is not a compute pass"),
    }
}

/// Reader gate. Returns the native root object for the reader at ELF `site`, or an error naming
/// the program that keeps it refused. Callers have already checked the native owner is active.
pub(crate) fn reader_root(image: usize, site: u32) -> Result<usize> {
    let reader = READERS
        .iter()
        .find(|r| r.site == site)
        .with_context(|| format!("unknown projected-decal reader at ELF {site:#010x}"))?;
    let name = NAMES[reader.effect];
    let Some(passes) = reader.passes else {
        bail!(
            "ELF {site:#010x} binds the graphics technique {:#010x} of {name} through 011DE090; \
             needs a native graphics pass route (VS 6741 / PS 6792)",
            reader.technique
        );
    };
    let ready = crate::startup_projected_decals::projected_decal_effect(image, name)
        .with_context(|| format!("{name}: no native declaration"))?;
    for &pass in passes {
        let id = pass_stage(&ready, reader.effect, reader.technique, pass)
            .with_context(|| format!("ELF {site:#010x}"))?;
        route(image, reader.effect, &ready, id)
            .map(drop)
            .with_context(|| format!("ELF {site:#010x} {name} pass {pass} refused"))?;
    }
    retain_effect_stubbed(image, name)
        .with_context(|| format!("ELF {site:#010x}: native {name} effect object"))
}

fn float_modes_supported(spirv: &[u32], fp: &vk::PhysicalDeviceFloatControlsProperties<'_>) -> Result<()> {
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
        let pool = guard.as_ref().context("missing renderer for the projected-decal pass")?;
        ensure!(pool.device.handle() == device.handle(), "projected-decal pass has a different Vulkan owner");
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
    let mut slot = route.gpu.lock().ok().context("projected-decal gpu slot poisoned")?;
    if let Some(gpu) = slot.as_ref() {
        ensure!(gpu.device.handle() == device.handle(), "projected-decal pipeline belongs to another device");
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

/// Shared dispatch entry hook (`startup_menu_emitters::dispatch`, no scoped pass). `STOCK` = not a
/// projected-decal stage: the caller continues with the stock emitter. `NATIVE` = recorded (or no
/// work). An error is a focused stop; a decal stage never falls back to console packets.
///
/// # Safety
/// `ctx` is the live renderer context of the calling thread; `image` the mapped title image.
pub(crate) unsafe fn dispatch(image: usize, ctx: usize, groups: [u32; 3]) -> Result<u32> {
    if crate::startup_projected_decals::skylinevice_startup_projected_decals_native
        .load(std::sync::atomic::Ordering::Acquire)
        == 0
    {
        return Ok(STOCK);
    }
    let stage = unsafe { rd::<usize>(ctx + CTX_STAGE) };
    let Some((name, ready, id, true)) = native_compute_stage(image, stage) else {
        return Ok(STOCK);
    };
    let Some(effect) = effect_index(name) else {
        return Ok(STOCK);
    };
    let route = route(image, effect, &ready, id)?;
    if !unsafe { crate::startup_menu_emitters::compute_pending_state_ok(image, ctx)? } {
        // 00920C63 takes the no-packet return.
        return Ok(NATIVE);
    }
    let mirror: [u32; USER_DWORDS] =
        std::array::from_fn(|k| unsafe { rd::<u32>(ctx + CTX_COMPUTE_MIRROR + 4 * k) });
    let push = route
        .plan
        .push(|_, dword| mirror.get(usize::from(dword)).copied())
        .with_context(|| format!("{} CS {} push values", route.name, route.id.ordinal))?;
    let targets = &route.plan.slots;
    let writes = unsafe { crate::startup_reader_draws::compute_descriptors(image, ctx, &route.keys, targets)? };
    ensure!(
        crate::startup_output::deferred_recorder(image, ctx, &mut |rec| unsafe {
            record(rec, &route, &writes, &push, groups)
        })?,
        "projected-decal compute has no active recording for this context"
    );
    Ok(NATIVE)
}

unsafe fn record(
    rec: &mut Recording<'_>,
    route: &Arc<Route>,
    writes: &[DescriptorWrite],
    push: &[(vk::ShaderStageFlags, u32, Vec<u8>)],
    groups: [u32; 3],
) -> Result<()> {
    ensure!(!rec.dynamic_rendering, "projected-decal compute inside a rendering scope");
    let gpu = gpu(route, rec.device)?;
    ensure!(
        groups.into_iter().zip(gpu.max_groups).all(|(g, max)| g <= max),
        "{} CS {}: group count {groups:?} exceeds device limits {:?}",
        route.name,
        route.id.ordinal,
        gpu.max_groups
    );
    let device = rec.device;
    (rec.retain)(gpu.clone() as Lease)?;
    let mut sets = Vec::new();
    if gpu.layouts.set_layout != vk::DescriptorSetLayout::null() {
        let mut sizes: Vec<vk::DescriptorPoolSize> = Vec::new();
        for write in writes {
            match sizes.iter_mut().find(|s| s.ty == write.ty) {
                Some(size) => size.descriptor_count += 1,
                None => sizes.push(vk::DescriptorPoolSize { ty: write.ty, descriptor_count: 1 }),
            }
        }
        if gpu.layouts.samplers.len() != 0 {
            sizes.push(vk::DescriptorPoolSize {
                ty: vk::DescriptorType::SAMPLER,
                descriptor_count: u32::try_from(gpu.layouts.samplers.len())?,
            });
        }
        ensure!(!sizes.is_empty(), "projected-decal set layout without descriptor writes");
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
        for write in writes {
            ensure!(write.set == 0, "projected-decal descriptor in set {}", write.set);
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
                _ => bail!("projected-decal compute admits buffer descriptors only (binding {})", write.binding),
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
            device.cmd_bind_descriptor_sets(
                cb,
                vk::PipelineBindPoint::COMPUTE,
                gpu.layouts.pipeline_layout,
                0,
                &sets,
                &[],
            );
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
    fn readers_match_the_guard_table() {
        // The decal owner's refusal table and this owner's pass table list the same 28 sites in the same order.
        let sites: Vec<u32> = READERS.iter().map(|r| r.site).collect();
        assert_eq!(sites, crate::startup_projected_decals::deep_reader_sites());
        let mut sorted = sites.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), 28);
    }

    #[test]
    fn only_the_two_resolve_binds_are_graphics() {
        let graphics: Vec<u32> = READERS
            .iter()
            .filter(|r| r.passes.is_none())
            .map(|r| r.site)
            .collect();
        assert_eq!(
            graphics,
            [
                sv_core::sym!("Row188189Row188189Anchor76") as u32,
                sv_core::sym!("Row188189Row188189Anchor77") as u32
            ]
        );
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
}
