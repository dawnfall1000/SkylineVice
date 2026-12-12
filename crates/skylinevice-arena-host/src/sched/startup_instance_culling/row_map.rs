//! CPU row map for the item +A4 bit 3 path at 024A1075..024A13C8.

use crate::native_geometry::title_mem::TitleMemory;
use anyhow::Result;

pub(super) fn append(
    mem: &dyn TitleMemory,
    phase: u32,
    source_flags: u8,
    payload: usize,
    base: u32,
    rows: &mut Vec<u32>,
) -> Result<()> {
    let repetitions = if matches!(phase, 22..=28 | 48 | 85) { 4 } else { 1 };
    let mut cursor = base;
    for _ in 0..repetitions {
        for offset in [0x50, 0x58, 0x60, 0x68] {
            let list = mem.u64_at(payload + offset)? as usize;
            if list == 0 {
                continue;
            }
            let groups = mem.u64_at(list)? as usize;
            for i in 0..usize::from(mem.u16_at(list + 8)?) {
                let group = mem.u64_at(groups + 8 * i)? as usize;
                if group == 0 {
                    continue;
                }
                let elements = mem.u64_at(group + 8)? as usize;
                for j in 0..usize::from(mem.u16_at(group + 0x36)?) {
                    // Every element occupies a row, even if its mesh emits nothing.
                    let row = cursor;
                    cursor = cursor.wrapping_add(1);
                    let element = mem.u64_at(elements + 8 * j)? as usize;
                    let mesh = mem.u64_at(element + 0x40)? as usize;
                    if mesh == 0 {
                        continue;
                    }
                    let header = mem.u64_at(mesh + 8)?;
                    if header & 0x7fff != 1 {
                        continue;
                    }
                    let m = ((header >> 16) & 0x7f_ffff).max((header >> 40) & 0x7f_ffff);
                    let shift = m.wrapping_sub(1).leading_zeros().wrapping_sub(57);
                    if shift != 0 {
                        rows.push(row | (shift << 29));
                    }
                }
            }
        }
        cursor = cursor.wrapping_add(2 * u32::from(source_flags & 1));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const PAYLOAD: usize = 0x1_0000;

    fn list(mem: &mut FakeMemory, index: usize, headers: &[Option<u64>]) -> Result<()> {
        let list = 0x2_0000 + index * 0x1_0000;
        let groups = list + 0x100;
        let group = list + 0x200;
        let elements = list + 0x300;
        mem.put_u64(PAYLOAD + 0x50 + 8 * index, list as u64)?;
        mem.put_u64(list, groups as u64)?;
        mem.write(list + 8, &2u16.to_le_bytes())?;
        // A null group precedes the populated group and consumes no rows.
        mem.put_u64(groups + 8, group as u64)?;
        mem.put_u64(group + 8, elements as u64)?;
        mem.write(group + 0x36, &(headers.len() as u16).to_le_bytes())?;
        for (i, header) in headers.iter().enumerate() {
            let element = list + 0x400 + 0x100 * i;
            mem.put_u64(elements + 8 * i, element as u64)?;
            if let Some(header) = header {
                let mesh = element + 0x80;
                mem.put_u64(element + 0x40, mesh as u64)?;
                mem.put_u64(mesh + 8, *header)?;
            }
        }
        Ok(())
    }

    #[test]
    fn missing_mesh_wrong_kind_and_zero_shift_still_advance_cursor() -> Result<()> {
        let mut mem = FakeMemory::default();
        list(&mut mem, 0, &[None, Some(2), Some(1 | (65 << 16)), Some(1 | (8 << 40))])?;
        list(&mut mem, 3, &[Some(0x8001 | (64 << 16) | (2 << 40))])?;
        let mut rows = vec![42];
        append(&mem, 21, 0, PAYLOAD, 7, &mut rows)?;
        assert_eq!(rows, [42, 0x8000_000a, 0x2000_000b]);
        Ok(())
    }

    #[test]
    fn each_repetition_walks_all_lists_before_padding() -> Result<()> {
        let mut mem = FakeMemory::default();
        for index in 0..4 {
            list(&mut mem, index, &[Some(1 | ((1u64 << index) << 16))])?;
        }
        for phase in [21, 22, 23, 24, 25, 26, 27, 28, 29, 48, 85] {
            for flags in [2, 3] {
                let mut rows = Vec::new();
                append(&mem, phase, flags, PAYLOAD, 9, &mut rows)?;
                let repeats = if phase == 21 || phase == 29 { 1 } else { 4 };
                let step = if flags == 2 { 4 } else { 6 };
                let mut expected = Vec::new();
                for i in 0..repeats {
                    let row = 9u32 + i * step;
                    expected.extend([
                        0xe000_0000 | row,
                        0xc000_0000 | (row + 1),
                        0xa000_0000 | (row + 2),
                        0x8000_0000 | (row + 3),
                    ]);
                }
                assert_eq!(rows, expected);
            }
        }
        Ok(())
    }

    #[test]
    fn lzcnt_and_subtraction_wrap_like_the_title() -> Result<()> {
        let mut mem = FakeMemory::default();
        list(&mut mem, 1, &[Some(1), Some(1 | (129 << 40))])?;
        let mut rows = Vec::new();
        append(&mem, 0, 0, PAYLOAD, 0, &mut rows)?;
        assert_eq!(rows, [0xe000_0000, 0xe000_0001]);
        Ok(())
    }
}
