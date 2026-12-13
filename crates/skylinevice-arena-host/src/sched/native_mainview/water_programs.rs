//! The waterTex declaration owns this cache. Commands hold individual
//! pipeline leases so effect retirement cannot invalidate recorded work.
use super::{
    water_fast_mips, water_mip_bind, water_ocean_bind, water_sim_bind, water_wet_bind,
    water_wetupdate,
};
use crate::{
    startup_deferred_tiled_vk::TiledPipeline,
    startup_effect_readiness::{EffectReadiness, PassStages, StageId},
    vk_device,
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
    Surface(Program<super::water_surface_bind::Input>),
    Indexed(Box<sv_shader::Lowered>),
}

// Use the mounted pass even if the compiler or device rejected its program.
// The archive census hashes the ISA bytes, excluding the wrapper and header.
fn shallow_identity(db: &EffectReadiness, variation: u32) -> Option<(StageId, u64)> {
    let pass = db.effect("ShallowWaterSim")?.pass(0, variation as usize)?;
    let PassStages::Compute(id) = pass.stages else {
        return None;
    };
    let program = db.stage(id)?.program.as_ref()?;
    let code = db.catalog().bytes().get(program.code.clone())?;
    Some((id, sv_shader::fnv1a64(code)))
}

fn shallow_receipt(variation: u32, identity: Option<(StageId, u64)>, state: &str) -> String {
    let fields = match identity {
        Some((id, hash)) => format!("stage={}-{} hash={hash:016x}", id.family, id.ordinal),
        None => "stage=- hash=-".to_owned(),
    };
    format!("SkylineVice shallow-coverage v1 variation={variation} {fields} state={state}")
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
        // Row 181 requires this batch. Another compiler holding the pool
        // does not mean the device is absent. Release before shader lowering.
        let (device, enabled) = {
            let guard = vk_device::lock_renderer_pool()?;
            let pool = guard.as_ref().context("missing water shader device")?;
            (pool.device.handle(), pool.enabled_shader_features)
        };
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
            let identity = shallow
                .as_deref()
                .ok()
                .and_then(|db| shallow_identity(db, variation));
            let result = shallow
                .as_ref()
                .map_err(|e| format!("ShallowWaterSim catalog: {e:#}"))
                .and_then(|db| {
                    super::water_shallow::lower(db, variation, enabled)
                        .and_then(|shader| {
                            if shader.key.ordinal == 1427 {
                                Ok(Shallow::Indexed(Box::new(shader)))
                            } else if (41..=43).contains(&variation) {
                                // The initial-clear dependency proof in water_surface_record
                                // depends on the exact mask branch at CS1432 +2F8.
                                let expected = [0x56a9_5292_30f9_dc6d, 0x9a3e_e40a_b1e5_336c, 0x6daf_ac67_6520_3e90];
                                ensure!(identity.is_some_and(|(_,hash)| hash == expected[(variation-41) as usize]),
                                    "unverified surface wave ISA variation {variation}");
                                let inputs = super::water_surface_bind::inputs(variation, &shader)?;
                                Program::build((shader, inputs), &build).map(Shallow::Surface)
                            } else {
                                build(shader).map(Shallow::Fixed)
                            }
                        })
                        .map_err(|e| format!("ShallowWaterSim {variation}: {e:#}"))
                });
            let state = match &result {
                Ok(Shallow::Fixed(_) | Shallow::Surface(_)) => "built",
                Ok(Shallow::Indexed(_)) => "indexed",
                Err(_) => "failed",
            };
            eprintln!("{}", shallow_receipt(variation, identity, state));
            result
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
                Ok(Shallow::Fixed(_) | Shallow::Surface(_)) => built += 1,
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

    pub(super) fn surface(&self, variation: u32) -> Result<Program<super::water_surface_bind::Input>> {
        let i = super::water_shallow::COMPUTE.binary_search(&variation)
            .map_err(|_| anyhow::anyhow!("unknown shallow variation {variation}"))?;
        match &self.shallow[i] {
            Ok(Shallow::Surface(p)) => Ok(p.clone()),
            Err(e) => Err(anyhow::anyhow!("{e}")),
            _ => Err(anyhow::anyhow!("variation {variation} has no surface binding contract")),
        }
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

#[test]
fn shallow_coverage_preserves_stage_and_hash_width() {
    let stage = StageId {
        family: 5,
        ordinal: 1427,
    };
    assert_eq!(
        shallow_receipt(35, Some((stage, 0xabc)), "indexed"),
        "SkylineVice shallow-coverage v1 variation=35 stage=5-1427 hash=0000000000000abc state=indexed"
    );
    assert_eq!(
        shallow_receipt(0, None, "failed"),
        "SkylineVice shallow-coverage v1 variation=0 stage=- hash=- state=failed"
    );
}
