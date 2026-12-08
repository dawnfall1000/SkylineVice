//! Row 179's receiver-local and nested TAA2 effect declarations.

use sv_effects::startup_effect_db::name_hash;
use sv_effects::startup_effect_readiness::{EffectReadiness, PassStages};
use sv_effects::startup_effect_semantics::SemanticId;
use sv_vkcore::startup_vk_map_state_keys::MapDepthStencilKey;
use sv_core::startup_guard_log::effect_bridge_result;
use crate::startup_post_services::FullEffectCatalog;
use crate::startup_post_services::full_effects;
use crate::startup_ui_draw::UiRetailRaster;
use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::{Arc, Mutex, OnceLock};

const TAA2_NAME: usize = 0x09c7_440c;
const TAA2U_NAME: usize = 0x09c7_3652;
static TAA2_VTABLE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Taa2Taa2Vtable"));
const STOCK_EFFECT: usize = 0x1d8;
const SELECTOR: usize = 0x1e0;
const TECHNIQUE: u32 = 0x6881_11f6;
const VARIATIONS: usize = 10;

const SEMANTICS: [(u8, u32, usize); 18] = [
    (0, 0x19ba_74bf, 0x34a),
    (0, 0x5dd2_5185, 0x350),
    (0, 0xfe31_9e4d, 0x348),
    (0, 0x61a8_24a0, 0x352),
    (1, 0x49cb_cc0a, 0x356),
    (1, 0x8151_bd71, 0x354),
    (0, 0x3ae5_2223, 0x358),
    (0, 0x65ac_3df4, 0x35c),
    (1, 0x974e_3738, 0x35a),
    (0, 0xfb65_3826, 0x35e),
    (1, 0x9422_30f4, 0x360),
    (0, 0xb42b_10ef, 0x362),
    (1, 0x0ec2_2e09, 0x364),
    (0, 0x8472_3d23, 0x366),
    (3, 0xe4eb_dc92, 0x36a),
    (0, 0xad65_37cb, 0x368),
    (0, 0x6fa9_ba2b, 0x34c),
    (1, 0x0893_e3d2, 0x34e),
];

const NESTED_EFFECT: usize = 0x0b3e_3138;
const NESTED_SEMANTICS: [(u8, u32); 14] = [
    (0, 0x6403_2223),
    (0, 0x1fca_0405),
    (1, 0x26d6_d186),
    (0, 0x10ba_a4cd),
    (1, 0x6049_d07a),
    (0, 0x1fc2_0c9f),
    (0, 0xe03a_eb74),
    (1, 0x29f8_6e98),
    (0, 0x5c4e_a27d),
    (1, 0x53e7_cfd9),
    (3, 0xe4eb_dc92),
    (0, 0x5571_b3f4),
    (0, 0x5dd2_5185),
    (0, 0x3ae5_2223),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Variant {
    FullSize,
    Upscale,
}

impl Variant {
    fn name(self) -> &'static str {
        match self {
            Self::FullSize => "TAA2",
            Self::Upscale => "TAA2U",
        }
    }

    fn name_rva(self) -> usize {
        match self {
            Self::FullSize => TAA2_NAME,
            Self::Upscale => TAA2U_NAME,
        }
    }
}

#[allow(dead_code)] // Read by the matching native TAA2 consumers.
pub(crate) struct Declaration {
    generation: Arc<FullEffectCatalog>,
    variant: Variant,
    pub(crate) readiness: Arc<EffectReadiness>,
    pub(crate) selector: u8,
    pub(crate) passes: Option<Range<usize>>,
}

