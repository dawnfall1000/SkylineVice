//! Prepare the CS1288 / CS1291 density descriptors for the caller's recording.
//! The caller owns endpoint validation, image transitions and dispatch order.
use crate::{
    startup_deferred_tiled_vk::{
        Binding, PreparedTiledBindings, Resource, StageBindings, TiledPipeline,
    },
    startup_reader_chokes::Lease,
    vk_device,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
use sv_shader::{BindingDetail, DescKind, Descriptor, ImageDim, Lowered, PushLayout, Stage};

type Inputs = BTreeMap<String, (Resource, Lease, u32)>;

fn preflight(
    descriptors: &[Descriptor],
    layout: &PushLayout,
    mut resources: Inputs,
) -> Result<(Vec<Binding>, Vec<u32>)> {
    let mut bindings = Vec::with_capacity(resources.len());
    let mut seen = BTreeSet::new();
    let mut strides = BTreeMap::new();
    let mut samplers = 0;
    let mut reads = 0;
    let mut writes = 0;
    for d in descriptors {
        ensure!(
            d.set == 0
                && seen.insert(d.binding)
                && d.detail == BindingDetail::Single
                && !d.source.dynamic,
            "density invalid or repeated descriptor {d:?}"
        );
        if matches!(
            d.kind,
            DescKind::Sampler {
                static_words: Some(_)
            }
        ) && !d.writable
        {
            samplers += 1;
            continue;
        }
        let name = d.source.key();
        let (resource, lease, stride) = resources
            .remove(&name)
            .with_context(|| format!("density missing or repeated binding {name}"))?;
        match (&d.kind, resource, d.writable) {
            (DescKind::StorageBuffer, Resource::Buffer(_), false) => {
                strides.insert(d.binding, stride);
            }
            (
                DescKind::SampledImage {
                    dim: ImageDim::D2,
                    arrayed: false,
                    ms: false,
                    comp,
                },
                Resource::Image {
                    info,
                    dim: ImageDim::D2,
                    arrayed: false,
                    multisampled: false,
                    storage: false,
                    comp: actual,
                    ..
                },
                false,
            ) if *comp == actual
                && info.image_layout == vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL =>
            {
                reads += 1
            }
            (
                DescKind::StorageImage {
                    dim: ImageDim::D2,
                    arrayed: false,
                    comp,
                },
                Resource::Image {
                    info,
                    dim: ImageDim::D2,
                    arrayed: false,
                    multisampled: false,
                    storage: true,
                    comp: actual,
                    mip_count: 1,
                    ..
                },
                true,
            ) if *comp == actual && info.image_layout == vk::ImageLayout::GENERAL => writes += 1,
            _ => bail!("density resource differs from reflection at {name}: {d:?}"),
        }
        bindings.push(Binding {
            binding: d.binding,
            source: d.source.clone(),
            resource,
            lease,
        });
    }
    ensure!(
        resources.is_empty(),
        "density unused resources {:?}",
        resources.keys()
    );
    // Main archive effect 317 passes 83 and 86. The four outputs of CS1288
    // are reflected in +20, +80, +40, +60 order, so preserve binding numbers.
    ensure!(
        samplers == 1 && reads == 1 && matches!((strides.len(), writes), (1, 4) | (0, 1)),
        "density expected CS1288 or CS1291, got {} buffers, {reads} samples, {writes} outputs and {samplers} samplers",
        strides.len()
    );
    let mut push = vec![0; layout.dwords as usize];
    for field in &layout.fields {
        if field.name == "user" {
            continue;
        }
        let stride = field
            .name
            .strip_prefix("buffer_stride_")
            .and_then(|s| s.parse::<u32>().ok())
            .and_then(|binding| strides.get(&binding))
            .filter(|&&s| s != 0 && field.dwords == 1)
            .with_context(|| format!("density unresolved scalar {field:?}"))?;
        *push
            .get_mut(field.at as usize)
            .context("density push offset out of range")? = *stride;
    }
    Ok((bindings, push))
}

pub(super) fn prepare(code: &Lowered, resources: Inputs) -> Result<Arc<PreparedTiledBindings>> {
    ensure!(code.stage == Stage::Compute, "density requires compute");
    let (bindings, push) = preflight(&code.descriptors, &code.push, resources)?;
    let (_, enabled) = vk_device::required_shader_device().context("missing density device")?;
    let pipeline = {
        let guard = vk_device::lock_renderer_pool()?;
        let pool = guard.as_ref().context("missing density renderer pool")?;
        TiledPipeline::build_with_features(
            &pool.owner.instance,
            pool.physical,
            &pool.device,
            &pool.core_features,
            enabled,
            std::slice::from_ref(code),
            None,
        )?
    };
    pipeline.prepare_bindings(&[StageBindings {
        bindings: &bindings,
        push: &push,
    }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use sv_shader::{Comp, PushField, ResourcePath};

    fn fixture(first: bool) -> (Vec<Descriptor>, PushLayout, Inputs) {
        let mut descriptors = Vec::new();
        let mut inputs = Inputs::new();
        let mut layout = PushLayout::default();
        let mut add = |source: ResourcePath, kind, writable, input: Option<(Resource, u32)>| {
            if let Some((resource, stride)) = input {
                inputs.insert(source.key(), (resource, Arc::new(()), stride));
            }
            descriptors.push(Descriptor {
                source,
                set: 0,
                binding: descriptors.len() as u32,
                kind,
                writable,
                detail: BindingDetail::Single,
            });
        };
        if first {
            let mut path = ResourcePath::user(0, 0);
            path.chain.push((0xb60, false));
            add(
                path,
                DescKind::StorageBuffer,
                false,
                Some((Resource::Buffer(vk::DescriptorBufferInfo::default()), 16)),
            );
            layout.dwords = 2;
            layout.fields.push(PushField {
                name: "buffer_stride_0".into(),
                at: 1,
                dwords: 1,
            });
        }
        let offsets: &[u32] = if first {
            &[0, 0x20, 0x80, 0x40, 0x60]
        } else {
            &[0, 0x20]
        };
        for &offset in offsets {
            let storage = offset != 0;
            let dim = ImageDim::D2;
            let comp = Comp::Float;
            let kind = if storage {
                DescKind::StorageImage {
                    dim,
                    arrayed: false,
                    comp,
                }
            } else {
                DescKind::SampledImage {
                    dim,
                    arrayed: false,
                    ms: false,
                    comp,
                }
            };
            let resource = Resource::Image {
                info: vk::DescriptorImageInfo::default().image_layout(if storage {
                    vk::ImageLayout::GENERAL
                } else {
                    vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
                }),
                format: vk::Format::R32_SFLOAT,
                dim,
                arrayed: false,
                multisampled: false,
                comp,
                storage,
                mip_count: 1,
            };
            add(
                ResourcePath::user(2, offset),
                kind,
                storage,
                Some((resource, 0)),
            );
        }
        add(
            ResourcePath::user(u16::MAX, 0),
            DescKind::Sampler {
                static_words: Some([0; 4]),
            },
            false,
            None,
        );
        (descriptors, layout, inputs)
    }

    #[test]
    fn preserves_reflected_order_leases_and_buffer_stride() -> Result<()> {
        for first in [false, true] {
            let (ds, layout, inputs) = fixture(first);
            let (bound, push) = preflight(&ds, &layout, inputs.clone())?;
            assert_eq!(bound.len(), ds.len() - 1);
            for (binding, d) in bound.iter().zip(&ds) {
                assert_eq!(binding.binding, d.binding);
                assert_eq!(binding.source, d.source);
                assert!(Arc::ptr_eq(&binding.lease, &inputs[&d.source.key()].1));
            }
            assert_eq!(push, if first { vec![0, 16] } else { vec![] });
        }
        Ok(())
    }

    #[test]
    fn rejects_incomplete_duplicate_extra_or_incompatible_bindings() {
        let (mut ds, mut layout, inputs) = fixture(true);
        let mut missing = inputs.clone();
        missing.remove(&ds[1].source.key());
        assert!(preflight(&ds, &layout, missing).is_err());
        let mut extra = inputs.clone();
        extra.insert("unused".into(), inputs[&ds[1].source.key()].clone());
        assert!(preflight(&ds, &layout, extra).is_err());
        ds[2].writable = false;
        assert!(preflight(&ds, &layout, inputs.clone()).is_err());
        ds[2].writable = true;
        layout.fields[0].at = 2;
        assert!(preflight(&ds, &layout, inputs.clone()).is_err());
        layout.fields[0].at = 1;
        ds[2].binding = ds[1].binding;
        assert!(preflight(&ds, &layout, inputs).is_err());
    }
}
