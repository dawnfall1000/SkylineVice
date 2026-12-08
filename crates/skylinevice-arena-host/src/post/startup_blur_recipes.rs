//! CPU render configurations selected by the BlurFilters worker callback.

use super::startup_blur_effect::{BlurRecipeInputs, blur_recipe_inputs};
use sv_core::startup_guard_log::effect_bridge_result;
use sv_vkcore::startup_fixed_state_presets::DepthOnlyState;
use sv_vkcore::startup_fixed_state_presets::RETAIL_DEPTH_ONLY_DEFAULTS;
use sv_vkcore::startup_fixed_state_presets::RETAIL_RASTER_DEFAULTS;
use sv_vkcore::startup_fixed_state_presets::StartupColorState;
use sv_vkcore::startup_fixed_state_presets::StartupSamplerAndBlend;
use sv_vkcore::startup_fixed_state_presets::RasterPreset;
use sv_effects::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use anyhow::{Context, Result, ensure};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

static OWNER: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| (sv_core::sym!("RetailBlurFiltersOwner") + 0x10000));
static FORMAT_LANE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        (sv_core::sym!("BlurRecipesFormatLane0E7BBBB4") + 0x10000)
    });
const SELECTORS: usize = 0x33;
const FORMAT_PAIRS: [[u8; 2]; 3] = [[0x1a, 0x1c], [0x1a, 0x1a], [0x1a, 0x1a]];

