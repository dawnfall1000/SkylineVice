//! CPU inputs of retail 0x03F70B80, called by the admitted postfx startup job.

use super::startup_postfx_lut::{PostfxLutInputs, postfx_lut_inputs};
use sv_core::startup_guard_log::effect_bridge_result;
/// The fields of the app's output facts that the LUT bake policy reads.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SdrOutputFacts {
    pub(crate) format: vk::Format,
    pub(crate) color_space: vk::ColorSpaceKHR,
    pub(crate) title_mode: [u32; 2],
    pub(crate) generation: u64,
}
use sv_core::startup_title_memory::app_title_mode;
use sv_effects::startup_effect_db::name_hash;
use sv_effects::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use sv_effects::startup_effect_semantics::SemanticId;
use crate::startup_postfx_lut_resources::{LutVolume, LutVolumeSpec, create_lut_volume};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::{Arc, Mutex};

static SDR_MODE: Mutex<Option<(usize, SdrOutputFacts)>> = Mutex::new(None);
static BAKE_CONTEXT: Mutex<Option<(usize, usize, LutBakeContext)>> = Mutex::new(None);

pub(super) fn publish_sdr_mode(image: *const u8, output: SdrOutputFacts) -> Result<()> {
    ensure!(
        output.format == vk::Format::R8G8B8A8_UNORM
            && output.color_space == vk::ColorSpaceKHR::SRGB_NONLINEAR,
        "bake context requires the admitted SDR output mode"
    );
    let mut mode = SDR_MODE
        .lock()
        .ok()
        .context("LUT display policy lock poisoned")?;
    *mode = Some((image.addr(), output));
    Ok(())
}

/// Byte-checked caller at PE 0x0275E69C passes the title image and live RBX.
/// Status 0 retains the stock path, 1 selects the native owner, 2 diagnoses a guard failure.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_postfx_lut_bake(
    image: *const u8,
    receiver: *mut u8,
) -> u32 {
    effect_bridge_result("postfx LUT bake context", || {
        ensure!(!image.is_null() && !receiver.is_null(), "missing postfx LUT bake receiver");
        let published = unsafe { image.add(sv_core::sym!("ArenaAttachGlobal550") + 0x10000).cast::<usize>().read_unaligned() };
        if published != receiver.addr() {
            sv_core::startup_guard_log::observe_once("postfx LUT bake receiver", published as u64, || {
                format!("postfx LUT bake global holds {published:#x}, the bake runs on {receiver:p}; continuing on the live receiver")
            });
        }
        let word = |offset| unsafe { receiver.add(offset).cast::<usize>().read_unaligned() };
        if word(0x98b0) != 0 {
            return Ok(0);
        }
        let input = postfx_lut_inputs(image.addr(), receiver.addr())?;
        let (mode_image, output) = SDR_MODE.lock().ok().context("LUT display policy lock poisoned")?
            .context("no verified selected SDR mode for LUT bake")?;
        let title_mode = unsafe { app_title_mode(image) };
        let lane = unsafe { image.add(sv_core::sym!("ArenaRegularCompositionCell_0E7BBBB4") + 0x10000).read() };
        if mode_image != image.addr() || title_mode != output.title_mode || lane != 0 {
            // The native output is the verified SDR swapchain; the bake follows it, not the title's setting.
            sv_core::startup_guard_log::observe_once("LUT bake display policy", u64::from(lane), || {
                format!("LUT bake with title display mode {title_mode:?} (native SDR facts {:?}), composition lane {lane}; baked for the native SDR output",
                    output.title_mode)
            });
        }
        if word(0x9ec8) != 0 || word(0x9ed0) != 0 {
            sv_core::startup_guard_log::observe_once("LUT bake legacy volume", word(0x9ec8) as u64, || {
                format!("LUT bake receiver already holds legacy volumes {:#x}/{:#x}; native bake context published", word(0x9ec8), word(0x9ed0))
            });
        }
        let mut slot = BAKE_CONTEXT.lock().ok().context("LUT bake context lock poisoned")?;
        if slot.is_some() {
            // Recorded bakes keep their own leases; the new receiver generation replaces the context.
            sv_core::startup_guard_log::observe_once("LUT bake context republished", receiver.addr() as u64, || {
                format!("LUT bake context prepared again on {receiver:p}; native context replaced")
            });
        }
        let context = unsafe { create_lut_bake_context(image, &input, false) }?;
        eprintln!("SkylineVice retained postfx LUT bake context on SDR generation {}, primary volume present {}",
            output.generation, context.primary.is_some());
        *slot = Some((image.addr(), receiver.addr(), context));
        // The admitted selected mode returns false from the stock capability
        // query. Preserve its three CPU flag stores before the parent's suffix.
        unsafe { receiver.add(0x99e0).write_bytes(0, 3) };
        Ok(1)
    }).unwrap_or(2)
}

