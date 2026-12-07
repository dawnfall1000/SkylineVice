//! Shader/pipeline half of the 06424640 scattering transmittance proxy.
//! No draw registration: the producer must supply the actual attachments,
//! resource-path bindings, index/instance counts and ordered recording scope.
#![allow(dead_code)]

use std::sync::Arc;

use anyhow::{Context, Result, ensure};

use crate::startup_deferred_tiled_vk::{ProxyRaster, TiledPipeline};
use crate::startup_effect_readiness::{EffectReadiness, PassStages};
use crate::startup_sv_pixel_binding::lower_pass_stage_with_features;
use crate::vk_device::DeviceServices;

const EFFECT: &str = "scattering_transmittance_system";
const SELECTOR: usize = 2;
const VARIATION: usize = 64;

/// The producer must supply the exact single-sample, triangle-list fixed
/// state. 06424AEA and 06424BA7 prove no vertex declaration or streams.
pub(crate) fn build(
    db: &EffectReadiness,
    services: &DeviceServices,
    raster: &ProxyRaster<'_>,
) -> Result<Arc<TiledPipeline>> {
    ensure!(
        raster.vertex_bindings.is_empty() && raster.vertex_attributes.is_empty(),
        "scattering transmittance proxy has no vertex streams"
    );
    let pass = db
        .effect(EFFECT)
        .context("missing scattering transmittance effect")?
        .pass(SELECTOR, VARIATION)
        .context("missing scattering transmittance pass 2/64")?;
    let PassStages::Graphics {
        vertex,
        fragment: Some(pixel),
        ..
    } = &pass.stages
    else {
        anyhow::bail!("scattering transmittance pass 2/64 has no graphics pair");
    };
    ensure!(
        [
            (vertex.family, vertex.ordinal),
            (pixel.family, pixel.ordinal)
        ] == [(0, 2595), (1, 2903)],
        "scattering transmittance pass 2/64 linkage changed"
    );
    let enabled = services.enabled_shader_features;
    let stages = [
        lower_pass_stage_with_features(db, &pass.stages, *vertex, enabled)?,
        lower_pass_stage_with_features(db, &pass.stages, *pixel, enabled)?,
    ];
    ensure!(
        stages[0].vertex_fetches.is_empty()
            && stages[0].vertex_inputs.is_empty()
            && stages[0].inputs.iter().all(|slot| slot.builtin.is_some()),
        "scattering transmittance VS unexpectedly reads a vertex stream"
    );
    TiledPipeline::build_with_features(
        &services.owner.instance,
        services.physical,
        &services.device,
        &services.core_features,
        enabled,
        &stages,
        Some(raster),
    )
}
