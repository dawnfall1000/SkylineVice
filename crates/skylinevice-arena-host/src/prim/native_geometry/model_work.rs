//! 00300380, uninstanced model branch. The caller owns the meshlet root
//! bound at storage slot 1. Slot 0 holds these records and one transform.
use super::title_mem::TitleMemory;
use anyhow::{Result, ensure};

#[derive(Debug)]
pub(super) struct ModelWork {
    pub(super) material: Option<super::material_bind::ModelPayload>,
    pub(super) groups: u32,
    pub(super) count: u32,
    pub(super) view: usize,
    pub(super) phase: u32,
    pub(super) records: Vec<[u32; 6]>,
    pub(super) transform: [f32; 12],
}

impl ModelWork {
    pub(super) fn blob(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(self.records.len() * 24 + 48);
        for word in self.records.iter().flatten() {
            bytes.extend_from_slice(&word.to_le_bytes());
        }
        for value in self.transform {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        bytes
    }

    /// CS656 reads the prefix beginning at +60h of the 063EEB00 parameter
    /// record. The empty reverse list starts just past the single transform.
    pub(super) fn constants(&self, mem: &impl TitleMemory) -> Result<[u8; 244]> {
        let mut bytes = [0; 244];
        let transform = self.groups * 24;
        bytes[4..8].copy_from_slice(&transform.to_le_bytes());
        bytes[8..12].copy_from_slice(&(transform + 48).to_le_bytes());

        let matrix = |offset: usize| -> Result<[u8; 64]> {
            let mut raw = [0; 64];
            mem.read(self.view + offset, &mut raw)?;
            Ok(raw)
        };
        let left = matrix(0x280)?;
        let right = matrix(0x80)?;
        bytes[0x0c..0x4c].copy_from_slice(&left);
        bytes[0x4c..0x8c].copy_from_slice(&right);
        // 063EECB4 switches only the product inputs in phase 65.
        let (left, right) = if self.phase == 65 {
            (matrix(0x380)?, matrix(0x180)?)
        } else {
            (left, right)
        };
        for (out, value) in bytes[0x8c..0xcc].chunks_exact_mut(4).zip(compose(left, right)) {
            out.copy_from_slice(&value.to_le_bytes());
        }
        mem.read(self.view + 0x400, &mut bytes[0xcc..0xdc])?;
        mem.read(self.view + 0x320, &mut bytes[0xdc..0xe8])?;
        mem.read(self.view + 0x330, &mut bytes[0xe8..])?;
        Ok(bytes)
    }
}

fn compose(left: [u8; 64], right: [u8; 64]) -> [f32; 16] {
    let decode = |raw: [u8; 64]| -> [f32; 16] {
        std::array::from_fn(|i| f32::from_le_bytes(raw[4 * i..4 * i + 4].try_into().unwrap()))
    };
    let a = decode(left);
    let b = decode(right);
    std::array::from_fn(|i| {
        let row = i / 4 * 4;
        let col = i % 4;
        // 063EED73 starts with Y, then accumulates W, X, Z using FMA.
        let y = a[row + 1] * b[4 + col];
        let yw = a[row + 3].mul_add(b[12 + col], y);
        let ywx = a[row].mul_add(b[col], yw);
        a[row + 2].mul_add(b[8 + col], ywx)
    })
}

/// 000A7B10 passes zero for the instance count, selecting one implicit
/// instance. Each native dispatch owns its own row and output range.
pub(super) fn prepare(
    mem: &impl TitleMemory,
    tls: usize,
    wrapper: usize,
    flags: u16,
    tier: u8,
    raster_three: bool,
) -> Result<ModelWork> {
    // 00300793 passes this bit pair to 01319F00. It adds 2 to the
    // selected pass and changes both the stage and the scalar flags.
    ensure!(flags & 0x300 == 0, "00300380 extended culling requires CS657");
    ensure!(tier < 9, "00300380 model cull tier {tier} needs extended records");
    ensure!(flags & 0x80 == 0, "00300380 model cull needs the reverse index list");
    ensure!(tls >= 0x10ec, "00300380 model cull missing TLS");
    ensure!(
        mem.u64_at(tls - 0x10e8)? == 0,
        "00300380 model cull alternate transform source needs resolution"
    );
    let view = mem.u64_at(tls - 0x20)? as usize;
    let phase = mem.u32_at(tls - 0x10e0)?;
    let count = mem.u32_at(wrapper + 8)? & 0x7fff;
    let groups = count.div_ceil(64);

    // LABEL_62 inserts the three origin-relative translation components
    // into W of the source basis rows, ignoring the original W values.
    let mut transform = [0.0; 12];
    for (i, row) in transform.chunks_exact_mut(4).enumerate() {
        for (j, value) in row[..3].iter_mut().enumerate() {
            *value = mem.f32_at(view + 16 * i + 4 * j)?;
        }
        row[3] = mem.f32_at(view + 0x30 + 4 * i)? - mem.f32_at(view + 0xf0 + 4 * i)?;
    }

    // CS656 reads 24 bytes per group and selects the meshlet root with
    // the low 24 bits. Transform, instance, output base and row start at 0.
    let mode = u32::from(mem.u8_at(view + 0x714)?);
    let tag = u32::from(raster_three) + 4 * u32::from((flags >> 6) & 1) + 8 * (mode ^ 1) + 2;
    let auxiliary = mem.u32_at(tls - 0x10ec)?;
    let records = (0..groups)
        .map(|group| [1 | (tag << 24), 0, auxiliary, group * 64, 0, 0])
        .collect();
    Ok(ModelWork { material: None, groups, count, view, phase, records, transform })
}

#[cfg(test)]
mod tests {
    use super::super::title_mem::FakeMemory;
    use super::*;

