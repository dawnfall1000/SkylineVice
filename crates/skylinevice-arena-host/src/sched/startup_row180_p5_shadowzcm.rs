//! Row 180's shadowZCM warmup (`064D89A6 -> 0642E6F0`).
//!
//! * `skylinevice_row180_p5_shadowzcm_guard`: opt-in diagnostic at the two
//!   wrapper loads (`0642E807`, `0642E8C3`); never claims the recipe ran.
//! * `skylinevice_row180_shadowzcm_prepare`: native owner of the two stock
//!   recipe walks. After the stock group lookup `00329E30` (`F3136C1C` at
//!   `0642E80A`, `090317E9` at `0642E8C6`) each block loops the 20 group slots
//!   and calls `08541150(rows, effect, selector, 4|0x20, layout 0, overrides 1)`
//!   then `08540FA0(rows, n, &attachment, &state)`. With the registry-served
//!   native effect the `08541150` entry guard is a UD2 (the stock walk would
//!   dereference the `+C78` handle marker at `08541312`). The owner resolves
//!   the same slots from the mounted FXDB (rope/cable precedent,
//!   `startup_row180_rope.rs`), retains the CPU recipe keys, and the thunk
//!   rejoins at the original post-loop label (`0642E867` / `0642E923`) with
//!   the zeroed temporary vector, so stock `08540FA0` sees count 0 and returns
//!   at `08540FC9` and the null free is skipped. Unowned effects replay stock.

use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_output::startup_row180_passtables::{
    owned_effect_readiness, skylinevice_row180_passtables_is_effect,
};
use anyhow::{Context, Result, bail, ensure};
use std::sync::Mutex;

const PE_SHIFT: usize = 0x10000;
/// `00329E30` group registry: u32 count, 0x50-byte rows of 20 slot hashes.
fn group_count() -> usize {
    sv_core::sym!("g_RetailTechniqueGroupCount")
}
fn group_rows() -> usize {
    sv_core::sym!("g_RetailTechniqueGroupRows")
}
const GROUP_STRIDE: usize = 0x50;
const MAX_GROUPS: u32 = 155;
const SLOTS: usize = 20;
/// `0642E812`/`0642E8CE`: slots with these bits pass class 0x20, others 4.
const EXTENDED_SLOTS: u32 = 0x000b_00b0;
/// Cut sites (first instruction after each `00329E30` return).
pub(crate) fn site_first() -> u32 {
    sv_core::sym!("Row180ShadowzcmRecipesWindowsSite2") as u32
}
pub(crate) fn site_second() -> u32 {
    sv_core::sym!("Row180ShadowzcmRecipesWindowsSite3") as u32
}

fn site_lookup(site: u32) -> Option<(usize, u32)> {
    match site {
        candidate if candidate == site_first() => Some((0, 0xf313_6c1c)),
        candidate if candidate == site_second() => Some((1, 0x0903_17e9)),
        _ => None,
    }
}

/// `00329E3A..00329E51`: the stored key of a registered group row.
fn group_key(hash: u32) -> u32 {
    let a = hash.wrapping_mul(9);
    let b = a ^ (a >> 11);
    b.wrapping_mul(32769)
}

