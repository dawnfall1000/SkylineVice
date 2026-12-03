//! Owner-native identity and metadata from the mounted startup effect member.
//! Source ranges remain relative to its retained, immutable catalog bytes.

use crate::startup_effect_db::{EffectCatalog, SemanticDeclaration, semantic_declarations};
use anyhow::{Context, Result, ensure};
use std::collections::{BTreeMap, btree_map};
use std::num::NonZeroU16;
use std::ops::Range;

pub(crate) const CLASS_LIMITS: [u16; 4] = [0x730, 0x370, 0, 0x198];
const IM_KEY: (u8, u32) = (0, 0x2124_69a4);
// Widths used by the retail nested writer at 0x00FA331A.
const TYPED_WIDTHS: [usize; 15] = [4, 4, 8, 12, 16, 4, 8, 12, 16, 4, 8, 12, 16, 64, 64];
const AUXILIARY_KEYS: [(u8, u32); 4] = [
    (0, 0x1d97_0b17),
    (3, 0x0748_7391),
    (0, 0x63d6_79ff),
    (3, 0x0afc_9dfb),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct SemanticId(NonZeroU16);

impl SemanticId {
    pub fn value(self) -> u16 {
        self.0.get()
    }
}

#[derive(Clone)]
struct SemanticMetadata {
    /// First owner wins. Range includes the packed fields whose consumers are
    /// still gated on full native renderer lowering.
    row: Range<usize>,
    secondary_name: Option<Range<usize>>,
    nested_rows: Range<usize>,
    scalar_defaults: Vec<(usize, u32)>,
    minimum: u16,
    flags: u8,
    full_member: bool,
}

#[derive(Clone, Default)]
struct SemanticRegistry {
    counters: [u16; 4],
    primary: BTreeMap<(u8, u32), SemanticId>,
    names: BTreeMap<(u8, u16), Box<[u8]>>,
    metadata: BTreeMap<(u8, u32), SemanticMetadata>,
    metadata_aliases: BTreeMap<(u8, u32), (u8, u32)>,
    merges: usize,
}

#[derive(Clone)]
pub(crate) struct EffectSemantics {
    registry: SemanticRegistry,
    pub im: ImEffectInputs,
    pub auxiliary: [SemanticId; 4],
}

#[derive(Clone, Copy)]
pub(crate) struct ImEffectInputs {
    pub ordinal: usize,
    pub semantic: SemanticId,
}

impl EffectSemantics {
    /// Resolve the class and primary hash carried by a rich metadata row.
    /// A plain semantic ID can exist even when its rich row was suppressed.
    pub(crate) fn lookup_rich_semantic(&self, class: u8, hash: u32) -> Option<SemanticId> {
        let query = (class, hash);
        let primary = if self.registry.metadata.contains_key(&query) {
            query
        } else {
            *self.registry.metadata_aliases.get(&query)?
        };
        self.registry.lookup(primary)
    }

    pub(crate) fn rich_size(&self, class: u8, hash: u32) -> Option<u16> {
        let key = (class, hash);
        self.registry
            .metadata
            .get(&key)
            .or_else(|| {
                self.registry
                    .metadata_aliases
                    .get(&key)
                    .and_then(|owner| self.registry.metadata.get(owner))
            })
            .map(|owner| owner.minimum)
    }

    #[allow(dead_code)] // Used by the separately staged default-tail consumer.
    pub fn lookup(&self, class: u8, hash: u32) -> Option<SemanticId> {
        self.registry.lookup((class, hash))
    }

    pub fn counters(&self) -> [u16; 4] {
        self.registry.counters
    }

    pub fn name_count(&self) -> usize {
        self.registry.names.len()
    }

    pub fn metadata_counts(&self) -> (usize, usize, usize, usize) {
        let nested = self
            .registry
            .metadata
            .values()
            .map(|owner| owner.nested_rows.len() / 24)
            .sum();
        let defaults = self
            .registry
            .metadata
            .values()
            .map(|owner| owner.scalar_defaults.len())
            .sum();
        (
            self.registry.metadata.len(),
            self.registry.merges,
            nested,
            defaults,
        )
    }
}

fn word(row: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(row[offset..offset + 2].try_into().unwrap())
}

fn row_string(
    bytes: &[u8],
    declaration: &SemanticDeclaration,
    offset: usize,
) -> Result<Option<Range<usize>>> {
    let start = declaration.record.start;
    let row = &bytes[declaration.record.clone()];
    let relative = usize::from(word(row, offset));
    if relative == 0 {
        return Ok(None);
    }
    let at = start + relative;
    let suffix = bytes
        .get(at..declaration.table_end)
        .context("FXDB semantic name is outside its table")?;
    let len = suffix
        .iter()
        .position(|&byte| byte == 0)
        .context("unterminated FXDB semantic name")?;
    Ok(Some(at..at + len))
}

impl SemanticRegistry {
    fn lookup(&self, key: (u8, u32)) -> Option<SemanticId> {
        self.primary.get(&key).copied()
    }

    #[cfg(test)]
    fn register(&mut self, bytes: &[u8], declaration: &SemanticDeclaration) -> Result<()> {
        self.register_source(bytes, declaration, false)
    }

    fn register_source(
        &mut self,
        bytes: &[u8],
        declaration: &SemanticDeclaration,
        full_member: bool,
    ) -> Result<()> {
        let class = declaration.class;
        if class == 2 {
            return Ok(());
        }
        let key = (class, declaration.hash);
        ensure!(declaration.hash != 0, "zero FXDB semantic key");
        let row = &bytes[declaration.record.clone()];

        let (id, new_primary) = match self.primary.entry(key) {
            btree_map::Entry::Occupied(entry) => (*entry.get(), false),
            btree_map::Entry::Vacant(entry) => {
                let counter = &mut self.counters[usize::from(class)];
                let next = *counter + 1;
                ensure!(
                    next < CLASS_LIMITS[usize::from(class)],
                    "FXDB class {class} semantic counter exhausted"
                );
                *counter = next;
                let name = match row_string(bytes, declaration, 8)? {
                    Some(range) => Box::from(&bytes[range]),
                    None => format!("{:x}", declaration.hash)
                        .into_bytes()
                        .into_boxed_slice(),
                };
                self.names.insert((class, next), name);
                (
                    *entry.insert(SemanticId(
                        NonZeroU16::new((next << 2) | u16::from(row[5] >> 6)).unwrap(),
                    )),
                    true,
                )
            }
        };
        let alias = (class, declaration.alternate_hash);
        if alias.1 != 0 && alias != key {
            if new_primary {
                self.primary.insert(alias, id);
            } else {
                self.primary.entry(alias).or_insert(id);
            }
        }

        if row[3] != 0 {
            ensure!(full_member, "unsupported init FXDB semantic annotation");
            let start = declaration.record.start + usize::from(word(row, 14));
            let end = start + usize::from(row[3]) * 8;
            ensure!(
                start >= declaration.record.end && end <= declaration.table_end,
                "invalid FXDB annotation rows at {start:#x}"
            );
            let (entries, _) = bytes[start..end].as_chunks::<8>();
            if let Some(entry) = entries.iter().find(|entry| {
                u32::from_le_bytes(entry[..4].try_into().unwrap()) & !3 == 0x1c57_54ec
            }) && entry[0] & 3 == 0
                && entry[4..] != [0; 4]
            {
                return Ok(());
            }
        }
        let flags = row[5] & 0x3f;
        let minimum = word(row, 12);
        match self.metadata.entry(key) {
            btree_map::Entry::Occupied(mut entry) => {
                let owner = entry.get_mut();
                owner.minimum = owner.minimum.min(minimum);
                owner.flags |= flags;
                self.merges += 1;
            }
            btree_map::Entry::Vacant(entry) => {
                let count = usize::from(row[4]);
                let base = declaration.record.start;
                let nested_start = base + usize::from(word(row, 6));
                let nested_rows = nested_start..nested_start + 24 * count;
                ensure!(
                    count == 0
                        || (nested_start >= declaration.record.end
                            && nested_rows.end <= declaration.table_end),
                    "invalid FXDB nested semantic rows at {base:#x}"
                );
                let mut scalar_defaults = Vec::new();
                for start in nested_rows.clone().step_by(24) {
                    let nested = &bytes[start..start + 24];
                    for field in [6, 8] {
                        let relative = usize::from(word(nested, field));
                        if relative != 0 {
                            ensure!(full_member, "unsupported named init FXDB nested semantic");
                            let at = start + relative;
                            ensure!(
                                at >= start + 24
                                    && at < declaration.table_end
                                    && bytes[at..declaration.table_end].contains(&0),
                                "invalid nested FXDB semantic name at {at:#x}"
                            );
                        }
                    }
                    let offset = usize::from(word(nested, 10));
                    if offset != 0 {
                        let count = usize::from(word(nested, 2)).max(1);
                        ensure!(
                            full_member || (nested[0] == 9 && count == 1),
                            "unsupported init FXDB nested semantic payload at {start:#x}"
                        );
                        let width = TYPED_WIDTHS
                            .get(usize::from(nested[0]))
                            .copied()
                            .unwrap_or(0);
                        let at = start + offset;
                        ensure!(
                            at + count * width <= declaration.table_end,
                            "truncated FXDB nested semantic payload at {at:#x}"
                        );
                        if nested[0] == 9 && count == 1 {
                            let value = u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
                            scalar_defaults.push((start, value));
                        }
                    }
                }
                entry.insert(SemanticMetadata {
                    row: declaration.record.clone(),
                    secondary_name: row_string(bytes, declaration, 10)?,
                    nested_rows,
                    scalar_defaults,
                    minimum,
                    flags,
                    full_member,
                });
                if alias.1 != 0 {
                    self.metadata_aliases.insert(alias, key);
                }
            }
        }
        Ok(())
    }

    fn table(
        &mut self,
        bytes: &[u8],
        declarations: &[SemanticDeclaration],
        full_member: bool,
    ) -> Result<()> {
        for declaration in declarations {
            self.register_source(bytes, declaration, full_member)?;
        }
        Ok(())
    }
}

pub(crate) fn prepare_effect_semantics(
    catalog: &EffectCatalog,
    im_name: &str,
) -> Result<EffectSemantics> {
    let bytes = catalog.bytes();
    let mut registry = SemanticRegistry::default();
    registry.extend(catalog, false)?;

    let im = catalog
        .effect(im_name)
        .context("missing mounted im effect")?;
    let ordinal = catalog
        .effects
        .iter()
        .position(|effect| std::ptr::eq(effect, im))
        .context("im is outside its owning catalog")?;
    let required = |key| {
        let id = registry
            .lookup(key)
            .with_context(|| format!("missing FXDB semantic {key:?}"))?;
        let metadata = registry
            .metadata
            .get(&key)
            .with_context(|| format!("missing FXDB semantic metadata for {key:?}"))?;
        ensure!(
            !metadata.full_member
                && metadata.row.end <= bytes.len()
                && metadata
                    .secondary_name
                    .as_ref()
                    .is_none_or(|name| name.end <= bytes.len()),
            "invalid FXDB semantic owner span"
        );
        Ok::<_, anyhow::Error>(id)
    };
    let [a, b, c, d] = AUXILIARY_KEYS.map(required);
    let auxiliary = [a?, b?, c?, d?];
    let im = ImEffectInputs {
        ordinal,
        semantic: required(IM_KEY)?,
    };
    Ok(EffectSemantics {
        registry,
        im,
        auxiliary,
    })
}

impl SemanticRegistry {
    fn extend(&mut self, catalog: &EffectCatalog, full_member: bool) -> Result<()> {
        let bytes = catalog.bytes();
        self.table(bytes, &catalog.declarations, full_member)?;
        for stage in &catalog.stages[5] {
            if stage.program.is_some() && !stage.extension.is_empty() {
                let declarations = semantic_declarations(bytes, &stage.extension)?;
                self.table(bytes, &declarations, full_member)?;
            }
        }
        for effect in &catalog.effects {
            for declarations in &effect.semantic_declarations {
                self.table(bytes, declarations, full_member)?;
            }
        }
        Ok(())
    }
}

impl EffectSemantics {
    /// Preserve the startup IDs and the first owner's catalog spans. The
    /// caller keeps both catalogs alive for the lifetime of the merged view.
    pub(crate) fn extend_full_catalog(mut self, catalog: &EffectCatalog) -> Result<Self> {
        self.registry.extend(catalog, true)?;
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn declaration(record: Range<usize>, hash: u32, alternate_hash: u32) -> SemanticDeclaration {
        SemanticDeclaration {
            class: 0,
            hash,
            alternate_hash,
            record,
            table_end: 76,
        }
    }

    #[test]
    fn keeps_primary_identity_and_first_metadata_owner() -> Result<()> {
        let mut bytes = [0; 76];
        bytes[4] = 1;
        bytes[5] = 0x81;
        bytes[6] = 24;
        bytes[12] = 12;
        bytes[24] = 9;
        bytes[34] = 48;
        bytes[72..76].copy_from_slice(&0x3ad1_b717u32.to_le_bytes());
        bytes[53] = 0x44;
        bytes[60] = 4;

        let mut registry = SemanticRegistry::default();
        registry.register(&bytes, &declaration(0..24, 10, 99))?;
        registry.register(&bytes, &declaration(48..72, 10, 99))?;
        let id = registry.lookup((0, 10)).unwrap();
        assert_eq!(registry.lookup((0, 99)), Some(id));
        assert_eq!(&*registry.names[&(0, 1)], b"a");
        assert_eq!(id.value(), 6);
        assert_eq!(registry.counters, [1, 0, 0, 0]);
        let owner = &registry.metadata[&(0, 10)];
        assert_eq!(owner.row, 0..24);
        assert_eq!(owner.nested_rows, 24..48);
        assert_eq!(owner.scalar_defaults, [(24, 0x3ad1_b717)]);
        assert_eq!((owner.minimum, owner.flags), (4, 5));
        assert_eq!(registry.merges, 1);
        Ok(())
    }

    #[test]
    fn fresh_primary_reassigns_alias_but_repeat_primary_does_not() -> Result<()> {
        let bytes = [0; 76];
        let mut registry = SemanticRegistry::default();
        registry.register(&bytes, &declaration(0..24, 1, 99))?;
        registry.register(&bytes, &declaration(24..48, 2, 99))?;
        registry.register(&bytes, &declaration(48..72, 1, 99))?;
        assert_eq!(registry.lookup((0, 1)).unwrap().value(), 4);
        assert_eq!(registry.lookup((0, 99)).unwrap().value(), 8);
        assert_eq!(registry.metadata_aliases[&(0, 99)], (0, 2));
        registry.register(&bytes, &declaration(48..72, 99, 0))?;
        assert_eq!(registry.lookup((0, 99)).unwrap().value(), 8);
        assert_eq!(registry.counters, [2, 0, 0, 0]);
        Ok(())
    }
}
