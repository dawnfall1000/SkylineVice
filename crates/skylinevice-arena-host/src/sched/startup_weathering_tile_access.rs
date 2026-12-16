//! 062FDC60..062FDE20 declares and publishes the tile flags, then the
//! sampled weathering texture. The declaration gate does not gate the slots.
use crate::native_geometry::{
    resource_access_entry::{Declaration, title_declaration},
    title_mem::TitleMemory,
};
use anyhow::{Context, Result, ensure};
use sv_prim::bind_tables::SlotClass;

const FLAGS: u32 = 0x0B3F_53A8;
const FLAGS_ID: u32 = 0x0B3F_53B0;
const TEXTURE: u32 = 0x0B3F_5410;
const SAMPLE_ID: u32 = 0x0B3F_4F7E;
const CAPACITY: u32 = 0x0E7B_BC50;
const WHOLE: u64 = 0xFFFF_FFFF_FFFF;

fn pointer(mem: &impl TitleMemory, object: usize, offset: usize) -> Result<usize> {
    ensure!(object != 0, "missing weathering object for pointer +{offset:#x}");
    object
        .checked_add(offset + 7)
        .context("weathering pointer overflow")?;
    Ok(mem.u64_at(object + offset)? as usize)
}

fn context(ctx: usize) -> Result<()> {
    ensure!(ctx != 0, "weathering tile access needs a render context");
    ctx.checked_add(0x1218c)
        .context("weathering context overflow")?;
    Ok(())
}

fn access(
    mem: &mut impl TitleMemory,
    ctx: usize,
    view: usize,
    lane: u8,
    kind: u32,
    declare: &mut impl FnMut(Declaration) -> Result<()>,
) -> Result<()> {
    let backing = pointer(mem, view, 8)?;
    if backing == 0 {
        // Only the flags path has a stock null-backing branch at 062FDC84.
        ensure!(lane == 1, "missing weathering sampled backing");
        return Ok(());
    }
    backing
        .checked_add(0x13)
        .context("weathering backing overflow")?;
    if mem.u16_at(backing + 0x12)?.wrapping_sub(1) >= mem.u16_at(mem.global(CAPACITY))? {
        return Ok(());
    }
    context(ctx)?;
    mem.put_u8(ctx + 0x12124, 1)?;
    let packed = if lane == 1 || mem.u16_at(backing + 0x10)? & 0x1f80 == 0x980 {
        view.checked_add(0x17)
            .context("weathering view range overflow")?;
        let mut bytes = [0; 8];
        mem.read(view + 0x12, &mut bytes[..6])?;
        u64::from_le_bytes(bytes)
    } else {
        WHOLE
    };
    if let Some(d) = title_declaration(mem, ctx, lane, backing, packed, kind)? {
        declare(d)?;
    }
    Ok(())
}

fn bind(
    mem: &mut impl TitleMemory,
    ctx: usize,
    class: SlotClass,
    semantic: u32,
    view: usize,
) -> Result<Option<usize>> {
    let id = mem.u16_at(mem.global(semantic))?;
    if id == 0 {
        return Ok(None);
    }
    let slot = usize::from(id >> 2);
    ensure!(
        slot < class.slots(),
        "weathering slot {slot} outside {class:?}"
    );
    context(ctx)?;
    let cell = ctx + class.title_offset() + 8 * slot;
    if mem.u64_at(cell)? == view as u64 {
        return Ok(None);
    }
    mem.put_u64(cell, view as u64)?;
    mem.or_u64(ctx + 0x20, class.dirty_bit(id))?;
    Ok(Some(slot))
}

