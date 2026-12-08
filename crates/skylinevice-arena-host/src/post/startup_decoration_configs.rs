//! Engine state and CPU recipes built after the decoration declarations.

use super::startup_blur_recipes::{BlurConfigurationSet, build_decoration_blur_configs};
use super::startup_decoration_effect::decoration_blend_inputs;
use crate::startup_post_services::full_effects;
use sv_core::startup_guard_log::effect_bridge_result;
use sv_vkcore::startup_fixed_state_presets::DepthOnlyState;
use sv_vkcore::startup_fixed_state_presets::RETAIL_DEPTH_ONLY_DEFAULTS;
use sv_vkcore::startup_fixed_state_presets::RETAIL_RASTER_DEFAULTS;
use sv_vkcore::startup_fixed_state_presets::StartupColorState;
use sv_effects::startup_effect_db::name_hash;
use sv_vkcore::startup_fixed_state_presets::RasterPreset;
use sv_effects::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use anyhow::{Context, Result, ensure};
use std::sync::{Arc, Mutex};

const LEGACY_BLEND: usize = 0x650;
static TECHNIQUE_ROW_COUNT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("g_RetailTechniqueGroupCount") + 0x10000);
static COMMON_ROW: std::sync::LazyLock<usize> =
    std::sync::LazyLock::new(|| ((sv_core::sym!("g_RetailTechniqueGroupRows") + 0x10000) as usize) + 2 * 0x50 + 8 * 4);
static DEFERRED_COUNT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PedEffectMetadataStockHasEffectImageOperand1") + 0x10000);
static DEFERRED_ROWS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PedEffectMetadataStockHasEffectImageOperand2") + 0x10000);
const DEFERRED_BASE: usize = 0x0e68_dac0;

#[derive(Clone, Copy)]
struct Program {
    vertex: StageId,
    fragment: StageId,
    pass: usize,
    record: [u8; 24],
}

#[allow(dead_code)] // Owned until stock discards this receiver's configuration table.
struct BlendRecipe {
    slot: usize,
    program: Program,
    color: StartupColorState,
    depth: DepthOnlyState,
    raster: RasterPreset,
    attachment: [u8; 9],
    topology: u8,
}

#[allow(dead_code)] // One stage row can pair with all 48 fixed-state rows.
struct DrawRecipe {
    program: Program,
    attachment: [u8; 9],
    topology: u8,
    fixed: [(StartupColorState, DepthOnlyState, RasterPreset); 48],
}

#[allow(dead_code)] // Keys are consumed by the separately guarded render paths.
struct DecorationConfigs {
    image: usize,
    receiver: usize,
    blend: Arc<EffectReadiness>,
    decoration: Arc<EffectReadiness>,
    _samplers: [[u8; 36]; 6],
    blend_recipes: Vec<BlendRecipe>,
    _stencils: [[u8; 24]; 6],
    draw: Option<DrawRecipe>,
    blur: BlurConfigurationSet,
}

static CONFIGS: Mutex<Vec<DecorationConfigs>> = Mutex::new(Vec::new());

fn sampler_keys() -> [[u8; 36]; 6] {
    // The automatic ID tag and float bias are zero. +8..+11 and the
    // authored LOD floats survive each of the six address-mode changes.
    let pairs = [[4, 4], [1, 4], [4, 1], [3, 3], [1, 3], [3, 1]];
    pairs.map(|axes| {
        let mut key = [0; 36];
        key[1..4].copy_from_slice(&[axes[0], axes[1], 1]);
        key[8..12].copy_from_slice(&[1, 1, 0x15, 0]);
        key[32..36].copy_from_slice(&12.0_f32.to_le_bytes());
        key
    })
}

fn stencil_keys() -> [[u8; 24]; 6] {
    std::array::from_fn(|index| {
        let mut key = [
            0, 0, 8, 1, 0xff, 1, 1, 1, 3, 8, 1, 1, 3, 8, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1,
        ];
        key[5] = 1 << index;
        key
    })
}

fn graphics_program(
    readiness: &EffectReadiness,
    effect_name: &str,
    technique: usize,
    variation: usize,
) -> Result<Program> {
    let effect = readiness
        .effect(effect_name)
        .context("missing mounted decoration effect")?;
    let pass = effect
        .pass(technique, variation)
        .context("missing mounted decoration pass")?;
    let PassStages::Graphics {
        vertex,
        fragment: Some(fragment),
        ..
    } = pass.stages
    else {
        anyhow::bail!("decoration pass has no complete graphics stage pair");
    };
    let record: [u8; 24] = readiness.catalog().bytes()[pass.record.clone()]
        .try_into()
        .context("invalid decoration pass width")?;
    ensure!(
        record[2..6] == [0; 4] && record[10] & 15 == 0,
        "decoration pass overrides state"
    );
    Ok(Program {
        vertex,
        fragment,
        pass: pass.ordinal,
        record,
    })
}

