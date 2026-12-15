//! MV-08, 036A7729..036A7AA6. CS2706 samples the two full tile maps and
//! publishes reduced maps. The dispatch reads a separate view of output 0.
use super::water_placement;
use crate::{
    native_geometry::title_mem::TitleMemory, sched::row252_placement::ViewRole,
    startup_reader_chokes::NativeBinding,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use sv_vkcore::vk_formats::engine_format_to_vk;

const CELLS: [u32; 4] = [0x0BF6_DFC0, 0x0B9A_ABD0, 0x0B9A_ABC0, 0x0B9A_ABE8];
const DISPATCH: u32 = 0x0B9A_ABB8;
const SHADOW: u32 = 0x0BE8_5BE8;

#[derive(Debug)]
pub(crate) struct Planes {
    /// Sampled B9AAA4C/50, then writable B9AAAB2/B6. Each binding retains
    /// the placed view and the version of the backing it was created against.
    pub(crate) bindings: [NativeBinding; 4],
    pub(crate) groups: [u32; 3],
}

pub(crate) fn acquire(m: &dyn TitleMemory, image: usize) -> Result<Planes> {
    resolve(m, |backing, record, role| {
        water_placement::placed_binding(image, backing, record, role, 70)
    })
}

pub(super) fn wrapper(m: &dyn TitleMemory, cell: u32) -> Result<(usize, usize)> {
    let record = m.global_ptr(cell)?;
    ensure!(record != 0, "missing wrapper");
    let backing = m.u64_at(record.checked_add(8).context("wrapper overflow")?)? as usize;
    ensure!(backing != 0, "missing backing for {record:#x}");
    Ok((record, backing))
}

fn sampled_wrapper(m: &dyn TitleMemory, cell: u32) -> Result<(usize, usize)> {
    let (_, backing) = wrapper(m, cell)?;
    let view = m.u64_at(backing.checked_add(0x28).context("sampled view overflow")?)? as usize;
    ensure!(view != 0, "missing sampled view on {backing:#x}");
    Ok((view, backing))
}

/// 00931D6B..7D and 0092A337 follow BE85BE8 through wrapper+8 to the
/// backing's +28 sampled record. D21DC24E writes the same row 252 backing
/// through a storage view. Placement alone does not establish that write.
pub(crate) fn shadow_sample(
    m: &dyn TitleMemory,
    image: usize,
    pass: u32,
) -> Result<(usize, NativeBinding)> {
    ensure!(matches!(pass, 71 | 78 | 80), "unsupported BE85BE8 shadow sample pass {pass}");
    let (record, backing) = sampled_wrapper(m, SHADOW).context("BE85BE8 shadow sample")?;
    let binding = water_placement::placed_binding(image, backing, record, ViewRole::Sampled, pass)?;
    Ok((backing, binding))
}

fn level(size: [u32; 2], mip: u32) -> [u32; 2] {
    size.map(|n| (n >> mip).max(1))
}

pub(super) fn dispatch(m: &dyn TitleMemory) -> Result<(usize, u32, [u32; 2])> {
    dispatch_for(m, DISPATCH)
}

pub(super) fn dispatch_for(m: &dyn TitleMemory, cell: u32) -> Result<(usize, u32, [u32; 2])> {
    let (record, backing) = wrapper(m, cell)?;
    let flags = m.u8_at(record.checked_add(0x12).context("dispatch view overflow")?)?;
    let mip = u32::from((flags >> 1) & 15);
    let size = m.u32_at(
        backing
            .checked_add(0x38)
            .context("dispatch backing overflow")?,
    )?;
    Ok((backing, mip, level([size & 0xffff, size >> 16], mip)))
}

fn resolve(
    m: &dyn TitleMemory,
    lookup: impl Fn(usize, usize, ViewRole) -> Result<NativeBinding>,
) -> Result<Planes> {
    let mut failures = Vec::new();
    let dispatch = dispatch(m)
        .map_err(|e| failures.push(format!("[{DISPATCH:08X}] {e:#}")))
        .ok();
    let mut slots = [None, None, None, None];
    let mut images = [vk::Image::null(); 4];
    let mut sizes = [None; 4];
    for (i, cell) in CELLS.into_iter().enumerate() {
        let result = (|| -> Result<NativeBinding> {
            // 036A7743/47 and 036A7799/9D chase the primary to its
            // sampled view. The storage arms at 036A786F/78A9 use the cell directly.
            let ((record, backing), role) = if i < 2 {
                (sampled_wrapper(m, cell)?, ViewRole::Sampled)
            } else {
                (wrapper(m, cell)?, ViewRole::Storage)
            };
            let binding = lookup(backing, record, role)?;
            let NativeBinding::Image {
                image,
                view,
                extent,
                format,
                range,
                ..
            } = &binding
            else {
                bail!("expected an image");
            };
            let expected = engine_format_to_vk([0x2a, 0x3e][i % 2], 0).context("tile format")?;
            ensure!(
                *image != vk::Image::null()
                    && *view != vk::ImageView::null()
                    && *format == expected.format
                    && range.base_mip_level < 32
                    && extent.width != 0
                    && extent.height != 0
                    && (i < 2 || range.level_count == 1),
                "expected {:?} plane, got {binding:?}",
                expected.format
            );
            if let Some(other) = images[..i].iter().position(|v| v == image) {
                bail!("image {image:?} aliases [{:08X}]", CELLS[other]);
            }
            images[i] = *image;
            let size = level([extent.width, extent.height], range.base_mip_level);
            sizes[i] = Some(size);
            if let Some((root, mip, groups)) = dispatch {
                if i == 2 {
                    ensure!(
                        root == backing && mip == range.base_mip_level,
                        "storage root {backing:#x} mip {} differs from dispatch {root:#x} mip {mip}",
                        range.base_mip_level
                    );
                }
                let reduced = if i < 2 {
                    size.map(|n| n.div_ceil(8))
                } else {
                    size
                };
                ensure!(
                    reduced == groups,
                    "extent {size:?} incompatible with dispatch {groups:?}"
                );
            }
            Ok(binding)
        })();
        match result {
            Ok(binding) => slots[i] = Some(binding),
            Err(e) => failures.push(format!("[{cell:08X}] {e:#}")),
        }
    }
    for (a, b) in [(0, 1), (2, 3)] {
        if let (Some(left), Some(right)) = (sizes[a], sizes[b]) {
            if left != right {
                failures.push(format!(
                    "extent mismatch [{:08X}] {left:?} [{:08X}] {right:?}",
                    CELLS[a], CELLS[b]
                ));
            }
        }
    }
    ensure!(
        failures.is_empty(),
        "CS2706 tile planes {}. Dispatch {dispatch:?}, resolved {slots:?}",
        failures.join("; ")
    );
    let (_, _, [x, y]) = dispatch.context("missing CS2706 dispatch")?;
    Ok(Planes {
        bindings: slots.map(|v| v.expect("all four planes validated")),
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
        for (i, cell) in CELLS.into_iter().chain([DISPATCH]).enumerate() {
            let record = 0x10000 + 0x100 * i;
            let root = 0x20000 + 0x100 * if i == 4 { 2 } else { i };
            m.put_u64(m.global(cell), record as u64)?;
            m.put_u64(record + 8, root as u64)?;
            if i < 2 {
                m.put_u64(root + 0x28, (record + 0x40) as u64)?;
            }
        }
        m.put_u32(0x20238, (12 << 16) | 20)?;
        Ok(m)
    }

    fn plane(backing: usize, record: usize, role: ViewRole) -> Result<NativeBinding> {
        let i = (record - 0x10000) / 0x100;
        let (width, height, usage) = if i < 2 {
            assert_eq!(role, ViewRole::Sampled);
            assert_eq!(record & 0xff, 0x40);
            (160, 90, vk::ImageUsageFlags::SAMPLED)
        } else {
            assert_eq!(role, ViewRole::Storage);
            (20, 12, vk::ImageUsageFlags::STORAGE)
        };
        Ok(NativeBinding::Image {
            owner: "fixture",
            role: ImageRole::Sampled,
            format: [vk::Format::R32_UINT, vk::Format::R8_UINT][i % 2],
            usage,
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
    fn shadow_uses_the_backing_sampled_record() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u64(m.global(SHADOW), 0x10000)?;
        m.put_u64(0x10008, 0x20000)?;
        m.put_u64(0x10028, 0xDEAD)?;
        m.put_u64(0x20028, 0x30000)?;
        assert_eq!(sampled_wrapper(&m, SHADOW)?, (0x30000, 0x20000));
        assert!(shadow_sample(&m, 0, 79).unwrap_err().to_string().contains("pass 79"));
        m.put_u64(0x20028, 0)?;
        for pass in [78, 80] {
            let err = shadow_sample(&m, 0, pass).unwrap_err();
            assert!(format!("{err:#}").contains("missing sampled view"));
        }
        Ok(())
    }

    #[test]
    fn reference_and_selected_mip_use_rounded_groups() -> Result<()> {
        let mut m = fixture()?;
        assert_eq!(resolve(&m, plane)?.groups, [20, 12, 1]);
        m.put_u8(0x10412, 0xe3)?;
        m.put_u32(0x20238, (24 << 16) | 40)?;
        let selected = resolve(&m, |root, record, role| {
            let mut n = plane(root, record, role)?;
            if root == 0x20200 {
                if let NativeBinding::Image {
                    extent,
                    range,
                    dimensions,
                    ..
                } = &mut n
                {
                    extent.width = 40;
                    extent.height = 24;
                    range.base_mip_level = 1;
                    dimensions.0 = 2;
                }
            }
            Ok(n)
        })?;
        assert_eq!(selected.groups, [20, 12, 1]);
        m.put_u8(0x10412, 30)?;
        assert_eq!(dispatch(&m)?.2, [1, 1]);
        Ok(())
    }

    #[test]
    fn collects_independent_failures_alongside_resolved_planes() -> Result<()> {
        let mut m = fixture()?;
        m.put_u64(m.global(CELLS[0]), 0)?;
        m.put_u64(0x10408, 0x20300)?;
        let err = resolve(&m, |root, record, role| {
            let mut n = plane(root, record, role)?;
            if root == 0x20300 {
                if let NativeBinding::Image { format, .. } = &mut n {
                    *format = vk::Format::R8_UNORM;
                }
            }
            Ok(n)
        })
        .unwrap_err()
        .to_string();
        for part in [
            "0BF6DFC0",
            "0B9AABC0",
            "0B9AABE8",
            "differs from dispatch",
            "resolved",
            "fixture",
        ] {
            assert!(err.contains(part), "{err}");
        }
        Ok(())
    }

    #[test]
    fn rejects_read_write_alias_and_mismatched_input_even_in_same_group() -> Result<()> {
        let mut m = fixture()?;
        m.put_u64(0x10308, 0x20100)?;
        let err = resolve(&m, |root, record, role| {
            let mut n = plane(root, record, role)?;
            if record == 0x10140 {
                if let NativeBinding::Image { extent, .. } = &mut n {
                    extent.width -= 1;
                }
            }
            Ok(n)
        })
        .unwrap_err()
        .to_string();
        assert!(
            err.contains("aliases") && err.contains("extent mismatch"),
            "{err}"
        );
        Ok(())
    }
}
