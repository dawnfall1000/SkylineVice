//! Mode 2 particle prerender effect initialization in the startup scheduler.

use sv_core::startup_guard_log::effect_bridge_result;
use crate::startup_post_services::full_effects;
use sv_effects::startup_effect_db::name_hash;
use sv_effects::startup_effect_readiness::{EffectReadiness, PassReadiness, PassStages};
use sv_effects::startup_effect_semantics::EffectSemantics;
use anyhow::{Context, Result, ensure};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

#[path = "startup_ptx_mask.rs"]
pub(crate) mod startup_ptx_mask;
#[path = "startup_ptx_dispatch.rs"]
mod startup_ptx_dispatch;
#[path = "startup_ptx_begin.rs"]
pub(crate) mod startup_ptx_begin;

#[path = "startup_ptx_reset.rs"]
pub(crate) mod startup_ptx_reset;

const EFFECT_NAME: &str = "ptx_prerender";
const STOCK_EFFECT: usize = 0x0cdc_69d0;
const SELECTOR_BASE: usize = 0x0cdc_6a80;
const NO_TECHNIQUE: u8 = 0xff;

// Required-effect caller 02F397C5 is reached through the mode-2 branch at
// 02F389CF. This is the order of the 18 scans at 029A26E4..029A29F5.
const SELECTORS: [u32; 18] = [
    0x9a68_1c76,
    0x4928_e825,
    0x6ada_7bce,
    0x7fed_08a1,
    0xf66e_7a49,
    0x7053_d07c,
    0x2cf7_ea63,
    0x0f16_7921,
    0xdcf8_3537,
    0xc30f_5d42,
    0x4dcb_f67e,
    0xbf24_d8ac,
    0xda73_f1c1,
    0x2777_4cbc,
    0xeceb_2a58,
    0x6324_de0c,
    0x8f11_c2c4,
    0x92c8_4085,
];

const MAIN_CONSTANTS: [u32; 2] = [0x5da0_2933, 0x8136_3160];
const MAIN_RESOURCES: [u32; 10] = [
    0xf4be_f167,
    0xe3fa_14d3,
    0xd8fd_6c31,
    0xbfd9_b6eb,
    0xa9da_8b31,
    0x5456_d44b,
    0xcee4_0246,
    0x22ed_414c,
    0x7ed4_b1d4,
    0xde8b_e649,
];
const MAIN_SAMPLERS: [u32; 14] = [
    0x93fe_c81d,
    0x5f14_0b9b,
    0xcd73_a168,
    0x041f_c728,
    0x522d_9349,
    0xa369_3eff,
    0xce67_df68,
    0xf6c8_0a81,
    0x61ec_af4d,
    0xd137_7117,
    0xb9ae_c58e,
    0x7adc_29dd,
    0xb64b_096d,
    0x73c3_b6a9,
];
// Shared declaration queries at 0299AD00 and 0299ABB0. Keep the replacement
// local to 029A2E47; other callers still execute the original helpers.
const SHARED_RESOURCES: [u32; 8] = [
    0x8663_a8dd,
    0xcfa5_032a,
    0xf2a2_c278,
    0xf4ca_0751,
    0xfc5e_1133,
    0xc599_b321,
    0xcee4_0246,
    0x22ed_414c,
];
const SHARED_CONSTANTS: [u32; 3] = [0x3c03_35df, 0xc1bc_91c0, 0x909b_c391];
const EXTRA_RESOURCES: [u32; 10] = [
    0x3eac_f81d,
    0x53e0_2d26,
    0xfb5f_3274,
    0xe193_eeb8,
    0xad2b_6cd5,
    0x8ca9_2d62,
    0x675a_559f,
    0xa9da_8b31,
    0x5456_d44b,
    0xf256_7eae,
];
const OPTIONAL_CONSTANT: u32 = 0xc8d4_d241;

// Installer-owned CPU-only entry. SysV(out, system, emitter, TLS, component, technique, camera).
pub(crate) type ParticleRow = unsafe extern "sysv64" fn(*mut u8, usize, usize, usize, usize, usize, usize);

// 00820AE0 through the final CPU store before 00821CA9.
pub(crate) type ParticleViewRow = unsafe extern "sysv64" fn(*mut u8, usize, usize, usize, u32, usize, usize);

