//! Water jobs share a queue producer, but switch threads with BF5F4E2.
//! Sample the actual scheduler inputs before dispatch. No completion or
//! resource state can be inferred from this read-only observation.
use super::water_sim_grid::{self, Source};
use crate::native_geometry::title_mem::{ImageMemory, TitleMemory};
use crate::startup_prim_texfamily::{self as tex, OwnedSampledView};
use anyhow::{Context, Result, ensure};
use ash::vk;
use sv_frame::frame_graph::JobRef;

const EARLY: u32 = 0x0249_A640;
const BILLBOARD: u32 = 0x0134_EF90;
const TAIL: u32 = 0x0315_CB70;

#[derive(Debug, PartialEq, Eq)]
enum Route {
    Early {
        run_queue: bool,
        release: Option<usize>,
    },
    Queue {
        wait: usize,
    },
    Wet {
        dependency: Option<(usize, usize)>,
    },
}

fn select(m: &dyn TitleMemory, job: &JobRef) -> Result<Option<Route>> {
    let gate = m.u8_at(m.global(0x0BF5_F4E3))?;
    let mode = m.u8_at(m.global(0x0BF5_F4E2))?;
    Ok(match job.fn_va {
        EARLY if gate == 0 => {
            let arg = usize::try_from(job.argument)?;
            ensure!(arg != 0, "absent type 17 phase");
            if m.u8_at(arg.checked_add(0x774).context("type 17 flags")?)? & 1 == 0 {
                return Ok(None);
            }
            Some(Route::Early {
                run_queue: mode == 0,
                release: if mode != 0 {
                    Some(m.global_ptr(0x0BF6_8958)?)
                } else {
                    None
                },
            })
        }
        BILLBOARD if gate != 1 && mode == 1 => Some(Route::Queue {
            wait: m.global_ptr(0x0BF6_8958)?,
        }),
        TAIL if gate == 0
            && m.u8_at(m.global(0x0BF5_F4DC))? == 1
            && m.u8_at(m.global(0x0BF5_F4DE))? & 1 != 0 =>
        {
            Some(Route::Wet {
                dependency: if mode != 0 {
                    Some((m.global_ptr(0x0BF6_8960)?, m.global_ptr(0x0BF6_8968)?))
                } else {
                    None
                },
            })
        }
        _ => None,
    })
}

pub(super) fn backing(m: &dyn TitleMemory, record: usize) -> Result<usize> {
    ensure!(record != 0, "missing water wrapper");
    let key = m.u64_at(record.checked_add(8).context("water texture link")?)? as usize;
    ensure!(key != 0, "missing water backing");
    Ok(key)
}

// Verify the writable record and the wet consumer actually share an image.
// Keep the sampled lease separate from any subsequent storage view.
fn paired(
    m: &dyn TitleMemory,
    image: usize,
    writer: usize,
    reader: u32,
) -> Result<OwnedSampledView> {
    let key = backing(m, writer)?;
    let target = backing(m, m.global_ptr(reader)?)?;
    ensure!(
        key == target,
        "writer {writer:#x} backing {key:#x}, wet {target:#x}"
    );
    let record = m.u64_at(key.checked_add(0x28).context("sampled view address")?)? as usize;
    let read = tex::acquire_sampled_view(image, record, Some(key))?;
    ensure!(
        read.image().usage.contains(vk::ImageUsageFlags::STORAGE),
        "water simulation image {key:#x} lacks storage usage"
    );
    Ok(read)
}

// The CS725 slot at 061546F3 receives a texture object (vtable +140).
// The transform slots use an existing sampled wrapper (+148), while the
// output slots use storage wrappers (+98). Never follow texture+8 as a view.
fn ocean_record(
    m: &dyn TitleMemory,
    input: super::water_ocean_bind::Input,
    object: usize,
) -> Result<(usize, usize)> {
    use super::water_ocean_bind::Input;
    ensure!(object != 0, "missing ocean object");
    match input {
        Input::Sampled(0x0B17_757C) => {
            let at = object.checked_add(0x28).context("ocean texture overflow")?;
            let record = m.u64_at(at)? as usize;
            ensure!(record != 0, "missing ocean dictionary view");
            Ok((object, record))
        }
        Input::Sampled(_) | Input::Storage(_) => Ok((backing(m, object)?, object)),
        _ => anyhow::bail!("non-image ocean input"),
    }
}

