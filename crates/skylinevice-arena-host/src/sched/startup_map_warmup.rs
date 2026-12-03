//! CPU render-configuration warmup after the original map stream request.

use crate::startup_archive_mount::ARCHIVE_STARTUP;
use crate::startup_default_tail::RecipeRegistration;
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_fixed_state_presets::BlendPreset;
use crate::startup_fixed_state_presets::DepthOnlyState;
use crate::startup_fixed_state_presets::RETAIL_DEPTH_ONLY_DEFAULTS;
use crate::startup_fixed_state_presets::RETAIL_RASTER_DEFAULTS;
use crate::startup_fixed_state_presets::RETAIL_STENCIL_DEFAULTS;
use crate::startup_fixed_state_presets::StartupSamplerAndBlend;
use crate::startup_fixed_state_presets::StencilPreset;
use crate::startup_fixed_state_presets::RasterPreset;
use crate::startup_output::startup_full_effect_mount::full_effects;
use super::{startup_map_warmup_selection::prepare_hd_buildings, startup_map_warmup_selection::select_technique_row};
use crate::startup_default_clear::{ClearRecipe, DefaultClearRecipes};
use crate::startup_effect_readiness::{EffectReadiness, PassStages, SideSource, StageId};
use crate::startup_map_effects::{MapEffect, map_effect};
use crate::startup_map_states::{MapColorKey, MapDepthStencilKey, MapStates, map_states};
use anyhow::{Context, Result, ensure};
use std::ops::Range;
use std::sync::{Arc, Mutex};

const LEGACY_EFFECTS: [usize; 3] = [0x0af1_9b58, 0x0af1_9b60, 0x0af1_9b68];
const MAP_READY: usize = 0x0af1_9d30;
const DEFAULT_VERTEX: u32 = 0x0e7b_b878;
const DEFAULT_VERTEX_WORDS: &[u32] = &[0x0000_0300, 0x6001_8e06, 0x7002_0807];
const MESH_PRIMITIVES: u32 = 0x000b_00b0;

