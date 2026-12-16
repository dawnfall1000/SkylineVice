//! CS123 sampled inputs and shared CS124/130 textures published by 0164DB80.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, bail, ensure};

const PARTICLE: u32 = 0x136D_4AF8;
const OPTIONAL: u32 = 0x7C60_DB1D;
const BLACK: u32 = 0x0E76_9EF0;
const CASCADE: u32 = 0x8144_66D0;
const REVEAL: u32 = 0x7826_2FB4;
const DIRECT: u32 = 0xCC18_3BB5;
const CASCADE_DEFAULT: u32 = 0x0E3D_1C30;

fn pointer(mem: &dyn TitleMemory, base: usize, offset: usize) -> Result<usize> {
    let address = base
        .checked_add(offset)
        .context("classifier texture address overflow")?;
    address
        .checked_add(7)
        .context("classifier texture pointer overflow")?;
    Ok(mem.u64_at(address)? as usize)
}

/// The selected wrapper, texture and sampled view. Direct and default
/// textures have no selected wrapper, even on a null-child fallback.
pub(super) fn cs123_sample(
    mem: &dyn TitleMemory,
    hash: u32,
    slot: u16,
) -> Result<(usize, usize, usize)> {
    let word = match hash {
        REVEAL => 0x0C03_69E8,  // 0299A98D, 00931162 (B261)
        CASCADE => 0x0C03_69EC, // 0299A9B3, 00931024 (B499)
        DIRECT => 0x0BE8_5DCA,  // 02F30010 (B484)
        _ => bail!("unknown CS123 sample {hash:08X} B{slot}"),
    };
    let id = mem.u16_at(mem.global(word))?;
    ensure!(
        id != 0 && id >> 2 == slot,
        "CS123 {hash:08X} semantic [{word:08X}]={id:#x} does not select B{slot}"
    );
    let (wrapper, texture) = if matches!(hash, CASCADE | REVEAL) {
        // 00930E41..00930EC7: sign-extend before XOR, as in water_cascades.
        let parity = mem.u32_at(mem.global(0x0BED_0A50))? as i32;
        let delta = ((parity as isize) ^ 1).checked_mul(0x3360).context("CS123 bank offset")?;
        let bank = mem.global(0x0BE8_5980).checked_add_signed(delta).context("CS123 bank address")?;
        let flags = mem.u16_at(bank.checked_add(0x61b0).context("CS123 bank flags")?)?;
        if flags & 3 != 3 {
            (0, mem.global_ptr(CASCADE_DEFAULT)?)
        } else if hash == REVEAL {
            // 00930E30 defaults only a missing wrapper. A null child
            // clears the binding instead of selecting the shared texture.
            let wrapper = pointer(mem, bank, 0x61b8)?;
            if wrapper == 0 {
                (0, mem.global_ptr(CASCADE_DEFAULT)?)
            } else {
                let child = pointer(mem, wrapper, 8)?;
                ensure!(child != 0, "reveal {hash:08X} B{slot} cleared by wrapper {wrapper:#x}");
                (wrapper, child)
            }
        } else {
            let wrapper = pointer(mem, bank, 0x61c8)?;
            ensure!(wrapper != 0, "CS123 active cascade missing wrapper at {bank:#x}+61C8");
            let child = pointer(mem, wrapper, 8)?;
            if child != 0 {
                (wrapper, child)
            } else {
                (0, mem.global_ptr(CASCADE_DEFAULT)?)
            }
        }
    } else {
        // 0092F9E2 and 02349F06 read the texture directly.
        (0, mem.global_ptr(0x0C16_1A38)?)
    };
    ensure!(texture != 0, "CS123 {hash:08X} B{slot} missing texture");
    // 0093103C: the fallback decision precedes the sampled record load.
    let record = pointer(mem, texture, 0x28)?;
    ensure!(record != 0, "CS123 {hash:08X} B{slot} missing sampled record on {texture:#x}");
    Ok((wrapper, texture, record))
}

