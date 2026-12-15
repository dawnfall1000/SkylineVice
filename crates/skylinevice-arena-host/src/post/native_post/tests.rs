//! GPU-free tests of the native post owner: pass-list order and gates (r350a
//! values), capability-flag writes, TAA2 forcing, refusal policy.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use anyhow::Result;
use sv_frame::frame_graph::{EngineGlobals, Gate, JobCtx, JobKey, JobRef, RangeRecorder};

use super::chain::{FrameRecord, OutputRefusal, PostChain, PostFrame, PostRecorder};
use super::entry::{self, CALLER_REGULAR, CALLER_SECONDARY, CALLER_UI_COMPOSITE};
use super::table::{Missing, PASSES, SR_ATTACHMENT_ENABLE, TEMPORAL_POINTS, pass_index, segments};
use super::temporal::{self, *};

const TSV: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/src/post/native_post/passlist_post_03837D00.tsv"
));

/// `(seq, first_call_va, callee, cmd_range)` of the 214 tsv rows.
fn rows() -> Vec<(u16, u32, String, u16)> {
    TSV.lines()
        .skip(1)
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let cols: Vec<&str> = line.trim_end_matches('\r').split('\t').collect();
            (
                cols[0].parse().unwrap(),
                u32::from_str_radix(cols[1], 16).unwrap(),
                cols[3].to_string(),
                cols[5].parse().unwrap(),
            )
        })
        .collect()
}

/// r350a probe (`S6b/gates_runtime_r350a.json`, 8 samples, 6-8 after world
/// init). Of the post gate cells only `BF0C5F1` was probed: 0 in every
/// sample; unprobed post cells read 0 as in the synthetic snapshot.
fn r350a(sample: usize) -> EngineGlobals {
    const BF0C5F1: [u32; 8] = [0; 8];
    EngineGlobals::sample(|va| if va == SR_ATTACHMENT_ENABLE { BF0C5F1[sample] } else { 0 })
}

fn with_byte(mut globals: EngineGlobals, va: u32, value: u8) -> EngineGlobals {
    globals.cells[EngineGlobals::slot(va).unwrap()] = u32::from(value);
    globals
}

#[test]
fn table_partitions_the_214_tsv_rows_in_code_order() {
    let rows = rows();
    assert_eq!(rows.len(), 214);
    assert!(rows.iter().enumerate().all(|(i, row)| usize::from(row.0) == i + 1));
    let segments = segments();
    let covered: Vec<u16> = segments.iter().flat_map(|s| s.first..=s.last).collect();
    assert_eq!(covered, (1..=214).collect::<Vec<u16>>(), "every row exactly once, in seq order");
    assert_eq!(PASSES.len(), 28);
    for (i, def) in PASSES.iter().enumerate() {
        assert_eq!(def.id, format!("PO-{:02}", i + 1));
        assert!(def.ranges.windows(2).all(|w| w[0] < w[1]), "{}", def.id);
        // Each pass's tsv rows record into exactly its declared ranges.
        let mut seen: Vec<u16> =
            def.spans.iter().flat_map(|&(a, b)| (a..=b).map(|seq| rows[usize::from(seq) - 1].3)).collect();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen, def.ranges, "{}", def.id);
    }
    // PO-05 wraps PO-06 (code order), every other pass is one segment.
    let order: Vec<&str> = segments.iter().map(|s| PASSES[s.pass].id).collect();
    assert_eq!(&order[4..7], ["PO-05", "PO-06", "PO-05"]);
    assert_eq!(order.len(), 29);
}

