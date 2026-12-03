//! Isolated CPU metadata owner for the named part of ELF 03947E20.
//!
//! No guest globals, generation pool, migration, frame scheduling or GPU dispatch.
//! Keep the existing guard at 0647E19C; building this snapshot cannot rejoin it.

use crate::startup_effect_db::{Effect, EffectCatalog, name_hash};
use crate::startup_effect_semantics::EffectSemantics;
use anyhow::{Context, Result, ensure};
use std::{collections::BTreeMap, sync::Arc};

const SIM: [u32; 9] = [
    0x2e69_79d9,
    0x3cc5_510f,
    0x2910_f5a6,
    0x598d_01b4,
    0x5208_582b,
    0x500f_6c37,
    0xe03b_1ee7,
    0xb570_00f0,
    0xb9ec_542f,
];
const WAVE: usize = 7;
const POSE: [u32; 5] = [
    0x4459_1738,
    0xed98_b5c5,
    0xcbd0_10bf,
    0xf89a_64aa,
    0x26c9_bd4b,
];
const POSE_SEMANTIC: u32 = 0xb9bf_1fa1;
const GENERATE: [u32; 1] = [0x6131_29f1];
const DRAW: [u32; 2] = [0x302f_9e7a, 0x0094_e9ef];
const DRAW_SUFFIXES: [u16; 8] = [2, 3, 4, 8, 16, 32, 64, 128];
const MODIFY: [u32; 4] = [0x7b24_5df5, 0xdfc0_0b35, 0xb0d9_06b9, 0xa086_0af6];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Selector(u8);

impl Selector {
    const MISSING: Self = Self(u8::MAX);

    pub(crate) fn stock_byte(self) -> u8 {
        self.0
    }

    /// Only the byte stored by stock; not a pass ordinal or a readiness claim.
    pub(crate) fn ordinal(self) -> Option<usize> {
        (self != Self::MISSING).then_some(self.0.into())
    }
}

/// The mounted family-5 program selected by the first WavePerSpline variation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ComputeStageOrdinal(pub(crate) u32);

struct Entry<const N: usize> {
    effect_ordinal: usize,
    selectors: [Selector; N],
}

/// Effect ordinals and stage ordinals are scoped to this borrowed catalog.
pub(crate) struct EffectRow<'a, const N: usize> {
    pub(crate) catalog: &'a EffectCatalog,
    pub(crate) effect_ordinal: usize,
    pub(crate) selectors: [Selector; N],
}

impl<const N: usize> EffectRow<'_, N> {
    pub(crate) fn effect(&self) -> &Effect {
        &self.catalog.effects[self.effect_ordinal]
    }
}

pub(crate) struct SimRow<'a> {
    pub(crate) row: EffectRow<'a, 9>,
    pub(crate) wave_first_stage: Option<ComputeStageOrdinal>,
}

pub(crate) struct PoseRow<'a> {
    pub(crate) row: EffectRow<'a, 5>,
    pub(crate) semantic: u16,
}

pub(crate) struct DrawRow<'a> {
    /// Selectors are ordered [hardware, software]. Software is searched only for suffix 128.
    pub(crate) row: EffectRow<'a, 2>,
    pub(crate) flags: u16,
}

pub(crate) struct SmhRegistry {
    catalog: Arc<EffectCatalog>,
    sim: BTreeMap<u16, (Entry<9>, Option<ComputeStageOrdinal>)>,
    pose: BTreeMap<u16, (Entry<5>, u16)>,
    generate: BTreeMap<u16, Entry<1>>,
    draw: BTreeMap<u16, Entry<2>>,
    modify: Entry<4>,
    wave_available: bool,
}

fn gen_suffixes() -> impl Iterator<Item = u16> {
    (0..512)
        .step_by(32)
        .flat_map(|high| [1, 2, 4, 8, 16].map(move |low| high + low))
}

fn technique_word(catalog: &EffectCatalog, effect: &Effect, ordinal: usize) -> Option<u32> {
    catalog.bytes()[effect.techniques.clone()]
        .as_chunks::<4>()
        .0
        .get(ordinal)
        .copied()
        .map(u32::from_le_bytes)
}

fn first_compute(
    catalog: &EffectCatalog,
    effect: &Effect,
    selector: Selector,
) -> Option<ComputeStageOrdinal> {
    let word = technique_word(catalog, effect, selector.ordinal()?)?;
    let pass = ((word >> 15) & 0x1ff) as usize;
    let local = catalog.bytes()[effect.passes.clone()]
        .as_chunks::<24>()
        .0
        .get(pass)?[5];
    let index = usize::from(local.checked_sub(1)?);
    let ordinal = *effect.family_indices[5].get(index)?;
    catalog.stages[5].get(ordinal as usize)?.program.as_ref()?;
    Some(ComputeStageOrdinal(ordinal))
}

fn checked_wave(stage: Option<ComputeStageOrdinal>, selector: Selector) -> Selector {
    if stage.is_some() {
        selector
    } else {
        Selector::MISSING
    }
}

