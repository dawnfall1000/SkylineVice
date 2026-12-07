//! CPU preset registration inside the stock mounted SPS1 row loop.
//!
//! Retail still reads the stream, owns the 0x48-byte preset shell, applies the
//! row override, and inserts the path and effect mask into its CPU maps.
//! The retained effect for a native row lives here alongside that shell.

use crate::startup_guard_log::effect_bridge_result;
use crate::startup_preset_effect::{ResolvedPresetEffect, resolve_preset_effect};
use anyhow::{Context, Result, ensure};
use std::collections::{BTreeMap, btree_map::Entry};
use std::ffi::{CStr, c_char};
use std::ptr;
use std::sync::Mutex;
use std::sync::atomic::AtomicU32;

const EFFECT_OFFSET: usize = 0x38;
const CATEGORY_OFFSET: usize = 0x40;
const FEATURE_OFFSET: usize = 0x41;
const MASK_OFFSET: usize = 0x42;
const EFFECT_NAME_CAPACITY: u32 = 0x40;

// ELF 0x0654E943 publishes the stock path association, including replacements
// on duplicate keys. The shell can be retired when stock clears that table.
static PRESET_EFFECTS: Mutex<BTreeMap<usize, ResolvedPresetEffect>> = Mutex::new(BTreeMap::new());

/// ELF 0x0654E6F2. Return 1 to proceed to the stock stream override, 0 to
/// perform the original stock lookup, and 2 for an invalid native input.
///
/// # Safety
/// The pointers must refer to the current initialized stock shell and the
/// stock parser's effect-name buffer, readable through its loaded length.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_startup_preset_row(
    shell: *mut u8,
    effect_name: *const u8,
    name_len: u32,
) -> u32 {
    let status = effect_bridge_result("startup preset row", || -> Result<u32> {
        ensure!(!shell.is_null(), "missing stock preset allocation");
        ensure!(
            !effect_name.is_null() && (1..=EFFECT_NAME_CAPACITY).contains(&name_len),
            "invalid mounted preset effect-name length {name_len}"
        );
        let name = CStr::from_bytes_with_nul(unsafe {
            std::slice::from_raw_parts(effect_name, name_len as usize)
        })
        .context("invalid mounted preset effect name")?;
        let Some(effect) = resolve_preset_effect(name.to_bytes())? else {
            return Ok(0);
        };
        let mut effects = PRESET_EFFECTS
            .lock()
            .ok()
            .context("preset owner lock poisoned")?;
        let Entry::Vacant(slot) = effects.entry(shell.addr()) else {
            anyhow::bail!("preset shell address was already registered");
        };
        let defaults = &effect.defaults;
        // The original allocation initializes +0x38 to zero. A native row
        // keeps that value and resolves its effect through this typed owner.
        unsafe {
            ensure!(
                shell.add(EFFECT_OFFSET).cast::<usize>().read_unaligned() == 0,
                "preset shell already holds a stock effect"
            );
            shell.add(CATEGORY_OFFSET).write(defaults.byte_40);
            shell.add(FEATURE_OFFSET).write(defaults.byte_41);
            shell
                .add(MASK_OFFSET)
                .cast::<u16>()
                .write_unaligned(defaults.mask_42);
        }
        slot.insert(effect);
        Ok(1)
    })
    .unwrap_or(2);
    // Capture the disposition (the pre-detour CDB probe can only see inputs).
    // Separate budgets keep the first fallback and refusal after early hits.
    static NATIVE: AtomicU32 = AtomicU32::new(0);
    static STOCK: AtomicU32 = AtomicU32::new(0);
    static REJECTED: AtomicU32 = AtomicU32::new(0);
    let counter = match status {
        1 => &NATIVE,
        0 => &STOCK,
        _ => &REJECTED,
    };
    if let Some(hit) = crate::startup_witness_trace::sample(counter, 8) {
        let tid = crate::startup_witness_trace::tid();
        crate::startup_witness_trace::emit(
            "g6",
            sv_core::sym!("ResolveRetailMountedPresetRowEffect") as u32,
            "sps1_preset_result",
            format_args!(
                "tid={tid:x} hit={hit:x} row={:016x} name_len={name_len} status={status}",
                shell.addr()
            ),
        );
    }
    status
}

/// ELF 0x0654E947. Provide the original canonical effect name to the stock
/// mask union after its preset-map insertion. The stock job consumes this name
/// synchronously. Stock-only rows use their own +0x38 name load.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_startup_preset_name(shell: *const u8) -> *const c_char {
    effect_bridge_result("startup preset effect name", || -> Result<*const c_char> {
        let effects = PRESET_EFFECTS
            .lock()
            .ok()
            .context("preset owner lock poisoned")?;
        Ok(effects
            .get(&shell.addr())
            .map_or(ptr::null(), |effect| effect.effect_c_name().as_ptr()))
    })
    .unwrap_or(ptr::null())
}

/// ELF 0x084E4DB3. Retire the native associations before the stock walk frees
/// its preset shells, after preset consumers have shut down.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_startup_presets_clear() -> bool {
    effect_bridge_result("startup presets cleanup", || -> Result<()> {
        PRESET_EFFECTS
            .lock()
            .ok()
            .context("preset owner lock poisoned")?
            .clear();
        Ok(())
    })
    .is_some()
}