#[path = "startup_map_fow.rs"]
mod startup_map_fow;
#[path = "startup_map_diagnostic_warmup.rs"]
mod startup_map_diagnostic_warmup;
#[path = "../ui/startup_claim_uimap_warmup.rs"]
mod startup_claim_uimap_warmup;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Color {
    Map(MapColorKey),
    Mask(u8),
    Blend(BlendPreset),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Depth {
    Map(MapDepthStencilKey),
    Only(DepthOnlyState),
    Stencil(StencilPreset),
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct FixedState {
    color: Color,
    depth: Depth,
    raster: RasterPreset,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Attachments([u8; 10]);

const fn attachments(first: u8, second: u8, depth: u8) -> Attachments {
    Attachments([first, second, 0, 0, 0, 0, 0, 0, depth, 0])
}

const FOG: Attachments = attachments(0x57, 0, 0);
const FOG_DEPTH: Attachments = attachments(0x57, 0, 0x14);
const FOG_DUAL_DEPTH: Attachments = attachments(0x57, 0x57, 0x14);

#[derive(Clone, PartialEq, Eq)]
enum Side {
    Inline(Range<usize>),
    Shared(u32),
}

#[derive(PartialEq, Eq)]
enum Program {
    Effect {
        vertex: StageId,
        fragment: Option<StageId>,
        sides: [Option<Side>; 4],
    },
    Clear(ClearRecipe),
}

#[derive(PartialEq, Eq)]
enum VertexDeclaration {
    Explicit(usize),
    Reflected { words: [u32; 52], count: usize },
}

#[derive(PartialEq, Eq)]
struct GraphicsRecipe {
    program: usize,
    declaration: Option<usize>,
    primitive: u8,
    attachments: Attachments,
    fixed: FixedState,
}

#[derive(Default)]
struct MapWarmupCache {
    programs: Vec<Program>,
    declarations: Vec<VertexDeclaration>,
    recipes: Vec<GraphicsRecipe>,
}

fn intern<T: Eq>(cache: &mut Vec<T>, key: T) -> Result<usize> {
    if let Some(slot) = cache.iter().position(|old| *old == key) {
        return Ok(slot);
    }
    cache
        .try_reserve(1)
        .context("allocate map configuration cache")?;
    let slot = cache.len();
    cache.push(key);
    Ok(slot)
}

struct MapWarmup {
    image: usize,
    states: Arc<MapStates>,
    _effects: [Arc<EffectReadiness>; 4],
    _cache: MapWarmupCache,
}

static WARMUP: Mutex<Option<MapWarmup>> = Mutex::new(None);

/// 0 replays the console path, 1 rejoins at ELF 0363E0C4, 2 diagnoses
/// a rejected native input, and 3 raises the original HD-effect miss.
///
/// # Safety
/// Only the byte-checked hook at ELF 0363D1F5 may pass the mapped retail image.
/// The original stream-reference producer must have returned to that site.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_map_warmup(image: *const u8) -> u32 {
    effect_bridge_result("startup map warmup", || {
        ensure!(!image.is_null(), "missing guarded map image");
        if LEGACY_EFFECTS.into_iter().any(|rva| unsafe {
            image.add(rva).cast::<usize>().read_unaligned() != 0
        }) {
            return Ok(0);
        }
        ensure!(unsafe { image.add(MAP_READY).read() } == 0, "map startup already complete");
        let states = map_states()?;
        let mut published = WARMUP.lock().ok().context("map warmup lock poisoned")?;
        if let Some(previous) = &*published {
            ensure!(
                image.addr() == previous.image && Arc::ptr_eq(&states, &previous.states),
                "map warmup generation changed"
            );
            return Ok(1);
        }
        let ui = map_effect(MapEffect::UiMap)?;
        let minimap = map_effect(MapEffect::Minimap)?;
        let interior = map_effect(MapEffect::MinimapInterior)?;
        let full = full_effects()?;
        let vertex = registered_vertex()?;

        let mesh = |ready: &EffectReadiness, name, row| unsafe {
            select_technique_row(image, ready, name, row)
        };
        let selector = |offset: usize| match unsafe { image.add(0x0af1_9b00 + offset).read() } {
            0xff => None,
            selector => Some(selector),
        };
        let map_color = |offset: u32| {
            states
                .color(0x0af0_9b00 + offset)
                .copied()
                .map(Color::Map)
                .context("missing map color key")
        };
        let map_depth = |offset: u32| {
            states
                .depth_stencil(0x0af0_9b00 + offset)
                .copied()
                .map(Depth::Map)
                .context("missing map depth/stencil key")
        };
        let raster = RETAIL_RASTER_DEFAULTS;
        let depth_off = Depth::Only(RETAIL_DEPTH_ONLY_DEFAULTS[6]);
        let depth_ge = Depth::Only(RETAIL_DEPTH_ONLY_DEFAULTS[2]);
        let stencil_ne = Depth::Stencil(RETAIL_STENCIL_DEFAULTS[1]);
        let stencil_write = Depth::Stencil(RETAIL_STENCIL_DEFAULTS[2]);
        let fixed = |color, depth, raster| FixedState { color, depth, raster };
        let mut cache = MapWarmupCache::default();

        let exterior_states = [
            fixed(map_color(0xca)?, stencil_ne, raster[0]),
            fixed(map_color(0xca)?, depth_ge, raster[0]),
            fixed(map_color(0xca)?, depth_ge, raster[1]),
            fixed(map_color(0xca)?, map_depth(0xd0)?, raster[0]),
        ];
        let exterior_row = unsafe { image.add(0x0af1_9b74).read() };
        for row in [2, usize::from(exterior_row)] {
            cache.warm_effect(
                &minimap, "minimap", &mesh(&minimap, "minimap", row)?,
                MESH_PRIMITIVES, None, &[FOG_DUAL_DEPTH], &exterior_states,
            )?;
        }

        let Some(hd) = prepare_hd_buildings(&full)? else {
            return Ok(3);
        };
        cache.warm_effect(
            &hd, "minimap_hd_buildings", &mesh(&hd, "minimap_hd_buildings", 2)?,
            MESH_PRIMITIVES, None, &[FOG_DUAL_DEPTH], &exterior_states,
        )?;

        let interior_states = [
            fixed(map_color(0xce)?, map_depth(0xd2)?, raster[0]),
            fixed(map_color(0xcc)?, stencil_ne, raster[0]),
            fixed(map_color(0xcc)?, depth_ge, raster[0]),
        ];
        let interior_row = unsafe { image.add(0x0af1_9b70).read() };
        for row in [2, usize::from(interior_row)] {
            cache.warm_effect(
                &interior, "minimap_interior", &mesh(&interior, "minimap_interior", row)?,
                MESH_PRIMITIVES, None, &[FOG_DUAL_DEPTH], &interior_states,
            )?;
        }

        let clear = DefaultClearRecipes::from_verified_retail();
        let multi = clear.select(3, &[Some(0x57), Some(0x57)]).context("missing Multi4 clear")?;
        for (program, mask, targets) in [
            (clear.ordinary(), 1, &[FOG, FOG_DEPTH, FOG_DUAL_DEPTH][..]),
            (multi, 3, &[FOG_DUAL_DEPTH][..]),
        ] {
            let program = intern(&mut cache.programs, Program::Clear(program))?;
            cache.warm_recipes(program, None, 4, targets, &[
                fixed(Color::Mask(mask), stencil_write, raster[2]),
                fixed(Color::Mask(mask), depth_off, raster[2]),
            ])?;
        }

        let blend = Color::Blend(StartupSamplerAndBlend::new().blends[1]);
        let ui_states = [
            fixed(map_color(0xc4)?, depth_off, raster[1]),
            fixed(map_color(0xca)?, depth_off, raster[1]),
            fixed(blend, depth_off, raster[1]),
            fixed(blend, depth_ge, raster[1]),
        ];
        let mask_states = [ui_states[0], fixed(map_color(0xc6)?, depth_off, raster[1])];
        let reticule = map_color(0xc2)?;
        let reticule_states = [
            fixed(reticule, map_depth(0xd6)?, raster[1]),
            fixed(reticule, map_depth(0xd4)?, raster[1]),
            fixed(reticule, map_depth(0xd4)?, raster[0]),
            fixed(reticule, map_depth(0xd8)?, raster[1]),
            fixed(reticule, map_depth(0xda)?, raster[1]),
            fixed(Color::Mask(0xff), depth_off, raster[1]),
        ];
        for (offset, targets, fixed_states) in [
            (0xba, &[FOG_DUAL_DEPTH][..], &ui_states[..]),
            (0xbe, &[FOG, FOG_DEPTH][..], &ui_states[..]),
            (0xb8, &[FOG, FOG_DEPTH][..], &ui_states[..]),
            (0xb3, &[FOG, FOG_DEPTH][..], &mask_states[..]),
            (0xbc, &[FOG][..], &ui_states[..]),
            (0xbd, &[FOG, FOG_DEPTH][..], &reticule_states[..]),
            (0xbf, &[attachments(0x18, 0, 0), attachments(0x1a, 0, 0)][..], &ui_states[2..3]),
        ] {
            cache.warm_effect(&ui, "uiMap", &[selector(offset)], 0, Some(vertex), targets, fixed_states)?;
        }

        eprintln!(
            "SkylineVice interned map warmup: {} programs, {} declarations, {} graphics configurations",
            cache.programs.len(), cache.declarations.len(), cache.recipes.len()
        );
        *published = Some(MapWarmup {
            image: image.addr(),
            states,
            _effects: [ui, minimap, interior, hd],
            _cache: cache,
        });
        Ok(1)
    })
    .unwrap_or(2)
}

fn registered_vertex() -> Result<usize> {
    let archive = ARCHIVE_STARTUP
        .lock()
        .ok()
        .context("archive lock poisoned")?;
    let archive = archive.as_ref().context("missing archive owner")?;
    let tail = archive
        .composition.default_tail
        .as_ref()
        .context("missing default vertex owner")?;
    let im = archive.composition.im.as_ref().context("missing im vertex owner")?;
    let slot = tail
        .vertex_slots
        .iter()
        .find_map(|&(destination, slot)| (destination == DEFAULT_VERTEX).then_some(slot))
        .context("missing map rectangle vertex declaration")?;
    ensure!(
        im.recipes.get(slot).copied() == Some(DEFAULT_VERTEX_WORDS)
            && tail.prepared.registrations().iter().any(|entry| matches!(
                entry,
                RecipeRegistration::Vertex { destination, key }
                    if *destination == DEFAULT_VERTEX && key.words == DEFAULT_VERTEX_WORDS
            )),
        "map rectangle declaration changed"
    );
    Ok(slot)
}

impl MapWarmupCache {
    #[allow(clippy::too_many_arguments)] // The stock helper takes independent pass, attachment and state inputs.
    fn warm_effect(
        &mut self,
        ready: &EffectReadiness,
        name: &str,
        selectors: &[Option<u8>],
        mesh_primitives: u32,
        explicit_vertex: Option<usize>,
        targets: &[Attachments],
        states: &[FixedState],
    ) -> Result<()> {
        let effect = ready.effect(name).context("missing map warmup effect")?;
        let record = ready
            .catalog()
            .effect(name)
            .context("missing map effect record")?;
        let bytes = ready.catalog().bytes();
        let alternate = alternate_declaration_format(&bytes[record.parameters.clone()])?;
        for (position, selector) in selectors.iter().enumerate() {
            let Some(selector) = selector else { continue };
            let technique = effect
                .techniques
                .get(usize::from(*selector))
                .context("map technique out of range")?;
            let primitive = if mesh_primitives & (1 << position) != 0 {
                0x20
            } else {
                4
            };
            for pass in &effect.passes[technique.passes.clone()] {
                let PassStages::Graphics {
                    vertex, fragment, ..
                } = pass.stages
                else {
                    continue;
                };
                ensure!(
                    bytes[pass.record.start + 0x0a] & 7 == 0,
                    "map warmup pass has unsupported fixed-state overrides"
                );
                let declaration = match explicit_vertex {
                    Some(slot) => Some(VertexDeclaration::Explicit(slot)),
                    None => {
                        let source = ready.stage(vertex).context("missing map vertex stage")?;
                        reflected_declaration(&bytes[source.metadata.clone()], alternate)
                    }
                };
                let declaration = declaration
                    .map(|key| intern(&mut self.declarations, key))
                    .transpose()?;
                let sides = pass.side_indices.map(|index| {
                    index.map(|i| match &effect.side_records[usize::from(i)] {
                        SideSource::Inline(bytes) => Side::Inline(bytes.clone()),
                        SideSource::Shared { key, .. } => Side::Shared(*key),
                    })
                });
                let program = intern(
                    &mut self.programs,
                    Program::Effect {
                        vertex,
                        fragment,
                        sides,
                    },
                )?;
                self.warm_recipes(program, declaration, primitive, targets, states)?;
            }
        }
        Ok(())
    }

    fn warm_recipes(
        &mut self,
        program: usize,
        declaration: Option<usize>,
        primitive: u8,
        targets: &[Attachments],
        states: &[FixedState],
    ) -> Result<()> {
        for &attachments in targets {
            for &fixed in states {
                intern(
                    &mut self.recipes,
                    GraphicsRecipe {
                        program,
                        declaration,
                        primitive,
                        attachments,
                        fixed,
                    },
                )?;
            }
        }
        Ok(())
    }
}

// ELF 08541184..085411DF and 08541707. The optional effect tag changes
// two automatic attribute formats. An absent tag uses the ordinary table.
fn alternate_declaration_format(parameters: &[u8]) -> Result<bool> {
    let head = parameters
        .first_chunk::<24>()
        .context("short map effect parameters")?;
    let count = usize::from(head[0xb]);
    if count == 0 {
        return Ok(false);
    }
    let start = 8 + usize::from(u16::from_le_bytes([head[0x16], head[0x17]]));
    let tags = parameters
        .get(start..start + 8 * count)
        .context("short map effect tags")?;
    Ok(tags
        .as_chunks::<8>()
        .0
        .iter()
        .find_map(|tag| {
            let key = u32::from_le_bytes(tag[..4].try_into().unwrap());
            (key & !3 == 0xd484_34b8)
                .then(|| key & 3 == 0 && u32::from_le_bytes(tag[4..].try_into().unwrap()) == 1)
        })
        .unwrap_or(false))
}

// The stage reader copies metadata to stage+0x30. ELF 08541320 uses
// bit 52 of stage+0x38 to admit automatic declaration generation, then
// scans attributes 0..0x33 in order. Interner options are EDX=0, ECX=1.
fn reflected_declaration(metadata: &[u8], alternate: bool) -> Option<VertexDeclaration> {
    if metadata[0xe] & 0x10 == 0 {
        return None;
    }
    let formats = [6, 6, 2, 0x18, 0x1c, 0x1e, 0x1c, 0x10];
    let mut words = [0; 52];
    let mut count = 0;
    for (attribute, &present) in metadata[0x10..0x44].iter().enumerate() {
        if present == 0 {
            continue;
        }
        let kind = attribute.min(28) / 4;
        let index = if attribute < 28 {
            attribute & 3
        } else {
            attribute - 28
        };
        let format = if alternate && matches!(kind, 1 | 2) {
            0x18
        } else {
            formats[kind]
        };
        let tag = if index < 4 || kind == 7 {
            (kind << 28) + (index << 26)
        } else {
            0x7000_0000
        };
        words[count] =
            (tag | ((count & 15) << 20) | (format << 7) | ((index & 15) << 3) | kind) as u32;
        count += 1;
    }
    (count != 0).then_some(VertexDeclaration::Reflected { words, count })
}
