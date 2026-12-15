//! Temporal reconstruction mode selection inside 03837D00 (S5 PO-12/13/21/27,
//! section 7 `g_TemporalReconstructionCapabilityFlags`).
//!
//! The 18 stores to `B3D212C` in 03837D00 are nine inlined copies of
//! `GetSelectedTemporalReconstructionMode` 029934D0 [R ELF, `table::TEMPORAL_POINTS`]:
//!
//! ```text
//! if (!byte_E3BDD41 && byte_B3D2128) mode = SelectedTemporalReconstructionMode;
//! else {
//!     if (!flags) { flags = Query(); if (!flags && !(byte_B3D2128 & 1)) flags = Query(); }
//!     init-once g_hasTrinityMode = sceKernelHasTrinityMode() != 0;   // guard E0E7658
//!     mode = g_hasTrinityMode == 1 ? ((flags & 0x10) == 0) + 5 : 6;
//! }
//! ```
//!
//! `Query` = `QueryTemporalReconstructionCapabilityFlags` 02AFC290 (CPU: ORs the
//! PSML and TAA2 owners' vslot+16 capability bits; S5 section 7 keeps it a stock
//! title call). Mode 5 = PSML (Sony `libScePsml_mfsr2`), 6 = TAA2U, the
//! engine temporal producer. The native owner writes the title cells exactly
//! as the copy does, then **forces TAA2**: a selected mode 5 is recorded as 6
//! (project rule: PSML/PSSR is replaced, never run). The forced value is native
//! state only; `SelectedTemporalReconstructionMode` is not written (stock
//! 03837D00 does not write it either).

pub(crate) const CELL_OVERRIDE_DISABLE: u32 = 0x0E3BDD41; // byte_E3BDD41
pub(crate) const CELL_OVERRIDE_ENABLE: u32 = 0x0B3D2128; // byte_B3D2128
pub(crate) const CELL_SELECTED_MODE: u32 = 0x0B3D2130; // SelectedTemporalReconstructionMode
pub(crate) const CELL_CAPABILITY_FLAGS: u32 = 0x0B3D212C; // g_TemporalReconstructionCapabilityFlags
pub(crate) const CELL_HAS_TRINITY: u32 = 0x0E0E7650; // g_hasTrinityMode (byte)

/// Capability bit set by the PSML owner when PSML is usable.
pub(crate) const CAP_PSML_USABLE: u32 = 0x10;
pub(crate) const MODE_PSML: u32 = 5;
pub(crate) const MODE_TAA2U: u32 = 6;

/// Title side of one evaluation: cell access and the two stock CPU calls.
pub(crate) trait TemporalTitle {
    /// Original tuple writes between seq 8 and 9. Offline selection fixtures have no GPU owners.
    fn scene_inputs(&self, _seq: u16, _frame: &mut super::frame_contract::PostFrame) {}
    fn byte(&self, va: u32) -> u8;
    fn dword(&self, va: u32) -> u32;
    fn write_dword(&mut self, va: u32, value: u32);
    /// Stock `QueryTemporalReconstructionCapabilityFlags` 02AFC290.
    fn query_capability_flags(&mut self) -> u32;
    /// Stock init-once of `g_hasTrinityMode` E0E7650 (guard E0E7658,
    /// `sceKernelHasTrinityMode`); a no-op once the guard is set.
    fn ensure_has_trinity_mode(&mut self);
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Selection {
    /// The mode the stock copy computes.
    pub title_mode: u32,
    /// The mode the native post chain records (PSML forced to TAA2U).
    pub native_mode: u32,
    /// Stores to `B3D212C` this evaluation made (0, 1 or 2).
    pub flag_stores: u8,
    /// `SelectedTemporalReconstructionMode` came from the settings override.
    pub from_override: bool,
}

impl Selection {
    pub(crate) fn forced(&self) -> bool {
        self.title_mode != self.native_mode
    }
}

/// PSML is never run: mode 5 records as TAA2U. Every other mode is kept.
pub(crate) fn force_taa2(mode: u32) -> u32 {
    if mode == MODE_PSML { MODE_TAA2U } else { mode }
}

/// One inlined copy at one of `TEMPORAL_POINTS`, with its title writes.
pub(crate) fn evaluate(title: &mut dyn TemporalTitle) -> Selection {
    if title.byte(CELL_OVERRIDE_DISABLE) == 0 && title.byte(CELL_OVERRIDE_ENABLE) != 0 {
        let mode = title.dword(CELL_SELECTED_MODE);
        return Selection { title_mode: mode, native_mode: force_taa2(mode), flag_stores: 0, from_override: true };
    }
    let mut flag_stores = 0;
    if title.dword(CELL_CAPABILITY_FLAGS) == 0 {
        let flags = title.query_capability_flags();
        title.write_dword(CELL_CAPABILITY_FLAGS, flags);
        flag_stores += 1;
        if flags == 0 && title.byte(CELL_OVERRIDE_ENABLE) & 1 == 0 {
            let flags = title.query_capability_flags();
            title.write_dword(CELL_CAPABILITY_FLAGS, flags);
            flag_stores += 1;
        }
    }
    title.ensure_has_trinity_mode();
    let flags = title.dword(CELL_CAPABILITY_FLAGS);
    let mode = if title.byte(CELL_HAS_TRINITY) == 1 {
        if flags & CAP_PSML_USABLE == 0 { MODE_TAA2U } else { MODE_PSML }
    } else {
        MODE_TAA2U
    };
    Selection { title_mode: mode, native_mode: force_taa2(mode), flag_stores, from_override: false }
}

/// Read-only prediction for the observe mode (stock body runs; nothing is
/// written and no title function is called). `None` when the copy would
/// still have to query the capability flags or initialise the trinity byte.
pub(crate) fn predict(byte: impl Fn(u32) -> u8, dword: impl Fn(u32) -> u32) -> Option<u32> {
    if byte(CELL_OVERRIDE_DISABLE) == 0 && byte(CELL_OVERRIDE_ENABLE) != 0 {
        return Some(dword(CELL_SELECTED_MODE));
    }
    let flags = dword(CELL_CAPABILITY_FLAGS);
    if flags == 0 {
        return None;
    }
    Some(if byte(CELL_HAS_TRINITY) == 1 && flags & CAP_PSML_USABLE != 0 { MODE_PSML } else { MODE_TAA2U })
}
