//! Job 82 water block, range 34h. Graphics release and compute wait at
//! 03162104/031621CA collapse to dependencies on the shared queue.
//! Keep the 031637DF result local to this primary until T0 takes it.
use super::{
    services,
    water_batch::{self, Chain},
    water_compute, water_initial, water_jobs, water_mip_packet, water_ocean_record,
    water_ocean_resources::Step,
    water_placement,
    water_sources::Source,
    water_wet_order, water_wet_packet,
};
use crate::{
    native_geometry::title_mem::TitleMemory,
    startup_reader_chokes::{self as chokes, Lease},
};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::{Arc, Mutex, Weak};
use sv_frame::{
    FrameGeneration,
    frame_graph::JobCtx,
    resource_access::{AccessState, AspectClass, SubRange, Want},
};

#[derive(Debug, PartialEq)]
struct Output {
    backing: usize,
    view: usize,
    image: vk::Image,
    generation: u64,
    levels: u32,
}
struct Batch {
    frame: FrameGeneration,
    command: vk::CommandBuffer,
    image: usize,
    ticket: usize,
    epoch: u32,
    outputs: Vec<Output>,
}
static LAST: Mutex<Option<Weak<Batch>>> = Mutex::new(None);

fn identity(m: &dyn TitleMemory, image: usize, r: &water_compute::Record) -> Result<Output> {
    let backing = water_jobs::backing(m, r.view)?;
    let v = water_placement::wet_output(m, image, backing, r.output, r.view)?;
    Ok(Output {
        backing,
        view: r.view,
        image: v.image,
        generation: v.generation,
        levels: water_placement::levels(image, backing, &v)?,
    })
}

struct Prepared {
    output: Output,
    steps: Vec<Step>,
    clears: Vec<(vk::Image, chokes::InitialTransfer)>,
}

// 031627BE retains BF6E088 even when the output selected through BF68E70
// is smaller. 03162B21 dispatches the full logical grid. The lowered
// img_store queries the bound native view and predicates each texel write.
fn covers(size: u32, extent: vk::Extent2D) -> bool {
    extent.width > 0 && extent.height > 0 && size >= extent.width && size >= extent.height
}

fn prepare(
    m: &dyn TitleMemory,
    image: usize,
    key: FrameGeneration,
    command: vk::CommandBuffer,
    c: Chain,
) -> Result<Prepared> {
    let output = identity(m, image, &c.record)?;
    ensure!(
        output.image == c.output.image && output.generation == c.output.generation,
        "wet output changed"
    );
    let size = u32::try_from(c.record.size)?;
    ensure!(
        covers(size, c.output.extent),
        "wet size {size} vs {:?}",
        c.output.extent
    );
    let mut levels = 1;
    for mip in &c.mips {
        ensure!(mip.dispatch.base + 1 == levels, "nonconsecutive wet mips");
        levels += mip.dispatch.levels;
    }
    ensure!(
        levels == output.levels,
        "wet writes {levels} of {} native levels",
        output.levels
    );
    let mut clears = Vec::new();
    for source in std::iter::once(&c.source).chain(c.extra.iter()) {
        match source {
            Source::Recorded { .. } | Source::RecordedPlacement(..) => (),
            Source::Initialized(v) => {
                let handle = v.image().image;
                clears.push((
                    handle,
                    water_initial::ready(image, handle, v.format(), key, command)?,
                ));
            }
            _ => anyhow::bail!("wet source {}", source.describe()),
        }
    }
    let mut steps = vec![water_wet_packet::prepare(&c)?];
    for mip in &c.mips {
        steps.push(water_mip_packet::prepare(mip)?);
    }
    Ok(Prepared {
        output,
        steps,
        clears,
    })
}

