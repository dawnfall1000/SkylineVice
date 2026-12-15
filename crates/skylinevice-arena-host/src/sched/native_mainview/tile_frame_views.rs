//! MV-08 CS2705 inherited USER0 sampled records. City35 matched both
//! records through the wrapper's backing and its primary sampled view.
use super::{tile_planes, water_placement};
use crate::{
    native_geometry::title_mem::TitleMemory,
    sched::row252_placement::ViewRole,
    startup_reader_chokes::{ImageRole, NativeBinding},
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use sv_prim::startup_prim_keyedtarget::{sampled_frame_color, sampled_wrapper};
use sv_vkcore::vk_formats::engine_format_to_vk;

const FRAME: u32 = 0x0D6F_ABC0;
const GRID: u32 = 0x0D6F_F300;
const GRID_SEMANTIC: u32 = 0x0C03_6AA6;

pub(super) fn acquire(
    m: &dyn TitleMemory,
    image: usize,
    at: u32,
    record: usize,
) -> Result<NativeBinding> {
    resolve(
        m,
        at,
        record,
        |wrapper, backing| {
            if at == 0x640 {
                sampled_frame_color(image, backing, wrapper, record, 0)
            } else {
                sampled_wrapper(image, backing, wrapper, record)
            }
        },
        |backing| water_placement::placed_binding(image, backing, record, ViewRole::Sampled, 70),
    )
    .with_context(|| format!("CS2705 USER0+{at:#x} sampled record {record:#x}"))
}

fn resolve(
    m: &dyn TitleMemory,
    at: u32,
    record: usize,
    keyed: impl FnOnce(usize, usize) -> Result<Option<NativeBinding>>,
    placed: impl FnOnce(usize) -> Result<NativeBinding>,
) -> Result<NativeBinding> {
    let (cell, code) = match at {
        0x640 => (FRAME, 0x1d),
        0x920 => {
            // Same class-zero publication as water_rdp::prefix.
            let id = m.u16_at(m.global(GRID_SEMANTIC))?;
            ensure!(
                id >> 2 == 169,
                "C036AA6 semantic {id:#x} does not select B169"
            );
            (GRID, 0x10)
        }
        _ => bail!("unknown frame view offset {at:#x}"),
    };
    let (wrapper, backing) = tile_planes::wrapper(m, cell)?;
    let sampled = m.u64_at(backing.checked_add(0x28).context("frame view overflow")?)? as usize;
    ensure!(
        record != 0 && record == sampled,
        "wrapper [{cell:08X}] sampled {sampled:#x}, inherited {record:#x}"
    );
    let binding = match keyed(wrapper, backing)? {
        Some(binding) => binding,
        None => placed(backing)?,
    };
    let expected = engine_format_to_vk(code, 0)
        .context("unknown frame view format")?
        .format;
    ensure!(
        matches!(&binding, NativeBinding::Image {
            role: ImageRole::Sampled, format, usage, range, ..
        } if *format == expected
            && usage.contains(vk::ImageUsageFlags::SAMPLED)
            && range.aspect_mask == vk::ImageAspectFlags::COLOR
            && range.layer_count == 1 && range.level_count > 0),
        "expected sampled {expected:?} for [{cell:08X}], got {binding:?}"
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
        m.write(m.g(GRID_SEMANTIC), &(169u16 * 4 + 1).to_le_bytes())?;
        for (cell, wrapper, backing) in [(FRAME, 0x1000, 0x2000), (GRID, 0x3000, 0x4000)] {
            m.put_u64(m.g(cell), wrapper as u64)?;
            m.put_u64(wrapper + 8, backing as u64)?;
            m.put_u64(backing + 0x28, (backing + 0x60) as u64)?;
        }
        Ok(m)
    }

    fn sampled(format: vk::Format) -> NativeBinding {
        NativeBinding::Image {
            owner: "fixture",
            role: ImageRole::Sampled,
            image: vk::Image::from_raw(1),
            view: vk::ImageView::from_raw(2),
            format,
            usage: vk::ImageUsageFlags::SAMPLED,
            extent: vk::Extent3D {
                width: 80,
                height: 45,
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
    fn keyed_first_and_placed_only_when_unowned() -> Result<()> {
        let m = fixture()?;
        resolve(
            &m,
            0x640,
            0x2060,
            |w, b| {
                assert_eq!((w, b), (0x1000, 0x2000));
                Ok(Some(sampled(vk::Format::R8G8B8A8_SRGB)))
            },
            |_| panic!("already keyed"),
        )?;
        resolve(
            &m,
            0x920,
            0x4060,
            |w, b| {
                assert_eq!((w, b), (0x3000, 0x4000));
                Ok(None)
            },
            |b| {
                assert_eq!(b, 0x4000);
                Ok(sampled(vk::Format::R32G32_SFLOAT))
            },
        )?;
        assert!(
            resolve(
                &m,
                0x920,
                0x4060,
                |_, _| bail!("expired"),
                |_| panic!("expired owner")
            )
            .is_err()
        );
        assert!(
            resolve(
                &m,
                0x920,
                0x4060,
                |_, _| Ok(None),
                |_| Ok(sampled(vk::Format::R32_UINT))
            )
            .is_err()
        );
        Ok(())
    }

    #[test]
    fn rejects_stale_publications_before_lookup() -> Result<()> {
        let mut m = fixture()?;
        let reject = |m: &FakeMemory, at, record| {
            assert!(
                resolve(
                    m,
                    at,
                    record,
                    |_, _| panic!("unexpected lookup"),
                    |_| panic!("unexpected placement")
                )
                .is_err()
            );
        };
        reject(&m, 0x640, 0x4060);
        reject(&m, 0x920, 0x2060);
        reject(&m, 0x8e0, 0x2060);
        m.write(m.g(GRID_SEMANTIC), &(170u16 * 4).to_le_bytes())?;
        reject(&m, 0x920, 0x4060);
        m.put_u64(0x2028, 0)?;
        reject(&m, 0x640, 0);
        Ok(())
    }
}
