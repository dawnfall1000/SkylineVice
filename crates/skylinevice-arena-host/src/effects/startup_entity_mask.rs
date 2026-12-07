//! EntityMask declaration and the ApplyFog render configuration from 0394AB20.

use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use crate::startup_map_states::{MapColorKey, MapDepthStencilKey};
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_output::startup_full_effect_mount::full_effects;
use crate::startup_ui_draw::UiRetailRaster;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const EFFECT: &str = "EntityMask";
const EFFECT_HASH: u32 = 0x6bb0_6574;
const APPLY_FOG: u32 = 0xc1d3_1681;
const STOCK_EFFECT: usize = 0x0b3d_edc8;
const STOCK_RECIPE: usize = 0x0b3d_edd8;
const SELECTOR: usize = 0x0a91_36a4;
const SEMANTICS: [(usize, u8, u32); 3] = [
    (0x0b3d_edd0, 0, 0xdb78_ddc9),
    (0x0b3d_edd2, 0, 0xb806_f47f),
    (0x0b3d_edd4, 3, 0x64c8_0223),
];

pub(crate) struct ApplyFogRecipe {
    pub(crate) selector: u8,
    pub(crate) vertex: StageId,
    pub(crate) fragment: StageId,
    pub(crate) color: MapColorKey,
    pub(crate) depth_stencil: MapDepthStencilKey,
    pub(crate) raster: UiRetailRaster,
    pub(crate) color_formats: [vk::Format; 2],
    pub(crate) depth_format: vk::Format,
    pub(crate) topology: vk::PrimitiveTopology,
}

pub(crate) struct EntityMask {
    image: usize,
    pub(crate) readiness: Arc<EffectReadiness>,
    pub(crate) semantic_ids: [u16; SEMANTICS.len()],
    pub(crate) apply_fog: ApplyFogRecipe,
}

static OWNER: Mutex<Option<Arc<EntityMask>>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub static skylinevice_startup_entity_mask_native: AtomicU8 = AtomicU8::new(0);

pub(crate) fn entity_mask(image: usize) -> Result<Arc<EntityMask>> {
    let owner = OWNER.lock().ok().context("EntityMask owner poisoned")?;
    let owner = owner.as_ref().context("EntityMask is not initialized")?;
    ensure!(owner.image == image, "EntityMask image changed");
    Ok(Arc::clone(owner))
}

unsafe fn read<T: Copy>(image: *const u8, offset: usize) -> T {
    unsafe { image.add(offset).cast::<T>().read_unaligned() }
}

// Exact mandatory lookup at 039490C1..03949147. A legacy hit retains the
// original effect, allocator scopes and cache behavior.
unsafe fn stock_has_effect(image: *const u8) -> Result<bool> {
    let capacity = unsafe { read::<u32>(image, ((sv_core::sym!("PedEffectMetadataStockHasEffectImageOperand1") + 0x10000) as _)) };
    if capacity == 0 {
        return Ok(false);
    }
    let rows = unsafe { read::<*const u8>(image, ((sv_core::sym!("PedEffectMetadataStockHasEffectImageOperand2") + 0x10000) as _)) };
    ensure!(
        capacity.is_power_of_two() && !rows.is_null(),
        "invalid stock FXDB index"
    );
    let mut bucket = EFFECT_HASH;
    bucket = (bucket ^ (bucket >> 16)).wrapping_mul(0x85eb_ca6b);
    bucket = (bucket ^ (bucket >> 13)).wrapping_mul(0xc2b2_ae35);
    bucket = (bucket ^ (bucket >> 16)) & (capacity - 1);
    for _ in 0..capacity {
        match unsafe { read::<u32>(rows, bucket as usize * 8) } {
            EFFECT_HASH => return Ok(true),
            0 => return Ok(false),
            _ => bucket = (bucket + 1) & (capacity - 1),
        }
    }
    Ok(false)
}

fn fixed_state() -> (MapColorKey, MapDepthStencilKey, UiRetailRaster) {
    let mut color = [0; 68];
    color[4..12].copy_from_slice(&0x0f01_0501_0103_0101_u64.to_le_bytes());
    color[12..20].copy_from_slice(&0x0f01_0501_0103_0101_u64.to_le_bytes());
    for attachment in color[20..].chunks_exact_mut(8) {
        attachment.copy_from_slice(&[0, 2, 1, 1, 2, 1, 1, 15]);
    }
    let mut depth = [0; 24];
    depth[..8].copy_from_slice(&0x0101_ff10_0102_0100_u64.to_le_bytes());
    depth[8..12].copy_from_slice(&0x0101_0301_u32.to_le_bytes());
    depth[12..14].copy_from_slice(&[1, 8]);
    depth[22..24].copy_from_slice(&[1, 1]);
    (
        MapColorKey::from_engine_bytes(color),
        MapDepthStencilKey::from_engine_bytes(depth),
        UiRetailRaster([3, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0]),
    )
}

