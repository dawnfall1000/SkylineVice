//! CPU publications for the TelescopicSight initializer at ELF 025277A0.

use sv_core::startup_guard_log::effect_bridge_result;
use sv_effects::startup_effect_db::name_hash;
use crate::startup_post_services::full_effects;
use super::{startup_blur_effect::blur_recipe_inputs, startup_blur_recipes::BlurConfigurationSet, startup_blur_recipes::build_configurations};
use sv_effects::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use anyhow::{Context, Result, ensure};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const EFFECT: &str = "TelescopicSight";
const PE_BIAS: usize = 0x10000;
static STOCK_EFFECT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("TelescopicSightStockEffect"));
static STOCK_SELECTORS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("TelescopicSightStockSelectors"));
static STOCK_SEMANTICS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("TelescopicSightStockSemantics"));
static STOCK_HASH_CAPACITY: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PedEffectMetadataStockHasEffectImageOperand1"));
static STOCK_HASH_ROWS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PedEffectMetadataStockHasEffectImageOperand2"));
static BLUR_RECEIVER: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailBlurFiltersOwner"));
static BLUR_BANK_FIRST: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("TelescopicSightBlurBankFirst"));
static DISABLED_DEPTH_STATE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("WitnessR25WitnessGenG174"));
static STENCIL_EQUAL_STATE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("TelescopicSightStencilEqualState"));
static STENCIL_NOT_EQUAL_STATE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("TelescopicSightStencilNotEqualState"));
static SWEEP_RECEIVER: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("TelescopicSightSweepReceiver"));
const SWEEP_EFFECT: usize = 0x2f8;
const SWEEP_SELECTORS: usize = 0x300;
const SWEEP_MASK_DEPTH: usize = 0x310;
const SWEEP_CLEAR_DEPTH: usize = 0x312;
const SWEEP_LEGACY_CONFIGURATIONS: usize = 0x328;
static COLOR_WRITE_ALL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("StartupColorMaskAllStateId"));
static COLOR_BLEND_STATE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("StartupBlendPreset2StateId"));
static RASTER_STATE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("AvgLuminanceSkylinevicePublishStartupAvgLuminanceImageOperand1"));
static FORMAT_LANE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("TelescopicSightFormatLane"));
const NO_DEPTH_OVERRIDE: u16 = 0x1ff;

// Two selectors have duplicate stores in the original sequence.
const SELECTOR_HASHES: [u32; 16] = [
    0x1bb3_0ae6,
    0xa862_a06e,
    0x0b9c_7fbc,
    0x6119_15f7,
    0xb9e1_e3ab,
    0xdfef_69d3,
    0x38b1_e5a5,
    0x637a_2d0c,
    0x8056_ab7b,
    0xf862_3917,
    0x3e0b_2c1a,
    0x1772_2648,
    0x1772_2648,
    0x12a1_09a6,
    0x12a1_09a6,
    0xd711_4817,
];
const SEMANTICS: [(u8, u32); 6] = [
    (3, 0x8e57_35b9),
    (3, 0xdd48_d489),
    (0, 0xca91_60ac),
    (0, 0x1591_06c3),
    (0, 0x3092_a4f6),
    (0, 0xe636_3ae8),
];

pub(super) struct EffectInputs {
    pub(super) readiness: Arc<EffectReadiness>,
    pub(super) selectors: [u8; SELECTOR_HASHES.len()],
    pub(super) semantic_ids: [u16; SEMANTICS.len()],
}

pub(super) struct BlurBank {
    pub(super) title_rva: usize,
    // The helper first builds the base graphics keys. The second slot
    // retains the same key with the caller's flag bits and depth override.
    pub(super) base: Arc<BlurConfigurationSet>,
    pub(super) second_flags: u8,
    pub(super) second_depth: Option<u16>,
}

