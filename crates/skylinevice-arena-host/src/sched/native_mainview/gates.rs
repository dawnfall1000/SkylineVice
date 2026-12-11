//! Row gates of the main-view pass list, evaluated against the `EngineGlobals` snapshot.
//!
//! A gate is the set of compares that branch over the row's call (see `passlist.rs`). The call
//! runs when none of those jumps is taken. The snapshot holds one little-endian dword per cell
//! (`sv_frame::frame_graph::gates`): byte compares read its low byte, dword compares the dword.
//! A qword compare against 0 (pointer cells) reads the low dword only [I: a non-null title
//! pointer with a zero low dword is not expected; the snapshot has no high dwords].

use anyhow::{Result, bail};
use sv_frame::frame_graph::{EngineGlobals, Gate};

use super::passlist::{MvRow, Placement};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Test {
    /// `cmp [cell], imm`
    Cmp,
    /// `test [cell], imm`
    Test,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Width {
    Byte,
    Word,
    Dword,
    Qword,
}

/// The conditional jump that follows the compare; taken = the call is skipped.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Jump {
    Je,
    Jne,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RowCompare {
    pub cell: u32,
    pub test: Test,
    pub width: Width,
    pub imm: u32,
    pub jump: Jump,
}

impl RowCompare {
    fn operand(&self, globals: &EngineGlobals) -> Result<u32> {
        let dword = globals.dword(self.cell)?;
        Ok(match self.width {
            Width::Byte => dword & 0xFF,
            Width::Word => dword & 0xFFFF,
            Width::Dword | Width::Qword => dword,
        })
    }

    /// Whether the jump over the call is taken (the call is skipped).
    pub fn skips(&self, globals: &EngineGlobals) -> Result<bool> {
        let value = self.operand(globals)?;
        let imm = match self.width {
            Width::Byte => self.imm & 0xFF,
            Width::Word => self.imm & 0xFFFF,
            Width::Dword | Width::Qword => self.imm,
        };
        // ZF after the compare.
        let zero = match self.test {
            Test::Cmp => value == imm,
            Test::Test => value & imm == 0,
        };
        Ok(match self.jump {
            Jump::Je => zero,
            Jump::Jne => !zero,
        })
    }
}

/// Outcome of a row's gate on one snapshot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RowGate {
    Run,
    /// Skipped by the stock branch on this snapshot (`cell` = the first deciding compare).
    Skip { cell: u32 },
    /// Not on the main-line path of the body (out-of-line block or weak-hook copy).
    NotMainLine,
}

impl RowGate {
    pub fn gate(self) -> Gate {
        if self == RowGate::Run { Gate::Run } else { Gate::Skip }
    }
}

/// Evaluates a row. Unresolved (cold-block) compares are not evaluated.
pub fn eval_row(row: &MvRow, globals: &EngineGlobals) -> Result<RowGate> {
    if row.placement != Placement::MainLine {
        return Ok(RowGate::NotMainLine);
    }
    for compare in row.gate {
        if compare.skips(globals)? {
            return Ok(RowGate::Skip { cell: compare.cell });
        }
    }
    Ok(RowGate::Run)
}

/// Every gate cell must be in the shared snapshot (the passlist generator only emits cells the
/// wave-1 gate table samples).
pub fn check_gate_cells(rows: &[MvRow]) -> Result<()> {
    for row in rows {
        for compare in row.gate {
            if EngineGlobals::slot(compare.cell).is_none() {
                bail!("row {} ({}) gates on {:08X}, which the EngineGlobals snapshot does not sample", row.seq, row.callee, compare.cell);
            }
        }
    }
    Ok(())
}
