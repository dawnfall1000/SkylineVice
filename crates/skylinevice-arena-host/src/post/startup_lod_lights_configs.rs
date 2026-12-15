//! CPU recipe ownership for the LOD lights startup callback.

use super::startup_distant_objects::{DistantObjectsInputs, distant_objects_inputs};
use super::startup_lod_lights_effect::lod_lights_inputs;
use sv_core::startup_guard_log::effect_bridge_result;
use sv_frame::startup_scene_registry::SCENE_ATTACHMENTS;
use sv_vkcore::startup_fixed_state_presets::DepthOnlyState;
use sv_vkcore::startup_fixed_state_presets::RETAIL_DEPTH_ONLY_DEFAULTS;
use sv_vkcore::startup_fixed_state_presets::RETAIL_RASTER_DEFAULTS;
use sv_vkcore::startup_fixed_state_presets::RasterPreset;
use sv_effects::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use sv_effects::startup_effect_semantics::SemanticId;
use sv_vkcore::startup_vk_map_state_keys::{MapColorKey, MapDepthStencilKey};
use anyhow::{Context, Result, ensure};
use std::sync::{Arc, Mutex};

const LEGACY_LOD_EFFECT: usize = 0x0b5f_ab80;
static LEGACY_DISTANT_EFFECT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailDistantObjectsLegacyEffect") + 0x10000);
const DISTANT_EFFECT: &str = "DistantObjects";
const DISTANT_RASTER: [u8; 16] = [3, 3, 1, 0, 0, 0, 0, 0, 0, 0, 0x80, 0x3f, 1, 1, 0, 0];
const HORIZON_RASTER: [u8; 16] = [3, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 2];

#[derive(Clone, Copy)]
#[allow(dead_code)] // Read by the translated render consumers when activated.
struct GraphicsPass {
    vertex: StageId,
    fragment: StageId,
    ordinal: usize,
    record: [u8; 24],
}

fn graphics_pass(
    readiness: &EffectReadiness,
    effect_name: &str,
    selector: u8,
    variation: usize,
) -> Result<GraphicsPass> {
    let effect = readiness
        .effect(effect_name)
        .context("missing mounted graphics effect")?;
    let pass = effect
        .pass(usize::from(selector), variation)
        .context("missing mounted graphics pass")?;
    let PassStages::Graphics {
        vertex,
        fragment: Some(fragment),
        ..
    } = pass.stages
    else {
        anyhow::bail!("graphics recipe selected an incomplete stage pair");
    };
    let record: [u8; 24] = readiness.catalog().bytes()[pass.record.clone()]
        .try_into()
        .context("invalid graphics pass width")?;
    ensure!(
        record[2..6] == [0; 4] && record[10] & 15 == 0,
        "graphics pass requires extra state"
    );
    Ok(GraphicsPass {
        vertex,
        fragment,
        ordinal: pass.ordinal,
        record,
    })
}

#[allow(dead_code)] // Renderer publication remains scoped to the native CPU owner.
struct LodRecipe {
    destination: usize,
    pass: GraphicsPass,
    color: MapColorKey,
    depth: MapDepthStencilKey,
    raster: RasterPreset,
    color_formats: [u8; 3],
    depth_format: u8,
    topology: u8,
}

#[allow(dead_code)]
struct LodConfigurations {
    image: usize,
    readiness: Arc<EffectReadiness>,
    recipes: Vec<LodRecipe>,
    // 02C18040 -> 02C17FC0 appends format 0A to stream 0 with
    // no semantic or offset bits. 09E8DC64 gives a stride of 8 bytes.
    vertex_words: [u32; 1],
    vertex_stride: u32,
    stencil_color: MapColorKey,
}

static LOD: Mutex<Option<LodConfigurations>> = Mutex::new(None);

#[derive(Clone, Copy)]
#[allow(dead_code)]
enum DistantRaster {
    Default(RasterPreset),
    Registered([u8; 16]),
}

