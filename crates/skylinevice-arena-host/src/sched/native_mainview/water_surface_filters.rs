//! SurfaceWaveSim filters, 0615C9DF..0615CCD8. X consumes two ring samples
//! and publishes a temporary plane. Y consumes that plane for the wet reader.
use super::{
    water_jobs::backing,
    water_ocean_resources::{Access, Step, constants, image_resource, persistent},
    water_placement::{WaterView, early_output, transform},
    water_surface_bind::Input,
    water_surface_constants,
    water_surface_wave::Wave,
};
use crate::native_geometry::title_mem::TitleMemory;
use crate::startup_deferred_tiled_vk::{Binding, Resource, StageBindings};
use crate::startup_reader_chokes::Lease;
use anyhow::{Context, Result, bail, ensure};
use ash::vk;

const FORMAT: vk::Format = vk::Format::R16_SFLOAT;

pub(super) fn paired(m: &dyn TitleMemory, writer: usize, reader: usize) -> Result<usize> {
    let key = backing(m, writer)?;
    let sampled = backing(m, reader)?;
    ensure!(
        key == sampled,
        "surface wave writer {writer:#x} backing {key:#x}, reader {reader:#x} backing {sampled:#x}"
    );
    Ok(key)
}

pub(super) fn prepare(
    m: &dyn TitleMemory,
    image: usize,
    scene: usize,
    w: &Wave,
) -> Result<[Step; 2]> {
    let extent = vk::Extent2D {
        width: m.u32_at(scene.checked_add(0x2d1cc).context("wave width overflow")?)?,
        height: m.u32_at(scene.checked_add(0x2d1d0).context("wave height overflow")?)?,
    };
    ensure!(
        extent.width != 0
            && extent.height != 0
            && w.groups[2] == 1
            && w.groups[0].checked_mul(16) == Some(extent.width)
            && w.groups[1].checked_mul(16) == Some(extent.height),
        "surface wave filter groups {:?} do not cover {extent:?}",
        w.groups
    );
    let bank = crate::startup_row181_rest::water_programs(image)?;
    let wave = water_surface_constants::wave(m, scene).and_then(|bytes| constants(&bytes));
    let mut intermediate: Option<WaterView> = None;
    let mut stage = |variation: u32| -> Result<Step> {
        let program = bank.surface(variation)?;
        let pipeline = &program.pipeline;
        let push = pipeline.push_layout(0);
        ensure!(
            push.dwords == 2
                && matches!(push.fields.as_slice(),
                [field] if field.name == "user" && field.at == 0 && field.dwords == 2),
            "surface wave variation {variation} unexpected push layout {push:?}"
        );
        let descriptors = pipeline.descriptors(0);
        ensure!(
            descriptors.len() == program.inputs.len()
                && descriptors.len() == if variation == 42 { 5 } else { 3 },
            "surface wave variation {variation} descriptor count changed"
        );
        let mut accesses = Vec::new();
        let mut bindings = Vec::with_capacity(descriptors.len());
        let mut errors = Vec::new();
        for (d, &input) in descriptors.iter().zip(program.inputs.iter()) {
            let result = (|| -> Result<(Resource, Lease)> {
                let view = match (variation, input) {
                    (_, Input::WaveConstants) => {
                        return wave.as_ref().cloned().map_err(|e| anyhow::anyhow!("{e:#}"));
                    }
                    (42, Input::SimConstants) => {
                        return constants(&water_surface_constants::simulation(m, scene, true)?);
                    }
                    (42, Input::Sampled(0x0B17_761C)) => {
                        persistent(m, image, w.sampled[0], FORMAT, extent, false)?
                    }
                    (42, Input::Sampled(0x0B17_761E)) => {
                        persistent(m, image, w.sampled[1], FORMAT, extent, false)?
                    }
                    (42, Input::Storage(0x0B17_7622)) => {
                        let key = paired(m, w.writers[1], w.sampled[3])?;
                        let (dst, src) = transform(image, key, w.writers[1], FORMAT, extent)?;
                        intermediate = Some(src);
                        dst
                    }
                    (43, Input::Sampled(0x0B17_761C)) => {
                        intermediate.take().context("missing CS1433 intermediate")?
                    }
                    (43, Input::Storage(0x0B17_7622)) => {
                        let key = paired(m, w.writers[2], w.sampled[4])?;
                        early_output(image, key, w.writers[2], FORMAT, extent)?
                    }
                    _ => bail!("unexpected variation {variation} input {input:x?}"),
                };
                let access = Access {
                    image: view.image,
                    format: view.format,
                    range: view.range,
                    storage: matches!(input, Input::Storage(_)),
                    read_old: false,
                    immutable: false,
                    generation: view.generation,
                    alias: view.alias,
                };
                accesses.push(access);
                Ok((image_resource(view.view, access), view.lease))
            })();
            match result {
                Ok((resource, lease)) => bindings.push(Binding {
                    binding: d.binding,
                    source: d.source.clone(),
                    resource,
                    lease,
                }),
                Err(error) => {
                    errors.push(error.context(format!("binding {} {input:x?}", d.binding)))
                }
            }
        }
        if !errors.is_empty() {
            let first = errors.remove(0);
            let resolved: Vec<_> = bindings.iter().map(|b| b.binding).collect();
            return Err(first.context(format!(
                "resolved {resolved:?}, additional failures {errors:?}"
            )));
        }
        ensure!(
            !accesses
                .iter()
                .any(|a| a.storage && accesses.iter().any(|b| !b.storage && a.image == b.image)),
            "surface wave filter input and output overlap"
        );
        // All USER[0:1] table paths have been replaced by native bindings.
        let bindings = pipeline.prepare_bindings(&[StageBindings {
            bindings: &bindings,
            push: &[0; 2],
        }])?;
        Ok(Step {
            variation: variation as usize,
            bindings,
            groups: w.groups,
            accesses,
        })
    };
    let x = stage(42).context("CS1433 surface wave X");
    let y = stage(43).context("CS1434 surface wave Y");
    match (x, y) {
        (Ok(x), Ok(y)) => Ok([x, y]),
        (Err(x), Err(y)) => Err(x.context(format!("additional failure {y:#}"))),
        (Err(error), _) | (_, Err(error)) => Err(error),
    }
}