fn describe_resource(
    m: &dyn TitleMemory,
    image: usize,
    input: super::water_ocean_bind::Input,
    object: usize,
) -> Result<String> {
    use crate::sched::row252_placement::{TransientKey, find_placed_transient, find_placed_view};
    let (key, record) = ocean_record(m, input, object)?;
    let owner = tex::resolve_backing(image, key);
    let native = owner.map(|o| (o.generation, o.image.format, o.image.usage));
    let mut result = format!("backing={key:x} record={record:x} native={native:x?}");
    if matches!(input, super::water_ocean_bind::Input::Sampled(0x0B17_757C)) {
        let stream = tex::streamed_view_diagnostic(image, record);
        let mut raw = [0; 0x80];
        m.read(key, &mut raw)?;
        let header = sv_prim::startup_streamed_texture::StreamedRecord::decode(&raw);
        result.push_str(&format!(" stream={stream:?} header={header:x?}"));
    }
    if native.is_none() {
        let title = image as *const u8;
        let placement = find_placed_transient(title, TransientKey::Guest { backing: key })?
            .map(|r| (r.generation, r.first_pass, r.last_pass, r.handle));
        let view =
            find_placed_view(title, record).map(|v| (v.backing.key, v.backing.generation, v.role));
        result.push_str(&format!(" placement={placement:x?} view={view:x?}"));
    }
    Ok(result)
}

pub(super) fn transform_slot(previous: usize, semantic: u32) -> Result<(u32, vk::Format)> {
    // Grid +38/+58 sample +48/+68. Grid +30/+50 sample +40/+60.
    // 7586 is reused for a different output on variation 4.
    Ok(match (previous, semantic) {
        (1, 0x0B17_7572) => (0x0B17_7580, vk::Format::R16G16_SFLOAT),
        (1, 0x0B17_7574) => (0x0B17_7582, vk::Format::R16G16B16A16_SFLOAT),
        (2, 0x0B17_7576) => (0x0B17_7584, vk::Format::R16G16_SFLOAT),
        (2, 0x0B17_7578) => (0x0B17_7586, vk::Format::R16G16B16A16_SFLOAT),
        _ => anyhow::bail!("invalid ocean transform edge {previous} -> {semantic:#x}"),
    })
}

fn describe_ocean(
    m: &dyn TitleMemory,
    image: usize,
    ocean: super::water_ocean::Ocean,
) -> Result<String> {
    use super::water_ocean_bind::Input;
    let bank = crate::startup_row181_rest::water_programs(image)?;
    let prepared = super::water_ocean_resources::prepare(m, image, &ocean).map(|steps| {
        steps
            .iter()
            .map(|s| (s.groups, s.accesses.len()))
            .collect::<Vec<_>>()
    });
    let mut result = format!("descriptor_sets={prepared:?}");
    for d in &ocean.dispatches {
        let plan = bank.ocean(d.variation)?;
        let mut fields = Vec::new();
        for input in plan.inputs.iter() {
            let (records, va) = match input {
                Input::Sampled(va) => (&d.sampled, va),
                Input::Storage(va) => (&d.storage, va),
                Input::Constants | Input::StaticSampler => continue,
            };
            let Some(&(_, record)) = records.iter().find(|(semantic, _)| semantic == va) else {
                fields.push(format!("missing {input:x?}"));
                continue;
            };
            let native = describe_resource(m, image, *input, record);
            fields.push(format!("{input:x?}={record:x}/{native:x?}"));
        }
        result.push_str(&format!(
            " CS{} {:?} [{}]",
            725 + d.variation,
            d.groups,
            fields.join(", ")
        ));
    }
    Ok(result)
}

