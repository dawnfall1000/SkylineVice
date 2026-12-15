//! 041FE140/041FE3FB allocate the full and reduced R8_UNORM masks.
//! The full image lives only in range 78. The reduced image survives to 85.
use super::{
    tile_planes,
    tile_vertex_masks::{Mask, mask},
    water_placement,
};
use crate::{
    native_geometry::title_mem::TitleMemory, sched::row252_placement::ViewRole,
    startup_reader_chokes::NativeBinding,
};
use anyhow::{Context, Result, bail, ensure};
use std::sync::Arc;
use sv_vkcore::vk_formats::engine_format_to_vk;

// Primary wrapper, writable view.
const FULL: (u32, u32) = (0x0B9A_ABF0, 0x0B9A_ABF8);
const REDUCED: (u32, u32) = (0x0B9A_AC00, 0x0B9A_AC08);

#[derive(Debug)]
pub(super) struct Views {
    pub(super) full_write: NativeBinding,
    pub(super) full_read: NativeBinding,
    pub(super) reduced_write: NativeBinding,
    pub(super) full_groups: [u32; 3],
    pub(super) reduced_groups: [u32; 3],
}

type Lookup<'a> = dyn Fn(usize, usize, ViewRole, u32) -> Result<NativeBinding> + 'a;

fn checked(item: &NativeBinding, storage: bool) -> Result<Mask> {
    let expected = engine_format_to_vk(0x3d, 0).context("auxiliary mask format")?;
    mask(item, storage, expected.format)
}

#[derive(Debug)]
struct Writer {
    binding: NativeBinding,
    mask: Mask,
    backing: usize,
    groups: [u32; 3],
}

// 036B4064 and 036B43A8 bind storage records. The group counts for
// 036B4234 and 036B4578 come from the corresponding primary wrappers.
fn writer(
    m: &dyn TitleMemory,
    (primary, storage): (u32, u32),
    lookup: &Lookup<'_>,
) -> Result<Writer> {
    let (backing, mip, groups) = tile_planes::dispatch_for(m, primary)?;
    let (record, root) = tile_planes::wrapper(m, storage)?;
    ensure!(
        backing == root,
        "primary {backing:#x} differs from storage {root:#x}"
    );
    let binding = lookup(backing, record, ViewRole::Storage, 78)?;
    let mask = checked(&binding, true)?;
    let extent = [mask.extent.width, mask.extent.height].map(|n| (n >> mip).max(1));
    ensure!(
        mask.mip == mip && extent == groups,
        "storage {mask:?} differs from dispatch mip {mip} groups {groups:?}"
    );
    Ok(Writer {
        binding,
        mask,
        backing,
        groups: [groups[0], groups[1], 1],
    })
}

// 036B430B and 036B63F1 read the backing's +28 sampled record.
fn reader(
    m: &dyn TitleMemory,
    primary: u32,
    pass: u32,
    lookup: &Lookup<'_>,
) -> Result<(usize, NativeBinding)> {
    let (_, backing) = tile_planes::wrapper(m, primary)?;
    let view = m.u64_at(
        backing
            .checked_add(0x28)
            .context("auxiliary mask view overflow")?,
    )? as usize;
    ensure!(view != 0, "missing sampled view on {backing:#x}");
    Ok((backing, lookup(backing, view, ViewRole::Sampled, pass)?))
}

fn match_reader(written: &Mask, read: &NativeBinding) -> Result<()> {
    let sampled = checked(read, false)?;
    ensure!(
        written == &sampled,
        "auxiliary mask {written:?} differs from sampled {sampled:?}"
    );
    Ok(())
}

pub(super) fn acquire(image: usize, m: &dyn TitleMemory) -> Result<Views> {
    resolve(m, &|root, record, role, pass| {
        water_placement::placed_binding(image, root, record, role, pass)
    })
}

fn resolve(m: &dyn TitleMemory, lookup: &Lookup<'_>) -> Result<Views> {
    let full = writer(m, FULL, lookup);
    let read = reader(m, FULL.0, 78, lookup);
    let reduced = writer(m, REDUCED, lookup);
    let (full, (root, full_read), reduced) = match (full, read, reduced) {
        (Ok(a), Ok(b), Ok(c)) => (a, b, c),
        (a, b, c) => bail!("auxiliary mask B9AABF8={a:?} B9AABF0={b:?} B9AAC08={c:?}"),
    };
    ensure!(root == full.backing, "full auxiliary mask backing changed");
    match_reader(&full.mask, &full_read)?;
    ensure!(
        full.backing != reduced.backing && full.mask.image != reduced.mask.image,
        "full and reduced auxiliary masks alias"
    );
    let [x, y, _] = full.groups;
    ensure!(
        reduced.groups == [x.div_ceil(8), y.div_ceil(8), 1],
        "auxiliary mask groups {:?} incompatible with reduced {:?}",
        full.groups,
        reduced.groups
    );
    Ok(Views {
        full_write: full.binding,
        full_read,
        reduced_write: reduced.binding,
        full_groups: full.groups,
        reduced_groups: reduced.groups,
    })
}

pub(super) fn sampled(
    image: usize,
    m: &dyn TitleMemory,
    written: &NativeBinding,
) -> Result<NativeBinding> {
    reduced_reader(m, written, &|root, record, role, pass| {
        water_placement::placed_binding(image, root, record, role, pass)
    })
}