#[allow(dead_code)] // Retained for the guarded distant and horizon consumers.
struct DistantRecipe {
    destination: usize,
    pass: GraphicsPass,
    color: MapColorKey,
    depth: DepthOnlyState,
    raster: DistantRaster,
    color_format: Option<u8>,
    depth_format: u8,
    topology: u8,
}

struct DistantConfigurations {
    image: usize,
    inputs: Arc<DistantObjectsInputs>,
    _raster: [u8; 16],
    draws: Option<[DistantRecipe; 3]>,
    horizon: Option<[DistantRecipe; 2]>,
}

static DISTANT: Mutex<Option<DistantConfigurations>> = Mutex::new(None);

fn color_key(independent: bool, rows: &[[u8; 8]]) -> MapColorKey {
    let mut key = [0; 68];
    key[1] = u8::from(independent);
    for (index, row) in key[4..].chunks_exact_mut(8).enumerate() {
        row.copy_from_slice(rows.get(index).unwrap_or(&[0, 2, 1, 1, 2, 1, 1, 15]));
    }
    MapColorKey::from_engine_bytes(key)
}

fn lod_depth_keys() -> [MapDepthStencilKey; 3] {
    let mut key = [
        1, 0, 7, 1, 0x18, 0, 1, 1, 1, 3, 1, 1, 1, 3, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1,
    ];
    let first = MapDepthStencilKey::from_engine_bytes(key);
    key[3] = 0;
    let second = MapDepthStencilKey::from_engine_bytes(key);
    key[..6].copy_from_slice(&[0, 0, 2, 0, 0xff, 0xff]);
    key[9] = 8;
    key[13] = 8;
    [first, second, MapDepthStencilKey::from_engine_bytes(key)]
}

fn distant_pass(inputs: &DistantObjectsInputs, hash: u32) -> Result<GraphicsPass> {
    let selector = inputs
        .selector(hash)
        .context("missing DistantObjects selector")?;
    graphics_pass(&inputs.readiness, DISTANT_EFFECT, selector, 0)
}

/// 0 replays the original state block, 1 resumes at ELF 025327AB, 2 guards.
///
/// # Safety
/// The byte-checked hook at ELF 025322AA supplies the mapped title image
/// after the original or native LOD effect registration.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_lod_lights_configs(
    image: *const u8,
) -> u32 {
    effect_bridge_result("startup LOD lights configurations", || {
        ensure!(!image.is_null(), "missing guarded LOD lights image");
        if unsafe {
            image
                .add(LEGACY_LOD_EFFECT)
                .cast::<usize>()
                .read_unaligned()
        } != 0
        {
            return Ok(0);
        }
        let inputs = lod_lights_inputs(image.addr())?;
        let mut owner = LOD
            .lock()
            .ok()
            .context("LOD lights configuration lock poisoned")?;
        if let Some(old) = &*owner {
            if old.image == image.addr() && Arc::ptr_eq(&old.readiness, &inputs.readiness) {
                return Ok(1);
            }
            sv_core::startup_guard_log::observe_once("LOD lights configuration generation", 0, || {
                "LOD lights configurations requested under a new declaration; rebuilt".into()
            });
            *owner = None;
        }
        let effect = inputs
            .readiness
            .effect("lod_lights")
            .context("missing mounted lod_lights")?;
        if inputs.selectors != [0, 1, 2] || effect.ordinal != 121 || effect.passes.len() != 12 {
            // The recipes below resolve each pass through the live selectors.
            sv_core::startup_guard_log::observe_once("LOD lights mounted layout", effect.ordinal as u64, || {
                format!("lod_lights selectors {:?}, effect {}, {} passes (retail [0,1,2], 121, 12); recipes follow the live selectors",
                    inputs.selectors, effect.ordinal, effect.passes.len())
            });
        }
        let colors = [
            color_key(false, &[[1, 2, 2, 1, 2, 2, 1, 15]]),
            color_key(true, &[[1, 2, 2, 1, 2, 2, 1, 15]; 3]),
        ];
        let stencil_color = color_key(true, &[[1, 2, 2, 1, 2, 1, 1, 15], [1, 2, 6, 1, 2, 1, 1, 1]]);
        let depths = lod_depth_keys();
        let mut recipes = Vec::new();
        recipes
            .try_reserve_exact(16)
            .context("reserve LOD lights recipes")?;
        for variation in 0..4 {
            let rows = [
                (0, 0, 0, [0x0a, 0, 0], 0x14, 0x0b5e_ab90 + 16 * variation),
                (0, 0, 1, [0x0a, 0, 0], 0x14, 0x0b5e_ab98 + 16 * variation),
                (1, 1, 2, [0x0a; 3], 0, 0x0b5e_abd0 + 8 * variation),
                (2, 1, 2, [0x1a, 0, 0], 0, 0x0b5e_abf0 + 8 * variation),
            ];
            for (lane, color, depth, color_formats, depth_format, destination) in rows {
                let pass = graphics_pass(
                    &inputs.readiness,
                    "lod_lights",
                    inputs.selectors[lane],
                    variation,
                )?;
                recipes.push(LodRecipe {
                    destination,
                    pass,
                    color: colors[color],
                    depth: depths[depth],
                    raster: RETAIL_RASTER_DEFAULTS[0],
                    color_formats,
                    depth_format,
                    topology: 4,
                });
            }
        }
        eprintln!(
            "SkylineVice retained {} LOD lights CPU configurations",
            recipes.len()
        );
        *owner = Some(LodConfigurations {
            image: image.addr(),
            readiness: Arc::clone(&inputs.readiness),
            recipes,
            vertex_words: [0x500],
            vertex_stride: 8,
            stencil_color,
        });
        Ok(1)
    })
    .unwrap_or(2)
}

