//! GPU-free tests of the frame compute-copy loop model. Literals are the disassembly
//! immediates of `0318D66B..0318D882` (stride `0x1F48`, record base `+0x20`, staging `+0x3EB0`,
//! entry words at `+8+8i` / `+0xC+8i`), independent of the module constants.

use super::*;
use std::collections::HashMap;

const BASE: usize = 0x4000_0000;
const STAGING: [usize; 2] = [0x7000_0000_0000, 0x7000_0010_0000];
const ROOT: usize = 0x7100_0000_0000;

#[derive(Default)]
struct Fake(HashMap<usize, u8>);

impl Fake {
    fn put(&mut self, at: usize, bytes: &[u8]) {
        for (i, b) in bytes.iter().enumerate() {
            self.0.insert(at + i, *b);
        }
    }
    fn put16(&mut self, at: usize, v: u16) {
        self.put(at, &v.to_le_bytes());
    }
    fn put32(&mut self, at: usize, v: u32) {
        self.put(at, &v.to_le_bytes());
    }
    fn put64(&mut self, at: usize, v: usize) {
        self.put(at, &(v as u64).to_le_bytes());
    }
}

impl Memory for Fake {
    fn read(&self, address: usize, out: &mut [u8]) -> Result<()> {
        for (i, b) in out.iter_mut().enumerate() {
            *b = *self.0.get(&(address + i)).unwrap_or(&0);
        }
        Ok(())
    }
}

fn layout() -> Layout {
    Layout {
        table: 0x0C37_6C20 + BASE,
        limit: 0x0E7B_BC50 + BASE,
    }
}

fn staged(f: &mut Fake, buffer: usize, elements: usize) {
    let bytes: Vec<u8> = (0..elements * 48)
        .map(|i| (i % 251) as u8 ^ buffer as u8)
        .collect();
    f.put(STAGING[buffer], &bytes);
}

fn world(
    buffer: usize,
    entries: &[(u32, u32)],
    root: usize,
    word: u16,
    limit: u16,
) -> (Fake, usize) {
    let at = layout();
    let mut f = Fake::default();
    f.put64(at.table, root);
    f.put16(at.limit, limit);
    f.put16(root + 0x12, word);
    for b in 0..2 {
        f.put64(at.table + 0x3EB0 + 8 * b, STAGING[b]);
        staged(&mut f, b, 64);
    }
    let record = at.table + 0x20 + buffer * 0x1F48;
    f.put32(record + 4, entries.len() as u32);
    for (i, (index, count)) in entries.iter().enumerate() {
        f.put32(record + 8 + 8 * i, *index);
        f.put32(record + 0xC + 8 * i, *count);
    }
    (f, record)
}

#[test]
fn layout_strides() {
    let at = layout();
    assert_eq!(at.record(0), at.table + 0x20);
    assert_eq!(at.record(1), at.table + 0x20 + 0x1F48);
    assert_eq!(at.record(-1), at.table + 0x20 - 0x1F48);
    assert_eq!(at.staging_cell(0), at.table + 0x3EB0);
    assert_eq!(at.staging_cell(1), at.table + 0x3EB8);
    // The second record ends exactly at the staging cells.
    assert_eq!(at.record(2), at.table + 0x3EB0);
    assert_eq!(MAX_ENTRIES, 1000);
}

#[test]
fn entry_offsets_and_sizes() {
    let e = Entry { index: 5, count: 3 };
    assert_eq!(
        (e.dst_offset(), e.size(), e.src(0x1000)),
        (240, 144, 0x1000 + 240)
    );
    // Destination offset is the 32-bit `lea` product, the source and size are 64-bit.
    let big = Entry {
        index: 0x0600_0000,
        count: 0x0100_0000,
    };
    assert_eq!(big.dst_offset(), u64::from(0x0600_0000u32.wrapping_mul(48)));
    assert_eq!(big.size(), 0x0100_0000u64 * 48);
    assert_eq!(big.src(0), (0x0600_0000u64 * 48) as usize);
}

#[test]
fn declare_gate_is_a_16_bit_compare() {
    assert!(declares(ROOT, 1, 1));
    assert!(!declares(ROOT, 2, 1));
    assert!(
        !declares(ROOT, 0, 0xFFFF),
        "word 0 wraps to 0xFFFF, which is not below the bound"
    );
    assert!(declares(ROOT, 0x1_0001u32 as u16, 5));
    assert!(!declares(0, 1, 5));
}

#[test]
fn zero_entries_do_nothing() {
    let (f, record) = world(1, &[], ROOT, 1, 4);
    let plan = run(&f, &layout(), record, 1).unwrap();
    assert!(plan.ops.is_empty() && plan.entries == 0);
}

#[test]
fn entries_become_copies_from_the_buffer_staging_array() {
    for buffer in [0usize, 1] {
        let (f, record) = world(buffer, &[(2, 3), (10, 1)], ROOT, 2, 4);
        let plan = run(&f, &layout(), record, buffer as i64).unwrap();
        assert_eq!((plan.entries, plan.bytes, plan.root), (2, 192, ROOT));
        assert_eq!(plan.ops.len(), 4);
        for (k, (index, count)) in [(2usize, 3usize), (10, 1)].into_iter().enumerate() {
            assert_eq!(plan.ops[2 * k], Op::Declare { root: ROOT });
            let expect: Vec<u8> = (index * 48..(index + count) * 48)
                .map(|i| (i % 251) as u8 ^ buffer as u8)
                .collect();
            assert_eq!(
                plan.ops[2 * k + 1],
                Op::Copy {
                    root: ROOT,
                    offset: 48 * index as u64,
                    bytes: expect
                }
            );
        }
    }
}

#[test]
fn undeclared_root_still_copies() {
    // word - 1 >= limit: stock skips only the 0023F890 declaration (jae 0318D7F0).
    let (f, record) = world(0, &[(0, 2)], ROOT, 9, 4);
    let plan = run(&f, &layout(), record, 0).unwrap();
    assert_eq!(plan.ops.len(), 1);
    assert!(matches!(plan.ops[0], Op::Copy { offset: 0, .. }));
}

#[test]
fn zero_count_entry_copies_nothing() {
    let (f, record) = world(0, &[(4, 0)], ROOT, 1, 4);
    let plan = run(&f, &layout(), record, 0).unwrap();
    assert_eq!(plan.copies(), 0);
}

#[test]
fn null_root_is_a_named_refusal() {
    let (f, record) = world(0, &[(0, 1)], 0, 1, 4);
    let error = run(&f, &layout(), record, 0).unwrap_err().to_string();
    assert!(
        error.contains("destination root") && error.contains("null"),
        "{error}"
    );
}

#[test]
fn entry_count_past_the_record_is_refused() {
    let (mut f, record) = world(0, &[], ROOT, 1, 4);
    f.put32(record + 4, 1001);
    assert!(run(&f, &layout(), record, 0).is_err());
    f.put32(record + 4, 1000);
    assert!(run(&f, &layout(), record, 0).is_ok());
}
