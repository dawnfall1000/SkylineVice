//! Job 65 A146 (6E8725E4) consumes just the first 039505EC rotating root.
//! Follow 012097AB..0120981A on the calling worker without reading the two
//! unrelated post shells or caching a child across phase boundaries.
use crate::native_geometry::title_mem::{self, PE_BIAS, TitleMemory, tls};
use crate::startup_post_default_roots::PostDefaultRoot;
use crate::startup_reader_draws::BufferSlice;
use anyhow::{Context, Result, ensure};
use sv_prim::startup_prim_misc;

const FIRST: u32 = 0x0C03_6980;
const DIRECT: u32 = 0x0E7C_53BC;
const SECONDARY: u32 = 0x0E7C_53C0;
const INDIRECT: u32 = 0x0E7C_53C8;

fn selected(mem: &dyn TitleMemory, tls_base: usize) -> Result<(usize, usize)> {
    let shell = mem.global_ptr(FIRST)?;
    ensure!(shell != 0, "A146 rotating shell absent");
    let flags = mem.u32_at(shell.checked_add(0x18).context("A146 shell overflow")?)?;
    ensure!(
        flags & 2 == 0,
        "A146 needs two lanes, shell flags {flags:#x}"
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
            "unverified A146 serial cell {ptr:#x}"
        );
        ptr
    };
    let serial = mem.u32_at(cell)?;
    let rotation = if flags & 1 != 0 {
        let stamp = mem.u64_at(shell.checked_add(0x20).context("A146 stamp overflow")?)?;
        (stamp as u32).wrapping_add(u32::from((stamp >> 32) as u32 > serial))
    } else {
        serial
    };
    let lane = (rotation & 1) as usize;
    let child = mem.u64_at(shell + 8 * lane)? as usize;
    ensure!(
        child != 0,
        "A146 child absent at lane {lane}, serial {serial}"
    );
    let aux = mem.u64_at(child.checked_add(0x28).context("A146 child overflow")?)? as usize;
    ensure!(aux != 0, "A146 child {child:#x} has no primary alias");
    Ok((child, aux))
}

pub(in crate::native_geometry) fn acquire(mem: &dyn TitleMemory) -> Result<BufferSlice> {
    let (image, end) =
        sv_core::startup_core_win32::title_image().context("missing A146 title image")?;
    ensure!(
        image.checked_add(PE_BIAS) == Some(mem.global(0))
            && mem
                .global(INDIRECT)
                .checked_add(8)
                .is_some_and(|p| p <= end),
        "A146 serial and shell do not belong to the live image"
    );
    let (child, aux) = selected(
        mem,
        title_mem::guest_tls().context("missing A146 worker TLS")?,
    )?;
    let layout = PostDefaultRoot::First.layout();
    let range = layout.byte_len() as u64;
    let lease = startup_prim_misc::with_owner(image, |owner| {
        let generation = owner.descriptor(aux)?.generation;
        owner.structured_lane(child, aux, generation, layout.stride, range)
    })?
    .context("A146 rotating root owner retired")?;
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
        assert_eq!(selected(&m, TLS).unwrap(), (0x40000, 0x40040));
        for bit in [2, 4] {
            m.put_u8(THREAD, bit).unwrap();
            m.put_u64(m.g(INDIRECT), m.g(SECONDARY) as u64).unwrap();
            assert_eq!(selected(&m, TLS).unwrap(), (0x50000, 0x50040));
            m.put_u64(m.g(INDIRECT), m.g(DIRECT) as u64).unwrap();
            assert_eq!(selected(&m, TLS).unwrap(), (0x40000, 0x40040));
        }
    }

    #[test]
    fn depth_first_root_stamp_wrap_and_bad_flags() {
        let mut m = fixture();
        m.put_u32(SHELL + 0x18, 1).unwrap();
        m.put_u64(SHELL + 0x20, 0x1_ffff_ffff).unwrap();
        assert_eq!(selected(&m, TLS).unwrap().0, 0x40000);
        m.put_u32(m.g(DIRECT), 1).unwrap();
        assert_eq!(selected(&m, TLS).unwrap().0, 0x50000);
        for flags in [2, 3] {
            m.put_u32(SHELL + 0x18, flags).unwrap();
            assert!(selected(&m, TLS).is_err());
        }
    }

    #[test]
    fn depth_first_root_missing_selection_is_not_lane_zero() {
        let mut m = fixture();
        m.put_u8(THREAD, 6).unwrap();
        for ptr in [0, 0x98760] {
            m.put_u64(m.g(INDIRECT), ptr).unwrap();
            assert!(selected(&m, TLS).is_err());
        }
        m.put_u8(THREAD, 0).unwrap();
        for addr in [0x40028, SHELL, m.g(FIRST)] {
            let mut m = fixture();
            m.put_u64(addr, 0).unwrap();
            assert!(selected(&m, TLS).is_err());
        }
    }
}
