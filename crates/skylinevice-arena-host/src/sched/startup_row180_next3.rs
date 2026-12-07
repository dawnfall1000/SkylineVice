//! Row 180 next3: vertex-layout identity for native render configurations and
//! the cascade-shadow / directional-shadow effect declarations that feed them.
//!
//! Evidence (ELF VAs; PE RVA = VA + 0x10000; all re-derived from the retail bytes by
//! `test_ps5_row180_next3.py`):
//!
//! * `0252DC90`/`025263C0` hash a 32-byte key through `HashRenderConfiguration`
//!   (`0252EB20`). Key `+8` is an optional vertex-input identity. With a non-null `+8`
//!   *and* a fragment stage on the pass pair (`0252ED2D`), the hash reads the recipe
//!   record: `[rec+0x55]` sign bit set means "derive from the fragment stage input
//!   table" (`0252ED65..`); clear means the cached 64-bit hash at `[rec+0x60]`
//!   (`0252ED4F`). Every startup recipe (`RetailImRectangleVertexRecipeOwner`,
//!   `RetailDefaultTailVertexRecipe*`, built by `0252B240`) is interned with option
//!   `a4 = 0`, so the sign bit is clear and the identity is the cached hash.
//! * The record is built only by `InternRetailImBufferRecipeWords` (`0252B590`): vtable
//!   `0A295D80` at `+0` (`0252B801`, re-stored at `0252BAA1`), `+0x54` count,
//!   `+0x55 = (a4 << 7) + count + 1` (`0252BA8D..BA9B`, `0252BAED..BAF4`), `+0x60` content
//!   hash (`0252B88B`).
//! * The passtables owner used to refuse every key with `+8 != 0`; the late `im`
//!   selector recipes (`0252BC80`: `063262CD`, `02531900` x6, ~100 `im` recipe callers)
//!   and the cascade render recipes (`02F31430`, key `+8` =
//!   `RetailDefaultTailVertexRecipeFourth`) all carry one, so they stopped at the guard.
//!
//! Nothing here fabricates a console object: the layout identity is the engine's own
//! CPU hash, read only after the record's vtable proves it is an engine layout record.
//! A record that needs fragment-stage inputs (sign bit set), or any other pointer, is
//! rejected and the caller takes its original failure path.
use anyhow::{Context, Result, ensure};
use std::sync::atomic::{AtomicU32, Ordering};

const PE_SHIFT: usize = 0x10000;
/// `&unk_A295D80`, the vtable `InternRetailImBufferRecipeWords` stores at `+0`.
pub(crate) static LAYOUT_VTABLE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("MenuVertexDeclDeclarationVtable"));
pub(crate) const LAYOUT_FLAGS: usize = 0x55;
pub(crate) const LAYOUT_HASH: usize = 0x60;
/// Bytes the identity needs (through the 64-bit hash).
pub(crate) const LAYOUT_SPAN: usize = LAYOUT_HASH + 8;

static LAYOUTS: AtomicU32 = AtomicU32::new(0);

/// Pure policy over a record image (`LAYOUT_SPAN` bytes at the record).
pub(crate) fn layout_identity(vtable_expected: u64, record: &[u8]) -> Result<u64> {
    ensure!(record.len() >= LAYOUT_SPAN, "short layout record");
    let vtable = u64::from_le_bytes(record[..8].try_into()?);
    ensure!(
        vtable == vtable_expected,
        "key +8 is not an engine vertex-layout record (vtable {vtable:#x})"
    );
    let flags = record[LAYOUT_FLAGS];
    ensure!(
        flags & 0x7f != 0,
        "layout record was never completed (flags {flags:#04x})"
    );
    ensure!(
        flags & 0x80 == 0,
        "layout derives its identity from fragment-stage inputs (flags {flags:#04x}); not lowered"
    );
    Ok(u64::from_le_bytes(
        record[LAYOUT_HASH..LAYOUT_HASH + 8].try_into()?,
    ))
}

