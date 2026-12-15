//! Output selection of job 30 (`02DA4F70` RecordRetailOrderedUiCompositePass_Phase30Job) body
//! step 4 (U3 contract section 1 row 4 and section 4) and the post frame record built on it.
//!
//! [`select`] is the stock decision at `02DA5231..02DA5390` (ELF bytes, read 2026-12-15):
//!
//! | ELF VA | stock | arm |
//! |---|---|---|
//! | `02DA5231` | `cmp byte [0E7BBAAC RendererConfiguredSecondaryOutputEnable], 1` | `je 02DA7CBB`: colour cell `[0E7BBB68] + 8 * [0E7BB968]` (alternate output) |
//! | `02DA524D` | `cmp byte [0BF1A5B8 g_orderedUiSourceCell5B8], 1` | else no ordered-UI source |
//! | `02DA525A`/`02DA526A` | `cmp byte [0E7BBBB3 g_orderedUiOutputPolicyB3], 1`; `cmp byte [0E384158 RetailTransientRendererMode], 1` | B3 == 1 and mode != 1: no ordered-UI source; else colour cell `0BF1A5C0` |
//! | `02DA5277..5284` | `mov rdx, [cell]; test rdx, rdx; je 02DA532A` | a null cell falls to the output arms (`v509 = *cell`) |
//! | `02DA532A`/`02DA812F`/`02DA815B` | `cmp byte [0E7BBBB4 g_retailHdrOutputEnable], 1`; mode == 1; `cmp qword fs:[-0x418], 0` | all true: colour cell `0BF1A5B0 g_retailSceneModeSelectedColorTarget` |
//! | `02DA5345..5356` | `mov eax, [0E7BB968]; shl rax, 3; add rax, [0E7BBB58]` | else `RendererOutputColorTargetArray[RendererSelectedOutputIndex]` |
//! | `02DA5291..52B4`, `02DA535D..5380` | `[0C042D18] == [0D6FABB0] && [0CD74850] == [0D6FABB4] && dword [0BF1A638] == 0` | depth `0BF1A428 TemporalReconstructionInputReference08` (unless secondary output), else `0BF1A5C8 g_retailSceneOptionalDisplayDepth` |
//!
//! Natively the colour cells of the console renderer are null; the native identity of the
//! `SelectedOutput` arm is the primary lease of `(output generation, frame.output_slot)`
//! (`startup_arena_regular_composition.rs` `regular_primary_token`), which [`frame_record`]
//! leases from its owner. The other arms have no native lease in this tree yet (ordered-UI
//! source: `ui/startup_alternate_output.rs`, W11); they are named, never substituted.
//!
//! AD5 (AB11 sections 4 and 7): the selection carries the ordered-UI source (`v509`) and the
//! output destination as separate fields; the decision table is unchanged.

use anyhow::Result;

use super::compute::Attested;
use super::chain::FrameRecord;
use super::frame_contract::{FrameKey, PostFrame, PublicationKey, SegmentKey, TargetRef};

pub(crate) const SECONDARY_OUTPUT_ENABLE: u32 = 0x0E7B_BAAC;
pub(crate) const ALTERNATE_OUTPUT_ARRAY: u32 = 0x0E7B_BB68;
pub(crate) const OUTPUT_COLOR_ARRAY: u32 = 0x0E7B_BB58;
pub(crate) const SELECTED_OUTPUT_INDEX: u32 = 0x0E7B_B968;
pub(crate) const ORDERED_UI_SOURCE_ENABLE: u32 = 0x0BF1_A5B8;
pub(crate) const ORDERED_UI_SOURCE: u32 = 0x0BF1_A5C0;
pub(crate) const ORDERED_UI_OUTPUT_POLICY: u32 = 0x0E7B_BBB3;
pub(crate) const TRANSIENT_RENDERER_MODE: u32 = 0x0E38_4158;
pub(crate) const HDR_OUTPUT_ENABLE: u32 = 0x0E7B_BBB4;
pub(crate) const SCENE_MODE_SELECTED_COLOR: u32 = 0x0BF1_A5B0;
/// `fs:-0x418` (1048) of the job thread: the scene-mode colour arm requires it non-null.
pub(crate) const TLS_SCENE_MODE_COLOR: usize = 0x418;
pub(crate) const TEMPORAL_INPUT_08: u32 = 0x0BF1_A428;
pub(crate) const OPTIONAL_DISPLAY_DEPTH: u32 = 0x0BF1_A5C8;
pub(crate) const FIRST_DEPTH_EXTENT: u32 = 0x0C04_2D18;
pub(crate) const SCREEN_WIDTH: u32 = 0x0D6F_ABB0;
pub(crate) const SECOND_DEPTH_EXTENT: u32 = 0x0CD7_4850;
pub(crate) const EXPECTED_SECOND_DEPTH_EXTENT: u32 = 0x0D6F_ABB4;
pub(crate) const SCALING_MODE: u32 = 0x0BF1_A638;

