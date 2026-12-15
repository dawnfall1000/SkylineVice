//! MV-08, 036A7729..036A78E3. Match engine publications to CS2706 by
//! semantic ID. Reflection constrains the set, not the order of either pair.
use crate::{
    native_geometry::title_mem::TitleMemory,
    startup_native_pass_slots::{NativePassLink, PASS_TABLES, semantic_class},
    startup_reader_draws::{SlotKey, Table},
};
use anyhow::{Context, Result, ensure};
use sv_shader::ResourcePath;

const INPUTS: [(u32, Table, &[u32]); 5] = [
    (0x0B9A_AA4C, Table::B, &[0, 0x20]),
    (0x0B9A_AA50, Table::B, &[0, 0x20]),
    (0x0B9A_AAB2, Table::D, &[0x50, 0x70]),
    (0x0B9A_AAB6, Table::D, &[0x50, 0x70]),
    (0x0B9A_AAB8, Table::C, &[0x40]),
];

fn root(link: &NativePassLink, key: &SlotKey) -> Option<u8> {
    link.user[..PASS_TABLES]
        .get(usize::from(key.stage))
        .copied()
}

/// Return the address slot separately. Its pointer load is part of
/// USER[0][0x1288]+0, not an ordinary buffer at byte 0x1288.
pub(crate) fn constant_key(link: &NativePassLink) -> Result<Option<SlotKey>> {
    let mut keys = link
        .keys()
        .into_iter()
        .filter(|k| root(link, k) == Some(0) && u32::from(k.dword) * 8 == 0x1288);
    let Some(key) = keys.next() else {
        return Ok(None);
    };
    ensure!(
        key.table == Table::F && keys.next().is_none(),
        "CS2706 expected one address at USER[0][0x1288], got {key:?} in {:?}",
        link.keys()
    );
    Ok(Some(key))
}

/// Two sampled planes, two storage planes, then the indirect argument buffer.
pub(crate) fn paths(m: &dyn TitleMemory, link: &NativePassLink) -> Result<[ResourcePath; 5]> {
    resolve(m, link, INPUTS)
}

// 036A6AFC..036A6EBF. Keep the engine publication order. The middle
// texture is sampled, the sixth storage image aliases a depth backing.
// These paths describe slots only and do not authorize a depth UAV.
const STORAGE: &[u32] = &[0x60, 0x80, 0xa0, 0xc0, 0xe0, 0x100];
const INITIAL: [(u32, Table, &[u32]); 9] = [
    (0x0B9A_AAE6, Table::D, STORAGE),
    (0x0B9A_AAE8, Table::D, STORAGE),
    (0x0B9A_AAEA, Table::D, STORAGE),
    (0x0B9A_AAB2, Table::D, STORAGE),
    (0x0B9A_AAB6, Table::D, STORAGE),
    (0x0B9A_AA8C, Table::B, &[0x20]),
    (0x0B9A_AAB0, Table::D, STORAGE),
    (0x0B9A_AAA8, Table::C, &[0x50]),
    (0x0B9A_AAB8, Table::C, &[0x40]),
];

pub(super) fn initial(m: &dyn TitleMemory, link: &NativePassLink) -> Result<[ResourcePath; 9]> {
    ensure!(
        link.ordinal == 2705 && link.effect == "tiled_lighting",
        "wrong initial material pass"
    );
    resolve(m, link, INITIAL)
}