/// The retained horizon draw recipe at `destination` (`0x0B4234D0` / `0x0B4234D8`), for the
/// MV-15 prelude recorder (P9 `BindRenderConfigurationToContext(.., [0B4234D8], [0A9123B7], 0)`).
/// The guest cell stays cold natively; this is its CPU configuration.
pub(crate) struct HorizonDrawRecipe {
    pub readiness: Arc<EffectReadiness>,
    pub vertex: StageId,
    pub fragment: StageId,
    pub ordinal: usize,
    pub color: MapColorKey,
    pub depth: DepthOnlyState,
    /// The registered raster key; `None` = a default preset (the `0B4234D0` recipe).
    pub raster_key: Option<[u8; 16]>,
    pub color_format: Option<u8>,
    pub depth_format: u8,
    pub topology: u8,
}

pub(crate) fn horizon_recipe(image: usize, destination: usize) -> Result<HorizonDrawRecipe> {
    let slot = DISTANT.lock().ok().context("DistantObjects configuration lock poisoned")?;
    let owner = slot.as_ref().context("no retained DistantObjects configurations")?;
    ensure!(owner.image == image, "DistantObjects configurations belong to image {:#x}", owner.image);
    let recipe = owner
        .horizon
        .as_ref()
        .context("horizon light configurations not retained (02532EEF not reached natively)")?
        .iter()
        .find(|r| r.destination == destination)
        .with_context(|| format!("no retained horizon recipe for {destination:#x}"))?;
    Ok(HorizonDrawRecipe {
        readiness: Arc::clone(&owner.inputs.readiness),
        vertex: recipe.pass.vertex,
        fragment: recipe.pass.fragment,
        ordinal: recipe.pass.ordinal,
        color: recipe.color,
        depth: recipe.depth,
        raster_key: match recipe.raster {
            DistantRaster::Registered(key) => Some(key),
            DistantRaster::Default(_) => None,
        },
        color_format: recipe.color_format,
        depth_format: recipe.depth_format,
        topology: recipe.topology,
    })
}