fn lookup<const N: usize>(
    catalog: &EffectCatalog,
    name: &str,
    hashes: [u32; N],
) -> Result<Entry<N>> {
    let (effect_ordinal, effect) = catalog
        .effect_by_hash(name_hash(name.as_bytes()))
        .with_context(|| format!("required mounted SMH effect {name} is absent"))?;
    ensure!(
        catalog.effect(name).is_some(),
        "SMH effect hash collision for {name}"
    );
    let names = &catalog.bytes()[effect.technique_names.clone()];
    let mut selectors = [Selector::MISSING; N];
    let mut found = [false; N];
    for (ordinal, &raw) in catalog.bytes()[effect.techniques.clone()]
        .as_chunks::<4>()
        .0
        .iter()
        .enumerate()
    {
        let word = u32::from_le_bytes(raw);
        let technique = names[(word & 0x7fff) as usize..]
            .split(|&b| b == 0)
            .next()
            .unwrap_or_default();
        ensure!(
            technique.is_ascii() && !technique.is_empty() && technique[0] != b'"',
            "unsupported SMH technique name for {name}"
        );
        ensure!(
            !(technique.len() > 5
                && technique[technique.len() - 5..].starts_with(b"_sm")
                && technique[technique.len() - 2..]
                    .iter()
                    .all(u8::is_ascii_digit)),
            "SMH technique name requires retail shader-model rewrite for {name}"
        );
        let hash = name_hash(technique);
        if let Some(slot) = hashes
            .iter()
            .position(|&wanted| wanted == hash)
            .filter(|&i| !found[i])
        {
            // Stock finds the first matching hash, then stores AL (including FF).
            selectors[slot] = Selector(ordinal as u8);
            found[slot] = true;
        }
    }
    Ok(Entry {
        effect_ordinal,
        selectors,
    })
}

impl SmhRegistry {
    /// `catalog` and `semantics` must be the same full mode-one publication; the
    /// init member has no SMH effects. Missing techniques are valid stock FF rows.
    pub(crate) fn build(catalog: Arc<EffectCatalog>, semantics: &EffectSemantics) -> Result<Self> {
        ensure!(
            catalog.logical_path.as_ref() == "platform:/shaders/v2/fxdb/sga_ps5_final.fxdb",
            "SMH registry requires the verified full FXDB member"
        );
        let mut sim = BTreeMap::new();
        let mut wave_available = true;
        for suffix in 0..8 {
            let mut row = lookup(&catalog, &format!("smh_sim_{suffix}"), SIM)?;
            let stage = first_compute(
                &catalog,
                &catalog.effects[row.effect_ordinal],
                row.selectors[WAVE],
            );
            row.selectors[WAVE] = checked_wave(stage, row.selectors[WAVE]);
            wave_available &= row.selectors[WAVE] != Selector::MISSING;
            sim.insert(suffix + 1, (row, stage));
        }
        let mut pose = BTreeMap::new();
        for suffix in 0..3 {
            let row = lookup(&catalog, &format!("smh_pose_{suffix}"), POSE)?;
            let semantic = if suffix == 2 {
                // 0299ADE0 uses zero on a lookup miss; do not hardcode a replay ID.
                semantics
                    .lookup(3, POSE_SEMANTIC)
                    .map_or(0, |id| id.value())
            } else {
                0
            };
            pose.insert(suffix + 1, (row, semantic));
        }
        let mut generate = BTreeMap::new();
        for suffix in gen_suffixes() {
            generate.insert(
                suffix + 1,
                lookup(&catalog, &format!("smh_gen_{suffix}"), GENERATE)?,
            );
        }
        let mut draw = BTreeMap::new();
        for suffix in DRAW_SUFFIXES {
            let name = format!("smh_draw_{suffix}");
            let row = if suffix == 128 {
                lookup(&catalog, &name, DRAW)?
            } else {
                let hw = lookup(&catalog, &name, [DRAW[0]])?;
                Entry {
                    effect_ordinal: hw.effect_ordinal,
                    selectors: [hw.selectors[0], Selector::MISSING],
                }
            };
            draw.insert(suffix + 1, row);
        }
        let modify = lookup(&catalog, "smh_modify", MODIFY)?;
        Ok(Self {
            catalog,
            sim,
            pose,
            generate,
            draw,
            modify,
            wave_available,
        })
    }

    fn view<const N: usize>(&self, entry: &Entry<N>) -> EffectRow<'_, N> {
        EffectRow {
            catalog: &self.catalog,
            effect_ordinal: entry.effect_ordinal,
            selectors: entry.selectors,
        }
    }

    pub(crate) fn wave_available(&self) -> bool {
        self.wave_available
    }

    pub(crate) fn sim(&self, key: u16) -> Option<SimRow<'_>> {
        let (entry, stage) = self.sim.get(&key)?;
        Some(SimRow {
            row: self.view(entry),
            wave_first_stage: *stage,
        })
    }

    pub(crate) fn pose(&self, key: u16) -> Option<PoseRow<'_>> {
        let (entry, semantic) = self.pose.get(&key)?;
        Some(PoseRow {
            row: self.view(entry),
            semantic: *semantic,
        })
    }

    pub(crate) fn generate(&self, key: u16) -> Option<EffectRow<'_, 1>> {
        self.generate.get(&key).map(|entry| self.view(entry))
    }

    pub(crate) fn draw(&self, key: u16) -> Option<DrawRow<'_>> {
        let entry = self.draw.get(&key)?;
        Some(DrawRow {
            row: self.view(entry),
            flags: key - 1,
        })
    }

    pub(crate) fn modify(&self) -> EffectRow<'_, 4> {
        self.view(&self.modify)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legal_generate_suffixes_are_sparse_and_ordered() {
        let values = gen_suffixes().collect::<Vec<_>>();
        assert_eq!(values.len(), 80);
        assert_eq!(&values[..6], &[1, 2, 4, 8, 16, 33]);
        assert_eq!(&values[75..], &[481, 482, 484, 488, 496]);
        assert!(values.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn absent_wave_stage_disables_only_its_selector() {
        assert_eq!(checked_wave(None, Selector(7)).stock_byte(), 0xff);
        assert_eq!(
            checked_wave(Some(ComputeStageOrdinal(0)), Selector(7)).ordinal(),
            Some(7)
        );
        assert_eq!(Selector::MISSING.ordinal(), None);
    }
}
