//! WaterSimMgr interpolation at 0249D068 and extra clear at 0249CE63. Preparing descriptors
//! retains resources but does not establish keyframe or prior UAV contents.
use super::{
    water_jobs::backing,
    water_ocean_resources::{Access, Step, constants, image_resource, persistent},
    water_placement::{WaterView, early_output},
    water_sim_bind::Input,
    water_sim_grid::{self, Grid, Source},
};
use crate::native_geometry::title_mem::TitleMemory;
use crate::startup_deferred_tiled_vk::{Binding, Resource, StageBindings};
use crate::startup_prim_texfamily as tex;
use crate::startup_reader_chokes::Lease;
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::sync::Arc;

fn validate_keyframe(
    expected: vk::Extent2D,
    extent: vk::Extent3D,
    format: vk::Format,
    ty: vk::ImageViewType,
    range: vk::ImageSubresourceRange,
) -> Result<()> {
    ensure!(
        ty == vk::ImageViewType::TYPE_2D
            && format == vk::Format::R32_SFLOAT
            && extent.depth == 1
            && extent.width == expected.width
            && extent.height == expected.height
            && range.aspect_mask == vk::ImageAspectFlags::COLOR
            && range.base_mip_level == 0
            && range.level_count == 1
            && range.base_array_layer == 0
            && range.layer_count == 1,
        "CS1446 keyframe {ty:?} {format:?} {extent:?} {range:?}, expected R32_SFLOAT {expected:?}"
    );
    Ok(())
}

fn keyframe(image: usize, input: water_sim_grid::Input, extent: vk::Extent2D) -> Result<WaterView> {
    let src = tex::acquire_sampled_view(image, input.sampled, Some(input.texture))
        .with_context(|| format!("CS1446 keyframe lane {}", input.lane))?;
    let native = src.image();
    ensure!(
        native.image != vk::Image::null()
            && src.view() != vk::ImageView::null()
            && native.usage.contains(vk::ImageUsageFlags::SAMPLED)
            && !native.depth,
        "CS1446 lane {} lacks a sampled color image",
        input.lane
    );
    validate_keyframe(
        extent,
        native.extent,
        src.format(),
        src.view_type(),
        src.range(),
    )?;
    Ok(WaterView {
        image: native.image,
        view: src.view(),
        format: src.format(),
        range: src.range(),
        extent,
        generation: src.backing_generation(),
        alias: false,
        lease: Arc::new(src),
    })
}

fn check_inputs(inputs: &[Input]) -> Result<()> {
    let expected = [
        Input::Constants,
        Input::First,
        Input::Second,
        Input::Primary,
        Input::Extra,
    ];
    ensure!(
        inputs.len() == expected.len() && expected.iter().all(|i| inputs.contains(i)),
        "CS1446 incomplete interpolation descriptors {inputs:?}"
    );
    Ok(())
}

fn clear_extent(grid: &Grid) -> Result<vk::Extent2D> {
    let [width, height] = grid.extent;
    ensure!(
        matches!(&grid.source, Source::ClearExtra { .. })
            && grid.variation == 10
            && width != 0
            && height != 0
            && grid.groups == [width.div_ceil(8), height.div_ceil(8), 1],
        "CS1447 invalid clear source, variation or grid"
    );
    Ok(vk::Extent2D { width, height })
}

// The preceding 061545E0 ocean pass owns the primary and consumes both
// origin fields. CS1447 only writes the extra plane at table D slot 5.
pub(super) fn prepare_clear(m: &dyn TitleMemory, image: usize, grid: &Grid) -> Result<Step> {
    let extent = clear_extent(grid)?;
    let program = crate::startup_row181_rest::water_programs(image)?.simulation(false)?;
    let pipeline = &program.pipeline;
    let push = pipeline.push_layout(0);
    ensure!(
        push.dwords == 2
            && matches!(push.fields.as_slice(),
            [field] if field.name == "user" && field.at == 0 && field.dwords == 2),
        "unexpected CS1447 push layout {push:?}"
    );
    let ([Input::Extra], [d]) = (program.inputs.as_ref(), pipeline.descriptors(0)) else {
        bail!("CS1447 requires one extra output descriptor");
    };
    let view = early_output(
        image,
        backing(m, grid.extra)?,
        grid.extra,
        vk::Format::R16_SFLOAT,
        extent,
    )?;
    let access = Access {
        image: view.image,
        format: view.format,
        range: view.range,
        storage: true,
        read_old: false,
        immutable: false,
        generation: view.generation,
        alias: view.alias,
    };
    // The linked storage descriptor replaces the USER[0:1] table pointer.
    let bindings = pipeline.prepare_bindings(&[StageBindings {
        bindings: &[Binding {
            binding: d.binding,
            source: d.source.clone(),
            resource: image_resource(view.view, access),
            lease: view.lease,
        }],
        push: &[0; 2],
    }])?;
    Ok(Step {
        variation: 10,
        bindings,
        groups: grid.groups,
        accesses: vec![access],
    })
}

