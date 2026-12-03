//! Mounted TrailIntersect declaration from startup job 038ACC24.

use crate::startup_output::startup_full_effect_mount::FullEffectCatalog;
use crate::startup_output::startup_full_effect_mount::full_effects;
use super::startup_row179_recipe_states::{
    Row179VertexLayout, TrailDepth, TrailStates, trail_states,
};
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_fixed_state_presets::BlendPreset;
use crate::startup_fixed_state_presets::DepthOnlyState;
use crate::startup_fixed_state_presets::RETAIL_DEPTH_ONLY_DEFAULTS;
use crate::startup_fixed_state_presets::RETAIL_RASTER_DEFAULTS;
use crate::startup_fixed_state_presets::StartupSamplerAndBlend;
use crate::startup_fixed_state_presets::RasterPreset;
use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use crate::startup_effect_semantics::SemanticId;
use anyhow::{Context, Result, ensure};
use std::ops::Range;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const EFFECT_NAME: &str = "TrailIntersect";
const LEGACY_EFFECT_RVA: usize = 0x0bf1_dd40;
const RECEIVER_RVA: usize = LEGACY_EFFECT_RVA - 0x68;
const SELECTORS: [u32; 4] = [0x3e0b_2c1a, 0x5961_175f, 0x771d_d13a, 0x61da_105c];
const SEMANTICS: [(u8, u32); 5] = [
    (3, 0xf890_d97c),
    (3, 0xc917_dd36),
    (0, 0xf3b6_cac3),
    (0, 0xbc19_0880),
    (0, 0xd8c1_3e75),
];

#[allow(dead_code)] // Owned until the guarded TrailIntersect draw takes over.
struct TrailIntersect {
    image: usize,
    catalog: Arc<FullEffectCatalog>,
    readiness: Arc<EffectReadiness>,
    selectors: [u8; SELECTORS.len()],
    semantics: [Option<SemanticId>; SEMANTICS.len()],
    declarations: [Option<Range<usize>>; SEMANTICS.len()],
    parameters: Range<usize>,
    warmup: Option<[Option<TrailRecipe>; 4]>,
}

#[derive(Clone, Copy)]
#[allow(dead_code)] // Owned input for the guarded TrailIntersect consumers.
enum TrailRecipeColor {
    Mask(u8),
    Blend(BlendPreset),
}

#[derive(Clone, Copy)]
#[allow(dead_code)]
enum TrailRecipeDepth {
    Registered(TrailDepth),
    Common(DepthOnlyState),
}

#[derive(Clone, Copy)]
#[allow(dead_code)]
struct TrailRecipe {
    destination: usize,
    selector: u8,
    pass: usize,
    pass_record: [u8; 24],
    vertex: StageId,
    fragment: StageId,
    layout: Option<Row179VertexLayout>,
    color: TrailRecipeColor,
    depth: TrailRecipeDepth,
    raster: RasterPreset,
    topology: u8,
    color_formats: [u8; 8],
    depth_format: u8,
}

static TRAIL_INTERSECT: Mutex<Option<TrailIntersect>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub static skylinevice_startup_trail_intersect_native: AtomicU8 = AtomicU8::new(0);

