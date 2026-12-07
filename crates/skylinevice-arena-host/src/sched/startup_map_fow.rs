//! Main-thread fog-of-war declarations and CPU configuration warmup.

use super::{
    Color, Depth, FixedState, Program, RETAIL_DEPTH_ONLY_DEFAULTS,
    RETAIL_RASTER_DEFAULTS, Side, StartupSamplerAndBlend, VertexDeclaration, WARMUP,
    effect_bridge_result, full_effects, intern,
};
use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::{EffectReadiness, PassStages, SideSource};
use crate::startup_effect_semantics::SemanticId;
use crate::startup_map_effects::{MapEffect, map_effect};
use anyhow::{Context, ensure};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

static LEGACY_EFFECT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        (sv_core::sym!("RetailMapFogLegacyUiMapEffect") + 0x10000)
    });
static MAP_READY: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        (sv_core::sym!("RetailModeTwoMapReadyByte") + 0x10000)
    });
const VERTEX_WORDS: &[u32] = &[0x0000_0300, 0x7001_8807];
static SEMANTICS: std::sync::LazyLock<[(u8, u32, usize); 4]> = std::sync::LazyLock::new(|| {
    [
        (
            3,
            0x769e_e841,
            (sv_core::sym!("MapFowSemantics10AF0A570") + 0x10000),
        ),
        (
            3,
            0x7121_34ef,
            (sv_core::sym!("MapFowSemantics20AF0A572") + 0x10000),
        ),
        (
            0,
            0x5dff_2b5e,
            (sv_core::sym!("MapFowSemantics30AF0A534") + 0x10000),
        ),
        (
            0,
            0x2875_c361,
            (sv_core::sym!("MapFowSemantics40AF0A536") + 0x10000),
        ),
    ]
});
const TECHNIQUES: [u32; 5] = [
    0xdb49_7156,
    0x0dee_d5b1,
    0x0695_c2c9,
    0x4487_cf1a,
    0x4d02_51e4,
];
// Exact input to the raster interner at 0363C1E2/207. The two retained
// keys differ only in the first selector; later native binds own lowering.
const FOG_RASTER_KEYS: [[u8; 16]; 2] = [
    [3, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0],
    [2, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0],
];

struct FogOwner {
    image: usize,
    effect: Arc<EffectReadiness>,
    selectors: [Option<u8>; 5],
    _raster_keys: [[u8; 16]; 2],
    recipes_ready: bool,
}

static FOG: Mutex<Option<FogOwner>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub static skylinevice_startup_map_fow_native: AtomicU8 = AtomicU8::new(0);

