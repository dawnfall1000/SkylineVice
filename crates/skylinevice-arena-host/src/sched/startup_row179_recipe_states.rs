//! Standalone CPU render-state recipes owned by the row-179 post-effects job.

use crate::startup_output::startup_full_effect_mount::FullEffectCatalog;
use crate::startup_output::startup_full_effect_mount::full_effects;
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_fixed_state_presets::RasterPreset;
use crate::startup_fixed_state_presets::raster_preset;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::{Arc, Mutex};

const COMMON_LAYOUT: usize = 0x0b3d_f9a0;
const TRAIL_LAYOUT: usize = 0x0bf1_dd58;
const TRAIL_RASTER: usize = 0x0bf1_dd60;
const TRAIL_DEPTH: usize = 0x0bf1_dd62;
const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const GUARD: u32 = 2;

#[derive(Clone, Copy)]
#[allow(dead_code)] // The pass selects the Vulkan binding when it is recorded.
pub(crate) struct Row179VertexLayout {
    pub(crate) stride: u32,
    pub(crate) format: vk::Format,
}

#[derive(Clone, Copy)]
#[allow(dead_code)] // Stencil reference and depth bounds are supplied by the draw.
pub(crate) struct TrailDepth {
    pub(crate) test: bool,
    pub(crate) compare: vk::CompareOp,
    pub(crate) bounds: bool,
    pub(crate) stencil: vk::StencilOpState,
}

#[derive(Clone, Copy)]
#[allow(dead_code)]
pub(crate) struct TrailStates {
    pub(crate) vertex: Row179VertexLayout,
    pub(crate) raster: RasterPreset,
    pub(crate) depth: [TrailDepth; 4],
}

struct RecipeOwner {
    image: usize,
    catalog: Arc<FullEffectCatalog>,
    common: Option<Row179VertexLayout>,
    trail: Option<TrailStates>,
}

static OWNER: Mutex<Option<RecipeOwner>> = Mutex::new(None);

fn publish(image: usize, work: impl FnOnce(&mut RecipeOwner)) -> Result<u32> {
    let catalog = full_effects()?;
    let mut slot = OWNER.lock().ok().context("row-179 recipe lock poisoned")?;
    let owner = slot.get_or_insert_with(|| RecipeOwner {
        image,
        catalog: Arc::clone(&catalog),
        common: None,
        trail: None,
    });
    ensure!(
        owner.image == image && Arc::ptr_eq(&owner.catalog, &catalog),
        "row-179 recipe owner generation changed"
    );
    work(owner);
    Ok(NATIVE)
}

#[allow(dead_code)]
pub(crate) fn common_vertex_layout(image: usize) -> Result<Row179VertexLayout> {
    let owner = OWNER.lock().ok().context("row-179 recipe lock poisoned")?;
    owner
        .as_ref()
        .filter(|owner| owner.image == image)
        .and_then(|owner| owner.common)
        .context("missing row-179 common vertex layout")
}

#[allow(dead_code)]
pub(crate) fn trail_states(image: usize) -> Result<TrailStates> {
    let owner = OWNER.lock().ok().context("row-179 recipe lock poisoned")?;
    owner
        .as_ref()
        .filter(|owner| owner.image == image)
        .and_then(|owner| owner.trail)
        .context("missing row-179 trail states")
}

/// Byte-checked caller at PE 0x064C150C passes the real packed vertex word and
/// count/mode/flags. Status 1 leaves the legacy pointer cold and skips its store.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row179_vertex_layout(
    image: *const u8,
    vertex: *const u32,
    count: u32,
    mode: u32,
    flags: u32,
) -> u32 {
    effect_bridge_result("row-179 common vertex layout", || {
        ensure!(
            !image.is_null() && !vertex.is_null(),
            "missing row-179 vertex request"
        );
        if unsafe { image.add(COMMON_LAYOUT).cast::<usize>().read_unaligned() } != 0 {
            return Ok(STOCK);
        }
        ensure!(
            (count, mode, flags, unsafe { vertex.read_unaligned() }) == (1, 0, 0, 0x800),
            "row-179 common vertex request changed"
        );
        publish(image.addr(), |owner| {
            owner.common = Some(Row179VertexLayout {
                stride: 8,
                format: vk::Format::R32G32_SFLOAT,
            });
            eprintln!("SkylineVice retained row-179 common RG32F vertex layout");
        })
    })
    .unwrap_or(GUARD)
}

