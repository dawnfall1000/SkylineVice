//! 00227B60 declares up to three water resources before 06511C4F tests the
//! water mode. Emit each declaration in order on the caller's graphics lane.
use crate::native_geometry::title_mem::{TitleMemory, tls};
use anyhow::{Context, Result, ensure};

const SHELL: u32 = 0x0DC9_0B28;
const SERIAL: u32 = 0x0E7C_53BC;
const SERIAL_PTR: u32 = 0x0E7C_53C8;
const CAPACITY: u32 = 0x0E7B_BC50;
const PARITY: u32 = 0x0BF5_F4F4;
const REVERSE: u32 = 0x0BF6_3C92;
const SCENE_ROOTS: u32 = 0x0B3D_31E0;
const DEFAULT_TEXTURE: u32 = 0x0E76_9EF0;
const TARGET: u32 = 0x0BF6_9CC0;
const OPTIONAL_TARGET: u32 = 0x0BF6_96C8;
pub(super) const FIRST_ENABLED: u32 = 0x0BF6_E050;
pub(super) const FIRST_READY: u32 = 0x0BF6_E049;
pub(super) const FIRST_OWNER: u32 = 0x0BF6_E040;
pub(super) const SECOND_ENABLED: u32 = 0x0B3B_DD30;
pub(super) const SECOND_ROOT: u32 = 0x0B3B_DD28;
const WHOLE: u64 = 0xFFFF_FFFF_FFFF;

fn secondary(mem: &dyn TitleMemory, tls_base: usize) -> Result<bool> {
    let flags = tls_base
        .checked_sub(tls::THREAD_FLAGS)
        .context("water worker TLS")?;
    Ok(mem.u8_at(flags)? & 6 != 0)
}

// 0021EC00 takes the current worker's serial. For a mapped shell the
// previous ticket is selected when the publication is newer than this worker.
pub(super) fn rotating(mem: &dyn TitleMemory, tls_base: usize) -> Result<usize> {
    rotating_shell(mem, tls_base, SHELL)
}

pub(super) fn rotating_shell(mem: &dyn TitleMemory, tls_base: usize, source: u32) -> Result<usize> {
    rotating_pointer(mem, tls_base, mem.global_ptr(source)?)
}

pub(super) fn rotating_pointer(mem: &dyn TitleMemory, tls_base: usize, shell: usize) -> Result<usize> {
    select_shell(mem, tls_base, shell, false)
}

// 00938E23 uses the ticket before the current one. The unmapped
// variant at 00939754 decrements the 32-bit serial before division.
pub(super) fn previous_shell(mem: &dyn TitleMemory, tls: usize, source: u32) -> Result<usize> {
    select_shell(mem, tls, mem.global_ptr(source)?, true)
}

fn select_shell(mem: &dyn TitleMemory, tls_base: usize, shell: usize, prior: bool) -> Result<usize> {
    if shell == 0 {
        return Ok(0);
    }
    let index = rotation_index(mem, tls_base, shell, prior)?;
    Ok(mem.u64_at(shell + 8 * index)? as usize)
}

pub(super) fn rotation_index(mem: &dyn TitleMemory, tls_base: usize, shell: usize, prior: bool) -> Result<usize> {
    let flags = mem.u32_at(shell + 0x18)?;
    let serial = if secondary(mem, tls_base)? {
        let ptr = mem.global_ptr(SERIAL_PTR)?;
        ensure!(ptr != 0, "missing water worker serial");
        mem.u32_at(ptr)?
    } else {
        mem.u32_at(mem.global(SERIAL))?
    };
    let lanes = if flags & 2 != 0 { 3 } else { 2 };
    let ticket = if flags & 1 == 0 {
        serial.wrapping_sub(u32::from(prior))
    } else {
        let counter = mem.u64_at(shell + 0x20)?;
        let previous = (counter >> 32) as u32 > serial;
        (counter as u32)
            .wrapping_add(if prior { lanes - 1 } else { 0 })
            .wrapping_add(if previous { lanes - 1 } else { 0 })
    };
    Ok((ticket % lanes) as usize)
}

pub(super) fn parity(mem: &dyn TitleMemory, tls_base: usize) -> Result<usize> {
    let flip = secondary(mem, tls_base)? || mem.u8_at(mem.global(REVERSE))? != 0;
    let parity = mem.u32_at(mem.global(PARITY))?;
    ensure!(parity <= 1, "invalid water input parity {parity:#x}");
    Ok((parity ^ u32::from(flip)) as usize)
}

