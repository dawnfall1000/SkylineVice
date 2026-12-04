//! Slot entries of a *native* linked pass (r54-p7). ELF VAs; PE RVA = VA + 0x10000.
//!
//! # Why this exists
//!
//! `startup_reader_draws::pass_slots(pass)` reads the stock AGC linked pass: stage bytes at
//! `[pass+0x50+s]` and the per-stage resource table `[pass+0x30+8*s]` (counts `+0A..+0F`, entries
//! from `+18`, `slot | dword << 16`). The stock linker builds those tables (`08514DC0`, one
//! `08515FC0` call per stage table at `085157B7..085159CB`, stage resource walk `0850A5D0`).
//!
//! Effects served by the native registry (`startup_row180_passtables`, for example
//! `ShallowWaterSim`, `water_shading_surface_detail`, `terrain_virtual_texture`,
//! `shadowSmartBlit`) publish `+C78` entries that are 16-byte `repr(C)` [`PassHandle`]s
//! (`+0` ordinal, `+8` nonzero marker). `BindRenderConfigurationToContext` (`0197A7F0`,
//! native arm in `startup_config_bind`) stores such a handle at `ctx+121D8`. Walking it as a
//! linked pass reads the *neighbouring handles* (`[handle+0x30]` is the ordinal of handle
//! `i+3`, a small integer) and dereferences it: an access violation at a tiny address, not a
//! typed stop. Every native-effect draw that reaches the reader-draw entries
//! (`0008DF30`, `0006E830`, `00074A50`, `0001F280`, `00300190`) takes that path.
//!
//! # Contract
//!
//! The reader-draw entry must ask [`native_pass_slots`] instead of `pass_slots` when
//! `startup_config_bind::pass_is_native(image, pass)` holds (integration lines in
//! `target/handoff-r54-p7.md`). A registered [`NativeSlotSource`] returns the slot entries of
//! the pass with `SlotKey::stage` = FXDB stage family (0 vertex, 1 pixel), the ctx slot index
//! the engine binds (`semantic >> 2`) and the user-data dword the entry feeds. No source can be
//! registered yet: the per-stage tables of a native pass need the linker contract above lowered
//! from the FXDB stage metadata, which no package has recovered. Until then the answer is a
//! typed refusal that names the effect and pass.
#![allow(dead_code)]

use anyhow::{Context, Result, bail};
use std::sync::Mutex;

use crate::startup_output::startup_row180_passtables::{self as passtables, PassHandle};
use crate::startup_reader_draws::SlotKey;

/// Stage index of native slot entries: the FXDB family of the linked stage.
pub(crate) const NATIVE_STAGE_VERTEX: u8 = 0;
pub(crate) const NATIVE_STAGE_PIXEL: u8 = 1;

/// `Ok(None)` = not my pass. `Ok(Some(keys))` in the stock consumption order (A, B, C, D, F per stage).
pub(crate) type NativeSlotSource = fn(image: usize, pass: usize) -> Result<Option<Vec<SlotKey>>>;
static SOURCES: Mutex<Vec<NativeSlotSource>> = Mutex::new(Vec::new());

pub(crate) fn register_native_slot_source(source: NativeSlotSource) -> Result<()> {
    let mut all = SOURCES.lock().ok().context("native pass slot source lock poisoned")?;
    if !all.iter().any(|known| *known as usize == source as usize) {
        all.push(source);
    }
    Ok(())
}

/// Ordinal of a passtables pass handle, read only after the owner admitted the address.
pub(crate) fn handle_ordinal(image: usize, pass: usize) -> Option<usize> {
    passtables::native_pass_key(image, pass)?;
    // SAFETY: the passtables owner published this address as a live `PassHandle`.
    Some(unsafe { (pass as *const PassHandle).read().ordinal })
}

/// Slot entries for a native pass bound at `ctx+121D8`. Never walks the handle as a stock pass.
pub(crate) fn native_pass_slots(image: usize, pass: usize) -> Result<Vec<SlotKey>> {
    let sources = SOURCES.lock().ok().context("native pass slot source lock poisoned")?.clone();
    for source in sources {
        if let Some(keys) = source(image, pass)? {
            return Ok(keys);
        }
    }
    match handle_ordinal(image, pass) {
        Some(ordinal) => bail!(
            "native pass handle {pass:#x} (effect pass ordinal {ordinal}) has no linked slot table: the \
             per-stage tables the stock linker builds (08514DC0 -> 08515FC0, stage walk 0850A5D0) are not \
             lowered for native passes"
        ),
        None => bail!(
            "native pass {pass:#x} (row-180 interner identity) has no linked slot table: the stock linker \
             tables (08514DC0 -> 08515FC0) are not lowered for native passes"
        ),
    }
}
