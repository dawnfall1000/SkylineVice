//! GPU-free tests of the shared rotating-row leaves and the wrapper replays on a synthetic image.

use super::*;

const TLS_AT: usize = 0x1000;
const TOGGLE: usize = 0x1100;
const BITSET_PTR: usize = 0x1108;
const SLOT_WORD: usize = 0x1110;
const THIRD: usize = 0x1118;
const WEAK: usize = 0x1120; // three cells
const BOUND: usize = 0x1200; // 64 bytes
const BITSET: usize = 0x1280; // two dwords
const MASKS: usize = 0x1300; // 0x80 bytes (bank 0 at +0, bank 5 at +0x14)
const DWORDS: usize = 0x1400;
const BYTES: usize = 0x1500;
const CALLBACKS: usize = 0x1600; // 64 entries
const ROWS: usize = 0x1800; // 64 * 16
const ROW_A: usize = 0x2000; // row objects
const ROW_B: usize = 0x2100;
const RECORD: usize = 0x2400;
const POOL: usize = 0x3000;
const BLOCK: usize = 0x4000;
const PURE: usize = 0xDEAD_0000;
const SKIPPED: usize = 0xBEEF_0000;

struct Rig {
    mem: Vec<u64>,
    cells: RowCells,
}

impl Rig {
    fn new() -> Self {
        let mem = vec![0u64; BLOCK / 8];
        let b = mem.as_ptr() as usize;
        let cells = RowCells {
            rows: b + ROWS,
            toggle: b + TOGGLE,
            bound: b + BOUND,
            bitset_ptr: b + BITSET_PTR,
            slot_word: b + SLOT_WORD,
            callbacks: b + CALLBACKS,
            masks: b + MASKS,
            phase_dwords: b + DWORDS,
            phase_bytes: b + BYTES,
            pool: b + POOL,
            third_semantic: b + THIRD,
            weak_third_finish: b + WEAK,
            weak_post_camera: [b + WEAK + 8, b + WEAK + 16],
            pure_false_callback: PURE,
        };
        let mut rig = Self { mem, cells };
        rig.put(BITSET_PTR, b + BITSET);
        // Record: class tag 2, counts 3+1 / 2+0 / 5.
        for (off, v) in [(10usize, 3u8), (11, 1), (12, 2), (13, 0), (15, 5)] {
            rig.put(RECORD + off, v);
        }
        rig.put(ROW_A + 8, (b + RECORD) | 2);
        rig.put(ROW_B + 8, (b + RECORD) | 1);
        for i in 0..62 {
            rig.put(CALLBACKS + 8 * i, SKIPPED + i);
        }
        rig
    }
    fn base(&self) -> usize {
        self.mem.as_ptr() as usize
    }
    fn put<T: Copy>(&mut self, off: usize, v: T) {
        unsafe { wr(self.base() + off, v) }
    }
    fn get<T: Copy>(&self, off: usize) -> T {
        unsafe { rd(self.base() + off) }
    }
    fn tls(&mut self, tid: u8, sel: u8) -> usize {
        self.put(TLS_AT - TLS_THREAD_INDEX, tid);
        self.put(TLS_AT - TLS_FRAME_SELECT, sel);
        self.base() + TLS_AT
    }
    /// Row `i`, both toggles, to `obj`.
    fn row(&mut self, i: usize, toggle0: usize, toggle1: usize) {
        let b = self.base();
        self.put(ROWS + 16 * i, if toggle0 == 0 { 0 } else { b + toggle0 });
        self.put(ROWS + 16 * i + 8, if toggle1 == 0 { 0 } else { b + toggle1 });
    }
    fn wrap(&self, w: Wrapper, i: u32, index: Option<u32>) -> WrapperReplay {
        unsafe { replay_wrapper(w, &self.cells, i, index) }
    }
}

