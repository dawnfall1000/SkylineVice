//! CPU declaration for the row 180 BVH callback table.

use crate::startup_guard_log::effect_bridge_result;
use crate::sched::effect_services::full_effects;
use crate::startup_effect_db::EffectCatalog;
use crate::startup_effect_readiness::StageId;
use crate::startup_effect_semantics::SemanticId;
use anyhow::{Context, Result, bail, ensure};
use std::ops::Range;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, Ordering};

const EFFECT_NAME: &str = "bvh_build_callbacks";
const EFFECT_KEY: u32 = 0x7af7_4216;
const STOCK_EFFECT: usize = 0x0bdc_7cc0;
static STOCK_HASH_CAPACITY: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PedEffectMetadataStockHasEffectImageOperand1") + 0x10000);
static STOCK_HASH_ROWS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PedEffectMetadataStockHasEffectImageOperand2") + 0x10000);
const CALLBACK_FAMILY: usize = 5;
const CALLBACK_BINARY: u8 = 8;
const SEMANTIC_KEY: u32 = 0xe0bf_99e7;

// The full catalog owns the retained bytes, including the pass side table.
// The type-8 callbacks are consumed in the order [0, 1, 3, 2] at both
// configuration builders. Those builders also need live engine geometry.
struct Declaration {
    image: usize,
    _effect_ordinal: usize,
    _technique_selector: u8,
    _configuration_stages: [StageId; 4],
    _pass_records: Range<usize>,
    _pass_side_indices: [[u8; 4]; 4],
    _parameters: Range<usize>,
    _semantic: Option<SemanticId>,
}

#[derive(Default)]
pub(super) struct Registration(Mutex<Option<Declaration>>);

impl Drop for Registration {
    fn drop(&mut self) {
        let declaration = self
            .0
            .get_mut()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if declaration.is_some() {
            skylinevice_row180_bvh_callbacks_native.store(0, Ordering::Release);
        }
    }
}

/// Read before either stock effect-table dereference (ELF 01367394 or 01367933).
#[unsafe(no_mangle)]
pub static skylinevice_row180_bvh_callbacks_native: AtomicU8 = AtomicU8::new(0);

// Probe the original lookup's key table. A hit with a zero payload also
// belongs to the original lookup and its exact assertion path.
unsafe fn stock_has_effect(image: *const u8) -> Result<bool> {
    let capacity = unsafe {
        image
            .add((*STOCK_HASH_CAPACITY))
            .cast::<u32>()
            .read_unaligned()
    };
    if capacity == 0 {
        return Ok(false);
    }
    let rows = unsafe {
        image
            .add((*STOCK_HASH_ROWS))
            .cast::<*const u8>()
            .read_unaligned()
    };
    ensure!(
        capacity.is_power_of_two() && !rows.is_null(),
        "invalid stock FXDB index"
    );
    let mut hash = (EFFECT_KEY ^ (EFFECT_KEY >> 16)).wrapping_mul(0x85eb_ca6b);
    hash = (hash ^ (hash >> 13)).wrapping_mul(0xc2b2_ae35);
    let mut slot = (hash ^ (hash >> 16)) & (capacity - 1);
    for _ in 0..capacity {
        match unsafe { rows.add(slot as usize * 8).cast::<u32>().read_unaligned() } {
            EFFECT_KEY => return Ok(true),
            0 => return Ok(false),
            _ => slot = (slot + 1) & (capacity - 1),
        }
    }
    bail!("stock FXDB index has no terminating bucket for {EFFECT_NAME}")
}

