//! CS725 reads the mounted dictionary texture selected at 038680F0.
//! 061546E6 passes the texture itself to the +140 setter for B17757C.
//! CS2882..2885 use the same mounted 2D publication at 02499A20.
use crate::native_geometry::title_mem::TitleMemory;
use crate::native_post::compute::view_comp;
use crate::startup_reader_chokes::{ImageRole, NativeBinding};
use crate::startup_reader_draws::MOUNTED_TXD_SAMPLE_OWNER;
use crate::startup_txd_views::{STARTUP_TXD_VIEWS, TxdViewDescription};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::Arc;
use sv_shader::Comp;

fn validate(desc: TxdViewDescription) -> Result<()> {
    let range = desc.range;
    // The registry validates extents and bounds at publication. Keep the
    // published mip range and swizzle. A derived array plane changes the source.
    ensure!(
        desc.is_2d()
            && desc.extent.depth == 1
            && range.layer_count == 1
            && range.aspect_mask == vk::ImageAspectFlags::COLOR,
        "mounted TXD requires a published 2D color view, got {desc:?}"
    );
    // The shared compute numeric table covers uncompressed formats. Vulkan
    // BC1 through BC7 all return floating-point components on sampled reads.
    let bc = (vk::Format::BC1_RGB_UNORM_BLOCK.as_raw()..=vk::Format::BC7_SRGB_BLOCK.as_raw())
        .contains(&desc.format.as_raw());
    ensure!(
        bc || view_comp(desc.format, range.aspect_mask) == Some(Comp::Float),
        "mounted TXD requires float sampling, got {:?}",
        desc.format
    );
    Ok(())
}

pub(crate) fn acquire(m: &dyn TitleMemory, texture: usize) -> Result<NativeBinding> {
    ensure!(texture != 0, "missing dictionary texture");
    let record = m.u64_at(texture.checked_add(0x28).context("TXD record address")?)? as usize;
    ensure!(record != 0, "missing TXD sampled record");
    let token = m.u64_at(record.checked_add(0x18).context("TXD token address")?)? as usize;
    let (_, lease) = STARTUP_TXD_VIEWS
        .acquire_published(texture, record, token)
        .with_context(|| {
            format!(
                "missing mounted TXD texture={texture:#x} record={record:#x} token={token:#x}"
            )
        })?;
    let desc = lease.description();
    validate(desc)?;
    let image = lease.resource().image();
    let view = lease.view();
    ensure!(
        image != vk::Image::null() && view != vk::ImageView::null(),
        "mounted TXD publication has no Vulkan image or view"
    );
    Ok(NativeBinding::Image {
        owner: MOUNTED_TXD_SAMPLE_OWNER,
        role: ImageRole::Sampled,
        image,
        view,
        format: desc.format,
        extent: desc.extent,
        usage: vk::ImageUsageFlags::SAMPLED,
        range: desc.range,
        dimensions: (desc.mip_levels, desc.array_layers),
        clear: None,
        lease: Arc::new(lease),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn dictionary_requires_the_published_float_2d_view() {
        let desc = TxdViewDescription {
            format: vk::Format::R16G16_SFLOAT,
            components: Default::default(),
            extent: vk::Extent3D {
                width: 64,
                height: 64,
                depth: 1,
            },
            mip_levels: 3,
            array_layers: 1,
            view_type: vk::ImageViewType::TYPE_2D,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .base_mip_level(1)
                .level_count(2)
                .layer_count(1),
        };
        assert!(validate(desc).is_ok());
        assert!(
            validate(TxdViewDescription {
                format: vk::Format::BC5_UNORM_BLOCK,
                ..desc
            })
            .is_ok()
        );
        for format in [
            vk::Format::R16_UINT,
            vk::Format::R32_SINT,
            vk::Format::D32_SFLOAT,
        ] {
            assert!(validate(TxdViewDescription { format, ..desc }).is_err());
        }
        for view_type in [vk::ImageViewType::TYPE_2D_ARRAY, vk::ImageViewType::CUBE] {
            assert!(validate(TxdViewDescription { view_type, ..desc }).is_err());
        }
        assert!(
            validate(TxdViewDescription {
                range: desc.range.aspect_mask(vk::ImageAspectFlags::DEPTH),
                ..desc
            })
            .is_err()
        );
    }

    #[test]
    fn missing_publication_never_substitutes_a_texture() -> Result<()> {
        let mut m = FakeMemory::default();
        assert!(acquire(&m, usize::MAX).is_err());
        m.put_u64(0x10028, 0x10060)?;
        m.put_u64(0x10078, 0)?;
        let err = acquire(&m, 0x10000).unwrap_err();
        assert!(err.to_string().contains("missing mounted TXD"));
        Ok(())
    }
}