fn reduced_reader(
    m: &dyn TitleMemory,
    written: &NativeBinding,
    lookup: &Lookup<'_>,
) -> Result<NativeBinding> {
    let (root, mut read) = reader(m, REDUCED.0, 80, lookup)?;
    let (_, backing) = tile_planes::wrapper(m, REDUCED.1)?;
    ensure!(root == backing, "reduced auxiliary mask backing changed");
    match_reader(&checked(written, true)?, &read)?;
    // Keep the recorded writer alive alongside the later sampled view.
    if let (NativeBinding::Image { lease: r, .. }, NativeBinding::Image { lease: w, .. }) =
        (&mut read, written)
    {
        *r = Arc::new((r.clone(), w.clone()));
    }
    Ok(read)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{native_geometry::title_mem::FakeMemory, startup_reader_chokes::ImageRole};
    use ash::vk::{self, Handle};

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        for ((primary, storage), root, size) in [
            (FULL, 0x20000, (180 << 16) | 320),
            (REDUCED, 0x20100, (12 << 16) | 20),
        ] {
            for (cell, offset) in [(primary, 0x40), (storage, 0x60)] {
                m.put_u64(m.g(cell), (root + offset) as u64)?;
                m.put_u64(root + offset + 8, root as u64)?;
            }
            m.put_u64(root + 0x28, (root + 0x80) as u64)?;
            m.put_u32(root + 0x38, size)?;
        }
        m.put_u8(0x20052, 2)?; // Full dispatch selects mip 1, 160 by 90.
        Ok(m)
    }

    fn view(root: usize, record: usize, role: ViewRole, pass: u32) -> Result<NativeBinding> {
        let reduced = root == 0x20100;
        let sampled = role == ViewRole::Sampled;
        assert_eq!(pass, if reduced && sampled { 80 } else { 78 });
        assert_eq!(record, root + if sampled { 0x80 } else { 0x60 });
        let (width, height, mip) = if reduced { (20, 12, 0) } else { (320, 180, 1) };
        Ok(NativeBinding::Image {
            owner: "fixture",
            role: ImageRole::Sampled,
            image: vk::Image::from_raw(root as u64),
            view: vk::ImageView::from_raw(record as u64),
            usage: if sampled {
                vk::ImageUsageFlags::SAMPLED
            } else {
                vk::ImageUsageFlags::STORAGE
            },
            format: vk::Format::R8_UNORM,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .base_mip_level(mip)
                .level_count(1)
                .layer_count(1),
            extent: vk::Extent3D {
                width,
                height,
                depth: 1,
            },
            dimensions: (2, 1),
            clear: None,
            lease: Arc::new(()),
        })
    }

    #[test]
    fn selected_mip_rounds_up_and_reduced_writer_survives_the_draw() -> Result<()> {
        let m = fixture()?;
        let v = resolve(&m, &view)?;
        assert_eq!(v.full_groups, [160, 90, 1]);
        assert_eq!(v.reduced_groups, [20, 12, 1]);
        assert_eq!(checked(&v.full_write, true)?, checked(&v.full_read, false)?);
        let NativeBinding::Image { lease, .. } = &v.reduced_write else {
            unreachable!()
        };
        let writer = Arc::downgrade(lease);
        let read = reduced_reader(&m, &v.reduced_write, &view)?;
        drop(v);
        assert!(writer.upgrade().is_some());
        drop(read);
        assert!(writer.upgrade().is_none());
        Ok(())
    }

    #[test]
    fn rejects_alias_wrong_format_wrong_mip_and_wrong_reduction() -> Result<()> {
        let mut m = fixture()?;
        for change in 0..4 {
            let result = resolve(&m, &|root, record, role, pass| {
                let mut n = view(root, record, role, pass)?;
                if let NativeBinding::Image {
                    image,
                    format,
                    range,
                    ..
                } = &mut n
                {
                    match (change, record) {
                        (0, 0x20160) => *image = vk::Image::from_raw(0x20000),
                        (1, 0x20060) => *format = vk::Format::R8_UINT,
                        (2, 0x20080) | (3, 0x20060) => range.base_mip_level = 0,
                        _ => {}
                    }
                }
                Ok(n)
            });
            assert!(result.is_err(), "change {change}");
        }
        m.put_u32(0x20138, (11 << 16) | 20)?;
        let bad = resolve(&m, &|root, record, role, pass| {
            let mut n = view(root, record, role, pass)?;
            if root == 0x20100 {
                if let NativeBinding::Image { extent, .. } = &mut n {
                    extent.height = 11;
                }
            }
            Ok(n)
        })
        .unwrap_err()
        .to_string();
        assert!(bad.contains("incompatible with reduced"), "{bad}");
        Ok(())
    }

    #[test]
    fn rejects_a_replaced_reduced_image_and_collects_missing_records() -> Result<()> {
        let mut m = fixture()?;
        let v = resolve(&m, &view)?;
        assert!(
            reduced_reader(&m, &v.reduced_write, &|root, record, role, pass| {
                let mut n = view(root, record, role, pass)?;
                if let NativeBinding::Image { image, .. } = &mut n {
                    *image = vk::Image::from_raw(77);
                }
                Ok(n)
            })
            .is_err()
        );
        m.put_u64(0x20028, 0)?;
        m.put_u64(0x20168, 0x20000)?;
        let err = resolve(&m, &view).unwrap_err().to_string();
        for part in ["missing sampled view", "differs from storage", "fixture"] {
            assert!(err.contains(part), "{err}");
        }
        Ok(())
    }
}
