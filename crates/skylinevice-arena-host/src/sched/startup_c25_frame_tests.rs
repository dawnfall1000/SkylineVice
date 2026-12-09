//! GPU-free tests of the `000B55E0` native owner: gate and bank arithmetic, zero-arm transitions,
//! record -> upload offsets/sizes and dispatch counts from synthetic 0x1434-byte records.
//! Literals are the pseudo-C word indices of `target/pseudoc/00/000B55E0.c` (u16 array
//! `g_RetailC25BankRows`), independent of the module constants.

use super::*;
use crate::startup_reader_draws::Table;
use std::collections::HashMap;

/// Title image + PE shift of the fake.
const BASE: usize = 0x4000_0000;
const GRID: [usize; 3] = [0x7000_0000_1000, 0x7000_0000_2000, 0x7000_0000_3000];
const VIEW: [usize; 2] = [0x7000_0000_4000, 0x7000_0000_5000];
const VIEW_ROOT: [usize; 2] = [0x7000_0000_6000, 0x7000_0000_7000];
const CONSTANT_ROOT: usize = 0x7000_0000_8000;
const HEADERS: usize = 0x7000_0000_9000;
const PARTS: usize = 0x7000_0000_A000;
const TYPES: usize = 0x7000_0000_B000;
const POOLS: usize = 0x7000_0000_C000;
const CPU: usize = 0x7000_0000_D000;

fn header_root(i: usize) -> usize {
    0x7100_0000_0000 + 0x100 * i
}
fn part_root(i: usize) -> usize {
    0x7200_0000_0000 + 0x100 * i
}

#[derive(Default)]
struct Fake {
    mem: HashMap<usize, u8>,
    writes: Vec<(usize, Vec<u8>)>,
}