fn describe(m: &dyn TitleMemory, image: usize, i: usize) -> Result<String> {
    let grid = water_sim_grid::select(m, i)?;
    let describe = |writer, reader| {
        paired(m, image, writer, reader).map(|r| {
            (
                r.backing_key(),
                r.backing_generation(),
                r.format(),
                r.image().extent,
            )
        })
    };
    let primary = describe(grid.primary, 0x0BF6_8D90 + 8 * i as u32);
    // The interpolation extra is declared at 00207F18. The wet extra
    // instead comes from grid+80, paired with the CS729 output at +88.
    let extra = describe(grid.extra, 0x0BF6_8DC8 + 8 * i as u32);
    let wet = m
        .u64_at(grid.grid + 0x88)
        .and_then(|writer| describe(writer as usize, 0x0DC8_B150 + 0x90 * i as u32));
    let program = crate::startup_row181_rest::water_programs(image)
        .and_then(|bank| bank.simulation(grid.variation == 9))
        .map(|p| (p.pipeline.is_compute(), p.inputs));
    let inputs = match grid.source {
        Source::ClearExtra {
            origin_word,
            origin_byte,
        } => {
            let ocean =
                super::water_ocean::select(m, grid.grid, origin_word, origin_byte, grid.primary)
                    .and_then(|ocean| describe_ocean(m, image, ocean));
            format!("origin={origin_word:x}/{origin_byte:x} waves={ocean:?}")
        }
        Source::Interpolate { inputs, .. } => format!(
            "{:?}",
            inputs.map(|s| {
                let read = tex::acquire_sampled_view(image, s.sampled, Some(s.texture));
                (
                    s.lane,
                    s.texture,
                    read.map(|v| (v.backing_generation(), v.format())),
                )
            })
        ),
    };
    Ok(format!(
        "variation={} groups={:?} pipeline={program:?} primary={primary:x?} extra={extra:x?} wet_candidate={wet:x?} {inputs}",
        grid.variation, grid.groups
    ))
}

// 0249A721..0249A76C uses the current worker's bank before touching the root.
fn second_water_item(m: &dyn TitleMemory, tls: usize) -> Result<Option<usize>> {
    use super::water_inputs;
    if !water_inputs::enabled(m, tls, water_inputs::SECOND_ENABLED)? {
        return Ok(None);
    }
    let root = m.global_ptr(water_inputs::SECOND_ROOT)?;
    Ok(Some(m.u64_at(root.checked_add(8).context("water second item address")?)? as usize))
}

// Only entered for the unowned remainder of type 17. A future complete
// dispatcher owner must invoke the operation itself, never both paths.
pub(crate) fn masked_ocean(
    image: usize,
    tls: usize,
    ctx: &mut sv_frame::frame_graph::JobCtx<'_>,
) -> Result<()> {
    use sv_frame::recording_scope::{Domain, Producer, with_child};
    let mut m = ImageMemory::live()?;
    let Some(Route::Early {run_queue, release}) = select(&m, &ctx.job)? else {
        return Ok(());
    };
    if let Some(item) = second_water_item(&m, tls)? {
        super::job::log_once("water-second-item", || format!("water 02499A20 item={item:#x}"));
        // SAFETY: the live title image maps the SysV entry called at 0249A76C
        // with RDI = [root+8], ESI = 0 on this worker. Its installed 0249A05D
        // mip hook enters its own child recording scope.
        unsafe {
            let update: unsafe extern "sysv64" fn(usize, u32) =
                std::mem::transmute(m.global(0x0249_9A20));
            update(item, 0);
        }
    }
    // 0249A790 invokes the graphics producer before 0249DBE0.
    let reset = super::water_surface_reset::select(&m)?;
    let alternate = reset.is_none();
    if let Some(plans) = reset {
        with_child(
            Domain::Graphics,
            Producer::Job { fn_va: ctx.job.fn_va, serial: ctx.job.serial },
            || super::water_surface_clear::record(&m, image, ctx, &plans),
        )??;
    } else {
        super::job::log_once("surface-wave-alternate", || "surface wave alternate path 02497347".into());
    }
    let snapshot = super::water_masked::snapshot(&m, tls)?;
    with_child(
        Domain::Compute,
        Producer::Job {
            fn_va: ctx.job.fn_va,
            serial: ctx.job.serial,
        },
        || {
            super::water_surface_driver::run(&mut m, image, tls, &snapshot, ctx, alternate)?;
            super::water_ocean_record::record(&mut m, image, ctx, snapshot)
        },
    )??;
    if run_queue {
        queue_targets(&mut m, image, tls, ctx.job, None)
    } else if let Some(ticket) = release {
        super::water_queue::previous(image, ticket)
    } else {
        Ok(())
    }
}

