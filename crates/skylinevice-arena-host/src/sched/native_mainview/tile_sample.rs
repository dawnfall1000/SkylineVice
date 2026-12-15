//! MV-08, 036A6D18. B9AAA8C selects the CS2705 sampled input at USER2+0x20.
use super::{tile_planes, water_placement};
use crate::{
    native_geometry::title_mem::TitleMemory,
    sched::row252_placement::ViewRole,
    startup_reader_chokes::{ImageRole, NativeBinding},
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use sv_vkcore::vk_formats::engine_format_to_vk;

const PRIMARY: u32 = 0x0B9A_AB70;

pub(super) fn acquire(m: &dyn TitleMemory, image: usize) -> Result<NativeBinding> {
    resolve(m, |backing, sampled| {
        // Placement checks the record's backlink and leases the view with
        // the same backing generation for the duration of this pass.
        water_placement::placed_binding(image, backing, sampled, ViewRole::Sampled, 70)
    })
    .context("CS2705 sampled input B9AAB70")
}

fn resolve(
    m: &dyn TitleMemory,
    lookup: impl FnOnce(usize, usize) -> Result<NativeBinding>,
) -> Result<NativeBinding> {
    let (_, backing) = tile_planes::wrapper(m, PRIMARY)?;
    let sampled = m.u64_at(backing.checked_add(0x28).context("sampled view overflow")?)? as usize;
    ensure!(sampled != 0, "missing sampled view on {backing:#x}");
    let binding = lookup(backing, sampled)?;
    let NativeBinding::Image {
        role: ImageRole::Sampled,
        format,
        usage,
        range,
        ..
    } = &binding
    else {
        bail!("expected a sampled image for {sampled:#x}, got {binding:?}");
    };
    let expected = engine_format_to_vk(0x3e, 0).context("material input format")?;
    ensure!(
        *format == expected.format
            && usage.contains(vk::ImageUsageFlags::SAMPLED)
            && range.aspect_mask == vk::ImageAspectFlags::COLOR,
        "expected sampled {:?} for {sampled:#x}, got {binding:?} usage {usage:?}",
        expected.format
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
        m.put_u64(m.global(PRIMARY), 0x10000)?;
        m.put_u64(0x10008, 0x20000)?;
        m.put_u64(0x20028, 0x30000)?;
        Ok(m)
    }

    fn plane(format: vk::Format, usage: vk::ImageUsageFlags) -> NativeBinding {
        NativeBinding::Image {
            owner: "fixture",
            role: ImageRole::Sampled,
            format,
            usage,
            image: vk::Image::from_raw(1),
            view: vk::ImageView::from_raw(2),
            extent: vk::Extent3D {
                width: 96,
                height: 54,
                depth: 1,
            },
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
    fn follows_sampled_record_and_keeps_its_lease() -> Result<()> {
        let mut m = fixture()?;
        let binding = plane(vk::Format::R8_UINT, vk::ImageUsageFlags::SAMPLED);
        let NativeBinding::Image { lease, .. } = &binding else {
            unreachable!()
        };
        let weak = Arc::downgrade(lease);
        let acquired = resolve(&m, |root, record| {
            assert_eq!((root, record), (0x20000, 0x30000));
            Ok(binding)
        })?;
        assert!(weak.upgrade().is_some());
        drop(acquired);
        assert!(weak.upgrade().is_none());
        m.put_u64(0x20028, 0)?;
        assert!(resolve(&m, |_, _| panic!("unpublished sampled view")).is_err());
        Ok(())
    }

    #[test]
    fn rejects_normalized_or_storage_only_images() -> Result<()> {
        let m = fixture()?;
        for (format, usage) in [
            (vk::Format::R8_UNORM, vk::ImageUsageFlags::SAMPLED),
            (vk::Format::R8_UINT, vk::ImageUsageFlags::STORAGE),
        ] {
            assert!(resolve(&m, |_, _| Ok(plane(format, usage))).is_err());
        }
        Ok(())
    }
}
