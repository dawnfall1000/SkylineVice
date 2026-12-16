//! Selected 3x4 table transforms at 0031F060..0031F4C3.
use super::{Matrix, TitleMemory, raw_matrix, transform_pair};
use anyhow::Result;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Table {
    pub base: usize,
    pub count: u32,
}

impl Table {
    /// 0031EFB2 selects the raw proxy when the model excludes a table transform.
    pub(crate) fn record(self, mem: &dyn TitleMemory, model: usize) -> Result<usize> {
        let index = mem.u8_at(model + 0x33)?;
        if mem.u16_at(model + 0x14)? != 0
            || mem.u8_at(model + 0x35)? & 1 != 0
            || u32::from(index) >= self.count
        {
            return Ok(0);
        }
        self.base
            .checked_add(usize::from(index) * 48)
            .ok_or_else(|| anyhow::anyhow!("carried transform record address overflow"))
    }
}

pub(crate) fn pair(
    mem: &dyn TitleMemory,
    camera: usize,
    proxy: usize,
    current: usize,
    previous: usize,
) -> Result<[u8; 128]> {
    transform_pair(mem, camera, [0x40, 0x80], |offset| {
        let record = if offset == 0x40 { current } else { previous };
        composed(mem, proxy, offset, record)
    })
}

/// 06343871/0634392B: A38C768+B8/C0 dispatch to 028A9980/0634FF60,
/// decoding the proxy before composition. The pose still encodes its own
/// scale, which transform_pair decodes when making each row camera-relative.
pub(crate) fn embedded_pair(
    mem: &dyn TitleMemory,
    camera: usize,
    proxy: usize,
    current: usize,
    previous: usize,
    decoded: bool,
) -> Result<[u8; 128]> {
    if !decoded {
        return pair(mem, camera, proxy, current, previous);
    }
    transform_pair(mem, camera, [0x40, 0x80], |offset| {
        let at = proxy
            .checked_add(offset)
            .ok_or_else(|| anyhow::anyhow!("embedded proxy matrix address overflow"))?;
        let record = if offset == 0x40 { current } else { previous };
        compose_record(mem, super::read_matrix(mem, at)?, record)
    })
}

pub(crate) fn composed(
    mem: &dyn TitleMemory,
    proxy: usize,
    offset: usize,
    record: usize,
) -> Result<Matrix> {
    let at = proxy
        .checked_add(offset)
        .ok_or_else(|| anyhow::anyhow!("carried proxy matrix address overflow"))?;
    compose_record(mem, raw_matrix(mem, at)?, record)
}

/// Compose the selected proxy rows with the 3x4 record at `record`.
/// A zero record keeps the rows. 00316CEB..00316E7F (00316860 TLS-A38h /
/// TLS-A30h instance rows) runs the same SIMD sequence as 0031F060.
pub(crate) fn compose_record(mem: &dyn TitleMemory, rows: Matrix, record: usize) -> Result<Matrix> {
    if record == 0 {
        return Ok(rows);
    }
    let mut bytes = [0; 48];
    mem.read(record, &mut bytes)?;
    let transposed = std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            let start = 16 * j + 4 * i;
            f32::from_le_bytes(bytes[start..start + 4].try_into().unwrap())
        })
    });
    Ok(compose(rows, transposed))
}

