//! Native recorder inputs for the unlit proxy-box draws of the legacy frame job
//! (ELF 036B7D2E..036B89C7, im pass 93 = VS30/PS14, selector 5c).
//!
//! Engine producer: 01982240 (vtable A1BAB80 slot +0x90, the main view object
//! BF04DF8) walks the live items of pool 0BDAF7F8 (0x50-byte items), frustum
//! tests them against the camera at DCCA190 and writes visible ones as 0x60-byte
//! records to 0BDAF818, count at 0BDAF814, capacity at 0BDAF810. The frame job
//! consumes them: per record it opens the record's query (R1), resolves pass 93
//! (R2), switches on the shape word (R3, jump table 09D2F714), draws one of four
//! shared unit meshes (R4), restores the camera constants (R5) and closes the
//! query keyed by the record's slot (+0x50, R6).
//!
//! This module owns only the PC-native meaning of one record, the matrix the
//! title builds for it and the stock per-record order. No console layouts, no
//! Vulkan calls: the Vulkan recorder implements [`UnlitBoxRecorder`].

use anyhow::{Result, ensure};

/// Size of one record at 0BDAF818 (frame loop advances rbx by 0x60 at 036B89C0).
pub const RECORD_STRIDE: usize = 0x60;
/// Technique/selector the engine binds for the draws (0BDAF828 / 0BDAF830).
pub const UNLIT_SELECTOR: u8 = 0x5c;
/// Pass index inside the mounted `im` technique 8E1ECA88 (VS30 / PS14).
pub const UNLIT_PASS: u8 = 93;

/// Record +0x54 selects the shape (036B7DEA..036B7E0C, jump table 09D2F714).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProxyShape {
    /// Case 0 (036B7E0E): inline matrix publish, `RendererDrawIndexed` of BF00F30 (036B83D9).
    Box,
    /// Case 1 (036B8681): mesh BF00F38 through 011DE310 + 01987310 (036B8771).
    Shape1,
    /// Case 2 (036B8498): mesh BF00F40 through 011DE310 + 01987310 (036B858D).
    Shape2,
    /// Case 3 (036B85A5): mesh BF00F28 through 011DE310 + 01987310 (036B8771).
    Shape3,
    /// Word > 3: 036B7DF1 `ja 036B87A5`, no draw and no camera restore; the
    /// query end (R6) still runs.
    NoDraw(u32),
}

impl ProxyShape {
    pub fn from_word(word: u32) -> Self {
        match word {
            0 => Self::Box,
            1 => Self::Shape1,
            2 => Self::Shape2,
            3 => Self::Shape3,
            other => Self::NoDraw(other),
        }
    }

    /// The unit mesh the case draws, `None` for the default arm.
    pub fn mesh(self) -> Option<UnlitMesh> {
        Some(match self {
            Self::Box => UnlitMesh::Box,
            Self::Shape1 => UnlitMesh::Bf00f38,
            Self::Shape2 => UnlitMesh::Bf00f40,
            Self::Shape3 => UnlitMesh::Bf00f28,
            Self::NoDraw(_) => return None,
        })
    }
}

/// The four row-180 unit meshes (`startup_row180_geometry.rs`, vertex stride 24,
/// UINT16 indices). The draw uses `index_count` = `w[mesh+0xA]`, first index 0,
/// vertex offset 0 (`RendererDrawIndexed(ctx, w[mesh+0xA], 0, 0)`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum UnlitMesh {
    /// `qword 0BF00F28` (`Row180GeometrySlot0`): 256 vertices, 1440 indices.
    Bf00f28,
    /// `qword 0BF00F30` (`WitnessR51S11ProbesG100`): the unit box, 24 vertices, 36 indices.
    Box,
    /// `qword 0BF00F38` (`Row180GeometrySlot2`): 32 vertices, 180 indices.
    Bf00f38,
    /// `qword 0BF00F40` (`Row180GeometrySlot3`): 130 vertices, 768 indices.
    Bf00f40,
}

