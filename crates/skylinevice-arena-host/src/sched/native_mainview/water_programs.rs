//! The waterTex declaration owns this cache. Commands hold individual
//! pipeline leases so effect retirement cannot invalidate recorded work.
use super::{water_fast_mips, water_mip_bind, water_wet_bind, water_wetupdate};
use crate::{
    startup_deferred_tiled_vk::TiledPipeline, startup_effect_readiness::EffectReadiness, vk_device,
};
use anyhow::{Context, Result, ensure};
use std::sync::Arc;

/// The descriptor order belongs to this exact lowering. In particular,
/// FastMipMaps output descriptors need not follow increasing mip levels.
#[derive(Clone)]
pub(super) struct Program<T> {
    pub(super) pipeline: Arc<TiledPipeline>,
    pub(super) inputs: Arc<[T]>,
}

impl<T> Program<T> {
    fn build(
        (code, inputs): (sv_shader::Lowered, Vec<T>),
        compile: impl FnOnce(sv_shader::Lowered) -> Result<Arc<TiledPipeline>>,
    ) -> Result<Self> {
        Ok(Self {
            pipeline: compile(code)?,
            inputs: inputs.into(),
        })
    }
}

type Entry<T> = Result<Program<T>, String>;
pub(crate) struct Programs {
    wet: [Entry<water_wet_bind::Input>; 2],
    mip: [Entry<water_mip_bind::Input>; 16],
}

impl Programs {
    pub(crate) fn build(db: &EffectReadiness) -> Result<Self> {
        let init = crate::startup_post_services::effect_readiness("im")?;
        let (device, enabled) =
            vk_device::try_shader_device().context("missing water shader device")?;
        let build = |code: sv_shader::Lowered| -> Result<Arc<TiledPipeline>> {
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
            water_wetupdate::lower(db, i != 0, enabled)
                .and_then(|lowered| Program::build(lowered, &build))
                .map_err(|e| format!("wetupdate {}: {e:#}", i + 5))
        });
        let mip = std::array::from_fn(|i| {
            water_fast_mips::lower(&init, i as u32, enabled)
                .and_then(|lowered| Program::build(lowered, &build))
                .map_err(|e| format!("FastMipMaps {i}: {e:#}"))
        });
        let programs = Self { wet, mip };
        let errors = programs
            .wet
            .iter()
            .filter_map(|r| r.as_ref().err())
            .chain(programs.mip.iter().filter_map(|r| r.as_ref().err()))
            .collect::<Vec<_>>();
        eprintln!(
            "SkylineVice water prewarm: {}/18 Vulkan compute pipelines built, failures={errors:?}",
            18 - errors.len()
        );
        Ok(programs)
    }

    pub(super) fn wet(&self, extra: bool) -> Result<Arc<TiledPipeline>> {
        Ok(self.wet_program(extra)?.pipeline)
    }

    pub(super) fn mip(&self, variation: u32) -> Result<Arc<TiledPipeline>> {
        Ok(self.mip_program(variation)?.pipeline)
    }

    pub(super) fn wet_program(&self, extra: bool) -> Result<Program<water_wet_bind::Input>> {
        self.wet[usize::from(extra)]
            .clone()
            .map_err(anyhow::Error::msg)
    }

    pub(super) fn mip_program(&self, variation: u32) -> Result<Program<water_mip_bind::Input>> {
        self.mip
            .get(variation as usize)
            .context("water mip variation out of range")?
            .clone()
            .map_err(anyhow::Error::msg)
    }
}
