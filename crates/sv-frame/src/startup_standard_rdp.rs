//! Full-FXDB default shader registration and scalar semantic publication.

use sv_effects::startup_effect_readiness::EffectReadiness;
use sv_core::startup_guard_log::effect_bridge_result;
use sv_effects::startup_full_effects::FullEffectCatalog;
use anyhow::{Context, ensure};
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicU8, Ordering};



const EFFECT_NAME: &str = "standard_rdp_base";
static STOCK_EFFECT_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| (sv_core::sym!("ArenaAttachGlobal406") + 0x10000));
static FULL_FXDB_READY_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("g_retailFullModeOneFxdbReady") + 0x10000);
const PREFIX_COUNT: usize = 2;
const STOCK_SEMANTICS: u32 = 0x1_0000;
const INVALID_SEMANTICS: u32 = 0x2_0000;

// Original registry class, key, and PE destination, in the order at ELF
// 0x0654DBB4..0x0654E227. The stock CPU call at 0x0654DBD3 divides the two blocks.
const SEMANTICS_LEN: usize = 84;
static SEMANTICS: std::sync::LazyLock<[(u8, u32, usize); SEMANTICS_LEN]> = std::sync::LazyLock::new(|| [
    (0, 0xfa3e_02f7, (sv_core::sym!("StandardRdpGlobal0C036AA0") + 0x10000)),
    (0, 0x362b_e893, (sv_core::sym!("StandardRdpGlobal0C036AA2") + 0x10000)),
    (0, 0xfe00_aecb, (sv_core::sym!("StandardRdpGlobal0C0369C2") + 0x10000)),
    (0, 0x25cd_c3c1, (sv_core::sym!("StandardRdpGlobal0C0369C4") + 0x10000)),
    (0, 0x8fde_7540, (sv_core::sym!("StandardRdpGlobal0C0369C6") + 0x10000)),
    (0, 0x819f_baec, (sv_core::sym!("StandardRdpGlobal0C0369C8") + 0x10000)),
    (0, 0x26ac_6217, (sv_core::sym!("StandardRdpGlobal0C0369CA") + 0x10000)),
    (0, 0xc596_7399, (sv_core::sym!("StandardRdpGlobal0C0369CC") + 0x10000)),
    (0, 0x607d_6c78, (sv_core::sym!("StandardRdpGlobal0C0369CE") + 0x10000)),
    (0, 0x4ce9_4b63, (sv_core::sym!("StandardRdpGlobal0C0369D0") + 0x10000)),
    (0, 0x0cde_1598, (sv_core::sym!("StandardRdpGlobal0C0369D2") + 0x10000)),
    (0, 0x5535_97fa, (sv_core::sym!("StandardRdpGlobal0C0369D4") + 0x10000)),
    (0, 0xaab0_ccb1, (sv_core::sym!("StandardRdpGlobal0C0369D6") + 0x10000)),
    (0, 0x01f4_def2, (sv_core::sym!("StandardRdpGlobal0C0369D8") + 0x10000)),
    (0, 0x668c_bc76, (sv_core::sym!("StandardRdpGlobal0C0369DA") + 0x10000)),
    (0, 0x410a_2fc7, (sv_core::sym!("StandardRdpGlobal0C0369DC") + 0x10000)),
    (0, 0xa874_99a5, (sv_core::sym!("StandardRdpGlobal0C0369DE") + 0x10000)),
    (0, 0x38dc_0f51, (sv_core::sym!("StandardRdpGlobal0C0369E0") + 0x10000)),
    (0, 0xfb38_9415, (sv_core::sym!("StandardRdpGlobal0C0369E2") + 0x10000)),
    (0, 0xf10e_2d76, (sv_core::sym!("StandardRdpGlobal0C0369E4") + 0x10000)),
    (0, 0xb2ca_e47b, (sv_core::sym!("StandardRdpGlobal0C0369E6") + 0x10000)),
    (0, 0x47c5_0087, (sv_core::sym!("StandardRdpGlobal0C036AA4") + 0x10000)),
    (0, 0x411d_8e36, (sv_core::sym!("StandardRdpGlobal0C036AA6") + 0x10000)),
    (0, 0x738c_9838, (sv_core::sym!("StandardRdpGlobal0C036AA8") + 0x10000)),
    (0, 0xbfcd_9d5a, (sv_core::sym!("StandardRdpGlobal0C036AAA") + 0x10000)),
    (0, 0x4a53_6606, (sv_core::sym!("StandardRdpGlobal0C036AAC") + 0x10000)),
    (0, 0xbb02_fef2, (sv_core::sym!("StandardRdpGlobal0C036AAE") + 0x10000)),
    (0, 0xbd93_bf83, (sv_core::sym!("StandardRdpGlobal0C036AB0") + 0x10000)),
    (0, 0x136d_4af8, (sv_core::sym!("StandardRdpGlobal0C036AB2") + 0x10000)),
    (0, 0x8b4f_7d5f, (sv_core::sym!("StandardRdpGlobal0C036AB4") + 0x10000)),
    (0, 0x9af5_67b1, (sv_core::sym!("StandardRdpGlobal0C036AB6") + 0x10000)),
    (0, 0x499a_0edc, (sv_core::sym!("StandardRdpGlobal0C036AB8") + 0x10000)),
    (0, 0x514e_9dcd, (sv_core::sym!("StandardRdpGlobal0C036ABA") + 0x10000)),
    (0, 0xbfbd_3bec, (sv_core::sym!("StandardRdpGlobal0C036ABC") + 0x10000)),
    (0, 0x49e0_3c5c, (sv_core::sym!("StandardRdpGlobal0C036ABE") + 0x10000)),
    (0, 0xf580_bdf0, (sv_core::sym!("StandardRdpGlobal0C036AC0") + 0x10000)),
    (0, 0x8395_00c2, (sv_core::sym!("StandardRdpGlobal0C036AC2") + 0x10000)),
    (0, 0xc6f8_aaee, (sv_core::sym!("StandardRdpGlobal0C036AC4") + 0x10000)),
    (0, 0x3094_0d63, (sv_core::sym!("StandardRdpGlobal0C036AC6") + 0x10000)),
    (0, 0xd906_8683, (sv_core::sym!("StandardRdpGlobal0C036AC8") + 0x10000)),
    (0, 0xcba7_b0ba, (sv_core::sym!("StandardRdpGlobal0C036ACA") + 0x10000)),
    (0, 0x12a7_c75b, (sv_core::sym!("StandardRdpGlobal0C036ACC") + 0x10000)),
    (0, 0x861c_93f6, (sv_core::sym!("StandardRdpGlobal0C036ACE") + 0x10000)),
    (0, 0x2f0c_f128, (sv_core::sym!("StandardRdpGlobal0C036AD0") + 0x10000)),
    (0, 0xeb65_cd29, (sv_core::sym!("StandardRdpGlobal0C036AD2") + 0x10000)),
    (0, 0xfac2_2be4, (sv_core::sym!("StandardRdpGlobal0C036AD4") + 0x10000)),
    (0, 0x6097_3391, (sv_core::sym!("StandardRdpGlobal0C036AD6") + 0x10000)),
    (0, 0x822f_6c34, (sv_core::sym!("StandardRdpGlobal0C036AD8") + 0x10000)),
    (0, 0x978b_187c, (sv_core::sym!("StandardRdpGlobal0C036ADA") + 0x10000)),
    (0, 0x2eff_8ebe, (sv_core::sym!("StandardRdpGlobal0C036ADC") + 0x10000)),
    (0, 0xe46b_b90c, (sv_core::sym!("StandardRdpGlobal0C036ADE") + 0x10000)),
    (0, 0xb4d6_ebcd, (sv_core::sym!("StandardRdpGlobal0C036AE0") + 0x10000)),
    (0, 0xad2f_2d78, (sv_core::sym!("StandardRdpGlobal0C036AE2") + 0x10000)),
    (0, 0xbbd2_0f53, (sv_core::sym!("StandardRdpGlobal0C036AE4") + 0x10000)),
    (0, 0xc54c_f740, (sv_core::sym!("StandardRdpGlobal0C036AE6") + 0x10000)),
    (0, 0x1c2e_2198, (sv_core::sym!("StandardRdpGlobal0C036AE8") + 0x10000)),
    (0, 0xb031_2b1d, (sv_core::sym!("StandardRdpGlobal0C036AEA") + 0x10000)),
    (0, 0x92b1_b5ae, (sv_core::sym!("StandardRdpGlobal0C036AEC") + 0x10000)),
    (0, 0xaeaa_26d8, (sv_core::sym!("StandardRdpGlobal0C036AEE") + 0x10000)),
    (0, 0xa938_1606, (sv_core::sym!("StandardRdpGlobal0C036AF0") + 0x10000)),
    (0, 0x3d78_1cda, (sv_core::sym!("StandardRdpGlobal0C036B00") + 0x10000)),
    (0, 0x0d03_90fd, (sv_core::sym!("StandardRdpGlobal0C036B02") + 0x10000)),
    (0, 0x3e80_38db, (sv_core::sym!("StandardRdpGlobal0C036B04") + 0x10000)),
    (0, 0x98a7_3397, (sv_core::sym!("StandardRdpGlobal0C036B10") + 0x10000)),
    (0, 0x29e5_4e39, (sv_core::sym!("StandardRdpGlobal0C036B12") + 0x10000)),
    (0, 0x5bd5_1921, (sv_core::sym!("StandardRdpGlobal0C036B14") + 0x10000)),
    (1, 0xb948_5a8e, (sv_core::sym!("StandardRdpGlobal0C036B16") + 0x10000)),
    (1, 0xec91_b02a, (sv_core::sym!("StandardRdpGlobal0C036B18") + 0x10000)),
    (1, 0x3408_4369, (sv_core::sym!("StandardRdpGlobal0C036B1A") + 0x10000)),
    (1, 0xec36_0600, (sv_core::sym!("StandardRdpGlobal0C036B1C") + 0x10000)),
    (0, 0x7c60_db1d, (sv_core::sym!("StandardRdpGlobal0C036B1E") + 0x10000)),
    (0, 0xdaaf_2ac8, (sv_core::sym!("StandardRdpGlobal0C036B20") + 0x10000)),
    (0, 0x3816_6770, (sv_core::sym!("StandardRdpGlobal0C036B22") + 0x10000)),
    (0, 0x6e87_25e4, (sv_core::sym!("StandardRdpGlobal0C036A94") + 0x10000)),
    (0, 0x0048_742c, (sv_core::sym!("StandardRdpGlobal0C036A96") + 0x10000)),
    (0, 0xe688_861e, (sv_core::sym!("StandardRdpGlobal0C036A98") + 0x10000)),
    (0, 0x3d71_7c13, (sv_core::sym!("StandardRdpGlobal0C036A9A") + 0x10000)),
    (0, 0xa96f_368c, (sv_core::sym!("StandardRdpGlobal0C036A9C") + 0x10000)),
    (0, 0x314b_8c17, (sv_core::sym!("StandardRdpGlobal0C036A9E") + 0x10000)),
    (3, 0xa6d7_79f9, (sv_core::sym!("StandardRdpGlobal0C036B24") + 0x10000)),
    (0, 0x8e78_e380, (sv_core::sym!("StandardRdpGlobal0C036B26") + 0x10000)),
    (0, 0x291c_28ec, (sv_core::sym!("StandardRdpGlobal0C036B28") + 0x10000)),
    (0, 0x6f5b_f8ab, (sv_core::sym!("StandardRdpGlobal0C036B2A") + 0x10000)),
    (0, 0x9970_316d, (sv_core::sym!("StandardRdpGlobal0C036B2C") + 0x10000)),
]);

