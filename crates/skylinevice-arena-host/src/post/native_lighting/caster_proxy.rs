//! Range 54 slot 30h selections. Preserve each proxy's own draw scope.
use super::*;
use crate::native_geometry::resource_access_entry;

fn alternate_lod(input: u32, use_proxy: bool, lod: u8) -> Option<u8> {
    // 0638A0DA..13F for jobs 23..26. Without the proxy bit the
    // shadow path retains FF. Inputs 20h and 40h bypass the low LOD exit.
    let selected = if use_proxy { lod } else { u8::MAX };
    (input & 0x60 != 0 || selected >= 5).then_some(selected)
}

// Evaluate only verified virtual predicates. Unknown methods remain pending.
fn enabled(m: &dyn TitleMemory, item: usize, gate: usize) -> Result<Option<bool>> {
    match gate {
        0x07d12110 => Ok(Some(
            m.u8_at(item + 0x29c)? & 8 == 0
                && m.u64_at(item + 0x18)? != 0
                && m.u8_at(item + 0x3c)? != 2,
        )),
        0x07d151e0 => {
            if m.u64_at(item + 0x18)? == 0 || m.u8_at(item + 0x3c)? == 2 {
                return Ok(Some(false));
            }
            let list = m.u64_at(item + 0x70)? as usize;
            ensure!(list != 0, "missing alternate member list");
            for i in 0..m.u32_at(list + 4)? as usize {
                let member = m.u64_at(list + 8 + i * 8)? as usize;
                ensure!(member != 0, "null alternate member");
                if m.u8_at(member + 0x8c)? & 7 == 2 {
                    return Ok(Some(true));
                }
            }
            Ok(Some(false))
        }
        _ => Ok(None),
    }
}

// 0638B82F snapshots the group pointer list before optional sorting.
// Gather candidate methods only. The D8h result still controls each 40h call.
fn alternate_methods(m: &dyn TitleMemory, obj: usize) -> Result<BTreeMap<(usize, usize), usize>> {
    let count = m.u32_at(obj + 0x844)? as usize;
    let groups = m.u64_at(obj + 0x848)? as usize;
    ensure!(groups != 0 || count == 0, "missing alternate group vector");
    let mut methods = BTreeMap::new();
    for index in 0..count {
        let group = m.u64_at(groups.checked_add(index * 8).context("group vector")?)? as usize;
        ensure!(group != 0, "null alternate group {index}");
        for child in 0..m.u32_at(group + 0x14)? as usize {
            let item = m.u64_at(
                group
                    .checked_add(0x18 + child * 8)
                    .context("child vector")?,
            )? as usize;
            ensure!(item != 0, "null alternate component {index}/{child}");
            if m.u8_at(item + 0x5e)? & 0x10 == 0 {
                continue;
            }
            let vt = m.u64_at(item)? as usize;
            ensure!(vt != 0, "missing alternate component vtable");
            let gate = (m.u64_at(vt + 0xd8)? as usize).wrapping_sub(m.global(0));
            let draw = (m.u64_at(vt + 0x40)? as usize).wrapping_sub(m.global(0));
            if enabled(m, item, gate)? != Some(false) {
                *methods.entry((gate, draw)).or_default() += 1;
            }
        }
    }
    Ok(methods)
}

pub(super) fn alternate(m: &dyn TitleMemory, obj: usize, p: DrawParams) -> Result<Option<String>> {
    // 0638A01D precedes even the early returns of 0638A060.
    let image = services::job_env()?.image;
    let state = thread_render_state::current().context("missing alternate render state")?;
    // SAFETY: the live slot invocation owns this thread's renderer block
    // and the mapped image for the duration of the resource declaration.
    let access = unsafe {
        resource_access_entry::skylinevice_render_state_declare_current_access(state, 0, image)
    };
    ensure!(
        access.handled == 1,
        "alternate resource declaration declined"
    );
    ensure!((23..=26).contains(&p.job), "alternate outside cascade");
    if m.u8_at(obj + 0xb06)? & 8 == 0 || m.u32_at(obj + 0x844)? == 0 {
        return Ok(None);
    }
    let use_proxy = m.u8_at(obj + 0xb08)? & 1 != 0;
    let Some(lod) = alternate_lod(p.input, use_proxy, m.u8_at(obj + 0x121)?) else {
        return Ok(None);
    };
    Ok(Some(format!(
        "alternate obj={obj:x} drawable={:x} input={:x} kind={} flags={:x} lane={:x} lod={lod} proxy_lod={use_proxy} count844={} bits={:x} methods={:x?}",
        m.u64_at(obj + 8)?,
        p.input,
        p.kind,
        p.flags,
        p.lane,
        m.u32_at(obj + 0x844)?,
        m.u64_at(obj + 0x123)?,
        alternate_methods(m, obj)
    )))
}

