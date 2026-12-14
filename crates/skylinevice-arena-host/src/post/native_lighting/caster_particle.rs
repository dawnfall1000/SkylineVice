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

#[derive(Debug, PartialEq, Eq)]
enum EmitterGate {
    Reject,
    Callback,
    Unknown,
}

// 08D1A750 inlines two implementations of emitter+30h. The third arm
// calls a virtual function, so it cannot establish a rejection here.
fn emitter_gate(m: &dyn TitleMemory, emitter: usize, slot: usize) -> Result<EmitterGate> {
    let lane = || -> Result<usize> {
        let owner = m.global_ptr(LANE_OWNER)?;
        ensure!(owner != 0, "missing particle lane owner");
        Ok(usize::from(
            m.u8_at(owner.checked_add(1).context("particle lane")?)?,
        ))
    };
    let count = if slot == m.global(0x08d1b060) {
        let index = m.u32_at(m.global(0x0abc77f8))? as i32;
        emitter.checked_add_signed(0x380 + 4 * index as isize)
    } else if slot == m.global(0x08d1b070) {
        emitter.checked_add(0x6094 + 4 * lane()?)
    } else {
        return Ok(EmitterGate::Unknown);
    }
    .context("particle emitter count")?;
    count.checked_add(4).context("particle count range")?;
    if m.u32_at(count)? == 0 {
        return Ok(EmitterGate::Reject);
    }
    emitter
        .checked_add(0x88)
        .context("particle definition range")?;
    let def = m.u64_at(emitter + 0x80)? as usize;
    ensure!(def != 0, "missing emitter definition");
    if m.u8_at(def.checked_add(0x183).context("emitter flags")?)? & 0x38 == 0
        || m.u8_at(
            emitter
                .checked_add(0x2e2 + 128 * lane()?)
                .context("emitter lane")?,
        )? != 0
    {
        return Ok(EmitterGate::Reject);
    }
    Ok(EmitterGate::Callback)
}

// All accepting edges of the installed 081D3AF0 callback pass these
// checks. Earlier camera and module tests may still reject a survivor.
fn shadow_phase_possible(
    m: &dyn TitleMemory,
    tls: usize,
    emitter: usize,
    kind: u32,
) -> Result<bool> {
    let def = m.u64_at(emitter + 0x80)? as usize;
    ensure!(
        def != 0 && def.checked_add(0x41e).is_some(),
        "emitter phase rule"
    );
    // 08D1AA35 tests 0xC6 for non-model rules. Both 6 and 7 are excluded.
    if m.u8_at(def + 0x411)? != 1 {
        return Ok(false);
    }
    let lane = usize::from(m.u8_at(m.global_ptr(LANE_OWNER)? + 1)?);
    let row = emitter
        .checked_add(128 * lane + 0x2e0)
        .context("emitter phase row")?;
    let shift = m.u8_at(tls - 0x1304)?.wrapping_add(1);
    let slice = 1u32.wrapping_shl(u32::from(shift)) as u8;
    // 02644916 sets phase 7 for kind 3. Jump table 09D5FCEC entries
    // 6/7 lead to 08D1AE9A and 08D1AEAD respectively.
    let phase = if kind == 3 { 0x20 } else { 0x10 };
    if m.u8_at(row + 1)? & slice == 0 || m.u8_at(row)? & phase == 0 {
        return Ok(false);
    }
    Ok(m.u8_at(def + 0x41d)? != 0 || m.u8_at(def + 0x41c)? & m.u8_at(tls - 0x1324)? != 0)
}

