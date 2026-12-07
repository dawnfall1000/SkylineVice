//! Row 180 hair CPU recipes. Stock pipeline objects, the shared registry,
//! and resource operations are not provided by these banks.

use crate::startup_guard_log::effect_bridge_result;
use crate::sched::effect_services::full_effects;
use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::{
    EffectReadiness, EffectReadinessEntry, PassReadiness, PassStages,
};
use anyhow::{Context, Result, bail, ensure};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const EFFECT: &str = "hair_resolve";
const PE_BIAS: usize = 0x10000;
const MISSING: u8 = 0xff;
static FIRST_ROOT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180HairGlobal0BF03330"));
static SECOND_ROOT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180HairGlobal0BF032E8"));
static FIRST_SINGLE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180HairGlobal0BF03348"));
static ROW_BASE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180HairGlobal0BF03370"));
static ROW_TAIL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180HairGlobal0BF03460"));
const ROW_SLOTS: usize = 15;
const FIRST_ROWS: usize = 2;

// The second lookup declares distinct selectors and semantics, despite using
// the same FXDB effect as the first lookup. Preserve their original fields.
const SECOND_SELECTORS_LEN: usize = 7;
static SECOND_SELECTORS: std::sync::LazyLock<[(usize, u32); SECOND_SELECTORS_LEN]> = std::sync::LazyLock::new(|| [
    (sv_core::sym!("Row180HairGlobal0BF03323"), 0xf83e_c81b),
    (sv_core::sym!("Row180HairGlobal0BF0331C"), 0xfd7d_21d4),
    (sv_core::sym!("Row180HairGlobal0BF0331D"), 0xabd9_4246),
    (sv_core::sym!("Row180HairGlobal0BF0331E"), 0xe93b_700e),
    (sv_core::sym!("Row180HairGlobal0BF03322"), 0xdca9_60f1),
    (sv_core::sym!("Row180HairGlobal0BF03324"), 0x59ca_84eb),
    (sv_core::sym!("Row180HairGlobal0BF032F0"), 0xdd65_68cd),
]);
const SECOND_PREWARM: usize = 5;
const SECOND_BINDINGS_LEN: usize = 15;
static SECOND_BINDINGS: std::sync::LazyLock<[(usize, u32, u8); SECOND_BINDINGS_LEN]> = std::sync::LazyLock::new(|| [
    (sv_core::sym!("Row180HairGlobal0BF03300"), 0xd7e2_a2fd, 1),
    (sv_core::sym!("Row180HairGlobal0BF03302"), 0x4797_dbba, 1),
    (sv_core::sym!("Row180HairGlobal0BF03304"), 0xbffb_8942, 1),
    (sv_core::sym!("Row180HairGlobal0BF03306"), 0x6b32_1844, 1),
    (sv_core::sym!("Row180HairGlobal0BF03308"), 0x52d9_0a96, 1),
    (sv_core::sym!("Row180HairGlobal0BF0330A"), 0xd16f_4004, 1),
    (sv_core::sym!("Row180HairGlobal0BF0330C"), 0xad20_8fe2, 1),
    (sv_core::sym!("Row180HairGlobal0BF0330E"), 0xf8c3_72e2, 1),
    (sv_core::sym!("Row180HairGlobal0BF03310"), 0x9fbe_50fa, 0),
    (sv_core::sym!("Row180HairGlobal0BF03318"), 0x49c1_fd46, 0),
    (sv_core::sym!("Row180HairGlobal0BF03316"), 0x8140_14c9, 1),
    (sv_core::sym!("Row180HairGlobal0BF0331A"), 0x3a02_59c0, 1),
    (sv_core::sym!("Row180HairGlobal0BF03314"), 0xb091_f206, 3),
    (sv_core::sym!("Row180HairGlobal0BF032F2"), 0x2f54_38dc, 1),
    (sv_core::sym!("Row180HairGlobal0BF03312"), 0xbf34_c81d, 0),
]);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct RecipeState {
    pub color_state: u16,
    pub depth_state: u16,
    pub raster_state: u8,
    pub primitive: u16,
    pub formats: [u8; 8],
    pub flags: u8,
}

