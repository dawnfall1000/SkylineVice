//! Descriptor transport for the OceanWaveSim program selected by the engine.
use super::{water_ocean_bind::Input, water_programs::Program};
use crate::startup_deferred_tiled_vk::{Binding, PreparedTiledBindings, Resource, StageBindings};
use crate::startup_reader_chokes::Lease;
use anyhow::{Context, Result, ensure};
use std::sync::Arc;
use sv_shader::{BindingDetail, DescKind, Descriptor};

fn bindings(
    descriptors: &[Descriptor],
    inputs: &[Input],
    mut resolve: impl FnMut(Input) -> Result<(Resource, Lease)>,
) -> Result<Vec<Binding>> {
    ensure!(
        descriptors.len() == inputs.len() && !inputs.is_empty(),
        "OceanWaveSim has {} descriptors for {} inputs",
        descriptors.len(),
        inputs.len()
    );
    // The linker orders semantics by reflected binding, including the
    // sampler. TiledPipeline supplies that sampler from its own layout.
    for (i, (d, &input)) in descriptors.iter().zip(inputs).enumerate() {
        ensure!(
            d.set == 0
                && d.binding as usize == i
                && d.detail == BindingDetail::Single
                && !inputs[..i].contains(&input)
                && d.writable == matches!(input, Input::Storage(_))
                && matches!(
                    (input, &d.kind),
                    (Input::Constants, DescKind::StorageBuffer)
                        | (Input::Sampled(_), DescKind::SampledImage { .. })
                        | (Input::Storage(_), DescKind::StorageImage { .. })
                        | (
                            Input::StaticSampler,
                            DescKind::Sampler {
                                static_words: Some(_)
                            }
                        )
                ),
            "OceanWaveSim input {input:x?} mismatches descriptor {d:?}"
        );
    }

    let mut bound = Vec::with_capacity(inputs.len());
    let mut failures = Vec::new();
    for (d, &input) in descriptors.iter().zip(inputs) {
        if input == Input::StaticSampler {
            continue;
        }
        let result = resolve(input).and_then(|(resource, lease)| {
            // TiledPipeline checks the exact image type, layout, format,
            // buffer alignment and device limits before writing the set.
            ensure!(
                match (input, resource) {
                    (Input::Constants, Resource::Buffer(info)) => info.range >= 0x70,
                    (Input::Sampled(_), Resource::Image { storage: false, .. })
                    | (Input::Storage(_), Resource::Image { storage: true, .. }) => true,
                    _ => false,
                },
                "incompatible ocean resource"
            );
            Ok(Binding {
                binding: d.binding,
                source: d.source.clone(),
                resource,
                lease,
            })
        });
        match result {
            Ok(binding) => bound.push(binding),
            Err(error) => failures.push(error.context(format!("binding {} {input:x?}", d.binding))),
        }
    }
    if !failures.is_empty() {
        let first = failures.remove(0);
        let resolved: Vec<_> = bound.iter().map(|b| b.binding).collect();
        return Err(first.context(format!(
            "OceanWaveSim resolved {resolved:?}, additional failures {failures:?}"
        )));
    }
    Ok(bound)
}

pub(super) fn prepare(
    program: &Program<Input>,
    resolve: impl FnMut(Input) -> Result<(Resource, Lease)>,
) -> Result<Arc<PreparedTiledBindings>> {
    let pipeline = &program.pipeline;
    let push = pipeline.push_layout(0);
    ensure!(
        push.dwords == 2
            && matches!(push.fields.as_slice(),
            [field] if field.name == "user" && field.at == 0 && field.dwords == 2),
        "unexpected OceanWaveSim push layout {push:?}"
    );
    let bound = bindings(pipeline.descriptors(0), &program.inputs, resolve)?;
    // USER[0:1] held the guest descriptor table address. The linker
    // resolved every path through that table into a native descriptor.
    pipeline
        .prepare_bindings(&[StageBindings {
            bindings: &bound,
            push: &[0, 0],
        }])
        .context("prepare OceanWaveSim descriptor set")
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk;
    use sv_shader::{Comp, ImageDim, ResourcePath};

    fn descriptor(binding: u32, kind: DescKind) -> Descriptor {
        Descriptor {
            set: 0,
            binding,
            source: ResourcePath::user(0, binding * 32),
            kind,
            writable: false,
            detail: BindingDetail::Single,
        }
    }

    #[test]
    fn pipeline_supplies_static_sampler_without_renumbering() -> Result<()> {
        let descriptors = [
            descriptor(
                0,
                DescKind::Sampler {
                    static_words: Some([0, 16773120, 173015040, 0]),
                },
            ),
            descriptor(1, DescKind::StorageBuffer),
        ];
        let inputs = [Input::StaticSampler, Input::Constants];
        let bound = bindings(&descriptors, &inputs, |input| {
            assert_eq!(input, Input::Constants);
            Ok((
                Resource::Buffer(vk::DescriptorBufferInfo::default().range(112)),
                Arc::new(()),
            ))
        })?;
        assert_eq!(bound.len(), 1);
        assert_eq!(bound[0].binding, 1);
        assert_eq!(bound[0].source, descriptors[1].source);
        assert!(bindings(&descriptors, &inputs[..1], |_| unreachable!()).is_err());
        Ok(())
    }

    #[test]
    fn failures_keep_the_first_error_and_visit_independent_slots() {
        let descriptors = [
            descriptor(0, DescKind::StorageBuffer),
            descriptor(
                1,
                DescKind::SampledImage {
                    dim: ImageDim::D2,
                    arrayed: false,
                    ms: false,
                    comp: Comp::Float,
                },
            ),
        ];
        let inputs = [Input::Constants, Input::Sampled(0x0B17_757C)];
        let mut calls = Vec::new();
        let result = bindings(&descriptors, &inputs, |input| {
            calls.push(input);
            anyhow::bail!("missing {input:?}")
        });
        let error = result.err().unwrap();
        assert_eq!(calls, inputs);
        assert_eq!(error.root_cause().to_string(), "missing Constants");
        assert!(error.to_string().contains("missing Sampled"));
    }
}