impl Declaration {
    fn prepare(generation: Arc<FullEffectCatalog>, variant: Variant) -> Result<Self> {
        let name = variant.name();
        let readiness = generation.prepare_effect(name)?;
        let catalog = readiness.catalog();
        let effect = readiness
            .effect(name)
            .context("missing mounted TAA2 declaration")?;
        ensure!(
            std::ptr::eq(catalog, generation.effect_catalogs()[1]),
            "unexpected TAA2 member"
        );
        let selected = effect
            .techniques
            .iter()
            .find(|row| name_hash(&catalog.bytes()[row.name.clone()]) == TECHNIQUE);
        let selector = selected.map_or(0xff, |row| row.ordinal as u8);
        let passes = selected
            .filter(|_| selector != 0xff)
            .map(|row| row.passes.clone());
        if let Some(passes) = &passes {
            ensure!(
                passes.len() == VARIATIONS,
                "unexpected TAA2 variation count"
            );
        }
        eprintln!(
            "SkylineVice retained mounted {name} declaration {}, selector {selector:02x}",
            effect.ordinal
        );
        Ok(Self {
            generation,
            variant,
            readiness,
            selector,
            passes,
        })
    }
}

#[allow(dead_code)] // Fixed-state inputs for the eventual real graphics consumers.
pub(crate) struct GraphicsRecipePair {
    pub(crate) pass: usize,
    pub(crate) legacy_slots: [usize; 2],
    pub(crate) formats: [u8; 2],
    pub(crate) channels: u8,
    pub(crate) depth_stencil: MapDepthStencilKey,
    pub(crate) raster: UiRetailRaster,
    pub(crate) flags: u16,
}

#[allow(dead_code)] // Retained by a single stock receiver and its recipe consumer.
pub(crate) struct Taa2 {
    image: usize,
    pub(crate) declaration: Arc<Declaration>,
    pub(crate) semantics: [Option<SemanticId>; SEMANTICS.len()],
    pub(crate) configurations: OnceLock<[Option<GraphicsRecipePair>; VARIATIONS]>,
}

struct NestedTaa2 {
    image: usize,
    declaration: Arc<Declaration>,
}

static RECEIVERS: Mutex<BTreeMap<usize, Arc<Taa2>>> = Mutex::new(BTreeMap::new());
// This context-global declaration borrows the mounted database for its lifetime.
static NESTED: Mutex<Option<NestedTaa2>> = Mutex::new(None);

pub(crate) fn taa2(image: usize, receiver: usize) -> Result<Option<Arc<Taa2>>> {
    let active = RECEIVERS.lock().ok().context("TAA2 owner lock poisoned")?;
    let Some(owner) = active.get(&receiver) else {
        return Ok(None);
    };
    ensure!(owner.image == image, "TAA2 receiver image changed");
    Ok(Some(Arc::clone(owner)))
}

