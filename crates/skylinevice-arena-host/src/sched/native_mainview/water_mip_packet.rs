//! FastMipMaps CS16..31. Bind the planes selected at 03162EF4..03162FF2
//! by semantic, preserving the original per-dispatch base and group counts.
use super::{
    water_batch::Mip,
    water_mip_bind::Input,
    water_mips::Dispatch,
    water_ocean_resources::{Access, Step, constants, image_resource},
    water_placement::WaterView,
};
use crate::startup_deferred_tiled_vk::{Binding, StageBindings};
use anyhow::{Context, Result, ensure};
use ash::vk;

fn validate(
    dispatch: &Dispatch,
    sampled: &WaterView,
    outputs: &[WaterView],
    inputs: &[Input],
) -> Result<()> {
    let levels = dispatch.levels as usize;
    ensure!(
        dispatch.variation < 16
            && dispatch.levels == 1 + dispatch.variation % 4
            && dispatch.outputs.len() == levels
            && outputs.len() == levels
            && inputs.len() == levels + 3
            && inputs.contains(&Input::Constants)
            && inputs.contains(&Input::Sampled)
            && inputs.contains(&Input::StaticSampler)
            && (0..levels).all(|i| inputs.contains(&Input::Output(i))),
        "FastMipMaps variation {} requires {} consecutive outputs, got {} with {inputs:?}",
        dispatch.variation,
        levels,
        outputs.len()
    );
    let shift = dispatch
        .base
        .checked_add(4)
        .context("water mip group shift")?;
    let groups = [
        sampled.extent.width.checked_shr(shift).unwrap_or(0),
        sampled.extent.height.checked_shr(shift).unwrap_or(0),
        1,
    ];
    ensure!(
        !groups.contains(&0) && groups == dispatch.groups,
        "FastMipMaps groups {:?} disagree with native extent {:?} at mip {}",
        dispatch.groups,
        sampled.extent,
        dispatch.base
    );
    for (i, view) in std::iter::once(sampled).chain(outputs).enumerate() {
        let level = dispatch.base + i as u32;
        let range = view.range;
        ensure!(
            view.image != vk::Image::null()
                && view.view != vk::ImageView::null()
                && view.image == sampled.image
                && view.generation == sampled.generation
                && view.format == sampled.format
                && view.extent == sampled.extent
                && view.alias == sampled.alias
                && range.aspect_mask == vk::ImageAspectFlags::COLOR
                && range.base_mip_level == level
                && range.level_count == 1
                && range.base_array_layer == 0
                && range.layer_count == 1,
            "FastMipMaps requires level {level} of {:?} generation {}, got {:?} generation {} {range:?}",
            sampled.image,
            sampled.generation,
            view.image,
            view.generation
        );
    }
    Ok(())
}

pub(super) fn prepare(mip: &Mip) -> Result<Step> {
    let program = &mip.program;
    let dispatch = &mip.dispatch;
    validate(dispatch, &mip.sampled, &mip.outputs, &program.inputs)?;
    let pipeline = &program.pipeline;
    let descriptors = pipeline.descriptors(0);
    ensure!(
        descriptors.len() == program.inputs.len(),
        "FastMipMaps descriptor count changed"
    );
    let mut accesses = Vec::with_capacity(mip.outputs.len() + 1);
    let mut bindings = Vec::with_capacity(descriptors.len() - 1);
    for (d, &input) in descriptors.iter().zip(program.inputs.iter()) {
        let (resource, lease) = match input {
            Input::StaticSampler => continue, // owned by TiledPipeline
            Input::Constants => constants(dispatch.constants.map(f32::to_le_bytes).as_flattened())?,
            Input::Sampled | Input::Output(_) => {
                let view = if let Input::Output(i) = input {
                    &mip.outputs[i]
                } else {
                    &mip.sampled
                };
                let access = Access {
                    image: view.image,
                    format: view.format,
                    range: view.range,
                    storage: matches!(input, Input::Output(_)),
                    immutable: false,
                    read_old: false,
                    generation: view.generation,
                    alias: view.alias,
                };
                accesses.push(access);
                (image_resource(view.view, access), view.lease.clone())
            }
        };
        bindings.push(Binding {
            binding: d.binding,
            source: d.source.clone(),
            resource,
            lease,
        });
    }
    // The linker replaced every path through the USER[0:1] table pointer.
    let bindings = pipeline.prepare_bindings(&[StageBindings {
        bindings: &bindings,
        push: &[0; 2],
    }])?;
    Ok(Step {
        variation: dispatch.variation as usize,
        groups: dispatch.groups,
        accesses,
        bindings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;
    use std::sync::Arc;

    fn plane(level: u32) -> WaterView {
        WaterView {
            image: vk::Image::from_raw(1),
            view: vk::ImageView::from_raw(u64::from(level) + 1),
            format: vk::Format::R16_SFLOAT,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .base_mip_level(level)
                .level_count(1)
                .layer_count(1),
            extent: vk::Extent2D {
                width: 256,
                height: 128,
            },
            generation: 7,
            alias: true,
            lease: Arc::new(()),
        }
    }

    #[test]
    fn mip_packet_uses_semantic_order_and_exact_adjacent_planes() -> Result<()> {
        let mut dispatch = Dispatch {
            base: 2,
            levels: 2,
            variation: 1,
            groups: [4, 2, 1],
            sampled: 1,
            outputs: vec![2, 3],
            constants: [1. / 32., 1. / 16., 2., 0.],
        };
        let inputs = [
            Input::Output(1),
            Input::Sampled,
            Input::StaticSampler,
            Input::Constants,
            Input::Output(0),
        ];
        let src = plane(2);
        let dst = [plane(3), plane(4)];
        validate(&dispatch, &src, &dst, &inputs)?;
        let mut duplicate = inputs;
        duplicate[0] = Input::Output(0);
        assert!(validate(&dispatch, &src, &dst, &duplicate).is_err());
        for invalid in [
            plane(2),
            plane(4),
            WaterView {
                generation: 8,
                ..plane(3)
            },
            WaterView {
                image: vk::Image::from_raw(2),
                ..plane(3)
            },
        ] {
            assert!(validate(&dispatch, &src, &[invalid, plane(4)], &inputs).is_err());
        }
        dispatch.groups[0] += 1;
        assert!(validate(&dispatch, &src, &dst, &inputs).is_err());
        Ok(())
    }
}
