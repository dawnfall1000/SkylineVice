//! Mode-two row 180 BVH skinning declarations. Dispatch inputs remain engine-owned.

use crate::startup_guard_log::effect_bridge_result;
use crate::sched::effect_services::full_effects;
use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::{EffectReadiness, PassStages};
use crate::startup_effect_semantics::SemanticId;
use anyhow::{Context, Result, bail, ensure};
use std::ops::Range;
use std::sync::{Arc, Mutex};

struct Declaration {
    name: &'static str,
    stock_hash: u32,
    technique_hash: u32,
    stock_effect: usize,
    selector: usize,
    first_binding: usize,
    bindings: &'static [(u8, u32)],
    stage_ordinals: Range<u32>,
    group_x: u16,
}

// Mapped PE RVAs. The stock effect slots are left available to the fallback.
const DECLARATION_COUNT: usize = 2;
static DECLARATIONS: std::sync::LazyLock<[Declaration; DECLARATION_COUNT]> = std::sync::LazyLock::new(|| [
    Declaration {
        name: "bvh_skinning",
        stock_hash: 0x9937_741c,
        technique_hash: 0x08db_c0d5,
        stock_effect: (sv_core::sym!("BvhSkinningGlobal0BDB7CA8") + 0x10000),
        selector: (sv_core::sym!("BvhSkinningGlobal0BDB7CB8") + 0x10000),
        first_binding: (sv_core::sym!("BvhSkinningGlobal0BDB05FA") + 0x10000),
        bindings: &[
            (1, 0x42de_ed2a),
            (0, 0x4862_f212),
            (0, 0xaa35_1f09),
            (3, 0x38ab_bede),
        ],
        stage_ordinals: 69..107,
        group_x: 32,
    },
    Declaration {
        name: "bvh_skinning_smh",
        stock_hash: 0x21b4_b2f8,
        technique_hash: 0x864b_03ae,
        stock_effect: (sv_core::sym!("BvhSkinningGlobal0BDB7CB0") + 0x10000),
        selector: (sv_core::sym!("BvhSkinningGlobal0BDB7CB9") + 0x10000),
        first_binding: (sv_core::sym!("BvhSkinningGlobal0BDB0602") + 0x10000),
        bindings: &[(0, 0x1193_4694), (1, 0xa923_170d), (1, 0xbf88_8c45)],
        stage_ordinals: 110..112,
        group_x: 64,
    },
]);

pub(crate) struct BvhSkinning {
    image: usize,
    pub(crate) readiness: Arc<EffectReadiness>,
    pub(crate) technique: Option<u8>,
    pub(crate) bindings: Vec<Option<SemanticId>>,
}

// Stock entries are owned by the registered FXDB and have no destructor in
// the nearby buffer release. Both native entries follow their FXDB generation.
#[derive(Default)]
pub(super) struct Declarations(Mutex<[Option<Arc<BvhSkinning>>; DECLARATION_COUNT]>);

fn declaration(lane: u32) -> Result<&'static Declaration> {
    DECLARATIONS
        .get(lane as usize)
        .context("unknown BVH skinning lane")
}

unsafe fn stock_has_effect(image: *const u8, key: u32) -> Result<bool> {
    // Same hash, bucket width, and termination as the original required lookup.
    let capacity = unsafe { image.add((sv_core::sym!("PedEffectMetadataStockHasEffectImageOperand1") + 0x10000)).cast::<u32>().read_unaligned() };
    if capacity == 0 {
        return Ok(false);
    }
    let rows = unsafe { image.add((sv_core::sym!("PedEffectMetadataStockHasEffectImageOperand2") + 0x10000)).cast::<*const u8>().read_unaligned() };
    ensure!(
        capacity.is_power_of_two() && !rows.is_null(),
        "invalid stock FXDB index"
    );
    let mut hash = (key ^ (key >> 16)).wrapping_mul(0x85eb_ca6b);
    hash = (hash ^ (hash >> 13)).wrapping_mul(0xc2b2_ae35);
    let mut index = (hash ^ (hash >> 16)) & (capacity - 1);
    for _ in 0..capacity {
        let bucket = unsafe { rows.add(index as usize * 8).cast::<u32>().read_unaligned() };
        if bucket == key || bucket == 0 {
            return Ok(bucket == key);
        }
        index = (index + 1) & (capacity - 1);
    }
    bail!("stock FXDB index has no terminating bucket for BVH skinning");
}

