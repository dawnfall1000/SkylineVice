//! Row 181 terrain indirection remap/update dispatches (r51-s7, from the r43-j5 map).
//!
//! The cut points are the two nonempty producer edges `0354D6F4` (remap batch) and
//! `0354E126` (update batch). Each runs the engine's own FXDB compute stages
//! (`terrain_indirection_texture` passes +0x00/+0x18/+0x30/+0x48 = FXDB 2691/2692/2693/2694)
//! lowered by sv-shader, over the native paged image 0C36C2D0. No console descriptor is read:
//!  * The two storage buffers carry engine CPU bytes verbatim: the job (32 B, or its 16 B tail at
//!    job+0x10 for the +0x00 pass; C31E/C31C uploads), or the update records (count*8 B at
//!    batch+8; C320 upload), and the six-dword mip table (C322 upload of 0C36C2D8).
//!  * The title's mip table holds descriptor-table slots of the paged image's mip views
//!    (03DEB640 writes `(T# - 0E7911F8) >> 5` per mip). The native table is identity: element `i` of
//!    the runtime storage-image array is `mip_views[i]`, which is how 03DEB640 enumerates them.
//!  * Image array binding: `USER[0]{0x10}+0x0[]`, R16_UINT, bound as `RuntimeR16UintImageArray`; the
//!    companion count buffer carries the number of mips (the shader clamps a bad index to element 0).
use super::{cell, get, put, MIPS, SIDE, WORK, terrain};
use crate::startup_effect_readiness::PassStages;
use crate::sched::effect_services::full_effects;
use crate::startup_reader_chokes::startup_reader_deferred::{guest_thread_context, record};
use crate::startup_reader_chokes::{self as chokes, ImageRole, ImageUse, NativeBinding};
use crate::startup_row181_rest::PagedImage;
use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};
use std::sync::{Arc, Mutex};
use sv_shader::{BindingDetail, Comp, DescKind, ImageDim, Options};

const EFFECT: &str = "terrain_indirection_texture";
/// `name_hash` of the technique the title's clear/remap/update rows belong to (compute.rs CLEAR).
const TECHNIQUE: u32 = 0x2971_3f23;
/// 0354D8CB/D9D7 select the row by `[0C36C318]`; the row is the technique ordinal.
static ROW_SELECTOR: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row181TerrainIndirectionRowSelector"));
static REMAP_SITE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("TerrainIndirectionNonemptyRemapProducer"));
static UPDATE_SITE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("TerrainIndirectionNonemptyUpdateProducer"));
/// Job kind dword at job+0xC that selects the +0x30/+0x48 path (0354D7F9).
const MIP_JOB: u32 = 0xC3;
const JOB_BYTES: usize = 32;
const MAX_MIPS: usize = 6;
const ALIGN: usize = 256;
const CS: vk::ShaderStageFlags = vk::ShaderStageFlags::COMPUTE;
/// Image array key the reflection treats as an R16_UINT table (`ReflectOptions::storage_formats`).
const IMAGE_TABLE: &str = "USER[0]{0x10}+0x0[]";
/// (FXDB ordinal, FNV-1a64 of the code) per pass variation 0..=3, from the mounted retail archive.
const STAGES: [(u32, u64); 4] = [
    (2691, 0x253e_892c_bac9_6fee),
    (2692, 0xaac2_8ac7_1e66_7fbe),
    (2693, 0xc646_a3d3_e3d9_288d),
    (2694, 0x17fe_f690_8247_26ff),
];
/// Expected buffer provenance per variation: (binding 0, binding 1).
const SOURCES: [(&str, &str); 4] = [
    ("USER[4][0x10]+0x0", "USER[4]+0x0"),
    ("USER[4]+0x0", "USER[4]+0x10"),
    ("USER[4][0x10]+0x0", "USER[4]+0x0"),
    ("USER[4][0x10]+0x0", "USER[4]+0x0"),
];
const WORKGROUP: [[u32; 3]; 4] = [[8, 8, 1], [1, 1, 1], [8, 8, 1], [8, 8, 1]];

