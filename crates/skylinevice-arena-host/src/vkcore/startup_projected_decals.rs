//! Projected-decal declarations owned by scheduler row 64F9373C.

use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_output::startup_full_effect_mount::FullEffectCatalog;
use crate::startup_output::startup_full_effect_mount::full_effects;
use anyhow::{Context, ensure};
use std::ffi::CStr;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const EFFECTS: [(&str, u32, usize, usize, usize); 3] = [
    ("vfx_proj_decal_hit_detection", 0x076f_d4c7, 835, 2, 9),
    ("vfx_proj_decal_trail", 0x377d_c733, 836, 6, 46),
    ("vfx_proj_decal_vbuffer", 0x6fa9_1bdd, 837, 3, 9),
];
static LEGACY_ROOT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("WitnessR51S11ProbesG89") + 0x10000);
const HIT_DETECTION_SELECTOR: usize = 0x0d0c_5178;

struct ProjectedDecals {
    image: usize,
    catalog: Arc<FullEffectCatalog>,
    effects: [Arc<EffectReadiness>; EFFECTS.len()],
}

static DECALS: Mutex<Option<ProjectedDecals>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub static skylinevice_startup_projected_decals_native: AtomicU8 = AtomicU8::new(0);

/// 0 replays the original mandatory lookup, 1 rejoins before the original
/// filesystem-scope pop at 03949CA5, and 2 diagnoses rejected native inputs.
///
/// # Safety
/// Only ELF 03949C6F may provide its readable name pointer and mapped image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_projected_decals(
    image: *const u8,
    name: *const i8,
) -> u32 {
    effect_bridge_result("startup projected decals", || {
        ensure!(
            !image.is_null() && !name.is_null(),
            "missing projected-decal lookup inputs"
        );
        ensure!(
            unsafe { CStr::from_ptr(name) }.to_bytes() == EFFECTS[0].0.as_bytes(),
            "unexpected projected-decal lookup"
        );
        let roots = unsafe {
            image
                .add(*LEGACY_ROOT)
                .cast::<[usize; EFFECTS.len()]>()
                .read_unaligned()
        };
        if roots.iter().any(|&root| root != 0) {
            return Ok(0);
        }
        let catalog = full_effects()?;
        if !EFFECTS
            .iter()
            .all(|&(name, _, _, _, _)| catalog.contains_effect(name))
        {
            return Ok(0);
        }
        let mut active = DECALS
            .lock()
            .ok()
            .context("projected-decal lock poisoned")?;
        if let Some(owner) = active.as_ref() {
            ensure!(
                owner.image == image.addr() && Arc::ptr_eq(&owner.catalog, &catalog),
                "projected-decal generation changed before cleanup"
            );
            return Ok(1);
        }

        let prepare = |(name, hash, ordinal, techniques, passes)| -> anyhow::Result<_> {
            let readiness = catalog.prepare_effect(name)?;
            let effect = readiness
                .effect(name)
                .context("missing mounted projected decal")?;
            let mounted = readiness.catalog();
            ensure!(
                std::ptr::eq(mounted, catalog.effect_catalogs()[1])
                    && name_hash(&mounted.bytes()[effect.name.clone()]) == hash
                    && effect.ordinal == ordinal
                    && effect.techniques.len() == techniques
                    && effect.passes.len() == passes,
                "unexpected mounted projected-decal declaration for {name}"
            );
            Ok(readiness)
        };
        let effects = [
            prepare(EFFECTS[0])?,
            prepare(EFFECTS[1])?,
            prepare(EFFECTS[2])?,
        ];
        *active = Some(ProjectedDecals {
            image: image.addr(),
            catalog,
            effects,
        });
        skylinevice_startup_projected_decals_native.store(1, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}

pub(crate) fn projected_decal_effect(image: usize, name: &str) -> Option<Arc<EffectReadiness>> {
    let index = EFFECTS
        .iter()
        .position(|&(effect, _, _, _, _)| effect == name)?;
    let active = DECALS.lock().ok()?;
    let owner = active.as_ref().filter(|owner| owner.image == image)?;
    Some(Arc::clone(&owner.effects[index]))
}

/// Mode-two selector publication. 0 replays 03C5CB8B. 1 rejoins 03C5CBEE.
///
/// # Safety
/// Only ELF 03C5CB8B may supply the mapped writable title image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_decal_hit_selector(
    image: *mut u8,
) -> u32 {
    effect_bridge_result("startup projected-decal hit selector", || {
        if skylinevice_startup_projected_decals_native.load(Ordering::Acquire) == 0 {
            return Ok(0);
        }
        let selector = technique_selector(image.addr(), EFFECTS[0].0, HIT_DETECTION_PRE_SKIN)?;
        unsafe { image.add(HIT_DETECTION_SELECTOR).write(selector) };
        Ok(1)
    })
    .unwrap_or(2)
}

/// `HitDetectionPreSkin` (technique 1 of `vfx_proj_decal_hit_detection`).
const HIT_DETECTION_PRE_SKIN: u32 = 0x5e49_6a20;
/// `HitDetection` (technique 0 of `vfx_proj_decal_hit_detection`, passes 0..8 = CS 2819..2826).
const HIT_DETECTION: u32 = 0x70a0_e26e;

/// The stock technique scan over a declared effect object: the index of `hash`
/// in `+C80[0..+CF8]`, or 0xFF when absent. The native owner keeps the legacy
/// root null, so the same scan runs over the mounted declaration it retains
/// (`+C80` is published from these technique rows in this order by
/// `startup_row180_passtables`, so the index is the same).
fn technique_selector(image: usize, name: &str, hash: u32) -> anyhow::Result<u8> {
    let readiness = projected_decal_effect(image, name)
        .context("missing native projected-decal declaration")?;
    let effect = readiness
        .effect(name)
        .context("missing native projected-decal effect")?;
    let bytes = readiness.catalog().bytes();
    let Some(row) = effect
        .techniques
        .iter()
        .find(|row| name_hash(&bytes[row.name.clone()]) == hash)
    else {
        return Ok(0xff);
    };
    // AL carries the index; 0xFF is the stock "absent" value.
    u8::try_from(row.ordinal)
        .ok()
        .filter(|&selector| selector != 0xff)
        .with_context(|| {
            format!(
                "{name} technique {hash:#010x} ordinal {} does not fit AL",
                row.ordinal
            )
        })
}

/// Row-189 stage 03C66630 technique selector (ELF 03C6731B..03C6734C): stock
/// loads the hit-detection root `[0CD80628]` and scans its `+C80` hashes for
/// `HitDetection` (0x70A0E26E); AL (0xFF when absent) is stored to `[0CD80624]`
/// at 03C67353. With the native decal owner the root is null by contract
/// (03949C6F rejoins 03949CA5 before the three root stores), so the stock load
/// faults at 03C67322. This computes the same index from the retained mounted
/// declaration and rejoins 03C6734C with it in AL; RCX/RDX/RSI are dead there
/// (03C6734C sets EDI/ESI, 0299ADE0 reads only EDI/ESI before writing ECX/EDX).
///
/// Returns 0 to replay the stock load (native owner inactive), `0x100 | AL` to
/// rejoin 03C6734C, anything else rejects (focused UD2).
///
/// # Safety
/// Only ELF 03C6731B may supply the mapped title image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_decal_hit_technique(
    image: *const u8,
) -> u32 {
    effect_bridge_result("startup projected-decal hit technique", || {
        if skylinevice_startup_projected_decals_native.load(Ordering::Acquire) == 0 {
            return Ok(0);
        }
        let selector = technique_selector(image.addr(), EFFECTS[0].0, HIT_DETECTION)?;
        Ok(0x100 | u32::from(selector))
    })
    .unwrap_or(2)
}

/// Trail technique-index bytes [0CDA4038..0CDA403A] (PE = ELF + 0x10000).
const TRAIL_SELECTORS: usize = 0x0cdb_4038;
/// `ProjDecalTrailUpdate`, `…UpdateMeshIndices`, `…Removal` (stored to
/// 0CDA4038/39/3A) and `…Render` (DL, stored to 0CDA403B at 0299F0D4).
const TRAIL_TECHNIQUES: [u32; 4] = [0x354e_aa70, 0x1db0_c60c, 0xdc0a_9e82, 0x4f1b_39fd];

/// Row-189 stage 03C66630 -> `Row189StageBufferViewProducer` (0299EF10) trail
/// technique scans, ELF 0299F016..0299F0CA: stock loads the trail root
/// `[0CD80630]` and scans its `+C80[0..+CF8]` four times; the first three
/// indices (0xFF when absent, all three 0xFF for an empty table at 0299F262)
/// are stored to 0CDA4038/39/3A, the fourth is left in DL and stored to
/// 0CDA403B at 0299F0D4. With the native decal owner the root is null by
/// contract, so the same scans run over the retained mounted declaration. The
/// three bytes are written here; the thunk puts the fourth in the saved DL and
/// rejoins 0299F0CA (RAX/RCX/RSI dead there: EDI/ESI are set and 0299ADE0
/// writes ECX/EDX before reading them).
///
/// Returns 0 to replay the stock load (native owner inactive), `0x100 | DL` to
/// rejoin 0299F0CA, anything else rejects (focused UD2).
///
/// # Safety
/// Only ELF 0299F016 may supply the mapped writable title image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_decal_trail_techniques(
    image: *mut u8,
) -> u32 {
    effect_bridge_result("startup projected-decal trail techniques", || {
        if skylinevice_startup_projected_decals_native.load(Ordering::Acquire) == 0 {
            return Ok(0);
        }
        let mut selectors = [0u8; TRAIL_TECHNIQUES.len()];
        for (selector, &hash) in selectors.iter_mut().zip(&TRAIL_TECHNIQUES) {
            *selector = technique_selector(image.addr(), EFFECTS[1].0, hash)?;
        }
        unsafe {
            image
                .add(TRAIL_SELECTORS)
                .copy_from_nonoverlapping(selectors.as_ptr(), 3)
        };
        Ok(0x100 | u32::from(selectors[3]))
    })
    .unwrap_or(2)
}

