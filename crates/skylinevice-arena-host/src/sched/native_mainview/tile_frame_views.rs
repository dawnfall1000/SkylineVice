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
const GBUFFER2: u32 = 0x0D6F_ABD0;
const GBUFFER2_SEMANTIC: u32 = 0x0C03_69C6;
const TRANSPARENT_BLACK: u32 = 0x0E77_D1F8;

/// USER0+8E0, semantic 8FDE7540. Only called for an empty inherited B11.
pub(super) fn gbuffer2(m: &dyn TitleMemory, image: usize, slot: u32) -> Result<NativeBinding> {
    let (wrapper, backing, record) = gbuffer2_source(m, slot)?;
    let binding = if wrapper != 0 {
        sampled_wrapper(image, backing, wrapper, record)?
            .with_context(|| format!("unowned GBuffer2 wrapper {wrapper:#x} view {record:#x}"))?
    } else if let Some(binding) = crate::startup_reader_chokes::resolve_binding(image, record)? {
        binding
    } else {
        let token = m.u64_at(record.checked_add(0x18).context("default view overflow")?)? as usize;
        crate::native_geometry::dictionary_image(
            Some(backing),
            record,
            token,
            vk::ImageViewType::TYPE_2D,
        )?
    };
    ensure!(
        matches!(&binding, NativeBinding::Image {
            role: ImageRole::Sampled, usage, range, ..
        } if usage.contains(vk::ImageUsageFlags::SAMPLED)
            && range.aspect_mask == vk::ImageAspectFlags::COLOR
            && range.layer_count == 1 && range.level_count > 0),
        "invalid GBuffer2 sampled image {binding:?}"
    );
    Ok(binding)
}

fn gbuffer2_source(m: &dyn TitleMemory, slot: u32) -> Result<(usize, usize, usize)> {
    let id = m.u16_at(m.global(GBUFFER2_SEMANTIC))?;
    ensure!(
        id != 0 && u32::from(id >> 2) == slot,
        "GBuffer2 semantic {id:#x} does not select B{slot}"
    );
    // BindIndexedFrameTexture (0092A540), index 2. Only a null wrapper
    // selects transparent black. A live wrapper with no backing is an error.
    let (wrapper, backing) = if m.global_ptr(GBUFFER2)? == 0 {
        (0, m.global_ptr(TRANSPARENT_BLACK)?)
    } else {
        tile_planes::wrapper(m, GBUFFER2)?
    };
    ensure!(backing != 0, "missing GBuffer2 default texture");
    let record = m.u64_at(
        backing
            .checked_add(0x28)
            .context("GBuffer2 view overflow")?,
    )? as usize;
    ensure!(
        record != 0,
        "missing GBuffer2 sampled record on {backing:#x}"
    );
    Ok((wrapper, backing, record))
}

pub(super) fn acquire(
    m: &dyn TitleMemory,
    image: usize,
    at: u32,
    record: usize,
) -> Result<NativeBinding> {
    acquire_at(m, image, at, record, 70)
}

pub(super) fn acquire_at(
    m: &dyn TitleMemory,
    image: usize,
    at: u32,
    record: usize,
    pass: u32,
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
        |backing| water_placement::placed_binding(image, backing, record, ViewRole::Sampled, pass),
    )
    .with_context(|| format!("range {pass} tiled sample +{at:#x} record {record:#x}"))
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
    fn gbuffer2_checks_semantic_and_only_defaults_for_absent_wrapper() -> Result<()> {
        let mut m = FakeMemory::default();
        m.write(m.g(GBUFFER2_SEMANTIC), &(11u16 * 4 + 1).to_le_bytes())?;
        m.put_u64(m.g(TRANSPARENT_BLACK), 0x8000)?;
        m.put_u64(0x8028, 0x8060)?;
        assert_eq!(gbuffer2_source(&m, 11)?, (0, 0x8000, 0x8060));
        m.put_u64(m.g(GBUFFER2), 0x5000)?;
        assert!(gbuffer2_source(&m, 11).is_err());
        m.put_u64(0x5008, 0x6000)?;
        assert!(gbuffer2_source(&m, 11).is_err());
        m.put_u64(0x6028, 0x6060)?;
        assert_eq!(gbuffer2_source(&m, 11)?, (0x5000, 0x6000, 0x6060));
        assert!(gbuffer2_source(&m, 10).is_err());
        Ok(())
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