/// One native dispatch derived from the engine batch.
#[derive(Debug, PartialEq, Eq)]
struct Step {
    /// Pass variation (row offset / 0x18).
    variation: usize,
    /// Bytes bound at binding 0.
    data: Vec<u8>,
    groups: [u32; 3],
}

fn dword(raw: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(raw[at..at + 4].try_into().expect("four bytes"))
}

/// 0354D718..0354E014: one iteration per 32-byte job. `jobs` is the batch's job array (batch+8).
fn remap_steps(jobs: &[u8], count: usize, side: u32, mips: u32) -> Result<Vec<Step>> {
    ensure!(jobs.len() >= count * JOB_BYTES, "remap batch shorter than its count");
    let mut steps = Vec::new();
    for job in jobs.chunks_exact(JOB_BYTES).take(count) {
        if dword(job, 0xC) == MIP_JOB {
            // 0354D85B..: ebx = job+0x18, eax = job+0x8, r14d = max(ebx >> 3, 1).
            let (size, floor) = (dword(job, 0x18), dword(job, 0x8));
            let g = (size >> 3).max(1);
            steps.push(Step { variation: 2, data: job.to_vec(), groups: [g, g, mips.saturating_sub(1)] });
            if size > floor {
                // 0354DC36 `cmp ebx, [rbp-818]; jbe` -> 0354DFAD, same g, Z = 1.
                steps.push(Step { variation: 3, data: job.to_vec(), groups: [g, g, 1] });
            }
        } else {
            // 0354D95B..: C31C copies 16 bytes from job+0x10; 0354DDE9 groups side>>3 twice, Z = mips.
            steps.push(Step { variation: 0, data: job[0x10..0x20].to_vec(), groups: [side >> 3, side >> 3, mips] });
        }
    }
    Ok(steps)
}

/// 0354E126..0354E54F: C320 copies `count * 8` bytes from batch+8; groups (count, 1, 1).
fn update_steps(records: &[u8], count: usize) -> Result<Vec<Step>> {
    ensure!(records.len() >= count * 8, "update batch shorter than its count");
    Ok(vec![Step { variation: 1, data: records[..count * 8].to_vec(), groups: [count as u32, 1, 1] }])
}

fn mip_table(mips: usize) -> [u8; MAX_MIPS * 4] {
    let mut table = [0u8; MAX_MIPS * 4];
    for i in 0..mips.min(MAX_MIPS) {
        table[i * 4..i * 4 + 4].copy_from_slice(&(i as u32).to_le_bytes());
    }
    table
}

struct Recipe {
    device: Device,
    set_layout: vk::DescriptorSetLayout,
    layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    push_bytes: u32,
    max_groups: [u32; 3],
}
impl Drop for Recipe {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_pipeline(self.pipeline, None);
            self.device.destroy_pipeline_layout(self.layout, None);
            self.device.destroy_descriptor_set_layout(self.set_layout, None);
        }
    }
}
static RECIPES: Mutex<[Option<Arc<Recipe>>; 4]> = Mutex::new([None, None, None, None]);

pub(super) fn retire() -> bool {
    let mut recipes = RECIPES.lock().unwrap_or_else(|e| e.into_inner());
    let live = recipes.iter().any(Option::is_some);
    *recipes = [None, None, None, None];
    live
}