fn queue_targets(m: &mut ImageMemory, image: usize, tls: usize, job: JobRef, wait: Option<usize>) -> Result<()> {
    use sv_frame::recording_scope::{Domain, Producer, with_child};
    with_child(Domain::Graphics, Producer::Job { fn_va: job.fn_va, serial: job.serial },
        || super::water_queue::record(m, image, tls, wait))?
}

pub(crate) fn billboard_queue(image: usize, tls: usize, job: JobRef) -> Result<()> {
    let mut m = ImageMemory::live()?;
    if let Some(Route::Queue {wait}) = select(&m, &job)? {
        queue_targets(&mut m, image, tls, job, Some(wait))?;
    }
    Ok(())
}

pub(crate) fn wet_update(image: usize, ctx: &mut sv_frame::frame_graph::JobCtx<'_>) -> Result<()> {
    use sv_frame::recording_scope::{Domain, Producer, with_child};
    let m = ImageMemory::live()?;
    // Job 82 also owns depth processing before the wet update. Diagnose
    // independent inputs together and preserve the original missing-writer
    // refusal in the consumer until this operation can actually record.
    let job = ctx.job;
    // Phase C (BuildSceneDepthPyramid(0), 0315CB80 l.2191) precedes the
    // depth processing and wet update in stock order. Failure is logged and
    // the remaining independent phases still run.
    let pyramid = with_child(Domain::Compute, Producer::Job { fn_va: job.fn_va, serial: job.serial },
        || crate::startup_output::startup_row180_effects::run_job82(image, ctx))?;
    if let Err(error) = pyramid {
        super::job::log_once("job82-depth-pyramid", || format!("job82 depth pyramid refused: {error:#}"));
    }
    let depth = with_child(Domain::Compute, Producer::Job { fn_va: job.fn_va, serial: job.serial },
        || super::depth_processing::record(&m, image, ctx))??;
    if let Err(error) = depth {
        super::job::log_once("depth-processing-inputs", || format!("job82 depth processing refused: {error:#}"));
    }
    if let Some(Route::Wet { dependency }) = select(&m, &ctx.job)? {
        let job = ctx.job;
        with_child(Domain::Compute, Producer::Job { fn_va: job.fn_va, serial: job.serial },
            || super::water_wet_record::record(&m, image, ctx, dependency))??;
    }
    with_child(Domain::Compute, Producer::Job { fn_va: job.fn_va, serial: job.serial },
        || crate::native_lighting::cascade_route::record_queued(ctx))??;
    Ok(())
}

