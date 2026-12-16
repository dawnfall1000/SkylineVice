//! Directional reveal samples selected at 0092FC99 and 00932C32..00932CEA.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, bail, ensure};

const INDEXED: u32 = 0x42B2_34AF;
const FIXED: u32 = 0x0165_AF8A;
const DEFAULT: u32 = 0x0E76_9EE8;
const INDEX: u32 = 0x0E6B_6FEC;
const AUX: u32 = 0x0C16_7830;

pub(super) fn select(m: &dyn TitleMemory, hash: u32, slot: u16) -> Result<(usize, usize)> {
    let word = match hash {
        INDEXED => 0x30e, // 0299E079
        FIXED => 0x31e,   // 0299E09F
        _ => bail!("unknown directional reveal sample {hash:08X} B{slot}"),
    };
    let aux = m.global_ptr(AUX)?;
    ensure!(aux != 0, "directional reveal {hash:08X} missing auxiliary owner");
    aux.checked_add(0x31f).context("directional reveal owner overflow")?;
    let id = m.u16_at(aux + word)?;
    ensure!(
        id != 0 && id >> 2 == slot,
        "directional reveal {hash:08X} +{word:X}={id:#x} does not select B{slot}"
    );

    let active = m.u64_at(aux + 0x248)? != 0 && m.u32_at(aux + 8)? != 0;
    let wrapper = if hash == FIXED {
        ensure!(active, "directional reveal 0165AF8A B{slot} unpublished while inactive");
        let wrapper = m.u64_at(aux + 0x2e8)? as usize;
        ensure!(wrapper != 0, "directional reveal 0165AF8A B{slot} missing wrapper");
        wrapper
    } else if active {
        let index = m.u32_at(m.global(INDEX))? as i32;
        let address = (index as isize)
            .checked_mul(8)
            .and_then(|offset| (aux + 0x248).checked_add_signed(offset))
            .context("directional reveal wrapper index overflow")?;
        address.checked_add(7).context("directional reveal wrapper address overflow")?;
        m.u64_at(address)? as usize
    } else {
        0
    };
    let texture = if wrapper == 0 {
        m.global_ptr(DEFAULT)?
    } else {
        wrapper.checked_add(15).context("directional reveal child address overflow")?;
        m.u64_at(wrapper + 8)? as usize
    };
    ensure!(texture != 0, "directional reveal {hash:08X} B{slot} missing texture on {wrapper:#x}");
    Ok((wrapper, texture))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const OBJ: usize = 0x10000;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u64(m.g(AUX), OBJ as u64)?;
        m.write(OBJ + 0x30e, &((7u16 << 2) | 3).to_le_bytes())?;
        m.write(OBJ + 0x31e, &(8u16 << 2).to_le_bytes())?;
        m.put_u64(m.g(DEFAULT), 0x50000)?;
        m.put_u64(OBJ + 0x248, 0x20000)?;
        m.put_u32(OBJ + 8, 2)?;
        m.put_u64(0x20008, 0x30000)?;
        Ok(m)
    }

    #[test]
    fn inactive_only_publishes_indexed_default() -> Result<()> {
        let mut m = fixture()?;
        m.put_u64(OBJ + 0x2e8, 0x20000)?;
        for (first, count) in [(0, 1), (0x20000, 0)] {
            m.put_u64(OBJ + 0x248, first)?;
            m.put_u32(OBJ + 8, count)?;
            assert_eq!(select(&m, INDEXED, 7)?, (0, 0x50000));
            assert!(select(&m, FIXED, 8).unwrap_err().to_string().contains("unpublished"));
        }
        m.put_u64(m.g(DEFAULT), 0)?;
        assert!(select(&m, INDEXED, 7).is_err());
        Ok(())
    }

    #[test]
    fn signed_index_defaults_only_for_null_wrapper() -> Result<()> {
        let mut m = fixture()?;
        m.put_u32(m.g(INDEX), u32::MAX)?;
        m.put_u64(OBJ + 0x240, 0)?;
        assert_eq!(select(&m, INDEXED, 7)?, (0, 0x50000));
        m.put_u64(OBJ + 0x240, 0x40000)?;
        assert!(select(&m, INDEXED, 7).is_err());
        m.put_u64(0x40008, 0x60000)?;
        assert_eq!(select(&m, INDEXED, 7)?, (0x40000, 0x60000));
        m.put_u32(m.g(INDEX), i32::MIN as u32)?;
        assert!(select(&m, INDEXED, 7).is_err());
        Ok(())
    }

    #[test]
    fn fixed_requires_wrapper_and_child() -> Result<()> {
        let mut m = fixture()?;
        assert!(select(&m, FIXED, 8).is_err());
        m.put_u64(OBJ + 0x2e8, 0x40000)?;
        assert!(select(&m, FIXED, 8).is_err());
        m.put_u64(0x40008, 0x60000)?;
        assert_eq!(select(&m, FIXED, 8)?, (0x40000, 0x60000));
        assert!(select(&m, FIXED, 7).is_err());
        assert!(select(&m, INDEXED, 8).is_err());
        m.write(OBJ + 0x30e, &0u16.to_le_bytes())?;
        assert!(select(&m, INDEXED, 0).is_err());
        Ok(())
    }
}
