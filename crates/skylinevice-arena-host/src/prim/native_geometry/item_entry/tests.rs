use super::*;
use crate::native_geometry::title_mem::FakeMemory;

const TLS: usize = 0x20000;
const CTX: usize = 0x40000;
const GROUP: usize = 0x60000;
const ARRAY: usize = 0x70000;
const ITEM: usize = 0x71000;
const VB: usize = 0x72000;
const IB: usize = 0x73000;
const DECL: usize = 0x74000;
const ENTRIES: usize = 0x75000;
const LAYOUT: usize = 0x76000;
const WRAPPER: usize = 0x77000;
const AUX_ROOT: usize = 0x78000;
const AUX_VIEW: usize = 0x79000;
const SET: usize = 0x7a000;
const HASH: usize = 0x7b000;
const BUCKETS: usize = 0x7c000;
// Non-overlapping global regions: remap is a 52-dword table, dummy an eight-byte cell.
const CELLS: Cells = Cells { path_a_gate: 0x100, remap: 0x200, dummy: 0x400, mesh_semantic: 0x500 };
const CLASSIC: PassKind = PassKind::Classic { inputs: 0b1001, raw: false };

fn fixture() -> FakeMemory {
    let mut m = FakeMemory::default();
    for (a, v) in [(GROUP + 8, ARRAY), (ARRAY + 24, ITEM), (ITEM + 8, VB), (ITEM + 0x10, IB),
        (ITEM + 0x20, DECL), (ITEM + 0x40, WRAPPER), (VB + 0x40, LAYOUT), (DECL + 0x118, ENTRIES),
        (WRAPPER, AUX_ROOT), (AUX_ROOT + 0x28, AUX_VIEW), (CTX + draws::CTX_PASS, 1)] {
        m.put_u64(a, v as u64).unwrap();
    }
    m.put_u64(DECL + 8, 0b1001).unwrap();
    m.put_u32(ENTRIES, 2 << 26).unwrap();
    m.put_u32(ENTRIES + 4, 10 << 26).unwrap();
    for (sem, fmt, offset) in [(2, 8, 4), (10, 12, 16)] {
        m.put_u32(LAYOUT + 4 * sem, offset).unwrap();
        m.put_u8(LAYOUT + 208 + sem, fmt).unwrap();
        m.put_u8(LAYOUT + 260 + sem, 1).unwrap();
    }
    m.put_u32(LAYOUT, 1).unwrap();
    m.put_u32(IB + 8, 91).unwrap();
    m.put_u32(VB + 8, 128).unwrap();
    m.put_u32(VB + 0xC, 0xA020).unwrap();
    m.put_u64(VB + 0x18, 0x1234_5678).unwrap();
    m.put_u32(WRAPPER + 8, 0xFFFF_8021).unwrap();
    let semantic = m.g(CELLS.mesh_semantic);
    m.write(semantic, &((23u16 << 2) | 2).to_le_bytes()).unwrap();
    m
}

fn run_item(m: &mut FakeMemory, pass: PassKind, draw: impl FnOnce(&mut FakeMemory, GeomOp, Option<(usize, u64)>) -> Result<u32>) -> Result<u32> {
    item_operation(m, CTX, TLS, GROUP, 3, CELLS, |handle| {
        assert_eq!(handle, 1, "FXDB lookup receives only an opaque identity");
        Ok(pass)
    }, |m, op, pass, raw| {
        assert_eq!(pass, 1);
        draw(m, op, raw)
    })
}

fn run(m: &mut FakeMemory, pass: PassKind, draw: impl FnOnce(&mut FakeMemory, GeomOp) -> Result<u32>) -> Result<u32> {
    run_item(m, pass, |m, op, raw| {
        assert!(raw.is_none(), "ordinary streams do not supply a raw vertex root");
        draw(m, op)
    })
}

#[test]
fn model_capture_keeps_mode_zero_selection_and_restores_item_tls_before_emit() -> Result<()> {
    let mut m = fixture();
    m.put_u64(TLS - ITEM_TLS, 0xabcde)?;
    let mut metadata = [0; 16];
    metadata[14] = 0x10;
    for flags in 0..=3 {
        metadata[15] = flags;
        let draw = capture_model(&mut m, CTX, TLS, GROUP, 3, CELLS, |handle| {
            assert_eq!(handle, 1);
            proxy_inputs(&metadata)
        })?.expect("mode-zero draw");
        assert_eq!(draw.pass, 1);
        assert_eq!(draw.raw, Some((VB, 4096)));
        assert_eq!(m.u64_at(TLS - ITEM_TLS)?, 0xabcde);
        if flags == 3 {
            assert_eq!(draw.op, GeomOp::DirectIndexAuto { count: 2 });
        } else {
            assert!(matches!(draw.op, GeomOp::DrawIndexed { index_count: 91, .. }));
        }
    }
    Ok(())
}

