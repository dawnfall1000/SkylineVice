//! Engine CPU publications for the startup callback at ELF 069A1160.

use crate::sched::effect_services::FullEffectCatalog;
use crate::sched::effect_services::full_effects;
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_fixed_state_presets::DepthOnlyState;
use crate::startup_fixed_state_presets::RETAIL_DEPTH_ONLY_DEFAULTS;
use crate::startup_fixed_state_presets::RETAIL_RASTER_DEFAULTS;
use crate::startup_fixed_state_presets::RasterPreset;
use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::{EffectReadiness, PassStages};
use crate::startup_effect_semantics::SemanticId;
use crate::startup_map_states::{MapColorKey, MapDepthStencilKey};
use anyhow::{Context, Result, ensure};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

static IM_EFFECT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Pending181MirrorImEffect") + 0x10000);
static MIRROR_EFFECT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Pending181MirrorMirrorEffect") + 0x10000);
static SELECTORS: std::sync::LazyLock<[(u32, usize); 4]> =
    std::sync::LazyLock::new(|| [(0x8e44_bf95, (sv_core::sym!("Pending181MirrorSelector0") + 0x10000)), (0x2e0a_6eb1, (sv_core::sym!("Pending181MirrorSelector1") + 0x10000)), (0x6359_cc58, (sv_core::sym!("Pending181MirrorSelector2") + 0x10000)), (0x6e41_3d11, (sv_core::sym!("Pending181MirrorSelector3") + 0x10000))]);
static SEMANTICS: std::sync::LazyLock<[(u8, u32, usize); 9]> =
    std::sync::LazyLock::new(|| [(3, 0xfbbc_74b0, (sv_core::sym!("Pending181MirrorSemantic0") + 0x10000)), (3, 0x8567_075a, (sv_core::sym!("Pending181MirrorSemantic1") + 0x10000)), (0, 0xf3b6_cac3, (sv_core::sym!("Pending181MirrorSemantic2") + 0x10000)), (0, 0x2d20_27ea, (sv_core::sym!("Pending181MirrorSemantic3") + 0x10000)), (0, 0x820a_9e39, (sv_core::sym!("Pending181MirrorSemantic4") + 0x10000)), (0, 0x84dc_94b9, (sv_core::sym!("Pending181MirrorSemantic5") + 0x10000)), (0, 0x4405_5162, (sv_core::sym!("Pending181MirrorSemantic6") + 0x10000)), (0, 0x7b6a_a182, (sv_core::sym!("Pending181MirrorSemantic7") + 0x10000)), (1, 0x9517_d460, (sv_core::sym!("Pending181MirrorSemantic8") + 0x10000))]);

type ImPublication = (usize, Arc<EffectReadiness>);
static IM: Mutex<Option<ImPublication>> = Mutex::new(None);
static MIRROR: Mutex<Option<MirrorInputs>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub static skylinevice_startup_pending181_mirror_native: AtomicU8 = AtomicU8::new(0);

