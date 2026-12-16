//! CPU publications in the retail BlurFilters initializer.

use sv_core::startup_guard_log::effect_bridge_result;
use sv_effects::startup_effect_db::name_hash;
use crate::startup_post_services::FullEffectCatalog;
use crate::startup_post_services::full_effects;
use super::startup_row180_passtables::{EffectMount, publish_retained};
use sv_effects::startup_effect_readiness::EffectReadiness;
use sv_effects::startup_effect_semantics::SemanticId;
use anyhow::{Context, Result, ensure};
use std::ops::Range;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const EFFECT_NAME: &str = "BlurFilters";
const EFFECT_KEY: u32 = 0x1bcc_250f;
static RECEIVER: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailBlurFiltersOwner") + 0x10000);
const PARENT_COLOR: [u8; 68] = parent_color();

const SEMANTICS: [(u8, u32, usize); 11] = [
    (0, 0xca91_60ac, 0x1a6),
    (0, 0x0e37_38bb, 0x1a8),
    (0, 0xb91f_838f, 0x1aa),
    (0, 0xace3_726d, 0x1ac),
    (1, 0x8699_56da, 0x1ae),
    (0, 0xea2c_7fd4, 0x1a4),
    (0, 0x9753_9ddb, 0x1b0),
    (3, 0x0c22_b4dd, 0x1b2),
    (3, 0x39c1_323b, 0x1b4),
    (0, 0xb211_e8eb, 0x1b6),
    (0, 0xe201_c5a3, 0x1b8),
];

struct BlurEffect {
    receiver: usize,
    catalog: Arc<FullEffectCatalog>,
    mount: EffectMount,
    _parameters: Range<usize>,
    _declarations: [Option<Range<usize>>; SEMANTICS.len()],
    semantics: [Option<SemanticId>; SEMANTICS.len()],
    selectors: [u8; SELECTORS.len()],
    color: Option<[u8; 68]>,
}

// The title receiver borrows the shader catalog and fixed state. Its buffer
// handles have independent lifetime and are not represented by this owner.
static BLUR: Mutex<Option<BlurEffect>> = Mutex::new(None);

/// 03944BD0 owns the readiness until receiver retirement at 04499483.
/// Snapshot only the live receiver. Never mount or publish from a reader.
pub(crate) fn effect_mount(image: usize) -> Option<EffectMount> {
    BLUR.lock().ok()?.as_ref()?.mount.snapshot_for(image)
}

#[unsafe(no_mangle)]
pub static skylinevice_startup_blur_effect_native: AtomicU8 = AtomicU8::new(0);

#[allow(dead_code)] // The scoped CPU warmup consumer follows this producer.
pub(crate) struct BlurRecipeInputs {
    pub(crate) receiver: usize,
    pub(crate) readiness: Arc<EffectReadiness>,
    pub(crate) color_key: [u8; 68],
    selectors: [u8; SELECTORS.len()],
}

impl BlurRecipeInputs {
    #[allow(dead_code)]
    pub(crate) fn selector(&self, receiver_offset: usize) -> Option<u8> {
        let index = SELECTORS
            .iter()
            .position(|&(offset, _)| offset == receiver_offset)?;
        Some(self.selectors[index])
    }
}

#[allow(dead_code)]
pub(crate) fn blur_recipe_inputs() -> Result<BlurRecipeInputs> {
    let owner = BLUR.lock().ok().context("blur effect lock poisoned")?;
    let owner = owner.as_ref().context("missing BlurFilters registration")?;
    Ok(BlurRecipeInputs {
        receiver: owner.receiver,
        readiness: Arc::clone(&owner.mount.readiness),
        color_key: owner
            .color
            .context("missing BlurFilters parent color publication")?,
        selectors: owner.selectors,
    })
}