/// The title cells step 4 reads.
pub(crate) trait SelectorTitle {
    fn byte(&self, va: u32) -> u8;
    fn dword(&self, va: u32) -> u32;
    fn qword(&self, va: u32) -> u64;
    /// Qword at an absolute title address (an element of a title-owned array).
    fn absolute_qword(&self, address: u64) -> u64;
    /// `fs:[-offset]` of the job's title thread, `None` when the guest TLS is unknown.
    fn tls_qword(&self, offset: usize) -> Option<u64>;
}

/// Colour arm of step 4.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ColorArm {
    /// `RendererAlternateOutputTargetArray[RendererSelectedOutputIndex]` (secondary output).
    AlternateOutput { index: u32 },
    /// `g_orderedUiSourceCell5C0`: the ordered-UI source `v509`.
    OrderedUiSource,
    /// `g_retailSceneModeSelectedColorTarget` (HDR + transient mode 1 + `fs:-0x418`).
    SceneModeSelected,
    /// `RendererOutputColorTargetArray[RendererSelectedOutputIndex]`: the primary output.
    SelectedOutput { index: u32 },
    /// The HDR arm needs `fs:-0x418` and the job thread's guest TLS is unknown.
    Unresolved,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DepthArm {
    TemporalInput08,
    OptionalDisplayDepth,
}

/// Step 4 split into the two roles AB11 section 4 separates (AD5 e):
///
/// * `source`: the ordered-UI source `v509` (`02DA5231..02DA5284`), when a candidate cell is
///   non-null. Steps 6, 7 and 9 run only with it; it is the *source* of `02F5F0C0`.
/// * `destination`: the output arm (`02DA532A..02DA5356`), which is also the null-destination
///   fallback `02F5F23C..02F5F264` of `CompositeRetailSelectedColorIntoOutput` (same three
///   conditions). Stock step 4 evaluates it only when no source exists; with a source it is
///   the destination step 7/9 composites into, so it is evaluated here in both cases.
///
/// The attachment step 4 selects for the UI draws is [`OutputSelection::ui_target`]: the source
/// when present, else the destination.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct OutputSelection {
    pub destination: ColorArm,
    /// The title value of the destination cell (null on the native renderer).
    pub destination_cell: u64,
    /// `Some` iff `v509 != 0`: `AlternateOutput` or `OrderedUiSource`.
    pub source: Option<ColorArm>,
    /// `v509` itself (0 when `source` is `None`).
    pub source_cell: u64,
    pub depth: DepthArm,
}

impl OutputSelection {
    /// `v509 != 0`: an ordered-UI source exists (steps 6, 7 and 9 depend on it).
    pub(crate) fn ordered_ui_source(&self) -> bool {
        self.source.is_some()
    }

    /// The colour step 4 selects with `SelectRenderPhaseColorTargets` (`02DA5302..`): the
    /// ordered-UI source when present, else the output destination; and its title cell.
    pub(crate) fn ui_target(&self) -> (ColorArm, u64) {
        match self.source {
            Some(source) => (source, self.source_cell),
            None => (self.destination, self.destination_cell),
        }
    }
}

fn depth_arm(title: &dyn SelectorTitle, secondary: bool) -> DepthArm {
    let full = title.dword(FIRST_DEPTH_EXTENT) == title.dword(SCREEN_WIDTH)
        && title.dword(SECOND_DEPTH_EXTENT) == title.dword(EXPECTED_SECOND_DEPTH_EXTENT)
        && title.dword(SCALING_MODE) == 0;
    if full && !secondary { DepthArm::TemporalInput08 } else { DepthArm::OptionalDisplayDepth }
}

/// An array cell `[base] + 8 * index`; a null base reads as a null cell (the stock load would
/// fault there, which the native selector reports as no target instead).
fn array_cell(title: &dyn SelectorTitle, array: u32, index: u32) -> u64 {
    let base = title.qword(array);
    if base == 0 {
        return 0;
    }
    title.absolute_qword(base.wrapping_add(8 * u64::from(index)))
}

/// The output arm `02DA532A..02DA5356` (= the `02F5F0C0` null-destination fallback) and its cell.
pub(super) fn output_arm(title: &dyn SelectorTitle, index: u32) -> (ColorArm, u64) {
    // 02DA532A / 02DA812F / 02DA815B: the scene-mode colour arm.
    if title.byte(HDR_OUTPUT_ENABLE) == 1 && title.byte(TRANSIENT_RENDERER_MODE) == 1 {
        match title.tls_qword(TLS_SCENE_MODE_COLOR) {
            Some(0) => {}
            Some(_) => return (ColorArm::SceneModeSelected, title.qword(SCENE_MODE_SELECTED_COLOR)),
            None => return (ColorArm::Unresolved, 0),
        }
    }
    (ColorArm::SelectedOutput { index }, array_cell(title, OUTPUT_COLOR_ARRAY, index))
}

