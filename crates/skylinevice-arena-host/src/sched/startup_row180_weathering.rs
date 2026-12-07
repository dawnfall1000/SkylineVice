//! Row 180 weathering FXDB declarations at ELF 0252F389 (PE RVA 0253F389).
//! Separate from startup_weathering.rs / 064D2B11: same mounted name, different
//! cells and consumers. This snapshot contains scalar IDs only, not a guest
//! effect, texture, pass-table pointer, or pipeline.

use crate::startup_guard_log::effect_bridge_result;
use crate::sched::effect_services::full_effects;
use crate::startup_effect_db::name_hash;
use crate::startup_effect_semantics::SemanticId;
use anyhow::{Context, Result, ensure};

const PE_SHIFT: usize = 0x10000;
static CALLER_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| PE_SHIFT + sv_core::sym!("Row180WeatheringCallerReturn"));
static NAME: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| PE_SHIFT + sv_core::sym!("Row180WeatheringAnchorsAnchor50"));
static STOCK_EFFECT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| PE_SHIFT + sv_core::sym!("Row180Weathering3BuildGlobal44"));
const EFFECT: &str = "weathering";
const SELECTORS: [u32; 4] = [0x4e39_b2c1, 0xdd28_cdc9, 0x1b4f_a78d, 0xc536_c366];

// Order of ELF calls to 0299ADE0, not order of their destination cells.
const SEMANTICS: [(u8, u32); 42] = [
    (0, 0xff18_999d),
    (0, 0x2dbb_7eb1),
    (0, 0x5ae3_1d88),
    (0, 0x7d6b_a4fb),
    (0, 0xc94d_d114),
    (0, 0xec36_a45c),
    (0, 0x4c78_110e),
    (0, 0x7922_3804),
    (0, 0x8a95_9608),
    (0, 0xf4bd_6870),
    (1, 0x8511_ff47),
    (1, 0x6786_cb15),
    (1, 0xb7f8_8bae),
    (1, 0xe82f_0877),
    (1, 0xdf84_13a0),
    (1, 0x115e_9bad),
    (1, 0x102b_4da0),
    (1, 0x97e4_7c1a),
    (1, 0x7a70_20cd),
    (1, 0x6a16_9e69),
    (1, 0x245f_1a96),
    (0, 0x0231_7bbc),
    (0, 0x282e_eeee),
    (0, 0x80d9_6af4),
    (0, 0x0692_3342),
    (0, 0x13ad_e625),
    (0, 0x3ad0_0504),
    (0, 0xda02_6b4d),
    (0, 0x7379_54d4),
    (0, 0x7cc9_1648),
    (0, 0x8aea_8372),
    (3, 0x6719_481a),
    (0, 0x8a96_3bac),
    (1, 0x8066_99ff),
    (1, 0x5b85_220a),
    (1, 0xd678_2139),
    (0, 0x409c_115d),
    (1, 0x6868_96d2),
    (1, 0xdce2_2cdb),
    (0, 0x392a_fa09),
    (0, 0xe236_519b),
    (0, 0x4350_f9d3),
];

#[repr(C)]
pub(crate) struct WeatheringDeclaration {
    selectors: [u8; 4],
    semantic_ids: [u16; SEMANTICS.len()],
}
const _: () = assert!(std::mem::offset_of!(WeatheringDeclaration, semantic_ids) == 4);

fn resolve(ordered: &[u32], lookup: impl Fn(u8, u32) -> u16) -> Result<WeatheringDeclaration> {
    let mut selectors = [u8::MAX; 4];
    for (selector, wanted) in selectors.iter_mut().zip(SELECTORS) {
        if let Some(ordinal) = ordered.iter().position(|&hash| hash == wanted) {
            ensure!(
                ordinal < usize::from(u8::MAX),
                "weathering selector aliases FF or wraps"
            );
            *selector = ordinal as u8;
        }
    }
    Ok(WeatheringDeclaration {
        selectors,
        semantic_ids: SEMANTICS.map(|(class, hash)| lookup(class, hash)),
    })
}

/// Returns a frame-owned scalar snapshot, or null to replay the original call.
/// No guest writes occur here, including on panic or catalog mismatch.
///
/// # Safety
/// `image` must be the mapped PE at the checked callsite. The detour owns
/// the returned pointer until the last lookup or an explicit frontier.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_weathering(
    image: *const u8,
    name: usize,
    flags: usize,
    parent_return: usize,
) -> *mut WeatheringDeclaration {
    effect_bridge_result("row 180 weathering FXDB declaration", || {
        let base = image.addr();
        if image.is_null()
            || base.checked_add(*NAME) != Some(name)
            || base.checked_add(*CALLER_RETURN) != Some(parent_return)
            || flags != 0
            || unsafe { image.add(*STOCK_EFFECT).cast::<usize>().read_unaligned() } != 0
        {
            return Ok(std::ptr::null_mut());
        }
        let full = full_effects()?;
        let readiness = full.prepare_effect(EFFECT)?;
        let catalog = readiness.catalog();
        ensure!(
            std::ptr::eq(catalog, full.effect_catalogs()[1]),
            "weathering is not from the full FXDB"
        );
        let row = readiness
            .effect(EFFECT)
            .context("missing weathering effect")?;
        let bytes = catalog.bytes();
        let mut ordered = vec![None; row.techniques.len()];
        for technique in &row.techniques {
            let dest = ordered
                .get_mut(technique.ordinal)
                .context("weathering ordinal outside its row")?;
            ensure!(dest.is_none(), "duplicate weathering ordinal");
            *dest = Some(name_hash(
                bytes
                    .get(technique.name.clone())
                    .context("weathering technique name")?,
            ));
        }
        let hashes: Vec<_> = ordered
            .into_iter()
            .collect::<Option<_>>()
            .context("missing weathering ordinal")?;
        let declaration = resolve(&hashes, |class, hash| {
            full.semantics()
                .lookup(class, hash)
                .map_or(0, SemanticId::value)
        })?;
        Ok(Box::into_raw(Box::new(declaration)))
    })
    .unwrap_or(std::ptr::null_mut())
}

/// # Safety
/// The pointer must be null or be transferred once from the invocation slot.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_drop_row180_weathering(
    snapshot: *mut WeatheringDeclaration,
) {
    if !snapshot.is_null() {
        unsafe { drop(Box::from_raw(snapshot)) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_match_and_absent_selectors_are_exact() {
        let p = resolve(&[9, SELECTORS[2], SELECTORS[0], SELECTORS[2]], |_, _| 0).unwrap();
        assert_eq!(p.selectors, [2, 255, 1, 255]);
        assert_eq!(resolve(&[], |_, _| 0).unwrap().selectors, [255; 4]);
        let mut oversized = vec![0; 256];
        oversized[255] = SELECTORS[0];
        assert!(resolve(&oversized, |_, _| 0).is_err());
    }

    #[test]
    fn classes_and_late_keys_are_not_reordered() {
        let p = resolve(&[], |class, hash| match (class, hash) {
            (0, 0xff18_999d) => 0x102,
            (3, 0x6719_481a) => 0x304,
            (1, 0x5b85_220a) => 0x506,
            (0, 0x4350_f9d3) => 0x708,
            _ => 0,
        })
        .unwrap();
        assert_eq!(p.semantic_ids[0], 0x102);
        assert_eq!(p.semantic_ids[31], 0x304);
        assert_eq!(p.semantic_ids[34], 0x506);
        assert_eq!(p.semantic_ids[41], 0x708);
        assert_eq!(p.semantic_ids[40], 0);
    }
}
