//! CPU annotations for the row 180 ped/weapon name-to-key map.

use crate::startup_guard_log::effect_bridge_result;
use crate::startup_output::startup_full_effect_mount::full_effects;
use crate::startup_effect_db::name_hash;
use anyhow::{Context, Result, bail, ensure};
use std::ffi::CStr;

const TITLE_NAMES: usize = 0x09ee_27b0;
const TITLE_NAMES_BYTES: usize = 0x130;
const REPLACE_KEY: u32 = 0x645d_eb4c;
const SET_FLAG: u32 = 0xa18f_b8b8;
const FLAG: u32 = 0x1000;

fn metadata_key(bytes: &[u8], fallback: u32) -> Result<u32> {
    let count = usize::from(*bytes.get(0xb).context("missing ped annotation count")?);
    if count == 0 {
        return Ok(fallback);
    }

    let offset = bytes
        .get(0x16..0x18)
        .context("missing ped annotation offset")?;
    let start = 8 + usize::from(u16::from_le_bytes(offset.try_into()?));
    ensure!(start >= 0x18, "ped annotations overlap the header");
    let rows = bytes
        .get(start..start + count * 8)
        .context("truncated ped annotation rows")?;
    let (rows, _) = rows.as_chunks::<8>();
    let mut has_flag = false;
    for row in rows {
        let tag = u32::from_le_bytes(row[..4].try_into()?);
        match tag & !3 {
            REPLACE_KEY => return Ok(u32::from_le_bytes(row[4..].try_into()?)),
            SET_FLAG => has_flag = true,
            _ => {}
        }
    }
    Ok(if has_flag { fallback | FLAG } else { fallback })
}

unsafe fn stock_has_effect(image: *const u8, key: u32) -> Result<bool> {
    let count = unsafe { image.add((sv_core::sym!("PedEffectMetadataStockHasEffectImageOperand1") + 0x10000)).cast::<u32>().read_unaligned() };
    if count == 0 {
        return Ok(false);
    }
    let rows = unsafe { image.add((sv_core::sym!("PedEffectMetadataStockHasEffectImageOperand2") + 0x10000)).cast::<*const u8>().read_unaligned() };
    ensure!(
        count.is_power_of_two() && !rows.is_null(),
        "invalid stock FXDB index"
    );
    let mut hash = (key ^ (key >> 16)).wrapping_mul(0x85eb_ca6b);
    hash = (hash ^ (hash >> 13)).wrapping_mul(0xc2b2_ae35);
    let mut index = (hash ^ (hash >> 16)) & (count - 1);
    for _ in 0..count {
        let tag = unsafe { rows.add(index as usize * 8).cast::<u32>().read_unaligned() };
        if tag == 0 || tag == key {
            return Ok(tag == key);
        }
        index = (index + 1) & (count - 1);
    }
    bail!("stock FXDB index has no terminating bucket for ped annotations");
}

/// # Safety
/// The byte-checked constructor hook supplies the pinned mapped PE, its
/// selected static string and qword offset, incoming R15D and FS[-0x40].
/// A zero status (high dword) replays the original required lookup. One carries
/// the actual metadata key in the low dword. Two diagnoses invalid input.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_startup_ped_effect_metadata(
    image: *const u8,
    name: *const std::ffi::c_char,
    offset: usize,
    prior: u32,
    allocator_scope: usize,
) -> u64 {
    effect_bridge_result("row 180 ped effect metadata", || {
        ensure!(
            !image.is_null()
                && !name.is_null()
                && offset < TITLE_NAMES_BYTES
                && offset.is_multiple_of(8),
            "unexpected ped metadata name slot"
        );
        let selected = unsafe {
            image
                .add(TITLE_NAMES + offset)
                .cast::<*const std::ffi::c_char>()
                .read_unaligned()
        };
        ensure!(
            name == selected,
            "ped metadata name disagrees with title table"
        );
        let name = unsafe { CStr::from_ptr(name) }.to_bytes();
        let hash = name_hash(name);
        if unsafe { stock_has_effect(image, hash)? } {
            return Ok(0);
        }
        let Ok(owner) = full_effects() else {
            return Ok(0);
        };
        for catalog in owner.effect_catalogs() {
            if let Some((_, effect)) = catalog.effect_by_hash(hash) {
                ensure!(
                    catalog.bytes()[effect.name.clone()] == *name,
                    "ped effect hash collision"
                );
                let fallback = if allocator_scope == 0 { 0 } else { prior };
                let key = metadata_key(&catalog.bytes()[effect.parameters.clone()], fallback)?;
                return Ok((1 << 32) | u64::from(key));
            }
        }
        Ok(0)
    })
    .unwrap_or(2 << 32)
}
