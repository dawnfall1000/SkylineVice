//! Row 179's LocalExposure declarations, at ELF 0x062B0DC8 and 0x062B0DCD.

use super::startup_blur_effect::blur_recipe_inputs;
use super::startup_blur_recipes::{BlurConfigurationSet, build_configurations};
use sv_core::startup_guard_log::effect_bridge_result;
use sv_vkcore::startup_fixed_state_presets::DepthOnlyState;
use sv_vkcore::startup_fixed_state_presets::RETAIL_DEPTH_ONLY_DEFAULTS;
use sv_vkcore::startup_fixed_state_presets::RETAIL_RASTER_DEFAULTS;
use sv_vkcore::startup_fixed_state_presets::StartupColorState;
use sv_vkcore::startup_fixed_state_presets::RasterPreset;
use crate::startup_post_services::full_effects;
use sv_effects::startup_effect_db::name_hash;
use sv_effects::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use sv_effects::startup_effect_semantics::SemanticId;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::{Arc, Mutex};

const EFFECT: &str = "LocalExposure";
const BASE_LOG_LUMINANCE: u32 = 0x9c7f_5bb2;
const INPUT_TEXTURE: u32 = 0x3f59_fd49;

struct LocalExposure {
    readiness: Arc<EffectReadiness>,
    ordinal: usize,
    selector: u8,
    stages: [StageId; 2],
    input: SemanticId,
    ready: bool,
    configurations: Option<Configurations>,
}

// CPU recipe inputs at 0x025245DB..0x025246B1. Pipeline creation and
// sampler/attachment bindings belong to the selected graphics producer.
const LUMINANCE_FORMAT: vk::Format = vk::Format::R16_SFLOAT;
static BLUR_OWNER: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailBlurFiltersOwner") + 0x10000);
static LEGACY_EFFECT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("LocalExposureLegacyEffect") + 0x10000);
static LEGACY_PRIMARY_CONFIGURATION: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("LocalExposureLegacyPrimaryConfiguration") + 0x10000
    });
static FORMAT_LANE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("DisplayDirectColorMode") + 0x10000);

#[derive(Debug)]
struct LuminanceConfiguration {
    stages: [StageId; 2],
    pass: [u8; 24],
    color: StartupColorState,
    depth: DepthOnlyState,
    raster: RasterPreset,
    primitive: u8,
    format: vk::Format,
}

struct Configurations {
    image: usize,
    blur_receiver: usize,
    primary: Option<LuminanceConfiguration>,
    blur: BlurConfigurationSet,
}

static OWNER: Mutex<Option<LocalExposure>> = Mutex::new(None);

pub(crate) fn luminance_stages(image: usize) -> Result<[StageId; 2]> {
    let owner = OWNER.lock().ok().context("LocalExposure lock poisoned")?;
    let config = owner.as_ref().and_then(|o| o.configurations.as_ref())
        .context("LocalExposure has no retained configuration")?;
    ensure!(config.image == image, "LocalExposure title image changed");
    let primary = config.primary.as_ref().context("LocalExposure phase has no luminance pass")?;
    Ok(primary.stages)
}

fn register() -> Result<u32> {
    let full = full_effects()?;
    if !full.contains_effect(EFFECT) {
        return Ok(0);
    }
    let readiness = full.prepare_effect(EFFECT)?;
    let mut slot = OWNER
        .lock()
        .ok()
        .context("LocalExposure owner lock poisoned")?;
    if slot
        .as_ref()
        .is_some_and(|previous| !std::ptr::eq(readiness.catalog(), previous.readiness.catalog()))
    {
        sv_core::startup_guard_log::observe_once("LocalExposure catalog generation", 0, || {
            "LocalExposure registered under a new catalog before retirement; native owner rebuilt".into()
        });
        *slot = None;
    }
    if let Some(previous) = slot.as_mut() {
        // Stock 0x029947B0 reenters in phase 3; its required-entry inserts
        // check for phase 1 and leave the previous declaration alone.
        previous.ready = false;
        return Ok(3);
    }

    let effect = readiness
        .effect(EFFECT)
        .context("missing LocalExposure declaration")?;
    let technique = effect
        .techniques
        .iter()
        .find(|technique| {
            technique.ordinal < 0xff
                && name_hash(&readiness.catalog().bytes()[technique.name.clone()])
                    == BASE_LOG_LUMINANCE
        })
        .context("missing required LocalExposure luminance technique")?;
    ensure!(
        technique.passes.len() == 1,
        "unexpected LocalExposure pass count"
    );
    let pass = effect
        .pass(technique.ordinal, 0)
        .context("missing LocalExposure pass")?;
    let PassStages::Graphics {
        vertex,
        fragment: Some(fragment),
        ..
    } = &pass.stages
    else {
        anyhow::bail!("LocalExposure luminance requires vertex and fragment stages");
    };
    let input = full
        .semantics()
        .lookup(0, INPUT_TEXTURE)
        .filter(|input| input.value() != 0)
        .context("missing required LocalExposure input texture semantic")?;
    let registration = LocalExposure {
        ordinal: effect.ordinal,
        selector: technique.ordinal as u8,
        stages: [*vertex, *fragment],
        input,
        readiness,
        ready: true,
        configurations: None,
    };
    eprintln!(
        "SkylineVice declared LocalExposure effect {}, technique {}, graphics stages {:?}, input semantic {:04x}",
        registration.ordinal,
        registration.selector,
        registration.stages,
        registration.input.value(),
    );
    *slot = Some(registration);
    Ok(1)
}

