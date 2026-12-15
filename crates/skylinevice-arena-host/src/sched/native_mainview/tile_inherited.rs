//! MV-08 CS2705 inherited graphics state at the initial material pass.
//! A linked descriptor and a published record do not prove GPU contents.
use crate::{
    startup_native_pass_slots::{NativePassLink, PASS_TABLES},
    startup_reader_chokes::{NativeBinding, resolve_binding},
    startup_reader_draws::{SlotKey, Table},
};
use sv_prim::bind_tables::{BindTables, Bound, SlotClass};

// City33, main FXDB effect 785 variation 2. In binding order, excluding
// the nine local publications in tile_link::initial and the static sampler.
// F uses the offset of the address load, before the final dereference.
const INHERITED: [(u8, u32, Table); 19] = [
    (2, 0x120, Table::F),
    (2, 0x130, Table::F),
    (2, 0, Table::A),
    (0, 0x180, Table::A),
    (2, 0x10, Table::A),
    (0, 0x40, Table::A),
    (0, 0x1280, Table::F),
    (0, 0x3a0, Table::B),
    (0, 0x640, Table::B),
    (0, 0xca0, Table::B),
    (0, 0xac0, Table::B),
    (0, 0x8e0, Table::B),
    (2, 0x128, Table::F),
    (0, 0x160, Table::A),
    (0, 0x4c0, Table::B),
    (0, 0x12a0, Table::F),
    (0, 0x1288, Table::F),
    (0, 0xc0, Table::A),
    (0, 0x920, Table::B),
];

fn describe(image: usize, tables: &BindTables, key: SlotKey) -> String {
    let class = match key.table {
        Table::A | Table::B => SlotClass::C0,
        Table::C | Table::D => SlotClass::C12,
        Table::F => SlotClass::C3,
    };
    let slot = usize::from(key.slot);
    let mut desc = match tables.gfx.get(class, slot) {
        None => "outside-table".into(),
        Some(Bound::Null) => "null".into(),
        Some(Bound::Record(p)) if key.table != Table::F => {
            let token = p.get();
            let state = match resolve_binding(image, token) {
                Ok(Some(NativeBinding::Image { owner, format, .. })) => {
                    format!("{owner}/{format:?}")
                }
                Ok(Some(NativeBinding::Buffer { owner, range, .. })) => format!("{owner}/{range}B"),
                Ok(None) => "stock".into(),
                Err(e) => format!("unresolved({:.80})", e.to_string()),
            };
            format!("{token:#x}/{state}")
        }
        Some(Bound::Transient(t)) => format!("ring{}B", t.bytes),
        Some(other) => format!("{other:?}"),
    };
    if let Some(len @ 1..) = tables.gfx.pending_len(class, slot) {
        desc.push_str(&format!("/pending={len}"));
    }
    format!("{:?}{slot}={desc}", key.table)
}

pub(super) fn inspect(image: usize, link: &NativePassLink, tables: &BindTables) -> String {
    let keys = link.keys();
    INHERITED
        .map(|(user, at, expected)| {
            let matching: Vec<_> = keys
                .iter()
                .copied()
                .filter(|k| {
                    link.user[..PASS_TABLES].get(usize::from(k.stage)) == Some(&user)
                        && u32::from(k.dword) * 8 == at
                })
                .collect();
            let state = match matching.as_slice() {
                [] => "unlinked".into(),
                [key] if key.table == expected => describe(image, tables, *key),
                [key] => format!("expected {expected:?}, got {:?}{}", key.table, key.slot),
                _ => format!(
                    "duplicate({})",
                    matching
                        .iter()
                        .map(|k| format!("{:?}{}", k.table, k.slot))
                        .collect::<Vec<_>>()
                        .join(",")
                ),
            };
            format!("U{user}+{at:x} {state}")
        })
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_native_pass_slots::NativeSlotTable;

    #[test]
    fn separates_unlinked_null_and_duplicate_without_local_outputs() {
        let mut user = [0xff; 12];
        user[..2].copy_from_slice(&[2, 0]);
        let key = |stage, table, slot, offset: u16| SlotKey {
            stage,
            table,
            slot,
            dword: offset / 8,
        };
        let link = NativePassLink {
            effect: "tiled_lighting",
            ordinal: 2705,
            user,
            misses: vec![],
            tables: vec![NativeSlotTable {
                stage: 0,
                side_index: 0,
                block_qwords: 39,
                keys: vec![
                    key(0, Table::B, 1112, 0x20),
                    key(0, Table::A, 285, 0),
                    key(0, Table::F, 75, 0x120),
                    key(0, Table::F, 76, 0x120),
                    key(4, Table::A, 1, 0x10),
                    key(0, Table::B, 86, 0x130),
                ],
            }],
        };
        let report = inspect(0, &link, &BindTables::new(false));
        assert!(report.contains("U2+0 A285=null"));
        assert!(report.contains("U2+10 unlinked"));
        assert!(report.contains("U2+120 duplicate(F75,F76)"));
        assert!(report.contains("U2+130 expected F, got B86"));
        assert!(!report.contains("B1112"));
        assert_eq!(report.matches("U0+").count(), 14);
        assert_eq!(report.matches("U2+").count(), 5);
    }
}
