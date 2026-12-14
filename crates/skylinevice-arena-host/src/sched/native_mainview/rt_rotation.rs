//! Rotation selection for tagged RT placements at 063F6C19..063F6CFD.
use super::field;
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result};

const TABLE: u32 = 0x0e63_ef60;
const CONTROLLER: u32 = 0x0e63_efc8;
const FRAME: u32 = 0x0e7c_53bc;
const WORKER_FRAME: u32 = 0x0e7c_53c8;

pub(super) fn selected(m: &dyn TitleMemory, object: usize, tls: usize) -> Result<bool> {
    let handle = m.u32_at(field(object, 0xe4, 4)?)?;
    let slot = usize::from(handle as u16);
    if handle == 0 || slot > 0x4ff {
        return Ok(false);
    }
    let row = field(m.global(TABLE), 0xb8 + slot * 0xb0, 0xb0)?;
    if m.u32_at(row + 0xa0)? != handle || m.u8_at(row + 0xab)? & 1 == 0 {
        return Ok(false);
    }
    let controller = controller(m)?;
    if controller == 0 {
        // 064038A9 preserves the row's enable bit in r8b.
        return Ok(true);
    }
    let lane = lane(m, controller, tls)?;
    let mask = m.u16_at(row + 0xa6)?;
    let pattern = u16::from(m.u8_at(row + 0xa9)?);
    Ok(mask & (pattern << (4 * lane)) != 0)
}

fn controller(m: &dyn TitleMemory) -> Result<usize> {
    Ok(m.u64_at(field(m.global(CONTROLLER), 0, 8)?)? as usize)
}

/// 063F457B..45F0 and 02604626..4695 select the same lane as RT placements.
/// 063F5C51..76 applies the frame override before 063F45F0 reads the view.
pub(crate) fn current_rotation_view(m: &dyn TitleMemory, tls: usize) -> Result<(usize, usize)> {
    let controller = controller(m)?;
    let lane = lane(m, controller, tls)?;
    let object = m.u64_at(field(controller, lane * 8, 8)?)? as usize;
    let record = m.u64_at(field(object, 0x28, 8)?)? as usize;
    Ok((object, record))
}

