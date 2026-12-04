//! Native recorder inputs for the unlit proxy-box draws of the legacy frame job
//! (ELF 036B7D2E..036B89C7, im pass 93 = VS30/PS14, selector 5c).
//!
//! Engine producer: 01982240 (vtable A1BAB80 slot +0x90, the main view object
//! BF04DF8) walks the live items of pool 0BDAF7F8 (0x50-byte items), frustum
//! tests them against the camera at DCCA190 and writes visible ones as 0x60-byte
//! records to 0BDAF818, count at 0BDAF814. The frame job consumes them:
//! per record it expands a shape basis, draws a shared unit mesh with pass 93
//! and then writes a GPU event keyed by the record's query slot (+0x50).
//!
//! This module owns only the PC-native meaning of one record and the matrix
//! the title builds for the box shape (case 0). No console layouts, no Vulkan
//! calls: the Vulkan recorder (pipelines from sv-shader, round 31) implements
//! [`UnlitBoxRecorder`]. Shapes 1..3 are refused, never skipped.

use anyhow::{Result, bail, ensure};

/// Size of one record at 0BDAF818 (frame loop advances rbx by 0x60 at 036B89C0).
pub const RECORD_STRIDE: usize = 0x60;
/// Technique/selector the engine binds for the draws (0BDAF828 / 0BDAF830).
pub const UNLIT_SELECTOR: u8 = 0x5c;
/// Pass index inside the mounted `im` technique 8E1ECA88 (VS30 / PS14).
pub const UNLIT_PASS: u8 = 93;

/// Record +0x54 selects the shape (jump table 036B7E0C, four cases).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProxyShape {
    /// Case 0: indexed draw of the unit mesh at BF00F30 (036B83D9 RendererDrawIndexed).
    Box,
    /// Case 1: mesh BF00F38 through 011DE310 + 01987310.
    Shape1,
    /// Case 2: mesh BF00F40 through 011DE310 + 01987310.
    Shape2,
    /// Case 3: mesh BF00F28 through 011DE310 + 01987310.
    Shape3,
}

impl ProxyShape {
    pub fn from_word(word: u32) -> Result<Self> {
        Ok(match word {
            0 => Self::Box,
            1 => Self::Shape1,
            2 => Self::Shape2,
            3 => Self::Shape3,
            // 036B7DF1 `ja def_36B7E0C`: the engine falls to the query write only.
            other => bail!("unlit proxy record shape word {other:#x} is outside 0..=3"),
        })
    }
}

/// One visible record, decoded from the 0x60 bytes 01982240 wrote.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UnlitBoxRecord {
    /// Basis rows (pool item +0x00/+0x10/+0x20 with the w lane cleared, 019826CE..DA).
    pub basis: [[f32; 3]; 3],
    /// Centre (item +0x30, stored unblended at record +0x30).
    pub center: [f32; 3],
    /// Per-axis extents the frame job multiplies into the rows ([+40],[+44],[+48]).
    pub extents: [f32; 3],
    /// Record +0x50: slot of the visibility result (`[BDAF800+8][pool index]`).
    pub query_slot: u32,
    pub shape: ProxyShape,
}

fn f32_at(bytes: &[u8], at: usize) -> f32 {
    f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

impl UnlitBoxRecord {
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() >= RECORD_STRIDE, "unlit record shorter than 0x60 bytes");
        let mut basis = [[0.0; 3]; 3];
        for (row, out) in basis.iter_mut().enumerate() {
            for (lane, v) in out.iter_mut().enumerate() {
                *v = f32_at(bytes, row * 0x10 + lane * 4);
            }
            // 019826CE..DA blends the item's w lane (packed extents) to zero.
            ensure!(
                f32_at(bytes, row * 0x10 + 12) == 0.0,
                "unlit record basis row {row} w lane is not cleared"
            );
        }
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        Ok(Self {
            basis,
            center: [f32_at(bytes, 0x30), f32_at(bytes, 0x34), f32_at(bytes, 0x38)],
            extents: [f32_at(bytes, 0x40), f32_at(bytes, 0x44), f32_at(bytes, 0x48)],
            query_slot: word(0x50),
            shape: ProxyShape::from_word(word(0x54))?,
        })
    }

    /// Decode `count` consecutive records (`[0BDAF814]` of them at `[0BDAF818]`).
    pub fn decode_all(bytes: &[u8], count: usize) -> Result<Vec<Self>> {
        ensure!(
            count.checked_mul(RECORD_STRIDE).is_some_and(|n| n <= bytes.len()),
            "unlit record count {count} exceeds the {} byte buffer",
            bytes.len()
        );
        bytes.chunks_exact(RECORD_STRIDE).take(count).map(Self::decode).collect()
    }

    /// Model-to-clip rows the title stores at context +0x510..+0x540 for the box
    /// shape (036B7E0E..036B7F9E): rows 0..2 are `r_i * extent_i` projected by the
    /// four view-projection rows (ctx +0x5C0..+0x5F0), row 3 is the centre.
    /// `vp[k]` is the k-th row vector the title multiplies lane k of the input by.
    pub fn box_clip_rows(&self, vp: &[[f32; 4]; 4]) -> [[f32; 4]; 4] {
        let project = |v: [f32; 3], w: f32| {
            let mut out = [0.0f32; 4];
            for (lane, o) in out.iter_mut().enumerate() {
                *o = v[0] * vp[0][lane] + v[1] * vp[1][lane] + v[2] * vp[2][lane] + w * vp[3][lane];
            }
            out
        };
        let mut rows = [[0.0; 4]; 4];
        for i in 0..3 {
            let b = self.basis[i];
            let e = self.extents[i];
            rows[i] = project([b[0] * e, b[1] * e, b[2] * e], 0.0);
        }
        rows[3] = project(self.center, 1.0);
        rows
    }
}