pub(super) fn prepare(m: &dyn TitleMemory, image: usize, grid: &Grid) -> Result<Step> {
    let Source::Interpolate { inputs, params } = &grid.source else {
        bail!("CS1446 requires keyframe interpolation");
    };
    let [width, height] = grid.extent;
    let area = width
        .checked_mul(height)
        .context("CS1446 grid area overflow")?;
    ensure!(
        grid.variation == 9
            && area != 0
            && grid.groups == [area.div_ceil(64), 1, 1]
            && params[8..12] == width.to_le_bytes(),
        "CS1446 invalid variation, grid or width constant"
    );
    let extent = vk::Extent2D { width, height };
    let program = crate::startup_row181_rest::water_programs(image)?.simulation(true)?;
    let pipeline = &program.pipeline;
    let push = pipeline.push_layout(0);
    ensure!(
        push.dwords == 4
            && matches!(push.fields.as_slice(),
            [field] if field.name == "user" && field.at == 0 && field.dwords == 4),
        "unexpected CS1446 push layout {push:?}"
    );
    check_inputs(&program.inputs)?;
    let descriptors = pipeline.descriptors(0);
    ensure!(
        descriptors.len() == program.inputs.len(),
        "CS1446 descriptor count changed"
    );
    let mut accesses = Vec::with_capacity(4);
    let mut bindings = Vec::with_capacity(descriptors.len());
    let mut failures = Vec::new();
    for (d, &input) in descriptors.iter().zip(program.inputs.iter()) {
        // The mounted linker already verified each descriptor's type and path.
        // The same keyframe can legitimately supply both inputs.
        let result = (|| -> Result<(Resource, Lease)> {
            let view = match input {
                Input::Constants => return constants(params),
                Input::First => keyframe(image, inputs[0], extent)?,
                Input::Second => keyframe(image, inputs[1], extent)?,
                Input::Primary => {
                    persistent(m, image, grid.primary, vk::Format::R16_SFLOAT, extent, true)?
                }
                Input::Extra => early_output(
                    image,
                    backing(m, grid.extra)?,
                    grid.extra,
                    vk::Format::R16_SFLOAT,
                    extent,
                )?,
            };
            // The UAV at table +64 is also read at shader +D4. Preserve
            // its generation for the writer check before recording.
            let access = Access {
                image: view.image,
                format: view.format,
                range: view.range,
                storage: matches!(input, Input::Primary | Input::Extra),
                read_old: input == Input::Primary,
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
                failures.push(error.context(format!("CS1446 binding {} {input:?}", d.binding)))
            }
        }
    }
    if !failures.is_empty() {
        let first = failures.remove(0);
        let resolved: Vec<_> = bindings.iter().map(|b| b.binding).collect();
        return Err(first.context(format!(
            "CS1446 resolved {resolved:?}, additional failures {failures:?}"
        )));
    }
    // USER[0:1] is overwritten before use. USER[2:3] is the table pointer
    // whose paths have all been replaced by the linked native descriptors.
    let bindings = pipeline.prepare_bindings(&[StageBindings {
        bindings: &bindings,
        push: &[0; 4],
    }])?;
    Ok(Step {
        variation: 9,
        bindings,
        groups: grid.groups,
        accesses,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_uses_two_dimensional_eight_wide_tiles() {
        let mut grid = Grid {
            primary: 0,
            extra: 0,
            grid: 0,
            extent: [17, 8],
            groups: [3, 1, 1],
            variation: 10,
            source: Source::ClearExtra {
                origin_word: 0,
                origin_byte: 0,
            },
        };
        assert!(clear_extent(&grid).is_ok());
        grid.groups = [1, 3, 1];
        assert!(clear_extent(&grid).is_err());
        grid.extent = [0, 17];
        grid.groups = [0, 3, 1];
        assert!(clear_extent(&grid).is_err());
    }

    #[test]
    fn interpolation_needs_each_role_once_in_linker_order() {
        let mut roles = [
            Input::Extra,
            Input::First,
            Input::Second,
            Input::Primary,
            Input::Constants,
        ];
        assert!(check_inputs(&roles).is_ok());
        assert!(check_inputs(&roles[..4]).is_err());
        roles[1] = Input::Second;
        assert!(check_inputs(&roles).is_err());
    }

    #[test]
    fn keyframes_are_exact_scalar_color_planes() {
        let extent = vk::Extent2D {
            width: 256,
            height: 256,
        };
        let size = vk::Extent3D {
            width: 256,
            height: 256,
            depth: 1,
        };
        let range = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(1)
            .layer_count(1);
        let format = vk::Format::R32_SFLOAT;
        let ty = vk::ImageViewType::TYPE_2D;
        assert!(validate_keyframe(extent, size, format, ty, range).is_ok());
        assert!(validate_keyframe(extent, size.width(128), format, ty, range).is_err());
        assert!(validate_keyframe(extent, size, vk::Format::R16_SFLOAT, ty, range).is_err());
        assert!(
            validate_keyframe(
                extent,
                size,
                format,
                vk::ImageViewType::TYPE_2D_ARRAY,
                range
            )
            .is_err()
        );
        for invalid in [
            range.base_mip_level(1),
            range.level_count(2),
            range.layer_count(2),
            range.base_array_layer(1),
            range.aspect_mask(vk::ImageAspectFlags::DEPTH),
        ] {
            assert!(validate_keyframe(extent, size, format, ty, invalid).is_err());
        }
    }
}
