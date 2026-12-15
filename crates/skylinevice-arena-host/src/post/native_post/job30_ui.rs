//! Job 30 (`02DA4F70`) UI half, the parts independent of the postfx recorders (brief AD5,
//! contract `docs/engine/boundary-coverage/batch-live1/AB11-job30-ui-contract.md`).
//!
//! * (a) [`Job30UiScope`]: the job-scoped Scaleform target override set from the step-4
//!   selection ([`OutputSelection::ui_target`]) and read first by
//!   `ui/startup_sf_default_target` (`0050E3BE` cut). AD5b: it carries the engine colour/depth
//!   view records the stock `0050E700` RenderTarget holder retains, resolved by record identity
//!   against the native scene attachments (`SCENE_ATTACHMENTS`, adopted by
//!   `skylinevice_adopt_scene_attachment` / `adopt_texfamily_scene_depth`):
//!
//!   | step-4 arm | title cell | native owner |
//!   |---|---|---|
//!   | colour `OrderedUiSource` (`v509`) | `[0BF1A5C0]` `g_orderedUiSourceCell5C0` | scene attachment 7 (`04238DFD`, keyed record) |
//!   | depth `OptionalDisplayDepth` | `[0BF1A5C8]` `g_retailSceneOptionalDisplayDepth` | scene attachment 3 (`042384A0`, keyed record) |
//!   | depth `TemporalInput08` | `[0BF1A428]` `TemporalReconstructionInputReference08` | scene attachment 5 (`042385FF` -> `01BCA250`, texfamily record, r290) |
//!
//!   Every other arm (primary output with its null `E7BBB58` cell, alternate outputs, the
//!   scene-mode colour `[0BF1A5B0]`) has no adopted engine record and is refused by name with
//!   the cell, the record and the missing owner; `records` is then `None` and the default
//!   target cut takes the stock null-context route.
//! * (b) [`fade_draws`]: the `sub_5251F00` entry gate, decoded from the ELF bytes
//!   `05251F00..05251F70` (not the pseudoc, which lost the `vucomiss` branches):
//!
//!   | ELF VA | bytes | meaning |
//!   |---|---|---|
//!   | `05251F19..05251F29` | `mov rax,[0DC90BE0]; test; je; cmp dword [rax+14h],0; jne exit` | `DC90BE0 == 0 \|\| [DC90BE0+0x14] == 0` |
//!   | `05251F2F` | `cmp qword [0E7688D8],0; je exit` | `E7688D8 != 0` |
//!   | `05251F3D` | `vmovss xmm0,[0AF0AD7C]` | fade value `UiCompositeFadeValue` |
//!   | `05251F45..05251F48` | `test dil,dil; je 05251F62` | arg 0 skips the blend-id byte test |
//!   | `05251F4E..05251F5D` | `vucomiss xmm0,0; jbe 05251F62; cmp byte [0AF0AD81],0; jne 05251F70; jmp exit` | arg 1: fade > 0 and `BYTE1(UiCompositeFadeState)` |
//!   | `05251F62..05251F6A` | `vucomiss xmm0,0; jbe exit` | fade > 0 (both args), then the draw block `05251F70` |
//!
//!   So `sub_5251F00(0)` draws the fade whenever the CPU gate holds and fade > 0 (it is **not**
//!   a no-op, contrary to AB11 finding 2); `(1)` additionally needs the blend-id byte. The draw
//!   block selects `v509`-or-null as colour, no depth, and calls `RetailFadeDraw 08C10070`.
//! * (c) [`qr_gate`]: `DrawRetailQrCode 0647F440` request byte
//!   `QrResourcesRequestsRva[1966 * (1 - QrResourcesRequestSelectorRva)]` (pseudoc 87-89).
//! * (d) [`Step7Gates`] / [`observe_bank_block`]: log-once observations of the step-6/7 gate
//!   bytes at `02DA7683` and the step-5a count `dword_CD27E70`.
//!
//! Native draw owners (AD5d): after step 4 the job opens its own ordered-UI scope
//! (`startup_job30_ui_scope`, `UiScopeKind::Job30`: scene attachments 7 and 3/5, no primary, no
//! clear), so step 8 runs on the existing owners: both fades replay the `05251F70` block and
//! draw through the regular `record_fade` route, and `DrawOrderedUiRecordBanks(0)` (`018E4600`)
//! runs stock, its Scaleform draws reaching the ordered-content scope owners (`00512C2A` begin,
//! content gate, `ordered_ui_target`, `submit_indexed`) through that scope. Without an open
//! scope (records unresolved, or the scope refused by name) both are omitted by name.

use std::cell::RefCell;
use std::num::NonZeroUsize;

use ash::vk;
use crate::startup_output::startup_regular_finish::world_frame_end;

use super::output_select::{
    ColorArm, DepthArm, HDR_OUTPUT_ENABLE, OPTIONAL_DISPLAY_DEPTH, ORDERED_UI_OUTPUT_POLICY, ORDERED_UI_SOURCE,
    ORDERED_UI_SOURCE_ENABLE, OutputSelection, SECONDARY_OUTPUT_ENABLE, SelectorTitle, TEMPORAL_INPUT_08,
    TRANSIENT_RENDERER_MODE,
};