#[test]
fn interface_bank_selection_never_reads_the_absent_context() {
    let image = 0x1_0000_0000;
    for (va, compute) in [(0x0A3D_C5E8, false), (0x0A3D_C2C8, true)] {
        // Only one qword: there is deliberately no readable context field at +8.
        let vtable = image + PE_BIAS + va;
        let interface = &vtable as *const usize as usize;
        assert_eq!(unsafe { interface_wrapper(image, interface) }, Ok(Wrapper::Rows1209E40 { compute }));
    }
    assert_eq!(unsafe { interface_wrapper(image, 0) }, Err(Refusal::NullInterface));
    let vtable = 0x1234usize;
    assert_eq!(unsafe { interface_wrapper(image, &vtable as *const usize as usize) }, Err(Refusal::UnknownInterface { vtable }));
}

#[test]
fn interface_wrappers_skip_callbacks_and_replay_both_banks() {
    // Literal vtable -> literal stock tail offsets, independent of tail_bank().
    for (va, compute, mask_off, dword_off, byte_off) in [(0x0A3D_C5E8, false, 0, 0, 0), (0x0A3D_C2C8, true, 0x14, 0x18, 0xC)] {
        for (full, bound, pure) in [(false, false, false), (true, false, false), (false, true, false), (false, false, true)] {
            let mut rig = Rig::new();
            let row = if pure { 50 } else { 10 };
            rig.row(row, ROW_A, ROW_B);
            rig.put(TOGGLE, 1u32);
            rig.put(BOUND + row, u8::from(bound));
            if full { rig.put(BITSET, 1u32 << row); }
            if pure { rig.put(CALLBACKS + 8 * row, PURE); }
            let image = 0x1_0000_0000;
            let vtable = image + PE_BIAS + va;
            let wrapper = unsafe { interface_wrapper(image, &vtable as *const usize as usize) }.unwrap();
            assert_eq!(wrapper, Wrapper::Rows1209E40 { compute });
            let k = 2usize;
            rig.put(MASKS + 4 * k, u32::MAX);
            rig.put(MASKS + 0x14 + 4 * k, u32::MAX);
            rig.put(DWORDS + 4 * k, 0x1234u32);
            rig.put(DWORDS + 0x18 + 4 * k, 0x5678u32);
            rig.put(BYTES + k, 0x12u8);
            rig.put(BYTES + 0xC + k, 0x34u8);
            let replay = rig.wrap(wrapper, row as u32, Some(k as u32));
            assert_eq!(replay.code, Code::Return, "no deferred sub_120A6B0");
            assert_eq!(replay.rax, 0x1011 << 1, "toggle1 row class");
            assert_eq!(replay.callback, if bound { Callback::NotReached } else if pure { Callback::PureFalse } else { Callback::Skipped { address: SKIPPED + row } });
            assert_eq!(replay.lanes.small, !bound && !pure);
            assert_eq!(replay.lanes.upload, full);
            assert_eq!(rig.get::<u8>(BOUND + row), 1);
            assert_eq!(rig.get::<u32>(MASKS + mask_off + 4 * k), !TAIL_PHASES.iter().fold(0, |a, b| a | b));
            assert_eq!(rig.get::<u32>(DWORDS + dword_off + 4 * k), 0);
            assert_eq!(rig.get::<u8>(BYTES + byte_off + k), 0);
            if compute {
                let expected = if full { !TAIL_PHASES.iter().fold(0, |a, b| a | b) } else if bound || pure { u32::MAX } else { !ROOT_PHASES.iter().fold(0, |a, (b, _)| a | b) };
                assert_eq!(rig.get::<u32>(MASKS + 4 * k), expected);
                assert_eq!(rig.get::<u32>(DWORDS + 4 * k), 0x1234);
                assert_eq!(rig.get::<u8>(BYTES + k), 0x12);
            } else {
                assert_eq!(rig.get::<u32>(MASKS + 0x14 + 4 * k), u32::MAX);
                assert_eq!(rig.get::<u32>(DWORDS + 0x18 + 4 * k), 0x5678);
                assert_eq!(rig.get::<u8>(BYTES + 0xC + k), 0x34);
            }
        }
    }
}

// ------------------------------------------------------------------ leaves

