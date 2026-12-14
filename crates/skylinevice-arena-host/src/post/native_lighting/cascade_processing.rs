//! MV-08, 0644AFF0. Processing and async classification have separate gates.
use super::title::{Addr, TitleRead, scene_flags_va};
use anyhow::{Context, Result};

const PROCESSING_SCALE: u32 = 0x0D79_AF38;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Selection {
    pub(super) processing: bool,
    pub(super) early: bool,
    pub(super) late: bool,
}

pub(super) fn select(
    t: &dyn TitleRead,
    parity: u32,
    flags: u32,
    owner: u64,
    async_byte: u8,
) -> Result<Selection> {
    // 0644B025..0644B060 (r13b). The unsigned comparison accepts 7 through 12.
    let processing = t.f32(Addr::Global(PROCESSING_SCALE))? > 0.0
        && (7..=12).contains(&t.u32(Addr::Global(scene_flags_va(parity).wrapping_add(0xf0)))?)
        && flags & 2 != 0;
    let asynchronous = owner != 0 && async_byte == 1;
    // 0644B36F tests equality to one, 0644C431 tests equality to zero.
    // When processing is off, 0644C42F goes straight to the late call.
    let order = if asynchronous && processing {
        Some(t.u8(Addr::Ptr(
            owner.checked_add(0x122).context("classifier order")?,
        ))?)
    } else {
        None
    };
    Ok(Selection {
        processing,
        early: order == Some(1),
        late: asynchronous && (!processing || order == Some(0)),
    })
}

#[cfg(test)]
mod tests {
    use super::super::title::fake::FakeTitle;
    use super::*;

    #[test]
    fn opposite_scene_range_and_ordered_positive_scale() -> Result<()> {
        let mut t = FakeTitle::default();
        let mode = Addr::Global(scene_flags_va(1) + 0xf0);
        t.put_f32(Addr::Global(PROCESSING_SCALE), 1.0);
        for n in [0, 6, 7, 12, 13, u32::MAX] {
            t.put_u32(mode, n);
            assert_eq!(select(&t, 1, 2, 0, 1)?.processing, matches!(n, 7 | 12));
        }
        t.put_u32(mode, 8);
        assert!(!select(&t, 0, 2, 0, 1)?.processing);
        assert!(!select(&t, 1, 1, 0, 1)?.processing);
        for scale in [f32::NAN, -1.0, 0.0] {
            t.put_f32(Addr::Global(PROCESSING_SCALE), scale);
            assert!(!select(&t, 1, 2, 0, 1)?.processing);
        }
        Ok(())
    }

    #[test]
    fn async_order_is_read_only_on_the_processing_path() -> Result<()> {
        let mut t = FakeTitle::default();
        let owner = 0x10000;
        let off = select(&t, 0, 2, owner, 1)?;
        assert!(!off.processing && !off.early && off.late);
        t.put_f32(Addr::Global(PROCESSING_SCALE), 1.0);
        t.put_u32(Addr::Global(scene_flags_va(0) + 0xf0), 9);
        for (ptr, byte) in [(0, 1), (owner, 0), (owner, 2)] {
            let s = select(&t, 0, 2, ptr, byte)?;
            assert!(s.processing && !s.early && !s.late);
        }
        assert!(select(&t, 0, 2, owner, 1).is_err());
        for order in [0, 1, 2, 255] {
            t.put_u8(Addr::Ptr(owner + 0x122), order);
            let s = select(&t, 0, 2, owner, 1)?;
            assert_eq!((s.early, s.late), (order == 1, order == 0));
        }
        Ok(())
    }
}
