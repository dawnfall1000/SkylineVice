//! Stock replay of the FXDB global constant-buffer record registry
//! (`xmmword_E3F5100`, "FxdbCbRecordRegistry").
//!
//! Stock builds it inside `LoadMountedEffectDatabase` (08547EE0): first the SGD
//! side records (08548EC8..08548FB4), then, under
//! `RetailFxdbEffectPublicationLock`, each effect's constant-buffer items in
//! `DeserializeFxdbEffect` (0851F08D..0851F41A). The native FXDB bridges return
//! before that parse, so this module replays exactly those record loops over the
//! decoded catalog. The registry itself (hash, probe, insert, growth, offsets)
//! stays the title's: [`TitleRegistry`] is implemented by the arena host with
//! calls into the stock allocator and the stock insert helper 040407A0.

use crate::startup_effect_db::{CbufferItem, EffectCatalog};
use std::fmt;

/// Number of rows in the static rotating frame constant row key table
/// `dword_9E1C6E0` read by `PrepareRetailFullReadyRotatingConstantBuffer` (0394F6A0).
pub const ROW_KEY_COUNT: usize = 62;

/// Byte offset of the u32 record key; stock zeroes the u64 there in the stored copy.
pub const KEY_OFFSET: usize = 0x10;

/// The title registry operations the stock loops use. Pointers are title
/// addresses (title heap); the implementation must only call stock code.
pub trait TitleRegistry {
    /// `RetailTlsAllocatorAllocate(size, 8)` (005D0100) on the calling title thread.
    fn allocate(&mut self, size: u32) -> usize;
    /// `RetailTlsAllocatorFree(ptr, rsi)` (003A4CA0); stock passes the key in `rsi` (08548FD7).
    fn free(&mut self, record: usize, key: u32);
    /// Stock probe (inline in 08548F0A / 0851F1A9): `None` when the capacity or
    /// the key is zero or the key is absent; else `EffectRegistryRelativeBase + offset`.
    fn find(&self, key: u32) -> Option<usize>;
    /// Stock `040407A0(&out, key)` then `table[out.idx].offset = record - base`
    /// (0 for a null record), 08548F82..08548FA6 / 0851F2E2..0851F30D.
    fn insert(&mut self, key: u32, record: usize);
    /// First qword of a title record (dedup compare, 08548FCA / 0851F403).
    fn first_qword(&self, record: usize) -> u64;
    /// Copy `bytes` to the title record and zero its u64 at [`KEY_OFFSET`].
    fn store(&mut self, record: usize, bytes: &[u8]);
    /// `RetailFxdbEffectPublicationLock` (0E3F2010) through 00001050 / 00001000.
    fn lock_effects(&mut self);
    fn unlock_effects(&mut self);
}

/// The stock loop would execute `INT 41` here.
#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    /// A side record shares its key with a registered record whose first
    /// qword differs (08548FDE).
    ConflictingSideRecord { index: usize, key: u32 },
    /// An inline effect record shares its key with a registered record whose
    /// first qword differs (0851F40C via 0851F40A).
    ConflictingInlineRecord { effect: usize, item: usize, key: u32 },
    /// A by-key reference that the registry does not hold (0851F0CD/0851F0DB/0851F12C).
    UnresolvedReference { effect: usize, item: usize, key: u32 },
    /// A record shorter than the stock key slot (the stock loop would read and
    /// zero past it).
    ShortRecord { effect: Option<usize>, item: usize, len: usize },
}

impl fmt::Display for Refusal {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ConflictingSideRecord { index, key } => write!(
                out,
                "side record {index} key {key:#010x} conflicts with a registered record (stock INT 41 at 08548FDE)"
            ),
            Self::ConflictingInlineRecord { effect, item, key } => write!(
                out,
                "effect {effect} inline record {item} key {key:#010x} conflicts with a registered record (stock INT 41 at 0851F40C)"
            ),
            Self::UnresolvedReference { effect, item, key } => write!(
                out,
                "effect {effect} item {item} references unregistered key {key:#010x} (stock INT 41 at 0851F40C)"
            ),
            Self::ShortRecord { effect, item, len } => write!(
                out,
                "{} record {item} has {len} bytes, shorter than its key slot",
                if effect.is_some() { "inline" } else { "side" }
            ),
        }
    }
}

impl std::error::Error for Refusal {}

