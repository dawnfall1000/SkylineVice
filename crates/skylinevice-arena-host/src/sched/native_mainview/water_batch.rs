//! Type 82 selects all wetupdate records before the first dispatch.
//! Keep one snapshot of both producers and the subsequent mip consumers.
use super::{
    water_compute::{Record, records},
    water_mip_bind, water_mips,
    water_placement::{self, WaterView},
    water_programs::{Program, Programs},
    water_sources::{self, Source},
    water_wet_bind,
};
use crate::{native_geometry::title_mem::TitleMemory, sched::row252_placement::ViewRole};
use anyhow::{Context, Result, ensure};

pub(super) struct Chain {
    pub(super) wet: Program<water_wet_bind::Input>,
    pub(super) record: Record,
    pub(super) source: Source,
    pub(super) extra: Option<Source>,
    pub(super) output: WaterView,
    pub(super) mips: Vec<Mip>,
}

pub(super) struct Mip {
    pub(super) program: Program<water_mip_bind::Input>,
    pub(super) dispatch: water_mips::Dispatch,
    pub(super) sampled: WaterView,
    pub(super) outputs: Vec<WaterView>,
}

pub(super) fn capture(m: &dyn TitleMemory, image: usize, r: Record, programs: &Programs) -> Result<Chain> {
    let wet = programs.wet_program(r.extra.is_some());
    let source = water_sources::acquire(m, image, r.source);
    let extra = r
        .extra
        .map(|b| water_sources::acquire(m, image, b))
        .transpose();
    let backing = m.u64_at(r.view.checked_add(8).context("water root overflow")?)? as usize;
    let output = water_placement::wet_output(m, image, backing, r.output, r.view);
    let mut failures = Vec::new();
    for (name, error) in [
        ("wet", wet.as_ref().err()),
        ("source", source.as_ref().err()),
        ("extra", extra.as_ref().err()),
        ("output", output.as_ref().err()),
    ] {
        if let Some(e) = error {
            failures.push(format!("{name}: {e:#}"));
        }
    }
    let mut mips = Vec::new();
    let plan = water_mips::plan(m, r.view);
    if let Err(e) = &plan {
        failures.push(format!("mip plan: {e:#}"));
    }
    for d in plan.into_iter().flatten() {
        let acquire = |address, role, level| -> Result<WaterView> {
            let v = water_placement::acquire(image, backing, address, role, level)?;
            if let Ok(root) = &output {
                ensure!(
                    root.generation == v.generation
                        && root.image == v.image
                        && root.format == v.format,
                    "water mip {level} changed generation"
                );
            }
            Ok(v)
        };
        let program = programs.mip_program(d.variation);
        let sampled = acquire(d.sampled, ViewRole::Sampled, d.base);
        if let Err(e) = &program {
            failures.push(format!("variant {}: {e:#}", d.variation));
        }
        if let Err(e) = &sampled {
            failures.push(format!("read mip {}: {e:#}", d.base));
        }
        let mut outputs = Vec::new();
        for (i, &address) in d.outputs.iter().enumerate() {
            let level = d.base + 1 + i as u32;
            match acquire(address, ViewRole::Storage, level) {
                Ok(v) => outputs.push(v),
                Err(e) => failures.push(format!("write mip {level}: {e:#}")),
            }
        }
        if let (Ok(program), Ok(sampled)) = (program, sampled) {
            mips.push(Mip {
                program,
                dispatch: d,
                sampled,
                outputs,
            });
        }
    }
    ensure!(failures.is_empty(), "{}", failures.join(", "));
    Ok(Chain {
        record: r,
        wet: wet?,
        source: source?,
        extra: extra?,
        output: output?,
        mips,
    })
}

// Validate the real type 82 descriptor sets at its scheduler entry. No
// command is issued here. The queue dependency and all writers must be
// established by the actual producer before recording the batch.
pub(super) fn preflight(m: &dyn TitleMemory, image: usize) -> Result<Vec<String>> {
    let programs = crate::startup_row181_rest::water_programs(image)?;
    Ok(records(m)?
        .into_iter()
        .enumerate()
        .map(|(i, r)| {
            let result = capture(m, image, r, &programs).and_then(|chain| {
                let mut steps = Vec::new();
                let mut errors = Vec::new();
                for (index, packet) in std::iter::once(super::water_wet_packet::prepare(&chain))
                    .chain(chain.mips.iter().map(super::water_mip_packet::prepare))
                    .enumerate()
                {
                    match packet {
                        Ok(step) => steps.push(step),
                        Err(e) => errors.push(format!("dispatch {index}: {e:#}")),
                    }
                }
                ensure!(errors.is_empty(), "{}", errors.join(", "));
                super::services::with_job_recording(&mut |rec| {
                    for s in &steps {
                        s.bindings.validate_dispatch(rec, s.groups)?;
                    }
                    Ok(())
                })?;
                Ok(format!(
                    "{} sets, {} extra={:?}",
                    steps.len(),
                    chain.source.describe(),
                    chain.extra.as_ref().map(Source::describe)
                ))
            });
            match result {
                Ok(message) => format!("record {i} {message}"),
                Err(e) => format!("record {i}: {e:#}"),
            }
        })
        .collect())
}

pub(super) fn inspect(m: &dyn TitleMemory, image: usize) -> Result<Vec<String>> {
    let programs = crate::startup_row181_rest::water_programs(image)?;
    Ok(records(m)?.into_iter().enumerate().map(|(i,r)| {
        match capture(m,image,r,&programs){
            Err(e)=>format!("record {i}: {e:#}"),
            Ok(c)=>format!("record {i} groups={:?} pass={} inputs={:?} source={} extra={:?} output={:?}/{} mips={:?}",c.record.groups(),5+u8::from(c.extra.is_some()),c.wet.inputs,c.source.describe(),c.extra.as_ref().map(Source::describe),c.output.format,c.output.generation,c.mips.iter().map(|d|(d.dispatch.variation,d.program.inputs.len(),d.sampled.range.base_mip_level,d.outputs.len())).collect::<Vec<_>>())
        }
    }).collect())
}