/// Identity of the layout record at `ptr` (key `+8`), or an error that makes the
/// interner reject the key.
///
/// # Safety
/// `ptr` is key `+8` of a key the engine passed to the render-configuration interner:
/// null (never reaches here) or an engine layout record. The first qword is compared
/// before anything else is trusted, exactly like the stock hash dereferences it.
pub(crate) unsafe fn layout_hash(image: usize, ptr: usize) -> Result<u64> {
    ensure!(
        ptr != 0 && ptr & 0xf == 0,
        "unaligned layout record {ptr:#x}"
    );
    let bytes = unsafe { std::slice::from_raw_parts(ptr as *const u8, LAYOUT_SPAN) };
    let hash = layout_identity((image + PE_SHIFT + (*LAYOUT_VTABLE)) as u64, bytes)?;
    let seen = LAYOUTS.fetch_add(1, Ordering::Relaxed) + 1;
    if seen <= 8 || seen.is_power_of_two() {
        eprintln!("ENGINE_ROW180_NEXT3_LAYOUT record={ptr:#x} hash={hash:#018x} seen={seen}");
    }
    Ok(hash)
}

// ------------------------------------------------------------- declarations

/// One admitted `RequireRetailRegisteredShaderEffect` call (`call 03948FC0`).
pub(crate) struct Site {
    pub call: u32,
    pub effect: &'static str,
    /// Engine consumer of the declared object, evidence only.
    pub reader: &'static str,
}

/// Declarations whose post-call code (checked by the test: the first `0x1c0` bytes) reads
/// only `+0xCF8` (technique count), `+0xC80` (technique hashes) and, for `im`, `+0xC68`
/// and `+0xC78`. A null stock result is an immediate AV at `call+0xB`; any other stock
/// outcome is the "You must register" assert or an `sceAgcCreateShader` build.
///
/// `rtdirectionalshadows` (`0299DE94`, name chosen at run time between it and `_bvh8`) is
/// deliberately not admitted: its owner-slot readers are still unresolved
/// (`target/handoff-row180-effects2.md`).
pub(crate) static SITES: std::sync::LazyLock<Vec<Site>> = std::sync::LazyLock::new(|| vec![
    Site {
        call: sv_core::sym!("Row180Next3CascadeshadowsProcessing") as u32,
        effect: "cascadeshadows_processing",
        reader: "02F2F9A0: selector scans at 02F2FBFA..02F2FCCB",
    },
    Site {
        call: sv_core::sym!("LoadRetailCascadedShadowRasterEffect") as u32,
        effect: "cascadeshadows_rendering",
        reader: "02F2F9A0: selector scans at 02F2FE70..02F2FFDF; 02F31430 +C68/+C78",
    },
    Site {
        call: sv_core::sym!("Row180Next3FlagsZeroSite4") as u32,
        effect: "im",
        reader: "02F31430: +CF8/+C80 at 02F319F8/A0D, +C68/+C78 at 02F31A4C/A53",
    },
]);

/// Technique name hashes the engine scans for right after each declaration (`cmp dword
/// [hashes + i*4], imm32`, re-derived from the ELF by the test). A missing hash makes the
/// engine index past the table (`0xFF`), so every one must resolve in the mounted FXDB.
pub(crate) const SELECTORS: &[(&str, &[u32])] = &[
    (
        "cascadeshadows_processing",
        &[
            0x6d3f_2fa4,
            0x10f8_65ab,
            0x3899_33c9,
            0x1d4f_594e,
            0x93ce_46d9,
            0x7481_c008,
        ],
    ),
    (
        "cascadeshadows_rendering",
        &[
            0x16f8_d9ba,
            0x8c5b_4162,
            0x8829_e60d,
            0xd592_c080,
            0x260f_d3a1,
            0x7cd8_f202,
            0x453a_0559,
            0xd188_1969,
            0xcee6_91bd,
        ],
    ),
    ("im", &[0x93f6_a464]),
];

pub(crate) fn site_for_return(elf_return: u32) -> Option<&'static Site> {
    SITES.iter().find(|site| site.call + 5 == elf_return)
}

/// `name` must hold exactly `expected` and its NUL.
unsafe fn guest_name_is(name: *const u8, expected: &str) -> bool {
    if name.is_null() {
        return false;
    }
    let want = expected.as_bytes();
    for (index, byte) in want.iter().enumerate() {
        if unsafe { name.add(index).read() } != *byte {
            return false;
        }
    }
    unsafe { name.add(want.len()).read() == 0 }
}