// Re-evaluate parity at 00227BC0 and 00227C4C for the separate publications.
pub(super) fn enabled(mem: &dyn TitleMemory, tls_base: usize, bank: u32) -> Result<bool> {
    Ok(mem.u8_at(mem.global(bank) + parity(mem, tls_base)?)? == 1)
}

fn registered(mem: &dyn TitleMemory, resource: usize) -> Result<bool> {
    Ok(resource != 0
        && mem.u16_at(resource + 0x12)?.wrapping_sub(1) < mem.u16_at(mem.global(CAPACITY))?)
}

// 06511CA6 and 065120CF select different members of the same scene bank.
pub(super) fn scene_member(mem: &dyn TitleMemory, tls: usize, offset: usize) -> Result<usize> {
    Ok(mem.u64_at(mem.global(SCENE_ROOTS) + 24 * parity(mem, tls)? + offset)? as usize)
}

// 0651422C..06514277 after the last depth tile. Unlike the later whole
// read, this access uses the complete range word stored on the wrapper.
pub(super) fn finish_depth(
    mem: &dyn TitleMemory,
    mut emit: impl FnMut(u64, u64, u32) -> Result<()>,
) -> Result<()> {
    let wrapper = mem.global_ptr(TARGET)?;
    ensure!(wrapper != 0, "missing water depth wrapper after tile loop");
    let texture = mem.u64_at(wrapper + 8)? as usize;
    if registered(mem, texture)? {
        emit(texture as u64, mem.u64_at(wrapper + 0x18)?, 0x83)?;
    }
    Ok(())
}

// 06511EBC..0651206B follows both the zero-view and restored-camera paths.
pub(super) fn declare_targets(
    mem: &dyn TitleMemory,
    mut emit: impl FnMut(u64, u64, u32) -> Result<()>,
) -> Result<usize> {
    let mut count = 0;
    let mut record = |resource: usize| -> Result<()> {
        if registered(mem, resource)? {
            emit(resource as u64, WHOLE, 0x83)?;
            count += 1;
        }
        Ok(())
    };
    let target = mem.global_ptr(TARGET)?;
    ensure!(target != 0, "missing water target wrapper");
    record(mem.u64_at(target + 8)? as usize)?;
    // Stock loads the default once but publishes three separate accesses.
    let default = mem.global_ptr(DEFAULT_TEXTURE)?;
    for _ in 0..3 {
        record(default)?;
    }
    let optional = mem.global_ptr(OPTIONAL_TARGET)?;
    if optional != 0 {
        record(mem.u64_at(optional + 8)? as usize)?;
    }
    Ok(count)
}

// 0369E959..0369EA0F. The caller declares the selected view's range.
// Both no-declaration branches rejoin at 0369EA14 before the subpass.
pub(super) fn declare_caller(
    mem: &dyn TitleMemory,
    tls: usize,
    mut emit: impl FnMut(u64, u64, u32) -> Result<()>,
) -> Result<usize> {
    let root = scene_member(mem, tls, 0)?;
    if root == 0 {
        return Ok(0);
    }
    let scene = mem.u64_at(root + 0x38)? as usize;
    if scene == 0 {
        return Ok(0);
    }
    let selection = if mem.u8_at(scene + 0x2d1c0)? == 0 {
        mem.u64_at(scene + 0xa8)? as usize
    } else {
        0
    };
    let texture = if selection == 0 {
        mem.global_ptr(DEFAULT_TEXTURE)?
    } else {
        mem.u64_at(selection + 8)? as usize
    };
    if texture == 0 {
        return Ok(0);
    }
    let view = mem.u64_at(texture + 0x28)? as usize;
    if view == 0 {
        return Ok(0);
    }
    let resource = mem.u64_at(view + 8)? as usize;
    if !registered(mem, resource)? {
        return Ok(0);
    }
    let range = u64::from(mem.u32_at(view + 0x12)?) | (u64::from(mem.u16_at(view + 0x16)?) << 32);
    emit(resource as u64, range, 0x83)?;
    Ok(1)
}