/// What one FXDB mount added to the registry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Published {
    /// Side records inserted (new keys).
    pub side_inserted: usize,
    /// Side records whose key was already present with an equal first qword (freed).
    pub side_duplicates: usize,
    /// Inline records inserted (new keys).
    pub inline_inserted: usize,
    /// Inline records already present with an equal first qword (not copied).
    pub inline_duplicates: usize,
    /// Inline records with a zero u64 at +0x10 (stock skips them, 0851F192).
    pub inline_unkeyed: usize,
    /// By-key references resolved.
    pub references: usize,
}

impl Published {
    pub fn records(&self) -> usize {
        self.side_inserted + self.inline_inserted
    }
}

/// Copy a record as the stock loops store it: the file bytes with the u64 at
/// [`KEY_OFFSET`] zeroed. Returns the key (u32 at +0x10) and that u64.
pub fn take_record_key(record: &mut [u8]) -> (u32, u64) {
    let slot: &mut [u8; 8] = (&mut record[KEY_OFFSET..KEY_OFFSET + 8]).try_into().unwrap();
    let qword = u64::from_le_bytes(*slot);
    *slot = [0; 8];
    (qword as u32, qword)
}

fn key_qword(bytes: &[u8]) -> u64 {
    u64::from_le_bytes(bytes[KEY_OFFSET..KEY_OFFSET + 8].try_into().unwrap())
}

fn first_qword(bytes: &[u8]) -> u64 {
    u64::from_le_bytes(bytes[..8].try_into().unwrap())
}

/// Replay the stock record loops of one FXDB mount, in stock order.
pub fn publish(
    catalog: &EffectCatalog,
    title: &mut dyn TitleRegistry,
) -> Result<Published, Refusal> {
    let bytes = catalog.bytes();
    let mut out = Published::default();
    // 08548EC8..08548FB4: allocate, read, key, probe, dedup or insert.
    for (index, (_, range)) in catalog.side_record_order.iter().enumerate() {
        let record = &bytes[range.clone()];
        if record.len() < KEY_OFFSET + 8 {
            return Err(Refusal::ShortRecord { effect: None, item: index, len: record.len() });
        }
        let pointer = title.allocate(record.len() as u32);
        title.store(pointer, record);
        let key = key_qword(record) as u32;
        if let Some(existing) = title.find(key) {
            if title.first_qword(existing) != first_qword(record) {
                return Err(Refusal::ConflictingSideRecord { index, key });
            }
            title.free(pointer, key);
            out.side_duplicates += 1;
            continue;
        }
        title.insert(key, pointer);
        out.side_inserted += 1;
    }
    // 08548C0D..08548E94 holds the publication lock around the effect loop.
    title.lock_effects();
    let result = publish_effects(catalog, title, &mut out);
    title.unlock_effects();
    result.map(|()| out)
}

fn publish_effects(
    catalog: &EffectCatalog,
    title: &mut dyn TitleRegistry,
    out: &mut Published,
) -> Result<(), Refusal> {
    let bytes = catalog.bytes();
    for (effect, entry) in catalog.effects.iter().enumerate() {
        for (item, source) in entry.cbuffer_items.iter().enumerate() {
            match source {
                CbufferItem::Reference { key } => {
                    // Lookup only; a miss is the stock trap.
                    if title.find(*key).is_none() {
                        return Err(Refusal::UnresolvedReference { effect, item, key: *key });
                    }
                    out.references += 1;
                }
                CbufferItem::Inline(range) => {
                    let record = &bytes[range.clone()];
                    if record.len() < KEY_OFFSET + 8 {
                        return Err(Refusal::ShortRecord {
                            effect: Some(effect),
                            item,
                            len: record.len(),
                        });
                    }
                    // 0851F18B: a zero u64 at +0x10 is not registered.
                    let qword = key_qword(record);
                    if qword == 0 {
                        out.inline_unkeyed += 1;
                        continue;
                    }
                    let key = qword as u32;
                    if let Some(existing) = title.find(key) {
                        // 0851F3F4: equal first qword keeps the registered record.
                        if title.first_qword(existing) != first_qword(record) {
                            return Err(Refusal::ConflictingInlineRecord { effect, item, key });
                        }
                        out.inline_duplicates += 1;
                        continue;
                    }
                    // 0851F258..0851F30D: allocate, copy, insert, offset.
                    let pointer = title.allocate(record.len() as u32);
                    if pointer != 0 {
                        title.store(pointer, record);
                    }
                    title.insert(key, pointer);
                    out.inline_inserted += 1;
                }
            }
        }
    }
    Ok(())
}

