//! MV-14 row 234, 036B6339..036B63E5. VS6348 samples the reduced CS2706
//! masks through the primary wrappers at USER4+0x60 and USER4+0x80.
use super::{tile_image_bind, tile_planes, water_placement};
use crate::{
    native_geometry::title_mem::TitleMemory,
    sched::row252_placement::ViewRole,
    startup_deferred_tiled_vk::Resource,
    startup_reader_chokes::{ImageRole, NativeBinding},
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::sync::Arc;
use sv_vkcore::vk_formats::engine_format_to_vk;

// Semantic, primary wrapper, CS2706 storage record, engine format.
const MASKS: [(u32, u32, u32, u8); 2] = [
    (0x0B9A_AA4C, 0x0B9A_ABB8, 0x0B9A_ABC0, 0x2a),
    (0x0B9A_AA50, 0x0B9A_ABE0, 0x0B9A_ABE8, 0x3e),
];

pub(super) fn acquire(
    image: usize,
    m: &dyn TitleMemory,
    written: &[NativeBinding; 2],
) -> Result<[NativeBinding; 2]> {
    resolve(m, written, |backing, sampled| {
        water_placement::placed_binding(image, backing, sampled, ViewRole::Sampled, 80)
    })
}

#[derive(Debug, PartialEq)]
pub(super) struct Mask {
    pub(super) image: vk::Image,
    pub(super) extent: vk::Extent3D,
    dimensions: (u32, u32),
    pub(super) mip: u32,
    layer: u32,
}

pub(super) fn mask(item: &NativeBinding, storage: bool, expected: vk::Format) -> Result<Mask> {
    // Share CS2706's checks for usage, color, non-null handles, and bounds.
    // Both views must select just the one mip and layer written by the producer.
    let (resource, _) = tile_image_bind::resource(item, storage)?;
    let NativeBinding::Image {
        image,
        format,
        role,
        extent,
        range,
        dimensions,
        ..
    } = item
    else {
        bail!("mask is not an image");
    };
    ensure!(
        *format == expected
            && (storage || *role == ImageRole::Sampled)
            && matches!(resource, Resource::Image { mip_count: 1, .. }),
        "expected single-mip {expected:?} mask storage={storage}, got {item:?}"
    );
    Ok(Mask {
        image: *image,
        extent: *extent,
        dimensions: *dimensions,
        mip: range.base_mip_level,
        layer: range.base_array_layer,
    })
}

fn resolve(
    m: &dyn TitleMemory,
    written: &[NativeBinding; 2],
    lookup: impl Fn(usize, usize) -> Result<NativeBinding>,
) -> Result<[NativeBinding; 2]> {
    let [a, b]: [_; 2] = std::array::from_fn(|i| -> Result<NativeBinding> {
        let (_, primary, storage, code) = MASKS[i];
        let (_, backing) = tile_planes::wrapper(m, primary)?;
        let (_, writer) = tile_planes::wrapper(m, storage)?;
        ensure!(
            writer == backing,
            "backing {backing:#x} differs from CS2706 {writer:#x}"
        );
        let record = m.u64_at(backing.checked_add(0x28).context("mask view overflow")?)? as usize;
        ensure!(record != 0, "missing sampled view on {backing:#x}");
        let mut sampled = lookup(backing, record)?;
        let format = engine_format_to_vk(code, 0).context("mask format")?.format;
        let src = mask(&written[i], true, format)?;
        let dst = mask(&sampled, false, format)?;
        ensure!(src == dst, "CS2706 {src:?} differs from VS6348 {dst:?}");
        // placed_binding constructs a separate Arc for each view. The writer
        // lease pins the VkImage across this comparison, preventing handle
        // reuse. Keep both the original backing lease and the sampled view.
        if let (
            NativeBinding::Image { lease: read, .. },
            NativeBinding::Image { lease: write, .. },
        ) = (&mut sampled, &written[i])
        {
            *read = Arc::new((read.clone(), write.clone()));
        }
        Ok(sampled)
    });
    match (a, b) {
        (Ok(a), Ok(b)) => Ok([a, b]),
        (a, b) => bail!(
            "VS6348 masks [{:08X}] primary [{:08X}] CS2706 [{:08X}] {a:?}, [{:08X}] primary [{:08X}] CS2706 [{:08X}] {b:?}",
            MASKS[0].0,
            MASKS[0].1,
            MASKS[0].2,
            MASKS[1].0,
            MASKS[1].1,
            MASKS[1].2
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;
    use ash::vk::Handle;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        for (i, (_, primary, storage, _)) in MASKS.into_iter().enumerate() {
            let root = 0x20000 + i * 0x100;
            for (cell, offset) in [(primary, 0x40), (storage, 0x60)] {
                m.put_u64(m.g(cell), (root + offset) as u64)?;
                m.put_u64(root + offset + 8, root as u64)?;
            }
            m.put_u64(root + 0x28, (root + 0x80) as u64)?;
        }
        Ok(m)
    }

    fn binding(i: usize, storage: bool) -> NativeBinding {
        NativeBinding::Image {
            owner: "fixture",
            role: ImageRole::Sampled,
            image: vk::Image::from_raw(i as u64 + 1),
            view: vk::ImageView::from_raw(i as u64 + if storage { 10 } else { 20 }),
            format: [vk::Format::R32_UINT, vk::Format::R8_UINT][i],
            extent: vk::Extent3D {
                width: 20,
                height: 12,
                depth: 1,
            },
            usage: if storage {
                vk::ImageUsageFlags::STORAGE
            } else {
                vk::ImageUsageFlags::SAMPLED
            },
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1),
            dimensions: (2, 1),
            clear: None,
            lease: Arc::new(()),
        }
    }

    fn sample(root: usize, record: usize) -> Result<NativeBinding> {
        assert_eq!(record, root + 0x80);
        Ok(binding((root - 0x20000) / 0x100, false))
    }

    #[test]
    fn retains_the_writer_and_returns_distinct_sampled_views_in_order() -> Result<()> {
        let written = [binding(0, true), binding(1, true)];
        let NativeBinding::Image { lease, .. } = &written[0] else {
            unreachable!()
        };
        let weak = Arc::downgrade(lease);
        let masks = resolve(&fixture()?, &written, sample)?;
        drop(written);
        assert!(weak.upgrade().is_some());
        for (i, item) in masks.iter().enumerate() {
            let NativeBinding::Image { view, .. } = item else {
                unreachable!()
            };
            assert_eq!(view.as_raw(), 20 + i as u64);
        }
        drop(masks);
        assert!(weak.upgrade().is_none());
        Ok(())
    }

    #[test]
    fn reports_missing_view_and_changed_backing_together() -> Result<()> {
        let mut m = fixture()?;
        m.put_u64(0x20028, 0)?;
        m.put_u64(0x20168, 0x20000)?;
        let err = resolve(&m, &[binding(0, true), binding(1, true)], sample)
            .unwrap_err()
            .to_string();
        for key in [
            "0B9AABB8",
            "missing sampled view",
            "0B9AABE8",
            "differs from CS2706",
        ] {
            assert!(err.contains(key), "{err}");
        }
        Ok(())
    }

    #[test]
    fn rejects_replaced_image_wrong_subresource_or_incompatible_view() -> Result<()> {
        let m = fixture()?;
        let written = [binding(0, true), binding(1, true)];
        for change in 0..6 {
            let result = resolve(&m, &written, |root, record| {
                let mut n = sample(root, record)?;
                if let NativeBinding::Image {
                    image,
                    role,
                    range,
                    format,
                    extent,
                    usage,
                    ..
                } = &mut n
                {
                    match change {
                        0 => *image = vk::Image::from_raw(3),
                        1 => range.base_mip_level = 1,
                        2 => *format = vk::Format::R8_UNORM,
                        3 => extent.width -= 1,
                        4 => *usage = vk::ImageUsageFlags::STORAGE,
                        _ => *role = ImageRole::Color,
                    }
                }
                Ok(n)
            });
            assert!(result.is_err(), "change {change}");
        }
        Ok(())
    }
}
