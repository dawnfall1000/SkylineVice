//! CPU graphics-configuration warmup after the map Fog/GPS initializer.

use super::{
    ARCHIVE_STARTUP, Color, Depth, FixedState, MapWarmupCache, RETAIL_DEPTH_ONLY_DEFAULTS,
    RETAIL_RASTER_DEFAULTS, attachments, effect_bridge_result, registered_vertex,
};
use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_fixed_state_presets::BlendEquation;
use crate::startup_fixed_state_presets::BlendPreset;
use anyhow::{Context, ensure};
use ash::vk;
use std::sync::{Arc, Mutex};

const LEGACY_IM_EFFECT: usize = 0x0e7c_b868;
const TECHNIQUE: &str = "default_pos_cpv";

struct DiagnosticWarmup {
    image: usize,
    effect: Arc<EffectReadiness>,
    _cache: MapWarmupCache,
}

static DIAGNOSTIC_WARMUP: Mutex<Option<DiagnosticWarmup>> = Mutex::new(None);

/// 0 replays the original append and interning calls, 1 takes the original
/// cleanup with an empty stock stage vector, and 2 diagnoses invalid input.
///
/// # Safety
/// Only the opcode-checked hook at ELF 0363B4ED may supply the mapped retail
/// image. The original blend ID store at 0363B432 must have executed.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_map_diagnostic(image: *const u8) -> u32 {
    effect_bridge_result("startup map diagnostic warmup", || {
        ensure!(!image.is_null(), "missing guarded map image");
        if unsafe { image.add(LEGACY_IM_EFFECT).cast::<usize>().read_unaligned() } != 0 {
            return Ok(0);
        }

        let (ready, technique) = {
            let archive = ARCHIVE_STARTUP
                .lock()
                .ok()
                .context("archive lock poisoned")?;
            let archive = archive.as_ref().context("missing archive owner")?;
            let effects = archive.composition.effects.as_ref().context("missing FXDB owner")?;
            let im = archive.composition.im.as_ref().context("missing im owner")?;
            let tail = archive
                .composition.default_tail
                .as_ref()
                .context("missing default tail")?;
            ensure!(tail.early_im_published, "early im is not published");
            let link = &tail.prepared.early_im.techniques[0];
            ensure!(
                tail.prepared.early_im.effect_ordinal == im.ordinal
                    && (link.technique, link.pass) == im.techniques[0],
                "early im default technique identity changed"
            );
            (Arc::clone(&effects.readiness), im.techniques[0])
        };
        let vertex = registered_vertex()?;
        let effect = ready.effect("im").context("missing im effect")?;
        let selected = ready
            .technique(effect, TECHNIQUE)
            .context("missing im default technique")?;
        ensure!(
            selected.ordinal == technique.0
                && effect
                    .pass(selected.ordinal, 0)
                    .is_some_and(|pass| pass.ordinal == technique.1),
            "im default pass identity changed"
        );
        let selector = u8::try_from(selected.ordinal).context("im selector exceeds one byte")?;
        ensure!(selector != u8::MAX, "im selector uses the stock miss value");

        let mut published = DIAGNOSTIC_WARMUP
            .lock()
            .ok()
            .context("diagnostic warmup lock poisoned")?;
        if let Some(previous) = published.as_ref() {
            ensure!(
                image.addr() == previous.image && Arc::ptr_eq(&ready, &previous.effect),
                "map diagnostic warmup generation changed"
            );
            return Ok(1);
        }

        // ELF 09C82920 and 09C961E8. Target zero supplies the shared equation,
        // with all channels writable. The authored primitive 5 becomes key 4.
        let color = Color::Blend(BlendPreset {
            color: BlendEquation {
                src: vk::BlendFactor::SRC_ALPHA,
                dst: vk::BlendFactor::ONE_MINUS_SRC_ALPHA,
                op: vk::BlendOp::ADD,
            },
            alpha: BlendEquation {
                src: vk::BlendFactor::ONE,
                dst: vk::BlendFactor::ZERO,
                op: vk::BlendOp::ADD,
            },
        });
        let mut cache = MapWarmupCache::default();
        cache.warm_effect(
            &ready,
            "im",
            &[Some(selector)],
            0,
            Some(vertex),
            &[attachments(0x57, 0, 0)],
            &[FixedState {
                color,
                depth: Depth::Only(RETAIL_DEPTH_ONLY_DEFAULTS[6]),
                raster: RETAIL_RASTER_DEFAULTS[1],
            }],
        )?;
        ensure!(
            !cache.recipes.is_empty(),
            "im default warmup produced no recipes"
        );
        eprintln!(
            "SkylineVice interned map diagnostic warmup: {} graphics configurations",
            cache.recipes.len()
        );
        *published = Some(DiagnosticWarmup {
            image: image.addr(),
            effect: ready,
            _cache: cache,
        });
        Ok(1)
    })
    .unwrap_or(2)
}
