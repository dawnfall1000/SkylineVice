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
    let keys = link.keys();
    let mut errors = Vec::new();
    let mut resolved = Vec::new();
    for (va, table, allowed) in INPUTS {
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
        "CS2706 failed {errors:?} resolved {resolved:x?} keys {keys:x?}"
    );
    let pairs: [(u32, ResourcePath); 5] = resolved
        .try_into()
        .map_err(|_| anyhow::anyhow!("CS2706 incomplete resource set"))?;
    Ok(pairs.map(|(_, path)| path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        native_geometry::title_mem::FakeMemory, startup_native_pass_slots::NativeSlotTable,
    };

    fn fixture() -> Result<(FakeMemory, NativePassLink)> {
        let mut m = FakeMemory::default();
        let mut keys = Vec::new();
        for (i, ((va, table, _), offset)) in INPUTS
            .into_iter()
            .zip([0x20, 0, 0x70, 0x50, 0x40])
            .enumerate()
        {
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
            block_qwords: 18,
            keys,
        };
        Ok((
            m,
            NativePassLink {
                effect: "tiled_lighting",
                ordinal: 2706,
                tables: vec![table],
                user,
                misses: vec![],
            },
        ))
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
