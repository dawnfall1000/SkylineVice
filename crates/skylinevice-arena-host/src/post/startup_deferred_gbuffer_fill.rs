//! Mounted declaration for the deferred-to-G-buffer initializer at 0299DD60.

use sv_core::startup_guard_log::effect_bridge_result;
use sv_frame::startup_scene_registry::SCENE_ATTACHMENTS;
use sv_vkcore::startup_fixed_state_presets::RETAIL_RASTER_DEFAULTS;
use sv_vkcore::startup_fixed_state_presets::RasterPreset;
use crate::startup_post_services::full_effects;
use sv_effects::startup_default_tail::{RecipeRegistration, VertexRecipe};
use sv_effects::startup_effect_db::name_hash;
use sv_effects::startup_effect_readiness::{EffectReadiness, PassReadiness, PassStages};
use sv_effects::startup_effect_semantics::SemanticId;
use anyhow::{Context, Result, ensure};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const PE_BIAS: usize = 0x10000;
pub(crate) const EFFECT: &str = "deferred_to_gbuffer_fill";
static STOCK_ROOT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("DeferredGbufferFillGlobal0B3EDCD8"));
static SELECTOR: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("DeferredGbufferFillSitesGlobal3"));
const DRAW_SELECTOR_HASH: u32 = 0x5488_cc10;
static FIRST_BINDING: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("DeferredGbufferFillGlobal0B3EF9B0"));
static STOCK_RECIPES: std::sync::LazyLock<[usize; 2]> = std::sync::LazyLock::new(|| [sv_core::sym!("DeferredGbufferFillGlobal0B3EDCE0"), sv_core::sym!("DeferredGbufferFillGlobal0B3EDCE8")]);
static BLEND_IDS: std::sync::LazyLock<[usize; 2]> = std::sync::LazyLock::new(|| [sv_core::sym!("DeferredGbufferFillGlobal0A90E142"), sv_core::sym!("DeferredGbufferFillGlobal0A90E144")]);
static DEPTH_STATE_ID: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("DeferredGbufferFillGlobal0A90E146"));
static RASTER_ID: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("MotionBlurSkylinevicePrepareStartupMotionBlurRecipesImageOperand1"));
static VERTEX_DESTINATION: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailImRectangleVertexRecipeOwner"));
const VERTEX_WORDS: &[u32] = &[0x0000_0300, 0x6001_8e06, 0x7002_0807];
static COLOR_ROOTS: std::sync::LazyLock<[usize; 5]> = std::sync::LazyLock::new(|| [
    sv_core::sym!("DeferredFrameTargetsDeferredFrameTargetsGlobal29"),
    sv_core::sym!("DeferredFrameTargetsDeferredFrameTargetsGlobal5"),
    sv_core::sym!("DeferredFrameTargetsDeferredFrameTargetsGlobal7"),
    sv_core::sym!("DeferredFrameTargetsDeferredFrameTargetsGlobal9"),
    sv_core::sym!("TemporalReconstructionInputReference28"),
]);
static DEPTH_ROOT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("DeferredGbufferFillGlobal0BF1A428"));
const SEMANTICS: [(u8, u32); 7] = [
    (1, 0xcd29_8441),
    (1, 0xfae2_dfb3),
    (1, 0x08a7_7b3c),
    (1, 0xfafb_dfe1),
    (1, 0x0860_7aaa),
    (0, 0xd3b0_6c7d),
    (0, 0xcea7_4024),
];

pub(crate) struct DeferredGbufferFill {
    image: usize,
    pub(crate) readiness: Arc<EffectReadiness>,
    pub(crate) selector: u8,
    pub(crate) bindings: [u16; SEMANTICS.len()],
}

impl DeferredGbufferFill {
    pub(crate) fn pass(&self, variation: usize) -> Result<&PassReadiness> {
        self.readiness
            .effect(EFFECT)
            .and_then(|effect| effect.pass(usize::from(self.selector), variation))
            .with_context(|| format!("missing mounted G-buffer fill variation {variation}"))
    }
}