#[test]
fn anchors_match_the_spec_table() {
    let rows = rows();
    let first = |id: &str| {
        let def = &PASSES[pass_index(id).unwrap()];
        let row = &rows[usize::from(def.spans[0].0) - 1];
        (row.1, row.2.clone())
    };
    assert_eq!(first("PO-01"), (0x03837EFF, "SelectPostFxFrameRecordingBank".into()));
    assert_eq!(first("PO-02"), (0x038384AA, "UploadAndBindTransientBufferViewDcb".into()));
    assert_eq!(first("PO-03"), (0x038388E3, "RecordRetailSrAttachmentAndComputePass".into()));
    assert_eq!(first("PO-13"), (0x03842D51, "DispatchNestedTaa2Compute".into()));
    assert_eq!(first("PO-16"), (0x03847EDF, "PreparePostFxFrameConstants".into()));
    assert_eq!(first("PO-20"), (0x0384B53D, "RecordScheduledItemComputeDispatch".into()));
    assert_eq!(first("PO-27"), (0x0385674F, "BuildMenuPostfxConstantsAndBindings".into()));
    assert_eq!(first("PO-28"), (0x038579F8, "BuildRetailRegularContextConstantPayloads".into()));
    // The nine temporal points: origins inside their pass's VA span, blocks
    // at the function tail, origin order ascending.
    let span = |id: &str| {
        let def = &PASSES[pass_index(id).unwrap()];
        let (a, b) = (def.spans[0].0, def.spans.last().unwrap().1);
        let lo = if a > 1 { rows[usize::from(a) - 2].1 } else { 0x03837D00 };
        let hi = if usize::from(b) < rows.len() { rows[usize::from(b)].1 } else { 0x03859A8F };
        (lo, hi)
    };
    assert!(TEMPORAL_POINTS.windows(2).all(|w| w[0].0 < w[1].0));
    for (origin, block, owner) in TEMPORAL_POINTS {
        let (lo, hi) = span(owner);
        assert!(origin > lo && origin < hi, "{origin:08X} not in {owner} ({lo:08X}..{hi:08X})");
        assert!((0x03841A99..0x03859A8F).contains(&block));
    }
}

#[test]
fn ordering_with_r350a_gates() {
    for sample in 0..8 {
        let globals = r350a(sample);
        let mut last = 0u16;
        let mut gated = Vec::new();
        for segment in segments() {
            let def = &PASSES[segment.pass];
            assert!(def.first_range() >= last, "{} range {} after {last}", def.id, def.first_range());
            last = *def.ranges.last().unwrap();
            if def.gate(&globals) == Gate::Skip {
                gated.push(def.id);
            }
        }
        // SR attachment (BF0C5F1 == 0 in r350a) is the only pass gated off.
        assert_eq!(gated, ["PO-03"], "sample {sample}");
    }
    let sr_on = with_byte(r350a(7), SR_ATTACHMENT_ENABLE, 1);
    assert_eq!(PASSES[pass_index("PO-03").unwrap()].gate(&sr_on), Gate::Run);
    assert_eq!(entry::gate_vector(&r350a(0)).iter().filter(|run| !**run).count(), 1);
}

#[test]
fn native_passes_export_one_pass_per_id() {
    let passes = super::native_passes();
    assert_eq!(passes.len(), 28);
    let ids: Vec<&str> = passes.iter().map(|p| p.id().0).collect();
    let mut sorted = ids.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), 28);
    assert_eq!(ids[0], "PO-01");
    assert_eq!(ids[27], "PO-28");
    assert_eq!(passes[19].range(), 165);
    assert_eq!(passes[26].range(), 174);
    let output: Vec<&str> =
        PASSES.iter().filter(|def| def.missing == Missing::RefuseOutput).map(|def| def.id).collect();
    assert_eq!(output, ["PO-16", "PO-20", "PO-25", "PO-27"]);
}

/// Title cells + the two stock CPU calls.
#[derive(Default)]
struct FakeTitle {
    cells: BTreeMap<u32, u32>,
    query_results: Vec<u32>,
    queries: u32,
    flag_stores: u32,
    trinity_inits: u32,
    has_trinity: bool,
    guard: bool,
}

impl FakeTitle {
    fn set(mut self, va: u32, value: u32) -> Self {
        self.cells.insert(va, value);
        self
    }
}

impl TemporalTitle for FakeTitle {
    fn byte(&self, va: u32) -> u8 {
        self.cells.get(&va).copied().unwrap_or(0) as u8
    }
    fn dword(&self, va: u32) -> u32 {
        self.cells.get(&va).copied().unwrap_or(0)
    }
    fn write_dword(&mut self, va: u32, value: u32) {
        if va == CELL_CAPABILITY_FLAGS {
            self.flag_stores += 1;
        }
        self.cells.insert(va, value);
    }
    fn query_capability_flags(&mut self) -> u32 {
        let value = self.query_results.get(self.queries as usize).copied().unwrap_or(0);
        self.queries += 1;
        value
    }
    fn ensure_has_trinity_mode(&mut self) {
        if !self.guard {
            self.guard = true;
            self.trinity_inits += 1;
            self.cells.insert(CELL_HAS_TRINITY, u32::from(self.has_trinity));
        }
    }
}