fn blend_recipes(blend: &EffectReadiness, attachment: [u8; 9]) -> Result<Vec<BlendRecipe>> {
    let mut recipes = Vec::new();
    recipes
        .try_reserve_exact(16)
        .context("reserve decoration blend recipes")?;
    // The stock inner loop chooses 0 and 2, the outer loop adds 1.
    // Four unrolled bodies select variation offsets 0, 8, 4 and 12.
    for base in [0, 2, 1, 3] {
        for variant in [0, 8, 4, 12] {
            let slot = base | variant;
            let program = graphics_program(blend, "decoration_blend", 0, slot)?;
            let mask = |bit| if slot & bit != 0 { 15 } else { 0 };
            recipes.push(BlendRecipe {
                slot,
                program,
                color: StartupColorState {
                    independent_targets: true,
                    blends: [None; 8],
                    masks: [15, mask(1), mask(2), mask(4), mask(8), 0, 0, 0],
                },
                depth: RETAIL_DEPTH_ONLY_DEFAULTS[6],
                raster: RETAIL_RASTER_DEFAULTS[1],
                attachment,
                topology: 4,
            });
        }
    }
    Ok(recipes)
}

fn decoration_draw(
    readiness: &EffectReadiness,
    common_hash: Option<u32>,
    attachment: [u8; 9],
    blend: &[BlendRecipe],
) -> Result<Option<DrawRecipe>> {
    let effect = readiness
        .effect("decoration")
        .context("missing mounted decoration")?;
    ensure!(
        effect.ordinal == 36 && effect.techniques.len() == 1,
        "decoration declaration changed"
    );
    let source = readiness.catalog();
    let raw = source
        .effect("decoration")
        .context("missing raw decoration declaration")?;
    let parameters = &source.bytes()[raw.parameters.clone()];
    let header = parameters
        .get(..24)
        .context("missing decoration parameter header")?;
    let tags = 8 + usize::from(u16::from_le_bytes(header[22..24].try_into()?));
    let tags_end = tags + 8 * usize::from(header[11]);
    for tag in parameters
        .get(tags..tags_end)
        .context("invalid decoration parameter tags")?
        .chunks_exact(8)
    {
        let word = u32::from_le_bytes(tag[..4].try_into()?);
        ensure!(
            word != 0xd484_34b8,
            "decoration selects additional stage-row state"
        );
    }

    // Stock full linking fills effect+8+20*row with a hash-to-index table.
    // 0252A660 reads +0x38, which is row 2, column 8. An absent hash
    // retains FF and the stock stage vector stays empty.
    let Some(technique) = effect
        .techniques
        .iter()
        .find(|row| common_hash == Some(name_hash(&source.bytes()[row.name.clone()])))
    else {
        return Ok(None);
    };
    ensure!(
        technique.passes.len() == 1,
        "decoration common row has additional variations"
    );
    let program = graphics_program(readiness, "decoration", technique.ordinal, 0)?;
    let mut fixed = [(
        StartupColorState {
            independent_targets: false,
            blends: [None; 8],
            masks: [15; 8],
        },
        RETAIL_DEPTH_ONLY_DEFAULTS[0],
        RETAIL_RASTER_DEFAULTS[1],
    ); 48];
    for recipe in blend {
        fixed[recipe.slot] = (recipe.color, recipe.depth, recipe.raster);
    }
    Ok(Some(DrawRecipe {
        program,
        attachment,
        topology: 4,
        fixed,
    }))
}

