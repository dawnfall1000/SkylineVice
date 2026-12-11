#![allow(non_snake_case)]

use super::super::title_mem::FakeMemory;
use super::*;

const HEADER: usize = 0x1_0001_0000;
const ENTRIES: usize = 0x1_0002_0000;
const PROXY_BASE: usize = 0x1_0003_0000;

fn put_header(mem: &mut FakeMemory, capacity: u32, count: i32, entries: u64) {
    mem.put_u32(HEADER + HEADER_CAPACITY, capacity).unwrap();
    mem.put_u32(HEADER + HEADER_COUNT, count as u32).unwrap();
    mem.put_u64(HEADER + HEADER_ENTRIES, entries).unwrap();
}

fn put_entry(mem: &mut FakeMemory, i: usize, e: &ListEntry) {
    let a = ENTRIES + i * ENTRY_SIZE;
    mem.put_u64(a, e.source).unwrap();
    mem.put_u64(a + 8, e.proxy).unwrap();
    mem.write(a + 16, &e.keys.to_le_bytes()).unwrap();
    mem.write(a + 18, &e.pass_mask.to_le_bytes()).unwrap();
    mem.put_u32(a + 20, e.class_mask).unwrap();
    mem.put_f32(a + 24, e.depth).unwrap();
    mem.write(a + 28, &e.batch.to_le_bytes()).unwrap();
    mem.write(a + 30, &e.lanes.to_le_bytes()).unwrap();
}

const INCOMING_SCISSOR: u32 = 100;

fn proxy_addr(n: usize) -> u64 {
    (PROXY_BASE + n * 0x200) as u64
}

fn entry(n: usize, batch: u16) -> ListEntry {
    ListEntry {
        source: 0x1000 + n as u64,
        proxy: proxy_addr(n),
        keys: 0,
        pass_mask: 0x1,
        class_mask: 0x4,
        depth: n as f32,
        batch,
        lanes: 0x1,
    }
}

fn mem_with(entries: &[ListEntry]) -> FakeMemory {
    let mut mem = FakeMemory::default();
    put_header(
        &mut mem,
        entries.len() as u32 + 2,
        entries.len() as i32,
        ENTRIES as u64,
    );
    for (i, e) in entries.iter().enumerate() {
        put_entry(&mut mem, i, e);
        if e.proxy != 0 {
            mem.put_u64(e.proxy as usize, 0xAAAA_0000 + i as u64)
                .unwrap();
            mem.put_u8(e.proxy as usize + PROXY_LOD_OFFSET, 9).unwrap();
        }
    }
    mem
}

