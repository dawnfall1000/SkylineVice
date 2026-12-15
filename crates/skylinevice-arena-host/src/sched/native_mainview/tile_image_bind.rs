//! MV-08 CS2705/CS2706 color images. The pass chooses sampled or storage
//! access. A placed storage record can still carry ImageRole::Sampled.
use crate::{
    native_post::compute::view_comp,
    startup_deferred_tiled_vk::Resource,
    startup_reader_chokes::{self as chokes, Lease, NativeBinding, Recording},
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use sv_frame::resource_access::{AccessState, AspectClass, SubRange, Want};
use sv_prim::startup_prim_texfamily::PLACEHOLDER_OWNER;
use sv_shader::{Comp, ImageDim};

struct Plane<'a> {
    image: vk::Image,
    view: vk::ImageView,
    format: vk::Format,
    comp: Comp,
    dimensions: (u32, u32),
    sub: SubRange,
    state: AccessState,
    lease: &'a Lease,
}

fn span(base: u32, count: u32, total: u32) -> Result<u32> {
    let remaining = total
        .checked_sub(base)
        .context("tile image base out of range")?;
    let n = if count == u32::MAX { remaining } else { count };
    ensure!(
        n != 0 && n <= remaining,
        "invalid tile image span {base}+{count}/{total}"
    );
    Ok(n)
}

fn plane(item: &NativeBinding, storage: bool) -> Result<Plane<'_>> {
    let NativeBinding::Image {
        owner,
        image,
        view,
        format,
        usage,
        extent,
        range,
        dimensions,
        lease,
        ..
    } = item
    else {
        bail!("expected a tile image, got {item:?}");
    };
    let (required, layout, access) = if storage {
        (
            vk::ImageUsageFlags::STORAGE,
            vk::ImageLayout::GENERAL,
            vk::AccessFlags2::SHADER_STORAGE_WRITE,
        )
    } else {
        (
            vk::ImageUsageFlags::SAMPLED,
            vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
            vk::AccessFlags2::SHADER_SAMPLED_READ,
        )
    };
    ensure!(
        *owner != PLACEHOLDER_OWNER
            && *image != vk::Image::null()
            && *view != vk::ImageView::null()
            && usage.contains(required)
            && extent.width > 0
            && extent.height > 0
            && extent.depth == 1
            && range.aspect_mask == vk::ImageAspectFlags::COLOR,
        "invalid {required:?} color image {item:?} usage {usage:?} extent {extent:?}"
    );
    let comp = view_comp(*format, range.aspect_mask)
        .with_context(|| format!("unsupported tile color format {format:?}"))?;
    let sub = SubRange {
        aspect: AspectClass::Color,
        mip0: range.base_mip_level,
        mips: span(range.base_mip_level, range.level_count, dimensions.0)?,
        layer0: range.base_array_layer,
        layers: span(range.base_array_layer, range.layer_count, dimensions.1)?,
    };
    ensure!(
        sub.layers == 1 && (!storage || sub.mips == 1),
        "invalid {required:?} D2 tile view {sub:?}"
    );
    Ok(Plane {
        image: *image,
        view: *view,
        format: *format,
        comp,
        dimensions: *dimensions,
        sub,
        state: AccessState {
            layout,
            stage: vk::PipelineStageFlags2::COMPUTE_SHADER,
            access,
        },
        lease,
    })
}

pub(super) fn resource(item: &NativeBinding, storage: bool) -> Result<(Resource, Lease)> {
    let p = plane(item, storage)?;
    Ok((
        Resource::Image {
            info: vk::DescriptorImageInfo::default()
                .image_view(p.view)
                .image_layout(p.state.layout),
            format: p.format,
            comp: p.comp,
            dim: ImageDim::D2,
            arrayed: false,
            multisampled: false,
            storage,
            mip_count: p.sub.mips,
        },
        p.lease.clone(),
    ))
}