/// # Safety
/// The byte-checked hook at 0394ABA7 supplies the pinned PE and the original
/// writable selector and registry slots. The startup scheduler owns publication.
/// 0 replays the original required lookup. On 1 the caller runs the original
/// scope decrement at 0394ABB3..0394ABBE and rejoins 0394AD1A. 2 traps.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_entity_mask(image: *mut u8) -> u32 {
    effect_bridge_result("startup EntityMask", || {
        ensure!(!image.is_null(), "missing EntityMask mapped image");
        if unsafe { read::<usize>(image, STOCK_EFFECT) != 0 || stock_has_effect(image)? } {
            return Ok(0);
        }
        let Ok(full) = full_effects() else {
            return Ok(0);
        };
        if !full.contains_effect(EFFECT) {
            return Ok(0);
        }
        ensure!(
            unsafe { read::<usize>(image, STOCK_RECIPE) } == 0,
            "legacy EntityMask configuration already published"
        );
        let mut slot = OWNER.lock().ok().context("EntityMask owner poisoned")?;
        if let Some(owner) = slot.as_ref() {
            ensure!(owner.image == image.addr()
                && std::ptr::eq(owner.readiness.catalog(), full.effect_catalogs()[1]),
                "EntityMask owner changed before retirement");
            return Ok(1);
        }
        let readiness = full.prepare_effect(EFFECT)?;
        let declaration = readiness.effect(EFFECT).context("missing mounted EntityMask")?;
        let catalog = readiness.catalog();
        let bytes = catalog.bytes();
        ensure!(
            std::ptr::eq(catalog, full.effect_catalogs()[1])
                && declaration.ordinal == 61
                && name_hash(&bytes[declaration.name.clone()]) == EFFECT_HASH,
            "unexpected mounted EntityMask identity"
        );
        // The stock initializer indexes the technique immediately to obtain
        // the program pair. Missing ApplyFog is a terminal configuration error.
        let technique = declaration.techniques.iter()
            .find(|row| name_hash(&bytes[row.name.clone()]) == APPLY_FOG)
            .context("EntityMask ApplyFog selector missing")?;
        ensure!(technique.passes.len() == 1, "unexpected EntityMask ApplyFog pass count");
        let selector = u8::try_from(technique.ordinal)?;
        ensure!(selector != u8::MAX, "EntityMask ApplyFog selector overflow");
        let pass = declaration.pass(technique.ordinal, 0).context("missing EntityMask ApplyFog pass")?;
        // Stock BEXTR with control 0x090F extracts the first-pass index.
        ensure!(pass.ordinal == ((technique.word >> 15) & 0x1ff) as usize,
            "EntityMask ApplyFog packed first-pass index changed");
        let PassStages::Graphics { vertex, fragment: Some(fragment), .. } = pass.stages else {
            anyhow::bail!("EntityMask ApplyFog did not resolve a graphics pair");
        };
        let semantic_ids = SEMANTICS.map(|(_, class, hash)| {
            full.semantics().lookup(class, hash).map_or(0, |id| id.value())
        });
        let (color, depth_stencil, raster) = fixed_state();
        let apply_fog = ApplyFogRecipe {
            selector,
            vertex,
            fragment,
            color,
            depth_stencil,
            raster,
            color_formats: [vk::Format::R8G8B8A8_UNORM, vk::Format::R8G8_UNORM],
            depth_format: vk::Format::D32_SFLOAT,
            topology: vk::PrimitiveTopology::TRIANGLE_LIST,
        };
        unsafe {
            image.add(SELECTOR).write(selector);
            for ((offset, _, _), id) in SEMANTICS.into_iter().zip(semantic_ids) {
                image.add(offset).cast::<u16>().write_unaligned(id);
            }
        }
        *slot = Some(Arc::new(EntityMask {
            image: image.addr(), readiness, semantic_ids, apply_fog,
        }));
        skylinevice_startup_entity_mask_native.store(1, Ordering::Release);
        eprintln!("SkylineVice retained EntityMask ApplyFog configuration, selector {selector}, semantics {semantic_ids:04x?}");
        Ok(1)
    }).unwrap_or(2)
}

/// 0 keeps stock release, 1 releases the native recipe and returns, 2 traps.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_entity_mask(image: usize) -> u32 {
    effect_bridge_result("retire startup EntityMask", || {
        let mut owner = OWNER.lock().ok().context("EntityMask owner poisoned")?;
        let Some(current) = owner.as_ref() else {
            return Ok(0);
        };
        ensure!(
            current.image == image,
            "EntityMask retirement image changed"
        );
        owner.take();
        skylinevice_startup_entity_mask_native.store(0, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}
