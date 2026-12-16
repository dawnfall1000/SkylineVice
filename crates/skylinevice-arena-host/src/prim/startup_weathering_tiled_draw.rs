//! Shared tiled Weathering draw primitive: native owner of the C09 half of
//! `DrawIndirectWithArgsObject` (ELF `0006B7D0`). r53-g1.
//!
//! ELF VAs; PE RVA = VA + `0x10000`. Static evidence only (Capstone over the retail
//! ELF, `tools/census/r53_g1_tiled_sites.py`); no title edge of this arm is observed.
//!
//! # Engine contract
//!
//! * `0633D990(ctx=RDI, flags=ESI, edx, ecx)` is called 64 times by `0633B760`
//!   (`0633CCBC..0633D7DD`, ELF-verified: `edx + ecx` is a permutation of 0..63, equal
//!   to `TILED_ORDER` in `startup_weathering_pass.rs`). `ESI & 1` selects the bank
//!   half: the recipe slot is `bin` or `bin + 0x40` (`0633D9A1..9C7`).
//! * It loads `[0B3F4EB8]` (`0633D99A`), binds the interned configuration
//!   `[0B3F4FA0 + slot*8]` through `0197A7F0` (native owner `startup_config_bind`), then
//!   calls `0006B7D0(ctx, [0B3F53B8], bin * 16)` at `0633D9EF`.
//! * `0006B7D0` is a general non-indexed indirect draw. Its front half is the draw
//!   primitive of `0008DF30`/`0006E830`: dirty merge with `09AB6820`
//!   (`0006B812`), callback `ctx+121A0` (`0006B83F`), flush `00129BB0`, work byte
//!   `ctx+12124` (`0006B906`), emit only when `ctx+49068 & E0000000` (`0006B938`),
//!   then clears `ctx+4905C`. So it shares [`super::draw_primitive_with`], which owns
//!   every one of those decisions for the direct draws.
//! * Args object `[0B3F53B8]` is the C09 root. Its native root is registered under
//!   that cell by `startup_row180_ph_g3` with a guest word of 0; any other caller of
//!   `0006B7D0` (e.g. `0369F29F`) passes a different object and replays stock.
//!
//! # What this owner does and refuses
//!
//! Native only when (1) the args object is the C09 cell with a native root, (2) the
//! linked pass `ctx+121D8` is one of the 128 bank passes registered by the weathering
//! gate and its slot is consistent with the byte offset, and (3) the generator owner
//! has published its `RecordedArgs` for this image in the active recording. A missing
//! generator record is a typed stop, never stock (stock would dereference the null
//! guest handle). The pipeline/resource join is the registered
//! `PipelineProvider` for the tiled pass; without one `select_pipeline` stops with the
//! linked pass named.
//!
//! Status protocol (same as the other entries): 0 stock, 1 native, 2 focused stop.
use sv_prim::startup_reader_draws::{NATIVE, PE_SHIFT, STOCK, STOP, CTX_PASS, rd};
use crate::startup_output::startup_row180_weathering3::indirect_args::{self, BINS};
use crate::startup_reader_chokes::Recording;
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::{collections::BTreeMap, sync::Mutex};

/// r54-p9: pipeline provider for the 128 tiled recipes.
#[path = "startup_weathering_tiled_pipeline.rs"]
pub(crate) mod provider;

/// The 0006B7D0 entry (8-byte prologue `55 48 89 E5 41 57 41 56`).
pub(crate) static OP_DRAW_INDIRECT: std::sync::LazyLock<u32> =
    std::sync::LazyLock::new(|| sv_core::sym!("EmitRetailDrawIndirectStateFlush_6B7D0") as u32);
/// C09 args object cell (`mov rsi,[rip+..]` at `0633D9DE`).
pub(crate) static C09_ARGS_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("g_weatheringIndirectArgsObject"));
const COMMAND_BYTES: u32 = 16;
const BANK_SLOTS: usize = 128;

struct Bank {
    by_pass: BTreeMap<usize, u8>,
    by_slot: [usize; BANK_SLOTS],
}

