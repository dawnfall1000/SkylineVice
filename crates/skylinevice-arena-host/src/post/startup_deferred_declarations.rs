//! Mounted deferred declarations at the retail lookup group ELF 03949AF9.
//! Pass selection and rendering belong to the subsequent engine producers.

use sv_effects::startup_effect_db::{Effect, EffectCatalog, name_hash};
use sv_effects::startup_effect_readiness::{EffectReadiness, EffectReadinessEntry};
use sv_effects::startup_effect_semantics::SemanticId;
use sv_core::startup_guard_log::effect_bridge_result;
use crate::startup_post_services::FullEffectCatalog;
use crate::startup_post_services::full_effects;
use anyhow::{Context, Result, ensure};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const PE_SHIFT: usize = 0x10000;
static CACHE_CAPACITY: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PedEffectMetadataStockHasEffectImageOperand1") + 0x10000);
static CACHE_TABLE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PedEffectMetadataStockHasEffectImageOperand2") + 0x10000);
static CAPABILITY: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailFxdbExtendedStageGate") + 0x10000);
static STOCK_ROOTS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("DeferredDeclarationsStockRoots") + 0x10000);

#[repr(usize)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DeferredEffect {
    Lighting,
    Volume,
    Tiled,
    TiledStandard,
    TiledWetness,
    TiledUnderwater,
    TiledGlobalGlints,
    Shadowmask,
    HeightBufferOffset,
}

const NAMES: [&str; 9] = [
    "deferred_lighting",
    "deferred_volume",
    "tiled_lighting",
    "tiled_lighting_standard",
    "tiled_lighting_wetness",
    "tiled_lighting_underwater",
    "tiled_lighting_global_glints",
    "shadowmask",
    "height_buffer_offset",
];

struct Declaration {
    name: &'static str,
    catalog_index: usize,
    effect_ordinal: usize,
    techniques: Vec<u32>,
    readiness: Option<Arc<EffectReadiness>>,
}

pub(crate) struct DeferredDeclarations {
    image: usize,
    generation: Arc<FullEffectCatalog>,
    declarations: [Declaration; NAMES.len()],
}

impl DeferredDeclarations {
    /// Mounted CPU declaration, including the selected BVH8 variant where
    /// eligible. A validated shader program is a separate property.
    #[allow(dead_code)]
    pub(crate) fn declaration(&self, kind: DeferredEffect) -> Option<(&EffectCatalog, &Effect)> {
        let declaration = &self.declarations[kind as usize];
        let catalog = self.generation.effect_catalogs()[declaration.catalog_index];
        Some((catalog, &catalog.effects[declaration.effect_ordinal]))
    }

    /// Shader-ready effect for the later pass consumer. BVH8 currently has no
    /// validated stage decoder, but remains visible via declaration/technique.
    #[allow(dead_code)]
    pub(crate) fn effect(
        &self,
        kind: DeferredEffect,
    ) -> Option<(&EffectReadiness, &EffectReadinessEntry)> {
        let declaration = &self.declarations[kind as usize];
        let readiness = declaration.readiness.as_deref()?;
        Some((readiness, readiness.effect(declaration.name)?))
    }

    /// The original selector search uses the first matching hash.
    #[allow(dead_code)]
    pub(crate) fn technique(&self, kind: DeferredEffect, hash: u32) -> Option<u8> {
        self.declarations[kind as usize]
            .techniques
            .iter()
            .position(|candidate| *candidate == hash)
            .map(|ordinal| ordinal as u8)
    }

    /// The original semantic consumers publish zero for a registry miss.
    #[allow(dead_code)]
    pub(crate) fn semantic(&self, class: u8, hash: u32) -> Option<SemanticId> {
        self.generation.semantics().lookup(class, hash)
    }
}

pub(crate) fn technique_hashes(catalog: &EffectCatalog, effect: &Effect) -> Result<Vec<u32>> {
    let bytes = catalog.bytes();
    let names = &bytes[effect.technique_names.clone()];
    let rows = bytes[effect.techniques.clone()].as_chunks::<4>().0;
    ensure!(
        rows.len() <= usize::from(u8::MAX),
        "deferred technique ordinal exceeds the stock selector"
    );
    rows.iter()
        .map(|row| {
            let word = u32::from_le_bytes(*row);
            let name = names
                .get((word & 0x7fff) as usize..)
                .and_then(|tail| {
                    tail.iter()
                        .position(|byte| *byte == 0)
                        .map(|end| &tail[..end])
                })
                .filter(|name| !name.is_empty() && name.is_ascii() && name[0] != b'"')
                .context("invalid deferred technique name")?;
            Ok(name_hash(name))
        })
        .collect()
}

