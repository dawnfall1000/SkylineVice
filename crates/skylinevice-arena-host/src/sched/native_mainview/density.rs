//! The range-26 density shadow tail of job 36. Both wrapper arms reach
//! 064252B0. The preceding blur owns mip zero. This batch consumes it,
//! then samples the freshly written third and second mip in that order.
use super::{
    density_dispatch, density_views, depth_processing_access, job, services, water_ocean_resources,
};
use crate::{
    native_geometry::{
        ambient_bank,
        title_mem::{ImageMemory, TitleMemory},
    },
    startup_deferred_tiled_vk::{PreparedTiledBindings, Resource},
    startup_effect_readiness::{EffectReadiness, PassStages, StageId},
    startup_native_pass_slots as slots,
    startup_reader_chokes::{Lease, NativeBinding},
    startup_reader_draws::Table,
    vk_device,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::{collections::BTreeMap, sync::Arc};
use sv_shader::{Comp, DescKind, ImageDim};

const EFFECT: &str = "scattering_transmittance_system";
type Endpoints = Vec<(NativeBinding, bool)>;
type Batch = Vec<(Arc<PreparedTiledBindings>, [u32; 3], Endpoints)>;

fn stage(pass: u8) -> Result<(StageId, u64)> {
    let (ordinal, key) = match pass {
        19 => (1288, 0x2723c9864c2cf79a),
        22 => (1291, 0xa47b394c66f08874),
        _ => bail!("unknown density pass {pass}"),
    };
    Ok((StageId { family: 5, ordinal }, key))
}

fn program(
    db: &EffectReadiness,
    image: usize,
    mem: &dyn TitleMemory,
    desc: &ambient_bank::Dispatch,
    endpoints: &Endpoints,
) -> Result<Arc<PreparedTiledBindings>> {
    let selected = desc.pass.id;
    let (id, key) = stage(selected.pass)?;
    let effect = db.effect(EFFECT).context("missing scattering effect")?;
    let pass = effect
        .pass(usize::from(selected.technique), usize::from(selected.pass))
        .context("density effect selector")?;
    ensure!(
        matches!(pass.stages,PassStages::Compute(actual) if actual==id)
            && db.stage(id).context("missing density shader")?.key == key,
        "density stage changed for {selected:?}"
    );
    let links = crate::native_lighting::linked_stage_paths(
        db,
        image,
        EFFECT,
        selected.technique.into(),
        selected.pass.into(),
    )?;
    let enabled = vk_device::required_shader_device()
        .context("missing density device")?
        .1;
    let input = sv_shader::fxdb::pass_stage_input(db, &pass.stages, id)?;
    let code = crate::startup_sv_pixel_binding::lower_stage_with_reflection(
        &input,
        &Default::default(),
        &Default::default(),
        enabled,
    )?;
    let mut resources: BTreeMap<String, (Resource, Lease, u32)> = BTreeMap::new();
    let mut seen = vec![false; endpoints.len()];
    for d in &code.descriptors {
        if matches!(
            d.kind,
            DescKind::Sampler {
                static_words: Some(_)
            }
        ) {
            continue;
        }
        let path = d.source.key();
        let &(table, slot, hash) = links
            .get(&path)
            .with_context(|| format!("unlinked density {path}"))?;
        let hash = hash.context("density semantic missing")?;
        let word = slots::engine_semantic_id(image, slots::semantic_class(table), hash);
        ensure!(
            word != 0 && word >> 2 == slot,
            "density slot changed {path} {hash:08X}"
        );
        let resource = if table == Table::F {
            // CS1288 PC 20 reads just the dword at +53C of B78C557C.
            ensure!(
                id.ordinal == 1288
                    && hash == 0xB78C557C
                    && d.source.user_sgpr == 0
                    && d.source.chain.as_slice() == [(0xb60, false)]
                    && d.source.byte == 0
                    && mem.u16_at(mem.global(0x0BE4_542E))? == word,
                "unexpected density constants {hash:08X} {path}"
            );
            let mut bytes = [0u8; 0x540];
            mem.read_gpu_input(mem.global(0x0BE3_CE20), &mut bytes)?;
            let (r, l) = water_ocean_resources::constants(&bytes)?;
            (r, l, 4)
        } else {
            // The four UAVs are reflected out of mip order. Join by
            // live semantic word, never by position in the shader.
            let index = if table == Table::B && word == desc.reads.0 {
                0
            } else if table == Table::D {
                1 + desc
                    .writes
                    .iter()
                    .position(|w| w.0 == word)
                    .with_context(|| format!("density storage {hash:08X} id={word:#x}"))?
            } else {
                bail!("unexpected density {table:?} {hash:08X} id={word:#x}")
            };
            let (binding, write) = endpoints.get(index).context("missing density endpoint")?;
            ensure!(
                !seen[index] && *write == d.writable,
                "repeated density endpoint {path}"
            );
            seen[index] = true;
            let NativeBinding::Image {
                view,
                format,
                lease,
                ..
            } = binding
            else {
                bail!("density buffer in image slot")
            };
            let layout = if *write {
                vk::ImageLayout::GENERAL
            } else {
                vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
            };
            (
                Resource::Image {
                    info: vk::DescriptorImageInfo::default()
                        .image_view(*view)
                        .image_layout(layout),
                    format: *format,
                    comp: Comp::Float,
                    dim: ImageDim::D2,
                    arrayed: false,
                    multisampled: false,
                    storage: *write,
                    mip_count: 1,
                },
                lease.clone(),
                0,
            )
        };
        ensure!(
            resources.insert(path, resource).is_none(),
            "repeated density descriptor"
        );
    }
    ensure!(seen.iter().all(|v| *v), "unused density endpoint");
    density_dispatch::prepare(&code, resources)
}

fn prepare(image: usize) -> Result<Batch> {
    let mem = ImageMemory::live()?;
    let plan = ambient_bank::plan(&mem)?;
    let views = density_views::resolve(image, &plan)?;
    let db = crate::startup_post_services::effect_readiness(EFFECT)?;
    ensure!(
        views.len() == plan.dispatches.len(),
        "density view list changed"
    );
    let mut batch = Vec::new();
    let mut errors = Vec::new();
    for (desc, endpoints) in plan.dispatches.iter().zip(views) {
        if desc.groups.contains(&0) {
            continue;
        }
        match program(&db, image, &mem, desc, &endpoints) {
            Ok(p) => batch.push((p, desc.groups, endpoints)),
            Err(e) => errors.push(format!("{:08X}: {e:#}", desc.site)),
        }
    }
    ensure!(errors.is_empty(), "density programs {errors:?}");
    Ok(batch)
}

pub(crate) fn run(image: usize, ctx: &mut sv_frame::frame_graph::JobCtx<'_>) -> Result<()> {
    use sv_frame::recording_scope::{Domain, Producer, with_child};
    let producer = Producer::Job {
        fn_va: ctx.job.fn_va,
        serial: ctx.job.serial,
    };
    with_child(Domain::Compute, producer, || -> Result<()> {
        let batch = match prepare(image) {
            Ok(p) => p,
            Err(e) => {
                job::log_once("density-inputs", || {
                    format!("job36 density preparation omitted: {e:#}")
                });
                return Ok(());
            }
        };
        ctx.select_range(26)?;
        let command = *ctx.segment().context("missing density range 26")?;
        let key = crate::startup_output::active_frame_generation()?;
        services::with_job_recording(&mut |rec| {
            ensure!(
                rec.key == Some(key) && rec.command == command,
                "density command segment changed"
            );
            for (bound, groups, _) in &batch {
                bound.validate_dispatch(rec, *groups)?;
                (rec.retain)(bound.clone())?;
            }
            for (bound, groups, endpoints) in &batch {
                depth_processing_access::prepare(rec, image, endpoints)?;
                // SAFETY: this job owns the primary outside rendering. The complete
                // batch is retained and the tracker orders each mip transition.
                unsafe {
                    bound.dispatch(rec, *groups)?;
                }
            }
            job::log_once("density-recorded", || {
                format!(
                    "job36 density shadow recorded {} dispatches range 26 {key:?}",
                    batch.len()
                )
            });
            Ok(())
        })
    })?
}