/// 0 retains the original mounted-miss path, 1 declares the cold native
/// owner, 2 stops at the failed prerequisite, and 3 reports phase-3 reentry.
/// The latter invalidates admission of the previous phase-2 selector.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_prepare_startup_local_exposure() -> u32 {
    effect_bridge_result("startup LocalExposure registration", register).unwrap_or(2)
}

/// 0 runs the stock configuration call, 1 rejoins at ELF 0x062B0DD2, and 2
/// diagnoses a native prerequisite failure. Phase 3 keeps the BlurFilters
/// configurations but does not select the phase-2 luminance technique.
///
/// # Safety
/// The byte-checked hook at ELF 0x062B0DCD supplies the mapped retail PE base.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_configure_startup_local_exposure(
    image: *const u8,
) -> u32 {
    effect_bridge_result("startup LocalExposure configurations", || {
        let mut slot = OWNER.lock().ok().context("LocalExposure owner lock poisoned")?;
        let Some(owner) = slot.as_mut() else { return Ok(0) };
        ensure!(!image.is_null(), "missing LocalExposure PE image");
        let read = |rva| unsafe { image.add(rva).cast::<usize>().read_unaligned() };
        if read(*LEGACY_EFFECT) != 0 || read(*LEGACY_PRIMARY_CONFIGURATION) != 0 {
            sv_core::startup_guard_log::observe_once("LocalExposure legacy configurations", read(*LEGACY_EFFECT) as u64, || {
                format!("LocalExposure legacy effect {:#x} / primary configuration {:#x} present; native configurations prepared",
                    read(*LEGACY_EFFECT), read(*LEGACY_PRIMARY_CONFIGURATION))
            });
        }
        let blur_inputs = blur_recipe_inputs()?;
        if read(*BLUR_OWNER) != blur_inputs.receiver
            || !std::ptr::eq(blur_inputs.readiness.catalog(), owner.readiness.catalog())
        {
            sv_core::startup_guard_log::observe_once("LocalExposure BlurFilters owner", read(*BLUR_OWNER) as u64, || {
                format!("LocalExposure BlurFilters global {:#x}, native BlurFilters receiver {:#x}; configurations from the native declaration",
                    read(*BLUR_OWNER), blur_inputs.receiver)
            });
        }
        // A repeated configuration call replaces the previous set below.
        let lane = usize::from(unsafe { image.add(*FORMAT_LANE).read() });
        ensure!(lane < 2, "unsupported LocalExposure format lane");

        // 025245F1 selects the named technique only during phase 2. Phase 3
        // passes selector FF. The mounted effect has no entry for that selector.
        let primary = if owner.ready {
            let pass = owner.readiness.effect(EFFECT)
                .and_then(|effect| effect.pass(usize::from(owner.selector), 0))
                .context("missing mounted luminance configuration pass")?;
            let record: [u8; 24] = owner.readiness.catalog().bytes()[pass.record.clone()]
                .try_into().context("invalid luminance pass width")?;
            ensure!(record[2..6] == [0; 4] && record[10] & 15 == 0,
                "luminance pass requires extra stage or state overrides");
            Some(LuminanceConfiguration {
                stages: owner.stages,
                pass: record,
                color: StartupColorState { independent_targets: false, blends: [None; 8], masks: [15; 8] },
                depth: RETAIL_DEPTH_ONLY_DEFAULTS[6],
                raster: RETAIL_RASTER_DEFAULTS[1],
                primitive: 4,
                format: LUMINANCE_FORMAT,
            })
        } else {
            None
        };
        // 025246B1 passes three format pairs of {36,36}, with ECX=0 and
        // R8W=1FF. Both leaf slots take the same resolved CPU configuration.
        let blur = build_configurations(&blur_inputs, [[0x36; 2]; 3], lane)?;
        let configurations = Configurations {
            image: image.addr(),
            blur_receiver: blur_inputs.receiver,
            primary,
            blur,
        };
        if let Some(primary) = &configurations.primary {
            eprintln!("SkylineVice retained LocalExposure luminance configuration: stages {:?}, pass {:02x?}, color {:?}, depth {:?}, raster {:?}, primitive {}, format {:?}",
                primary.stages, primary.pass, primary.color, primary.depth, primary.raster, primary.primitive, primary.format);
        }
        eprintln!("SkylineVice retained {} LocalExposure BlurFilters configurations, lane {lane}, phase {}",
            configurations.blur.configuration_count(), if owner.ready { 2 } else { 3 });
        owner.configurations = Some(configurations);
        Ok(1)
    }).unwrap_or(2)
}

/// Run at the engine registration teardown after consumers have retired.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_local_exposure() -> bool {
    effect_bridge_result("startup LocalExposure retirement", || {
        let mut slot = OWNER
            .lock()
            .ok()
            .context("LocalExposure owner lock poisoned")?;
        *slot = None;
        Ok(true)
    })
    .unwrap_or(false)
}

/// The native registration keeps legacy effect and declaration pointers cold.
/// Any later selected legacy reader must trap before reading either pointer.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_startup_local_exposure_owns_declaration() -> u32 {
    OWNER.lock().map_or(2, |slot| {
        slot.as_ref()
            .map_or(0, |owner| if owner.ready { 1 } else { 3 })
    })
}
