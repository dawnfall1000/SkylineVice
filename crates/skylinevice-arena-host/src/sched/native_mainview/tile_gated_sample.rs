//! MV-08 CS2705 USER0+3A0, class-zero semantic A60170D6 at 03949CE2..FC.
use crate::{
    native_geometry::title_mem::TitleMemory,
    startup_reader_chokes::{ImageRole, NativeBinding, resolve_binding_with_view_type},
};
use anyhow::{Context, Result, ensure};
use ash::vk;
use sv_prim::bind_tables::Bound;

const SEMANTIC: u32 = 0x0B3D_39E0;
const FLAGS: u32 = 0x0BF5_F4DC;
const MASK: u32 = 0x0BF5_F4DE;
const ACTIVE: u32 = 0x0BF1_A4E0;
const BLACK: u32 = 0x0E76_9EF0;

#[derive(Debug, PartialEq)]
enum Source {
    Scene26(usize),
    Black(usize, usize),
}

fn source(m: &dyn TitleMemory, slot: u16) -> Result<Source> {
    let id = m.u16_at(m.global(SEMANTIC))?;
    ensure!(
        id != 0 && id >> 2 == slot,
        "A60170D6 semantic {id:#x} does not select B{slot}"
    );
    // 00932153..18E, 0092BA83, 0092B2DE and 062CFF10 test shared bits.
    // 04239E1B publishes scene 26. The native primary is an opaque
    // view token. Stock wrapper offsets apply only to the original object.
    if m.u8_at(m.global(FLAGS))? & m.u8_at(m.global(MASK))? != 0 {
        let token = m.global_ptr(ACTIVE)?;
        ensure!(token != 0, "missing scene 26 primary");
        return Ok(Source::Scene26(token));
    }
    let texture = m.global_ptr(BLACK)?;
    ensure!(texture != 0, "missing opaque black texture E769EF0");
    let record = m.u64_at(
        texture
            .checked_add(0x28)
            .context("sampled record overflow")?,
    )? as usize;
    ensure!(
        record != 0,
        "texture {texture:#x} has no sampled view for B{slot}"
    );
    Ok(Source::Black(texture, record))
}

pub(super) fn acquire(m: &dyn TitleMemory, image: usize, slot: u16) -> Result<NativeBinding> {
    let (texture, record) = match source(m, slot)? {
        Source::Scene26(token) => {
            let Bound::NativeSampledImage(get) = super::water_row_resources::scene(26, token)?
            else {
                anyhow::bail!("scene 26 did not supply sampled image");
            };
            return get();
        }
        Source::Black(texture, record) => (texture, record),
    };
    let binding = if let Some((binding, ty)) = resolve_binding_with_view_type(image, record)? {
        ensure!(
            ty.is_none_or(|v| v == vk::ImageViewType::TYPE_2D),
            "unexpected opaque black view {ty:?}"
        );
        binding
    } else {
        let token = m.u64_at(record.checked_add(0x18).context("default view overflow")?)? as usize;
        crate::native_geometry::dictionary_image(
            Some(texture),
            record,
            token,
            vk::ImageViewType::TYPE_2D,
        )?
    };
    ensure!(
        matches!(&binding, NativeBinding::Image {
            role: ImageRole::Sampled, image, view, extent, usage, range, ..
        } if *image != vk::Image::null() && *view != vk::ImageView::null()
            && extent.width != 0 && extent.height != 0 && extent.depth == 1
            && usage.contains(vk::ImageUsageFlags::SAMPLED)
            && range.aspect_mask == vk::ImageAspectFlags::COLOR
            && range.layer_count == 1 && range.level_count > 0),
        "invalid A60170D6 sampled image B{slot} {binding:?}"
    );
    Ok(binding)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.write(m.g(SEMANTIC), &(456u16 * 4 + 1).to_le_bytes())?;
        m.put_u64(m.g(ACTIVE), 0x1000)?;
        // No memory at token+8. A native primary must stay opaque.
        m.put_u64(m.g(BLACK), 0x3000)?;
        m.put_u64(0x3028, 0x3060)?;
        Ok(m)
    }

    #[test]
    fn shared_bits_select_the_native_token_and_disjoint_bits_use_black() -> Result<()> {
        let mut m = fixture()?;
        m.put_u8(m.g(FLAGS), 0x82)?;
        m.put_u8(m.g(MASK), 0x80)?;
        assert_eq!(source(&m, 456)?, Source::Scene26(0x1000));
        m.put_u8(m.g(MASK), 0x01)?;
        assert_eq!(source(&m, 456)?, Source::Black(0x3000, 0x3060));
        assert!(source(&m, 455).is_err());
        m.write(m.g(SEMANTIC), &[0, 0])?;
        assert!(source(&m, 0).is_err());
        Ok(())
    }

    #[test]
    fn never_substitutes_for_a_missing_selected_source() -> Result<()> {
        let mut m = fixture()?;
        m.put_u8(m.g(FLAGS), 1)?;
        m.put_u8(m.g(MASK), 1)?;
        m.put_u64(m.g(ACTIVE), 0)?;
        assert!(source(&m, 456).is_err());
        m.put_u8(m.g(MASK), 0)?;
        m.put_u64(m.g(BLACK), 0)?;
        assert!(source(&m, 456).is_err());
        Ok(())
    }
}
