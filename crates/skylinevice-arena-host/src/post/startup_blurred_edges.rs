//! BlurredEdges declaration from the mode-gated row 179 initializer.

use sv_effects::startup_effect_db::name_hash;
use sv_effects::startup_effect_readiness::EffectReadiness;
use crate::startup_output::startup_blurred_edges_configurations::BlurredEdgesConfigurations;
use sv_core::startup_guard_log::effect_bridge_result;
use crate::startup_post_services::full_effects;
use anyhow::{Context, Result, bail, ensure};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const EFFECT: &str = "BlurredEdges";
const EFFECT_HASH: u32 = 0xb563_0016;
const STOCK_EFFECT: usize = 0x0bf1_efb0;
const TECHNIQUES: [u32; 4] = [0x8056_ab7b, 0xf862_3917, 0x21a6_f373, 0x1772_2648];
const SEMANTICS: [(u8, u32); 2] = [(0, 0xca91_60ac), (3, 0xf177_a58c)];

pub(crate) struct BlurredEdges {
    image: usize,
    pub(crate) readiness: Arc<EffectReadiness>,
    pub(crate) selectors: [u8; TECHNIQUES.len()],
    pub(crate) semantic_ids: [u16; SEMANTICS.len()],
    pub(crate) configurations: Mutex<Option<BlurredEdgesConfigurations>>,
}

static OWNER: Mutex<Option<Arc<BlurredEdges>>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub static skylinevice_startup_blurred_edges_native: AtomicU8 = AtomicU8::new(0);

pub(crate) fn blurred_edges(image: usize) -> Result<Option<Arc<BlurredEdges>>> {
    let active = OWNER
        .lock()
        .ok()
        .context("BlurredEdges owner lock poisoned")?;
    if let Some(owner) = active.as_ref() {
        ensure!(owner.image == image, "BlurredEdges image changed");
    }
    Ok(active.clone())
}

// Probe the same key table as 039490C1..0394917A. Any hit leaves original
// lookup and its exact result handling in charge, including a zero record.
unsafe fn stock_has_effect(image: *const u8) -> Result<bool> {
    let capacity = unsafe { image.add((sv_core::sym!("PedEffectMetadataStockHasEffectImageOperand1") + 0x10000)).cast::<u32>().read_unaligned() };
    if capacity == 0 {
        return Ok(false);
    }
    let rows = unsafe { image.add((sv_core::sym!("PedEffectMetadataStockHasEffectImageOperand2") + 0x10000)).cast::<*const u8>().read_unaligned() };
    ensure!(
        capacity.is_power_of_two() && !rows.is_null(),
        "invalid stock FXDB index"
    );
    let mut hash = (EFFECT_HASH ^ (EFFECT_HASH >> 16)).wrapping_mul(0x85eb_ca6b);
    hash = (hash ^ (hash >> 13)).wrapping_mul(0xc2b2_ae35);
    let mut slot = (hash ^ (hash >> 16)) & (capacity - 1);
    for _ in 0..capacity {
        match unsafe { rows.add(slot as usize * 8).cast::<u32>().read_unaligned() } {
            EFFECT_HASH => return Ok(true),
            0 => return Ok(false),
            _ => slot = (slot + 1) & (capacity - 1),
        }
    }
    bail!("stock FXDB index has no terminating bucket for BlurredEdges")
}

/// # Safety
/// The byte-checked hook at ELF 0394A7EF supplies the mapped title image.
/// 0 replays the mandatory lookup. 1 uses the stock scope pop and rejoins
/// 0394A8E9. 2 diagnoses invalid preparation.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_blurred_edges(image: *mut u8) -> u32 {
    effect_bridge_result("startup BlurredEdges", || {
        ensure!(!image.is_null(), "missing BlurredEdges mapped image");
        let stock = unsafe {
            image.add(STOCK_EFFECT).cast::<usize>().read_unaligned() != 0
                || stock_has_effect(image)?
        };
        let full = if stock { None } else { full_effects().ok() };
        let mut active = OWNER.lock().ok().context("BlurredEdges owner lock poisoned")?;
        let Some(full) = full.filter(|full| full.contains_effect(EFFECT)) else {
            if active.is_some() {
                sv_core::startup_guard_log::observe_once("BlurredEdges stock beside native", u64::from(stock), || {
                    format!("BlurredEdges lookup with a native owner (stock effect present: {stock}); original lookup runs")
                });
            }
            return Ok(0);
        };

        if active.as_ref().is_some_and(|owner| {
            owner.image != image.addr()
                || !std::ptr::eq(owner.readiness.catalog(), full.effect_catalogs()[1])
        }) {
            sv_core::startup_guard_log::observe_once("BlurredEdges generation", 0, || {
                "BlurredEdges re-declared under a new catalog without retirement; native owner rebuilt".into()
            });
            *active = None;
        }
        if active.is_none() {
            let readiness = full.prepare_effect(EFFECT)?;
            let declaration = readiness.effect(EFFECT).context("missing mounted BlurredEdges readiness")?;
            let catalog = readiness.catalog();
            let bytes = catalog.bytes();
            ensure!(
                std::ptr::eq(catalog, full.effect_catalogs()[1])
                    && name_hash(&bytes[declaration.name.clone()]) == EFFECT_HASH,
                "unexpected mounted BlurredEdges identity"
            );
            let selectors = TECHNIQUES.map(|hash| {
                declaration.techniques.iter()
                    .find(|row| name_hash(&bytes[row.name.clone()]) == hash)
                    .map_or(u8::MAX, |row| row.ordinal as u8)
            });
            let semantic_ids =
                SEMANTICS.map(|(class, hash)| full.semantics().lookup(class, hash).map_or(0, |id| id.value()));
            eprintln!(
                "SkylineVice retained BlurredEdges effect {}, selectors {selectors:02x?}, semantics {semantic_ids:04x?}",
                declaration.ordinal
            );
            *active = Some(Arc::new(BlurredEdges {
                image: image.addr(), readiness, selectors, semantic_ids, configurations: Mutex::new(None),
            }));
        }
        let owner = active.as_ref().context("missing BlurredEdges publication")?;
        for (index, selector) in owner.selectors.into_iter().enumerate() {
            unsafe { image.add(STOCK_EFFECT + 8 + index).write(selector) };
        }
        for (index, id) in owner.semantic_ids.into_iter().enumerate() {
            unsafe { image.add(STOCK_EFFECT + 12 + index * 2).cast::<u16>().write_unaligned(id) };
        }
        skylinevice_startup_blurred_edges_native.store(1, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}

/// Detach the declaration at the original row teardown or the quiescent
/// globals reset. The thunk preserves the original pointer and scalar stores.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_blurred_edges(_image: usize) -> u32 {
    effect_bridge_result("retire startup BlurredEdges", || {
        let mut active = OWNER
            .lock()
            .ok()
            .context("BlurredEdges owner lock poisoned")?;
        let Some(owner) = active.as_ref() else {
            return Ok(0);
        };
        let _ = owner;
        skylinevice_startup_blurred_edges_native.store(0, Ordering::Release);
        let retired = active.take();
        drop(active);
        drop(retired);
        Ok(1)
    })
    .unwrap_or(2)
}
