//! avgLuminanceCompute declaration at ELF 02993C46 and sweep at 062B0250.

use sv_core::startup_guard_log::effect_bridge_result;
use crate::startup_post_services::full_effects;
use sv_effects::startup_effect_db::name_hash;
use sv_effects::startup_effect_readiness::{EffectReadiness, PassStages};
use sv_effects::startup_effect_semantics::SemanticId;
use crate::startup_display_direct::display_root;
use anyhow::{Context, Result, ensure};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const EFFECT: &str = "avgLuminanceCompute";
const TECHNIQUE: u32 = 0xb715_84aa;
const NO_TECHNIQUE: u8 = 0xff;
const PE_SHIFT: usize = 0x10000;
static RECEIVER: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row179SweepRow179SweepGlobal23") + PE_SHIFT);
const EFFECT_SLOT: usize = 0x90;
const SELECTOR_SLOT: usize = 0x98;

// Original LookupClassedFxdbSemanticId calls in publication order.
const BINDINGS: [(usize, u8, u32); 26] = [
    (0x00, 3, 0x3916_9f08),
    (0xa4, 0, 0x40d6_cb7b),
    (0xa6, 0, 0x3784_7962),
    (0x9c, 0, 0x8cd7_ea24),
    (0x9e, 0, 0x1315_d709),
    (0xa0, 0, 0xf087_ed7a),
    (0xa2, 0, 0x1ff1_115e),
    (0x9a, 0, 0xe714_702c),
    (0xa8, 0, 0x26cb_39d2),
    (0xca, 0, 0x1148_3f04),
    (0xaa, 1, 0x629c_dec0),
    (0xac, 1, 0x268b_3496),
    (0xae, 1, 0xe012_5631),
    (0xb0, 1, 0x0866_6a56),
    (0xb2, 1, 0x7250_c6b2),
    (0xb4, 1, 0x05d7_3d00),
    (0xba, 1, 0xa5fb_442f),
    (0xc0, 0, 0x13ef_a799),
    (0xc2, 0, 0x8cd7_178e),
    (0xc4, 0, 0xf557_f137),
    (0xc6, 0, 0xc3c3_552c),
    (0xc8, 0, 0xe7eb_5e33),
    (0xb6, 1, 0xfd8f_6af7),
    (0xb8, 1, 0xe802_7ebd),
    (0xbc, 1, 0x4453_e49c),
    (0xbe, 1, 0xd43e_2341),
];

#[derive(Clone, Copy)]
#[allow(dead_code)] // Consumed by the corresponding frame producer.
struct Configuration {
    destination: usize,
    pass: usize,
    state: [u8; 16],
}

struct Publication {
    image: usize,
    effect: Arc<EffectReadiness>,
    selector: u8,
    bindings: [Option<SemanticId>; BINDINGS.len()],
    configurations: Option<[Configuration; 3]>,
}

static OWNER: Mutex<Option<Publication>> = Mutex::new(None);

/// Read before stock frame consumers dereference the legacy FXDB slot.
#[unsafe(no_mangle)]
pub static skylinevice_startup_avg_luminance_native: AtomicU8 = AtomicU8::new(0);

