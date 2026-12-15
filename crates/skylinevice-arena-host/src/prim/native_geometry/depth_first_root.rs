//! A146 (6E8725E4), A147 (291C28EC) and A148 (9280A9BF) use distinct rotating roots.
//! Follow 012097AB..0120981A and 01209C35 on the calling worker without
//! reading unrelated post shells or caching a child across phase boundaries.
use crate::native_geometry::title_mem::{self, PE_BIAS, TitleMemory, tls};
use crate::startup_post_default_roots::PostDefaultRoot;
use crate::startup_reader_draws::BufferSlice;
use anyhow::{Context, Result, ensure};
use sv_prim::startup_prim_misc;

const FIRST: u32 = 0x0C03_6980;
const SECOND: u32 = 0x0C03_6988;
const THIRD: u32 = 0x0C03_6990;
const DIRECT: u32 = 0x0E7C_53BC;
const SECONDARY: u32 = 0x0E7C_53C0;
const INDIRECT: u32 = 0x0E7C_53C8;

fn selected(
    mem: &dyn TitleMemory,
    tls_base: usize,
    root: PostDefaultRoot,
) -> Result<(usize, usize)> {
    let (slot, semantic) = match root {
        PostDefaultRoot::First => (FIRST, "A146"),
        PostDefaultRoot::Second => (SECOND, "A147"),
        PostDefaultRoot::Third => (THIRD, "A148"),
    };
    let shell = mem.global_ptr(slot)?;
    ensure!(shell != 0, "{semantic} rotating shell absent");
    let flags = mem.u32_at(
        shell
            .checked_add(0x18)
            .context("rotating root shell overflow")?,
    )?;
    ensure!(
        flags & 2 == 0,
        "{semantic} needs two lanes, shell flags {flags:#x}"
    );
    let thread = mem.u8_at(
        tls_base
            .checked_sub(tls::THREAD_FLAGS)
            .context("invalid worker TLS")?,
    )?;
    let cell = if thread & 6 == 0 {
        mem.global(DIRECT)
    } else {
        let ptr = mem.global_ptr(INDIRECT)?;
        ensure!(
            ptr == mem.global(DIRECT) || ptr == mem.global(SECONDARY),
            "unverified {semantic} serial cell {ptr:#x}"
        );
        ptr
    };
    let serial = mem.u32_at(cell)?;
    let rotation = if flags & 1 != 0 {
        let stamp = mem.u64_at(
            shell
                .checked_add(0x20)
                .context("rotating root stamp overflow")?,
        )?;
        (stamp as u32).wrapping_add(u32::from((stamp >> 32) as u32 > serial))
    } else {
        serial
    };
    let lane = (rotation & 1) as usize;
    let child = mem.u64_at(shell + 8 * lane)? as usize;
    ensure!(
        child != 0,
        "{semantic} child absent at lane {lane}, serial {serial}"
    );
    let aux = mem.u64_at(
        child
            .checked_add(0x28)
            .context("rotating root child overflow")?,
    )? as usize;
    ensure!(aux != 0, "{semantic} child {child:#x} has no primary alias");
    Ok((child, aux))
}

pub(crate) fn acquire(mem: &dyn TitleMemory) -> Result<BufferSlice> {
    acquire_root(mem, PostDefaultRoot::First).context("A146 first rotating root")
}

pub(in crate::native_geometry) fn acquire_second(mem: &dyn TitleMemory) -> Result<BufferSlice> {
    acquire_root(mem, PostDefaultRoot::Second).context("A147 second rotating root")
}

pub(crate) fn acquire_third(mem: &dyn TitleMemory) -> Result<BufferSlice> {
    acquire_root(mem, PostDefaultRoot::Third).context("A148 third rotating root")
}

