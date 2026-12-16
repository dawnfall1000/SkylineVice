//! Composite pass selection at 03849819..038499B0 and the inputs to 0384AD23.

use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

const TABLE: u32 = 0x09E1_ED40;
const CONFIG: u32 = 0x0B3D_1540;
const PASSES: [i32; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 8, 9, 10, 11, 10, 11];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Selection {
    pub(super) flags: u8,
    pub(super) relative: u32,
    pub(super) config: usize,
    pub(super) offset: [f32; 2],
    pub(super) scale: [f32; 2],
}

fn selector(masked: u8, strength: f32, mode: u8, extra: bool) -> Result<(u8, i32)> {
    // 038498CE..03849903: the ordered comparison contributes zero for NaN.
    // Keep the entire mode byte through the shift so invalid indices cannot wrap.
    let flags = usize::from(masked)
        | (usize::from(mode | u8::from(strength > 0.0)) << 1)
        | (usize::from(extra) << 3);
    let &pass = PASSES
        .get(flags)
        .with_context(|| format!("composite selector {flags:#x} outside 09E1ED40"))?;
    Ok((flags as u8, pass))
}

pub(super) fn select(
    mem: &dyn TitleMemory,
    view: usize,
    masked: u8,
    extra: bool,
) -> Result<Selection> {
    ensure!(view != 0, "missing composite view");
    let at = |offset| {
        view.checked_add(offset)
            .context("composite view address overflow")
    };
    let (flags, expected) = selector(
        masked,
        mem.f32_at(at(0x264)?)?,
        mem.u8_at(at(0x1B8C)?)?,
        extra,
    )?;
    let pass = mem.u32_at(mem.global(TABLE + 4 * u32::from(flags)))? as i32;
    ensure!(
        pass == expected,
        "composite selector {flags:#x} maps to {pass}, expected {expected}"
    );
    let relative = pass as u32;
    // 0384ACED..0384AD23 passes the selected config (including null) and
    // pointers to two contiguous float pairs from the current view.
    Ok(Selection {
        flags,
        relative,
        config: mem.global_ptr(CONFIG + 16 * relative)?,
        offset: [mem.f32_at(at(0x3F4)?)?, mem.f32_at(at(0x3F8)?)?],
        scale: [mem.f32_at(at(0x3FC)?)?, mem.f32_at(at(0x400)?)?],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const VIEW: usize = 0x20000;

    #[test]
    fn all_flags_choose_the_mounted_row_and_keep_view_pairs() -> Result<()> {
        let mut m = FakeMemory::default();
        for (i, value) in [-0.5, 0.25, 1.5, 2.0].into_iter().enumerate() {
            m.put_f32(VIEW + 0x3F4 + 4 * i, value)?;
        }
        for flags in 0u8..16 {
            let relative = if flags < 8 {
                flags
            } else {
                8 + ((flags & 4) >> 1) + (flags & 1)
            };
            let relative = u32::from(relative);
            m.put_u32(m.g(TABLE + 4 * u32::from(flags)), relative)?;
            let config = 0x110000000 + u64::from(relative);
            m.put_u64(m.g(CONFIG + 16 * relative), config)?;
            m.put_u8(VIEW + 0x1B8C, (flags >> 1) & 3)?;
            let s = select(&m, VIEW, flags & 1, flags & 8 != 0)?;
            assert_eq!(
                s,
                Selection {
                    flags,
                    relative,
                    config: config as usize,
                    offset: [-0.5, 0.25],
                    scale: [1.5, 2.0],
                }
            );
        }
        Ok(())
    }

    #[test]
    fn ordered_strength_sets_bit_one_and_null_config_survives() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u32(m.g(TABLE + 8), 2)?;
        for strength in [f32::NAN, -1.0, -0.0, 0.0, 0.25] {
            m.put_f32(VIEW + 0x264, strength)?;
            let s = select(&m, VIEW, 0, false)?;
            assert_eq!(s.flags, if strength == 0.25 { 2 } else { 0 });
            assert_eq!(s.config, 0);
        }
        assert_eq!(selector(1, f32::NAN, 2, true)?, (13, 11));
        assert_eq!(selector(1, 0.25, 2, true)?, (15, 11));
        Ok(())
    }

    #[test]
    fn malformed_indices_and_changed_signed_rows_are_rejected() -> Result<()> {
        let mut m = FakeMemory::default();
        assert!(select(&m, 0, 0, false).is_err());
        assert!(select(&m, usize::MAX, 0, false).is_err());
        assert!(select(&m, VIEW, 16, false).is_err());
        assert!(selector(0, 0.0, 0x80, false).is_err());
        for wrong in [u32::MAX, 1, 12] {
            m.put_u32(m.g(TABLE), wrong)?;
            assert!(select(&m, VIEW, 0, false).is_err());
        }
        Ok(())
    }
}
