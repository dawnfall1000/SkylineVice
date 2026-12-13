//! Compute material F slots in the prebuilt path, ELF 01352057..013520DB.
use super::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

fn span(base: usize, len: usize) -> Result<usize> {
    ensure!(
        base >= 0x10000 && base.checked_add(len).is_some(),
        "invalid meshlet constant range {base:#x}+{len:#x}"
    );
    Ok(base)
}

/// Read the final binding of one F slot. Epoch publication belongs to dispatch.
pub(super) fn selected(
    mem: &dyn TitleMemory,
    set: usize,
    pass: usize,
    slot: u16,
) -> Result<Vec<u8>> {
    span(set, 0x38)?;
    let effect = span(mem.u64_at(set)? as usize, 8)?;
    let layout = span(mem.u64_at(effect)? as usize, 0x6C)?;
    let passes = usize::from(mem.u16_at(layout + 0x68)?);
    ensure!(pass < passes, "meshlet constant pass {pass} outside {passes} passes");
    let starts = span(mem.u64_at(layout + 0x58)? as usize, 2 * passes)?;
    let start = usize::from(mem.u16_at(starts + 2 * pass)?);
    let len = usize::from(mem.u16_at(layout + 0x6A)?);
    let lists = span(mem.u64_at(layout + 0x60)? as usize, len)?;

    // {id, flag, nA, A[nA], nD, D[nD]}. Starts may alias across passes.
    ensure!(start + 3 <= len, "truncated meshlet pass {pass} header");
    let count_at = start + 3 + usize::from(mem.u8_at(lists + start + 2)?);
    ensure!(count_at < len, "truncated meshlet pass {pass} texture list");
    let count = usize::from(mem.u8_at(lists + count_at)?);
    let first = count_at + 1;
    ensure!(first + count <= len, "truncated meshlet pass {pass} constant list");

    let k3 = usize::from(mem.u8_at(layout)?);
    let ids = span(mem.u64_at(layout + 0x28)? as usize, 2 * k3)?;
    let sizes = span(mem.u64_at(layout + 0x18)? as usize, 2 * k3)?;
    let mut last = None;
    for i in first..first + count {
        let k = usize::from(mem.u8_at(lists + i)?);
        ensure!(k < k3, "meshlet pass {pass} constant {k} outside {k3} entries");
        let id = mem.u16_at(ids + 2 * k)?;
        if id == 0 || id >> 2 != slot {
            continue;
        }
        let bytes = usize::from(mem.u16_at(sizes + 2 * k)?);
        if bytes != 0 {
            last = Some((k, bytes & !15));
        }
    }
    let (k, bytes) = last.with_context(|| format!("meshlet pass {pass} missing F slot {slot}"))?;
    ensure!(bytes != 0, "meshlet pass {pass} F slot {slot} has no full constant vector");
    let records = span(mem.u64_at(set + 0x30)? as usize, 16 * (k + 1))?;
    let mut pointer = [0; 8];
    mem.read_gpu_input(records + 16 * k, &mut pointer)?;
    let source = span(u64::from_le_bytes(pointer) as usize, bytes)?;
    let mut payload = vec![0; bytes];
    mem.read_gpu_input(source, &mut payload)?;
    Ok(payload)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const SET: usize = 0x11000;
    const LAYOUT: usize = 0x33000;
    const LISTS: usize = 0x66000;

    fn fixture() -> Result<FakeMemory> {
        let mut mem = FakeMemory::default();
        mem.put_u64(SET, 0x22000)?;
        mem.put_u64(SET + 0x30, 0x44000)?;
        mem.put_u64(0x22000, LAYOUT as u64)?;
        mem.put_u8(LAYOUT, 4)?;
        mem.put_u64(LAYOUT + 0x18, 0x77000)?;
        mem.put_u64(LAYOUT + 0x28, 0x88000)?;
        mem.put_u64(LAYOUT + 0x58, 0x55000)?;
        mem.put_u64(LAYOUT + 0x60, LISTS as u64)?;
        mem.put_u32(LAYOUT + 0x68, 2 | (14 << 16))?;
        mem.put_u32(0x55000, 4 << 16)?;
        mem.write(LISTS + 4, &[0x93, 1, 2, 0, 1, 4, 2, 0, 1, 3])?;
        mem.write(0x77000, &[35, 0, 16, 0, 16, 0, 0, 0])?;
        mem.write(0x88000, &[13, 0, 0, 0, 15, 0, 12, 0])?;
        mem.put_u64(0x44000, 0x99000)?;
        mem.put_u64(0x44008, 0x1234)?;
        mem.put_u64(0x44020, 0xAA000)?;
        mem.write(0x99000, &[0xA5; 35])?;
        mem.write(0xAA000, &[0x5A; 16])?;
        Ok(mem)
    }

    #[test]
    fn list_order_selects_last_write_and_rounds_down_without_stamp() -> Result<()> {
        let mut mem = fixture()?;
        let before = mem.bytes.clone();
        assert_eq!(selected(&mem, SET, 1, 3)?, [0xA5; 32]);
        assert_eq!(mem.bytes, before);
        mem.write(LISTS + 10, &[0, 2])?;
        assert_eq!(selected(&mem, SET, 1, 3)?, [0x5A; 16]);
        Ok(())
    }

    #[test]
    fn missing_slot_and_malformed_lists_fail_even_after_a_match() -> Result<()> {
        let mut mem = fixture()?;
        assert!(selected(&mem, SET, 1, 0).is_err());
        assert!(selected(&mem, SET, 1, 4).is_err());
        assert!(selected(&mem, SET, 2, 3).is_err());
        for len in [4, 6, 9, 13] {
            mem.put_u8(LAYOUT + 0x6A, len)?;
            assert!(selected(&mem, SET, 1, 3).is_err());
        }
        mem.put_u8(LAYOUT + 0x6A, 14)?;
        mem.put_u8(LISTS + 13, 4)?;
        assert!(selected(&mem, SET, 1, 3).is_err());
        Ok(())
    }

    #[test]
    fn invalid_winning_record_does_not_fall_back() -> Result<()> {
        let mut mem = fixture()?;
        mem.put_u8(0x77000, 15)?;
        assert!(selected(&mem, SET, 1, 3).is_err());
        mem.put_u8(0x77000, 35)?;
        for bad in [0, u64::MAX - 16] {
            mem.put_u64(0x44000, bad)?;
            assert!(selected(&mem, SET, 1, 3).is_err());
        }
        mem.put_u64(SET + 0x30, u64::MAX - 1)?;
        assert!(selected(&mem, SET, 1, 3).is_err());
        Ok(())
    }
}