/// 0 replays the mandatory original lookup, 1 jumps to 062E8158 to run the
/// stock TLS pop, 2 diagnoses invalid input.
///
/// # Safety
/// The byte-checked hook supplies the mapped image, R14 receiver and original
/// RDI effect-name address selected by the stock extent comparison.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_taa2(
    image: *const u8,
    receiver: *mut u8,
    name: usize,
) -> u32 {
    effect_bridge_result("startup TAA2 receiver", || {
        ensure!(
            !image.is_null() && !receiver.is_null(),
            "missing TAA2 receiver input"
        );
        let word = |offset| unsafe { receiver.add(offset).cast::<u32>().read_unaligned() };
        let by_extent = if word(0x44) == word(0x4c) && word(0x48) == word(0x50) {
            Variant::FullSize
        } else {
            Variant::Upscale
        };
        // The stock extent comparison already chose the effect name in RDI; follow it.
        let variant = [Variant::FullSize, Variant::Upscale]
            .into_iter()
            .find(|variant| name == image.addr() + variant.name_rva())
            .with_context(|| format!("TAA2 effect name {name:#x} is neither TAA2 nor TAA2U"))?;
        let vtable = unsafe { receiver.cast::<usize>().read_unaligned() };
        if variant != by_extent || vtable != image.addr() + (*TAA2_VTABLE) {
            sv_core::startup_guard_log::observe_once("TAA2 receiver selection", (vtable.wrapping_sub(image.addr()) as u64) << 1 | u64::from(variant == Variant::Upscale), || {
                format!("TAA2 receiver {receiver:p} vtable RVA {:#x}, effect {}; declared as selected by stock", vtable.wrapping_sub(image.addr()), variant.name())
            });
        }
        let mode = u32::from(word(0x9c) == 2);
        let optional = word(0x15c) != 0;
        if unsafe { receiver.add(STOCK_EFFECT).cast::<usize>().read_unaligned() } != 0 {
            if taa2(image.addr(), receiver.addr())?.is_some() {
                sv_core::startup_guard_log::observe_once("TAA2 stock beside native", receiver.addr() as u64, || {
                    format!("TAA2 receiver {receiver:p} has a stock effect and a native owner; original lookup runs")
                });
            }
            return Ok(0);
        }
        let generation = full_effects()?;
        if !generation.contains_effect(variant.name()) {
            if taa2(image.addr(), receiver.addr())?.is_some() {
                sv_core::startup_guard_log::observe_once("TAA2 unmounted beside native", receiver.addr() as u64, || {
                    format!("full FXDB no longer lists {}; original lookup runs", variant.name())
                });
            }
            return Ok(0);
        }
        let declaration = Arc::new(Declaration::prepare(Arc::clone(&generation), variant)?);
        let semantics = SEMANTICS.map(|(class, hash, offset)| {
            if !optional && matches!(offset, 0x34c | 0x34e) {
                return None;
            }
            generation.semantics().lookup(class, hash)
        });
        let mut active = RECEIVERS.lock().ok().context("TAA2 owner lock poisoned")?;
        if active.get(&receiver.addr()).is_some_and(|previous| {
            previous.image != image.addr() || !Arc::ptr_eq(&previous.declaration.generation, &generation)
        }) {
            // insert() below replaces the previous owner with this generation.
            sv_core::startup_guard_log::observe_once("TAA2 receiver generation", receiver.addr() as u64, || {
                format!("TAA2 receiver {receiver:p} re-declared under a new generation before retirement; owner replaced")
            });
        }
        unsafe {
            receiver.add(SELECTOR).write(declaration.selector);
            receiver.add(0x120).cast::<u32>().write_unaligned(mode);
        }
        for ((_, _, offset), parameter) in SEMANTICS.into_iter().zip(semantics) {
            unsafe {
                receiver
                    .add(offset)
                    .cast::<u16>()
                    .write_unaligned(parameter.map_or(0, SemanticId::value));
            }
        }
        active.insert(
            receiver.addr(),
            Arc::new(Taa2 {
                image: image.addr(),
                declaration,
                semantics,
                configurations: OnceLock::new(),
            }),
        );
        Ok(1)
    })
    .unwrap_or(2)
}

/// 0 stock, 1 native receiver, 2 diagnosed registry error. At 062E8184, the
/// native arm jumps to 062E92C4 after the original TLS pop has run.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_startup_taa2_native(image: usize, receiver: usize) -> u32 {
    effect_bridge_result("startup TAA2 receiver guard", || {
        Ok(u32::from(taa2(image, receiver)?.is_some()))
    })
    .unwrap_or(2)
}

/// 0 stock, 1 rejoins at 062E938F after retaining the graphics-only recipe
/// bank, 2 diagnoses unexpected state. Compute rows had null +C78 entries.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_prepare_startup_taa2_configs(
    image: usize,
    receiver: usize,
) -> u32 {
    effect_bridge_result("startup TAA2 configurations", || {
        let Some(owner) = taa2(image, receiver)? else {
            return Ok(0);
        };
        let declaration = &owner.declaration;
        let effect = declaration
            .readiness
            .effect(declaration.variant.name())
            .context("missing TAA2 configuration effect")?;
        if declaration.selector == 0xff {
            anyhow::bail!("missing TAA2 configuration technique");
        }
        owner.configurations.get_or_init(|| {
            std::array::from_fn(|variation| {
                let pass = effect.pass(usize::from(declaration.selector), variation)?;
                if !matches!(pass.stages, PassStages::Graphics { .. }) {
                    return None;
                }
                // Keys from 08544087, 08543CBB and 08543ECC, before retail IDs.
                Some(GraphicsRecipePair {
                    pass: pass.ordinal,
                    legacy_slots: [0x2a8 + 16 * variation, 0x2b0 + 16 * variation],
                    formats: [0x1c, 0x1a],
                    channels: 0xff,
                    depth_stencil: MapDepthStencilKey::from_engine_bytes([
                        1, 1, 2, 0, 255, 255, 1, 1, 1, 8, 1, 1, 1, 8, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1,
                    ]),
                    raster: UiRetailRaster([3, 3, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0]),
                    flags: 0x0400,
                })
            })
        });
        Ok(1)
    })
    .unwrap_or(2)
}

