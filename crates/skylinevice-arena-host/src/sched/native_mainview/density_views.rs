//! Job 36, 06419544..06419740. The BE45AE0 bank publishes a sampled
//! record and a separate writable record for each of five color mips.
use crate::{
    native_geometry::ambient_bank::BankPlan,
    startup_prim_texfamily as tex,
    startup_reader_chokes::{ImageRole, NativeBinding},
};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::Arc;
use sv_prim::startup_storage_views::descriptor_image_view;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct View {
    record: usize,
    generation: u64,
    handle: vk::ImageView,
    mip: u32,
    storage: bool,
}

fn validate(
    prior: &[View],
    current: View,
    ty: vk::ImageViewType,
    range: vk::ImageSubresourceRange,
) -> Result<()> {
    ensure!(
        current.handle != vk::ImageView::null()
            && current.mip < 5
            && ty == vk::ImageViewType::TYPE_2D
            && range.aspect_mask == vk::ImageAspectFlags::COLOR
            && range.base_mip_level == current.mip
            && range.level_count == 1
            && range.base_array_layer == 0
            && range.layer_count == 1,
        "density {current:?} requires one color mip, got {ty:?} {range:?}"
    );
    // The later passes reuse the mip 2 and 1 writers. A reused cell must
    // still identify the same view generation, even on the same backing.
    for previous in prior {
        if previous.record == current.record
            || previous.handle == current.handle
            || (previous.mip, previous.storage) == (current.mip, current.storage)
        {
            ensure!(
                *previous == current,
                "density view conflict {previous:?} vs {current:?}"
            );
        }
    }
    Ok(())
}

pub(super) fn resolve(image: usize, plan: &BankPlan) -> Result<Vec<Vec<(NativeBinding, bool)>>> {
    ensure!(
        image != 0 && plan.backing != 0,
        "missing density bank identity"
    );
    let owner = tex::resolve_backing(image, plan.backing)
        .with_context(|| format!("unregistered BE45AE0 backing {:#x}", plan.backing))?;
    let native = &owner.image;
    ensure!(
        native.image != vk::Image::null()
            && owner.desc.kind == 1
            && owner.desc.samples == 0
            && native.format != vk::Format::UNDEFINED
            && !native.depth
            && native.layers == 1
            && native.mips >= 5
            && native.extent.depth == 1
            && !plan.extent.contains(&0)
            && [native.extent.width, native.extent.height] == plan.extent
            && native
                .usage
                .contains(vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE),
        "density backing {:#x} generation {} expected {:?} sampled/storage color, got {:?} {:?} mips={} layers={} {:?}",
        plan.backing,
        owner.generation,
        plan.extent,
        native.format,
        native.extent,
        native.mips,
        native.layers,
        native.usage
    );
    let mut views = Vec::new();
    let mut acquire = |record, mip, storage| -> Result<NativeBinding> {
        ensure!(record != 0, "absent density view");
        // Texfamily registers both non-attachment roles with Role::Sampled.
        // This lookup checks the record's backing key and generation under
        // the bank lock. The dispatch determines descriptor usage.
        let view = tex::acquire_sampled_view(image, record, Some(plan.backing))?;
        ensure!(
            view.backing_generation() == owner.generation
                && Arc::ptr_eq(view.image(), native)
                && view.format() == native.format,
            "density record {record:#x} differs from generation {} image {:?} format {:?}",
            owner.generation,
            native.image,
            native.format
        );
        let range = view.range();
        let identity = View {
            record,
            generation: view.view_generation(),
            handle: view.view(),
            mip,
            storage,
        };
        validate(&views, identity, view.view_type(), range)?;
        // A swizzled sample needs an identity sibling for a storage write.
        // Texfamily retires that sibling with this same image lease.
        let handle = if storage {
            descriptor_image_view(vk::DescriptorType::STORAGE_IMAGE, view.view())?
        } else {
            view.view()
        };
        views.push(identity);
        Ok(NativeBinding::Image {
            owner: "texfamily",
            role: ImageRole::Sampled,
            image: native.image,
            view: handle,
            format: view.format(),
            extent: native.extent,
            usage: native.usage,
            range,
            dimensions: (native.mips, native.layers),
            clear: None,
            lease: Arc::new(view),
        })
    };

    let mut result = Vec::with_capacity(plan.dispatches.len());
    let mut failures = Vec::new();
    for dispatch in &plan.dispatches {
        let mut row = Vec::with_capacity(1 + dispatch.writes.len());
        let mut seen = [false; 5];
        let read = std::iter::once((dispatch.reads, false));
        for ((word, record, mip), storage) in read.chain(dispatch.writes.iter().map(|&w| (w, true)))
        {
            let resolved = (|| {
                ensure!(word != 0, "unpublished density semantic");
                let used = seen.get_mut(mip as usize).context("invalid density mip")?;
                ensure!(!*used, "aliased density mip {mip}");
                *used = true;
                acquire(record, mip, storage)
            })();
            match resolved {
                Ok(binding) => row.push((binding, storage)),
                Err(e) => failures.push(format!(
                    "{:08X} id={word:#x} record={record:#x} mip={mip} storage={storage}: {e:#}",
                    dispatch.site
                )),
            }
        }
        result.push(row);
    }
    ensure!(
        failures.is_empty(),
        "density inputs {failures:?}, resolved {views:?}"
    );
    ensure!(
        tex::resolve_backing(image, plan.backing).is_some_and(|live| Arc::ptr_eq(&live, &owner)),
        "density backing retired during acquisition"
    );
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;

    #[test]
    fn density_reuses_only_the_same_writer_generation() {
        let writer = View {
            record: 0x30000,
            generation: 7,
            handle: vk::ImageView::from_raw(101),
            mip: 2,
            storage: true,
        };
        let range = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .base_mip_level(2)
            .level_count(1)
            .layer_count(1);
        let check = |v| validate(&[writer], v, vk::ImageViewType::TYPE_2D, range);
        assert!(check(writer).is_ok());
        assert!(
            check(View {
                generation: 8,
                ..writer
            })
            .is_err()
        );
        assert!(
            check(View {
                storage: false,
                ..writer
            })
            .is_err()
        );
        let reader = View {
            record: 0x40000,
            generation: 9,
            handle: vk::ImageView::from_raw(102),
            storage: false,
            ..writer
        };
        assert!(check(reader).is_ok());
        assert!(
            check(View {
                handle: writer.handle,
                ..reader
            })
            .is_err()
        );
        assert!(
            check(View {
                record: writer.record,
                ..reader
            })
            .is_err()
        );
        assert!(
            check(View {
                storage: true,
                ..reader
            })
            .is_err()
        );
        assert!(validate(&[], reader, vk::ImageViewType::TYPE_2D_ARRAY, range).is_err());
        for bad in [
            range.base_mip_level(3),
            range.level_count(2),
            range.base_array_layer(1),
            range.layer_count(2),
            range.aspect_mask(vk::ImageAspectFlags::DEPTH),
        ] {
            assert!(validate(&[], reader, vk::ImageViewType::TYPE_2D, bad).is_err());
        }
    }
}
