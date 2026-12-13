//! Row 189: native LightModeData_Reset at the engine's first particle reset interval.
//! CS1136 writes a zero dword to indices 0..8 in each of two disjoint full views.
//! No guest shader object or descriptor is needed for the equivalent Vulkan fills.
use super::ptx_prerender;
use crate::startup_effect_readiness::{PassStages, StageId};
use crate::startup_prim_grid_roots::resolve_prerender_root;
use crate::startup_prim_rawview::{NativeRawView, RootBacking, ViewClass, acquire};
use crate::startup_title_memory::read_title_memory;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::Arc;

static ROOT_CELLS: std::sync::LazyLock<[usize; 2]> = std::sync::LazyLock::new(|| {
    [
        sv_core::sym!("PtxResetRootCells10CDC69F0"),
        sv_core::sym!("PtxResetRootCells20CDC6A00"),
    ]
});
static SEMANTIC_CELLS: std::sync::LazyLock<[usize; 2]> = std::sync::LazyLock::new(|| {
    [
        sv_core::sym!("PtxResetSemanticCells10CDC6A9C"),
        sv_core::sym!("PtxResetSemanticCells20CDC6A9E"),
    ]
});
const RESET: StageId = StageId {
    family: 5,
    ordinal: 1136,
};
const BYTE_COUNT: u64 = 8 * 4;

fn u64_at(at: usize) -> Result<u64> {
    let mut bytes = [0; 8];
    read_title_memory(at as *const u8, &mut bytes)?;
    Ok(u64::from_le_bytes(bytes))
}

fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

fn is_full_reset_view(view: &NativeRawView, root: usize, backing: &RootBacking) -> bool {
    view.root == root
        && view.backing_generation == backing.generation
        && view.buffer == backing.buffer
        && view.buffer != vk::Buffer::null()
        && view.shape.class
            == (ViewClass::Typed {
                engine_format: 0x2a,
                format: vk::Format::R32_UINT,
                stride: 4,
            })
        && view.shape.records == 8
        && view.shape.offset == 0
        && view.shape.range == BYTE_COUNT
        && view.offset == backing.base
        && view.offset % 4 == 0
        && view.shader_offset == 0
        && view.range == BYTE_COUNT
        && backing.size == BYTE_COUNT
}

type ResetViews = [Arc<NativeRawView>; 2];

fn validate_shader(elf: usize, owner: &super::PtxPrerender) -> Result<()> {
    // Pin both the mounted selector and the executable contents underlying the
    // exact equivalent fill. Never promote readiness alone to a GPU recipe.
    let mut selector = [0; 1];
    read_title_memory(
        (elf + sv_core::sym!("PtxResetPtxResetTechniqueSelector0CDC6A8C")) as *const u8,
        &mut selector,
    )?;
    ensure!(
        selector[0] == owner.selectors[12],
        "particle reset selector publication changed"
    );
    let pass = owner
        .pass(12, 0)
        .context("missing particle reset selector")?;
    ensure!(
        matches!(pass.stages, PassStages::Compute(id) if id == RESET),
        "particle reset stage changed"
    );
    let ready = owner.readiness();
    let stage = ready.stage(RESET).context("particle reset stage absent")?;
    let program = stage
        .program
        .as_ref()
        .context("particle reset shader unreflected")?;
    let bytes = ready.catalog().bytes();
    ensure!(
        stage.key == 0x5e17_1fe9_f10e_6be4
            && fnv(&bytes[program.header.clone()]) == 0x93b7_7df3_c064_a77b
            && fnv(&bytes[program.code.clone()]) == 0x0443_36d6_4d4f_1954
            && program
                .reflection
                .compute
                .as_ref()
                .is_some_and(|cs| cs.workgroup == [8, 1, 1]),
        "particle reset shader identity or dimensions changed"
    );
    Ok(())
}

fn prepare_reset(image: usize, elf: usize, allow_stock: bool) -> Result<Option<ResetViews>> {
    let owner = ptx_prerender(elf)?;
    let roots = ROOT_CELLS.map(|cell| {
        let root = u64_at(elf + cell)? as usize;
        Ok::<_, anyhow::Error>((root, resolve_prerender_root(image, root)))
    });
    if allow_stock && owner.is_none() {
        for root in roots {
            ensure!(root?.1.is_none(), "stock reset cannot use native roots");
        }
        return Ok(None);
    }

    // Sample the two independent publications even when the selector or one
    // of the backing/alias pairs is missing. No command until both validate.
    let shader = owner
        .as_deref()
        .context("missing native ptx_prerender owner")
        .and_then(|owner| validate_shader(elf, owner));
    let mut slots = [0u16; 2];
    let mut views = Vec::with_capacity(2);
    let mut details = Vec::new();
    for (i, root) in roots.into_iter().enumerate() {
        let alias = u64_at(elf + ROOT_CELLS[i] + 8).map(|p| p as usize);
        let view = alias
            .as_ref()
            .map_err(|e| anyhow::anyhow!("{e:#}"))
            .and_then(|&record| acquire(image, record))
            .and_then(|view| view.context("alias not live"));
        let mut word = [0; 2];
        let slot = read_title_memory((elf + SEMANTIC_CELLS[i]) as *const u8, &mut word)
            .map(|_| u16::from_le_bytes(word));
        let valid = match (&root, &view, &slot) {
            (Ok((key, Some(backing))), Ok(view), Ok(slot))
                if is_full_reset_view(view, *key, backing) =>
            {
                slots[i] = *slot;
                views.push(Arc::clone(view));
                true
            }
            _ => false,
        };
        details.push(format!(
            "slot {i} cell={:#x} root={:#x?} generation={:?} alias={alias:#x?} view={:#x?} semantic={slot:?} valid={valid}",
            ROOT_CELLS[i],
            root.as_ref().map(|(key, _)| key),
            root.as_ref().ok().and_then(|(_, b)| b.as_ref().map(|b| b.generation)),
            view.as_ref().map(|v| (v.root, v.backing_generation, v.offset, v.range)),
        ));
    }
    shader.with_context(|| format!("particle reset inputs {details:?}"))?;
    let owner = owner.context("missing native ptx_prerender owner")?;
    let views: ResetViews = views.try_into().map_err(|_| anyhow::anyhow!(
        "particle reset missing row 189 backing or invalid alias geometry/generation {details:?}"
    ))?;
    ensure!(
        slots == [owner.samplers[5], owner.samplers[6]]
            && !slots.contains(&0)
            && slots[0] >> 2 != slots[1] >> 2
            && views[0].buffer != views[1].buffer,
        "particle reset output aliases overlap, changed, or are disabled {details:?}"
    );
    Ok(Some(views))
}