/// The stock step-4 decision over the title cells (decision table unchanged; the result is
/// split into source and destination, see [`OutputSelection`]).
pub(crate) fn select(title: &dyn SelectorTitle) -> OutputSelection {
    let secondary = title.byte(SECONDARY_OUTPUT_ENABLE);
    let index = title.dword(SELECTED_OUTPUT_INDEX);
    // 02DA5231..02DA5284: the ordered-UI source candidates.
    let candidate = if secondary == 1 {
        Some((ColorArm::AlternateOutput { index }, array_cell(title, ALTERNATE_OUTPUT_ARRAY, index)))
    } else if title.byte(ORDERED_UI_SOURCE_ENABLE) == 1
        && !(title.byte(ORDERED_UI_OUTPUT_POLICY) == 1 && title.byte(TRANSIENT_RENDERER_MODE) != 1)
    {
        Some((ColorArm::OrderedUiSource, title.qword(ORDERED_UI_SOURCE)))
    } else {
        None
    };
    let depth = depth_arm(title, secondary != 0);
    // A null cell falls to the output arms (`v509 = *cell`, 02DA5284).
    let (source, source_cell) = match candidate {
        Some((arm, cell)) if cell != 0 => (Some(arm), cell),
        _ => (None, 0),
    };
    let (destination, destination_cell) = output_arm(title, index);
    OutputSelection { destination, destination_cell, source, source_cell, depth }
}

/// A leased snapshot of the selected output, as the output owner attested it.
pub(crate) struct SelectedOutputLease {
    pub frame: sv_frame::FrameGeneration,
    pub world_frame: bool,
    pub facts: Attested<super::compute::ImageFacts>,
    pub device_epoch: u64,
    pub owner_instance: u64,
    pub output_generation: u64,
    pub lease: sv_prim::startup_reader_chokes::Lease,
}

/// The post frame record of one 03837D00 call for `view` over the selected output lease. The
/// `view_identity` of the record is the 03837D00 argument (`*(u32*)(phase+8)` for job 30, -1 for
/// the main view of the regular callback) widened as an unsigned 32-bit value.
pub(crate) fn post_frame(view: i32, output: SelectedOutputLease) -> PostFrame {
    let publication = PublicationKey {
        device_epoch: output.device_epoch,
        owner_instance: output.owner_instance,
        generation: output.output_generation,
    };
    let target = TargetRef {
        engine_view_identity: crate::startup_output::startup_arena_regular_composition::regular_primary_token(),
        backing_identity: {
            use ash::vk::Handle;
            output.facts.fact().image.as_raw() as usize
        },
        publication,
        facts: output.facts,
        lease: output.lease,
    };
    let key = FrameKey {
        segment: SegmentKey { recording: output.frame, ordinal: 0 },
        device_epoch: output.device_epoch,
        view_identity: u64::from(view as u32),
    };
    PostFrame::new(key, view, target)
}

/// Lease the selected output for the post frame record of `view` (live: the active recording's
/// primary lease). Only a step-4 UI target that is the `SelectedOutput` arm (no ordered-UI source,
/// primary destination) has a native lease; every other arm is named.
pub(crate) fn frame_record(view: i32, selection: Option<&OutputSelection>) -> FrameRecord {
    if let Some(selection) = selection {
        let (target, cell) = selection.ui_target();
        if !matches!(target, ColorArm::SelectedOutput { .. }) {
            return Err(format!(
                "job-30 step 4 selected UI target {target:?} (cell {cell:#x}; source {:?}, destination {:?}); only \
                 the SelectedOutput arm has a native lease (ordered-UI source and alternate outputs: W11)",
                selection.source, selection.destination
            ));
        }
    }
    live_primary_lease().map(|output| post_frame(view, output)).map_err(|error| format!("{error:#}"))
}

fn live_primary_lease() -> Result<SelectedOutputLease> {
    let snapshot = crate::startup_output::startup_regular_finish::world_frame_end::current_primary_output()?;
    Ok(SelectedOutputLease {
        frame: snapshot.frame,
        world_frame: snapshot.world_frame,
        facts: snapshot.facts,
        device_epoch: snapshot.device_epoch,
        owner_instance: snapshot.owner_instance,
        output_generation: snapshot.output_generation,
        lease: snapshot.lease,
    })
}