impl TrailIntersect {
    fn prepare(image: usize, catalog: Arc<FullEffectCatalog>) -> Result<Self> {
        let readiness = catalog.prepare_effect(EFFECT_NAME)?;
        let effect = readiness
            .effect(EFFECT_NAME)
            .context("missing mounted TrailIntersect readiness")?;
        let effect_catalog = readiness.catalog();
        let record = effect_catalog
            .effect(EFFECT_NAME)
            .context("missing mounted TrailIntersect declaration")?;
        let bytes = effect_catalog.bytes();
        let mut selectors = [u8::MAX; SELECTORS.len()];
        for (selector, hash) in selectors.iter_mut().zip(SELECTORS) {
            if let Some(technique) = effect
                .techniques
                .iter()
                .find(|row| name_hash(&bytes[row.name.clone()]) == hash)
            {
                *selector = u8::try_from(technique.ordinal)
                    .context("TrailIntersect technique exceeds stock selector width")?;
                ensure!(
                    *selector != u8::MAX,
                    "TrailIntersect selector conflicts with stock missing marker"
                );
            }
        }
        let semantics = SEMANTICS.map(|(class, hash)| catalog.semantics().lookup(class, hash));
        let declarations = SEMANTICS.map(|(class, hash)| {
            record
                .semantic_declarations
                .iter()
                .flatten()
                .find(|row| row.class == class && row.hash == hash)
                .map(|row| row.record.clone())
        });
        let parameters = record.parameters.clone();
        eprintln!(
            "SkylineVice retained mounted TrailIntersect effect {}, selectors {selectors:?}, semantics {:04x?}",
            effect.ordinal,
            semantics.map(|id| id.map_or(0, SemanticId::value))
        );
        Ok(Self {
            image,
            catalog,
            readiness,
            selectors,
            semantics,
            declarations,
            parameters,
            warmup: None,
        })
    }

    unsafe fn publish(&self, image: *mut u8) {
        for (index, selector) in self.selectors.into_iter().enumerate() {
            unsafe { image.add(LEGACY_EFFECT_RVA + 8 + index).write(selector) };
        }
        for (index, semantic) in self.semantics.into_iter().enumerate() {
            unsafe {
                image
                    .add(LEGACY_EFFECT_RVA + 12 + index * 2)
                    .cast::<u16>()
                    .write_unaligned(semantic.map_or(0, SemanticId::value))
            };
        }
        skylinevice_startup_trail_intersect_native.store(1, Ordering::Release);
    }

    fn prepare_warmup(&self, states: TrailStates) -> Result<[Option<TrailRecipe>; 4]> {
        let effect = self
            .readiness
            .effect(EFFECT_NAME)
            .context("missing mounted TrailIntersect")?;
        let mut recipes = [None; 4];
        let blend = TrailRecipeColor::Blend(StartupSamplerAndBlend::new().blends[4]);
        let mask_zero = TrailRecipeColor::Mask(0);
        // 062BA2A3/335/3D5/43E, in stock build and destination order.
        let selections = [
            (
                1,
                Some(states.vertex),
                mask_zero,
                TrailRecipeDepth::Registered(states.depth[1]),
                states.raster,
            ),
            (
                2,
                Some(states.vertex),
                blend,
                TrailRecipeDepth::Registered(states.depth[2]),
                RETAIL_RASTER_DEFAULTS[0],
            ),
            (
                3,
                None,
                blend,
                TrailRecipeDepth::Common(RETAIL_DEPTH_ONLY_DEFAULTS[0]),
                RETAIL_RASTER_DEFAULTS[1],
            ),
            (
                0,
                None,
                mask_zero,
                TrailRecipeDepth::Registered(states.depth[0]),
                RETAIL_RASTER_DEFAULTS[1],
            ),
        ];
        for (index, (selector_slot, layout, color, depth, raster)) in
            selections.into_iter().enumerate()
        {
            let selector = self.selectors[selector_slot];
            let technique = effect
                .techniques
                .get(usize::from(selector))
                .context("missing TrailIntersect warmup technique")?;
            // Stock extracts nine bits starting at bit 15 from the mounted
            // technique word and chooses that first pass without a variation.
            let pass_index = ((technique.word >> 15) & 0x1ff) as usize;
            ensure!(
                technique.passes.start == pass_index,
                "TrailIntersect warmup pass selector changed"
            );
            let pass = effect
                .passes
                .get(pass_index)
                .context("missing TrailIntersect warmup pass")?;
            let PassStages::Graphics {
                vertex, fragment, ..
            } = pass.stages
            else {
                anyhow::bail!("TrailIntersect warmup selected a non-graphics pass");
            };
            // The original leaves the destination empty if the selected
            // graphics row has no linked fragment.
            let Some(fragment) = fragment else {
                continue;
            };
            let pass_record = self.readiness.catalog().bytes()[pass.record.clone()]
                .try_into()
                .context("invalid TrailIntersect pass size")?;
            recipes[index] = Some(TrailRecipe {
                destination: 0xd0 + index * 8,
                selector,
                pass: pass.ordinal,
                pass_record,
                vertex,
                fragment,
                layout,
                color,
                depth,
                raster,
                topology: 4,
                color_formats: [0x1c, 0, 0, 0, 0, 0, 0, 0],
                depth_format: 0x14,
            });
        }
        Ok(recipes)
    }
}