pub(super) fn carried(m: &dyn TitleMemory, obj: usize, p: DrawParams) -> Result<String> {
    // Even an empty 06344070 body retains the +80h and +88h callbacks.
    let drawable = m.u64_at(obj + 8)? as usize;
    let lane = (p.flags & 31).trailing_zeros();
    let mask = if drawable != 0 && lane < 5 {
        m.u32_at(drawable + 0x80 + lane as usize * 4)? & p.view_kind
    } else {
        0
    };
    let vt = m.u64_at(obj)? as usize;
    let method = |offset: usize| -> Result<usize> {
        Ok((m.u64_at(vt + offset)? as usize).wrapping_sub(m.global(0)))
    };
    Ok(format!(
        "carried obj={obj:x} drawable={drawable:x} lane={lane} override={:x} mask={mask:x} input={:x} kind={} lod={} bits={:x} callbacks={:x?} candidate={:x} table={:x} count={} index={:x}",
        p.lane,
        p.input,
        p.kind,
        m.u8_at(obj + 0x121)?,
        m.u64_at(obj + 0x123)?,
        [method(0x80)?, method(0xe8)?, method(0x148)?, method(0x88)?],
        m.u64_at(obj + 0x140)?,
        m.u64_at(obj + 0x190)?,
        m.u32_at(obj + 0x198)?,
        m.u32_at(obj + 0x19c)?
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn alternate_observes_only_eligible_children_and_keeps_multiplicity() -> Result<()> {
        let mut m = crate::native_geometry::title_mem::FakeMemory::default();
        m.put_u32(0x10844, 1)?;
        m.put_u64(0x10848, 0x20000)?;
        m.put_u64(0x20000, 0x30000)?;
        m.put_u32(0x30014, 3)?;
        m.put_u64(0x30018, 0x40000)?;
        m.put_u64(0x30020, 0x41000)?;
        m.put_u64(0x30028, 0x40000)?;
        m.put_u8(0x4005e, 0x10)?;
        m.put_u64(0x40000, 0x50000)?;
        m.put_u64(0x500d8, m.g(0x1234) as u64)?;
        m.put_u64(0x50040, m.g(0x5678) as u64)?;
        assert_eq!(
            alternate_methods(&m, 0x10000)?,
            BTreeMap::from([((0x1234, 0x5678), 2)])
        );
        Ok(())
    }

    #[test]
    fn alternate_predicates_honor_disabled_and_nested_members() -> Result<()> {
        let mut m = crate::native_geometry::title_mem::FakeMemory::default();
        m.put_u64(0x10018, 1)?;
        assert_eq!(enabled(&m, 0x10000, 0x7d12110)?, Some(true));
        m.put_u8(0x1029c, 8)?;
        assert_eq!(enabled(&m, 0x10000, 0x7d12110)?, Some(false));
        m.put_u64(0x10070, 0x20000)?;
        m.put_u32(0x20004, 2)?;
        m.put_u64(0x20008, 0x30000)?;
        m.put_u64(0x20010, 0x40000)?;
        m.put_u8(0x3008c, 6)?;
        for flags in 0..8 {
            m.put_u8(0x4008c, flags)?;
            assert_eq!(enabled(&m, 0x10000, 0x7d151e0)?, Some(flags == 2));
        }
        Ok(())
    }

    #[test]
    fn cascade_alternate_only_filters_selected_proxy_lods() {
        assert_eq!(alternate_lod(1, false, 0), Some(255));
        assert_eq!(alternate_lod(1, true, 4), None);
        assert_eq!(alternate_lod(1, true, 5), Some(5));
        assert_eq!(alternate_lod(32, true, 1), Some(1));
        assert_eq!(alternate_lod(64, true, 0), Some(0));
    }
}
