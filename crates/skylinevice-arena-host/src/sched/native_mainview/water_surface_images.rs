//! CS1432 image publications at 0615C8AA..0615C950.
use super::{
    water_jobs::backing,
    water_ocean_resources::{Access, image_resource, persistent},
    water_placement::{WaterView, disturbance_target},
    water_surface_bind::Input,
    water_surface_filters::paired,
    water_surface_wave::Wave,
};
use crate::native_geometry::title_mem::TitleMemory;
use crate::native_post::compute::view_comp;
use crate::startup_deferred_tiled_vk::Resource;
use crate::startup_prim_texfamily as tex;
use crate::startup_reader_chokes::Lease;
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::sync::Arc;
use sv_shader::Comp;

fn disturbance(
    m: &dyn TitleMemory,
    image: usize,
    wrapper: usize,
    extent: vk::Extent2D,
) -> Result<WaterView> {
    let target = disturbance_target(image, backing(m, wrapper)?, wrapper)?;
    ensure!(
        target.format == vk::Format::R32_UINT && target.extent == extent,
        "CS1432 disturbance {:?} {:?}, expected R32_UINT {extent:?}",
        target.format,
        target.extent
    );
    // The clear uses an attachment view. Sample the same placed image and
    // range with a separate view whose usage permits shader reads.
    let sampled = crate::vk_device::with_startup_device(|_, _, device| {
        let mut usage = vk::ImageViewUsageCreateInfo::default().usage(vk::ImageUsageFlags::SAMPLED);
        let info = vk::ImageViewCreateInfo::default()
            .image(target.image)
            .format(target.format)
            .view_type(vk::ImageViewType::TYPE_2D)
            .subresource_range(target.range)
            .push_next(&mut usage);
        // SAFETY: disturbance_target verifies a sampled single-plane 2D
        // placement. The new view drops before the placement lease.
        Ok(crate::vk_targets::OwnedImageView {
            device: device.clone(),
            view: unsafe { device.create_image_view(&info, None) }?,
        })
    })?;
    Ok(WaterView {
        view: sampled.view,
        lease: Arc::new((sampled, target.lease)),
        ..target
    })
}

fn float_array_format(format: vk::Format) -> bool {
    (vk::Format::BC1_RGB_UNORM_BLOCK.as_raw()..=vk::Format::BC7_SRGB_BLOCK.as_raw())
        .contains(&format.as_raw())
        || view_comp(format, vk::ImageAspectFlags::COLOR) == Some(Comp::Float)
}

fn uploaded_array(
    m: &dyn TitleMemory,
    image: usize,
    record: usize,
) -> Result<(Resource, Lease, Access)> {
    // C036BD0+28 already supplied the sampled record, not a texture wrapper.
    let texture = m.global_ptr(0x0C03_6BD0)?;
    ensure!(
        texture != 0
            && record != 0
            && m.u64_at(
                texture
                    .checked_add(0x28)
                    .context("CS1432 frame texture overflow")?
            )? as usize
                == record,
        "CS1432 frame texture publication changed"
    );
    // 064B1332 selects dictionary key 36529973. A published dictionary
    // view carries its own upload and lease, outside the texfamily registry.
    let token = m.u64_at(
        record
            .checked_add(0x18)
            .context("CS1432 frame token overflow")?,
    )? as usize;
    if let Some((_, lease)) =
        crate::startup_txd_views::STARTUP_TXD_VIEWS.acquire_published(texture, record, token)
    {
        let desc = lease.description();
        let image = lease.resource().image();
        let view = lease.view();
        ensure!(
            image != vk::Image::null()
                && view != vk::ImageView::null()
                && desc.extent.depth == 1
                && desc.view_type == vk::ImageViewType::TYPE_2D_ARRAY
                && desc.range.aspect_mask == vk::ImageAspectFlags::COLOR
                && float_array_format(desc.format),
            "CS1432 dictionary needs a float array, got {:?} {:?}",
            desc.view_type,
            desc.format
        );
        let access = Access {
            image,
            format: desc.format,
            range: desc.range,
            storage: false,
            immutable: true,
            read_old: false,
            generation: token as u64,
            alias: false,
        };
        let mut resource = image_resource(view, access);
        if let Resource::Image { arrayed, .. } = &mut resource {
            *arrayed = true;
        }
        return Ok((resource, Arc::new(lease), access));
    }
    let read = tex::acquire_sampled_read(image, record, backing(m, record)?)?;
    let native = read.image();
    let range = read.range();
    let format = read.format();
    ensure!(
        native.image != vk::Image::null()
            && native.extent.width != 0
            && native.extent.height != 0
            && native.extent.depth == 1
            && read.view_type() == vk::ImageViewType::TYPE_2D_ARRAY
            && range.aspect_mask == vk::ImageAspectFlags::COLOR
            && float_array_format(format),
        "CS1432 expected float 2D array, got {:?} {format:?} {range:?}",
        read.view_type()
    );
    // The tracked initial upload submits every layer and mip with a
    // sampled-read barrier on the renderer queue before publishing the
    // generation receipt. Keep that receipt with the binding through submit.
    ensure!(
        tex::tracked_upload_layout(image, native.image)?
            == Some(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL),
        "CS1432 array {record:#x} lacks read-only publication for {:?}",
        read.content().upload_dependency()
    );
    let access = Access {
        image: native.image,
        format,
        range,
        storage: false,
        immutable: true,
        read_old: false,
        generation: read.backing_generation(),
        alias: false,
    };
    let mut resource = image_resource(read.view(), access);
    if let Resource::Image { arrayed, .. } = &mut resource {
        *arrayed = true;
    }
    Ok((resource, Arc::new(read), access))
}

pub(super) fn resolve(
    m: &dyn TitleMemory,
    image: usize,
    w: &Wave,
    extent: vk::Extent2D,
    input: Input,
) -> Result<(Resource, Lease, Access)> {
    const RING: vk::Format = vk::Format::R16_SFLOAT;
    let view = match input {
        Input::Sampled(0x0B17_761C) => persistent(m, image, w.sampled[1], RING, extent, false)?,
        Input::Sampled(0x0B17_761E) => persistent(m, image, w.sampled[2], RING, extent, false)?,
        Input::Sampled(0x0B17_7606) => disturbance(m, image, w.disturbance, extent)?,
        Input::Sampled(0x0B17_761A) => {
            return uploaded_array(
                m,
                image,
                w.optional.context("CS1432 missing C036BD0 array")?,
            );
        }
        Input::Storage(0x0B17_7622) => {
            paired(m, w.writers[0], w.sampled[0])?;
            persistent(m, image, w.writers[0], RING, extent, true)?
        }
        _ => bail!("unexpected CS1432 image {input:x?}"),
    };
    let access = Access {
        image: view.image,
        format: view.format,
        range: view.range,
        storage: matches!(input, Input::Storage(_)),
        immutable: false,
        read_old: false,
        generation: view.generation,
        alias: view.alias,
    };
    let mut resource = image_resource(view.view, access);
    if let Resource::Image { comp, .. } = &mut resource {
        if view.format == vk::Format::R32_UINT {
            *comp = Comp::Uint;
        }
    }
    Ok((resource, view.lease, access))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frame_array_accepts_float_and_compressed_color_only() {
        assert!(float_array_format(vk::Format::BC7_SRGB_BLOCK));
        assert!(float_array_format(vk::Format::R16_SFLOAT));
        assert!(!float_array_format(vk::Format::R32_UINT));
    }
}
