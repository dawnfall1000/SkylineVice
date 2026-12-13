//! Type 17, 0249E72A..0249E783. Records only the selected masked grid loop.
//! The queue release and wetupdate ticket belong to later producers.
use super::{
    services,
    water_masked::Snapshot,
    water_ocean_resources::{self, Access, Step},
};
use crate::native_geometry::title_mem::TitleMemory;
use crate::startup_reader_chokes::{self as chokes, Lease, Recording};
use anyhow::{Context, Result, ensure};
use ash::vk;
use sv_frame::{
    frame_graph::JobCtx,
    resource_access::{AccessState, Want},
};

struct Grid {
    address: usize,
    steps: Vec<Step>,
}

// Only a matching write makes a transform readable. The immutable
// dictionary is published after eager upload on this graphics queue.
fn validate_access(prior: &mut Vec<Access>, access: Access) -> Result<()> {
    ensure!(access.image != vk::Image::null(), "missing ocean VkImage");
    if access.immutable {
        ensure!(!access.storage && !access.alias, "writable dictionary");
        return Ok(());
    }
    let r = access.range;
    ensure!(
        r.aspect_mask == vk::ImageAspectFlags::COLOR
            && r.base_mip_level == 0
            && r.level_count == 1
            && r.base_array_layer == 0
            && r.layer_count == 1,
        "ocean requires a single color plane"
    );
    let writer = prior.iter().find(|a| a.image == access.image);
    if access.storage {
        ensure!(
            writer.is_none(),
            "overlapping ocean writes {:?}",
            access.image
        );
        prior.push(access);
    } else {
        let w = writer.context("ocean input needs a prior spectrum or transform writer")?;
        ensure!(
            w.format == access.format
                && w.generation == access.generation
                && w.alias == access.alias,
            "ocean writer generation changed"
        );
    }
    Ok(())
}

fn validate(grid: &Grid, rec: &Recording<'_>) -> Result<()> {
    let mut writers = Vec::new();
    for step in &grid.steps {
        step.bindings.validate_dispatch(rec, step.groups)?;
        // Validate reads before appending any write of this dispatch.
        for storage in [false, true] {
            for &a in step.accesses.iter().filter(|a| a.storage == storage) {
                validate_access(&mut writers, a)
                    .with_context(|| format!("CS{} {:?}", 725 + step.variation, a.image))?;
            }
        }
    }
    Ok(())
}

fn transition(
    image: usize,
    rec: &mut Recording<'_>,
    access: Access,
    lease: &Lease,
) -> Result<usize> {
    if access.immutable {
        return Ok(0);
    }
    if access.storage && access.alias {
        return chokes::begin_aliased_compute_write(rec, image, access.image, access.format, lease);
    }
    if access.storage {
        chokes::drain_first_init_of(rec, image, access.image)?;
    }
    chokes::apply_image_access(
        rec,
        image,
        access.image,
        access.format,
        Some((1, 1)),
        None,
        Want::State(AccessState {
            layout: vk::ImageLayout::GENERAL,
            stage: vk::PipelineStageFlags2::COMPUTE_SHADER,
            access: if access.storage {
                vk::AccessFlags2::SHADER_STORAGE_WRITE
            } else {
                vk::AccessFlags2::SHADER_SAMPLED_READ
            },
        }),
        lease,
    )
}

pub(super) fn record(
    m: &mut dyn TitleMemory,
    image: usize,
    ctx: &mut JobCtx<'_>,
    snapshot: Snapshot,
) -> Result<()> {
    if snapshot.updates.is_empty() {
        return Ok(());
    }
    let mut grids = Vec::new();
    let mut failures = Vec::new();
    for update in snapshot.updates {
        let result = update
            .ocean
            .and_then(|ocean| water_ocean_resources::prepare(m, image, &ocean));
        match result {
            Ok(steps) => grids.push(Grid {
                address: update.grid,
                steps,
            }),
            Err(err) => failures.push(err.context(format!("ocean grid {}", update.index))),
        }
    }
    if !failures.is_empty() {
        let first = failures.remove(0);
        return Err(first.context(format!(
            "{} grids prepared, other errors {failures:?}",
            grids.len()
        )));
    }

    // The job segment is the frame owner's primary. The job boundary has
    // no open render scope and no outstanding native draw block.
    ctx.select_range(7)?;
    let segment = *ctx.segment().context("missing ocean frame segment")?;
    let serial = ctx.job.serial;
    services::with_job_recording(&mut |rec| {
        let key = rec.key.context("missing ocean frame identity")?;
        ensure!(segment == rec.command, "ocean segment changed");
        for grid in &grids {
            validate(grid, rec)?;
        }
        let mut barriers = 0;
        let mut count = 0;
        for grid in &grids {
            for step in &grid.steps {
                let lease: Lease = step.bindings.clone();
                for &access in &step.accesses {
                    barriers += transition(image, rec, access, &lease)?;
                }
                // SAFETY: all grids validated before the first command,
                // same primary, outside rendering. dispatch retains its
                // descriptor set and all view, pipeline and buffer leases.
                unsafe {
                    step.bindings.dispatch(rec, step.groups)?;
                }
                count += 1;
            }
            // 0249E76D clears the update flags on return from 061545E0.
            m.put_u32(grid.address + 0xc, 0)?;
        }
        sv_core::startup_guard_log::observe_once(
            "ocean compute recorded",
            snapshot.scene as u64,
            || {
                format!(
                    "job=0249A640 serial={serial} frame={key:?} scene={:#x} grids={} dispatches={count} barriers={barriers}",
                    snapshot.scene,
                    grids.len()
                )
            },
        );
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;
    fn access(storage: bool) -> Access {
        Access {
            image: vk::Image::from_raw(1),
            format: vk::Format::R16G16_SFLOAT,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1),
            storage,
            immutable: false,
            generation: 2,
            alias: true,
        }
    }
    #[test]
    fn only_a_matching_producer_authorizes_the_read() -> Result<()> {
        let mut prior = Vec::new();
        assert!(validate_access(&mut prior, access(false)).is_err());
        validate_access(&mut prior, access(true))?;
        validate_access(&mut prior, access(false))?;
        for bad in [
            Access {
                generation: 3,
                ..access(false)
            },
            Access {
                alias: false,
                ..access(false)
            },
            access(true),
        ] {
            assert!(validate_access(&mut prior, bad).is_err());
        }
        Ok(())
    }
}