/// `sub_5251F00` gate cells (ELF VA, decoded above).
pub(crate) const FADE_SUPPRESS_OWNER: u32 = 0x0DC9_0BE0;
pub(crate) const FADE_SUPPRESS_FIELD: u64 = 0x14;
pub(crate) const FADE_ENABLE_OWNER: u32 = 0x0E76_88D8;
pub(crate) const FADE_VALUE: u32 = 0x0AF0_AD7C;
pub(crate) const FADE_BLEND_GATE_BYTE: u32 = 0x0AF0_AD81;
/// `QrResourcesRequestsRva` (two records of 1966 u16) and `QrResourcesRequestSelectorRva`.
pub(crate) const QR_REQUESTS: u32 = 0x0BF0_1080;
pub(crate) const QR_REQUEST_BYTES: i64 = 1966 * 2;
pub(crate) const QR_REQUEST_SELECTOR: u32 = 0x0BF0_2F8C;
/// Step 5a ordered-UI rectangle payload count (`02DA550F`, pseudoc 479).
pub(crate) const ORDERED_UI_RECT_COUNT: u32 = 0x0CD2_7E70;

// ---------------------------------------------------------------------------------------------
// (a) Scaleform target override.
// ---------------------------------------------------------------------------------------------

/// `SCENE_ATTACHMENTS` slots (`startup_output::scene_attachment_site`) of the job-30 UI records.
pub(crate) const SCENE_COLOR_ATTACHMENT: usize = 7;
pub(crate) const SCENE_OPTIONAL_DEPTH_ATTACHMENT: usize = 3;
pub(crate) const SCENE_RECONSTRUCTION_DEPTH_ATTACHMENT: usize = 5;

/// The job-30 step-4 UI target, as the Scaleform default-target cut should see it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Job30UiTarget {
    pub view: u32,
    /// [`OutputSelection::ui_target`].
    pub arm: ColorArm,
    pub cell: u64,
    pub depth: DepthArm,
    /// The title value of the depth arm's cell (`[0BF1A428]` or `[0BF1A5C8]`).
    pub depth_cell: u64,
    /// The colour record when it resolves to scene attachment 7 (the fade draws into it alone:
    /// the `05251F70` block selects `v509` with no depth).
    pub color: Option<NonZeroUsize>,
    /// Engine `(colour, depth)` view records over native images, for stock `0050E700`; `Some`
    /// only when both resolve (colour: attachment 7, depth: [`Job30UiTarget::depth_attachment`]).
    pub records: Option<(NonZeroUsize, NonZeroUsize)>,
    /// The scene attachment slot of the resolved depth record (3 or 5).
    pub depth_attachment: Option<usize>,
}

/// Engine records adopted by the native scene attachments.
pub(crate) trait SceneRecords {
    /// Title identity (engine view record) of `SCENE_ATTACHMENTS[index]`, if adopted.
    fn adopted(&self, index: usize) -> Option<usize>;
}

/// The live registry (`sv_frame::startup_scene_registry::SCENE_ATTACHMENTS`).
pub(crate) struct LiveSceneRecords;

impl SceneRecords for LiveSceneRecords {
    fn adopted(&self, index: usize) -> Option<usize> {
        let owners = sv_frame::startup_scene_registry::SCENE_ATTACHMENTS.lock().ok()?;
        owners.get(index)?.as_ref().filter(|owner| owner.target.is_engine_record()).map(|owner| owner.target.binding().title)
    }
}

thread_local! {
    static JOB30_UI_TARGET: RefCell<Option<Job30UiTarget>> = const { RefCell::new(None) };
}

/// The override of the running job 30 on this thread, if any.
pub(crate) fn current_target() -> Option<Job30UiTarget> {
    JOB30_UI_TARGET.with_borrow(|cell| *cell)
}

/// Holds the override for the rest of the job body; cleared on drop (the job's end, including
/// early `?` returns).
pub(crate) struct Job30UiScope(());

impl Job30UiScope {
    pub(crate) fn enter(target: Job30UiTarget) -> Self {
        JOB30_UI_TARGET.with_borrow_mut(|cell| *cell = Some(target));
        Job30UiScope(())
    }
}

impl Drop for Job30UiScope {
    fn drop(&mut self) {
        JOB30_UI_TARGET.with_borrow_mut(|cell| *cell = None);
    }
}

/// `(title cell VA, scene attachment slot)` of a depth arm.
pub(crate) fn depth_owner(depth: DepthArm) -> (u32, usize) {
    match depth {
        DepthArm::TemporalInput08 => (TEMPORAL_INPUT_08, SCENE_RECONSTRUCTION_DEPTH_ATTACHMENT),
        DepthArm::OptionalDisplayDepth => (OPTIONAL_DISPLAY_DEPTH, SCENE_OPTIONAL_DEPTH_ATTACHMENT),
    }
}

/// The colour record of the step-4 UI target, by identity against scene attachment 7.
fn resolve_color(arm: ColorArm, cell: u64, owners: &dyn SceneRecords) -> Result<NonZeroUsize, String> {
    if arm != ColorArm::OrderedUiSource {
        return Err(format!(
            "colour arm {arm:?} (cell {cell:#x}) has no adopted engine view record (only the ordered-UI source \
             [{ORDERED_UI_SOURCE:#010x}] = scene attachment {SCENE_COLOR_ATTACHMENT} is adopted; the primary output \
             is not a 0386A690 factory target)"
        ));
    }
    let adopted = owners.adopted(SCENE_COLOR_ATTACHMENT);
    match usize::try_from(cell).ok().and_then(NonZeroUsize::new) {
        Some(record) if adopted == Some(record.get()) => Ok(record),
        _ => Err(format!(
            "colour record {cell:#x} ([{ORDERED_UI_SOURCE:#010x}]) is not the record adopted by scene attachment \
             {SCENE_COLOR_ATTACHMENT} ({adopted:#x?}; producer 04238DFD, skylinevice_adopt_scene_attachment)"
        )),
    }
}