fn decode_declaration(
    image: usize,
    catalog: &EffectCatalog,
    semantic: Option<SemanticId>,
) -> Result<Declaration> {
    let (effect_ordinal, effect) = catalog
        .effect_by_hash(EFFECT_KEY)
        .context("missing BVH callback effect")?;
    let bytes = catalog.bytes();
    ensure!(
        &bytes[effect.name.clone()] == EFFECT_NAME.as_bytes(),
        "BVH callback effect name changed"
    );
    // One technique, ordinal 0, name offset 1, first pass 0, pass count 4.
    ensure!(
        bytes[effect.techniques.clone()] == [1, 0, 0, 4]
            && bytes[effect.technique_names.clone()].get(1..11) == Some(b"Callbacks\0"),
        "BVH callback technique changed"
    );
    let local_stages = &effect.family_indices[CALLBACK_FAMILY];
    let (passes, tail) = bytes[effect.passes.clone()].as_chunks::<24>();
    ensure!(
        passes.len() == 4 && tail.is_empty() && local_stages == &[112, 113, 114, 115],
        "BVH callback pass or local stage table changed"
    );
    let mut stages = [StageId {
        family: CALLBACK_FAMILY as u8,
        ordinal: 0,
    }; 4];
    let mut side_indices = [[u8::MAX; 4]; 4];
    for (index, pass) in passes.iter().enumerate() {
        ensure!(
            pass[..5] == [0; 5] && usize::from(pass[5]) == index + 1,
            "unexpected BVH callback stage selector in pass {index}"
        );
        let ordinal = local_stages[index];
        let program = catalog.stages[CALLBACK_FAMILY]
            .get(ordinal as usize)
            .and_then(|stage| stage.program.as_ref())
            .context("missing mounted BVH callback program")?;
        ensure!(
            program.binary_type == CALLBACK_BINARY,
            "BVH callback binary type changed"
        );
        stages[index].ordinal = ordinal;
        side_indices[index].copy_from_slice(&pass[18..22]);
    }
    ensure!(
        side_indices == [[255, 0, 255, 255], [255, 0, 255, 255], [255; 4], [255; 4]],
        "BVH callback side-record selectors changed"
    );
    let mut declarations = effect.semantic_declarations.iter().flatten();
    let binding = declarations
        .next()
        .context("missing BVH callback semantic declaration")?;
    ensure!(
        binding.class == 0
            && binding.hash == SEMANTIC_KEY
            && binding.alternate_hash == SEMANTIC_KEY
            && declarations.next().is_none(),
        "BVH callback semantic declaration changed"
    );
    Ok(Declaration {
        image,
        _effect_ordinal: effect_ordinal,
        _technique_selector: 0,
        _configuration_stages: [stages[0], stages[1], stages[3], stages[2]],
        _pass_records: effect.passes.clone(),
        _pass_side_indices: side_indices,
        _parameters: effect.parameters.clone(),
        _semantic: semantic,
    })
}

/// 0 replays the mandatory original lookup, 1 selects the retained declaration
/// and rejoins before the two stock enable stores, and 2 diagnoses a mismatch.
///
/// # Safety
/// Only the byte-checked hook at ELF 064D41FD may supply the mapped title image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_bvh_callbacks(image: *const u8) -> u32 {
    effect_bridge_result("row 180 BVH callbacks", || {
        ensure!(!image.is_null(), "missing row 180 title image");
        let stock = unsafe {
            image.add(STOCK_EFFECT).cast::<usize>().read_unaligned() != 0
                || stock_has_effect(image)?
        };
        let Ok(full) = full_effects() else {
            ensure!(skylinevice_row180_bvh_callbacks_native.load(Ordering::Acquire) == 0,
                "BVH callback catalog disappeared");
            return Ok(0);
        };
        let mut registration = full.row180_bvh_callbacks.0.lock().ok()
            .context("BVH callback registration lock poisoned")?;
        if stock || !full.contains_effect(EFFECT_NAME) {
            ensure!(registration.is_none(), "conflicting stock and native BVH callbacks");
            return Ok(0);
        }
        if let Some(declaration) = registration.as_ref() {
            ensure!(declaration.image == image.addr(), "BVH callback image changed");
            return Ok(1);
        }
        ensure!(skylinevice_row180_bvh_callbacks_native.load(Ordering::Acquire) == 0,
            "BVH callback generation changed while registered");
        let catalog = full.effect_catalogs()[1];
        let semantic = full.semantics().lookup(0, SEMANTIC_KEY);
        let declaration = decode_declaration(image.addr(), catalog, semantic)?;
        eprintln!(
            "row 180 BVH callbacks: mounted effect {}, technique 0, callback stages [112, 113, 115, 114], semantic {:?}",
            declaration._effect_ordinal,
            semantic.map(SemanticId::value)
        );
        *registration = Some(declaration);
        skylinevice_row180_bvh_callbacks_native.store(1, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}