struct MirrorInputs {
    image: usize,
    generation: Arc<FullEffectCatalog>,
    readiness: Arc<EffectReadiness>,
    selectors: [u8; 4],
    depth: [MapDepthStencilKey; 5],
    color: MapColorKey,
    _vertex_element: u32,
    recipes: Option<ConfigurationSet>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Depth {
    Default(DepthOnlyState),
    Custom(MapDepthStencilKey),
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Configuration {
    pass: usize,
    depth: Depth,
    color: MapColorKey,
    raster: RasterPreset,
    color_formats: [u8; 2],
    depth_format: u8,
    primitive: u8,
}

struct ConfigurationSet {
    formats: [u8; 5],
    _configurations: Vec<Configuration>,
    _outputs: Vec<(usize, usize)>,
}

fn depth_keys() -> [MapDepthStencilKey; 5] {
    let first = [
        0, 0, 2, 1, 7, 0, 1, 1, 1, 3, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1,
    ];
    let mut second = first;
    second[..3].copy_from_slice(&[1, 1, 8]);
    let mut third = second;
    third[2] = 5;
    let mut fourth = third;
    fourth[..2].fill(0);
    fourth[13] = 3;
    let mut fifth = fourth;
    fifth[9] = 6;
    fifth[13] = 6;
    [first, second, third, fourth, fifth].map(MapDepthStencilKey::from_engine_bytes)
}

fn color_key(custom: bool) -> MapColorKey {
    let mut bytes = [0; 68];
    for row in bytes[4..].chunks_exact_mut(8) {
        row.copy_from_slice(&[0, 2, 1, 1, 2, 1, 1, 15]);
    }
    // ELF 0699C35E/367 loads this ordered key from the two retail literals.
    if custom {
        bytes[4..12].copy_from_slice(&[1, 2, 16, 1, 2, 1, 1, 7]);
    }
    MapColorKey::from_engine_bytes(bytes)
}

/// Stock fallback on 0, native rejoin at 0699BF19 on 1, invalid state on 2.
/// The byte-checked hook supplies the mapped title image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_pending181_im(image: *const u8) -> u32 {
    effect_bridge_result("startup callback im", || {
        ensure!(!image.is_null(), "missing title image");
        if unsafe { image.add(*IM_EFFECT).cast::<usize>().read_unaligned() } != 0 {
            return Ok(0);
        }
        let catalog = full_effects()?;
        if !catalog.contains_effect("im") {
            return Ok(0);
        }
        let readiness = catalog.prepare_effect("im")?;
        ensure!(
            std::ptr::eq(readiness.catalog(), catalog.effect_catalogs()[0]),
            "im was not selected from the original generation"
        );
        let mut active = IM.lock().ok().context("startup im lock poisoned")?;
        if let Some((previous_image, previous)) = &*active {
            ensure!(
                *previous_image == image.addr() && Arc::ptr_eq(previous, &readiness),
                "startup im generation changed"
            );
        } else {
            *active = Some((image.addr(), readiness));
        }
        Ok(1)
    })
    .unwrap_or(2)
}

impl MirrorInputs {
    fn prepare(image: usize, generation: Arc<FullEffectCatalog>) -> Result<Self> {
        let readiness = generation.prepare_effect("deferred_mirror")?;
        let effect = readiness
            .effect("deferred_mirror")
            .context("missing mirror readiness")?;
        let bytes = readiness.catalog().bytes();
        let selectors = SELECTORS.map(|(hash, _)| {
            effect
                .techniques
                .iter()
                .find(|row| name_hash(&bytes[row.name.clone()]) == hash)
                .map_or(0xff, |row| row.ordinal as u8)
        });
        ensure!(
            std::ptr::eq(readiness.catalog(), generation.effect_catalogs()[1]),
            "mirror was not selected from the full generation"
        );
        Ok(Self {
            image,
            generation,
            readiness,
            selectors,
            depth: depth_keys(),
            color: color_key(true),
            _vertex_element: 0x300,
            recipes: None,
        })
    }

