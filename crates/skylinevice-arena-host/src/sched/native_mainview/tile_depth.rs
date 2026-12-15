//! MV-08 CS2705 USER2 +0x60. The alias loaded at 036A6DC1 shares
//! BF6DFC8's backing. Retain the attachment for a depth-only round trip.
//! The compute shader needs a separate writable float image.
use super::tile_planes;
use crate::{
    native_geometry::title_mem::TitleMemory,
    startup_reader_chokes::{ImageRole, NativeBinding, resolve_attachment},
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;

const DEPTH: u32 = 0x0BF6_DFC8;
const ALIAS: u32 = 0x0B9A_AB98;

pub(super) fn acquire(m: &dyn TitleMemory, image: usize) -> Result<NativeBinding> {
    resolve(m, |token| {
        resolve_attachment(image, token)
            .with_context(|| format!("CS2705 unresolved depth wrapper {token:#x}"))
    })
}

fn resolve(
    m: &dyn TitleMemory,
    lookup: impl FnOnce(usize) -> Result<NativeBinding>,
) -> Result<NativeBinding> {
    let (primary, backing) = tile_planes::wrapper(m, DEPTH).context("CS2705 BF6DFC8 depth")?;
    let (alias, root) = tile_planes::wrapper(m, ALIAS).context("CS2705 B9AAB98 alias")?;
    ensure!(
        backing == root,
        "CS2705 B9AAB98 alias {alias:#x} backing {root:#x} differs from BF6DFC8 {backing:#x}"
    );
    let size = m.u32_at(backing.checked_add(0x38).context("depth extent overflow")?)?;
    let binding = lookup(primary)?;
    let NativeBinding::Image {
        image,
        view,
        role,
        usage,
        range,
        format,
        extent,
        ..
    } = &binding
    else {
        bail!("CS2705 BF6DFC8 resolved to a buffer");
    };
    let required = vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT
        | vk::ImageUsageFlags::TRANSFER_SRC
        | vk::ImageUsageFlags::TRANSFER_DST;
    ensure!(
        *image != vk::Image::null()
            && *view != vk::ImageView::null()
            && *role == ImageRole::Depth
            && *format == vk::Format::D32_SFLOAT_S8_UINT
            && range.aspect_mask.contains(vk::ImageAspectFlags::DEPTH)
            && range.base_mip_level == 0
            && range.level_count == 1
            && range.base_array_layer == 0
            && range.layer_count == 1
            && extent.width > 0
            && extent.height > 0
            && extent.depth == 1
            && [extent.width, extent.height] == [size & 0xffff, size >> 16]
            && usage.contains(required),
        "CS2705 BF6DFC8 incompatible depth {binding:?} range {range:?} extent {extent:?} backing {}x{} usage {usage:?} missing {:?}",
        size & 0xffff,
        size >> 16,
        required & !*usage
    );
    Ok(binding)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;
    use ash::vk::Handle;
    use std::sync::Arc;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u64(m.global(DEPTH), 0x10000)?;
        m.put_u64(m.global(ALIAS), 0x10100)?;
        m.put_u64(0x10008, 0x20000)?;
        m.put_u64(0x10108, 0x20000)?;
        m.put_u32(0x20038, (1440 << 16) | 2560)?;
        Ok(m)
    }

    fn attachment(lease: Arc<()>) -> NativeBinding {
        NativeBinding::Image {
            owner: "fixture",
            role: ImageRole::Depth,
            format: vk::Format::D32_SFLOAT_S8_UINT,
            usage: vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT
                | vk::ImageUsageFlags::TRANSFER_SRC
                | vk::ImageUsageFlags::TRANSFER_DST,
            image: vk::Image::from_raw(1),
            view: vk::ImageView::from_raw(2),
            extent: vk::Extent3D {
                width: 2560,
                height: 1440,
                depth: 1,
            },
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL)
                .level_count(1)
                .layer_count(1),
            dimensions: (1, 1),
            clear: None,
            lease,
        }
    }

    #[test]
    fn leases_primary_only_when_alias_shares_backing() -> Result<()> {
        let mut m = fixture()?;
        let lease = Arc::new(());
        let weak = Arc::downgrade(&lease);
        let depth = resolve(&m, |token| {
            assert_eq!(token, 0x10000);
            Ok(attachment(lease))
        })?;
        assert!(weak.upgrade().is_some());
        drop(depth);
        assert!(weak.upgrade().is_none());
        m.put_u64(0x10108, 0x20100)?;
        assert!(resolve(&m, |_| panic!("mismatched backing")).is_err());
        Ok(())
    }

    #[test]
    fn requires_both_transfer_directions() -> Result<()> {
        let m = fixture()?;
        for flag in [
            vk::ImageUsageFlags::TRANSFER_SRC,
            vk::ImageUsageFlags::TRANSFER_DST,
        ] {
            let mut depth = attachment(Arc::new(()));
            let NativeBinding::Image { usage, .. } = &mut depth else {
                unreachable!()
            };
            *usage &= !flag;
            let error = resolve(&m, |_| Ok(depth)).unwrap_err().to_string();
            assert!(error.contains(&format!("missing {flag:?}")), "{error}");
        }
        Ok(())
    }

    #[test]
    fn rejects_incompatible_depth_copy_subresources() -> Result<()> {
        let m = fixture()?;
        for case in 0..7 {
            let mut depth = attachment(Arc::new(()));
            let NativeBinding::Image {
                extent,
                range,
                format,
                image,
                view,
                ..
            } = &mut depth
            else {
                unreachable!()
            };
            match case {
                0 => extent.width -= 1,
                1 => range.layer_count = 2,
                2 => range.base_mip_level = 1,
                3 => range.aspect_mask = vk::ImageAspectFlags::STENCIL,
                4 => *format = vk::Format::D16_UNORM_S8_UINT,
                5 => *image = vk::Image::null(),
                _ => *view = vk::ImageView::null(),
            }
            assert!(resolve(&m, |_| Ok(depth)).is_err(), "case {case}");
        }
        Ok(())
    }
}