#[test]
fn model_capture_distinguishes_no_draw_from_failed_selection() -> Result<()> {
    let mut m = fixture();
    m.put_u64(ITEM + 0x40, 0)?;
    assert!(capture_model(&mut m, CTX, TLS, GROUP, 3, CELLS, |_| Ok(PassKind::FastLaunch))?.is_none());
    m.put_u32(LAYOUT, 0)?;
    let raw = PassKind::Classic { inputs: 1, raw: true };
    assert!(capture_model(&mut m, CTX, TLS, GROUP, 3, CELLS, |_| Ok(raw))?.is_none());
    let classic = capture_model(&mut m, CTX, TLS, GROUP, 3, CELLS, |_| Ok(CLASSIC))?.unwrap();
    assert!(classic.raw.is_none());
    assert!(matches!(classic.op, GeomOp::DrawIndexed { index_count: 91, .. }));
    assert!(capture_model(&mut m, CTX, TLS, GROUP, 3, CELLS, |_| bail!("pass unavailable")).is_err());
    assert_eq!(m.u64_at(TLS - ITEM_TLS)?, 0);
    Ok(())
}

#[test]
fn outside_native_scope_does_not_read_guest_pointers() {
    assert_eq!(unsafe { skylinevice_world_item(0, 0, 0, 0, 0) }, draws::STOCK);
}

#[test]
fn classic_input_mask_and_raw_flag_are_distinct_fxdb_words() {
    let mut metadata = [0; 16];
    metadata[..8].copy_from_slice(&((1u64 << 52) | 9).to_le_bytes());
    assert!(matches!(classic_inputs(&metadata).unwrap(), PassKind::Classic { raw: false, .. }));
    metadata[14] = 0x10;
    assert!(matches!(classic_inputs(&metadata).unwrap(), PassKind::Classic { inputs, raw: true } if inputs == (1 << 52) | 9));
    assert!(classic_inputs(&metadata[..15]).is_err());
}

#[test]
fn classic_uses_declaration_ordinals_not_semantic_ids_as_slots() {
    let mut m = fixture();
    let mut called = false;
    assert_eq!(run(&mut m, CLASSIC, |m, op| {
        called = true;
        assert_eq!(m.u64_at(TLS - ITEM_TLS)?, ITEM as u64);
        assert_eq!(m.u64_at(CTX + INDEX)?, IB as u64);
        assert_eq!(m.u64_at(CTX + DECLARATION)?, DECL as u64);
        assert_eq!(m.u32_at(CTX + STREAM_COUNT)?, 2);
        assert_eq!(m.u64_at(CTX + STREAMS)?, VB as u64);
        assert_eq!(m.u64_at(CTX + STREAMS + 8)?, VB as u64);
        assert_eq!(m.u64_at(CTX + STREAM_WORDS)?, (4 << 32) | 8);
        assert_eq!(m.u64_at(CTX + STREAM_WORDS + 8)?, (16 << 32) | 12);
        assert_eq!(m.u8_at(CTX + PRIMITIVE)?, 4);
        assert_eq!(op, GeomOp::DrawIndexed { index_count: 91, instance_count: 1, first_index: 0,
            vertex_offset: 0, index: super::super::draw_ops::IndexSource::Bound });
        Ok(draws::NATIVE)
    }).unwrap(), draws::NATIVE);
    assert!(called);
    assert_eq!(m.u64_at(TLS - ITEM_TLS).unwrap(), 0);
}

#[test]
fn fast_launch_clears_streams_and_publishes_aux_view_not_root() {
    let mut m = fixture();
    m.put_u64(CTX + INDEX, 0x4321).unwrap();
    m.put_u64(CTX + DECLARATION, DECL as u64).unwrap();
    m.put_u32(CTX + STREAM_COUNT, 32).unwrap();
    m.put_u64(CTX + STREAMS + 31 * 8, VB as u64).unwrap();
    m.put_u64(CTX + STREAM_WORDS + 31 * 8, 3).unwrap();
    run_item(&mut m, PassKind::FastLaunch, |m, op, raw| {
        assert_eq!(m.u64_at(CTX + DECLARATION)?, 0);
        assert_eq!(m.u32_at(CTX + STREAM_COUNT)?, 0);
        assert_eq!(m.u64_at(CTX + STREAMS + 31 * 8)?, 0);
        assert_eq!(m.u64_at(CTX + STREAM_WORDS + 31 * 8)?, 0);
        assert_eq!(m.u64_at(CTX + INDEX)?, 0x4321, "B1 does not bind IB");
        assert_eq!(m.u64_at(CTX + RAW_ADDR)?, 0x1234_5678);
        assert_eq!(m.u64_at(CTX + RAW_BYTES)?, 4096);
        assert_eq!(raw, Some((VB, 4096)), "the mesh emitter receives the root, not its backing address");
        assert_eq!(m.u64_at(CTX + TABLE_A + 23 * 8)?, AUX_VIEW as u64);
        assert_eq!(m.u8_at(CTX + 0x20)? & 4, 4);
        assert_eq!(op, GeomOp::DirectIndexAuto { count: 2 });
        Ok(draws::NATIVE)
    }).unwrap();
}

