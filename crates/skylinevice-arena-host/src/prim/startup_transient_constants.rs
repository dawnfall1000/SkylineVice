//! CN-A `00090520`: native C3 publication, with a host-only caller-continuation receipt.
use crate::startup_slot_ref_release::{self as release, Publication, ReceiptOwner};
use anyhow::{Context, Result, ensure};
use sv_frame::recording_scope::{Domain, current_native_recording};
use sv_prim::bind_tables::SlotClass;

const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const STOP: u32 = 2;
const PE_SHIFT: usize = 0x10000;
const RETAIL_TEXT_END: u32 = 0x08F6_92DC;
const MAX_BYTES: u64 = 0xFFF0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Site {
    Graphics,
    Compute,
    Mixed,
    Skipped,
}
const ROUTES: &[(u32, Site)] = include!("transient_constant_routes.in");

fn elf_return(image: usize, pc: usize) -> Option<u32> {
    pc.checked_sub(image.checked_add(PE_SHIFT)?)
        .and_then(|va| u32::try_from(va).ok())
        .filter(|&va| va < RETAIL_TEXT_END)
}

fn site(va: u32) -> Option<Site> {
    ROUTES
        .binary_search_by_key(&va, |row| row.0)
        .ok()
        .map(|i| ROUTES[i].1)
}

fn compute(site: Option<Site>, scope: Option<Domain>) -> bool {
    match site {
        Some(Site::Compute) => true,
        Some(Site::Graphics | Site::Skipped) => false,
        Some(Site::Mixed) | None => scope == Some(Domain::Compute),
    }
}

/// # Safety
/// `src` names `bytes` readable initialized bytes for an admitted nonempty publication.
unsafe fn publish_null(
    image: usize,
    id: u16,
    src: usize,
    bytes: u64,
    va: Option<u32>,
    pc: usize,
) -> Result<()> {
    let caller = current_native_recording();
    let kind = va.and_then(site);
    let key = va.map_or(pc as u64, u64::from);
    if matches!(kind, Some(Site::Skipped)) {
        sv_core::startup_guard_log::observe_once(
            "C3 publication from skipped native job",
            key,
            || format!("00090520 return VA {va:#x?}"),
        );
    }
    if va.is_none() || !compute(kind, caller.map(|scope| scope.domain)) {
        // TODO: when a native graphics draw consumes C3, publish through this same table.
        sv_core::startup_guard_log::observe_once(
            "graphics C3 publication deferred: no native graphics consumer",
            key,
            || format!("00090520 return VA {va:#x?}, PC {pc:#x}, census {kind:?}"),
        );
        if va.is_some() && usize::from(id >> 2) < SlotClass::C3.slots() {
            // No graphics binding or pending word exists. Never clear a slot in another bank.
            release::record(release::receipt(
                ReceiptOwner::NoBinding,
                Domain::Graphics,
                SlotClass::C3,
                id,
                Publication::Cleared,
                caller,
                va,
            )?);
        }
        return Ok(());
    }
    let caller = caller.context("compute C3 producer has no scoped bind owner")?;
    ensure!(
        caller.domain != Domain::Graphics,
        "compute C3 producer entered in a graphics scope"
    );
    if kind.is_none() {
        sv_core::startup_guard_log::observe_once(
            "unknown C3 site using explicit compute scope",
            key,
            || format!("00090520 return VA {va:#x?}"),
        );
    }
    ensure!(
        bytes <= MAX_BYTES && (bytes == 0 || src != 0),
        "invalid C3 source {src:#x} / length {bytes:#x}"
    );
    let payload = if bytes == 0 {
        &[]
    } else {
        // SAFETY: from the guest call contract; used synchronously.
        unsafe { std::slice::from_raw_parts(src as *const u8, bytes as usize) }
    };
    let (owner, generation) =
        crate::startup_compute_item::publish_recording_c3(image, id, payload, |frame, padded| {
            use ash::vk::BufferUsageFlags;
            let slice = crate::renderer_resources::frame_upload_slice(
                image,
                padded,
                BufferUsageFlags::UNIFORM_BUFFER | BufferUsageFlags::STORAGE_BUFFER,
            )?;
            crate::startup_output::retain_c3_upload(frame, slice.lease.clone())?;
            Ok(slice)
        })?;
    let publication = if generation.is_some() {
        Publication::Published { generation }
    } else {
        Publication::Cleared
    };
    // The Rust compute child is gone; bind_frame updated the guest caller's scope as well.
    release::record(release::receipt(
        owner,
        Domain::Compute,
        SlotClass::C3,
        id,
        publication,
        current_native_recording(),
        va,
    )?);
    Ok(())
}

