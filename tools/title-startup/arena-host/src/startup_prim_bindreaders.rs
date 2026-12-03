//! Retirement for the two exact retail publications. Bind admission remains
//! separate: a matching teardown is not proof of a lowered GPU consumer.
pub(crate) use crate::startup_row181_terrain_consumers::binding as terrain_binding;
use crate::startup_prim_textureview::retire_publication;
use anyhow::{Context, Result, bail};

const SHIFT: usize = 0x10000;
const HAIR_SHELL: usize = 0x0BEFFFE8;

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
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_bindreaders_retire(
    image: usize,
    site: u32,
    owner: usize,
) -> u32 {
    let run = || -> Result<()> {
        let cell = match site {
            0x0647E4A7 if owner == address(image, HAIR_SHELL)? => HAIR_SHELL + 8,
            0x0647E4A7 => return Ok(()), // a distinct stock shell
            0x062E1064 => 0x0BF68E80,
            _ => bail!("unexpected texture retirement site"),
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
