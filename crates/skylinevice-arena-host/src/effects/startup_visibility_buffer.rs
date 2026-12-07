//! CPU registration for the retail visibility-buffer startup producer.

use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_effect_semantics::SemanticId;
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_output::startup_full_effect_mount::FullEffectCatalog;
use crate::startup_output::startup_full_effect_mount::full_effects;
use anyhow::{Context, ensure};
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicU8, Ordering};

#[unsafe(no_mangle)]
pub static skylinevice_startup_visibility_buffer_native: AtomicU8 = AtomicU8::new(0);

const EFFECT_NAME: &str = "visibility_buffer";
const EFFECT_KEY: u32 = 0x84af_01cd;
const TECHNIQUE_KEY: u32 = 0xdfff_cb6e;
static FULL_READY: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("g_retailFullModeOneFxdbReady") + 0x10000);
static STOCK_EFFECT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailVisibilityBufferLegacyEffect") + 0x10000);
static SELECTOR: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("WitnessR36C2WitnessG54") + 0x10000);
const NO_TECHNIQUE: u8 = 0xff;

// ELF 0x0411BBE4..0x0411BC22 surrounds the effect producer with three
// unconditional class-zero lookups. The addresses below are mapped PE RVAs.
static SEMANTICS: std::sync::LazyLock<[(u32, usize); 3]> =
    std::sync::LazyLock::new(|| [
    (0x9a93_1722, sv_core::sym!("VisibilityBufferSemanticCell0") + 0x10000),
    (0x4ada_f522, sv_core::sym!("VisibilityBufferSemanticCell1") + 0x10000),
    (0xe0bf_99e7, sv_core::sym!("VisibilityBufferSemanticCell2") + 0x10000),
]);
static RESET_TABLES: std::sync::LazyLock<[(usize, u8); 3]> =
    std::sync::LazyLock::new(|| [(sv_core::sym!("g_RetailVisibilityDrawOrdinalByThread") + 0x10000, 0), (sv_core::sym!("VisibilityBufferResetTable1") + 0x10000, 0), (sv_core::sym!("VisibilityBufferResetTable2") + 0x10000, 0xff)]);

struct Binding {
    image: usize,
    catalog: Arc<FullEffectCatalog>,
    _readiness: Arc<EffectReadiness>,
    semantics: [u16; 3],
}

static BINDING: Mutex<Option<Binding>> = Mutex::new(None);

/// Return 0 for stock effect lookup, 1 for the original no-technique return,
/// or 2 to stop at the missing native resource producer.
///
/// # Safety
/// Only the opcode-checked outer startup call at ELF 0x0654E577 may call this
/// entry. The mapped image must contain the original publication slots.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_visibility_buffer(image: *mut u8) -> u32 {
    effect_bridge_result("startup visibility buffer", || {
        ensure!(!image.is_null(), "missing visibility-buffer title image");
        let full = full_effects()?;
        ensure!(
            unsafe { image.add((*FULL_READY)).read() } == 1,
            "stock full FXDB ready byte is cold"
        );
        if !full.contains_effect(EFFECT_NAME) {
            return Ok(0);
        }
        ensure!(
            unsafe { image.add((*STOCK_EFFECT)).cast::<usize>().read_unaligned() } == 0,
            "visibility buffer already has a stock effect owner"
        );
        let mut slot = BINDING
            .lock()
            .ok()
            .context("visibility-buffer owner lock poisoned")?;
        if let Some(binding) = &*slot {
            ensure!(
                binding.image == image.addr() && Arc::ptr_eq(&binding.catalog, &full),
                "visibility-buffer catalog changed during its lifetime"
            );
        } else {
            let readiness = full.prepare_effect(EFFECT_NAME)?;
            let effect = readiness.effect(EFFECT_NAME).context("missing linked effect")?;
            let bytes = readiness.catalog().bytes();
            ensure!(
                name_hash(&bytes[effect.name.clone()]) == EFFECT_KEY,
                "visibility-buffer effect key differs from retail"
            );
            let selector = effect.techniques.iter().find_map(|technique| {
                (name_hash(&bytes[technique.name.clone()]) == TECHNIQUE_KEY)
                    .then_some(technique.ordinal as u8)
            });
            ensure!(
                selector.is_none_or(|selector| selector == NO_TECHNIQUE),
                "visibility-buffer selector {selector:?} requires native resources at ELF 0x0411BCC4"
            );
            let semantics = SEMANTICS.map(|(hash, _)| {
                full.semantics().lookup(0, hash).map_or(0, SemanticId::value)
            });
            eprintln!(
                "SkylineVice retained mounted {EFFECT_NAME} effect {}, selector {NO_TECHNIQUE:02x}, outer semantics {semantics:04x?}",
                effect.ordinal
            );
            *slot = Some(Binding {
                image: image.addr(),
                catalog: full,
                _readiness: readiness,
                semantics,
            });
        }
        let binding = slot.as_ref().context("missing visibility-buffer owner")?;
        unsafe {
            image.add(SEMANTICS[0].1).cast::<u16>().write_unaligned(binding.semantics[0]);
            image.add(SEMANTICS[1].1).cast::<u16>().write_unaligned(binding.semantics[1]);
            for (destination, fill) in *RESET_TABLES {
                image.add(destination).cast::<[u8; 16]>().write_unaligned([fill; 16]);
            }
            // The stock miss bypasses the resource block and its six
            // conditional semantic stores at ELF 0x0411BECB..0x0411C225.
            image.add((*SELECTOR)).write(NO_TECHNIQUE);
            image.add(SEMANTICS[2].1).cast::<u16>().write_unaligned(binding.semantics[2]);
        }
        skylinevice_startup_visibility_buffer_native.store(1, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}