/// Drop only the typed receiver lease at the stock complete/deleting destructors.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_taa2(_image: usize, receiver: usize) -> u32 {
    effect_bridge_result("retire startup TAA2 receiver", || {
        let mut active = RECEIVERS.lock().ok().context("TAA2 owner lock poisoned")?;
        let Some(_) = active.get(&receiver) else {
            return Ok(0);
        };
        active.remove(&receiver);
        Ok(1)
    })
    .unwrap_or(2)
}

#[allow(dead_code)] // The linked context's eventual draw holds this lease.
pub(crate) fn nested_taa2(image: usize) -> Result<Option<Arc<Declaration>>> {
    let active = NESTED
        .lock()
        .ok()
        .context("nested TAA2 owner lock poisoned")?;
    let Some(owner) = active.as_ref() else {
        return Ok(None);
    };
    ensure!(owner.image == image, "nested TAA2 image changed");
    Ok(Some(Arc::clone(&owner.declaration)))
}

/// 0 stock mandatory replay, 1 native rejoin at 029A04D9, 2 diagnostic.
///
/// # Safety
/// The guarded stock hook supplies the mapped image after recording extents.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_nested_taa2(image: *mut u8) -> u32 {
    effect_bridge_result("startup nested TAA2", || {
        ensure!(!image.is_null(), "missing nested TAA2 image");
        let mut active = NESTED
            .lock()
            .ok()
            .context("nested TAA2 owner lock poisoned")?;
        if unsafe { image.add(NESTED_EFFECT).cast::<usize>().read_unaligned() } != 0 {
            if active.is_some() {
                sv_core::startup_guard_log::observe_once("conflicting nested TAA2 owners", 0, || {
                    "conflicting nested TAA2 owners (native owner live); the stock path runs".into()
                });
            }
            return Ok(0);
        }
        let generation = full_effects()?;
        if !generation.contains_effect(Variant::FullSize.name()) {
            if active.is_some() {
                sv_core::startup_guard_log::observe_once("nested mounted TAA2 disappeared", 0, || {
                    "nested mounted TAA2 disappeared (native owner live); the stock path runs".into()
                });
            }
            return Ok(0);
        }
        if active.as_ref().is_some_and(|owner| !(owner.image == image.addr() && Arc::ptr_eq(&owner.declaration.generation, &generation))) {
            // A new image or mounted catalog without the reset edge: rebuild the native owner.
            sv_core::startup_guard_log::observe_once("nested TAA2 mounted generation changed", 0, || {
                "nested TAA2 mounted generation changed; native owner rebuilt".into()
            });
            *active = None;
        }
        if active.is_none() {
            let declaration = Arc::new(Declaration::prepare(
                Arc::clone(&generation),
                Variant::FullSize,
            )?);
            *active = Some(NestedTaa2 {
                image: image.addr(),
                declaration,
            });
        }
        let owner = active.as_ref().context("missing nested TAA2 publication")?;
        unsafe {
            image
                .add(NESTED_EFFECT + 8)
                .write(owner.declaration.selector)
        };
        for (index, (class, hash)) in NESTED_SEMANTICS.into_iter().enumerate() {
            let id = generation
                .semantics()
                .lookup(class, hash)
                .map_or(0, SemanticId::value);
            unsafe {
                image
                    .add(NESTED_EFFECT + 10 + index * 2)
                    .cast::<u16>()
                    .write_unaligned(id)
            };
        }
        Ok(1)
    })
    .unwrap_or(2)
}

/// A guarded nested context reader replays stock only for status 0.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_startup_nested_taa2_native(image: usize) -> u32 {
    effect_bridge_result("startup nested TAA2 guard", || {
        Ok(u32::from(nested_taa2(image)?.is_some()))
    })
    .unwrap_or(2)
}