#[test]
fn frame_index_adds_the_two_tls_bytes() {
    let mut rig = Rig::new();
    let tls = rig.tls(0xF0, 0x20);
    assert_eq!(unsafe { frame_index(Some(tls)) }, Some(0x110), "movzx + add: no 8-bit wrap");
    assert_eq!(unsafe { frame_index(None) }, None);
}

#[test]
fn select_roots_clears_only_set_root_phases_with_byte_ands() {
    let mut rig = Rig::new();
    rig.put(MASKS + 8, (1u32 << 4) | (1 << 10) | (1 << 3) | (1 << 17));
    let found = unsafe { select_roots(rig.cells.masks, Some(2)) };
    assert_eq!(found, (1 << 4) | (1 << 10));
    assert_eq!(rig.get::<u32>(MASKS + 8), (1 << 3) | (1 << 17), "bit 3 and unrelated bits stay");
    assert_eq!(unsafe { select_roots(rig.cells.masks, Some(2)) }, 0);
    rig.put(MASKS, 1u32 << 9);
    assert_eq!(unsafe { select_roots(rig.cells.masks, None) }, 0, "no TLS: masks untouched");
    assert_eq!(rig.get::<u32>(MASKS), 1 << 9);
}

#[test]
fn row_layout_reads_tag_and_counts_and_refuses_null() {
    let rig = Rig::new();
    let b = rig.base();
    assert_eq!(unsafe { row_layout(0) }, Err(Refusal::NullRow));
    let l = unsafe { bind_rows_small(b + ROW_A) }.unwrap();
    assert_eq!((l.record, l.class, l.counts), (b + RECORD, 2, [4, 2, 5]));
    let mut rig = rig;
    rig.put(ROW_A + 8, 3usize);
    assert_eq!(unsafe { bind_rows_small(b + ROW_A) }, Err(Refusal::NullRecord), "tag bits only: stock reads [0+10]");
}

#[test]
fn upload_null_row_clears_bit_three_only_when_set() {
    let mut rig = Rig::new();
    rig.put(MASKS + 4, (1u32 << 3) | (1 << 4));
    assert_eq!(unsafe { upload_rows(rig.cells.masks, 0, 0, Some(1)) }, Ok(UploadPath::NullRowBound));
    assert_eq!(rig.get::<u32>(MASKS + 4), 1 << 4);
    assert_eq!(unsafe { upload_rows(rig.cells.masks, 0, 0, Some(1)) }, Ok(UploadPath::NullRowClean));
    assert_eq!(unsafe { upload_rows(rig.cells.masks, 0, 0, None) }, Ok(UploadPath::NoFrameIndex));
    assert!(UploadPath::NullRowBound.uploads() && !UploadPath::NullRowClean.uploads());
}

#[test]
fn upload_with_a_row_takes_no_title_store() {
    let mut rig = Rig::new();
    let row = rig.base() + ROW_A;
    rig.put(MASKS, 1u32 << 3);
    assert_eq!(unsafe { upload_rows(rig.cells.masks, row, 0x7000, Some(0)) }, Ok(UploadPath::Shell));
    assert_eq!(unsafe { upload_rows(rig.cells.masks, row, 0, Some(0)) }, Ok(UploadPath::Ring));
    assert_eq!(rig.get::<u32>(MASKS), 1 << 3, "the ring path does not clear bit 3 (the wrapper does)");
    rig.put(MASKS, 0u32);
    assert_eq!(unsafe { upload_rows(rig.cells.masks, row, 0, Some(0)) }, Ok(UploadPath::RingClean));
    assert_eq!(unsafe { upload_rows(rig.cells.masks, row, 0x7000, Some(0)) }, Ok(UploadPath::Shell), "shell path every call");
    rig.put(ROW_A + 8, 0usize);
    assert_eq!(unsafe { upload_rows(rig.cells.masks, row, 0x7000, Some(0)) }, Err(Refusal::NullRecord));
}

