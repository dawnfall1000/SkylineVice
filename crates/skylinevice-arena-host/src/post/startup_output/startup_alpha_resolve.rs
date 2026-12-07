//! CPU declarations and format-dependent recipes for row 180's alphaResolve.

use sv_core::startup_guard_log::effect_bridge_result;
use sv_frame::startup_scene_registry::SCENE_ATTACHMENTS;
use sv_effects::startup_effect_db::name_hash;
use sv_effects::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use crate::startup_deferred_frame_targets::deferred_frame_target;
use anyhow::{Context, Result, ensure};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

const EFFECT: &str = "alphaResolve";
const PE_BIAS: usize = 0x10000;
const STOCK_EFFECT: usize = 0x0bf0_3560;

const SELECTORS: [(usize, u32); 9] = [
    (0x0bf03568, 0x83df3a45),
    (0x0bf03569, 0xa3a0de1e),
    (0x0bf0356a, 0x337f3be8),
    (0x0bf0356b, 0x4e91da13),
    (0x0bf0356c, 0xc2603ca0),
    (0x0bf03570, 0x09224f3f),
    (0x0bf0356d, 0x58f2053c),
    (0x0bf0356e, 0x3b4a7a83),
    (0x0bf0356f, 0x59146cdc),
];

// Original class, semantic name hash, and publication cell, in call order.
const SEMANTICS: [(u8, u32, usize); 34] = [
    (0, 0xfe9bc6f9, 0x0bf035a2),
    (3, 0x6d5b568f, 0x0bf03596),
    (0, 0x4d5a93eb, 0x0bf03598),
    (0, 0xd10964b5, 0x0bf035a0),
    (0, 0x424e0efe, 0x0bf0359a),
    (0, 0x510ddf94, 0x0bf0359e),
    (0, 0x7db1a2aa, 0x0bf0359c),
    (0, 0x71ffd14d, 0x0bf035a6),
    (0, 0xbe8b7193, 0x0bf035a8),
    (0, 0xd74893ef, 0x0bf035ae),
    (0, 0xff83706f, 0x0bf035aa),
    (0, 0x17e1e18c, 0x0bf035ac),
    (0, 0x30aae585, 0x0bf035b0),
    (0, 0x81ff400a, 0x0bf035a4),
    (0, 0xc89bc095, 0x0bf035ba),
    (1, 0xe538eaa9, 0x0bf035bc),
    (1, 0xe8f2184c, 0x0bf035b2),
    (1, 0x9614f0ff, 0x0bf035b4),
    (1, 0x7b24f59e, 0x0bf035b6),
    (1, 0x486f7c3d, 0x0bf035b8),
    (1, 0x46d0745f, 0x0bf035be),
    (1, 0xa4bf79d8, 0x0bf035c0),
    (1, 0xe2202dcb, 0x0bf035c2),
    (1, 0xec7a1f19, 0x0bf035c4),
    (1, 0xb576891e, 0x0bf035c6),
    (1, 0x859ef75a, 0x0bf035c8),
    (1, 0x2235960c, 0x0bf035ca),
    (1, 0xc8978377, 0x0bf035cc),
    (1, 0x83a18f77, 0x0bf035ce),
    (1, 0x9f6232a5, 0x0bf035d0),
    (1, 0x37aa72a9, 0x0bf035d2),
    (1, 0xd9034fa7, 0x0bf035d4),
    (1, 0xb3a875dc, 0x0bf035d6),
    (1, 0xe4d0edd4, 0x0bf035d8),
];

#[derive(Clone, Copy)]
pub(super) struct GraphicsRecipe {
    pub(super) selector: u8,
    pub(super) pass: usize,
    pub(super) vertex: StageId,
    pub(super) fragment: Option<StageId>,
    pub(super) color_state: u16,
    pub(super) depth_state: u16,
    pub(super) raster: u8,
    pub(super) color_format: Option<u8>,
    pub(super) depth_format: Option<u8>,
    pub(super) primitive: u8,
}

#[derive(Clone)]
pub(crate) struct AlphaResolveOwner {
    image: usize,
    pub(super) readiness: Arc<EffectReadiness>,
    pub(super) selectors: [u8; SELECTORS.len()],
    pub(super) semantics: [u16; SEMANTICS.len()],
    pub(super) recipes: Option<[GraphicsRecipe; 3]>,
}

#[unsafe(no_mangle)]
pub static skylinevice_startup_alpha_resolve_native: AtomicU8 = AtomicU8::new(0);

unsafe fn read<T: Copy>(image: *const u8, elf_address: usize) -> T {
    unsafe {
        image
            .add(PE_BIAS + elf_address)
            .cast::<T>()
            .read_unaligned()
    }
}

