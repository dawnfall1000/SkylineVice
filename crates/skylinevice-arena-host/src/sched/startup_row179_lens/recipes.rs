//! CPU graphics configuration warmup for the admitted DepthOfField callback.

use super::{LENS, LensResources, PE_SHIFT, effect_bridge_result, load, receiver};
use crate::startup_effect_readiness::{PassStages, StageId};
use anyhow::{Context, Result, ensure};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct DepthOfFieldRecipe {
    pub(crate) pass: usize,
    pub(crate) vertex: StageId,
    pub(crate) fragment: StageId,
    pub(crate) states: [u8; 24],
    pub(crate) blend: u16,
    pub(crate) depth: u16,
    pub(crate) raster: u8,
    pub(crate) topology: u8,
    pub(crate) attachment_formats: [u8; 8],
    // Opaque stock declaration identity, used only to match the typed quad.
    // It is never dereferenced or published as a native pipeline handle.
    pub(crate) quad_declaration: Option<usize>,
}

#[derive(PartialEq, Eq)]
pub(crate) struct DepthOfFieldRecipes(pub(crate) [Option<DepthOfFieldRecipe>; 22]);

#[derive(Clone, Copy)]
struct Inputs {
    blend: u16,
    depth: u16,
    raster: u8,
}

struct Group {
    selector: usize,
    variation: usize,
    slot: usize,
    image: Option<(usize, u8)>,
    secondary: Option<(usize, u8)>,
    format: u8,
    quad: bool,
    count: Count,
}

enum Count {
    Fixed,
    Clamped(usize),
}

const GROUPS: [Group; 10] = [
    // Each slot index is (stock receiver offset - 0x1a8) / 8.
    Group {
        selector: 0xb8,
        variation: 0,
        slot: 0,
        image: Some((3, 0x29)),
        secondary: None,
        format: 0,
        quad: false,
        count: Count::Clamped(2),
    },
    Group {
        selector: 0xb9,
        variation: 0,
        slot: 2,
        image: Some((4, 0x0a)),
        secondary: None,
        format: 0,
        quad: false,
        count: Count::Clamped(2),
    },
    Group {
        selector: 0xbe,
        variation: 0,
        slot: 4,
        image: Some((5, 0x1a)),
        secondary: None,
        format: 0,
        quad: false,
        count: Count::Fixed,
    },
    Group {
        selector: 0xbe,
        variation: 1,
        slot: 5,
        image: Some((7, 0x1a)),
        secondary: None,
        format: 0,
        quad: false,
        count: Count::Fixed,
    },
    Group {
        selector: 0xbf,
        variation: 0,
        slot: 6,
        image: Some((8, 0x1a)),
        secondary: None,
        format: 0,
        quad: false,
        count: Count::Fixed,
    },
    Group {
        selector: 0xba,
        variation: 0,
        slot: 7,
        image: Some((1, 0x1a)),
        secondary: None,
        format: 0,
        quad: false,
        count: Count::Clamped(2),
    },
    Group {
        selector: 0xbb,
        variation: 0,
        slot: 9,
        image: Some((0, 0x1a)),
        secondary: Some((2, 0x36)),
        format: 0,
        quad: false,
        count: Count::Clamped(2),
    },
    Group {
        selector: 0xbc,
        variation: 0,
        slot: 11,
        image: None,
        secondary: None,
        format: 0x0a,
        quad: false,
        count: Count::Clamped(2),
    },
    Group {
        selector: 0xbd,
        variation: 0,
        slot: 13,
        image: None,
        secondary: None,
        format: 0x0a,
        quad: true,
        count: Count::Clamped(8),
    },
    Group {
        selector: 0xcb,
        variation: 0,
        slot: 21,
        image: None,
        secondary: None,
        format: 0x1c,
        quad: false,
        count: Count::Fixed,
    },
];