/// 0 replays the original lookup, 1 rejoins at 0363C216, 2 diagnoses invalid state.
///
/// # Safety
/// Only the opcode-checked 0363C068 caller may supply the mapped retail image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_map_fow(image: *mut u8) -> u32 {
    effect_bridge_result("startup map fog declarations", || {
        ensure!(!image.is_null(), "missing retail map fog image");
        if unsafe { image.add(*LEGACY_EFFECT).cast::<usize>().read_unaligned() } != 0 {
            return Ok(0);
        }
        let full = full_effects()?;
        if !full.contains_effect("uimap") {
            return Ok(0);
        }
        ensure!(
            unsafe { image.add(*MAP_READY).read() } == 1,
            "map fog before map is ready"
        );
        let readiness = map_effect(MapEffect::UiMap)?;
        let effect = readiness.effect("uiMap").context("missing mounted uiMap")?;
        ensure!(
            std::ptr::eq(readiness.catalog(), full.effect_catalogs()[1]) && effect.ordinal == 827,
            "map fog effect generation changed"
        );
        let bytes = readiness.catalog().bytes();
        let ids = SEMANTICS.map(|(class, hash, _)| {
            full.semantics()
                .lookup(class, hash)
                .map_or(0, SemanticId::value)
        });
        let selectors = TECHNIQUES.map(|hash| {
            effect.techniques.iter().find_map(|technique| {
                (name_hash(&bytes[technique.name.clone()]) == hash)
                    .then_some(technique.ordinal as u8)
            })
        });
        let mut owner = FOG.lock().ok().context("map fog owner lock poisoned")?;
        if let Some(old) = owner.as_ref() {
            ensure!(
                old.image == image.addr() && Arc::ptr_eq(&old.effect, &readiness),
                "map fog generation changed"
            );
        } else {
            *owner = Some(FogOwner {
                image: image.addr(),
                effect: readiness,
                selectors,
                _raster_keys: FOG_RASTER_KEYS,
                recipes_ready: false,
            });
        }
        for ((_, _, destination), id) in SEMANTICS.iter().copied().zip(ids) {
            unsafe { image.add(destination).cast::<u16>().write_unaligned(id) };
        }
        for (index, selector) in selectors.into_iter().enumerate() {
            unsafe {
                image
                    .add(
                        (sv_core::sym!("MapFowMapFogTechniqueSelectors0AF0A538") + 0x10000) + index,
                    )
                    .write(selector.unwrap_or(u8::MAX))
            };
        }
        skylinevice_startup_map_fow_native.store(1, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}

/// 0 replays the stock tail, 1 rejoins at 0363C4F2, 2 diagnoses invalid state.
///
/// # Safety
/// Only the opcode-checked 0363C32D caller may supply the mapped retail image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_map_fow_recipes(image: *const u8) -> u32 {
    effect_bridge_result("startup map fog configurations", || {
        ensure!(!image.is_null(), "missing retail map fog image");
        if unsafe { image.add(*LEGACY_EFFECT).cast::<usize>().read_unaligned() } != 0 {
            return Ok(0);
        }
        let mut fog = FOG.lock().ok().context("map fog owner lock poisoned")?;
        let fog = fog.as_mut().context("missing fog declarations")?;
        ensure!(fog.image == image.addr(), "map fog image changed");
        if fog.recipes_ready {
            return Ok(1);
        }
        let effect = fog
            .effect
            .effect("uiMap")
            .context("missing mounted uiMap")?;
        let plans = [(2, 1, 4), (4, 0, 6)].map(|(selector, variation, ordinal)| {
            let technique =
                usize::from(fog.selectors[selector].context("missing fog recipe technique")?);
            let pass = effect
                .pass(technique, variation)
                .context("missing fog recipe pass")?;
            ensure!(pass.ordinal == ordinal, "mounted fog pass identity changed");
            let PassStages::Graphics {
                vertex, fragment, ..
            } = pass.stages
            else {
                anyhow::bail!("fog recipe is not a graphics program");
            };
            let stage_rows = &fog.effect.catalog().bytes()[pass.record.clone()];
            ensure!(
                stage_rows[2..6] == [0; 4],
                "fog recipe has an unsupported stage family"
            );
            let sides = pass.side_indices.map(|index| {
                index.map(|i| match &effect.side_records[usize::from(i)] {
                    SideSource::Inline(bytes) => Side::Inline(bytes.clone()),
                    SideSource::Shared { key, .. } => Side::Shared(*key),
                })
            });
            Ok(Program::Effect {
                vertex,
                fragment,
                sides,
            })
        });
        let [first, second] = plans;
        let programs = [first?, second?];
        let rect_vertex = super::registered_vertex()?;
        let fog_vertex = crate::sched::archive_services::fog_vertex(VERTEX_WORDS)?;
        let attachments = [0x3d, 0x18, 0x57].map(|format| super::attachments(format, 0, 0));
        let blend = StartupSamplerAndBlend::new().blends;
        let states = [(0, 0), (0, 1), (1, 0)].map(|(color, raster)| FixedState {
            color: Color::Blend(blend[color]),
            depth: Depth::Only(RETAIL_DEPTH_ONLY_DEFAULTS[6]),
            raster: RETAIL_RASTER_DEFAULTS[raster],
        });
        let mut warmup = WARMUP.lock().ok().context("map warmup lock poisoned")?;
        let warmup = warmup.as_mut().context("missing completed map warmup")?;
        ensure!(
            warmup.image == image.addr() && Arc::ptr_eq(&warmup._effects[0], &fog.effect),
            "fog configuration owner changed"
        );
        let cache = &mut warmup._cache;
        let before = cache.recipes.len();
        cache
            .programs
            .try_reserve(2)
            .context("reserve fog programs")?;
        cache
            .declarations
            .try_reserve(2)
            .context("reserve fog vertex declarations")?;
        cache
            .recipes
            .try_reserve(18)
            .context("reserve fog configurations")?;
        for (program, vertex) in programs.into_iter().zip([rect_vertex, fog_vertex]) {
            let program = intern(&mut cache.programs, program)?;
            let declaration = intern(&mut cache.declarations, VertexDeclaration::Explicit(vertex))?;
            cache.warm_recipes(program, Some(declaration), 4, &attachments, &states)?;
        }
        fog.recipes_ready = true;
        eprintln!(
            "SkylineVice interned {} fog-of-war startup configurations",
            cache.recipes.len() - before
        );
        Ok(1)
    })
    .unwrap_or(2)
}