/// Pure technique-index scans of the vbuffer root `[0CD80638]` in 02F921C0,
/// keyed by ELF site: the `+C80` hash each one searches.
static VBUFFER_SCANS: std::sync::LazyLock<[(u32, u32); 3]> = std::sync::LazyLock::new(|| [
    // r12 <- ComputeProjDecalResolve (stock 02F9224F..02F92284).
    (sv_core::sym!("DecalVbufferTechniqueSelectorLookup") as u32, 0xe3a5_891e),
    // [rbp-0x91] <- r12b; r12d <- ComputeProjDecalClassify (02F92378..02F924EF).
    (sv_core::sym!("Row188189Row188189Anchor54") as u32, 0xfadf_e20f),
    // AL <- RenderProjDecalResolve (02F92B97..02F92BCA).
    (sv_core::sym!("Row188189Row188189Anchor56") as u32, 0xec3b_22c2),
]);

/// Native technique index for one of [`VBUFFER_SCANS`]. The register effects
/// at each site are reproduced by its thunk (see `attach_ps5_row188_189.py`).
/// Returns 0 to replay the stock load (native owner inactive), `0x100 | index`
/// (0xFF when absent) to rejoin, anything else rejects (focused UD2).
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_prepare_startup_decal_vbuffer_technique(
    image: usize,
    site: u32,
) -> u32 {
    effect_bridge_result("startup projected-decal vbuffer technique", || {
        let &(_, hash) = VBUFFER_SCANS
            .iter()
            .find(|(elf, _)| *elf == site)
            .with_context(|| format!("unknown vbuffer technique scan at ELF {site:#010x}"))?;
        if skylinevice_startup_projected_decals_native.load(Ordering::Acquire) == 0 {
            return Ok(0);
        }
        let selector = technique_selector(image, EFFECTS[2].0, hash)?;
        Ok(0x100 | u32::from(selector))
    })
    .unwrap_or(2)
}