pub(super) fn texture_source(
    mem: &dyn TitleMemory,
    hash: u32,
    slot: u16,
) -> Result<(usize, usize)> {
    let (word, cell) = match hash {
        // 0164DE7F..0164DE9A and 0164EA66..0164EA93.
        PARTICLE => (0x0C03_6AB2, 0x0D51_BC18),
        OPTIONAL => (0x0C03_6B1E, 0x0BF0_E718),
        _ => bail!("unknown shared classifier texture {hash:08X} B{slot}"),
    };
    let id = mem.u16_at(mem.global(word))?;
    ensure!(
        id != 0 && id >> 2 == slot,
        "classifier {hash:08X} semantic [{word:08X}]={id:#x} does not select B{slot}"
    );
    let wrapper = mem.global_ptr(cell)?;
    let child = if wrapper == 0 {
        0
    } else {
        pointer(mem, wrapper, 8)?
    };
    // 0164FCF8 selects an unwrapped opaque black backing only for the
    // second texture. A missing sampled record never triggers this branch.
    let backing = if child == 0 && hash == OPTIONAL {
        mem.global_ptr(BLACK)?
    } else {
        child
    };
    ensure!(
        backing != 0,
        "classifier {hash:08X} B{slot} missing texture [{cell:08X}] wrapper={wrapper:#x}"
    );
    let record = pointer(mem, backing, 0x28)?;
    ensure!(
        record != 0,
        "classifier {hash:08X} B{slot} missing sampled record on {backing:#x}"
    );
    Ok((backing, record))
}

use crate::startup_reader_draws::Table;
use sv_shader::{ImageDim, ResourcePath};

pub(super) enum Shared {
    Grid,
    Texture(ImageDim),
}

pub(super) fn classify(
    stage: u32,
    table: Table,
    hash: u32,
    path: &ResourcePath,
) -> Result<Option<Shared>> {
    if stage == 124 && hash == 0xB95E_05A2 {
        ensure!(
            table == Table::B && *path == ResourcePath::user(4, 0x150),
            "CS124 {hash:08x} expected B USER[4]+0x150"
        );
        return Ok(Some(Shared::Texture(ImageDim::D3)));
    }
    if stage == 123 {
        let offset = match hash {
            CASCADE => 0x3c0,
            DIRECT => 0x5a0,
            _ => return Ok(None),
        };
        ensure!(
            table == Table::B && *path == ResourcePath::user(0, offset),
            "CS123 {hash:08x} expected B USER[0]+{offset:#x}"
        );
        return Ok(Some(Shared::Texture(ImageDim::D2)));
    }
    let root = match stage {
        124 => 2,
        130 => 0,
        _ => return Ok(None),
    };
    let (class, offset, source) = match hash {
        0xBD93_BF83 => (Table::A, 0xc0, Shared::Grid),
        PARTICLE => (Table::B, 0x560, Shared::Texture(ImageDim::D1)),
        OPTIONAL => (Table::B, 0x300, Shared::Texture(ImageDim::D2)),
        _ => return Ok(None),
    };
    ensure!(
        table == class && *path == ResourcePath::user(root, offset),
        "CS{stage} {hash:08x} expected {class:?} USER[{root}]+{offset:#x}"
    );
    Ok(Some(source))
}