/// The depth record of the step-4 depth arm, by identity against scene attachment 3 or 5.
fn resolve_depth(depth: DepthArm, cell: u64, owners: &dyn SceneRecords) -> Result<(NonZeroUsize, usize), String> {
    let (va, index) = depth_owner(depth);
    let adopted = owners.adopted(index);
    match usize::try_from(cell).ok().and_then(NonZeroUsize::new) {
        Some(record) if adopted == Some(record.get()) => Ok((record, index)),
        _ => Err(format!(
            "depth {depth:?} record {cell:#x} ([{va:#010x}]) is not the record adopted by scene attachment {index} \
             ({adopted:#x?}; {})",
            if index == SCENE_RECONSTRUCTION_DEPTH_ATTACHMENT {
                "producer 042385FF -> 01BCA250, adopt_texfamily_scene_depth"
            } else {
                "producer 042384A0, skylinevice_adopt_scene_attachment"
            }
        )),
    }
}

/// Build the override from the step-4 selection: the colour and depth records resolved to
/// native scene attachments by identity. A record that does not resolve is refused by name
/// (logged once per arm and reason class) and leaves `records` `None`.
pub(crate) fn target_for(
    view: u32,
    selection: &OutputSelection,
    title: &dyn SelectorTitle,
    owners: &dyn SceneRecords,
) -> Job30UiTarget {
    let (arm, cell) = selection.ui_target();
    let depth_cell = title.qword(depth_owner(selection.depth).0);
    let color = resolve_color(arm, cell, owners);
    let depth = resolve_depth(selection.depth, depth_cell, owners);
    let records = match (&color, &depth) {
        (Ok(color), Ok((depth, _))) => Some((*color, *depth)),
        _ => None,
    };
    if records.is_none() {
        let key = arm_key(arm) << 8 | u64::from(color.is_ok()) << 1 | u64::from(depth.is_ok());
        sv_core::startup_guard_log::observe_once("job 30 ui target record", key, || {
            let reasons: Vec<&str> = [color.as_ref().err(), depth.as_ref().err()].into_iter().flatten().map(String::as_str).collect();
            format!(
                "SkylineVice job 30 (02DA4F70) view {view}: step-4 UI target {arm:?} refused by name (no 0050E700 \
                 records; the Scaleform default target 0050E3BE takes the stock null-context route): {}",
                reasons.join("; ")
            )
        });
    }
    Job30UiTarget {
        view,
        arm,
        cell,
        depth: selection.depth,
        depth_cell,
        color: color.ok(),
        records,
        depth_attachment: depth.ok().map(|(_, index)| index),
    }
}

pub(crate) fn arm_key(arm: ColorArm) -> u64 {
    match arm {
        ColorArm::AlternateOutput { index } => 0x100 | u64::from(index),
        ColorArm::OrderedUiSource => 0x200,
        ColorArm::SceneModeSelected => 0x300,
        ColorArm::SelectedOutput { index } => 0x400 | u64::from(index),
        ColorArm::Unresolved => 0x500,
    }
}

/// 02DA7968..02DA797B runs after the UI state pop. R15 still holds the record
/// from step 4, while the output selection is made again inside 02F5F0C0.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum TailRoute {
    NoSource,
    Secondary(u8),
    Composite(TailRequest),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct TailRequest {
    pub source: ColorArm,
    pub record: NonZeroUsize,
    pub hdr: u8,
    pub destination: ColorArm,
    pub destination_cell: u64,
}

pub(super) fn tail_route(title: &dyn SelectorTitle, saved: &OutputSelection) -> TailRoute {
    let (Some(source), Some(record)) = (saved.source, NonZeroUsize::new(saved.source_cell as usize)) else {
        return TailRoute::NoSource;
    };
    // Unlike the step-4 comparison with one, *any* nonzero value skips this call.
    let secondary = title.byte(SECONDARY_OUTPUT_ENABLE);
    if secondary != 0 {
        return TailRoute::Secondary(secondary);
    }
    let (destination, destination_cell) =
        super::output_select::output_arm(title, title.dword(super::output_select::SELECTED_OUTPUT_INDEX));
    TailRoute::Composite(TailRequest { source, record, hdr: title.byte(HDR_OUTPUT_ENABLE), destination, destination_cell })
}

/// The title's destination cell may be null when the native frame owns the
/// primary. Retain both leases. Tracked access describes the last use, without
/// establishing that the UI content was written this frame.
pub(super) struct Pass92Endpoints {
    pub request: TailRequest,
    pub colour: sv_frame::startup_regular_targets::RegularTarget,
    pub previous: sv_frame::startup_regular_pass::AttachmentAccess,
    pub output: world_frame_end::PrimaryOutputSnapshot,
}

#[derive(Default)]
struct EndpointIssues {
    mask: u8,
    reasons: Vec<String>,
}

impl EndpointIssues {
    fn add(&mut self, bit: u8, reason: impl Into<String>) {
        self.mask |= 1 << bit;
        self.reasons.push(reason.into());
    }

