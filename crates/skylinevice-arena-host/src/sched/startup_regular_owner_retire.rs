//! Retirement of the regular callback's temporary color/depth owners.
//!
//! Stock evidence (static, ELF VA; PE RVA = VA + 0x10000):
//! * `05307AC0` (`HandoffToRetailRegularRenderer`, run once from the init function
//!   `0449C360` at `0449C3D8`) wraps each factory result in a 0x28-byte owner shell
//!   whose vtable is `0A0E9C80` and whose `+8` holds the factory result, then
//!   publishes it with `xchg` into `0AFAEDF8` (color, `05307BC2`) and `0AFAEE10`
//!   (depth, `05307F0A`). On the native path the factory result is the title token
//!   published by `skylinevice_prepare_regular_target`, the address of the native
//!   `RegularTarget`'s view handle, not a title view record.
//! * The regular callback's handoff drain (`0113C8E5` state 1 -> 2, requested by the
//!   row 252 job `0472CCC0 -> 05309A00`) swaps both cells with zero at `0113D58D` /
//!   `0113D594` and releases each owner: `mov [owner+0x20], 0x80000000` then
//!   `call 039CED00` (`0113D5CF` color, `0113D5F1` depth), then a sized delete of the
//!   0x28 shell (`3A4CA0`, `0113D5D4` / `0113D5FB`).
//! * `039CED00` stores the base vtable, forwards `[owner+8]` to `039CED50` and that
//!   routine executes `lock xadd word [view+0x10], 0xFFFF` at `039CED5A` and, when the
//!   count reaches zero, dereferences `[view+8]` and calls the console release helpers
//!   (`03DE51A0`, `08516F70`, `08516EF0`). It is a retain-count operation on the original
//!   title view layout. Run on a native token it would decrement 16 bits inside Rust
//!   memory and follow garbage pointers.
//!
//! The cut therefore keeps the stock owner shell (CPU memory, freed by the stock
//! sized delete) and replaces only its console half: the native target the token
//! names is released from the regular-target registry, which is the title's
//! reference. Recording passes and the submitted frame hold their own leases, so
//! the Vulkan image stays alive until its last use retires. An owner whose `+8` is
//! not a native regular token replays the stock destructor unchanged.

use anyhow::{Result, ensure};

use crate::startup_scene_registry::REGULAR_TARGETS;

/// `0A0E9C80`: vtable of the 0x28-byte owner shell (written at `05307BA1`).
static OWNER_VTABLE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RegularOwnerRetireOwnerVtable"));
/// The stock release stamp written immediately before `039CED00`.
const RELEASE_STAMP: u32 = 0x8000_0000;
const PE: usize = 0x1_0000;

const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const REFUSE: u32 = 2;

/// Releases the native target behind a regular owner shell's token.
///
/// Returns `Ok(true)` when the owner's `+8` was a live native regular token, which
/// is then removed from the registry; `Ok(false)` for an owner this module does not
/// own. A shell that carries the native vtable and release stamp but a token that
/// matches no registry entry is not claimed either.
///
/// # Safety
/// `image` is the live mapped title (PE base) and `owner` is the readable stock
/// owner shell at the drain site.
unsafe fn retire_regular_owner(image: *const u8, owner: usize) -> Result<bool> {
    ensure!(!image.is_null() && owner != 0, "missing title image or regular owner");
    let word = |offset: usize| unsafe { (owner as *const u8).add(offset).cast::<usize>().read_unaligned() };
    if word(0) != image.addr() + PE + (*OWNER_VTABLE) {
        return Ok(false);
    }
    let stamp = unsafe { (owner as *const u8).add(0x20).cast::<u32>().read_unaligned() };
    ensure!(
        stamp == RELEASE_STAMP,
        "regular owner {owner:#x} reached the drain without the stock release stamp ({stamp:#x})"
    );
    let token = word(8);
    if token == 0 {
        return Ok(false);
    }
    let mut targets = REGULAR_TARGETS
        .lock()
        .map_err(|_| anyhow::anyhow!("regular attachment lock poisoned"))?;
    let hit = targets.iter().position(|slot| {
        slot.as_ref()
            .is_some_and(|target| target.binding().title == token)
    });
    let Some(index) = hit else {
        return Ok(false);
    };
    let released = targets[index].take();
    drop(targets);
    let record = released.as_ref().is_some_and(|target| target.is_engine_record());
    // Dropping the registry reference only: recordings and submitted frames that
    // still use the image hold their own clones.
    drop(released);
    eprintln!(
        "SkylineVice released regular {} target {token:#x} at the transient handoff drain{}",
        if index == 0 { "color" } else { "depth" },
        if record { " (engine record: stock 039CED00 releases it)" } else { "" }
    );
    // r78: an engine view record (stock 0386A690 over texfamily backings) keeps its
    // stock retain count; the stock destructor runs and the texfamily owners serve
    // its release. Only a native token skips the destructor.
    Ok(!record)
}

/// # Safety
/// Called from the byte-checked drain sites `0113D5CF` and `0113D5F1` with the
/// stock owner shell in `RDI`. Returns 0 to replay `039CED00`, 1 when the native
/// target was released and the stock destructor must be skipped, 2 to trap.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_regular_owner(image: *const u8, owner: usize) -> u32 {
    match unsafe { retire_regular_owner(image, owner) } {
        Ok(true) => NATIVE,
        Ok(false) => STOCK,
        Err(error) => {
            eprintln!("SkylineVice regular owner retirement refused: {error:#}");
            REFUSE
        }
    }
}