/// 0 replays the required stock call at 02993C46. 1 balances the original work
/// scope with 02993C52/57 and rejoins 02993EA4. 2 diagnoses invalid input.
///
/// # Safety
/// The checked hook runs inside the original SIL=0 branch and supplies its
/// live receiver and the mapped PE base.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_avg_luminance(
    image: *mut u8,
    receiver: usize,
) -> u32 {
    effect_bridge_result("startup average luminance declaration", || {
        ensure!(!image.is_null(), "missing average luminance image");
        if image.addr().checked_add((*RECEIVER)) != Some(receiver) {
            return Ok(0);
        }
        let receiver = unsafe { image.add((*RECEIVER)) };
        let mut active = OWNER
            .lock()
            .ok()
            .context("average luminance owner lock poisoned")?;
        if unsafe { receiver.add(EFFECT_SLOT).cast::<usize>().read_unaligned() } != 0 {
            if active.is_some() {
                sv_core::startup_guard_log::observe_once("average luminance stock owner beside native", 0, || {
                    "stock effect slot published while a native owner exists; stock continues".into()
                });
            }
            return Ok(0);
        }
        let full = full_effects()?;
        if !full.contains_effect(EFFECT) {
            if active.is_some() {
                sv_core::startup_guard_log::observe_once("average luminance unmounted beside native", 0, || {
                    "full FXDB no longer lists the effect; stock lookup continues".into()
                });
            }
            return Ok(0);
        }
        let mounted = full.effect_catalogs()[1];
        if active.as_ref().is_some_and(|owner| {
            owner.image != image.addr() || !std::ptr::eq(owner.effect.catalog(), mounted)
        }) {
            sv_core::startup_guard_log::observe_once("average luminance catalog generation", 0, || {
                "average luminance re-declared under a new generation; native owner rebuilt".into()
            });
            *active = None;
        }
        if active.is_none() {
            let effect = full.prepare_effect(EFFECT)?;
            ensure!(
                std::ptr::eq(effect.catalog(), mounted),
                "average luminance requires full FXDB"
            );
            let entry = effect
                .effect(EFFECT)
                .context("missing mounted average luminance")?;
            let bytes = effect.catalog().bytes();
            let row = entry
                .techniques
                .iter()
                .find(|row| name_hash(&bytes[row.name.clone()]) == TECHNIQUE);
            let selector = if let Some(row) = row {
                ensure!(
                    row.ordinal < usize::from(NO_TECHNIQUE),
                    "average luminance selector exceeds byte range"
                );
                row.ordinal as u8
            } else {
                NO_TECHNIQUE
            };
            let bindings = BINDINGS.map(|(_, class, hash)| full.semantics().lookup(class, hash));
            *active = Some(Publication {
                image: image.addr(),
                effect,
                selector,
                bindings,
                configurations: None,
            });
        }
        let owner = active.as_ref().expect("average luminance owner prepared");
        unsafe {
            receiver.add(SELECTOR_SLOT).write(owner.selector);
            for ((offset, _, _), binding) in BINDINGS.iter().zip(owner.bindings) {
                receiver
                    .add(*offset)
                    .cast::<u16>()
                    .write_unaligned(binding.map_or(0, SemanticId::value).to_le());
            }
        }
        skylinevice_startup_avg_luminance_native.store(1, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}

/// At 062B0278, 0 replays the stock first header load. 1 rejoins 062B0432
/// with the stock canary pointer restored in RCX. 2 diagnoses missing inputs.
///
/// # Safety
/// The checked sweep supplies the original callback receiver. The stock
/// display roots and default state IDs are live for the callback.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_startup_avg_luminance(
    image: *const u8,
    receiver: usize,
) -> u32 {
    effect_bridge_result("startup average luminance configurations", || {
        ensure!(!image.is_null(), "missing average luminance image");
        if image.addr().checked_add((*RECEIVER)) != Some(receiver) {
            return Ok(0);
        }
        let mut active = OWNER
            .lock()
            .ok()
            .context("average luminance owner lock poisoned")?;
        let Some(owner) = active.as_mut() else {
            return Ok(0);
        };
        let read_format = |slot| -> Result<u8> {
            if let Some(root) = display_root(image, slot)? {
                return Ok(root.engine_format());
            }
            let header = unsafe {
                image
                    .add(slot + PE_SHIFT)
                    .cast::<*const u8>()
                    .read_unaligned()
            };
            ensure!(
                !header.is_null(),
                "missing average luminance display root at ELF {slot:#x}"
            );
            Ok(unsafe { header.add(0x13).read() })
        };
        let quarter = read_format(sv_core::sym!("AvgLuminanceGlobal0BF0F1E8"))?;
        let eighth = read_format(sv_core::sym!("Row179DisplayDirectRow179DisplayDirectGlobal16"))?;
        let second = read_format(sv_core::sym!("AvgLuminanceGlobal0BF0F1E0"))?;
        let alternate = read_format(sv_core::sym!("Row179DisplayDirectRow179DisplayDirectGlobal12"))?;
        let word = |elf| unsafe { image.add(elf + PE_SHIFT).cast::<u16>().read_unaligned() };
        let mut base = [0; 16];
        base[..2].copy_from_slice(&word(sv_core::sym!("StartupColorMaskAllStateId")).to_le_bytes());
        base[2..4].copy_from_slice(&word(sv_core::sym!("WitnessR25WitnessGenG174")).to_le_bytes());
        base[4] = unsafe { image.add(sv_core::sym!("AvgLuminanceSkylinevicePublishStartupAvgLuminanceImageOperand1") + PE_SHIFT).read() };
        base[5..7].copy_from_slice(&0x0400_u16.to_le_bytes());
        let effect = owner
            .effect
            .effect(EFFECT)
            .context("missing mounted average luminance")?;
        let configuration = |variation, destination, formats: [u8; 2]| -> Result<Configuration> {
            let pass = effect
                .pass(usize::from(owner.selector), variation)
                .with_context(|| format!("missing average luminance variation {variation}"))?;
            ensure!(
                matches!(
                    pass.stages,
                    PassStages::Graphics {
                        fragment: Some(_),
                        ..
                    }
                ),
                "average luminance variation {variation} changed stage family"
            );
            let mut state = base;
            state[7..9].copy_from_slice(&formats);
            Ok(Configuration {
                destination,
                pass: pass.ordinal,
                state,
            })
        };
        owner.configurations = Some([
            configuration(19, 0x398, [quarter, 0])?,
            configuration(20, 0x3a0, [eighth, second])?,
            configuration(21, 0x3a8, [alternate, 0])?,
        ]);
        Ok(1)
    })
    .unwrap_or(2)
}

/// At the receiver's stock effect clear, 0 is cold, 1 retired, and 2 diagnoses
/// an invalid owner. Both successful paths replay the clear at 03866006.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_avg_luminance(image: usize) -> u32 {
    effect_bridge_result("startup average luminance retirement", || {
        ensure!(image != 0, "missing average luminance retirement image");
        let mut active = OWNER
            .lock()
            .ok()
            .context("average luminance owner lock poisoned")?;
        let Some(owner) = active.as_ref() else {
            return Ok(0);
        };
        let _ = owner;
        let retired = active.take();
        skylinevice_startup_avg_luminance_native.store(0, Ordering::Release);
        drop(active);
        drop(retired);
        Ok(1)
    })
    .unwrap_or(2)
}
