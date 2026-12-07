//! Original 025289C0 CPU recipe sweep for the typed main postfx declaration.

use super::{MAIN_PHASE, MAIN_ROOT, MAIN_SELECTOR, main_postfx};
use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_output::{startup_blur_effect::blur_recipe_inputs, startup_row179_recipe_states::Row179VertexLayout, startup_row179_recipe_states::common_vertex_layout};
use crate::startup_postfx_history_pair::postfx_history_views;
use crate::startup_targets::startup_display_direct::display_root;
use anyhow::{Context, Result, ensure};
use std::sync::Arc;

const SHIFT: usize = 0x10000;
static SCENE_COLOR: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("g_retailSceneTailPrimaryColorTarget"));
static FINAL_OUTPUT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("Row179DisplayDirectRow179DisplayDirectGlobal22")
    });
static MIXED_COLOR: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailSceneColorAttachment"));
static HISTORY: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailRow179FirstPostFxHistoryRoot"));
static MATRIX_DESTINATIONS: std::sync::LazyLock<[usize; 3]> = std::sync::LazyLock::new(|| {
    [
        sv_core::sym!("MainPostfxWarmupMatrixDestinations0B3D14D8"),
        sv_core::sym!("MainPostfxWarmupMatrixDestinations0B3D14E8"),
        sv_core::sym!("MainPostfxWarmupMatrixDestinations0B3D14F8"),
    ]
});

#[derive(Clone, Copy)]
pub(crate) enum Color {
    State(u16),
    Explicit([u8; 68]),
}

#[derive(Clone, Copy)]
pub(crate) struct Recipe {
    pub(crate) pass: usize,
    pub(crate) vertex: StageId,
    pub(crate) fragment: StageId,
    pub(crate) pass_record: [u8; 24],
    pub(crate) color: Color,
    pub(crate) depth: u16,
    pub(crate) raster: u8,
    pub(crate) topology: u8,
    pub(crate) attachments: Attachments,
}

#[derive(Clone, Copy)]
pub(crate) struct Attachments {
    pub(crate) selected: [u8; 8],
    pub(crate) alternate: Option<[u8; 8]>,
}

impl Attachments {
    fn single(selected: [u8; 8]) -> Self {
        Self {
            selected,
            alternate: None,
        }
    }

    fn pair(pair: [u8; 2], variant: usize) -> Self {
        let mut selected = [0; 8];
        selected[0] = pair[variant];
        let alternate = (pair[0] != pair[1]).then(|| {
            let mut formats = [0; 8];
            formats[0] = pair[1 - variant];
            formats
        });
        Self {
            selected,
            alternate,
        }
    }
}

pub(crate) struct BlurMatrix {
    pub(crate) destination: usize,
    // Outer format index, inner mask index, blur operation. The two stock
    // configurations per entry use identical inputs at these three call sites.
    pub(crate) recipes: Vec<Option<Recipe>>,
}

pub(crate) struct MainPostfxWarmup {
    pub(crate) layout: Row179VertexLayout,
    pub(crate) blur_effect: Arc<EffectReadiness>,
    pub(crate) blur_matrices: [BlurMatrix; 3],
    pub(crate) core: [Option<Recipe>; 33],
    pub(crate) alternates: [(usize, Option<Recipe>); 7],
    pub(crate) output_variant: usize,
}

#[derive(Clone, Copy)]
struct State {
    color: Color,
    depth: u16,
    raster: u8,
}

fn duplicate(format: u8) -> [u8; 2] {
    [format; 2]
}

unsafe fn read<T: Copy>(image: *const u8, elf: usize) -> T {
    unsafe { image.add(elf + SHIFT).cast::<T>().read_unaligned() }
}

// A legacy wrapper may still carry authentic metadata for a native planner
// root. This sweep reads only its format byte, never storage or descriptors.
unsafe fn bank_format(image: *const u8, slot: usize) -> Result<u8> {
    if let Some(root) = display_root(image, slot)? {
        return Ok(root.engine_format());
    }
    let wrapper = unsafe { read::<*const u8>(image, slot) };
    if wrapper.is_null() && slot == *HISTORY && postfx_history_views(image.addr()).is_some() {
        return Ok(2);
    }
    ensure!(!wrapper.is_null(), "missing postfx format source {slot:#x}");
    let format = unsafe { wrapper.add(0x13).read() };
    ensure!(
        (2..=0x76).contains(&format),
        "invalid postfx format {format:#x} at {slot:#x}"
    );
    Ok(format)
}

