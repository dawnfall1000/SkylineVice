//! Wind resource selection before the graphics context consumes owner +28h.
use crate::native_geometry::title_mem::TitleMemory;
use crate::startup_reader_draws::Table;
use anyhow::{Context, Result, bail, ensure};

pub(super) fn owner(mem: &dyn TitleMemory, key: u64, table: Table) -> Result<usize> {
    let (count_cell, buckets_cell, default_cell, stride) = match table {
        // 0650A360 selects the A611 buffer. 06348AF6 selects the B612 image.
        Table::A => (0x0D6F_F2D8, 0x0D6F_F2E0, 0x0D6F_F2C8, 16usize),
        Table::B => (0x0CC6_5B38, 0x0CC6_5B40, 0x0CC6_5B20, 24usize),
        _ => bail!("unsupported wind map {table:?}"),
    };
    lookup(
        mem,
        key,
        table,
        count_cell,
        buckets_cell,
        default_cell,
        stride,
    )
}

// 06350ECE..0F80 uses 110h buckets and 16-byte entries for the
// transient image map. Its sibling B612 uses 24-byte entries.
pub(super) fn transient(mem: &dyn TitleMemory, key: u64) -> Result<usize> {
    lookup(
        mem,
        key,
        Table::B,
        0x0cc6_5b48,
        0x0cc6_5b50,
        0x0cc6_5b30,
        16,
    )
}

fn lookup(
    mem: &dyn TitleMemory,
    key: u64,
    table: Table,
    count_cell: u32,
    buckets_cell: u32,
    default_cell: u32,
    stride: usize,
) -> Result<usize> {
    let count = mem.u32_at(mem.global(count_cell))? as usize;
    if count == 0 {
        return mem.global_ptr(default_cell);
    }
    let base = mem.global_ptr(buckets_cell)?;
    ensure!(
        base != 0 && count.is_power_of_two(),
        "invalid wind {table:?} map {base:#x} count {count}"
    );
    let bucket_size = 16 + 16 * stride;
    let span = count
        .checked_mul(bucket_size)
        .context("wind map span overflow")?;
    base.checked_add(span)
        .context("wind map address overflow")?;

    let tag = key as u8 & 0x7f;
    let mask = count - 1;
    let mut index = (key as u32 >> 7) as usize & mask;
    for _ in 0..count {
        let bucket = base + index * bucket_size;
        let mut metadata = [0; 16];
        mem.read(bucket, &mut metadata)?;
        for (lane, &candidate) in metadata.iter().enumerate() {
            if candidate != tag {
                continue;
            }
            let entry = bucket + 16 + lane * stride;
            if mem.u64_at(entry)? == key {
                return Ok(mem.u64_at(entry + 8)? as usize);
            }
        }
        // VPSIGNB followed by VPMOVMSKB sees only 80h. Test after all
        // candidate lanes, since an empty lane may precede the matching key.
        if metadata.contains(&0x80) {
            return mem.global_ptr(default_cell);
        }
        index = (index + 1) & mask;
    }
    bail!("wind {table:?} map exhausted for key {key:#x}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const BASE: usize = 0x20000;

    #[test]
    fn transient_image_uses_compact_bucket_stride() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u32(m.g(0x0cc6_5b48), 2)?;
        m.put_u64(m.g(0x0cc6_5b50), BASE as u64)?;
        m.put_u64(m.g(0x0cc6_5b30), 0x31000)?;
        m.write(BASE + 0x110, &[0x80, 0x42])?;
        m.put_u64(BASE + 0x130, 0xc2)?;
        m.put_u64(BASE + 0x138, 0x32000)?;
        assert_eq!(transient(&m, 0xc2)?, 0x32000);
        assert_eq!(transient(&m, 0xc3)?, 0x31000);
        Ok(())
    }

    #[test]
    fn buffer_collision_uses_full_key_and_first_matching_lane_even_when_null() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u64(m.g(0x0D6F_F2C8), 0x31000)?;
        let key = 0x1_0000_0042;
        assert_eq!(owner(&m, key, Table::A)?, 0x31000);
        m.put_u32(m.g(0x0D6F_F2D8), 1)?;
        m.put_u64(m.g(0x0D6F_F2E0), BASE as u64)?;
        m.write(BASE, &[0x80, 0x42, 0x42, 0x42])?;
        m.put_u64(BASE + 0x20, 0x42)?;
        m.put_u64(BASE + 0x28, 0x32000)?;
        m.put_u64(BASE + 0x30, key)?;
        m.put_u64(BASE + 0x38, 0)?;
        m.put_u64(BASE + 0x40, key)?;
        m.put_u64(BASE + 0x48, 0x33000)?;
        assert_eq!(owner(&m, key, Table::A)?, 0);
        m.put_u64(BASE + 0x38, 0x34000)?;
        assert_eq!(owner(&m, key, Table::A)?, 0x34000);
        Ok(())
    }

    #[test]
    fn image_wraps_past_tombstones_and_stops_on_empty() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u32(m.g(0x0CC6_5B38), 2)?;
        m.put_u64(m.g(0x0CC6_5B40), BASE as u64)?;
        m.put_u64(m.g(0x0CC6_5B20), 0x41000)?;
        m.write(BASE + 0x190, &[0xfe; 16])?;
        m.put_u8(BASE + 15, 5)?;
        m.put_u64(BASE + 0x178, 0x85)?;
        m.put_u64(BASE + 0x180, 0x42000)?;
        assert_eq!(owner(&m, 0x85, Table::B)?, 0x42000);
        assert!(owner(&m, 0x185, Table::B).is_err());
        m.put_u8(BASE + 0x190, 0x80)?;
        assert_eq!(owner(&m, 0x85, Table::B)?, 0x41000);
        Ok(())
    }

    #[test]
    fn malformed_map_does_not_select_default() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u32(m.g(0x0D6F_F2D8), 1)?;
        assert!(owner(&m, 1, Table::A).is_err());
        m.put_u64(m.g(0x0D6F_F2E0), u64::MAX - 15)?;
        assert!(owner(&m, 1, Table::A).is_err());
        m.put_u64(m.g(0x0D6F_F2E0), BASE as u64)?;
        m.put_u32(m.g(0x0D6F_F2D8), 3)?;
        m.put_u8(BASE, 0x80)?;
        assert!(owner(&m, 1, Table::A).is_err());
        assert!(owner(&m, 1, Table::F).is_err());
        Ok(())
    }
}
