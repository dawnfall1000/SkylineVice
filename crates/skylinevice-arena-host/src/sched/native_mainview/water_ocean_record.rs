//! Type 17, 0249E72A..0249E783. Masked spectra, queued keyframes and interpolation.
//! The queue release and wetupdate ticket belong to later producers.
use super::{
    services, water_interpolate, water_keyframes,
    water_masked::{Driver, Snapshot},
    water_ocean_content,
    water_ocean_resources::{self, Access, Step},
    water_sim_grid,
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
    address: Option<usize>,
    steps: Vec<Step>,
}

fn shader_id(variation: usize) -> u32 {
    match variation {
        9 => 1446,
        10 => 1447,
        _ => 725 + variation as u32,
    }
}

fn simulation_steps(m: &dyn TitleMemory, image: usize, i: usize) -> Result<Vec<Step>> {
    let grid = water_sim_grid::select(m, i)?;
    match &grid.source {
        water_sim_grid::Source::Interpolate { .. } => {
            Ok(vec![water_interpolate::prepare(m, image, &grid)?])
        }
        water_sim_grid::Source::ClearExtra {
            origin_word,
            origin_byte,
        } => {
            // 0249CCB0 calls 061545E0 for the primary before binding only
            // Extra to CS1447. The outer loop alone resets grid+C.
            let ocean =
                super::water_ocean::select(m, grid.grid, *origin_word, *origin_byte, grid.primary)?;
            let mut steps = water_ocean_resources::prepare(m, image, &ocean)?;
            steps.push(water_interpolate::prepare_clear(m, image, &grid)?);
            Ok(steps)
        }
    }
}

// Only a matching write makes a transform readable. The immutable
// dictionary is published after eager upload on this graphics queue.
fn validate_access(
    prior: &mut Vec<Access>,
    access: Access,
    cross: &dyn Fn(Access) -> Result<u32, String>,
) -> Result<()> {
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
    if let Some(w) = writer {
        ensure!(
            w.format == access.format
                && w.generation == access.generation
                && w.alias == access.alias,
            "ocean writer generation changed"
        );
    } else {
        if !access.storage {
            // A reused output of an earlier frame: contents are a valid
            // ocean output when generation, format and alias match. The
            // barrier comes from the image tracker in `transition`.
            if let Err(why) = cross(access) {
                anyhow::bail!(
                    "ocean input needs a prior spectrum, transform or keyframe writer ({why})"
                );
            }
            return Ok(());
        }
        prior.push(access);
    }
    Ok(())
}

fn distinct(accesses: &[Access]) -> Result<()> {
    for a in accesses.iter().filter(|a| a.storage) {
        ensure!(
            accesses.iter().filter(|b| b.image == a.image).count() == 1,
            "overlapping ocean descriptors {:?}",
            a.image
        );
        ensure!(
            !a.read_old || !a.alias,
            "interpolation cannot read a discarded alias"
        );
    }
    Ok(())
}

fn validate(
    image: usize,
    grid: &Grid,
    rec: &Recording<'_>,
    writers: &mut Vec<Access>,
) -> Result<()> {
    for step in &grid.steps {
        distinct(&step.accesses)?;
        step.bindings.validate_dispatch(rec, step.groups)?;
        // Validate reads before appending any write of this dispatch.
        for storage in [false, true] {
            for &a in step.accesses.iter().filter(|a| a.storage == storage) {
                validate_access(writers, a, &|x| {
                    water_ocean_content::check(image, x, rec.key)
                })
                .with_context(|| format!("CS{} {:?}", shader_id(step.variation), a.image))?;
            }
        }
    }
    Ok(())
}

