//! 063509E0 scoped transient model selection for cascade draws.
use super::{DrawParams, Result, TitleMemory, caster_array, services};
use crate::native_geometry::{resource_access_entry, transient_publish::RawMemory};
use anyhow::{Context, ensure};

struct Inputs {
    field_228: u32,
    local: u64,
    slot: u16,
    selected: u64,
}

fn inputs(m: &dyn TitleMemory, obj: usize) -> Result<Option<Inputs>> {
    // Both branches reach 0635121C before 0198C9D0 or any scope setup.
    if m.u8_at(obj + 0x2f4)? & 2 != 0 {
        return Ok(None);
    }
    let field_228 = m.u32_at(obj + 0x228)?;
    if field_228 == 0 {
        return Ok(None);
    }

    // Snapshot for the pending owner. 06350A62 bypasses the lookup on zero.
    let slot = m.u16_at(m.global(0x0bf71c18))?;
    let local = m.u64_at(obj + 0x290)?;
    let selected = if slot == 0 {
        0
    } else if local != 0 {
        local
    } else {
        let fallback = m.global_ptr(0x0c16b418)?;
        if fallback == 0 {
            0
        } else {
            m.u64_at(fallback + 0x28)?
        }
    };
    Ok(Some(Inputs {
        field_228,
        local,
        slot,
        selected,
    }))
}

pub(super) fn select(
    m: &dyn TitleMemory,
    tls: usize,
    obj: usize,
    p: DrawParams,
) -> Result<Option<usize>> {
    let Some(i) = inputs(m, obj)? else {
        return Ok(None);
    };
    let flags = m.u8_at(obj + 0x2f4)?;
    // 06350B32..B63 declares the shared view before selecting the source.
    let image = services::job_env()?.image;
    let state = sv_frame::thread_render_state::current().context("missing transient state")?;
    if m.u16_at(m.global(0xc14efa0))? != 0 {
        let table = m.global_ptr(0xcde6b10)?;
        ensure!(table != 0, "missing transient shared table");
        let record = m.u64_at(table + 8)? as usize;
        if record != 0
            && m.u16_at(record + 0x12)?.wrapping_sub(1) < m.u16_at(m.global(0xe7bbc50))?
        {
            RawMemory(image).put_u8(state + 0x12124, 1)?;
            // SAFETY: the live title record passed the renderer registry range check.
            let access = unsafe {
                resource_access_entry::skylinevice_render_state_declare_access(
                    state,
                    0,
                    record,
                    0xffff_ffff_ffff,
                    0x81,
                    image,
                )
            };
            ensure!(
                access.handled == 1,
                "transient resource declaration declined"
            );
        }
    }
    // 06350FFE..06351015 passes selector zero even on a worker lane.
    let source = caster_array::first_source(m, tls, obj, 0)?;
    let profile_override = flags & 1 != 0 && m.u8_at(tls - 0x11fe)? == 1;
    ensure!(
        !profile_override && flags & 4 == 0,
        "transient obj={obj:x} input={} kind={} view={:x} +228={:x} +290={:x} slot={:x} selected={:x} flags={flags:x} profile_override={profile_override} source={source:x?}",
        p.input,
        p.kind,
        p.view_kind,
        i.field_228,
        i.local,
        i.slot,
        i.selected
    );
    Ok(if m.u64_at(obj + 8)? == 0 {
        None
    } else {
        source.map(|(base, _)| base)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn transient_only_exits_before_scope_for_disabled_or_zero_field() -> Result<()> {
        let mut m = FakeMemory::default();
        let obj = 0x10000;
        assert!(inputs(&m, obj)?.is_none());
        m.put_u32(obj + 0x228, 0x8000_0000)?;
        m.put_u8(obj + 0x2f4, 2)?;
        assert!(inputs(&m, obj)?.is_none());
        m.put_u8(obj + 0x2f4, 0xfd)?;
        assert_eq!(inputs(&m, obj)?.unwrap().selected, 0);
        Ok(())
    }

    #[test]
    fn transient_prefers_local_then_shared_when_slot_enabled() -> Result<()> {
        let mut m = FakeMemory::default();
        let obj = 0x10000;
        m.put_u32(obj + 0x228, 1)?;
        m.write(m.g(0x0bf71c18), &0x100u16.to_le_bytes())?;
        assert_eq!(inputs(&m, obj)?.unwrap().selected, 0);
        m.put_u64(m.g(0x0c16b418), 0x20000)?;
        m.put_u64(0x20028, 0x30000)?;
        assert_eq!(inputs(&m, obj)?.unwrap().selected, 0x30000);
        m.put_u64(obj + 0x290, 0x40000)?;
        assert_eq!(inputs(&m, obj)?.unwrap().selected, 0x40000);
        m.write(m.g(0x0bf71c18), &[0, 0])?;
        assert_eq!(inputs(&m, obj)?.unwrap().selected, 0);
        Ok(())
    }
}