/// A CPU recipe, not a title PSO object. The declaration lease keeps the pass,
/// stage interfaces and side records alive for the eventual native consumer.
#[allow(dead_code)] // The original frame consumer still needs native lowering.
pub(crate) struct DeferredGbufferFillRecipe {
    declaration: Arc<DeferredGbufferFill>,
    pub(crate) variation: usize,
    pub(crate) vertex_layout: Arc<VertexRecipe>,
    pub(crate) blend: [u8; 68],
    pub(crate) depth_stencil: [u8; 24],
    pub(crate) raster: RasterPreset,
    /// Original fixed state identities for correlation only; not PC handles.
    pub(crate) stock_state_ids: (u16, u16, u8),
    /// Legacy engine format bytes, not Vulkan formats. Slot four is absent
    /// for variation zero even when its target exists.
    pub(crate) color_formats: [u8; 8],
    pub(crate) depth_format: u8,
    pub(crate) primitive: u8,
}

impl DeferredGbufferFillRecipe {
    #[allow(dead_code)]
    pub(crate) fn pass(&self) -> Result<(&EffectReadiness, &PassReadiness)> {
        Ok((
            &self.declaration.readiness,
            self.declaration.pass(self.variation)?,
        ))
    }
}

struct Publication {
    declaration: Arc<DeferredGbufferFill>,
    bindings_published: bool,
    recipes: Option<[Arc<DeferredGbufferFillRecipe>; 2]>,
}

#[derive(Default)]
pub(crate) struct DeclarationSlot(Mutex<Option<Publication>>);

impl Drop for DeclarationSlot {
    fn drop(&mut self) {
        let publication = self
            .0
            .get_mut()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if publication.is_some() {
            skylinevice_deferred_gbuffer_fill_native.store(0, Ordering::Release);
        }
    }
}

/// Protects both the partially initialized native declaration and the complete owner.
#[unsafe(no_mangle)]
pub static skylinevice_deferred_gbuffer_fill_native: AtomicU8 = AtomicU8::new(0);

pub(crate) fn deferred_gbuffer_fill(image: usize) -> Result<Option<Arc<DeferredGbufferFill>>> {
    if skylinevice_deferred_gbuffer_fill_native.load(Ordering::Acquire) == 0 {
        return Ok(None);
    }
    let full = full_effects()?;
    let slot = full
        .deferred_gbuffer_fill()
        .0
        .lock()
        .ok()
        .context("G-buffer fill declaration lock poisoned")?;
    let owner = slot
        .as_ref()
        .context("missing native G-buffer fill declaration")?;
    ensure!(
        owner.declaration.image == image && owner.bindings_published,
        "G-buffer fill declaration is stale or incomplete"
    );
    Ok(Some(owner.declaration.clone()))
}

