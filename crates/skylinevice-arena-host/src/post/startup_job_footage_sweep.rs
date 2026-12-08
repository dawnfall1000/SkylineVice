//! CPU configurations for the row-179 Footage subobject and its stock format vector.

use super::startup_job_footage::{
    JobFootage, job_footage_inputs, skylinevice_job_footage_native_receiver,
};
use crate::startup_im_archive::IM_POST_PRESENT_TECHNIQUES;
use sv_core::startup_guard_log::effect_bridge_result;
use sv_vkcore::startup_fixed_state_presets::DepthOnlyState;
use sv_vkcore::startup_fixed_state_presets::RETAIL_DEPTH_ONLY_DEFAULTS;
use sv_vkcore::startup_fixed_state_presets::RETAIL_RASTER_DEFAULTS;
use sv_vkcore::startup_fixed_state_presets::StartupColorState;
use sv_effects::startup_effect_db::name_hash;
use sv_vkcore::startup_fixed_state_presets::RasterPreset;
use sv_effects::startup_default_tail::{ColorBlend, ColorRecipe, RecipeRegistration};
use sv_effects::startup_effect_readiness::{EffectReadiness, PassReadiness, PassStages, StageId};
use anyhow::{Context, Result, ensure};
use std::sync::Arc;
use std::sync::atomic::Ordering;

static PARENT: sv_core::startup_symbols::Address = sv_core::startup_symbols::Address::new(|| {
    sv_core::sym!("RetailRow179PostEffectsParent") + 0x10000
});
const RECEIVER: usize = 0x1270;
static LEGACY_IM: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailLateImRecipeEffect") + 0x10000);
static VERTEX_DESTINATION: std::sync::LazyLock<u32> =
    std::sync::LazyLock::new(|| sv_core::sym!("RetailImRectangleVertexRecipeOwner") as u32);
const TECHNIQUES: usize = 29;

#[derive(Clone, Copy)]
#[allow(dead_code)] // Owned input for selected later renderer consumers.
struct GraphicsKey {
    pass: usize,
    stages: [StageId; 2],
    depth: DepthOnlyState,
    raster: RasterPreset,
    color: StartupColorState,
    vertex_words: Option<&'static [u32]>,
    formats: [u8; 9],
    flags: u16,
}

#[allow(dead_code)] // One retained configuration for each format, bank, technique and variation.
struct FormatBank {
    formats: [u8; 9],
    banks: [[Vec<GraphicsKey>; TECHNIQUES]; 2],
}

pub(super) struct JobFootageSweep {
    formats: Vec<FormatBank>,
    #[allow(dead_code)] // Consumer at receiver +A0.
    terminal_im: GraphicsKey,
    _readiness: Arc<EffectReadiness>,
}

fn key(
    readiness: &EffectReadiness,
    pass: &PassReadiness,
    depth: DepthOnlyState,
    raster: RasterPreset,
    vertex_words: Option<&'static [u32]>,
    formats: [u8; 9],
    flags: u16,
) -> Result<GraphicsKey> {
    ensure!(
        readiness.catalog().bytes()[pass.record.start + 10] & 15 == 0,
        "footage pass has an unported state override"
    );
    let PassStages::Graphics {
        vertex,
        fragment: Some(fragment),
        ..
    } = pass.stages
    else {
        anyhow::bail!("footage pass has no complete graphics stage pair");
    };
    Ok(GraphicsKey {
        pass: pass.ordinal,
        stages: [vertex, fragment],
        depth,
        raster,
        color: crate::startup_post_services::startup_color_state_from_recipe(ColorRecipe {
            target_blend: [ColorBlend::Disabled; 8],
            target_write_mask: [0xf; 8],
        }),
        vertex_words,
        formats,
        flags,
    })
}