unsafe fn registered_stock_effect(image: *const u8) -> Result<bool> {
    let capacity = unsafe { read::<u32>(image, (sv_core::sym!("PedEffectMetadataStockHasEffectImageOperand1") as _)) };
    if capacity == 0 {
        return Ok(false);
    }
    let rows = unsafe { read::<*const u8>(image, (sv_core::sym!("PedEffectMetadataStockHasEffectImageOperand2") as _)) };
    ensure!(
        capacity.is_power_of_two() && !rows.is_null(),
        "invalid stock FXDB index"
    );
    let key = name_hash(EFFECT.as_bytes());
    let mut hash = (key ^ (key >> 16)).wrapping_mul(0x85eb_ca6b);
    hash = (hash ^ (hash >> 13)).wrapping_mul(0xc2b2_ae35);
    let mut bucket = (hash ^ (hash >> 16)) & (capacity - 1);
    for _ in 0..capacity {
        let candidate = unsafe { rows.add(bucket as usize * 8).cast::<u32>().read_unaligned() };
        if candidate == key {
            return Ok(true);
        }
        if candidate == 0 {
            return Ok(false);
        }
        bucket = bucket.wrapping_add(1) & (capacity - 1);
    }
    anyhow::bail!("stock FXDB index has no free bucket")
}

/// At ELF 064D5BE1, status 0 restores the stock lookup, 1 rejoins the
/// original CPU state registration prefix, and 2 diagnoses rejected inputs.
///
/// # Safety
/// The byte-checked hook passes the writable pinned PE image base.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_alpha_resolve(image: *mut u8) -> u32 {
    effect_bridge_result("startup alphaResolve declaration", || {
        ensure!(!image.is_null(), "missing alphaResolve PE image");
        if unsafe { read::<usize>(image, STOCK_EFFECT) != 0 || registered_stock_effect(image)? } {
            return Ok(0);
        }
        crate::startup_post_services::with_archive(|archive| {
        let Some(mut archive) = archive else { return Ok(0) };
        let Some(catalog) = archive.composition.full_effects.as_ref() else { return Ok(0) };
        if !catalog.contains_effect(EFFECT) {
            return Ok(0);
        }
        let owner = if let Some(owner) = archive.composition.alpha_resolve.as_ref() {
            ensure!(owner.image == image.addr()
                && std::ptr::eq(owner.readiness.catalog(), catalog.effect_catalogs()[1]),
                "alphaResolve generation changed");
            owner
        } else {
            let readiness = catalog.prepare_effect(EFFECT)?;
            let effect = readiness.effect(EFFECT).context("missing mounted alphaResolve")?;
            ensure!(std::ptr::eq(readiness.catalog(), catalog.effect_catalogs()[1])
                && (effect.ordinal, effect.techniques.len(), effect.passes.len()) == (0, 11, 13),
                "unexpected mounted alphaResolve declaration");
            let bytes = readiness.catalog().bytes();
            let selectors = SELECTORS.map(|(_, hash)| {
                effect.techniques.iter().find(|row| name_hash(&bytes[row.name.clone()]) == hash)
                    .and_then(|row| u8::try_from(row.ordinal).ok()).unwrap_or(u8::MAX)
            });
            let semantics = SEMANTICS.map(|(class, hash, _)| catalog.semantics().lookup(class, hash).map_or(0, |id| id.value()));
            eprintln!("SkylineVice retained alphaResolve selectors {selectors:02x?}, semantics {semantics:04x?}");
            archive.composition.alpha_resolve.insert(Arc::new(AlphaResolveOwner { image: image.addr(), readiness, selectors, semantics, recipes: None }))
        };
        for ((slot, _), selector) in SELECTORS.into_iter().zip(owner.selectors) {
            unsafe { image.add(PE_BIAS + slot).write(selector) };
        }
        for ((_, _, slot), id) in SEMANTICS.into_iter().zip(owner.semantics) {
            unsafe { image.add(PE_BIAS + slot).cast::<u16>().write_unaligned(id) };
        }
        skylinevice_startup_alpha_resolve_native.store(1, Ordering::Release);
        Ok(1)
        })
    }).unwrap_or(2)
}

unsafe fn stock_view_format(image: *const u8, offset: usize) -> Option<u8> {
    let view = unsafe { read::<*const u8>(image, offset) };
    (!view.is_null()).then(|| unsafe { view.add(0x13).read() })
}

unsafe fn scene_depth_format(image: *const u8, slot: usize, root: usize) -> Result<Option<u8>> {
    let publication = unsafe { read::<usize>(image, root) };
    let attachments = SCENE_ATTACHMENTS.lock().ok().context("scene attachment lock poisoned")?;
    if let Some(owner) = &attachments[slot] {
        let expected = std::ptr::from_ref(owner.target.binding().view).addr();
        ensure!(publication == expected, "scene attachment {root:#x} publication changed");
        return Ok(Some(owner.fields[7]));
    }
    Ok(unsafe { stock_view_format(image, root) })
}