fn trail_depth(
    test: bool,
    compare: vk::CompareOp,
    bounds: bool,
    pass: vk::StencilOp,
    stencil_compare: vk::CompareOp,
) -> TrailDepth {
    TrailDepth {
        test,
        compare,
        bounds,
        stencil: vk::StencilOpState::default()
            .fail_op(vk::StencilOp::KEEP)
            .pass_op(pass)
            .depth_fail_op(vk::StencilOp::KEEP)
            .compare_op(stencil_compare)
            .compare_mask(0xff)
            .write_mask(0xff),
    }
}

/// Byte-checked original call at PE 0x02F43639. The neighboring TrailIntersect
/// effect setup and CPU coefficient generation run in the unmodified parent.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row179_trail_states(image: *const u8) -> u32 {
    effect_bridge_result("row-179 TrailIntersect states", || {
        ensure!(!image.is_null(), "missing TrailIntersect image");
        let legacy_layout = unsafe { image.add(TRAIL_LAYOUT).cast::<usize>().read_unaligned() };
        let legacy_raster = unsafe { image.add(TRAIL_RASTER).read() };
        let legacy_depth = unsafe { image.add(TRAIL_DEPTH).cast::<[u16; 4]>().read_unaligned() };
        if legacy_layout != 0
            || !matches!(legacy_raster, 0 | 0xff)
            || legacy_depth.into_iter().any(|id| !matches!(id, 0 | 0x1ff))
        {
            return Ok(STOCK);
        }
        let depth = [
            trail_depth(
                false,
                vk::CompareOp::ALWAYS,
                false,
                vk::StencilOp::ZERO,
                vk::CompareOp::ALWAYS,
            ),
            trail_depth(
                true,
                vk::CompareOp::GREATER_OR_EQUAL,
                true,
                vk::StencilOp::REPLACE,
                vk::CompareOp::ALWAYS,
            ),
            trail_depth(
                true,
                vk::CompareOp::GREATER_OR_EQUAL,
                true,
                vk::StencilOp::REPLACE,
                vk::CompareOp::EQUAL,
            ),
            trail_depth(
                false,
                vk::CompareOp::GREATER_OR_EQUAL,
                true,
                vk::StencilOp::REPLACE,
                vk::CompareOp::EQUAL,
            ),
        ];
        publish(image.addr(), |owner| {
            owner.trail = Some(TrailStates {
                vertex: Row179VertexLayout {
                    stride: 12,
                    format: vk::Format::R32G32B32_SFLOAT,
                },
                raster: raster_preset(vk::PolygonMode::FILL, vk::CullModeFlags::FRONT, false),
                depth,
            });
            eprintln!(
                "SkylineVice retained row-179 trail vertex, raster and four depth/stencil recipes"
            );
        })
    })
    .unwrap_or(GUARD)
}

/// Original post-effects teardown, before the stock TrailIntersect slot checks.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_row179_recipe_states(image: *const u8) -> bool {
    effect_bridge_result("row-179 recipe retirement", || {
        super::startup_trail_intersect::retire_trail_intersect(image.addr())?;
        let mut slot = OWNER.lock().ok().context("row-179 recipe lock poisoned")?;
        if let Some(owner) = slot.as_ref() {
            ensure!(
                owner.image == image.addr(),
                "row-179 retirement image changed"
            );
        }
        *slot = None;
        Ok(())
    })
    .is_some()
}