impl JobFootageSweep {
    fn prepare(owner: &JobFootage, formats: &[[u8; 9]]) -> Result<Self> {
        crate::startup_post_services::with_archive(|archive| {
            let archive = archive.context("missing archive owner")?;
            let initial = archive
                .composition
                .effects
                .as_ref()
                .context("missing init effect catalog")?;
            ensure!(
                Arc::ptr_eq(&initial.readiness, &owner.readiness),
                "footage catalog changed"
            );
            let im = archive
                .composition
                .im
                .as_ref()
                .context("missing native immediate effect")?;
            let post = im
                .post_present
                .as_ref()
                .context("missing post-present immediate selectors")?;
            let im_effect = initial
                .readiness
                .effect("im")
                .context("missing mounted immediate effect")?;
            let im_selector = post.techniques[1].context("missing immediate selector 1")?;
            let im_technique = im_effect
                .techniques
                .get(im_selector)
                .context("invalid immediate selector 1")?;
            ensure!(
                im.ordinal == im_effect.ordinal
                    && name_hash(&initial.readiness.catalog().bytes()[im_technique.name.clone()])
                        == IM_POST_PRESENT_TECHNIQUES[1],
                "immediate selection changed for footage"
            );
            let tail = archive
                .composition
                .default_tail
                .as_ref()
                .context("missing default vertex declarations")?;
            let (_, slot) = tail
                .vertex_slots
                .iter()
                .find(|&&(destination, _)| destination == *VERTEX_DESTINATION)
                .context("missing footage vertex declaration slot")?;
            let words = im
                .recipes
                .get(*slot)
                .copied()
                .context("missing footage vertex words")?;
            ensure!(
                tail.prepared.registrations().iter().any(|entry| matches!(
                    entry, RecipeRegistration::Vertex { destination, key }
                        if *destination == *VERTEX_DESTINATION && key.words == words
                )),
                "footage vertex declaration changed"
            );

        let effect = owner
            .readiness
            .effect("postfx_footage")
            .context("missing mounted footage")?;
        ensure!(
            effect.techniques.len() == TECHNIQUES,
            "mounted footage technique count changed"
        );
        let selectors = owner.footage.sweep_selectors();
        let depth = owner
            .footage
            .sweep_depth()
            .map(|recipe| DepthOnlyState::new(recipe.test, recipe.write, recipe.compare));
        let mut matrix = Vec::new();
        matrix.try_reserve_exact(formats.len())?;
        for &format in formats {
            let mut banks: [[Vec<GraphicsKey>; TECHNIQUES]; 2] =
                std::array::from_fn(|_| std::array::from_fn(|_| Vec::new()));
            let mut single = [0; 9];
            single[0] = format[0];
            single[8] = 0x14;
            for (bank, attachments) in [format, single].into_iter().enumerate() {
                for (ordinal, stock_count) in effect
                    .techniques
                    .iter()
                    .map(|entry| entry.passes.len())
                    .enumerate()
                {
                    if stock_count == 0 {
                        continue;
                    }
                    let selector = selectors[ordinal]
                        .context("footage selector missing with nonempty stock row")?;
                    let selected = effect
                        .techniques
                        .get(usize::from(selector))
                        .context("invalid footage selector")?;
                    let first = ((selected.word >> 15) & 0x1ff) as usize;
                    let linked = effect
                        .passes
                        .get(first..first + stock_count)
                        .context("footage variation range leaves the mounted pass table")?;
                    let entries = &mut banks[bank][ordinal];
                    entries.try_reserve_exact(stock_count)?;
                    for pass in linked {
                        entries.push(key(
                            &owner.readiness,
                            pass,
                            depth[bank],
                            RETAIL_RASTER_DEFAULTS[1],
                            (selectors[29] == u8::try_from(ordinal).ok()).then_some(words),
                            attachments,
                            0x0400,
                        )?);
                    }
                }
            }
            matrix.push(FormatBank {
                formats: format,
                banks,
            });
        }
        let im_pass = im_effect
            .pass(im_selector, 0)
            .context("missing immediate base pass")?;
        let terminal_im = key(
            &initial.readiness,
            im_pass,
            RETAIL_DEPTH_ONLY_DEFAULTS[6],
            RETAIL_RASTER_DEFAULTS[0],
            Some(words),
            [0x1a, 0, 0, 0, 0, 0, 0, 0, 0],
            0x1100,
        )?;
        Ok(Self {
            formats: matrix,
            terminal_im,
            _readiness: Arc::clone(&initial.readiness),
        })
        })
    }
}