/// 1 leaves the original state initialization and CPU geometry table calls
/// next in order. 0 replays the original mandatory lookup. 2 reports failure.
///
/// # Safety
/// The byte-checked hook at ELF 02F33634 passes the writable title image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_trail_intersect(image: *mut u8) -> u32 {
    effect_bridge_result("startup TrailIntersect declaration", || {
        ensure!(!image.is_null(), "missing guarded TrailIntersect image");
        let mut active = TRAIL_INTERSECT
            .lock()
            .ok()
            .context("TrailIntersect owner lock poisoned")?;
        if unsafe {
            image
                .add(LEGACY_EFFECT_RVA)
                .cast::<usize>()
                .read_unaligned()
        } != 0
        {
            ensure!(
                active.is_none(),
                "TrailIntersect ownership changed to a legacy effect"
            );
            return Ok(0);
        }
        let catalog = full_effects()?;
        if !catalog.contains_effect(EFFECT_NAME) {
            return Ok(0);
        }
        if let Some(owner) = active.as_ref() {
            ensure!(
                owner.image == image.addr() && Arc::ptr_eq(&owner.catalog, &catalog),
                "TrailIntersect catalog generation changed"
            );
        } else {
            *active = Some(TrailIntersect::prepare(image.addr(), catalog)?);
        }
        unsafe { active.as_ref().unwrap().publish(image) };
        Ok(1)
    })
    .unwrap_or(2)
}

/// 1 rejoins the original stack check. 0 replays the original legacy test.
/// 2 reports a failed native preparation.
///
/// # Safety
/// The byte-checked hook at ELF 062BA1FF supplies the live receiver and image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_trail_intersect_warmup(
    image: *const u8,
    receiver: *const u8,
) -> u32 {
    effect_bridge_result("startup TrailIntersect warmup", || {
        ensure!(
            !image.is_null() && !receiver.is_null(),
            "missing TrailIntersect warmup receiver"
        );
        if receiver.addr().checked_sub(image.addr()) != Some(RECEIVER_RVA) {
            return Ok(0);
        }
        let mut active = TRAIL_INTERSECT
            .lock()
            .ok()
            .context("TrailIntersect owner lock poisoned")?;
        let Some(owner) = active.as_mut() else {
            return Ok(0);
        };
        ensure!(
            owner.image == image.addr(),
            "TrailIntersect warmup image changed"
        );
        ensure!(
            unsafe { receiver.add(0x68).cast::<usize>().read_unaligned() } == 0
                && unsafe { receiver.add(0x70).cast::<[u8; 4]>().read_unaligned() }
                    == owner.selectors,
            "TrailIntersect warmup receiver changed"
        );
        if owner.warmup.is_none() {
            let recipes = owner.prepare_warmup(trail_states(image.addr())?)?;
            eprintln!(
                "SkylineVice retained {} TrailIntersect warmup recipes",
                recipes.iter().flatten().count()
            );
            owner.warmup = Some(recipes);
        }
        Ok(1)
    })
    .unwrap_or(2)
}

pub(super) fn retire_trail_intersect(image: usize) -> Result<()> {
    let mut active = TRAIL_INTERSECT
        .lock()
        .ok()
        .context("TrailIntersect owner lock poisoned")?;
    if let Some(owner) = active.as_ref() {
        ensure!(
            owner.image == image,
            "TrailIntersect retirement image changed"
        );
        *active = None;
        skylinevice_startup_trail_intersect_native.store(0, Ordering::Release);
    }
    Ok(())
}