fn build_recipe(
    effect: &EffectReadiness,
    name: &str,
    selector: u8,
    variation: usize,
    state: State,
    attachments: Attachments,
    explicit: Option<[u8; 68]>,
) -> Result<Option<Recipe>> {
    if selector == u8::MAX {
        return Ok(None);
    }
    let effect_entry = effect.effect(name).context("missing warmup effect")?;
    let technique = effect_entry
        .techniques
        .get(usize::from(selector))
        .context("invalid warmup selector")?;
    ensure!(
        ((technique.word >> 15) & 0x1ff) as usize == technique.passes.start,
        "unexpected {name} pass base"
    );
    let pass = effect_entry
        .pass(usize::from(selector), variation)
        .context("invalid warmup variation")?;
    // Retail leaves +C78 empty for compute passes and declines graphics
    // configurations without a linked fragment program.
    let PassStages::Graphics {
        vertex,
        fragment: Some(fragment),
        ..
    } = pass.stages
    else {
        return Ok(None);
    };
    let pass_record: [u8; 24] = effect.catalog().bytes()[pass.record.clone()]
        .try_into()
        .context("unexpected postfx pass record size")?;
    let mut state = state;
    let flags = pass_record[10];
    if flags & 1 != 0 {
        state.raster = pass_record[6];
    }
    if flags & 2 != 0 {
        state.depth = u16::from(pass_record[7]) + u16::from(flags & 0x40) * 4;
    }
    if flags & 4 != 0 {
        state.color = Color::State(u16::from(pass_record[8]) + u16::from(flags & 0x80) * 2);
    }
    Ok(Some(Recipe {
        pass: pass.ordinal,
        vertex,
        fragment,
        pass_record,
        color: explicit.map_or(state.color, Color::Explicit),
        depth: state.depth,
        raster: state.raster,
        topology: 4,
        attachments,
    }))
}