fn prepare(
    image: usize,
    generation: Arc<FullEffectCatalog>,
    names: [&'static str; NAMES.len()],
) -> Result<Option<DeferredDeclarations>> {
    let mut declarations = Vec::with_capacity(names.len());
    for name in names {
        let key = name_hash(name.as_bytes());
        let Some((catalog_index, catalog, effect_ordinal, effect)) = generation
            .effect_catalogs()
            .into_iter()
            .enumerate()
            .find_map(|(index, catalog)| {
                let (ordinal, effect) = catalog.effect_by_hash(key)?;
                catalog.effect(name)?;
                Some((index, catalog, ordinal, effect))
            })
        else {
            // Run the original lookup on a mounted miss, including the
            // registered-only diagnostic and loose source fallback.
            return Ok(None);
        };
        let techniques = technique_hashes(catalog, effect)?;
        let readiness = match generation.prepare_effect(name) {
            Ok(readiness) => Some(readiness),
            Err(error)
                if name == "shadowmask_bvh8"
                    && error
                        .downcast_ref::<sv_effects::startup_effect_db::DecodeError>()
                        .is_some_and(|error| {
                            error.reason == "unsupported shader target or embedded code pointer"
                        }) =>
            {
                eprintln!(
                    "SkylineVice retained deferred BVH8 declaration with guarded shader stages: {error:#}"
                );
                None
            }
            Err(error) => return Err(error).with_context(|| format!("prepare mounted {name}")),
        };
        declarations.push(Declaration {
            name,
            catalog_index,
            effect_ordinal,
            techniques,
            readiness,
        });
    }
    let declarations = declarations
        .try_into()
        .map_err(|_| anyhow::anyhow!("incomplete deferred declaration group"))?;
    Ok(Some(DeferredDeclarations {
        image,
        generation,
        declarations,
    }))
}

// These roots are references into the effect cache, with no per-root stock
// destructor. The next 03949A20 reset replaces this publication.
static OWNER: Mutex<Option<Arc<DeferredDeclarations>>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub static skylinevice_deferred_declarations_native: AtomicU8 = AtomicU8::new(0);

#[allow(dead_code)]
pub(crate) fn deferred_declarations(image: usize) -> Result<Option<Arc<DeferredDeclarations>>> {
    let active = OWNER
        .lock()
        .ok()
        .context("deferred declaration lock poisoned")?;
    let Some(owner) = active.as_ref() else {
        return Ok(None);
    };
    ensure!(owner.image == image, "deferred declaration image changed");
    Ok(Some(Arc::clone(owner)))
}

fn cache_start(key: u32) -> u32 {
    let mut hash = (key ^ (key >> 16)).wrapping_mul(0x85eb_ca6b);
    hash = (hash ^ (hash >> 13)).wrapping_mul(0xc2b2_ae35);
    hash ^ (hash >> 16)
}

pub(crate) unsafe fn stock_cache_has_selected_key(image: *const u8, names: &[&str]) -> Result<bool> {
    let capacity = unsafe { image.add((*CACHE_CAPACITY)).cast::<u32>().read_unaligned() };
    if capacity == 0 {
        return Ok(false);
    }
    let table = unsafe {
        image
            .add((*CACHE_TABLE))
            .cast::<*const [u32; 2]>()
            .read_unaligned()
    };
    ensure!(!table.is_null(), "missing stock deferred effect cache");
    if !capacity.is_power_of_two() {
        return Ok(true); // Keep the stock cache's own probe on an unfamiliar layout.
    }
    let mask = capacity - 1;
    for name in names {
        let key = name_hash(name.as_bytes());
        let start = cache_start(key);
        for probe in 0..capacity {
            let slot = (start.wrapping_add(probe) & mask) as usize;
            let [entry, _] = unsafe { table.add(slot).read_unaligned() };
            // A cached zero offset still suppresses the title's fallback.
            if entry == key {
                return Ok(true);
            }
            if entry == 0 {
                break;
            }
        }
    }
    Ok(false)
}

/// Returns 0 to replay stock, 1 to continue at ELF 03949BBF, or 2 on failure.
///
/// # Safety
/// The checked call at 03949AF9 has completed the original root zeroing,
/// predecessor resource calls, and TLS scope entry. This cut runs on the
/// serialized initializer and receives the mapped retail image base.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_deferred_declarations(image: *const u8) -> u32 {
    effect_bridge_result("deferred startup declarations", || {
        ensure!(!image.is_null(), "missing deferred declaration title image");
        let roots: Vec<usize> = (0..NAMES.len())
            .map(|i| unsafe { image.add((*STOCK_ROOTS) + i * 8).cast::<usize>().read_unaligned() })
            .collect();
        if roots.iter().any(|&root| root != 0) {
            sv_core::startup_guard_log::observe_once("deferred declaration stock roots", roots[0] as u64, || {
                format!("deferred declarations run with stock roots {roots:#x?} not reset; continuing")
            });
        }
        let mut active = OWNER
            .lock()
            .ok()
            .context("deferred declaration lock poisoned")?;
        skylinevice_deferred_declarations_native.store(0, Ordering::Release);
        *active = None;

        let mut names = NAMES;
        if unsafe { image.add((*CAPABILITY)).read() } != 0 {
            names[DeferredEffect::Shadowmask as usize] = "shadowmask_bvh8";
        }
        let Ok(generation) = full_effects() else {
            return Ok(0);
        };
        if unsafe { stock_cache_has_selected_key(image, &names)? } {
            return Ok(0);
        }
        let Some(owner) = prepare(image.addr(), generation, names)? else {
            return Ok(0);
        };
        // Stock 03949A20 stores RequireRetailRegisteredShaderEffect(name) into these roots
        // (0B3EF9D0.., read by 0252BD20 -> 0B9AAA10.., job 74, MainView, tiled lighting). The
        // registry's CPU effect object for the name is that value natively.
        for (i, name) in names.iter().enumerate() {
            let object = crate::startup_output::startup_row180_effect_hooks::serve_literal(image.addr(), name, 0x0394_9AF9)?;
            ensure!(object != 0, "deferred declaration {name}: the effect registry has no object");
            unsafe { image.add((*STOCK_ROOTS) + i * 8).cast_mut().cast::<usize>().write_unaligned(object) };
        }
        eprintln!(
            "SkylineVice published {} mounted deferred declarations, selected {}",
            names.len(),
            names[DeferredEffect::Shadowmask as usize]
        );
        *active = Some(Arc::new(owner));
        skylinevice_deferred_declarations_native.store(1, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}