/// The caller checks producer readiness before transitioning any inputs.
/// Only the selected view participates in the shared access tracker.
pub(super) fn transition(
    rec: &mut Recording<'_>,
    base: usize,
    item: &NativeBinding,
    storage: bool,
) -> Result<()> {
    let p = plane(item, storage)?;
    chokes::apply_image_access(
        rec,
        base,
        p.image,
        p.format,
        Some(p.dimensions),
        Some(p.sub),
        Want::State(p.state),
        p.lease,
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_reader_chokes::ImageRole;
    use ash::vk::Handle;
    use std::sync::Arc;

    fn fixture(format: vk::Format, usage: vk::ImageUsageFlags) -> NativeBinding {
        NativeBinding::Image {
            owner: "fixture",
            role: ImageRole::Sampled,
            image: vk::Image::from_raw(1),
            view: vk::ImageView::from_raw(2),
            format,
            usage,
            extent: vk::Extent3D {
                width: 160,
                height: 90,
                depth: 1,
            },
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .base_mip_level(1)
                .level_count(1)
                .base_array_layer(2)
                .layer_count(vk::REMAINING_ARRAY_LAYERS),
            dimensions: (4, 3),
            clear: None,
            lease: Arc::new(()),
        }
    }

    #[test]
    fn storage_keeps_the_placed_view_and_tracks_only_its_mip() -> Result<()> {
        for fmt in [
            vk::Format::R8_UINT,
            vk::Format::R16_UINT,
            vk::Format::R32_UINT,
        ] {
            let item = fixture(fmt, vk::ImageUsageFlags::STORAGE);
            let p = plane(&item, true)?;
            assert_eq!(
                p.sub,
                SubRange {
                    aspect: AspectClass::Color,
                    mip0: 1,
                    mips: 1,
                    layer0: 2,
                    layers: 1,
                }
            );
            assert_eq!(p.state.stage, vk::PipelineStageFlags2::COMPUTE_SHADER);
            assert_eq!(p.state.access, vk::AccessFlags2::SHADER_STORAGE_WRITE);
            let (r, lease) = resource(&item, true)?;
            assert!(Arc::ptr_eq(&lease, p.lease));
            let Resource::Image {
                info,
                comp: Comp::Uint,
                storage: true,
                mip_count: 1,
                format,
                dim: ImageDim::D2,
                multisampled: false,
                arrayed: false,
            } = r
            else {
                panic!("wrong storage descriptor")
            };
            assert_eq!(format, fmt);
            assert_eq!(info.image_view, p.view);
            assert_eq!(info.image_layout, vk::ImageLayout::GENERAL);
            assert!(resource(&item, false).is_err());
        }
        Ok(())
    }

    #[test]
    fn sampled_views_preserve_numeric_class_and_resolve_remaining_mips() -> Result<()> {
        for (fmt, expected) in [
            (vk::Format::R32G32_SFLOAT, Comp::Float),
            (vk::Format::R32_SFLOAT, Comp::Float),
            (vk::Format::R8G8B8A8_UNORM, Comp::Float),
            (vk::Format::R8G8B8A8_SRGB, Comp::Float),
            (vk::Format::R8_UINT, Comp::Uint),
        ] {
            let mut item = fixture(fmt, vk::ImageUsageFlags::SAMPLED);
            if let NativeBinding::Image { range, .. } = &mut item {
                range.level_count = vk::REMAINING_MIP_LEVELS;
            }
            let (r, _) = resource(&item, false)?;
            let Resource::Image {
                info,
                comp,
                storage: false,
                mip_count: 3,
                ..
            } = r
            else {
                panic!("wrong sampled descriptor")
            };
            assert_eq!(comp, expected);
            assert_eq!(info.image_layout, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL);
            assert_eq!(
                plane(&item, false)?.state.access,
                vk::AccessFlags2::SHADER_SAMPLED_READ
            );
            assert!(resource(&item, true).is_err());
        }
        Ok(())
    }

    #[test]
    fn rejects_invalid_color_ranges_and_missing_usage() {
        let both = vk::ImageUsageFlags::STORAGE | vk::ImageUsageFlags::SAMPLED;
        assert!(resource(&fixture(vk::Format::D32_SFLOAT, both), false).is_err());
        assert!(
            resource(
                &fixture(vk::Format::R32_UINT, vk::ImageUsageFlags::SAMPLED),
                true
            )
            .is_err()
        );
        for i in 0..7 {
            let mut item = fixture(vk::Format::R16_UINT, both);
            if let NativeBinding::Image {
                range,
                extent,
                view,
                ..
            } = &mut item
            {
                match i {
                    0 => range.base_array_layer = 1,
                    1 => range.base_mip_level = u32::MAX,
                    2 => range.level_count = 0,
                    3 => range.level_count = 2,
                    4 => range.aspect_mask = vk::ImageAspectFlags::DEPTH,
                    5 => extent.depth = 2,
                    _ => *view = vk::ImageView::null(),
                }
            }
            assert!(resource(&item, true).is_err(), "{item:?}");
        }
    }
}
