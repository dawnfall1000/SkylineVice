//! 02644860 filters a live system before enumerating its emitters. For
//! cascade jobs the two possible phases (6 and 7) use the same tests.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

const PREDICATE: u32 = 0x0E79_0680;
const ACCEPT: u32 = 0x081D_36A0;
const INVOKE: u32 = 0x081D_37E0;
const LANE_OWNER: u32 = 0x0E79_1228;
const UPDATE_INDEX: u32 = 0x0E6B_6FEC;
const UPDATE_FLAGS: u32 = 0x0CDC_68D0 + 0x9B0;

pub(super) fn selected(m: &dyn TitleMemory, tls: usize, system: usize, job: u32) -> Result<bool> {
    ensure!(
        (23..=26).contains(&job),
        "unresolved particle phase for job {job}"
    );
    ensure!(
        tls >= 0x1324 && system != 0,
        "missing particle TLS or system"
    );
    let predicate = m.global(PREDICATE);
    let callback = m.u64_at(predicate)? as usize;
    let installed = callback | m.u64_at(predicate + 16)? as usize != 0;
    if installed {
        let adapter = m.u64_at(predicate + 24)? as usize;
        ensure!(
            adapter == m.global(INVOKE) && callback == m.global(ACCEPT),
            "unresolved particle phase predicate {callback:#x} adapter {adapter:#x}"
        );
    }
    let owner = m.global_ptr(LANE_OWNER)?;
    ensure!(owner != 0, "missing particle lane owner");
    let lane = usize::from(m.u8_at(owner.checked_add(1).context("particle lane address")?)?);
    let row = system
        .checked_add(lane * 0x1e0)
        .context("particle lane offset")?;
    row.checked_add(0xe3a).context("particle lane extent")?;
    if installed {
        // 02644945..495A computes a 32-bit SHLX and publishes only CL.
        // Derive its value without overwriting the caller's phase TLS.
        let shift = m.u8_at(tls - 0x1304)?.wrapping_add(1);
        let mask = 1u32.wrapping_shl(u32::from(shift)) as u8;
        if mask & (m.u8_at(row + 0xe38)? | m.u8_at(row + 0xe39)?) == 0 {
            return Ok(false);
        }
        let flags = m.u32_at(system + 0x3bc)?;
        if flags & 0x40000 != 0 {
            return Ok(false);
        }
        if flags & 0x2000 != 0 {
            let index = m.u32_at(m.global(UPDATE_INDEX))? as i32;
            let address = m
                .global(UPDATE_FLAGS)
                .checked_add_signed(index as isize)
                .context("particle update flag address")?;
            if m.u8_at(address)? == 1 {
                return Ok(false);
            }
        }
        if m.u8_at(row + 0xe3a)? & m.u8_at(tls - 0x1324)? == 0 {
            return Ok(false);
        }
    }
    // Both paths meet at 02644D11 before the first emitter callback.
    if m.u8_at(row + 0xe37)? != 0 {
        return Ok(false);
    }
    let excluded = if m.u64_at(tls - 0x150)? == 0 { 4 } else { 8 };
    Ok(m.u8_at(row + 0xe36)? & excluded == 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const TLS: usize = 0x20000;
    const SYSTEM: usize = 0x30000;
    const ROW: usize = SYSTEM + 0x1e0;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u64(m.g(LANE_OWNER), 0x40000)?;
        m.put_u8(0x40001, 1)?;
        m.put_u64(m.g(PREDICATE), m.g(ACCEPT) as u64)?;
        m.put_u64(m.g(PREDICATE) + 24, m.g(INVOKE) as u64)?;
        m.put_u8(TLS - 0x1304, 2)?;
        m.put_u8(TLS - 0x1324, 0x40)?;
        m.put_u8(ROW + 0xe39, 8)?;
        m.put_u8(ROW + 0xe3a, 0x60)?;
        Ok(m)
    }

    #[test]
    fn phase_uses_either_mask_and_the_current_lane() -> Result<()> {
        let mut m = fixture()?;
        for job in 23..=26 {
            assert!(selected(&m, TLS, SYSTEM, job)?);
        }
        m.put_u8(ROW + 0xe39, 0)?;
        m.put_u8(SYSTEM + 0xe38, 8)?;
        assert!(!selected(&m, TLS, SYSTEM, 23)?);
        m.put_u8(ROW + 0xe38, 8)?;
        assert!(selected(&m, TLS, SYSTEM, 23)?);
        m.put_u8(TLS - 0x1324, 1)?;
        assert!(!selected(&m, TLS, SYSTEM, 23)?);
        Ok(())
    }

    #[test]
    fn shift_truncates_after_the_dword_operation() -> Result<()> {
        let mut m = fixture()?;
        m.put_u8(ROW + 0xe39, 1)?;
        for (shift, expected) in [(7, false), (31, true), (255, true)] {
            m.put_u8(TLS - 0x1304, shift)?;
            assert_eq!(selected(&m, TLS, SYSTEM, 23)?, expected);
        }
        Ok(())
    }

    #[test]
    fn system_flags_use_signed_update_index_for_shadow_phases() -> Result<()> {
        let mut m = fixture()?;
        m.put_u32(SYSTEM + 0x3bc, 0x40000)?;
        assert!(!selected(&m, TLS, SYSTEM, 23)?);
        m.put_u32(SYSTEM + 0x3bc, 0x2000)?;
        m.put_u32(m.g(UPDATE_INDEX), u32::MAX)?;
        m.put_u8(m.g(UPDATE_FLAGS) - 1, 2)?;
        assert!(selected(&m, TLS, SYSTEM, 23)?);
        m.put_u8(m.g(UPDATE_FLAGS) - 1, 1)?;
        assert!(!selected(&m, TLS, SYSTEM, 23)?);
        m.put_u32(SYSTEM + 0x3bc, 0x4000)?;
        assert!(selected(&m, TLS, SYSTEM, 23)?);
        Ok(())
    }

    #[test]
    fn common_exclusions_still_apply_without_a_predicate() -> Result<()> {
        let mut m = fixture()?;
        m.put_u64(m.g(PREDICATE), 0)?;
        m.put_u8(ROW + 0xe39, 0)?;
        assert!(selected(&m, TLS, SYSTEM, 23)?);
        m.put_u8(ROW + 0xe36, 4)?;
        assert!(!selected(&m, TLS, SYSTEM, 23)?);
        m.put_u64(TLS - 0x150, 1)?;
        assert!(selected(&m, TLS, SYSTEM, 23)?);
        m.put_u8(ROW + 0xe36, 8)?;
        assert!(!selected(&m, TLS, SYSTEM, 23)?);
        m.put_u8(ROW + 0xe36, 0)?;
        m.put_u8(ROW + 0xe37, 1)?;
        assert!(!selected(&m, TLS, SYSTEM, 23)?);
        Ok(())
    }

    #[test]
    fn custom_predicates_remain_pending() -> Result<()> {
        let mut m = fixture()?;
        m.put_u64(m.g(PREDICATE) + 24, 0)?;
        assert!(selected(&m, TLS, SYSTEM, 23).is_err());
        m.put_u64(m.g(PREDICATE) + 24, m.g(INVOKE) as u64)?;
        m.put_u64(m.g(PREDICATE), 0)?;
        m.put_u64(m.g(PREDICATE) + 16, 1)?;
        assert!(selected(&m, TLS, SYSTEM, 23).is_err());
        Ok(())
    }
}