    fn configurations(&self, formats: [u8; 5]) -> Result<ConfigurationSet> {
        let [
            pre_depth,
            shared_color,
            classified_color,
            post_depth,
            postfx_color,
        ] = formats;
        let effect = self
            .readiness
            .effect("deferred_mirror")
            .context("missing mirror effect")?;
        // The classified state comes from ELF 0252C488..0252C4D8, not from
        // the attachment or either of the two depth keys published here.
        let classified_depth = MapDepthStencilKey::from_engine_bytes([
            1, 0, 3, 0, 255, 255, 1, 1, 1, 8, 1, 1, 1, 8, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1,
        ]);
        let mask_all = color_key(false);
        let mut configurations = Vec::with_capacity(38);
        let mut outputs = Vec::with_capacity(38);
        let mut add = |group: usize,
                       variation,
                       destination,
                       depth,
                       color,
                       raster: usize,
                       colors,
                       depth_format|
         -> Result<()> {
            let pass = effect
                .pass(usize::from(self.selectors[group]), variation)
                .context("missing selected deferred mirror graphics pass")?;
            let record = &self.readiness.catalog().bytes()[pass.record.clone()];
            ensure!(
                matches!(
                    pass.stages,
                    PassStages::Graphics {
                        fragment: Some(_),
                        ..
                    }
                ) && record.len() == 24
                    && record[0xa] & 15 == 0,
                "deferred mirror pass needs an untranslated stage or override"
            );
            let key = Configuration {
                pass: pass.ordinal,
                depth,
                color,
                raster: RETAIL_RASTER_DEFAULTS[raster],
                color_formats: colors,
                depth_format,
                primitive: 4,
            };
            let index = configurations
                .iter()
                .position(|old| *old == key)
                .unwrap_or_else(|| {
                    let index = configurations.len();
                    configurations.push(key);
                    index
                });
            outputs.push((destination, index));
            Ok(())
        };
        let default_depth = |row: usize| Depth::Default(RETAIL_DEPTH_ONLY_DEFAULTS[row]);
        for (variation, default) in [7, 6].into_iter().enumerate() {
            add(
                0,
                variation,
                (sv_core::sym!("Pending181MirrorDestinationDepthOnly") + 0x10000) + variation * 8,
                default_depth(default),
                mask_all,
                0,
                [0; 2],
                pre_depth,
            )?;
        }
        for variation in 0..30 {
            add(
                1,
                variation,
                (sv_core::sym!("Pending181MirrorDestinationClassified") + 0x10000) + variation * 8,
                Depth::Custom(classified_depth),
                mask_all,
                1,
                [shared_color, classified_color],
                pre_depth,
            )?;
        }
        for (variation, color) in [mask_all, self.color].into_iter().enumerate() {
            add(
                2,
                variation,
                (sv_core::sym!("Pending181MirrorDestinationPost") + 0x10000) + variation * 8,
                Depth::Custom(self.depth[3 + variation]),
                color,
                0,
                [shared_color, 0],
                post_depth,
            )?;
        }
        for variation in 0..4 {
            add(
                3,
                variation,
                (sv_core::sym!("Pending181MirrorDestinationPostfx") + 0x10000) + variation * 8,
                default_depth(7),
                mask_all,
                1,
                [postfx_color, 0],
                0,
            )?;
        }
        Ok(ConfigurationSet {
            formats,
            _configurations: configurations,
            _outputs: outputs,
        })
    }
}

/// Stock fallback on 0, native rejoin at 0699C3AE on 1, invalid state on 2.
/// The byte-checked hook supplies the mapped title image and publication cells.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_pending181_mirror(image: *mut u8) -> u32 {
    effect_bridge_result("startup deferred mirror declaration", || {
        ensure!(!image.is_null(), "missing title image");
        if unsafe { image.add(*MIRROR_EFFECT).cast::<usize>().read_unaligned() } != 0 {
            return Ok(0);
        }
        let generation = full_effects()?;
        if !generation.contains_effect("deferred_mirror") {
            return Ok(0);
        }
        let mut active = MIRROR.lock().ok().context("mirror lock poisoned")?;
        if let Some(previous) = &*active {
            ensure!(
                previous.image == image.addr() && Arc::ptr_eq(&previous.generation, &generation),
                "mirror catalog generation changed"
            );
        } else {
            *active = Some(MirrorInputs::prepare(image.addr(), generation)?);
        }
        let owner = active.as_ref().context("missing mirror owner")?;
        for ((_, rva), selector) in (*SELECTORS).into_iter().zip(owner.selectors) {
            unsafe { image.add(rva).write(selector) };
        }
        for (class, hash, rva) in *SEMANTICS {
            let id = owner.generation.semantics().lookup(class, hash);
            unsafe {
                image
                    .add(rva)
                    .cast::<u16>()
                    .write_unaligned(id.map_or(0, SemanticId::value))
            };
        }
        skylinevice_startup_pending181_mirror_native.store(1, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}

/// Header byte `+0x13` of the engine view record a mirror slot holds: the field the stock
/// view wrappers read (`movzx eax, byte [r15+13h]` at 064AE3A8..064AE7D5). Phase 2 (family
/// 'world'): the attachments and views are stock records whose native halves the keyed-target
/// and texture-family owners key by record, so the CPU field is read, never a descriptor word.
fn view_header_format(slot: usize, record: usize) -> Result<u8> {
    ensure!(record != 0, "deferred mirror slot {slot:#x} holds no view record");
    Ok(unsafe { ((record + 0x13) as *const u8).read() })
}

/// Stock fallback on 0, native rejoin at 0699C9FC on 1, invalid state on 2.
/// The byte-checked hook supplies the mapped title image. Formats come
/// from the engine view records in the original slots.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_pending181_mirror_recipes(
    image: *const u8,
) -> u32 {
    effect_bridge_result("startup deferred mirror configurations", || {
        ensure!(!image.is_null(), "missing title image");
        if skylinevice_startup_pending181_mirror_native.load(Ordering::Acquire) == 0 {
            return Ok(0);
        }
        let current = usize::from(unsafe { image.add((sv_core::sym!("Pending181MirrorSkylinevicePreparePending181MirrorRecipesImageOperand1") + 0x10000)).read() });
        ensure!(current < 2, "invalid deferred mirror color slot");
        let mut formats = [0; 5];
        for (format, slot) in formats.iter_mut().zip([
            sv_core::sym!("Row181MirrorBuildGlobal106"), sv_core::sym!("Pending181MirrorFormatSlot1"),
            sv_core::sym!("Pending181MirrorFormatSlot2"), sv_core::sym!("Pending181MirrorFormatSlot3"),
            sv_core::sym!("Pending181MirrorFormatSlot4") + current * 8,
        ]) {
            let token = unsafe { image.add(slot + 0x10000).cast::<usize>().read_unaligned() };
            *format = view_header_format(slot, token)?;
        }
        let mut active = MIRROR.lock().ok().context("mirror lock poisoned")?;
        let owner = active.as_mut().context("missing mirror owner")?;
        ensure!(owner.image == image.addr(), "mirror image changed");
        if owner.recipes.as_ref().is_none_or(|old| old.formats != formats) {
            let recipes = owner.configurations(formats)?;
            eprintln!(
                "SkylineVice retained {} deferred mirror CPU configurations, view formats {formats:02x?}",
                recipes._configurations.len()
            );
            owner.recipes = Some(recipes);
        }
        Ok(1)
    })
    .unwrap_or(2)
}