impl UnlitMesh {
    /// ELF VA of the qword slot holding the mesh object.
    pub const fn slot_va(self) -> u32 {
        match self {
            Self::Bf00f28 => 0x0BF0_0F28,
            Self::Box => 0x0BF0_0F30,
            Self::Bf00f38 => 0x0BF0_0F38,
            Self::Bf00f40 => 0x0BF0_0F40,
        }
    }

    /// Index in the row-180 geometry bank (builder order F28, F30, F38, F40).
    pub const fn bank_index(self) -> usize {
        match self {
            Self::Bf00f28 => 0,
            Self::Box => 1,
            Self::Bf00f38 => 2,
            Self::Bf00f40 => 3,
        }
    }

    /// `[vertices, indices]` the row-180 builders upload.
    pub const fn counts(self) -> [u32; 2] {
        match self {
            Self::Bf00f28 => [256, 1440],
            Self::Box => [24, 36],
            Self::Bf00f38 => [32, 180],
            Self::Bf00f40 => [130, 768],
        }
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
            shape: ProxyShape::from_word(word(0x54)),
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

    /// Decode the live list: `count = [0BDAF814]` records of the array whose
    /// capacity is `[0BDAF810]`. 01982240 never writes past the capacity, so a
    /// count above it means the cells are not the producer's list; reading on
    /// would draw from foreign memory.
    pub fn decode_live(bytes: &[u8], count: u32, capacity: u32) -> Result<Vec<Self>> {
        ensure!(
            count <= capacity,
            "im record count [0BDAF814]={count} exceeds capacity [0BDAF810]={capacity}"
        );
        Self::decode_all(bytes, count as usize)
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

/// Implemented by the Vulkan side. Called in the stock per-record order of
/// 036B7D81..036B89C7; the block-level timer begin/end (036B7D29, 036B8D8B) and
/// the three fixed-function ids (036B7B79..036B7D22) belong to the caller.
pub trait UnlitBoxRecorder {
    /// R1 036B7DB3 `PrepareDeferredLightingContextWork(ctx, slotRec, [rec+0x50])`.
    fn query_begin(&mut self, rec: &UnlitBoxRecord) -> Result<()>;
    /// R2 036B7DE5 `ResolveRetailTechniquePassAndRecipe([0BDAF828], ctx, [0BDAF830], 0)`:
    /// runs for every record, including the no-draw arm.
    fn select_pass(&mut self) -> Result<()>;
    /// R4: publish `clip_rows` (the record's model-to-clip rows, identical for all
    /// four cases because 011DE310 re-derives R4a's rows) and draw `mesh` with the
    /// pass-93 pipeline.
    fn record_mesh(
        &mut self,
        mesh: UnlitMesh,
        rec: &UnlitBoxRecord,
        clip_rows: &[[f32; 4]; 4],
    ) -> Result<()>;
    /// R5 036B877F..036B8A14: `if byte[camera+0x715] == 0 ->
    /// ActivateViewportCameraConstants(camera, ...)`; the recorder reads the byte.
    fn restore_camera(&mut self) -> Result<()>;
    /// R6 036B890E..036B89B9: query end for `[rec+0x50]`.
    fn query_end(&mut self, rec: &UnlitBoxRecord) -> Result<()>;
}

/// What [`record_frame`] did, for the caller's receipt and log line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameSummary {
    pub records: usize,
    /// Draws per [`UnlitMesh::bank_index`].
    pub draws: [usize; 4],
    /// Records that took the `ja 036B87A5` arm.
    pub no_draw: usize,
}

/// Run the per-record loop of 036B7D81..036B89C7 in stock order.
pub fn record_frame<R: UnlitBoxRecorder>(
    recorder: &mut R,
    records: &[UnlitBoxRecord],
    vp: &[[f32; 4]; 4],
) -> Result<FrameSummary> {
    let mut summary = FrameSummary { records: records.len(), ..FrameSummary::default() };
    for rec in records {
        recorder.query_begin(rec)?;
        recorder.select_pass()?;
        match rec.shape.mesh() {
            Some(mesh) => {
                recorder.record_mesh(mesh, rec, &rec.box_clip_rows(vp))?;
                recorder.restore_camera()?;
                summary.draws[mesh.bank_index()] += 1;
            }
            None => summary.no_draw += 1,
        }
        recorder.query_end(rec)?;
    }
    Ok(summary)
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
    fn rejects_dirty_w_and_short_buffers() {
        let mut b = record(0);
        b[0x0c..0x10].copy_from_slice(&1.0f32.to_le_bytes());
        assert!(UnlitBoxRecord::decode(&b).is_err());
        assert!(UnlitBoxRecord::decode_all(&record(0), 2).is_err());
    }

    #[test]
    fn shape_words_map_to_the_jump_table() {
        let mesh = |w| UnlitBoxRecord::decode(&record(w)).unwrap().shape.mesh();
        assert_eq!(mesh(0), Some(UnlitMesh::Box));
        assert_eq!(mesh(1), Some(UnlitMesh::Bf00f38));
        assert_eq!(mesh(2), Some(UnlitMesh::Bf00f40));
        assert_eq!(mesh(3), Some(UnlitMesh::Bf00f28));
        assert_eq!(UnlitBoxRecord::decode(&record(4)).unwrap().shape, ProxyShape::NoDraw(4));
        assert_eq!(mesh(0xffff_ffff), None);
        assert_eq!(UnlitMesh::Box.counts(), [24, 36]);
        assert_eq!(UnlitMesh::Bf00f28.slot_va(), 0x0BF0_0F28);
    }

    #[test]
    fn live_decode_is_bounded_by_capacity() {
        let mut bytes = record(0).to_vec();
        bytes.extend_from_slice(&record(2));
        assert_eq!(UnlitBoxRecord::decode_live(&bytes, 2, 2).unwrap().len(), 2);
        assert_eq!(UnlitBoxRecord::decode_live(&bytes, 0, 0).unwrap().len(), 0);
        assert!(UnlitBoxRecord::decode_live(&bytes, 2, 1).is_err());
    }

    #[derive(Default)]
    struct Trace(Vec<String>);
    impl UnlitBoxRecorder for Trace {
        fn query_begin(&mut self, r: &UnlitBoxRecord) -> Result<()> {
            self.0.push(format!("begin {}", r.query_slot));
            Ok(())
        }
        fn select_pass(&mut self) -> Result<()> {
            self.0.push("pass".into());
            Ok(())
        }
        fn record_mesh(&mut self, m: UnlitMesh, r: &UnlitBoxRecord, rows: &[[f32; 4]; 4]) -> Result<()> {
            assert_eq!(*rows, r.box_clip_rows(&ID));
            self.0.push(format!("draw {m:?}"));
            Ok(())
        }
        fn restore_camera(&mut self) -> Result<()> {
            self.0.push("restore".into());
            Ok(())
        }
        fn query_end(&mut self, r: &UnlitBoxRecord) -> Result<()> {
            self.0.push(format!("end {}", r.query_slot));
            Ok(())
        }
    }
    const ID: [[f32; 4]; 4] = [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.], [0., 0., 0., 1.]];

    #[test]
    fn records_run_in_stock_order_and_default_arm_only_closes_the_query() {
        let recs: Vec<_> = [0, 3, 9]
            .iter()
            .map(|&w| UnlitBoxRecord::decode(&record(w)).unwrap())
            .collect();
        let mut t = Trace::default();
        let summary = record_frame(&mut t, &recs, &ID).unwrap();
        assert_eq!(
            t.0,
            [
                "begin 7", "pass", "draw Box", "restore", "end 7",
                "begin 7", "pass", "draw Bf00f28", "restore", "end 7",
                "begin 7", "pass", "end 7",
            ]
        );
        assert_eq!(summary, FrameSummary { records: 3, draws: [1, 1, 0, 0], no_draw: 1 });
    }
}