fn lane(m: &dyn TitleMemory, controller: usize, tls: usize) -> Result<usize> {
    let flags = m.u32_at(field(controller, 0x18, 4)?)?;
    let worker = tls.checked_sub(0xf0).context("RT rotation TLS underflow")?;
    let source = if m.u8_at(field(worker, 0, 1)?)? & 6 != 0 {
        m.u64_at(field(m.global(WORKER_FRAME), 0, 8)?)? as usize
    } else {
        m.global(FRAME)
    };
    let mut frame = m.u32_at(field(source, 0, 4)?)?;
    let lanes = if flags & 2 != 0 { 3 } else { 2 };
    if flags & 1 != 0 {
        // 063F86AC..063F86D9 compares the upper word before adding
        // the lane offset to the lower word with 32-bit wraparound.
        let pair = m.u64_at(field(controller, 0x20, 8)?)?;
        let ahead = (pair >> 32) as u32 > frame;
        frame = (pair as u32).wrapping_add(if ahead { lanes - 1 } else { 0 });
    }
    Ok((frame % lanes) as usize)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const OBJECT: usize = 0x10000;
    const CONTROL: usize = 0x20000;
    const TLS: usize = 0x30000;
    const HANDLE: u32 = 0x1234_04ff;

    fn fixture() -> Result<(FakeMemory, usize)> {
        let mut m = FakeMemory::default();
        let row = m.g(TABLE) + 0xb8 + 0x4ff * 0xb0;
        m.put_u32(OBJECT + 0xe4, HANDLE)?;
        m.put_u32(row + 0xa0, HANDLE)?;
        m.put_u8(row + 0xab, 1)?;
        m.put_u64(m.g(CONTROLLER), CONTROL as u64)?;
        m.put_u8(TLS - 0xf0, 0)?;
        m.put_u8(row + 0xa9, 0x80)?;
        m.write(row + 0xa6, &0x8000u16.to_le_bytes())?;
        Ok((m, row))
    }

    #[test]
    fn rotation_view_tracks_frame_source_and_override() -> Result<()> {
        let (mut m, _) = fixture()?;
        m.put_u32(CONTROL + 0x18, 2)?;
        m.put_u32(m.g(FRAME), 5)?;
        m.put_u64(CONTROL + 16, 0x50000)?;
        m.put_u64(0x50028, 0x51000)?;
        assert_eq!(current_rotation_view(&m, TLS)?, (0x50000, 0x51000));
        m.put_u8(TLS - 0xf0, 4)?;
        m.put_u64(m.g(WORKER_FRAME), 0x40000)?;
        m.put_u32(0x40000, 4)?;
        m.put_u64(CONTROL + 8, 0x60000)?;
        assert_eq!(current_rotation_view(&m, TLS)?, (0x60000, 0));
        m.put_u32(CONTROL + 0x18, 3)?;
        m.put_u64(CONTROL + 0x20, (5 << 32) | 1)?;
        m.put_u64(CONTROL, 0x70000)?;
        assert_eq!(current_rotation_view(&m, TLS)?, (0x70000, 0));
        Ok(())
    }

    #[test]
    fn rotation_view_requires_controller_and_lane_object() -> Result<()> {
        let (mut m, _) = fixture()?;
        assert!(current_rotation_view(&m, TLS).is_err());
        m.put_u64(m.g(CONTROLLER), 0)?;
        assert!(current_rotation_view(&m, TLS).is_err());
        Ok(())
    }

    #[test]
    fn stale_or_disabled_rows_never_select_and_null_controller_keeps_enable() -> Result<()> {
        let (mut m, row) = fixture()?;
        for handle in [0, 0x500, HANDLE ^ 0x10000] {
            m.put_u32(OBJECT + 0xe4, handle)?;
            assert!(!selected(&m, OBJECT, 0)?);
        }
        m.put_u32(OBJECT + 0xe4, HANDLE)?;
        m.put_u64(m.g(CONTROLLER), 0)?;
        m.put_u8(row + 0xab, 2)?;
        assert!(!selected(&m, OBJECT, 0)?);
        m.put_u8(row + 0xab, 3)?;
        assert!(selected(&m, OBJECT, 0)?);
        Ok(())
    }

    #[test]
    fn worker_frame_and_lane_count_control_the_shift() -> Result<()> {
        let (mut m, _) = fixture()?;
        m.put_u32(m.g(FRAME), 5)?;
        m.put_u32(CONTROL + 0x18, 0)?;
        assert!(!selected(&m, OBJECT, TLS)?);
        m.put_u32(CONTROL + 0x18, 2)?;
        assert!(selected(&m, OBJECT, TLS)?);
        assert!(selected(&m, OBJECT, 0).is_err());
        m.put_u64(m.g(WORKER_FRAME), 0x40000)?;
        m.put_u32(0x40000, 4)?;
        for bits in [2, 4, 6] {
            m.put_u8(TLS - 0xf0, bits)?;
            assert!(!selected(&m, OBJECT, TLS)?);
        }
        Ok(())
    }

    #[test]
    fn override_advances_only_when_ahead_and_wraps_before_modulo() -> Result<()> {
        let (mut m, row) = fixture()?;
        m.put_u32(CONTROL + 0x18, 3)?;
        m.put_u32(m.g(FRAME), 7)?;
        m.put_u32(CONTROL + 0x20, 0)?;
        m.put_u32(CONTROL + 0x24, 7)?;
        assert!(!selected(&m, OBJECT, TLS)?);
        m.put_u32(CONTROL + 0x24, 8)?;
        assert!(selected(&m, OBJECT, TLS)?);
        m.put_u32(CONTROL + 0x20, u32::MAX)?;
        m.write(row + 0xa6, &0x0800u16.to_le_bytes())?;
        assert!(selected(&m, OBJECT, TLS)?);
        Ok(())
    }
}