pub(crate) struct PtxPrerender {
    pub(crate) build_view_row: ParticleViewRow,
    pub(crate) build_row: ParticleRow,
    readiness: Arc<EffectReadiness>,
    selectors: [u8; SELECTORS.len()],
    constants: [u16; MAIN_CONSTANTS.len()],
    resources: [u16; MAIN_RESOURCES.len()],
    samplers: [u16; MAIN_SAMPLERS.len()],
    shared_resources: [u16; SHARED_RESOURCES.len()],
    shared_constants: [u16; SHARED_CONSTANTS.len()],
    extra_resources: [u16; EXTRA_RESOURCES.len()],
    optional_constant: u16,
}

impl PtxPrerender {
    fn prepare(readiness: Arc<EffectReadiness>, semantics: &EffectSemantics, build_row:ParticleRow, build_view_row: ParticleViewRow) -> Result<Self> {
        let effect = readiness
            .effect(EFFECT_NAME)
            .context("missing mounted ptx_prerender")?;
        let catalog = readiness.catalog();
        let raw = catalog
            .effect(EFFECT_NAME)
            .context("missing ptx_prerender declarations")?;
        let bytes = catalog.bytes();
        let mut selectors = [NO_TECHNIQUE; SELECTORS.len()];
        for (selector, hash) in selectors.iter_mut().zip(SELECTORS) {
            let Some(row) = effect
                .techniques
                .iter()
                .find(|row| name_hash(&bytes[row.name.clone()]) == hash)
            else {
                continue;
            };
            ensure!(
                row.ordinal < usize::from(NO_TECHNIQUE),
                "ptx_prerender selector is out of range"
            );
            let pass = effect
                .pass(row.ordinal, 0)
                .context("missing ptx_prerender base pass")?;
            ensure!(
                matches!(pass.stages, PassStages::Compute(_)),
                "ptx_prerender selector changed stage family"
            );
            *selector = row.ordinal as u8;
        }

        // Stock +C88 then +C90 matches primary or alternate hash and class 3.
        // This effect has an inline primary match in the mounted retail member.
        let has_optional_constant = raw.semantic_declarations.iter().flatten().any(|row| {
            row.class == 3
                && (row.hash == OPTIONAL_CONSTANT || row.alternate_hash == OPTIONAL_CONSTANT)
        });
        let lookup = |class, hash| semantics.lookup(class, hash).map_or(0, |id| id.value());
        Ok(Self {
            build_row,
            build_view_row,
            readiness,
            selectors,
            constants: MAIN_CONSTANTS.map(|hash| lookup(3, hash)),
            resources: MAIN_RESOURCES.map(|hash| lookup(0, hash)),
            samplers: MAIN_SAMPLERS.map(|hash| lookup(1, hash)),
            shared_resources: SHARED_RESOURCES.map(|hash| lookup(0, hash)),
            shared_constants: SHARED_CONSTANTS.map(|hash| lookup(3, hash)),
            extra_resources: EXTRA_RESOURCES.map(|hash| lookup(0, hash)),
            optional_constant: if has_optional_constant {
                lookup(3, OPTIONAL_CONSTANT)
            } else {
                0
            },
        })
    }

    #[allow(dead_code)] // Owned input for the first actual particle compute consumer.
    pub(crate) fn readiness(&self) -> &EffectReadiness {
        &self.readiness
    }

    #[allow(dead_code)] // Owned input for the first actual particle compute consumer.
    pub(crate) fn pass(&self, slot: usize, variation: usize) -> Option<&PassReadiness> {
        let selector = *self.selectors.get(slot)?;
        if selector == NO_TECHNIQUE {
            return None;
        }
        self.readiness
            .effect(EFFECT_NAME)?
            .pass(usize::from(selector), variation)
    }
}

struct PrerenderOwner {
    image: usize,
    prepared: Arc<PtxPrerender>,
}

// The startup global borrows the mounted effect for subsequent frame work.
static OWNER: Mutex<Option<PrerenderOwner>> = Mutex::new(None);

// Read by the ELF 0325849E guard before it can load the stock effect pointer.
#[unsafe(no_mangle)]
pub static skylinevice_startup_ptx_prerender_native: AtomicU8 = AtomicU8::new(0);

#[allow(dead_code)] // Called by the engine's particle compute consumer.
pub(crate) fn ptx_prerender(image: usize) -> Result<Option<Arc<PtxPrerender>>> {
    let active = OWNER
        .lock()
        .ok()
        .context("ptx_prerender owner lock poisoned")?;
    let Some(owner) = active.as_ref() else {
        return Ok(None);
    };
    ensure!(owner.image == image, "ptx_prerender title image changed");
    Ok(Some(Arc::clone(&owner.prepared)))
}

