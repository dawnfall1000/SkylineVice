//! Shared CS124/130 sampled textures published by 0164DB80.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, bail, ensure};

const PARTICLE: u32 = 0x136D_4AF8;
const OPTIONAL: u32 = 0x7C60_DB1D;
const BLACK: u32 = 0x0E76_9EF0;

fn pointer(mem: &dyn TitleMemory, base: usize, offset: usize) -> Result<usize> {
    let address = base
        .checked_add(offset)
        .context("classifier texture address overflow")?;
    address
        .checked_add(7)
        .context("classifier texture pointer overflow")?;
    Ok(mem.u64_at(address)? as usize)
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