unsafe fn prepare(
    image: *const u8,
    root: *const u8,
    owner: &LensResources,
) -> Result<DepthOfFieldRecipes> {
    let readiness = owner
        .readiness
        .as_ref()
        .context("missing mounted DepthOfField declaration")?;
    let effect = readiness
        .effect("DepthOfField")
        .context("missing DepthOfField effect")?;
    let input = unsafe {
        Inputs {
            blend: load(image, PE_SHIFT + sv_core::sym!("StartupColorMaskAllStateId")),
            depth: load(image, PE_SHIFT + sv_core::sym!("WitnessR25WitnessGenG174")),
            raster: load(image, PE_SHIFT + sv_core::sym!("AvgLuminanceSkylinevicePublishStartupAvgLuminanceImageOperand1")),
        }
    };
    let mut recipes = [None; 22];
    for group in GROUPS {
        let selector = unsafe { load::<u8>(root, group.selector) };
        let Some(technique) = effect.techniques.get(usize::from(selector)) else {
            // Optional loops explicitly skip an absent selector.
            ensure!(
                selector == 0xff && matches!(group.count, Count::Clamped(_)),
                "missing required DepthOfField selector at +{:#x}",
                group.selector
            );
            continue;
        };
        let count = match group.count {
            Count::Fixed => 1,
            Count::Clamped(limit) => technique.passes.len().min(limit),
        };
        if count == 0 {
            continue;
        }
        let mut formats = [0; 8];
        for (index, required) in [group.image, group.secondary].into_iter().enumerate() {
            if let Some((attachment, format)) = required {
                ensure!(
                    owner.images[attachment].is_some(),
                    "DepthOfField selector {selector} requires missing image {attachment}"
                );
                formats[index] = format;
            }
        }
        if group.image.is_none() {
            formats[0] = group.format;
        }
        let blend = if group.secondary.is_some() {
            unsafe { load(root, 0x18) }
        } else {
            input.blend
        };
        let quad = if group.quad {
            let declaration = unsafe { load::<usize>(root, 0x180) };
            if declaration != 0 {
                ensure!(
                    owner.quad.iter().all(Option::is_some),
                    "missing DepthOfField quad buffers"
                );
            }
            (declaration != 0).then_some(declaration)
        } else {
            None
        };
        for variation in 0..count {
            let pass = effect
                .pass(usize::from(selector), group.variation + variation)
                .context("missing selected DepthOfField pass")?;
            let PassStages::Graphics {
                vertex, fragment, ..
            } = pass.stages
            else {
                anyhow::bail!("DepthOfField graphics selector {selector} selects compute");
            };
            let Some(fragment) = fragment else { continue };
            let states: [u8; 24] = readiness.catalog().bytes()[pass.record.clone()]
                .try_into()
                .context("bad DepthOfField pass record")?;
            let flags = states[10];
            recipes[group.slot + variation] = Some(DepthOfFieldRecipe {
                pass: pass.ordinal,
                vertex,
                fragment,
                states,
                blend: if flags & 4 == 0 {
                    blend
                } else {
                    u16::from(states[8]) | (u16::from(flags & 0x80) << 1)
                },
                depth: if flags & 2 == 0 {
                    input.depth
                } else {
                    u16::from(states[7]) | (u16::from(flags & 0x40) << 2)
                },
                raster: if flags & 1 == 0 {
                    input.raster
                } else {
                    states[6]
                },
                topology: 0x11,
                attachment_formats: formats,
                quad_declaration: quad,
            });
        }
    }
    Ok(DepthOfFieldRecipes(recipes))
}

/// # Safety
/// The byte-checked hook after the stock +0x128 gate supplies the mapped title
/// and the live original receiver. Its scalar and declaration slots are readable.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_depth_of_field_recipes(
    image: *const u8,
    root: *const u8,
) -> u32 {
    effect_bridge_result("prepare DepthOfField recipes", || {
        ensure!(!image.is_null(), "missing DepthOfField title image");
        if root.is_null()
            || unsafe { receiver(image) } != root.addr()
            || unsafe { load::<u32>(root, 0x128) } == 0
            || unsafe { load::<usize>(root, 0x100) } != 0
        {
            return Ok(0);
        }
        let slot = LENS
            .lock()
            .map_err(|_| anyhow::anyhow!("DepthOfField lock poisoned"))?;
        let Some(owner) = slot
            .as_ref()
            .filter(|owner| owner.image == image.addr() && owner.receiver == root.addr())
        else {
            return Ok(0);
        };
        ensure!(
            owner.phase == 5,
            "DepthOfField recipes preceded resource completion"
        );
        let configs = unsafe { prepare(image, root, owner) }?;
        let mut published = owner
            .recipes
            .lock()
            .map_err(|_| anyhow::anyhow!("DepthOfField recipe publication lock poisoned"))?;
        if published.as_deref() != Some(&configs) {
            eprintln!(
                "SkylineVice retained {} DepthOfField graphics recipes",
                configs.0.iter().flatten().count()
            );
            *published = Some(Arc::new(configs));
        }
        Ok(1)
    })
    .unwrap_or(2)
}
