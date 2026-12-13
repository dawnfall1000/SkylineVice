//! Engine inputs to the active water depth branch, 06512FDB..06513034,
//! 065145DC and 06513265..065136F2.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

const TARGET: u32 = 0x0BF6_9CC0;
const DIVISORS: u32 = 0x0BF6_9970;
const VIEWS: u32 = 0x0BF6_9980;
const VIEW_BYTES: usize = 0x70;

#[derive(Clone, Copy, Debug)]
pub(super) struct Target {
    pub(super) wrapper: usize,
    pub(super) texture: usize,
    pub(super) mip: u16,
    pub(super) extent: [u16; 2],
    pub(super) state: u8,
    pub(super) tile_extent: [i32; 2],
}

// CVTTPS2DQ yields the indefinite integer on invalid conversion. The upper
// bound is exclusive because i32::MAX rounds up to 2^31 as f32.
fn truncate(value: f32) -> i32 {
    if (-2147483648.0..2147483648.0).contains(&value) {
        value as i32
    } else {
        i32::MIN
    }
}

pub(super) fn target(m: &dyn TitleMemory) -> Result<Target> {
    let wrapper = m.global_ptr(TARGET)?;
    ensure!(
        wrapper != 0 && wrapper.checked_add(0x14).is_some(),
        "invalid water depth wrapper {wrapper:#x}"
    );
    let texture = m.u64_at(wrapper + 8)? as usize;
    ensure!(
        texture != 0 && texture.checked_add(0x42).is_some(),
        "invalid water depth texture {texture:#x}"
    );
    let mip = (m.u16_at(wrapper + 0x12)? >> 1) & 15;
    let extent = [
        (m.u16_at(texture + 0x38)? >> mip).max(1),
        (m.u16_at(texture + 0x3A)? >> mip).max(1),
    ];
    let state = m.u8_at(texture + 0x41)?;
    let mut tile_extent = [0; 2];
    for i in 0..2 {
        let divisor = m.u32_at(m.global(DIVISORS) + 4 * i)? as i32;
        tile_extent[i] = truncate(f32::from(extent[i]) / divisor as f32);
    }
    Ok(Target {
        wrapper,
        texture,
        mip,
        extent,
        state,
        tile_extent,
    })
}

#[derive(Clone, Copy, Debug)]
pub(super) struct View {
    pub(super) origin: [f32; 4],
    pub(super) min: [f32; 4],
    pub(super) max: [f32; 4],
    pub(super) flag: u8,
    pub(super) scene: usize,
    pub(super) token: u64,
}

pub(super) fn view(m: &dyn TitleMemory, index: u32) -> Result<View> {
    let offset = (index as usize)
        .checked_mul(VIEW_BYTES)
        .context("water depth view offset overflow")?;
    let r = m
        .global(VIEWS)
        .checked_add(offset)
        .context("water depth view address overflow")?;
    r.checked_add(0x50)
        .context("water depth view span overflow")?;
    let vector = |offset: usize| -> Result<[f32; 4]> {
        let mut bytes = [0u8; 16];
        m.read(r + offset, &mut bytes)?;
        Ok(std::array::from_fn(|i| {
            let j = 4 * i;
            f32::from_le_bytes([bytes[j], bytes[j + 1], bytes[j + 2], bytes[j + 3]])
        }))
    };
    Ok(View {
        origin: vector(0)?,
        min: vector(0x10)?,
        max: vector(0x20)?,
        flag: m.u8_at(r + 0x30)?,
        scene: m.u64_at(r + 0x38)? as usize,
        token: m.u64_at(r + 0x48)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn target_masks_mip_clamps_axes_and_divides_by_signed_dwords() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u64(m.g(TARGET), 0x20000)?;
        m.put_u64(0x20008, 0x30000)?;
        m.write(0x20012, &0xFFE5u16.to_le_bytes())?;
        m.put_u32(0x30038, 403 | (219 << 16))?;
        m.put_u32(0x30040, 0xAABB_81DD)?;
        m.put_u32(m.g(DIVISORS), 3)?;
        m.put_u32(m.g(DIVISORS) + 4, (-5i32) as u32)?;
        let target_view = target(&m)?;
        assert_eq!(
            (target_view.wrapper, target_view.texture),
            (0x20000, 0x30000)
        );
        assert_eq!((target_view.mip, target_view.state), (2, 0x81));
        assert_eq!(target_view.extent, [100, 54]);
        assert_eq!(target_view.tile_extent, [33, -10]);
        m.write(0x20012, &0xFFFFu16.to_le_bytes())?;
        m.put_u32(m.g(DIVISORS), 0)?;
        let tiny = target(&m)?;
        assert_eq!(tiny.mip, 15);
        assert_eq!(tiny.extent, [1, 1]);
        assert_eq!(tiny.tile_extent, [i32::MIN, 0]);
        Ok(())
    }

    #[test]
    fn invalid_float_conversion_returns_indefinite_integer() {
        for value in [
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NAN,
            2147483648.0,
            -2147483904.0,
        ] {
            assert_eq!(truncate(value), i32::MIN);
        }
        assert_eq!(truncate(2147483520.0), 2147483520);
    }

    #[test]
    fn selected_view_preserves_all_vector_components_and_full_pointer_and_token() -> Result<()> {
        let mut m = FakeMemory::default();
        let r = m.g(VIEWS) + 3 * 0x70;
        m.write(r, &[0xFF; 0x70])?;
        for i in 0..12 {
            m.put_f32(r + 4 * i, i as f32 - 3.5)?;
        }
        m.put_u8(r + 0x30, 0x82)?;
        m.put_u64(r + 0x38, 0x1234_5678_9ABC)?;
        m.put_u64(r + 0x48, 0xFEDC_BA98_7654_3210)?;
        let selected = view(&m, 3)?;
        assert_eq!(selected.origin, [-3.5, -2.5, -1.5, -0.5]);
        assert_eq!(selected.min, [0.5, 1.5, 2.5, 3.5]);
        assert_eq!(selected.max, [4.5, 5.5, 6.5, 7.5]);
        assert_eq!(selected.flag, 0x82);
        assert_eq!(selected.scene, 0x1234_5678_9ABC);
        assert_eq!(selected.token, 0xFEDC_BA98_7654_3210);
        Ok(())
    }
}