/// 0 replays genuine legacy stock, 1 returns "no legacy ref", 2 refuses by UD2.
/// # Safety
/// Only the byte-checked entry thunk may call this, with the original arguments and return PC.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_transient_constant(
    image: usize,
    ctx: usize,
    id: u32,
    src: usize,
    bytes: u64,
    return_address: usize,
) -> u32 {
    if ctx != 0 {
        return STOCK;
    }
    let va = elf_return(image, return_address);
    match std::panic::catch_unwind(|| unsafe {
        publish_null(image, id as u16, src, bytes, va, return_address)
    }) {
        Ok(Ok(())) => NATIVE,
        Ok(Err(error)) => {
            sv_core::startup_guard_log::observe_once(
                "compute C3 publication refused",
                va.map_or(return_address as u64, u64::from),
                || {
                    format!(
                        "00090520 return VA {va:#x?}, PC {return_address:#x}, semantic {:#x}: {error:#}",
                        id as u16
                    )
                },
            );
            STOP
        }
        Err(_) => {
            eprintln!(
                "SkylineVice C3: 00090520 publication panicked, return VA {va:#x?}, PC {return_address:#x}"
            );
            STOP
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_caller_and_semantic_can_have_opposite_routes() {
        assert_eq!(site(0x000F_2397), Some(Site::Graphics));
        assert_eq!(site(0x000F_35F3), Some(Site::Compute));
        let mixed = site(0x002E_C631);
        assert_eq!(mixed, Some(Site::Mixed));
        assert!(!compute(mixed, None));
        assert!(compute(mixed, Some(Domain::Compute)));
        assert!(!compute(mixed, Some(Domain::Graphics)));
        assert!(!compute(None, Some(Domain::Unspecified)));
        assert!(compute(None, Some(Domain::Compute)));
        assert!(!compute(Some(Site::Skipped), Some(Domain::Compute)));
    }

    #[test]
    fn deferred_graphics_records_clear_without_reading_source_or_binding_compute() {
        let image = 0x4000_0000;
        let va = 0x0092_11CD;
        let pc = image + PE_SHIFT + va as usize;
        let id = (5 << 2) | 2;
        assert_eq!(site(va), Some(Site::Graphics));
        assert_eq!(
            unsafe { skylinevice_publish_transient_constant(image, 0, id, 1, 16, pc) },
            NATIVE
        );
        assert_eq!(
            unsafe { skylinevice_publish_transient_constant(image, 1, id, 1, 16, pc) },
            STOCK
        );
        let receipts = release::pending_receipts();
        assert_eq!(receipts.len(), 1);
        assert_eq!(
            (
                receipts[0].owner,
                receipts[0].publication,
                receipts[0].publisher_return
            ),
            (ReceiptOwner::NoBinding, Publication::Cleared, Some(va))
        );
        assert_eq!(
            release::continue_after_publication(va, SlotClass::C3, 5, 0),
            release::CONTINUE
        );
        assert!(release::pending_receipts().is_empty());
        assert_eq!(elf_return(image, image), None);
        assert_eq!(
            elf_return(image, image + PE_SHIFT + RETAIL_TEXT_END as usize),
            None
        );
    }

    #[test]
    fn unscoped_positive_compute_never_replays_stock() {
        let image = 0x4000_0000;
        let pc = image + PE_SHIFT + 0x000F_35F3;
        // Even a zero-length compute clear needs a bind owner.
        assert_eq!(
            unsafe { skylinevice_publish_transient_constant(image, 0, 4, 0, 0, pc) },
            STOP
        );
        assert!(release::pending_receipts().is_empty());
    }
}
