//! Deferred-lighting CPU selectors, fixed state and pass recipes.
use crate::startup_deferred_declarations::{
    DeferredDeclarations, DeferredEffect, deferred_declarations,
};
use sv_effects::startup_effect_readiness::{EffectReadiness, PassReadiness};
use sv_core::startup_guard_log::effect_bridge_result;
use anyhow::{Result, ensure};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use DeferredEffect::{
    Lighting, Shadowmask, Tiled, TiledGlobalGlints, TiledStandard, TiledUnderwater, TiledWetness,
};

const SHIFT: usize = 0x10000;
const LIGHTING_A: u32 = 0x3b21b8ef;
const LIGHTING_B: u32 = 0xfaffa222;
const LIGHTING_OBJECT: [u32; 5] = [0xf0e4acee, 0x41f65ccd, 0xd7d93608, 0x802e7f3f, 0x1cb69b68];
const TILED_SELECTORS: [(DeferredEffect, u32); 12] = [
    (Tiled, 0x7405de76),
    (Tiled, 0x7f773314),
    (Tiled, 0x3a3267ae),
    (TiledStandard, 0x93e87960),
    (TiledStandard, 0xea8f56de),
    (TiledWetness, 0x93e87960),
    (TiledWetness, 0xea8f56de),
    (TiledUnderwater, 0x93e87960),
    (TiledUnderwater, 0xea8f56de),
    (TiledGlobalGlints, 0x93e87960),
    (TiledGlobalGlints, 0xea8f56de),
    (Shadowmask, 0x0a1ed1cc),
];

#[derive(Clone, Debug)]
pub(crate) enum FixedDescriptor {
    DepthStencil([u8; 24]),
    Rasterizer([u8; 16]),
    Blend([u8; 68]),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PipelineState {
    /// CPU layout owner required by the original recipe.
    pub(crate) layout: usize,
    pub(crate) blend: u16,
    pub(crate) depth_stencil: u16,
    pub(crate) rasterizer: u8,
    pub(crate) formats: [u8; 11],
}

#[derive(Clone)]
pub(crate) struct DeferredRecipe {
    declarations: Arc<DeferredDeclarations>,
    pub(crate) kind: DeferredEffect,
    pub(crate) selector: Option<u8>,
    pub(crate) variation: usize,
    pub(crate) state: PipelineState,
}

impl DeferredRecipe {
    pub(crate) fn pass(&self) -> Option<(&EffectReadiness, &PassReadiness)> {
        let (readiness, effect) = self.declarations.effect(self.kind)?;
        Some((
            readiness,
            effect.pass(usize::from(self.selector?), self.variation)?,
        ))
    }
}

#[derive(Default)]
struct Bank {
    fixed: BTreeMap<usize, FixedDescriptor>,
    recipes: BTreeMap<usize, DeferredRecipe>,
}

static BANKS: Mutex<BTreeMap<usize, Bank>> = Mutex::new(BTreeMap::new());

fn banks() -> Result<std::sync::MutexGuard<'static, BTreeMap<usize, Bank>>> {
    BANKS
        .lock()
        .map_err(|_| anyhow::anyhow!("deferred CPU recipe owner lock poisoned"))
}

pub(crate) fn deferred_fixed_descriptor(
    image: usize,
    site: usize,
) -> Result<Option<FixedDescriptor>> {
    Ok(banks()?
        .get(&image)
        .and_then(|bank| bank.fixed.get(&site))
        .cloned())
}