fn recipe(variation: usize, selector: u8) -> Result<Arc<Recipe>> {
    if let Some(r) = RECIPES.lock().ok().context("terrain indirection cache poisoned")?[variation].clone() {
        return Ok(r);
    }
    let full = full_effects()?;
    let db = full.prepare_effect(EFFECT)?;
    let effect = db.effect(EFFECT).context("terrain indirection effect missing")?;
    let bytes = db.catalog().bytes();
    let technique = effect
        .techniques
        .iter()
        .find(|t| crate::startup_effect_db::name_hash(&bytes[t.name.clone()]) == TECHNIQUE)
        .context("terrain indirection technique missing")?;
    ensure!(
        technique.ordinal == usize::from(selector),
        "terrain indirection row selector {selector} is not the technique ordinal {}",
        technique.ordinal
    );
    let pass = effect.pass(technique.ordinal, variation).context("terrain indirection variation missing")?;
    let PassStages::Compute(id) = pass.stages else { bail!("terrain indirection pass is not compute") };
    let input = sv_shader::fxdb::pass_stage_input(&db, &pass.stages, id)?;
    let (ordinal, fingerprint) = STAGES[variation];
    ensure!(
        id.family == 5 && id.ordinal == ordinal && sv_shader::fnv1a64(input.code) == fingerprint,
        "terrain indirection shader identity changed ({id:?})"
    );
    let mut reflection = sv_shader::reflect::ReflectOptions::default();
    reflection
        .storage_formats
        .insert(IMAGE_TABLE.into(), sv_shader::reflect::StorageImageFormat::R16Uint);
    let lower = crate::startup_sv_pixel_binding::lower_stage_with_reflection(
        &input, &Options::default(), &reflection, Default::default(),
    )?;
    ensure!(
        lower.required_subgroup_size.is_none() && lower.workgroup == Some(WORKGROUP[variation]),
        "terrain indirection wave policy or group dimensions changed"
    );
    ensure!(
        lower.push.dwords == 6 && lower.push.fields.len() == 1 && lower.push.field("user").is_some_and(|f| f.at == 0),
        "terrain indirection push ABI changed: {:?}",
        lower.push
    );
    let (b0, b1) = SOURCES[variation];
    let d = &lower.descriptors;
    let storage_buffer = DescKind::StorageBuffer;
    let image = DescKind::StorageImage { dim: ImageDim::D2, arrayed: false, comp: Comp::Uint };
    ensure!(
        d.len() == 4
            && d.iter().enumerate().all(|(i, d)| d.set == 0 && d.binding == i as u32)
            && d[0].kind == storage_buffer
            && d[0].source.key() == b0
            && d[0].detail == BindingDetail::Single
            && d[1].kind == storage_buffer
            && d[1].source.key() == b1
            && d[1].detail == BindingDetail::Single
            && d[2].kind == image
            && d[2].source.key() == IMAGE_TABLE
            && d[2].detail == (BindingDetail::RuntimeR16UintImageArray { entry_bytes: 32 })
            && d[3].kind == storage_buffer
            && d[3].detail == (BindingDetail::RuntimeStorageImageCount { array_binding: 2 }),
        "terrain indirection descriptor provenance changed: {d:?}"
    );
    let new = crate::vk_device::with_startup_device(|instance, physical, device| {
        let mut f12 = vk::PhysicalDeviceVulkan12Features::default();
        let mut f2 = vk::PhysicalDeviceFeatures2::default().push_next(&mut f12);
        unsafe { instance.get_physical_device_features2(physical, &mut f2) };
        let dynamic = f2.features.shader_storage_image_array_dynamic_indexing == vk::TRUE;
        ensure!(
            f12.runtime_descriptor_array == vk::TRUE
                && f12.shader_storage_image_array_non_uniform_indexing == vk::TRUE
                && dynamic,
            "device lacks runtimeDescriptorArray / storage-image array indexing for the terrain indirection stages"
        );
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        ensure!(
            limits.max_per_stage_descriptor_storage_images >= MAX_MIPS as u32
                && limits.max_descriptor_set_storage_images >= MAX_MIPS as u32
                && limits.max_push_constants_size >= lower.push.dwords * 4,
            "device limits too small for the terrain indirection stages"
        );
        let binding = |i: u32, ty, count| {
            vk::DescriptorSetLayoutBinding::default().binding(i).descriptor_type(ty).descriptor_count(count).stage_flags(CS)
        };
        let bindings = [
            binding(0, vk::DescriptorType::STORAGE_BUFFER, 1),
            binding(1, vk::DescriptorType::STORAGE_BUFFER, 1),
            binding(2, vk::DescriptorType::STORAGE_IMAGE, MAX_MIPS as u32),
            binding(3, vk::DescriptorType::STORAGE_BUFFER, 1),
        ];
        let mut p = Recipe {
            device: device.clone(),
            set_layout: vk::DescriptorSetLayout::null(),
            layout: vk::PipelineLayout::null(),
            pipeline: vk::Pipeline::null(),
            push_bytes: lower.push.dwords * 4,
            max_groups: limits.max_compute_work_group_count,
        };
        unsafe {
            p.set_layout = device.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
                None,
            )?;
            let layouts = [p.set_layout];
            let ranges = [vk::PushConstantRange::default().stage_flags(CS).size(p.push_bytes)];
            p.layout = device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default().set_layouts(&layouts).push_constant_ranges(&ranges),
                None,
            )?;
            let module =
                device.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&lower.spirv), None)?;
            let stage = vk::PipelineShaderStageCreateInfo::default().module(module).name(c"main").stage(CS);
            let made = device.create_compute_pipelines(
                sv_vkcore::pipeline_cache::handle(&device),
                &[vk::ComputePipelineCreateInfo::default().layout(p.layout).stage(stage)],
                None,
            );
            device.destroy_shader_module(module, None);
            match made {
                Ok(v) => p.pipeline = v[0],
                Err((partial, e)) => {
                    for pipeline in partial {
                        device.destroy_pipeline(pipeline, None);
                    }
                    return Err(e.into());
                }
            }
        }
        Ok(Arc::new(p))
    })?;
    Ok(RECIPES.lock().ok().context("terrain indirection cache poisoned")?[variation].get_or_insert(new).clone())
}

