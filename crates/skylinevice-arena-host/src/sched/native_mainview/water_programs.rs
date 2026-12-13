//! The waterTex declaration owns this cache. Commands hold individual
//! pipeline leases so effect retirement cannot invalidate recorded work.
use super::{water_fast_mips, water_wetupdate};
use crate::{
    startup_deferred_tiled_vk::TiledPipeline, startup_effect_readiness::EffectReadiness, vk_device,
};
use anyhow::{Context, Result, ensure};
use std::sync::Arc;

type Entry = Result<Arc<TiledPipeline>, String>;
pub(crate) struct Programs {
    wet: [Entry; 2],
    mip: [Entry; 16],
}

impl Programs {
    pub(crate) fn build(db: &EffectReadiness) -> Result<Self> {
        let init = crate::startup_post_services::effect_readiness("im")?;
        let (device, enabled) =
            vk_device::try_shader_device().context("missing water shader device")?;
        let build = |mip: bool, index: usize| -> Result<Arc<TiledPipeline>> {
            let code = if mip {
                water_fast_mips::lower(&init, index as u32, enabled)?
            } else {
                water_wetupdate::lower(db, index != 0, enabled)?
            };
            let pool = vk_device::lock_renderer_pool()?;
            let pool = pool
                .as_ref()
                .context("water device retired during lowering")?;
            ensure!(
                pool.device.handle() == device,
                "water device changed during lowering"
            );
            TiledPipeline::build_with_features(
                &pool.owner.instance,
                pool.physical,
                &pool.device,
                &pool.core_features,
                enabled,
                &[code],
                None,
            )
        };
        let wet = std::array::from_fn(|i| {
            build(false, i).map_err(|e| format!("wetupdate {}: {e:#}", i + 5))
        });
        let mip =
            std::array::from_fn(|i| build(true, i).map_err(|e| format!("FastMipMaps {i}: {e:#}")));
        let programs = Self { wet, mip };
        let errors = programs
            .wet
            .iter()
            .chain(&programs.mip)
            .filter_map(|r| r.as_ref().err())
            .collect::<Vec<_>>();
        eprintln!(
            "SkylineVice water prewarm: {}/18 Vulkan compute pipelines built, failures={errors:?}",
            18 - errors.len()
        );
        Ok(programs)
    }

    pub(super) fn wet(&self, extra: bool) -> Result<Arc<TiledPipeline>> {
        self.wet[usize::from(extra)]
            .clone()
            .map_err(anyhow::Error::msg)
    }

    pub(super) fn mip(&self, variation: u32) -> Result<Arc<TiledPipeline>> {
        self.mip
            .get(variation as usize)
            .context("water mip variation out of range")?
            .clone()
            .map_err(anyhow::Error::msg)
    }
}