static BANK: Mutex<BTreeMap<usize, Bank>> = Mutex::new(BTreeMap::new());

/// Publish both directions together only after every slot has a distinct linked pass.
pub(crate) fn register_bank(image: usize, passes: &[(usize, u8)]) -> Result<()> {
    ensure!(passes.len() == BANK_SLOTS, "tiled bank needs {BANK_SLOTS} passes, got {}", passes.len());
    let mut bank = Bank { by_pass: BTreeMap::new(), by_slot: [0; BANK_SLOTS] };
    for &(pass, slot) in passes {
        ensure!(pass != 0 && usize::from(slot) < BANK_SLOTS, "invalid tiled bank pass {pass:#x} slot {slot}");
        ensure!(bank.by_slot[usize::from(slot)] == 0, "tiled bank slot {slot} appears twice");
        ensure!(bank.by_pass.insert(pass, slot).is_none(), "tiled bank pass {pass:#x} appears twice");
        bank.by_slot[usize::from(slot)] = pass;
    }
    BANK.lock().ok().context("tiled bank registry poisoned")?.insert(image, bank);
    Ok(())
}

/// One slot-ordered snapshot for MV-06. No registry lock crosses into recording.
pub(crate) fn bank_passes(image: usize) -> Result<[usize; BANK_SLOTS]> {
    let registry = BANK.lock().ok().context("tiled bank registry poisoned")?;
    Ok(registry.get(&image).with_context(|| format!("missing tiled bank for image {image:#x}"))?.by_slot)
}

pub(crate) fn retire_bank(image: usize) -> bool {
    BANK.lock().map(|mut bank| bank.remove(&image).is_some()).unwrap_or(false)
}

fn bank_slot(image: usize, pass: usize) -> Result<Option<u8>> {
    let bank = BANK.lock().ok().context("tiled bank registry poisoned")?;
    Ok(bank.get(&image).and_then(|passes| passes.by_pass.get(&pass)).copied())
}

/// Pure slot/offset consistency: bin = `edx + ecx` (byte offset / 16), slot = bin or
/// bin + 64 depending on `ESI & 1`, which `0006B7D0` never sees; the pass names it.
pub(crate) fn bin_for(slot: u8, byte_offset: u32) -> Result<u32> {
    ensure!(byte_offset % COMMAND_BYTES == 0, "indirect offset {byte_offset:#x} is not a command boundary");
    let bin = byte_offset / COMMAND_BYTES;
    ensure!(bin < BINS, "indirect offset {byte_offset:#x} is outside the {BINS} C09 commands");
    ensure!(
        u32::from(slot) == bin || u32::from(slot) == bin + BINS,
        "tiled bank slot {slot} does not belong to C09 command {bin}"
    );
    Ok(bin)
}

/// `0006B7D0(ctx, args_object, byte_offset)` after the stock prologue check.
pub(crate) unsafe fn entry(image: usize, ctx: usize, args_object: usize, byte_offset: u32) -> Result<u32> {
    ensure!(ctx != 0, "null renderer context");
    // Only the C09 object. Every other caller keeps the stock body.
    let cell = unsafe { rd::<usize>(image + PE_SHIFT + *C09_ARGS_CELL) };
    if args_object != cell {
        return Ok(STOCK);
    }
    if crate::startup_row180_ph_g3::acquire(image, *C09_ARGS_CELL)?.is_none() {
        return Ok(STOCK);
    }
    let pass = unsafe { rd::<usize>(ctx + CTX_PASS) };
    let slot = bank_slot(image, pass)?.with_context(|| {
        format!("0006B7D0 on C09 with linked pass {pass:#x}, which is not one of the 128 tiled bank passes")
    })?;
    let bin = bin_for(slot, byte_offset)?;
    let drew = indirect_args::with_generator(image, |generator| {
        let mut record = |rec: &mut Recording<'_>, draw: &sv_prim::startup_reader_draws::NativeDraw| -> Result<vk::Extent2D> {
            unsafe { generator.record_draw(rec, ctx, draw, bin) }
        };
        unsafe {
            sv_prim::startup_reader_draws::draw_primitive_with(
                image, *OP_DRAW_INDIRECT, ctx, 0, 0, 0, 1, true, false, 0, Some(&mut record),
            )
        }
    })?;
    match drew {
        None => bail!(
            "tiled bin {bin} (slot {slot}): no weathering generator record is published for this recording \
             (generator 0633CA6A/0633C8E8 owner not armed); stock would read the null C09 handle"
        ),
        Some(NATIVE) => Ok(NATIVE),
        Some(STOCK) => bail!("tiled bin {bin} (slot {slot}): native C09 args but every draw input is a stock view"),
        Some(other) => Ok(other),
    }
}