#[test]
fn lanes_follow_root_phases_bindings_and_the_pool_row() {
    let roots = [(PostDefaultRoot::First, 0x10u16), (PostDefaultRoot::Third, 0x21), (PostDefaultRoot::Second, 0x32)];
    let pool = 0x9000;
    let bindings = [(0x45u16, pool..pool + POOL_STRIDE)];
    let req = |root_phases, small, upload, frame_index| LaneRequest { root_phases, small, upload, frame_index };
    // Phase 9 only (Third root, lane 1) + the binding lane (1).
    let u = native_lanes(&req(1 << 9, true, false, Some(0)), &roots, &bindings, 0x45, pool);
    assert_eq!(u.lanes, 1 << 1);
    assert_eq!(u.upload, UploadMatch::NotRun);
    // No small bind: the binding lanes are not marked.
    assert_eq!(native_lanes(&req(1 << 4, false, false, Some(0)), &roots, &bindings, 0x45, pool).lanes, 1 << 0);
    // Upload at frame index 0: the third semantic's binding is the pool row.
    let u = native_lanes(&req((1 << 4) | (1 << 10), true, true, Some(0)), &roots, &bindings, 0x45, pool);
    assert_eq!(u.lanes, (1 << 0) | (1 << 2) | (1 << 1));
    assert_eq!(u.upload, UploadMatch::Bound { semantic: 0x45 });
    let u = native_lanes(&req(0, false, true, Some(1)), &roots, &bindings, 0x45, pool);
    assert!(matches!(u.upload, UploadMatch::Mismatch { .. }), "{u:?}");
    assert_eq!(native_lanes(&req(0, false, true, Some(0)), &roots, &bindings, 0x99, pool).upload, UploadMatch::Missing { semantic: 0x99 });
    assert_eq!(native_lanes(&req(0, false, true, None), &roots, &bindings, 0x45, pool).upload, UploadMatch::NoFrameIndex);
    let u = native_lanes(&req(1 << 4, false, false, Some(0)), &roots[1..], &[], 0x45, pool);
    assert_eq!((u.lanes, u.unbound_roots), (0, 1 << 4));
}

// ------------------------------------------------------------------ wrappers

#[test]
fn bound_row_runs_only_the_tail_and_returns_the_class_shift() {
    let mut rig = Rig::new();
    rig.row(7, ROW_A, ROW_B);
    rig.put(BOUND + 7, 1u8);
    rig.put(TOGGLE, 1u32);
    rig.put(MASKS + 12, u32::MAX);
    rig.put(DWORDS + 12, 0x55u32);
    rig.put(BYTES + 3, 0x66u8);
    let r = rig.wrap(Wrapper::Rows1208090, 7, Some(3));
    assert_eq!((r.code, r.rax, r.callback), (Code::Return, 0x1011 << 1, Callback::NotReached), "row B (toggle 1), class 1");
    assert_eq!(rig.get::<u32>(MASKS + 12), !((1u32 << 3) | (1 << 4) | (1 << 9) | (1 << 10)));
    assert_eq!((rig.get::<u32>(DWORDS + 12), rig.get::<u8>(BYTES + 3)), (0, 0));
    assert_eq!(r.lanes, LaneRequest { frame_index: Some(3), ..LaneRequest::default() });
}

#[test]
fn compute_wrapper_clears_bank_five_and_the_offset_phase_cells() {
    let mut rig = Rig::new();
    rig.row(7, ROW_A, ROW_B);
    rig.put(BOUND + 7, 1u8);
    rig.put(MASKS + 8, u32::MAX);
    rig.put(MASKS + 0x14 + 8, u32::MAX);
    rig.put(DWORDS + 0x18 + 8, 0x55u32);
    rig.put(BYTES + 0xC + 2, 0x66u8);
    let r = rig.wrap(Wrapper::Rows249F9E0, 7, Some(2));
    assert_eq!((r.code, r.rax), (Code::Return, 0x1011 << 2));
    assert_eq!(rig.get::<u32>(MASKS + 8), u32::MAX, "bank 0 untouched");
    assert_eq!(rig.get::<u32>(MASKS + 0x14 + 8), !((1u32 << 3) | (1 << 4) | (1 << 9) | (1 << 10)));
    assert_eq!((rig.get::<u32>(DWORDS + 0x18 + 8), rig.get::<u8>(BYTES + 0xC + 2)), (0, 0));
}

