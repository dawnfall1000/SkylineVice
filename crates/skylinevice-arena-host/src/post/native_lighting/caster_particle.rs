//! 02644860 filters a live system before enumerating its emitters. For
//! cascade jobs the two possible phases (6 and 7) use the same tests.
use crate::native_geometry::title_mem::TitleMemory;
#[path = "caster_particle_filter.rs"]
mod filter;
#[path = "caster_particle_models.rs"]
mod models;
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

// 02644912 sets the phase marker for the current thread. Under that
// marker 08D37F3E requires emitter+374h == 1 before allocating draw data.
fn module_active(m: &dyn TitleMemory, emitter: usize, module: usize) -> Result<bool> {
    ensure!(
        module != 0 && module.checked_add(0x14).is_some(),
        "missing particle module"
    );
    if m.u32_at(emitter + 0x370)? == 1
        || m.u8_at(module + 0x14)? != 0
        || m.u8_at(emitter + 0x374)? != 1
    {
        return Ok(false);
    }
    let bank = m.u32_at(m.global(0x0abc77f8))? as i32;
    let at = emitter
        .checked_add_signed(0x380 + 4 * bank as isize)
        .context("module count")?;
    Ok(m.u32_at(at)? as i32 > 0)
}

// The remaining camera, optional module and alternate view tests are
// CPU-only. Keep the title implementation for the installed callback.
// The stock predicate never invokes the render slot.
fn live_predicate(
    m: &dyn TitleMemory,
    tls: usize,
    emitter: usize,
    kind: u32,
    view_kind: u32,
) -> Result<bool> {
    use crate::native_geometry::title_mem::ImageMemory;
    let mut image = ImageMemory::live()?;
    ensure!(m.global(0) == image.global(0), "particle image mismatch");
    with_predicate_state(&mut image, tls, kind, view_kind, |image| {
        // SAFETY: 026450DF and 026452C1 both call the validated live
        // emitter slot +48h with ESI zero and consume AL. The emitter
        // belongs to this job and has passed the pool generation test.
        let test: unsafe extern "sysv64" fn(usize, u32) -> u8 =
            unsafe { std::mem::transmute(image.global(0x08d1a750)) };
        Ok(unsafe { test(emitter, 0) } != 0)
    })
}

// 02644E06 and 02644A82 publish the two draw parameters in the current
// thread's manager slots. 08D1AA6E reads kind before accepting an emitter.
// Restore the outer scope, including the normal idle values of u32::MAX.
fn with_predicate_state(
    image: &mut dyn TitleMemory,
    tls: usize,
    kind: u32,
    view_kind: u32,
    predicate: impl FnOnce(&dyn TitleMemory) -> Result<bool>,
) -> Result<bool> {
    let phase = tls.checked_sub(0xd44).context("particle phase")?;
    let mask = tls.checked_sub(0x1308).context("particle slice")?;
    let manager = image.global_ptr(0x0e7996f8)?;
    ensure!(manager != 0, "missing particle manager");
    let thread = usize::from(image.u8_at(tls - 0x144)?);
    let kind_at = manager
        .checked_add(0x295e8 + 4 * thread)
        .context("particle thread kind")?;
    let view_at = kind_at.checked_add(0x10).context("particle thread view")?;
    let saved_phase = image.u32_at(phase)?;
    let saved_mask = image.u8_at(mask)?;
    let saved_kind = image.u32_at(kind_at)?;
    let saved_view = image.u32_at(view_at)?;
    let shift = image.u8_at(tls - 0x1304)?.wrapping_add(1);
    let result = (|| {
        image.put_u32(phase, 6 + u32::from(kind == 3))?;
        image.put_u8(mask, 1u32.wrapping_shl(u32::from(shift)) as u8)?;
        image.put_u32(kind_at, kind)?;
        image.put_u32(view_at, view_kind)?;
        predicate(image)
    })();
    let restored = [
        image.put_u32(view_at, saved_view),
        image.put_u32(kind_at, saved_kind),
        image.put_u8(mask, saved_mask),
        image.put_u32(phase, saved_phase),
    ];
    let accepted = result?;
    for field in restored {
        field?;
    }
    Ok(accepted)
}

// Pool membership alone does not imply a draw. Both the ordered and
// distance-sorted loops reject disabled definitions and expired handles
// before invoking emitter+48h. Never call an unowned draw slot here.
#[cfg(test)]
fn emitters(
    m: &dyn TitleMemory,
    tls: usize,
    system: usize,
    kind: u32,
    view: u32,
) -> Result<Option<String>> {
    draw_emitters(m, tls, system, kind, view, |_, _, _| {
        anyhow::bail!("unexpected particle draw")
    })
}

