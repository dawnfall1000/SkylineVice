//! Catalog and buffer-slot declarations for the ped skinning startup owner.

use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::{EffectReadiness, PassStages};
use crate::startup_effect_semantics::SemanticId;
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_output::startup_full_effect_mount::FullEffectCatalog;
use crate::startup_output::startup_full_effect_mount::full_effects;
use anyhow::{Context, Result, ensure};
use std::ops::Range;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const EFFECT_NAME: &str = "ped_skinning_cs";
const EFFECT_HASH: u32 = 0x7409_d8c0;
const EFFECT: usize = 0x0b11_cb10;
const SELECTORS: usize = EFFECT + 8;
const PARAMETER: usize = EFFECT + 0x20;
const PRECEDING_SEMANTIC: usize = 0x0c03_efb0;
const TECHNIQUES: [u32; 3] = [0x9d6b_b3b4, 0x2fb4_5bdf, 0x6f45_777c];
const BUFFER_SEMANTICS: [(u8, u32); 4] = [
    (1, 0xf5a5_281c),
    (0, 0x3450_b596),
    (1, 0xa3a2_3411),
    (0, 0x580d_0575),
];

#[derive(Clone, Copy)]
#[allow(dead_code)] // Read when the corresponding typed buffer-slot operations are admitted.
pub(crate) struct RegisteredSlot {
    pub(crate) hash: u32,
    pub(crate) kind: u8,
    pub(crate) flags: u8,
}

// ELF 02F38DC0 writes these fields before publishing the legacy pool object.
// The binding or backing store enters through later calls at the consumer.
const SLOTS: [RegisteredSlot; 5] = [
    RegisteredSlot {
        hash: 0x2688_a559,
        kind: 1,
        flags: 2,
    },
    RegisteredSlot {
        hash: 0x0372_e00c,
        kind: 2,
        flags: 1,
    },
    RegisteredSlot {
        hash: 0x5cd2_85e0,
        kind: 1,
        flags: 2,
    },
    RegisteredSlot {
        hash: 0x3df4_5a62,
        kind: 2,
        flags: 1,
    },
    RegisteredSlot {
        hash: 0xa217_84a7,
        kind: 1,
        flags: 2,
    },
];

#[allow(dead_code)] // Retained by later skinning dispatch and native resource consumers.
pub(crate) struct PedSkinning {
    image: usize,
    generation: Arc<FullEffectCatalog>,
    pub(crate) readiness: Arc<EffectReadiness>,
    pub(crate) selectors: [u8; 3],
    pub(crate) passes: [Option<Range<usize>>; 3],
    pub(crate) parameter: Option<SemanticId>,
    pub(crate) buffer_semantics: [Option<SemanticId>; 4],
    pub(crate) slots: [RegisteredSlot; 5],
}

static PED_SKINNING: Mutex<Option<Arc<PedSkinning>>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub static skylinevice_startup_ped_skinning_native: AtomicU8 = AtomicU8::new(0);

#[allow(dead_code)] // Used by the later resource and compute paths.
pub(crate) fn ped_skinning(image: usize) -> Result<Arc<PedSkinning>> {
    let active = PED_SKINNING
        .lock()
        .ok()
        .context("ped skinning lock poisoned")?;
    let owner = active
        .as_ref()
        .context("missing ped skinning startup owner")?;
    ensure!(owner.image == image, "ped skinning image changed");
    Ok(Arc::clone(owner))
}

type ComputeSelections<const N: usize> = ([u8; N], [Option<Range<usize>>; N]);

fn prepare_compute<const N: usize>(
    readiness: &EffectReadiness,
    name: &str,
    keys: [u32; N],
    workgroup: [u16; 3],
) -> Result<ComputeSelections<N>> {
    let effect = readiness
        .effect(name)
        .context("missing mounted compute effect")?;
    let bytes = readiness.catalog().bytes();
    let mut selectors = [0xff; N];
    let mut passes = std::array::from_fn(|_| None);
    for (index, hash) in keys.into_iter().enumerate() {
        let Some(row) = effect
            .techniques
            .iter()
            .find(|row| name_hash(&bytes[row.name.clone()]) == hash)
        else {
            continue;
        };
        selectors[index] = row.ordinal as u8;
        if selectors[index] == 0xff {
            continue;
        }
        for pass in &effect.passes[row.passes.clone()] {
            let PassStages::Compute(stage) = pass.stages else {
                anyhow::bail!("selector {hash:08x} has a non-compute pass");
            };
            let compute = readiness
                .stage(stage)
                .and_then(|stage| stage.program.as_ref())
                .and_then(|program| program.reflection.compute.as_ref())
                .context("missing compute metadata")?;
            ensure!(
                compute.workgroup == workgroup,
                "unexpected compute workgroup"
            );
        }
        passes[index] = Some(row.passes.clone());
    }
    Ok((selectors, passes))
}

