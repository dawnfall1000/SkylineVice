//! 07D129B7..07D12AA2 selects the inline pair when item+29C bit zero is set.
use super::*;
use anyhow::Context;

pub(super) fn pair(mem: &dyn TitleMemory, item: usize) -> anyhow::Result<[Matrix; 2]> {
    item.checked_add(0x1bf)
        .context("alternate transform pair overflow")?;
    let mut matrices = [
        raw_matrix(mem, item + 0x140)?,
        raw_matrix(mem, item + 0x180)?,
    ];
    let inverse = super::member_transform::reciprocal();
    for matrix in &mut matrices {
        matrix[1][3] = 0.;
        matrix[2][3] = 0.;
        let (x, sx) = super::member_transform::sector(matrix[3][0], inverse);
        let (y, sy) = super::member_transform::sector(matrix[3][1], inverse);
        matrix[3][0] = x;
        matrix[3][1] = y;
        matrix[3][3] = f32::from_bits(u32::from(sx) | (u32::from(sy) << 16));
    }
    Ok(matrices)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn inline_pair_preserves_first_row_and_z_and_replaces_old_sector_words() -> Result<()> {
        let mut mem = FakeMemory::default();
        let item = 0x10000;
        let values = [
            1., 2., 3., 4., 5., 6., 7., 8., 9., 10., 11., 12., -65., 34., 99., 100., 13., 14., 15.,
            16., 17., 18., 19., 20., 21., 22., 23., 24., 97., -33., -7., 200.,
        ];
        for (i, value) in values.into_iter().enumerate() {
            mem.put_f32(item + 0x140 + 4 * i, value)?;
        }
        let [current, previous] = pair(&mem, item)?;
        assert_eq!(current[0], [1., 2., 3., 4.]);
        assert_eq!(current[1], [5., 6., 7., 0.]);
        assert_eq!(current[2], [9., 10., 11., 0.]);
        assert_eq!(current[3][..3], [-1., 2., 99.]);
        assert_eq!(current[3][3].to_bits(), 0x0001_fffe);
        assert_eq!(previous[0], [13., 14., 15., 16.]);
        assert_eq!(previous[1], [17., 18., 19., 0.]);
        assert_eq!(previous[2], [21., 22., 23., 0.]);
        assert_eq!(previous[3][..3], [1., -1., -7.]);
        assert_eq!(previous[3][3].to_bits(), 0xffff_0003);
        Ok(())
    }

    #[test]
    fn inline_pair_rejects_overflow_of_the_second_matrix() {
        assert!(pair(&FakeMemory::default(), usize::MAX - 0x180).is_err());
    }
}