unsafe fn prepare(
    image: *const u8,
    postfx: &EffectReadiness,
    selector: u8,
) -> Result<MainPostfxWarmup> {
    let output_variant =
        usize::from(unsafe { read::<u8>(image, sv_core::sym!("DisplayDirectColorMode")) });
    ensure!(
        output_variant <= 1,
        "invalid original postfx output selector {output_variant}"
    );
    let layout = common_vertex_layout(image.addr())?;
    let default = State {
        color: Color::State(unsafe {
            read(image, sv_core::sym!("MainPostfxWarmupGlobal0A91CCD6"))
        }),
        depth: unsafe { read(image, sv_core::sym!("MainPostfxWarmupGlobal0A91CCD8")) },
        raster: unsafe {
            read(
                image,
                sv_core::sym!("HeatHazeSkylinevicePublishStartupHeatHazeImageOperand1"),
            )
        },
    };
    let blur = blur_recipe_inputs()?;
    ensure!(
        unsafe { read::<usize>(image, sv_core::sym!("RetailBlurFiltersOwner")) } == blur.receiver,
        "postfx BlurFilters receiver changed"
    );
    let display = unsafe { read::<u32>(image, sv_core::sym!("MainPostfxWarmupGlobal0E7BBBAC")) };
    ensure!(
        display <= 3,
        "unsupported postfx display table index {display}"
    );
    let display_format = unsafe {
        read::<u8>(
            image,
            sv_core::sym!("MainPostfxWarmupTable09E807A0") + 40 * display as usize + 0x20,
        )
    };
    let first = unsafe {
        bank_format(
            image,
            sv_core::sym!("Row179DisplayDirectRow179DisplayDirectGlobal54"),
        )
    }?;
    let second = unsafe {
        bank_format(
            image,
            sv_core::sym!("Row179DisplayDirectRow179DisplayDirectGlobal14"),
        )
    }?;
    let third = unsafe { bank_format(image, sv_core::sym!("DisplayDirectFactoryCell68")) }?;
    let blur_formats = [
        [[0x1c, display_format], [0x18, 0x1a], duplicate(first)],
        [duplicate(0x0a); 3],
        [duplicate(0x1c), duplicate(second), duplicate(third)],
    ];
    let blur_selector = blur
        .selector(0x1c)
        .context("missing default BlurFilters selector")?;
    let blur_depth = unsafe { read(image, sv_core::sym!("WitnessR25WitnessGenG174")) };
    let blur_raster = unsafe {
        read(
            image,
            sv_core::sym!("AvgLuminanceSkylinevicePublishStartupAvgLuminanceImageOperand1"),
        )
    };
    let blur_colors = [
        Color::State(unsafe { read(image, sv_core::sym!("StartupBlendPreset2StateId")) }),
        Color::State(unsafe { read(image, sv_core::sym!("StartupColorMaskAllStateId")) }),
        Color::Explicit(blur.color_key),
    ];
    let mut blur_matrices = MATRIX_DESTINATIONS.map(|destination| BlurMatrix {
        destination,
        recipes: Vec::with_capacity(3 * 3 * 51),
    });
    for (matrix, keys) in blur_matrices.iter_mut().zip(blur_formats) {
        for pair in keys {
            for color in blur_colors {
                let mut state = State {
                    color,
                    depth: blur_depth,
                    raster: blur_raster,
                };
                // The base BlurFilters pass applies its fixed-state overrides
                // before each operation can apply its own overrides.
                if let Some(base) = build_recipe(
                    &blur.readiness,
                    "BlurFilters",
                    blur_selector,
                    0,
                    state,
                    Attachments::single([0; 8]),
                    None,
                )? {
                    state = State {
                        color: base.color,
                        depth: base.depth,
                        raster: base.raster,
                    };
                }
                for operation in 0..51 {
                    let chosen = blur
                        .selector(0x0c + operation * 8)
                        .context("missing BlurFilters operation slot")?;
                    matrix.recipes.push(build_recipe(
                        &blur.readiness,
                        "BlurFilters",
                        chosen,
                        0,
                        state,
                        Attachments::pair(pair, output_variant),
                        None,
                    )?);
                }
            }
        }
    }

    let mut core = [None; 33];
    let special = unsafe {
        [
            bank_format(
                image,
                sv_core::sym!("Row179DisplayDirectRow179DisplayDirectGlobal10"),
            )?,
            bank_format(
                image,
                sv_core::sym!("Row179DisplayDirectRow179DisplayDirectGlobal27"),
            )?,
            bank_format(image, sv_core::sym!("DisplayDirectFactoryCell127"))?,
        ]
    };
    for (pass, recipe) in core.iter_mut().enumerate() {
        if pass == 30 {
            continue;
        } // 02528AEF skips the original slot.
        let attachments = if (14..=17).contains(&pass) {
            let [a, b, c] = special;
            Attachments::single([a, b, if pass < 16 { 0 } else { c }, 0, 0, 0, 0, 0])
        } else {
            let slot = if (12..=32).contains(&pass) {
                let slot: usize = unsafe {
                    read(
                        image,
                        sv_core::sym!("MainPostfxWarmupGlobal0A2DEB48") + (pass - 12) * 8,
                    )
                };
                slot.checked_sub(image.addr() + SHIFT)
                    .context("invalid postfx format table reference")?
            } else {
                *SCENE_COLOR
            };
            ensure!(
                [
                    *SCENE_COLOR,
                    *FINAL_OUTPUT,
                    *MIXED_COLOR,
                    *HISTORY,
                    sv_core::sym!("Row179DisplayDirectRow179DisplayDirectGlobal10"),
                    sv_core::sym!("Row179DisplayDirectRow179DisplayDirectGlobal14")
                ]
                .contains(&slot),
                "unexpected postfx format table slot {slot:#x}"
            );
            let wrapper = unsafe { read::<usize>(image, slot) };
            let same = |other| wrapper != 0 && wrapper == unsafe { read::<usize>(image, other) };
            let pair = if slot == *MIXED_COLOR || same(*MIXED_COLOR) {
                [0x1c, 0x1a]
            } else if [*SCENE_COLOR, *FINAL_OUTPUT].contains(&slot)
                || same(*SCENE_COLOR)
                || same(*FINAL_OUTPUT)
            {
                [0x18, 0x1a]
            } else {
                duplicate(unsafe { bank_format(image, slot) }?)
            };
            Attachments::pair(pair, output_variant)
        };
        *recipe = build_recipe(postfx, "postfx", selector, pass, default, attachments, None)?;
    }

    let mut explicit = [0; 68];
    explicit[5..37].copy_from_slice(&unsafe {
        read::<[u8; 32]>(image, sv_core::sym!("MainPostfxWarmupTable09C86180"))
    });
    let repeated =
        unsafe { read::<[u8; 8]>(image, sv_core::sym!("MainPostfxWarmupTable09C93CE0")) };
    explicit[37..45].copy_from_slice(&repeated);
    explicit[45..53].copy_from_slice(&repeated);
    explicit[53..61].copy_from_slice(&0x000f_0101_0201_0102_u64.to_le_bytes());
    explicit[61..65].copy_from_slice(&0x0201_0102_u32.to_le_bytes());
    explicit[65..68].copy_from_slice(&[1, 1, 0x0f]);
    let default_pair = [0x18, 0x1a];
    let display_override = unsafe {
        read::<u8>(
            image,
            sv_core::sym!("RendererConfiguredSecondaryOutputEnable"),
        )
    } != 0;
    let blend_format = if display_override {
        unsafe { read(image, sv_core::sym!("MainPostfxWarmupGlobal0E7BBB40")) }
    } else {
        0x1c
    };
    let configured =
        unsafe { read::<[u8; 2]>(image, sv_core::sym!("MainPostfxWarmupGlobal0B3D14D2")) };
    let extra_enabled =
        unsafe { read::<u8>(image, sv_core::sym!("MainPostfxWarmupGlobal0B3D14D4")) } != 0;
    let alternate = if extra_enabled { default_pair } else { [0, 0] };
    let mut alternates = [(0, None); 7];
    for (out, (slot, variation, pair, blend)) in alternates.iter_mut().zip([
        (
            sv_core::sym!("MainPostfxWarmupGlobal0B3D1518"),
            26,
            default_pair,
            None,
        ),
        (
            sv_core::sym!("MainPostfxWarmupGlobal0B3D1508"),
            30,
            default_pair,
            Some(explicit),
        ),
        (
            sv_core::sym!("MainPostfxWarmupGlobal0B3D1510"),
            25,
            duplicate(blend_format),
            Some(explicit),
        ),
        (
            sv_core::sym!("MainPostfxWarmupGlobal0B3D1520"),
            29,
            configured,
            None,
        ),
        (
            sv_core::sym!("MainPostfxWarmupGlobal0B3D1530"),
            27,
            configured,
            None,
        ),
        (
            sv_core::sym!("MainPostfxWarmupGlobal0B3D1528"),
            29,
            alternate,
            None,
        ),
        (
            sv_core::sym!("MainPostfxWarmupGlobal0B3D1538"),
            27,
            alternate,
            None,
        ),
    ]) {
        *out = (
            slot,
            build_recipe(
                postfx,
                "postfx",
                selector,
                variation,
                default,
                Attachments::pair(pair, output_variant),
                blend,
            )?,
        );
    }
    Ok(MainPostfxWarmup {
        layout,
        blur_effect: blur.readiness,
        blur_matrices,
        core,
        alternates,
        output_variant,
    })
}