fn acquire_root(mem: &dyn TitleMemory, root: PostDefaultRoot) -> Result<BufferSlice> {
    let (image, end) = sv_core::startup_core_win32::title_image().context("missing title image")?;
    ensure!(
        image.checked_add(PE_BIAS) == Some(mem.global(0))
            && mem
                .global(INDIRECT)
                .checked_add(8)
                .is_some_and(|p| p <= end),
        "serial and shell do not belong to the live image"
    );
    let (child, aux) = selected(
        mem,
        title_mem::guest_tls().context("missing worker TLS")?,
        root,
    )?;
    let layout = root.layout();
    let range = layout.byte_len() as u64;
    let lease = startup_prim_misc::with_owner(image, |owner| {
        let generation = owner.descriptor(aux)?.generation;
        owner.structured_lane(child, aux, generation, layout.stride, range)
    })?
    .context("rotating root owner retired")?;
    Ok(BufferSlice {
        buffer: lease.handle(),
        offset: 0,
        range,
        lease,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;
    const TLS: usize = 0x20000;
    const SHELL: usize = 0x30000;
    const THREAD: usize = TLS - tls::THREAD_FLAGS;

    fn fixture() -> FakeMemory {
        let mut m = FakeMemory::default();
        m.put_u64(m.g(FIRST), SHELL as u64).unwrap();
        m.put_u32(m.g(DIRECT), 0).unwrap();
        m.put_u32(m.g(SECONDARY), u32::MAX).unwrap();
        for (i, p) in [0x40000usize, 0x50000].into_iter().enumerate() {
            m.put_u64(SHELL + i * 8, p as u64).unwrap();
            m.put_u64(p + 0x28, (p + 0x40) as u64).unwrap();
        }
        m
    }

    #[test]
    fn depth_first_root_serial_selection() {
        let mut m = fixture();
        m.put_u8(THREAD, 0x20).unwrap();
        assert_eq!(
            selected(&m, TLS, PostDefaultRoot::First).unwrap(),
            (0x40000, 0x40040)
        );
        for bit in [2, 4] {
            m.put_u8(THREAD, bit).unwrap();
            m.put_u64(m.g(INDIRECT), m.g(SECONDARY) as u64).unwrap();
            assert_eq!(
                selected(&m, TLS, PostDefaultRoot::First).unwrap(),
                (0x50000, 0x50040)
            );
            m.put_u64(m.g(INDIRECT), m.g(DIRECT) as u64).unwrap();
            assert_eq!(
                selected(&m, TLS, PostDefaultRoot::First).unwrap(),
                (0x40000, 0x40040)
            );
        }
    }

    #[test]
    fn depth_first_root_stamp_wrap_and_bad_flags() {
        let mut m = fixture();
        m.put_u32(SHELL + 0x18, 1).unwrap();
        m.put_u64(SHELL + 0x20, 0x1_ffff_ffff).unwrap();
        assert_eq!(
            selected(&m, TLS, PostDefaultRoot::First).unwrap().0,
            0x40000
        );
        m.put_u32(m.g(DIRECT), 1).unwrap();
        assert_eq!(
            selected(&m, TLS, PostDefaultRoot::First).unwrap().0,
            0x50000
        );
        for flags in [2, 3] {
            m.put_u32(SHELL + 0x18, flags).unwrap();
            assert!(selected(&m, TLS, PostDefaultRoot::First).is_err());
        }
    }

    #[test]
    fn depth_first_root_missing_selection_is_not_lane_zero() {
        let mut m = fixture();
        m.put_u8(THREAD, 6).unwrap();
        for ptr in [0, 0x98760] {
            m.put_u64(m.g(INDIRECT), ptr).unwrap();
            assert!(selected(&m, TLS, PostDefaultRoot::First).is_err());
        }
        m.put_u8(THREAD, 0).unwrap();
        for addr in [0x40028, SHELL, m.g(FIRST)] {
            let mut m = fixture();
            m.put_u64(addr, 0).unwrap();
            assert!(selected(&m, TLS, PostDefaultRoot::First).is_err());
        }
    }

    #[test]
    fn third_root_tracks_worker_serial_and_three_record_layout() -> Result<()> {
        assert_eq!(
            THIRD as usize,
            sv_core::sym!("RetailThirdPostDefaultRootSlot")
        );
        let third = PostDefaultRoot::Third;
        assert_eq!(third.layout().stride, 0xb4);
        assert_eq!(third.layout().byte_len(), 3 * 0xb4);
        let mut m = fixture();
        m.put_u64(m.g(THIRD), 0x90000)?;
        for (i, p) in [0xa0000usize, 0xb0000].into_iter().enumerate() {
            m.put_u64(0x90000 + i * 8, p as u64)?;
            m.put_u64(p + 0x28, (p + 0x40) as u64)?;
        }
        m.put_u64(m.g(INDIRECT), m.g(SECONDARY) as u64)?;
        for flags in [2, 4, 6] {
            m.put_u8(THREAD, flags)?;
            assert_eq!(selected(&m, TLS, third)?, (0xb0000, 0xb0040));
        }
        m.put_u8(THREAD, 0x20)?;
        assert_eq!(selected(&m, TLS, third)?, (0xa0000, 0xa0040));
        m.put_u32(m.g(DIRECT), 3)?;
        assert_eq!(selected(&m, TLS, third)?, (0xb0000, 0xb0040));
        m.put_u64(0xb0028, 0)?;
        assert!(selected(&m, TLS, third).is_err());
        Ok(())
    }

    #[test]
    fn third_root_uses_its_own_shell_and_stamp() -> Result<()> {
        let mut m = fixture();
        m.put_u64(m.g(SECOND), 0x60000)?;
        m.put_u64(0x60000, 0x70000)?;
        m.put_u64(0x70028, 0x70040)?;
        let third = PostDefaultRoot::Third;
        assert!(selected(&m, TLS, third).is_err());
        m.put_u64(m.g(THIRD), 0x90000)?;
        m.put_u32(0x90018, 1)?;
        m.put_u64(0x90020, 1 << 32)?;
        m.put_u64(0x90008, 0xb0000)?;
        m.put_u64(0xb0028, 0xb0040)?;
        assert_eq!(selected(&m, TLS, third)?, (0xb0000, 0xb0040));
        assert_eq!(
            selected(&m, TLS, PostDefaultRoot::First)?,
            (0x40000, 0x40040)
        );
        assert_eq!(
            selected(&m, TLS, PostDefaultRoot::Second)?,
            (0x70000, 0x70040)
        );
        m.put_u64(m.g(FIRST), 0)?;
        m.put_u64(m.g(SECOND), 0)?;
        assert_eq!(selected(&m, TLS, third)?, (0xb0000, 0xb0040));
        Ok(())
    }

    #[test]
    fn second_root_tracks_worker_and_live_shell_independently() -> Result<()> {
        assert_eq!(
            SECOND as usize,
            sv_core::sym!("RetailSecondPostDefaultRootSlot")
        );
        let mut m = fixture();
        let second = PostDefaultRoot::Second;
        let shell = 0x60000;
        assert!(selected(&m, TLS, second).is_err());
        m.put_u64(m.g(SECOND), shell as u64)?;
        for (i, p) in [0x70000usize, 0x80000].into_iter().enumerate() {
            m.put_u64(shell + i * 8, p as u64)?;
            m.put_u64(p + 0x28, (p + 0x40) as u64)?;
        }
        assert_eq!(selected(&m, TLS, second)?, (0x70000, 0x70040));
        m.put_u8(THREAD, 4)?;
        m.put_u64(m.g(INDIRECT), m.g(SECONDARY) as u64)?;
        assert_eq!(selected(&m, TLS, second)?, (0x80000, 0x80040));
        m.put_u32(shell + 0x18, 1)?;
        m.put_u64(shell + 0x20, 2)?;
        assert_eq!(selected(&m, TLS, second)?, (0x70000, 0x70040));
        assert_eq!(
            selected(&m, TLS, PostDefaultRoot::First)?,
            (0x50000, 0x50040)
        );
        m.put_u64(0x70028, 0)?;
        assert!(selected(&m, TLS, second).is_err());
        Ok(())
    }
}