fn slot_class(slot: usize) -> u8 {
    if EXTENDED_SLOTS & (1 << slot) == 0 { 4 } else { 0x20 }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum VertexInput {
    /// Stage flag bit 52 (`[stage+38h]`, `08541324`): stock passes a null layout.
    Declared,
    /// Stock builds the declaration from the vertex stage input semantics
    /// (`08541362..085416C1 -> 0252B590`); native derives it from the same
    /// stage reflection at pipeline creation.
    Automatic(StageId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Recipe {
    pub technique: usize,
    pub pass: usize,
    pub vertex: StageId,
    pub fragment: Option<StageId>,
    pub class: u8,
    pub input: VertexInput,
    pub color: u16,
    pub depth: u16,
    pub raster: u8,
    pub formats: [u8; 9],
    pub attachment_flags: u8,
}

// effect/group are retained for the native pipeline cache and diagnostics.
#[allow(dead_code)]
struct Declaration {
    image: usize,
    effect: usize,
    group: u32,
    recipes: Vec<Recipe>,
}

/// One slot per stock block. The temporary retail arrays die at
/// `0642E8A5` / `0642E95E`; the CPU keys stay with the mounted catalog.
static DECLARATIONS: Mutex<[Option<Declaration>; 2]> = Mutex::new([None, None]);

fn le_u64(bytes: &[u8]) -> Result<u64> {
    Ok(u64::from_le_bytes(
        bytes.try_into().context("short stage flag span")?,
    ))
}

pub(crate) struct Inputs {
    pub keys: [u32; SLOTS],
    pub state: [u8; 6],
    pub attachment: [u8; 10],
}

pub(crate) fn recipes(ready: &EffectReadiness, name: &str, inputs: &Inputs) -> Result<Vec<Recipe>> {
    let entry = ready
        .effect(name)
        .with_context(|| format!("{name} missing from its mounted readiness"))?;
    let bytes = ready.catalog().bytes();
    let color = u16::from_le_bytes([inputs.state[0], inputs.state[1]]);
    let depth = u16::from_le_bytes([inputs.state[2], inputs.state[3]]);
    let raster = inputs.state[4];
    let formats: [u8; 9] = inputs.attachment[..9].try_into()?;
    let attachment_flags = inputs.attachment[9] & 0x7f;
    let mut out = Vec::new();
    for (slot, &key) in inputs.keys.iter().enumerate() {
        // Stock selector 0xFF (no technique with this slot hash) appends nothing.
        let Some(technique) = entry
            .techniques
            .iter()
            .find(|t| name_hash(&bytes[t.name.clone()]) == key)
        else {
            continue;
        };
        ensure!(
            technique.passes.end <= entry.passes.len(),
            "{name} technique {} has inconsistent pass links",
            technique.ordinal
        );
        for pass in &entry.passes[technique.passes.clone()] {
            let PassStages::Graphics {
                vertex, fragment, ..
            } = pass.stages
            else {
                continue; // Null +C78 entry: 0854130C skips compute rows.
            };
            let stage = ready
                .stage(vertex)
                .filter(|s| s.program.is_some())
                .with_context(|| format!("{name} pass {} vertex stage not ready", pass.ordinal))?;
            if let Some(fragment) = fragment {
                ensure!(
                    ready.stage(fragment).is_some_and(|s| s.program.is_some()),
                    "{name} pass {} fragment stage not ready",
                    pass.ordinal
                );
            }
            let meta = &bytes[stage.metadata.clone()];
            ensure!(meta.len() >= 16, "{name} vertex stage metadata too short");
            let input = if le_u64(&meta[8..16])? & (1 << 52) != 0 {
                VertexInput::Declared
            } else {
                VertexInput::Automatic(vertex)
            };
            // R9=1 at every shadowZCM call: the per-pass state overrides
            // (08541290/085412BA/085412D0) are not applied, so the state row
            // alone selects color/depth/raster.
            let recipe = Recipe {
                technique: technique.ordinal,
                pass: pass.ordinal,
                vertex,
                fragment,
                class: slot_class(slot),
                input,
                color,
                depth,
                raster,
                formats,
                attachment_flags,
            };
            if !out.contains(&recipe) {
                out.push(recipe);
            }
        }
    }
    Ok(out)
}

/// Recipes retained for the first (`F3136C1C`) or second (`090317E9`) block.
#[allow(dead_code)]
pub(crate) fn retained_recipes(block: usize) -> Vec<Recipe> {
    DECLARATIONS
        .lock()
        .ok()
        .and_then(|d| d.get(block).and_then(|d| d.as_ref().map(|d| d.recipes.clone())))
        .unwrap_or_default()
}

/// 0: stock replay (effect not natively owned), 1: CPU recipes retained and
/// the thunk rejoins after the stock walk, 2: focused failure.
///
/// # Safety
/// Only the checked `0642E80F`/`0642E8CB` windows call this, after the stock
/// lookup, with the exact row-180 return verified, the original R14 effect,
/// AL group, and the live `[rbp-78h]` attachment / `[rbp-88h]` state rows.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_shadowzcm_prepare(
    image: *const u8,
    site: u32,
    effect: usize,
    group: u32,
    attachment: *const u8,
    state: *const u8,
) -> u32 {
    effect_bridge_result("row 180 shadowZCM recipes", || {
        let (block, hash) = site_lookup(site).context("unknown shadowZCM recipe site")?;
        ensure!(!image.is_null() && effect != 0, "missing shadowZCM image or effect");
        let Some((name, ready)) = owned_effect_readiness(image.addr(), effect) else {
            return Ok(0);
        };
        if !name.eq_ignore_ascii_case("shadowZCM") {
            bail!("foreign owned effect {name} at shadowZCM site {site:#x}");
        }
        ensure!(
            !attachment.is_null() && !state.is_null(),
            "missing original shadowZCM attachment/state rows"
        );
        let count = unsafe {
            image
                .add(PE_SHIFT + group_count())
                .cast::<u32>()
                .read_unaligned()
        };
        ensure!(
            count <= MAX_GROUPS && group < count,
            "shadowZCM group {group} outside registry ({count})"
        );
        let row = unsafe { image.add(PE_SHIFT + group_rows() + group as usize * GROUP_STRIDE) };
        let keys: [u32; SLOTS] =
            std::array::from_fn(|i| unsafe { row.add(i * 4).cast::<u32>().read_unaligned() });
        ensure!(
            keys[0] == group_key(hash),
            "group {group} is not the {hash:#010x} lookup result"
        );
        let inputs = Inputs {
            keys,
            state: unsafe { state.cast::<[u8; 6]>().read_unaligned() },
            attachment: unsafe { attachment.cast::<[u8; 10]>().read_unaligned() },
        };
        let recipes = recipes(&ready, name, &inputs)?;
        let mut declarations = DECLARATIONS
            .lock()
            .ok()
            .context("shadowZCM declarations poisoned")?;
        let prior = &mut declarations[block];
        ensure!(
            prior.as_ref().is_none_or(|old| old.image == image.addr()),
            "shadowZCM image changed"
        );
        let n = recipes.len();
        *prior = Some(Declaration {
            image: image.addr(),
            effect,
            group,
            recipes,
        });
        eprintln!(
            "SkylineVice retained {n} CPU recipes for shadowZCM lookup {hash:#010x} group {group} (site {site:#x})"
        );
        Ok(1)
    })
    .unwrap_or(2)
}

static OWNER_RETURN_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180P5ShadowzcmOwnerReturn") + 0x10000);

fn disposition(
    image: usize,
    caller: usize,
    wrapper: usize,
    effect: usize,
    is_native: impl FnOnce(usize, usize) -> u32,
) -> u32 {
    if image == 0 || caller.checked_sub(image) != Some((*OWNER_RETURN_RVA)) {
        return 0;
    }
    if wrapper == 0 {
        return 1;
    }
    if effect == 0 {
        return 2;
    }
    if is_native(image, effect) != 0 {
        return 3;
    }
    0
}

/// Returns zero for stock replay; other results identify a missing wrapper,
/// missing effect, or an owned effect whose shadowZCM rows are not lowered.
/// Operands are snapshots; this bridge does not dereference guest pointers.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row180_p5_shadowzcm_guard(
    image: usize,
    caller: usize,
    wrapper: usize,
    effect: usize,
) -> u32 {
    let status = disposition(image, caller, wrapper, effect, |base, addr| {
        skylinevice_row180_passtables_is_effect(base, addr)
    });
    if status != 0 {
        eprintln!(
            "SkylineVice row180 shadowZCM unavailable: reason={status} wrapper={wrapper:#x} effect={effect:#x}"
        );
    }
    status
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shadowzcm_group_keys_match_the_stock_lookup_mix() {
        // 090317E9 (0642E8B9) is the unmixed hash of ld_draw, the rope/cable group.
        assert_eq!(group_key(0x0903_17e9), name_hash(b"ld_draw"));
        assert_eq!(site_lookup(site_first()), Some((0, 0xf313_6c1c)));
        assert_eq!(site_lookup(site_second()), Some((1, 0x0903_17e9)));
        assert_eq!(site_lookup(sv_core::sym!("Row180ShadowzcmRecipesAnchorsSite6") as u32), None);
        let classes: Vec<u8> = (0..SLOTS).map(slot_class).collect();
        assert_eq!(classes.iter().filter(|&&c| c == 0x20).count(), 6);
        for slot in [4, 5, 7, 16, 17, 19] {
            assert_eq!(classes[slot], 0x20);
        }
        assert_eq!(classes[0], 4);
    }

    #[test]
    fn shadowzcm_prepare_replays_stock_for_unowned_effects() {
        let mut image = vec![0u8; 16];
        let rows = [0u8; 16];
        let status = unsafe {
            skylinevice_row180_shadowzcm_prepare(
                image.as_mut_ptr(),
                site_first(),
                0x1234_5678,
                0,
                rows.as_ptr(),
                rows.as_ptr(),
            )
        };
        assert_eq!(status, 0);
        let status = unsafe {
            skylinevice_row180_shadowzcm_prepare(image.as_mut_ptr(), sv_core::sym!("Row180ShadowzcmRecipesAnchorsSite6") as u32, 1, 0, rows.as_ptr(), rows.as_ptr())
        };
        assert_eq!(status, 2);
    }

    #[test]
    fn owner_and_failure_classes_do_not_alias_stock() {
        let image = 0x4000_0000;
        let caller = image + (*OWNER_RETURN_RVA);
        let no_query = |_, _| panic!("must not query pass tables");
        assert_eq!(disposition(image, caller - 0x10000, 0, 0, no_query), 0);
        assert_eq!(disposition(image, 0, 0, 0, no_query), 0);
        assert_eq!(disposition(image, caller, 0, 0, no_query), 1);
        assert_eq!(disposition(image, caller, 0x111, 0, no_query), 2);
        assert_eq!(
            disposition(image, caller, 0x111, 0x222, |i, p| {
                assert_eq!((i, p), (image, 0x222));
                1
            }),
            3
        );
        assert_eq!(disposition(image, caller, 0x111, 0x222, |_, _| 0), 0);
        assert_eq!(
            skylinevice_row180_p5_shadowzcm_guard(image, caller, 0x111, 0x222),
            0
        );
    }
}