#[derive(Clone, Copy, PartialEq, Eq)]
struct Program {
    vertex: StageId,
    fragment: StageId,
    // Keep the remaining mounted pass inputs, including side-record identity.
    record: [u8; 24],
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Configuration {
    program: Program,
    color: StartupColorState,
    depth: DepthOnlyState,
    raster: RasterPreset,
    primitive: u8,
    format: u8,
}

struct BlurWarmup {
    receiver: usize,
    image: usize,
    readiness: Arc<EffectReadiness>,
    format_lane: usize,
    parent_key: [u8; 68],
    _matrix: BlurConfigurationSet,
}

static WARMUP: Mutex<Option<BlurWarmup>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub static skylinevice_startup_blur_recipes_native: AtomicU8 = AtomicU8::new(0);

/// Return 0 for a genuine legacy owner, 1 for the retained native CPU matrix,
/// or 2 when the native inputs cannot provide the requested configuration.
///
/// # Safety
/// Only the opcode-checked worker call at ELF 0449DB99 may pass the mapped
/// retail PE base. The child effect and parent color producers precede it.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_blur_recipes(image: *const u8) -> u32 {
    effect_bridge_result("startup BlurFilters configurations", || {
        ensure!(!image.is_null(), "missing BlurFilters PE image");
        let receiver = unsafe { image.add(*OWNER).cast::<*const u8>().read_unaligned() };
        ensure!(!receiver.is_null(), "missing BlurFilters receiver");
        if unsafe { receiver.cast::<usize>().read_unaligned() } != 0 {
            return Ok(0);
        }
        let inputs = blur_recipe_inputs()?;
        if inputs.receiver != receiver.addr() {
            sv_core::startup_guard_log::observe_once("BlurFilters configuration receiver", receiver.addr() as u64, || {
                format!("BlurFilters configurations for receiver {:#x}, native declaration is {:#x}; built from the native declaration", receiver.addr(), inputs.receiver)
            });
        }
        let lane = usize::from(unsafe { image.add(*FORMAT_LANE).read() });
        ensure!(lane < 2, "invalid BlurFilters format lane");
        let mut published = WARMUP
            .lock()
            .ok()
            .context("blur configuration lock poisoned")?;
        if let Some(previous) = &*published {
            if previous.image == image.addr()
                && previous.receiver == inputs.receiver
                && previous.format_lane == lane
                && previous.parent_key == inputs.color_key
                && Arc::ptr_eq(&previous.readiness, &inputs.readiness)
            {
                return Ok(1);
            }
            sv_core::startup_guard_log::observe_once("BlurFilters configuration generation", lane as u64, || {
                format!("BlurFilters configurations re-requested with lane {lane} or a new declaration; matrix rebuilt")
            });
        }

        let matrix = build_configurations(&inputs, FORMAT_PAIRS, lane)?;
        eprintln!(
            "SkylineVice interned {} BlurFilters CPU configurations, format lane {lane}",
            matrix.configurations.len()
        );
        *published = Some(BlurWarmup {
            receiver: inputs.receiver,
            image: image.addr(),
            readiness: inputs.readiness,
            format_lane: lane,
            parent_key: inputs.color_key,
            _matrix: matrix,
        });
        skylinevice_startup_blur_recipes_native.store(1, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}

pub(super) struct BlurConfigurationSet {
    configurations: Vec<Configuration>,
    _rows: [[[Option<[usize; 2]>; SELECTORS]; 3]; 3],
}

impl BlurConfigurationSet {
    pub(super) fn configuration_count(&self) -> usize {
        self.configurations.len()
    }
}

/// The decoration owner requests 3x3 BlurFilters configurations using the
/// same format for both lanes of every pair.
pub(super) fn build_decoration_blur_configs(format: u8) -> Result<BlurConfigurationSet> {
    let inputs = blur_recipe_inputs()?;
    build_configurations(&inputs, [[format; 2]; 3], 0)
}

pub(super) fn build_configurations(
    inputs: &BlurRecipeInputs,
    format_pairs: [[u8; 2]; 3],
    lane: usize,
) -> Result<BlurConfigurationSet> {
    let effect = inputs
        .readiness
        .effect("BlurFilters")
        .context("missing mounted BlurFilters")?;
    ensure!(
        effect.ordinal == 10 && effect.passes.len() == 49,
        "mounted BlurFilters effect changed"
    );
    let mut selected = [None; SELECTORS];
    for (index, output) in selected.iter_mut().enumerate() {
        let offset = 0xc + index * 8;
        let selector = inputs
            .selector(offset)
            .context("unrecognized BlurFilters selector field")?;
        if selector == u8::MAX {
            continue;
        }
        let pass = effect
            .pass(usize::from(selector), 0)
            .context("missing first BlurFilters pass")?;
        let PassStages::Graphics {
            vertex,
            fragment: Some(fragment),
            ..
        } = pass.stages
        else {
            anyhow::bail!("BlurFilters pass lacks a complete graphics pair");
        };
        let record: [u8; 24] = inputs.readiness.catalog().bytes()[pass.record.clone()]
            .try_into()
            .context("invalid BlurFilters pass record width")?;
        ensure!(
            record[2..6] == [0; 4] && record[0xa] & 0x0f == 0,
            "BlurFilters pass needs stage or state overrides"
        );
        *output = Some(Program {
            vertex,
            fragment,
            record,
        });
    }
    // The helper uses selector +1C to seed its defaults before iterating
    // the recipe matrix. The mounted pass has no override fields.
    ensure!(selected[2].is_some(), "missing BlurFilters baseline pass");

    let key = inputs.color_key;
    ensure!(
        key[..4] == [0; 4]
            && key[4..].chunks_exact(8).enumerate().all(|(index, row)| {
                row == [0, 2, 1, 1, 2, 1, 1, if index == 0 { 7 } else { 15 }]
            }),
        "unexpected BlurFilters parent color key"
    );
    let mask_all = StartupColorState {
        independent_targets: false,
        blends: [None; 8],
        masks: [15; 8],
    };
    let colors = [
        StartupColorState {
            blends: [Some(StartupSamplerAndBlend::new().blends[1]); 8],
            ..mask_all
        },
        mask_all,
        StartupColorState {
            masks: std::array::from_fn(|index| key[11 + index * 8]),
            ..mask_all
        },
    ];
    let mut configurations = Vec::new();
    configurations
        .try_reserve_exact(2 * colors.len() * SELECTORS)
        .context("reserve BlurFilters configuration keys")?;
    let mut rows = [[[None; SELECTORS]; 3]; 3];
    for (pair_index, formats) in format_pairs.into_iter().enumerate() {
        for (color_index, color) in colors.into_iter().enumerate() {
            for (index, program) in selected.into_iter().enumerate() {
                let Some(program) = program else { continue };
                let slots = formats.map(|format| {
                    let key = Configuration {
                        program,
                        color,
                        depth: RETAIL_DEPTH_ONLY_DEFAULTS[6],
                        raster: RETAIL_RASTER_DEFAULTS[1],
                        primitive: 4,
                        format,
                    };
                    if let Some(slot) = configurations.iter().position(|old| *old == key) {
                        return slot;
                    }
                    let slot = configurations.len();
                    configurations.push(key);
                    slot
                });
                // ECX=0 and the override sentinel R8W=1FF give both
                // stock leaf slots the same configuration in this caller.
                rows[pair_index][color_index][index] = Some([slots[lane]; 2]);
            }
        }
    }
    Ok(BlurConfigurationSet {
        configurations,
        _rows: rows,
    })
}
