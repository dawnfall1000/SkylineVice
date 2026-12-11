//! Per-pass resource declarations of the T2 lighting passes (S1 RA, title
//! encoding `(lane a2, key, range a4, kind a5)`).
//!
//! Each row names the engine object by the title cell that holds it and the
//! stock access kind the original job declared (or, for native sub-steps, the
//! access the native owner performs). Rows whose Vulkan role is not yet
//! verified declare the order-only stock kind they were seen with. A row is
//! emitted only when its sub-step records GPU work natively and the cell holds
//! a title object: natively owned objects leave their cell null and record
//! their own barriers (e.g. `startup_deferred_tiled_masks`).

use anyhow::Result;
use sv_frame::frame_graph::JobCtx;
use sv_frame::resource_access::{NativeAccess, decode_access};

use super::title::{Addr, PE_BIAS, TitleRead};

/// `0xFFFFFFFFFFFF`: whole resource (every stock lighting declaration).
pub const WHOLE: u64 = 0xFFFF_FFFF_FFFF;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Key {
    /// The object is the qword stored at this ELF VA.
    Cell(u32),
    /// The object is the record at this ELF VA itself (`&qword_...`).
    Record(u32),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Step {
    TiledPrefix,
    TiledMaskReset,
    TiledCopies,
    CascadeTargets,
    CompositeInputs,
    RevealInputs,
}

#[derive(Clone, Copy, Debug)]
pub struct Decl {
    pub step: Step,
    pub what: &'static str,
    pub key: Key,
    /// `a2`: 0 graphics, 1 compute.
    pub lane: u32,
    /// Stock `a5`.
    pub kind: u32,
    /// Native use once the sub-step is native (documentation and tests).
    pub native: Option<NativeAccess>,
    /// Stock call site (ELF VA) of the declaration or of the bind.
    pub site: u32,
}

/// MV-08 `DeferredTiled_FrameLighting` 062F6D30.
pub static TILED: [Decl; 9] = [
    Decl { step: Step::TiledPrefix, what: "tiled prefix record", key: Key::Record(0x0B9A_AE60), lane: 0, kind: 0x87, native: None, site: 0x062F_6DDF },
    Decl { step: Step::TiledPrefix, what: "proxy uint range root", key: Key::Cell(0x0B9A_AB20), lane: 0, kind: 0x99, native: None, site: 0x062F_6D30 },
    Decl { step: Step::TiledPrefix, what: "laser semantic root AB28", key: Key::Cell(0x0B9A_AB28), lane: 0, kind: 0x99, native: None, site: 0x062F_6D30 },
    Decl { step: Step::TiledCopies, what: "rotating root D6FF2E8", key: Key::Cell(0x0D6F_F2E8), lane: 0, kind: 0x83, native: Some(NativeAccess::TransferDst), site: 0x062F_6D30 },
    Decl { step: Step::TiledCopies, what: "proxy uint range root", key: Key::Cell(0x0B9A_AB20), lane: 0, kind: 0x83, native: Some(NativeAccess::TransferDst), site: 0x062F_6D30 },
    Decl { step: Step::TiledCopies, what: "laser semantic root AB28", key: Key::Cell(0x0B9A_AB28), lane: 0, kind: 0x83, native: Some(NativeAccess::TransferDst), site: 0x062F_6D30 },
    Decl { step: Step::TiledMaskReset, what: "tile mask alias AB00 (job+110)", key: Key::Cell(0x0B9A_AB00), lane: 0, kind: 0x85, native: Some(NativeAccess::ComputeShaderWrite), site: 0x062F_8FAB },
    Decl { step: Step::TiledMaskReset, what: "tile mask alias AB08 (job+20)", key: Key::Cell(0x0B9A_AB08), lane: 0, kind: 0x85, native: Some(NativeAccess::ComputeShaderWrite), site: 0x062F_8FE5 },
    Decl { step: Step::TiledMaskReset, what: "tile mask alias AB10 (job+100)", key: Key::Cell(0x0B9A_AB10), lane: 0, kind: 0x85, native: Some(NativeAccess::ComputeShaderWrite), site: 0x062F_9020 },
];

/// MV-07 `RenderCascadeShadowPrepass` 0644F760 target selection.
pub static PREPASS: [Decl; 3] = [
    Decl { step: Step::CascadeTargets, what: "PrimTexfamilyStandaloneCellA (colour 0)", key: Key::Cell(0x0BE8_5BD0), lane: 0, kind: 0x8E, native: Some(NativeAccess::ColorAttachment), site: 0x0644_F7C5 },
    Decl { step: Step::CascadeTargets, what: "PrimTexfamilyStandaloneCellB (colour 1)", key: Key::Cell(0x0BE8_5BD8), lane: 0, kind: 0x8E, native: Some(NativeAccess::ColorAttachment), site: 0x0644_F7CC },
    Decl { step: Step::CascadeTargets, what: "cascade depth target BE85BE0", key: Key::Cell(0x0BE8_5BE0), lane: 0, kind: 0x8F, native: Some(NativeAccess::DepthAttachment), site: 0x0644_F760 },
];

/// MV-09 `RenderCascadeShadowComposite` 0644C9C0 scene inputs (roles [I]).
pub static COMPOSITE: [Decl; 5] = [
    Decl { step: Step::CompositeInputs, what: "g_retailSceneHalfResolutionDepthPrimary", key: Key::Cell(0x0BF1_A5E8), lane: 0, kind: 0x83, native: None, site: 0x0644_C9C0 },
    Decl { step: Step::CompositeInputs, what: "g_retailSceneFirstWritableFloatBacking", key: Key::Cell(0x0C04_2D08), lane: 0, kind: 0x83, native: None, site: 0x0644_C9C0 },
    Decl { step: Step::CompositeInputs, what: "g_retailSceneTileFormat10Primary", key: Key::Cell(0x0BF1_A470), lane: 0, kind: 0x83, native: None, site: 0x0644_C9C0 },
    Decl { step: Step::CompositeInputs, what: "g_retailSceneReconstructionDepth11Alias", key: Key::Cell(0x0D66_63E0), lane: 0, kind: 0x83, native: None, site: 0x0644_C9C0 },
    Decl { step: Step::CompositeInputs, what: "g_retailSceneTailBuffer", key: Key::Cell(0x0BF1_A460), lane: 0, kind: 0x83, native: None, site: 0x0644_C9C0 },
];

/// MV-16 `DispatchShadowRevealTiles` 0643D350 (compute lane).
pub static REVEAL: [Decl; 1] = [Decl {
    step: Step::RevealInputs,
    what: "g_retailSceneTailTextureA4A0",
    key: Key::Cell(0x0BF1_A4A0),
    lane: 1,
    kind: 0x83,
    native: Some(NativeAccess::ComputeSampled),
    site: 0x0643_D350,
}];

/// Engine object of a row, or `None` when the cell is null (native owner or
/// not created).
pub fn resolve(title: &dyn TitleRead, image: usize, decl: &Decl) -> Result<Option<u64>> {
    Ok(match decl.key {
        Key::Record(va) => Some((image + PE_BIAS + va as usize) as u64),
        Key::Cell(va) => match title.u64(Addr::Global(va))? {
            0 => None,
            object => Some(object),
        },
    })
}

/// Emits the rows of one native sub-step through S1 `declare()`. Returns the
/// number emitted. A missing S1 service is reported by the caller.
pub fn emit(
    ctx: &mut JobCtx<'_>,
    title: &dyn TitleRead,
    image: usize,
    rows: &[Decl],
    step: Step,
) -> Result<u32> {
    let mut emitted = 0;
    for decl in rows.iter().filter(|d| d.step == step) {
        let Some(key) = resolve(title, image, decl)? else { continue };
        ctx.declare()?.declare_title(decl.lane, key, WHOLE, decl.kind)?;
        emitted += 1;
    }
    Ok(emitted)
}

/// Table self-check: every stock kind decodes on its lane (S1 2.2).
pub fn check(rows: &[Decl]) -> Result<()> {
    for decl in rows {
        decode_access(decl.kind, decl.lane as u8)
            .map_err(|e| anyhow::anyhow!("{} kind {:#x} lane {}: {e:?}", decl.what, decl.kind, decl.lane))?;
    }
    Ok(())
}