impl PedSkinning {
    fn prepare(image: usize, generation: Arc<FullEffectCatalog>) -> Result<Self> {
        let readiness = generation.prepare_effect(EFFECT_NAME)?;
        let effect = readiness
            .effect(EFFECT_NAME)
            .context("missing ped skinning readiness")?;
        let catalog = readiness.catalog();
        let bytes = catalog.bytes();
        ensure!(
            std::ptr::eq(catalog, generation.effect_catalogs()[1])
                && name_hash(&bytes[effect.name.clone()]) == EFFECT_HASH,
            "unexpected mounted ped skinning identity"
        );
        let (selectors, passes) = prepare_compute(&readiness, EFFECT_NAME, TECHNIQUES, [32, 1, 1])?;
        let registry = generation.semantics();
        let parameter = registry.lookup(3, 0x8e51_b80f);
        let buffer_semantics = BUFFER_SEMANTICS.map(|(class, hash)| registry.lookup(class, hash));
        eprintln!(
            "SkylineVice retained ped skinning effect {}, selectors {selectors:?}, parameter {:04x}, five buffer slots",
            effect.ordinal,
            parameter.map_or(0, SemanticId::value)
        );
        Ok(Self {
            image,
            generation,
            readiness,
            selectors,
            passes,
            parameter,
            buffer_semantics,
            slots: SLOTS,
        })
    }
}