pub(super) struct BlurInputs {
    pub(super) readiness: Arc<EffectReadiness>,
    pub(super) banks: [BlurBank; 6],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct SweepState {
    pub(super) color: u16,
    pub(super) depth: u16,
    pub(super) raster: u8,
    pub(super) primitive: u8,
    pub(super) formats: [u8; 2],
    pub(super) flags: u8,
}

pub(super) struct SweepConfiguration {
    pub(super) selector: u8,
    pub(super) vertex: StageId,
    pub(super) fragment: Option<StageId>,
    pub(super) state: SweepState,
    pub(super) format: u8,
}

pub(super) struct SweepInputs {
    pub(super) receiver: usize,
    pub(super) effect: Arc<EffectInputs>,
    pub(super) configurations: [Option<SweepConfiguration>; SELECTOR_HASHES.len()],
}

struct Binding {
    image: usize,
    effect: Option<Arc<EffectInputs>>,
    blur: Option<Arc<BlurInputs>>,
    sweep: Option<Arc<SweepInputs>>,
}

static BINDING: Mutex<Option<Binding>> = Mutex::new(None);

/// Selected ordinary effect consumers use the retained effect inputs.
#[unsafe(no_mangle)]
pub static skylinevice_startup_telescopic_sight_native: AtomicU8 = AtomicU8::new(0);

/// Selected blur consumers use the retained recipe bank for their bank RVA.
#[unsafe(no_mangle)]
pub static skylinevice_startup_telescopic_recipes_native: AtomicU8 = AtomicU8::new(0);

#[unsafe(no_mangle)]
pub static skylinevice_startup_telescopic_sweep_native: AtomicU8 = AtomicU8::new(0);

unsafe fn read<T: Copy>(image: *const u8, elf_address: usize) -> T {
    unsafe {
        image
            .add(PE_BIAS + elf_address)
            .cast::<T>()
            .read_unaligned()
    }
}

/// Mirror only the membership predicate at 039490C1..0394917A. A hit,
/// including one with a zero stock payload offset, remains stock.
unsafe fn stock_has_effect(image: *const u8) -> Result<bool> {
    let capacity = unsafe { read::<u32>(image, (*STOCK_HASH_CAPACITY)) };
    if capacity == 0 {
        return Ok(false);
    }
    let rows = unsafe { read::<*const u8>(image, (*STOCK_HASH_ROWS)) };
    ensure!(
        capacity.is_power_of_two() && !rows.is_null(),
        "invalid stock FXDB index"
    );
    let key = name_hash(EFFECT.as_bytes());
    let mut hash = (key ^ (key >> 16)).wrapping_mul(0x85eb_ca6b);
    hash = (hash ^ (hash >> 13)).wrapping_mul(0xc2b2_ae35);
    let mut index = (hash ^ (hash >> 16)) & (capacity - 1);
    for _ in 0..capacity {
        let candidate = unsafe { rows.add(index as usize * 8).cast::<u32>().read_unaligned() };
        if candidate == key {
            return Ok(true);
        }
        if candidate == 0 {
            return Ok(false);
        }
        index = index.wrapping_add(1) & (capacity - 1);
    }
    anyhow::bail!("stock FXDB index has no free bucket")
}

fn bind(slot: &mut Option<Binding>, image: usize) -> Result<&mut Binding> {
    let binding = slot.get_or_insert(Binding {
        image,
        effect: None,
        blur: None,
        sweep: None,
    });
    ensure!(
        binding.image == image,
        "TelescopicSight owner changed without retirement"
    );
    Ok(binding)
}

// 0252606E initializes depth once, then 02526148 updates the scratch
// descriptor for indices 10, 12 and 14. Later rows reuse that descriptor.
fn sweep_states(
    colors: [u16; 2],
    depths: [u16; 3],
    raster: u8,
) -> [SweepState; SELECTOR_HASHES.len()] {
    let mut depth = depths[0];
    std::array::from_fn(|index| {
        let flags = match index {
            10 => {
                depth = depths[2];
                0x94
            }
            12 | 14 => {
                depth = depths[1];
                0x94
            }
            _ => 0x80,
        };
        SweepState {
            color: colors[usize::from(index < 11 && !matches!(index, 8 | 9))],
            depth,
            raster,
            primitive: 4,
            formats: if index == 10 { [0, 0] } else { [0x18, 0x1a] },
            flags,
        }
    })
}

/// ELF 02526010, registered by the original final-sweep table producer.
/// 0 runs the original callback. 1 publishes the 16 CPU configuration slots
/// and returns to the original dispatcher. 2 diagnoses rejected inputs.
///
/// # Safety
/// The byte-checked hook supplies the pinned PE base and original receiver.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_telescopic_sweep(
    image: *const u8,
    receiver: *const u8,
) -> u32 {
    effect_bridge_result("startup TelescopicSight final sweep", || {
        ensure!(!image.is_null(), "missing TelescopicSight PE image");
        if receiver != unsafe { image.add(PE_BIAS + (*SWEEP_RECEIVER)) }
            || unsafe { receiver.add(SWEEP_EFFECT).cast::<usize>().read_unaligned() } != 0
        {
            return Ok(0);
        }
        let mut slot = BINDING.lock().ok().context("TelescopicSight lock poisoned")?;
        let Some(binding) = slot.as_mut().filter(|binding| binding.image == image.addr()) else {
            return Ok(0);
        };
        let Some(effect) = binding.effect.as_ref() else { return Ok(0) };
        let selectors = unsafe {
            receiver.add(SWEEP_SELECTORS).cast::<[u8; SELECTOR_HASHES.len()]>().read_unaligned()
        };
        let legacy = unsafe {
            receiver.add(SWEEP_LEGACY_CONFIGURATIONS).cast::<[usize; SELECTOR_HASHES.len()]>().read_unaligned()
        };
        if legacy.iter().any(|&entry| entry != 0) {
            sv_core::startup_guard_log::observe_once("TelescopicSight sweep stock configurations", legacy[0] as u64, || {
                format!("TelescopicSight sweep already has stock configurations {legacy:#x?}; native configurations published")
            });
        }
        let colors = unsafe { [read::<u16>(image, (*COLOR_WRITE_ALL)), read::<u16>(image, (*COLOR_BLEND_STATE))] };
        let depths = unsafe { [
            read::<u16>(image, (*DISABLED_DEPTH_STATE)),
            receiver.add(SWEEP_MASK_DEPTH).cast::<u16>().read_unaligned(),
            receiver.add(SWEEP_CLEAR_DEPTH).cast::<u16>().read_unaligned(),
        ] };
        let states = sweep_states(colors, depths, unsafe { read::<u8>(image, (*RASTER_STATE)) });
        let lane = usize::from(unsafe { read::<u8>(image, (*FORMAT_LANE)) } != 0);
        let declaration = effect.readiness.effect(EFFECT).context("missing TelescopicSight sweep effect")?;
        let mut configurations = std::array::from_fn(|_| None);
        for (index, ((output, selector), state)) in configurations.iter_mut()
            .zip(selectors).zip(states).enumerate()
        {
            if selector == u8::MAX {
                continue;
            }
            if selector != effect.selectors[index] {
                // The configuration follows the live receiver selector.
                sv_core::startup_guard_log::observe_once("TelescopicSight sweep selector", index as u64, || {
                    format!("TelescopicSight sweep slot {index} selects {selector} (declared {}); configured as selected", effect.selectors[index])
                });
            }
            let pass = declaration.pass(usize::from(selector), 0)
                .with_context(|| format!("missing TelescopicSight sweep pass at slot {index}"))?;
            let PassStages::Graphics { vertex, fragment, .. } = pass.stages else {
                anyhow::bail!("TelescopicSight sweep slot {index} is not graphics");
            };
            *output = Some(SweepConfiguration { selector, vertex, fragment, state, format: state.formats[lane] });
        }
        let populated = configurations.iter().flatten().count();
        binding.sweep = Some(Arc::new(SweepInputs {
            receiver: receiver.addr(),
            effect: Arc::clone(effect),
            configurations,
        }));
        skylinevice_startup_telescopic_sweep_native.store(1, Ordering::Release);
        eprintln!("SkylineVice retained TelescopicSight sweep: {populated}/{} graphics configurations, lane {lane}", selectors.len());
        Ok(1)
    }).unwrap_or(2)
}