fn compose(proxy: Matrix, local: [[f32; 3]; 4]) -> Matrix {
    let [x, y, z] = local[0];
    let squared = z.mul_add(z, y.mul_add(y, x * x));
    let length = if squared < f32::MIN_POSITIVE {
        0.
    } else {
        squared.sqrt()
    };
    let inverse = if length == 0. { 1e8 } else { length.recip() };
    let mut out = proxy;
    for (row, axis) in out[..3].iter_mut().zip(local) {
        let [a, b, c] = axis.map(|v| v * inverse);
        for (i, value) in row.iter_mut().enumerate() {
            *value = c.mul_add(proxy[2][i], b.mul_add(proxy[1][i], a * proxy[0][i]));
        }
    }
    // Keep scale encoded until transform_pair decodes the final basis.
    out[1][3] = length - 1.;
    out[2][3] = length - 1.;
    let xy = 1. + proxy[1][3];
    let scales = [xy, xy, 1. + proxy[2][3]];
    for (i, scale) in scales.into_iter().enumerate() {
        let distance = local[3][i] * scale;
        for (value, axis) in out[3][..3].iter_mut().zip(proxy[i]) {
            *value = distance.mul_add(axis, *value);
        }
    }
    let mut packed = 0u32;
    let sectors = proxy[3][3].to_bits();
    for (i, value) in out[3][..2].iter_mut().enumerate() {
        let delta = (*value / 32.).trunc();
        *value -= delta * 32.;
        let base = (sectors >> (16 * i)) as i16;
        let sector = base.wrapping_add(delta as i16);
        packed |= u32::from(sector as u16) << (16 * i);
    }
    out[3][3] = f32::from_bits(packed);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const PROXY: Matrix = [
        [1., 0., 0., 0.],
        [0., 1., 0., 1.],
        [0., 0., 1., 2.],
        [31., -31., 4., f32::from_bits(0x8000_ffff)],
    ];

    #[test]
    fn model_selects_record_by_byte_index_unless_excluded_or_out_of_range() -> Result<()> {
        let mut mem = FakeMemory::default();
        let model = 0x10000;
        let table = Table {
            base: 0x30000,
            count: 3,
        };
        mem.put_u8(model + 0x33, 2)?;
        mem.write(model + 0x14, &0u16.to_le_bytes())?;
        mem.put_u8(model + 0x35, 2)?;
        assert_eq!(table.record(&mem, model)?, table.base + 96);
        let overflow = Table {
            base: usize::MAX - 95,
            ..table
        };
        assert!(overflow.record(&mem, model).is_err());
        mem.put_u8(model + 0x33, 3)?;
        assert_eq!(table.record(&mem, model)?, 0);
        mem.put_u8(model + 0x33, 0)?;
        assert_eq!(table.record(&mem, model)?, table.base);
        mem.put_u8(model + 0x35, 3)?;
        assert_eq!(table.record(&mem, model)?, 0);
        mem.put_u8(model + 0x35, 0)?;
        mem.write(model + 0x14, &0x100u16.to_le_bytes())?;
        assert_eq!(table.record(&mem, model)?, 0);
        Ok(())
    }

    #[test]
    fn sector_words_wrap_independently_and_remainder_truncates_toward_zero() {
        let mut local = [[0.; 3]; 4];
        local[3] = [1., -1., 2.];
        let rows = compose(PROXY, local);
        assert_eq!(&rows[3][..3], &[1., -1., 10.]);
        assert_eq!(rows[3][3].to_bits(), 0x7fff_0000);
        assert_eq!(rows[1][3], -1.);
        assert_eq!(rows[2][3], -1.);
    }

    #[test]
    fn sector_deltas_saturate_before_wrapping_add() {
        let mut local = [[0.; 3]; 4];
        local[3] = [640000., -640000., 0.];
        let rows = compose(PROXY, local);
        assert_eq!(&rows[3][..3], &[31., -31., 4.]);
        assert_eq!(rows[3][3].to_bits(), 0x0000_7ffe);
    }

    #[test]
    fn carried_planes_follow_each_model_in_the_same_proxy() -> Result<()> {
        let mut mem = FakeMemory::default();
        for i in 0..4 {
            mem.put_f32(0x205c0 + 20 * i, 1.)?;
        }
        for i in 0..3 {
            mem.put_f32(0x10040 + 20 * i, 1.)?;
            mem.put_f32(0x30000 + 20 * i, 1.)?;
            mem.put_f32(0x30030 + 20 * i, 1.)?;
        }
        mem.put_f32(0x3000c, 5.)?;
        mem.put_f32(0x3003c, -9.)?;
        for (pose, x) in [(0x30000, 5.), (0x30030, -9.), (0, 0.)] {
            let planes = super::super::carried_planes(&mem, 0x20000, 0x10000, pose)?;
            assert_eq!(planes[3], [x, 0., 0., 1.]);
            let rows = pair(&mem, 0x20000, 0x10000, pose, pose)?;
            assert_eq!(f32::from_le_bytes(rows[48..52].try_into()?), x);
        }
        Ok(())
    }

    #[test]
    fn embedded_decodes_each_proxy_before_its_rotated_pose() -> Result<()> {
        let mut mem = FakeMemory::default();
        let proxy = 0x10000;
        let camera = 0x20000;
        let current = 0x30000;
        let previous = 0x30030;
        let mut now = PROXY;
        now[3] = [0.; 4];
        let mut then = now;
        then[1][3] = 3.;
        then[2][3] = 4.;
        for (addr, rows) in [(proxy + 0x40, now), (proxy + 0x80, then)] {
            for (i, value) in rows.into_iter().flatten().enumerate() {
                mem.put_f32(addr + 4 * i, value)?;
            }
        }
        // Opposite quarter turns about Y with different uniform pose scales.
        for (addr, s) in [(current, 2.), (previous, -3.)] {
            let pose = [[0., 0., -s, 1.], [0., f32::abs(s), 0., 0.], [s, 0., 0., 2.]];
            for (i, value) in pose.into_iter().flatten().enumerate() {
                mem.put_f32(addr + 4 * i, value)?;
            }
        }
        let raw = embedded_pair(&mem, camera, proxy, current, previous, false)?;
        assert_eq!(raw, pair(&mem, camera, proxy, current, previous)?);
        let decoded = embedded_pair(&mem, camera, proxy, current, previous, true)?;
        assert_ne!(decoded, raw);
        let expected = [
            [0., 0., 6., 0.],
            [0., 4., 0., 0.],
            [-4., 0., 0., 0.],
            [2., 0., 6., 1.],
            [0., 0., -15., 0.],
            [0., 12., 0., 0.],
            [12., 0., 0., 0.],
            [4., 0., 10., 1.],
        ];
        for (word, value) in decoded.chunks_exact(4).zip(expected.into_iter().flatten()) {
            assert_eq!(f32::from_le_bytes(word.try_into()?), value);
        }
        Ok(())
    }

    #[test]
    fn selected_current_transposes_and_scales_once_previous_keeps_proxy() -> Result<()> {
        let mut mem = FakeMemory::default();
        for addr in [0x10040, 0x10080] {
            for (i, value) in PROXY.into_iter().flatten().enumerate() {
                mem.put_f32(addr + 4 * i, value)?;
            }
        }
        let record = [[0., -4., 0., 1.], [4., 0., 0., -1.], [0., 0., 4., 2.]];
        for (i, value) in record.into_iter().flatten().enumerate() {
            mem.put_f32(0x30000 + 4 * i, value)?;
        }
        for (i, value) in [1., 2., 3.].into_iter().enumerate() {
            mem.put_f32(0x20400 + 4 * i, value)?;
        }
        mem.put_u32(0x2040c, PROXY[3][3].to_bits())?;
        let bytes = pair(&mem, 0x20000, 0x10000, 0x30000, 0)?;
        let expected: [[f32; 4]; 8] = [
            [0., 4., 0., 0.],
            [-4., 0., 0., 0.],
            [0., 0., 4., 0.],
            [32., -35., 7., 1.],
            [2., 0., 0., 0.],
            [0., 2., 0., 0.],
            [0., 0., 3., 0.],
            [30., -33., 1., 1.],
        ];
        for (word, value) in bytes.chunks_exact(4).zip(expected.into_iter().flatten()) {
            assert_eq!(f32::from_le_bytes(word.try_into().unwrap()), value);
        }
        Ok(())
    }
}