// Pool membership alone does not imply a draw. Both the ordered and
// distance-sorted loops reject disabled definitions and expired handles
// before invoking emitter+48h. Never call an unowned draw slot here.
pub(super) fn emitters(
    m: &dyn TitleMemory,
    tls: usize,
    system: usize,
    kind: u32,
) -> Result<Option<String>> {
    use crate::startup_output::startup_ptx_prerender::startup_ptx_mask::cascade_emitter;
    let ptr = |base: usize, off: usize| -> Result<usize> {
        ensure!(base != 0, "null particle source");
        let at = base.checked_add(off).context("particle source overflow")?;
        at.checked_add(8).context("particle source range")?;
        Ok(m.u64_at(at)? as usize)
    };
    let def = ptr(system, 0)?;
    ensure!(
        def != 0 && def.checked_add(0x55).is_some(),
        "missing particle system definition"
    );
    let count = usize::from(m.u16_at(def + 0x40)?);
    let sorted = m.u8_at(def + 0x54)? != 0;
    let mut callbacks = Vec::new();
    let mut pre_callback = false;
    let mut emitter_callback = None;
    for va in [0x0e7905a0, 0x0e7905e0] {
        let at = m.global(va);
        if ptr(at, 0)? | ptr(at, 16)? != 0 {
            pre_callback |= va == 0x0e7905a0;
            callbacks.push(ptr(at, 24)?.wrapping_sub(m.global(0)))
        }
    }
    let mut candidates = Vec::new();
    for i in 0..count {
        let rule = ptr(ptr(def, 0x38)?, 8 * i)?;
        ensure!(
            rule != 0 && rule.checked_add(16).is_some(),
            "invalid particle rule {i}"
        );
        if m.u32_at(rule + 12)? != 0 {
            continue;
        }
        let at = system.checked_add(8 + 12 * i).context("particle handle")?;
        let Some(emitter) = cascade_emitter(m, tls, m.u32_at(at)?)? else {
            continue;
        };
        let table = ptr(emitter, 0)?;
        let test = ptr(table, 0x48)?.wrapping_sub(m.global(0));
        if !pre_callback && test == 0x08d1a750 {
            match emitter_gate(m, emitter, ptr(table, 0x30)?)? {
                EmitterGate::Reject => continue,
                EmitterGate::Unknown => (),
                EmitterGate::Callback => {
                    let at = m.global(0x0e790700);
                    if ptr(at, 0)? == m.global(0x081d3af0)
                        && ptr(at, 24)? == m.global(0x081d42b0)
                        && !shadow_phase_possible(m, tls, emitter, kind)?
                    {
                        continue;
                    }
                    let relative = |p: usize| {
                        if p == 0 {
                            0
                        } else {
                            p.wrapping_sub(m.global(0))
                        }
                    };
                    emitter_callback = Some((relative(ptr(at, 0)?), relative(ptr(at, 24)?)));
                }
            }
        }
        let draw = ptr(ptr(rule, 0)?, 0x50)?.wrapping_sub(m.global(0));
        let mut modules = Vec::new();
        if test == 0x08d1a750 && draw == 0x08d28980 {
            let definition = ptr(emitter, 0x80)?;
            let flags = ptr(definition, 0x180)?;
            for bit in 27..=29 {
                let mask = 1usize << bit;
                if flags & mask != 0 {
                    let rank = (flags & (mask - 1)).count_ones() as usize;
                    let module = ptr(ptr(definition, 0x188)?, 8 * rank)?;
                    let render = ptr(ptr(module, 0)?, 0x80)?.wrapping_sub(m.global(0));
                    modules.push((bit, render));
                }
            }
        }
        candidates.push((i, emitter, test, draw, modules));
    }
    Ok((!candidates.is_empty() || !callbacks.is_empty()).then(||format!(
        "system={system:x} count={count} sorted={sorted} callbacks={callbacks:x?} emitters={candidates:x?} emitter_callback={emitter_callback:x?}")))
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
    fn emitter_counts_use_signed_bank_or_current_lane() -> Result<()> {
        let mut m = fixture()?;
        let emitter = 0x60000;
        m.put_u32(m.g(0x0abc77f8), u32::MAX)?;
        m.put_u32(emitter + 0x37c, 0)?;
        m.put_u32(emitter + 0x380, 1)?;
        m.put_u32(emitter + 0x6094, 1)?;
        m.put_u32(emitter + 0x6098, 0)?;
        for slot in [0x08d1b060, 0x08d1b070] {
            assert_eq!(emitter_gate(&m, emitter, m.g(slot))?, EmitterGate::Reject);
        }
        assert_eq!(emitter_gate(&m, emitter, 0)?, EmitterGate::Unknown);
        Ok(())
    }

    #[test]
    fn emitter_flags_only_reach_callback_on_enabled_lane() -> Result<()> {
        let mut m = fixture()?;
        let slot = m.g(0x08d1b070);
        m.put_u32(0x66098, 1)?;
        m.put_u64(0x60080, 0x70000)?;
        m.put_u8(0x70183, 0x40)?;
        assert_eq!(emitter_gate(&m, 0x60000, slot)?, EmitterGate::Reject);
        m.put_u8(0x70183, 8)?;
        m.put_u8(0x60362, 1)?;
        assert_eq!(emitter_gate(&m, 0x60000, slot)?, EmitterGate::Reject);
        m.put_u8(0x60362, 0)?;
        assert_eq!(emitter_gate(&m, 0x60000, slot)?, EmitterGate::Callback);
        Ok(())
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
    fn empty_and_disabled_emitters_preserve_system_callbacks() -> Result<()> {
        let mut m = fixture()?;
        for va in [0x0e7905a0, 0x0e7905e0] {
            m.put_u64(m.g(va), 0)?;
            m.put_u64(m.g(va) + 16, 0)?;
        }
        m.put_u64(SYSTEM, 0x50000)?;
        m.put_u32(0x50040, 0)?;
        m.put_u8(0x50054, 0)?;
        assert!(emitters(&m, TLS, SYSTEM, 3)?.is_none());
        m.put_u32(0x50040, 1)?;
        m.put_u64(0x50038, 0x51000)?;
        m.put_u64(0x51000, 0x52000)?;
        m.put_u32(0x5200c, 1)?;
        for sorted in [0, 1] {
            m.put_u8(0x50054, sorted)?;
            assert!(emitters(&m, TLS, SYSTEM, 3)?.is_none());
        }
        m.put_u64(m.g(0x0e7905e0), 1)?;
        m.put_u64(m.g(0x0e7905e0) + 24, m.g(INVOKE) as u64)?;
        assert!(emitters(&m, TLS, SYSTEM, 3)?.unwrap().contains("81d37e0"));
        Ok(())
    }

    #[test]
    fn cascade_emitter_uses_rule_and_per_lane_phase_bits() -> Result<()> {
        let mut m = fixture()?;
        let e = 0x60000;
        m.put_u64(e + 0x80, 0x70000)?;
        m.put_u8(0x70411, 0)?;
        assert!(!shadow_phase_possible(&m, TLS, e, 3)?);
        m.put_u8(0x70411, 1)?;
        m.put_u8(e + 0x360, 0x20)?;
        m.put_u8(e + 0x361, 8)?;
        m.put_u8(0x7041d, 0)?;
        m.put_u8(0x7041c, 0x40)?;
        assert!(shadow_phase_possible(&m, TLS, e, 3)?);
        assert!(!shadow_phase_possible(&m, TLS, e, 0)?);
        m.put_u8(e + 0x360, 0x10)?;
        assert!(shadow_phase_possible(&m, TLS, e, 0)?);
        m.put_u8(e + 0x361, 4)?;
        assert!(!shadow_phase_possible(&m, TLS, e, 0)?);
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
