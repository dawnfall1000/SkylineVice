//! Footage state for the dynamically allocated row-179 post-effects owner.

use sv_core::startup_guard_log::effect_bridge_result;
use super::startup_job_footage_sweep::JobFootageSweep;
use sv_effects::startup_effect_readiness::EffectReadiness;
use crate::startup_footage::FootageOwner;
use anyhow::{Context, Result, ensure};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

static PARENT_SLOT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| (sv_core::sym!("JobFootageGlobal0C31D4A0") + 0x10000));
const FIELD: usize = 0x1270;
const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const GUARD: u32 = 2;

#[allow(dead_code)] // The later footage consumer borrows both owners through the lease.
pub(crate) struct JobFootage {
    image: usize,
    receiver: usize,
    pub(crate) readiness: Arc<EffectReadiness>,
    pub(crate) footage: FootageOwner,
    pub(super) sweep: Mutex<Option<Arc<JobFootageSweep>>>,
}

static JOB_FOOTAGE: Mutex<Option<Arc<JobFootage>>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub static skylinevice_job_footage_native_receiver: AtomicUsize = AtomicUsize::new(0);

unsafe fn check_receiver(image: *const u8, receiver: *const u8) -> Result<()> {
    ensure!(
        !image.is_null() && !receiver.is_null(),
        "missing row-179 footage receiver"
    );
    let parent = unsafe { image.add((*PARENT_SLOT)).cast::<usize>().read_unaligned() };
    if parent == 0 || parent.checked_add(FIELD) != Some(receiver.addr()) {
        sv_core::startup_guard_log::observe_once("row-179 footage receiver", parent as u64, || {
            format!("row-179 footage receiver {receiver:p} differs from the published parent {parent:#x}; continuing on the live receiver")
        });
    }
    Ok(())
}

#[allow(dead_code)]
pub(crate) fn job_footage_inputs(image: usize, receiver: usize) -> Result<Arc<JobFootage>> {
    crate::startup_post_services::with_archive(|archive| {
    let archive = archive.context("missing native archive bank")?;
    let effects = archive.composition.effects.as_ref().context("missing mounted FXDB")?;
    let regular = archive
        .composition.footage
        .as_ref()
        .context("missing regular footage facts")?;
    let slot = JOB_FOOTAGE
        .lock()
        .ok()
        .context("job footage owner lock poisoned")?;
    let owner = slot.as_ref().context("missing job footage publication")?;
    ensure!(
        (owner.image, owner.receiver) == (image, receiver)
            && Arc::ptr_eq(&owner.readiness, &effects.readiness)
            && owner.footage.generation == regular.generation,
        "job footage owner or mounted generation changed"
    );
    Ok(Arc::clone(owner))
    })
}

/// Byte-checked shared prologue with return 0x064C0FBD only.
/// 0 replays the original legacy/cold test, 1 rejoins the cookie check,
/// 2 fails the staged guard. No title effect-scope pop on this path.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_probe_job_footage(
    image: *const u8,
    receiver: *const u8,
) -> u32 {
    effect_bridge_result("warm row-179 footage", || {
        unsafe { check_receiver(image, receiver)? };
        crate::startup_post_services::with_archive(|archive| {
        let mut slot = JOB_FOOTAGE
            .lock()
            .ok()
            .context("job footage owner lock poisoned")?;
        let Some(owner) = slot.as_ref() else {
            return Ok(STOCK);
        };
        let archive = archive.context("missing native archive bank")?;
        let effects = archive.composition.effects.as_ref().context("missing mounted FXDB")?;
        let regular = archive
            .composition.footage
            .as_ref()
            .context("missing regular footage facts")?;
        if !(owner.image == image.addr()
            && owner.receiver == receiver.addr()
            && Arc::ptr_eq(&owner.readiness, &effects.readiness)
            && owner.footage.generation == regular.generation)
        {
            // A new receiver or generation: drop the native owner so the cold lookup rebuilds it.
            sv_core::startup_guard_log::observe_once("warm row-179 footage generation", receiver.addr() as u64, || {
                format!("warm row-179 footage on {receiver:p} under a new owner or generation; native owner dropped for the cold lookup")
            });
            *slot = None;
            skylinevice_job_footage_native_receiver.store(0, Ordering::Release);
            return Ok(STOCK);
        }
        for offset in [0, 0x60, 0x68] {
            let value = unsafe { receiver.add(offset).cast::<usize>().read_unaligned() };
            if value != 0 {
                sv_core::startup_guard_log::observe_once("warm row-179 footage publication", offset as u64, || {
                    format!("warm row-179 footage receiver +{offset:#x} holds {value:#x}; native owner kept")
                });
            }
        }
        Ok(NATIVE)
        })
    })
    .unwrap_or(GUARD)
}

