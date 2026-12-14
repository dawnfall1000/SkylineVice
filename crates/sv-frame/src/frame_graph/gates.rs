//! Gate snapshot (spec S5 D3): a `#[repr(C)]` copy of the title cells the two
//! pass tables compare before their calls. Gates are pure functions of it.

use anyhow::{Result, ensure};

use super::gate_tables::{GATE_CELL_COUNT, GATE_CELLS, PassGateRow};

/// ELF VA -> PE RVA under AnyPS5 (`PE RVA = VA + 0x10000`).
pub const PE_BIAS: usize = 0x10000;

/// Result of a pass gate.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Gate {
    Run,
    Skip,
}

/// One dword per gate cell, in `GATE_CELLS` order (ascending VA). Read once per
/// frame (or per job) from title memory; never written back.
#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EngineGlobals {
    pub cells: [u32; GATE_CELL_COUNT],
}

impl Default for EngineGlobals {
    fn default() -> Self {
        Self { cells: [0; GATE_CELL_COUNT] }
    }
}

impl EngineGlobals {
    /// Samples every cell through `read(elf_va)`.
    pub fn sample(mut read: impl FnMut(u32) -> u32) -> Self {
        let mut globals = Self::default();
        for (slot, cell) in globals.cells.iter_mut().zip(GATE_CELLS.iter()) {
            *slot = read(cell.va);
        }
        globals
    }

    /// Samples the live title image (AnyPS5 PE mapping).
    ///
    /// # Safety
    /// `image` must be the mapped title image base; every cell is in its data.
    pub unsafe fn sample_image(image: *const u8) -> Self {
        Self::sample(|va| unsafe { image.add(va as usize + PE_BIAS).cast::<u32>().read_unaligned() })
    }

    pub fn slot(va: u32) -> Option<usize> {
        GATE_CELLS.binary_search_by_key(&va, |cell| cell.va).ok()
    }

    /// The sampled dword at a listed cell.
    pub fn dword(&self, va: u32) -> Result<u32> {
        let slot = Self::slot(va).ok_or_else(|| anyhow::anyhow!("gate cell {va:08X} is not in the pass tables"))?;
        Ok(self.cells[slot])
    }

    /// The low byte of the sampled dword (byte gates).
    pub fn byte(&self, va: u32) -> Result<u8> {
        Ok(self.dword(va)? as u8)
    }

    /// `cell == imm` with the compare width inferred from the immediate: byte
    /// for immediates <= 0xFF, dword otherwise. [I: the scan recorded the
    /// immediate, not the operand size; the r350a values (e.g. 0x10101 at
    /// `g_retailSrMasterEnable` against `==0x1`) show byte flags packed in dwords.]
    pub fn equals(&self, va: u32, imm: u32) -> Result<bool> {
        Ok(if imm <= 0xFF { u32::from(self.byte(va)?) == imm } else { self.dword(va)? == imm })
    }

    /// Every recovered compare of a pass row holds. `None` when the row has an
    /// unrecovered immediate (needs the IDA window or the coverage boot).
    pub fn row_compares_hold(&self, row: &PassGateRow) -> Result<Option<bool>> {
        let mut all = true;
        for &(va, imm) in row.compares {
            let Some(imm) = imm else { return Ok(None) };
            all &= self.equals(va, imm)?;
        }
        Ok(Some(all))
    }
}