/// Readers of the null decal roots that go beyond the technique table: they
/// select a pass row through `+C68` (technique word, `bextr 0x90F` = first
/// pass) and `+C70` (24-byte pass rows), then bind the stage object `+C60[row+5]`
/// (or hand the root to the technique binder 011DE090) for a console dispatch
/// or draw. Each needs a native pass dispatch of the listed program; until that
/// exists the reader is a named refusal. Every one runs only with live decal
/// work (hit items [0CDA4394]/[0CD7DB10] lists, trail count [0CDA406C], vbuffer
/// draw list), and none is needed by an empty menu frame.
/// `(ELF site, root, technique, pass ordinal, program)`.
#[rustfmt::skip]
static DEEP_READERS: std::sync::LazyLock<[(u32, &str, &str, &str, &str); 28]> = std::sync::LazyLock::new(|| [
    (sv_core::sym!("Row188189Row188189Anchor58") as u32, "hit", "HitDetection", "0", "CS 2819"),
    (sv_core::sym!("Row188189Row188189Anchor59") as u32, "hit", "HitDetection", "1", "CS 2820"),
    (sv_core::sym!("Row188189Row188189Anchor60") as u32, "hit", "HitDetection", "5", "CS 2824"),
    (sv_core::sym!("Row188189Row188189Anchor61") as u32, "hit", "HitDetection", "6", "CS 2825"),
    (sv_core::sym!("Row188189Row188189Anchor62") as u32, "trail", "ProjDecalTrailUpdateMeshIndices", "21", "CS 2844"),
    (sv_core::sym!("Row188189Row188189Anchor63") as u32, "trail", "ProjDecalTrailRemoval", "22", "CS 2845"),
    (sv_core::sym!("Row188189Row188189Anchor64") as u32, "trail", "ProjDecalTrailRemoval", "23", "CS 2846"),
    (sv_core::sym!("Row188189Row188189Anchor65") as u32, "trail", "ProjDecalTrailUpdate", "4", "CS 2832"),
    (sv_core::sym!("Row188189Row188189Anchor66") as u32, "trail", "ProjDecalTrailUpdate", "10+[rbp-0x68]", "CS 2838/2839/2830/2840"),
    (sv_core::sym!("Row188189Row188189Anchor67") as u32, "trail", "ProjDecalTrailUpdate", "10+[rbp-0x68]", "CS 2838/2839/2830/2840"),
    (sv_core::sym!("Row188189Row188189Anchor68") as u32, "trail", "ProjDecalTrailUpdate", "10+[rbp-0x68]", "CS 2838/2839/2830/2840"),
    (sv_core::sym!("Row188189Row188189Anchor69") as u32, "trail", "ProjDecalTrailUpdate", "13", "CS 2840"),
    (sv_core::sym!("Row188189Row188189Anchor70") as u32, "trail", "ProjDecalTrailUpdate", "15", "CS 2833"),
    (sv_core::sym!("Row188189Row188189Anchor71") as u32, "trail", "ProjDecalTrailUpdate", "16", "CS 2841"),
    (sv_core::sym!("Row188189Row188189Anchor72") as u32, "trail", "ProjDecalTrailUpdate", "19", "CS 2837"),
    (sv_core::sym!("Row188189Row188189Anchor73") as u32, "trail", "ProjDecalTrailUpdate", "20", "CS 2843"),
    (sv_core::sym!("Row188189Row188189Anchor74") as u32, "trail", "ProjDecalTrailUpdate", "18", "CS 2836"),
    (sv_core::sym!("Row188189Row188189Anchor75") as u32, "trail", "ProjDecalTrailUpdate", "17", "CS 2842"),
    (sv_core::sym!("Row188189Row188189Anchor76") as u32, "vbuffer", "RenderProjDecalResolve", "0 (011DE090 bind)", "VS 6741 / PS 6792"),
    (sv_core::sym!("Row188189Row188189Anchor77") as u32, "vbuffer", "RenderProjDecalResolve", "0 (011DE090 bind)", "VS 6741 / PS 6792"),
    (sv_core::sym!("Row188189Row188189Anchor78") as u32, "vbuffer", "ComputeProjDecalClassify", "1", "CS 2859"),
    (sv_core::sym!("Row188189Row188189Anchor79") as u32, "vbuffer", "ComputeProjDecalClassify", "2", "CS 2860"),
    (sv_core::sym!("Row188189Row188189Anchor80") as u32, "vbuffer", "ComputeProjDecalClassify", "3", "CS 2861"),
    (sv_core::sym!("Row188189Row188189Anchor81") as u32, "vbuffer", "ComputeProjDecalClassify", "4", "CS 2862"),
    (sv_core::sym!("Row188189Row188189Anchor82") as u32, "vbuffer", "ComputeProjDecalClassify", "4", "CS 2862"),
    (sv_core::sym!("Row188189Row188189Anchor83") as u32, "vbuffer", "ComputeProjDecalResolve", "7", "CS 2865"),
    (sv_core::sym!("Row188189Row188189Anchor84") as u32, "vbuffer", "ComputeProjDecalResolve", "8", "CS 2866"),
    (sv_core::sym!("Row188189Row188189Anchor85") as u32, "vbuffer", "ComputeProjDecalResolve", "8", "CS 2866"),
]);

