//! Deferred renderer's two independent completion label registrations.

use crate::startup_lod_resources::LodMarkerRecipe;
use crate::startup_guard_log::effect_bridge_result;
use anyhow::{Context, ensure};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{LazyLock, Arc, Mutex};

const PE: usize = 0x10000;
fn legacy_pool() -> usize {
    sv_core::sym!("RetailNamedRegistryRecordBacking")
}
static SLOTS: LazyLock<[(usize, u32, u32, u32); 2]> = LazyLock::new(|| [
    (sv_core::sym!("Row180CompletionRetirementsGlobal6"), 0xd203_93f2, 1, 2),
    (sv_core::sym!("Row180CompletionRetirementsGlobal4"), 0x252f_a538, 2, 1),
]);

struct Registration {
    image: usize,
    recipe: Arc<LodMarkerRecipe>,
}

static LABELS: Mutex<[Option<Registration>; 2]> = Mutex::new([None, None]);

/// Bits follow the slot order in SLOTS. Stock nullable cells remain intact.
#[unsafe(no_mangle)]
pub static skylinevice_startup_row180_completion_mask: AtomicU32 = AtomicU32::new(0);

/// Receives the real cell and original recipe operands from 03949A71/8C.
/// Returns 0 to execute the stock helper, 1 after native registration,
/// or 2 when the native input is inconsistent.
///
/// # Safety
/// The byte-checked caller must supply the live mapped PE and original RDI.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_row180_completion(
    image: *const u8,
    cell: *const usize,
    hash: u32,
    kind: u32,
    policy: u32,
) -> u32 {
    effect_bridge_result("deferred renderer completion registration", || {
        ensure!(!image.is_null() && !cell.is_null(), "missing deferred completion owner");
        let rva = cell.addr().checked_sub(image.addr());
        let index = SLOTS.iter().position(|&(slot, _, _, _)| rva == Some(slot + PE))
            .context("unexpected deferred completion cell")?;
        let (_, expected_hash, expected_kind, expected_policy) = SLOTS[index];
        ensure!((hash, kind, policy) == (expected_hash, expected_kind, expected_policy),
            "unexpected deferred completion recipe");

        let mut labels = LABELS.lock().ok().context("deferred completion lock poisoned")?;
        ensure!(labels[index].is_none(), "deferred completion registration is still live");
        let legacy_pool = unsafe { image.add(legacy_pool() + PE).cast::<usize>().read_unaligned() };
        if legacy_pool != 0 {
            return Ok(0);
        }
        ensure!(unsafe { cell.read_unaligned() } == 0, "deferred completion cell has legacy backing");
        labels[index] = Some(Registration {
            image: image.addr(),
            recipe: Arc::new(LodMarkerRecipe { name_hash: hash, kind: kind as u8, policy: policy as u8 }),
        });
        skylinevice_startup_row180_completion_mask.fetch_or(1 << index, Ordering::Release);
        eprintln!("SkylineVice retained deferred completion label {hash:08X}, kind {kind}, policy {policy}");
        Ok(1)
    }).unwrap_or(2)
}

/// A future recorder retains this identity through completion or abandonment.
#[allow(dead_code)]
pub(crate) fn row180_completion(image: usize, slot: usize) -> Option<Arc<LodMarkerRecipe>> {
    let index = SLOTS.iter().position(|&(elf, _, _, _)| elf == slot)?;
    let labels = LABELS.lock().ok()?;
    let registration = labels[index]
        .as_ref()
        .filter(|owner| owner.image == image)?;
    Some(Arc::clone(&registration.recipe))
}

/// 0/1 replay the original slot load, nullable release and clear. 2 refuses
/// an inconsistent native owner. The two retirements have distinct lifetimes.
///
/// # Safety
/// The two checked teardown instructions run before the corresponding cell load.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_startup_row180_completion(
    image: *const u8,
    slot: usize,
) -> u32 {
    effect_bridge_result("deferred renderer completion retirement", || {
        let index = SLOTS
            .iter()
            .position(|&(elf, _, _, _)| elf == slot)
            .context("unexpected deferred completion retirement slot")?;
        let mut labels = LABELS
            .lock()
            .ok()
            .context("deferred completion lock poisoned")?;
        let Some(registration) = labels[index].as_ref() else {
            return Ok(0);
        };
        ensure!(
            !image.is_null() && registration.image == image.addr(),
            "deferred completion retirement image changed"
        );
        ensure!(
            unsafe { image.add(slot + PE).cast::<usize>().read_unaligned() } == 0,
            "native deferred completion retirement has legacy backing"
        );
        labels[index].take();
        skylinevice_startup_row180_completion_mask.fetch_and(!(1 << index), Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}
