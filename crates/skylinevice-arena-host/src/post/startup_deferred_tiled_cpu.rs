//! CPU state for the mounted deferred_tiled declaration and its five warmups.

use crate::startup_deferred_cpu_recipes::{FixedDescriptor, PipelineState};
use crate::startup_deferred_tiled::{DeferredTiled, deferred_tiled};
use sv_effects::startup_effect_semantics::SemanticId;
use sv_core::startup_guard_log::effect_bridge_result;
use sv_frame::startup_scene_registry::startup_scene_read_only_depth_format;
use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::{Arc, Mutex};

const ELF_TO_PE: usize = 0x10000;
static SEMANTIC_BASE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("DeferredTiledCpuSemanticBase0B3EFA92")
    });
const PASS_SIZE: usize = 24;
const SEMANTIC_HASHES: [u32; 28] = [
    0x9eb5bdac, 0xcff11ca5, 0x484c25a3, 0xb17ea41a, 0x369ebb4c, 0xb87e0063, 0xeae0f4ac, 0x0c4be853,
    0x399dc835, 0x28d0e44f, 0x95b220dd, 0x82c35a4d, 0x8e513f83, 0x7c3b9b58, 0xceb1404a, 0x0ca3bc2e,
    0xc5cd6a61, 0x03445ccd, 0x1b4d1415, 0x530050b6, 0x0f4819a5, 0x79c314c3, 0x5ec83125, 0x29ce61ec,
    0x54c16767, 0x8a3dfee3, 0x0dd80316, 0x392a1405,
];
// The ranges are in the stock slot order. The two class-3 calls publish in
// reverse slot order at 0394C203 (+C8) and 0394C213 (+C6).
const FIXED_SLOT_COUNT: usize = 6;
static FIXED_SLOTS: std::sync::LazyLock<[usize; FIXED_SLOT_COUNT]> =
    std::sync::LazyLock::new(|| {
        [
            sv_core::sym!("DeferredTiledCpuFixedSlots10B3EFACA"),
            sv_core::sym!("DeferredTiledCpuFixedSlots20B3EFACC"),
            sv_core::sym!("DeferredTiledCpuFixedSlots30B3EFACD"),
            sv_core::sym!("DeferredTiledCpuFixedSlots40B3EFACE"),
            sv_core::sym!("DeferredTiledCpuFixedSlots50B3EFAD0"),
            sv_core::sym!("DeferredTiledCpuFixedSlots60B3EFAD2"),
        ]
    });
static WARMUPS: std::sync::LazyLock<[(usize, u8); 5]> = std::sync::LazyLock::new(|| {
    [
        (sv_core::sym!("DeferredTiledCpuWarmups10B3EFC60"), 8),
        (sv_core::sym!("DeferredTiledCpuWarmups20B3EFC68"), 1),
        (sv_core::sym!("DeferredTiledCpuWarmups30B3EFC70"), 5),
        (sv_core::sym!("DeferredTiledCpuWarmups40B3EFC78"), 7),
        (sv_core::sym!("DeferredTiledCpuWarmups50B3EFC80"), 3),
    ]
});

pub(crate) struct TiledSemantic {
    pub(crate) class: u8,
    pub(crate) hash: u32,
    pub(crate) stock: u16,
    pub(crate) mounted: Option<SemanticId>,
}

pub(crate) struct TiledFixed {
    pub(crate) id: u16,
    pub(crate) descriptor: FixedDescriptor,
}

pub(crate) struct TiledStartupState {
    declaration: Arc<DeferredTiled>,
    pub(crate) semantics: [TiledSemantic; SEMANTIC_HASHES.len()],
    pub(crate) fixed: [TiledFixed; FIXED_SLOT_COUNT],
    /// Stock config search at 0394C3D7..0394C47A, including its default.
    pub(crate) scalar: f32,
}

pub(crate) struct TiledRecipe {
    pub(crate) selector: u8,
    pub(crate) variation: u8,
    pub(crate) state: PipelineState,
    pub(crate) startup: Arc<TiledStartupState>,
    record: Range<usize>,
}

impl TiledRecipe {
    pub(crate) fn pass_record(&self) -> &[u8] {
        let (catalog, _) = self.startup.declaration.effect();
        &catalog.bytes()[self.record.clone()]
    }
}

#[derive(Default)]
struct Bank {
    pending: [Option<FixedDescriptor>; FIXED_SLOT_COUNT],
    state: Option<Arc<TiledStartupState>>,
    recipes: BTreeMap<usize, Arc<TiledRecipe>>,
}

static BANKS: Mutex<BTreeMap<usize, Bank>> = Mutex::new(BTreeMap::new());

