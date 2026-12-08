//! Late `im` recipe effect (`RetailLateImRecipeEffect`, ELF cell `0BF1B100`).
//!
//! Stock writes the cell only in `sub_3946310` (called once from the renderer
//! worker callback `06F64750` at `06F6525F`). The integrated PE replaces that call
//! with `skylinevice_bind_post_present_im`, which binds the mounted effect inside
//! Rust but never stores the cell or the selector bytes at `0BF1B110..0BF1B12E`.
//! The readers `0252BC80` (`BuildRetailStartupImSelectorRecipe`) and `02531900`
//! therefore see a null effect (observed: `0252BCBA` AV, R8 = 0).
//!
//! This owner serves those readers the same CPU layout the stock effect has
//! (`+C68` technique words, `+C78` pass table, `+C80` name hashes, `+CF8` count),
//! but each `+C78` entry is a native `PassReadiness`, never a retail pass object.
//! The guest cell stays null (the other readers of `0BF1B100` keep their stock
//! behaviour); only the checked loads borrow the object. The 31 technique selector
//! bytes are written to the same guest cells stock writes (`0xFF` = not found).
//! A descriptor carrying a native pass pointer must never reach the stock intern
//! `0252DC90` (`InternRenderConfigurationAlternateEntry`): the guard answers 1 and
//! the thunk takes a focused UD2 until a native intern owner exists.
use crate::sched::effect_services::full_effects;
use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::{EffectReadiness, PassReadiness};
use anyhow::{Context, Result, ensure};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

const PE_SHIFT: usize = 0x10000;
const EFFECT: &str = "im";
/// `RetailLateImRecipeSelectorBytes` (30 byte cells) then `byte_BF1B12E`.
static SELECTOR_CELLS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180LateImGlobal0BF1B110"));
static SELECTOR_LAST: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180LateImGlobal0BF1B12E"));

/// Technique name hashes scanned by `03946310` in store order: entry `k < 30`
/// lands in `0BF1B110 + k`, entry 30 in `0BF1B12E` (re-derived from the ELF by
/// `test_ps5_row180_late_im.py`).
pub(crate) const SELECTOR_TECHNIQUES: [u32; 31] = [
    0xfbbe_da07,
    0x99c4_68a3,
    0x81a2_022e,
    0xbe4a_2038,
    0xaace_9d6e,
    0x5720_674b,
    0x42bd_5cfb,
    0x1455_9749,
    0xe73f_249b,
    0x56ce_23e7,
    0x183a_bf78,
    0xb0a4_cb75,
    0x9470_2196,
    0x830e_4c5e,
    0x4e9d_e684,
    0x93f6_a464,
    0x839d_56b2,
    0xa9cc_7147,
    0x5388_e1b6,
    0xd453_525e,
    0x288f_df75,
    0x64d9_54d5,
    0x45cd_a7bc,
    0xd763_bac4,
    0xcb6f_45ef,
    0x6248_a26d,
    0x9baf_b8d6,
    0x4682_3a0e,
    0x773a_4ce7,
    0x2dd3_509e,
    0x1415_2601,
];

/// Stock scan: index of the first technique with the hash, else `0xFF`.
pub(crate) fn selector_bytes(technique_hashes: &[u32]) -> [u8; 31] {
    SELECTOR_TECHNIQUES.map(|hash| {
        technique_hashes
            .iter()
            .position(|&candidate| candidate == hash)
            .and_then(|index| u8::try_from(index).ok().filter(|&b| b != 0xFF))
            .unwrap_or(0xFF)
    })
}

/// Guest cell (ELF VA) of selector `k`.
pub(crate) fn selector_cell(k: usize) -> usize {
    if k < 30 {
        (*SELECTOR_CELLS) + k
    } else {
        (*SELECTOR_LAST)
    }
}

struct LateIm {
    object: Box<[u64; 0x1000 / 8]>,
    _words: Box<[u32]>,
    passes: Box<[usize]>,
    _hashes: Box<[u32]>,
    _readiness: Arc<EffectReadiness>,
    selectors: [u8; 31],
}