/// # Safety
/// The byte-checked sites at ELF 064D3E26 and 064D3EBF supply a mapped,
/// writable image and lane 0 or 1. Return 0 replays the required stock lookup,
/// 1 publishes the native declaration, and 2 diagnoses invalid preparation.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_bvh_skinning(
    image: *mut u8,
    lane: u32,
) -> u32 {
    effect_bridge_result("row 180 BVH skinning declaration", || {
        let spec = declaration(lane)?;
        ensure!(!image.is_null(), "missing BVH skinning image");
        let stock_owner = unsafe {
            image
                .add(spec.stock_effect)
                .cast::<usize>()
                .read_unaligned()
        };
        let Some(full) = full_effects().ok() else {
            return Ok(0);
        };
        let mut slots = full
            .bvh_skinning
            .0
            .lock()
            .ok()
            .context("BVH skinning lock poisoned")?;
        let slot = &mut slots[lane as usize];
        if stock_owner != 0
            || unsafe { stock_has_effect(image, spec.stock_hash)? }
            || !full.contains_effect(spec.name)
        {
            ensure!(slot.is_none(), "conflicting owner for {}", spec.name);
            return Ok(0);
        }

        if slot.is_none() {
            let readiness = full.prepare_effect(spec.name)?;
            let entry = readiness
                .effect(spec.name)
                .context("missing mounted BVH skinning readiness")?;
            let catalog = readiness.catalog();
            let bytes = catalog.bytes();
            ensure!(
                std::ptr::eq(catalog, full.effect_catalogs()[1])
                    && name_hash(&bytes[entry.name.clone()]) == spec.stock_hash,
                "unexpected mounted identity for {}",
                spec.name
            );
            let technique = entry
                .techniques
                .iter()
                .find(|row| name_hash(&bytes[row.name.clone()]) == spec.technique_hash);
            let selector = if let Some(row) = technique {
                ensure!(
                    row.ordinal < usize::from(u8::MAX),
                    "BVH skinning selector overflow"
                );
                ensure!(
                    row.passes.len() == spec.stage_ordinals.len(),
                    "BVH skinning pass count changed"
                );
                for (pass, expected_ordinal) in entry.passes[row.passes.clone()]
                    .iter()
                    .zip(spec.stage_ordinals.clone())
                {
                    let PassStages::Compute(id) = pass.stages else {
                        bail!("{} pass {} is not compute", spec.name, pass.ordinal);
                    };
                    let compute = readiness
                        .stage(id)
                        .and_then(|stage| stage.program.as_ref())
                        .and_then(|program| program.reflection.compute.as_ref())
                        .context("missing BVH skinning compute metadata")?;
                    ensure!(
                        id.family == 5
                            && id.ordinal == expected_ordinal
                            && compute.workgroup == [spec.group_x, 1, 1],
                        "{} pass {} changed compute layout",
                        spec.name,
                        pass.ordinal
                    );
                }
                Some(row.ordinal as u8)
            } else {
                None
            };
            let bindings = spec
                .bindings
                .iter()
                .map(|&(class, hash)| full.semantics().lookup(class, hash))
                .collect();
            eprintln!(
                "SkylineVice retained {} effect {} and technique {selector:?}",
                spec.name, entry.ordinal
            );
            *slot = Some(Arc::new(BvhSkinning {
                image: image.addr(),
                readiness,
                technique: selector,
                bindings,
            }));
        }
        let owner = slot.as_ref().context("missing BVH skinning publication")?;
        ensure!(owner.image == image.addr(), "BVH skinning image changed");
        unsafe {
            image
                .add(spec.selector)
                .write(owner.technique.unwrap_or(u8::MAX));
            for (index, id) in owner.bindings.iter().enumerate() {
                image
                    .add(spec.first_binding + index * 2)
                    .cast::<u16>()
                    .write_unaligned(id.map_or(0, SemanticId::value));
            }
        }
        Ok(1)
    })
    .unwrap_or(2)
}

/// # Safety
/// Called below the original dispatch branches with the mapped image and the
/// corresponding lane. Only a genuine stock pointer may use stock compute.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_check_startup_bvh_skinning(
    image: *const u8,
    lane: u32,
) -> u32 {
    effect_bridge_result("row 180 BVH skinning dispatch", || {
        let spec = declaration(lane)?;
        ensure!(!image.is_null(), "missing BVH skinning image");
        let stock_owner = unsafe {
            image
                .add(spec.stock_effect)
                .cast::<usize>()
                .read_unaligned()
        };
        if let Ok(full) = full_effects() {
            let slots = full
                .bvh_skinning
                .0
                .lock()
                .ok()
                .context("BVH skinning lock poisoned")?;
            if let Some(owner) = &slots[lane as usize] {
                ensure!(
                    stock_owner == 0
                        && owner.image == image.addr()
                        && std::ptr::eq(owner.readiness.catalog(), full.effect_catalogs()[1]),
                    "BVH skinning dispatch owner changed"
                );
                return Ok(1);
            }
        }
        ensure!(stock_owner != 0, "missing {} dispatch owner", spec.name);
        Ok(0)
    })
    .unwrap_or(2)
}