/// Called once at the original bake teardown, before the owning object is freed.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_postfx_lut_bake(image: usize, receiver: usize) -> bool {
    effect_bridge_result("postfx LUT bake retirement", || {
        let mut slot = BAKE_CONTEXT
            .lock()
            .ok()
            .context("LUT bake context lock poisoned")?;
        if let Some((_, owner_receiver, _)) = slot.as_ref() {
            if *owner_receiver != receiver {
                let native = *owner_receiver;
                sv_core::startup_guard_log::observe_once("LUT bake retirement of another receiver", receiver as u64, || {
                    format!("LUT bake teardown for {receiver:#x}, native context belongs to {native:#x}; kept")
                });
                let _ = image;
                return Ok(());
            }
        }
        let context = slot.take();
        drop(slot);
        drop(context);
        Ok(())
    })
    .is_some()
}

#[allow(dead_code)] // Retained for the downstream bake consumer.
pub(super) struct LutBakeNames {
    pub data: SemanticId,
    pub output: SemanticId,
    pub texture_key: u32,
}

#[allow(dead_code)] // Retained for the downstream bake consumer.
pub(super) struct LutBakeRecipe {
    pub technique_hash: u32,
    pub secondary_key: u32,
    pub technique: usize,
    pub pass: usize,
    pub stage: StageId,
    pub edge: u32,
    // Stock descriptor bytes +0x44, +0x45 and +0x46, in that order.
    pub options: [bool; 3],
}

#[allow(dead_code)] // Retained for the downstream bake consumer.
pub(super) struct LutBakeParameters {
    pub primary_transfer: [u32; 5],
    pub hdr_transfer: [u32; 5],
    pub hdr_tone: [u32; 7],
    // The title initializes these 29 words of the 0x80-byte block.
    pub ui_adjustment: [u32; 29],
}

#[allow(dead_code)] // The startup producer retains these until use or teardown.
pub(super) struct LutBakeContext {
    pub readiness: Arc<EffectReadiness>,
    pub names: LutBakeNames,
    pub recipes: [LutBakeRecipe; 3],
    pub parameters: LutBakeParameters,
    pub primary: Option<Arc<LutVolume>>,
    pub hdr: Option<[Option<Arc<LutVolume>>; 3]>,
}

fn resolve_recipe(
    readiness: &EffectReadiness,
    name: &[u8],
    expected: (usize, usize, u32),
    edge: u32,
    options: [bool; 3],
) -> Result<LutBakeRecipe> {
    let effect = readiness
        .effect("postfx_lut")
        .context("missing mounted LUT effect")?;
    let (technique, pass, ordinal) = expected;
    let bytes = readiness.catalog().bytes();
    let description = effect
        .techniques
        .get(technique)
        .context("missing LUT bake technique")?;
    ensure!(
        effect.ordinal == 224 && &bytes[description.name.clone()] == name,
        "mounted LUT bake technique changed"
    );
    let stage = StageId { family: 5, ordinal };
    let linked = effect.pass(technique, 0).context("missing LUT bake pass")?;
    ensure!(
        linked.ordinal == pass && matches!(linked.stages, PassStages::Compute(id) if id == stage),
        "mounted LUT bake compute link changed"
    );
    Ok(LutBakeRecipe {
        technique_hash: name_hash(name),
        secondary_key: 0xb74a_e82e,
        technique,
        pass,
        stage,
        edge,
        options,
    })
}

