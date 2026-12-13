//! Engine inputs to the CS2312 meshlet dispatch (003130C2..003133A2).
//! Resolution only. The dispatch owner rebases textures and owns epoch stores.
use super::title_mem::TitleMemory;
use anyhow::{Result, ensure};

fn span(base: usize, len: usize) -> Result<usize> {
    ensure!(
        base >= 0x10000 && len != 0 && base.checked_add(len).is_some(),
        "invalid meshlet input range {base:#x}+{len:#x}"
    );
    Ok(base)
}

/// Return the source range for native ownership lookup without copying the VB.
pub(super) fn vertex(mem: &dyn TitleMemory, geometry: usize) -> Result<(usize, u64)> {
    let vb = span(mem.u64_at(span(geometry, 0x10)? + 8)? as usize, 0x20)?;
    let count = u64::from(mem.u32_at(vb + 8)?);
    let stride = u64::from(mem.u16_at(vb + 0xC)? & 0xFFF);
    let bytes = count * stride;
    // The title reads vb+18 for the console address. Native ownership is keyed by vb itself.
    ensure!(bytes != 0, "empty meshlet vertex range");
    Ok((vb, bytes))
}

/// 01351EC0..01351F2B selects the extra prebuilt record after the k3 entries.
/// 01352392 uses the compute USER index from the selected pass's bind list.
pub(super) fn material(
    mem: &dyn TitleMemory,
    set: usize,
    effect: usize,
    pass: usize,
) -> Result<(u8, Vec<u8>)> {
    span(set, 0x38)?;
    span(effect, 0xCFE)?;
    let layout = span(mem.u64_at(effect)? as usize, 0x6C)?;
    let passes = usize::from(mem.u16_at(layout + 0x68)?);
    ensure!(
        pass < passes,
        "meshlet material pass {pass} outside {passes} layout passes"
    );
    let starts = span(mem.u64_at(layout + 0x58)? as usize, 2 * passes)?;
    let start = usize::from(mem.u16_at(starts + 2 * pass)?);
    let len = usize::from(mem.u16_at(layout + 0x6A)?);
    ensure!(
        start < len,
        "meshlet bind list offset {start} outside {len} bytes"
    );
    let lists = span(mem.u64_at(layout + 0x60)? as usize, len)?;
    let id = mem.u8_at(lists + start)?;
    ensure!(
        (0x80..0xFF).contains(&id),
        "meshlet bind id {id:#x} is not a compute scalar"
    );

    let bytes = 4 * usize::from(mem.u8_at(effect + 0xCFD)?);
    ensure!(bytes >= 16, "meshlet material needs 16 bytes, got {bytes}");
    let offset = 16 * usize::from(mem.u8_at(layout)?);
    let prebuilt = span(mem.u64_at(set + 0x30)? as usize, offset + 16)?;
    let mut address = [0; 8];
    mem.read_gpu_input(prebuilt + offset, &mut address)?;
    let source = span(u64::from_le_bytes(address) as usize, bytes)?;
    let mut payload = vec![0; bytes];
    mem.read_gpu_input(source, &mut payload)?;
    Ok((id & 0x7F, payload))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn vertex_masks_flags_and_preserves_wide_length() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_u64(0x10008, 0x20000)?;
        mem.put_u32(0x20008, 0x1000_0001)?;
        mem.put_u32(0x2000C, 0xF020)?;
        mem.put_u64(0x20018, 0x30000)?;
        assert_eq!(vertex(&mem, 0x10000)?, (0x20000, 0x2_0000_0020));
        mem.put_u32(0x2000C, 0xF000)?;
        assert!(vertex(&mem, 0x10000).is_err());
        mem.put_u64(0x10008, 0)?;
        assert!(vertex(&mem, 0x10000).is_err());
        assert!(vertex(&mem, usize::MAX).is_err());
        Ok(())
    }

    const SET: usize = 0x11000;
    const EFFECT: usize = 0x22000;
    const LAYOUT: usize = 0x33000;

    fn fixture() -> Result<FakeMemory> {
        let mut mem = FakeMemory::default();
        mem.put_u64(SET, EFFECT as u64)?;
        mem.put_u64(SET + 0x30, 0x44000)?;
        mem.put_u64(EFFECT, LAYOUT as u64)?;
        mem.put_u8(EFFECT + 0xCFD, 5)?;
        mem.put_u8(LAYOUT, 2)?;
        mem.put_u64(LAYOUT + 0x58, 0x55000)?;
        mem.put_u64(LAYOUT + 0x60, 0x66000)?;
        mem.put_u32(LAYOUT + 0x68, 2 | (8 << 16))?;
        mem.put_u32(0x55000, 4 << 16)?;
        mem.write(0x66000, &[0xFF, 0, 0, 0, 0x93, 1, 0, 0])?;
        mem.put_u64(0x44020, 0x77000)?;
        mem.put_u64(0x44028, 0xABCD)?;
        mem.write(0x77000, &[0xA5; 20])?;
        Ok(mem)
    }

    #[test]
    fn selected_compute_payload_is_owned_and_epoch_untouched() -> Result<()> {
        let mut mem = fixture()?;
        let before = mem.bytes.clone();
        let (index, bytes) = material(&mem, SET, EFFECT, 1)?;
        assert_eq!(mem.bytes, before);
        mem.put_u8(0x77000, 0)?;
        assert_eq!(index, 0x13);
        assert_eq!(bytes, [0xA5; 20]);
        mem.put_u8(0x66004, 0x80)?;
        mem.put_u8(EFFECT + 0xCFD, 4)?;
        let mut expected = vec![0xA5; 16];
        expected[0] = 0;
        assert_eq!(material(&mem, SET, EFFECT, 1)?, (0, expected));
        Ok(())
    }

    #[test]
    fn rejects_wrong_stage_truncated_lists_and_invalid_payloads() -> Result<()> {
        let mut mem = fixture()?;
        assert!(material(&mem, SET, EFFECT, 0).is_err());
        assert!(material(&mem, SET, EFFECT, usize::MAX).is_err());
        mem.put_u8(0x66004, 0x7F)?;
        assert!(material(&mem, SET, EFFECT, 1).is_err());
        mem.put_u8(0x66004, 0xFE)?;
        mem.put_u8(LAYOUT + 0x6A, 4)?;
        assert!(material(&mem, SET, EFFECT, 1).is_err());
        mem.put_u8(LAYOUT + 0x6A, 8)?;
        mem.put_u8(EFFECT + 0xCFD, 3)?;
        assert!(material(&mem, SET, EFFECT, 1).is_err());
        mem.put_u8(EFFECT + 0xCFD, 4)?;
        for invalid in [0, u64::MAX - 8] {
            mem.put_u64(0x44020, invalid)?;
            assert!(material(&mem, SET, EFFECT, 1).is_err());
        }
        Ok(())
    }
}
