//! Row 181's per-frame ProcessFeedbackBuffer and ComputeFeedbackList passes.
//! CPU bindings are engine publications, never reads of console descriptors.
use super::{GRID, MIPS, SIDE, TABLE, TABLE_BYTES, cell, get, grid_slot, terrain};
use crate::startup_effect_readiness::{EffectReadiness, PassStages};
use crate::startup_reader_chokes::startup_reader_deferred::{guest_thread_context, record};
use crate::startup_reader_chokes::{self as chokes, ImageUse, NativeBinding, Recording};
use crate::startup_row181_terrain_consumers::binding;
use crate::startup_texture_compression::dispatch::{Dispatch, Pipeline, create_pipeline};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::atomic::AtomicU32;
use std::sync::{Arc, Mutex};
use sv_shader::{BindingDetail, DescKind, ImageDim, Options, ResourcePath};

const EFFECT: &str = "terrain_virtual_texture";
static LOOKUP: sv_core::startup_symbols::Address = sv_core::startup_symbols::Address::new(|| {
    sv_core::sym!("Row181TerrainPedRow181TerrainPedGlobal46")
});
static SELECTOR: sv_core::startup_symbols::Address = sv_core::startup_symbols::Address::new(|| {
    sv_core::sym!("Row181TerrainFeedbackSelector0C36C299")
});
const CS: vk::ShaderStageFlags = vk::ShaderStageFlags::COMPUTE;
static PROCESS: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| {
    (sv_core::sym!("Row181TerrainComputeFeedbackAnchorsAnchor21")) as u32
});
static LIST: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| {
    (sv_core::sym!("Row181TerrainComputeFeedbackAnchorsAnchor22")) as u32
});
const TYPES_PROCESS: [vk::DescriptorType; 2] = [
    vk::DescriptorType::SAMPLED_IMAGE,
    vk::DescriptorType::STORAGE_BUFFER,
];
const TYPES_LIST: [vk::DescriptorType; 2] = [
    vk::DescriptorType::STORAGE_BUFFER,
    vk::DescriptorType::STORAGE_BUFFER,
];
struct Recipe {
    pipeline: Arc<Pipeline>,
    user_offset: usize,
    stride_offset: Option<usize>,
    push_bytes: usize,
    types: [vk::DescriptorType; 2],
}
static RECIPES: Mutex<[Option<Arc<Recipe>>; 2]> = Mutex::new([None, None]);

pub(super) fn retire() -> bool {
    let mut recipes = RECIPES.lock().unwrap_or_else(|e| e.into_inner());
    let live = recipes.iter().any(Option::is_some);
    *recipes = [None, None];
    live
}

/// Build both recipes before the full FXDB is published. Publish neither until
/// both have passed the reflection checks and created a VkPipeline.
pub(super) fn prebuild(db: &EffectReadiness) -> Result<()> {
    let prepared = [Some(build_recipe(db, false)?), Some(build_recipe(db, true)?)];
    let mut recipes = RECIPES.lock().ok().context("terrain feedback recipe cache poisoned")?;
    ensure!(recipes.iter().all(Option::is_none), "terrain feedback recipes already prebuilt");
    *recipes = prepared;
    Ok(())
}

/// The BA48 lookup view the process pass samples (240x135, `0643D8A0` format byte 0x2A).
/// The lowering's component type follows it (AA3c).
const LOOKUP_FORMAT: vk::Format = vk::Format::R32_UINT;