fn banks() -> Result<std::sync::MutexGuard<'static, BTreeMap<usize, Bank>>> {
    BANKS
        .lock()
        .map_err(|_| anyhow::anyhow!("deferred tiled CPU owner lock poisoned"))
}

pub(crate) fn tiled_recipe(image: usize, slot: usize) -> Result<Option<Arc<TiledRecipe>>> {
    Ok(banks()?
        .get(&image)
        .and_then(|bank| bank.recipes.get(&slot))
        .cloned())
}

unsafe fn read<T: Copy>(pointer: usize, offset: usize) -> T {
    unsafe {
        (pointer as *const u8)
            .add(offset)
            .cast::<T>()
            .read_unaligned()
    }
}

unsafe fn global<T: Copy>(image: usize, elf: usize) -> T {
    unsafe { read(image, elf + ELF_TO_PE) }
}

/// The checked cuts lend the stack descriptor just before each stock interner.
/// This bridge does not enter the stock interner or touch its lock or ID.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_capture_deferred_tiled_fixed(
    image: usize,
    index: usize,
    descriptor: usize,
) -> u32 {
    effect_bridge_result("capture deferred tiled fixed state", || {
        if deferred_tiled(image)?.is_none() {
            return Ok(0);
        }
        ensure!(descriptor != 0, "missing tiled fixed state descriptor");
        let value = match index {
            0 | 3 => FixedDescriptor::DepthStencil(unsafe { read(descriptor, 0) }),
            1 | 2 | 4 => FixedDescriptor::Rasterizer(unsafe { read(descriptor, 0) }),
            5 => FixedDescriptor::Blend(unsafe { read(descriptor, 0) }),
            _ => anyhow::bail!("unexpected deferred tiled fixed key"),
        };

        let mut banks = banks()?;
        let bank = banks.entry(image).or_default();
        if index == 0 {
            bank.pending = Default::default();
        }
        if bank.pending[index].is_some() {
            // The interner ran this key again before the publication: the latest descriptor wins.
            sv_core::startup_guard_log::observe_once("deferred tiled fixed key repeated", index as u64, || {
                format!("deferred tiled fixed key {index} captured twice before publication; latest kept")
            });
        }
        bank.pending[index] = Some(value);
        Ok(1)
    })
    .unwrap_or(2)
}

/// Follow the last scalar store. Both graph reservation predicates and all
/// existing host array reallocation and zero-fill operations run in stock.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_deferred_tiled_cpu(image: usize) -> u32 {
    effect_bridge_result("publish deferred tiled CPU state", || {
        let Some(declaration) = deferred_tiled(image)? else {
            banks()?.remove(&image);
            return Ok(0);
        };
        let mut banks = banks()?;
        let bank = banks
            .get_mut(&image)
            .context("missing deferred tiled fixed state")?;
        let descriptors = bank.pending.each_ref().map(Option::as_ref);
        ensure!(
            descriptors.iter().all(Option::is_some),
            "incomplete deferred tiled fixed state"
        );
        let fixed = std::array::from_fn(|index| {
            let slot = FIXED_SLOTS[index];
            let id = unsafe {
                if matches!(index, 1 | 2 | 4) {
                    u16::from(global::<u8>(image, slot))
                } else {
                    global(image, slot)
                }
            };
            TiledFixed {
                id,
                descriptor: descriptors[index].unwrap().clone(),
            }
        });
        let semantics = std::array::from_fn(|index| {
            let hash = SEMANTIC_HASHES[index];
            let class = match index {
                0..=6 => 0,
                7..=25 => 1,
                _ => 3,
            };
            TiledSemantic {
                class,
                hash,
                stock: unsafe { global(image, *SEMANTIC_BASE + index * 2) },
                mounted: declaration.semantics().lookup(class, hash),
            }
        });
        bank.state = Some(Arc::new(TiledStartupState {
            declaration,
            semantics,
            fixed,
            scalar: unsafe {
                global(
                    image,
                    sv_core::sym!("DeferredTiledCpuTiledScalarCell0A90E170"),
                )
            },
        }));
        bank.recipes.clear();
        Ok(1)
    })
    .unwrap_or(2)
}

unsafe fn wrapper_format(image: usize, slot: usize) -> Result<u8> {
    let root = unsafe { global::<usize>(image, slot) };
    ensure!(
        root != 0,
        "missing stock deferred tiled format owner {slot:#x}"
    );
    Ok(unsafe { read(root, 0x13) })
}