pub(super) fn record(
    m: &dyn TitleMemory,
    image: usize,
    ctx: &mut JobCtx<'_>,
    tickets: Option<(usize, usize)>,
) -> Result<()> {
    *LAST.lock().ok().context("wet receipt lock")? = None;
    if let Some((input, output)) = tickets {
        ensure!(
            input != 0 && output != 0 && input != output,
            "invalid water tickets"
        );
    }
    ctx.select_range(0x34)?;
    let command = *ctx.segment().context("wet command")?;
    let key = crate::startup_output::active_frame_generation()?;
    let epoch = m.u32_at(m.global(0x0E7B_B964))?;
    let programs = crate::startup_row181_rest::water_programs(image)?;
    let mut ready = Vec::new();
    let mut failures = Vec::new();
    for (i, r) in water_compute::records(m)?.into_iter().enumerate() {
        match water_batch::capture(m, image, r, &programs)
            .and_then(|c| prepare(m, image, key, command, c))
        {
            Ok(p) => ready.push(p),
            Err(e) => failures.push(format!("wet record {i}: {e:#}")),
        }
    }
    ensure!(failures.is_empty(), "{}", failures.join(", "));
    let counts = ready.iter().map(|p| p.steps.len() - 1).collect::<Vec<_>>();
    let order = water_wet_order::ordered(&counts)?;
    for (i, p) in ready.iter().enumerate() {
        ensure!(
            !ready[..i].iter().any(|q| q.output.image == p.output.image),
            "duplicate wet image"
        );
        ensure!(
            !p.steps[0]
                .accesses
                .iter()
                .any(|a| !a.storage && ready.iter().any(|q| q.output.image == a.image)),
            "wet input aliases batch output"
        );
    }
    services::with_job_recording(&mut |rec| {
        ensure!(
            rec.key == Some(key) && rec.command == command,
            "wet primary changed"
        );
        for p in &ready {
            for &(handle, receipt) in &p.clears {
                ensure!(
                    chokes::initial_transfer(image, handle)? == Some(receipt),
                    "stale wet clear"
                );
            }
            for step in &p.steps {
                step.bindings.validate_dispatch(rec, step.groups)?;
            }
        }
        let mut barriers = 0;
        for &(i, j) in &order {
            let p = &ready[i];
            let step = &p.steps[j];
            let lease: Lease = step.bindings.clone();
            for &a in &step.accesses {
                if j == 0 && !a.storage {
                    barriers += water_ocean_record::transition(image, rec, a, &lease, false)?;
                    continue;
                }
                let levels = p.output.levels;
                if j == 0 && a.alias {
                    barriers += chokes::begin_aliased_compute_chain(
                        rec, image, a.image, a.format, &lease, levels,
                    )?;
                    continue;
                }
                if j == 0 {
                    chokes::drain_first_init_of(rec, image, a.image)?;
                }
                let plane = SubRange {
                    mip0: a.range.base_mip_level,
                    mips: 1,
                    layer0: 0,
                    layers: 1,
                    aspect: AspectClass::Color,
                };
                barriers += chokes::apply_image_access(
                    rec,
                    image,
                    a.image,
                    a.format,
                    Some((levels, 1)),
                    Some(plane),
                    Want::State(AccessState {
                        layout: vk::ImageLayout::GENERAL,
                        stage: vk::PipelineStageFlags2::COMPUTE_SHADER,
                        access: if a.storage {
                            vk::AccessFlags2::SHADER_STORAGE_WRITE
                        } else {
                            vk::AccessFlags2::SHADER_SAMPLED_READ
                        },
                    }),
                    &lease,
                )?;
            }
            // SAFETY: the complete batch was validated on this active primary.
            unsafe {
                step.bindings.dispatch(rec, step.groups)?;
            }
        }
        // Expose every written plane, including those never sampled by a later mip.
        for p in &ready {
            let step = &p.steps[0];
            let a = step
                .accesses
                .iter()
                .find(|a| a.storage)
                .context("missing wet destination")?;
            let lease: Lease = step.bindings.clone();
            barriers += chokes::apply_image_access(
                rec,
                image,
                a.image,
                a.format,
                Some((p.output.levels, 1)),
                None,
                Want::State(AccessState {
                    layout: vk::ImageLayout::GENERAL,
                    stage: vk::PipelineStageFlags2::ALL_GRAPHICS
                        | vk::PipelineStageFlags2::COMPUTE_SHADER,
                    access: vk::AccessFlags2::SHADER_SAMPLED_READ,
                }),
                &lease,
            )?;
        }
        if let Some((_, ticket)) = tickets {
            let batch = Arc::new(Batch {
                frame: key,
                command,
                image,
                ticket,
                epoch,
                outputs: ready.drain(..).map(|p| p.output).collect(),
            });
            let weak = Arc::downgrade(&batch);
            (rec.retain)(batch)?;
            *LAST.lock().ok().context("wet receipt lock")? = Some(weak);
        }
        sv_core::startup_guard_log::observe_once(
            "water wet batch recorded",
            counts.len() as u64,
            || {
                format!(
                    "frame={key:?} tickets={tickets:x?} epoch={epoch} records={} dispatches={} barriers={barriers}",
                    counts.len(),
                    order.len()
                )
            },
        );
        Ok(())
    })
}

pub(super) fn consume(m: &dyn TitleMemory, image: usize, ticket: usize) -> Result<()> {
    let b = LAST
        .lock()
        .ok()
        .context("wet receipt lock")?
        .as_ref()
        .and_then(Weak::upgrade)
        .context("missing wet batch")?;
    ensure!(
        b.image == image && b.ticket == ticket && b.epoch == m.u32_at(m.global(0x0E7B_B964))?,
        "wrong wet ticket or epoch"
    );
    let outputs = water_compute::records(m)?
        .iter()
        .map(|r| identity(m, image, r))
        .collect::<Result<Vec<_>>>()?;
    ensure!(
        outputs == b.outputs,
        "wet outputs changed {outputs:?} vs {:?}",
        b.outputs
    );
    services::with_job_recording(&mut |rec| {
        ensure!(
            rec.key == Some(b.frame) && rec.command == b.command,
            "wet producer not ordered on T0 primary"
        );
        Ok(())
    })?;
    sv_core::startup_guard_log::observe_once("water T0 dependency", ticket as u64, || {
        format!(
            "frame={:?} ticket={ticket:#x} epoch={} outputs={}",
            b.frame,
            b.epoch,
            b.outputs.len()
        )
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wet_logical_grid_can_exceed_but_must_cover_the_view() {
        let extent = vk::Extent2D {
            width: 256,
            height: 256,
        };
        assert!(covers(512, extent));
        assert!(covers(256, extent));
        assert!(!covers(255, extent));
        assert!(!covers(
            256,
            vk::Extent2D {
                height: 512,
                ..extent
            }
        ));
        assert!(!covers(
            256,
            vk::Extent2D {
                width: 512,
                ..extent
            }
        ));
        assert!(!covers(512, vk::Extent2D::default()));
    }
}
