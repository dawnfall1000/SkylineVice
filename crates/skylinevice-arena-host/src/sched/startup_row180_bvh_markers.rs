//! The three completion-label registrations following the row 180 BVH declaration.

use crate::startup_lod_resources::LodMarkerRecipe;
use crate::startup_guard_log::effect_bridge_result;
use anyhow::{Context, ensure};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const PE_SHIFT: usize = 0x10000;
static STOCK_COMPLETION_POOL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailNamedRegistryRecordBacking") + 0x10000);
static CELLS: std::sync::LazyLock<[usize; 3]> =
    std::sync::LazyLock::new(|| [sv_core::sym!("Row180BvhMarkersCell0"), sv_core::sym!("Row180BvhMarkersCell1"), sv_core::sym!("Row180BvhMarkersCell2")]);
const RECIPES: [(u32, u32, u32); 3] = [
    (0xcf82_834d, 1, 2),
    (0x4171_0ff6, 2, 1),
    (0x418f_7f8d, 2, 2),
];

struct Labels {
    image: usize,
    recipes: [Option<Arc<LodMarkerRecipe>>; RECIPES.len()],
}

static LABELS: Mutex<Option<Labels>> = Mutex::new(None);

/// One bit per native-owned cell. The attacher tests the exact bit before
/// the corresponding stock label can be read by a recorder or waiter.
#[unsafe(no_mangle)]
pub static skylinevice_row180_bvh_marker_mask: AtomicU8 = AtomicU8::new(0);

const SCENE_SLOT: usize = 1;

/// Retain the registration at 064D4248 for the scene consumer at 06413814.
/// The lease identifies a generation and says nothing about GPU completion.
pub(crate) fn scene_marker(image: usize) -> anyhow::Result<Arc<LodMarkerRecipe>> {
    let labels = LABELS
        .lock()
        .ok()
        .context("BVH label owner lock poisoned")?;
    let mask = skylinevice_row180_bvh_marker_mask.load(Ordering::Acquire);
    scene_marker_from(labels.as_ref(), image, mask)
}

fn scene_marker_from(
    labels: Option<&Labels>,
    image: usize,
    mask: u8,
) -> anyhow::Result<Arc<LodMarkerRecipe>> {
    let owner = labels.context("missing BVH scene label owner")?;
    ensure!(
        owner.image == image && image != 0,
        "BVH scene label image changed"
    );
    ensure!(
        mask & (1 << SCENE_SLOT) != 0,
        "BVH scene label is not native-owned"
    );
    let recipe = owner.recipes[SCENE_SLOT]
        .as_ref()
        .context("missing BVH scene label registration")?;
    let identity = (
        recipe.name_hash,
        u32::from(recipe.kind),
        u32::from(recipe.policy),
    );
    ensure!(
        identity == RECIPES[SCENE_SLOT],
        "BVH scene label recipe changed"
    );
    Ok(Arc::clone(recipe))
}

