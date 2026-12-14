//! Kind 1 level candidates at 0640912A..064091C2 and 0640C7AB/0640C8DD.
//! Preserve unknown virtual predicates as unresolved. Only the observed
//! 00D53660 implementation proceeds to the type and level selection.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

#[path = "rt_level_drawable.rs"]
mod drawable;
pub(crate) use drawable::resident_type_one;

// Direct 063F868E call (r8d = 0). The alternate branch at 0640AF35
// consumes the child through a different owner. Do not feed it twice.
pub(super) fn registers(m: &dyn TitleMemory, flags: u64) -> Result<bool> {
    Ok(flags & (1 << 55) == 0
        || m.u32_at(m.global(0x0bdb_7b0c))? >= m.u32_at(m.global(0x0bdc_a9c4))?
        || m.u32_at(m.global(0x0bdb_7e40))?
            >= if m.u8_at(m.global(0x0bdc_a9c0))? != 0 {
                0x400
            } else {
                0x180
            })
}

pub(super) fn visit_registered(
    m: &dyn TitleMemory,
    flags: u64,
    children: &[Candidate],
    mut visit: impl FnMut(&Candidate, super::rt_parts::DrawSet) -> Result<()>,
    mut failed: impl FnMut(anyhow::Error),
) {
    match registers(m, flags) {
        Ok(true) => {}
        Ok(false) => return,
        Err(e) => return failed(e),
    }
    for child in children {
        let set = match child.selected {
            Some((0, 0)) => drawable::type_zero(m, child.child),
            Some((1, 1)) => drawable::type_one(m, child.child),
            // 064092AA and 06409554 exclude types 4..9 at level 3.
            // Other paths remain in the parent batch for later handling.
            _ => continue,
        };
        if let Err(e) = set.and_then(|selected| match selected {
            Some(set) => visit(child, set),
            None => Ok(()),
        }) {
            failed(e.context(format!("child {:#x}", child.child)));
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Candidate {
    pub(super) group_ordinal: u32,
    pub(super) child_ordinal: u32,
    pub(super) child: usize,
    pub(super) method: usize,
    /// The vtable type at -14h and child mode at +3Ch, after slot 68h.
    pub(super) selected: Option<(u32, u8)>,
}

fn field(base: usize, offset: usize, width: usize) -> Result<usize> {
    ensure!(base != 0, "null RT level base at +{offset:#x}");
    let at = base
        .checked_add(offset)
        .context("RT level offset overflow")?;
    at.checked_add(width - 1)
        .context("RT level read overflow")?;
    Ok(at)
}

fn entry(m: &dyn TitleMemory, array: usize, ordinal: u32) -> Result<usize> {
    let offset = (ordinal as usize)
        .checked_mul(8)
        .context("RT level array overflow")?;
    Ok(m.u64_at(field(array, offset, 8)?)? as usize)
}

pub(super) fn candidates(m: &dyn TitleMemory, object: usize) -> Result<Vec<Candidate>> {
    let mut out = Vec::new();
    let count = m.u32_at(field(object, 0x844, 4)?)?;
    if count == 0 {
        return Ok(out);
    }
    let groups = m.u64_at(field(object, 0x848, 8)?)? as usize;
    for group_ordinal in 0..count {
        let group = entry(m, groups, group_ordinal)?;
        if group == 0 {
            continue;
        }
        let children = m.u32_at(field(group, 0x14, 4)?)?;
        if children == 0 {
            continue;
        }
        // The group table holds pointers, but each group's child array is inline.
        let array = field(group, 0x18, 8)?;
        for child_ordinal in 0..children {
            let child = entry(m, array, child_ordinal)?;
            if child == 0 || m.u8_at(field(child, 0x5e, 1)?)? & 0x10 == 0 {
                continue;
            }
            let vtable = m.u64_at(field(child, 0, 8)?)? as usize;
            let target = m.u64_at(field(vtable, 0x68, 8)?)? as usize;
            let method = target.checked_sub(m.global(0)).with_context(|| {
                format!("RT level child {child:#x} method {target:#x} below image")
            })?;
            let selected = if method == 0x00d5_3660 {
                let mode = m.u8_at(field(child, 0x3c, 1)?)?;
                if mode == 2 || m.u64_at(field(child, 0x18, 8)?)? == 0 {
                    continue;
                }
                let tag = vtable
                    .checked_sub(0x14)
                    .context("RT level type underflow")?;
                Some((m.u32_at(tag)?, mode))
            } else {
                None
            };
            out.push(Candidate {
                selected,
                group_ordinal,
                child_ordinal,
                child,
                method,
            });
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const OBJECT: usize = 0x10000;
    const GROUPS: usize = 0x20000;
    const GROUP: usize = 0x30000;
    const CHILD: usize = 0x40000;
    const VTABLE: usize = 0x50000;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u32(OBJECT + 0x844, 1)?;
        m.put_u64(OBJECT + 0x848, GROUPS as u64)?;
        m.put_u64(GROUPS, GROUP as u64)?;
        m.put_u32(GROUP + 0x14, 1)?;
        m.put_u64(GROUP + 0x18, CHILD as u64)?;
        m.put_u8(CHILD + 0x5e, 0x90)?;
        m.put_u64(CHILD, VTABLE as u64)?;
        m.put_u64(VTABLE + 0x68, m.g(0x123456) as u64)?;
        Ok(m)
    }

    #[test]
    fn registration_uses_queue_flag_then_live_thresholds() -> Result<()> {
        let mut m = FakeMemory::default();
        assert!(registers(&m, 0)?);
        m.put_u32(m.g(0x0bdb_7b0c), 0)?;
        m.put_u32(m.g(0x0bdc_a9c4), 1)?;
        m.put_u32(m.g(0x0bdb_7e40), 0x180)?;
        m.put_u8(m.g(0x0bdc_a9c0), 0)?;
        assert!(registers(&m, 1 << 55)?);
        m.put_u8(m.g(0x0bdc_a9c0), 1)?;
        assert!(!registers(&m, 1 << 55)?);
        m.put_u32(m.g(0x0bdb_7b0c), 1)?;
        assert!(registers(&m, 1 << 55)?);
        Ok(())
    }

    #[test]
    fn repeated_children_and_groups_keep_their_source_ordinals() -> Result<()> {
        let mut m = fixture()?;
        m.put_u32(OBJECT + 0x844, 3)?;
        m.put_u64(GROUPS + 8, 0)?;
        m.put_u64(GROUPS + 16, GROUP as u64)?;
        m.put_u32(GROUP + 0x14, 4)?;
        m.put_u64(GROUP + 0x20, 0)?;
        m.put_u64(GROUP + 0x28, 0x60000)?;
        m.put_u8(0x6005e, 0xef)?;
        m.put_u64(GROUP + 0x30, CHILD as u64)?;
        let expected = |group_ordinal, child_ordinal| Candidate {
            group_ordinal,
            child_ordinal,
            child: CHILD,
            method: 0x123456,
            selected: None,
        };
        assert_eq!(
            candidates(&m, OBJECT)?,
            [
                expected(0, 0),
                expected(0, 3),
                expected(2, 0),
                expected(2, 3),
            ]
        );
        Ok(())
    }

    #[test]
    fn slot_68_filters_disabled_modes_and_missing_owners() -> Result<()> {
        let mut m = fixture()?;
        m.put_u64(VTABLE + 0x68, m.g(0x00d5_3660) as u64)?;
        m.put_u8(CHILD + 0x3c, 2)?;
        assert!(candidates(&m, OBJECT)?.is_empty());
        m.put_u8(CHILD + 0x3c, 1)?;
        m.put_u64(CHILD + 0x18, 0)?;
        assert!(candidates(&m, OBJECT)?.is_empty());
        m.put_u64(CHILD + 0x18, 1)?;
        m.put_u32(VTABLE - 0x14, 3)?;
        assert_eq!(candidates(&m, OBJECT)?[0].selected, Some((3, 1)));
        Ok(())
    }

    #[test]
    fn missing_method_is_an_error_only_for_eligible_children() -> Result<()> {
        let mut m = fixture()?;
        m.put_u64(VTABLE + 0x68, (m.g(0) - 1) as u64)?;
        assert!(candidates(&m, OBJECT).is_err());
        m.put_u64(CHILD, 0)?;
        assert!(candidates(&m, OBJECT).is_err());
        m.put_u8(CHILD + 0x5e, 0)?;
        assert!(candidates(&m, OBJECT)?.is_empty());
        Ok(())
    }

    #[test]
    fn empty_lists_skip_storage_and_wrapping_addresses_fail() -> Result<()> {
        let mut m = fixture()?;
        m.put_u64(OBJECT + 0x848, u64::MAX - 6)?;
        assert!(candidates(&m, OBJECT).is_err());
        m.put_u32(OBJECT + 0x844, 0)?;
        assert!(candidates(&m, OBJECT)?.is_empty());
        assert!(candidates(&m, usize::MAX - 0x844).is_err());
        Ok(())
    }
}