impl Fake {
    fn put(&mut self, at: usize, bytes: &[u8]) {
        for (i, b) in bytes.iter().enumerate() {
            self.mem.insert(at + i, *b);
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
    fn get8(&self, at: usize) -> u8 {
        *self.mem.get(&at).unwrap_or(&0)
    }
    fn get(&self, at: usize, len: usize) -> Vec<u8> {
        (0..len).map(|i| self.get8(at + i)).collect()
    }
}

impl Memory for Fake {
    fn read(&self, address: usize, out: &mut [u8]) -> Result<()> {
        for (i, b) in out.iter_mut().enumerate() {
            *b = self.get8(address + i);
        }
        Ok(())
    }
    fn write(&mut self, address: usize, bytes: &[u8]) -> Result<()> {
        self.put(address, bytes);
        self.writes.push((address, bytes.to_vec()));
        Ok(())
    }
}

fn enabled(bank: i32) -> (Fake, Layout) {
    let at = Layout::from_elf(BASE);
    let mut f = Fake::default();
    f.put(at.ready, &[1]);
    f.put(at.techniques, &[1]);
    f.put32(at.bank, bank as u32);
    for (cell, grid) in at.grids.into_iter().zip(GRID) {
        f.put64(cell, grid);
    }
    for i in 0..2 {
        f.put64(at.views[i], VIEW[i]);
        f.put64(VIEW[i] + 8, VIEW_ROOT[i]);
        f.put32(VIEW[i] + 0x12, 0x0001_0005 + i as u32);
        f.put16(VIEW[i] + 0x16, 0x0002);
    }
    f.put64(at.constants, CONSTANT_ROOT);
    f.put64(at.headers, HEADERS);
    f.put64(at.parts, PARTS);
    f.put64(at.types, TYPES);
    f.put64(at.pools, POOLS);
    f.put64(at.cpu_block, CPU);
    f.put(CPU, &(0..0x44u8).collect::<Vec<_>>());
    for i in 0..16 {
        f.put64(HEADERS + 8 * i, header_root(i));
        f.put64(PARTS + 8 * i, part_root(i));
    }
    (f, at)
}

/// A 0x1434-byte record: header bytes `head`, the given part entries, then the fields.
fn record(fields: &Fields, entries: &[[u32; 4]], head: u8) -> Vec<u8> {
    let mut r = vec![head; RECORD_BYTES];
    r[rec::POOL_BASE..rec::PARTS].fill(0);
    r[rec::PARTS..rec::PARTS + rec::PART_BYTES].fill(0);
    for (j, e) in entries.iter().enumerate() {
        for (k, w) in e.iter().enumerate() {
            let at = rec::PARTS + 16 * j + 4 * k;
            r[at..at + 4].copy_from_slice(&w.to_le_bytes());
        }
    }
    let mut put32 = |o: usize, v: u32| r[o..o + 4].copy_from_slice(&v.to_le_bytes());
    put32(rec::ID, fields.id as u32);
    put32(rec::COUNT, fields.count);
    put32(rec::BASE2, fields.base2);
    put32(rec::BASE3, fields.base3);
    for (o, v) in [
        (rec::C20, fields.c20),
        (rec::C22, fields.c22),
        (rec::C24, fields.c24),
        (rec::C26, fields.c26),
        (rec::A28, fields.a28),
        (rec::A2A, fields.a2a),
        (rec::A2C, fields.a2c),
    ] {
        r[o..o + 2].copy_from_slice(&v.to_le_bytes());
    }
    r[rec::VALID] = fields.valid;
    r[rec::LAYER1] = fields.layer1;
    r[rec::LAYER2] = fields.layer2;
    r[rec::SIMULATE] = fields.simulate;
    r
}

fn place(f: &mut Fake, at: &Layout, bank: i32, records: &[Vec<u8>]) {
    let row = at.row(bank);
    f.put32(row + 0x80, 25);
    f.put32(row + 0x84, records.len() as u32);
    for (i, r) in records.iter().enumerate() {
        f.put(row + 0x88 + i * 0x1434, r);
    }
}

fn declare(a2: u8, record: usize, packed: u64, kind: u32) -> Op {
    Op::Declare { a2, record, packed, kind }
}

fn upload_keys(plan: &Plan) -> Vec<(u32, usize, u64, usize)> {
    plan.ops
        .iter()
        .filter_map(|op| match op {
            Op::Upload { site, root, offset, bytes } => Some((*site, *root, *offset, bytes.len())),
            _ => None,
        })
        .collect()
}

#[test]
fn bank_row_and_array_arithmetic_match_the_pseudo_c_word_indices() {
    // u16 word indices of g_RetailC25BankRows in 000B55E0.c.
    assert_eq!(ROW_STRIDE, 2 * 64654);
    assert_eq!(ROW_COUNT, 2 * 66);
    assert_eq!(ROW_RECORDS, 2 * 68);
    assert_eq!(RECORD_BYTES, 2 * 2586);
    assert_eq!(ROW_RECORDS + rec::ID, 2 * 2636);
    assert_eq!(ARRAY100, (2 * 129372, 2 * 20000));
    assert_eq!(ARRAY228, (2 * 169372, 2 * 45600));
    assert_eq!(ARRAY64, (2 * 260572, 2 * 12800));
    assert_eq!((CURSOR_A, CURSOR_B), (2 * 286172, 2 * 286174));
    // Disassembly immediates (b7a12 0x9C40, b7a2b 0x3F2B8, b7ab7 0x16440, b7ad2 0x52B38).
    assert_eq!(ARRAY100, (0x3F2B8, 0x9C40));
    assert_eq!(ARRAY228, (0x52B38, 0x16440));
    let at = Layout::from_elf(BASE);
    assert_eq!(at.rows, BASE + 0x0C59_FDD0);
    assert_eq!(at.row(0), at.rows);
    assert_eq!(at.row(1), at.rows + 0x1F91C);
    assert_eq!(at.row(-1), at.rows - 0x1F91C, "movsxd: the bank is sign-extended");
    assert_eq!(at.array(ARRAY100, 1, 100 * 5), at.rows + 0x3F2B8 + 0x9C40 + 500);
    assert_eq!(at.array(ARRAY228, 1, 228 * 2), at.rows + 0x52B38 + 0x16440 + 456);
    assert_eq!(at.array(ARRAY64, 1, 64 * 3), at.rows + 0x7F3B8 + 0x6400 + 192);
    // The cells (ELF VAs of the static map).
    assert_eq!(at.ready, BASE + 0x0C62_B9EE);
    assert_eq!(at.techniques, BASE + 0x0C59_FDE0);
    assert_eq!(at.bank, BASE + 0x0E6B_6FEC);
    assert_eq!((at.pending, at.armed), (BASE + 0x0C62_B9EC, BASE + 0x0C62_B9ED));
    assert_eq!(at.grids, [BASE + 0x0C59_FE08, BASE + 0x0C59_FE10, BASE + 0x0C59_FE18]);
    assert_eq!(at.views, [BASE + 0x0C59_FE20, BASE + 0x0C59_FE28]);
    assert_eq!(at.constants, BASE + 0x0C59_FE30);
    assert_eq!((at.headers, at.parts), (BASE + 0x0C59_FDF8, BASE + 0x0C59_FE00));
    assert_eq!((at.types, at.pools), (BASE + 0x0C62_B998, BASE + 0x0C62_B9C8));
    assert_eq!(at.cpu_block, BASE + 0x0C59_FE48);
    assert_eq!(at.semantics, [BASE + 0x0C59_FDDC, BASE + 0x0C59_FDDE]);
    assert_eq!(at.selector, BASE + 0x0C59_FDF0);
}

#[test]
fn closed_gates_run_nothing() {
    for (ready, techniques) in [(0u8, 1u8), (1, 0), (2, 1), (1, 2)] {
        let (mut f, at) = enabled(0);
        f.put(at.ready, &[ready]);
        f.put(at.techniques, &[techniques]);
        place(&mut f, &at, 0, &[record(&Fields { id: 1, count: 1, simulate: 1, ..Default::default() }, &[[0; 4]], 0)]);
        f.put(at.pending, &[1, 1]);
        let plan = run(&mut f, &at).unwrap();
        assert_eq!(plan.arm, Arm::Cold);
        assert!(plan.ops.is_empty());
        assert!(f.writes.is_empty(), "gated frame wrote title memory");
    }
}

#[test]
fn zero_arm_flag_transitions() {
    let tail: Vec<Op> = GRID.iter().map(|&g| declare(0, g, WHOLE, 0x83)).collect();
    // Idle: three class-0x83 declarations, no writes (the count and cursors are not reset).
    let (mut f, at) = enabled(1);
    let plan = run(&mut f, &at).unwrap();
    assert_eq!(plan.arm, Arm::Zero);
    assert_eq!(plan.ops, tail);
    assert!(f.writes.is_empty());
    assert!(!plan.has_work());

    // Pending only: the first byte is cleared, nothing uploaded.
    let (mut f, at) = enabled(1);
    f.put(at.pending, &[1, 0]);
    let plan = run(&mut f, &at).unwrap();
    assert_eq!(plan.ops, tail);
    assert_eq!(f.writes, vec![(at.pending, vec![0])]);

    // Pending + armed: both cleared, FE30 declared and the 0x44-byte CPU block uploaded at 0.
    let (mut f, at) = enabled(1);
    f.put(at.pending, &[1, 1]);
    let plan = run(&mut f, &at).unwrap();
    let mut expected = tail.clone();
    expected.push(declare(0, CONSTANT_ROOT, WHOLE, 0x99));
    expected.push(Op::Upload { site: site::CONSTANTS, root: CONSTANT_ROOT, offset: 0, bytes: (0..0x44u8).collect() });
    assert_eq!(plan.ops, expected);
    assert_eq!(f.writes, vec![(at.pending, vec![0]), (at.armed, vec![0])]);
    assert!(plan.has_work());

    // Armed alone does nothing (the second byte is tested only after the first).
    let (mut f, at) = enabled(1);
    f.put(at.pending, &[0, 1]);
    assert_eq!(run(&mut f, &at).unwrap().ops, tail);
    assert!(f.writes.is_empty());

    // Null grid cells are skipped by the stock null tests.
    let (mut f, at) = enabled(0);
    f.put64(at.grids[1], 0);
    let plan = run(&mut f, &at).unwrap();
    assert_eq!(plan.ops, vec![declare(0, GRID[0], WHOLE, 0x83), declare(0, GRID[2], WHOLE, 0x83)]);
}

#[test]
fn zero_arm_reads_the_selected_bank_row() {
    // Bank 0 has records, bank 1 is idle: buffer index 1 must stay in the zero arm.
    let (mut f, at) = enabled(1);
    place(&mut f, &at, 0, &[record(&Fields { id: -1, ..Default::default() }, &[], 0)]);
    assert_eq!(run(&mut f, &at).unwrap().arm, Arm::Zero);
    let (mut f, at) = enabled(0);
    place(&mut f, &at, 0, &[record(&Fields { id: -1, ..Default::default() }, &[], 0)]);
    assert_eq!(run(&mut f, &at).unwrap().arm, Arm::Active { records: 1 });
}

#[test]
fn active_arm_orders_dispatches_before_the_uploads_of_each_record() {
    let bank = 1;
    let (mut f, at) = enabled(bank);
    // Type table row of id 3 -> pool row 6, whose dword +8 is the header pool base.
    f.put16(TYPES + 48 * 3, 6);
    f.put32(POOLS + 20 * 6 + 8, 0xABCD_0123);
    let a = Fields { id: 3, count: 2, c20: 2, a28: 5, valid: 1, simulate: 1, ..Default::default() };
    let entries = [[0x11, 0x12, 0x13, 4], [0x21, 0x22, 0x23, 7]];
    let b = Fields { id: -1, count: 2, ..Default::default() };
    let b_entries = [[0, 0, 0, 9], [0, 0, 0, 0x1_0002]];
    place(&mut f, &at, bank, &[record(&a, &entries, 0xA5), record(&b, &b_entries, 0)]);
    let src100 = at.rows + 0x3F2B8 + 0x9C40 + 500;
    let src228 = at.rows + 0x52B38 + 0x16440 + 228 * 5;
    f.put(src100, &[0x64; 200]);
    f.put(src228, &[0xE4; 456]);
    let cursors = (at.rows + 0x8BBB8 + 2, at.rows + 0x8BBBC + 2);
    f.put16(cursors.0, 33);
    f.put16(cursors.1, 44);
    f.put16(at.rows + 0x8BBB8, 55); // bank 0 cursor: untouched
    let plan = run(&mut f, &at).unwrap();
    assert_eq!(plan.arm, Arm::Active { records: 2 });

    let mut expected = vec![
        declare(0, GRID[0], WHOLE, 0x99),
        declare(0, GRID[1], WHOLE, 0x99),
        declare(0, GRID[2], WHOLE, 0x99),
        declare(0, header_root(3), WHOLE, 0x99),
        declare(0, part_root(3), WHOLE, 0x99),
    ];
    for (j, e) in entries.iter().enumerate() {
        expected.push(declare(1, VIEW_ROOT[0], 0x0002_0001_0005, 0x85));
        expected.push(declare(1, VIEW_ROOT[1], 0x0002_0001_0006, 0x85));
        expected.push(Op::Dispatch { record: 0, entry: j as u32, user: [e[0], e[1], e[2]] });
        expected.push(declare(0, header_root(e[3] as usize), WHOLE, 0x99));
        expected.push(Op::Upload { site: site::STEP, root: header_root(e[3] as usize), offset: 0x400, bytes: e[1].to_le_bytes().to_vec() });
    }
    expected.push(declare(0, GRID[0], WHOLE, 0x99));
    expected.push(declare(0, GRID[1], WHOLE, 0x99));
    expected.push(Op::Upload { site: site::GRID100, root: GRID[0], offset: 200, bytes: vec![0x64; 200] });
    expected.push(Op::Upload { site: site::GRID228, root: GRID[1], offset: 456, bytes: vec![0xE4; 456] });
    let mut header = vec![0xA5u8; 0x404];
    header[0x400..0x404].copy_from_slice(&0xABCD_0123u32.to_le_bytes());
    expected.push(Op::Upload { site: site::HEADER, root: header_root(3), offset: 0, bytes: header });
    let mut parts = vec![0u8; 0x1000];
    for (j, e) in entries.iter().enumerate() {
        for (k, w) in e.iter().enumerate() {
            parts[16 * j + 4 * k..16 * j + 4 * k + 4].copy_from_slice(&w.to_le_bytes());
        }
    }
    expected.push(Op::Upload { site: site::PARTS, root: part_root(3), offset: 0, bytes: parts });
    // Record b: id < 0, no simulate: nothing between the records.
    expected.extend(GRID.iter().map(|&g| declare(0, g, WHOLE, 0x83)));
    assert_eq!(plan.ops, expected);
    assert_eq!(plan.dispatches(), 2);
    assert_eq!(plan.uploads(), 6);

    // End of frame: pool flags, then count and the bank's two cursor words.
    let row = at.row(bank);
    assert_eq!(
        f.writes,
        vec![
            (POOLS + 20 * 3 + 16, vec![0]),
            (POOLS + 20 * 9 + 17, vec![0]),
            (POOLS + 20 * 2 + 17, vec![0]), // u16 of entry +12 (0x1_0002 -> 2)
            (row + 0x84, vec![0; 4]),
            (cursors.0, vec![0; 2]),
            (cursors.1, vec![0; 2]),
        ]
    );
    assert_eq!(f.get(at.rows + 0x8BBB8, 2), 55u16.to_le_bytes());
}

#[test]
fn one_single_group_dispatch_per_part_entry() {
    assert_eq!(GROUPS, [1, 1, 1]);
    assert_eq!(WORKGROUP, [32, 1, 1]);
    for n in [0u32, 1, 37, 256] {
        let (mut f, at) = enabled(0);
        let entries: Vec<[u32; 4]> = (0..n).map(|j| [j, 100 + j, 200 + j, j % 4]).collect();
        let fields = Fields { id: -1, count: n, simulate: 1, ..Default::default() };
        place(&mut f, &at, 0, &[record(&fields, &entries, 0)]);
        let plan = run(&mut f, &at).unwrap();
        assert_eq!(plan.dispatches(), n as usize);
        let users: Vec<[u32; 3]> = plan
            .ops
            .iter()
            .filter_map(|op| match op {
                Op::Dispatch { user, .. } => Some(*user),
                _ => None,
            })
            .collect();
        assert_eq!(users, entries.iter().map(|e| [e[0], e[1], e[2]]).collect::<Vec<_>>());
        // id < 0: only the step uploads, one per entry.
        assert_eq!(upload_keys(&plan), (0..n).map(|j| (site::STEP, header_root((j % 4) as usize), 0x400, 4)).collect::<Vec<_>>());
    }
    // Not simulating: the entries are not dispatched even with a count.
    let (mut f, at) = enabled(0);
    place(&mut f, &at, 0, &[record(&Fields { id: -1, count: 5, simulate: 2, ..Default::default() }, &[[0; 4]; 5], 0)]);
    assert_eq!(run(&mut f, &at).unwrap().dispatches(), 0);
}

#[test]
fn an_entry_count_past_the_part_table_is_a_named_refusal() {
    let (mut f, at) = enabled(0);
    place(&mut f, &at, 0, &[record(&Fields { id: -1, count: 257, simulate: 1, ..Default::default() }, &[], 0)]);
    let error = run(&mut f, &at).unwrap_err().to_string();
    assert!(error.contains("256-entry"), "{error}");
    // Without simulate an id >= 0 record never walks its entries: the count is only an offset.
    let (mut f, at) = enabled(0);
    place(&mut f, &at, 0, &[record(&Fields { id: 2, count: 300, ..Default::default() }, &[], 0)]);
    assert!(run(&mut f, &at).is_ok());
}

#[test]
fn layer_two_uploads_follow_the_stock_offsets() {
    let bank = 0;
    let (mut f, at) = enabled(bank);
    let fields = Fields {
        id: 5,
        count: 9,
        base2: 10,
        base3: 7,
        c20: 1,
        c22: 1,
        c24: 3,
        c26: 4,
        a28: 0,
        a2a: 6,
        a2c: 2,
        valid: 0,
        layer1: 1,
        layer2: 1,
        simulate: 0,
    };
    place(&mut f, &at, bank, &[record(&fields, &[], 0)]);
    let plan = run(&mut f, &at).unwrap();
    assert_eq!(
        upload_keys(&plan),
        vec![
            (site::PARTS_LAYER, part_root(5), 0, 0x1000),
            (site::LAYER2_100, GRID[0], 100 * 7, 300),
            (site::LAYER2_228, GRID[1], 228 * 7, 684),
            (site::PARTS64_B, GRID[2], (1 + 10) << 6, 4 << 6),
            (site::PARTS64_A, GRID[2], 10 << 6, 1 << 6),
        ]
    );
    // Sources: per-bank arrays at the record's base indices.
    let srcs: Vec<usize> = vec![
        at.rows + 0x3F2B8 + 100 * 2,
        at.rows + 0x52B38 + 228 * 2,
        at.rows + 0x7F3B8 + ((1 + 6) << 6),
        at.rows + 0x7F3B8 + (6 << 6),
    ];
    let (mut f, at) = enabled(bank);
    for (i, &s) in srcs.iter().enumerate() {
        f.put(s, &[0x30 + i as u8; 4]);
    }
    place(&mut f, &at, bank, &[record(&fields, &[], 0)]);
    let plan = run(&mut f, &at).unwrap();
    let firsts: Vec<u8> = plan
        .ops
        .iter()
        .filter_map(|op| match op {
            Op::Upload { site, bytes, .. } if *site != site::PARTS_LAYER => Some(bytes[0]),
            _ => None,
        })
        .collect();
    assert_eq!(firsts, vec![0x30, 0x31, 0x32, 0x33]);

    // valid == 1 with c22 | c26 != 0: no part table from the valid block, only the header.
    let (mut f, at) = enabled(bank);
    let valid = Fields { valid: 1, layer1: 0, layer2: 0, ..fields };
    place(&mut f, &at, bank, &[record(&valid, &[], 0)]);
    let sites: Vec<u32> = upload_keys(&run(&mut f, &at).unwrap()).into_iter().map(|k| k.0).collect();
    assert_eq!(sites, vec![site::GRID100, site::GRID228, site::HEADER]);

    // layer1 == 1 with c22 == 0: the part table only (the 64-B copy needs c22 != 0).
    let (mut f, at) = enabled(bank);
    let l1 = Fields { valid: 0, layer1: 1, layer2: 0, c22: 0, ..fields };
    place(&mut f, &at, bank, &[record(&l1, &[], 0)]);
    let sites: Vec<u32> = upload_keys(&run(&mut f, &at).unwrap()).into_iter().map(|k| k.0).collect();
    assert_eq!(sites, vec![site::PARTS_LAYER]);
}

#[test]
fn the_domain_serves_only_the_two_stock_binds() {
    let semantics = [0x0011u16, 0x0025];
    let domain = bound_domain(semantics, VIEW).unwrap();
    for (id, view) in semantics.into_iter().zip(VIEW) {
        for table in [Table::C, Table::D] {
            let key = SlotKey { stage: 0, table, slot: (id >> 2) & 0x7FF, dword: 0 };
            assert_eq!(domain.entry(key).unwrap().bound.word(), view);
        }
    }
    let other = SlotKey { stage: 0, table: Table::C, slot: 7, dword: 0 };
    assert!(domain.entry(other).unwrap().bound.is_null());
    let table_a = SlotKey { stage: 0, table: Table::A, slot: 4, dword: 0 };
    assert!(domain.entry(table_a).unwrap().bound.is_null(), "class 0 slots are not bound by 000B55E0");
    // An absent semantic (0) binds nothing.
    let domain = bound_domain([0, 0x0025], VIEW).unwrap();
    assert!(domain.entry(SlotKey { stage: 0, table: Table::C, slot: 0, dword: 0 }).unwrap().bound.is_null());
}

#[test]
fn entry_dwords_land_at_the_value_base() {
    let user = [7, 8, 9];
    assert_eq!((0..8).map(|k| user_value(4, user, k)).collect::<Vec<_>>(), [None, None, None, None, Some(7), Some(8), Some(9), None]);
    assert_eq!(user_value(0, user, 2), Some(9));
}