/// The byte-checked hook at ELF 02522879 calls this with the mapped PE base
/// after the original declaration, state and display bank producers.
///
/// # Safety
/// The title image and the published stock format wrappers must remain valid
/// for the call, under the stock startup/rebuild serialization.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_main_postfx_warmup(
    image: *const u8,
) -> u32 {
    effect_bridge_result("main postfx startup warmup", || {
        ensure!(!image.is_null(), "missing postfx title image");
        let Some(owner) = main_postfx(image.addr()) else { return Ok(0); };
        ensure!(unsafe { image.add(MAIN_ROOT).cast::<usize>().read_unaligned() } == 0,
            "ambiguous stock and native postfx warmup owner");
        let phase = unsafe { image.add(MAIN_PHASE).cast::<u32>().read_unaligned() };
        let selector = unsafe { image.add(MAIN_SELECTOR).read() };
        if phase == 3 && selector == u8::MAX { return Ok(0); }
        ensure!(phase == 2 && selector != u8::MAX, "invalid main postfx warmup state");
        let mut published = owner.warmup.lock().map_err(|_| anyhow::anyhow!("postfx warmup lock poisoned"))?;
        let recipes = unsafe { prepare(image, &owner.readiness, selector) }?;
        eprintln!("SkylineVice retained main postfx warmup: {} core recipes, {} alternate recipes, three BlurFilters matrices",
            recipes.core.iter().flatten().count(), recipes.alternates.iter().filter(|(_, recipe)| recipe.is_some()).count());
        *published = Some(Arc::new(recipes));
        Ok(1)
    }).unwrap_or(2)
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_reset_startup_main_postfx_warmup(image: *const u8) -> u32 {
    effect_bridge_result("reset main postfx startup warmup", || {
        if let Some(owner) = main_postfx(image.addr()) {
            owner
                .warmup
                .lock()
                .map_err(|_| anyhow::anyhow!("postfx warmup lock poisoned"))?
                .take();
        }
        Ok(0)
    })
    .unwrap_or(2)
}
