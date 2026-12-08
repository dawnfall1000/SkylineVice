//! CPU selector publication for the stock indirect-lighting startup owners.

use sv_core::startup_guard_log::effect_bridge_result;
use crate::startup_post_services::full_effects;
use sv_effects::startup_effect_db::{EffectCatalog, name_hash};
use anyhow::{Context, Result, ensure};
use std::sync::atomic::{AtomicU8, Ordering};

const ELF_TO_PE: usize = 0x10000;
static BVH8: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailFxdbExtendedStageGate"));
static NATIVE_SELECTORS: AtomicU8 = AtomicU8::new(0);

pub(super) fn selectors_are_native(group: usize) -> bool {
    NATIVE_SELECTORS.load(Ordering::Acquire) & (1 << group) != 0
}

struct Selector {
    hash: u32,
    destination: usize,
}

struct Declaration {
    variants: [(&'static str, usize); 2],
    legacy_slot: usize,
    selectors: &'static [Selector],
}

const PROBES: Declaration = Declaration {
    variants: [
        ("indirect_light_probes", 0x09c5_76e2),
        ("indirect_light_probes_bvh8", 0x09c4_ff12),
    ],
    legacy_slot: 0x0b3f_2358,
    selectors: &[Selector {
        hash: 0xc7cc_7daf,
        destination: 0x0b3f_2360,
    }],
};

const DIFFUSE: Declaration = Declaration {
    variants: [
        ("indirect_diffuse_lighting", 0x09c6_8d16),
        ("indirect_diffuse_lighting_bvh8", 0x09c5_0d34),
    ],
    legacy_slot: 0x0b3f_0430,
    selectors: &[
        Selector {
            hash: 0x5541_ff88,
            destination: 0x0b3f_0438,
        },
        Selector {
            hash: 0x04a9_73a7,
            destination: 0x0b3f_0439,
        },
    ],
};

const TRACING: Declaration = Declaration {
    variants: [
        ("sr_tracing", 0x09c5_674c),
        ("sr_tracing_bvh8", 0x09c5_590c),
    ],
    legacy_slot: 0x0b3f_4648,
    selectors: &[Selector {
        hash: 0x7e20_4e39,
        destination: 0x0b3f_4658,
    }],
};

static DENOISING: std::sync::LazyLock<Declaration> =
    std::sync::LazyLock::new(|| Declaration {
    variants: [("sr_denoising", (sv_core::sym!("Row180RecipeEffectsAnchorsTable23") as _)); 2],
    legacy_slot: (sv_core::sym!("Row180PasstablesSrEffectCell") as _),
    selectors: &[Selector {
        hash: 0x147f_e5a7,
        destination: 0x0b3f_4659,
    }],
});

fn resolve(
    catalog: &EffectCatalog,
    name: &str,
    selectors: &[Selector],
) -> Result<(usize, [u8; 2])> {
    let (ordinal, effect) = catalog
        .effect_by_hash(name_hash(name.as_bytes()))
        .with_context(|| format!("mounted indirect lighting effect {name} is absent"))?;
    let bytes = catalog.bytes();
    ensure!(
        bytes[effect.name.clone()].eq_ignore_ascii_case(name.as_bytes()),
        "mounted effect name differs for {name}"
    );
    let names = &bytes[effect.technique_names.clone()];
    let mut resolved = [u8::MAX; 2];
    for (index, row) in bytes[effect.techniques.clone()].chunks_exact(4).enumerate() {
        let word = u32::from_le_bytes(row.try_into()?);
        let suffix = names
            .get((word & 0x7fff) as usize..)
            .context("indirect lighting technique name offset")?;
        let end = suffix
            .iter()
            .position(|&b| b == 0)
            .context("unterminated technique name")?;
        let hash = name_hash(&suffix[..end]);
        for (selector, value) in selectors.iter().zip(&mut resolved) {
            if hash == selector.hash && *value == u8::MAX {
                ensure!(
                    index < usize::from(u8::MAX),
                    "indirect lighting selector overflow"
                );
                *value = index as u8;
            }
        }
    }
    Ok((ordinal, resolved))
}

/// Publish only CPU technique selectors at the original effect lookup.
///
/// The checked cut passes the PE image base and the stock-selected RDI.
/// Status 0 replays the original required lookup. Status 1 leaves the original
/// object slots untouched and admits the CPU suffix up to its resource cut.
/// Status 2 takes the diagnostic stop. Resolve both SR effects before writing.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_indirect_lighting_selectors(
    image: *mut u8,
    selected_name: *const u8,
) -> u32 {
    effect_bridge_result("indirect lighting FXDB selectors", || {
        ensure!(!image.is_null(), "missing indirect lighting title image");
        let bvh8 = unsafe { image.add(ELF_TO_PE + (*BVH8)).read() } != 0;
        let selected = selected_name.addr().checked_sub(image.addr() + ELF_TO_PE);
        let (group, declarations): (usize, &[&Declaration]) =
            if selected == Some(PROBES.variants[bvh8 as usize].1) {
                (0, &[&PROBES])
            } else if selected == Some(DIFFUSE.variants[bvh8 as usize].1) {
                (1, &[&DIFFUSE])
            } else if selected == Some(TRACING.variants[bvh8 as usize].1) {
                (2, &[&TRACING, &DENOISING])
            } else {
                let rva = selected.unwrap_or(usize::MAX);
                sv_core::startup_guard_log::observe_once("indirect lighting effect selection", rva as u64, || {
                    format!("indirect lighting lookup selected effect name RVA {rva:#x} (bvh8 {bvh8}); original lookup runs")
                });
                return Ok(0);
            };
        let slot = |offset: usize| unsafe { image.add(ELF_TO_PE + offset) };
        let owned = |declaration: &Declaration| unsafe {
            slot(declaration.legacy_slot)
                .cast::<usize>()
                .read_unaligned()
                != 0
        };
        if declarations.iter().any(|declaration| owned(declaration)) {
            if selectors_are_native(group) || !declarations.iter().all(|declaration| owned(declaration)) {
                sv_core::startup_guard_log::observe_once("indirect lighting partial stock ownership", group as u64, || {
                    format!("indirect lighting group {group} has stock effect slots beside native selectors or a partial stock group; original lookup runs")
                });
            }
            return Ok(0);
        }
        let generation = full_effects()?;
        let catalog = generation.effect_catalogs()[1];
        let mut receipts = [(0, [0xff; 2]); 2];
        for (declaration, receipt) in declarations.iter().zip(&mut receipts) {
            let name = declaration.variants[bvh8 as usize].0;
            if catalog.effect(name).is_none() {
                if selectors_are_native(group) {
                    sv_core::startup_guard_log::observe_once("indirect lighting effect unmounted", group as u64, || {
                        format!("mounted {name} disappeared with native selectors published; original lookup runs")
                    });
                }
                return Ok(0);
            }
            *receipt = resolve(catalog, name, declaration.selectors)?;
        }
        for (declaration, (ordinal, values)) in declarations.iter().zip(receipts) {
            for (selector, value) in declaration.selectors.iter().zip(values) {
                unsafe { slot(selector.destination).write(value) };
            }
            let name = declaration.variants[bvh8 as usize].0;
            eprintln!(
                "SkylineVice retained {name} effect {ordinal}, selectors {:02x?}",
                &values[..declaration.selectors.len()]
            );
        }
        NATIVE_SELECTORS.fetch_or(1 << group, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}
