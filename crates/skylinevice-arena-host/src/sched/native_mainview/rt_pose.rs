//! Model-space pose composition in UpdateRetailRtSceneInstances (063F6350).
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, bail, ensure};

fn field(base: usize, offset: usize, width: usize) -> Result<usize> {
    ensure!(base != 0, "null RT pose base at +{offset:#x}");
    let at = base
        .checked_add(offset)
        .context("RT pose offset overflow")?;
    at.checked_add(width - 1).context("RT pose read overflow")?;
    Ok(at)
}

// These methods return inline table addresses. The first pointer in the
// selected table is the actual array and is only needed for a valid bone.
fn table(m: &dyn TitleMemory, object: usize, method: usize) -> Result<Option<usize>> {
    let offset = match method {
        0x0001_1550 => return Ok(None),
        0x063d_f800 => {
            if m.u8_at(field(object, 0x374, 1)?)? & 0x40 == 0 {
                return Ok(None);
            }
            0x1a8
        }
        0x063d_f600 => 0x190,
        0x0223_2050 => 0x180,
        _ => bail!("unsupported RT pose method {method:08x}"),
    };
    Ok(Some(field(object, offset, 12)?))
}

pub(super) fn model_rows(
    m: &dyn TitleMemory,
    object: usize,
    kind: u8,
    primary: usize,
    fallback: usize,
    bone: u8,
    base: [[f32; 4]; 3],
) -> Result<[[f32; 4]; 3]> {
    ensure!(
        base.iter().flatten().all(|x| x.is_finite()),
        "nonfinite RT base rows"
    );
    // 063FD755..775 calls the fallback only when the primary returns null.
    let selected = match table(m, object, primary)? {
        Some(at) => Some(at),
        None => table(m, object, fallback)?,
    };
    let Some(at) = selected else { return Ok(base) };
    if kind == 1 || u32::from(bone) >= m.u32_at(at + 8)? {
        return Ok(base);
    }

    let array = m.u64_at(at)? as usize;
    let mut bytes = [0; 48];
    m.read(
        field(array, usize::from(bone) * 48, bytes.len())?,
        &mut bytes,
    )?;
    let pose: [[f32; 4]; 3] = std::array::from_fn(|r| {
        std::array::from_fn(|c| {
            let i = r * 16 + c * 4;
            f32::from_le_bytes(bytes[i..i + 4].try_into().unwrap())
        })
    });

    // 063FDCEA..DD98 accumulates XYZ in order, fusing the translation
    // addend into the first product in the last column.
    let rows = base.map(|row| {
        std::array::from_fn(|c| {
            let x = if c == 3 {
                row[0].mul_add(pose[0][c], row[3])
            } else {
                row[0] * pose[0][c]
            };
            let xy = row[1].mul_add(pose[1][c], x);
            row[2].mul_add(pose[2][c], xy)
        })
    });
    ensure!(
        rows.iter().flatten().all(|x| x.is_finite()),
        "nonfinite RT pose for bone {bone}"
    );
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const OBJECT: usize = 0x10000;
    const ARRAY: usize = 0x20000;
    const BASE: [[f32; 4]; 3] = [[1., 2., 3., 4.], [0., 1., 0., 5.], [0., 0., -1., 6.]];
    const EXPECTED: [[f32; 4]; 3] = [[11., 16., 5., 26.], [0., 2., 2., 8.], [-3., -4., 0., 1.]];

    fn fixture(offset: usize) -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u64(OBJECT + offset, ARRAY as u64)?;
        m.put_u32(OBJECT + offset + 8, 2)?;
        let pose = [2., 0., 1., 1., 0., 2., 2., 3., 3., 4., 0., 5.];
        for (i, v) in pose.into_iter().enumerate() {
            m.put_f32(ARRAY + 48 + i * 4, v)?;
        }
        Ok(m)
    }

    #[test]
    fn enabled_primary_composes_second_bone_and_ignores_unknown_fallback() -> Result<()> {
        let mut m = fixture(0x1a8)?;
        m.put_u8(OBJECT + 0x374, 0x41)?;
        assert_eq!(
            model_rows(&m, OBJECT, 15, 0x063d_f800, 0xdead, 1, BASE)?,
            EXPECTED
        );
        m.put_u8(OBJECT + 0x374, 1)?;
        assert!(model_rows(&m, OBJECT, 15, 0x063d_f800, 0xdead, 1, BASE).is_err());
        Ok(())
    }

    #[test]
    fn null_primary_selects_the_correct_inline_table() -> Result<()> {
        for (primary, fallback, offset) in [
            (0x063d_f800, 0x063d_f600, 0x190),
            (0x0001_1550, 0x0223_2050, 0x180),
        ] {
            let m = fixture(offset)?;
            assert_eq!(
                model_rows(&m, OBJECT, 15, primary, fallback, 1, BASE)?,
                EXPECTED
            );
        }
        Ok(())
    }

    #[test]
    fn bypasses_do_not_read_invalid_bone_arrays() -> Result<()> {
        let mut m = fixture(0x190)?;
        m.put_u64(OBJECT + 0x190, u64::MAX)?;
        assert_eq!(model_rows(&m, OBJECT, 1, 0x063d_f600, 0, 1, BASE)?, BASE);
        assert_eq!(model_rows(&m, OBJECT, 15, 0x063d_f600, 0, 2, BASE)?, BASE);
        assert_eq!(model_rows(&m, OBJECT, 26, 0x11550, 0x11550, 0, BASE)?, BASE);
        assert!(model_rows(&m, OBJECT, 15, 0x063d_f600, 0, 1, BASE).is_err());
        Ok(())
    }

    #[test]
    fn rejects_nonfinite_results_and_unknown_primary() -> Result<()> {
        let mut m = fixture(0x190)?;
        m.put_f32(ARRAY + 48, f32::NAN)?;
        assert!(model_rows(&m, OBJECT, 15, 0x063d_f600, 0, 1, BASE).is_err());
        assert!(model_rows(&m, OBJECT, 15, 0xdead, 0x11550, 1, BASE).is_err());
        Ok(())
    }
}
