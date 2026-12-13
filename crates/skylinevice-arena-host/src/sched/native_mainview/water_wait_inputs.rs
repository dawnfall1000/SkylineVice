//! 065125D1 -> 011F3230 -> 01F3A9A0. Preserve the nested declarations
//! and the subsequent reads as distinct accesses for the wait owner.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result};

const CAPACITY: u32 = 0x0E7B_BC50;
const MASK: u32 = 0x0DC8_B848;
const OPTIONAL: u32 = 0x0DA9_7B18;
const DEFAULT: u32 = 0x0E76_9EF0;
const WHOLE: u64 = 0xffff_ffff_ffff;
const PAIRS: [(u32, u32, u32); 3] = [
    (1, 0x0BF6_E140, 0x0BF6_8E70),
    (2, 0x0BF6_E240, 0x0BF6_8E78),
    (4, OPTIONAL, 0x0BF6_8E98),
];

pub(super) fn declare(
    m: &dyn TitleMemory,
    mut emit: impl FnMut(u64, u64, u32) -> Result<()>,
) -> Result<usize> {
    let mut count = 0;
    let mut record = |cell, kind, whole| -> Result<()> {
        let wrapper = m.global_ptr(cell)?;
        let resource = if wrapper != 0 {
            m.u64_at(
                wrapper
                    .checked_add(8)
                    .context("water wait resource pointer")?,
            )? as usize
        } else if cell == OPTIONAL {
            m.global_ptr(DEFAULT)?
        } else {
            anyhow::bail!("missing water wait wrapper at {cell:#x}");
        };
        anyhow::ensure!(resource != 0, "missing water wait texture at {cell:#x}");
        let id = m.u16_at(
            resource
                .checked_add(0x12)
                .context("water wait resource id")?,
        )?;
        if id.wrapping_sub(1) >= m.u16_at(m.global(CAPACITY))? {
            return Ok(());
        }
        let range = if whole {
            WHOLE
        } else {
            m.u64_at(
                wrapper
                    .checked_add(0x18)
                    .context("water wait resource range")?,
            )?
        };
        emit(resource as u64, range, kind)?;
        count += 1;
        Ok(())
    };

    // 01F3ABD0 passes ECX=1 and R8D=1 for the 0x21 accesses to 00220730.
    for i in 0..3 {
        record(0x0BF6_8D90 + 8 * i, 0x21, false)?;
        record(0x0BF6_8E00 + 8 * i, 5, false)?;
        record(0x0DC8_B150 + 0x90 * i, 0x21, false)?;
    }
    record(0x0DC8_B538, 0x21, true)?;
    record(0x0BF6_8E48, 5, false)?;
    let mask = m.u32_at(m.global(MASK))?;
    for (bit, source, target) in PAIRS {
        if mask & bit != 0 {
            record(source, 0x21, true)?;
            record(target, 5, false)?;
        }
    }

    // 01F3A9A0 rereads the output wrappers and mask after the nested call.
    for cell in [0x0BF6_8E00, 0x0BF6_8E08, 0x0BF6_8E10, 0x0BF6_8E48] {
        record(cell, 1, false)?;
    }
    let mask = m.u32_at(m.global(MASK))?;
    for (bit, _, target) in PAIRS {
        if mask & bit != 0 {
            record(target, 1, false)?;
        }
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const CELLS: [u32; 17] = [
        0x0BF6_8D90,
        0x0BF6_8E00,
        0x0DC8_B150,
        0x0BF6_8D98,
        0x0BF6_8E08,
        0x0DC8_B1E0,
        0x0BF6_8DA0,
        0x0BF6_8E10,
        0x0DC8_B270,
        0x0DC8_B538,
        0x0BF6_8E48,
        0x0BF6_E140,
        0x0BF6_8E70,
        0x0BF6_E240,
        0x0BF6_8E78,
        0x0DA9_7B18,
        0x0BF6_8E98,
    ];

    fn resource(i: usize) -> usize {
        0x20000 + i * 0x100
    }

    fn range(i: usize) -> u64 {
        0x1234_abcd_5678_0000 + i as u64
    }

    fn inputs() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.write(m.g(CAPACITY), &2u16.to_le_bytes())?;
        for (i, cell) in CELLS.into_iter().enumerate() {
            let wrapper = 0x10000 + i * 0x100;
            m.put_u64(m.g(cell), wrapper as u64)?;
            m.put_u64(wrapper + 8, resource(i) as u64)?;
            m.put_u64(wrapper + 0x18, range(i))?;
            m.write(resource(i) + 0x12, &2u16.to_le_bytes())?;
        }
        Ok(m)
    }

    fn collect(m: &FakeMemory) -> Result<Vec<(u64, u64, u32)>> {
        let mut seen = Vec::new();
        let count = declare(m, |ptr, range, kind| {
            seen.push((ptr, range, kind));
            Ok(())
        })?;
        assert_eq!(count, seen.len());
        Ok(seen)
    }

    #[test]
    fn nested_and_outer_accesses_keep_order_ranges_and_mask() -> Result<()> {
        let mut m = inputs()?;
        for mask in 0..8 {
            m.put_u32(m.g(MASK), mask | 0x8000_0000)?;
            let mut expected = Vec::new();
            for (i, kind) in [0x21, 5, 0x21, 0x21, 5, 0x21, 0x21, 5, 0x21, 0x21, 5]
                .into_iter()
                .enumerate()
            {
                expected.push((
                    resource(i) as u64,
                    if i == 9 { WHOLE } else { range(i) },
                    kind,
                ));
            }
            let mut reread = vec![1, 4, 7, 10];
            for (bit, i) in [(1, 11), (2, 13), (4, 15)] {
                if mask & bit != 0 {
                    expected.push((resource(i) as u64, WHOLE, 0x21));
                    expected.push((resource(i + 1) as u64, range(i + 1), 5));
                    reread.push(i + 1);
                }
            }
            for i in reread {
                expected.push((resource(i) as u64, range(i), 1));
            }
            assert_eq!(collect(&m)?, expected);
        }
        Ok(())
    }

    #[test]
    fn missing_optional_wrapper_uses_registered_default_but_null_child_does_not() -> Result<()> {
        let mut m = inputs()?;
        m.put_u32(m.g(MASK), 4)?;
        m.put_u64(m.g(DEFAULT), resource(0) as u64)?;
        let wrapper = m.global_ptr(OPTIONAL)?;
        m.put_u64(m.g(OPTIONAL), 0)?;
        m.write(resource(1) + 0x12, &0u16.to_le_bytes())?;
        m.write(resource(4) + 0x12, &3u16.to_le_bytes())?;
        let mut seen = collect(&m)?;
        assert!(
            !seen
                .iter()
                .any(|&(ptr, _, _)| ptr == resource(1) as u64 || ptr == resource(4) as u64)
        );
        assert_eq!(seen.remove(9), (resource(0) as u64, WHOLE, 0x21));
        m.put_u64(m.g(OPTIONAL), wrapper as u64)?;
        m.put_u64(wrapper + 8, 0)?;
        assert!(
            collect(&m)
                .unwrap_err()
                .to_string()
                .contains("missing water wait texture")
        );
        Ok(())
    }

    #[test]
    fn declaration_failure_stops_the_sequence() -> Result<()> {
        let m = inputs()?;
        let mut seen = Vec::new();
        let err = declare(&m, |ptr, _, _| {
            seen.push(ptr);
            anyhow::ensure!(seen.len() < 2, "wait input failed");
            Ok(())
        })
        .unwrap_err();
        assert_eq!(seen, [resource(0) as u64, resource(1) as u64]);
        assert_eq!(err.to_string(), "wait input failed");
        Ok(())
    }
}
