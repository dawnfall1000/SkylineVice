//! CPU state warmup at the two siblings of the LUT bake producer.

use super::startup_postfx_lut::postfx_lut_inputs;
use sv_core::startup_guard_log::effect_bridge_result;
use sv_vkcore::startup_fixed_state_presets::BlendPreset;
use sv_vkcore::startup_fixed_state_presets::DepthOnlyState;
use sv_vkcore::startup_fixed_state_presets::RETAIL_DEPTH_ONLY_DEFAULTS;
use sv_vkcore::startup_fixed_state_presets::RETAIL_RASTER_DEFAULTS;
use sv_vkcore::startup_fixed_state_presets::StartupSamplerAndBlend;
use sv_vkcore::startup_fixed_state_presets::RasterPreset;
use sv_effects::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use anyhow::{Context, Result, ensure};
use std::sync::{Arc, Mutex};

const LEGACY_EFFECT: usize = 0x98b0;
const COLOR_SLOTS: [usize; 10] = [
    0x989a, 0x989c, 0x989e, 0x98a0, 0x98a2, 0x98a4, 0x98a6, 0x98a8, 0x98aa, 0x98ac,
];
const GRAPHICS_SELECTORS: [u8; 10] = [0, 1, 2, 5, 6, 7, 3, 4, 8, 9];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Depth {
    Default(DepthOnlyState),
    // The recipe stores this selector. The stock hash still uses the
    // disabled preset for these color-only tuples (byte +0x1F is zero).
    MountedIndex(u16),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Color {
    MaskAll,
    MountedIndex(u16),
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct GraphicsKey {
    vertex: StageId,
    fragment: StageId,
    pass: usize,
    record: [u8; 24],
    depth: Depth,
    color: Color,
    raster: RasterPreset,
    topology: u8,
    attachment_format: u8,
}

// Each graphics slot is the first pass of its technique. The mounted rows
// have distinct pass identities and fragment programs, so ten non-null slots
// represent ten distinct configuration keys.
#[derive(PartialEq, Eq)]
struct GraphicsConfigs([Option<GraphicsKey>; 10]);

#[allow(dead_code)] // Retained for the original color/recipe consumers.
struct ColorConfigs {
    // +9898 is the previously initialized default blend from 0E392A5C.
    initial_blend: BlendPreset,
    interned: [[u8; 68]; 8],
    slots: [(usize, usize); 10],
}

struct Publication {
    image: usize,
    receiver: usize,
    readiness: Arc<EffectReadiness>,
    colors: ColorConfigs,
    graphics: Option<GraphicsConfigs>,
}

static CONFIGS: Mutex<Option<Publication>> = Mutex::new(None);

fn color_configs() -> ColorConfigs {
    // Stock 03BEF178 and 03BEF181 load the common and first-target words.
    let disabled = [0, 2, 1, 1, 2, 1, 1, 15];
    let mut recipe = [0; 68];
    for row in recipe[4..].chunks_exact_mut(8) {
        row.copy_from_slice(&disabled);
    }
    recipe[4..12].copy_from_slice(&[1, 2, 2, 4, 2, 2, 4, 1]);
    let interned = std::array::from_fn(|index| {
        let mut key = recipe;
        if index >= 4 {
            key[7] = 5;
            key[10] = 5;
        }
        key[11] = 1 << (index % 4);
        key
    });
    // 03BEF212 copies the first two IDs before the next four calls.
    let indices = [0, 1, 2, 3, 0, 1, 4, 5, 6, 7];
    ColorConfigs {
        initial_blend: StartupSamplerAndBlend::new().blends[4],
        interned,
        slots: std::array::from_fn(|i| (COLOR_SLOTS[i], indices[i])),
    }
}

fn graphics_configs(
    readiness: &EffectReadiness,
    selectors: [u8; 10],
    attachment_format: u8,
) -> Result<GraphicsConfigs> {
    let effect = readiness
        .effect("postfx_lut")
        .context("missing mounted LUT effect")?;
    if effect.ordinal != 224 || effect.techniques.len() != 25 || effect.passes.len() != 30 || selectors != GRAPHICS_SELECTORS {
        // The keys below resolve every slot through the live selectors.
        sv_core::startup_guard_log::observe_once("LUT graphics catalog layout", effect.ordinal as u64, || {
            format!("postfx_lut effect {} ({} techniques, {} passes), selectors {selectors:?}; keys follow the live selectors",
                effect.ordinal, effect.techniques.len(), effect.passes.len())
        });
    }
    let mut configurations = [None; 10];
    for (slot, (selector, key)) in selectors.into_iter().zip(&mut configurations).enumerate() {
        let pass = effect
            .pass(usize::from(selector), 0)
            .context("missing first LUT graphics pass")?;
        let PassStages::Graphics {
            vertex, fragment, ..
        } = pass.stages
        else {
            anyhow::bail!("LUT graphics slot {slot} selected a non-graphics pass");
        };
        // Stock leaves the caller's slot null when there is no fragment.
        let Some(fragment) = fragment else { continue };
        let record: [u8; 24] = readiness.catalog().bytes()[pass.record.clone()]
            .try_into()
            .context("invalid LUT pass record size")?;
        let flags = record[0x0a];
        ensure!(
            flags & 9 == 0,
            "LUT graphics slot {slot} has an unported state override"
        );
        let depth = if flags & 2 == 0 {
            Depth::Default(RETAIL_DEPTH_ONLY_DEFAULTS[6])
        } else {
            Depth::MountedIndex(u16::from(record[7]) | (u16::from(flags & 0x40) << 2))
        };
        let color = if flags & 4 == 0 {
            Color::MaskAll
        } else {
            Color::MountedIndex(u16::from(record[8]) | (u16::from(flags & 0x80) << 1))
        };
        *key = Some(GraphicsKey {
            vertex,
            fragment,
            pass: pass.ordinal,
            record,
            depth,
            color,
            raster: RETAIL_RASTER_DEFAULTS[1],
            topology: 4,
            attachment_format,
        });
    }
    Ok(GraphicsConfigs(configurations))
}

/// 0 replays the stock call, 1 rejoins after color publication, 2 guards.
///
/// # Safety
/// The byte-checked hook at ELF 0274E694 supplies the current image and
/// receiver after the effect lookup.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_postfx_lut_colors(
    image: *const u8,
    receiver: *const u8,
) -> u32 {
    effect_bridge_result("startup LUT color configurations", || {
        ensure!(
            !image.is_null() && !receiver.is_null(),
            "missing LUT color owner"
        );
        if unsafe { receiver.add(LEGACY_EFFECT).cast::<usize>().read_unaligned() } != 0 {
            return Ok(0);
        }
        let input = postfx_lut_inputs(image.addr(), receiver.addr())?;
        let mut slot = CONFIGS
            .lock()
            .ok()
            .context("LUT configuration lock poisoned")?;
        if let Some(old) = &*slot {
            if old.image == image.addr()
                && old.receiver == receiver.addr()
                && Arc::ptr_eq(&old.readiness, &input.readiness)
            {
                return Ok(1);
            }
            sv_core::startup_guard_log::observe_once("LUT color configuration generation", receiver.addr() as u64, || {
                format!("LUT color configurations for {receiver:p} under a new owner or generation; rebuilt")
            });
        }
        let colors = color_configs();
        eprintln!(
            "SkylineVice interned {} postfx_lut CPU color configurations",
            colors.interned.len()
        );
        *slot = Some(Publication {
            image: image.addr(),
            receiver: receiver.addr(),
            readiness: input.readiness,
            colors,
            graphics: None,
        });
        Ok(1)
    })
    .unwrap_or(2)
}

/// 0 replays the stock call, 1 rejoins after graphics publication, 2 guards.
///
/// # Safety
/// The byte-checked hook at ELF 0274E6A4 supplies the same receiver and the
/// verified first cube's engine format, or 0x100 if there is no attachment.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_postfx_lut_graphics(
    image: *const u8,
    receiver: *const u8,
    attachment_format: u32,
) -> u32 {
    effect_bridge_result("startup LUT graphics configurations", || {
        ensure!(!image.is_null() && !receiver.is_null(), "missing LUT graphics owner");
        if unsafe { receiver.add(LEGACY_EFFECT).cast::<usize>().read_unaligned() } != 0 {
            return Ok(0);
        }
        ensure!(attachment_format == 0x0a, "missing or unexpected LUT cube format {attachment_format:#x}");
        let input = postfx_lut_inputs(image.addr(), receiver.addr())?;
        let mut slot = CONFIGS.lock().ok().context("LUT configuration lock poisoned")?;
        let publication = slot.as_mut().context("missing earlier LUT color publication")?;
        if publication.image != image.addr() || publication.receiver != receiver.addr()
            || !Arc::ptr_eq(&publication.readiness, &input.readiness)
        {
            sv_core::startup_guard_log::observe_once("LUT graphics configuration generation", receiver.addr() as u64, || {
                format!("LUT graphics configurations for {receiver:p} under a new owner or generation; rebuilt")
            });
            publication.image = image.addr();
            publication.receiver = receiver.addr();
            publication.readiness = Arc::clone(&input.readiness);
            publication.graphics = None;
        }
        let selectors =
            std::array::from_fn(|index| input.selector(0x98b8 + index).unwrap_or(u8::MAX));
        let configs = graphics_configs(&publication.readiness, selectors, attachment_format as u8)?;
        if let Some(old) = &publication.graphics {
            if *old == configs {
                return Ok(1);
            }
            sv_core::startup_guard_log::observe_once("LUT graphics configurations changed", 0, || {
                "LUT graphics configurations differ from the retained set; replaced".into()
            });
        }
        eprintln!(
            "SkylineVice retained {} LUT color keys and {} postfx_lut CPU graphics configurations, attachment 0x0A",
            publication.colors.interned.len(),
            configs.0.iter().flatten().count()
        );
        publication.graphics = Some(configs);
        Ok(1)
    })
    .unwrap_or(2)
}

/// Detach the configurations before the registered title receiver is freed.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_postfx_lut_configs(
    image: usize,
    receiver: usize,
) -> bool {
    effect_bridge_result("retire LUT configurations", || {
        let mut slot = CONFIGS
            .lock()
            .ok()
            .context("LUT configuration lock poisoned")?;
        if let Some(old) = &*slot {
            if old.receiver != receiver {
                let native = old.receiver;
                sv_core::startup_guard_log::observe_once("LUT configurations retire of another receiver", receiver as u64, || {
                    format!("LUT receiver {receiver:#x} freed, native configurations belong to {native:#x}; kept")
                });
                let _ = image;
                return Ok(());
            }
            *slot = None;
        }
        Ok(())
    })
    .is_some()
}
