//! Catalog lookup and parameter defaults used by the stock SPS1 row loop.

use crate::startup_effect_db::{Effect, EffectCatalog, name_hash};
use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_output::startup_full_effect_mount::FullEffectCatalog;
use crate::startup_output::startup_full_effect_mount::full_effects;
use anyhow::{Context, Result, ensure};
use std::sync::Arc;

const FIRST_BYTE: u32 = 0x7abb_dbc0;
const SECOND_BYTE: u32 = 0x216a_33d8;
const MASK: u32 = 0xfbb6_7308;
const BOOLEAN: u32 = 0xa26d_b5e4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PresetDefaults {
    pub(crate) byte_40: u8,
    pub(crate) byte_41: u8,
    pub(crate) mask_42: u16,
}

#[derive(Clone)]
pub(crate) struct ResolvedPresetEffect {
    owner: Arc<FullEffectCatalog>,
    member: usize,
    pub(crate) ordinal: usize,
    pub(crate) effect_name_hash: u32,
    pub(crate) defaults: PresetDefaults,
}

impl ResolvedPresetEffect {
    pub(crate) fn catalog(&self) -> &EffectCatalog {
        self.owner.effect_catalogs()[self.member]
    }

    pub(crate) fn effect(&self) -> &Effect {
        &self.catalog().effects[self.ordinal]
    }

    pub(crate) fn effect_name(&self) -> &[u8] {
        &self.catalog().bytes()[self.effect().name.clone()]
    }

    pub(crate) fn effect_c_name(&self) -> &std::ffi::CStr {
        debug_assert_eq!(name_hash(self.effect_name()), self.effect_name_hash);
        let name = &self.effect().name;
        std::ffi::CStr::from_bytes_with_nul(&self.catalog().bytes()[name.start..=name.end])
            .expect("catalog verified the serialized C name")
    }

    /// Validate typed links when an actual GPU consumer identifies its pass.
    /// Preset insertion itself uses the retained effect's parameters and name.
    #[allow(dead_code)]
    pub(crate) fn prepare_readiness(&self) -> Result<Arc<EffectReadiness>> {
        self.owner
            .prepare_effect(std::str::from_utf8(self.effect_name())?)
    }
}

/// Stock resolves a normalized hash, including its initial quote syntax.
/// The caller retains the effect identity and decides how to handle a miss.
pub(crate) fn resolve_preset_effect(name: &[u8]) -> Result<Option<ResolvedPresetEffect>> {
    let full = full_effects()?;
    let Some((member, ordinal, effect_name_hash, defaults)) =
        resolve_catalogs(full.effect_catalogs(), name)?
    else {
        return Ok(None);
    };
    Ok(Some(ResolvedPresetEffect {
        owner: full,
        member,
        ordinal,
        effect_name_hash,
        defaults,
    }))
}

/// Both source namespaces are retained. The full merge rejects duplicate
/// effect keys, so a hit has a single owner and member-local stage namespace.
fn resolve_catalogs(
    catalogs: [&EffectCatalog; 2],
    name: &[u8],
) -> Result<Option<(usize, usize, u32, PresetDefaults)>> {
    let text = name.split(|&byte| byte == 0).next().unwrap_or_default();
    let text = if let Some(quoted) = text.strip_prefix(b"\"") {
        quoted
            .split(|&byte| byte == b'"')
            .next()
            .unwrap_or_default()
    } else {
        text
    };
    let key = name_hash(text);
    for (member, catalog) in catalogs.into_iter().enumerate() {
        let Some((ordinal, effect)) = catalog.effect_by_hash(key) else {
            continue;
        };
        // The serialized name becomes stock effect+0xD08 at 0x085492A6.
        let name_key = name_hash(&catalog.bytes()[effect.name.clone()]);
        let defaults = parameter_defaults(&catalog.bytes()[effect.parameters.clone()])?;
        return Ok(Some((member, ordinal, name_key, defaults)));
    }
    Ok(None)
}

fn default_mask(value: u8) -> u16 {
    (0xff00u32 | 1_u32.rotate_left(u32::from(value))) as u16
}

fn parameter_defaults(bytes: &[u8]) -> Result<PresetDefaults> {
    let count = usize::from(
        *bytes
            .get(0x0b)
            .context("truncated FXDB preset parameters")?,
    );
    let rows = if count == 0 {
        &[][..]
    } else {
        let offset = bytes
            .get(0x16..0x18)
            .context("truncated FXDB preset annotation offset")?;
        let start = 8 + usize::from(u16::from_le_bytes(offset.try_into().unwrap()));
        ensure!(
            start >= 0x18,
            "FXDB preset annotations overlap their header"
        );
        bytes
            .get(start..start + count * 8)
            .context("truncated FXDB preset annotation table")?
    };
    let (rows, _) = rows.as_chunks::<8>();
    let value = |key| {
        rows.iter()
            .find_map(|row| {
                let tag = u32::from_le_bytes(row[..4].try_into().unwrap());
                (tag & !3 == key)
                    .then(|| (tag & 3, u32::from_le_bytes(row[4..].try_into().unwrap())))
            })
            .and_then(|(tag, value)| (tag == 0).then_some(value))
    };
    let byte_40 = value(SECOND_BYTE)
        .or_else(|| value(FIRST_BYTE))
        .unwrap_or_default() as u8;
    let byte_41 = u8::from(value(BOOLEAN).is_some_and(|payload| payload != 0));
    let mask_42 = value(MASK).map_or_else(|| default_mask(byte_40), |payload| payload as u16);
    Ok(PresetDefaults {
        byte_40,
        byte_41,
        mask_42,
    })
}