/// ELF sites of [`DEEP_READERS`], in table order.
#[cfg(test)]
pub(crate) fn deep_reader_sites() -> Vec<u32> {
    DEEP_READERS.iter().map(|row| row.0).collect()
}

/// Deep-reader root provider (`attach_ps5_row188_189.py` `decal_reader` thunks). The thunk loads the
/// stock root register from the result:
///
/// * `0`: replay the stock load (native owner inactive).
/// * `1`: refuse (focused UD2). The reader's program does not lower, needs a graphics bind, or
///   its bindings are not served; the reason is logged as
///   `ELF … reads the null <root> root for <technique> pass <n> (<program>); <reason>`.
/// * anything else: the address of the native effect object (`+C60` stage shells, `+C68` words,
///   `+C70` rows, `+C80` hashes, `+CF8` count) the stock reader then walks unmodified. The legacy
///   cell stays null. The pass is dispatched by `startup_projected_decal_dispatch`.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_guard_startup_projected_decal_reader(image: usize, site: u32) -> usize {
    let root = effect_bridge_result("startup projected-decal reader", || {
        let &(_, root, technique, pass, program) = DEEP_READERS
            .iter()
            .find(|row| row.0 == site)
            .with_context(|| format!("unknown projected-decal reader at ELF {site:#010x}"))?;
        if skylinevice_startup_projected_decals_native.load(Ordering::Acquire) == 0 {
            return Ok(0);
        }
        match crate::startup_projected_decal_dispatch::reader_root(image, site) {
            Ok(object) => {
                ensure!(object > 1, "projected-decal root object address {object:#x}");
                Ok(object)
            }
            Err(error) => anyhow::bail!(
                "ELF {site:#010x} reads the null {root} root for {technique} pass {pass} ({program}); \
                 refused: {error:#}"
            ),
        }
    });
    // `effect_bridge_result` reports an error as `Err`; 1 is the refusal answer.
    root.unwrap_or(1)
}

/// The title clears all three roots at 041697F1. Existing consumers can
/// retain their mounted declarations independently of this publication.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_projected_decals(image: *const u8) -> u32 {
    effect_bridge_result("startup projected-decal retirement", || {
        let mut active = DECALS
            .lock()
            .ok()
            .context("projected-decal lock poisoned")?;
        let Some(owner) = active.as_ref() else {
            return Ok(0);
        };
        ensure!(
            owner.image == image.addr(),
            "projected-decal retirement image changed"
        );
        skylinevice_startup_projected_decals_native.store(0, Ordering::Release);
        let retired = active.take();
        drop(active);
        drop(retired);
        Ok(1)
    })
    .unwrap_or(2)
}
