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
    /// Row 69: `BindRenderPhaseDefaultState([rsp+0x380])` (036A3D99/036A3DA1). The slot is written by
    /// row 47 `sub_6456C60(&[rsp+0x380], [rsp+0xa0])` (036A0FBA, first statement `*a1 = a2`), and
    /// `[rsp+0xa0]` = `phase+0x770` (0369E621), so the argument is the phase camera. Valid only when
    /// row 47 ran: `([fs:0]-0xF0 & 6) != 0 && byte [0BF0C5F1] != 0` (036A0E63, 036A0F9D). The other
    /// writers of the slot (0369EB5D..0369EBCC closure for the depth-pyramid deferred op `sub_21CC00`,
    /// 036A5ABE) store the command context and never reach row 69 (L §4).
    DefaultStateBracketCamera,
    /// Row 305: `BindRenderPhaseDefaultState([rsp+0x380])` (036BDDDF). Pairs with row 178's opener
    /// (`phase+0x770` [I], L §4 item 5); not confirmed, logged and skipped.
    DefaultStateStackCamera,
    /// `ResetCameraAndDefaultConstantBinding()` (row 33).
    ResetDefaults,
    /// `ActivateCameraForRendererWorker(saved [fs:0]-0x20, 1)` (row 35, @0369F97D..0369F98A).
    RestoreSavedCamera,
    /// `RecordMainViewTargetSubpasses` 06511AC0 (row 10).
    TargetSubpasses,
    /// `ActivateViewportForRender_195B800` (row 19).
    ActivateViewport,
    /// `ActivateViewportCameraConstants(C = [fs:0]-0x20, identity placement record)` 019678A0 behind
    /// the site guard `if C+0x715 == 0 { call }; C+0x715 = 1` (rows 250, 258, 274; L §3).
    ViewportCameraConstants(CameraSite),
    /// Row 289: `C=[fs:0]-0x20; C+0x640 = [[0BED1C68]+0x91F0]; C+0x6C4 |= 1; K(C)` (036BC007..08C).
    UpdateKPlaneFromScene,
    /// Row 290: `e = (C+0x6C8 ^ 1) | C+0x6C4; C+0x6C4 = e; C+0x6C8 = 1; if e { K(C) }` (036BC091..0D6).
    UpdateKEnable,
    /// Row 298: `e = C+0x6C4 | C+0x6C8; C+0x6C4 = e; C+0x6C8 = 0; if e { K(C) }` (036BC3E9..41D).
    UpdateKDisable,
    /// Row 260: `UpdateCameraConstantBinding(r14)` 036B8CD9 with `r14 = [fs:0]-0x20` (036B7EAB),
    /// called when `C+0x6C4 != 0 || C+0x6C0 != C+0x6C8` (036B82C3..036B82DF). It is the K tail of the
    /// world setter inlined for im records of kind 0 (switch `rec+0x54` at 036B7DEA, case 0 = 036B7E0E);
    /// the `C+0x715 = 0` store at 036B82E5 belongs to that setter, not to this row.
    UpdateKActiveCamera,
    /// Row 315: `EndRenderPhaseJob`, run as the job epilogue.
    End,
}

/// The four stock call sites of `ActivateViewportCameraConstants` in 0369E590 (L §3.1). The S5
/// row numbers follow the cold-stub VAs of the calls; the guards execute elsewhere (§0.3, §0.4).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CameraSite {
    /// Row 274a, call 036BA8AD, guard 036B4B00..036B4B15: range-78 DistantObjects block of MV-13,
    /// after row 216 and before row 217; reached when row 215 `sub_63CE900` is true (036B4649).
    Range78,
    /// Row 274b, call 036BA8F1, guard 036B6DB7..036B6DD3: head of row 240 (MV-15), behind row 240's
    /// gate `[BF0BFC0 or BF0BFB8] != 1 && byte [A912C54] != 0` (036B6D68..036B6D9A).
    Row240,
    /// Row 250, call 036B7A49, guard 036B75C2..036B75E1: between rows 245 and 246, once per
    /// DistantObjects entry of `[A912C58]` with `[e] != 0 && [e+0x38] != 0` (036B7408..036B7419),
    /// behind row 244 `sub_63CE900` (036B7198).
    DistantObjects,
    /// Row 258, call 036B8A5F, guard 036B8788..036B879D: tail of every im record (`[BDAF818]`,
    /// `[BDAF814]` records of 0x60 bytes) whose kind `rec+0x54` is 0..3 (036B7DED; kind > 3 jumps to
    /// 036B87A5, past the guard).
    ImRecords,
}