/// Stage the native CPU bake context and its resource leases in stock order.
/// `image` is the byte-verified PE base; `hdr_capable` is the native equivalent
/// of the selected display-mode capability returned by ELF 0x03F71360.
pub(super) unsafe fn create_lut_bake_context(
    image: *const u8,
    input: &PostfxLutInputs,
    hdr_capable: bool,
) -> Result<LutBakeContext> {
    let name = |rva, bytes: &[u8]| -> Result<u32> {
        let actual = unsafe { std::slice::from_raw_parts(image.add(rva), bytes.len() + 1) };
        ensure!(
            actual.ends_with(&[0]) && &actual[..bytes.len()] == bytes,
            "retail LUT input name changed at {rva:#x}"
        );
        Ok(name_hash(bytes))
    };
    let data_key = name(sv_core::sym!("PostfxLutBakeTable_09C5E09E") + 0x10000, b"g_BakeLUTData")?;
    let output_key = name(sv_core::sym!("PostfxLutBakeTable_09C5FD22") + 0x10000, b"ColorLUTOutput")?;
    let texture_key = name(sv_core::sym!("PostfxLutBakeTable_09C5B21B") + 0x10000, b"ColorLUTOutputTexture")?;
    let data = input
        .semantic(3, data_key)
        .context("missing g_BakeLUTData")?;
    let output = input
        .semantic(1, output_key)
        .context("missing ColorLUTOutput")?;
    ensure!(
        (data.value(), output.value()) == (0x0215, 0x0579)
            && input.semantic(0, texture_key).is_none(),
        "mounted LUT input bindings changed"
    );
    let names = LutBakeNames {
        data,
        output,
        texture_key,
    };

    let readiness = &input.readiness;
    let recipes = [
        resolve_recipe(
            readiness,
            b"BakeColorLUT",
            (10, 15, 946),
            0x20,
            [true, false, false],
        )?,
        resolve_recipe(
            readiness,
            b"BakeHDRColorLUT",
            (11, 16, 947),
            0x40,
            [false, false, true],
        )?,
        resolve_recipe(
            readiness,
            b"BakeHDRUIColorLUT",
            (12, 17, 948),
            0x20,
            [false, true, false],
        )?,
    ];

    let word = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
    let transfer = |count, rva| {
        std::array::from_fn(|i| {
            if i == 0 {
                count
            } else {
                word(rva + (i - 1) * 4)
            }
        })
    };
    let mut hdr_tone = [0; 7];
    hdr_tone[..4].copy_from_slice(&std::array::from_fn::<_, 4, _>(|i| {
        word(sv_core::sym!("PostfxLutBakeTable_09AADB30") + 0x10000 + i * 4)
    }));
    hdr_tone[4] = word(sv_core::sym!("PostfxLutBakeTable_09AB3460") + 0x10000);
    hdr_tone[5] = word(sv_core::sym!("PostfxLutBakeTable_09AB3464") + 0x10000);
    hdr_tone[6] = 0x43fa_0000;
    let mut ui_adjustment = [word(sv_core::sym!("RegularUiSkylinevicePrepareRegularUiOutputImageOperand2") + 0x10000); 29];
    ui_adjustment[12..16].fill(0);
    for (i, dst) in ui_adjustment[24..27].iter_mut().enumerate() {
        *dst = word(sv_core::sym!("PostfxLutBakeTable_09AB8D60") + 0x10000 + i * 4);
    }
    ui_adjustment[27] = word(sv_core::sym!("PostfxLutBakeTable_09AB5C10") + 0x10000);
    ui_adjustment[28] = word(sv_core::sym!("PostfxLutBakeTable_09AB5C14") + 0x10000);
    let parameters = LutBakeParameters {
        primary_transfer: transfer(3, sv_core::sym!("PostfxLutBakeTable_09AAB580") + 0x10000),
        hdr_transfer: transfer(1, sv_core::sym!("PostfxLutBakeTable_09AAAB70") + 0x10000),
        hdr_tone,
        ui_adjustment,
    };

    let primary = create_lut_volume(LutVolumeSpec::Primary)?;
    // The capability predicate controls the three baked-context constructors;
    // the primary volume was already made on both stock branches.
    let hdr = if hdr_capable {
        Some([
            create_lut_volume(LutVolumeSpec::HdrFirst)?,
            create_lut_volume(LutVolumeSpec::HdrSecond)?,
            create_lut_volume(LutVolumeSpec::HdrThird)?,
        ])
    } else {
        None
    };
    Ok(LutBakeContext {
        readiness: Arc::clone(readiness),
        names,
        recipes,
        parameters,
        primary,
        hdr,
    })
}