/// Byte-checked lookup at PE 0x029B1855 with return 0x064C0FBD only.
/// 0 replays mandatory stock lookup, 1 pops the stock effect scope and
/// rejoins the cookie check, 2 fails the staged guard.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_job_footage(
    image: *const u8,
    receiver: *const u8,
) -> u32 {
    effect_bridge_result("row-179 postfx_footage", || {
        unsafe { check_receiver(image, receiver)? };
        crate::startup_post_services::with_archive(|archive| {
        let archive = archive.context("missing native archive bank")?;
        let effects = archive.composition.effects.as_ref().context("missing mounted FXDB")?;
        let Some(effect) = effects.readiness.effect("postfx_footage") else { return Ok(STOCK); };
        let regular = archive.composition.footage.as_ref().context("missing regular footage facts")?;
        for offset in [0, 0x60, 0x68] {
            let value = unsafe { receiver.add(offset).cast::<usize>().read_unaligned() };
            if value != 0 {
                sv_core::startup_guard_log::observe_once("cold row-179 footage publication", offset as u64, || {
                    format!("cold row-179 footage receiver +{offset:#x} holds {value:#x}; native owner published")
                });
            }
        }
        let mut slot = JOB_FOOTAGE.lock().ok().context("job footage owner lock poisoned")?;
        if slot.is_some() {
            sv_core::startup_guard_log::observe_once("row-179 footage cold lookup after publication", receiver.addr() as u64, || {
                format!("row-179 footage cold lookup on {receiver:p} with a native owner; owner replaced")
            });
        }
        let footage = FootageOwner::prepare(regular.generation, &effects.readiness, effect, &effects.semantics)?;
        ensure!(footage.zero_buffer_view() != regular.zero_buffer_view(),
            "row-179 footage unexpectedly shares the regular buffer view");
        eprintln!("SkylineVice retained row-179 postfx_footage at {receiver:p}, generation {}, distinct R32_UINT view {:?}",
            footage.generation, footage.zero_buffer_view());
        *slot = Some(Arc::new(JobFootage { image: image.addr(), receiver: receiver.addr(),
            readiness: Arc::clone(&effects.readiness), footage, sweep: Mutex::new(None) }));
        skylinevice_job_footage_native_receiver.store(receiver.addr(), Ordering::Release);
        Ok(NATIVE)
        })
    }).unwrap_or(GUARD)
}

/// The byte-checked parent teardown supplies the original parent in R14.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_job_footage(
    image: *const u8,
    parent: *const u8,
) -> bool {
    effect_bridge_result("retire row-179 footage", || {
        let mut slot = JOB_FOOTAGE
            .lock()
            .ok()
            .context("job footage owner lock poisoned")?;
        if let Some(owner) = slot.as_ref() {
            let receiver = parent.wrapping_add(FIELD);
            unsafe { check_receiver(image, receiver)? };
            if owner.receiver != receiver.addr() {
                // Another parent is torn down: the native owner belongs to the live receiver.
                let native = owner.receiver;
                sv_core::startup_guard_log::observe_once("row-179 footage retirement of another receiver", receiver.addr() as u64, || {
                    format!("row-179 footage parent teardown for {receiver:p}, native owner is {native:#x}; kept")
                });
                return Ok(());
            }
        }
        let retired = slot.take();
        skylinevice_job_footage_native_receiver.store(0, Ordering::Release);
        drop(slot);
        drop(retired);
        Ok(())
    })
    .is_some()
}
