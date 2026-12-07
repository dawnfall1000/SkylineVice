//! Ambient tile-list and indirect-args storage at the shared 025D5B20 cut.
//! Keep the stock root and raw-alias records; only Vulkan owns their GPU storage.
use super::*;
use crate::startup_prim_rawview as raw;
use sv_core::startup_title_memory::read_title_memory;

fn read<const N: usize>(address: usize) -> Result<[u8; N]> {
    let mut bytes = [0; N];
    read_title_memory(address as *const u8, &mut bytes)?;
    Ok(bytes)
}

fn word(address: usize) -> Result<usize> {
    Ok(usize::from_le_bytes(read(address)?))
}

pub(super) fn store(image: usize, frame: usize, shell: usize) -> Result<Option<u32>> {
    let return_pc = word(frame + 8)?;
    let (root_elf, indirect) = match return_pc.checked_sub(image + SHIFT) {
        Some(ret) if ret == sv_core::sym!("PrimAmbientShellDirectRootReturn") => (DIRECT_ROOT, false),
        Some(ret) if ret == sv_core::sym!("PrimAmbientShellDirectArgsRootReturn") => (DIRECT_ARGS_ROOT, true),
        _ => return Ok(None),
    };
    // Both calls (including 062F4476's tail entry) are the no-seed branch.
    // Do not change the generic borrowed-storage or product-zero paths.
    if word(frame - 0x50)? != 0 {
        return Ok(Some(STOCK));
    }
    let header = read::<0x40>(shell)?;
    let u16_at = |i| u16::from_le_bytes(header[i..i + 2].try_into().unwrap());
    let ptr_at = |i| usize::from_le_bytes(header[i..i + 8].try_into().unwrap());
    let count = u32::from_le_bytes(header[8..12].try_into().unwrap());
    if count == 0 {
        return Ok(Some(STOCK));
    }
    let geometry = if indirect {
        ARGS_GEOMETRY
    } else {
        Geometry {
            count,
            stride: 4,
            flags: 0x88,
            kind: 1,
            mode: 0,
            selector: 0x2a,
        }
    };
    let inline = if indirect { 0 } else { shell + 0x40 };
    ensure!(
        ptr_at(0) == image + SHIFT + sv_core::sym!("RetailTypedGridRootVtable")
            && ptr_at(0x18) == 0
            && ptr_at(0x28) == inline
            && ptr_at(0x30) == 0
            && count == geometry.count
            && u16_at(0xc) & 0xfff == 4
            && u16_at(0xe) == geometry.flags
            && u16_at(0x10) == (u16::from(geometry.selector) << 7) | 1,
        "unexpected ambient grid shell at return {return_pc:#x}"
    );
    if inline != 0 {
        ensure!(
            word(inline + 8)? == 0 && word(inline + 0x18)? == 0,
            "ambient embedded view is already published"
        );
    }
    let cell = Cell {
        image,
        elf: root_elf,
    };
    raw::register_root_resolver(resolve)?;
    let created = with_startup_device(|instance, physical, device| {
        let mut bank = BANK
            .lock()
            .map_err(|_| anyhow::anyhow!("grid owner lock poisoned"))?;
        ensure!(
            !bank.shells.contains_key(&(image, shell)),
            "ambient shell is already live"
        );
        let id = unsafe {
            bank.create_with_indirect(cell, geometry, None, instance, physical, device, indirect)?
        };
        bank.shells.insert((image, shell), id);
        if inline != 0 {
            // Preserve the stock CPU relationship, not its AGC slot. The ambient
            // compute arm binds Bank's inline range rather than encoding it here.
            unsafe { ((inline + 8) as *mut usize).write_unaligned(shell) };
        }
        Ok(())
    });
    match created {
        Ok(()) => Ok(Some(NATIVE)), // existing thunk: 025D5AFA, then return RBX
        Err(e)
            if matches!(
                e.downcast_ref::<vk::Result>(),
                Some(
                    &vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                        | &vk::Result::ERROR_OUT_OF_HOST_MEMORY
                        | &vk::Result::ERROR_TOO_MANY_OBJECTS
                )
            ) =>
        {
            Ok(Some(3))
        } // existing thunk: 025D5BB0 frees the uncommitted shell, returns null
        Err(e) => Err(e),
    }
}

fn resolve(image: usize, shell: usize) -> Option<raw::RootBacking> {
    let bank = BANK.lock().ok()?;
    let id = *bank.shells.get(&(image, shell))?;
    let root = bank.roots.get(&id.cell).filter(|r| r.id == id)?;
    Some(raw::RootBacking {
        buffer: root.backing.buffer.handle(),
        base: 0,
        size: root.backing.geometry.byte_len().ok()?,
        generation: id.generation,
        lease: root.backing.clone(),
    })
}

/// Resolve the exact stock publication; no binding is made from the cell alone.
/// Drop the Bank lock before `raw::acquire`, which calls our resolver again.
pub(super) fn binding(image: usize, indirect: bool, inline: bool) -> Result<Option<Binding>> {
    let (root_elf, alias_elf) = if indirect {
        (DIRECT_ARGS_ROOT, DIRECT_ARGS_ALIAS)
    } else {
        (DIRECT_ROOT, DIRECT_ALIAS)
    };
    let (shell, mut result) = {
        let bank = BANK
            .lock()
            .map_err(|_| anyhow::anyhow!("grid owner lock poisoned"))?;
        let Some((&(_, shell), &id)) = bank.shells.iter().find(|(_, id)| {
            id.cell
                == (Cell {
                    image,
                    elf: root_elf,
                })
        }) else {
            return Ok(None);
        };
        (
            shell,
            bank.lookup(id)
                .context("ambient root generation vanished")?,
        )
    };
    ensure!(
        word(image + SHIFT + root_elf as usize)? == shell,
        "ambient root publication changed"
    );
    if !inline {
        let record = word(image + SHIFT + alias_elf as usize)?;
        let view = raw::acquire(image, record)?.context("ambient native alias is not published")?;
        ensure!(
            view.root == shell
                && view.backing_generation == result.root.generation
                && view.buffer == result.backing.buffer.handle()
                && view.offset == 0
                && view.shader_offset == 0
                && view.range == result.range.bytes,
            "ambient alias is not the full root generation"
        );
        result.range.kind = ViewKind::Raw;
        result.publication = Identity {
            cell: Cell {
                image,
                elf: alias_elf,
            },
            generation: view.generation,
        };
    }
    Ok(Some(result))
}

pub fn retire(image: usize, shell: usize) {
    let removed = {
        let mut bank = BANK.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(id) = bank.shells.remove(&(image, shell)) {
            // Real aliases belong to the stock raw-view owner, not Bank.aliases.
            bank.roots.remove(&id.cell)
        } else {
            None
        }
    };
    if removed.is_some() {
        raw::forget_root(image, shell);
    }
}
