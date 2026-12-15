//! PO-13 stores the wrapper at input +0x28 (03842134/03842147).
//! Lease the corresponding keyed sampled view. Motion conventions and the
//! last writer must be established separately before provider evaluation.

use super::rsf_inputs::Source;
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};
use ash::vk;
use sv_prim::startup_prim_keyedtarget::{KeyedViewFacts, factory_view_facts};

const MOTION: u32 = 0x0D6F_ABE0;

pub(super) fn acquire(mem: &dyn TitleMemory, image: usize) -> Result<Source> {
    let (wrapper, backing) = identities(mem)?;
    let facts = factory_view_facts(image, backing, wrapper)?.with_context(|| {
        format!("MissingPublication: motion [{MOTION:08X}] wrapper {wrapper:#x} backing {backing:#x} has no leased keyed view")
    })?;
    sampled_source(wrapper, facts)
}

fn identities(mem: &dyn TitleMemory) -> Result<(usize, usize)> {
    let wrapper = mem.global_ptr(MOTION)?;
    ensure!(wrapper != 0, "MissingPublication: motion [{MOTION:08X}] is null");
    let slot = wrapper.checked_add(8).context("motion wrapper address overflow")?;
    let backing = mem.u64_at(slot)? as usize;
    ensure!(backing != 0, "MissingPublication: motion wrapper {wrapper:#x} has no backing");
    Ok((wrapper, backing))
}

fn sampled_source(token: usize, k: KeyedViewFacts) -> Result<Source> {
    let (format, view_usage) = k.creation.sampled;
    let vk::Extent3D { width, height, depth } = k.info.extent;
    ensure!(
        k.image != vk::Image::null() && k.sampled != vk::ImageView::null() && k.generation != 0,
        "MissingPublication: motion {token:#x} image, sampled view or generation"
    );
    ensure!(
        k.creation.image_type == vk::ImageType::TYPE_2D
            && k.creation.view_type == vk::ImageViewType::TYPE_2D
            && width > 0 && height > 0 && depth == 1 && k.info.layers == 1 && k.info.mips > 0,
        "motion {token:#x} requires a single-layer 2D view, got {:?}/{:?} {:?} layers={} mips={}",
        k.creation.image_type, k.creation.view_type, k.info.extent, k.info.layers, k.info.mips
    );
    ensure!(
        k.info.usage.contains(vk::ImageUsageFlags::SAMPLED)
            && view_usage.contains(vk::ImageUsageFlags::SAMPLED)
            && k.info.sampled_aspect == vk::ImageAspectFlags::COLOR,
        "motion {token:#x} sampled color usage missing: image {:?}, view {:?}, aspect {:?}",
        k.info.usage, view_usage, k.info.sampled_aspect
    );
    // The host receives the image format. A reinterpreted or channel-swapped
    // view cannot be passed as an unmodified two-component motion image.
    let mapping = k.info.sampled_swizzle;
    ensure!(
        format == vk::Format::R16G16_SFLOAT && k.info.format == format
            && matches!(mapping.r, vk::ComponentSwizzle::IDENTITY | vk::ComponentSwizzle::R)
            && matches!(mapping.g, vk::ComponentSwizzle::IDENTITY | vk::ComponentSwizzle::G),
        "motion {token:#x} requires RG16F, got image {:?} view {format:?} mapping {mapping:?}",
        k.info.format
    );
    Ok(Source {
        image: k.image,
        view: k.sampled,
        format,
        extent: vk::Extent2D { width, height },
        usage: k.info.usage,
        generation: k.generation,
        token,
        lease: k.lease,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;
    use ash::vk::Handle;
    use std::sync::Arc;
    use sv_prim::startup_prim_keyedtarget::{KeyedImageInfo, KeyedViewCreation};

    fn facts() -> KeyedViewFacts {
        let format = vk::Format::R16G16_SFLOAT;
        KeyedViewFacts {
            image: vk::Image::from_raw(1),
            generation: 7,
            info: KeyedImageInfo {
                format,
                usage: vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::COLOR_ATTACHMENT,
                extent: vk::Extent3D { width: 2560, height: 1440, depth: 1 },
                layers: 1,
                mips: 1,
                reinterpret_formats: [vk::Format::UNDEFINED; 3],
                caller: 0x0386_B05D,
                key: 0,
                sampled_swizzle: Default::default(),
                sampled_aspect: vk::ImageAspectFlags::COLOR,
            },
            creation: KeyedViewCreation {
                image_type: vk::ImageType::TYPE_2D,
                view_type: vk::ImageViewType::TYPE_2D,
                sampled: (format, vk::ImageUsageFlags::SAMPLED),
                attachment: None,
            },
            sampled: vk::ImageView::from_raw(2),
            attachment: Some(vk::ImageView::from_raw(3)),
            lease: Arc::new(()),
        }
    }

    #[test]
    fn retains_wrapper_and_reads_backing_at_eight() -> Result<()> {
        let mut mem = FakeMemory::default();
        assert!(identities(&mem).is_err());
        mem.put_u64(mem.g(MOTION), 0x10000)?;
        mem.put_u64(0x10000, 0x20000)?;
        assert!(identities(&mem).is_err());
        mem.put_u64(0x10008, 0x30000)?;
        assert_eq!(identities(&mem)?, (0x10000, 0x30000));
        Ok(())
    }

    #[test]
    fn preserves_sampled_role_generation_and_lease() -> Result<()> {
        let k = facts();
        let weak = Arc::downgrade(&k.lease);
        let src = sampled_source(0x10000, k)?;
        assert_eq!(src.token, 0x10000);
        assert_eq!(src.generation, 7);
        assert_eq!(src.view.as_raw(), 2);
        assert_eq!(src.extent, vk::Extent2D { width: 2560, height: 1440 });
        assert!(weak.upgrade().is_some());
        drop(src);
        assert!(weak.upgrade().is_none());
        Ok(())
    }

    #[test]
    fn rejects_incompatible_sampled_views() {
        let invalid: &[fn(&mut KeyedViewFacts)] = &[
            |k| k.image = vk::Image::null(),
            |k| k.sampled = vk::ImageView::null(),
            |k| k.generation = 0,
            |k| k.creation.image_type = vk::ImageType::TYPE_3D,
            |k| k.creation.view_type = vk::ImageViewType::TYPE_2D_ARRAY,
            |k| k.info.extent.width = 0,
            |k| k.info.extent.height = 0,
            |k| k.info.extent.depth = 2,
            |k| k.info.layers = 2,
            |k| k.info.mips = 0,
            |k| k.info.usage = vk::ImageUsageFlags::COLOR_ATTACHMENT,
            |k| k.creation.sampled.1 = vk::ImageUsageFlags::STORAGE,
            |k| k.info.sampled_aspect = vk::ImageAspectFlags::DEPTH,
            |k| k.info.format = vk::Format::R16G16_UNORM,
            |k| k.creation.sampled.0 = vk::Format::R16G16_SNORM,
            |k| k.info.sampled_swizzle.r = vk::ComponentSwizzle::G,
        ];
        for (i, mutate) in invalid.iter().enumerate() {
            let mut k = facts();
            mutate(&mut k);
            assert!(sampled_source(0x10000, k).is_err(), "case {i}");
        }
    }
}