/// 0 runs the original raster registration, 1 continues with resource lookup,
/// and 2 guards.
///
/// # Safety
/// Called only at the byte-checked ELF 0253351A hook following the mounted
/// DistantObjects declaration. The native rejoin supplies EDI=275AF488.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_distant_objects_raster(image: *const u8) -> u32 {
    effect_bridge_result("startup DistantObjects raster", || {
        ensure!(!image.is_null(), "missing DistantObjects image");
        if unsafe {
            image
                .add(*LEGACY_DISTANT_EFFECT)
                .cast::<usize>()
                .read_unaligned()
        } != 0
        {
            return Ok(0);
        }
        let inputs = distant_objects_inputs(image.addr())?;
        let mut slot = DISTANT
            .lock()
            .ok()
            .context("DistantObjects configuration lock poisoned")?;
        if slot.as_ref().is_some_and(|old| old.image != image.addr() || !Arc::ptr_eq(&old.inputs, &inputs)) {
            sv_core::startup_guard_log::observe_once("DistantObjects raster generation", 0, || {
                "DistantObjects raster registered under a new declaration; configurations rebuilt".into()
            });
            *slot = None;
        }
        if slot.is_none() {
            *slot = Some(DistantConfigurations {
                image: image.addr(),
                inputs,
                _raster: DISTANT_RASTER,
                draws: None,
                horizon: None,
            });
        }
        Ok(1)
    })
    .unwrap_or(2)
}

/// 0 runs the three stock draw recipes, 1 rejoins ELF 02533838, and 2 guards.
///
/// # Safety
/// The byte-checked hook at ELF 02533731 supplies the mapped title image,
/// after the original resource and CPU data producers.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_distant_objects_recipes(image: *const u8) -> u32 {
    effect_bridge_result("startup DistantObjects configurations", || {
        ensure!(!image.is_null(), "missing DistantObjects image");
        if unsafe {
            image
                .add(*LEGACY_DISTANT_EFFECT)
                .cast::<usize>()
                .read_unaligned()
        } != 0
        {
            return Ok(0);
        }
        let inputs = distant_objects_inputs(image.addr())?;
        // Stock +13 at 025337F0 reads the scene depth view from 0BF1A428.
        // Obtain the native producer's exact engine format from its live owner.
        let scene_format = {
            let owners = SCENE_ATTACHMENTS
                .lock()
                .ok()
                .context("scene attachment lock poisoned")?;
            owners[5]
                .as_ref()
                .context("missing native scene depth view")?
                .fields[7]
        };
        ensure!(scene_format == 0x14, "DistantObjects scene format changed");
        let mut slot = DISTANT
            .lock()
            .ok()
            .context("DistantObjects configuration lock poisoned")?;
        let owner = slot
            .as_mut()
            .context("missing earlier DistantObjects raster")?;
        if owner.image != image.addr() || !Arc::ptr_eq(&owner.inputs, &inputs) {
            sv_core::startup_guard_log::observe_once("DistantObjects recipe generation", 0, || {
                "DistantObjects recipes under a new declaration; configurations rebuilt".into()
            });
            owner.image = image.addr();
            owner.inputs = Arc::clone(&inputs);
            owner.draws = None;
            owner.horizon = None;
        }
        if owner.draws.is_some() {
            return Ok(1);
        }
        let additive = color_key(false, &[[1, 2, 2, 1, 2, 2, 1, 15]]);
        let raster = DistantRaster::Registered(owner._raster);
        owner.draws = Some([
            DistantRecipe {
                destination: 0x0b9a_4900,
                pass: distant_pass(&inputs, 0x2a45_447c)?,
                color: additive,
                depth: RETAIL_DEPTH_ONLY_DEFAULTS[3],
                raster,
                color_format: Some(0x0a),
                depth_format: 0x14,
                topology: 4,
            },
            DistantRecipe {
                destination: 0x0b9a_4910,
                pass: distant_pass(&inputs, 0x7df5_fea9)?,
                color: additive,
                depth: RETAIL_DEPTH_ONLY_DEFAULTS[3],
                raster,
                color_format: Some(0x0a),
                depth_format: 0x14,
                topology: 4,
            },
            DistantRecipe {
                destination: 0x0b9a_4908,
                pass: distant_pass(&inputs, 0xf8f8_5aa8)?,
                color: color_key(false, &[]),
                depth: RETAIL_DEPTH_ONLY_DEFAULTS[3],
                raster: DistantRaster::Default(RETAIL_RASTER_DEFAULTS[0]),
                color_format: None,
                depth_format: scene_format,
                topology: 4,
            },
        ]);
        eprintln!("SkylineVice retained three DistantObjects CPU configurations");
        Ok(1)
    })
    .unwrap_or(2)
}

