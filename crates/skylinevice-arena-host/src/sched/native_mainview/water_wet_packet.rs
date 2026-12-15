//! Type 82 at 03162A1A..03162B41. Retain the selected wetupdate resources
//! through the dispatch. The recorder must order each sampled image after its writer.
use super::{
    water_batch::Chain,
    water_ocean_resources::{Access, Step, constants, image_resource},
    water_placement::WaterView,
    water_sources::Source,
    water_wet_bind::Input,
};
use crate::startup_deferred_tiled_vk::{Binding, Resource, StageBindings};
use crate::startup_reader_chokes::Lease;
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::sync::Arc;

fn variation(inputs: &[Input], extra: bool) -> Result<usize> {
    let required = [Input::Source, Input::Constants, Input::Output];
    ensure!(
        inputs.len() == required.len() + usize::from(extra)
            && required.iter().all(|role| inputs.contains(role))
            && inputs.contains(&Input::Extra) == extra,
        "wetupdate descriptor roles {inputs:?} do not match extra={extra}"
    );
    Ok(if extra { 6 } else { 5 })
}

fn check_output(extra: bool, format: vk::Format, range: vk::ImageSubresourceRange) -> Result<()> {
    // Both mounted shaders store XYZW. The extra-input path writes
    // four signed channels, the scalar-only path retains the first two.
    let expected = if extra {
        vk::Format::R16G16B16A16_SNORM
    } else {
        vk::Format::R8G8_SNORM
    };
    ensure!(
        format == expected
            && range.aspect_mask == vk::ImageAspectFlags::COLOR
            && range.base_mip_level == 0
            && range.level_count == 1
            && range.base_array_layer == 0
            && range.layer_count == 1,
        "wetupdate needs a single {expected:?} base plane, got {format:?} {range:?}"
    );
    Ok(())
}

fn placed(view: &WaterView, storage: bool) -> (vk::ImageView, Access, Lease) {
    let access = Access {
        image: view.image,
        format: view.format,
        range: view.range,
        storage,
        immutable: false,
        read_old: false,
        generation: view.generation,
        alias: view.alias,
    };
    (view.view, access, view.lease.clone())
}

fn sampled(source: &Source) -> Result<(vk::ImageView, Access, Lease)> {
    match source {
        Source::Placed(view) | Source::RecordedPlacement(view, _) => Ok(placed(view, false)),
        Source::Recorded { view, .. } | Source::Initialized(view) => {
            let access = Access {
                image: view.image().image,
                format: view.format(),
                range: view.range(),
                storage: false,
                immutable: false,
                read_old: false,
                generation: view.backing_generation(),
                alias: false,
            };
            Ok((view.view(), access, Arc::new(view.clone())))
        }
        // InitialContent carries a queue point but no current layout. A
        // sampled descriptor cannot assume the eager dictionary layout here.
        Source::Uploaded(read) => bail!(
            "wetupdate upload {:?} generation {} needs layout and queue dependency proof",
            read.content().upload_dependency(),
            read.backing_generation()
        ),
    }
}

fn packed(words: [u32; 4]) -> [u8; 16] {
    let mut bytes = [0; 16];
    for (dst, word) in bytes.chunks_exact_mut(4).zip(words) {
        dst.copy_from_slice(&word.to_le_bytes());
    }
    bytes
}