pub(super) fn draw_emitters(
    m: &dyn TitleMemory,
    tls: usize,
    system: usize,
    kind: u32,
    view_kind: u32,
    mut draw_batch: impl FnMut(usize, u16, &[[u8; 128]]) -> Result<()>,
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
        let mut known_phase = false;
        if !pre_callback && test == 0x08d1a750 {
            match emitter_gate(m, emitter, ptr(table, 0x30)?)? {
                EmitterGate::Reject => continue,
                EmitterGate::Unknown => (),
                EmitterGate::Callback => {
                    let at = m.global(0x0e790700);
                    if ptr(at, 0)? == m.global(0x081d3af0) && ptr(at, 24)? == m.global(0x081d42b0) {
                        if !shadow_phase_possible(m, tls, emitter, kind)? {
                            continue;
                        }
                        if !live_predicate(m, tls, emitter, kind, view_kind)? {
                            continue;
                        }
                        known_phase = true;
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
        let dispatch = ptr(table, 0x20)?.wrapping_sub(m.global(0));
        if known_phase && draw == 0x08d28980 && matches!(dispatch, 0x08d22370 | 0x08d231b0) {
            let definition = ptr(emitter, 0x80)?;
            let flags = ptr(definition, 0x180)?;
            let disabled = m.u32_at(definition + 0x1b0)? as usize;
            for bit in 27..=29 {
                let mask = 1usize << bit;
                if flags & !disabled & mask != 0 {
                    let rank = (flags & (mask - 1)).count_ones() as usize;
                    let module = ptr(ptr(definition, 0x188)?, 8 * rank)?;
                    let render = ptr(ptr(module, 0)?, 0x80)?.wrapping_sub(m.global(0));
                    if render == 0x08d37e60 && !module_active(m, emitter, module)? {
                        continue;
                    }
                    if render == 0x08d37e60 {
                        let batches = models::select(m, tls, emitter, definition, module, kind)?;
                        if batches.is_empty() {
                            continue;
                        }
                        ensure!(
                            callbacks.is_empty() && (!sorted || count == 1),
                            "unresolved particle callbacks or order {callbacks:x?}"
                        );
                        for batch in batches {
                            let instances = batch
                                .instances
                                .context("particle model requires individual transforms")?;
                            draw_batch(batch.drawable, instances.semantic, &instances.records)?;
                        }
                    } else {
                        modules.push((bit, render));
                    }
                }
            }
            if modules.is_empty() {
                continue;
            }
        }
        candidates.push((i, emitter, test, draw, dispatch, modules));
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
    fn predicate_publishes_only_current_thread_and_restores_after_errors() -> Result<()> {
        let mut m = fixture()?;
        let manager = 0x50000;
        m.put_u64(m.g(0x0e7996f8), manager as u64)?;
        m.put_u8(TLS - 0x144, 2)?;
        m.put_u32(TLS - 0xd44, 5)?;
        m.put_u8(TLS - 0x1308, 0x1e)?;
        let kind = manager + 0x295e8;
        let view = manager + 0x295f8;
        m.put_u32(kind, 17)?;
        m.put_u32(view, 18)?;
        m.put_u32(kind + 8, u32::MAX)?;
        m.put_u32(view + 8, 0x101)?;
        for fail in [false, true] {
            let result = with_predicate_state(&mut m, TLS, 3, 0x201, |image| {
                assert_eq!(image.u32_at(kind + 8)?, 3);
                assert_eq!(image.u32_at(view + 8)?, 0x201);
                assert_eq!(image.u32_at(kind)?, 17);
                assert_eq!(image.u32_at(view)?, 18);
                assert_eq!(image.u32_at(TLS - 0xd44)?, 7);
                assert_eq!(image.u8_at(TLS - 0x1308)?, 8);
                ensure!(!fail, "predicate error");
                Ok(true)
            });
            if fail {
                assert_eq!(result.unwrap_err().to_string(), "predicate error");
            } else {
                assert!(result?);
            }
            assert_eq!(m.u32_at(kind + 8)?, u32::MAX);
            assert_eq!(m.u32_at(view + 8)?, 0x101);
            assert_eq!(m.u32_at(TLS - 0xd44)?, 5);
            assert_eq!(m.u8_at(TLS - 0x1308)?, 0x1e);
        }
        Ok(())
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
        assert!(emitters(&m, TLS, SYSTEM, 3, 0x201)?.is_none());
        m.put_u32(0x50040, 1)?;
        m.put_u64(0x50038, 0x51000)?;
        m.put_u64(0x51000, 0x52000)?;
        m.put_u32(0x5200c, 1)?;
        for sorted in [0, 1] {
            m.put_u8(0x50054, sorted)?;
            assert!(emitters(&m, TLS, SYSTEM, 3, 0x201)?.is_none());
        }
        m.put_u64(m.g(0x0e7905e0), 1)?;
        m.put_u64(m.g(0x0e7905e0) + 24, m.g(INVOKE) as u64)?;
        assert!(
            emitters(&m, TLS, SYSTEM, 3, 0x201)?
                .unwrap()
                .contains("81d37e0")
        );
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
    fn module_requires_phase_enable_and_positive_bank_count() -> Result<()> {
        let mut m = fixture()?;
        let e = 0x60000;
        let module = 0x70000;
        m.put_u32(e + 0x370, 1)?;
        assert!(!module_active(&m, e, module)?);
        m.put_u32(e + 0x370, 0)?;
        m.put_u8(module + 0x14, 1)?;
        assert!(!module_active(&m, e, module)?);
        m.put_u8(module + 0x14, 0)?;
        m.put_u8(e + 0x374, 2)?;
        assert!(!module_active(&m, e, module)?);
        m.put_u8(e + 0x374, 1)?;
        m.put_u32(m.g(0x0abc77f8), 1)?;
        for (count, expected) in [(0, false), (u32::MAX, false), (1, true)] {
            m.put_u32(e + 0x384, count)?;
            assert_eq!(module_active(&m, e, module)?, expected);
        }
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