/// # Safety
/// The byte-checked hook at ELF 0252D688 supplies the image and original RBX.
/// 0 replays the original callback. 1 uses the original canary epilogue at
/// 0252DBC1 after restoring RCX as at 0252DBB3. 2 diagnoses invalid inputs.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_job_footage_sweep(
    image: *const u8,
    receiver: *const u8,
) -> u32 {
    effect_bridge_result("row-179 footage configurations", || {
        ensure!(!image.is_null() && !receiver.is_null(), "missing footage sweep input");
        let parent = unsafe { image.add(*PARENT).cast::<usize>().read_unaligned() };
        let ptr = |offset| unsafe { receiver.add(offset).cast::<usize>().read_unaligned() };
        if parent == 0 || parent.checked_add(RECEIVER) != Some(receiver.addr()) {
            return Ok(0);
        }
        let native_receiver = skylinevice_job_footage_native_receiver.load(Ordering::Acquire);
        if ptr(0) != 0 {
            if native_receiver != 0 {
                sv_core::startup_guard_log::observe_once("footage stock beside native", 0, || {
                    format!("footage receiver {receiver:p} has a stock effect while native receiver {native_receiver:#x} exists; original callback runs")
                });
            }
            return Ok(0);
        }
        if native_receiver != receiver.addr() {
            // No native footage declaration for this receiver: the original callback keeps it.
            sv_core::startup_guard_log::observe_once("footage sweep without native owner", native_receiver as u64, || {
                format!("footage sweep on {receiver:p}, native receiver is {native_receiver:#x}; original callback runs")
            });
            return Ok(0);
        }
        let owner = job_footage_inputs(image.addr(), receiver.addr())?;
        let legacy = (
            ptr(0x70),
            unsafe { receiver.add(0x78).cast::<u32>().read_unaligned() },
            unsafe { image.add(*LEGACY_IM).cast::<usize>().read_unaligned() },
        );
        if legacy != (0, 0, 0) {
            sv_core::startup_guard_log::observe_once("footage legacy configuration", legacy.0 as u64, || {
                format!("footage sweep with legacy configuration/immediate state {legacy:#x?}; native configurations prepared")
            });
        }
        let begin = ptr(0x88);
        let end = ptr(0x90);
        let cap = ptr(0x98);
        ensure!(
            begin != 0 && begin < end && end <= cap && (end - begin).is_multiple_of(9)
                && (cap - begin).is_multiple_of(9) && (end - begin) / 9 <= usize::from(u16::MAX),
            "invalid stock footage format vector"
        );
        // The serialized stock callback still owns these CPU vector rows.
        let formats = unsafe { std::slice::from_raw_parts(begin as *const [u8; 9], (end - begin) / 9) };
        let mut sweep = owner.sweep.lock().ok().context("footage sweep lock poisoned")?;
        if sweep.as_ref().is_some_and(|sweep| sweep.formats.iter().map(|row| row.formats).eq(formats.iter().copied())) {
            return Ok(1);
        }
        let prepared = JobFootageSweep::prepare(&owner, formats)?;
        eprintln!("SkylineVice retained row-179 footage CPU configurations: {} format rows, 29 techniques per bank, terminal im", formats.len());
        *sweep = Some(Arc::new(prepared));
        Ok(1)
    })
    .unwrap_or(2)
}