/// 0 runs the original registration with a live stock completion pool.
/// 1 publishes the CPU label recipe, and 2 diagnoses invalid ownership.
///
/// # Safety
/// Only the three checked calls at 064D422D, 064D4248 and 064D4263 may
/// enter this bridge. The image and original cell must remain mapped.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_bvh_marker(
    image: *const u8,
    cell: *const usize,
    hash: u32,
    kind: u32,
    policy: u32,
) -> u32 {
    effect_bridge_result("row 180 BVH completion label", || {
        ensure!(
            !image.is_null() && !cell.is_null(),
            "missing BVH label owner"
        );
        let index = CELLS
            .iter()
            .position(|&elf| image.addr().checked_add(elf + PE_SHIFT) == Some(cell.addr()))
            .context("unexpected BVH completion cell")?;
        ensure!(
            (hash, kind, policy) == RECIPES[index],
            "BVH completion recipe changed"
        );

        let mut labels = LABELS
            .lock()
            .ok()
            .context("BVH label owner lock poisoned")?;
        if unsafe {
            image
                .add((*STOCK_COMPLETION_POOL))
                .cast::<usize>()
                .read_unaligned()
        } != 0
        {
            ensure!(
                labels.is_none(),
                "stock completion pool appeared during BVH label registration"
            );
            return Ok(0);
        }
        ensure!(
            CELLS.iter().all(|&elf| unsafe {
                image.add(elf + PE_SHIFT).cast::<usize>().read_unaligned() == 0
            }),
            "BVH completion cells contain a stock label with no pool"
        );
        let owner = labels.get_or_insert_with(|| Labels {
            image: image.addr(),
            recipes: [None, None, None],
        });
        ensure!(
            owner.image == image.addr()
                && owner.recipes[index].is_none()
                && owner.recipes[..index].iter().all(Option::is_some),
            "BVH completion labels arrived out of order or changed owner"
        );
        owner.recipes[index] = Some(Arc::new(LodMarkerRecipe {
            name_hash: hash,
            kind: kind as u8,
            policy: policy as u8,
        }));
        skylinevice_row180_bvh_marker_mask.fetch_or(1 << index, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}

/// 0 runs stock cleanup, 1 retires the native recipe before the stock null
/// check, and 2 diagnoses invalid ownership. Outstanding recorders retain
/// their own Arcs.
///
/// # Safety
/// The checked cleanup site supplies its original mapped image and index.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_row180_bvh_marker(
    image: *const u8,
    index: usize,
) -> u32 {
    effect_bridge_result("row 180 BVH completion label retirement", || {
        let elf = *CELLS.get(index).context("unknown BVH completion cell")?;
        let mut labels = LABELS
            .lock()
            .ok()
            .context("BVH label owner lock poisoned")?;
        let Some(owner) = labels.as_mut() else {
            return Ok(0);
        };
        ensure!(
            owner.image == image.addr(),
            "BVH label retirement image changed"
        );
        ensure!(
            unsafe { image.add(elf + PE_SHIFT).cast::<usize>().read_unaligned() } == 0,
            "BVH label acquired a stock identity before retirement"
        );
        let retired = owner.recipes[index].take();
        skylinevice_row180_bvh_marker_mask.fetch_and(!(1 << index), Ordering::Release);
        if owner.recipes.iter().all(Option::is_none) {
            labels.take();
        }
        drop(labels);
        Ok(u32::from(retired.is_some()))
    })
    .unwrap_or(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn registered() -> Labels {
        Labels {
            image: 0x10000,
            recipes: RECIPES.map(|(hash, kind, policy)| {
                Some(Arc::new(LodMarkerRecipe {
                    name_hash: hash,
                    kind: kind as u8,
                    policy: policy as u8,
                }))
            }),
        }
    }

    #[test]
    fn missing_or_retired_scene_marker_cannot_be_acquired() {
        let mut labels = registered();
        assert!(scene_marker_from(None, labels.image, 0b111).is_err());
        assert!(scene_marker_from(Some(&labels), labels.image, 0b101).is_err());
        labels.recipes[1] = None;
        assert!(scene_marker_from(Some(&labels), labels.image, 0b111).is_err());
        assert!(scene_marker_from(Some(&labels), labels.image, 0b101).is_err());
    }

    #[test]
    fn scene_marker_rejects_foreign_image_or_changed_recipe() {
        let mut labels = registered();
        assert!(scene_marker_from(Some(&labels), labels.image + 1, 0b111).is_err());
        for (name_hash, kind, policy) in [(0, 2, 1), (0x4171_0ff6, 1, 1), (0x4171_0ff6, 2, 2)] {
            labels.recipes[1] = Some(Arc::new(LodMarkerRecipe {
                name_hash,
                kind,
                policy,
            }));
            assert!(scene_marker_from(Some(&labels), labels.image, 0b111).is_err());
        }
    }

    #[test]
    fn scene_marker_retains_the_registered_generation_across_retirement() {
        let labels = registered();
        let lease = scene_marker_from(Some(&labels), labels.image, 0b011).unwrap();
        assert!(Arc::ptr_eq(&lease, labels.recipes[1].as_ref().unwrap()));
        let previous = Arc::downgrade(&lease);
        drop(labels);
        let replacement = registered();
        let current = scene_marker_from(Some(&replacement), replacement.image, 0b111).unwrap();
        assert!(!Arc::ptr_eq(&lease, &current));
        drop(lease);
        assert!(previous.upgrade().is_none());
    }
}