type Retain = fn(usize, &'static str) -> Result<usize>;

fn retain_tables(image: usize, effect: &'static str) -> Result<usize> {
    super::startup_row180_effect_hooks::retain_effect(image, effect, &[])
}

unsafe fn declare_with(
    retain: Retain,
    image: usize,
    name: *const u8,
    flags: usize,
    ret: usize,
) -> Result<usize> {
    let Some(elf_return) = ret.checked_sub(image + PE_SHIFT) else {
        return Ok(0);
    };
    let Some(site) = u32::try_from(elf_return).ok().and_then(site_for_return) else {
        return Ok(0);
    };
    if flags & 0xFF != 0 || !unsafe { guest_name_is(name, site.effect) } {
        return Ok(0);
    }
    let object = retain(image, site.effect)
        .with_context(|| format!("{} (call {:#010x})", site.effect, site.call))?;
    ensure!(object > 1, "tables for {} are not an object", site.effect);
    eprintln!(
        "ENGINE_ROW180_NEXT3_DECLARE effect={} call={:#010x} object={object:#x} reader=[{}]",
        site.effect, site.call, site.reader
    );
    Ok(object)
}

/// Call-site detour of `call 03948FC0` at the four [`SITES`] (SysV): `image` = PE base,
/// `name` = guest `RDI`, `flags` = guest `RSI`, `ret` = guest return word. Returns the
/// CPU effect object (the thunk hands it back in `RAX`) or 0 to take the stock call,
/// i.e. the original declaration and its original failure.
///
/// # Safety
/// `name` must be null or a guest string; `ret` the untouched guest return word.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_next3_declare(
    image: usize,
    name: *const u8,
    flags: usize,
    ret: usize,
) -> usize {
    match std::panic::catch_unwind(|| unsafe {
        declare_with(retain_tables, image, name, flags, ret)
    }) {
        Ok(Ok(object)) => object,
        Ok(Err(error)) => {
            eprintln!("SkylineVice row 180 next3 declaration left to stock: {error:#}");
            0
        }
        Err(_) => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::bail;

    fn record(vtable: u64, flags: u8, hash: u64) -> Vec<u8> {
        let mut bytes = vec![0u8; 0x80];
        bytes[..8].copy_from_slice(&vtable.to_le_bytes());
        bytes[LAYOUT_FLAGS] = flags;
        bytes[LAYOUT_HASH..LAYOUT_HASH + 8].copy_from_slice(&hash.to_le_bytes());
        bytes
    }

    #[test]
    fn identity_is_the_cached_hash_only_for_engine_records() {
        let vt = 0x1_4A29_5D80;
        // a4 = 0, count 3: flags = count + 1 = 4
        assert_eq!(
            layout_identity(vt, &record(vt, 4, 0xDEAD_BEEF_0123)).unwrap(),
            0xDEAD_BEEF_0123
        );
        // empty-layout path with a4 = 0 stores 0x01
        assert!(layout_identity(vt, &record(vt, 1, 7)).is_ok());
        // a4 = 1 sets bit 7: identity needs the fragment stage inputs
        assert!(layout_identity(vt, &record(vt, 0x84, 7)).is_err());
        // never-completed record, foreign vtable, short record
        assert!(layout_identity(vt, &record(vt, 0, 7)).is_err());
        assert!(layout_identity(vt, &record(vt + 8, 4, 7)).is_err());
        assert!(layout_identity(vt, &record(vt, 4, 7)[..LAYOUT_SPAN - 1]).is_err());
    }

    #[test]
    fn layout_hash_reads_only_after_the_vtable_check() {
        let image = 0x1000usize;
        let vt = (image + PE_SHIFT + (*LAYOUT_VTABLE)) as u64;
        #[repr(align(16))]
        struct Aligned([u8; 0x80]);
        let mut good = Aligned([0; 0x80]);
        good.0.copy_from_slice(&record(vt, 4, 0x55AA_55AA_1234));
        let ptr = good.0.as_ptr() as usize;
        assert_eq!(
            unsafe { layout_hash(image, ptr) }.unwrap(),
            0x55AA_55AA_1234
        );
        assert!(
            unsafe { layout_hash(image + 8, ptr) }.is_err(),
            "other image vtable"
        );
        assert!(unsafe { layout_hash(image, 0) }.is_err());
        assert!(unsafe { layout_hash(image, ptr + 8) }.is_err(), "unaligned");
    }

    #[test]
    fn declaration_admission_is_exact() {
        let mut calls = SITES.iter().map(|s| s.call).collect::<Vec<_>>();
        calls.sort_unstable();
        calls.dedup();
        assert_eq!(calls.len(), SITES.len());
        let image = 0x4000_0000usize;
        fn stub(_: usize, effect: &'static str) -> Result<usize> {
            Ok(0x9000 + effect.len())
        }
        fn fail(_: usize, _: &'static str) -> Result<usize> {
            bail!("no mounted FXDB")
        }
        let ret = |site: &Site| image + PE_SHIFT + site.call as usize + 5;
        for site in SITES.iter() {
            let name = format!("{}\0", site.effect);
            let got = unsafe { declare_with(stub, image, name.as_ptr(), 0, ret(site)) }.unwrap();
            assert_eq!(got, 0x9000 + site.effect.len(), "{}", site.effect);
            // wrong literal, non-zero flags, foreign return word: stock
            let other = "im\0xx\0";
            if site.effect != "im" {
                assert_eq!(
                    unsafe { declare_with(stub, image, other.as_ptr(), 0, ret(site)) }.unwrap(),
                    0
                );
            }
            assert_eq!(
                unsafe { declare_with(stub, image, name.as_ptr(), 1, ret(site)) }.unwrap(),
                0
            );
            assert_eq!(
                unsafe { declare_with(stub, image, name.as_ptr(), 0, ret(site) + 1) }.unwrap(),
                0
            );
            assert_eq!(
                unsafe { declare_with(stub, image, std::ptr::null(), 0, ret(site)) }.unwrap(),
                0
            );
            // a failing owner is an error: the export maps it to 0 (stock, original failure)
            assert!(unsafe { declare_with(fail, image, name.as_ptr(), 0, ret(site)) }.is_err());
        }
        // a caller before the image is stock too
        assert_eq!(
            unsafe { declare_with(stub, usize::MAX, c"im".as_ptr().cast(), 0, 0x10) }.unwrap(),
            0
        );
    }

    #[test]
    fn mounted_fxdb_resolves_every_engine_selector() -> Result<()> {
        use crate::startup_effect_db::{MountedMember, decode_mode_one, name_hash};
        use crate::startup_effect_readiness::EffectReadiness;
        use std::io::{Read, Seek, SeekFrom};
        use std::sync::Arc;
        let Some(path) = sv_core::dump::shaders_rpf_for_test() else { return Ok(()) };
        let Ok(mut file) = std::fs::File::open(&path) else {
            eprintln!("skipped: {} not present", path.display());
            return Ok(());
        };
        file.seek(SeekFrom::Start(0x40000))?;
        let mut bytes = vec![0; 0x0E90_0DBF];
        file.read_exact(&mut bytes)?;
        let member = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
        let db = Arc::new(decode_mode_one(
            MountedMember {
                expected_path: member,
                opened_path: member,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes,
        )?);
        for site in SITES.iter() {
            if db.effect(site.effect).is_none() {
                // `im` lives in the startup member (covered by the late_im mounted test).
                eprintln!("mounted {}: not in the full member, skipped", site.effect);
                continue;
            }
            let ready = EffectReadiness::build_for_effect(Arc::clone(&db), false, site.effect)?;
            let effect = ready.effect(site.effect).context("effect row")?;
            let hashes: Vec<u32> = effect
                .techniques
                .iter()
                .map(|t| name_hash(&db.bytes()[t.name.clone()]))
                .collect();
            let wanted = SELECTORS.iter().find(|(n, _)| *n == site.effect).unwrap().1;
            let missing: Vec<_> = wanted.iter().filter(|h| !hashes.contains(h)).collect();
            eprintln!(
                "mounted {}: {} techniques, {} passes, {}/{} engine selectors resolve",
                site.effect,
                effect.techniques.len(),
                effect.passes.len(),
                wanted.len() - missing.len(),
                wanted.len()
            );
            assert!(
                missing.is_empty(),
                "{}: unresolved {missing:x?}",
                site.effect
            );
            assert!(effect.techniques.len() < 255, "selector byte range");
        }
        Ok(())
    }
}