#[test]
fn capability_flags_written_as_the_stock_copy() {
    // Empty cache, PSML usable (0x10) + TAA2 (0x20), trinity: one store, mode 5 -> 6.
    let mut t = FakeTitle { query_results: vec![0x30], has_trinity: true, ..Default::default() };
    let s = temporal::evaluate(&mut t);
    assert_eq!((s.title_mode, s.native_mode, s.flag_stores, s.from_override), (MODE_PSML, MODE_TAA2U, 1, false));
    assert!(s.forced());
    assert_eq!(t.dword(CELL_CAPABILITY_FLAGS), 0x30);
    assert_eq!(t.byte(CELL_HAS_TRINITY), 1);
    // Cached: no query, no store, guard initialised once.
    let s = temporal::evaluate(&mut t);
    assert_eq!((s.flag_stores, t.queries, t.trinity_inits), (0, 1, 1));

    // First query 0, override byte clear: re-query and store twice.
    let mut t = FakeTitle { query_results: vec![0, 0x20], ..Default::default() };
    let s = temporal::evaluate(&mut t);
    assert_eq!((s.flag_stores, t.queries, t.dword(CELL_CAPABILITY_FLAGS)), (2, 2, 0x20));
    assert_eq!(s.title_mode, MODE_TAA2U);
    assert!(!s.forced());

    // Override disabled by E3BDD41 but B3D2128 set: a zero query is stored once.
    let mut t = FakeTitle::default().set(CELL_OVERRIDE_DISABLE, 1).set(CELL_OVERRIDE_ENABLE, 1);
    let s = temporal::evaluate(&mut t);
    assert_eq!((s.flag_stores, t.queries), (1, 1));

    // No trinity: TAA2U even with the PSML bit.
    let mut t = FakeTitle { query_results: vec![0x30], has_trinity: false, ..Default::default() };
    assert_eq!(temporal::evaluate(&mut t).title_mode, MODE_TAA2U);
}

#[test]
fn settings_override_is_read_not_written_and_psml_is_forced() {
    for (mode, native) in [(1, 1), (2, 2), (5, 6), (6, 6)] {
        let mut t = FakeTitle::default().set(CELL_OVERRIDE_ENABLE, 1).set(CELL_SELECTED_MODE, mode);
        let s = temporal::evaluate(&mut t);
        assert_eq!((s.title_mode, s.native_mode, s.flag_stores, s.from_override), (mode, native, 0, true));
        assert_eq!((t.queries, t.trinity_inits), (0, 0));
        assert_eq!(t.dword(CELL_SELECTED_MODE), mode, "SelectedTemporalReconstructionMode is never written");
    }
    assert_eq!(temporal::force_taa2(MODE_PSML), MODE_TAA2U);
    // Observe prediction matches evaluate once the cache is filled.
    let t = FakeTitle::default().set(CELL_CAPABILITY_FLAGS, 0x30).set(CELL_HAS_TRINITY, 1);
    assert_eq!(temporal::predict(|va| t.byte(va), |va| t.dword(va)), Some(MODE_PSML));
    assert_eq!(temporal::predict(|_| 0, |_| 0), None);
}

/// A leased post frame record over a mock selected output (never handed to Vulkan).
pub(super) fn test_record(view: i32) -> FrameRecord {
    Ok(super::job30_tests::mock_frame(view))
}

fn run_chain(
    globals: &EngineGlobals,
    title: &mut FakeTitle,
    lookup: &dyn Fn(usize) -> Option<Arc<dyn PostRecorder>>,
) -> (Result<super::chain::PostRunReport>, u64) {
    run_chain_with(globals, title, &mut test_record(-1), lookup)
}

fn run_chain_with(
    globals: &EngineGlobals,
    title: &mut FakeTitle,
    record: &mut FrameRecord,
    lookup: &dyn Fn(usize) -> Option<Arc<dyn PostRecorder>>,
) -> (Result<super::chain::PostRunReport>, u64) {
    let job = JobRef { fn_va: 0x03837D00, job_type: 0, argument: u64::MAX, flags: 0, serial: 0 };
    let mut ranges = RangeRecorder::<ash::vk::CommandBuffer>::new();
    let result = {
        let mut ctx = JobCtx::new(job, JobKey { seq: 0, job_type: 0 }, globals, &mut ranges);
        // An explicit empty site table: the process-wide one is filled by whichever test first
        // runs `run_scoped` (builtin sites incl. PO-16, AP1), which would make these order-dependent.
        let result = PostChain::run_with_sites(-1, record, &mut ctx, title, lookup, &super::chain::SiteTable::default());
        ctx.end_job();
        result
    };
    (result, ranges.violations())
}