fn call(mem: &FakeMemory) -> WorldListCall {
    WorldListCall {
        job: 69,
        list: ListSnapshot::read(mem, HEADER).unwrap(),
        kind: 0,
        view: 1,
        queue_view: 7,
        input: 1,
        slice: -1,
        extra: 0,
        masks: ListMasks::default(),
        lod_gate: false,
        selection: ListSelection::Single,
        has_predicate: true,
        has_batch_transitions: true,
        record: RunRecord::default(),
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Ev {
    Begin(ListStage, u16),
    End(ListStage, StageExit),
    Barrier,
    Pred(ListStage, u32),
    Batch(ListStage, u16, u16),
    Proxy(ListStage, u32),
}

struct Rec {
    ev: Vec<Ev>,
    reject: Vec<u32>,
    outcome: ProxyOutcome,
    fail_barrier: bool,
    fail_proxy_at: Option<u32>,
    fail_end: bool,
    params: Vec<DrawParams>,
    lane_tz: Vec<u32>,
    fail_begin: Option<ListStage>,
    fail_transition: bool,
    fail_abort: bool,
    /// Incoming scissor state; `begin_stage` mutates it, `abort_list` restores it.
    scissor: u32,
    saved_scissor: Option<u32>,
    aborts: u32,
    on_barrier: Option<Box<dyn FnMut()>>,
}

impl Rec {
    fn new() -> Self {
        Self {
            ev: vec![],
            reject: vec![],
            outcome: ProxyOutcome::Recorded,
            fail_barrier: false,
            fail_proxy_at: None,
            fail_end: false,
            params: vec![],
            lane_tz: vec![],
            fail_begin: None,
            fail_transition: false,
            fail_abort: false,
            scissor: INCOMING_SCISSOR,
            saved_scissor: None,
            aborts: 0,
            on_barrier: None,
        }
    }
}

impl NativeListSink for Rec {
    fn begin_stage(&mut self, _c: &WorldListCall, ctx: StageContext) -> Result<()> {
        self.ev.push(Ev::Begin(ctx.stage, ctx.masks.required_pass));
        self.saved_scissor.get_or_insert(self.scissor);
        self.scissor = 7; // partially applied state, even when begin then fails
        if self.fail_begin == Some(ctx.stage) {
            bail!("begin failed")
        }
        Ok(())
    }
    fn end_stage(&mut self, stage: ListStage, exit: StageExit) -> Result<()> {
        self.ev.push(Ev::End(stage, exit));
        if self.fail_end {
            bail!("end failed")
        } else {
            Ok(())
        }
    }
    fn stage_barrier(&mut self, _c: &WorldListCall) -> Result<()> {
        self.ev.push(Ev::Barrier);
        if let Some(f) = self.on_barrier.as_mut() {
            f()
        }
        if self.fail_barrier {
            bail!("barrier failed")
        } else {
            Ok(())
        }
    }
    fn predicate(&mut self, q: &PredicateQuery<'_>) -> Result<bool> {
        self.ev.push(Ev::Pred(q.stage, q.entry_ordinal));
        self.lane_tz.push(q.lane_tzcnt);
        Ok(!self.reject.contains(&q.entry_ordinal))
    }
    fn batch_transition(&mut self, t: BatchTransition) -> Result<()> {
        self.ev.push(Ev::Batch(t.stage, t.from, t.to));
        if self.fail_transition && t.to != 0 {
            bail!("transition failed")
        }
        Ok(())
    }
    fn abort_list(&mut self, _c: &WorldListCall) -> Result<()> {
        self.aborts += 1;
        if let Some(s) = self.saved_scissor.take() {
            self.scissor = s
        }
        if self.fail_abort {
            bail!("abort failed")
        } else {
            Ok(())
        }
    }
    fn proxy(&mut self, inv: &ProxyInvocation<'_>) -> Result<ProxyOutcome> {
        self.ev.push(Ev::Proxy(inv.stage, inv.entry_ordinal));
        self.params.push(inv.params);
        if self.fail_proxy_at == Some(inv.entry_ordinal) {
            bail!("proxy failed")
        }
        Ok(self.outcome)
    }
}

// ---- snapshot decode ----

#[test]
fn signed_nonpositive_count_never_reads_entries() {
    for count in [0i32, -1, i32::MIN] {
        let mut mem = FakeMemory::default();
        // Entries pointer is garbage and must not be validated or dereferenced.
        put_header(&mut mem, 0, count, u64::MAX);
        let s = ListSnapshot::read(&mem, HEADER).unwrap();
        assert!(s.entries.is_empty());
        assert_eq!(s.count, count);
    }
}

#[test]
fn count_must_fit_capacity_and_native_bound() {
    let mut mem = FakeMemory::default();
    put_header(&mut mem, 3, 4, ENTRIES as u64);
    assert!(ListSnapshot::read(&mem, HEADER).is_err());
    put_header(&mut mem, 4, 4, ENTRIES as u64);
    assert_eq!(ListSnapshot::read(&mem, HEADER).unwrap().entries.len(), 4);
    put_header(&mut mem, 4, 1, 0);
    assert!(
        ListSnapshot::read(&mem, HEADER).is_err(),
        "null entries with count>0"
    );
    put_header(&mut mem, 4, 2, u64::MAX - 8);
    assert!(ListSnapshot::read(&mem, HEADER).is_err(), "span overflow");
    assert_eq!(
        ListSnapshot::header_address(100, 2),
        Some(100 + 2 * HEADER_STRIDE)
    );
    assert_eq!(ListSnapshot::header_address(usize::MAX, 1), None);
}

#[test]
fn header_scalar_span_end_overflow_is_checked() {
    let mem = FakeMemory::default();
    // capacity (+24..+28), count (+28..+32), entries pointer (+32..+40) each overflow
    // on their own span end although the start address is representable.
    for (header, what) in [
        (usize::MAX - 26, "capacity"),
        (usize::MAX - 30, "count"),
        (usize::MAX - 36, "entries pointer"),
    ] {
        let e = ListSnapshot::read(&mem, header).unwrap_err().to_string();
        assert!(e.contains(what) && e.contains("overflow"), "{what}: {e}");
    }
}

#[test]
fn entry_decode_roundtrip_and_stable_order() {
    let es: Vec<_> = (0..4).map(|n| entry(n, 0x10 * n as u16)).collect();
    let mem = mem_with(&es);
    let s = ListSnapshot::read(&mem, HEADER).unwrap();
    assert_eq!(s.entries, es);
    assert_eq!(s.entries[2].depth, 2.0);
}

// ---- pure decode ----

#[test]
fn kind_bits_and_job_dependence() {
    assert_eq!(kind_bit(0, 69), 4);
    assert_eq!(kind_bit(2, 0), 0x10);
    assert_eq!(kind_bit(3, 0), 0x20);
    assert_eq!(kind_bit(6, 0), 0x40);
    assert_eq!(kind_bit(7, 0), 0x80);
    assert_eq!(kind_bit(4, 0), 0);
    assert_eq!(kind_bit(5, 0), 0);
    assert_eq!(kind_bit(99, 0), 0);
    for job in [21, 25, 28, 48, 84, 85] {
        assert_eq!(kind_bit(1, job), 0x8000_0000, "job {job}");
    }
    for job in [20, 29, 47, 49, 83, 86, 69] {
        assert_eq!(kind_bit(1, job), 8, "job {job}");
    }
}

#[test]
fn masks_class_and_pass() {
    let m = ListMasks {
        required_class: 0x100,
        forbidden_class: 0x1000,
        required_pass: 0x3,
        forbidden_pass: 0x40,
    };
    let mut e = entry(0, 0);
    e.class_mask = 0x104;
    e.pass_mask = 0x3;
    assert!(m.admits(0, 69, &e));
    e.class_mask = 0x100; // missing kind bit
    assert!(!m.admits(0, 69, &e));
    e.class_mask = 0x1104; // forbidden class
    assert!(!m.admits(0, 69, &e));
    e.class_mask = 0x104;
    e.pass_mask = 0x1; // missing required pass bit
    assert!(!m.admits(0, 69, &e));
    e.pass_mask = 0x43; // forbidden pass
    assert!(!m.admits(0, 69, &e));
    e.pass_mask = 0x7;
    assert!(m.admits(0, 69, &e));
    // kind 1 on a special job needs the high bit
    e.class_mask = 0x108;
    assert!(m.admits(1, 69, &e));
    assert!(!m.admits(1, 21, &e));
}

#[test]
fn tzcnt_zero_is_32() {
    let mut e = entry(0, 0);
    e.lanes = 0;
    assert_eq!(e.lane_tzcnt(), 32);
    e.lanes = 0x20; // low5 zero, other bits ignored
    assert_eq!(e.lane_tzcnt(), 32);
    e.lanes = 0x18;
    assert_eq!(e.lane_tzcnt(), 3);
    e.lanes = 0x10;
    assert_eq!(e.lane_tzcnt(), 4);
    e.lanes = 1;
    assert_eq!(e.lane_tzcnt(), 0);
}

#[test]
fn key_sentinels() {
    let mut e = entry(0, 0);
    e.keys = 0x1F | (0x7FF << 5);
    assert_eq!((e.key_low(), e.key_high()), (-1, -1));
    e.keys = 0x1E | (0x7FE << 5);
    assert_eq!((e.key_low(), e.key_high()), (0x1E, 0x7FE));
    e.keys = 0;
    assert_eq!((e.key_low(), e.key_high()), (0, 0));
}

#[test]
fn params_flags_lane_and_batch_bits() {
    let mem = mem_with(&[entry(0, 0)]);
    let mut c = call(&mem);
    c.kind = 3;
    c.view = 0x1234;
    c.record.flags = 0xFF; // upper two bits preserved only
    let mut e = entry(0, 0);

    // no bit13: lane ffff; flags = (old&C0)|(lanes&1F)|((lanes>>9)&20)
    e.lanes = 0x0005;
    let p = DrawParams::decode(&c, &e);
    assert_eq!(p.flags, 0xC0 | 0x05);
    assert_eq!(p.lane, 0xFFFF);
    // bit14 -> output bit5: (lanes >> 9) & 0x20. Bit9 alone does not.
    e.lanes = 0x4000 | 0x1F;
    assert_eq!(DrawParams::decode(&c, &e).flags, 0xC0 | 0x1F | 0x20);
    // bit13 -> lane = (lanes>>5)&ff
    e.lanes = 0x2000 | (0xAB << 5);
    assert_eq!(DrawParams::decode(&c, &e).lane, 0xAB);
    e.lanes = 0x2000 | (0x1FF << 5);
    assert_eq!(DrawParams::decode(&c, &e).lane, 0xFF);

    let p = DrawParams::decode(&c, &e);
    assert_eq!(p.job, 69);
    assert_eq!(p.slice, -1);
    assert_eq!(p.lod, 0xFF);
    assert_eq!(p.input, 1);
    assert_eq!(p.kind, 3);
    assert_eq!(p.view, 0x1234);
    assert_eq!(p.view_kind, (0x34 << 8) | 0x08);
    assert_eq!(p.queue_view, 7);
    assert_eq!(p.preserved, [0, 1, 1]);

    // (1<<(kind&31))&ff truncates for kind >= 8
    c.kind = 9;
    assert_eq!(DrawParams::decode(&c, &e).view_kind, 0x34 << 8);
    c.kind = 32 + 2; // kind&31
    assert_eq!(DrawParams::decode(&c, &e).view_kind & 0xFF, 4);

    for (batch, b10, b11, any) in [
        (0u16, 0, 0, 0),
        (0x0400, 1, 0, 0),
        (0x0800, 0, 1, 0),
        (0x0004, 0, 0, 1),
        (0x0008, 0, 0, 1),
        (0x0002, 0, 0, 0),
        (0x0001, 0, 0, 0),
        (0x0C0C, 1, 1, 1),
    ] {
        e.batch = batch;
        let p = DrawParams::decode(&c, &e);
        assert_eq!(
            (p.batch_bit10, p.batch_bit11, p.batch_any_c),
            (b10, b11, any),
            "{batch:#x}"
        );
    }
}

#[test]
fn params_bytes_layout() {
    let mem = mem_with(&[entry(0, 0)]);
    let c = call(&mem);
    let mut e = entry(0, 0x0C00);
    e.keys = 0x1F | (5 << 5);
    e.lanes = 0x2000 | (0x33 << 5) | 0x03;
    let b = DrawParams::decode(&c, &e).to_bytes();
    assert_eq!(&b[0..4], &69u32.to_le_bytes());
    assert_eq!(&b[4..8], &(-1i32).to_le_bytes());
    assert_eq!(b[8], 0xFF);
    assert_eq!(b[9], 0x03);
    assert_eq!(&b[0xA..0xC], &0x33u16.to_le_bytes());
    assert_eq!(&b[0x1C..0x20], &7u32.to_le_bytes());
    assert_eq!(&b[0x20..0x24], &(-1i32).to_le_bytes());
    assert_eq!(&b[0x24..0x28], &5i32.to_le_bytes());
    assert_eq!(&b[0x28..0x2B], &[0, 1, 1]);
    assert_eq!(b[0x2B], 0);
    assert_eq!(&b[0x2C..0x2F], &[1, 1, 0]);
}

#[test]
fn nonzero_initial_upper2_flags_only_upper_bits_forwarded() {
    let mem = mem_with(&[entry(0, 0)]);
    let mut c = call(&mem);
    c.record.flags = 0x48; // default low6 = 8 must not leak
    let mut e = entry(0, 0);
    e.lanes = 0x2;
    assert_eq!(DrawParams::decode(&c, &e).flags, 0x42);
    c.record.flags = 0x80 | 0x08;
    assert_eq!(DrawParams::decode(&c, &e).flags, 0x82);
    c.record.flags = 0x40 | 0x08;
    assert_eq!(DrawParams::decode(&c, &e).flags, 0x42);
}

#[test]
fn selector_mapping() {
    for s in [2, 3, 6] {
        assert_eq!(
            ListSelection::from_selector(s),
            ListSelection::PrepareThenExecute
        );
    }
    for s in [0, 1, 4, 5, 7, 255] {
        assert_eq!(ListSelection::from_selector(s), ListSelection::Single);
    }
}

// ---- traversal ----

#[test]
fn single_traversal_order_batch_and_closure() {
    let mem = mem_with(&[entry(0, 0x10), entry(1, 0x11), entry(2, 0x20)]);
    let c = call(&mem);
    let mut s = Rec::new();
    let r = run_world_list(&c, &mem, &mut s).unwrap();
    let S = ListStage::Single;
    assert_eq!(
        s.ev,
        vec![
            Ev::Begin(S, 0),
            Ev::Pred(S, 0),
            Ev::Batch(S, 0, 0x10),
            Ev::Proxy(S, 0),
            Ev::Pred(S, 1),
            // 0x11 & fffe == 0x10: no transition
            Ev::Proxy(S, 1),
            Ev::Pred(S, 2),
            Ev::Batch(S, 0x10, 0x20),
            Ev::Proxy(S, 2),
            Ev::Batch(S, 0x20, 0),
            Ev::End(S, StageExit::Completed),
        ]
    );
    let t = r.total();
    assert_eq!(
        (
            t.visited,
            t.selected,
            t.recorded_proxy_invocations,
            t.transitions,
            t.closing_transitions
        ),
        (3, 3, 3, 2, 1)
    );
}

#[test]
fn zero_key_never_closes_and_empty_list_has_no_transitions() {
    let mem = mem_with(&[entry(0, 0), entry(1, 1)]);
    let c = call(&mem);
    let mut s = Rec::new();
    run_world_list(&c, &mem, &mut s).unwrap();
    assert!(
        !s.ev.iter().any(|e| matches!(e, Ev::Batch(..))),
        "{:?}",
        s.ev
    );

    let mut mem = FakeMemory::default();
    put_header(&mut mem, 0, 0, 0);
    let c = call(&mem);
    let mut s = Rec::new();
    let r = run_world_list(&c, &mem, &mut s).unwrap();
    assert_eq!(
        s.ev,
        vec![
            Ev::Begin(ListStage::Single, 0),
            Ev::End(ListStage::Single, StageExit::Completed)
        ]
    );
    assert_eq!(r.total(), StageReceipt::default());
}

#[test]
fn predicate_runs_before_transition_and_rejection_preserves_key() {
    let mem = mem_with(&[entry(0, 0x10), entry(1, 0x20), entry(2, 0x10)]);
    let c = call(&mem);
    let mut s = Rec::new();
    s.reject = vec![1];
    let r = run_world_list(&c, &mem, &mut s).unwrap();
    let S = ListStage::Single;
    assert_eq!(
        s.ev,
        vec![
            Ev::Begin(S, 0),
            Ev::Pred(S, 0),
            Ev::Batch(S, 0, 0x10),
            Ev::Proxy(S, 0),
            Ev::Pred(S, 1), // rejected: no transition to 0x20
            Ev::Pred(S, 2), // key 0x10 == preserved previous: no transition
            Ev::Proxy(S, 2),
            Ev::Batch(S, 0x10, 0),
            Ev::End(S, StageExit::Completed),
        ]
    );
    assert_eq!(r.total().filtered_predicate, 1);
}

#[test]
fn rejected_everything_emits_no_closure() {
    let mem = mem_with(&[entry(0, 0x10), entry(1, 0x20)]);
    let c = call(&mem);
    let mut s = Rec::new();
    s.reject = vec![0, 1];
    let r = run_world_list(&c, &mem, &mut s).unwrap();
    assert!(
        !s.ev
            .iter()
            .any(|e| matches!(e, Ev::Batch(..) | Ev::Proxy(..)))
    );
    assert_eq!(r.total().selected, 0);
}

#[test]
fn no_predicate_or_no_batch_callbacks() {
    let mem = mem_with(&[entry(0, 0x10)]);
    let mut c = call(&mem);
    c.has_predicate = false;
    c.has_batch_transitions = false;
    let mut s = Rec::new();
    run_world_list(&c, &mem, &mut s).unwrap();
    assert_eq!(
        s.ev,
        vec![
            Ev::Begin(ListStage::Single, 0),
            Ev::Proxy(ListStage::Single, 0),
            Ev::End(ListStage::Single, StageExit::Completed)
        ]
    );
}

#[test]
fn null_proxy_masks_and_lod_gate_filter_before_predicate() {
    let mut es = vec![
        entry(0, 0x10),
        entry(1, 0x10),
        entry(2, 0x10),
        entry(3, 0x10),
    ];
    es[0].proxy = 0; // null
    es[1].class_mask = 0; // mask reject
    let mut mem = mem_with(&es);
    mem.put_u8(es[2].proxy as usize + PROXY_LOD_OFFSET, 3)
        .unwrap(); // below 4
    let mut c = call(&mem);
    c.lod_gate = true;
    let mut s = Rec::new();
    let r = run_world_list(&c, &mem, &mut s).unwrap();
    let t = r.total();
    assert_eq!(
        (
            t.visited,
            t.filtered_null_proxy,
            t.filtered_mask,
            t.filtered_lod,
            t.selected
        ),
        (4, 1, 1, 1, 1)
    );
    assert_eq!(s.ev.iter().filter(|e| matches!(e, Ev::Pred(..))).count(), 1);

    // Without the gate the low-LOD proxy is selected (and its byte not read).
    c.lod_gate = false;
    let mut s = Rec::new();
    let r = run_world_list(&c, &mem, &mut s).unwrap();
    assert_eq!(r.total().selected, 2);
    // LOD exactly 4 passes
    mem.put_u8(es[2].proxy as usize + PROXY_LOD_OFFSET, 4)
        .unwrap();
    c.lod_gate = true;
    let mut s = Rec::new();
    assert_eq!(
        run_world_list(&c, &mem, &mut s).unwrap().total().selected,
        2
    );
}

#[test]
fn predicate_receives_lane_tzcnt_depth_and_pass() {
    let mut e = entry(0, 0);
    e.lanes = 0;
    let mem = mem_with(&[e, entry(1, 0)]);
    let c = call(&mem);
    let mut s = Rec::new();
    run_world_list(&c, &mem, &mut s).unwrap();
    assert_eq!(s.lane_tz, vec![32, 0]);
}

#[test]
fn proxy_receives_params_vptr_and_source() {
    let mem = mem_with(&[entry(0, 0x0C00)]);
    let c = call(&mem);
    struct One(Option<(u64, u64, u64, DrawParams)>);
    impl NativeListSink for One {
        fn begin_stage(&mut self, _: &WorldListCall, _: StageContext) -> Result<()> {
            Ok(())
        }
        fn end_stage(&mut self, _: ListStage, _: StageExit) -> Result<()> {
            Ok(())
        }
        fn stage_barrier(&mut self, _: &WorldListCall) -> Result<()> {
            Ok(())
        }
        fn predicate(&mut self, _: &PredicateQuery<'_>) -> Result<bool> {
            Ok(true)
        }
        fn batch_transition(&mut self, _: BatchTransition) -> Result<()> {
            Ok(())
        }
        fn abort_list(&mut self, _: &WorldListCall) -> Result<()> {
            Ok(())
        }
        fn proxy(&mut self, i: &ProxyInvocation<'_>) -> Result<ProxyOutcome> {
            self.0 = Some((i.source, i.proxy, i.vptr, i.params));
            Ok(ProxyOutcome::CpuOnly)
        }
    }
    let mut s = One(None);
    let r = run_world_list(&c, &mem, &mut s).unwrap();
    let (src, proxy, vptr, p) = s.0.unwrap();
    assert_eq!((src, proxy, vptr), (0x1000, proxy_addr(0), 0xAAAA_0000));
    assert_eq!(p.batch_bit10 | p.batch_bit11, 1);
    assert_eq!(r.total().cpu_only, 1);
    assert_eq!(r.total().recorded_proxy_invocations, 0);
}

#[test]
fn outcomes_are_counted_separately() {
    let mem = mem_with(&[entry(0, 0), entry(1, 0)]);
    let c = call(&mem);
    for (o, expect) in [
        (ProxyOutcome::Recorded, (2, 0, 0)),
        (ProxyOutcome::ExplicitEmpty, (0, 2, 0)),
        (ProxyOutcome::CpuOnly, (0, 0, 2)),
    ] {
        let mut s = Rec::new();
        s.outcome = o;
        let t = run_world_list(&c, &mem, &mut s).unwrap().total();
        assert_eq!(t.selected, 2);
        assert_eq!(
            (t.recorded_proxy_invocations, t.explicit_empty, t.cpu_only),
            expect
        );
    }
}

#[test]
fn unknown_owner_is_error_with_cleanup() {
    let mem = mem_with(&[entry(0, 0x10), entry(1, 0x20)]);
    let c = call(&mem);
    let mut s = Rec::new();
    s.outcome = ProxyOutcome::UnknownOwner;
    let err = run_world_list(&c, &mem, &mut s).unwrap_err();
    assert!(err.to_string().contains("no native owner"));
    let S = ListStage::Single;
    assert_eq!(s.ev.last(), Some(&Ev::End(S, StageExit::Failed)));
    // transition to 0x10 was applied, so best-effort closure 0x10 -> 0 ran.
    assert!(s.ev.contains(&Ev::Batch(S, 0x10, 0)));
    assert_eq!(err.partial.total().recorded_proxy_invocations, 0);
    // Refusal counted before the error, and the explicit abort ran.
    assert_eq!(err.partial.total().owner_refusals, 1);
    assert_eq!(s.aborts, 1);
    assert_eq!(s.scissor, INCOMING_SCISSOR);
}

// ---- two passes ----

#[test]
fn two_pass_visits_twice_with_pass8_then_original_and_barrier() {
    let mut es = vec![entry(0, 0x10), entry(1, 0x20)];
    es[0].pass_mask = 0x1 | 0x8;
    es[1].pass_mask = 0x1; // lacks 8: only visited in execute
    let mem = mem_with(&es);
    let mut c = call(&mem);
    c.selection = ListSelection::PrepareThenExecute;
    c.masks.required_pass = 0x1;
    let mut s = Rec::new();
    let r = run_world_list(&c, &mem, &mut s).unwrap();
    let (P, X) = (ListStage::Prepare, ListStage::Execute);
    assert_eq!(
        s.ev,
        vec![
            Ev::Begin(P, 0x9),
            Ev::Pred(P, 0),
            Ev::Batch(P, 0, 0x10),
            Ev::Proxy(P, 0),
            Ev::Batch(P, 0x10, 0),
            Ev::End(P, StageExit::Completed),
            Ev::Barrier,
            Ev::Begin(X, 0x1),
            Ev::Pred(X, 0),        // duplicate visit of entry 0
            Ev::Batch(X, 0, 0x10), // independent key closure
            Ev::Proxy(X, 0),
            Ev::Pred(X, 1),
            Ev::Batch(X, 0x10, 0x20),
            Ev::Proxy(X, 1),
            Ev::Batch(X, 0x20, 0),
            Ev::End(X, StageExit::Completed),
        ]
    );
    assert_eq!(r.stage(P).unwrap().selected, 1);
    assert_eq!(r.stage(X).unwrap().selected, 2);
    assert_eq!(r.total().selected, 3);
}

#[test]
fn barrier_failure_skips_execute() {
    let mem = mem_with(&[entry(0, 0x10)]);
    let mut c = call(&mem);
    c.selection = ListSelection::PrepareThenExecute;
    c.masks.required_pass = 0;
    let mut s = Rec::new();
    s.fail_barrier = true;
    let err = run_world_list(&c, &mem, &mut s).unwrap_err();
    assert!(err.to_string().contains("barrier failed"));
    assert!(
        !s.ev
            .iter()
            .any(|e| matches!(e, Ev::Begin(ListStage::Execute, _)))
    );
    assert!(s.ev.contains(&Ev::End(ListStage::Prepare, StageExit::Completed)));
    assert_eq!(err.partial.stages.len(), 1);
}

#[test]
fn failure_in_prepare_cleans_up_and_skips_barrier() {
    let mut entries = [entry(0, 0x10), entry(1, 0x20)];
    for e in &mut entries {
        e.pass_mask |= PREPARE_PASS_BIT;
    }
    let mem = mem_with(&entries);
    let mut c = call(&mem);
    c.selection = ListSelection::PrepareThenExecute;
    c.masks.required_pass = 0;
    let mut s = Rec::new();
    s.fail_proxy_at = Some(1);
    let err = run_world_list(&c, &mem, &mut s).unwrap_err();
    let P = ListStage::Prepare;
    assert!(!s.ev.contains(&Ev::Barrier));
    assert_eq!(s.ev.last(), Some(&Ev::End(P, StageExit::Failed)));
    // last accepted key was 0x20 (transition applied before the failing proxy)
    assert!(s.ev.contains(&Ev::Batch(P, 0x20, 0)));
    assert!(err.cleanup_errors.is_empty());
}

#[test]
fn end_failure_after_error_is_recorded_not_masking() {
    let mem = mem_with(&[entry(0, 0)]);
    let c = call(&mem);
    let mut s = Rec::new();
    s.fail_proxy_at = Some(0);
    s.fail_end = true;
    let err = run_world_list(&c, &mem, &mut s).unwrap_err();
    assert!(err.to_string().contains("proxy failed"));
    assert_eq!(err.cleanup_errors.len(), 1);
}

#[test]
fn end_failure_on_success_is_an_error() {
    let mem = mem_with(&[entry(0, 0)]);
    let c = call(&mem);
    let mut s = Rec::new();
    s.fail_end = true;
    let err = run_world_list(&c, &mem, &mut s).unwrap_err();
    assert!(err.to_string().contains("end failed"));
}

#[test]
fn lod_read_failure_ends_stage() {
    struct Bad(FakeMemory);
    impl TitleMemory for Bad {
        fn global(&self, va: u32) -> usize {
            self.0.global(va)
        }
        fn read(&self, a: usize, out: &mut [u8]) -> Result<()> {
            if a == proxy_addr(0) as usize + PROXY_LOD_OFFSET {
                bail!("unmapped")
            }
            self.0.read(a, out)
        }
        fn write(&mut self, a: usize, b: &[u8]) -> Result<()> {
            self.0.write(a, b)
        }
    }
    let mem = Bad(mem_with(&[entry(0, 0x10)]));
    let mut c = call(&mem.0);
    c.lod_gate = true;
    let mut s = Rec::new();
    let err = run_world_list(&c, &mem, &mut s).unwrap_err();
    assert!(err.to_string().contains("unmapped"));
    assert_eq!(
        s.ev.last(),
        Some(&Ev::End(ListStage::Single, StageExit::Failed))
    );
}

// ---- LOD forwarding / preserved bytes ----

#[test]
fn gate_forwards_read_proxy_lod_otherwise_record_lod_untouched() {
    let mut mem = mem_with(&[entry(0, 0), entry(1, 0)]);
    mem.put_u8(proxy_addr(0) as usize + PROXY_LOD_OFFSET, 6)
        .unwrap();
    mem.put_u8(proxy_addr(1) as usize + PROXY_LOD_OFFSET, 0x80)
        .unwrap();
    let mut c = call(&mem);
    c.lod_gate = true;
    let mut s = Rec::new();
    run_world_list(&c, &mem, &mut s).unwrap();
    assert_eq!(
        s.params.iter().map(|p| p.lod).collect::<Vec<_>>(),
        vec![6, 0x80]
    );
    assert_eq!(s.params[0].to_bytes()[8], 6);

    c.lod_gate = false;
    c.record.lod = 0x33;
    let mut s = Rec::new();
    run_world_list(&c, &mem, &mut s).unwrap();
    assert!(s.params.iter().all(|p| p.lod == 0x33));
}

#[test]
fn caller_preserved_bytes_reach_params() {
    let mem = mem_with(&[entry(0, 0)]);
    let mut c = call(&mem);
    c.record.preserved = [0x11, 0x22, 0x33];
    let mut s = Rec::new();
    run_world_list(&c, &mem, &mut s).unwrap();
    assert_eq!(s.params[0].preserved, [0x11, 0x22, 0x33]);
    assert_eq!(&s.params[0].to_bytes()[0x28..0x2B], &[0x11, 0x22, 0x33]);
}

// ---- live reread mode ----

struct Shared(std::rc::Rc<std::cell::RefCell<FakeMemory>>);

impl TitleMemory for Shared {
    fn global(&self, va: u32) -> usize {
        self.0.borrow().global(va)
    }
    fn read(&self, a: usize, out: &mut [u8]) -> Result<()> {
        self.0.borrow().read(a, out)
    }
    fn write(&mut self, a: usize, b: &[u8]) -> Result<()> {
        self.0.borrow_mut().write(a, b)
    }
}

fn two_pass_shared() -> (
    Shared,
    std::rc::Rc<std::cell::RefCell<FakeMemory>>,
    WorldListCall,
) {
    let mut es = vec![entry(0, 0x10), entry(1, 0x20)];
    for e in &mut es {
        e.pass_mask |= PREPARE_PASS_BIT;
    }
    let rc = std::rc::Rc::new(std::cell::RefCell::new(mem_with(&es)));
    let mut c = call(&rc.borrow());
    c.selection = ListSelection::PrepareThenExecute;
    (Shared(rc.clone()), rc, c)
}

#[test]
fn live_mode_rereads_header_between_passes_snapshot_mode_does_not() {
    for live in [false, true] {
        let (mem, rc, c) = two_pass_shared();
        let mut s = Rec::new();
        let h = rc.clone();
        // Header count shrinks between the passes.
        s.on_barrier = Some(Box::new(move || {
            h.borrow_mut().put_u32(HEADER + HEADER_COUNT, 1).unwrap()
        }));
        let r = if live {
            run_title_world_list(&c, &mem, &mut s)
        } else {
            run_world_list(&c, &mem, &mut s)
        }
        .unwrap();
        assert_eq!(r.stage(ListStage::Prepare).unwrap().visited, 2);
        assert_eq!(
            r.stage(ListStage::Execute).unwrap().visited,
            if live { 1 } else { 2 },
            "live={live}"
        );
    }
}

#[test]
fn live_mode_reread_failure_aborts_after_barrier() {
    let (mem, rc, c) = two_pass_shared();
    let mut s = Rec::new();
    let h = rc.clone();
    // Count beyond capacity: the second acquisition is refused.
    s.on_barrier = Some(Box::new(move || {
        h.borrow_mut().put_u32(HEADER + HEADER_COUNT, 99).unwrap()
    }));
    let err = run_title_world_list(&c, &mem, &mut s).unwrap_err();
    assert!(err.to_string().contains("exceeds capacity"), "{err}");
    assert_eq!((s.aborts, s.scissor), (1, INCOMING_SCISSOR));
    assert!(
        !s.ev
            .iter()
            .any(|e| matches!(e, Ev::Begin(ListStage::Execute, _)))
    );
}

// ---- abort / transactional failure ----

fn assert_aborted_to_incoming(s: &Rec) {
    assert_eq!(s.aborts, 1, "abort_list exactly once");
    assert_eq!(s.scissor, INCOMING_SCISSOR, "incoming scissor restored");
}

#[test]
fn begin_failure_including_partial_begin_aborts_and_restores() {
    let mem = mem_with(&[entry(0, 0x10)]);
    let c = call(&mem);
    let mut s = Rec::new();
    s.fail_begin = Some(ListStage::Single);
    let err = run_world_list(&c, &mem, &mut s).unwrap_err();
    assert!(err.to_string().contains("begin failed"));
    assert!(err.partial.stages.is_empty());
    assert!(
        !s.ev.iter().any(|e| matches!(e, Ev::End(..))),
        "no end for an unbegun stage"
    );
    assert_aborted_to_incoming(&s);
}

#[test]
fn execute_begin_failure_aborts_and_restores() {
    let mut e0 = entry(0, 0x10);
    e0.pass_mask |= PREPARE_PASS_BIT;
    let mem = mem_with(&[e0]);
    let mut c = call(&mem);
    c.selection = ListSelection::PrepareThenExecute;
    let mut s = Rec::new();
    s.fail_begin = Some(ListStage::Execute);
    run_world_list(&c, &mem, &mut s).unwrap_err();
    assert_aborted_to_incoming(&s);
}

#[test]
fn barrier_failure_aborts_and_restores() {
    let mem = mem_with(&[entry(0, 0x10)]);
    let mut c = call(&mem);
    c.selection = ListSelection::PrepareThenExecute;
    let mut s = Rec::new();
    s.fail_barrier = true;
    run_world_list(&c, &mem, &mut s).unwrap_err();
    assert_aborted_to_incoming(&s);
}

#[test]
fn transition_failure_aborts_and_restores() {
    let mem = mem_with(&[entry(0, 0x10)]);
    let c = call(&mem);
    let mut s = Rec::new();
    s.fail_transition = true;
    let err = run_world_list(&c, &mem, &mut s).unwrap_err();
    assert!(err.to_string().contains("transition failed"));
    assert_aborted_to_incoming(&s);
}

#[test]
fn proxy_failure_aborts_keeps_recorded_work_and_abort_error_does_not_mask() {
    let mem = mem_with(&[entry(0, 0x10), entry(1, 0x10)]);
    let c = call(&mem);
    let mut s = Rec::new();
    s.fail_proxy_at = Some(1);
    s.fail_abort = true;
    let err = run_world_list(&c, &mem, &mut s).unwrap_err();
    assert!(err.to_string().contains("proxy failed"));
    // First proxy's recorded count is kept (no rewinding), the abort error is reported.
    assert_eq!(err.partial.total().recorded_proxy_invocations, 1);
    assert_eq!(err.partial.total().owner_refusals, 0);
    assert!(err.cleanup_errors.iter().any(|c| c.contains("abort_list")));
    assert_eq!(s.scissor, INCOMING_SCISSOR);
}

#[test]
fn success_never_aborts() {
    let mem = mem_with(&[entry(0, 0x10)]);
    let c = call(&mem);
    let mut s = Rec::new();
    run_world_list(&c, &mem, &mut s).unwrap();
    assert_eq!(s.aborts, 0);
}