#[test]
fn classic_raw_hands_the_indexed_emitter_the_current_item_root() {
    let mut m = fixture();
    run_item(&mut m, PassKind::Classic { inputs: 1, raw: true }, |m, op, raw| {
        assert!(matches!(op, GeomOp::DrawIndexed { index_count: 91, .. }));
        assert_eq!(raw, Some((VB, 4096)));
        assert_eq!(m.u64_at(CTX + INDEX)?, IB as u64);
        assert_eq!(m.u32_at(CTX + STREAM_COUNT)?, 0);
        Ok(draws::NATIVE)
    }).unwrap();
}

#[test]
fn no_wrapper_is_no_mesh_draw_but_does_not_change_the_classic_arm() {
    let mut m = fixture();
    m.put_u64(ITEM + 0x40, 0).unwrap();
    run(&mut m, PassKind::FastLaunch, |_, _| panic!("mesh requires wrapper")).unwrap();
    run(&mut m, CLASSIC, |_, op| {
        assert!(matches!(op, GeomOp::DrawIndexed { .. }));
        Ok(draws::NATIVE)
    }).unwrap();
}

#[test]
fn remap_uses_cached_dummy_only_for_holes() {
    let mut m = fixture();
    m.put_u8(DECL + 0x55, 0x80).unwrap();
    // Remap forbids semantics 1..3 and 10..11, but admits 0 and 4.
    m.put_u32(ENTRIES, 0).unwrap();
    m.put_u32(ENTRIES + 4, 4 << 26).unwrap();
    for sem in [0, 4] { m.put_u8(LAYOUT + 260 + sem, 1).unwrap(); }
    let table = m.g(CELLS.remap);
    m.put_u32(table, 0).unwrap();
    m.put_u32(table + 16, 2).unwrap();
    let dummy = m.g(CELLS.dummy);
    m.put_u64(dummy, 0x90000).unwrap();
    run(&mut m, CLASSIC, |m, _| {
        assert_eq!(m.u32_at(CTX + STREAM_COUNT)?, 3);
        assert_eq!(m.u64_at(CTX + STREAMS + 8)?, 0x90000);
        assert_eq!(m.u64_at(CTX + STREAM_WORDS + 8)?, 4);
        Ok(draws::NATIVE)
    }).unwrap();
}

#[test]
fn meshlet_set_only_skips_a_real_path_a_operation() {
    let mut m = fixture();
    m.put_u64(ITEM + 0x38, SET as u64).unwrap();
    m.put_u64(TLS - SET_TLS, HASH as u64).unwrap();
    let gate = m.g(CELLS.path_a_gate);
    m.put_u8(gate, 1).unwrap();
    m.put_u32(SET + 0x28, 1).unwrap();
    m.put_u32(HASH, 1).unwrap();
    m.put_u64(HASH + 8, BUCKETS as u64).unwrap();
    let tag = hash_meshlet_set(SET) as u8 & 0x7f;
    m.put_u8(BUCKETS, tag).unwrap();
    m.put_u8(BUCKETS + 1, 0x80).unwrap();
    let entry = BUCKETS + 16;
    m.put_u64(entry, SET as u64).unwrap();
    m.put_u32(entry + 0xC, 1).unwrap();
    // An entry without handles falls through to the ordinary item path.
    run(&mut m, CLASSIC, |_, op| { assert!(matches!(op, GeomOp::DrawIndexed { .. })); Ok(draws::NATIVE) }).unwrap();
    m.put_u64(entry + 0x28, 0x9a000).unwrap();
    let why = run(&mut m, PassKind::FastLaunch, |_, _| panic!("unowned Path A" )).unwrap_err();
    assert!(why.to_string().contains("Path A meshlet-set handle resolution is unserved"));
    assert_eq!(m.u64_at(TLS - ITEM_TLS).unwrap(), 0);
    // A real set entry does not draw for a classic pass, nor fall back to B.
    run(&mut m, CLASSIC, |_, _| panic!("classic Path A must not draw")).unwrap();
}

#[test]
fn tls_restores_if_the_native_emitter_unwinds() {
    let mut m = fixture();
    m.put_u64(TLS - ITEM_TLS, 123).unwrap();
    assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = run(&mut m, CLASSIC, |_, _| panic!("fixture unwind"));
    })).is_err());
    assert_eq!(m.u64_at(TLS - ITEM_TLS).unwrap(), 123);
}