/// 0 runs the original horizon state, 1 rejoins ELF 025330A6 with the
/// original memory compare reissued, and 2 guards.
///
/// # Safety
/// The byte-checked hook at ELF 02532EEF supplies the current mapped image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_distant_horizon_recipes(image: *mut u8) -> u32 {
    effect_bridge_result("startup horizon light configurations", || {
        ensure!(!image.is_null(), "missing horizon light image");
        if unsafe {
            image
                .add(*LEGACY_DISTANT_EFFECT)
                .cast::<usize>()
                .read_unaligned()
        } != 0
        {
            return Ok(0);
        }
        let inputs = distant_objects_inputs(image.addr())?;
        let mut slot = DISTANT
            .lock()
            .ok()
            .context("DistantObjects configuration lock poisoned")?;
        let owner = slot
            .as_mut()
            .context("missing DistantObjects state owner")?;
        if owner.image != image.addr() || !Arc::ptr_eq(&owner.inputs, &inputs) {
            sv_core::startup_guard_log::observe_once("horizon DistantObjects generation", 0, || {
                "horizon light configurations under a new DistantObjects declaration; configurations rebuilt".into()
            });
            owner.image = image.addr();
            owner.inputs = Arc::clone(&inputs);
            owner.draws = None;
            owner.horizon = None;
        }
        let draw = inputs
            .selector(0x75ea_a6fe)
            .context("missing horizon draw selector")?;
        let cull = inputs
            .selector(0xe572_4681)
            .context("missing horizon cull selector")?;
        if (draw, cull) != (5, 6) {
            sv_core::startup_guard_log::observe_once("horizon light selectors", u64::from(draw) << 8 | u64::from(cull), || {
                format!("horizon light selectors draw {draw}, cull {cull} (retail 5, 6); published as resolved")
            });
        }
        let semantic_hashes = [
            (0, 0x7a19_4e72),
            (0, 0x7047_0473),
            (0, 0x6592_029d),
            (1, 0xc7a2_0374),
            (1, 0x4083_c57a),
        ];
        let semantics = semantic_hashes.map(|(class, hash)| inputs.semantic(class, hash));
        if owner.horizon.is_none() {
            let pass = distant_pass(&inputs, 0x75ea_a6fe)?;
            let color = color_key(false, &[[1, 2, 2, 1, 2, 2, 1, 15]]);
            owner.horizon = Some(
                [
                    (
                        0x0b42_34d0,
                        DistantRaster::Default(RETAIL_RASTER_DEFAULTS[0]),
                    ),
                    (0x0b42_34d8, DistantRaster::Registered(HORIZON_RASTER)),
                ]
                .map(|(destination, raster)| DistantRecipe {
                    destination,
                    pass,
                    color,
                    depth: RETAIL_DEPTH_ONLY_DEFAULTS[3],
                    raster,
                    color_format: Some(0x0a),
                    depth_format: 0x14,
                    topology: 4,
                }),
            );
            eprintln!("SkylineVice retained two horizon light CPU configurations");
        }
        // These are scalar engine selector/semantic values. Legacy raster and
        // graphics handles stay cold until those draw paths are lowered.
        unsafe {
            image.add((sv_core::sym!("LodLightsConfigsSkylinevicePrepareDistantHorizonRecipesImageOperand1") + 0x10000)).write(draw);
            image.add((sv_core::sym!("LodLightsConfigsSkylinevicePrepareDistantHorizonRecipesImageOperand2") + 0x10000)).write(cull);
            for (index, id) in semantics.into_iter().enumerate() {
                image
                    .add(0x0b43_34e0 + index * 2)
                    .cast::<u16>()
                    .write_unaligned(id.map_or(0, SemanticId::value));
            }
        }
        Ok(1)
    })
    .unwrap_or(2)
}
