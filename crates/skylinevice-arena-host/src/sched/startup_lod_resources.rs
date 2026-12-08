//! Startup LOD completion-marker registrations.
//!
//! p2-arena: the LOD-light geometry and the distant-object structured stream are no
//! longer owned here. Their stock producers (02C16D50 with the generated CPU spans,
//! 0394FF90 -> 02F3FB60) run through the shared primitive owners and the stock stores
//! publish the records; their readers and the 063C6366 retirement run stock.

use crate::startup_guard_log::effect_bridge_result;
use anyhow::{Context, ensure};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

const PE_SHIFT: usize = 0x10000;

fn marker_pair_rva() -> usize {
    sv_core::sym!("ArenaAttachGlobal496") + PE_SHIFT
}
const MARKER_RECIPES: [(u32, u32, u32); 2] = [(0x3569_acdc, 1, 2), (0x33af_480b, 2, 1)];

/// The immutable engine input to a later recording operation. The original
/// startup registration only clears the completion word. A Vulkan recording
/// owner must create and retire real completion state at first use.
pub(crate) struct LodMarkerRecipe {
    pub(crate) name_hash: u32,
    pub(crate) kind: u8,
    pub(crate) policy: u8,
}

struct LodMarkers {
    image: usize,
    pair: usize,
    recipes: [Option<Arc<LodMarkerRecipe>>; MARKER_RECIPES.len()],
}

static MARKERS: Mutex<Option<LodMarkers>> = Mutex::new(None);

/// Bit 0/1 corresponds to the first/second slot of the allocator-owned pair.
/// A published native recipe must enter a native recorder or first-use guard.
#[unsafe(no_mangle)]
pub static skylinevice_startup_lod_marker_mask: AtomicU32 = AtomicU32::new(0);

/// 1 registers the observed marker recipe. 2 diagnoses invalid input.
///
/// # Safety
/// Only the opcode-checked callers at 02533686 and 025336A1 may invoke this
/// with the mapped title image and the address of their actual pair cell.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_lod_marker(
    image: *const u8,
    slot: *const *const u8,
    hash: u32,
    kind: u32,
    policy: u32,
) -> u32 {
    effect_bridge_result("startup LOD completion marker", || {
        ensure!(
            !image.is_null() && !slot.is_null(),
            "missing image or LOD marker cell"
        );
        let pair = unsafe {
            image
                .add(marker_pair_rva())
                .cast::<*const *const u8>()
                .read_unaligned()
        };
        ensure!(
            !pair.is_null(),
            "stock LOD marker pair allocation is missing"
        );
        let second = unsafe { pair.add(1) };
        let index = if slot == pair {
            0
        } else {
            ensure!(slot == second, "slot is outside the LOD marker pair");
            1
        };
        ensure!(
            (hash, kind, policy) == MARKER_RECIPES[index],
            "unexpected LOD completion marker recipe"
        );
        ensure!(
            unsafe { pair.read_unaligned().is_null() && second.read_unaligned().is_null() },
            "LOD marker pair contains live legacy children"
        );

        let mut registry = MARKERS.lock().ok().context("LOD marker lock poisoned")?;
        let markers = registry.get_or_insert_with(|| LodMarkers {
            image: image.addr(),
            pair: pair.addr(),
            recipes: [None, None],
        });
        ensure!(
            markers.image == image.addr() && markers.pair == pair.addr(),
            "LOD marker pair ownership changed before teardown"
        );
        ensure!(
            markers.recipes[index].is_none() && (index == 0 || markers.recipes[0].is_some()),
            "LOD marker registration repeated or out of order"
        );
        markers.recipes[index] = Some(Arc::new(LodMarkerRecipe {
            name_hash: hash,
            kind: kind as u8,
            policy: policy as u8,
        }));
        skylinevice_startup_lod_marker_mask.fetch_or(1 << index, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}

/// Clone the registration when its actual recorder is entered. The recording
/// owner retains this identity through completion or abandonment.
pub(crate) fn lod_marker_recipe(image: usize, slot: usize) -> Option<Arc<LodMarkerRecipe>> {
    let registry = MARKERS.lock().ok()?;
    let markers = registry.as_ref().filter(|owner| owner.image == image)?;
    markers.recipes.get(slot)?.clone()
}

/// At 063C629C, before the original shell cleanup. Return 0 for a stock owner,
/// 1 for native retirement, or 2 for a mismatched native owner.
///
/// # Safety
/// A registered image still maps the original pair global.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_startup_lod_markers(image: *const u8) -> u32 {
    effect_bridge_result("startup LOD completion marker retirement", || {
        let mut registry = MARKERS.lock().ok().context("LOD marker lock poisoned")?;
        let Some(markers) = registry.as_ref() else {
            return Ok(0);
        };
        ensure!(
            markers.image == image.addr(),
            "LOD marker retirement image changed"
        );
        let pair = unsafe { image.add(marker_pair_rva()).cast::<usize>().read_unaligned() };
        ensure!(markers.pair == pair, "LOD marker retirement pair changed");
        skylinevice_startup_lod_marker_mask.store(0, Ordering::Release);
        let retired = registry.take();
        drop(registry);
        drop(retired);
        Ok(1)
    })
    .unwrap_or(2)
}