/// Implemented by the Vulkan side once sv-shader provides the pass-93 pipelines.
pub trait UnlitBoxRecorder {
    /// Draw the unit box mesh with the pass-93 pipeline and the given model-to-clip rows,
    /// bracketed by an occlusion query whose result is published at `rec.query_slot`.
    fn record_box(&mut self, rec: &UnlitBoxRecord, clip_rows: &[[f32; 4]; 4]) -> Result<()>;
}

/// Run the per-record loop of 036B7D81..036B89C7. Shapes 1..3 are not recovered
/// yet; they fail loudly instead of dropping the engine's draw.
pub fn record_frame<R: UnlitBoxRecorder>(
    recorder: &mut R,
    records: &[UnlitBoxRecord],
    vp: &[[f32; 4]; 4],
) -> Result<()> {
    for rec in records {
        match rec.shape {
            ProxyShape::Box => recorder.record_box(rec, &rec.box_clip_rows(vp))?,
            other => bail!("unlit proxy shape {other:?} has no recovered mesh/recipe yet"),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(shape: u32) -> [u8; RECORD_STRIDE] {
        let mut b = [0u8; RECORD_STRIDE];
        let put = |b: &mut [u8], at: usize, v: f32| b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        put(&mut b, 0x00, 1.0);
        put(&mut b, 0x14, 1.0);
        put(&mut b, 0x28, 1.0);
        put(&mut b, 0x30, 5.0);
        put(&mut b, 0x40, 2.0);
        put(&mut b, 0x44, 3.0);
        put(&mut b, 0x48, 4.0);
        b[0x50..0x54].copy_from_slice(&7u32.to_le_bytes());
        b[0x54..0x58].copy_from_slice(&shape.to_le_bytes());
        b
    }

    #[test]
    fn decodes_and_projects_identity() {
        let r = UnlitBoxRecord::decode(&record(0)).unwrap();
        assert_eq!(r.shape, ProxyShape::Box);
        assert_eq!(r.query_slot, 7);
        let id = [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.], [0., 0., 0., 1.]];
        let rows = r.box_clip_rows(&id);
        assert_eq!(rows[0], [2., 0., 0., 0.]);
        assert_eq!(rows[1], [0., 3., 0., 0.]);
        assert_eq!(rows[2], [0., 0., 4., 0.]);
        assert_eq!(rows[3], [5., 0., 0., 1.]);
    }

    #[test]
    fn rejects_bad_shape_and_dirty_w() {
        assert!(UnlitBoxRecord::decode(&record(4)).is_err());
        let mut b = record(0);
        b[0x0c..0x10].copy_from_slice(&1.0f32.to_le_bytes());
        assert!(UnlitBoxRecord::decode(&b).is_err());
        assert!(UnlitBoxRecord::decode_all(&record(0), 2).is_err());
    }

    struct Count(usize);
    impl UnlitBoxRecorder for Count {
        fn record_box(&mut self, _: &UnlitBoxRecord, _: &[[f32; 4]; 4]) -> Result<()> {
            self.0 += 1;
            Ok(())
        }
    }

    #[test]
    fn shapes_other_than_box_are_refused_not_skipped() {
        let id = [[0.0; 4]; 4];
        let mut c = Count(0);
        let boxr = UnlitBoxRecord::decode(&record(0)).unwrap();
        let s1 = UnlitBoxRecord::decode(&record(1)).unwrap();
        record_frame(&mut c, &[boxr], &id).unwrap();
        assert_eq!(c.0, 1);
        assert!(record_frame(&mut c, &[s1], &id).is_err());
    }
}