/// Table self-check: ascending unique VAs (the binary search relies on it).
pub fn check_gate_cells() -> Result<()> {
    ensure!(
        GATE_CELLS.windows(2).all(|pair| pair[0].va < pair[1].va),
        "gate cells must be ascending and unique"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame_graph::gate_tables::{GateUse, PASS_GATE_ROWS, PassList, R350A_SAMPLES};

    const SR_MASTER: u32 = 0x0B3F3DD4; // g_retailSrMasterEnable
    const PROBES: u32 = 0x0B3F2F53; // IndirectProbeComputeEnabled
    const DOF_RECEIVER_GATE: u32 = 0x0A3E9C98; // PO-06 `A3E9C98==0`
    const SR_ATTACHMENT: u32 = 0x0BF0C5F1; // PO-03 `BF0C5F1==1`

    fn r350a(sample: usize) -> EngineGlobals {
        EngineGlobals::sample(|va| {
            R350A_SAMPLES
                .iter()
                .find(|(cell, _)| *cell == va)
                .map_or(0, |(_, values)| values[sample])
        })
    }

    #[test]
    fn gate_cells_cover_both_pass_tables_and_the_r350a_probe() {
        check_gate_cells().unwrap();
        // 119 scanned cells + `0B423420`, the MV-15 horizon-prelude record count (036B7B54).
        assert_eq!(GATE_CELL_COUNT, 120);
        assert_eq!(std::mem::size_of::<EngineGlobals>(), 4 * GATE_CELL_COUNT);
        for row in &PASS_GATE_ROWS {
            for &(va, _) in row.compares {
                assert!(EngineGlobals::slot(va).is_some(), "{va:08X}");
            }
        }
        // All 55 probed cells are main-view gate cells (S6b G-S6b-1).
        assert_eq!(R350A_SAMPLES.len(), 55);
        for (va, _) in &R350A_SAMPLES {
            let slot = EngineGlobals::slot(*va).unwrap();
            assert_ne!(GATE_CELLS[slot].used_by, GateUse::Post, "{va:08X}");
        }
    }

    #[test]
    fn r350a_loading_vs_world_values() {
        let loading = r350a(0);
        let world = r350a(7);
        // SR tier: off while loading, 0x10101 after world init.
        assert_eq!(loading.dword(SR_MASTER).unwrap(), 0);
        assert_eq!(world.dword(SR_MASTER).unwrap(), 0x10101);
        assert!(world.equals(SR_MASTER, 1).unwrap());
        assert!(loading.equals(SR_MASTER, 0).unwrap());
        // Probes stay disabled in every sample.
        assert!((0..8).all(|s| r350a(s).byte(PROBES).unwrap() == 0));
        // Constant cells over the whole run.
        for s in 0..8 {
            let g = r350a(s);
            assert_eq!(g.dword(0x0A912C54).unwrap(), 1);
            assert_eq!(g.dword(0x0BE4602C).unwrap(), 1);
            assert_eq!(g.dword(0x0BF6DD20).unwrap(), 0xDE4F);
            assert_eq!(g.dword(0x0E7BBB11).unwrap(), 57089);
        }
        assert_eq!(world.dword(0x0BE85DDC).unwrap(), 257);
    }

    #[test]
    fn gate_eval_golden_rows() {
        let world = r350a(7);
        let row = |list, callee: &str| {
            PASS_GATE_ROWS
                .iter()
                .find(|row| row.list == list && row.callee == callee)
                .unwrap_or_else(|| panic!("{callee}"))
        };
        // DOF receiver gate `A3E9C98==0` holds in every r350a sample.
        assert!(world.equals(DOF_RECEIVER_GATE, 0).unwrap());
        // The SR attachment pass (PO-03) compares BF0C5F1==1; probed 0 => off.
        let sr = row(PassList::Post, "RecordRetailSrAttachmentAndComputePass");
        assert!(sr.compares.contains(&(SR_ATTACHMENT, Some(1))));
        assert_eq!(world.row_compares_hold(sr).unwrap(), Some(false));
        // A row whose cell is outside the probe evaluates on the synthetic zero.
        let synthetic = EngineGlobals::default();
        assert_eq!(synthetic.row_compares_hold(sr).unwrap(), Some(false));
    }

    #[test]
    fn unlisted_cell_is_an_error_not_a_zero() {
        assert!(EngineGlobals::default().dword(0x0000_1000).is_err());
    }

    #[test]
    fn hdr_on_off_synthetic() {
        // g_retailHdrOutputEnable E7BBBB4 is a post gate cell.
        const HDR: u32 = 0x0E7BBBB4;
        let mut g = EngineGlobals::default();
        assert!(g.equals(HDR, 0).unwrap());
        g.cells[EngineGlobals::slot(HDR).unwrap()] = 1;
        assert!(g.equals(HDR, 1).unwrap());
    }
}