pub fn t0_op(row: &MvRow) -> Option<T0Op> {
    Some(match (row.seq, row.callee) {
        (1, "BeginRenderPhaseJob") => T0Op::Begin,
        (3, "BindRenderPhaseDefaultState") => T0Op::DefaultStatePhaseCamera,
        (30, "RowPassBindBlockBuilder_08210420") => T0Op::CascadeRoute,
        (32, "BindRenderPhaseDefaultState") => T0Op::DefaultStateCascadeCamera,
        (69, "BindRenderPhaseDefaultState") => T0Op::DefaultStateBracketCamera,
        (305, "BindRenderPhaseDefaultState") => T0Op::DefaultStateStackCamera,
        (33, "ResetCameraAndDefaultConstantBinding") => T0Op::ResetDefaults,
        (35, "ActivateCameraForRendererWorker") => T0Op::RestoreSavedCamera,
        (10, "RecordMainViewTargetSubpasses") => T0Op::TargetSubpasses,
        (19, "ActivateViewportForRender_195B800") => T0Op::ActivateViewport,
        (250, "ActivateViewportCameraConstants") => T0Op::ViewportCameraConstants(CameraSite::DistantObjects),
        (258, "ActivateViewportCameraConstants") => T0Op::ViewportCameraConstants(CameraSite::ImRecords),
        // Two sites; `plan` places both (`MOVED`).
        (274, "ActivateViewportCameraConstants") => T0Op::ViewportCameraConstants(CameraSite::Range78),
        (289, "UpdateCameraConstantBinding") => T0Op::UpdateKPlaneFromScene,
        (290, "UpdateCameraConstantBinding") => T0Op::UpdateKEnable,
        (298, "UpdateCameraConstantBinding") => T0Op::UpdateKDisable,
        (260, "UpdateCameraConstantBinding") => T0Op::UpdateKActiveCamera,
        (315, "EndRenderPhaseJob") => T0Op::End,
        _ => return None,
    })
}

/// A T0 row stock executes at another row than its S5 (cold-stub VA) position.
struct Moved {
    seq: u16,
    op: T0Op,
    /// The row it is placed next to, in that row's command range.
    host: u16,
    before: bool,
}

/// L §0.3 / §0.4: row 250's guard runs between rows 245 and 246; row 274's two calls are the cold
/// stubs of the range-78 block (resumes 036B4B15, before row 217) and of row 240 (resumes 036B6DCB).
const MOVED: [Moved; 3] = [
    Moved { seq: 274, op: T0Op::ViewportCameraConstants(CameraSite::Range78), host: 217, before: true },
    Moved { seq: 274, op: T0Op::ViewportCameraConstants(CameraSite::Row240), host: 240, before: true },
    Moved { seq: 250, op: T0Op::ViewportCameraConstants(CameraSite::DistantObjects), host: 245, before: false },
];

/// Row at which a group's registered passes run: the first main-line row of the group that is
/// not a T0 row, except MV-07 whose cascade prepass (row 34, `RenderCascadeShadowPrepass`) runs
/// between the cascade camera swap (rows 32-33) and its restore (row 35) [R 0369F954..0369F98A].
pub fn anchor_seq(group: PassId) -> Option<u16> {
    // At 036ABC03 the alternative to row 147 is out-of-line row 275.
    // Both arms return to 036ABC5F before the auxiliary tile dispatches.
    if group == PassId("MV-09") {
        return Some(147);
    }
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
    let moved = |host: u16, before: bool, steps: &mut Vec<Step>| {
        for m in MOVED.iter().filter(|m| m.host == host && m.before == before) {
            steps.push(Step::T0 { seq: m.seq, op: m.op });
        }
    };
    for row in &MV_ROWS {
        if row.seq == 275 && registered(PassId("MV-09")) {
            continue;
        }
        if MOVED.iter().any(|m| m.seq == row.seq) {
            continue;
        }
        let gate = eval_row(row, globals)?;
        if gate == RowGate::NotMainLine {
            steps.push(Step::NotMainLine { seq: row.seq });
            continue;
        }
        if let Some(range) = row.range.filter(|r| current != Some(*r)) {
            steps.push(Step::SelectRange(range));
            current = Some(range);
        }
        // Moved rows have no branch gate of their own in the pass list; the job evaluates
        // their stock reach conditions (`CameraSite`) at run time.
        moved(row.seq, true, &mut steps);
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
        moved(row.seq, false, &mut steps);
    }
    Ok(steps)
}