/// At 0299DD6D, status 0 invokes the original required lookup. Status 1
/// reloads CL from the prepared selector before 0299DDA5. Status 2 traps.
///
/// # Safety
/// Image is the PE mapping at the verified original producer.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_deferred_gbuffer_fill(image: *mut u8) -> u32 {
    effect_bridge_result("deferred G-buffer fill declaration", || {
        ensure!(!image.is_null(), "missing G-buffer fill title image");
        let stock = unsafe {
            image
                .add(PE_BIAS + (*STOCK_ROOT))
                .cast::<usize>()
                .read_unaligned()
        };
        // The registry's CPU effect object is what stock 0299DD6D stores into the root
        // (0299DD72); job 74 (012059F0) and the CPU recipes read it.
        let object = crate::startup_output::startup_row180_effect_hooks::serve_literal(image.addr(), EFFECT, 0x0299_DD6D)?;
        if stock != 0 && stock != object {
            if skylinevice_deferred_gbuffer_fill_native.load(Ordering::Acquire) != 0 {
                sv_core::startup_guard_log::observe_once("G-buffer fill stock beside native", 0, || {
                    format!("G-buffer fill root {stock:#x} published while the native declaration is live; original lookup runs")
                });
            }
            return Ok(0);
        }
        let Some(full) = crate::startup_post_services::mounted_full_effects()? else { return Ok(0) };
        let mut slot = full
            .deferred_gbuffer_fill()
            .0
            .lock()
            .ok()
            .context("G-buffer fill declaration lock poisoned")?;
        if !full.contains_effect(EFFECT) {
            if slot.is_some() {
                sv_core::startup_guard_log::observe_once("G-buffer fill unmounted beside native", 0, || {
                    "full FXDB no longer lists the G-buffer fill effect; original lookup runs".into()
                });
            }
            return Ok(0);
        }
        if slot.as_ref().is_none_or(|owner| owner.declaration.image != image.addr()) {
            let readiness = full.prepare_effect(EFFECT)?;
            ensure!(
                std::ptr::eq(readiness.catalog(), full.effect_catalogs()[1]),
                "G-buffer fill effect must come from the full FXDB"
            );
            let effect = readiness
                .effect(EFFECT)
                .context("missing mounted G-buffer fill effect")?;
            let bytes = readiness.catalog().bytes();
            let selector = match effect
                .techniques
                .iter()
                .find(|row| name_hash(&bytes[row.name.clone()]) == DRAW_SELECTOR_HASH)
            {
                Some(row) => {
                    ensure!(
                        row.ordinal < usize::from(u8::MAX),
                        "G-buffer fill selector exceeds its byte"
                    );
                    row.ordinal as u8
                }
                None => u8::MAX,
            };
            let bindings = SEMANTICS.map(|(class, hash)| {
                full.semantics()
                    .lookup(class, hash)
                    .map_or(0, SemanticId::value)
            });
            *slot = Some(Publication {
                declaration: Arc::new(DeferredGbufferFill {
                    image: image.addr(),
                    readiness,
                    selector,
                    bindings,
                }),
                bindings_published: false,
                recipes: None,
            });
        }
        let owner = slot.as_mut().expect("prepared G-buffer fill declaration");
        owner.bindings_published = false;
        owner.recipes = None;
        unsafe {
            image
                .add(PE_BIAS + (*SELECTOR))
                .write(owner.declaration.selector)
        };
        ensure!(object != 0, "G-buffer fill: the effect registry has no {EFFECT} object");
        unsafe { image.add(PE_BIAS + (*STOCK_ROOT)).cast::<usize>().write_unaligned(object) };
        skylinevice_deferred_gbuffer_fill_native.store(1, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}

/// At 0299DDD9, after the two original CPU name lookups, publish the
/// seven classed IDs. Status 0 runs the stock lookups, status 1 reloads
/// the last semantic word and rejoins 0299DE63, and status 2 traps.
///
/// # Safety
/// Image is the same writable PE mapping as at the declaration.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_deferred_gbuffer_fill_bindings(
    image: *mut u8,
) -> u32 {
    effect_bridge_result("deferred G-buffer fill semantics", || {
        if skylinevice_deferred_gbuffer_fill_native.load(Ordering::Acquire) == 0 {
            return Ok(0);
        }
        let full = full_effects()?;
        let mut slot = full
            .deferred_gbuffer_fill()
            .0
            .lock()
            .ok()
            .context("G-buffer fill declaration lock poisoned")?;
        let owner = slot
            .as_mut()
            .context("missing native G-buffer fill declaration")?;
        ensure!(!image.is_null(), "missing G-buffer fill semantics image");
        for (index, id) in owner.declaration.bindings.iter().enumerate() {
            unsafe {
                image
                    .add(PE_BIAS + (*FIRST_BINDING) + index * 2)
                    .cast::<u16>()
                    .write_unaligned(*id)
            };
        }
        owner.bindings_published = true;
        eprintln!(
            "SkylineVice retained deferred G-buffer fill selector {:#04x} and seven semantic IDs",
            owner.declaration.selector
        );
        Ok(1)
    })
    .unwrap_or(2)
}

unsafe fn read_global<T: Copy>(image: *const u8, elf: usize) -> T {
    unsafe { image.add(PE_BIAS + elf).cast::<T>().read_unaligned() }
}

// The stock 0386A690 wrapper is always real (its native half is the keyed owner's).
unsafe fn color_format(image: *const u8, slot: usize) -> Result<Option<u8>> {
    let wrapper = unsafe { read_global::<*const u8>(image, slot) };
    Ok((!wrapper.is_null()).then(|| unsafe { wrapper.add(0x13).read() }))
}

unsafe fn depth_format(image: *const u8) -> Result<u8> {
    let publication = unsafe { read_global::<*const u8>(image, (*DEPTH_ROOT)) };
    ensure!(
        !publication.is_null(),
        "missing G-buffer fill depth attachment"
    );
    let owners = SCENE_ATTACHMENTS
        .lock()
        .ok()
        .context("scene attachment lock poisoned")?;
    // Same scene reconstruction-depth publication consumed by alphaResolve.
    if let Some(owner) = &owners[5] {
        ensure!(
            publication.addr() == owner.target.binding().title,
            "G-buffer fill depth publication changed"
        );
        return Ok(owner.fields[7]);
    }
    Ok(unsafe { publication.add(0x13).read() })
}

fn color_formats(colors: [u8; 5]) -> [[u8; 8]; 2] {
    let [a, b, c, d, e] = colors;
    [[a, b, c, d, 0, 0, 0, 0], [a, b, c, d, e, 0, 0, 0]]
}

fn blend_keys(first_four: [u8; 32], default_target: [u8; 8]) -> [[u8; 68]; 2] {
    // 02533E20..02533EB4: author one shared descriptor, then replace byte
    // 0x2b (target four's mask) before interning the second descriptor.
    let mut key = [0; 68];
    key[1] = 1;
    key[5..37].copy_from_slice(&first_four);
    for bytes in key[37..].chunks_mut(8) {
        bytes.copy_from_slice(&default_target[..bytes.len()]);
    }
    let mut second = key;
    second[0x2b] = 3;
    [key, second]
}

const DEPTH_STENCIL: [u8; 24] = [
    // 02533ED7..02533F14, including the dword copy from offset 6 to 0xa.
    0, 0, 2, 1, 0x17, 0xff, 1, 1, 1, 3, 1, 1, 1, 3, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1,
];

/// Read the replacement for a particular original publication cell (ELF VA).
/// An active declaration without its recipes is an error, not a stock miss.
#[allow(dead_code)]
pub(crate) fn deferred_gbuffer_fill_recipe(
    image: usize,
    slot: usize,
) -> Result<Option<Arc<DeferredGbufferFillRecipe>>> {
    let index = STOCK_RECIPES
        .iter()
        .position(|&cell| cell == slot)
        .context("unknown G-buffer fill recipe cell")?;
    let Some(declaration) = deferred_gbuffer_fill(image)? else {
        return Ok(None);
    };
    let full = full_effects()?;
    let slot = full
        .deferred_gbuffer_fill()
        .0
        .lock()
        .ok()
        .context("G-buffer fill declaration lock poisoned")?;
    let owner = slot
        .as_ref()
        .filter(|owner| owner.bindings_published && Arc::ptr_eq(&owner.declaration, &declaration))
        .context("G-buffer fill recipe generation changed")?;
    let recipes = owner
        .recipes
        .as_ref()
        .context("G-buffer fill recipes not prepared")?;
    Ok(Some(Arc::clone(&recipes[index])))
}

/// Replace the entry at ELF 062F6A70, after 02533C90's original fixed-state
/// interning. Status 0 replays the stock entry, 1 returns to the tail caller
/// after publishing both CPU recipes, and 2 traps. Do not write PSO pointers
/// or use the status as a PSO handle; the stock caller has no return value.
///
/// # Safety
/// `image` is the live pinned PE base; nonnull stock attachment wrappers, if
/// selected by the original owners, remain readable for the call.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_deferred_gbuffer_fill_recipes(
    image: *const u8,
) -> u32 {
    effect_bridge_result("prepare deferred G-buffer fill CPU recipes", || {
        ensure!(!image.is_null(), "missing G-buffer fill title image");
        let Some(declaration) = deferred_gbuffer_fill(image.addr())? else { return Ok(0) };
        // The recipes are built for the native selector; another selected technique would draw differently.
        ensure!(unsafe { read_global::<u8>(image, (*SELECTOR)) } == declaration.selector,
            "G-buffer fill selector differs from the native declaration");
        let stock_root = unsafe { read_global::<usize>(image, (*STOCK_ROOT)) };
        if stock_root != 0 {
            sv_core::startup_guard_log::observe_once("G-buffer fill recipes stock root", 0, || {
                format!("G-buffer fill recipes with a stock root {stock_root:#x}; native recipes prepared")
            });
        }
        let vertex_layout = crate::startup_post_services::with_archive(|archive| {
            let tail = archive.as_ref().and_then(|archive| archive.composition.default_tail.as_ref())
                .context("missing G-buffer fill default vertex owner")?;
            let layout = tail.prepared.registrations().into_iter().find_map(|entry| match entry {
                RecipeRegistration::Vertex { destination, key } if destination == (*VERTEX_DESTINATION as u32) => Some(key),
                _ => None,
            }).context("missing G-buffer fill vertex declaration")?;
            ensure!(layout.words == VERTEX_WORDS, "G-buffer fill vertex declaration changed");
            Ok(Arc::new(VertexRecipe {
                words: layout.words,
                attributes: layout.attributes.clone(),
                minimum_strides: layout.minimum_strides,
            }))
        })?;
        let mut formats = [0; 5];
        for (index, root) in COLOR_ROOTS.into_iter().enumerate() {
            let format = unsafe { color_format(image, root) }?;
            // Only D6FABE0 has the stock null-to-zero branch (062F6C64).
            ensure!(index == 4 || format.is_some(), "missing G-buffer fill color root {root:#x}");
            formats[index] = format.unwrap_or(0);
        }
        let [first_formats, second_formats] = color_formats(formats);
        let depth_format = unsafe { depth_format(image) }?;
        let depth_id = unsafe { read_global::<u16>(image, (*DEPTH_STATE_ID)) };
        let raster_id = unsafe { read_global::<u8>(image, (*RASTER_ID)) };
        let [first_blend, second_blend] = blend_keys(unsafe { read_global(image, sv_core::sym!("DeferredGbufferFillTable09C8EFA0")) },
            unsafe { read_global(image, sv_core::sym!("DeferredGbufferFillTable09C93CE0")) });
        let make = |variation: usize, color_formats, blend, depth_format| -> Result<_> {
            let pass = declaration.pass(variation)?;
            // These are the two graphics rows with linked fragment programs
            // (the original tests the acquired row and its +8 member).
            let PassStages::Graphics { vertex, fragment: Some(fragment), .. } = pass.stages else {
                anyhow::bail!("G-buffer fill variation {variation} lacks a graphics stage pair");
            };
            ensure!([vertex, fragment].into_iter().all(|id| declaration.readiness.stage(id)
                .is_some_and(|stage| stage.program.is_some())),
                "G-buffer fill variation {variation} lacks a mounted graphics program");
            let blend_id = unsafe { read_global::<u16>(image, BLEND_IDS[variation]) };
            ensure!(blend_id < 0x1ff && depth_id < 0x1ff,
                "G-buffer fill fixed-state registration did not return valid IDs");
            Ok(Arc::new(DeferredGbufferFillRecipe {
                declaration: Arc::clone(&declaration), variation, vertex_layout: Arc::clone(&vertex_layout),
                blend, depth_stencil: DEPTH_STENCIL, raster: RETAIL_RASTER_DEFAULTS[1],
                stock_state_ids: (blend_id, depth_id, raster_id), color_formats, depth_format, primitive: 4,
            }))
        };
        // The second stock key zeroes its depth-format byte (062F6C17).
        let recipes = [make(0, first_formats, first_blend, depth_format)?, make(1, second_formats, second_blend, 0)?];
        let full = full_effects()?;
        let mut slot = full.deferred_gbuffer_fill().0.lock().ok().context("G-buffer fill declaration lock poisoned")?;
        let owner = slot.as_mut().filter(|owner| owner.bindings_published
            && Arc::ptr_eq(&owner.declaration, &declaration)).context("G-buffer fill recipe generation changed")?;
        if !STOCK_RECIPES.into_iter().all(|cell| unsafe { read_global::<usize>(image, cell) } == 0) {
            sv_core::startup_guard_log::observe_once("G-buffer fill stock recipe cells", 0, || {
                "G-buffer fill recipe cells already hold stock recipes; native recipes retained beside them".into()
            });
        }
        owner.recipes = Some(recipes);
        eprintln!("SkylineVice retained two deferred G-buffer fill CPU recipes; formats {first_formats:02x?}/{second_formats:02x?}, depth {depth_format:02x}");
        Ok(1)
    }).unwrap_or(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_optional_fifth_target_is_only_in_the_second_key() {
        assert_eq!(
            color_formats([0x1d, 0x1c, 0x1c, 0x1c, 0x22]),
            [
                [0x1d, 0x1c, 0x1c, 0x1c, 0, 0, 0, 0],
                [0x1d, 0x1c, 0x1c, 0x1c, 0x22, 0, 0, 0]
            ]
        );
        assert_eq!(
            color_formats([0x1d, 0x1c, 0x1c, 0x1c, 0]),
            [[0x1d, 0x1c, 0x1c, 0x1c, 0, 0, 0, 0]; 2]
        );
    }

    #[test]
    fn the_second_blend_key_changes_only_target_fours_mask() {
        let mut targets = [2, 1, 1, 2, 1, 1, 0xf, 0].repeat(4);
        targets[6] = 8;
        let [first, second] = blend_keys(targets.try_into().unwrap(), [2, 1, 1, 2, 1, 1, 0xf, 0]);
        assert_eq!([first[11], first[43], first[67]], [8, 0xf, 0xf]);
        assert_eq!(second[43], 3);
        assert_eq!([&first[..43], &first[44..]], [&second[..43], &second[44..]]);
    }
}
