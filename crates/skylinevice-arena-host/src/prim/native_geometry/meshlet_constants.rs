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

struct ConstantList {
    layout: usize,
    k3: usize,
    indices: Vec<u8>,
}

fn constant_list(mem: &dyn TitleMemory, set: usize, pass: usize) -> Result<ConstantList> {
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
    let mut indices = vec![0; count];
    if count != 0 {
        mem.read(lists + first, &mut indices)?;
    }
    for &k in &indices {
        ensure!(usize::from(k) < k3, "meshlet pass {pass} constant {k} outside {k3} entries");
    }
    Ok(ConstantList { layout, k3, indices })
}

/// 01352042..01352052 stamps the extra record first. 0135215D..01352169
/// then stamps every D entry, including repeats and unbound semantics.
/// Validate the records themselves without following unused payloads.
/// The caller publishes the zero-extended epoch only after recording.
pub(super) fn epoch_targets(mem: &dyn TitleMemory, set: usize, pass: usize) -> Result<Vec<usize>> {
    let ConstantList { k3, indices, .. } = constant_list(mem, set, pass)?;
    let records = span(mem.u64_at(set + 0x30)? as usize, 16 * (k3 + 1))?;
    let mut targets = Vec::with_capacity(indices.len() + 1);
    for k in std::iter::once(k3).chain(indices.into_iter().map(usize::from)) {
        let record = records + 16 * k;
        mem.read_gpu_input(record, &mut [0; 16])?;
        targets.push(record + 8);
    }
    Ok(targets)
}

/// Read the final binding of one F slot. Epoch publication belongs to dispatch.
pub(super) fn selected(
    mem: &dyn TitleMemory,
    set: usize,
    pass: usize,
    slot: u16,
) -> Result<Vec<u8>> {
    let ConstantList { layout, k3, indices } = constant_list(mem, set, pass)?;
    let ids = span(mem.u64_at(layout + 0x28)? as usize, 2 * k3)?;
    let sizes = span(mem.u64_at(layout + 0x18)? as usize, 2 * k3)?;
    let mut last = None;
    for k in indices.into_iter().map(usize::from) {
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
    fn epoch_targets_include_extra_unbound_and_zero_length_records_without_writes() -> Result<()> {
        let mem = fixture()?;
        let before = mem.bytes.clone();
        assert_eq!(epoch_targets(&mem, SET, 0)?, [0x44048]);
        assert_eq!(epoch_targets(&mem, SET, 1)?, [0x44048, 0x44028, 0x44008, 0x44018, 0x44038]);
        assert_eq!(mem.bytes, before);
        Ok(())
    }

    #[test]
    fn epoch_targets_preserve_aliased_starts_and_duplicate_indices() -> Result<()> {
        let mut mem = fixture()?;
        mem.put_u32(0x55000, 4 | (4 << 16))?;
        mem.write(LISTS + 10, &[3, 0, 3, 0])?;
        for pass in 0..2 {
            assert_eq!(epoch_targets(&mem, SET, pass)?, [0x44048, 0x44038, 0x44008, 0x44038, 0x44008]);
        }
        Ok(())
    }

    #[test]
    fn epoch_targets_reject_truncated_lists_and_invalid_record_spans() -> Result<()> {
        let mut mem = fixture()?;
        assert!(epoch_targets(&mem, SET, 2).is_err());
        for len in [4, 6, 9, 13] {
            mem.put_u8(LAYOUT + 0x6A, len)?;
            assert!(epoch_targets(&mem, SET, 1).is_err());
        }
        mem.put_u8(LAYOUT + 0x6A, 14)?;
        mem.put_u8(LISTS + 13, 4)?;
        assert!(epoch_targets(&mem, SET, 1).is_err());
        mem.put_u8(LISTS + 13, 3)?;
        for records in [0, u64::MAX - 0x40] {
            mem.put_u64(SET + 0x30, records)?;
            assert!(epoch_targets(&mem, SET, 1).is_err());
        }
        Ok(())
    }

    #[test]
    fn epoch_targets_require_readable_stamp_bytes_even_for_unbound_entries() -> Result<()> {
        struct MissingStamp(FakeMemory);
        impl TitleMemory for MissingStamp {
            fn global(&self, va: u32) -> usize { self.0.g(va) }
            fn read(&self, address: usize, out: &mut [u8]) -> Result<()> { self.0.read(address, out) }
            fn write(&mut self, _: usize, _: &[u8]) -> Result<()> { unreachable!() }
            fn read_gpu_input(&self, address: usize, out: &mut [u8]) -> Result<()> {
                ensure!(!(address..address + out.len()).contains(&0x4401f), "unreadable stamp");
                self.0.read(address, out)
            }
        }
        let mem = MissingStamp(fixture()?);
        assert_eq!(epoch_targets(&mem, SET, 0)?, [0x44048]);
        assert!(epoch_targets(&mem, SET, 1).unwrap_err().to_string().contains("unreadable stamp"));
        Ok(())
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