#[cfg(test)]
#[test]
fn draw_entries_are_distinct() {
    assert_ne!(sv_core::sym!("RendererDrawAuto") as u32, *OP_DRAW_INDIRECT);
}

fn stop_message(error: &anyhow::Error) {
    eprintln!("SkylineVice weathering tiled draw 0006B7D0 stop: {error:#}");
}

/// Thunk ABI shared with `skylinevice_reader_draw`: `(image, op, ctx, a, b, c)` with
/// `a` = args object (stock RSI), `b` = byte offset (stock EDX).
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_weathering_tiled_draw(
    image: usize,
    op: u32,
    ctx: usize,
    a: usize,
    b: usize,
    _c: usize,
) -> u32 {
    if op != *OP_DRAW_INDIRECT {
        eprintln!("SkylineVice weathering tiled draw: unknown op {op:#x}");
        return STOP;
    }
    // te3ff (a): inside a native job scope the block policy never replays stock.
    let work = || crate::startup_reader_draws::block_policy(image, || op, ctx, || unsafe { entry(image, ctx, a, b as u32) });
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)) {
        Ok(Ok(status)) => status,
        Ok(Err(error)) => {
            stop_message(&error);
            STOP
        }
        Err(_) => {
            eprintln!("SkylineVice weathering tiled draw 0006B7D0 panicked");
            STOP
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bin_follows_the_byte_offset_and_both_bank_halves() {
        for bin in 0..BINS {
            assert_eq!(bin_for(bin as u8, bin * 16).unwrap(), bin);
            assert_eq!(bin_for((bin + 64) as u8, bin * 16).unwrap(), bin);
            assert!(bin_for((bin + 128) as u8, bin * 16).is_err());
            assert!(bin_for((bin + 192) as u8, bin * 16).is_err());
        }
        assert!(bin_for(1, 0).is_err(), "slot of another bin");
        assert!(bin_for(65, 0).is_err());
        assert!(bin_for(0, 8).is_err(), "not a command boundary");
        assert!(bin_for(0, 64 * 16).is_err(), "past the 64 commands");
    }

    #[test]
    fn bank_registry_requires_all_128_distinct_passes() {
        let image = 0x7000_0000_usize;
        let expected: [usize; BANK_SLOTS] = std::array::from_fn(|s| 0x1000 + 0x10 * s);
        let passes: Vec<_> = (0..BANK_SLOTS).rev().map(|s| (expected[s], s as u8)).collect();
        register_bank(image, &passes).unwrap();
        let snapshot = bank_passes(image).unwrap();
        assert_eq!(snapshot, expected);
        assert_eq!(bank_slot(image, 0x1000 + 0x10 * 70).unwrap(), Some(70));
        assert_eq!(bank_slot(image, 0xdead).unwrap(), None);
        assert!(register_bank(image, &passes[..127]).is_err());
        let mut dup = passes.clone();
        dup[5].0 = dup[4].0;
        assert!(register_bank(image, &dup).is_err());
        for invalid in [passes[4].1, 128, 255] {
            let mut bad = passes.clone();
            bad[5].1 = invalid;
            assert!(register_bank(image, &bad).is_err());
            assert_eq!(bank_passes(image).unwrap(), expected);
        }
        assert!(retire_bank(image));
        assert!(bank_passes(image).is_err());
        assert_eq!(snapshot, expected);
        assert!(!retire_bank(image));
    }
}
