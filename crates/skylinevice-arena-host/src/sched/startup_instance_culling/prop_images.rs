//! CS619 binding 4 samples the complete rotating image and job 65 pyramid.
//! Prepare individual view uses so every mip participates in compute planning.
use crate::startup_output::startup_row180_effects::require_job65_pyramid;
use crate::startup_reader_chokes::{self as chokes, ImageRole, ImageUse, NativeBinding, Recording};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::Arc;
use sv_prim::startup_prim_texfamily::OwnedSampledView;
use sv_prim::startup_reader_draws::{DescriptorResource, DescriptorWrite, prepare_compute_images};

fn descriptor(view: &OwnedSampledView) -> Result<DescriptorWrite> {
    let native = view.image();
    let range = view.range();
    ensure!(
        native.image != vk::Image::null()
            && view.view() != vk::ImageView::null()
            && view.view_type() == vk::ImageViewType::TYPE_2D
            && view.format() == vk::Format::R32_SFLOAT
            && native.usage.contains(vk::ImageUsageFlags::SAMPLED)
            && native.extent.depth == 1
            && native.layers == 1
            && native.mips != 0
            && range.aspect_mask == vk::ImageAspectFlags::COLOR
            && range.base_array_layer == 0
            && range.layer_count == 1
            && range.base_mip_level == 0
            && range.level_count == native.mips,
        "CS619 backing {:#x} requires a whole sampled R32_SFLOAT D2 view, got {:?} {range:?} usage={:?}",
        view.backing_key(),
        view.format(),
        native.usage
    );
    let binding = NativeBinding::Image {
        owner: "texfamily",
        role: ImageRole::Sampled,
        image: native.image,
        view: view.view(),
        format: view.format(),
        extent: native.extent,
        usage: native.usage,
        range,
        dimensions: (native.mips, native.layers),
        clear: None,
        lease: Arc::new(view.clone()),
    };
    Ok(DescriptorWrite {
        set: 0,
        binding: 4,
        ty: vk::DescriptorType::SAMPLED_IMAGE,
        sampler: vk::Sampler::null(),
        resource: DescriptorResource::Image {
            binding,
            layout_use: ImageUse::ComputeSampled,
        },
    })
}

const READ_ONLY: vk::ImageLayout = vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL;

fn all_sampled(mips: u32, runs: &[(u32, u32, u32, u32, Option<vk::ImageLayout>)]) -> bool {
    // Tracker runs partition the complete image. Stages/access can differ
    // between previously sampled and previously written levels.
    mips != 0
        && (0..mips).all(|mip| {
            runs.iter().any(|&(first, count, layer, layers, layout)| {
                layer == 0
                    && layers == 1
                    && layout == Some(READ_ONLY)
                    && mip >= first
                    && mip - first < count
            })
        })
}

pub(super) fn prepare(
    image: usize,
    rec: &mut Recording<'_>,
    work: usize,
    views: &[OwnedSampledView],
) -> Result<()> {
    let frame = rec
        .key
        .context("CS619 requires an active recording generation")?;
    require_job65_pyramid(image, frame, work, views)?;
    let [a, b] = views else {
        anyhow::bail!("CS619 requires two sampled views, got {}", views.len())
    };
    let mut writes = [descriptor(a)?, descriptor(b)?];
    prepare_compute_images(rec, image, &mut writes)
        .context("CS619 binding 4 sampled transitions")?;
    for (view, write) in views.iter().zip(&writes) {
        ensure!(
            matches!(
                &write.resource,
                DescriptorResource::Image {
                    layout_use: ImageUse::ComputeSampled,
                    ..
                }
            ),
            "CS619 requires read-only sampled descriptors"
        );
        let native = view.image();
        if !chokes::tracked_whole_access(image, native.image)?
            .is_some_and(|s| s.layout == READ_ONLY)
        {
            let runs = chokes::tracked_runs(image, native.image)?;
            ensure!(
                all_sampled(native.mips, &runs),
                "CS619 image {:?} missing read-only levels: {runs:?}",
                native.image
            );
        }
    }
    sv_core::startup_guard_log::observe_once("CS619 job65 sampled images", work as u64, || {
        format!(
            "frame={frame:?} work={work:#x} binding=4 layout={READ_ONLY:?} backing/image/mips={:?}",
            [a, b].map(|v| (v.backing_key(), v.image().image, v.image().mips))
        )
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cs619_pyramid_needs_every_level_in_read_only_layout() {
        let mut runs = [
            (0, 3, 0, 1, Some(vk::ImageLayout::GENERAL)),
            (3, 1, 0, 1, Some(READ_ONLY)),
            (4, 3, 0, 1, Some(vk::ImageLayout::GENERAL)),
            (7, 1, 0, 1, Some(READ_ONLY)),
            (8, 1, 0, 1, Some(vk::ImageLayout::GENERAL)),
        ];
        assert!(!all_sampled(9, &runs));
        for r in &mut runs {
            r.4 = Some(READ_ONLY);
        }
        assert!(all_sampled(9, &runs));
        assert!(!all_sampled(9, &runs[..4]));
        runs[2].4 = None;
        assert!(!all_sampled(9, &runs));
    }
}