#[test]
fn missing_output_recorders_refuse_before_any_title_write() {
    let mut title = FakeTitle { query_results: vec![0x20], ..Default::default() };
    let (result, _) = run_chain(&r350a(7), &mut title, &|_| None);
    let error = result.unwrap_err();
    let refusal = error.downcast_ref::<OutputRefusal>().expect("named refusal");
    assert_eq!(refusal.pass, "PO-16");
    assert!(refusal.why.contains("[PO-16 PO-20 PO-25 PO-27]"), "{}", refusal.why);
    assert_eq!((title.queries, title.flag_stores, title.trinity_inits), (0, 0, 0));
}

struct Count(AtomicU32);
impl PostRecorder for Count {
    fn record(&self, ctx: &mut JobCtx<'_>, frame: &mut PostFrame, first: u16, last: u16) -> Result<()> {
        assert!(first <= last);
        assert_eq!(frame.view, -1);
        // Every output pass (PO-16/20/25/27) follows PO-12's first temporal point.
        assert!(frame.temporal.is_some());
        assert!(ctx.current_range().is_some());
        self.0.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }
}

#[test]
fn chain_runs_in_code_order_with_the_18_store_worst_case() {
    let recorder = Arc::new(Count(AtomicU32::new(0)));
    let output: Vec<usize> = ["PO-16", "PO-20", "PO-25", "PO-27"].iter().map(|id| pass_index(id).unwrap()).collect();
    let lookup = |index: usize| output.contains(&index).then(|| recorder.clone() as Arc<dyn PostRecorder>);
    // Capability query keeps returning 0 with the override byte clear: every
    // one of the nine copies stores twice, the 18 stores of the stock body.
    let mut title = FakeTitle { has_trinity: true, ..Default::default() };
    let (result, violations) = run_chain(&r350a(7), &mut title, &lookup);
    let report = result.unwrap();
    assert_eq!(violations, 0);
    assert_eq!(title.flag_stores, 18);
    assert_eq!(title.queries, 18);
    assert_eq!(title.trinity_inits, 1);
    assert_eq!(report.temporal.len(), 9);
    assert!(report.temporal.iter().all(|s| s.native_mode == MODE_TAA2U));
    assert_eq!(report.gated_off, ["PO-03"]);
    assert_eq!(report.recorded, ["PO-16", "PO-20", "PO-25", "PO-27"]);
    assert_eq!(recorder.0.load(Ordering::Relaxed), 4);
    assert_eq!(report.ran.len(), 28, "29 segments minus the gated PO-03");
    assert!(report.ranges.windows(2).all(|w| w[0] < w[1]), "{:?}", report.ranges);
    assert_eq!(report.ranges.first(), Some(&137));
    assert_eq!(report.ranges.last(), Some(&174));

    // A warm cache with PSML usable on trinity: no stores, every selection forced to TAA2U.
    let mut title = FakeTitle { has_trinity: true, guard: true, ..Default::default() }
        .set(CELL_CAPABILITY_FLAGS, 0x30)
        .set(CELL_HAS_TRINITY, 1);
    let (result, _) = run_chain(&r350a(7), &mut title, &lookup);
    let report = result.unwrap();
    assert_eq!((title.flag_stores, title.queries), (0, 0));
    assert!(report.temporal.iter().all(|s| s.title_mode == MODE_PSML && s.native_mode == MODE_TAA2U));
}

#[test]
fn entry_claims_the_regular_main_view_and_the_job30_and_job15_calls() {
    assert_eq!(entry::parse_mode(None), entry::MODE_STOCK);
    assert_eq!(entry::parse_mode(Some("0")), entry::MODE_STOCK);
    assert_eq!(entry::parse_mode(Some(" 1 ")), entry::MODE_NATIVE);
    assert_eq!(entry::parse_mode(Some("observe")), entry::MODE_OBSERVE);
    assert!(entry::claims(-1, CALLER_REGULAR));
    assert!(!entry::claims(0, CALLER_REGULAR));
    // Job 15 (011F5D7D, AN): claimed by its view argument, like job 30.
    assert!(entry::claims(-1, CALLER_SECONDARY));
    assert!(entry::claims(0, CALLER_SECONDARY));
    assert!(!entry::claims(-1, 0x0113_D6E0), "an unknown return address is not claimed");
    // Job 30 (02DA50E9): claimed by its view argument, whatever *(u32*)(phase+8) holds.
    assert!(entry::claims(1, CALLER_UI_COMPOSITE));
    assert!(entry::claims(0, CALLER_UI_COMPOSITE));
    assert!(entry::claims(-1, CALLER_UI_COMPOSITE));
    assert!(entry::claims(3, CALLER_SECONDARY));
    // Terminal write and refusal-omission rule: the two world-frame jobs only.
    assert!(entry::world_frame_job(CALLER_UI_COMPOSITE));
    assert!(entry::world_frame_job(CALLER_SECONDARY));
    assert!(!entry::world_frame_job(CALLER_REGULAR));
    assert!(!entry::world_frame_job(0));
    // Default (stock) mode never touches the image.
    let status = unsafe { entry::skylinevice_native_post_frame(std::ptr::null(), -1, 0) };
    assert_eq!(status, 0);
}