#[test]
fn acb0_tail_is_sub_120a6b0_from_the_thunk() {
    let mut rig = Rig::new();
    rig.row(7, ROW_A, ROW_B);
    rig.put(BOUND + 7, 1u8);
    rig.put(MASKS, u32::MAX);
    let r = rig.wrap(Wrapper::Rows120ACB0, 7, Some(0));
    assert_eq!(r.code, Code::PhaseClear);
    assert_eq!(rig.get::<u32>(MASKS), u32::MAX, "the mask clears are the title function's");
}

#[test]
fn null_row_marks_bound_runs_the_tail_then_refuses_the_epilogue() {
    let mut rig = Rig::new();
    rig.row(5, 0, ROW_B);
    rig.put(DWORDS, 0x55u32);
    let r = rig.wrap(Wrapper::Rows1208090, 5, Some(0));
    assert_eq!((r.code, r.refusal, r.callback), (Code::Refuse, Some(Refusal::NullRow), Callback::NotReached));
    assert_eq!(rig.get::<u8>(BOUND + 5), 1);
    assert_eq!(rig.get::<u32>(DWORDS), 0, "tail stores precede the faulting epilogue read");
}

#[test]
fn pure_false_callback_binds_nothing() {
    let mut rig = Rig::new();
    rig.row(50, ROW_A, ROW_A);
    rig.put(CALLBACKS + 8 * 50, PURE);
    rig.put(MASKS, 1u32 << 9);
    let r = rig.wrap(Wrapper::Rows120ACB0, 50, Some(0));
    assert_eq!((r.callback, r.full, r.code), (Callback::PureFalse, None, Code::PhaseClear));
    assert_eq!(rig.get::<u32>(MASKS), 1 << 9, "Select not run (sub_120A6B0 clears it from the thunk)");
    assert_eq!(r.lanes.root_phases, 0);
    assert!(!r.lanes.small);
    assert_eq!(rig.get::<u8>(BOUND + 50), 1);
}

#[test]
fn skipped_callback_small_path_runs_select_and_small() {
    let mut rig = Rig::new();
    rig.row(9, ROW_A, ROW_A);
    rig.put(MASKS, (1u32 << 4) | (1 << 3));
    let r = rig.wrap(Wrapper::Rows249F9E0, 9, Some(0));
    assert_eq!(r.callback, Callback::Skipped { address: SKIPPED + 9 });
    assert_eq!((r.full, r.upload, r.code), (Some(false), None, Code::Return));
    assert_eq!(r.lanes, LaneRequest { root_phases: 1 << 4, small: true, upload: false, frame_index: Some(0) });
    assert_eq!(rig.get::<u32>(MASKS), 1 << 3, "Select cleared bit 4 in bank 0; bit 3 stays (compute tail is bank 5)");
    assert_eq!(rig.get::<u8>(BOUND + 9), 1);
}

#[test]
fn full_path_uploads_through_the_ring_and_picks_the_phase_clear() {
    let mut rig = Rig::new();
    rig.row(40, ROW_A, ROW_A); // bitset dword 1, bit 8
    rig.put(BITSET + 4, 1u32 << 8);
    rig.put(SLOT_WORD, 0x46u16);
    rig.put(MASKS, (1u32 << 3) | (1 << 10));
    let r = rig.wrap(Wrapper::Rows249F9E0, 40, Some(0));
    assert_eq!((r.full, r.upload, r.slot_word, r.code), (Some(true), Some(UploadPath::Ring), Some(0x46), Code::PhaseClear));
    assert_eq!(r.lanes, LaneRequest { root_phases: 1 << 10, small: true, upload: true, frame_index: Some(0) });
    assert_eq!(rig.get::<u32>(MASKS), 1 << 3, "bank-0 bit 3 is left to sub_120A6B0 (thunk)");
    // 01208090 clears bank 0 inline instead.
    rig.put(BOUND + 40, 0u8);
    rig.put(MASKS, (1u32 << 3) | (1 << 10) | 1);
    let r = rig.wrap(Wrapper::Rows1208090, 40, Some(0));
    assert_eq!((r.upload, r.code), (Some(UploadPath::Ring), Code::Return));
    assert_eq!(rig.get::<u32>(MASKS), 1);
}

