//! Renderer context interface (`E3CF390[ctx+12110]` wrapper; r54-p7 static map). ELF VAs; PE RVA =
//! VA + 0x10000. Byte-checked by `tools/census/r54_p7_water_checks.py`; nothing observed live.
//!
//! # The primitive
//!
//! Title code that dispatches compute (or pushes SH user data) outside the draw entries goes through
//! a per-context wrapper object selected as `[0E3CF390 + 8*[ctx+12110]]` (`0284638B`); `[wrapper+8]`
//! is the renderer context. Two vtables (RELA):
//!
//! | slot | graphics `0A3DC2C8` | compute `0A3DC5E8` | effect | console half |
//! |---|---|---|---|---|
//! | `+0x68` | `002266F0` | `002266F0` | `ctx+0x10 = stage`; compares `[stage+D0/D8/E0/E8]` with the old stage, ORs `0x1011/0x2022/0x4044/0x8088 (+0x20000)` into `ctx+0x20` | none (CPU), but reads stock stage fields |
//! | `+0x90` | `0195D440` | `0195D300` | 4 user dwords at `[stage+0xF6]`: releases legacy refs at `ctx+1E288`/`+1E6E8`, shadow `ctx+1E248`/`+1E6A8`, min/max trackers `+1E2C8`/`+1E728` | `08F68F60` (SH register range) with `[[stage+0x108]+8] + [stage+0xF6] + [[stage+0x108]+6]` |
//! | `+0x98` | `00226C20` | `00226C20` | `ctx+39C0[sem>>2] = view`, dirty `0x10 << (sem&3)` | none (CPU) |
//! | `+0x168` | `00226E30` | `002272E0` | dispatch `(x, y, z)`: `ctx+12124 = 1`, pending callback (`ctx+121A0`), flush `00B76890` (walks the stage's stock resource tables), dispatch packet `08F68F30` when `[ctx+1E240] & 1` | flush + dispatch packet |
//! | `+0x1B0` | `0023F290` | `0025A160` | prepares the output alias (`0284668A`) | not mapped here |
//!
//! Callers on the menu path: `0195D110` WMG orthographic (`0195CDA8` `+0x90`), `02846300` water
//! readback resolve (`+0xB8`, `+0x188`/`+0x190`, `+0x1B0`, `+0x148`/`+0x140`, `+0x98`, `+0x118`,
//! `+0x68` with ShallowWaterSim v14 = CS 1409 from `+C60` at `02846875`, `+0x168 (1,1,1)` at
//! `02846894`), and the `ptx_prerender` readers (`029A26B0`, through `00226E30 -> 00B76890`).
//!
//! # Hazard on native effects
//!
//! `ShallowWaterSim` is published by the native registry without stubbed compute stages, so the
//! `+C60` entry the title passes to `+0x68` is a Rust `StageReadiness` address. `+0x90` then reads a
//! Rust byte as the user-data start and a Rust word as the SH record pointer, and `+0x168`'s flush
//! walks Rust memory as stock resource tables. Neither is a typed stop.
//!
//! # Cut (not installed; see `target/handoff-r54-p7.md`)
//!
//! One native owner keyed by `[wrapper+8]` = ctx for the slots `+0x68`, `+0x90`, `+0x168` when the
//! stage is a native entry ([`native_stage`]): keep the CPU shadow writes of `+0x68`/`+0x90`/`+0x98`,
//! skip `08F68F60` / `00B76890` / `08F68F30`, and record the dispatch on the native compute recorder
//! with the CS lowered by sv-shader (CS 1409 lowers, `1x1x1`), its descriptors joined through
//! `startup_native_pass_slots` (compute stage) and the 4 user dwords from the `+0x90` shadow. Until
//! the recorder exists, [`skylinevice_ctx_interface_stage`] is the focused trap an installer at
//! `002266F0` (prologue `48 8B 47 08 48 8B 48 10`, both vtables) calls first.
#![allow(dead_code)]

use crate::startup_output::startup_row180_passtables::native_compute_stage;
use crate::startup_effect_readiness::StageId;

pub(crate) const WRAPPERS: usize = 0x0E3C_F390;
pub(crate) const VTABLE_GRAPHICS: usize = 0x0A3D_C2C8;
pub(crate) const VTABLE_COMPUTE: usize = 0x0A3D_C5E8;
pub(crate) const SLOT_SET_STAGE: usize = 0x68;
pub(crate) const SLOT_USER_DATA: usize = 0x90;
pub(crate) const SLOT_BIND_VIEW: usize = 0x98;
pub(crate) const SLOT_DISPATCH: usize = 0x168;
pub(crate) const SET_STAGE: usize = 0x0022_66F0;
pub(crate) const USER_DATA: [usize; 2] = [0x0195_D440, 0x0195_D300];
pub(crate) const DISPATCH: [usize; 2] = [0x0022_6E30, 0x0022_72E0];

pub(crate) const STOCK: u32 = 0;
pub(crate) const STOP: u32 = 2;

/// Native identity of a stage pointer handed to `+0x68` (registry name and FXDB stage). Zeroed
/// stage shells of stubbed effects (terrain) are excluded: their stock-shaped `+0xD0..0xF3` reads
/// are the shells' purpose, and their consumers are native cuts elsewhere (r51-s7).
pub(crate) fn native_stage(image: usize, stage: usize) -> Option<(&'static str, StageId)> {
    native_compute_stage(image, stage).and_then(|(name, _, id, shell)| (!shell).then_some((name, id)))
}

/// Focused trap for `002266F0` (`+0x68`, both vtables): 0 = stock stage or stage shell (replay
/// the prologue), 2 = a Rust `StageReadiness` `+C60` entry, which the interface bodies would read
/// as a stock stage object.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_ctx_interface_stage(image: usize, wrapper: usize, stage: usize, ret: usize) -> u32 {
    match std::panic::catch_unwind(|| native_stage(image, stage)) {
        Ok(None) => STOCK,
        Ok(Some((name, id))) => {
            let caller = ret.checked_sub(image + 0x10000).unwrap_or(0);
            eprintln!(
                "SkylineVice ctx interface stop: +0x68 set stage {stage:#x} = native {name} stage {}-{} \
                 (wrapper {wrapper:#x}, return ELF {caller:#010x}); the +0x90/+0x168 bodies read stock \
                 stage fields [+0xF6]/[+0x108]/resource tables and the native compute recorder is not \
                 installed (target/handoff-r54-p7.md)",
                id.family, id.ordinal
            );
            STOP
        }
        Err(_) => STOP,
    }
}
