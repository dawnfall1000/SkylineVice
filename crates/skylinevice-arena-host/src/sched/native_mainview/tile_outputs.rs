//! MV-08 CS2705 initial material outputs. The storage publications at
//! 036A6B08/42/7C and 036A6C44/7E use the records directly. Their primary
//! wrappers identify the same backing but are not the writable views.
use super::{tile_planes, water_placement};
use crate::{
    native_geometry::title_mem::TitleMemory, sched::row252_placement::ViewRole,
    startup_reader_chokes::NativeBinding,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use sv_vkcore::vk_formats::engine_format_to_vk;

const DISPATCH: u32 = 0x0BF6_DFC0;
// Primary, storage, engine format. Keep the engine publication order.
const OUTPUTS: [(u32, u32, u8); 5] = [
    (0x0B9A_AB30, 0x0B9A_AB38, 0x2a),
    (0x0B9A_AB40, 0x0B9A_AB48, 0x39),
    (0x0B9A_AB50, 0x0B9A_AB58, 0x39),
    (DISPATCH, 0x0B9A_ABB0, 0x2a),
    (0x0B9A_ABD0, 0x0B9A_ABD8, 0x3e),
];

#[derive(Debug)]
pub(super) struct Outputs {
    /// Three co-indexed stores and the two masks read by CS2706. Each
    /// binding leases the storage view and its placed allocation together.
    pub(super) bindings: [NativeBinding; 5],
    pub(super) groups: [u32; 3],
}

pub(super) fn acquire(m: &dyn TitleMemory, image: usize) -> Result<Outputs> {
    resolve(m, |backing, record| {
        water_placement::placed_binding(image, backing, record, ViewRole::Storage, 70)
    })
}

fn resolve(
    m: &dyn TitleMemory,
    lookup: impl Fn(usize, usize) -> Result<NativeBinding>,
) -> Result<Outputs> {
    let mut failures = Vec::new();
    let dispatch = tile_planes::dispatch_for(m, DISPATCH)
        .map_err(|e| failures.push(format!("[{DISPATCH:08X}] {e:#}")))
        .ok();
    let mut bindings = [None, None, None, None, None];
    let mut images = [vk::Image::null(); 5];
    let mut shared_size = None;
    for (i, (primary, storage, code)) in OUTPUTS.into_iter().enumerate() {
        let result = (|| -> Result<NativeBinding> {
            let (record, backing) = tile_planes::wrapper(m, storage)?;
            let root = if primary == DISPATCH {
                dispatch.context("missing dispatch primary")?.0
            } else {
                tile_planes::wrapper(m, primary)?.1
            };
            ensure!(
                root == backing,
                "storage backing {backing:#x} differs from primary {root:#x}"
            );
            let binding = lookup(backing, record)?;
            let NativeBinding::Image {
                image,
                format,
                extent,
                range,
                ..
            } = &binding
            else {
                bail!("expected a storage image");
            };
            // placed_binding checks role, usage, lifetime and color subresource
            // bounds. CS2705 additionally requires a single writable mip.
            let expected = engine_format_to_vk(code, 0).context("unknown output format")?;
            let mip = range.base_mip_level;
            ensure!(
                *format == expected.format && range.level_count == 1 && mip < 32,
                "expected one {:?} mip, got {binding:?}",
                expected.format
            );
            if let Some(other) = images[..i].iter().position(|v| v == image) {
                bail!("image {image:?} aliases [{:08X}]", OUTPUTS[other].1);
            }
            images[i] = *image;
            let size = [extent.width, extent.height].map(|n| (n >> mip).max(1));
            if i < 3 {
                // Shader stores 01CF0/01CF8/01D00 use a common coordinate.
                let expected = *shared_size.get_or_insert(size);
                ensure!(
                    size == expected,
                    "extent {size:?} differs from {expected:?}"
                );
            } else if let Some((_, level, groups)) = dispatch {
                ensure!(
                    size == groups && (primary != DISPATCH || mip == level),
                    "extent {size:?} mip {mip} incompatible with dispatch {groups:?} mip {level}"
                );
            }
            Ok(binding)
        })();
        match result {
            Ok(binding) => bindings[i] = Some(binding),
            Err(e) => failures.push(format!("[{storage:08X}] primary [{primary:08X}] {e:#}")),
        }
    }
    ensure!(
        failures.is_empty(),
        "CS2705 outputs {}. Dispatch {dispatch:?}, resolved {bindings:?}",
        failures.join("; ")
    );
    let (_, _, [x, y]) = dispatch.context("missing CS2705 dispatch")?;
    Ok(Outputs {
        bindings: bindings.map(|v| v.expect("all five outputs validated")),
        groups: [x, y, 1],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{native_geometry::title_mem::FakeMemory, startup_reader_chokes::ImageRole};
    use ash::vk::Handle;
    use std::sync::Arc;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        for (i, (primary, storage, _)) in OUTPUTS.into_iter().enumerate() {
            let record = 0x10000 + 0x100 * i;
            let root = 0x20000 + 0x100 * i;
            for (cell, view) in [(primary, record), (storage, record + 0x40)] {
                m.put_u64(m.global(cell), view as u64)?;
                m.put_u64(view + 8, root as u64)?;
            }
        }
        m.put_u32(0x20338, (90 << 16) | 160)?;
        Ok(m)
    }

    fn plane(backing: usize, record: usize) -> Result<NativeBinding> {
        assert_eq!(record & 0xff, 0x40);
        let i = (record - 0x10000) / 0x100;
        let (width, height) = if i < 3 { (320, 180) } else { (160, 90) };
        Ok(NativeBinding::Image {
            owner: "fixture",
            role: ImageRole::Sampled,
            format: [
                vk::Format::R32_UINT,
                vk::Format::R16_UINT,
                vk::Format::R16_UINT,
                vk::Format::R32_UINT,
                vk::Format::R8_UINT,
            ][i],
            usage: vk::ImageUsageFlags::STORAGE,
            image: vk::Image::from_raw(backing as u64),
            view: vk::ImageView::from_raw(record as u64),
            extent: vk::Extent3D {
                width,
                height,
                depth: 1,
            },
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1),
            dimensions: (1, 1),
            clear: None,
            lease: Arc::new(()),
        })
    }

    #[test]
    fn dispatch_selects_the_material_mip_and_keeps_storage_order() -> Result<()> {
        let mut m = fixture()?;
        assert_eq!(resolve(&m, plane)?.groups, [160, 90, 1]);
        m.put_u8(0x10312, 2)?;
        let outputs = resolve(&m, |root, record| {
            let mut n = plane(root, record)?;
            if root >= 0x20300 {
                if let NativeBinding::Image {
                    range, dimensions, ..
                } = &mut n
                {
                    range.base_mip_level = 1;
                    dimensions.0 = 2;
                }
            }
            Ok(n)
        })?;
        assert_eq!(outputs.groups, [80, 45, 1]);
        for (i, n) in outputs.bindings.iter().enumerate() {
            let NativeBinding::Image { view, .. } = n else {
                panic!("missing image")
            };
            assert_eq!(view.as_raw(), 0x10040 + i as u64 * 0x100);
        }
        Ok(())
    }

    #[test]
    fn mismatches_are_reported_with_independent_resolved_outputs() -> Result<()> {
        let mut m = fixture()?;
        m.put_u64(0x10048, 0x20100)?;
        m.put_u64(m.global(OUTPUTS[1].1), 0)?;
        m.put_u32(0x20338, (89 << 16) | 160)?;
        let err = resolve(&m, plane).unwrap_err().to_string();
        for part in [
            "0B9AAB38",
            "differs from primary",
            "0B9AAB48",
            "0B9AABB0",
            "0B9AABD8",
            "incompatible with dispatch",
            "fixture",
        ] {
            assert!(err.contains(part), "{err}");
        }
        Ok(())
    }

    #[test]
    fn rejects_alias_wrong_format_and_mismatched_store_extents() -> Result<()> {
        let err = resolve(&fixture()?, |root, record| {
            let mut n = plane(root, record)?;
            if let NativeBinding::Image {
                image,
                format,
                extent,
                ..
            } = &mut n
            {
                match root {
                    0x20100 => *image = vk::Image::from_raw(0x20000),
                    0x20200 => extent.width -= 1,
                    0x20400 => *format = vk::Format::R8_UNORM,
                    _ => {}
                }
            }
            Ok(n)
        })
        .unwrap_err()
        .to_string();
        for part in ["aliases", "extent", "R8_UINT"] {
            assert!(err.contains(part), "{err}");
        }
        Ok(())
    }
}