pub(super) fn declare(
    mem: &dyn TitleMemory,
    tls: usize,
    mut emit: impl FnMut(u64, u64, u32) -> Result<()>,
) -> Result<usize> {
    let mut count = 0;
    let mut record = |resource: usize, access| -> Result<()> {
        if registered(mem, resource)? {
            emit(resource as u64, WHOLE, access)?;
            count += 1;
        }
        Ok(())
    };
    record(rotating(mem, tls)?, 0x87)?;
    if enabled(mem, tls, FIRST_ENABLED)? && mem.u8_at(mem.global(FIRST_READY))? != 0 {
        let owner = mem.global_ptr(FIRST_OWNER)?;
        if owner != 0 {
            record(mem.u64_at(owner + 0x18)? as usize, 0x83)?;
        }
    }
    if enabled(mem, tls, SECOND_ENABLED)? {
        let root = mem.global_ptr(SECOND_ROOT)?;
        if root != 0 {
            let owner = mem.u64_at(root + 8)? as usize;
            if owner != 0 {
                record(mem.u64_at(owner + 0x18)? as usize, 0x83)?;
            }
        }
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const TLS: usize = 0x1_0000;
    const RING: usize = 0x2_0000;
    const PTR: usize = 0x3_0000;
    const FIRST: usize = 0x4_0000;
    const ROOT: usize = 0x5_0000;
    const SECOND: usize = 0x6_0000;
    const A: u64 = 0x7_0000;
    const B: u64 = 0x8_0000;
    const C: u64 = 0x9_0000;
    const SCENE: usize = 0xA_0000;
    const SELECTION: usize = 0xD_0000;
    const TEXTURE: usize = 0xE_0000;
    const VIEW: usize = 0xF_0000;

    #[test]
    fn depth_exit_declares_exact_wrapper_range_only_when_registered() -> Result<()> {
        let mut m = inputs()?;
        m.put_u64(m.g(TARGET), VIEW as u64)?;
        m.put_u64(VIEW + 8, B)?;
        m.put_u64(VIEW + 0x18, 0xABCD_1234_9876_0001)?;
        let mut events = Vec::new();
        finish_depth(&m, |k, r, a| { events.push((k, r, a)); Ok(()) })?;
        assert_eq!(events, [(B, 0xABCD_1234_9876_0001, 0x83)]);
        m.write(B as usize + 0x12, &0u16.to_le_bytes())?;
        finish_depth(&m, |_, _, _| unreachable!())
    }

    fn inputs() -> Result<FakeMemory> {
        let mut mem = FakeMemory::default();
        mem.put_u64(mem.g(SHELL), RING as u64)?;
        for (i, resource) in [A, B, C].into_iter().enumerate() {
            mem.put_u64(RING + 8 * i, resource)?;
            mem.write(resource as usize + 0x12, &((i + 1) as u16).to_le_bytes())?;
        }
        mem.write(mem.g(CAPACITY), &3u16.to_le_bytes())?;
        mem.put_u64(mem.g(SERIAL_PTR), PTR as u64)?;
        mem.put_u8(mem.g(FIRST_ENABLED), 1)?;
        mem.put_u8(mem.g(FIRST_READY), 1)?;
        mem.put_u64(mem.g(FIRST_OWNER), FIRST as u64)?;
        mem.put_u64(FIRST + 0x18, B)?;
        mem.put_u8(mem.g(SECOND_ENABLED), 1)?;
        mem.put_u64(mem.g(SECOND_ROOT), ROOT as u64)?;
        mem.put_u64(ROOT + 8, SECOND as u64)?;
        mem.put_u64(SECOND + 0x18, C)?;
        Ok(mem)
    }

    fn collect(mem: &FakeMemory) -> Result<Vec<(u64, u64, u32)>> {
        let mut entries = vec![];
        let count = declare(mem, TLS, |key, range, access| {
            entries.push((key, range, access));
            Ok(())
        })?;
        assert_eq!(count, entries.len());
        Ok(entries)
    }

    fn caller_inputs() -> Result<FakeMemory> {
        let mut mem = inputs()?;
        mem.put_u64(mem.g(SCENE_ROOTS) + 24, ROOT as u64)?;
        mem.put_u64(ROOT + 0x38, SCENE as u64)?;
        mem.put_u64(SCENE + 0xa8, SELECTION as u64)?;
        mem.put_u64(SELECTION + 8, TEXTURE as u64)?;
        mem.put_u64(TEXTURE + 0x28, VIEW as u64)?;
        mem.put_u64(VIEW + 8, C)?;
        mem.put_u64(VIEW + 0x12, 0xFEDC_BA98_7654_3210)?;
        mem.put_u8(TLS - tls::THREAD_FLAGS, 2)?;
        Ok(mem)
    }

    #[test]
    fn scene_members_follow_the_current_worker_bank() -> Result<()> {
        let mut mem = inputs()?;
        for (offset, resource) in [(0, A), (8, B), (24, C), (32, A)] {
            mem.put_u64(mem.g(SCENE_ROOTS) + offset, resource)?;
        }
        assert_eq!(scene_member(&mem, TLS, 0)?, A as usize);
        assert_eq!(scene_member(&mem, TLS, 8)?, B as usize);
        mem.put_u8(TLS - tls::THREAD_FLAGS, 2)?;
        assert_eq!(scene_member(&mem, TLS, 0)?, C as usize);
        assert_eq!(scene_member(&mem, TLS, 8)?, A as usize);
        mem.put_u32(mem.g(PARITY), 1)?;
        assert_eq!(scene_member(&mem, TLS, 8)?, B as usize);
        Ok(())
    }

    #[test]
    fn targets_keep_repeated_defaults_and_filter_unregistered_resources() -> Result<()> {
        let mut mem = inputs()?;
        let check = |mem: &FakeMemory, expected: &[u64]| -> Result<()> {
            let mut keys = vec![];
            let count = declare_targets(mem, |key, range, access| {
                assert_eq!((range, access), (WHOLE, 0x83));
                keys.push(key);
                Ok(())
            })?;
            assert_eq!(count, expected.len());
            assert_eq!(keys, expected);
            Ok(())
        };
        mem.put_u64(mem.g(DEFAULT_TEXTURE), B)?;
        assert!(declare_targets(&mem, |_, _, _| panic!("missing wrapper")).is_err());
        mem.put_u64(mem.g(TARGET), FIRST as u64)?;
        mem.put_u64(FIRST + 8, A)?;
        check(&mem, &[A, B, B, B])?;
        mem.put_u64(mem.g(OPTIONAL_TARGET), SECOND as u64)?;
        mem.put_u64(SECOND + 8, C)?;
        check(&mem, &[A, B, B, B, C])?;
        mem.write(B as usize + 0x12, &4u16.to_le_bytes())?;
        check(&mem, &[A, C])?;
        mem.put_u64(FIRST + 8, 0)?;
        mem.put_u64(SECOND + 8, 0)?;
        check(&mem, &[])?;
        Ok(())
    }

    #[test]
    fn targets_stop_at_failed_default_declaration() -> Result<()> {
        let mut mem = inputs()?;
        mem.put_u64(mem.g(TARGET), FIRST as u64)?;
        mem.put_u64(FIRST + 8, A)?;
        mem.put_u64(mem.g(DEFAULT_TEXTURE), B)?;
        let mut keys = vec![];
        let result = declare_targets(&mem, |key, _, _| {
            keys.push(key);
            ensure!(keys.len() != 3, "second default failed");
            Ok(())
        });
        assert_eq!(keys, [A, B, B]);
        assert_eq!(result.unwrap_err().to_string(), "second default failed");
        Ok(())
    }

    #[test]
    fn caller_selects_view_range_and_only_defaults_for_absent_selection() -> Result<()> {
        let mut mem = caller_inputs()?;
        let check = |mem: &FakeMemory| {
            declare_caller(mem, TLS, |key, range, access| {
                assert_eq!((key, range, access), (C, 0xBA98_7654_3210, 0x83));
                Ok(())
            })
        };
        assert_eq!(check(&mem)?, 1);
        mem.put_u8(TLS - tls::THREAD_FLAGS, 0)?;
        assert_eq!(check(&mem)?, 0);
        mem.put_u8(mem.g(REVERSE), 1)?;
        mem.put_u8(SCENE + 0x2d1c0, 1)?;
        assert_eq!(check(&mem)?, 0);
        mem.put_u64(mem.g(DEFAULT_TEXTURE), TEXTURE as u64)?;
        assert_eq!(check(&mem)?, 1);
        mem.put_u8(SCENE + 0x2d1c0, 0)?;
        mem.put_u64(SELECTION + 8, 0)?;
        assert_eq!(check(&mem)?, 0);
        mem.put_u64(SCENE + 0xa8, 0)?;
        assert_eq!(check(&mem)?, 1);
        Ok(())
    }

    #[test]
    fn caller_skips_unavailable_links_and_propagates_declaration_failures() -> Result<()> {
        for link in [ROOT + 0x38, SELECTION + 8, TEXTURE + 0x28, VIEW + 8] {
            let mut mem = caller_inputs()?;
            mem.put_u64(link, 0)?;
            assert_eq!(
                declare_caller(&mem, TLS, |_, _, _| panic!("absent link"))?,
                0
            );
        }
        let mut mem = caller_inputs()?;
        assert!(declare_caller(&mem, TLS, |_, _, _| anyhow::bail!("declare failed")).is_err());
        mem.write(mem.g(CAPACITY), &2u16.to_le_bytes())?;
        assert_eq!(
            declare_caller(&mem, TLS, |_, _, _| panic!("outside capacity"))?,
            0
        );
        Ok(())
    }

    #[test]
    fn order_ranges_lanes_and_parity() -> Result<()> {
        let mut mem = inputs()?;
        assert_eq!(
            collect(&mem)?,
            [(A, WHOLE, 0x87), (B, WHOLE, 0x83), (C, WHOLE, 0x83)]
        );
        mem.put_u32(mem.g(SERIAL), 3)?;
        mem.put_u8(mem.g(REVERSE), 1)?;
        assert_eq!(collect(&mem)?, [(B, WHOLE, 0x87)]);
        mem.put_u8(mem.g(REVERSE), 0)?;
        mem.put_u32(RING + 0x18, 2)?;
        mem.put_u8(TLS - tls::THREAD_FLAGS, 4)?;
        mem.put_u32(PTR, 5)?;
        mem.put_u8(mem.g(SECOND_ENABLED) + 1, 1)?;
        assert_eq!(collect(&mem)?, [(C, WHOLE, 0x87), (C, WHOLE, 0x83)]);
        mem.put_u32(mem.g(PARITY), 1)?;
        assert_eq!(collect(&mem)?.len(), 3);
        Ok(())
    }

    #[test]
    fn mapped_tickets_wrap_before_modulo() -> Result<()> {
        let mut mem = inputs()?;
        mem.put_u32(RING + 0x18, 3)?;
        mem.put_u64(RING + 0x20, (1u64 << 32) | u64::from(u32::MAX))?;
        assert_eq!(rotating(&mem, TLS)?, B as usize);
        mem.put_u32(mem.g(SERIAL), 1)?;
        assert_eq!(rotating(&mem, TLS)?, A as usize);
        mem.put_u32(RING + 0x18, 1)?;
        assert_eq!(rotating(&mem, TLS)?, B as usize);
        Ok(())
    }

    #[test]
    fn absence_exact_gates_and_registration_bounds() -> Result<()> {
        let mut mem = inputs()?;
        mem.write(A as usize + 0x12, &0u16.to_le_bytes())?;
        mem.write(mem.g(CAPACITY), &2u16.to_le_bytes())?;
        assert_eq!(collect(&mem)?, [(B, WHOLE, 0x83)]);
        mem.put_u8(mem.g(FIRST_ENABLED), 2)?;
        assert!(collect(&mem)?.is_empty());
        mem.put_u8(mem.g(FIRST_ENABLED), 1)?;
        mem.put_u8(mem.g(FIRST_READY), 0)?;
        mem.write(mem.g(CAPACITY), &3u16.to_le_bytes())?;
        mem.put_u64(ROOT + 8, 0)?;
        assert!(collect(&mem)?.is_empty());
        mem.put_u8(mem.g(FIRST_READY), 1)?;
        mem.put_u64(FIRST + 0x18, 0)?;
        mem.put_u64(mem.g(SHELL), 0)?;
        mem.put_u64(mem.g(SECOND_ROOT), 0)?;
        assert!(collect(&mem)?.is_empty());
        Ok(())
    }

    #[test]
    fn declaration_failure_stops_before_later_inputs() -> Result<()> {
        let mem = inputs()?;
        let mut keys = vec![];
        let result = declare(&mem, TLS, |key, _, _| {
            keys.push(key);
            ensure!(key != B, "second declaration failed");
            Ok(())
        });
        assert_eq!(keys, [A, B]);
        assert_eq!(result.unwrap_err().to_string(), "second declaration failed");
        Ok(())
    }
}