fn build_recipe(db: &EffectReadiness, list: bool) -> Result<Arc<Recipe>> {
    // 0643D935 publishes technique feedback. 0354A9C4/AC6B pick rows
    // +0x30/+0x48 relative to its first pass row.
    let index = usize::from(list);
    let effect = db.effect(EFFECT).context("terrain effect missing")?;
    ensure!(effect.techniques.iter().any(|t| t.ordinal == 1
        && crate::startup_effect_db::name_hash(&db.catalog().bytes()[t.name.clone()]) == 0xf435_a83b),
        "terrain feedback technique identity changed");
    let pass = effect
        .pass(1, index + 2)
        .context("terrain feedback variation missing")?;
    let PassStages::Compute(id) = pass.stages else {
        anyhow::bail!("terrain feedback pass is not compute")
    };
    let input = sv_shader::fxdb::pass_stage_input(db, &pass.stages, id)?;
    let expected = if list {
        (2690, 0x29d2_a1e4_ce05_9750)
    } else {
        (2689, 0x9b6b_630a_74d9_c9c4)
    };
    ensure!(
        id.family == 5 && id.ordinal == expected.0 && sv_shader::fnv1a64(input.code) == expected.1,
        "terrain feedback shader identity changed ({id:?})"
    );
    let mut reflection = sv_shader::reflect::ReflectOptions::default();
    let table = ResourcePath::user(0, 0);
    let second = ResourcePath::user(0, 0x10);
    // 2689: the only table store (0x8c) takes v0 = 0xff (0x4c).
    // Duplicate destinations therefore write identical bytes; the packed
    // And/Or sequence is safe for this write-only pass once all lanes finish.
    // 2690 reads those bytes in a later, synchronized dispatch.
    reflection.packed_r8_uint.insert(table.key());
    if !list {
        reflection.comp_hints.insert(second.key(), crate::startup_sv_pixel_binding::binder::format_component(LOOKUP_FORMAT));
    }
    let lower = crate::startup_sv_pixel_binding::lower_stage_with_reflection(
        &input, &Options::default(), &reflection, Default::default(),
    )?;
    ensure!(
        lower.required_subgroup_size.is_none() && lower.workgroup == Some([8, 8, 1]),
        "terrain feedback wave policy or group dimensions changed"
    );
    let types = if list { TYPES_LIST } else { TYPES_PROCESS };
    let expected = if list {
        [
            (table, DescKind::StorageBuffer, false),
            (second, DescKind::StorageBuffer, true),
        ]
    } else {
        [
            (
                second,
                DescKind::SampledImage {
                    dim: ImageDim::D2,
                    arrayed: false,
                    ms: false,
                    comp: crate::startup_sv_pixel_binding::binder::format_component(LOOKUP_FORMAT),
                },
                false,
            ),
            (table, DescKind::StorageBuffer, true),
        ]
    };
    ensure!(
        lower.descriptors.len() == 2
            && lower.descriptors.iter().zip(expected).enumerate().all(
                |(i, (d, (path, kind, write)))| d.set == 0
                    && d.binding == i as u32
                    && d.detail == BindingDetail::Single
                    && d.kind == kind
                    && d.source == path
                    && d.writable == write
            ),
        "terrain feedback descriptor provenance changed: {:?}",
        lower.descriptors
    );
    let user = lower
        .push
        .field("user")
        .context("terrain feedback missing direct user constants")?;
    ensure!(
        user.dwords == if list { 4 } else { 3 },
        "terrain feedback direct-user shape changed\n{:?}",
        lower.push
    );
    let stride_offset = if list {
        let stride = lower
            .push
            .field("buffer_stride_1")
            .context("terrain list counter stride missing")?;
        ensure!(
            stride.dwords == 1 && lower.push.fields.len() == 2,
            "terrain list push ABI changed"
        );
        Some((stride.at * 4) as usize)
    } else {
        ensure!(
            lower.push.fields.len() == 1,
            "terrain process feedback push ABI changed"
        );
        None
    };
    let recipe = Arc::new(Recipe {
        pipeline: create_pipeline(&lower, &types, false)?,
        types,
        user_offset: (user.at * 4) as usize,
        stride_offset,
        push_bytes: (lower.push.dwords * 4) as usize,
    });
    Ok(recipe)
}

fn recipe(list: bool, selector: usize) -> Result<Arc<Recipe>> {
    ensure!(selector == 1, "terrain feedback selector changed: {selector}");
    RECIPES.lock().ok().context("terrain feedback recipe cache poisoned")?[usize::from(list)]
        .clone()
        .context("terrain feedback recipes were not prebuilt at FXDB mount")
}

fn memory_barrier(rec: &Recording<'_>, before: bool) {
    let all = vk::PipelineStageFlags2::ALL_COMMANDS;
    let cs = vk::PipelineStageFlags2::COMPUTE_SHADER;
    let read = vk::AccessFlags2::SHADER_STORAGE_READ;
    let write = vk::AccessFlags2::SHADER_STORAGE_WRITE;
    let dep = if before {
        vk::MemoryBarrier2::default()
            .src_stage_mask(all)
            .src_access_mask(vk::AccessFlags2::MEMORY_WRITE)
            .dst_stage_mask(cs)
            .dst_access_mask(read | write)
    } else {
        vk::MemoryBarrier2::default()
            .src_stage_mask(cs)
            .src_access_mask(write)
            // r51-s1: the BA50 grid slot is read back by the CPU at 0354B0BE after the frame retires.
            .dst_stage_mask(all | vk::PipelineStageFlags2::HOST)
            .dst_access_mask(
                vk::AccessFlags2::MEMORY_READ
                    | vk::AccessFlags2::MEMORY_WRITE
                    | vk::AccessFlags2::HOST_READ,
            )
    };
    unsafe {
        rec.device.cmd_pipeline_barrier2(
            rec.command,
            &vk::DependencyInfo::default().memory_barriers(std::slice::from_ref(&dep)),
        )
    };
}

