//! Mounted CPU registration for the normal postfx_lut startup worker.

use sv_core::startup_guard_log::effect_bridge_result;
use sv_effects::startup_effect_db::name_hash;
use crate::startup_post_services::FullEffectCatalog;
use crate::startup_post_services::full_effects;
use super::startup_regular_context_constants::FIRST_KEY;
use sv_effects::startup_effect_readiness::EffectReadiness;
use sv_effects::startup_effect_semantics::SemanticId;
use anyhow::{Context, Result, ensure};
use std::ops::Range;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const EFFECT_NAME: &str = "postfx_lut";
const EFFECT_HASH: u32 = 0xcab9_a5fc;
const LEGACY_EFFECT: usize = 0x98b0;

const LUT_BAKE_SEMANTICS: [(u8, u32); 3] = [
    (3, 0x970b_3b01), // g_BakeLUTData
    (1, 0xed58_5ec5), // ColorLUTOutput
    FIRST_KEY,        // Regular-context constant block
];

#[derive(Clone)]
#[allow(dead_code)] // Retained by the separately wired LUT recipe producers.
pub(crate) struct PostfxLutInputs {
    image: usize,
    receiver: usize,
    catalog: Arc<FullEffectCatalog>,
    pub(crate) readiness: Arc<EffectReadiness>,
    pub(crate) parameters: Range<usize>,
    _declarations: [Option<Range<usize>>; SEMANTICS.len()],
    _bake_declarations: [Option<Range<usize>>; LUT_BAKE_SEMANTICS.len()],
    selectors: [u8; SELECTORS.len()],
    semantics: [Option<SemanticId>; SEMANTICS.len()],
}

impl PostfxLutInputs {
    /// An admitted receiver field may hold the engine's FF miss sentinel.
    #[allow(dead_code)]
    pub(crate) fn selector(&self, receiver_offset: usize) -> Option<u8> {
        SELECTORS
            .iter()
            .position(|&(offset, _)| offset == receiver_offset)
            .map(|index| self.selectors[index])
    }

    #[allow(dead_code)]
    pub(crate) fn semantic(&self, class: u8, hash: u32) -> Option<SemanticId> {
        self.catalog.semantics().lookup(class, hash)
    }
}

static POSTFX_LUT: Mutex<Option<PostfxLutInputs>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub static skylinevice_startup_postfx_lut_native: AtomicU8 = AtomicU8::new(0);

#[allow(dead_code)]
pub(crate) fn postfx_lut_inputs(image: usize, receiver: usize) -> Result<PostfxLutInputs> {
    let slot = POSTFX_LUT.lock().ok().context("postfx LUT lock poisoned")?;
    let owner = slot
        .as_ref()
        .context("missing mounted postfx_lut publication")?;
    ensure!(
        owner.image == image && owner.receiver == receiver,
        "postfx LUT receiver changed"
    );
    Ok(owner.clone())
}