/// 0 replays the original effect lookup, 1 performs the TLS epilogue and
/// rejoins at the buffer prefix, and 2 diagnoses rejected native inputs.
///
/// # Safety
/// The byte-checked hook at ELF 03944C62 must supply the pinned image and
/// the genuine writable owner from R14. The hook owns the TLS scope pop.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_blur_effect(
    image: *const u8,
    receiver: *mut u8,
) -> u32 {
    effect_bridge_result("startup BlurFilters", || {
        ensure!(!image.is_null() && !receiver.is_null(), "missing BlurFilters owner");
        let published = unsafe { image.add((*RECEIVER)).cast::<usize>().read_unaligned() };
        if published != receiver.addr() {
            sv_core::startup_guard_log::observe_once("BlurFilters receiver", published as u64, || {
                format!("BlurFilters global holds {published:#x}, the initializer runs on {:#x}; continuing on the live receiver", receiver.addr())
            });
        }
        if unsafe { receiver.cast::<usize>().read_unaligned() } != 0 {
            return Ok(0);
        }
        let full = full_effects()?;
        if !full.contains_effect(EFFECT_NAME) {
            return Ok(0);
        }
        let mut slot = BLUR.lock().ok().context("blur effect lock poisoned")?;
        if slot.as_ref().is_some_and(|owner| {
            image.addr() != owner.mount.image
                || receiver.addr() != owner.receiver
                || !Arc::ptr_eq(&full, &owner.catalog)
        }) {
            sv_core::startup_guard_log::observe_once("BlurFilters owner generation", receiver.addr() as u64, || {
                format!("BlurFilters initializer re-entered on receiver {:#x} without retirement; native owner rebuilt", receiver.addr())
            });
            *slot = None;
        }
        if slot.is_none() {
            let readiness = full.prepare_effect(EFFECT_NAME)?;
            let effect = readiness.effect(EFFECT_NAME).context("missing mounted BlurFilters")?;
            let catalog = readiness.catalog();
            let bytes = catalog.bytes();
            ensure!(
                std::ptr::eq(catalog, full.effect_catalogs()[1])
                    && name_hash(&bytes[effect.name.clone()]) == EFFECT_KEY,
                "BlurFilters effect identity changed"
            );
            let record = catalog.effect(EFFECT_NAME).context("missing BlurFilters record")?;
            let selectors = SELECTORS.map(|(_, hash)| {
                if hash == 0 {
                    return 0xff;
                }
                effect.techniques.iter()
                    .find(|row| name_hash(&bytes[row.name.clone()]) == hash)
                    .map_or(0xff, |row| row.ordinal as u8)
            });
            let semantics = SEMANTICS.map(|(class, hash, _)| full.semantics().lookup(class, hash));
            let declarations = SEMANTICS.map(|(class, hash, _)| {
                record.semantic_declarations.iter().flatten().find_map(|declaration| {
                    (declaration.class == class && declaration.hash == hash)
                        .then(|| declaration.record.clone())
                })
            });
            let parameters = record.parameters.clone();
            eprintln!(
                "SkylineVice retained mounted BlurFilters effect {}, {} techniques, {} passes, semantics {:04x?}, selectors {:?}",
                effect.ordinal, effect.techniques.len(), effect.passes.len(),
                semantics.map(|id| id.map_or(0, SemanticId::value)), selectors
            );
            // Only a new registration takes BLUR -> pass-table OWNER. The
            // latter assigns identities without calling into the blur owner.
            let mount = publish_retained(image.addr(), readiness)?;
            *slot = Some(BlurEffect {
                receiver: receiver.addr(),
                catalog: full,
                mount,
                _parameters: parameters,
                _declarations: declarations,
                semantics,
                selectors,
                color: None,
            });
        }
        let owner = slot.as_ref().context("missing retained BlurFilters effect")?;
        for ((_, _, offset), id) in SEMANTICS.into_iter().zip(owner.semantics) {
            unsafe { receiver.add(offset).cast::<u16>().write_unaligned(id.map_or(0, SemanticId::value)) };
        }
        for ((offset, hash), selector) in SELECTORS.into_iter().zip(owner.selectors) {
            unsafe {
                receiver.add(offset + 4).cast::<u32>().write_unaligned(hash);
                receiver.add(offset).write(selector);
            }
        }
        skylinevice_startup_blur_effect_native.store(1, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}

/// 0 replays the parent color interner, 1 retains the verified native key
/// and rejoins before the cookie check, and 2 diagnoses a rejected input.
///
/// # Safety
/// The byte-checked hook at ELF 03944BA0 must pass RBX as the receiver and
/// the 68-byte original stack key from RDI.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_blur_color(
    _image: *const u8,
    receiver: *const u8,
    original_key: *const u8,
) -> u32 {
    effect_bridge_result("startup BlurFilters color", || {
        if skylinevice_startup_blur_effect_native.load(Ordering::Acquire) == 0 {
            return Ok(0);
        }
        ensure!(
            !original_key.is_null(),
            "missing BlurFilters parent color input"
        );
        let mut owner = BLUR.lock().ok().context("blur effect lock poisoned")?;
        let owner = owner.as_mut().context("missing native BlurFilters owner")?;
        if owner.receiver != receiver.addr() {
            // The color interner runs on another receiver than the declared one: let stock intern it.
            sv_core::startup_guard_log::observe_once("BlurFilters color receiver", receiver.addr() as u64, || {
                format!("BlurFilters parent color on receiver {:#x}, native owner is {:#x}; stock interner runs", receiver.addr(), owner.receiver)
            });
            return Ok(0);
        }
        // The constructor at 039449F0 leaves +8 uninitialized. The original
        // parent first writes that u16 at 03944BA5 after interning the key.
        // Native ownership comes from the registered receiver and its key.
        let key = unsafe { original_key.cast::<[u8; 68]>().read_unaligned() };
        if key != PARENT_COLOR {
            sv_core::startup_guard_log::observe_once("BlurFilters parent color key", u64::from(key[11]), || {
                format!("BlurFilters parent color key {key:02x?} differs from the retail key; retained as given")
            });
        }
        owner.color = Some(key);
        Ok(1)
    })
    .unwrap_or(2)
}

/// Detach the CPU publication at ELF 04499483 before the stock receiver free
/// at 0449949D. 0 means no native publication, 1 means detached, and 2 diagnoses
/// a mismatched receiver or registry failure.
/// A consumer that already cloned readiness retains its mounted generation.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_blur_effect(
    _image: usize,
    receiver: usize,
) -> u32 {
    effect_bridge_result("retire startup BlurFilters", || {
        let mut slot = BLUR.lock().ok().context("blur effect lock poisoned")?;
        let Some(owner) = slot.as_ref() else { return Ok(0) };
        if receiver != owner.receiver {
            // Another receiver is freed; the native owner stays with its own receiver.
            sv_core::startup_guard_log::observe_once("BlurFilters retire receiver", receiver as u64, || {
                format!("BlurFilters receiver {receiver:#x} freed, native owner is {:#x}; kept", owner.receiver)
            });
            return Ok(0);
        }
        skylinevice_startup_blur_effect_native.store(0, Ordering::Release);
        let retired = slot.take();
        drop(slot);
        drop(retired);
        Ok(1)
    })
    .unwrap_or(2)
}

const fn parent_color() -> [u8; 68] {
    let target = [0, 2, 1, 1, 2, 1, 1, 15];
    let mut key = [0; 68];
    let mut offset = 4;
    while offset < key.len() {
        key[offset] = target[(offset - 4) % 8];
        offset += 1;
    }
    key[11] = 7;
    key
}

// Selector and following name hash stores in retail instruction order.
const SELECTORS: [(usize, u32); 51] = [
    (0x014, 0xc5eff7db),
    (0x044, 0x9ae23398),
    (0x04c, 0x12c2bf49),
    (0x054, 0x11e04bce),
    (0x05c, 0x66541dc4),
    (0x01c, 0x25f63b35),
    (0x064, 0xda1be5da),
    (0x00c, 0x00000000),
    (0x034, 0x63a88a97),
    (0x03c, 0x741a91b8),
    (0x06c, 0x2ceac903),
    (0x074, 0x1d7c2bfa),
    (0x07c, 0x7cac15f7),
    (0x084, 0x82080ded),
    (0x08c, 0xf80d1875),
    (0x094, 0x81751f67),
    (0x09c, 0xeeb23c62),
    (0x0a4, 0x411b93c3),
    (0x0ac, 0xc4d2221d),
    (0x0b4, 0x09081a34),
    (0x0bc, 0x0c229eb4),
    (0x0c4, 0xd47468c4),
    (0x0cc, 0x9de3631c),
    (0x0d4, 0x6bb28242),
    (0x0dc, 0x198da8a0),
    (0x0e4, 0xc5f9be06),
    (0x0ec, 0xc2aa9187),
    (0x0f4, 0xadcaefc6),
    (0x0fc, 0xa921aba6),
    (0x104, 0x26b48b00),
    (0x10c, 0x05d3d06f),
    (0x114, 0x05681ea7),
    (0x11c, 0xe87dc549),
    (0x15c, 0xf6ea5d64),
    (0x124, 0xb33bc983),
    (0x164, 0xe7f64f14),
    (0x12c, 0x83deda3d),
    (0x16c, 0x1140d744),
    (0x134, 0xc5878221),
    (0x174, 0xeaf077bf),
    (0x13c, 0x2d0a9208),
    (0x144, 0x3ff9a45b),
    (0x14c, 0x3ca37e6a),
    (0x154, 0xc34fa52d),
    (0x024, 0x9dd41fa1),
    (0x17c, 0x07add652),
    (0x02c, 0x00000000),
    (0x184, 0x0c4f446d),
    (0x18c, 0xcecaa54f),
    (0x194, 0x901ee1a7),
    (0x19c, 0x17dac44c),
];