    fn check(
        &mut self,
        closed: sv_frame::FrameGeneration,
        source: Option<vk::Image>,
        layout: Option<vk::ImageLayout>,
        output: Option<(sv_frame::FrameGeneration, bool, vk::Image, vk::ImageUsageFlags)>,
    ) {
        if layout == Some(vk::ImageLayout::UNDEFINED) {
            self.add(3, "scene 7 has undefined contents");
        }
        if let Some((frame, world, image, usage)) = output {
            if frame != closed {
                self.add(4, format!("primary recording {frame:?} differs from UI recording {closed:?}"));
            }
            if !world {
                self.add(5, "primary is outside a world recording");
            }
            if source == Some(image) {
                self.add(6, "scene 7 aliases the primary image");
            }
            if !usage.contains(vk::ImageUsageFlags::COLOR_ATTACHMENT) {
                self.add(7, format!("primary view lacks COLOR_ATTACHMENT usage ({usage:?})"));
            }
        }
    }
}

/// Keep the failure set in the log-once key without including frame numbers.
#[derive(Debug)]
pub(super) struct Pass92Failure {
    pub mask: u8,
    reason: String,
}

impl std::fmt::Display for Pass92Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.reason)
    }
}

impl TailRequest {
    pub(super) fn pass92_endpoints(self, closed: Option<sv_frame::FrameGeneration>) -> Result<Pass92Endpoints, Pass92Failure> {
        let route = |reason: String| Pass92Failure { mask: 0, reason };
        if self.hdr == 1 {
            return Err(route("HDR composite selected (0E7BBBB4 == 1)".into()));
        }
        if self.source != ColorArm::OrderedUiSource {
            return Err(route(format!("no sampled scene owner for {:?}", self.source)));
        }
        if !matches!(self.destination, ColorArm::SelectedOutput { .. }) {
            return Err(route(format!("unresolved destination {:?}", self.destination)));
        }
        let recording = closed.ok_or_else(|| route("ordered-UI scope did not close successfully".into()))?;
        let mut issues = EndpointIssues::default();
        let colour = crate::startup_job30_ui_scope::sampled_scene_colour(self.record)
            .map_err(|e| issues.add(0, format!("scene 7: {e:#}"))).ok();
        let previous = colour.as_ref().and_then(|target| target.previous_access()
            .map_err(|e| issues.add(1, format!("scene 7 previous access: {e:#}"))).ok());
        let output = world_frame_end::current_primary_output()
            .map_err(|e| issues.add(2, format!("primary: {e:#}"))).ok();
        issues.check(
            recording,
            colour.as_ref().map(|target| *target.binding().image),
            previous.map(|access| access.layout),
            output.as_ref().map(|primary| {
                let facts = primary.facts.fact();
                (primary.frame, primary.world_frame, facts.image, facts.view_usage)
            }),
        );
        match (colour, previous, output) {
            (Some(colour), Some(previous), Some(output)) if issues.mask == 0 =>
                Ok(Pass92Endpoints { request: self, colour, previous, output }),
            _ => Err(Pass92Failure { mask: issues.mask, reason: issues.reasons.join("; ") }),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// (b) sub_5251F00 fade gate, (c) QR gate.
// ---------------------------------------------------------------------------------------------

/// The CPU and float gate of `sub_5251F00(arg)` (table in the module header): true when stock
/// reaches the draw block `05251F70` (and `RetailFadeDraw 08C10070`).
pub(crate) fn fade_draws(title: &dyn SelectorTitle, arg: bool) -> bool {
    let owner = title.qword(FADE_SUPPRESS_OWNER);
    let suppressed = owner != 0 && title.absolute_qword(owner.wrapping_add(FADE_SUPPRESS_FIELD)) as u32 != 0;
    if suppressed || title.qword(FADE_ENABLE_OWNER) == 0 {
        return false;
    }
    // vucomiss xmm0, 0 / jbe: NaN and values <= 0 exit.
    let fade = f32::from_bits(title.dword(FADE_VALUE));
    if !(fade > 0.0) {
        return false;
    }
    !arg || title.byte(FADE_BLEND_GATE_BYTE) != 0
}

/// `(selector, request byte)` of `DrawRetailQrCode 0647F440` (pseudoc 87-89: `v14 = 1 -
/// (u32)selector; if (LOBYTE(requests[1966 * v14]) != 1) return`).
pub(crate) fn qr_gate(title: &dyn SelectorTitle) -> (u32, u8) {
    let selector = title.dword(QR_REQUEST_SELECTOR);
    let index = 1i64 - i64::from(selector);
    let record = i64::from(QR_REQUESTS).wrapping_add(QR_REQUEST_BYTES.wrapping_mul(index));
    let byte = u32::try_from(record).map_or(0, |va| title.byte(va));
    (selector, byte)
}

// ---------------------------------------------------------------------------------------------
// (d) Gate observations.
// ---------------------------------------------------------------------------------------------

/// Step-6/7 gate bytes at `02DA7683` (AB11 section 4, U3 Q3).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Step7Gates {
    pub v509: u64,
    pub hdr_output_bbb4: u8,
    pub secondary_baac: u8,
    pub source_enable_5b8: u8,
    pub policy_b3: u8,
    pub transient_mode: u8,
}

impl Step7Gates {
    pub(crate) fn read(title: &dyn SelectorTitle, selection: &OutputSelection) -> Self {
        Step7Gates {
            v509: selection.source_cell,
            hdr_output_bbb4: title.byte(HDR_OUTPUT_ENABLE),
            secondary_baac: title.byte(SECONDARY_OUTPUT_ENABLE),
            source_enable_5b8: title.byte(ORDERED_UI_SOURCE_ENABLE),
            policy_b3: title.byte(ORDERED_UI_OUTPUT_POLICY),
            transient_mode: title.byte(TRANSIENT_RENDERER_MODE),
        }
    }

    /// One log key per distinct byte combination (and `v509` nullness).
    pub(crate) fn key(&self) -> u64 {
        u64::from(self.v509 != 0) << 40
            | u64::from(self.hdr_output_bbb4) << 32
            | u64::from(self.secondary_baac) << 24
            | u64::from(self.source_enable_5b8) << 16
            | u64::from(self.policy_b3) << 8
            | u64::from(self.transient_mode)
    }
}

pub(crate) fn observe_step7(view: u32, gates: Step7Gates, selection: &OutputSelection) {
    sv_core::startup_guard_log::observe_once("job 30 step 7 gates", gates.key(), || {
        format!(
            "SkylineVice job 30 (02DA4F70) view {view}: 02DA7683 gates v509={:#x} 0E7BBBB4={} 0E7BBAAC={} \
             0BF1A5B8={} 0E7BBBB3={} TransientMode={} (source {:?}, destination {:?})",
            gates.v509,
            gates.hdr_output_bbb4,
            gates.secondary_baac,
            gates.source_enable_5b8,
            gates.policy_b3,
            gates.transient_mode,
            selection.source,
            selection.destination
        )
    });
}

/// Step 5a `dword_CD27E70` (ordered-UI turbulent-displace / `DeadEyeTargets` rectangles):
/// logged once per value class (zero / nonzero), returns the count.
pub(crate) fn observe_bank_block(title: &dyn SelectorTitle) -> u32 {
    let count = title.dword(ORDERED_UI_RECT_COUNT);
    sv_core::startup_guard_log::observe_once("job 30 step 5a CD27E70", u64::from(count != 0), || {
        format!("SkylineVice job 30 (02DA4F70): 02DA550F dword_CD27E70 = {count} (step-5a rectangle payload count)")
    });
    count
}

// ---------------------------------------------------------------------------------------------
// Step 8 in stock order.
// ---------------------------------------------------------------------------------------------

/// Native draws of step 8, on the open job-30 ordered-UI scope.
pub(crate) trait Step8Draws {
    /// `sub_5251F00` draw block `05251F70`: `RetailFadeDraw 08C10070` into the colour record
    /// `colour` (`v509`, scene attachment 7, no depth). `Ok(false)` when stock draws nothing.
    fn fade(&self, colour: NonZeroUsize) -> anyhow::Result<bool>;
    /// `DrawOrderedUiRecordBanks(0)` (`018E4600`), run stock.
    fn ordered_banks(&self) -> anyhow::Result<()>;
}

/// What step 8 found requested and recorded.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Step8 {
    pub fade_before_qr: bool,
    pub fade_before_qr_recorded: bool,
    pub qr_selector: u32,
    pub qr_requested: bool,
    pub ordered_banks_ran: bool,
    pub fade_after_banks: bool,
    pub fade_after_banks_recorded: bool,
}

/// Why step 8 has no ordered-UI scope (named omission of its draws).
const NO_SCOPE: &str = "the job-30 ordered-UI scope is not open (records unresolved or the scope refused by name, logged once)";

/// One `sub_5251F00` fade whose gate holds: drawn on the open scope, else omitted by name.
fn fade_site(
    site: &'static str,
    target: &Job30UiTarget,
    scope_open: bool,
    omit: &dyn Fn(&'static str, &'static str),
    draws: &dyn Step8Draws,
) -> bool {
    let Some(colour) = target.color.filter(|_| scope_open) else {
        omit(site, NO_SCOPE);
        return false;
    };
    match draws.fade(colour) {
        Ok(recorded) => recorded,
        Err(error) => {
            sv_core::startup_guard_log::observe_once("job 30 fade refused", site.as_ptr() as u64, || {
                format!("SkylineVice job 30 (02DA4F70): {site} into colour record {colour:#x} refused: {error:#}")
            });
            omit(site, "the native fade refused (logged with its error)");
            false
        }
    }
}

/// Step 8 (`02DA7836..02DA7876`, pseudoc 2412-2430): `sub_5251F00(0)`, `DrawRetailQrCode`, the
/// scheduler once-byte, `DrawOrderedUiRecordBanks(0)`, `sub_5251F00(1)`. Both fades draw when
/// their decoded gate holds ([`fade_draws`]); `scope_open` is the job-30 ordered-UI scope.
pub(crate) fn step8(
    title: &dyn SelectorTitle,
    target: &Job30UiTarget,
    scope_open: bool,
    omit: &dyn Fn(&'static str, &'static str),
    draws: &dyn Step8Draws,
) -> Step8 {
    let mut step = Step8 { fade_before_qr: fade_draws(title, false), ..Default::default() };
    if step.fade_before_qr {
        step.fade_before_qr_recorded = fade_site(
            "02DA7836 sub_5251F00(0) -> RetailFadeDraw 08C10070 (fade gate holds)",
            target,
            scope_open,
            omit,
            draws,
        );
    }
    let (selector, byte) = qr_gate(title);
    step.qr_selector = selector;
    step.qr_requested = byte == 1;
    sv_core::startup_guard_log::observe_once("job 30 QR gate", u64::from(selector) << 8 | u64::from(byte), || {
        format!(
            "SkylineVice job 30 (02DA4F70): 02DA783B DrawRetailQrCode gate: QrResourcesRequestSelectorRva={selector}, \
             request byte={byte} ({})",
            if byte == 1 { "requested" } else { "not requested: stock returns" }
        )
    });
    if step.qr_requested {
        omit(
            "02DA783B DrawRetailQrCode 0647F440 3-vertex qr_code pass (request byte 1)",
            "the qr_code program (InitializeRetailQrCodeRenderResources technique) is not mapped to a native pass",
        );
    }
    omit(
        "02DA784x RetailFrameSchedulerOwnerOnceByte guard (sub_3E53970), RetailFrameSchedulerEnableByte = 1",
        "stock CPU of the job body; not replayed by the native job (outside brief AD5)",
    );
    const BANKS: &str = "02DA7860 DrawOrderedUiRecordBanks(0) 018E4600 (Scaleform HUD record banks < 10000)";
    if scope_open {
        match draws.ordered_banks() {
            Ok(()) => step.ordered_banks_ran = true,
            Err(error) => {
                sv_core::startup_guard_log::observe_once("job 30 ordered banks refused", 0, || {
                    format!("SkylineVice job 30 (02DA4F70): {BANKS} refused: {error:#}")
                });
                omit(BANKS, "the stock call was refused (logged with its error)");
            }
        }
    } else {
        omit(BANKS, NO_SCOPE);
    }
    step.fade_after_banks = fade_draws(title, true);
    if step.fade_after_banks {
        step.fade_after_banks_recorded = fade_site(
            "02DA7876 sub_5251F00(1) -> RetailFadeDraw 08C10070 (fade gate holds)",
            target,
            scope_open,
            omit,
            draws,
        );
    }
    step
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    use super::*;
    use crate::native_post::output_select::select;

    #[derive(Default)]
    struct Cells {
        bytes: BTreeMap<u32, u8>,
        dwords: BTreeMap<u32, u32>,
        qwords: BTreeMap<u32, u64>,
        absolute: BTreeMap<u64, u64>,
    }

    impl SelectorTitle for Cells {
        fn byte(&self, va: u32) -> u8 {
            self.bytes.get(&va).copied().unwrap_or(0)
        }
        fn dword(&self, va: u32) -> u32 {
            self.dwords.get(&va).copied().unwrap_or(0)
        }
        fn qword(&self, va: u32) -> u64 {
            self.qwords.get(&va).copied().unwrap_or(0)
        }
        fn absolute_qword(&self, address: u64) -> u64 {
            self.absolute.get(&address).copied().unwrap_or(0)
        }
        fn tls_qword(&self, _offset: usize) -> Option<u64> {
            Some(0)
        }
    }

    #[test]
    fn tail_uses_saved_source_and_reselects_the_output_after_ui() {
        use super::super::output_select::{OUTPUT_COLOR_ARRAY, SELECTED_OUTPUT_INDEX};
        let mut cells = Cells::default();
        let empty = select(&cells);
        cells.bytes.insert(ORDERED_UI_SOURCE_ENABLE, 1);
        cells.qwords.insert(ORDERED_UI_SOURCE, 0x10055d1530);
        assert_eq!(tail_route(&cells, &empty), TailRoute::NoSource);
        let saved = select(&cells);
        cells.qwords.insert(ORDERED_UI_SOURCE, 0);
        cells.dwords.insert(SELECTED_OUTPUT_INDEX, 2);
        cells.qwords.insert(OUTPUT_COLOR_ARRAY, 0x4000);
        cells.absolute.insert(0x4010, 0x7654);
        let TailRoute::Composite(request) = tail_route(&cells, &saved) else { panic!("missing tail") };
        assert_eq!(request.record.get(), 0x10055d1530);
        assert_eq!(request.source, ColorArm::OrderedUiSource);
        assert_eq!(request.destination, ColorArm::SelectedOutput { index: 2 });
        assert_eq!(request.destination_cell, 0x7654);
        assert_eq!(request.hdr, 0);
        assert!(request.pass92_endpoints(None).err().unwrap().to_string().contains("scope"));
        cells.bytes.insert(HDR_OUTPUT_ENABLE, 1);
        let TailRoute::Composite(hdr) = tail_route(&cells, &saved) else { panic!("missing HDR tail") };
        assert!(hdr.pass92_endpoints(None).err().unwrap().to_string().contains("HDR"));
        for secondary in [1, 2, 255] {
            cells.bytes.insert(SECONDARY_OUTPUT_ENABLE, secondary);
            assert_eq!(tail_route(&cells, &saved), TailRoute::Secondary(secondary));
        }
    }

    #[test]
    fn pass92_collects_independent_endpoint_failures() {
        use ash::vk::Handle;
        let frame = sv_frame::FrameGeneration::synthetic(1, 2);
        let other = sv_frame::FrameGeneration::synthetic(2, 2);
        let image = vk::Image::from_raw(1);
        let mut issues = EndpointIssues::default();
        issues.check(frame, Some(image), Some(vk::ImageLayout::UNDEFINED),
            Some((other, false, image, vk::ImageUsageFlags::SAMPLED)));
        assert_eq!(issues.mask, 0b1111_1000);
        assert_eq!(issues.reasons.len(), 5);
        let mut missing = EndpointIssues::default();
        missing.check(frame, None, None, Some((frame, false, image, vk::ImageUsageFlags::COLOR_ATTACHMENT)));
        assert_eq!(missing.mask, 1 << 5);
    }

    #[test]
    fn pass92_allows_distinct_world_primary_and_defined_source_before_transition() {
        use ash::vk::Handle;
        let frame = sv_frame::FrameGeneration::synthetic(1, 2);
        let mut issues = EndpointIssues::default();
        issues.check(frame, Some(vk::Image::from_raw(1)), Some(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL),
            Some((frame, true, vk::Image::from_raw(2), vk::ImageUsageFlags::COLOR_ATTACHMENT)));
        assert_eq!(issues.mask, 0);
        assert!(issues.reasons.is_empty());
    }

    #[test]
    fn fade_gate_follows_the_elf_bytes() {
        let mut cells = Cells::default();
        cells.dwords.insert(FADE_VALUE, 0.5f32.to_bits());
        assert!(!fade_draws(&cells, false) && !fade_draws(&cells, true), "E7688D8 == 0 exits");
        cells.qwords.insert(FADE_ENABLE_OWNER, 0x10);
        // Arg 0 needs only fade > 0 (je 05251F62 skips the byte test).
        assert!(fade_draws(&cells, false));
        assert!(!fade_draws(&cells, true), "arg 1 needs byte [0AF0AD81]");
        cells.bytes.insert(FADE_BLEND_GATE_BYTE, 1);
        assert!(fade_draws(&cells, true));
        // DC90BE0 non-null with a nonzero dword at +0x14 suppresses both.
        cells.qwords.insert(FADE_SUPPRESS_OWNER, 0x2000);
        assert!(fade_draws(&cells, false), "+0x14 still zero");
        cells.absolute.insert(0x2014, 0xFFFF_FFFF_0000_0001);
        assert!(!fade_draws(&cells, false) && !fade_draws(&cells, true));
        cells.absolute.insert(0x2014, 0xFFFF_FFFF_0000_0000);
        assert!(fade_draws(&cells, true), "only the low dword is compared");
        for fade in [0.0f32, -1.0, f32::NAN] {
            cells.dwords.insert(FADE_VALUE, fade.to_bits());
            assert!(!fade_draws(&cells, false) && !fade_draws(&cells, true), "fade {fade}: jbe exits");
        }
    }

    #[test]
    fn qr_gate_reads_the_record_opposite_the_selector() {
        let mut cells = Cells::default();
        cells.bytes.insert(QR_REQUESTS + 3932, 1);
        assert_eq!(qr_gate(&cells), (0, 1), "selector 0 reads record 1");
        cells.dwords.insert(QR_REQUEST_SELECTOR, 1);
        assert_eq!(qr_gate(&cells), (1, 0), "selector 1 reads record 0");
        cells.bytes.insert(QR_REQUESTS, 1);
        assert_eq!(qr_gate(&cells), (1, 1));
    }

    #[test]
    fn step7_gates_key_distinguishes_every_byte() {
        let mut cells = Cells::default();
        let base = Step7Gates::read(&cells, &select(&cells)).key();
        for va in [HDR_OUTPUT_ENABLE, SECONDARY_OUTPUT_ENABLE, ORDERED_UI_SOURCE_ENABLE, ORDERED_UI_OUTPUT_POLICY, TRANSIENT_RENDERER_MODE] {
            cells.bytes.insert(va, 1);
            assert_ne!(Step7Gates::read(&cells, &select(&cells)).key(), base, "{va:#x}");
            cells.bytes.remove(&va);
        }
    }

    #[derive(Default)]
    struct Owners(BTreeMap<usize, usize>);

    impl SceneRecords for Owners {
        fn adopted(&self, index: usize) -> Option<usize> {
            self.0.get(&index).copied()
        }
    }

    struct Fades(RefCell<Vec<usize>>, bool);

    impl Step8Draws for Fades {
        fn fade(&self, colour: NonZeroUsize) -> anyhow::Result<bool> {
            anyhow::ensure!(self.1, "native fade refused");
            self.0.borrow_mut().push(colour.get());
            Ok(true)
        }
        fn ordered_banks(&self) -> anyhow::Result<()> {
            self.0.borrow_mut().push(0x018E_4600);
            Ok(())
        }
    }

    /// Ordered-UI source `[0BF1A5C0] = 0x5C0`, depth cells `[0BF1A5C8] = 0x5C8`, `[0BF1A428] = 0x428`.
    fn ordered_ui_source_cells() -> Cells {
        let mut cells = Cells::default();
        cells.bytes.insert(ORDERED_UI_SOURCE_ENABLE, 1);
        cells.qwords.insert(ORDERED_UI_SOURCE, 0x5C0);
        cells.qwords.insert(OPTIONAL_DISPLAY_DEPTH, 0x5C8);
        cells.qwords.insert(TEMPORAL_INPUT_08, 0x428);
        cells
    }

    #[test]
    fn the_override_is_job_scoped() {
        let cells = Cells::default();
        let target = target_for(4, &select(&cells), &cells, &Owners::default());
        assert_eq!(target.arm, ColorArm::SelectedOutput { index: 0 });
        assert!(target.records.is_none() && target.color.is_none(), "no engine view record for the primary output");
        assert!(current_target().is_none());
        {
            let _scope = Job30UiScope::enter(target);
            assert_eq!(current_target(), Some(target));
        }
        assert!(current_target().is_none(), "cleared at the end of the job");
    }

    #[test]
    fn records_resolve_to_scene_attachments_by_identity() {
        let mut cells = ordered_ui_source_cells();
        let mut owners = Owners::default();
        owners.0.insert(SCENE_COLOR_ATTACHMENT, 0x5C0);
        owners.0.insert(SCENE_OPTIONAL_DEPTH_ATTACHMENT, 0x5C8);
        owners.0.insert(SCENE_RECONSTRUCTION_DEPTH_ATTACHMENT, 0x428);
        // Full-resolution depth extents (all zero here) select TemporalInput08 -> attachment 5.
        let selection = select(&cells);
        assert_eq!(selection.depth, DepthArm::TemporalInput08);
        let target = target_for(30, &selection, &cells, &owners);
        assert_eq!(target.arm, ColorArm::OrderedUiSource);
        let nz = |v| NonZeroUsize::new(v).unwrap();
        assert_eq!(target.records, Some((nz(0x5C0), nz(0x428))));
        assert_eq!(target.depth_attachment, Some(SCENE_RECONSTRUCTION_DEPTH_ATTACHMENT));
        // A scaling mode selects OptionalDisplayDepth -> attachment 3.
        cells.dwords.insert(super::super::output_select::SCALING_MODE, 1);
        let target = target_for(30, &select(&cells), &cells, &owners);
        assert_eq!(target.records, Some((nz(0x5C0), nz(0x5C8))));
        assert_eq!(target.depth_attachment, Some(SCENE_OPTIONAL_DEPTH_ATTACHMENT));
        // A depth record that is not the adopted one refuses the records, keeps the colour.
        owners.0.insert(SCENE_OPTIONAL_DEPTH_ATTACHMENT, 0x9999);
        let target = target_for(30, &select(&cells), &cells, &owners);
        assert_eq!((target.records, target.color), (None, Some(nz(0x5C0))));
        // A colour record that is not attachment 7's refuses both.
        owners.0.insert(SCENE_OPTIONAL_DEPTH_ATTACHMENT, 0x5C8);
        owners.0.insert(SCENE_COLOR_ATTACHMENT, 0x7777);
        let target = target_for(30, &select(&cells), &cells, &owners);
        assert_eq!((target.records, target.color), (None, None));
    }

    #[test]
    fn step8_draws_both_fades_and_runs_the_banks_on_the_open_scope_in_stock_order() {
        let mut cells = ordered_ui_source_cells();
        let mut owners = Owners::default();
        owners.0.insert(SCENE_COLOR_ATTACHMENT, 0x5C0);
        owners.0.insert(SCENE_RECONSTRUCTION_DEPTH_ATTACHMENT, 0x428);
        let target = target_for(30, &select(&cells), &cells, &owners);
        let seen = RefCell::new(Vec::new());
        let omit = |step: &'static str, _why: &'static str| seen.borrow_mut().push(step);
        let draws = Fades(RefCell::new(Vec::new()), true);
        let quiet = step8(&cells, &target, true, &omit, &draws);
        assert_eq!((quiet.fade_before_qr, quiet.qr_requested, quiet.fade_after_banks), (false, false, false));
        assert!(quiet.ordered_banks_ran);
        assert_eq!(*draws.0.borrow(), [0x018E_4600], "the record banks run stock");
        assert_eq!(seen.borrow().len(), 1, "only the CPU once-byte is named");
        seen.borrow_mut().clear();
        draws.0.borrow_mut().clear();
        cells.qwords.insert(FADE_ENABLE_OWNER, 1);
        cells.dwords.insert(FADE_VALUE, 1.0f32.to_bits());
        cells.bytes.insert(FADE_BLEND_GATE_BYTE, 1);
        cells.bytes.insert(QR_REQUESTS + 3932, 1);
        let all = step8(&cells, &target, true, &omit, &draws);
        assert!(all.fade_before_qr && all.qr_requested && all.fade_after_banks);
        assert!(all.fade_before_qr_recorded && all.fade_after_banks_recorded, "sub_5251F00(0) draws too");
        assert_eq!(*draws.0.borrow(), [0x5C0, 0x018E_4600, 0x5C0], "fade, banks, fade");
        let order: Vec<&str> = seen.borrow().iter().map(|s| &s[..8]).collect();
        assert_eq!(order, ["02DA783B", "02DA784x"]);
    }

    #[test]
    fn step8_names_its_draws_without_an_open_scope_or_on_refusal() {
        let mut cells = Cells::default();
        cells.qwords.insert(FADE_ENABLE_OWNER, 1);
        cells.dwords.insert(FADE_VALUE, 1.0f32.to_bits());
        cells.bytes.insert(FADE_BLEND_GATE_BYTE, 1);
        let target = target_for(0, &select(&cells), &cells, &Owners::default());
        let seen = RefCell::new(Vec::new());
        let omit = |step: &'static str, _why: &'static str| seen.borrow_mut().push(step);
        let draws = Fades(RefCell::new(Vec::new()), true);
        let step = step8(&cells, &target, false, &omit, &draws);
        assert!(!step.fade_before_qr_recorded && !step.fade_after_banks_recorded && !step.ordered_banks_ran);
        assert!(draws.0.borrow().is_empty(), "primary output: no scope, nothing drawn");
        let order: Vec<&str> = seen.borrow().iter().map(|s| &s[..8]).collect();
        assert_eq!(order, ["02DA7836", "02DA784x", "02DA7860", "02DA7876"]);
        // A refused native fade is named; stock order continues.
        let cells = {
            let mut c = ordered_ui_source_cells();
            c.qwords.insert(FADE_ENABLE_OWNER, 1);
            c.dwords.insert(FADE_VALUE, 1.0f32.to_bits());
            c
        };
        let mut owners = Owners::default();
        owners.0.insert(SCENE_COLOR_ATTACHMENT, 0x5C0);
        let target = target_for(30, &select(&cells), &cells, &owners);
        seen.borrow_mut().clear();
        let refused = Fades(RefCell::new(Vec::new()), false);
        let step = step8(&cells, &target, true, &omit, &refused);
        assert!(step.fade_before_qr && !step.fade_before_qr_recorded && !step.fade_after_banks);
        assert_eq!(seen.borrow()[0], "02DA7836 sub_5251F00(0) -> RetailFadeDraw 08C10070 (fade gate holds)");
    }
}