fn recipe_range(declaration: &DeferredTiled, selector: u8, variation: u8) -> Result<Range<usize>> {
    let (catalog, effect) = declaration.effect();
    let rows = catalog.bytes()[effect.techniques.clone()]
        .as_chunks::<4>()
        .0;
    let word = rows
        .get(usize::from(selector))
        .copied()
        .map(u32::from_le_bytes)
        .context("missing initial deferred tiled technique")?;
    let first = ((word >> 15) & 0x1ff) as usize;
    let count = (word >> 24) as usize;
    ensure!(
        usize::from(variation) < count,
        "missing deferred tiled variation {variation}"
    );
    let start = effect.passes.start + (first + usize::from(variation)) * PASS_SIZE;
    ensure!(
        start + PASS_SIZE <= effect.passes.end,
        "deferred tiled pass outside effect"
    );
    Ok(start..start + PASS_SIZE)
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_deferred_tiled_recipes(image: usize) -> u32 {
    effect_bridge_result("prepare deferred tiled CPU recipes", || {
        let Some(declaration) = deferred_tiled(image)? else {
            return Ok(0);
        };
        let mut banks = banks()?;
        let bank = banks
            .get_mut(&image)
            .context("missing deferred tiled CPU owner")?;
        let startup = bank
            .state
            .as_ref()
            .context("missing published deferred tiled fixed state")?;
        ensure!(
            Arc::ptr_eq(&declaration, &startup.declaration),
            "deferred tiled declaration generation changed"
        );
        let selector = declaration.selectors()[0];
        let depth_slot = sv_core::sym!("g_retailSceneReconstructionDepth11Alias");
        let depth_publication = unsafe { global(image, depth_slot) };
        let depth_format = match startup_scene_read_only_depth_format(depth_publication)? {
            Some(format) => format,
            None => unsafe { wrapper_format(image, depth_slot) }?,
        };
        let first = PipelineState {
            layout: unsafe {
                global(
                    image,
                    sv_core::sym!("DeferredTiledCpuTiledLayoutCell0BF0BF50"),
                )
            },
            blend: startup.fixed[5].id,
            depth_stencil: startup.fixed[3].id,
            rasterizer: startup.fixed[4].id as u8,
            formats: [
                0,
                4,
                unsafe {
                    wrapper_format(
                        image,
                        sv_core::sym!("DeferredTiledCpuTiledLightingRoot0C042D10"),
                    )
                }?,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                depth_format,
            ],
        };
        let rest = PipelineState {
            layout: 0,
            blend: unsafe { global(image, sv_core::sym!("StartupColorMaskAllStateId")) },
            depth_stencil: startup.fixed[0].id,
            rasterizer: startup.fixed[2].id as u8,
            formats: [0, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        };
        let mut recipes = BTreeMap::new();
        for (index, (slot, variation)) in WARMUPS.iter().copied().enumerate() {
            recipes.insert(
                slot,
                Arc::new(TiledRecipe {
                    selector,
                    variation,
                    state: if index == 0 { first } else { rest },
                    startup: startup.clone(),
                    record: recipe_range(&declaration, selector, variation)?,
                }),
            );
        }
        bank.recipes = recipes;
        drop(banks);
        // The CS 5-278 screen bounds pipeline is built once here, outside the
        // bank lock; a failure is kept for its dispatch cut to report.
        crate::startup_deferred_tiled_bounds::prepare(image);
        crate::startup_deferred_tiled_masks::prepare(image);
        crate::startup_deferred_tiled_laser_fallback::prepare(image);
        Ok(1)
    })
    .unwrap_or(2)
}

/// r39-f1 static map of the binding sites inside 062F6D30: the pass each one
/// selects (technique 0 = TiledPixelTechnique via [0B3EFA90], technique 1 =
/// ComputeClassificationTechnique via [0B3EFA91]; variation = pass offset /
/// 0x18) and its sv-shader lowering status. The status comes from
/// target/wk-r39-f1/shader/lower-report.tsv on the local FXDB.
fn binding_site_role(site: usize) -> &'static str {
    match site {
        value if value == sv_core::sym!("SelectRetailDeferredTiledLaserRayPass") => {
            "compute 1/8|10 CS_LaserLightShadowRaytracing_109d5a62|8508aa62 (sv-shader: s_trap at 0xCC | decode)"
        }
        value if value == sv_core::sym!("SelectRetailTiledResetTilesMask") => {
            "compute 1/2 CS_ResetTilesMask (native owner \
                        skylinevice_dispatch_tiled_tile_masks replaces this guard)"
        }
        value if value == sv_core::sym!("SelectRetailDeferredTiledPortalPso") => {
            "draw 0/8 portal PSO select (native skip skylinevice_skip_tiled_portal_pso \
                        replaces this guard; the draw is guarded at 062FAD5A)"
        }
        value if value == sv_core::sym!("DeferredTiledCpuPortalDrawAnchor10") => {
            "draw 0/8 vs+ps_portal_volume, selected by 062F92FA..9324 \
                        (portal flag, light count, portal count); needs the native portal stream, \
                        attachments and pipeline (sv-shader: VS V# reformat at 0xE4, PS Wave64 v_cmp_lt_f32)"
        }
        value if value == sv_core::sym!("SelectRetailTiledResetShadowMaskScreenBounds") => {
            "compute 1/3 CS_ResetShadowMaskScreenBounds (sv-shader: lowers; native owner \
                        skylinevice_dispatch_tiled_screen_bounds replaces this guard when armed)"
        }
        value if value == sv_core::sym!("SelectRetailTiledDerivedLightClusters") => {
            "compute 1/6 CS_ComputeDerivedLightClusters (sv-shader: buffer_load_format_x texel binding 0)"
        }
        value if value == sv_core::sym!("SelectRetailTiledShadowMaskVTableOffsets") => {
            "compute 1/4 CS_ComputeShadowMaskVTableOffsets (sv-shader: decode branch target 0xAC)"
        }
        value if value == sv_core::sym!("SelectRetailDeferredTiledLaserFallback") => {
            "compute 1/7 CS_LaserLightShadowRaytracingFallback (sv-shader: lowers; native owner \
                        skylinevice_dispatch_tiled_laser_fallback replaces this guard when armed)"
        }
        value if value == sv_core::sym!("DeferredTiledCpuBindingsAnchor54") => {
            "draw 0/1,5,7,3 conservative point/capsule/quad/spot light proxies in 062FCD80 over the row 181 \
                        index roots (sv-shader: VS NGG v2/s6, PS decode branch target 0x14DC)"
        }
        _ => "unmapped site",
    }
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_guard_deferred_tiled_consumer(image: usize, site: usize) -> u32 {
    effect_bridge_result("guard deferred tiled runtime binding", || {
        ensure!(
            deferred_tiled(image)?.is_none(),
            "selected deferred tiled runtime binding at ELF {site:#x} requires native lowering: {}",
            binding_site_role(site)
        );
        Ok(0)
    })
    .unwrap_or(2)
}

/// Portal PSO cut at ELF 062F91B4. 062F91B4..91DD only binds the portal PSO
/// [0B3EFC60] (011EE9E0) and selects TiledPixelTechnique variation 8
/// (011DE090) for the draw. The engine decides whether to draw afterwards, at
/// 062F92FA..9324: byte 0BED56F3[dword 0E6B6FEC] != 0, [job] != 0, and dword
/// 0BED5700[idx*0x10690+0x10680] > 0. Only the taken branch enters 062FAD51,
/// the single entry of the portal-draw block (cut at 062FAD5A, after the PE's
/// fs:[0] TLS stub). That block jumps back to 062F932A
/// at 062FB543. The untaken path 062F932A..062F9B83 issues no draw or dispatch
/// (only 0023F890 access tags, the CPU light helper 01FA93A0, the assert
/// 08F68980 and the CPU formatter 008D9A60). The next pass binds its own
/// pipeline. A mounted native effect never publishes [0B3EFC60] (the
/// recipes cut keeps the stock pass table unpublished), so the stock bind
/// cannot replay. Skip it and rejoin at 062F91E2, and keep the portal draw
/// refused at 062FAD5A by the consumer guard. 0 = stock, 1 = skip, else trap.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_skip_tiled_portal_pso(image: usize) -> u32 {
    effect_bridge_result("deferred tiled portal PSO selection", || {
        if deferred_tiled(image)?.is_none() {
            return Ok(0);
        }
        // SAFETY: the byte-checked hook passes the mapped retail image base.
        let published = unsafe {
            ((image + ELF_TO_PE + sv_core::sym!("DeferredTiledCpuWarmups10B3EFC60"))
                as *const usize)
                .read_unaligned()
        };
        if published != 0 {
            // The stock bind would set console PSO state through the absent context; the portal draw
            // itself stays refused at 062FAD5A, so skipping the bind is still exact here.
            sv_core::startup_guard_log::observe_once("deferred tiled stock portal PSO", 0, || {
                format!("native deferred_tiled with a published stock portal PSO {published:#x}; bind skipped")
            });
        }
        Ok(1)
    })
    .unwrap_or(2)
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_deferred_tiled_cpu(image: usize) -> u32 {
    effect_bridge_result("retire deferred tiled CPU state", || {
        banks()?.remove(&image);
        Ok(1)
    })
    .unwrap_or(2)
}