pub(super) fn telescopic_sight_sweep_inputs(
    image: usize,
    receiver: usize,
) -> Option<Arc<SweepInputs>> {
    let slot = BINDING.lock().ok()?;
    let binding = slot.as_ref().filter(|binding| binding.image == image)?;
    binding
        .sweep
        .as_ref()
        .filter(|sweep| sweep.receiver == receiver)
        .cloned()
}

/// ELF 02527821. 0 replays the original required lookup. 1 uses the native
/// CPU declaration and rejoins after the original temporary scope pop.
/// 2 diagnoses invalid inputs at the hook.
///
/// # Safety
/// The byte-checked hook supplies the pinned writable PE image base.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_telescopic_sight(image: *mut u8) -> u32 {
    effect_bridge_result("startup TelescopicSight declaration", || {
        ensure!(!image.is_null(), "missing TelescopicSight PE image");
        if unsafe { read::<usize>(image, (*STOCK_EFFECT)) != 0 || stock_has_effect(image)? } {
            return Ok(0);
        }
        let Ok(catalog) = full_effects() else { return Ok(0) };
        if !catalog.contains_effect(EFFECT) {
            return Ok(0);
        }
        let mut slot = BINDING.lock().ok().context("TelescopicSight lock poisoned")?;
        let binding = bind(&mut slot, image.addr())?;
        let effect = match &binding.effect {
            Some(effect) if std::ptr::eq(effect.readiness.catalog(), catalog.effect_catalogs()[1]) => {
                Arc::clone(effect)
            }
            previous => {
                if previous.is_some() {
                    sv_core::startup_guard_log::observe_once("TelescopicSight catalog generation", 0, || {
                        "TelescopicSight declared under a new catalog before retirement; native declaration rebuilt".into()
                    });
                }
                let readiness = catalog.prepare_effect(EFFECT)?;
                let effect = readiness.effect(EFFECT).context("missing mounted TelescopicSight")?;
                ensure!(std::ptr::eq(readiness.catalog(), catalog.effect_catalogs()[1]) && effect.ordinal == 759,
                    "unexpected mounted TelescopicSight declaration");
                let bytes = readiness.catalog().bytes();
                let selectors = SELECTOR_HASHES.map(|hash| {
                    effect.techniques.iter().find(|row| name_hash(&bytes[row.name.clone()]) == hash)
                        .map_or(u8::MAX, |row| row.ordinal as u8)
                });
                let semantic_ids = SEMANTICS.map(|(class, hash)| catalog.semantics().lookup(class, hash).map_or(0, |id| id.value()));
                eprintln!("SkylineVice retained TelescopicSight declaration {}: selectors {selectors:02x?}, semantics {semantic_ids:04x?}", effect.ordinal);
                let effect = Arc::new(EffectInputs { readiness, selectors, semantic_ids });
                binding.effect = Some(Arc::clone(&effect));
                effect
            }
        };
        for (index, selector) in effect.selectors.iter().copied().enumerate() {
            unsafe { image.add(PE_BIAS + (*STOCK_SELECTORS) + index).write(selector) };
        }
        for (index, semantic) in effect.semantic_ids.iter().copied().enumerate() {
            unsafe { image.add(PE_BIAS + (*STOCK_SEMANTICS) + index * 2).cast::<u16>().write_unaligned(semantic) };
        }
        skylinevice_startup_telescopic_sight_native.store(1, Ordering::Release);
        Ok(1)
    }).unwrap_or(2)
}

