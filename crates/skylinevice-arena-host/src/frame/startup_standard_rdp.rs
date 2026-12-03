//! Full-FXDB default shader registration and scalar semantic publication.

use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_output::startup_full_effect_mount::FullEffectCatalog;
use crate::startup_output::startup_full_effect_mount::full_effects;
use anyhow::{Context, ensure};
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicU8, Ordering};

#[unsafe(no_mangle)]
pub static skylinevice_full_fxdb_standard_rdp_native: AtomicU8 = AtomicU8::new(0);

const EFFECT_NAME: &str = "standard_rdp_base";
const STOCK_EFFECT_RVA: usize = 0x0E40_52C8;
const FULL_FXDB_READY_RVA: usize = 0x0E40_2031;
const PREFIX_COUNT: usize = 2;
const STOCK_SEMANTICS: u32 = 0x1_0000;
const INVALID_SEMANTICS: u32 = 0x2_0000;

// Original registry class, key, and PE destination, in the order at ELF
// 0x0654DBB4..0x0654E227. The stock CPU call at 0x0654DBD3 divides the two blocks.
const SEMANTICS: [(u8, u32, usize); 84] = [
    (0, 0xfa3e_02f7, 0x0c04_6aa0),
    (0, 0x362b_e893, 0x0c04_6aa2),
    (0, 0xfe00_aecb, 0x0c04_69c2),
    (0, 0x25cd_c3c1, 0x0c04_69c4),
    (0, 0x8fde_7540, 0x0c04_69c6),
    (0, 0x819f_baec, 0x0c04_69c8),
    (0, 0x26ac_6217, 0x0c04_69ca),
    (0, 0xc596_7399, 0x0c04_69cc),
    (0, 0x607d_6c78, 0x0c04_69ce),
    (0, 0x4ce9_4b63, 0x0c04_69d0),
    (0, 0x0cde_1598, 0x0c04_69d2),
    (0, 0x5535_97fa, 0x0c04_69d4),
    (0, 0xaab0_ccb1, 0x0c04_69d6),
    (0, 0x01f4_def2, 0x0c04_69d8),
    (0, 0x668c_bc76, 0x0c04_69da),
    (0, 0x410a_2fc7, 0x0c04_69dc),
    (0, 0xa874_99a5, 0x0c04_69de),
    (0, 0x38dc_0f51, 0x0c04_69e0),
    (0, 0xfb38_9415, 0x0c04_69e2),
    (0, 0xf10e_2d76, 0x0c04_69e4),
    (0, 0xb2ca_e47b, 0x0c04_69e6),
    (0, 0x47c5_0087, 0x0c04_6aa4),
    (0, 0x411d_8e36, 0x0c04_6aa6),
    (0, 0x738c_9838, 0x0c04_6aa8),
    (0, 0xbfcd_9d5a, 0x0c04_6aaa),
    (0, 0x4a53_6606, 0x0c04_6aac),
    (0, 0xbb02_fef2, 0x0c04_6aae),
    (0, 0xbd93_bf83, 0x0c04_6ab0),
    (0, 0x136d_4af8, 0x0c04_6ab2),
    (0, 0x8b4f_7d5f, 0x0c04_6ab4),
    (0, 0x9af5_67b1, 0x0c04_6ab6),
    (0, 0x499a_0edc, 0x0c04_6ab8),
    (0, 0x514e_9dcd, 0x0c04_6aba),
    (0, 0xbfbd_3bec, 0x0c04_6abc),
    (0, 0x49e0_3c5c, 0x0c04_6abe),
    (0, 0xf580_bdf0, 0x0c04_6ac0),
    (0, 0x8395_00c2, 0x0c04_6ac2),
    (0, 0xc6f8_aaee, 0x0c04_6ac4),
    (0, 0x3094_0d63, 0x0c04_6ac6),
    (0, 0xd906_8683, 0x0c04_6ac8),
    (0, 0xcba7_b0ba, 0x0c04_6aca),
    (0, 0x12a7_c75b, 0x0c04_6acc),
    (0, 0x861c_93f6, 0x0c04_6ace),
    (0, 0x2f0c_f128, 0x0c04_6ad0),
    (0, 0xeb65_cd29, 0x0c04_6ad2),
    (0, 0xfac2_2be4, 0x0c04_6ad4),
    (0, 0x6097_3391, 0x0c04_6ad6),
    (0, 0x822f_6c34, 0x0c04_6ad8),
    (0, 0x978b_187c, 0x0c04_6ada),
    (0, 0x2eff_8ebe, 0x0c04_6adc),
    (0, 0xe46b_b90c, 0x0c04_6ade),
    (0, 0xb4d6_ebcd, 0x0c04_6ae0),
    (0, 0xad2f_2d78, 0x0c04_6ae2),
    (0, 0xbbd2_0f53, 0x0c04_6ae4),
    (0, 0xc54c_f740, 0x0c04_6ae6),
    (0, 0x1c2e_2198, 0x0c04_6ae8),
    (0, 0xb031_2b1d, 0x0c04_6aea),
    (0, 0x92b1_b5ae, 0x0c04_6aec),
    (0, 0xaeaa_26d8, 0x0c04_6aee),
    (0, 0xa938_1606, 0x0c04_6af0),
    (0, 0x3d78_1cda, 0x0c04_6b00),
    (0, 0x0d03_90fd, 0x0c04_6b02),
    (0, 0x3e80_38db, 0x0c04_6b04),
    (0, 0x98a7_3397, 0x0c04_6b10),
    (0, 0x29e5_4e39, 0x0c04_6b12),
    (0, 0x5bd5_1921, 0x0c04_6b14),
    (1, 0xb948_5a8e, 0x0c04_6b16),
    (1, 0xec91_b02a, 0x0c04_6b18),
    (1, 0x3408_4369, 0x0c04_6b1a),
    (1, 0xec36_0600, 0x0c04_6b1c),
    (0, 0x7c60_db1d, 0x0c04_6b1e),
    (0, 0xdaaf_2ac8, 0x0c04_6b20),
    (0, 0x3816_6770, 0x0c04_6b22),
    (0, 0x6e87_25e4, 0x0c04_6a94),
    (0, 0x0048_742c, 0x0c04_6a96),
    (0, 0xe688_861e, 0x0c04_6a98),
    (0, 0x3d71_7c13, 0x0c04_6a9a),
    (0, 0xa96f_368c, 0x0c04_6a9c),
    (0, 0x314b_8c17, 0x0c04_6a9e),
    (3, 0xa6d7_79f9, 0x0c04_6b24),
    (0, 0x8e78_e380, 0x0c04_6b26),
    (0, 0x291c_28ec, 0x0c04_6b28),
    (0, 0x6f5b_f8ab, 0x0c04_6b2a),
    (0, 0x9970_316d, 0x0c04_6b2c),
];