/// 02525292. The three format-dependent acquisitions are on the CPU.
/// A hit rejoins the independent original 025253B1 child call.
///
/// # Safety
/// The pinned PE image and any original nonnull view headers remain live.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_alpha_resolve_recipes(
    image: *const u8,
) -> u32 {
    effect_bridge_result("startup alphaResolve graphics recipes", || {
        ensure!(!image.is_null(), "missing alphaResolve PE image");
        if unsafe { read::<usize>(image, STOCK_EFFECT) } != 0 {
            return Ok(0);
        }
        crate::startup_post_services::with_archive(|mut archive| {
        let Some(owner) = archive.as_mut().and_then(|archive| archive.composition.alpha_resolve.as_mut()) else {
            return Ok(0);
        };
        ensure!(owner.image == image.addr(), "alphaResolve recipe owner changed");
        if owner.recipes.is_some() {
            return Ok(1);
        }
        let alpha_depth = unsafe { scene_depth_format(image, 1, 0x0bf0_34c0) }?
            .context("missing alpha transmission depth attachment at 0BF034C0")?;
        let motion = match deferred_frame_target(image, (sv_core::sym!("TemporalReconstructionInputReference28") as _))? {
            Some((target, _)) => target.engine_format(),
            None => unsafe { stock_view_format(image, (sv_core::sym!("TemporalReconstructionInputReference28") as _)) }
                .context("missing motion field attachment at 0D6FABE0")?,
        };
        let scene_depth = unsafe { scene_depth_format(image, 5, (sv_core::sym!("TemporalReconstructionInputReference08") as _)) }?
            .context("missing scene depth attachment at 0BF1A428")?;
        let blend = unsafe { read::<u16>(image, (sv_core::sym!("StartupBlendPreset2StateId") as _)) };
        let mask_all = unsafe { read::<u16>(image, (sv_core::sym!("StartupColorMaskAllStateId") as _)) };
        let stencil = unsafe { read::<u16>(image, (sv_core::sym!("ClearDepthTestStateId") as _)) };
        let disabled = unsafe { read::<u16>(image, (sv_core::sym!("WitnessR25WitnessGenG174") as _)) };
        let raster = unsafe { read::<u8>(image, (sv_core::sym!("AvgLuminanceSkylinevicePublishStartupAvgLuminanceImageOperand1") as _)) };
        let effect = owner.readiness.effect(EFFECT).context("missing alphaResolve recipe declaration")?;
        let make = |index: usize, color_state, depth_state, color_format, depth_format| -> Result<_> {
            let selector = owner.selectors[index];
            let pass = effect.pass(usize::from(selector), 0).context("missing alphaResolve graphics selector")?;
            let PassStages::Graphics { vertex, fragment, .. } = pass.stages else {
                anyhow::bail!("alphaResolve selector {selector} does not select graphics");
            };
            Ok(GraphicsRecipe { selector, pass: pass.ordinal, vertex, fragment, color_state,
                depth_state, raster, color_format, depth_format, primitive: 4 })
        };
        let recipes = [
            make(0, blend, stencil, None, Some(alpha_depth))?,
            make(3, mask_all, stencil, Some(motion), Some(scene_depth))?,
            make(5, mask_all, disabled, Some(0x1a), None)?,
        ];
        Arc::make_mut(owner).recipes = Some(recipes);
        eprintln!("SkylineVice retained three alphaResolve CPU recipes with formats {alpha_depth:02x}/{scene_depth:02x}/{motion:02x}");
        Ok(1)
        })
    }).unwrap_or(2)
}

pub(super) fn alpha_resolve_inputs(image: usize) -> Option<Arc<AlphaResolveOwner>> {
    crate::startup_post_services::with_archive(|archive| {
        let owner = archive.as_ref().and_then(|archive| archive.composition.alpha_resolve.as_ref());
        Ok(owner.filter(|owner| owner.image == image).map(Arc::clone))
    })
    .ok()
    .flatten()
}

/// Match the original renderer teardown preceding the adjacent depth release.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_alpha_resolve(image: usize) -> u32 {
    effect_bridge_result("retire alphaResolve CPU owner", || {
        crate::startup_post_services::with_archive(|archive| {
        if let Some(mut archive) = archive {
            if let Some(owner) = archive.composition.alpha_resolve.as_ref() {
                ensure!(
                    owner.image == image,
                    "alphaResolve retirement owner changed"
                );
            }
            *archive.composition.alpha_resolve = None;
        }
        skylinevice_startup_alpha_resolve_native.store(0, Ordering::Release);
        Ok(1)
        })
    })
    .unwrap_or(2)
}