/// ELF 02527BC4. Keep all four original state registrations. On a native
/// BlurFilters owner, retain the six requested banks without creating any
/// stock pipeline objects. A stock BlurFilters owner still takes all six
/// original calls, independent of how TelescopicSight itself resolved.
///
/// # Safety
/// The byte-checked hook supplies the PE base and the original Blur receiver.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_telescopic_recipes(
    image: *const u8,
    receiver: *const u8,
) -> u32 {
    effect_bridge_result("startup TelescopicSight blur recipes", || {
        ensure!(!image.is_null(), "missing TelescopicSight PE image");
        if receiver.is_null() || unsafe { receiver.cast::<usize>().read_unaligned() } != 0 {
            return Ok(0);
        }
        let published = unsafe { read::<*const u8>(image, (*BLUR_RECEIVER)) };
        let blur = blur_recipe_inputs()?;
        if published != receiver || blur.receiver != receiver.addr() {
            // The banks are built from the native BlurFilters declaration.
            sv_core::startup_guard_log::observe_once("TelescopicSight BlurFilters receiver", receiver as u64, || {
                format!("TelescopicSight blur recipes for {receiver:p} (global {published:p}, native {:#x}); banks from the native declaration", blur.receiver)
            });
        }
        let mut slot = BINDING.lock().ok().context("TelescopicSight lock poisoned")?;
        let binding = bind(&mut slot, image.addr())?;
        if let Some(previous) = binding.blur.as_ref() {
            if Arc::ptr_eq(&previous.readiness, &blur.readiness) {
                return Ok(1);
            }
            sv_core::startup_guard_log::observe_once("TelescopicSight BlurFilters generation", 0, || {
                "TelescopicSight blur banks under a new BlurFilters generation; rebuilt".into()
            });
        }
        let depths = unsafe { [
            read::<u16>(image, (*DISABLED_DEPTH_STATE)),
            read::<u16>(image, (*STENCIL_EQUAL_STATE)),
            read::<u16>(image, (*STENCIL_NOT_EQUAL_STATE)),
        ] };
        // All three format pairs in each of these calls are equal, so the
        // helper's selected format lane makes no difference to these banks.
        let rgba = Arc::new(build_configurations(&blur, [[0x18; 2]; 3], 0)?);
        let alternate = Arc::new(build_configurations(&blur, [[0x1a; 2]; 3], 0)?);
        let banks = std::array::from_fn(|index| BlurBank {
            title_rva: PE_BIAS + (*BLUR_BANK_FIRST) + index * 0x10,
            base: Arc::clone(if index < 3 { &rgba } else { &alternate }),
            second_flags: [0, 0x14, 0x14][index % 3],
            second_depth: Some(depths[index % 3]).filter(|&depth| depth != NO_DEPTH_OVERRIDE),
        });
        eprintln!("SkylineVice retained six TelescopicSight blur recipe banks: base keys {}/{}, second depth {depths:04x?}",
            rgba.configuration_count(), alternate.configuration_count());
        binding.blur = Some(Arc::new(BlurInputs { readiness: blur.readiness, banks }));
        skylinevice_startup_telescopic_recipes_native.store(1, Ordering::Release);
        Ok(1)
    }).unwrap_or(2)
}