unsafe fn write_words(image: *mut u8, offset: usize, ids: &[u16]) {
    for (index, id) in ids.iter().enumerate() {
        unsafe {
            image
                .add(offset + 2 * index)
                .cast::<u16>()
                .write_unaligned(id.to_le())
        };
    }
}

/// 0 replays the original required lookup at 029A26D8. 1 rejoins at
/// 029A2C12 with R15D=0. 2 is a preparation failure.
///
/// # Safety
/// image is the pinned mapped PE base from the byte-checked mode-2
/// startup site. The selector and semantic blocks must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_ptx_prerender(image: *mut u8, build_row: ParticleRow, build_view_row: ParticleViewRow) -> u32 {
    effect_bridge_result("startup ptx_prerender", || {
        ensure!(!image.is_null(), "missing ptx_prerender title image");
        // _Thunk.image supplies PE RVA 0. The selector cells and owner
        // identity use ELF VAs, like the reset consumer.
        let image = image.wrapping_add(crate::native_geometry::title_mem::PE_BIAS);
        let mut active = OWNER
            .lock()
            .ok()
            .context("ptx_prerender owner lock poisoned")?;
        // Keep a genuine already-registered effect on its original path.
        if unsafe { image.add(STOCK_EFFECT).cast::<usize>().read_unaligned() } != 0 {
            if active.is_some() {
                sv_core::startup_guard_log::observe_once("ptx_prerender has conflicting native and stock owners", 0, || {
                    "ptx_prerender has conflicting native and stock owners (native owner live); the stock path runs".into()
                });
            }
            return Ok(0);
        }
        let full = full_effects()?;
        if !full.contains_effect(EFFECT_NAME) {
            return Ok(0);
        }
        let mounted = full.effect_catalogs()[1];
        if active.as_ref().is_some_and(|owner| !(owner.image == image.addr() && std::ptr::eq(owner.prepared.readiness.catalog(), mounted))) {
            // A new image or mounted catalog without the reset edge: rebuild the native owner.
            sv_core::startup_guard_log::observe_once("ptx_prerender mounted generation changed", 0, || {
                "ptx_prerender mounted generation changed; native owner rebuilt".into()
            });
            *active = None;
        }
        if active.is_none() {
            let readiness = full.prepare_effect(EFFECT_NAME)?;
            ensure!(
                std::ptr::eq(readiness.catalog(), mounted),
                "ptx_prerender effect must belong to the full mounted FXDB"
            );
            *active = Some(PrerenderOwner {
                image: image.addr(),
                prepared: Arc::new(PtxPrerender::prepare(readiness, full.semantics(), build_row, build_view_row)?),
            });
        }
        let prepared = &active.as_ref().expect("published ptx_prerender").prepared;
        unsafe {
            image
                .add(SELECTOR_BASE)
                .cast::<[u8; SELECTORS.len()]>()
                .write(prepared.selectors);
            write_words(image, 0x0cdc_6aae, &prepared.constants);
            write_words(image, 0x0cdc_6ab2, &prepared.resources);
            write_words(image, 0x0cdc_6a92, &prepared.samplers);
        }
        skylinevice_startup_ptx_prerender_native.store(1, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}

/// 0 replays both stock declaration helpers from 029A2E47. 1 rejoins at
/// 029A2E7B. 2 diagnoses failed publication.
///
/// # Safety
/// image is the same pinned mapped title image, and this call is made only
/// at the original 029A2E47 startup cut, with writable declaration outputs.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_startup_ptx_prerender_aux(image: *mut u8) -> u32 {
    effect_bridge_result("startup ptx_prerender shared declarations", || {
        ensure!(!image.is_null(), "missing ptx_prerender title image");
        let image = image.wrapping_add(crate::native_geometry::title_mem::PE_BIAS);
        let Some(prepared) = ptx_prerender(image.addr())? else {
            return Ok(0);
        };
        unsafe {
            write_words(image, 0x0cdc_6ac6, &prepared.shared_resources);
            write_words(image, 0x0cdc_6ad6, &prepared.shared_constants);
            write_words(image, 0x0cdc_6adc, &prepared.extra_resources);
            write_words(image, 0x0cdc_6af0, &[prepared.optional_constant]);
        }
        Ok(1)
    })
    .unwrap_or(2)
}
