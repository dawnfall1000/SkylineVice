//! 0615C6D6..0615CCD8, first-use surface simulation on the alternate
//! graphics route. The initial integer clear writes zero to every texel.
//! CS1432 +2E4..2F8 therefore branches to +13CC before any of the grid
//! reads. Nonzero masks need the CS1418/1419 pair-list producer instead.
use super::{
    services,
    water_disturbance::Packed,
    water_initial, water_ocean_record,
    water_ocean_resources::{Access, Step},
    water_surface_filters, water_surface_update, water_surface_wave, water_writes,
};
use crate::native_geometry::title_mem::TitleMemory;
use crate::startup_reader_chokes::{self as chokes, Lease, Recording};
use anyhow::{Context, Result, ensure};
use ash::vk;
use sv_frame::frame_graph::JobCtx;

fn same(a: Access, b: Access) -> bool {
    a.image == b.image && a.format == b.format && a.generation == b.generation && a.alias == b.alias
}

fn initial(
    image: usize,
    a: Access,
    verified: &[(vk::Image, chokes::InitialTransfer)],
) -> Result<()> {
    let state = chokes::tracked_whole_access(image, a.image)?;
    ensure!(
        !a.alias
            && chokes::initial_transfer(image, a.image)?
                .is_some_and(|t| verified.contains(&(a.image, t)))
            // The receipt survives only read-only uses (image tracker), so it proves the contents
            // are still the first clear; the current state is that clear or a later read
            // (frame 2 reads the untouched history again, live2e).
            && state.is_some(),
        "surface input {:?} generation {} needs matching initial clear, state {state:?}",
        a.image,
        a.generation
    );
    Ok(())
}

fn validate(
    rec: &Recording<'_>,
    image: usize,
    steps: &[Step; 3],
    verified: &[(vk::Image, chokes::InitialTransfer)],
) -> Result<Access> {
    let mut produced: Vec<Access> = Vec::new();
    let mut initial_inputs = Vec::new();
    let mut problems = Vec::new();
    for (i, step) in steps.iter().enumerate() {
        step.bindings.validate_dispatch(rec, step.groups)?;
        ensure!(
            step.variation == 41 + i
                && step.groups == steps[0].groups
                && step.accesses.len() == [5, 3, 2][i],
            "unexpected surface sequence"
        );
        let output = step
            .accesses
            .iter()
            .copied()
            .find(|a| a.storage)
            .context("missing wave output")?;
        ensure!(
            output.format == vk::Format::R16_SFLOAT
                && !output.immutable
                && !output.read_old
                && !produced
                    .iter()
                    .chain(initial_inputs.iter())
                    .any(|a| a.image == output.image),
            "invalid wave output {output:?}"
        );
        let mut linked = 0;
        for a in &step.accesses {
            if a.immutable {
                ensure!(i == 0 && !a.storage, "unexpected immutable wave input");
                continue;
            }
            let r = a.range;
            ensure!(
                a.image != vk::Image::null()
                    && r.aspect_mask == vk::ImageAspectFlags::COLOR
                    && r.base_array_layer == 0
                    && r.layer_count == 1
                    && r.base_mip_level == 0
                    && r.level_count == 1,
                "invalid wave plane {a:?}"
            );
            if a.storage {
                ensure!(same(*a, output), "extra output");
                continue;
            }
            ensure!(a.image != output.image, "wave input overlaps output");
            if let Some(writer) = produced.iter().find(|w| w.image == a.image) {
                ensure!(
                    same(*writer, *a) && same(*produced.last().unwrap(), *a),
                    "stale wave intermediate"
                );
                linked += 1;
            } else if i == 0 {
                if let Err(e) = initial(image, *a, verified) {
                    problems.push(e);
                }
                initial_inputs.push(*a);
            } else {
                ensure!(
                    i == 1
                        && a.format == vk::Format::R16_SFLOAT
                        && initial_inputs.iter().any(|b| same(*b, *a)),
                    "unknown wave history"
                );
            }
        }
        ensure!(
            linked == usize::from(i > 0),
            "wave stage lacks its predecessor"
        );
        produced.push(output);
    }
    ensure!(
        initial_inputs.len() == 3
            && initial_inputs
                .iter()
                .filter(|a| a.format == vk::Format::R32_UINT)
                .count()
                == 1
            && initial_inputs
                .iter()
                .filter(|a| a.format == vk::Format::R16_SFLOAT)
                .count()
                == 2,
        "wave history or mask mismatch"
    );
    if !problems.is_empty() {
        return Err(problems
            .remove(0)
            .context(format!("other surface dependencies {problems:?}")));
    }
    Ok(produced[2])
}

pub(super) fn record(
    m: &dyn TitleMemory,
    image: usize,
    tls: usize,
    scene: usize,
    packed: &Packed,
    ctx: &mut JobCtx<'_>,
) -> Result<()> {
    let Some(w) = water_surface_wave::capture(m, tls, scene)? else {
        return Ok(());
    };
    let update = water_surface_update::prepare(m, image, scene, &w, Some(&packed.rows));
    let filters = water_surface_filters::prepare(m, image, scene, &w);
    let (u, [x, y]) = match (update, filters) {
        (Ok(u), Ok(f)) => (u, f),
        (Err(e), other) => return Err(e.context(format!("surface filters {:?}", other.err()))),
        (_, Err(e)) => return Err(e),
    };
    let steps = [u.step, x, y];
    ctx.select_range(7)?;
    let segment = *ctx.segment().context("missing surface segment")?;
    // Poll prior fences before borrowing the worker context for recording.
    let key = crate::startup_output::active_frame_generation()?;
    let mut verified = Vec::new();
    let mut missing = Vec::new();
    for a in steps[0]
        .accesses
        .iter()
        .filter(|a| !a.storage && !a.immutable)
    {
        match water_initial::ready(image, a.image, a.format, key, segment) {
            Ok(receipt) => verified.push((a.image, receipt)),
            Err(e) => missing.push(format!("{:?} generation {}: {e:#}", a.image, a.generation)),
        }
    }
    ensure!(missing.is_empty(), "surface inputs at {key:?}: {missing:?}");
    services::with_job_recording(&mut |rec| {
        ensure!(
            rec.key == Some(key) && rec.command == segment,
            "surface command mismatch"
        );
        let final_write = validate(rec, image, &steps, &verified)?;
        let mut barriers = 0;
        for step in &steps {
            let lease: Lease = step.bindings.clone();
            for &a in &step.accesses {
                barriers += water_ocean_record::transition(image, rec, a, &lease, a.storage)?;
            }
            // SAFETY: all three dispatches validated against this primary
            // outside rendering. Each dispatch retains its complete bindings.
            unsafe {
                step.bindings.dispatch(rec, step.groups)?;
            }
        }
        water_writes::publish(rec, image, final_write, 1434)?;
        sv_core::startup_guard_log::observe_once("surface wave recorded", scene as u64, || {
            format!(
                "CS1432..1434 frame={:?} groups={:?} barriers={barriers} packed={} output={:?} gen={}",
                rec.key,
                w.groups,
                packed.rows.len() / 0x70,
                final_write.image,
                final_write.generation
            )
        });
        Ok(())
    })
}