pub(super) fn transition(
    image: usize,
    rec: &mut Recording<'_>,
    access: Access,
    lease: &Lease,
    first: bool,
) -> Result<usize> {
    if access.immutable {
        return Ok(0);
    }
    if access.storage && access.alias && first {
        return chokes::begin_aliased_compute_write(rec, image, access.image, access.format, lease);
    }
    if access.storage {
        let initialized = chokes::drain_first_init_of(rec, image, access.image)?;
        if access.read_old && first && !initialized {
            let state = chokes::tracked_whole_access(image, access.image)?;
            // The last use is a write, or (AF) an earlier frame's ocean writer left these
            // contents and only reads followed (live2p: the water draw sampled it in between).
            let written = state.is_some_and(|s| {
                s.access.intersects(
                    vk::AccessFlags2::TRANSFER_WRITE | vk::AccessFlags2::SHADER_STORAGE_WRITE,
                )
            });
            let provenance = if written {
                Ok(0)
            } else {
                water_ocean_content::check(image, access, rec.key)
            };
            ensure!(
                provenance.is_ok(),
                "CS1446 prior primary contents unverified {:?} generation {} state {state:?} ({})",
                access.image,
                access.generation,
                provenance.err().unwrap_or_default()
            );
        }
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
            access: if access.read_old {
                vk::AccessFlags2::SHADER_STORAGE_READ | vk::AccessFlags2::SHADER_STORAGE_WRITE
            } else if access.storage {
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
    if !matches!(snapshot.driver, Driver::Publish(flags) if flags & 8 != 0) {
        return Ok(());
    }
    let mut grids = Vec::new();
    let mut failures = Vec::new();
    let mut outer = super::water_outer::select(m, snapshot.scene, snapshot.last)?;
    let mut masked = snapshot.updates;
    // The job segment is the frame owner's primary. The job boundary has
    // no open render scope and no outstanding native draw block.
    ctx.select_range(7)?;
    let segment = *ctx.segment().context("missing ocean frame segment")?;
    let serial = ctx.job.serial;
    let mut writers = Vec::new();
    let mut frame = None;
    let mut recorded = Vec::new();
    for phase in ["outer", "masked", "keyframes", "interpolation"] {
        if matches!(phase, "outer" | "masked") {
            let updates = if phase == "outer" {
                &mut outer
            } else {
                &mut masked
            };
            for update in updates.drain(..) {
                // If a primary and a masked update share a grid, the
                // former has already cleared grid+C at the masked call.
                let ocean = if phase == "masked" && update.index >= 3 {
                    super::water_ocean::select(
                        m,
                        update.grid,
                        m.u32_at(m.global(0x0D83_6A88))?,
                        m.u8_at(m.global(0x0A8F_D07E))?,
                        0,
                    )
                } else {
                    update.ocean
                };
                match ocean.and_then(|ocean| water_ocean_resources::prepare(m, image, &ocean)) {
                    Ok(steps) => grids.push(Grid {
                        address: Some(update.grid),
                        steps,
                    }),
                    Err(e) => failures.push(e.context(format!("{phase} grid {}", update.index))),
                }
            }
        } else if phase == "keyframes" {
            for f in water_keyframes::select(m, snapshot.scene, snapshot.last)? {
                match water_ocean_resources::prepare_keyframe(m, image, &f.ocean) {
                    Ok(steps) => grids.push(Grid {
                        address: None,
                        steps,
                    }),
                    Err(e) => failures.push(e.context(format!(
                        "lane {} grid {} texture {:#x}",
                        f.lane, f.index, f.texture
                    ))),
                }
            }
        } else if phase == "interpolation" {
            for i in 0..3 {
                match simulation_steps(m, image, i) {
                    Ok(steps) => grids.push(Grid {
                        address: None,
                        steps,
                    }),
                    Err(e) => failures.push(e.context(format!("simulation grid {i}"))),
                }
            }
        }
        if !failures.is_empty() {
            let first = failures.remove(0);
            return Err(first.context(format!(
                "{phase}: {} grids prepared, other errors {failures:?}",
                grids.len()
            )));
        }
        if grids.is_empty() {
            continue;
        }
        services::with_job_recording(&mut |rec| {
            let key = rec.key.context("missing ocean frame identity")?;
            ensure!(segment == rec.command, "ocean segment changed");
            ensure!(*frame.get_or_insert(key) == key, "ocean frame changed");
            for grid in &grids {
                validate(image, grid, rec, &mut writers)?;
            }
            let mut barriers = 0;
            let mut count = 0;
            for grid in &grids {
                for step in &grid.steps {
                    let lease: Lease = step.bindings.clone();
                    for &access in &step.accesses {
                        let first = !recorded.contains(&access.image);
                        barriers += transition(image, rec, access, &lease, first)?;
                    }
                    // SAFETY: all grids validated before the first command,
                    // same primary, outside rendering. dispatch retains its
                    // descriptor set and all view, pipeline and buffer leases.
                    unsafe {
                        step.bindings.dispatch(rec, step.groups)?;
                    }
                    for a in step.accesses.iter().filter(|a| a.storage) {
                        let shader = shader_id(step.variation);
                        water_ocean_content::record(image, *a, shader, key);
                        if matches!(step.variation, 3 | 4 | 9 | 10)
                            && matches!(a.format, vk::Format::R16_SFLOAT | vk::Format::R32_SFLOAT)
                        {
                            super::water_writes::publish(rec, image, *a, shader)?;
                        }
                        if !recorded.contains(&a.image) {
                            recorded.push(a.image);
                        }
                    }
                    count += 1;
                }
                // 0249E76D clears the update flags on return from 061545E0.
                if let Some(address) = grid.address {
                    m.put_u32(address + 0xc, 0)?;
                }
            }
            sv_core::startup_guard_log::observe_once(
                match phase {
                    "outer" => "ocean outer grids recorded",
                    "masked" => "ocean compute recorded",
                    "keyframes" => "ocean keyframes recorded",
                    _ => "ocean simulation recorded",
                },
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
        })?;
        grids.clear();
    }
    Ok(())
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
            read_old: false,
            generation: 2,
            alias: true,
        }
    }
    #[test]
    fn only_a_matching_producer_authorizes_the_read() -> Result<()> {
        let mut prior = Vec::new();
        let none = |_: Access| Err("provenance: none".to_string());
        assert!(validate_access(&mut prior, access(false), &none).is_err());
        validate_access(&mut prior, access(true), &none)?;
        validate_access(&mut prior, access(false), &none)?;
        for bad in [
            Access {
                generation: 3,
                ..access(false)
            },
            Access {
                alias: false,
                ..access(false)
            },
        ] {
            assert!(validate_access(&mut prior, bad, &none).is_err());
        }
        validate_access(&mut prior, access(true), &none)?;
        assert_eq!(prior.len(), 1);
        // a read with no same-record writer needs earlier-frame provenance
        let mut fresh = Vec::new();
        let ok = |_: Access| Ok(727);
        validate_access(&mut fresh, access(false), &ok)?;
        assert!(fresh.is_empty());
        assert!(validate_access(&mut fresh, access(false), &none).is_err());
        assert!(distinct(&[access(true), access(true)]).is_err());
        assert!(distinct(&[access(true), access(false)]).is_err());
        assert!(
            distinct(&[Access {
                read_old: true,
                ..access(true)
            }])
            .is_err()
        );
        Ok(())
    }
}