/// 0 replays the original mandatory lookup, 1 performs the stock TLS pop and
/// rejoins the cookie check at 029A0D32, and 2 diagnoses invalid native inputs.
///
/// # Safety
/// The byte-checked hook at ELF 029A0784 must supply the live mapped image and
/// the genuine writable owner from RBX. The hook owns the TLS scope pop.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_postfx_lut(
    image: *const u8,
    receiver: *mut u8,
) -> u32 {
    effect_bridge_result("startup postfx_lut", || {
        ensure!(!image.is_null() && !receiver.is_null(), "missing postfx LUT owner");
        let published = unsafe { image.add(sv_core::sym!("ArenaAttachGlobal550") + 0x10000).cast::<usize>().read_unaligned() };
        if published != receiver.addr() {
            sv_core::startup_guard_log::observe_once("postfx LUT receiver", published as u64, || {
                format!("postfx LUT global holds {published:#x}, the declaration runs on {receiver:p}; continuing on the live receiver")
            });
        }
        if unsafe { receiver.add(LEGACY_EFFECT).cast::<usize>().read_unaligned() } != 0 {
            return Ok(0);
        }
        let full = full_effects()?;
        if !full.contains_effect(EFFECT_NAME) {
            return Ok(0);
        }
        let mut slot = POSTFX_LUT.lock().ok().context("postfx LUT lock poisoned")?;
        if slot.as_ref().is_some_and(|owner| {
            owner.image != image.addr() || owner.receiver != receiver.addr() || !Arc::ptr_eq(&owner.catalog, &full)
        }) {
            sv_core::startup_guard_log::observe_once("postfx LUT owner generation", receiver.addr() as u64, || {
                format!("postfx_lut declared on {receiver:p} under a new owner or generation; native owner rebuilt")
            });
            *slot = None;
        }
        if slot.is_none() {
            let readiness = full.prepare_effect(EFFECT_NAME)?;
            let effect = readiness.effect(EFFECT_NAME).context("missing mounted postfx_lut")?;
            let catalog = readiness.catalog();
            let bytes = catalog.bytes();
            ensure!(
                std::ptr::eq(catalog, full.effect_catalogs()[1])
                    && name_hash(&bytes[effect.name.clone()]) == EFFECT_HASH,
                "postfx_lut catalog identity changed"
            );
            let record = catalog.effect(EFFECT_NAME).context("missing postfx_lut record")?;
            let selectors = SELECTORS.map(|(_, hash)| {
                effect.techniques.iter()
                    .find(|row| name_hash(&bytes[row.name.clone()]) == hash)
                    .map_or(0xff, |row| row.ordinal as u8)
            });
            let declaration = |class, hash| {
                record.semantic_declarations.iter().flatten().find_map(|entry| {
                    (entry.class == class && entry.hash == hash).then(|| entry.record.clone())
                })
            };
            let semantics = SEMANTICS.map(|(class, hash, _)| full.semantics().lookup(class, hash));
            let declarations = SEMANTICS.map(|(class, hash, _)| declaration(class, hash));
            let bake_declarations = LUT_BAKE_SEMANTICS.map(|(class, hash)| declaration(class, hash));
            let parameters = record.parameters.clone();
            eprintln!(
                "SkylineVice retained mounted postfx_lut effect {}, {} passes, selectors {selectors:?}, semantics {:04x?}",
                effect.ordinal, effect.passes.len(), semantics.map(|id| id.map_or(0, SemanticId::value))
            );
            *slot = Some(PostfxLutInputs {
                image: image.addr(),
                receiver: receiver.addr(),
                catalog: full,
                readiness,
                parameters,
                _declarations: declarations,
                _bake_declarations: bake_declarations,
                selectors,
                semantics,
            });
        }
        let owner = slot.as_ref().context("missing retained postfx LUT owner")?;
        for ((offset, _), selector) in SELECTORS.into_iter().zip(owner.selectors) {
            unsafe { receiver.add(offset).write(selector) };
        }
        for ((_, _, offset), id) in SEMANTICS.into_iter().zip(owner.semantics) {
            unsafe { receiver.add(offset).cast::<u16>().write_unaligned(id.map_or(0, SemanticId::value)) };
        }
        skylinevice_startup_postfx_lut_native.store(1, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}

/// Detach the engine receiver before its original free. Downstream clones
/// retain the mounted stage catalog until their last CPU or GPU use.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_postfx_lut(
    image: usize,
    receiver: usize,
) -> bool {
    effect_bridge_result("retire postfx LUT owner", || {
        let mut slot = POSTFX_LUT.lock().ok().context("postfx LUT lock poisoned")?;
        if let Some(owner) = &*slot {
            if owner.receiver != receiver {
                // Another receiver is freed; the native owner stays with its own receiver.
                let native = owner.receiver;
                sv_core::startup_guard_log::observe_once("postfx LUT retire of another receiver", receiver as u64, || {
                    format!("postfx LUT receiver {receiver:#x} freed, native owner is {native:#x}; kept")
                });
                let _ = image;
                return Ok(());
            }
            skylinevice_startup_postfx_lut_native.store(0, Ordering::Release);
            *slot = None;
        }
        Ok(())
    })
    .is_some()
}

// Stock publication order. Technique misses store FF and semantic misses store zero.
const SELECTORS: [(usize, u32); 22] = [
    (0x98b8, 0xe311681d),
    (0x98b9, 0xb50bcdac),
    (0x98ba, 0xccad68d7),
    (0x98bb, 0x2698fa32),
    (0x98bc, 0xf535fade),
    (0x98bd, 0x86bdd059),
    (0x98be, 0xc95f4b21),
    (0x98bf, 0x71a57c47),
    (0x98c0, 0xf7ab9274),
    (0x98c1, 0xdb66cc5f),
    (0x98c2, 0xd1b66146),
    (0x98c3, 0x885d330e),
    (0x98c4, 0xb11e6ca8),
    (0x98cb, 0xfa48cc28),
    (0x98cc, 0x20e89a31),
    (0x98cd, 0xb5a1e3f4),
    (0x98c5, 0xfb63f763),
    (0x98c6, 0xf44e35af),
    (0x98c7, 0xa64dfd93),
    (0x98c8, 0xa1533e32),
    (0x98c9, 0xe47ba4f3),
    (0x98ca, 0xa6657f3c),
];

const SEMANTICS: [(u8, u32, usize); 24] = [
    (0, 0x11682b79, 0x98ce),
    (0, 0x2391cfcc, 0x98d0),
    (0, 0x0b321f09, 0x98d2),
    (0, 0x13f83095, 0x98d4),
    (0, 0x5dbc4420, 0x98d6),
    (0, 0x789b79de, 0x98d8),
    (0, 0x409789d7, 0x98da),
    (0, 0x52592d5a, 0x98dc),
    (0, 0x9715b6d2, 0x98de),
    (0, 0xb0d4ea50, 0x98e0),
    (0, 0xf8f6aab9, 0x98e2),
    (0, 0xb2399d40, 0x98e4),
    (0, 0x146d61a6, 0x98e6),
    (0, 0xcdc7545b, 0x98e8),
    (0, 0xc01138ef, 0x98ea),
    (0, 0x793e2b4a, 0x98ec),
    (1, 0xed585ec5, 0x991e),
    (0, 0xf3b6cac3, 0x9916),
    (0, 0x5e9ff485, 0x9918),
    (0, 0xd977a97e, 0x991a),
    (3, 0x0d832d05, 0x9920),
    (3, 0x5be2f9b6, 0x9922),
    (3, 0x3f9a06d2, 0x9924),
    (3, 0xe5f44acb, 0x9926),
];