/// Row keys of `dword_9E1C6E0` the registry does not hold (row index, key).
/// Stock leaves those rows null too (0394F800 returns null on a miss).
pub fn unresolved_row_keys(
    keys: &[u32; ROW_KEY_COUNT],
    title: &dyn TitleRegistry,
) -> Vec<(usize, u32)> {
    keys.iter()
        .copied()
        .enumerate()
        .filter(|&(_, key)| title.find(key).is_none())
        .collect()
}

/// The stock registry hash (040407A0, 0394F800 and the inline probes).
pub fn registry_hash(key: u32) -> u32 {
    let h = (key ^ (key >> 16)).wrapping_mul(0x85EB_CA6B);
    let h = (h ^ (h >> 13)).wrapping_mul(0xC2B2_AE35);
    h ^ (h >> 16)
}

/// Read-only stock probe over a live table of `{u32 key, u32 offset}` entries:
/// returns the offset of `key`. Mirrors 0394F800 (null when `key == 0` or
/// `capacity == 0`; linear probe, stop at an empty key).
pub fn probe(capacity: u32, entry: impl Fn(u32) -> (u32, u32), key: u32) -> Option<u32> {
    if capacity == 0 || key == 0 {
        return None;
    }
    let mask = capacity - 1;
    let mut index = registry_hash(key) & mask;
    for _ in 0..capacity {
        let (slot, offset) = entry(index);
        if slot == 0 {
            return None;
        }
        if slot == key {
            return Some(offset);
        }
        index = (index + 1) & mask;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_effect_db::{MountedMember, decode_mode_zero};
    use std::collections::BTreeMap;
    use std::sync::Arc;

    const PATH: &str = "platform:/shaders/v2/fxdb/sga_ps5_init.fxdb";

    fn word(bytes: &mut Vec<u8>, value: u32) {
        bytes.extend(value.to_le_bytes());
    }

    fn record(layout: u64, key: u32, len: usize) -> Vec<u8> {
        let mut bytes = layout.to_le_bytes().to_vec();
        bytes.extend([0x58, 0, 1, 0]);
        word(&mut bytes, 2);
        word(&mut bytes, key);
        word(&mut bytes, 0xdead_beef);
        bytes.resize(len, 0xa5);
        bytes
    }

    enum Item {
        Reference(u32),
        Inline(Vec<u8>),
    }

    /// Minimal init FXDB: `side` records, one `im` effect with `items`.
    fn fixture(side: &[Vec<u8>], items: &[Item]) -> Vec<u8> {
        let mut bytes = b"SGD5".to_vec();
        bytes.extend([0; 8]);
        word(&mut bytes, side.len() as u32);
        for record in side {
            word(&mut bytes, record.len() as u32);
            bytes.extend(record);
        }
        word(&mut bytes, 0); // shared block
        for binary_type in [Some(2), Some(1), None, None, None, Some(0)] {
            let Some(binary_type) = binary_type else {
                word(&mut bytes, 0);
                continue;
            };
            word(&mut bytes, 1);
            bytes.extend(b"\x02s\0");
            bytes.push(0x32);
            word(&mut bytes, 0x74);
            bytes.extend(b"sgaProg\0");
            word(&mut bytes, 0x60);
            word(&mut bytes, 4);
            let mut header = [0; 0x60];
            header[..8].copy_from_slice(b"1234\x18\0\0\0");
            header[0x40] = 0x60;
            header[0x44] = 4;
            header[0x5a] = binary_type;
            bytes.extend(header);
            word(&mut bytes, 0x1234);
            bytes.extend([0; 8 + 0x90 + 4]);
        }
        word(&mut bytes, 1);
        bytes.extend(b"\x03im\0");
        word(&mut bytes, 0x50);
        word(&mut bytes, 1);
        word(&mut bytes, 0);
        for count in [1, 0, 0, 0, 1] {
            word(&mut bytes, count);
            if count > 0 {
                word(&mut bytes, 0);
            }
        }
        bytes.extend([0; 0x50]);
        for _ in 0..4 + 3 {
            word(&mut bytes, 0); // four strided arrays, techniques, passes, u32 array
        }
        word(&mut bytes, 0); // shared length (inline, empty)
        word(&mut bytes, 0); // primary declarations
        word(&mut bytes, 0); // parameters
        word(&mut bytes, items.len() as u32 | 0x0100_0000); // high byte is not part of the count
        for item in items {
            match item {
                Item::Reference(key) => {
                    word(&mut bytes, SHARED_REFERENCE_LEN);
                    word(&mut bytes, *key);
                }
                Item::Inline(record) => {
                    word(&mut bytes, record.len() as u32);
                    bytes.extend(record);
                }
            }
        }
        word(&mut bytes, 0); // technique names
        bytes
    }

    const SHARED_REFERENCE_LEN: u32 = 0x8000_0000;

    fn decode(bytes: &[u8]) -> EffectCatalog {
        decode_mode_zero(
            MountedMember {
                expected_path: PATH,
                opened_path: PATH,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            Arc::from(bytes),
        )
        .unwrap()
    }

    /// Host model of the title: a bump heap and the stock map semantics, with
    /// an event log of the stock-visible operations in order.
    #[derive(Default)]
    struct Model {
        heap: BTreeMap<usize, Vec<u8>>,
        next: usize,
        map: BTreeMap<u32, usize>,
        events: Vec<String>,
        locked: bool,
    }

    impl TitleRegistry for Model {
        fn allocate(&mut self, size: u32) -> usize {
            self.next += 0x1000;
            self.heap.insert(self.next, vec![0; size as usize]);
            self.events.push(format!("alloc {size}"));
            self.next
        }
        fn free(&mut self, record: usize, key: u32) {
            self.heap.remove(&record).unwrap();
            self.events.push(format!("free {key:x}"));
        }
        fn find(&self, key: u32) -> Option<usize> {
            if key == 0 || self.map.is_empty() {
                return None;
            }
            self.map.get(&key).copied()
        }
        fn insert(&mut self, key: u32, record: usize) {
            self.map.insert(key, record);
            self.events.push(format!("insert {key:x}{}", if self.locked { " locked" } else { "" }));
        }
        fn first_qword(&self, record: usize) -> u64 {
            first_qword(&self.heap[&record])
        }
        fn store(&mut self, record: usize, bytes: &[u8]) {
            let target = self.heap.get_mut(&record).unwrap();
            target.copy_from_slice(bytes);
            take_record_key(target);
        }
        fn lock_effects(&mut self) {
            assert!(!self.locked);
            self.locked = true;
            self.events.push("lock".into());
        }
        fn unlock_effects(&mut self) {
            assert!(self.locked);
            self.locked = false;
            self.events.push("unlock".into());
        }
    }

    #[test]
    fn hash_matches_the_stock_fmix_variant() {
        // h = k ^ k>>16; h *= 0x85EBCA6B; h ^= h>>13; h *= 0xC2B2AE35; h ^= h>>16
        assert_eq!(registry_hash(0), 0);
        assert_eq!(registry_hash(1), 0x514E_28B7);
        assert_eq!(registry_hash(0x0A84_6D2A), 0x3C9C_4317);
    }

    #[test]
    fn probe_follows_linear_order_and_stops_at_empty() {
        let key = 0xB21F_B06D;
        let home = registry_hash(key) & 7;
        let mut table = [(0u32, 0u32); 8];
        table[home as usize] = (0x1111, 1);
        table[((home + 1) & 7) as usize] = (key, 0x40);
        assert_eq!(probe(8, |i| table[i as usize], key), Some(0x40));
        assert_eq!(probe(8, |i| table[i as usize], 0x2222), None);
        assert_eq!(probe(0, |i| table[i as usize], key), None);
        assert_eq!(probe(8, |i| table[i as usize], 0), None);
    }

    #[test]
    fn record_copy_zeroes_the_key_qword_and_returns_the_key() {
        let mut bytes = record(0xc8b7_8d11_b077_1fc0, 0x0A84_6D2A, 248);
        let original = bytes.clone();
        let (key, qword) = take_record_key(&mut bytes);
        assert_eq!(key, 0x0A84_6D2A);
        assert_eq!(qword, 0xdead_beef_0A84_6D2A);
        assert_eq!(bytes[..16], original[..16]);
        assert_eq!(bytes[16..24], [0; 8]);
        assert_eq!(bytes[24..], original[24..]);
    }

    #[test]
    fn catalog_keeps_side_record_file_order_and_duplicates() {
        let a = record(0x10, 0xB21F_B06D, 64);
        let b = record(0x20, 0x0A84_6D2A, 32);
        let bytes = fixture(&[a.clone(), b.clone(), a.clone()], &[]);
        let catalog = decode(&bytes);
        let order: Vec<_> = catalog
            .side_record_order
            .iter()
            .map(|(key, range)| (*key, catalog.bytes()[range.clone()].to_vec()))
            .collect();
        assert_eq!(order, [(0xB21F_B06D, a.clone()), (0x0A84_6D2A, b), (0xB21F_B06D, a)]);
        // The key map still holds one entry per key, sorted.
        assert_eq!(catalog.side_records.len(), 2);
    }

    #[test]
    fn catalog_keeps_inline_items_in_item_order() {
        let side = record(0x10, 0x1234_5678, 32);
        let inline = record(0x30, 0x9A08_F080, 40);
        let bytes = fixture(
            &[side],
            &[Item::Inline(inline.clone()), Item::Reference(0x1234_5678), Item::Inline(vec![0; 24])],
        );
        let catalog = decode(&bytes);
        let items = &catalog.effect("im").unwrap().cbuffer_items;
        assert_eq!(items.len(), 3);
        let CbufferItem::Inline(first) = &items[0] else { panic!("first item") };
        assert_eq!(catalog.bytes()[first.clone()], inline);
        assert_eq!(items[1], CbufferItem::Reference { key: 0x1234_5678 });
        let CbufferItem::Inline(third) = &items[2] else { panic!("third item") };
        assert_eq!(third.len(), 24);
    }

    #[test]
    fn publication_replays_the_stock_order_dedup_and_lock() {
        let a = record(0x10, 0xB21F_B06D, 64);
        let b = record(0x20, 0x0A84_6D2A, 32);
        let inline = record(0x30, 0x9A08_F080, 40);
        let same_as_a = record(0x10, 0xB21F_B06D, 48);
        let bytes = fixture(
            &[a.clone(), b, a],
            &[
                Item::Inline(inline),
                Item::Reference(0x0A84_6D2A),
                Item::Inline(vec![0; 24]),
                Item::Inline(same_as_a),
            ],
        );
        let catalog = decode(&bytes);
        let mut model = Model::default();
        let published = publish(&catalog, &mut model).unwrap();
        assert_eq!(
            model.events,
            [
                "alloc 64", "insert b21fb06d",
                "alloc 32", "insert a846d2a",
                "alloc 64", "free b21fb06d",
                "lock", "alloc 40", "insert 9a08f080 locked", "unlock",
            ]
        );
        assert_eq!(
            published,
            Published {
                side_inserted: 2,
                side_duplicates: 1,
                inline_inserted: 1,
                inline_duplicates: 1,
                inline_unkeyed: 1,
                references: 1,
            }
        );
        // Stored copies are the file bytes with the key qword zeroed.
        let stored = &model.heap[&model.map[&0x9A08_F080]];
        assert_eq!(stored[16..24], [0; 8]);
        assert_eq!(stored[..8], 0x30u64.to_le_bytes());
        let mut keys = [0x0A84_6D2A; ROW_KEY_COUNT];
        keys[5] = 0x5555_5555;
        assert_eq!(unresolved_row_keys(&keys, &model), [(5, 0x5555_5555)]);
    }

    #[test]
    fn conflicting_duplicates_are_named_refusals() {
        let a = record(0x10, 0xB21F_B06D, 64);
        let other = record(0x11, 0xB21F_B06D, 64);
        // A conflicting side duplicate is already refused by the catalog decoder (the
        // stock INT 41 at the same record), before publication is reached.
        let side = fixture(&[a.clone(), other.clone()], &[]);
        let err = decode_mode_zero(
            MountedMember { expected_path: PATH, opened_path: PATH, logical_len: side.len(), extended_stages: false },
            Arc::from(&side[..]),
        )
        .err().expect("decoder refuses the conflicting duplicate");
        assert_eq!(err.reason, "conflicting duplicate side record");
        let catalog = decode(&fixture(&[a], &[Item::Inline(other)]));
        let mut model = Model::default();
        assert_eq!(
            publish(&catalog, &mut model),
            Err(Refusal::ConflictingInlineRecord { effect: 0, item: 0, key: 0xB21F_B06D })
        );
        assert!(!model.locked, "a refusal still releases the publication lock");
    }
}
