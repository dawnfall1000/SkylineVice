//! The S5 post pass list of `RenderFrameWithTemporalReconstruction` 03837D00
//! (spec S5 section 6, `passlist_post_03837D00.tsv`, 214 call rows) grouped
//! into the 28 native passes PO-01..PO-28.
//!
//! Row grouping follows the spec table's first-call VAs [R]. Rows the spec
//! table does not name explicitly are attached to the pass that precedes them
//! in code order [I]: seq 5-7 (`sub_937800`, `sub_26A7A0`, `sub_16478C0`)
//! to PO-02, seq 73-76 (range-145 IM rectangle) to PO-13, seq 87
//! (`sub_12DE850`) to PO-14, seq 151-152 to PO-22, seq 192-193 to PO-26.
//! PO-05 has two code segments: the DOF block PO-06 (seq 13-15) sits between
//! its first two and last three `taa_utilities` dispatches [R tsv order].

use sv_frame::frame_graph::{EngineGlobals, Gate, RangeId};

/// What the native owner does when a pass runs without a native recorder.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Missing {
    /// Log once and skip (no later implemented pass reads its output).
    Skip,
    /// Named refusal: the pass writes the post output colour that the native
    /// composition owner (`CompositeRetailSelectedColorIntoOutput` 02F5F0C0,
    /// `startup_composition`) samples next; skipping would composite
    /// undefined data.
    RefuseOutput,
}

/// Pass-level gate [R cell, I direction where noted].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PoGate {
    /// No pass-level predicate; row-level branches live inside the pass.
    Always,
    /// Run iff the byte at the cell equals the value.
    ByteEq(u32, u8),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PoDef {
    pub id: &'static str,
    pub title: &'static str,
    /// Inclusive `seq` spans of `passlist_post_03837D00.tsv`, in code order.
    pub spans: &'static [(u16, u16)],
    /// Legacy command ranges the pass records into, ascending.
    pub ranges: &'static [RangeId],
    pub gate: PoGate,
    pub missing: Missing,
}

impl PoDef {
    pub(crate) fn first_range(&self) -> RangeId {
        self.ranges[0]
    }

    pub(crate) fn gate(&self, globals: &EngineGlobals) -> Gate {
        match self.gate {
            PoGate::Always => Gate::Run,
            PoGate::ByteEq(va, value) => match globals.byte(va) {
                Ok(byte) if byte == value => Gate::Run,
                _ => Gate::Skip,
            },
        }
    }
}

/// `RecordRetailSrAttachmentAndComputePass` gate cell (tsv seq 8: `gBF0C5F1==0x1`).
pub(crate) const SR_ATTACHMENT_ENABLE: u32 = 0x0BF0C5F1;

macro_rules! po {
    ($id:literal, $title:literal, [$(($a:literal, $b:literal)),+], [$($r:literal),+], $gate:expr, $missing:ident) => {
        PoDef { id: $id, title: $title, spans: &[$(($a, $b)),+], ranges: &[$($r),+], gate: $gate, missing: Missing::$missing }
    };
}

