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

fn backing(m: &dyn TitleMemory, record: usize) -> Result<usize> {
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

fn describe_ocean(
    m: &dyn TitleMemory,
    image: usize,
    ocean: super::water_ocean::Ocean,
) -> Result<String> {
    use super::water_ocean_bind::Input;
    let bank = crate::startup_row181_rest::water_programs(image)?;
    let mut result = String::new();
    for d in ocean.dispatches {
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
            let native = backing(m, record).map(|key| {
                let owner = tex::resolve_backing(image, key);
                (
                    key,
                    owner.map(|o| (o.generation, o.image.format, o.image.usage)),
                )
            });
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
    let extra = describe(grid.extra, 0x0DC8_B150 + 0x90 * i as u32);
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
        "variation={} groups={:?} pipeline={program:?} primary={primary:x?} extra={extra:x?} {inputs}",
        grid.variation, grid.groups
    ))
}

pub(crate) fn observe(image: usize, job: &JobRef) {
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
            for i in 0..3 {
                detail.push_str(&format!(" cascade{i}={:?}", describe(&mem, image, i)));
            }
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