/// 0 replays the original state calls, 1 resumes at ELF 0394DBB3, 2 guards.
///
/// # Safety
/// The byte-checked hook at ELF 0394DB16 supplies the pinned image and the
/// constructor's 0x6A0 receiver. The original effect, resource and format stores
/// precede this cut. The stock deferred-provider table is read under its lock
/// by the calling thunk, which passes whether any active record would run.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_decoration_configs(
    image: *const u8,
    receiver: *const u8,
    active_deferred_providers: u32,
) -> u32 {
    effect_bridge_result("startup decoration configurations", || {
        ensure!(!image.is_null() && !receiver.is_null(), "missing decoration receiver");
        if unsafe { receiver.add(LEGACY_BLEND).cast::<usize>().read_unaligned() } != 0 {
            return Ok(0);
        }
        if active_deferred_providers != 0 {
            sv_core::startup_guard_log::observe_once("decoration live deferred UV provider", u64::from(active_deferred_providers), || {
                "decoration configurations prepared while a deferred UV provider is live; stock callbacks continue".into()
            });
        }
        let input = decoration_blend_inputs(image.addr(), receiver.addr())?;
        // The blend recipes below hard-code technique 0 for selectors 0..2.
        ensure!(input.selectors == [0, 1, 2], "decoration selectors changed");
        let attachment: [u8; 9] = unsafe { receiver.add(0xd0).cast::<[u8; 9]>().read_unaligned() };
        if attachment[..5] != [0x1d, 0x1c, 0x1c, 0x1c, 0x1c] {
            // The recipes carry the live attachment formats.
            sv_core::startup_guard_log::observe_once("decoration attachment formats", u64::from_le_bytes(attachment[..8].try_into().unwrap_or([0; 8])), || {
                format!("decoration attachments {attachment:02x?} (retail 1d 1c 1c 1c 1c); recipes use the live formats")
            });
        }
        let read_u32 = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
        let common_hash = (read_u32((*TECHNIQUE_ROW_COUNT)) > 2).then(|| read_u32(*COMMON_ROW));

        let mut active = CONFIGS.lock().ok().context("decoration configuration lock poisoned")?;
        if let Some(index) = active.iter().position(|old| old.receiver == receiver.addr()) {
            let old = &active[index];
            if old.image == image.addr() && Arc::ptr_eq(&old.blend, &input.readiness) {
                return Ok(1);
            }
            sv_core::startup_guard_log::observe_once("decoration configuration generation", receiver.addr() as u64, || {
                "decoration configurations re-requested under a new blend generation; rebuilt".into()
            });
            active.swap_remove(index);
        }
        let blend_recipes = blend_recipes(&input.readiness, attachment)?;
        let decoration = full_effects()?.prepare_effect("decoration")?;
        let draw = decoration_draw(&decoration, common_hash, attachment, &blend_recipes)?;
        let blur = build_decoration_blur_configs(attachment[0])?;
        eprintln!(
            "SkylineVice retained six decoration samplers, {} blend configurations, six stencil states, common row {:?}, {} BlurFilters configurations",
            blend_recipes.len(), draw.as_ref().map(|key| key.program.pass), blur.configuration_count()
        );
        active.try_reserve(1).context("reserve decoration configuration owner")?;
        active.push(DecorationConfigs {
            image: image.addr(),
            receiver: receiver.addr(),
            blend: input.readiness,
            decoration,
            _samplers: sampler_keys(),
            blend_recipes,
            _stencils: stencil_keys(),
            draw,
            blur,
        });
        Ok(1)
    })
    .unwrap_or(2)
}

/// Read only from the original deferred-provider mutex critical section.
/// 0 means no callbacks can reach a live effect and 1 means they can.
///
/// # Safety
/// The image is the pinned retail PE and its original table lock is held.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_decoration_deferred_providers(image: *const u8) -> u32 {
    effect_bridge_result("decoration provider traversal", || {
        ensure!(!image.is_null(), "missing decoration image");
        let base = unsafe { image.add(DEFERRED_BASE).cast::<usize>().read_unaligned() };
        let count = unsafe { image.add((*DEFERRED_COUNT)).cast::<u32>().read_unaligned() };
        if base == 0 || count == 0 {
            return Ok(0);
        }
        let rows = unsafe {
            image
                .add((*DEFERRED_ROWS))
                .cast::<*const [u32; 2]>()
                .read_unaligned()
        };
        ensure!(
            !rows.is_null() && count <= 0x1_0000,
            "invalid decoration provider table"
        );
        let rows = unsafe { std::slice::from_raw_parts(rows, count as usize) };
        Ok(u32::from(
            rows.iter().any(|entry| entry[0] != 0 && entry[1] != 0),
        ))
    })
    .unwrap_or(1)
}

/// Retire the typed state with this exact decoration owner generation.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_decoration_configs(
    image: usize,
    receiver: usize,
) -> bool {
    effect_bridge_result("retire decoration configurations", || {
        let mut active = CONFIGS
            .lock()
            .ok()
            .context("decoration configuration lock poisoned")?;
        if let Some(index) = active.iter().position(|old| old.receiver == receiver) {
            let _ = image;
            active.swap_remove(index);
        }
        Ok(())
    })
    .is_some()
}