    const TLS: usize = 0x20000;
    const VIEW: usize = 0x30000;
    const WRAPPER: usize = 0x40000;

    #[test]
    fn forward_blob_and_phase_camera() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_u64(TLS - 0x20, VIEW as u64)?;
        mem.put_u32(TLS - 0x10e0, 70)?;
        mem.put_u32(WRAPPER + 8, 65)?;
        mem.put_f32(VIEW + 0x30, -2.5)?;
        let mut shear = [0.0_f32; 16];
        let mut scale = [0.0_f32; 16];
        for i in 0..4 {
            shear[5 * i] = 1.0;
            scale[5 * i] = (2 + i) as f32;
        }
        shear[1] = 7.0;
        let encode = |values: [f32; 16]| {
            values.into_iter().flat_map(f32::to_le_bytes).collect::<Vec<_>>()
        };
        for (offset, values) in [(0x280, shear), (0x80, scale), (0x380, scale), (0x180, shear)] {
            mem.write(VIEW + offset, &encode(values))?;
        }
        mem.write(VIEW + 0x400, &[1; 16])?;
        mem.write(VIEW + 0x320, &[2; 16])?;
        mem.write(VIEW + 0x330, &[3; 16])?;
        let mut work = prepare(&mem, TLS, WRAPPER, 3, 8, false)?;
        let blob = work.blob();
        assert_eq!(blob.len(), 96);
        assert_eq!(&blob[0..4], &0x0a00_0001_u32.to_le_bytes());
        assert_eq!(&blob[36..40], &64_u32.to_le_bytes());
        assert_eq!(&blob[60..64], &(-2.5_f32).to_le_bytes());
        for (phase, xy) in [(70, 21.0), (65, 14.0)] {
            work.phase = phase;
            let bytes = work.constants(&mem)?;
            assert_eq!(bytes[..12], [0, 0, 0, 0, 48, 0, 0, 0, 96, 0, 0, 0]);
            assert_eq!(bytes[0x0c..0x4c], encode(shear));
            assert_eq!(bytes[0x4c..0x8c], encode(scale));
            let mut product = scale;
            product[1] = xy;
            assert_eq!(bytes[0x8c..0xcc], encode(product));
            assert_eq!(bytes[0xcc..0xdc], [1; 16]);
            assert_eq!(bytes[0xdc..0xe8], [2; 12]);
            assert_eq!(bytes[0xe8..], [3; 12]);
        }
        Ok(())
    }

