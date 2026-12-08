//! The 64³ ACES output owned by ELF 0x0BF0E628.

use sv_core::startup_guard_log::effect_bridge_result;
use crate::startup_postfx_lut_resources::{LutVolume, LutVolumeSpec, create_lut_volume};
use anyhow::ensure;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

const OWNER_RVA: usize = 0x0bf1_e628;
const SAMPLED: u32 = 1;
const WRITABLE: u32 = 2;

struct Publication {
    image: usize,
    volume: Option<Arc<LutVolume>>,
}

static OUTPUT: Mutex<Option<Publication>> = Mutex::new(None);

/// Availability of the native allocation for the attached title. Bit 0 marks
/// the sampled image and bit 1 marks its writable view. Neither marks content
/// as produced. The stock guest texture and view slots remain null.
#[unsafe(no_mangle)]
pub static skylinevice_startup_aces_volume_status: AtomicU32 = AtomicU32::new(0);

/// ELF 064B17A8. Status 1 rejoins at 064B17AD after publishing the nullable
/// result, which the stock caller accepts without inspecting RAX. Status 2
/// stops at the checked producer for an unexpected input or backend error.
///
/// # Safety
/// The byte-checked bridge passes the pinned PE image, its writable 0x60-byte
/// owner, and readable 20-byte normalization and 37-byte shaper recipes.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_create_startup_aces_volume(
    image: usize,
    owner: *mut u8,
    normalization: *const u8,
    shaper: *const u8,
) -> u32 {
    effect_bridge_result("create startup ACES volume", || {
        ensure!(image != 0 && !owner.is_null(), "missing ACES volume owner");
        if image.checked_add(OWNER_RVA) != Some(owner.addr()) {
            sv_core::startup_guard_log::observe_once("ACES volume owner", owner.addr().wrapping_sub(image) as u64, || {
                format!("ACES volume created for owner RVA {:#x}; recipe stored on the live owner", owner.addr().wrapping_sub(image))
            });
        }
        ensure!(
            !normalization.is_null() && !shaper.is_null(),
            "missing ACES volume recipe"
        );
        let mut slot = OUTPUT
            .lock()
            .map_err(|_| anyhow::anyhow!("ACES volume owner lock poisoned"))?;
        if slot.is_some() {
            // Consumers retain their own lease; the new creation replaces the volume.
            sv_core::startup_guard_log::observe_once("ACES volume republished", 0, || {
                "ACES volume created again before retirement; native volume replaced".into()
            });
        }
        let stock = unsafe { [owner.cast::<usize>().read_unaligned(), owner.add(8).cast::<usize>().read_unaligned()] };
        if stock != [0, 0] {
            sv_core::startup_guard_log::observe_once("ACES volume stock objects", stock[0] as u64, || {
                format!("ACES volume owner already holds {stock:#x?}; native volume published beside them")
            });
        }
        let volume = create_lut_volume(LutVolumeSpec::AcesOutput)?;
        // The allocating helper applies these engine recipe stores even when
        // allocation returns null. The app exposure scalar is already stored.
        unsafe {
            std::ptr::copy_nonoverlapping(normalization, owner.add(0x18), 20);
            std::ptr::copy_nonoverlapping(shaper, owner.add(0x2c), 37);
            owner.add(0x54).cast::<u32>().write_unaligned(0x10);
            owner.add(0x58).cast::<u32>().write_unaligned(2);
            owner.add(0x5c).cast::<u32>().write_unaligned(1);
        }
        let status = volume.as_ref().map_or(0, |volume| {
            SAMPLED
                | if volume.storage_view().is_some() {
                    WRITABLE
                } else {
                    0
                }
        });
        *slot = Some(Publication { image, volume });
        skylinevice_startup_aces_volume_status.store(status, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}

/// The selected ACES producer and consumers retain this lease through their
/// submission's completion. The newly created image starts undefined.
#[allow(dead_code)] // Installed with the selected ACES recorder.
pub(crate) fn acquire_aces_volume(image: usize) -> Option<Arc<LutVolume>> {
    OUTPUT
        .lock()
        .ok()?
        .as_ref()
        .filter(|output| output.image == image)?
        .volume
        .clone()
}

/// ELF 064B3AFB, before tail-jumping to the original 062A94C0 destructor.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_aces_volume(image: usize, owner: usize) -> bool {
    effect_bridge_result("retire startup ACES volume", || {
        ensure!(image != 0, "missing ACES retirement image");
        let _ = owner;
        let retired = {
            let mut slot = OUTPUT
                .lock()
                .map_err(|_| anyhow::anyhow!("ACES volume owner lock poisoned"))?;
            skylinevice_startup_aces_volume_status.store(0, Ordering::Release);
            slot.take()
        };
        drop(retired);
        Ok(true)
    })
    .unwrap_or(false)
}