pub(super) fn publish(
    mem: &mut impl TitleMemory,
    ctx: usize,
    mut declare: impl FnMut(Declaration) -> Result<()>,
    mut release: impl FnMut(usize, usize) -> Result<()>,
) -> Result<()> {
    let flags = mem.global_ptr(FLAGS)?;
    access(mem, ctx, flags, 1, 0x85, &mut declare)?;
    bind(mem, ctx, SlotClass::C12, FLAGS_ID, flags)?;
    let sample = pointer(mem, mem.global_ptr(TEXTURE)?, 0x28)?;
    access(mem, ctx, sample, 0, 0x83, &mut declare)?;
    if let Some(slot) = bind(mem, ctx, SlotClass::C0, SAMPLE_ID, sample)? {
        release(ctx, slot)?;
        mem.write(ctx + 0x6200 + 2 * slot, &[0; 2])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const CTX: usize = 0x20000;
    const WRITE: usize = 0x50000;
    const READ: usize = 0x51000;
    const ROOT: usize = 0x60000;
    const TEX: usize = 0x61000;
    const PENDING: usize = CTX + 0x6200 + 2 * 5;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u8(CTX + 0x1218c, 1)?;
        m.put_u64(CTX + 0x20, 0x1000)?;
        m.put_u64(m.g(FLAGS), WRITE as u64)?;
        m.put_u64(m.g(TEXTURE), TEX as u64)?;
        m.put_u64(TEX + 0x28, READ as u64)?;
        m.put_u64(WRITE + 8, ROOT as u64)?;
        m.put_u64(READ + 8, TEX as u64)?;
        m.put_u64(WRITE + 0x12, 0xabcd_1234_5678_9abc)?;
        m.put_u64(READ + 0x12, 0xbeef_0123_4567_89ab)?;
        m.write(m.g(CAPACITY), &2u16.to_le_bytes())?;
        m.write(ROOT + 0x12, &1u16.to_le_bytes())?;
        m.write(TEX + 0x12, &2u16.to_le_bytes())?;
        m.write(m.g(FLAGS_ID), &((3u16 << 2) | 2).to_le_bytes())?;
        m.write(m.g(SAMPLE_ID), &((5u16 << 2) | 1).to_le_bytes())?;
        m.write(PENDING, &37u16.to_le_bytes())?;
        Ok(m)
    }

    #[test]
    fn declares_in_order_and_releases_only_changed_sample() -> Result<()> {
        let mut m = fixture()?;
        let mut ds = Vec::new();
        let mut releases = Vec::new();
        publish(
            &mut m,
            CTX,
            |d| {
                ds.push(d);
                Ok(())
            },
            |c, s| {
                releases.push((c, s));
                Ok(())
            },
        )?;
        assert_eq!(
            ds,
            [
                Declaration {
                    lane: 1,
                    a2: 1,
                    record: ROOT,
                    packed: 0x1234_5678_9abc,
                    kind: 0x85
                },
                Declaration {
                    lane: 0,
                    a2: 0,
                    record: TEX,
                    packed: WHOLE,
                    kind: 0x83
                },
            ]
        );
        assert_eq!(m.u8_at(CTX + 0x12124)?, 1);
        assert_eq!(m.u64_at(CTX + 0x39c0 + 24)?, WRITE as u64);
        assert_eq!(m.u64_at(CTX + 0x40 + 40)?, READ as u64);
        assert_eq!(m.u64_at(CTX + 0x20)?, 0x1042);
        assert_eq!(releases, [(CTX, 5)]);
        assert_eq!(m.u16_at(PENDING)?, 0);
        m.put_u64(CTX + 0x20, 0)?;
        m.write(TEX + 0x10, &0xe9ffu16.to_le_bytes())?;
        ds.clear();
        publish(
            &mut m,
            CTX,
            |d| {
                ds.push(d);
                Ok(())
            },
            |_, _| unreachable!(),
        )?;
        assert_eq!(ds[1].packed, 0x0123_4567_89ab);
        assert_eq!(m.u64_at(CTX + 0x20)?, 0);
        Ok(())
    }

    #[test]
    fn context_is_needed_only_for_live_declarations_or_slots() -> Result<()> {
        let mut m = fixture()?;
        m.write(ROOT + 0x12, &[0; 2])?;
        m.write(TEX + 0x12, &3u16.to_le_bytes())?;
        m.write(m.g(FLAGS_ID), &[0; 2])?;
        m.write(m.g(SAMPLE_ID), &[0; 2])?;
        publish(&mut m, 0, |_| unreachable!(), |_, _| unreachable!())?;
        m.write(TEX + 0x12, &1u16.to_le_bytes())?;
        assert!(publish(&mut m, 0, |_| unreachable!(), |_, _| unreachable!()).is_err());
        m.put_u8(CTX + 0x1218c, 0)?;
        publish(&mut m, CTX, |_| unreachable!(), |_, _| unreachable!())?;
        assert_eq!(m.u8_at(CTX + 0x12124)?, 1);
        Ok(())
    }

    #[test]
    fn failure_preserves_prior_publications_and_pending_length() -> Result<()> {
        let mut m = fixture()?;
        assert!(
            publish(
                &mut m,
                CTX,
                |d| {
                    ensure!(d.lane == 1, "read declaration failed");
                    Ok(())
                },
                |_, _| unreachable!()
            )
            .is_err()
        );
        assert_eq!(m.u64_at(CTX + 0x20)?, 0x1040);
        assert_eq!(m.u64_at(CTX + 0x40 + 40)?, 0);
        assert!(
            publish(
                &mut m,
                CTX,
                |_| Ok(()),
                |_, _| anyhow::bail!("release failed")
            )
            .is_err()
        );
        assert_eq!(m.u64_at(CTX + 0x20)?, 0x1042);
        assert_eq!(m.u16_at(PENDING)?, 37);
        Ok(())
    }

    #[test]
    fn missing_required_view_never_publishes_a_null_sample() -> Result<()> {
        for cell in [fixture()?.g(FLAGS), fixture()?.g(TEXTURE), TEX + 0x28, READ + 8] {
            let mut m = fixture()?;
            m.put_u64(cell, 0)?;
            assert!(publish(&mut m, CTX, |_| Ok(()), |_, _| unreachable!()).is_err());
            assert_eq!(m.u16_at(PENDING)?, 37);
        }
        Ok(())
    }

    #[test]
    fn rejects_first_slot_past_each_native_table() -> Result<()> {
        for (cell, class) in [(FLAGS_ID, SlotClass::C12), (SAMPLE_ID, SlotClass::C0)] {
            let mut m = fixture()?;
            m.write(m.g(CAPACITY), &[0; 2])?;
            m.write(m.g(cell), &((class.slots() as u16) << 2).to_le_bytes())?;
            assert!(publish(&mut m, CTX, |_| unreachable!(), |_, _| unreachable!()).is_err());
        }
        Ok(())
    }
}
