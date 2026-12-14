//! Filter the selected particle model before the instance writer at 08D387CD.
use super::*;

const FILTER: u32 = 0x0e79_0720;
const ADAPTER: u32 = 0x081d_4af0;
const PHASE_FILTER: u32 = 0x081d_4a90;
const ALWAYS: u32 = 0x0191_4620;
const MASK: u32 = 0x0197_cd80;

pub(super) fn accepts(m: &dyn TitleMemory, drawable: usize, kind: u32) -> Result<bool> {
    let filter = m.global(FILTER);
    let target = m.u64_at(filter)? as usize;
    // 08D38448..8489 installs the always-true target for an empty callback.
    if target | m.u64_at(filter + 16)? as usize == 0 {
        return Ok(true);
    }
    let adapter = m.u64_at(filter + 24)? as usize;
    let relative = |p: usize| {
        if p == 0 {
            0
        } else {
            p.wrapping_sub(m.global(0))
        }
    };
    ensure!(
        adapter == m.global(ADAPTER)
            && (target == m.global(PHASE_FILTER) || target == m.global(ALWAYS)),
        "particle drawable filter 08D3856D target={:#x} adapter={:#x}",
        relative(target),
        relative(adapter)
    );
    if target == m.global(ALWAYS) {
        return Ok(true);
    }
    ensure!(
        drawable != 0 && drawable.checked_add(0x90).is_some(),
        "invalid particle drawable"
    );
    let table = m.u64_at(drawable)? as usize;
    ensure!(
        table != 0 && table.checked_add(0x50).is_some(),
        "invalid particle drawable vtable"
    );
    let method = m.u64_at(table + 0x48)? as usize;
    ensure!(
        method == m.global(MASK),
        "particle drawable filter 08D3856D target={:#x} adapter={:#x} slot+48h={:#x}",
        relative(target),
        relative(adapter),
        relative(method)
    );

    // 081D4B1A..4B81 uses the first nonzero lane, including bit 16.
    // 02644916 selects phase 7 for kind 3. 081D4B50 tests bit 3 for
    // phase 7 and bit 0 for phase 6.
    let bit = if kind == 3 { 8 } else { 1 };
    for offset in [0x80, 0x84, 0x88, 0x8c] {
        let mask = m.u32_at(drawable + offset)?;
        if mask != 0 {
            return Ok(mask & bit != 0);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const DRAWABLE: usize = 0x10000;
    const TABLE: usize = 0x20000;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u64(m.g(FILTER), m.g(PHASE_FILTER) as u64)?;
        m.put_u64(m.g(FILTER) + 16, 0)?;
        m.put_u64(m.g(FILTER) + 24, m.g(ADAPTER) as u64)?;
        m.put_u64(DRAWABLE, TABLE as u64)?;
        m.put_u64(TABLE + 0x48, m.g(MASK) as u64)?;
        Ok(m)
    }

    #[test]
    fn empty_and_default_callbacks_accept_without_reading_the_drawable() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u64(m.g(FILTER), 0)?;
        m.put_u64(m.g(FILTER) + 16, 0)?;
        assert!(accepts(&m, DRAWABLE, 3)?);
        m.put_u64(m.g(FILTER), m.g(ALWAYS) as u64)?;
        m.put_u64(m.g(FILTER) + 24, m.g(ADAPTER) as u64)?;
        assert!(accepts(&m, DRAWABLE, 0)?);
        Ok(())
    }

    #[test]
    fn first_nonzero_mask_controls_both_phases() -> Result<()> {
        let mut m = fixture()?;
        for offset in [0x80, 0x84, 0x88, 0x8c] {
            m.put_u32(DRAWABLE + offset, 0)?;
        }
        assert!(!accepts(&m, DRAWABLE, 3)?);
        for (offset, mask, six, seven) in [
            (0x8c, 1, true, false),
            (0x88, 8, false, true),
            (0x84, 9, true, true),
            (0x80, 0x10000, false, false),
        ] {
            m.put_u32(DRAWABLE + offset, mask)?;
            assert_eq!(accepts(&m, DRAWABLE, 0)?, six);
            assert_eq!(accepts(&m, DRAWABLE, 3)?, seven);
        }
        Ok(())
    }

    #[test]
    fn unresolved_slots_stay_pending() -> Result<()> {
        let mut m = fixture()?;
        m.put_u64(TABLE + 0x48, m.g(0x1234) as u64)?;
        assert!(
            accepts(&m, DRAWABLE, 3)
                .unwrap_err()
                .to_string()
                .contains("0x1234")
        );
        m.put_u64(m.g(FILTER), 0)?;
        m.put_u64(m.g(FILTER) + 16, 1)?;
        assert!(accepts(&m, DRAWABLE, 3).is_err());
        m.put_u64(m.g(FILTER), m.g(ALWAYS) as u64)?;
        m.put_u64(m.g(FILTER) + 24, m.g(0x5678) as u64)?;
        assert!(
            accepts(&m, DRAWABLE, 3)
                .unwrap_err()
                .to_string()
                .contains("0x5678")
        );
        Ok(())
    }
}