fn resolve<const N: usize>(
    m: &dyn TitleMemory,
    link: &NativePassLink,
    inputs: [(u32, Table, &[u32]); N],
) -> Result<[ResourcePath; N]> {
    let keys = link.keys();
    let mut errors = Vec::new();
    let mut resolved = Vec::new();
    for (va, table, allowed) in inputs {
        let result = (|| -> Result<ResourcePath> {
            let id = m.u16_at(m.global(va))?;
            ensure!(id != 0, "unpublished semantic");
            let mut matching = keys.iter().filter(|k| {
                root(link, k) == Some(2)
                    && semantic_class(k.table) == semantic_class(table)
                    && k.slot == id >> 2
            });
            let key = matching
                .next()
                .with_context(|| format!("unlinked {table:?} ID {id:#x}"))?;
            let offset = u32::from(key.dword) * 8;
            ensure!(
                matching.next().is_none() && key.table == table && allowed.contains(&offset),
                "expected unique {table:?} ID {id:#x} in {allowed:x?}, got {key:?}"
            );
            let path = ResourcePath::user(2, offset);
            ensure!(
                !resolved.iter().any(|(_, other)| other == &path),
                "duplicate {} for ID {id:#x}",
                path.key()
            );
            Ok(path)
        })();
        match result {
            Ok(path) => resolved.push((va, path)),
            Err(error) => errors.push(format!("{va:08X} {error:#}")),
        }
    }
    ensure!(
        errors.is_empty(),
        "CS{} failed {errors:?} resolved {resolved:x?} keys {keys:x?}",
        link.ordinal
    );
    let pairs: [(u32, ResourcePath); N] = resolved
        .try_into()
        .map_err(|_| anyhow::anyhow!("CS{} incomplete resource set", link.ordinal))?;
    Ok(pairs.map(|(_, path)| path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        native_geometry::title_mem::FakeMemory, startup_native_pass_slots::NativeSlotTable,
    };

    fn fixture() -> Result<(FakeMemory, NativePassLink)> {
        fixture_for(INPUTS, [0x20, 0, 0x70, 0x50, 0x40], 2706)
    }

    fn fixture_for<const N: usize>(
        inputs: [(u32, Table, &[u32]); N],
        offsets: [u16; N],
        ordinal: usize,
    ) -> Result<(FakeMemory, NativePassLink)> {
        let mut m = FakeMemory::default();
        let mut keys = Vec::new();
        for (i, ((va, table, _), offset)) in inputs.into_iter().zip(offsets).enumerate() {
            let slot = 30 + i as u16;
            m.write(m.g(va), &(slot * 4 + 1).to_le_bytes())?;
            keys.push(SlotKey {
                stage: 1,
                table,
                slot,
                dword: offset / 8,
            });
        }
        let mut user = [0xff; 12];
        user[..2].copy_from_slice(&[0, 2]);
        let table = NativeSlotTable {
            stage: 1,
            side_index: 1,
            block_qwords: 40,
            keys,
        };
        Ok((
            m,
            NativePassLink {
                effect: "tiled_lighting",
                ordinal,
                tables: vec![table],
                user,
                misses: vec![],
            },
        ))
    }

    #[test]
    fn initial_preserves_atomic_and_texel_roles() -> Result<()> {
        let offsets = [0xe0, 0xc0, 0x80, 0xa0, 0x100, 0x20, 0x60, 0x50, 0x40];
        let (m, mut link) = fixture_for(INITIAL, offsets, 2705)?;
        link.tables[0].keys.reverse();
        assert_eq!(
            initial(&m, &link)?,
            offsets.map(|n| ResourcePath::user(2, n.into()))
        );
        link.tables[0].keys[0].dword = 10;
        link.tables[0].keys[1].dword = 8;
        let error = initial(&m, &link).unwrap_err().to_string();
        assert!(error.contains("0B9AAAA8") && error.contains("0B9AAAB8"));
        Ok(())
    }

    #[test]
    fn engine_order_survives_permuted_descriptor_pairs() -> Result<()> {
        let (m, mut link) = fixture()?;
        assert_eq!(constant_key(&link)?, None);
        let key = SlotKey {
            stage: 0,
            table: Table::F,
            slot: 31,
            dword: 0x1288 / 8,
        };
        link.tables.push(NativeSlotTable {
            stage: 0,
            side_index: 0,
            block_qwords: 0x252,
            keys: vec![key],
        });
        assert_eq!(constant_key(&link)?, Some(key));
        assert_eq!(
            paths(&m, &link)?,
            [0x20, 0, 0x70, 0x50, 0x40].map(|b| ResourcePath::user(2, b))
        );
        link.tables[1].keys.push(key);
        assert!(constant_key(&link).is_err());
        Ok(())
    }

    #[test]
    fn reports_all_failed_and_resolved_inputs() -> Result<()> {
        let (m, mut link) = fixture()?;
        let keys = &mut link.tables[0].keys;
        keys[1].dword = 4;
        keys[2].table = Table::B;
        keys[4].stage = 4;
        let error = paths(&m, &link).unwrap_err().to_string();
        for expected in [
            "0B9AAA50",
            "duplicate",
            "0B9AAAB2",
            "0B9AAAB8",
            "b9aaa4c",
            "b9aaab6",
        ] {
            assert!(error.contains(expected), "{error}");
        }
        Ok(())
    }
}