struct Binding {
    image: usize,
    catalog: Arc<dyn Send + Sync>,
    _readiness: Arc<EffectReadiness>,
    semantic_ids: [u16; SEMANTICS_LEN],
}

static BINDING: Mutex<Option<Binding>> = Mutex::new(None);

/// 0 resumes the original lookup and assertion on a genuine registered-catalog
/// miss, 1 selects the native owner, and 2 preserves a terminal refusal.
///
/// # Safety
/// The byte-checked bridge at ELF 0x0654DBA1 supplies the loaded title image.
pub unsafe fn prepare<S: Default + Send + Sync + 'static>(image: *mut u8, lookup: impl FnOnce() -> anyhow::Result<Arc<FullEffectCatalog<S>>> + std::panic::UnwindSafe, native: &AtomicU8) -> u32 {
    effect_bridge_result("full FXDB default effect registration", || {
        ensure!(!image.is_null(), "missing default effect title image");
        let full = lookup()?;
        ensure!(
            unsafe { image.add((*FULL_FXDB_READY_RVA)).read() } == 1,
            "stock full FXDB ready byte is cold"
        );
        if !full.contains_effect(EFFECT_NAME) {
            return Ok(0);
        }
        ensure!(
            unsafe { image.add((*STOCK_EFFECT_RVA)).cast::<usize>().read_unaligned() } == 0,
            "default shader effect already has a stock owner"
        );
        let catalog: Arc<dyn Send + Sync> = full.clone();
        let mut slot = BINDING.lock().ok().context("default effect owner lock poisoned")?;
        if let Some(binding) = slot.as_ref() {
            ensure!(
                binding.image == image.addr() && Arc::ptr_eq(&binding.catalog, &catalog),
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
            *slot = Some(Binding { image: image.addr(), catalog, _readiness: readiness, semantic_ids });
            native.store(1, Ordering::Release);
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
pub unsafe fn publish_semantics(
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
pub fn is_native() -> bool {
    BINDING.lock().map_or(true, |slot| slot.is_some())
}