pub(crate) fn observe(image: usize, tls: usize, job: &JobRef) {
    if !matches!(job.fn_va, EARLY | BILLBOARD | TAIL) {
        return;
    }
    let Ok(mem) = ImageMemory::live() else { return };
    let route = select(&mem, job);
    let key = u64::from(job.fn_va) * 4
        + match &route {
            Ok(Some(_)) => 1,
            Ok(None) => 0,
            Err(_) => 2,
        };
    sv_core::startup_guard_log::observe_once("water job inputs", key, || {
        let mut detail = format!(
            "job={:08X} serial={} route={route:x?}",
            job.fn_va, job.serial
        );
        if matches!(route, Ok(Some(Route::Early { .. }))) {
            // The driver republishes flags at 0249E0EC. A scheduler-entry
            // snapshot alone cannot establish that the masked loop ran.
            let masked = super::water_masked::snapshot(&mem, tls).map(|s| {
                (
                    s.scene,
                    s.flags,
                    s.last,
                    s.mask,
                    s.owner_slot,
                    s.driver,
                    s.updates.len(),
                )
            });
            detail.push_str(&format!(" pre_driver_scene_flags_last_mask={masked:x?}"));
            for i in 0..3 {
                detail.push_str(&format!(" cascade{i}={:?}", describe(&mem, image, i)));
            }
        }
        if matches!(route, Ok(Some(Route::Wet { .. }))) {
            detail.push_str(&format!(
                " wet packets={:?}",
                super::water_batch::preflight(&mem, image)
            ));
        }
        detail
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;
    fn job(fn_va: u32) -> JobRef {
        JobRef {
            fn_va,
            job_type: 0,
            argument: 0x10000,
            flags: 0,
            serial: 3,
        }
    }
    #[test]
    fn disabled_second_water_bank_leaves_root_unread() -> Result<()> {
        use super::super::water_inputs;
        let mut m = FakeMemory::default();
        m.put_u64(m.g(water_inputs::SECOND_ROOT), u64::MAX)?;
        m.put_u8(m.g(water_inputs::SECOND_ENABLED) + 1, 1)?;
        assert_eq!(second_water_item(&m, 0x10000)?, None);
        Ok(())
    }

    #[test]
    fn enabled_second_water_bank_loads_item_for_current_worker() -> Result<()> {
        use super::super::water_inputs;
        use crate::native_geometry::title_mem::tls;
        let mut m = FakeMemory::default();
        m.put_u8(0x10000 - tls::THREAD_FLAGS, 4)?;
        m.put_u8(m.g(water_inputs::SECOND_ENABLED) + 1, 1)?;
        m.put_u64(m.g(water_inputs::SECOND_ROOT), 0x20000)?;
        m.put_u64(0x20008, 0x1234_5678_9ABC)?;
        assert_eq!(second_water_item(&m, 0x10000)?, Some(0x1234_5678_9ABC));
        Ok(())
    }

    #[test]
    fn ocean_texture_is_not_a_view_wrapper() -> Result<()> {
        use super::super::water_ocean_bind::Input;
        let mut m = FakeMemory::default();
        m.put_u64(0x10008, 0x8000400010000)?;
        m.put_u64(0x10028, 0x20000)?;
        m.put_u64(0x20008, 0x10000)?;
        for (input, object) in [
            (Input::Sampled(0xB17757C), 0x10000),
            (Input::Sampled(0xB17757A), 0x20000),
            (Input::Storage(0xB177586), 0x20000),
        ] {
            assert_eq!(ocean_record(&m, input, object)?, (0x10000, 0x20000));
        }
        assert!(ocean_record(&m, Input::Sampled(0xB17757C), usize::MAX).is_err());
        assert!(ocean_record(&m, Input::Sampled(0xB17757C), 0x30000).is_err());
        Ok(())
    }

    #[test]
    fn transform_edges_are_scoped_to_the_previous_dispatch() {
        for (i, slot) in [0x0B17_7580, 0x0B17_7582, 0x0B17_7584, 0x0B17_7586]
            .into_iter()
            .enumerate()
        {
            let input = 0x0B17_7572 + 2 * i as u32;
            assert_eq!(transform_slot(1 + i / 2, input).unwrap().0, slot);
            assert!(transform_slot(2 - i / 2, input).is_err());
            assert!(transform_slot(4, input).is_err());
        }
    }

    #[test]
    fn queue_runs_inline_or_after_the_same_ticket() -> Result<()> {
        let mut m = FakeMemory::default();
        assert_eq!(select(&m, &job(EARLY))?, None);
        m.put_u8(0x10774, 1)?;
        m.put_u8(m.g(0x0BF5_F4DC), 1)?;
        m.put_u8(m.g(0x0BF5_F4DE), 3)?;
        for (va, id) in [(0x0BF6_8958, 41), (0x0BF6_8960, 42), (0x0BF6_8968, 43)] {
            m.put_u64(m.g(va), id)?;
        }
        assert_eq!(
            select(&m, &job(EARLY))?,
            Some(Route::Early {
                run_queue: true,
                release: None
            })
        );
        assert_eq!(select(&m, &job(BILLBOARD))?, None);
        assert_eq!(
            select(&m, &job(TAIL))?,
            Some(Route::Wet { dependency: None })
        );
        m.put_u8(m.g(0x0BF5_F4E2), 1)?;
        assert_eq!(
            select(&m, &job(EARLY))?,
            Some(Route::Early {
                run_queue: false,
                release: Some(41)
            })
        );
        assert_eq!(
            select(&m, &job(BILLBOARD))?,
            Some(Route::Queue { wait: 41 })
        );
        assert_eq!(
            select(&m, &job(TAIL))?,
            Some(Route::Wet {
                dependency: Some((42, 43))
            })
        );
        m.put_u8(m.g(0x0BF5_F4E3), 1)?;
        for site in [EARLY, BILLBOARD, TAIL] {
            assert_eq!(select(&m, &job(site))?, None);
        }
        Ok(())
    }
}