unsafe fn route(image: usize, batch: usize, groups: [u32; 3], site: u32) -> Result<u32> {
    let state = terrain::skylinevice_row181_rest_terrain_selectors(image);
    if [
        (sv_core::sym!("TerrainIndirectionNonemptyRemapProducer")) as u32,
        (sv_core::sym!("TerrainIndirectionNonemptyUpdateProducer")) as u32,
    ]
    .contains(&site)
    {
        // Both hooks run on the taken nonempty edge, before uploads, effect
        // table reads, and transition recording. Preserve stock only when
        // neither the virtual-texture selectors nor the paged image is native.
        if groups[0] == 0 || (state == 0 && terrain::terrain_paged_image(image)?.is_none()) {
            return Ok(0);
        }
        // r51-s7: native FXDB 2691..2694 dispatches over the paged image; status 1 skips
        // the stock loop (thunk resumes at 0354E09B / 0354E601).
        return unsafe { super::indirection::dispatch(image, batch, groups[0], site) };
    }
    if state == 0 {
        return Ok(0);
    }
    ensure!(
        state & 0x10000 != 0,
        "native terrain effect has no feedback selector"
    );
    let list = site == *LIST;
    ensure!(
        list || site == *PROCESS,
        "unknown terrain compute site {site:08x}"
    );
    let side = unsafe { cell::<u32>(image, SIDE) };
    let mips = unsafe { cell::<u32>(image, MIPS) };
    // 0354AB4E..AB6D and 0354ADF5..AE17 derive these from B8/BC.
    let [x, y, z] = if list {
        [side / 8 + 1, side / 8 + 1, mips]
    } else {
        [31, 17, mips]
    };
    if z == 0 {
        return Ok(1);
    }
    ensure!(
        u64::from(side) * u64::from(side) * u64::from(mips) == TABLE_BYTES && mips <= 6,
        "terrain feedback extent changed: side={side} mips={mips}"
    );
    let (_, ctx) = unsafe { guest_thread_context(image) };
    ensure!(
        ctx != 0 && unsafe { get::<u32>(ctx + 0x1e690) } == 0,
        "terrain feedback has pending deferred work"
    );
    let record_ptr = unsafe { cell::<usize>(image, TABLE) };
    let NativeBinding::Buffer {
        buffer,
        offset,
        range,
        shader_offset: 0,
        format: None,
        lease,
        ..
    } = (unsafe { binding(image, record_ptr) })?
        .context("terrain feedback needs a live page table")?
    else {
        anyhow::bail!("terrain feedback table is not a packed SSBO");
    };
    ensure!(range == TABLE_BYTES, "terrain feedback range changed");
    let table = vk::DescriptorBufferInfo::default()
        .buffer(buffer)
        .offset(offset)
        .range(range);
    let (source, grid) = if list {
        let shell = unsafe { cell::<usize>(image, GRID) };
        let grid = terrain::terrain_grid_ranges(image, shell)?
            .context("terrain feedback list has no BA50 grid roots")?;
        ensure!(
            (shell + 0x50) % 4 == 0,
            "terrain grid rotation is unaligned"
        );
        let rotation = unsafe { AtomicU32::from_ptr((shell + 0x50) as *mut u32) };
        let slots = if unsafe { get::<u8>(shell + 0x54) } & 8 == 0 {
            3
        } else {
            1
        };
        let epoch = unsafe {
            cell::<u32>(
                image,
                sv_core::sym!("OutputAdvancePresentedFrameImageOperand5"),
            )
        };
        (None, Some(grid[grid_slot(rotation, epoch, slots)].clone()))
    } else {
        let source = unsafe { binding(image, cell(image, *LOOKUP)) }?
            .context("terrain feedback input BA48 is not native")?;
        ensure!(
            matches!(source, NativeBinding::Image { format, extent, usage, range, .. }
            if format == LOOKUP_FORMAT && extent.width == 240 && extent.height == 135 && extent.depth == 1 && range.base_mip_level == 0
              && range.level_count == 1 && range.layer_count == 1 && usage.contains(vk::ImageUsageFlags::SAMPLED)),
            "terrain feedback BA48 is not the 240x135 R32_UINT lookup"
        );
        (Some(source), None)
    };
    let r = recipe(list, usize::from(unsafe { cell::<u8>(image, *SELECTOR) }))?;
    let mut push = vec![0; r.push_bytes];
    let scalar = r.user_offset + 8;
    push[scalar..scalar + 4].copy_from_slice(&side.to_le_bytes());
    if let Some(stride) = r.stride_offset {
        push[scalar + 4..scalar + 8].copy_from_slice(&mips.to_le_bytes());
        push[stride..stride + 4].copy_from_slice(&4u32.to_le_bytes());
    }
    ensure!(
        record(image, ctx, &mut |rec| {
            let p = &r.pipeline;
            ensure!(
                rec.device.handle() == p.device.handle() && !rec.dynamic_rendering,
                "terrain feedback context changed"
            );
            let sizes = if list {
                vec![
                    vk::DescriptorPoolSize::default()
                        .ty(vk::DescriptorType::STORAGE_BUFFER)
                        .descriptor_count(2),
                ]
            } else {
                r.types
                    .iter()
                    .map(|&ty| vk::DescriptorPoolSize::default().ty(ty).descriptor_count(1))
                    .collect()
            };
            let pool = unsafe {
                rec.device.create_descriptor_pool(
                    &vk::DescriptorPoolCreateInfo::default()
                        .max_sets(1)
                        .pool_sizes(&sizes),
                    None,
                )?
            };
            let dispatch = Arc::new(Dispatch {
                program: p.clone(),
                pool,
            });
            let layouts = [p.descriptors];
            let set = unsafe {
                rec.device.allocate_descriptor_sets(
                    &vk::DescriptorSetAllocateInfo::default()
                        .descriptor_pool(pool)
                        .set_layouts(&layouts),
                )?
            }[0];
            let write = |i: u32| {
                vk::WriteDescriptorSet::default()
                    .dst_set(set)
                    .dst_binding(i)
                    .descriptor_type(r.types[i as usize])
            };
            if let Some(source @ NativeBinding::Image { view, .. }) = &source {
                let info = vk::DescriptorImageInfo::default()
                    .image_view(*view)
                    .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL);
                unsafe {
                    rec.device.update_descriptor_sets(
                        &[
                            write(0).image_info(std::slice::from_ref(&info)),
                            write(1).buffer_info(std::slice::from_ref(&table)),
                        ],
                        &[],
                    )
                };
                chokes::use_image(rec, image, source, ImageUse::ComputeSampled)?;
            } else {
                let grid = grid
                    .as_ref()
                    .context("terrain feedback list grid vanished")?;
                let output = grid.binding();
                unsafe {
                    rec.device.update_descriptor_sets(
                        &[
                            write(0).buffer_info(std::slice::from_ref(&table)),
                            write(1).buffer_info(std::slice::from_ref(&output)),
                        ],
                        &[],
                    )
                };
                (rec.retain)(Arc::new(grid.clone()))?;
            }
            (rec.retain)(dispatch)?;
            (rec.retain)(lease.clone())?;
            memory_barrier(rec, true);
            unsafe {
                rec.device.cmd_bind_pipeline(
                    rec.command,
                    vk::PipelineBindPoint::COMPUTE,
                    p.pipeline,
                );
                rec.device.cmd_bind_descriptor_sets(
                    rec.command,
                    vk::PipelineBindPoint::COMPUTE,
                    p.layout,
                    0,
                    &[set],
                    &[],
                );
                rec.device
                    .cmd_push_constants(rec.command, p.layout, CS, 0, &push);
                rec.device.cmd_dispatch(rec.command, x, y, z);
            }
            memory_barrier(rec, false);
            let tag = if list { "terrain_feedback_list" } else { "terrain_feedback_process" };
            super::trace_recorded(site, tag, ctx, rec.frame, side, mips);
            Ok(())
        })?,
        "terrain feedback has no owning recording"
    );
    // The early producer cut skips the stock writes at AB68/AE12. Reissue
    // their engine work bit only once recording actually owns the dispatch.
    unsafe { super::put(ctx + super::WORK, 1u8) };
    Ok(1)
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_dispatch_terrain_feedback(
    image: usize,
    ctx: usize,
    x: u32,
    y: u32,
    z: u32,
    site: u32,
) -> u32 {
    match std::panic::catch_unwind(|| unsafe { route(image, ctx, [x, y, z], site) }) {
        Ok(Ok(status)) => status,
        Ok(Err(err)) => {
            eprintln!("[arena] terrain feedback {site:08x}: {err:#}");
            2
        }
        Err(_) => {
            eprintln!("[arena] terrain feedback {site:08x} panic");
            2
        }
    }
}