    #[test]
    fn camera_product_preserves_fused_order() {
        let mut left = [0_u8; 64];
        let mut right = [0_u8; 64];
        let eps = f32::EPSILON;
        for (k, value) in [1.0, 1.0, 1.0, 1.0 + eps].into_iter().enumerate() {
            left[4 * k..4 * k + 4].copy_from_slice(&value.to_le_bytes());
        }
        // Column zero exposes a separate multiply and add. Column one loses
        // X if it is added before Y and W cancel.
        let large = 2.0_f32.powi(40);
        for (i, value) in [
            (4, -(1.0 + 2.0 * eps)),
            (12, 1.0 + eps),
            (1, 1.0),
            (5, large * (1.0 + eps)),
            (13, -large),
        ] {
            right[4 * i..4 * i + 4].copy_from_slice(&value.to_le_bytes());
        }
        let product = compose(left, right);
        assert_eq!(product[0], eps * eps);
        assert_eq!(product[1], 1.0);
    }

    #[test]
    fn job70_implicit_instance() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_u64(TLS - 0x20, VIEW as u64)?;
        mem.put_u32(TLS - 0x10e0, 70)?;
        mem.put_u8(VIEW + 0x714, 1)?;
        mem.put_u32(WRAPPER + 8, 0x033e_0007)?;
        let translation = [2080.0_f32, 1504.0, 4.4375];
        let origin = [0x4503_e79b, 0x44bd_273d, 0x41a2_43dc].map(f32::from_bits);
        for i in 0..3 {
            mem.put_f32(VIEW + 20 * i, 1.0)?;
            mem.put_f32(VIEW + 0x30 + 4 * i, translation[i])?;
            mem.put_f32(VIEW + 0xf0 + 4 * i, origin[i])?;
        }
        let work = prepare(&mem, TLS, WRAPPER, 0x1043, 8, false)?;
        assert_eq!((work.view, work.phase, work.count, work.groups), (VIEW, 70, 7, 1));
        assert_eq!(work.records, [[0x0600_0001, 0, 0, 0, 0, 0]]);
        assert_eq!(work.transform, [
            1.0, 0.0, 0.0, translation[0] - origin[0],
            0.0, 1.0, 0.0, translation[1] - origin[1],
            0.0, 0.0, 1.0, translation[2] - origin[2],
        ]);
        Ok(())
    }

    #[test]
    fn record_groups_and_alternate_inputs() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_u64(TLS - 0x20, VIEW as u64)?;
        mem.put_u32(TLS - 0x10ec, 0xabcd)?;
        for (count, groups) in [(0, 0), (1, 1), (64, 1), (65, 2), (0x7fff, 512)] {
            mem.put_u32(WRAPPER + 8, 0xffff_8000 | count)?;
            let work = prepare(&mem, TLS, WRAPPER, 3, 8, true)?;
            assert_eq!((work.count, work.groups), (count, groups));
            assert_eq!(work.records.len(), groups as usize);
            for (i, record) in work.records.iter().enumerate() {
                assert_eq!(*record, [0x0b00_0001, 0, 0xabcd, i as u32 * 64, 0, 0]);
            }
        }
        assert!(prepare(&mem, TLS, WRAPPER, 0x103, 8, false).is_err());
        assert!(prepare(&mem, TLS, WRAPPER, 3, 9, false).is_err());
        assert!(prepare(&mem, TLS, WRAPPER, 0x83, 8, false).is_err());
        mem.put_u64(TLS - 0x10e8, VIEW as u64)?;
        assert!(prepare(&mem, TLS, WRAPPER, 3, 8, false).is_err());
        Ok(())
    }
}