#[test]
fn bitset_bit_is_per_row_and_null_bitset_takes_the_small_path() {
    let mut rig = Rig::new();
    rig.row(3, ROW_A, ROW_A);
    rig.put(BITSET, 1u32 << 4);
    assert_eq!(rig.wrap(Wrapper::Rows1208090, 3, Some(0)).full, Some(false));
    rig.put(BOUND + 3, 0u8);
    rig.put(BITSET, 1u32 << 3);
    assert_eq!(rig.wrap(Wrapper::Rows1208090, 3, Some(0)).full, Some(true));
    rig.put(BOUND + 3, 0u8);
    rig.put(BITSET_PTR, 0usize);
    assert_eq!(rig.wrap(Wrapper::Rows1208090, 3, Some(0)).full, Some(false));
}

#[test]
fn null_callback_and_null_record_refuse() {
    let mut rig = Rig::new();
    rig.row(4, ROW_A, ROW_A);
    rig.put(CALLBACKS + 8 * 4, 0usize);
    let r = rig.wrap(Wrapper::Rows1208090, 4, Some(0));
    assert_eq!((r.code, r.refusal), (Code::Refuse, Some(Refusal::NullCallback)));
    assert_eq!(rig.get::<u8>(BOUND + 4), 0, "refused before the bound store");
    rig.put(CALLBACKS + 8 * 4, SKIPPED);
    rig.put(ROW_A + 8, 0usize);
    let r = rig.wrap(Wrapper::Rows1208090, 4, Some(0));
    assert_eq!(r.refusal, Some(Refusal::NullRecord), "stock small bind reads the record");
}

#[test]
fn toggle_selects_the_row_of_this_frame() {
    let mut rig = Rig::new();
    rig.row(6, ROW_A, 0);
    rig.put(TOGGLE, 1u32);
    let r = rig.wrap(Wrapper::Rows1208090, 6, Some(0));
    assert_eq!((r.row, r.callback, r.refusal), (0, Callback::NotReached, Some(Refusal::NullRow)));
    rig.put(BOUND + 6, 0u8);
    rig.put(TOGGLE, 0u32);
    let r = rig.wrap(Wrapper::Rows1208090, 6, Some(0));
    assert_eq!((r.row, r.rax), (rig.base() + ROW_A, 0x1011 << 2));
}

#[test]
fn no_tls_skips_the_frame_indexed_stores() {
    let mut rig = Rig::new();
    rig.row(2, ROW_A, ROW_A);
    rig.put(MASKS, u32::MAX);
    rig.put(DWORDS, 7u32);
    let r = rig.wrap(Wrapper::Rows249F9E0, 2, None);
    assert_eq!((r.code, r.lanes.root_phases), (Code::Return, 0));
    assert_eq!((rig.get::<u32>(MASKS), rig.get::<u32>(DWORDS)), (u32::MAX, 7));
    assert_eq!(rig.get::<u8>(BOUND + 2), 1);
}

#[test]
fn cells_from_image_add_the_pe_bias() {
    let c = RowCells::from_image(0x1_0000_0000);
    assert_eq!(c.rows, 0x1_0000_0000 + 0x0BF0_49B0 + 0x10000);
    assert_eq!(c.bound, 0x1_0000_0000 + 0x0BF0_4DB0 + 0x10000);
    assert_eq!(c.callbacks, 0x1_0000_0000 + 0x09ED_2AE0 + 0x10000);
    assert_eq!(c.phase_dwords, 0x1_0000_0000 + 0x0E3D_1BE0 + 0x10000);
    assert_eq!(c.phase_bytes, 0x1_0000_0000 + 0x0E63_A7E0 + 0x10000);
    assert_eq!(c.pure_false_callback, 0x1_0000_0000 + 0x0001_1550 + 0x10000);
}
