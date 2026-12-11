//! CN-A `00090520`: native C3 publication, with a host-only caller-continuation receipt.
use crate::startup_slot_ref_release::{self as release, Publication, ReceiptOwner};
use anyhow::{Context, Result, ensure};
use sv_frame::{FrameGeneration, recording_scope::{Domain, current_native_recording}};
use sv_prim::bind_tables::SlotClass;
use sv_prim::startup_reader_draws::{self as draws, BufferSlice, SlotKey, SlotView, Table};


const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const STOP: u32 = 2;
const PE_SHIFT: usize = 0x10000;
const RETAIL_TEXT_END: u32 = 0x08F6_92DC;
const RECORD_BASE: usize = 0x73C0;
const RECORD_STRIDE: usize = 0x40;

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

fn resolve_slot(_image: usize, ctx: usize, key: SlotKey, word: usize) -> Option<SlotView> {
    if ctx == 0 || key.table != Table::F || usize::from(key.slot) >= SlotClass::C3.slots()
        || word != ctx.checked_add(RECORD_BASE + RECORD_STRIDE * usize::from(key.slot))?
    {
        return None;
    }
    // The title slot adapter presents a live context. Exact cell identity above distinguishes
    // this inline record from other F-slot owners. Read only the original fields, not descriptors.
    let (ptr, vec4) = unsafe {
        ((word as *const u8).add(0x18).cast::<usize>().read_unaligned(),
         (word as *const u8).add(0x08).cast::<u32>().read_unaligned())
    };
    let len = (vec4 as usize).checked_mul(16)?;
    Some(SlotView::Cpu { ptr, len })
}

pub(crate) fn register_slot_resolver() -> Result<()> {
    draws::register_slot_resolver(resolve_slot)
}

fn route(scope: Domain) -> Domain {
    // An explicit branch domain narrows a mixed outer body. Unspecified has one native sink
    // (compute) even for a mixed/skipped site; the graphics continuation remains deferred.
    match scope {
        Domain::Graphics => Domain::Graphics,
        Domain::Compute | Domain::Unspecified => Domain::Compute,
    }
}

/// # Safety
/// `src` names `bytes` readable initialized bytes for an admitted nonempty publication.
unsafe fn publish_null(
    image: usize,
    id: u16,
    src: usize,
    bytes: u64,
    va: u32,
    upload: impl FnOnce(FrameGeneration, &[u8]) -> Result<BufferSlice>,
) -> Result<()> {
    let caller = current_native_recording().context("C3 publication has no native recording scope")?;
    ensure!(caller.image == image, "C3 publisher image differs from the native recording scope");
    ensure!(usize::from(id >> 2) < SlotClass::C3.slots(), "C3 semantic {id:#x} is outside class 3");
    let kind = site(va);
    let key = u64::from(va);
    match kind {
        Some(Site::Skipped) => sv_core::startup_guard_log::observe_once(
            "C3 publication from skipped native job", key, || format!("00090520 return VA {va:08X}; scope {:?}", caller.domain)),
        None => sv_core::startup_guard_log::observe_once(
            "unknown C3 site using current scope", key, || format!("00090520 return VA {va:08X}; scope {:?}", caller.domain)),
        Some(_) => (),
    }
    if matches!((kind, caller.domain),
        (Some(Site::Graphics), Domain::Compute) | (Some(Site::Compute), Domain::Graphics))
    {
        sv_core::startup_guard_log::observe_once("C3 scope/census disagreement", key,
            || format!("00090520 return VA {va:08X}: scope {:?}, census {kind:?}", caller.domain));
    }
    ensure!(kind.is_some() || caller.domain != Domain::Unspecified,
        "C3 publisher return VA {va:08X} is not in the census and its scope has no explicit domain");
    let dest = route(caller.domain);
    if dest == Domain::Graphics || kind == Some(Site::Mixed) || caller.domain == Domain::Unspecified {
        sv_core::startup_guard_log::observe_once(
            "graphics C3 publication deferred: no native graphics consumer", key,
            || format!("00090520 return VA {va:08X}, census {kind:?}"));
    }
    if dest == Domain::Graphics {
        // No graphics binding or pending word exists. Never clear a slot in another bank.
        release::record(release::receipt(ReceiptOwner::NoBinding, Domain::Graphics, SlotClass::C3,
            id, Publication::Cleared, Some(caller), Some(va))?);
        return Ok(());
    }
    let bytes = u32::try_from(bytes).context("C3 byte count exceeds native slice range")? as usize;
    ensure!(bytes == 0 || src != 0, "null C3 source for {bytes} bytes");
    let payload = if bytes == 0 { &[] } else {
        // SAFETY: from the guest call contract; used synchronously.
        unsafe { std::slice::from_raw_parts(src as *const u8, bytes) }
    };
    let (owner, generation) = crate::startup_compute_item::publish_recording_c3(image, va, id, payload, upload)?;
    let publication = if generation.is_some() { Publication::Published { generation } } else { Publication::Cleared };
    release::record(release::receipt(owner, Domain::Compute, SlotClass::C3, id, publication,
        current_native_recording(), Some(va))?);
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
    let va = elf_return(image, return_address);
    if ctx != 0 && va.is_some() {
        return STOCK;
    }
    match std::panic::catch_unwind(|| unsafe {
        let va = va.context("C3_ABI_RETURN_PC_OUTSIDE_TITLE_TEXT")?;
        publish_null(image, id as u16, src, bytes, va, crate::startup_output::upload_c3)
    }) {
        Ok(Ok(())) => NATIVE,
        Ok(Err(error)) => {
            sv_core::startup_guard_log::observe_once(
                "C3 publication refused",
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
#[path = "startup_transient_constants_tests.rs"]
mod tests;