pub(super) fn prepare(chain: &Chain) -> Result<Step> {
    let extra = chain.record.extra.is_some();
    ensure!(
        extra == chain.extra.is_some(),
        "wetupdate extra selection changed"
    );
    let variation = variation(&chain.wet.inputs, extra)?;
    let pipeline = &chain.wet.pipeline;
    let push = pipeline.push_layout(0);
    ensure!(
        push.dwords == 2
            && matches!(push.fields.as_slice(),
            [field] if field.name == "user" && field.at == 0 && field.dwords == 2),
        "unexpected wetupdate push layout {push:?}"
    );
    let descriptors = pipeline.descriptors(0);
    ensure!(
        descriptors.len() == chain.wet.inputs.len(),
        "wetupdate descriptor count changed"
    );
    let groups = chain.record.groups();
    ensure!(
        chain.record.size > 0 && !groups.contains(&0),
        "invalid wetupdate grid {groups:?}"
    );
    let mut bindings = Vec::with_capacity(descriptors.len());
    let mut accesses = Vec::with_capacity(descriptors.len() - 1);
    let mut errors = Vec::new();
    // CS2901 fetches its two inputs in shader order. The mounted link
    // names the correct role for each descriptor, including the UAV.
    for (d, &input) in descriptors.iter().zip(chain.wet.inputs.iter()) {
        let result = (|| -> Result<(Resource, Lease)> {
            let (view, access, lease) = match input {
                Input::Constants => return constants(&packed(chain.record.constants())),
                Input::Source => sampled(&chain.source)?,
                Input::Extra => sampled(chain.extra.as_ref().context("missing wetupdate extra")?)?,
                Input::Output => {
                    check_output(extra, chain.output.format, chain.output.range)?;
                    placed(&chain.output, true)
                }
            };
            ensure!(
                view != vk::ImageView::null() && access.image != vk::Image::null(),
                "missing wetupdate image or view"
            );
            accesses.push(access);
            Ok((image_resource(view, access), lease))
        })();
        match result {
            Ok((resource, lease)) => bindings.push(Binding {
                binding: d.binding,
                source: d.source.clone(),
                resource,
                lease,
            }),
            Err(error) => {
                errors.push(error.context(format!("wetupdate binding {} {input:?}", d.binding)))
            }
        }
    }
    if !errors.is_empty() {
        let first = errors.remove(0);
        let resolved: Vec<_> = bindings.iter().map(|b| b.binding).collect();
        return Err(first.context(format!(
            "wetupdate resolved {resolved:?}, additional failures {errors:?}"
        )));
    }
    ensure!(
        !accesses
            .iter()
            .any(|a| !a.storage && a.image == chain.output.image),
        "wetupdate samples its destination"
    );
    // All USER[0:1] table references have been linked to native descriptors.
    let bindings = pipeline.prepare_bindings(&[StageBindings {
        bindings: &bindings,
        push: &[0; 2],
    }])?;
    Ok(Step {
        variation,
        bindings,
        groups,
        accesses,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_variations_require_exact_linked_roles() {
        use Input::*;
        let one = [Constants, Output, Source];
        let two = [Extra, Constants, Source, Output];
        assert_eq!(variation(&one, false).unwrap(), 5);
        assert_eq!(variation(&two, true).unwrap(), 6);
        assert!(variation(&two, false).is_err());
        assert!(variation(&one, true).is_err());
        assert!(variation(&[Source, Source, Output, Extra], true).is_err());
    }

    #[test]
    fn wetupdate_writes_only_the_base_plane() {
        let format = vk::Format::R8G8_SNORM;
        let r = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(1)
            .layer_count(1);
        assert!(check_output(false, format, r).is_ok());
        let four = vk::Format::R16G16B16A16_SNORM;
        assert!(check_output(true, four, r).is_ok());
        assert!(check_output(false, four, r).is_err());
        assert!(check_output(true, format, r).is_err());
        assert!(check_output(false, vk::Format::R8G8_UNORM, r).is_err());
        for invalid in [
            r.base_mip_level(1),
            r.level_count(2),
            r.base_array_layer(1),
            r.layer_count(2),
            r.aspect_mask(vk::ImageAspectFlags::DEPTH),
        ] {
            assert!(check_output(false, format, invalid).is_err());
        }
    }

    #[test]
    fn wetupdate_constants_keep_all_word_bits() {
        assert_eq!(
            packed([0x01020304, 0x80000000, 0x7fc00123, 0]),
            [4, 3, 2, 1, 0, 0, 0, 128, 0x23, 1, 0xc0, 0x7f, 0, 0, 0, 0]
        );
    }
}
