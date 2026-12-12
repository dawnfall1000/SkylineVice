//! 009331D1..009333AB: depth constants for CA14DCC1, CS619 USER[2]+100h.
//! Only the scalar producer is captured here, without the texture binding.

use crate::native_geometry::title_mem::{ImageMemory, TitleMemory, guest_tls, tls};
use anyhow::{Context, Result, ensure};

const SHELL: u32 = 0x0B9C_7D58;
const SERIAL: u32 = 0x0E7C_53BC;
const SERIAL_PTR: u32 = 0x0E7C_53C8;
const SCHEDULER: u32 = 0x0E6B_6F90;
const PAIRS: u32 = 0x0D6F_F298;
const SCALES: u32 = 0x0D6F_AC00;

pub(super) struct Params {
    pub(super) index: i32,
    pub(super) entry: usize,
    pub(super) words: [u32; 5],
    pub(super) scale: f32,
}

fn slot(flags: u32, serial: u32, stamp: u64) -> usize {
    let count = if flags & 2 != 0 { 3 } else { 2 };
    let selected = if flags & 1 != 0 {
        let late = (stamp >> 32) as u32 > serial;
        (stamp as u32).wrapping_add(if late { count - 1 } else { 0 })
    } else {
        serial
    };
    (selected % count) as usize
}

fn indexed(base: usize, index: i32, stride: isize) -> Result<usize> {
    let delta = (index as isize)
        .checked_mul(stride)
        .context("depth table index overflow")?;
    base.checked_add_signed(delta)
        .context("depth table address overflow")
}

fn read(mem: &dyn TitleMemory, tls_base: usize) -> Result<Params> {
    let flags = mem.u8_at(
        tls_base
            .checked_sub(tls::THREAD_FLAGS)
            .context("missing depth thread flags")?,
    )?;
    let shell = mem.global_ptr(SHELL)?;
    ensure!(shell != 0, "missing depth mip shell");
    let mode = mem.u32_at(shell + 0x18)?;
    let serial_cell = if flags & 6 != 0 {
        mem.global_ptr(SERIAL_PTR)?
    } else {
        mem.global(SERIAL)
    };
    ensure!(serial_cell != 0, "missing depth serial pointer");
    let serial = mem.u32_at(serial_cell)?;
    let stamp = if mode & 1 != 0 {
        mem.u64_at(shell + 0x20)?
    } else {
        0
    };
    let selected = slot(mode, serial, stamp);
    let entry = mem.u64_at(shell + 8 * selected)? as usize;
    ensure!(entry != 0, "missing depth shell entry {selected}");
    let width = u32::from(mem.u16_at(entry + 0x38)?);
    let height = u32::from(mem.u16_at(entry + 0x3a)?);

    // Flag 20h changes only the scheduler index, not the serial source.
    let index_field = if flags & 0x26 != 0 { 0x5c } else { 0x58 };
    let index = mem.u32_at(mem.global(SCHEDULER) + index_field)? as i32;
    let pair = indexed(mem.global(PAIRS), index, 16)?;
    let x = mem.f32_at(pair)?;
    let y = mem.f32_at(pair.checked_add(4).context("depth pair address overflow")?)?;
    let scale = mem.f32_at(indexed(mem.global(SCALES), index, 8)?)?;
    let product = (y * x) * scale;
    Ok(Params {
        index,
        entry,
        words: [width, height, x.to_bits(), y.to_bits(), product.to_bits()],
        scale,
    })
}

pub(super) fn capture() -> Result<Params> {
    read(
        &ImageMemory::live()?,
        guest_tls().context("missing guest TLS for depth parameters")?,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn rotating_slot_uses_unsigned_stamp_and_wrapping_low_word() {
        assert_eq!(slot(0, 5, 0), 1);
        assert_eq!(slot(2, 5, 0), 2);
        let stamp = (7u64 << 32) | 1;
        assert_eq!(slot(1, 7, stamp), 1);
        assert_eq!(slot(1, 6, stamp), 0);
        assert_eq!(slot(3, 6, stamp), 0);
        assert_eq!(slot(3, 0, u64::MAX), 1);
        assert_eq!(slot(3, u32::MAX, u64::MAX), 0);
    }

    #[test]
    fn signed_offsets_are_checked() {
        assert_eq!(indexed(64, -2, 16).unwrap(), 32);
        assert!(indexed(0, -1, 8).is_err());
        assert!(indexed(usize::MAX, 1, 16).is_err());
    }

    #[test]
    fn scheduler_and_serial_flags_select_independently() -> Result<()> {
        const TLS: usize = 0x10000;
        let mut m = FakeMemory::default();
        assert!(read(&m, TLS).is_err());
        m.put_u64(m.g(SHELL), 0x20000)?;
        m.put_u64(0x20000, 0x30000)?;
        m.put_u64(0x20008, 0x40000)?;
        m.put_u32(0x30038, 0xffff_8001)?;
        m.put_u32(0x40038, 0x0456_0123)?;
        m.put_u32(m.g(SERIAL), 0)?;
        m.put_u64(m.g(SERIAL_PTR), 0x50000)?;
        m.put_u32(0x50000, 1)?;
        m.put_u32(m.g(SCHEDULER) + 0x58, 1)?;
        m.put_u32(m.g(SCHEDULER) + 0x5c, (-1i32) as u32)?;
        m.put_f32(m.g(PAIRS) + 16, -1.5)?;
        m.put_f32(m.g(PAIRS) + 20, 2.0)?;
        m.put_f32(m.g(SCALES) + 8, 0.5)?;
        m.put_f32(m.g(PAIRS) - 16, 4.0)?;
        m.put_f32(m.g(PAIRS) - 12, 5.0)?;
        m.put_f32(m.g(SCALES) - 8, 0.25)?;
        let p = read(&m, TLS)?;
        assert_eq!((p.index, p.entry), (1, 0x30000));
        assert_eq!(
            p.words,
            [
                32769,
                65535,
                (-1.5f32).to_bits(),
                2f32.to_bits(),
                (-1.5f32).to_bits()
            ]
        );
        assert_eq!(std::mem::size_of_val(&p.words), 20);
        for flags in [2, 4, 0x20, 0x26] {
            m.put_u8(TLS - tls::THREAD_FLAGS, flags)?;
            let p = read(&m, TLS)?;
            assert_eq!(p.index, -1);
            let extent = if flags == 0x20 {
                [32769, 65535]
            } else {
                [0x123, 0x456]
            };
            assert_eq!(
                p.words,
                [
                    extent[0],
                    extent[1],
                    4f32.to_bits(),
                    5f32.to_bits(),
                    5f32.to_bits()
                ]
            );
        }
        // The intermediate y*x overflows before the final scale. Reassociating
        // either input with the scale first would produce a finite result.
        m.put_f32(m.g(PAIRS) - 16, f32::MAX)?;
        m.put_f32(m.g(PAIRS) - 12, 2.0)?;
        assert_eq!(read(&m, TLS)?.words[4], f32::INFINITY.to_bits());
        m.put_u64(m.g(SERIAL_PTR), 0)?;
        assert!(read(&m, TLS).is_err());
        Ok(())
    }
}
