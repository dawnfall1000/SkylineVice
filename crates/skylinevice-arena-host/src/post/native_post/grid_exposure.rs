//! CS57 and PS608 read the first dword of the current DAAF2AC8 record at
//! USER0+40. Keep the whole initialized 16-byte publication alive.
use super::{
    compute::BufferFacts,
    frame_contract::{BufferRef, PublicationKey},
};
use crate::{
    native_geometry::title_mem::{ImageMemory, PE_BIAS, TitleMemory},
    startup_native_pass_slots::engine_semantic_id,
    startup_prim_grid_roots::dedicated_root,
    startup_prim_rawview::resolve_root,
};
use anyhow::{Context, Result, ensure};
use ash::vk;

const TEMPORAL_ID: u32 = 0x0C03_6B20;
const RING_INDEX: u32 = 0x0BF0_3ABC;
const TABLE: u32 = 0x0BF0_3728;
const STRIDE: u32 = 16;

fn select(m: &dyn TitleMemory, semantic: u16) -> Result<usize> {
    let id = m.u16_at(m.global(TEMPORAL_ID))?;
    ensure!(
        id != 0 && semantic != 0 && id >> 2 == semantic >> 2,
        "DAAF2AC8 table A semantic {id:#x}, expected {semantic:#x}"
    );
    // 0091E330(0) requires the pair and uses only the current row.
    let index = m.u32_at(m.global(RING_INDEX))?;
    ensure!(index < 2, "DAAF2AC8 ring index {index:#x} outside the pair");
    let rows = [m.global_ptr(TABLE + 0x38)?, m.global_ptr(TABLE + 0x40)?];
    ensure!(!rows.contains(&0), "DAAF2AC8 incomplete ring {rows:#x?}");
    let root = rows[index as usize];
    let inline = root
        .checked_add(0x40)
        .context("DAAF2AC8 inline view overflow")?;
    let record = m.u64_at(root + 0x28)? as usize;
    ensure!(
        record == inline,
        "DAAF2AC8 row {index} view {record:#x} is not inline {inline:#x}"
    );
    // The inline view's console descriptor may be null.
    let count = m.u32_at(root + 8)?;
    let stride = u32::from(m.u16_at(root + 0xc)? & 0xfff);
    ensure!(
        count == 1 && stride == STRIDE,
        "DAAF2AC8 row {index} extent {count}x{stride}, expected 1x{STRIDE}"
    );
    Ok(root)
}

pub(super) fn acquire(image: usize, device_epoch: u64) -> Result<BufferRef> {
    let m = ImageMemory::live()?;
    ensure!(
        image.checked_add(PE_BIAS) == Some(m.global(0)),
        "DAAF2AC8 title image changed"
    );
    let root = select(&m, engine_semantic_id(image, 0, 0xdaaf_2ac8))?;
    let live = resolve_root(image, root)?.context("missing DAAF2AC8 root")?;
    // The dedicated grid owner zeroes the entire allocation before publication.
    // Only that owner supplies creation usage and size for this inline view.
    let (store, usage) = dedicated_root(image, root).context("missing dedicated DAAF2AC8 store")?;
    ensure!(
        store.generation != 0
            && store.generation == live.generation
            && store.buffer == live.buffer
            && store.base == live.base
            && store.size == live.size,
        "DAAF2AC8 root {root:#x} changed during acquisition"
    );
    ensure!(
        store.base == 0
            && store.size == u64::from(STRIDE)
            && usage.contains(vk::BufferUsageFlags::STORAGE_BUFFER),
        "DAAF2AC8 invalid storage range {}+{} usage {usage:?}",
        store.base,
        store.size
    );
    let facts = BufferFacts {
        buffer: store.buffer,
        size: store.size,
        usage,
        allocation_generation: store.generation,
    };
    let result = BufferRef {
        engine_root_identity: root,
        publication: PublicationKey {
            device_epoch,
            owner_instance: m.global(TABLE) as u64,
            generation: store.generation,
        },
        // SAFETY: dedicated_root returned the usage, allocation and retained
        // lease from the same live publication checked against resolve_root.
        facts: unsafe { facts.attest() },
        offset: store.base,
        length: store.size,
        stride: STRIDE,
        lease: store.lease,
    };
    result.validate(device_epoch)?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const ID: u16 = 0x11;
    const FIRST: usize = 0x10000;
    const SECOND: usize = 0x20000;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.write(m.g(TEMPORAL_ID), &ID.to_le_bytes())?;
        m.put_u32(m.g(RING_INDEX), 0)?;
        for (offset, root) in [(0x38, FIRST), (0x40, SECOND)] {
            m.put_u64(m.g(TABLE + offset), root as u64)?;
            m.put_u32(root + 8, 1)?;
            m.write(root + 0xc, &(STRIDE as u16).to_le_bytes())?;
            m.put_u64(root + 0x28, (root + 0x40) as u64)?;
        }
        Ok(m)
    }

    #[test]
    fn rotates_without_reading_console_descriptors() -> Result<()> {
        let mut m = fixture()?;
        assert_eq!(select(&m, ID)?, FIRST);
        m.put_u32(m.g(RING_INDEX), 1)?;
        assert_eq!(select(&m, ID)?, SECOND);
        m.put_u64(SECOND + 0x28, (FIRST + 0x40) as u64)?;
        assert!(select(&m, ID).is_err());
        Ok(())
    }

    #[test]
    fn requires_matching_slot_and_complete_pair() -> Result<()> {
        let mut m = fixture()?;
        assert!(select(&m, ID + 4).is_err());
        m.put_u32(m.g(RING_INDEX), 2)?;
        assert!(select(&m, ID).is_err());
        m.put_u32(m.g(RING_INDEX), 0)?;
        m.put_u64(m.g(TABLE + 0x40), 0)?;
        assert!(select(&m, ID).is_err());
        Ok(())
    }

    #[test]
    fn rejects_wrong_record_layout() -> Result<()> {
        let mut m = fixture()?;
        m.put_u32(FIRST + 8, 2)?;
        assert!(select(&m, ID).is_err());
        m.put_u32(FIRST + 8, 1)?;
        m.write(FIRST + 0xc, &8u16.to_le_bytes())?;
        assert!(select(&m, ID).is_err());
        Ok(())
    }
}
