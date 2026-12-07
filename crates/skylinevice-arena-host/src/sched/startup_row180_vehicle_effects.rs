//! Mounted CPU declarations for the two vehicle effects in the mode-two row.

use crate::startup_guard_log::effect_bridge_result;
use crate::sched::effect_services::full_effects;
use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use crate::startup_effect_semantics::{EffectSemantics, SemanticId};
use anyhow::{Context, Result, bail, ensure};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const PE: usize = 0x10000;
static DEFORM: std::sync::LazyLock<Lane> =
    std::sync::LazyLock::new(|| Lane {
    name: "vehicle_deform",
    root: sv_core::sym!("Row180VehicleEffectsDeformRoot"),
    selector: sv_core::sym!("Row180VehicleEffectsDeformSelector"),
    technique: 0xdc6d_cda9,
    stage: 2814,
    workgroup_x: 64,
});
static TINT: std::sync::LazyLock<Lane> =
    std::sync::LazyLock::new(|| Lane {
    name: "standard_vehicle_2lyr_compute",
    root: sv_core::sym!("Row180VehicleEffectsTintRoot"),
    selector: sv_core::sym!("Row180VehicleEffectsTintSelector"),
    technique: 0xbf73_8056,
    stage: 2406,
    workgroup_x: 32,
});

struct Lane {
    name: &'static str,
    root: usize,
    selector: usize,
    technique: u32,
    stage: u32,
    workgroup_x: u16,
}

struct Declaration {
    image: usize,
    _readiness: Arc<EffectReadiness>,
    selector: u8,
}

#[derive(Default)]
pub(super) struct Declarations(Mutex<[Option<Declaration>; 2]>);

impl Drop for Declarations {
    fn drop(&mut self) {
        let slots = self
            .0
            .get_mut()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for (index, slot) in slots.iter().enumerate() {
            if slot.is_some() {
                skylinevice_row180_vehicle_effect_native
                    .fetch_and(!(1 << index), Ordering::Release);
            }
        }
    }
}

#[unsafe(no_mangle)]
pub static skylinevice_row180_vehicle_effect_native: AtomicU8 = AtomicU8::new(0);

unsafe fn read<T: Copy>(image: *const u8, offset: usize) -> T {
    unsafe { image.add(offset).cast::<T>().read_unaligned() }
}

unsafe fn stock_contains(image: *const u8, key: u32) -> Result<bool> {
    let capacity = unsafe { read::<u32>(image, (sv_core::sym!("PedEffectMetadataStockHasEffectImageOperand1") + 0x10000)) };
    if capacity == 0 {
        return Ok(false);
    }
    let rows = unsafe { read::<*const u8>(image, (sv_core::sym!("PedEffectMetadataStockHasEffectImageOperand2") + 0x10000)) };
    ensure!(
        capacity.is_power_of_two() && !rows.is_null(),
        "invalid stock FXDB index"
    );
    let hash = (key ^ (key >> 16)).wrapping_mul(0x85eb_ca6b);
    let hash = (hash ^ (hash >> 13)).wrapping_mul(0xc2b2_ae35);
    let mut slot = (hash ^ (hash >> 16)) & (capacity - 1);
    for _ in 0..capacity {
        match unsafe { read::<u32>(rows, slot as usize * 8) } {
            0 => return Ok(false),
            candidate if candidate == key => return Ok(true),
            _ => slot = (slot + 1) & (capacity - 1),
        }
    }
    bail!("stock FXDB index has no terminating bucket");
}

fn select(lane: &Lane, readiness: &EffectReadiness) -> Result<u8> {
    let effect = readiness
        .effect(lane.name)
        .context("vehicle declaration disappeared")?;
    let bytes = readiness.catalog().bytes();
    let Some(technique) = effect
        .techniques
        .iter()
        .find(|t| name_hash(&bytes[t.name.clone()]) == lane.technique)
    else {
        return Ok(u8::MAX);
    };
    let selector = u8::try_from(technique.ordinal)?;
    ensure!(
        selector != u8::MAX,
        "vehicle technique overlaps the missing selector"
    );
    ensure!(
        technique.passes.len() == 1,
        "unexpected vehicle technique variation count"
    );
    let PassStages::Compute(stage) = effect.passes[technique.passes.start].stages else {
        bail!("vehicle technique selected a noncompute pass");
    };
    let compute = readiness
        .stage(stage)
        .and_then(|stage| stage.program.as_ref())
        .and_then(|program| program.reflection.compute.as_ref())
        .context("missing vehicle compute metadata")?;
    ensure!(
        stage
            == (StageId {
                family: 5,
                ordinal: lane.stage
            })
            && compute.workgroup == [lane.workgroup_x, 1, 1],
        "unexpected vehicle compute stage layout"
    );
    Ok(selector)
}

unsafe fn semantic(image: *mut u8, target: usize, id: Option<SemanticId>) {
    unsafe {
        image
            .add(PE + target)
            .cast::<u16>()
            .write_unaligned(id.map_or(0, SemanticId::value))
    };
}

