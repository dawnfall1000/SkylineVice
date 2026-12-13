//! The waterTex declaration owns this cache. Commands hold individual
//! pipeline leases so effect retirement cannot invalidate recorded work.
use super::{
    water_fast_mips, water_mip_bind, water_ocean_bind, water_sim_bind, water_wet_bind,
    water_wetupdate,
};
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
// CS1427 needs two runtime-sized descriptor arrays. Keep its lowering
// with the owning catalog until the producer supplies both live counts.
enum Shallow {
    Fixed(Arc<TiledPipeline>),
    Indexed(Box<sv_shader::Lowered>),
}

pub(crate) struct Programs {
    shallow: [Result<Shallow, String>; 41],
    ocean: [Entry<water_ocean_bind::Input>; 6],
    sim: [Entry<water_sim_bind::Input>; 2],
    wet: [Entry<water_wet_bind::Input>; 2],
    mip: [Entry<water_mip_bind::Input>; 16],
}

impl Programs {
    pub(crate) fn build(
        db: &EffectReadiness,
        simulation: Result<Arc<EffectReadiness>>,
        waves: Result<Arc<EffectReadiness>>,
        shallow: Result<Arc<EffectReadiness>>,
    ) -> Result<Self> {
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
        let sim = std::array::from_fn(|i| {
            simulation
                .as_ref()
                .map_err(|e| format!("WaterSimMgr catalog: {e:#}"))
                .and_then(|db| {
                    water_sim_bind::lower(db, i == 0, enabled)
                        .and_then(|lowered| Program::build(lowered, &build))
                        .map_err(|e| format!("WaterSimMgr {}: {e:#}", i + 9))
                })
        });
        let ocean = std::array::from_fn(|i| {
            waves
                .as_ref()
                .map_err(|e| format!("OceanWaveSim catalog: {e:#}"))
                .and_then(|db| {
                    water_ocean_bind::lower(db, i, enabled)
                        .and_then(|lowered| Program::build(lowered, &build))
                        .map_err(|e| format!("OceanWaveSim {i}: {e:#}"))
                })
        });
        let shallow = std::array::from_fn(|i| {
            let variation = super::water_shallow::COMPUTE[i];
            shallow
                .as_ref()
                .map_err(|e| format!("ShallowWaterSim catalog: {e:#}"))
                .and_then(|db| {
                    super::water_shallow::lower(db, variation, enabled)
                        .and_then(|shader| {
                            if shader.key.ordinal == 1427 {
                                Ok(Shallow::Indexed(Box::new(shader)))
                            } else {
                                build(shader).map(Shallow::Fixed)
                            }
                        })
                        .map_err(|e| format!("ShallowWaterSim {variation}: {e:#}"))
                })
        });
        let programs = Self {
            shallow,
            wet,
            mip,
            sim,
            ocean,
        };
        let errors = programs
            .wet
            .iter()
            .filter_map(|r| r.as_ref().err())
            .chain(programs.ocean.iter().filter_map(|r| r.as_ref().err()))
            .chain(programs.sim.iter().filter_map(|r| r.as_ref().err()))
            .chain(programs.mip.iter().filter_map(|r| r.as_ref().err()))
            .collect::<Vec<_>>();
        eprintln!(
            "SkylineVice water prewarm: {}/26 Vulkan compute pipelines built, failures={errors:?}",
            26 - errors.len()
        );
        let mut built = 0;
        for result in &programs.shallow {
            match result {
                Ok(Shallow::Fixed(_)) => built += 1,
                Ok(Shallow::Indexed(code)) => eprintln!(
                    "SkylineVice water prewarm: CS{} awaits engine table counts",
                    code.key.ordinal
                ),
                Err(e) => eprintln!("SkylineVice water prewarm: {e}"),
            }
        }
        eprintln!("SkylineVice ShallowWaterSim prewarm: {built}/41 Vulkan compute pipelines built");
        Ok(programs)
    }

    pub(super) fn ocean(&self, variation: usize) -> Result<Program<water_ocean_bind::Input>> {
        self.ocean
            .get(variation)
            .context("water ocean variation out of range")?
            .clone()
            .map_err(anyhow::Error::msg)
    }

    pub(super) fn simulation(&self, interpolate: bool) -> Result<Program<water_sim_bind::Input>> {
        self.sim[usize::from(!interpolate)]
            .clone()
            .map_err(anyhow::Error::msg)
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