impl LateIm {
    fn new(readiness: Arc<EffectReadiness>) -> Result<Self> {
        let effect = readiness
            .effect(EFFECT)
            .context("missing mounted effect `im`")?;
        let count = u16::try_from(effect.techniques.len())?;
        let mut words = Vec::new();
        let mut hashes = Vec::new();
        for (ordinal, technique) in effect.techniques.iter().enumerate() {
            let start = ((technique.word >> 15) & 0x1ff) as usize;
            let pass_count = (technique.word >> 24) as usize;
            ensure!(
                technique.ordinal == ordinal
                    && technique.passes == (start..start + pass_count)
                    && technique.passes.end <= effect.passes.len(),
                "invalid `im` technique range"
            );
            words.push(technique.word);
            hashes.push(name_hash(
                &readiness.catalog().bytes()[technique.name.clone()],
            ));
        }
        let selectors = selector_bytes(&hashes);
        // The stock recipe indexes `words[selector]` unchecked; keep every possible
        // selector byte inside our allocation (0xFF selects a zero word, which the
        // guard still traps as a native pass pointer).
        let mut padded = words.clone();
        padded.resize(padded.len().max(256), 0);
        let passes = effect
            .passes
            .iter()
            .enumerate()
            .map(|(ordinal, pass)| {
                ensure!(pass.ordinal == ordinal, "non-dense `im` pass table");
                Ok(std::ptr::from_ref::<PassReadiness>(pass).addr())
            })
            .collect::<Result<Vec<_>>>()?
            .into_boxed_slice();
        ensure!(!passes.is_empty(), "`im` has no passes");
        let words = padded.into_boxed_slice();
        let hashes = hashes.into_boxed_slice();
        let mut object = Box::new([0u64; 0x1000 / 8]);
        crate::sched::effect_name::store_name(&mut object[..], EFFECT);
        object[0xC68 / 8] = words.as_ptr().addr() as u64;
        object[0xC78 / 8] = passes.as_ptr().addr() as u64;
        object[0xC80 / 8] = hashes.as_ptr().addr() as u64;
        object[0xCF8 / 8] = u64::from(count);
        Ok(Self {
            object,
            _words: words,
            passes,
            _hashes: hashes,
            _readiness: readiness,
            selectors,
        })
    }

    fn pointer(&self) -> usize {
        self.object.as_ptr().addr()
    }
}

// Title-lifetime leases: callers keep these CPU tables for the whole run.
static EFFECTS: Mutex<BTreeMap<usize, LateIm>> = Mutex::new(BTreeMap::new());

/// # Safety
/// `image` is the guarded title image; its selector cells are writable guest memory.
unsafe fn publish_selectors(image: usize, selectors: &[u8; 31]) {
    for (k, &byte) in selectors.iter().enumerate() {
        unsafe { ((image + PE_SHIFT + selector_cell(k)) as *mut u8).write_volatile(byte) };
    }
}

fn retain(image: usize) -> Result<usize> {
    let mut effects = EFFECTS.lock().ok().context("late im registry poisoned")?;
    if let Some(late) = effects.get(&image) {
        return Ok(late.pointer());
    }
    let readiness = full_effects()?.prepare_effect(EFFECT)?;
    let late = LateIm::new(readiness)?;
    let ptr = late.pointer();
    let ranges = [1, 9, 0x12, 0x14, 0x1c, 0x1d].map(|i| (SELECTOR_TECHNIQUES[i], 0..1));
    super::startup_row180_intern_alt::validate_graphics_ranges(&late._readiness, EFFECT, &ranges)?;
    super::startup_row180_intern_alt::register_effect(image, ptr, Arc::clone(&late._readiness), EFFECT)?;
    unsafe { publish_selectors(image, &late.selectors) };
    eprintln!(
        "ENGINE_ROW180_LATE_IM effect={ptr:#x} selectors={:02x?}",
        late.selectors
    );
    effects.insert(image, late);
    Ok(ptr)
}

/// Checked load of `RetailLateImRecipeEffect`: pointer to the CPU layout, `0` =
/// the mounted FXDB is not available yet (stock load, original null-cell failure),
/// `1` = the effect cannot be described (focused trap).
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row180_late_im_load(image: usize) -> usize {
    if image == 0 || full_effects().is_err() {
        return 0;
    }
    match std::panic::catch_unwind(|| retain(image)) {
        Ok(Ok(addr)) => addr,
        Ok(Err(err)) => {
            eprintln!("SkylineVice row 180 late im: {err:#}");
            1
        }
        Err(_) => 1,
    }
}

