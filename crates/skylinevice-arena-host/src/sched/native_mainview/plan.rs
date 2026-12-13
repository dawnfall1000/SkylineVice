//! Pure plan of one main-view job: the 323 pass-list rows in code order, their command ranges,
//! gates and owners. The job (`job.rs`) executes the plan; tests check it GPU-free.

use std::collections::BTreeSet;

use anyhow::Result;
use sv_frame::frame_graph::{EngineGlobals, PassId, RangeId};

use super::gates::{RowGate, eval_row};
use super::passlist::{MV_ROWS, MvRow, Placement};

/// T0 rows (S6b tier T0) and how the native owner serves them.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum T0Op {
    /// Row 1: `BeginRenderPhaseJob(phase, 1, 1)`, run as the job prologue.
    Begin,
    /// `BindRenderPhaseDefaultState(phase+0x770)` (row 3, `lea rdi,[rbx+0x770]` @0369E61A).
    DefaultStatePhaseCamera,
    /// Original resource and particle selection before the cascade camera swap.
    CascadeRoute,
    /// `BindRenderPhaseDefaultState([0BED0AC8]+0x7A0)` (row 32, cascade camera, @0369F954).
    DefaultStateCascadeCamera,
    /// `BindRenderPhaseDefaultState([rsp+0x380])` (rows 69, 305): the camera is written by the
    /// deferred-op callback 00220E40 through the closure built at 0369EB5D; not recovered.
    DefaultStateStackCamera,
    /// `ResetCameraAndDefaultConstantBinding()` (row 33).
    ResetDefaults,
    /// `ActivateCameraForRendererWorker(saved [fs:0]-0x20, 1)` (row 35, @0369F97D..0369F98A).
    RestoreSavedCamera,
    /// `RecordMainViewTargetSubpasses` 06511AC0 (row 10).
    TargetSubpasses,
    /// `ActivateViewportForRender_195B800` (row 19).
    ActivateViewport,
    /// `ActivateViewportCameraConstants` 019678A0 (rows 250, 258, 274): arguments are built in
    /// the body (stack record from 09ABEEE0/09AB6460 constants), not recovered.
    ViewportCameraConstants,
    /// Row 289: `C=[fs:0]-0x20; C+0x640 = [[0BED1C68]+0x91F0]; C+0x6C4 |= 1; K(C)` (036BC007..08C).
    UpdateKPlaneFromScene,
    /// Row 290: `e = (C+0x6C8 ^ 1) | C+0x6C4; C+0x6C4 = e; C+0x6C8 = 1; if e { K(C) }` (036BC091..0D6).
    UpdateKEnable,
    /// Row 298: `e = C+0x6C4 | C+0x6C8; C+0x6C4 = e; C+0x6C8 = 0; if e { K(C) }` (036BC3E9..41D).
    UpdateKDisable,
    /// Row 260: `UpdateCameraConstantBinding(r14)`; r14 not recovered.
    UpdateKUnresolved,
    /// Row 315: `EndRenderPhaseJob`, run as the job epilogue.
    End,
}

pub fn t0_op(row: &MvRow) -> Option<T0Op> {
    Some(match (row.seq, row.callee) {
        (1, "BeginRenderPhaseJob") => T0Op::Begin,
        (3, "BindRenderPhaseDefaultState") => T0Op::DefaultStatePhaseCamera,
        (30, "RowPassBindBlockBuilder_08210420") => T0Op::CascadeRoute,
        (32, "BindRenderPhaseDefaultState") => T0Op::DefaultStateCascadeCamera,
        (69 | 305, "BindRenderPhaseDefaultState") => T0Op::DefaultStateStackCamera,
        (33, "ResetCameraAndDefaultConstantBinding") => T0Op::ResetDefaults,
        (35, "ActivateCameraForRendererWorker") => T0Op::RestoreSavedCamera,
        (10, "RecordMainViewTargetSubpasses") => T0Op::TargetSubpasses,
        (19, "ActivateViewportForRender_195B800") => T0Op::ActivateViewport,
        (250 | 258 | 274, "ActivateViewportCameraConstants") => T0Op::ViewportCameraConstants,
        (289, "UpdateCameraConstantBinding") => T0Op::UpdateKPlaneFromScene,
        (290, "UpdateCameraConstantBinding") => T0Op::UpdateKEnable,
        (298, "UpdateCameraConstantBinding") => T0Op::UpdateKDisable,
        (260, "UpdateCameraConstantBinding") => T0Op::UpdateKUnresolved,
        (315, "EndRenderPhaseJob") => T0Op::End,
        _ => return None,
    })
}

/// Row at which a group's registered passes run: the first main-line row of the group that is
/// not a T0 row, except MV-07 whose cascade prepass (row 34, `RenderCascadeShadowPrepass`) runs
/// between the cascade camera swap (rows 32-33) and its restore (row 35) [R 0369F954..0369F98A].
pub fn anchor_seq(group: PassId) -> Option<u16> {
    if group == PassId("MV-07") {
        return Some(34);
    }
    let mut last = None;
    for row in MV_ROWS.iter().filter(|r| r.pass == group && r.placement == Placement::MainLine) {
        if t0_op(row).is_none() {
            return Some(row.seq);
        }
        last = Some(row.seq);
    }
    last
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Step {
    /// Native `SwitchRetailLegacyCommandRange` before the row.
    SelectRange(RangeId),
    T0 { seq: u16, op: T0Op },
    /// The registered passes of a group, at its anchor row.
    Group { id: PassId, seq: u16 },
    /// No native owner: logged once, skipped.
    Unowned { seq: u16 },
    /// Stock branch skips the row on this snapshot.
    Gated { seq: u16, cell: u32 },
    /// Out-of-line / weak-hook row: not on the main-line path.
    NotMainLine { seq: u16 },
}

/// Builds the step list. `registered(id)` tells whether a group has registered passes.
pub fn plan(globals: &EngineGlobals, registered: &dyn Fn(PassId) -> bool) -> Result<Vec<Step>> {
    let mut steps = Vec::new();
    let mut current: Option<RangeId> = None;
    let mut anchored = BTreeSet::new();
    for row in &MV_ROWS {
        let gate = eval_row(row, globals)?;
        if gate == RowGate::NotMainLine {
            steps.push(Step::NotMainLine { seq: row.seq });
            continue;
        }
        if let Some(range) = row.range.filter(|r| current != Some(*r)) {
            steps.push(Step::SelectRange(range));
            current = Some(range);
        }
        let op = t0_op(row);
        match gate {
            RowGate::Skip { cell } => steps.push(Step::Gated { seq: row.seq, cell }),
            _ => match op {
                Some(T0Op::Begin | T0Op::End) => {}
                Some(op) => steps.push(Step::T0 { seq: row.seq, op }),
                None if registered(row.pass) => {}
                None => steps.push(Step::Unowned { seq: row.seq }),
            },
        }
        if registered(row.pass) && anchor_seq(row.pass) == Some(row.seq) && anchored.insert(row.pass) {
            steps.push(Step::Group { id: row.pass, seq: row.seq });
        }
    }
    Ok(steps)
}
