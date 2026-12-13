//! A storage-only view of the same terrain feedback image cleared by native_terrain_vt.
use crate::startup_reader_chokes::{ImageRole, Lease, NativeBinding};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::sync::Arc;

struct FeedbackView {
    device: ash::Device,
    view: vk::ImageView,
    _source: Lease,
}

impl Drop for FeedbackView {
    fn drop(&mut self) {
        // SAFETY: this lease owns the view. Its source image remains leased
        // until after drop returns, including through recording retirement.
        unsafe { self.device.destroy_image_view(self.view, None) };
    }
}

fn validate(source: &NativeBinding) -> Result<()> {
    let NativeBinding::Image { image, format, extent, usage, range, dimensions, .. } = source else {
        bail!("terrain feedback source is a buffer");
    };
    ensure!(
        *image != vk::Image::null()
            && *format == vk::Format::R32_UINT
            && (extent.width, extent.height, extent.depth) == (240, 135, 1)
            && usage.contains(vk::ImageUsageFlags::STORAGE)
            && *dimensions == (1, 1)
            && range.aspect_mask == vk::ImageAspectFlags::COLOR
            && range.base_mip_level == 0 && range.level_count == 1
            && range.base_array_layer == 0 && range.layer_count == 1,
        "invalid terrain feedback target {source:?} extent={extent:?} usage={usage:?} dimensions={dimensions:?}"
    );
    Ok(())
}

pub(super) fn storage(device: &ash::Device, source: NativeBinding) -> Result<NativeBinding> {
    validate(&source)?;
    let NativeBinding::Image { image, format, extent, usage, range, dimensions, lease, .. } = source else {
        unreachable!("validated terrain feedback image");
    };
    let mut restricted = vk::ImageViewUsageCreateInfo::default().usage(vk::ImageUsageFlags::STORAGE);
    let info = vk::ImageViewCreateInfo::default()
        .image(image)
        .view_type(vk::ImageViewType::TYPE_2D)
        .format(format)
        .subresource_range(range)
        .push_next(&mut restricted);
    // SAFETY: the source lease pins the active device's validated feedback
    // backing. The view uses its original format and entire color range.
    let view = unsafe { device.create_image_view(&info, None) }
        .context("creating terrain feedback storage view")?;
    Ok(NativeBinding::Image {
        owner: "terrain-feedback-storage",
        role: ImageRole::Sampled,
        image,
        view,
        format,
        extent,
        usage,
        range,
        dimensions,
        clear: None,
        lease: Arc::new(FeedbackView { device: device.clone(), view, _source: lease }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;

    fn feedback() -> NativeBinding {
        NativeBinding::Image {
            owner: "row181-terrain",
            role: ImageRole::Sampled,
            image: vk::Image::from_raw(1),
            view: vk::ImageView::from_raw(2),
            format: vk::Format::R32_UINT,
            extent: vk::Extent3D { width: 240, height: 135, depth: 1 },
            usage: vk::ImageUsageFlags::STORAGE | vk::ImageUsageFlags::SAMPLED,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1),
            dimensions: (1, 1),
            clear: None,
            lease: Arc::new(()),
        }
    }

    #[test]
    fn requires_exact_feedback_backing_and_full_color_view() -> Result<()> {
        validate(&feedback())?;
        for case in 0..12 {
            let mut source = feedback();
            let NativeBinding::Image { image, format, extent, usage, range, dimensions, .. } = &mut source else {
                unreachable!()
            };
            match case {
                0 => *image = vk::Image::null(),
                1 => *format = vk::Format::R16_UINT,
                2 => extent.width = 241,
                3 => extent.height = 134,
                4 => extent.depth = 2,
                5 => *usage = vk::ImageUsageFlags::SAMPLED,
                6 => *dimensions = (2, 1),
                7 => range.aspect_mask = vk::ImageAspectFlags::DEPTH,
                8 => range.base_mip_level = 1,
                9 => range.level_count = 2,
                10 => range.base_array_layer = 1,
                _ => range.layer_count = 2,
            }
            assert!(validate(&source).is_err(), "accepted invalid feedback case {case}");
        }
        Ok(())
    }
}