/// These leases hand the mounted CPU data to a selected draw.
pub(super) fn telescopic_sight_effect_inputs(image: usize) -> Option<Arc<EffectInputs>> {
    let slot = BINDING.lock().ok()?;
    slot.as_ref()
        .filter(|binding| binding.image == image)?
        .effect
        .clone()
}

pub(super) fn telescopic_sight_blur_inputs(image: usize) -> Option<Arc<BlurInputs>> {
    let slot = BINDING.lock().ok()?;
    slot.as_ref()
        .filter(|binding| binding.image == image)?
        .blur
        .clone()
}

/// ELF 064B31D2. Retire the native links before continuing to the original
/// release of the four state IDs. Active draw leases keep their CPU data.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_telescopic_sight(_image: usize) -> u32 {
    effect_bridge_result("retire TelescopicSight", || {
        let mut slot = BINDING
            .lock()
            .ok()
            .context("TelescopicSight lock poisoned")?;
        skylinevice_startup_telescopic_sight_native.store(0, Ordering::Release);
        skylinevice_startup_telescopic_recipes_native.store(0, Ordering::Release);
        skylinevice_startup_telescopic_sweep_native.store(0, Ordering::Release);
        *slot = None;
        Ok(1)
    })
    .unwrap_or(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn telescopic_sweep_preserves_depth_from_the_previous_row() {
        let states = sweep_states([10, 11], [20, 21, 22], 3);
        assert_eq!(
            states.map(|state| state.depth),
            [
                20, 20, 20, 20, 20, 20, 20, 20, 20, 20, 22, 22, 21, 21, 21, 21
            ]
        );
        assert_eq!(
            states.map(|state| state.color),
            [
                11, 11, 11, 11, 11, 11, 11, 11, 10, 10, 11, 10, 10, 10, 10, 10
            ]
        );
        for (index, state) in states.iter().enumerate() {
            assert_eq!(
                state.flags,
                if matches!(index, 10 | 12 | 14) {
                    0x94
                } else {
                    0x80
                }
            );
            assert_eq!(
                state.formats,
                if index == 10 { [0, 0] } else { [0x18, 0x1a] }
            );
        }
    }
}