/// Host-visible scratch for one route: engine bytes, the mip table, the count, descriptor pool.
struct Scratch {
    device: Device,
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    pool: vk::DescriptorPool,
    _recipes: Vec<Arc<Recipe>>,
    _page: PagedImage,
}
impl Drop for Scratch {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_descriptor_pool(self.pool, None);
            self.device.destroy_buffer(self.buffer, None);
            self.device.free_memory(self.memory, None);
        }
    }
}

fn aligned(n: usize) -> usize {
    n.div_ceil(ALIGN) * ALIGN
}

/// Native handling of one nonempty batch. Returns 1 (native, skip stock) or an error.
unsafe fn route(image: usize, batch: usize, count: u32, site: u32) -> Result<u32> {
    if count == 0 {
        return Ok(0);
    }
    let remap = site == (*REMAP_SITE as u32);
    ensure!(remap || site == (*UPDATE_SITE as u32), "unknown terrain indirection site {site:08x}");
    let (_, ctx) = unsafe { guest_thread_context(image) };
    ensure!(
        ctx != 0 && unsafe { get::<u32>(ctx + 0x1e690) } == 0,
        "terrain indirection has pending deferred work"
    );
    let recorded = unsafe { route_with(image, batch, count, remap, &mut |work| record(image, ctx, work)) }?;
    ensure!(recorded, "terrain indirection has no owning recording");
    // 0354D77A.. / 0354E656 mark pending GPU work exactly as the stock path does.
    unsafe { put(ctx + WORK, 1u8) };
    Ok(1)
}

