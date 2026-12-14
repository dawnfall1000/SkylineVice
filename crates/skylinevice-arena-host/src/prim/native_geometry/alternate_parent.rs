//! Parent transforms for alternate shadow jobs 23..26, clear in the 0638A4B0 mask.
use super::*;
use anyhow::{Context, ensure};

pub(super) fn pair(mem: &dyn TitleMemory, obj: usize, tls: usize) -> Result<[Matrix; 2]> {
    // The byte at +374h is the last parent field read on either path.
    ensure!(
        obj != 0 && obj.checked_add(0x375).is_some(),
        "invalid alternate parent {obj:#x}"
    );
    let slice = tls
        .checked_sub(0x1304)
        .context("alternate parent TLS underflow")?;
    ensure!(slice != 0, "null alternate parent TLS field");

    // 0638B319..344 selects the first matrix without decoding packed scales.
    let first = if mem.u32_at(slice)? != 0 && mem.u8_at(obj + 0x1a0)? & 1 != 0 {
        obj + 0x150
    } else {
        obj + 0x40
    };
    let first = raw_matrix(mem, first)?;

    // 0638B35F bypasses the virtual reader when the second matrix is already raw.
    let second = if mem.u8_at(obj + 0x374)? & 0x80 != 0 {
        raw_matrix(mem, obj + 0x80)?
    } else {
        let vt = mem.u64_at(obj)? as usize;
        ensure!(
            vt != 0 && vt.checked_add(0xc8).is_some(),
            "invalid alternate parent vtable {vt:#x}"
        );
        let method = mem.u64_at(vt + 0xc0)? as usize;
        ensure!(
            method == mem.global(0x0634_ff60),
            "unknown alternate parent +C0 method {method:#x}"
        );
        read_matrix(mem, obj + 0x80)?
    };
    Ok([first, second])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const OBJ: usize = 0x10000;
    const TLS: usize = 0x20000;
    const VT: usize = 0x30000;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u64(OBJ, VT as u64)?;
        m.put_u64(VT + 0xc0, m.g(0x0634_ff60) as u64)?;
        for (offset, x) in [(0x40, 2.), (0x80, 3.), (0x150, 5.)] {
            m.put_f32(OBJ + offset, x)?;
            m.put_f32(OBJ + offset + 0x1c, 1.)?;
        }
        Ok(m)
    }

    #[test]
    fn alternate_first_requires_nonzero_slice_and_low_bit() -> Result<()> {
        let mut m = fixture()?;
        for (slice, flags, expected) in [(0, 1, 2.), (1, 2, 2.), (0x100, 3, 5.)] {
            m.put_u32(TLS - 0x1304, slice)?;
            m.put_u8(OBJ + 0x1a0, flags)?;
            let [first, second] = pair(&m, OBJ, TLS)?;
            assert_eq!((first[0][0], first[1][3]), (expected, 1.));
            assert_eq!((second[0][0], second[1][3]), (6., 0.));
        }
        Ok(())
    }

    #[test]
    fn alternate_raw_second_bypasses_unknown_virtual() -> Result<()> {
        let mut m = fixture()?;
        m.put_u64(VT + 0xc0, m.g(0x0634_ff61) as u64)?;
        assert!(pair(&m, OBJ, TLS).is_err());
        m.put_u8(OBJ + 0x374, 0x80)?;
        let [_, second] = pair(&m, OBJ, TLS)?;
        assert_eq!((second[0][0], second[1][3]), (3., 1.));
        Ok(())
    }

    #[test]
    fn alternate_rejects_wrapping_addresses() -> Result<()> {
        let mut m = fixture()?;
        assert!(pair(&m, OBJ, 0x1303).is_err());
        assert!(pair(&m, usize::MAX - 0x373, TLS).is_err());
        m.put_u64(OBJ, u64::MAX - 0xc0)?;
        assert!(pair(&m, OBJ, TLS).is_err());
        Ok(())
    }
}