pub(crate) fn deferred_recipe(image: usize, slot: usize) -> Result<Option<DeferredRecipe>> {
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

unsafe fn write<T>(pointer: usize, offset: usize, value: T) {
    unsafe {
        (pointer as *mut u8)
            .add(offset)
            .cast::<T>()
            .write_unaligned(value)
    }
}

unsafe fn global<T: Copy>(image: usize, elf: usize) -> T {
    unsafe { read(image, elf + SHIFT) }
}

fn lookup(declarations: &DeferredDeclarations, effect: DeferredEffect, hash: u32) -> u8 {
    declarations.technique(effect, hash).unwrap_or(0xff)
}

// Only the CPU interning calls in the checked deferred startup paths call this
// bridge. Their stock interning still supplies the original renderer IDs.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_capture_deferred_fixed_state(
    image: usize,
    site: usize,
    descriptor: usize,
    class: u32,
) -> u32 {
    effect_bridge_result("capture deferred fixed state", || {
        ensure!(descriptor != 0, "missing deferred fixed state descriptor");
        let value = match class {
            0 => FixedDescriptor::DepthStencil(unsafe { read(descriptor, 0) }),
            1 => FixedDescriptor::Rasterizer(unsafe { read(descriptor, 0) }),
            2 => FixedDescriptor::Blend(unsafe { read(descriptor, 0) }),
            _ => anyhow::bail!("unknown deferred fixed state class {class}"),
        };
        banks()?.entry(image).or_default().fixed.insert(site, value);
        Ok(1)
    })
    .unwrap_or(2)
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_deferred_cpu_selectors(
    image: usize,
    stage: u32,
    receiver: usize,
) -> u32 {
    effect_bridge_result("select deferred CPU techniques", || {
        let Some(declarations) = deferred_declarations(image)? else {
            return Ok(0);
        };
        let lighting = |hash| lookup(&declarations, Lighting, hash);
        match stage {
            0 => {} // Preserve the entry predicate for a mounted Lighting declaration.
            1 => unsafe {
                write(
                    image,
                    sv_core::sym!("DeferredCpuRecipesDeferredLightingSelectorA0B3EFA50") + SHIFT,
                    lighting(LIGHTING_A),
                );
                write(
                    image,
                    sv_core::sym!("DeferredCpuRecipesDeferredLightingSelectorB0B3EFA51") + SHIFT,
                    lighting(LIGHTING_B),
                );
            },
            2 => unsafe {
                write(
                    image,
                    sv_core::sym!("DeferredCpuRecipesDeferredCpuRecipesGlobal57") + SHIFT,
                    lighting(0x0ac75b06),
                )
            },
            3 => {
                ensure!(receiver != 0, "missing deferred lighting volume owner");
                unsafe { write(receiver, 6, lighting(0x6dca94ac)) };
            }
            4 => {
                ensure!(receiver != 0, "missing deferred lighting draw owner");
                unsafe { write(receiver, 0x7ff4, LIGHTING_OBJECT.map(lighting)) };
            }
            5 => unsafe {
                // 0252BD49..0252BD96 (skipped by this arm's rejoin at 0252BFC8): the six effect
                // pointer cells 0B9AAA10..0B9AAA38 are copied from the published declarations
                // 0B3EF9E0..0B3EFA08 (tiled_lighting .. shadowmask). Consumers (job 74 012059F0,
                // MainView 0369E590, DeferredTiled_FrameLighting 062F6D30) read them.
                for i in 0..6usize {
                    let effect: u64 = global(image, 0x0B3E_F9E0 + 8 * i);
                    write(image, 0x0B9A_AA10 + 8 * i + SHIFT, effect);
                }
                let selectors =
                    TILED_SELECTORS.map(|(kind, hash)| lookup(&declarations, kind, hash));
                write(
                    image,
                    sv_core::sym!("DeferredCpuRecipesDeferredShadowmaskSelectors0B9AAAF2") + SHIFT,
                    selectors,
                );
            },
            _ => anyhow::bail!("unexpected deferred selector stage {stage}"),
        }
        Ok(1)
    })
    .unwrap_or(2)
}

unsafe fn pipeline(packet: usize) -> PipelineState {
    unsafe {
        PipelineState {
            layout: read(packet, 8),
            blend: read(packet, 0x10),
            depth_stencil: read(packet, 0x12),
            rasterizer: read(packet, 0x14),
            formats: read(packet, 0x15),
        }
    }
}

unsafe fn root_format(image: usize, slot: usize) -> Result<u8> {
    let root = unsafe { global::<usize>(image, slot) };
    ensure!(
        root != 0,
        "missing original deferred format owner {slot:#x}"
    );
    Ok(unsafe { read(root, 0x13) })
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_deferred_cpu_recipes(
    image: usize,
    stage: u32,
    receiver: usize,
    packet: usize,
    blend: u16,
    format: u8,
) -> u32 {
    effect_bridge_result("prepare deferred CPU recipes", || {
        let Some(declarations) = deferred_declarations(image)? else {
            return Ok(0);
        };
        ensure!(packet != 0, "missing original deferred recipe frame");
        let mut recipes = Vec::new();
        let mut add = |slot, kind, hash, variation, state| {
            recipes.push((
                slot,
                DeferredRecipe {
                    declarations: declarations.clone(),
                    kind,
                    selector: declarations.technique(kind, hash),
                    variation,
                    state,
                },
            ));
        };
        match stage {
            // 0253089C. The six target roots are independently owned. Only the
            // live authored CPU format byte is read from each stock wrapper.
            0 => {
                let mut state = unsafe { pipeline(packet) };
                for (slot, root, hash, variant) in [
                    (
                        sv_core::sym!("DeferredCpuRecipesDeferredLightingRecipeAndRoot0B3EFA20"),
                        sv_core::sym!("g_retailScene256SquareFormat0AAttachment"),
                        LIGHTING_A,
                        0,
                    ),
                    (
                        sv_core::sym!("DeferredCpuRecipesDeferredLightingRecipeAndRoot0B3EFA28"),
                        sv_core::sym!("g_retailScene256SquareFormat1AAttachment"),
                        LIGHTING_A,
                        1,
                    ),
                    (
                        sv_core::sym!("DeferredCpuRecipesDeferredLightingRecipeAndRoot0B3EFA30"),
                        sv_core::sym!("g_retailScene256SquareFormat22Attachment"),
                        LIGHTING_A,
                        2,
                    ),
                    (
                        sv_core::sym!("DeferredCpuRecipesDeferredLightingRecipeAndRoot0B3EFA38"),
                        sv_core::sym!("g_retailScene64By2Attachment"),
                        LIGHTING_A,
                        3,
                    ),
                    (
                        sv_core::sym!("DeferredCpuRecipesDeferredLightingRecipeAndRoot0B3EFA48"),
                        sv_core::sym!("g_retailScene64SquareAttachment"),
                        LIGHTING_A,
                        4,
                    ),
                    (
                        sv_core::sym!("DeferredCpuRecipesDeferredLightingRecipeAndRoot0B3EFA40"),
                        sv_core::sym!("g_retailScene127By128Attachment"),
                        LIGHTING_B,
                        0,
                    ),
                ] {
                    state.formats[2] = unsafe { root_format(image, root) }?;
                    add(image + SHIFT + slot, Lighting, hash, variant, state);
                }
            }
            // 0252987F. Finish the same CPU recipe using the state IDs and
            // output format already selected by the stock caller.
            1 => {
                ensure!(receiver != 0, "missing deferred volume recipe owner");
                let state = PipelineState {
                    layout: unsafe {
                        global(
                            image,
                            sv_core::sym!("DeferredCpuRecipesDeferredObjectLightingLayout0E3D1ED0"),
                        )
                    },
                    blend,
                    depth_stencil: unsafe { read(receiver, 0x8a) },
                    rasterizer: unsafe {
                        global(
                            image,
                            sv_core::sym!(
                                "AvgLuminanceSkylinevicePublishStartupAvgLuminanceImageOperand1"
                            ),
                        )
                    },
                    formats: [0, 4, 0x0a, 0, 0, 0, 0, 0, 0, 0, format],
                };
                add(receiver + 8, Lighting, 0x6dca94ac, 0, state);
            }
            // 02529B57. Capture the selected caller's two blend states,
            // authored formats and nullable layout arguments.
            2 => {
                ensure!(
                    receiver != 0 && packet > 2,
                    "missing deferred draw recipe owner"
                );
                let mut state = unsafe { pipeline(packet) };
                add(receiver + 0x8000, Lighting, LIGHTING_OBJECT[1], 0, state);
                state.formats[2] = format;
                add(receiver + 0x8008, Lighting, LIGHTING_OBJECT[2], 0, state);
                state.formats[2] = unsafe { read(packet - 1, 0) };
                state.blend = unsafe { read(receiver, 0x7ffc) };
                add(receiver + 0x8010, Lighting, LIGHTING_OBJECT[3], 0, state);
                state.formats[2] = format;
                state.formats[1] = 0x11;
                state.blend = unsafe { global(image, sv_core::sym!("StartupColorMaskAllStateId")) };
                state.layout =
                    unsafe { global(image, sv_core::sym!("RetailImRectangleVertexRecipeOwner")) };
                add(receiver + 0x8018, Lighting, LIGHTING_OBJECT[4], 0, state);
                state.formats[2] = unsafe { read(packet - 2, 0) };
                state.formats[1] = 4;
                state.layout = 0;
                add(receiver + 0x8020, Lighting, LIGHTING_OBJECT[0], 0, state);
            }
            // 0252C542. The original loop interleaves eight selected methods
            // for each of thirty variations. Keep the original table ordering.
            3 => {
                let state = unsafe { pipeline(packet) };
                for variation in 0..30 {
                    for (group, &(kind, hash)) in TILED_SELECTORS[3..11].iter().enumerate() {
                        add(
                            image
                                + SHIFT
                                + sv_core::sym!(
                                    "DeferredCpuRecipesDeferredShadowmaskRecipeBank0B9AAED8"
                                )
                                + group * 0xf0
                                + variation * 8,
                            kind,
                            hash,
                            variation,
                            state,
                        );
                    }
                }
            }
            _ => anyhow::bail!("unexpected deferred recipe stage {stage}"),
        }
        banks()?.entry(image).or_default().recipes.extend(recipes);
        Ok(1)
    })
    .unwrap_or(2)
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_guard_deferred_cpu_recipe(image: usize, site: usize) -> u32 {
    effect_bridge_result("guard deferred CPU recipe consumer", || {
        if deferred_declarations(image)?.is_some() {
            anyhow::bail!("deferred recipe at ELF {site:#x} still requires native frame binding");
        }
        Ok(0)
    })
    .unwrap_or(2)
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_deferred_cpu_recipes(image: usize) -> u32 {
    effect_bridge_result("retire deferred CPU recipes", || {
        banks()?.remove(&image);
        Ok(1)
    })
    .unwrap_or(2)
}