#[test]
fn shared_paths_follow_each_classifier_root() -> Result<()> {
    let volume = ResourcePath::user(4, 0x150);
    assert!(matches!(classify(124, Table::B, 0xB95E_05A2, &volume)?, Some(Shared::Texture(ImageDim::D3))));
    assert!(classify(124, Table::B, 0xB95E_05A2, &ResourcePath::user(0, 0x150)).is_err());
    assert!(classify(130, Table::B, 0xB95E_05A2, &volume)?.is_none());
    for (hash, offset) in [(CASCADE, 0x3c0), (DIRECT, 0x5a0)] {
        let path = ResourcePath::user(0, offset);
        assert!(classify(123, Table::B, hash, &path)?.is_some());
        assert!(classify(123, Table::A, hash, &path).is_err());
        assert!(classify(123, Table::B, hash, &ResourcePath::user(2, offset)).is_err());
        assert!(classify(124, Table::B, hash, &path)?.is_none());
    }
    for (stage, root) in [(124, 2), (130, 0)] {
        for (hash, table, offset) in [
            (0xBD93_BF83, Table::A, 0xc0),
            (PARTICLE, Table::B, 0x560),
            (OPTIONAL, Table::B, 0x300),
        ] {
            let path = ResourcePath::user(root, offset);
            assert!(classify(stage, table, hash, &path)?.is_some());
            assert!(classify(stage, Table::D, hash, &path).is_err());
            assert!(classify(stage, table, hash, &ResourcePath::user(2 - root, offset)).is_err());
            assert!(classify(stage, table, hash, &ResourcePath::user(root, offset + 8)).is_err());
            assert!(classify(123, table, hash, &path)?.is_none());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn reveal_defaults_missing_wrapper_but_null_child_clears() -> Result<()> {
        let mut m = FakeMemory::default();
        m.write(m.g(0x0C03_69E8), &((261u16 << 2) | 3).to_le_bytes())?;
        m.write(m.g(0x0C03_69EA), &0x7c8u16.to_le_bytes())?;
        assert!(cs123_sample(&m, REVEAL, 498).is_err());
        m.put_u32(m.g(0x0BED_0A50), u32::MAX)?;
        let bank = m.g(0x0BE8_5980) - 2 * 0x3360;
        m.put_u64(m.g(CASCADE_DEFAULT), 0x50000)?;
        m.put_u64(0x50028, 0x60000)?;
        m.write(bank + 0x61b0, &0x103u16.to_le_bytes())?;
        m.put_u64(bank + 0x61c8, u64::MAX)?;
        m.put_u64(bank + 0x61b8, 0)?;
        assert_eq!(cs123_sample(&m, REVEAL, 261)?, (0, 0x50000, 0x60000));
        m.put_u64(bank + 0x61b8, 0x20000)?;
        m.put_u64(0x20008, 0)?;
        assert!(cs123_sample(&m, REVEAL, 261).unwrap_err().to_string().contains("cleared"));
        m.put_u64(0x20008, 0x30000)?;
        m.put_u64(0x30028, 0)?;
        assert!(cs123_sample(&m, REVEAL, 261).is_err());
        m.put_u64(0x30028, 0x40000)?;
        assert_eq!(cs123_sample(&m, REVEAL, 261)?, (0x20000, 0x30000, 0x40000));
        assert!(cs123_sample(&m, REVEAL, 499).is_err());
        for flags in 0..3 {
            m.put_u8(bank + 0x61b0, flags)?;
            assert_eq!(cs123_sample(&m, REVEAL, 261)?, (0, 0x50000, 0x60000));
        }
        Ok(())
    }

    #[test]
    fn cs123_signed_bank_selects_active_child_or_default() -> Result<()> {
        let mut m = FakeMemory::default();
        m.write(m.g(0x0C03_69EC), &((499u16 << 2) | 3).to_le_bytes())?;
        m.put_u32(m.g(0x0BED_0A50), u32::MAX)?;
        let bank = m.g(0x0BE8_5980) - 2 * 0x3360;
        m.put_u64(m.g(CASCADE_DEFAULT), 0x50000)?;
        m.put_u64(0x50028, 0x60000)?;
        m.write(bank + 0x61b0, &0x103u16.to_le_bytes())?;
        m.put_u64(bank + 0x61c8, 0)?;
        assert!(cs123_sample(&m, CASCADE, 499).is_err());
        m.put_u64(bank + 0x61c8, 0x20000)?;
        m.put_u64(0x20008, 0)?;
        assert_eq!(cs123_sample(&m, CASCADE, 499)?, (0, 0x50000, 0x60000));
        m.put_u64(0x20008, 0x30000)?;
        m.put_u64(0x30028, 0)?;
        assert!(cs123_sample(&m, CASCADE, 499).is_err());
        m.put_u64(0x30028, 0x40000)?;
        assert_eq!(cs123_sample(&m, CASCADE, 499)?, (0x20000, 0x30000, 0x40000));
        assert!(cs123_sample(&m, CASCADE, 484).is_err());
        for flags in 0..3 {
            m.put_u8(bank + 0x61b0, flags)?;
            assert_eq!(cs123_sample(&m, CASCADE, 499)?, (0, 0x50000, 0x60000));
        }
        m.put_u64(m.g(CASCADE_DEFAULT), 0)?;
        assert!(cs123_sample(&m, CASCADE, 499).is_err());
        Ok(())
    }

    #[test]
    fn cs123_direct_texture_has_no_wrapper_or_fallback() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u64(m.g(CASCADE_DEFAULT), 0x50000)?;
        m.put_u64(0x50028, 0x60000)?;
        m.write(m.g(0x0BE8_5DCA), &(484u16 << 2).to_le_bytes())?;
        m.put_u64(m.g(0x0C16_1A38), 0)?;
        assert!(cs123_sample(&m, DIRECT, 484).is_err());
        m.put_u64(m.g(0x0C16_1A38), 0x30000)?;
        m.put_u64(0x30028, 0)?;
        assert!(cs123_sample(&m, DIRECT, 484).is_err());
        m.put_u64(0x30028, 0x40000)?;
        assert_eq!(cs123_sample(&m, DIRECT, 484)?, (0, 0x30000, 0x40000));
        assert!(cs123_sample(&m, DIRECT, 499).is_err());
        assert!(cs123_sample(&m, 0, 484).is_err());
        m.write(m.g(0x0BE8_5DCA), &0u16.to_le_bytes())?;
        assert!(cs123_sample(&m, DIRECT, 0).is_err());
        Ok(())
    }

    #[test]
    fn both_live_semantics_follow_the_selected_wrapper() -> Result<()> {
        for (hash, slot, word, cell) in [
            (PARTICLE, 154u16, 0x0C03_6AB2, 0x0D51_BC18),
            (OPTIONAL, 182, 0x0C03_6B1E, 0x0BF0_E718),
        ] {
            let mut m = FakeMemory::default();
            m.put_u64(m.g(cell), 0x20000)?;
            m.put_u64(0x20008, 0x30000)?;
            m.put_u64(0x30028, 0x40000)?;
            assert!(texture_source(&m, hash, 0).is_err());
            m.write(m.g(word), &((slot << 2) | 3).to_le_bytes())?;
            assert_eq!(texture_source(&m, hash, slot)?, (0x30000, 0x40000));
            assert!(texture_source(&m, hash, slot + 1).is_err());
            assert!(texture_source(&m, 0, slot).is_err());
            m.put_u64(m.g(BLACK), 0x50000)?;
            m.put_u64(0x50028, 0x60000)?;
            m.put_u64(0x30028, 0)?;
            assert!(texture_source(&m, hash, slot).is_err());
            m.put_u64(0x20008, u64::MAX - 0x28)?;
            assert!(texture_source(&m, hash, slot).is_err());
        }
        Ok(())
    }

    #[test]
    fn only_optional_wrapper_or_child_absence_selects_black() -> Result<()> {
        let mut m = FakeMemory::default();
        m.write(m.g(0x0C03_6AB2), &(19u16 << 2).to_le_bytes())?;
        m.write(m.g(0x0C03_6B1E), &(20u16 << 2).to_le_bytes())?;
        assert!(texture_source(&m, OPTIONAL, 20).is_err());
        m.put_u64(m.g(BLACK), 0x50000)?;
        assert!(texture_source(&m, OPTIONAL, 20).is_err());
        m.put_u64(0x50028, 0x60000)?;
        for wrapper in [0, 0x20000] {
            m.put_u64(m.g(0x0D51_BC18), wrapper)?;
            m.put_u64(m.g(0x0BF0_E718), wrapper)?;
            assert!(texture_source(&m, PARTICLE, 19).is_err());
            assert_eq!(texture_source(&m, OPTIONAL, 20)?, (0x50000, 0x60000));
        }
        Ok(())
    }
}