impl RecipeState {
    fn apply_overrides(&mut self, pass: &[u8]) {
        let flags = pass[0x0a];
        if flags & 1 != 0 {
            self.raster_state = pass[6];
        }
        if flags & 2 != 0 {
            self.depth_state = u16::from(pass[7]) + (u16::from(flags & 0x40) << 2);
        }
        if flags & 4 != 0 {
            self.color_state = u16::from(pass[8]) + (u16::from(flags & 0x80) << 1);
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Recipe {
    pub selector: u8,
    pub pass: usize,
    pub state: RecipeState,
}

pub(super) struct FirstBank {
    image: usize,
    pub effect: Arc<EffectReadiness>,
    single: Recipe,
    rows: [[Option<Recipe>; ROW_SLOTS]; FIRST_ROWS],
    tails: [Recipe; FIRST_ROWS],
}

impl FirstBank {
    /// A known but disabled slot returns `Ok(None)`. Unrelated publications are errors.
    #[allow(dead_code)]
    pub(super) fn at(&self, elf_slot: usize) -> Result<Option<Recipe>> {
        if elf_slot == (*FIRST_SINGLE) {
            return Ok(Some(self.single));
        }
        if let Some(slot) = elf_slot.checked_sub((*ROW_BASE)).filter(|n| n % 8 == 0) {
            if let Some(row) = self.rows.get(slot / (ROW_SLOTS * 8)) {
                return Ok(row[slot / 8 % ROW_SLOTS]);
            }
        }
        if let Some(slot) = elf_slot.checked_sub((*ROW_TAIL)).filter(|n| n % 8 == 0) {
            if let Some(&recipe) = self.tails.get(slot / 8) {
                return Ok(Some(recipe));
            }
        }
        bail!("unknown first hair recipe publication {elf_slot:08x}")
    }
}

pub(super) struct SecondBank {
    image: usize,
    pub effect: Arc<EffectReadiness>,
    pub selectors: [u8; SECOND_SELECTORS_LEN],
    pub semantics: [u16; SECOND_BINDINGS_LEN],
    // ELF 0647E170 is a cache warmup; its result is not published to a slot.
    pub prewarm: Recipe,
}

#[derive(Default)]
pub(super) struct Banks {
    first: Mutex<Option<Arc<FirstBank>>>,
    second: Mutex<Option<Arc<SecondBank>>>,
}

impl Drop for Banks {
    fn drop(&mut self) {
        let first = self
            .first
            .get_mut()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let second = self
            .second
            .get_mut()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mask = u8::from(first.is_some()) | (u8::from(second.is_some()) << 1);
        skylinevice_row180_hair_recipe_native.fetch_and(!mask, Ordering::Release);
    }
}

/// One bit per bank. At 0647E19C either bit keeps the mixed/shared registry guarded.
#[unsafe(no_mangle)]
pub static skylinevice_row180_hair_recipe_native: AtomicU8 = AtomicU8::new(0);

#[allow(dead_code)]
pub(super) fn first_bank(image: usize) -> Result<Option<Arc<FirstBank>>> {
    Ok(full_effects()?
        .row180_hair_recipes
        .first
        .lock()
        .ok()
        .context("first hair bank lock")?
        .as_ref()
        .filter(|bank| bank.image == image)
        .cloned())
}

#[allow(dead_code)]
pub(super) fn second_bank(image: usize) -> Result<Option<Arc<SecondBank>>> {
    Ok(full_effects()?
        .row180_hair_recipes
        .second
        .lock()
        .ok()
        .context("second hair bank lock")?
        .as_ref()
        .filter(|bank| bank.image == image)
        .cloned())
}

unsafe fn read<T: Copy>(image: *const u8, elf: usize) -> T {
    unsafe { image.add(PE_BIAS + elf).cast::<T>().read_unaligned() }
}

unsafe fn write<T>(image: *mut u8, elf: usize, value: T) {
    unsafe { image.add(PE_BIAS + elf).cast::<T>().write_unaligned(value) }
}

// 039490C1..0394917A: a stock key hit (including a zero payload) goes
// through the original 03948FC0 lookup. Do not mask the stock assertion path.
unsafe fn stock_has_hair(image: *const u8) -> Result<bool> {
    let capacity = unsafe { read::<u32>(image, sv_core::sym!("PedEffectMetadataStockHasEffectImageOperand1")) };
    if capacity == 0 {
        return Ok(false);
    }
    let rows = unsafe { read::<*const u64>(image, sv_core::sym!("PedEffectMetadataStockHasEffectImageOperand2")) };
    ensure!(
        capacity.is_power_of_two() && !rows.is_null(),
        "invalid stock FXDB index"
    );
    let key = name_hash(EFFECT.as_bytes());
    let hash = (key ^ (key >> 16)).wrapping_mul(0x85eb_ca6b);
    let hash = (hash ^ (hash >> 13)).wrapping_mul(0xc2b2_ae35);
    let mut slot = (hash ^ (hash >> 16)) & (capacity - 1);
    for _ in 0..capacity {
        let candidate = unsafe { rows.add(slot as usize).cast::<u32>().read_unaligned() };
        if candidate == key {
            return Ok(true);
        }
        if candidate == 0 {
            return Ok(false);
        }
        slot = (slot + 1) & (capacity - 1);
    }
    bail!("stock FXDB index has no terminating bucket for {EFFECT}")
}

fn select(effect: &EffectReadiness, row: &EffectReadinessEntry, hash: u32) -> u8 {
    let bytes = effect.catalog().bytes();
    // Retail stores AL, not a widened ordinal. 0xff is not inherently a hole
    // when the consumer performs an unchecked index (see required_pass).
    row.techniques
        .iter()
        .find(|t| name_hash(&bytes[t.name.clone()]) == hash)
        .map_or(MISSING, |t| t.ordinal as u8)
}

fn required_pass(row: &EffectReadinessEntry, field: usize, selector: u8) -> Result<&PassReadiness> {
    // BEXTR(mode 0x90f) is the pass range start, equivalent to variation 0.
    // In particular, a required lookup indexes 255 literally if its byte is FF.
    let pass = row.pass(usize::from(selector), 0).with_context(|| {
        format!(
            "hair selector at {field:08x} indexes {selector:#04x} outside the mounted pass table"
        )
    })?;
    ensure!(
        matches!(pass.stages, PassStages::Graphics { .. }),
        "hair selector at {field:08x} is not graphics"
    );
    Ok(pass)
}

fn first_rows(
    mut state: RecipeState,
    selectors: [u8; ROW_SLOTS],
    tail_selector: u8,
    mut resolve: impl FnMut(usize, u8, &mut RecipeState) -> Result<usize>,
) -> Result<(
    [[Option<Recipe>; ROW_SLOTS]; FIRST_ROWS],
    [Recipe; FIRST_ROWS],
)> {
    let reset_color = state.color_state;
    let mut rows = [[None; ROW_SLOTS]; FIRST_ROWS];
    let mut prepare_row = |index: usize| -> Result<Recipe> {
        // 0647D37B receives R13 byte offsets 0 and 8. Only color and
        // flags reset here; depth/raster carry from the previous request.
        state.color_state = if index == 0 { reset_color } else { 0 };
        state.flags = [0x0a, 0x43][index];
        for (slot, (entry, selector)) in rows[index].iter_mut().zip(selectors).enumerate() {
            if selector != MISSING {
                let pass = resolve(sv_core::sym!("Row180HairGlobal0BF03358") + slot, selector, &mut state)?;
                *entry = Some(Recipe {
                    selector,
                    pass,
                    state,
                });
            }
        }
        let pass = resolve(sv_core::sym!("Row180HairGlobal0BF0336A"), tail_selector, &mut state)?;
        Ok(Recipe {
            selector: tail_selector,
            pass,
            state,
        })
    };
    let tails = [prepare_row(0)?, prepare_row(1)?];
    Ok((rows, tails))
}

/// The first lookup's stock membership check precedes the existing declaration.
///
/// # Safety
/// `image` is the writable base of the pinned PE at the row 180 lookup cut.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_hair_first_declaration(
    image: *mut u8,
) -> u32 {
    effect_bridge_result("row 180 first hair declaration", || {
        ensure!(!image.is_null(), "missing hair PE image");
        if unsafe { read::<usize>(image, (*FIRST_ROOT)) != 0 || stock_has_hair(image)? } {
            ensure!(
                super::startup_row180_hair_graph::skylinevice_row180_hair_graph_native
                    .load(Ordering::Acquire)
                    & 1
                    == 0,
                "stock hair appeared while the first declaration is native"
            );
            return Ok(0);
        }
        if full_effects().is_err() {
            return Ok(0);
        }
        Ok(unsafe {
            super::startup_row180_hair_graph::skylinevice_prepare_startup_hair_resolve(image)
        })
    })
    .unwrap_or(2)
}

/// ELF 0647D328 is the first guest pass-root read. The original CPU color
/// interner and its BF0333E store already ran, including on the native arm.
///
/// # Safety
/// `image` is the pinned PE base, at the pass-root read in the original frame.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_hair_first_recipes(image: *mut u8) -> u32 {
    effect_bridge_result("row 180 first hair recipes", || {
        if super::startup_row180_hair_graph::skylinevice_row180_hair_graph_native
            .load(Ordering::Acquire)
            & 1
            == 0
        {
            return Ok(0);
        }
        ensure!(!image.is_null(), "missing hair PE image");
        let full = full_effects()?;
        let mut slot = full
            .row180_hair_recipes
            .first
            .lock()
            .ok()
            .context("first hair bank lock")?;
        ensure!(
            slot.as_ref().is_none_or(|old| old.image == image.addr()),
            "first hair owner changed"
        );
        ensure!(
            unsafe {
                read::<usize>(image, (*FIRST_ROOT)) == 0 && read::<usize>(image, (*FIRST_SINGLE)) == 0
            },
            "first hair stock root or single recipe is already published"
        );
        for (base, count) in [((*ROW_BASE), ROW_SLOTS * FIRST_ROWS), ((*ROW_TAIL), FIRST_ROWS)] {
            for i in 0..count {
                ensure!(
                    unsafe { read::<usize>(image, base + i * 8) } == 0,
                    "first hair has stock recipes"
                );
            }
        }
        let effect = full.prepare_effect(EFFECT)?;
        ensure!(
            std::ptr::eq(effect.catalog(), full.effect_catalogs()[1]),
            "first hair did not come from full FXDB"
        );
        let row = effect.effect(EFFECT).context("missing first hair effect")?;
        let initial = RecipeState {
            color_state: unsafe { read(image, sv_core::sym!("Row180HairGlobal0BF0333E")) },
            depth_state: unsafe { read(image, sv_core::sym!("WitnessR25WitnessGenG174")) },
            raster_state: unsafe { read(image, sv_core::sym!("MotionBlurSkylinevicePrepareStartupMotionBlurRecipesImageOperand1")) },
            primitive: 0x0400,
            formats: [0x3d, 0, 0, 0, 0, 0, 0, 0],
            flags: 0,
        };
        let selector = unsafe { read::<u8>(image, sv_core::sym!("Row180HairGlobal0BF03350")) };
        let pass = required_pass(row, sv_core::sym!("Row180HairGlobal0BF03350"), selector)?;
        let single = Recipe {
            selector,
            pass: pass.ordinal,
            state: initial,
        };
        let selectors = unsafe { read(image, sv_core::sym!("Row180HairGlobal0BF03358")) };
        let tail = unsafe { read(image, sv_core::sym!("Row180HairGlobal0BF0336A")) };
        let (rows, tails) = first_rows(initial, selectors, tail, |field, selector, state| {
            let pass = required_pass(row, field, selector)?;
            state.apply_overrides(&effect.catalog().bytes()[pass.record.clone()]);
            Ok(pass.ordinal)
        })?;
        *slot = Some(Arc::new(FirstBank {
            image: image.addr(),
            effect,
            single,
            rows,
            tails,
        }));
        skylinevice_row180_hair_recipe_native.fetch_or(1, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}

/// ELF 0647DEB1. No guest effect or pipeline pointer is fabricated. The
/// continuation at 0647E175 still resolves its last binding and runs the
/// registry guard at 0647E19C, before the later resource operations.
///
/// # Safety
/// `image` is the writable base of the pinned PE at the second lookup cut.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_hair_second(image: *mut u8) -> u32 {
    effect_bridge_result("row 180 second hair declaration and recipes", || {
        ensure!(!image.is_null(), "missing hair PE image");
        let native = skylinevice_row180_hair_recipe_native.load(Ordering::Acquire) & 2 != 0;
        if unsafe { read::<usize>(image, (*SECOND_ROOT)) != 0 || stock_has_hair(image)? } {
            ensure!(
                !native,
                "stock hair appeared while the second declaration is native"
            );
            return Ok(0);
        }
        let Ok(full) = full_effects() else {
            return Ok(0);
        };
        if !full.contains_effect(EFFECT) {
            return Ok(0);
        }
        let mut slot = full
            .row180_hair_recipes
            .second
            .lock()
            .ok()
            .context("second hair bank lock")?;
        ensure!(
            slot.as_ref().is_none_or(|old| old.image == image.addr()),
            "second hair owner changed"
        );
        let effect = full.prepare_effect(EFFECT)?;
        ensure!(
            std::ptr::eq(effect.catalog(), full.effect_catalogs()[1]),
            "second hair did not come from full FXDB"
        );
        let row = effect
            .effect(EFFECT)
            .context("missing second hair effect")?;
        let selectors = SECOND_SELECTORS.map(|(_, hash)| select(&effect, row, hash));
        let semantics = SECOND_BINDINGS.map(|(_, hash, class)| {
            full.semantics()
                .lookup(class, hash)
                .map_or(0, |id| id.value())
        });
        let selector = selectors[SECOND_PREWARM];
        let pass = required_pass(row, SECOND_SELECTORS[SECOND_PREWARM].0, selector)?;
        let state = RecipeState {
            color_state: unsafe { read(image, sv_core::sym!("StartupColorMaskAllStateId")) },
            depth_state: unsafe { read(image, sv_core::sym!("Row180HairGlobal0BF1FD32")) },
            raster_state: unsafe { read(image, sv_core::sym!("AvgLuminanceSkylinevicePublishStartupAvgLuminanceImageOperand1")) },
            primitive: 0x0400,
            formats: [0; 8],
            flags: 0x14,
        };
        let prewarm = Recipe {
            selector,
            pass: pass.ordinal,
            state,
        };
        for ((field, _), value) in SECOND_SELECTORS.into_iter().zip(selectors) {
            unsafe { write(image, field, value) };
        }
        for ((field, _, _), value) in SECOND_BINDINGS.into_iter().zip(semantics) {
            unsafe { write(image, field, value) };
        }
        *slot = Some(Arc::new(SecondBank {
            image: image.addr(),
            effect,
            selectors,
            semantics,
            prewarm,
        }));
        skylinevice_row180_hair_recipe_native.fetch_or(2, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unchecked_selector_uses_exact_255th_entry_or_rejects() -> Result<()> {
        use crate::startup_effect_readiness::{StageId, TechniqueReadiness};

        let mut row = EffectReadinessEntry {
            ordinal: 7,
            name: 0..0,
            local_stages: Default::default(),
            side_records: Vec::new(),
            techniques: (0..256)
                .map(|ordinal| TechniqueReadiness {
                    ordinal,
                    word: 0,
                    name: 0..0,
                    passes: 0..1,
                })
                .collect(),
            passes: vec![PassReadiness {
                ordinal: 13,
                stages: PassStages::Graphics {
                    vertex: StageId {
                        family: 0,
                        ordinal: 1,
                    },
                    fragment: None,
                    interpolants: Vec::new(),
                },
                record: 0..24,
                side_indices: [None; 4],
            }],
        };
        assert_eq!(required_pass(&row, sv_core::sym!("Row180HairGlobal0BF03324"), 0xff)?.ordinal, 13);
        row.techniques.pop();
        assert!(required_pass(&row, sv_core::sym!("Row180HairGlobal0BF03324"), 0xff).is_err());
        Ok(())
    }

    #[test]
    fn first_rows_keep_optional_holes_and_unchecked_tails_and_carry_scratch() -> Result<()> {
        let mut selectors = [MISSING; ROW_SLOTS];
        selectors[1] = 9;
        let initial = RecipeState {
            color_state: 29,
            depth_state: 21,
            raster_state: 3,
            primitive: 0x400,
            formats: [0x3d, 0, 0, 0, 0, 0, 0, 0],
            flags: 0,
        };
        let mut requests = Vec::new();
        let (rows, tails) = first_rows(initial, selectors, MISSING, |field, raw, state| {
            requests.push((
                field,
                raw,
                state.depth_state,
                state.color_state,
                state.raster_state,
            ));
            if field == sv_core::sym!("Row180HairGlobal0BF0336A") {
                let mut pass = [0; 24];
                pass[6..9].copy_from_slice(&[4, 2, 5]);
                pass[0xa] = 0xc7;
                state.apply_overrides(&pass);
            }
            Ok(usize::from(raw))
        })?;
        assert_eq!(
            requests,
            [
                (sv_core::sym!("Row180HairGlobal0BF03359"), 9, 21, 29, 3),
                (sv_core::sym!("Row180HairGlobal0BF0336A"), 255, 21, 29, 3),
                (sv_core::sym!("Row180HairGlobal0BF03359"), 9, 258, 0, 4),
                (sv_core::sym!("Row180HairGlobal0BF0336A"), 255, 258, 0, 4)
            ]
        );
        assert!(rows.iter().all(|row| row.iter().flatten().count() == 1));
        assert_eq!(
            tails.map(|r| (r.selector, r.state.flags, r.state.color_state)),
            [(255, 0x0a, 261), (255, 0x43, 261)]
        );
        Ok(())
    }
}