unsafe fn publish_deform(image: *mut u8, registry: &EffectSemantics, selector: u8) {
    unsafe {
        semantic(image, sv_core::sym!("Row180VehicleEffectsDeformSemantic0"), registry.lookup(0, 0x4c5f_ee6c));
        semantic(image, sv_core::sym!("Row180VehicleEffectsDeformSemantic1"), registry.lookup(1, 0x9e74_4091));
        image.add(PE + DEFORM.selector).write(selector);
        semantic(image, sv_core::sym!("Row180VehicleEffectsDeformSemantic2"), registry.lookup(0, 0xd7b1_754f));
        semantic(image, sv_core::sym!("Row180VehicleEffectsDeformSemantic3"), registry.lookup(1, 0xdac8_55d8));
    }
}

unsafe fn publish_tint(image: *mut u8, registry: &EffectSemantics, selector: u8) {
    unsafe { image.add(PE + TINT.selector).write(selector) };
    let publish_rich = |target, hash| {
        if let Some(id) = registry.lookup_rich_semantic(0, hash) {
            unsafe { semantic(image, target, Some(id)) };
        }
    };
    publish_rich(sv_core::sym!("g_RetailC25BankRows"), 0x6437_8121);
    publish_rich(sv_core::sym!("Row180VehicleEffectsTintRich1"), 0x0fe0_de3c);
    publish_rich(sv_core::sym!("Row180VehicleEffectsTintRich3"), 0x6d4b_64b0);
    publish_rich(sv_core::sym!("Row180VehicleEffectsTintRich4"), 0x025b_5b12);
    publish_rich(sv_core::sym!("Row180VehicleEffectsTintRich5"), 0x9db1_e7dd);
    unsafe {
        semantic(image, sv_core::sym!("Row180VehicleEffectsTintSemantic0"), registry.lookup(1, 0x4e6b_31b0));
        semantic(image, sv_core::sym!("Row180VehicleEffectsTintSemantic1"), registry.lookup(1, 0xb136_ec37));
    }
    let enabled = [sv_core::sym!("Row180VehicleEffectsTintRich3"), sv_core::sym!("Row180VehicleEffectsTintRich4"), sv_core::sym!("Row180VehicleEffectsTintRich5")]
        .into_iter()
        .all(|address| unsafe { read::<u16>(image, PE + address) } != 0);
    unsafe { image.add(PE + sv_core::sym!("g_RetailC25TechniquesResolved")).write(u8::from(enabled)) };
    publish_rich(sv_core::sym!("Row180VehicleEffectsTintRich2"), 0x0dd6_24b5);
}

/// # Safety
/// The checked ELF 064D8004 and 064D82A7 sites pass their mapped image.
/// 0 replays the original required-name lookup and lets its result control
/// the existing null gate. 1 uses the completed native CPU declaration.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_vehicle_effect(
    image: *mut u8,
    index: u32,
) -> u32 {
    effect_bridge_result("row 180 vehicle declaration", || {
        ensure!(!image.is_null(), "missing vehicle title image");
        let lane = match index {
            0 => &DEFORM,
            1 => &TINT,
            _ => bail!("invalid vehicle declaration site"),
        };
        let mask = 1 << index;
        if unsafe {
            read::<usize>(image, PE + lane.root) != 0
                || stock_contains(image, name_hash(lane.name.as_bytes()))?
        } {
            ensure!(
                skylinevice_row180_vehicle_effect_native.load(Ordering::Acquire) & mask == 0,
                "conflicting stock owner for {}",
                lane.name
            );
            return Ok(0);
        }
        let Ok(full) = full_effects() else {
            return Ok(0);
        };
        if !full.contains_effect(lane.name) {
            return Ok(0);
        }
        let mut slots = full
            .row180_vehicle_effects
            .0
            .lock()
            .ok()
            .context("vehicle declaration lock poisoned")?;
        let slot = &mut slots[index as usize];
        if slot.is_none() {
            let readiness = full.prepare_effect(lane.name)?;
            let selector = select(lane, &readiness)?;
            eprintln!("SkylineVice retained {} selector {selector:02x}", lane.name);
            *slot = Some(Declaration {
                image: image.addr(),
                _readiness: readiness,
                selector,
            });
        }
        let declaration = slot.as_ref().context("missing vehicle declaration")?;
        ensure!(
            declaration.image == image.addr(),
            "vehicle declaration image changed"
        );
        match index {
            0 => unsafe { publish_deform(image, full.semantics(), declaration.selector) },
            _ => unsafe { publish_tint(image, full.semantics(), declaration.selector) },
        }
        skylinevice_row180_vehicle_effect_native.fetch_or(mask, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}

/// Mirror the quiescent tint owner reset in the title globals initializer.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_reset_row180_vehicle_tint(image: usize) -> u32 {
    effect_bridge_result("reset row 180 vehicle tint", || {
        let mask = 2;
        if skylinevice_row180_vehicle_effect_native.load(Ordering::Acquire) & mask == 0 {
            return Ok(0);
        }
        let full = full_effects()?;
        let mut slots = full
            .row180_vehicle_effects
            .0
            .lock()
            .ok()
            .context("vehicle declaration lock poisoned")?;
        let slot = &mut slots[1];
        let declaration = slot.as_ref().context("missing tint reset owner")?;
        ensure!(declaration.image == image, "tint reset changed image");
        skylinevice_row180_vehicle_effect_native.fetch_and(!mask, Ordering::Release);
        *slot = None;
        Ok(1)
    })
    .unwrap_or(2)
}