fn fill(rec: &mut crate::startup_reader_chokes::Recording<'_>, views: &ResetViews) -> Result<()> {
    // Retain both allocations through the recording fence before issuing any command.
    ensure!(
        rec.key.is_some(),
        "particle reset has no live recording identity"
    );
    for view in views {
        (rec.retain)(Arc::clone(view) as Arc<dyn Send + Sync>)?;
    }
    let barrier = |view: &NativeRawView| {
        vk::BufferMemoryBarrier2::default()
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .buffer(view.buffer)
            .offset(view.offset)
            .size(BYTE_COUNT)
    };
    let before: Vec<_> = views
        .iter()
        .map(|view| {
            barrier(view)
                .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
                .src_access_mask(vk::AccessFlags2::MEMORY_WRITE | vk::AccessFlags2::MEMORY_READ)
                .dst_stage_mask(vk::PipelineStageFlags2::ALL_TRANSFER)
                .dst_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
        })
        .collect();
    let after: Vec<_> = views
        .iter()
        .map(|view| {
            barrier(view)
                .src_stage_mask(vk::PipelineStageFlags2::ALL_TRANSFER)
                .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
                .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
                .dst_access_mask(vk::AccessFlags2::MEMORY_WRITE | vk::AccessFlags2::MEMORY_READ)
        })
        .collect();
    unsafe {
        rec.device.cmd_pipeline_barrier2(
            rec.command,
            &vk::DependencyInfo::default().buffer_memory_barriers(&before),
        );
        for view in views {
            rec.device
                .cmd_fill_buffer(rec.command, view.buffer, view.offset, BYTE_COUNT, 0);
        }
        rec.device.cmd_pipeline_barrier2(
            rec.command,
            &vk::DependencyInfo::default().buffer_memory_barriers(&after),
        );
    }
    Ok(())
}

/// The native job has no stock wrapper or context dirty callback. Its caller
/// orders this operation at 08210AAD on the active MainView primary.
pub(crate) fn record_job_reset(image: usize) -> Result<()> {
    use crate::native_mainview::services;
    ensure!(
        services::job_env()?.image == image,
        "particle reset job image changed"
    );
    let elf = image
        .checked_add(0x10000)
        .context("particle ELF address overflow")?;
    let views = prepare_reset(image, elf, false)?.context("missing native particle reset")?;
    services::with_job_recording(&mut |rec| fill(rec, &views))
}

fn record_reset(image: usize, wrapper: usize) -> Result<u32> {
    let elf = image
        .checked_add(0x10000)
        .context("particle ELF address overflow")?;
    let Some(views) = prepare_reset(image, elf, true)? else {
        return Ok(0);
    };
    ensure!(wrapper != 0, "missing particle reset renderer wrapper");
    let table = u64_at(wrapper)? as usize;
    let known_table = [
        elf + sv_core::sym!("RetailGfxContextWrapperVtable"),
        elf + sv_core::sym!("RtSceneHooksPsrVtablesTable9"),
    ]
    .contains(&table);
    if !known_table {
        // Unknown wrapper class: the pending-callback test below also folds in the +123B8 mask.
        sv_core::startup_guard_log::observe_once(
            "particle reset ctx vtable",
            table.wrapping_sub(elf) as u64,
            || {
                format!(
                    "particle reset wrapper vtable RVA {:#x}; admitted with the combined dirty mask",
                    table.wrapping_sub(elf)
                )
            },
        );
    }
    let context = u64_at(wrapper + 8)? as usize;
    ensure!(context != 0, "missing particle reset context");
    // +168 runs a distinct stock callback when this mask is set. Do not elide
    // it or call it from the Rust recording; it needs its own ordered owner.
    let mut dirty = u64_at(context + 0x20)?;
    if table == elf + sv_core::sym!("RtSceneHooksPsrVtablesTable9") || !known_table {
        dirty |= u64_at(context + 0x123b8)?;
    }
    ensure!(
        dirty & 0x300_0000_0000 == 0 || u64_at(context + 0x121a0)? == 0,
        "particle reset would bypass a pending stock context callback"
    );
    let recorded =
        crate::startup_output::deferred_recorder(image, context, &mut |rec| fill(rec, &views))?;
    ensure!(
        recorded,
        "particle reset missed its active native recording"
    );
    Ok(1)
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_startup_ptx_modedata_reset(image: usize, wrapper: usize) -> u32 {
    crate::startup_guard_log::effect_bridge_result("particle LightModeData_Reset 08210AAD", || {
        record_reset(image, wrapper)
    })
    .unwrap_or(2)
}
