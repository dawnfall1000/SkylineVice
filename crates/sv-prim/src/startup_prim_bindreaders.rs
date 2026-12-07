//! Retirement for the two exact retail publications. Bind admission remains
//! separate: a matching teardown is not proof of a lowered GPU consumer.
use crate::startup_prim_textureview::retire_publication;
use anyhow::{Context, Result, bail};

const SHIFT: usize = 0x10000;
fn hair_shell() -> usize {
    sv_core::sym!("Row180HairExtentBankShell")
}

fn address(image: usize, elf: usize) -> Result<usize> {
    image
        .checked_add(SHIFT)
        .and_then(|n| n.checked_add(elf))
        .context("texture publication address overflow")
}

/// # Safety
/// Only the checked retail inline windows may call this, with the live PE
/// image and stock shell. The engine teardown serializes accesses to the
/// exact writable publication cell. No other owner offset is touched.
pub unsafe extern "sysv64" fn skylinevice_prim_bindreaders_retire(
    image: usize,
    site: u32,
    owner: usize,
) -> u32 {
    let run = || -> Result<()> {
        let cell = if site == sv_core::sym!("PrimBindreadersHair") as u32 {
            if owner != address(image, hair_shell())? {
                return Ok(()); // a distinct stock shell
            }
            hair_shell() + 8
        } else if site == sv_core::sym!("PrimBindreadersNear") as u32 {
            sv_core::sym!("PrimBindreadersNearCell")
        } else {
            bail!("unexpected texture retirement site");
        };
        let word = address(image, cell)? as *mut usize;
        // SAFETY: the corresponding exact publication is writable and quiesced
        // at the stock teardown window, as required by the entry contract.
        retire_publication(image, cell, unsafe { &mut *word })?;
        Ok(())
    };
    match run() {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("SkylineVice primitive texture retirement at {site:#x}: {error:#}");
            2
        }
    }
}