#[test]
fn every_post_pass_declares_a_domain_and_compute_only_spans_are_compute() {
    use sv_frame::recording_scope::Domain;
    for def in PASSES.iter() {
        assert!(super::chain::po_domain(def.id).is_some(), "{} has no declared domain", def.id);
    }
    assert_eq!(super::chain::po_domain("PO-02"), Some(Domain::Compute));
    assert_eq!(super::chain::po_domain("PO-05"), Some(Domain::Compute));
    assert_eq!(super::chain::po_domain("PO-07"), Some(Domain::Graphics));
    assert_eq!(super::chain::po_domain("PO-13"), Some(Domain::Unspecified), "mixed: TAA2 compute + TAA draws");
    assert_eq!(super::chain::po_domain("PO-99"), None);
    let passes = super::chain::passes();
    assert_eq!(passes[1].domain(), Domain::Compute);
}
/// Records the scope a segment sees (t_47b44aa2 finding 5).
struct ScopeSeen(std::sync::Mutex<Vec<(&'static str, sv_frame::recording_scope::RecordingScope)>>, &'static str);
impl PostRecorder for ScopeSeen {
    fn record(&self, _ctx: &mut JobCtx<'_>, _frame: &mut PostFrame, _first: u16, _last: u16) -> Result<()> {
        let seen = sv_frame::recording_scope::current_native_recording().expect("segment records inside a scope");
        self.0.lock().unwrap().push((self.1, seen));
        Ok(())
    }
}

#[test]
fn post_segments_record_in_their_pass_scope_with_its_po_domain() {
    use sv_frame::recording_scope::{self as scope, BindOwner, Domain, Producer};
    std::thread::spawn(|| {
        // Compute (PO-02), graphics (PO-07) and the mixed output passes.
        let ids = ["PO-02", "PO-07", "PO-16", "PO-20", "PO-25", "PO-27"];
        let recorders: Vec<Arc<ScopeSeen>> = ids.iter().map(|id| Arc::new(ScopeSeen(Default::default(), id))).collect();
        let lookup = |index: usize| {
            ids.iter().position(|id| pass_index(id) == Some(index)).map(|k| recorders[k].clone() as Arc<dyn PostRecorder>)
        };
        let mut title = FakeTitle { has_trinity: true, ..Default::default() };
        let job = JobRef { fn_va: 0x03837D00, job_type: 0, argument: u64::MAX, flags: 0, serial: 0 };
        let mut ranges = RangeRecorder::<ash::vk::CommandBuffer>::new();
        let globals = r350a(7);
        assert!(scope::current_native_recording().is_none());
        let result = {
            let mut ctx = JobCtx::new(job, JobKey { seq: 0, job_type: 0 }, &globals, &mut ranges);
            let result = PostChain::run_scoped(0x4000_0000, -1, &mut test_record(-1), &mut ctx, &mut title, &lookup);
            ctx.end_job();
            result
        };
        assert_eq!(result.unwrap().recorded, ids);
        assert!(scope::current_native_recording().is_none(), "the chain scope closed");
        let mut owner = None;
        for recorder in &recorders {
            let seen = recorder.0.lock().unwrap();
            assert_eq!(seen.len(), 1);
            let (id, s) = seen[0];
            assert_eq!(Some(s.domain), super::chain::po_domain(id), "{id}");
            assert_eq!(s.producer, Producer::Pass(id));
            assert_eq!((s.image, s.bind_owner), (0x4000_0000, BindOwner::ActiveFrame));
            // Children of one chain owner scope.
            assert_eq!(*owner.get_or_insert(s.owner_generation), s.owner_generation);
        }
        assert_eq!(recorders[0].0.lock().unwrap()[0].1.domain, Domain::Compute);
        assert_eq!(recorders[1].0.lock().unwrap()[0].1.domain, Domain::Graphics);
        assert_eq!(super::chain::POST_CHAIN_DOMAIN, Domain::Unspecified);
    })
    .join()
    .unwrap();
}

#[test]
fn without_a_leased_frame_record_recorders_are_masked_and_output_passes_refuse() {
    let recorder = Arc::new(Count(AtomicU32::new(0)));
    let lookup = |_: usize| Some(recorder.clone() as Arc<dyn PostRecorder>);
    let mut title = FakeTitle { query_results: vec![0x20], ..Default::default() };
    let mut record: FrameRecord = Err("no primary lease yet".into());
    let (result, _) = run_chain_with(&r350a(7), &mut title, &mut record, &lookup);
    let error = result.unwrap_err();
    let refusal = error.downcast_ref::<OutputRefusal>().expect("named refusal");
    assert!(refusal.why.contains("[PO-16 PO-20 PO-25 PO-27]"), "{}", refusal.why);
    assert_eq!(recorder.0.load(Ordering::Relaxed), 0, "no recorder runs without its leases");
    assert_eq!((title.queries, title.flag_stores, title.trinity_inits), (0, 0, 0));
}

#[test]
fn a_frame_record_of_another_view_is_refused() {
    let mut title = FakeTitle::default();
    let (result, _) = run_chain_with(&r350a(7), &mut title, &mut test_record(4), &|_| None);
    assert!(format!("{:#}", result.unwrap_err()).contains("view 4"));
}

// ---------------------------------------------------------------- AB3 section 9 site recorders

/// Records `(seq, scope producer)` of every row it is called for.
struct RowLog(std::sync::Mutex<Vec<(u16, Option<sv_frame::recording_scope::Producer>)>>);
impl super::chain::SiteRecorder for RowLog {
    fn record_site(&self, ctx: &mut JobCtx<'_>, frame: &mut PostFrame, seq: u16) -> Result<bool> {
        assert_eq!(frame.view, -1);
        assert!(ctx.current_range().is_some());
        let producer = sv_frame::recording_scope::current_native_recording().map(|s| s.producer);
        self.0.lock().unwrap().push((seq, producer));
        Ok(true)
    }
}

fn row_log() -> Arc<RowLog> {
    Arc::new(RowLog(Default::default()))
}

fn run_chain_sites(
    globals: &EngineGlobals,
    title: &mut FakeTitle,
    record: &mut FrameRecord,
    lookup: &dyn Fn(usize) -> Option<Arc<dyn PostRecorder>>,
    sites: &super::chain::SiteTable,
) -> Result<super::chain::PostRunReport> {
    let job = JobRef { fn_va: 0x03837D00, job_type: 0, argument: u64::MAX, flags: 0, serial: 0 };
    let mut ranges = RangeRecorder::<ash::vk::CommandBuffer>::new();
    let mut ctx = JobCtx::new(job, JobKey { seq: 0, job_type: 0 }, globals, &mut ranges);
    let result = PostChain::run_with_sites(-1, record, &mut ctx, title, lookup, sites);
    ctx.end_job();
    result
}

#[test]
fn site_registration_is_exclusive_per_row_and_per_po() {
    let mut sites = super::chain::SiteTable::default();
    let rows = row_log();
    sites.register("PO-20", &[116, 122], rows.clone(), false).unwrap();
    // First registrant per row wins; a second owner of 116 bails, a disjoint row is fine.
    assert!(sites.register("PO-20", &[116], rows.clone(), false).is_err());
    sites.register("PO-20", &[118, 119, 121], rows.clone(), false).unwrap();
    // Rows outside the PO's spans, duplicate rows in one call, an empty list, an unknown PO.
    assert!(sites.register("PO-20", &[123], rows.clone(), false).is_err());
    assert!(sites.register("PO-22", &[142, 142], rows.clone(), false).is_err());
    assert!(sites.register("PO-22", &[], rows.clone(), false).is_err());
    assert!(sites.register("PO-99", &[1], rows.clone(), false).is_err());
    // A PO with a whole-PO recorder cannot take sites.
    assert!(sites.register("PO-25", &[177], rows.clone(), true).is_err());
    let po20 = &PASSES[pass_index("PO-20").unwrap()];
    assert!(sites.any(po20) && !sites.owns_all(po20));
    sites.register("PO-20", &[113, 114, 115, 117, 120], rows, false).unwrap();
    assert!(sites.owns_all(po20));
}

#[test]
fn a_partially_sited_output_pass_still_refuses_before_any_title_write() {
    let whole = Arc::new(Count(AtomicU32::new(0)));
    let others: Vec<usize> = ["PO-16", "PO-25", "PO-27"].iter().map(|id| pass_index(id).unwrap()).collect();
    let lookup = |index: usize| others.contains(&index).then(|| whole.clone() as Arc<dyn PostRecorder>);
    let rows = row_log();
    let mut sites = super::chain::SiteTable::default();
    sites.register("PO-20", &[116, 118, 119, 121, 122], rows.clone(), false).unwrap();
    let mut title = FakeTitle { query_results: vec![0x20], ..Default::default() };
    let error = run_chain_sites(&r350a(7), &mut title, &mut test_record(-1), &lookup, &sites).unwrap_err();
    let refusal = error.downcast_ref::<OutputRefusal>().expect("named refusal");
    assert_eq!(refusal.pass, "PO-20");
    assert!(refusal.why.contains("[PO-20]"), "{}", refusal.why);
    assert!(rows.0.lock().unwrap().is_empty());
    assert_eq!((title.queries, title.flag_stores, title.trinity_inits), (0, 0, 0));
}

#[test]
fn sites_record_their_rows_in_order_inside_the_po_scope() {
    std::thread::spawn(|| {
        use sv_frame::recording_scope::Producer;
        let whole = Arc::new(Count(AtomicU32::new(0)));
        let others: Vec<usize> = ["PO-16", "PO-25", "PO-27"].iter().map(|id| pass_index(id).unwrap()).collect();
        let lookup = |index: usize| others.contains(&index).then(|| whole.clone() as Arc<dyn PostRecorder>);
        let (po20, po22) = (row_log(), row_log());
        let mut sites = super::chain::SiteTable::default();
        // PO-20 (RefuseOutput) fully owned by two recorders; PO-22 (Skip) owns only row 142.
        sites.register("PO-20", &[116, 118, 119, 121, 122], po20.clone(), false).unwrap();
        sites.register("PO-20", &[113, 114, 115, 117, 120], po20.clone(), false).unwrap();
        sites.register("PO-22", &[142], po22.clone(), false).unwrap();
        let mut title = FakeTitle { has_trinity: true, ..Default::default() };
        let job = JobRef { fn_va: 0x03837D00, job_type: 0, argument: u64::MAX, flags: 0, serial: 0 };
        let mut ranges = RangeRecorder::<ash::vk::CommandBuffer>::new();
        let globals = r350a(7);
        let report = {
            let mut ctx = JobCtx::new(job, JobKey { seq: 0, job_type: 0 }, &globals, &mut ranges);
            let request = sv_frame::recording_scope::ScopeRequest {
                image: 0x4000_0000,
                frame: None,
                domain: super::chain::POST_CHAIN_DOMAIN,
                bind_owner: sv_frame::recording_scope::BindOwner::ActiveFrame,
                producer: Producer::Region(super::entry::RENDER_FRAME_WITH_TEMPORAL_RECONSTRUCTION),
            };
            let mut record = test_record(-1);
            let result = sv_frame::recording_scope::with_native_recording(request, || {
                PostChain::run_with_sites(-1, &mut record, &mut ctx, &mut title, &lookup, &sites)
            });
            ctx.end_job();
            result.unwrap()
        };
        assert_eq!(report.recorded, ["PO-16", "PO-20", "PO-22", "PO-25", "PO-27"]);
        let seen = po20.0.lock().unwrap();
        assert_eq!(seen.iter().map(|r| r.0).collect::<Vec<_>>(), (113..=122).collect::<Vec<u16>>());
        assert!(seen.iter().all(|r| r.1 == Some(Producer::Pass("PO-20"))));
        assert_eq!(*po22.0.lock().unwrap(), [(142, Some(Producer::Pass("PO-22")))]);
    })
    .join()
    .unwrap();
}

#[test]
fn without_a_leased_frame_record_sites_are_masked() {
    let rows = row_log();
    let mut sites = super::chain::SiteTable::default();
    sites.register("PO-22", &[142], rows.clone(), false).unwrap();
    let mut title = FakeTitle::default();
    let mut record: FrameRecord = Err("no primary lease yet".into());
    // The output passes refuse (no recorder, no site); the PO-22 site never runs.
    assert!(run_chain_sites(&r350a(7), &mut title, &mut record, &|_| None, &sites).is_err());
    assert!(rows.0.lock().unwrap().is_empty());
}

// ---------------------------------------------------------------- AD2 blur row sites

#[test]
fn blur_sites_register_their_rows_once_and_exclusively() {
    use super::rec_blur::REGISTERED_SITES;
    let mut sites = super::chain::SiteTable::default();
    for site in REGISTERED_SITES {
        sites.register(site.po(), site.seqs(), row_log(), false).unwrap();
    }
    // First registrant per row wins: a second blur owner of row 101 or 212 bails.
    assert!(sites.register("PO-18", &[101], row_log(), false).is_err());
    assert!(sites.register("PO-28", &[212], row_log(), false).is_err());
    // PO-24 is not registered (the sight owner W8 calls those rows from its own recorder).
    for seq in [101, 212, 214] {
        assert!(sites.get(seq).is_some(), "row {seq}");
    }
    for seq in 160..=163 {
        assert!(sites.get(seq).is_none(), "PO-24 row {seq}");
    }
    // Both blur POs are Skip passes with other rows unowned.
    for po in ["PO-18", "PO-28"] {
        let def = &PASSES[pass_index(po).unwrap()];
        assert!(sites.any(def) && !sites.owns_all(def), "{po}");
    }
    // A whole-PO recorder excludes the blur rows.
    assert!(super::chain::SiteTable::default().register("PO-18", &[101], row_log(), true).is_err());
}

#[test]
fn blur_rows_record_inside_their_skip_pos_and_the_output_pos_stay_whole() {
    use super::rec_blur::REGISTERED_SITES;
    let output: Vec<usize> = ["PO-16", "PO-20", "PO-25", "PO-27"].iter().map(|id| pass_index(id).unwrap()).collect();
    let whole = Arc::new(Count(AtomicU32::new(0)));
    let lookup = |index: usize| output.contains(&index).then(|| whole.clone() as Arc<dyn PostRecorder>);
    let rows = row_log();
    let mut sites = super::chain::SiteTable::default();
    for site in REGISTERED_SITES {
        sites.register(site.po(), site.seqs(), rows.clone(), false).unwrap();
    }
    let mut title = FakeTitle { has_trinity: true, ..Default::default() };
    let report = run_chain_sites(&r350a(7), &mut title, &mut test_record(-1), &lookup, &sites).unwrap();
    assert_eq!(rows.0.lock().unwrap().iter().map(|r| r.0).collect::<Vec<_>>(), [101, 212, 214]);
    assert_eq!(report.recorded, ["PO-16", "PO-18", "PO-20", "PO-25", "PO-27", "PO-28"]);
}

#[test]
fn blur_sites_po28_draws_nothing_po24_and_po18_refuse_by_name() {
    use super::rec_blur::{BlurSite, blur_ops};
    let globals = r350a(7);
    let job = JobRef { fn_va: 0x03837D00, job_type: 0, argument: u64::MAX, flags: 0, serial: 0 };
    let mut ranges = RangeRecorder::<ash::vk::CommandBuffer>::new();
    let mut ctx = JobCtx::new(job, JobKey { seq: 0, job_type: 0 }, &globals, &mut ranges);
    let mut frame = super::job30_tests::mock_frame(-1);
    blur_ops().record_site(BlurSite::Po28Seq212, &mut ctx, &mut frame, 212).unwrap();
    blur_ops().record_site(BlurSite::Po28Seq214, &mut ctx, &mut frame, 214).unwrap();
    let po24 = format!("{:#}", blur_ops().record_site(BlurSite::Po24Seq161, &mut ctx, &mut frame, 161).unwrap_err());
    assert!(po24.contains("B-BLUR-WAVE") && po24.contains("config 11"), "{po24}");
    // No native publication of the luminance pair, tap bank, camera row or raster owner in a
    // GPU-free test: every missing input is named in one refusal.
    let po18 = format!("{:#}", blur_ops().record_site(BlurSite::Po18Seq101, &mut ctx, &mut frame, 101).unwrap_err());
    for name in ["0B3CF8E8", "0B3CF8F0", "tap-weight", "camera row", "raster owner"] {
        assert!(po18.contains(name), "{name}: {po18}");
    }
    assert!(frame.state.committed_events.is_empty());
    ctx.end_job();
}