/// One nonempty batch on the recording `run` supplies (the legacy arm's deferred recorder or the
/// r425 I block cut). `Ok(false)` when `run` had no recording.
pub(super) unsafe fn route_with(
    image: usize,
    batch: usize,
    count: u32,
    remap: bool,
    run: &mut dyn FnMut(&mut dyn FnMut(&mut chokes::Recording<'_>) -> Result<()>) -> Result<bool>,
) -> Result<bool> {
    ensure!(count != 0, "empty terrain indirection batch");
    let page = terrain::terrain_paged_image(image)?
        .context("terrain indirection batch has no native paged image 0C36C2D0")?;
    let (side, mips) = unsafe { (cell::<u32>(image, SIDE), cell::<u32>(image, MIPS)) };
    ensure!(
        page.side == side
            && page.mips == mips
            && (1..=MAX_MIPS as u32).contains(&mips)
            && page.mip_views.len() == mips as usize
            && side % 8 == 0,
        "terrain indirection paged image shape changed: side={side}/{} mips={mips}/{}",
        page.side,
        page.mips
    );
    let count = count as usize;
    let steps = {
        let bytes = if remap { count * JOB_BYTES } else { count * 8 };
        // SAFETY: the engine owns `bytes` bytes behind the batch (+8) for `count` entries.
        let data = unsafe { std::slice::from_raw_parts((batch + 8) as *const u8, bytes) };
        if remap { remap_steps(data, count, side, mips)? } else { update_steps(data, count)? }
    };
    let selector = unsafe { cell::<u8>(image, (*ROW_SELECTOR)) };
    let mut recipes = Vec::new();
    for variation in 0..4 {
        recipes.push(if steps.iter().any(|s| s.variation == variation) {
            Some(recipe(variation, selector)?)
        } else {
            None
        });
    }
    for s in &steps {
        let r = recipes[s.variation].as_ref().expect("recipe for a planned step");
        ensure!(
            s.groups.iter().zip(r.max_groups).all(|(g, m)| *g <= m),
            "terrain indirection groups {:?} exceed device limits {:?}",
            s.groups,
            r.max_groups
        );
    }
    // Layout: [mip table][count][one slice per step], 256-aligned.
    let table_at = 0usize;
    let count_at = ALIGN;
    let mut at = 2 * ALIGN;
    let mut slices = Vec::new();
    for s in &steps {
        slices.push(at);
        at += aligned(s.data.len().max(4));
    }
    let total = at;
    let scratch = Arc::new(crate::vk_device::with_startup_device(|instance, physical, device| unsafe {
        let buffer = device.create_buffer(
            &vk::BufferCreateInfo::default().size(total as u64).usage(vk::BufferUsageFlags::STORAGE_BUFFER),
            None,
        )?;
        let req = device.get_buffer_memory_requirements(buffer);
        let props = instance.get_physical_device_memory_properties(physical);
        let wanted = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
        let Some(index) = (0..props.memory_type_count).find(|&i| {
            req.memory_type_bits & (1 << i) != 0 && props.memory_types[i as usize].property_flags.contains(wanted)
        }) else {
            device.destroy_buffer(buffer, None);
            bail!("no host-visible coherent memory for the terrain indirection scratch");
        };
        let memory = match device.allocate_memory(
            &vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(index),
            None,
        ) {
            Ok(m) => m,
            Err(e) => {
                device.destroy_buffer(buffer, None);
                return Err(e.into());
            }
        };
        let fill = || -> Result<vk::DescriptorPool> {
            device.bind_buffer_memory(buffer, memory, 0)?;
            let ptr = device.map_memory(memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty())?.cast::<u8>();
            std::ptr::write_bytes(ptr, 0, total);
            let table = mip_table(mips as usize);
            std::ptr::copy_nonoverlapping(table.as_ptr(), ptr.add(table_at), table.len());
            std::ptr::copy_nonoverlapping(mips.to_le_bytes().as_ptr(), ptr.add(count_at), 4);
            for (s, &o) in steps.iter().zip(&slices) {
                std::ptr::copy_nonoverlapping(s.data.as_ptr(), ptr.add(o), s.data.len());
            }
            device.unmap_memory(memory);
            let n = steps.len() as u32;
            let sizes = [
                vk::DescriptorPoolSize::default().ty(vk::DescriptorType::STORAGE_BUFFER).descriptor_count(3 * n),
                vk::DescriptorPoolSize::default()
                    .ty(vk::DescriptorType::STORAGE_IMAGE)
                    .descriptor_count(MAX_MIPS as u32 * n),
            ];
            Ok(device.create_descriptor_pool(
                &vk::DescriptorPoolCreateInfo::default().max_sets(n).pool_sizes(&sizes),
                None,
            )?)
        };
        match fill() {
            Ok(pool) => Ok(Scratch {
                device: device.clone(),
                buffer,
                memory,
                pool,
                _recipes: recipes.iter().flatten().cloned().collect(),
                _page: page.clone(),
            }),
            Err(e) => {
                device.destroy_buffer(buffer, None);
                device.free_memory(memory, None);
                Err(e)
            }
        }
    })?);
    let tracked = chokes::tracked_upload_layout(image, page.image)?;
    ensure!(
        tracked.is_some(),
        "terrain indirection image has no tracked producer: native clear has not written 0C36C2D0 yet"
    );
    run(&mut |rec| {
        ensure!(!rec.dynamic_rendering, "terrain indirection recorded inside rendering");
        for r in recipes.iter().flatten() {
            ensure!(rec.device.handle() == r.device.handle(), "terrain indirection device changed");
        }
        let views: Vec<vk::DescriptorImageInfo> = (0..MAX_MIPS)
            .map(|i| {
                vk::DescriptorImageInfo::default()
                    .image_view(page.mip_views[i.min(mips as usize - 1)])
                    .image_layout(vk::ImageLayout::GENERAL)
            })
            .collect();
        let buffer_info = |at: usize, len: usize| {
            vk::DescriptorBufferInfo::default().buffer(scratch.buffer).offset(at as u64).range(len as u64)
        };
        let binding = NativeBinding::Image {
            owner: "row181-terrain-indirection", dimensions: (mips, 1),
            role: ImageRole::Sampled,
            image: page.image,
            view: page.mip_views[0],
            format: vk::Format::R16_UINT,
            extent: vk::Extent3D { width: side, height: side, depth: 1 },
            usage: vk::ImageUsageFlags::STORAGE,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .base_mip_level(0)
                .level_count(mips)
                .layer_count(1),
            clear: None,
            lease: scratch.clone(),
        };
        chokes::use_image(rec, image, &binding, ImageUse::ComputeStorageWrite)?;
        (rec.retain)(scratch.clone())?;
        let order = |before: bool| {
            // compute write -> compute read/write on the paged image (and the scratch is read-only).
            let access = vk::AccessFlags2::SHADER_STORAGE_READ | vk::AccessFlags2::SHADER_STORAGE_WRITE;
            let any = (vk::PipelineStageFlags2::ALL_COMMANDS, vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE);
            let cs = (vk::PipelineStageFlags2::COMPUTE_SHADER, access);
            let (a, b) = if before { (any, cs) } else { (cs, cs) };
            let barrier = [vk::MemoryBarrier2::default()
                .src_stage_mask(a.0)
                .src_access_mask(a.1)
                .dst_stage_mask(b.0)
                .dst_access_mask(b.1)];
            unsafe {
                rec.device.cmd_pipeline_barrier2(rec.command, &vk::DependencyInfo::default().memory_barriers(&barrier))
            };
        };
        order(true);
        for (i, (s, &o)) in steps.iter().zip(&slices).enumerate() {
            let r = recipes[s.variation].as_ref().expect("recipe for a planned step");
            let layouts = [r.set_layout];
            let set = unsafe {
                rec.device.allocate_descriptor_sets(
                    &vk::DescriptorSetAllocateInfo::default().descriptor_pool(scratch.pool).set_layouts(&layouts),
                )?
            }[0];
            let b0 = buffer_info(o, s.data.len().max(4));
            let b1 = buffer_info(table_at, MAX_MIPS * 4);
            let b3 = buffer_info(count_at, 4);
            let write = |binding: u32, ty| {
                vk::WriteDescriptorSet::default().dst_set(set).dst_binding(binding).descriptor_type(ty)
            };
            unsafe {
                rec.device.update_descriptor_sets(
                    &[
                        write(0, vk::DescriptorType::STORAGE_BUFFER).buffer_info(std::slice::from_ref(&b0)),
                        write(1, vk::DescriptorType::STORAGE_BUFFER).buffer_info(std::slice::from_ref(&b1)),
                        write(2, vk::DescriptorType::STORAGE_IMAGE).image_info(&views),
                        write(3, vk::DescriptorType::STORAGE_BUFFER).buffer_info(std::slice::from_ref(&b3)),
                    ],
                    &[],
                );
                rec.device.cmd_bind_pipeline(rec.command, vk::PipelineBindPoint::COMPUTE, r.pipeline);
                rec.device.cmd_bind_descriptor_sets(
                    rec.command,
                    vk::PipelineBindPoint::COMPUTE,
                    r.layout,
                    0,
                    &[set],
                    &[],
                );
                rec.device.cmd_push_constants(rec.command, r.layout, CS, 0, &vec![0u8; r.push_bytes as usize]);
                rec.device.cmd_dispatch(rec.command, s.groups[0], s.groups[1], s.groups[2]);
            }
            // Each job (and the DB7B -> DFAD pair) reads what the previous dispatch wrote.
            let _ = i;
            order(false);
        }
        Ok(())
    })
}

/// Status: 0 stock (empty batch), 1 native (skip stock loop), 2 refusal.
pub(super) unsafe fn dispatch(image: usize, batch: usize, count: u32, site: u32) -> Result<u32> {
    unsafe { route(image, batch, count, site) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(kind: u32, size: u32, floor: u32) -> Vec<u8> {
        let mut j = vec![0u8; JOB_BYTES];
        j[0x8..0xC].copy_from_slice(&floor.to_le_bytes());
        j[0xC..0x10].copy_from_slice(&kind.to_le_bytes());
        j[0x10..0x14].copy_from_slice(&7u32.to_le_bytes());
        j[0x18..0x1C].copy_from_slice(&size.to_le_bytes());
        j
    }

    #[test]
    fn mip_job_emits_remap_then_mip_zero_only_when_larger() {
        let steps = remap_steps(&job(MIP_JOB, 64, 32), 1, 512, 6).unwrap();
        assert_eq!(steps.iter().map(|s| (s.variation, s.groups)).collect::<Vec<_>>(), [(2, [8, 8, 5]), (3, [8, 8, 1])]);
        let steps = remap_steps(&job(MIP_JOB, 4, 4), 1, 512, 6).unwrap();
        assert_eq!(steps.iter().map(|s| (s.variation, s.groups)).collect::<Vec<_>>(), [(2, [1, 1, 5])]);
    }

    #[test]
    fn other_jobs_run_the_zero_row_with_the_job_tail() {
        let steps = remap_steps(&job(1, 0, 0), 1, 512, 6).unwrap();
        assert_eq!(steps.len(), 1);
        assert_eq!((steps[0].variation, steps[0].groups, steps[0].data.len()), (0, [64, 64, 6], 16));
        assert_eq!(&steps[0].data[..4], &7u32.to_le_bytes());
    }

    #[test]
    fn update_is_one_group_per_record_and_table_is_identity() {
        let steps = update_steps(&[0u8; 24], 3).unwrap();
        assert_eq!((steps[0].variation, steps[0].groups, steps[0].data.len()), (1, [3, 1, 1], 24));
        let t = mip_table(3);
        assert_eq!(&t[..12], &[0, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0]);
        assert!(t[12..].iter().all(|b| *b == 0));
    }
}