/// 0 replays the mandatory original lookup, 1 rejoins before the separate
/// resource descriptors at ELF 05B990D1, and 2 diagnoses invalid input.
///
/// # Safety
/// The byte-checked hook at ELF 05B98FA0 supplies the mapped title image with
/// its original writable publication cells.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_ped_skinning(image: *mut u8) -> u32 {
    effect_bridge_result("startup ped skinning", || {
        ensure!(!image.is_null(), "missing guarded ped skinning image");
        if unsafe { image.add(EFFECT).cast::<usize>().read_unaligned() } != 0 {
            return Ok(0);
        }
        let generation = full_effects()?;
        if !generation.contains_effect(EFFECT_NAME) {
            return Ok(0);
        }
        let mut active = PED_SKINNING
            .lock()
            .ok()
            .context("ped skinning lock poisoned")?;
        let owner = match &*active {
            Some(owner) => {
                ensure!(
                    owner.image == image.addr() && Arc::ptr_eq(&owner.generation, &generation),
                    "ped skinning catalog changed before retirement"
                );
                Arc::clone(owner)
            }
            None => Arc::new(PedSkinning::prepare(image.addr(), generation)?),
        };
        let preceding = owner.generation.semantics().lookup(0, 0x2737_f80b);
        unsafe {
            image
                .add(SELECTORS)
                .cast::<[u8; 3]>()
                .write(owner.selectors);
            image
                .add(PARAMETER)
                .cast::<u16>()
                .write_unaligned(owner.parameter.map_or(0, SemanticId::value));
            image
                .add(PRECEDING_SEMANTIC)
                .cast::<u16>()
                .write_unaligned(preceding.map_or(0, SemanticId::value));
        }
        *active = Some(owner);
        skylinevice_startup_ped_skinning_native.store(1, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}

/// Releases this owner at the last of the five stock slot resets, ELF 05B9C184.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_ped_skinning(image: usize) -> u32 {
    effect_bridge_result("retire startup ped skinning", || {
        let mut active = PED_SKINNING
            .lock()
            .ok()
            .context("ped skinning lock poisoned")?;
        if let Some(owner) = &*active {
            ensure!(
                owner.image == image,
                "ped skinning retirement image changed"
            );
            skylinevice_startup_ped_skinning_native.store(0, Ordering::Release);
            *active = None;
        }
        Ok(1)
    })
    .unwrap_or(2)
}

const PROCESSING_NAME: &str = "ped_skin_processing";
const PROCESSING_EFFECT: usize = 0x0c38_aaf8;
const PROCESSING_PARAM_COUNT: usize = 8;
static PROCESSING_PARAMS: std::sync::LazyLock<[(u8, u32, usize); PROCESSING_PARAM_COUNT]> =
    std::sync::LazyLock::new(|| [
    (3, 0x124c_2194, 0x0c38_ab04),
    (3, 0x881f_3068, 0x0c38_ab02),
    (0, 0x1dd4_3b38, 0x0c38_ab06),
    (0, 0x0bf3_c41c, 0x0c38_ab08),
    (0, 0x76f8_d61d, 0x0c38_ab0a),
    (0, 0x64cd_cf0b, 0x0c38_ab0c),
    (0, 0x714d_fdc6, 0x0c38_ab0e),
    (1, 0x240d_4738, (sv_core::sym!("Row181EffectsLiveOutGlobal33") as _)),
]);

#[allow(dead_code)] // The retained inputs are selected by the later sun-tan dispatch.
pub(crate) struct PedSkinProcessing {
    image: usize,
    generation: Arc<FullEffectCatalog>,
    pub(crate) readiness: Arc<EffectReadiness>,
    pub(crate) selectors: [u8; 2],
    pub(crate) passes: [Option<Range<usize>>; 2],
    pub(crate) parameters: [Option<SemanticId>; PROCESSING_PARAM_COUNT],
}

// ELF 0C37AAF8 borrows from the mounted generation. The ped-skinning slot
// destructor does not retire this separate declaration.
static PROCESSING: Mutex<Option<Arc<PedSkinProcessing>>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub static skylinevice_startup_ped_skin_processing_native: AtomicU8 = AtomicU8::new(0);

#[allow(dead_code)] // Used by the later compute dispatch.
pub(crate) fn ped_skin_processing(image: usize) -> Result<Arc<PedSkinProcessing>> {
    let active = PROCESSING
        .lock()
        .ok()
        .context("ped skin processing lock poisoned")?;
    let owner = active
        .as_ref()
        .context("missing ped skin processing owner")?;
    ensure!(owner.image == image, "ped skin processing image changed");
    Ok(Arc::clone(owner))
}

/// 0 replays the mandatory original lookup, 1 resumes the stock context-table
/// lookups at ELF 02992514, and 2 diagnoses invalid input.
///
/// # Safety
/// The byte-checked hook at ELF 02992411 supplies the mapped title image with
/// its original writable publication cells.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_ped_skin_processing(
    image: *mut u8,
) -> u32 {
    effect_bridge_result("startup ped skin processing", || {
        ensure!(
            !image.is_null(),
            "missing guarded ped skin processing image"
        );
        if unsafe {
            image
                .add(PROCESSING_EFFECT)
                .cast::<usize>()
                .read_unaligned()
        } != 0
        {
            return Ok(0);
        }
        let generation = full_effects()?;
        if !generation.contains_effect(PROCESSING_NAME) {
            return Ok(0);
        }
        let mut active = PROCESSING
            .lock()
            .ok()
            .context("ped skin processing lock poisoned")?;
        let owner = match &*active {
            Some(owner) => {
                ensure!(
                    owner.image == image.addr() && Arc::ptr_eq(&owner.generation, &generation),
                    "ped skin processing catalog changed"
                );
                Arc::clone(owner)
            }
            None => {
                let readiness = generation.prepare_effect(PROCESSING_NAME)?;
                ensure!(
                    std::ptr::eq(readiness.catalog(), generation.effect_catalogs()[1]),
                    "unexpected mounted ped skin processing source"
                );
                let (selectors, passes) = prepare_compute(
                    &readiness,
                    PROCESSING_NAME,
                    [0x6fb2_9426, 0x9ed1_a68d],
                    [8, 8, 1],
                )?;
                let parameters = PROCESSING_PARAMS
                    .map(|(class, hash, _)| generation.semantics().lookup(class, hash));
                eprintln!("SkylineVice retained ped skin processing selectors {selectors:?}");
                Arc::new(PedSkinProcessing {
                    image: image.addr(),
                    generation,
                    readiness,
                    selectors,
                    passes,
                    parameters,
                })
            }
        };
        unsafe {
            image
                .add(PROCESSING_EFFECT + 8)
                .cast::<[u8; 2]>()
                .write(owner.selectors);
        }
        for ((_, _, rva), parameter) in PROCESSING_PARAMS.iter().copied().zip(owner.parameters) {
            unsafe {
                image
                    .add(rva)
                    .cast::<u16>()
                    .write_unaligned(parameter.map_or(0, SemanticId::value));
            }
        }
        *active = Some(owner);
        skylinevice_startup_ped_skin_processing_native.store(1, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}