struct Binding {
    image: usize,
    catalog: Arc<FullEffectCatalog>,
    _readiness: Arc<EffectReadiness>,
    semantic_ids: [u16; SEMANTICS.len()],
}

static BINDING: Mutex<Option<Binding>> = Mutex::new(None);

/// 0 resumes the original lookup and assertion on a genuine registered-catalog
/// miss, 1 selects the native owner, and 2 preserves a terminal refusal.
///
/// # Safety
/// The byte-checked bridge at ELF 0x0654DBA1 supplies the loaded title image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_full_fxdb_standard_rdp(image: *mut u8) -> u32 {
    effect_bridge_result("full FXDB default effect registration", || {
        ensure!(!image.is_null(), "missing default effect title image");
        let full = full_effects()?;
        ensure!(
            unsafe { image.add(FULL_FXDB_READY_RVA).read() } == 1,
            "stock full FXDB ready byte is cold"
        );
        if !full.contains_effect(EFFECT_NAME) {
            return Ok(0);
        }
        ensure!(
            unsafe { image.add(STOCK_EFFECT_RVA).cast::<usize>().read_unaligned() } == 0,
            "default shader effect already has a stock owner"
        );
        let mut slot = BINDING.lock().ok().context("default effect owner lock poisoned")?;
        if let Some(binding) = slot.as_ref() {
            ensure!(
                binding.image == image.addr() && Arc::ptr_eq(&binding.catalog, &full),
                "default effect catalog changed during its lifetime"
            );
        } else {
            let readiness = full.prepare_effect(EFFECT_NAME)?;
            let effect = readiness.effect(EFFECT_NAME).context("missing linked default effect")?;
            let semantic_ids = SEMANTICS.map(|(class, hash, _)| {
                full.semantics().lookup(class, hash).map_or(0, |id| id.value())
            });
            eprintln!(
                "SkylineVice retained mounted {EFFECT_NAME} effect {}, {} techniques and {} passes, semantic prefix {:04x?}",
                effect.ordinal, effect.techniques.len(), effect.passes.len(), &semantic_ids[..PREFIX_COUNT]
            );
            *slot = Some(Binding { image: image.addr(), catalog: full, _readiness: readiness, semantic_ids });
            skylinevice_full_fxdb_standard_rdp_native.store(1, Ordering::Release);
        }
        let binding = slot.as_ref().context("default effect owner publication failed")?;
        for (&(_, _, destination), &id) in SEMANTICS.iter().zip(&binding.semantic_ids).take(PREFIX_COUNT) {
            unsafe { image.add(destination).cast::<u16>().write_unaligned(id) };
        }
        Ok(1)
    }).unwrap_or(2)
}

/// After stock 0x0164CC00, write the remaining scalar cells and return the last
/// ID in EAX for the original store at ELF 0x0654E227.
///
/// # Safety
/// The byte-checked bridge at ELF 0x0654DBD8 supplies the loaded title image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_full_fxdb_standard_rdp_semantics(
    image: *mut u8,
) -> u32 {
    effect_bridge_result("full FXDB startup semantic publication", || {
        let slot = BINDING
            .lock()
            .ok()
            .context("default effect owner lock poisoned")?;
        let Some(binding) = slot.as_ref() else {
            return Ok(STOCK_SEMANTICS);
        };
        ensure!(
            binding.image == image.addr(),
            "default semantic publication changed title image"
        );
        let tail = SEMANTICS.len() - 1;
        for (&(_, _, destination), &id) in SEMANTICS[PREFIX_COUNT..tail]
            .iter()
            .zip(&binding.semantic_ids[PREFIX_COUNT..tail])
        {
            unsafe { image.add(destination).cast::<u16>().write_unaligned(id) };
        }
        Ok(u32::from(binding.semantic_ids[tail]))
    })
    .unwrap_or(INVALID_SEMANTICS)
}

/// Guard the fallback effect consumer before it reads the legacy effect pointer.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_full_fxdb_standard_rdp_is_native() -> bool {
    BINDING.lock().map_or(true, |slot| slot.is_some())
}