/// Descriptor guard before `0252DC90`: nonzero when the descriptor's first qword
/// (`[RDI]`, the pass pointer) is a native `PassReadiness` of this owner.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row180_late_im_guard(image: usize, descriptor: usize) -> u32 {
    if descriptor == 0 {
        return 0;
    }
    let first = unsafe { std::ptr::read_unaligned(descriptor as *const usize) };
    let Ok(effects) = EFFECTS.lock() else {
        return 1;
    };
    let native: BTreeSet<usize> = effects
        .get(&image)
        .map(|late| late.passes.iter().copied().collect())
        .unwrap_or_default();
    u32::from(native.contains(&first))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_effect_db::{MountedMember, decode_mode_zero};

    #[test]
    fn selector_scan_is_first_match_else_ff() {
        let hashes = [
            7,
            SELECTOR_TECHNIQUES[1],
            SELECTOR_TECHNIQUES[0],
            SELECTOR_TECHNIQUES[1],
        ];
        let sel = selector_bytes(&hashes);
        assert_eq!(sel[0], 2);
        assert_eq!(sel[1], 1, "first match wins");
        assert!(sel[2..].iter().all(|&b| b == 0xFF));
        assert_eq!(selector_bytes(&[]), [0xFF; 31]);
        assert_eq!(selector_cell(0), sv_core::sym!("Row180LateImGlobal0BF1B110"));
        assert_eq!(selector_cell(29), sv_core::sym!("Row180LateImGlobal0BF1B12D"));
        assert_eq!(selector_cell(30), sv_core::sym!("Row180LateImGlobal0BF1B12E"));
        let mut seen = BTreeSet::new();
        assert!(
            SELECTOR_TECHNIQUES.iter().all(|h| seen.insert(*h)),
            "hashes distinct"
        );
    }

    #[test]
    fn guard_and_load_without_fxdb_are_inert() {
        assert_eq!(skylinevice_row180_late_im_guard(1, 0), 0);
        let first = [0x1234usize, 0];
        assert_eq!(
            skylinevice_row180_late_im_guard(1, first.as_ptr().addr()),
            0
        );
    }

    #[test]
    fn mounted_im_effect_layout_and_selectors() -> Result<()> {
        // `im` lives in the mounted startup member `sga_ps5_final_init.fxdb`
        // (FullEffectCatalog::prepare_effect serves it from its `initial` readiness).
        let path = std::env::var("SKYLINEVICE_UI_FIXTURE_FXDB")
            .unwrap_or_else(|_| "D:/SkylineVice/target/ps5-fxdb-mounted-input.bin".into());
        let Ok(bytes) = std::fs::read(&path) else {
            eprintln!("skipped: {path} not present");
            return Ok(());
        };
        let fxdb = "platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb";
        let catalog = Arc::new(decode_mode_zero(
            MountedMember {
                expected_path: fxdb,
                opened_path: fxdb,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes.into(),
        )?);
        let ready = Arc::new(EffectReadiness::build_for_effect(catalog, false, EFFECT)?);
        let late = LateIm::new(Arc::clone(&ready))?;
        let row = ready.effect(EFFECT).unwrap();
        // Layout words the recipes read.
        assert_eq!(late.object[0xCF8 / 8], row.techniques.len() as u64);
        for (index, technique) in row.techniques.iter().enumerate() {
            let words = late.object[0xC68 / 8] as usize as *const u32;
            assert_eq!(unsafe { *words.add(index) }, technique.word);
        }
        for (slot, pass) in row.passes.iter().enumerate() {
            let table = late.object[0xC78 / 8] as usize as *const usize;
            assert_eq!(
                unsafe { *table.add(slot) },
                std::ptr::from_ref::<PassReadiness>(pass).addr()
            );
        }
        for (i, &word) in late.object.iter().enumerate() {
            if ![0xC68, 0xC78, 0xC80, 0xCF8, 0xD08].contains(&(i * 8)) {
                assert_eq!(word, 0);
            }
        }
        assert_eq!(crate::sched::effect_name::read_name(late.pointer()), EFFECT);
        let again = LateIm::new(Arc::clone(&ready))?;
        assert_eq!(late.object[0xD08 / 8], again.object[0xD08 / 8]);
        let found = late.selectors.iter().filter(|&&b| b != 0xFF).count();
        eprintln!(
            "mounted im: {} techniques, {} passes, {found}/31 selectors resolved: {:02x?}",
            row.techniques.len(),
            row.passes.len(),
            late.selectors
        );
        // A selector resolves to the first pass of its technique through BEXTR 0x090F.
        for &sel in late.selectors.iter().filter(|&&b| b != 0xFF) {
            let technique = &row.techniques[usize::from(sel)];
            let first = ((technique.word >> 15) & 0x1ff) as usize;
            assert_eq!(first, technique.passes.start);
        }
        Ok(())
    }
}