#[rustfmt::skip]
pub(crate) static PASSES: [PoDef; 28] = [
    po!("PO-01", "frame start: recording bank select, exposure + tonemap constants", [(1, 2)], [137], PoGate::Always, Skip),
    po!("PO-02", "ACES LUT bake compute (postfx_aces B3CFAD0)", [(3, 7)], [137], PoGate::Always, Skip),
    // [I direction]: `cmp byte [BF0C5F1],1` at 03838878 precedes the SR pair.
    po!("PO-03", "SR attachment + compute pass", [(8, 8)], [137], PoGate::ByteEq(SR_ATTACHMENT_ENABLE, 1), Skip),
    po!("PO-04", "HDR output parameters, copy", [(9, 10)], [137], PoGate::Always, Skip),
    po!("PO-05", "taa_utilities depth/motion compute x5", [(11, 12), (16, 18)], [137], PoGate::Always, Skip),
    po!("PO-06", "DOF constants and copies", [(13, 15)], [137], PoGate::Always, Skip),
    po!("PO-07", "HeatHaze draws x3", [(19, 21)], [137], PoGate::Always, Skip),
    po!("PO-08", "DOF compute stages, postfx stages A/B, CopyPostFxTarget x3", [(22, 34)], [137], PoGate::Always, Skip),
    po!("PO-09", "TrailIntersect draw groups", [(35, 53)], [139], PoGate::Always, Skip),
    po!("PO-10", "blur pyramids", [(54, 57)], [143], PoGate::Always, Skip),
    po!("PO-11", "Bink footage rectangle + DOF recorder", [(58, 61)], [145], PoGate::Always, Skip),
    po!("PO-12", "ScreenTrail, EntityMask ApplyFog, capability queries", [(62, 66)], [145], PoGate::Always, Skip),
    po!("PO-13", "temporal reconstruction (TAA2 forced; legacy TemporalAA)", [(67, 76)], [145], PoGate::Always, Skip),
    po!("PO-14", "rect layer, bloom, motion blur", [(77, 87)], [147, 148], PoGate::Always, Skip),
    po!("PO-15", "lens flares + 7 bloom mips", [(88, 89)], [148], PoGate::Always, Skip),
    po!("PO-16", "tonemap overlay, exposure compute, 9x LUT bake, composite layers", [(90, 98)], [152, 156, 157], PoGate::Always, RefuseOutput),
    po!("PO-17", "BilateralGrid + LocalExposure", [(99, 100)], [157], PoGate::Always, Skip),
    po!("PO-18", "BlurFilters + HDR output + LUT binds", [(101, 106)], [157, 163], PoGate::Always, Skip),
    po!("PO-19", "composite compute, rect layers, copy", [(107, 112)], [163, 165], PoGate::Always, Skip),
    po!("PO-20", "menu postfx technique draws (postfx BF0E708)", [(113, 122)], [165], PoGate::Always, RefuseOutput),
    po!("PO-21", "legacy temporal AA resolve, composite, mosaic", [(123, 138)], [169, 171], PoGate::Always, Skip),
    po!("PO-22", "BlurredEdges draws", [(139, 152)], [171], PoGate::Always, Skip),
    po!("PO-23", "TelescopicSight draws", [(153, 159)], [171], PoGate::Always, Skip),
    po!("PO-24", "blur filter passes", [(160, 165)], [171], PoGate::Always, Skip),
    po!("PO-25", "composite, LUT, tonemap, mosaic", [(166, 180)], [173, 174], PoGate::Always, RefuseOutput),
    po!("PO-26", "radar, drawable model overlay, Bink movie", [(181, 193)], [174], PoGate::Always, Skip),
    po!("PO-27", "menu postfx compute + footage", [(194, 197)], [174], PoGate::Always, RefuseOutput),
    po!("PO-28", "tail: HDR paper white, capability queries, copies", [(198, 214)], [174], PoGate::Always, Skip),
];

/// One code segment of a pass: `(pass index, first seq, last seq)`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Segment {
    pub pass: usize,
    pub first: u16,
    pub last: u16,
}

/// Every pass segment in code (tsv seq) order.
pub(crate) fn segments() -> Vec<Segment> {
    let mut all: Vec<Segment> = PASSES
        .iter()
        .enumerate()
        .flat_map(|(pass, def)| def.spans.iter().map(move |&(first, last)| Segment { pass, first, last }))
        .collect();
    all.sort_by_key(|segment| segment.first);
    all
}

/// `PO-xx` -> index.
pub(crate) fn pass_index(id: &str) -> Option<usize> {
    PASSES.iter().position(|def| def.id == id)
}

/// Code points of the nine inlined `GetSelectedTemporalReconstructionMode`
/// (029934D0) copies in 03837D00 [R ELF]: `(branch origin, out-of-line
/// cache block, owning pass)`. Each block holds two `B3D212C` stores, 18 in
/// total (`global_writes_post.tsv`). Origins sit inside the owning pass's
/// code span; the out-of-line blocks are at the function tail.
pub(crate) static TEMPORAL_POINTS: [(u32, u32, &str); 9] = [
    (0x038410D5, 0x03841A99, "PO-12"),
    (0x03842003, 0x03842697, "PO-12"),
    (0x0384202B, 0x03842625, "PO-12"),
    (0x0384C386, 0x03858104, "PO-21"),
    (0x0384C41F, 0x038583F3, "PO-21"),
    (0x03856B0F, 0x038581AB, "PO-27"),
    (0x03856B38, 0x038583A5, "PO-27"),
    (0x03856B67, 0x03858213, "PO-27"),
    (0x038570C2, 0x03858267, "PO-27"),
];
