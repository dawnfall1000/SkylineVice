//! Row 180 instance rotation and shader binning declarations.

use crate::startup_guard_log::effect_bridge_result;
use crate::sched::effect_services::full_effects;
use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::{EffectReadiness, PassStages};
use crate::startup_effect_semantics::SemanticId;
use anyhow::{Context, ensure};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{LazyLock, Arc, Mutex};

const PE_SHIFT: usize = 0x10000;
const NO_TECHNIQUE: u8 = 0xff;

struct Declaration {
    name: &'static str,
    root: usize,
    technique: u32,
    bindings: &'static [(u8, u32)],
}

// Each pair gives the class and hash for the consecutive u16 fields at root + 0xa.
const DECLARATIONS_COUNT: usize = 2;
static DECLARATIONS: LazyLock<[Declaration; DECLARATIONS_COUNT]> = LazyLock::new(|| [
    Declaration {
        name: "instance_rotation_fixup",
        root: sv_core::sym!("Row180BinningCell0BDB7CC8"),
        technique: 0xf918_6480,
        bindings: &[(1, 0x23f9_4291), (0, 0x86af_ee40), (0, 0x5db5_df2d)],
    },
    Declaration {
        name: "shader_binning_utils",
        root: sv_core::sym!("Row180BinningCell0BDB7CD8"),
        technique: 0x9ada_5704,
        bindings: &[
            (1, 0x044b_1e76),
            (1, 0x7a4f_0ad5),
            (1, 0x4924_3a05),
            (1, 0x3bdd_9f78),
            (1, 0x4993_3ad7),
            (1, 0x3b4c_9e4a),
            (1, 0xf302_8db7),
            (1, 0x9974_8a4b),
            (1, 0xf014_5e4e),
            (1, 0x8ae3_93ee),
            (1, 0x27fa_ee67),
            (1, 0x2917_1dcb),
            (0, 0x5f57_4f86),
            (0, 0x3039_5f5c),
            (0, 0x2a9a_5996),
            (0, 0xd717_9eb6),
            (0, 0x5518_7197),
            (0, 0xbd19_3105),
            (0, 0x046e_49bd),
            (0, 0x4d9a_8619),
            (0, 0x0c0c_53c3),
            (0, 0x7a66_a18d),
            (3, 0x40f0_192f),
            (3, 0x3806_a41f),
        ],
    },
]);

struct Prepared {
    image: usize,
    _effect: Arc<EffectReadiness>,
    selector: Option<u8>,
    semantic_ids: Vec<u16>,
}

/// The legacy slots borrow the registered FXDB for the image lifetime.
/// The full catalog likewise owns the native declarations and their selectors.
#[derive(Default)]
pub(super) struct Declarations(Mutex<[Option<Prepared>; DECLARATIONS_COUNT]>);

impl Drop for Declarations {
    fn drop(&mut self) {
        let slots = self
            .0
            .get_mut()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for (index, slot) in slots.iter().enumerate() {
            if slot.is_some() {
                skylinevice_row180_binning_native.fetch_and(!(1 << index), Ordering::Release);
            }
        }
    }
}

/// Bits 0 and 1 are read before the respective stock pass-table consumers.
#[unsafe(no_mangle)]
pub static skylinevice_row180_binning_native: AtomicU8 = AtomicU8::new(0);

/// 0 runs the original required lookup, 1 has published the CPU declaration,
/// 2 diagnoses a mismatched producer or payload, and 3 publishes a binning
/// declaration with the original no-match EBX continuation.
///
/// # Safety
/// The two checked title sites supply their mapped PE base and the incoming
/// BL. The original effect-name lookup uses the title's own static name.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_binning(
    image: *mut u8,
    site: u32,
    prior_bl: u32,
) -> u32 {
    effect_bridge_result("row 180 rotation and binning declaration", || {
        let index = match site {
            candidate if candidate == sv_core::sym!("RequireRetailRow180BinningSupportEffect") as u32 => 0,
            candidate if candidate == sv_core::sym!("RequireRetailRow180GeometryBinningEffect") as u32 => 1,
            _ => anyhow::bail!("unknown row 180 declaration site {site:#x}"),
        };
        let declaration = &DECLARATIONS[index];
        ensure!(!image.is_null(), "missing row 180 image");
        let root = unsafe { image.add(declaration.root + PE_SHIFT) };
        let native_mask = 1 << index;
        if unsafe { root.cast::<usize>().read_unaligned() } != 0 {
            ensure!(
                skylinevice_row180_binning_native.load(Ordering::Acquire) & native_mask == 0,
                "conflicting stock and native owners for {}",
                declaration.name
            );
            return Ok(0);
        }
        let full = full_effects()?;
        let mut slots = full
            .row180_binning
            .0
            .lock()
            .ok()
            .context("row 180 declaration lock poisoned")?;
        let slot = &mut slots[index];
        if !full.contains_effect(declaration.name) {
            ensure!(slot.is_none(), "mounted {} disappeared", declaration.name);
            return Ok(0);
        }
        if slot.is_none() {
            let effect = full.prepare_effect(declaration.name)?;
            ensure!(
                std::ptr::eq(effect.catalog(), full.effect_catalogs()[1]),
                "{} did not come from the full FXDB",
                declaration.name
            );
            let entry = effect
                .effect(declaration.name)
                .context("missing mounted declaration")?;
            let bytes = effect.catalog().bytes();
            let row = entry
                .techniques
                .iter()
                .find(|row| name_hash(&bytes[row.name.clone()]) == declaration.technique);
            let selector = if let Some(row) = row {
                ensure!(
                    row.ordinal < usize::from(NO_TECHNIQUE),
                    "technique ordinal exceeds selector byte"
                );
                ensure!(
                    entry.passes[row.passes.clone()]
                        .iter()
                        .all(|pass| matches!(pass.stages, PassStages::Compute(_))),
                    "{} technique changed stage family",
                    declaration.name
                );
                Some(row.ordinal as u8)
            } else {
                None
            };
            *slot = Some(Prepared {
                image: image.addr(),
                _effect: effect,
                selector,
                semantic_ids: declaration
                    .bindings
                    .iter()
                    .map(|&(class, hash)| {
                        full.semantics()
                            .lookup(class, hash)
                            .map_or(0, SemanticId::value)
                    })
                    .collect(),
            });
        }
        let prepared = slot.as_ref().expect("row 180 declaration prepared");
        ensure!(
            prepared.image == image.addr(),
            "row 180 declaration image changed"
        );
        let missing_selector = if index == 0 {
            NO_TECHNIQUE
        } else {
            u8::try_from(prior_bl)?
        };
        unsafe {
            root.add(8)
                .write(prepared.selector.unwrap_or(missing_selector));
            for (index, semantic) in prepared.semantic_ids.iter().enumerate() {
                root.add(10 + 2 * index)
                    .cast::<u16>()
                    .write_unaligned(semantic.to_le());
            }
        }
        skylinevice_row180_binning_native.fetch_or(native_mask, Ordering::Release);
        Ok(if index == 1 && prepared.selector.is_none() {
            3
        } else {
            1
        })
    })
    .unwrap_or(2)
}
