//! Worker-selected hair constants and skin texture for the reveal passes.
use super::{water_inputs, water_patch_record};
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

const HAIR_ID: u32 = 0x0C37_AB04;
const HAIR_SHELL: u32 = 0x0C37_AB18;
const SKIN_ID: u32 = 0x0C37_C5EA;
const SKIN_SHELL: u32 = 0x0C37_C600;

fn selected(
    m: &dyn TitleMemory,
    tls: usize,
    slot: u16,
    semantic: u32,
    shell: u32,
) -> Result<usize> {
    let id = m.u16_at(m.global(semantic))?;
    ensure!(
        slot != 0 && id >> 2 == slot,
        "reveal slot {slot} mismatched {semantic:08X} semantic ID {id:#x}"
    );
    let row = water_inputs::rotating_shell(m, tls, shell)?;
    ensure!(row != 0, "reveal slot {slot} missing {shell:08X} row");
    Ok(row)
}

/// 00933DFE..00933E84 selects the record. 06F6C6E5..06F6C70C stores
/// four consecutive 32-byte blocks at its backing address.
pub(crate) fn reveal_hair(
    m: &dyn TitleMemory,
    tls: usize,
    slot: u16,
    expected: Option<usize>,
) -> Result<Vec<u8>> {
    let row = selected(m, tls, slot, HAIR_ID, HAIR_SHELL)?;
    if let Some(record) = expected {
        ensure!(
            record == row,
            "reveal hair F{slot} stale record {record:#x}, selected {row:#x}"
        );
    }
    Ok(water_patch_record::address_prefix::<128>(m, row)?.to_vec())
}

/// 00933B32..00933BAD reads the selected child's primary sampled view.
pub(crate) fn reveal_skin_record(
    m: &dyn TitleMemory,
    tls: usize,
    slot: u16,
) -> Result<(usize, usize)> {
    let child = selected(m, tls, slot, SKIN_ID, SKIN_SHELL)?;
    let address = child.checked_add(0x28).context("reveal skin view overflow")?;
    let view = usize::try_from(m.u64_at(address)?).context("reveal skin view pointer width")?;
    ensure!(view != 0, "reveal skin B{slot} missing view on {child:#x}");
    Ok((child, view))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const TLS: usize = 0x50000;
    const SHELL: usize = 0x20000;
    const ROW: usize = 0x30000;

    fn fixture(id: u32, shell: u32) -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.write(m.g(id), &((17u16 << 2) | 3).to_le_bytes())?;
        m.put_u64(m.g(shell), SHELL as u64)?;
        m.put_u64(SHELL + 8, ROW as u64)?;
        m.put_u32(m.g(0x0E7C_53BC), 1)?;
        Ok(m)
    }

    #[test]
    fn hair_requires_selected_record_and_copies_all_four_blocks() -> Result<()> {
        let mut m = fixture(HAIR_ID, HAIR_SHELL)?;
        let bytes: [u8; 128] = std::array::from_fn(|i| i as u8);
        m.put_u64(ROW + 0x18, 0x40000)?;
        m.write(0x40000, &bytes)?;
        assert_eq!(reveal_hair(&m, TLS, 17, None)?, bytes);
        assert_eq!(reveal_hair(&m, TLS, 17, Some(ROW))?, bytes);
        assert!(reveal_hair(&m, TLS, 17, Some(ROW + 8)).is_err());
        assert!(reveal_hair(&m, TLS, 18, None).is_err());
        m.put_u64(ROW + 0x18, 0)?;
        assert!(reveal_hair(&m, TLS, 17, None).is_err());
        Ok(())
    }

    #[test]
    fn skin_requires_selected_child_and_its_nonnull_view() -> Result<()> {
        let mut m = fixture(SKIN_ID, SKIN_SHELL)?;
        m.put_u64(ROW + 0x28, 0x40000)?;
        assert_eq!(reveal_skin_record(&m, TLS, 17)?, (ROW, 0x40000));
        assert!(reveal_skin_record(&m, TLS, 16).is_err());
        m.write(m.g(SKIN_ID), &0u16.to_le_bytes())?;
        assert!(reveal_skin_record(&m, TLS, 0).is_err());
        m.write(m.g(SKIN_ID), &(17u16 << 2).to_le_bytes())?;
        m.put_u64(ROW + 0x28, 0)?;
        assert!(reveal_skin_record(&m, TLS, 17).is_err());
        m.put_u64(SHELL + 8, u64::MAX)?;
        assert!(reveal_skin_record(&m, TLS, 17).is_err());
        m.put_u64(SHELL + 8, 0)?;
        assert!(reveal_skin_record(&m, TLS, 17).is_err());
        Ok(())
    }
}
