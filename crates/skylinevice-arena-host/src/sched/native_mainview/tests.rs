//! GPU-free tests of the wave 2-B1 main-view owner: pass-list order and gates (r350a values),
//! the plan (T0 rows, group anchors), the registry, and the S2b camera blocks.

use std::ptr::NonNull;
use std::sync::Arc;

use anyhow::Result;
use ash::vk;
use sv_frame::frame_graph::{EngineGlobals, Gate, JobCtx, NativePass, PassId, RangeId};
use sv_prim::bind_tables::ring::{RingMemory, RingPage};
use sv_prim::bind_tables::{BindTables, Bound, FrameRing, RingLimits, SlotClass};

use super::camera::{self, CameraIds, CameraPublisher, CameraSnapshot, KBlock};
use super::gates::{Jump, RowCompare, RowGate, Test, Width, check_gate_cells, eval_row};
use super::passlist::{HORIZON_PRELUDE_AFTER, HORIZON_PRELUDE_SEQS, MV_GROUPS, MV_ROWS, Placement, R350A, mv_row};
use super::plan::{Step, T0Op, anchor_seq, plan};
use super::registry::{PassRegistry, Source, id_ranges};

fn r350a(sample: usize) -> EngineGlobals {
    EngineGlobals::sample(|va| R350A.iter().find(|(cell, _)| *cell == va).map_or(0, |(_, v)| v[sample]))
}

#[test]
fn stock_mainview_queue_record_routes_to_the_existing_owner() {
    use sv_frame::frame_graph::{JobRecord, JobRef, JobRegistry, Route, gates::PE_BIAS};

    let image = 0x8_ffff_0000usize;
    let record = JobRecord {
        function: (image + PE_BIAS + 0x0369_E580) as u64,
        job_type: 1,
        argument: 0x1000,
        ..Default::default()
    };
    let job = JobRef::from_record(&record, image).unwrap();
    let mut registry = JobRegistry::new();
    super::install(&mut registry).unwrap();
    let Route::Owned(queued) = registry.route(job.fn_va) else {
        panic!("queued MainView entry {:08X} was not owned", job.fn_va);
    };
    let Route::Owned(body) = registry.route(0x0369_E590) else {
        panic!("MainView body was not owned");
    };
    assert!(Arc::ptr_eq(&queued, &body));
    assert!(matches!(registry.route(job.fn_va + 1), Route::Unowned));
}

// ------------------------------------------------------------------ pass list

#[test]
fn passlist_rows_are_the_s5_table_in_execution_order() {
    assert_eq!(MV_ROWS.len(), 323);
    // Execution order = S5 seq order, except the MV-15 horizon prelude (seq 276-283), which stock
    // reaches from 036B7B66 between seq 251 and 252 (K1).
    let mut expected: Vec<u16> = (1..=323).filter(|s| !HORIZON_PRELUDE_SEQS.contains(s)).collect();
    let at = expected.iter().position(|&s| s == HORIZON_PRELUDE_AFTER).unwrap() + 1;
    expected.splice(at..at, HORIZON_PRELUDE_SEQS);
    assert_eq!(MV_ROWS.iter().map(|r| r.seq).collect::<Vec<_>>(), expected);
    for (index, row) in MV_ROWS.iter().enumerate() {
        assert_eq!(mv_row(row.seq).first_call_va, row.first_call_va);
        if index > 0 && !HORIZON_PRELUDE_SEQS.contains(&row.seq) && !HORIZON_PRELUDE_SEQS.contains(&MV_ROWS[index - 1].seq) {
            assert!(row.first_call_va > MV_ROWS[index - 1].first_call_va, "row {} not after its predecessor", row.seq);
        }
        let group = row.range.map(|r| MV_GROUPS.iter().find(|(g, _)| *g == r).expect("range has a group").1);
        assert_eq!(row.pass, group.unwrap_or(PassId("MV-01")), "row {}", row.seq);
    }
    // The prelude rows run in range 81 under MV-15, each behind the three-cell gate.
    for seq in HORIZON_PRELUDE_SEQS {
        let row = mv_row(seq);
        assert_eq!((row.range, row.pass), (Some(81), PassId("MV-15")), "row {seq}");
        let cells: Vec<u32> = row.gate.iter().take(3).map(|c| c.cell).collect();
        assert_eq!(cells, [0x0BF0_BFC0, 0x0B42_3420, 0x0B42_3424], "row {seq}");
    }
    assert_eq!(mv_row(280).gate.len(), 4);
    assert_eq!(mv_row(281).gate.len(), 5);
    assert_eq!((MV_ROWS[0].callee, MV_ROWS[0].range), ("BeginRenderPhaseJob", None));
    assert_eq!(MV_ROWS[314].callee, "EndRenderPhaseJob");
    // Out-of-line blocks after the main-line `ret` at 036BF102; 321 is the weak-hook copy of 289.
    let off: Vec<u16> = MV_ROWS.iter().filter(|r| r.placement != Placement::MainLine).map(|r| r.seq).collect();
    assert_eq!(off, [316, 317, 318, 319, 320, 321, 322, 323]);
    assert_eq!(MV_ROWS[320].placement, Placement::HookOnly);
    check_gate_cells(&MV_ROWS).unwrap();
}

#[test]
fn main_line_ranges_ascend_except_the_79_80_reentry() {
    let mut decreases = Vec::new();
    let mut previous = 0;
    for row in MV_ROWS.iter().filter(|r| r.placement == Placement::MainLine) {
        if let Some(range) = row.range {
            if range < previous {
                decreases.push((row.seq, range, previous));
            }
            previous = range;
        }
    }
    // Rows 222-225 alternate 79/80 (sub_91B310 / sub_651D300).
    assert_eq!(decreases, [(224, 79, 80)]);
}

#[test]
fn row_compare_semantics() {
    let mut g = EngineGlobals::default();
    let cell = 0x0B3F_2F53; // IndirectProbeComputeEnabled
    let slot = EngineGlobals::slot(cell).unwrap();
    let skip_if_zero = RowCompare { cell, test: Test::Cmp, width: Width::Byte, imm: 0, jump: Jump::Je };
    let skip_unless_one = RowCompare { cell, test: Test::Cmp, width: Width::Byte, imm: 1, jump: Jump::Jne };
    assert!(skip_if_zero.skips(&g).unwrap());
    assert!(skip_unless_one.skips(&g).unwrap());
    g.cells[slot] = 0x0101; // byte compare reads the low byte only
    assert!(!skip_if_zero.skips(&g).unwrap());
    assert!(!skip_unless_one.skips(&g).unwrap());
    let bit = RowCompare { cell: 0x0BF6_DD21, test: Test::Test, width: Width::Byte, imm: 0xFFFF_FF80, jump: Jump::Jne };
    assert!(!bit.skips(&EngineGlobals::default()).unwrap());
}

#[test]
fn gate_eval_with_r350a_values() {
    let skipped = |sample| -> Vec<u16> {
        let g = r350a(sample);
        MV_ROWS.iter().filter(|r| matches!(eval_row(r, &g).unwrap(), RowGate::Skip { .. })).map(|r| r.seq).collect()
    };
    // Loading (sample 0) and world (sample 7), golden from the derived branch gates.
    // r350a: B423424 == 0 (and B423420 unsampled, 0) in every sample, so the re-homed horizon
    // prelude rows 276-283 are skipped where stock runs them, between 251 and 252.
    assert_eq!(skipped(0), [57, 65, 76, 98, 167, 171, 172, 173, 176, 177, 196, 211, 276, 277, 278, 279, 280, 281, 282, 283, 264, 304]);
    assert_eq!(skipped(7), [57, 65, 98, 167, 171, 172, 173, 176, 177, 196, 211, 276, 277, 278, 279, 280, 281, 282, 283, 304]);
    let world = r350a(7);
    // Probes off in every sample: the probe-enabled dispatches (172, 176, 177) are skipped and the
    // probe-disabled chain (167 `cmp [B3F2F53],0; je`) too, since it runs only when enabled.
    assert_eq!(eval_row(&MV_ROWS[171], &world).unwrap(), RowGate::Skip { cell: 0x0B3F_2F53 });
    // SR master 0x10101 (byte 1) after world init, runtime enable 0: row 211 skipped on B3F3E90.
    assert_eq!(eval_row(&MV_ROWS[210], &world).unwrap(), RowGate::Skip { cell: 0x0B3F_3E90 });
    // B3EFE60 becomes 1 after world init: row 76 runs in the world, not while loading.
    assert_eq!(eval_row(&MV_ROWS[75], &world).unwrap(), RowGate::Run);
    // Every T0 row on the main line is ungated (weak hooks are not gates).
    for row in MV_ROWS.iter().filter(|r| super::plan::t0_op(r).is_some()) {
        assert!(row.gate.is_empty(), "T0 row {} has a branch gate", row.seq);
    }
    assert_eq!(eval_row(&MV_ROWS[320], &world).unwrap(), RowGate::NotMainLine);
    // Horizon prelude gate (036B7B3C..036B7B66): the first deciding compare in stock order.
    let mut lit = world;
    let mut set = |va: u32, v: u32| lit.cells[EngineGlobals::slot(va).unwrap()] = v;
    set(0x0B42_3420, 9);
    set(0x0B42_3424, 64);
    set(0x0B42_3498, 0x1000);
    set(0x0B42_34A0, 0x2000);
    for seq in HORIZON_PRELUDE_SEQS {
        assert_eq!(eval_row(mv_row(seq), &lit).unwrap(), RowGate::Run, "row {seq}");
    }
    let mut disabled = lit;
    disabled.cells[EngineGlobals::slot(0x0BF0_BFC0).unwrap()] = 1;
    assert_eq!(eval_row(mv_row(276), &disabled).unwrap(), RowGate::Skip { cell: 0x0BF0_BFC0 });
    let mut no_lights = lit;
    no_lights.cells[EngineGlobals::slot(0x0B42_3420).unwrap()] = 0;
    assert_eq!(eval_row(mv_row(283), &no_lights).unwrap(), RowGate::Skip { cell: 0x0B42_3420 });
    let mut no_args = lit;
    no_args.cells[EngineGlobals::slot(0x0B42_3498).unwrap()] = 0;
    assert_eq!(eval_row(mv_row(280), &no_args).unwrap(), RowGate::Skip { cell: 0x0B42_3498 });
    assert_eq!(eval_row(mv_row(281), &no_args).unwrap(), RowGate::Run);
    assert_eq!(RowGate::Run.gate(), Gate::Run);
}

// ------------------------------------------------------------------ plan

fn t0_seqs(steps: &[Step]) -> Vec<(u16, T0Op)> {
    steps.iter().filter_map(|s| if let Step::T0 { seq, op } = s { Some((*seq, *op)) } else { None }).collect()
}

#[test]
fn plan_orders_t0_rows_and_ranges() {
    let steps = plan(&r350a(7), &|_| false).unwrap();
    assert_eq!(steps[0], Step::SelectRange(62));
    assert_eq!(
        t0_seqs(&steps),
        [
            (3, T0Op::DefaultStatePhaseCamera),
            (10, T0Op::TargetSubpasses),
            (19, T0Op::ActivateViewport),
            (30, T0Op::CascadeRoute),
            (32, T0Op::DefaultStateCascadeCamera),
            (33, T0Op::ResetDefaults),
            (35, T0Op::RestoreSavedCamera),
            (69, T0Op::DefaultStateStackCamera),
            (250, T0Op::ViewportCameraConstants),
            (258, T0Op::ViewportCameraConstants),
            (260, T0Op::UpdateKUnresolved),
            (274, T0Op::ViewportCameraConstants),
            (289, T0Op::UpdateKPlaneFromScene),
            (290, T0Op::UpdateKEnable),
            (298, T0Op::UpdateKDisable),
            (305, T0Op::DefaultStateStackCamera),
        ]
    );
    let ranges: Vec<RangeId> = steps.iter().filter_map(|s| if let Step::SelectRange(r) = s { Some(*r) } else { None }).collect();
    assert_eq!(ranges, [62, 63, 64, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 78, 79, 80, 79, 80, 81, 82, 83]);
    // Every row appears once: T0, unowned, gated or not-main-line (no groups registered).
    let covered = steps.iter().filter(|s| !matches!(s, Step::SelectRange(_))).count();
    assert_eq!(covered + 2, 323, "Begin and End are the prologue/epilogue");
    assert!(!steps.iter().any(|s| matches!(s, Step::Group { .. })));
}

#[test]
fn plan_places_group_passes_at_their_anchor() {
    assert_eq!(anchor_seq(PassId("MV-07")), Some(34));
    assert_eq!(anchor_seq(PassId("MV-06")), Some(20));
    assert_eq!(anchor_seq(PassId("MV-08")), Some(36));
    assert_eq!(anchor_seq(PassId("MV-03")), Some(10));
    let steps = plan(&r350a(7), &|id| id == PassId("MV-07") || id == PassId("MV-08")).unwrap();
    let position = |want: Step| steps.iter().position(|s| *s == want).unwrap();
    let group7 = position(Step::Group { id: PassId("MV-07"), seq: 34 });
    assert!(position(Step::T0 { seq: 33, op: T0Op::ResetDefaults }) < group7);
    assert!(group7 < position(Step::T0 { seq: 35, op: T0Op::RestoreSavedCamera }));
    let group8 = position(Step::Group { id: PassId("MV-08"), seq: 36 });
    assert!(group8 < position(Step::T0 { seq: 69, op: T0Op::DefaultStateStackCamera }));
    // Rows of a registered group are covered by its passes, not logged unowned.
    assert!(!steps.iter().any(|s| matches!(s, Step::Unowned { seq } if mv_row(*seq).pass == PassId("MV-08"))));
}

// ------------------------------------------------------------------ registry

struct Fake(&'static str, RangeId);

impl NativePass for Fake {
    fn id(&self) -> PassId {
        PassId(self.0)
    }
    fn range(&self) -> RangeId {
        self.1
    }
    fn gate(&self, _: &EngineGlobals) -> Gate {
        Gate::Run
    }
    fn record(&self, _: &mut JobCtx<'_>) -> Result<()> {
        Ok(())
    }
}

#[test]
fn registry_lookup_and_validation() {
    let mut registry = PassRegistry::new();
    registry.register(Source::Geometry, Arc::new(Fake("MV-08", 70))).unwrap();
    registry.register(Source::Lighting, Arc::new(Fake("MV-08", 70))).unwrap();
    registry.register(Source::Post, Arc::new(Fake("PO-20", 165))).unwrap();
    registry.register(Source::Post, Arc::new(Fake("PO-01", 137))).unwrap();
    assert!(registry.register(Source::Test, Arc::new(Fake("MV-08", 62))).is_err(), "range outside the group");
    assert!(registry.register(Source::Test, Arc::new(Fake("MV-18", 84))).is_err(), "unknown id");
    assert!(registry.register(Source::Test, Arc::new(Fake("T1-geometry", 70))).is_err(), "not an S5 id");
    let mv08: Vec<Source> = registry.lookup(PassId("MV-08")).iter().map(|r| r.source).collect();
    assert_eq!(mv08, [Source::Geometry, Source::Lighting]);
    assert!(registry.lookup(PassId("MV-06")).is_empty());
    let post: Vec<&str> = registry.post_passes().iter().map(|r| r.pass.id().0).collect();
    assert_eq!(post, ["PO-01", "PO-20"]);
    assert!(registry.has_main_view_after(PassId("MV-03")));
    assert!(!registry.has_main_view_after(PassId("MV-08")));
    assert_eq!(id_ranges(PassId("MV-10")), Some(vec![72, 73]));
    assert_eq!(id_ranges(PassId("PO-14")), Some(vec![147, 148]));
    // The stub modules export nothing yet.
    let (stubs, errors) = super::registry::from_modules();
    assert!(errors.is_empty());
    let _ = stubs;
}

// ------------------------------------------------------------------ camera (S2b)

fn f32s(bytes: &mut [u8], offset: usize, values: &[f32]) {
    for (i, v) in values.iter().enumerate() {
        bytes[offset + 4 * i..offset + 4 * i + 4].copy_from_slice(&v.to_le_bytes());
    }
}

fn read_f32(bytes: &[u8], offset: usize) -> f32 {
    f32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

const IDENTITY: [f32; 16] = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];

fn camera_bytes() -> Vec<u8> {
    let mut c = vec![0u8; camera::SNAPSHOT_BYTES];
    for (i, b) in c.iter_mut().enumerate().take(0x6C0) {
        *b = (i * 7 % 251) as u8;
    }
    // Finite floats in the matrix spans used by P and K.
    let a: Vec<f32> = (0..16).map(|i| 1.0 + i as f32 * 0.25).collect();
    let b: Vec<f32> = (0..16).map(|i| 2.0 - i as f32 * 0.125).collect();
    f32s(&mut c, 0x280, &a);
    f32s(&mut c, 0x2C0, &b);
    f32s(&mut c, 0x380, &b);
    f32s(&mut c, 0x3C0, &a);
    // Origin record C+0x400: floats + packed int16 words at +0xC/+0xE (negative x).
    f32s(&mut c, 0x400, &[10.0, -20.0, 30.0]);
    c[0x40C..0x40E].copy_from_slice(&(-3i16).to_le_bytes());
    c[0x40E..0x410].copy_from_slice(&5i16.to_le_bytes());
    c
}

#[test]
fn camera_t_and_p_byte_layout() {
    let bytes = camera_bytes();
    let snapshot = CameraSnapshot::from_bytes(&bytes).unwrap();
    let (t, p) = camera::transform_and_projection(&snapshot);
    // T = C[0x240..0x280] ++ C[0x340..0x380].
    assert_eq!(&t[..0x40], &bytes[0x240..0x280]);
    assert_eq!(&t[0x40..], &bytes[0x340..0x380]);
    // P 0x000..0x0C0 = C+0x280..0x340; 0x0D0 = origin record; 0x0E0..0x160 = C+0x380..0x400.
    assert_eq!(&p[..0xC0], &bytes[0x280..0x340]);
    assert_eq!(&p[0xD0..0xE0], &bytes[0x400..0x410]);
    assert_eq!(&p[0xE0..0x160], &bytes[0x380..0x400]);
    // Derived origin {-o.x - 32*px, -o.y - 32*py, -o.z - 0*px, 1}.
    assert_eq!(read_f32(&p, 0xC0), -10.0 - 32.0 * -3.0);
    assert_eq!(read_f32(&p, 0xC4), 20.0 - 32.0 * 5.0);
    assert_eq!(read_f32(&p, 0xC8), -30.0);
    assert_eq!(read_f32(&p, 0xCC), 1.0);
    // A·B at 0x160 with the retail accumulation order (row 0: 0,2,1,3; others 1,3,0,2).
    let a = |r: usize, k: usize| read_f32(&bytes, 0x280 + 16 * r + 4 * k);
    let b = |k: usize, c: usize| read_f32(&bytes, 0x2C0 + 16 * k + 4 * c);
    for r in 0..4 {
        let order = if r == 0 { [0, 2, 1, 3] } else { [1, 3, 0, 2] };
        for c in 0..4 {
            let mut v = a(r, order[0]) * b(order[0], c);
            for k in &order[1..] {
                v = a(r, *k).mul_add(b(*k, c), v);
            }
            assert_eq!(read_f32(&p, 0x160 + 16 * r + 4 * c).to_bits(), v.to_bits(), "A·B[{r}][{c}]");
        }
    }
    assert_eq!(t.len(), camera::T_BYTES);
    assert_eq!(p.len(), camera::P_BYTES);
}

#[test]
fn camera_k_block_rules() {
    let mut bytes = camera_bytes();
    f32s(&mut bytes, camera::K_A, &IDENTITY);
    f32s(&mut bytes, camera::K_B, &IDENTITY);
    f32s(&mut bytes, camera::PLANES, &[0.0, 1.0, 0.0, -5.0]);
    f32s(&mut bytes, camera::PLANES + 16, &[1.0, 0.0, 0.0, 2.0]);
    let set = |bytes: &mut Vec<u8>, last: u32, dirty: u32, mask: u32| {
        bytes[camera::MASK_LAST..camera::MASK_LAST + 4].copy_from_slice(&last.to_le_bytes());
        bytes[camera::MASK_DIRTY..camera::MASK_DIRTY + 4].copy_from_slice(&dirty.to_le_bytes());
        bytes[camera::MASK_ENABLED..camera::MASK_ENABLED + 4].copy_from_slice(&mask.to_le_bytes());
    };
    // Mask 0: the static zero record.
    set(&mut bytes, 1, 1, 0);
    assert_eq!(camera::k_block(&CameraSnapshot::from_bytes(&bytes).unwrap(), 1).unwrap(), KBlock::Zero);
    // Enabled, already published, not dirty: nothing.
    set(&mut bytes, 1, 0, 1);
    assert_eq!(camera::k_block(&CameraSnapshot::from_bytes(&bytes).unwrap(), 1).unwrap(), KBlock::Unchanged);
    // Dirty bit 0, N = 1: identity transform passes the plane through.
    set(&mut bytes, 1, 1, 1);
    let KBlock::Publish(out) = camera::k_block(&CameraSnapshot::from_bytes(&bytes).unwrap(), 1).unwrap() else { panic!() };
    assert_eq!(out.len(), 16);
    assert_eq!([0, 4, 8, 12].map(|o| read_f32(&out, o)), [0.0, 1.0, 0.0, -5.0]);
    // N = 8, only bit 1 needed (newly enabled): vector 1 set, the others zero.
    set(&mut bytes, 1, 0, 3);
    let KBlock::Publish(out) = camera::k_block(&CameraSnapshot::from_bytes(&bytes).unwrap(), 8).unwrap() else { panic!() };
    assert_eq!(out.len(), 128);
    assert!(out[..16].iter().all(|b| *b == 0));
    assert_eq!([16, 20, 24, 28].map(|o| read_f32(&out, o)), [1.0, 0.0, 0.0, 2.0]);
    assert!(out[32..].iter().all(|b| *b == 0));
    // A scale in A·B: the plane is transformed by the inverse (row vector convention [I]).
    f32s(&mut bytes, camera::K_A, &[2., 0., 0., 0., 0., 2., 0., 0., 0., 0., 2., 0., 0., 0., 0., 1.]);
    set(&mut bytes, 0, 1, 1);
    let KBlock::Publish(out) = camera::k_block(&CameraSnapshot::from_bytes(&bytes).unwrap(), 1).unwrap() else { panic!() };
    assert_eq!([0, 4, 8, 12].map(|o| read_f32(&out, o)), [0.0, 0.5, 0.0, -5.0]);
    // Singular transform and out-of-range vector counts are named errors.
    f32s(&mut bytes, camera::K_A, &[0.0; 16]);
    assert!(camera::k_block(&CameraSnapshot::from_bytes(&bytes).unwrap(), 1).is_err());
    assert!(camera::k_block(&CameraSnapshot::from_bytes(&bytes).unwrap(), 9).is_err());
}

#[test]
fn camera_spatial_origin_preserves_packed_cells_and_world_offsets() {
    // Synthetic ABI vectors, not decoded save positions or a substitute scene. The title's
    // origin uses signed 32-unit XY cells plus local XYZ. Do not transpose Y/Z, scale to cm,
    // apply a second handedness flip, or discard the signed cell words at the renderer boundary.
    for (local, cells) in [([3.25, -7.5, 37.5], [-3i16, 5i16]), ([-0.5, 0.25, -12.0], [i16::MIN, i16::MAX])] {
        let mut bytes = camera_bytes();
        f32s(&mut bytes, 0x400, &local);
        bytes[0x40C..0x40E].copy_from_slice(&cells[0].to_le_bytes());
        bytes[0x40E..0x410].copy_from_slice(&cells[1].to_le_bytes());
        let snapshot = CameraSnapshot::from_bytes(&bytes).unwrap();
        let (_, p) = camera::transform_and_projection(&snapshot);
        let expected = [32.0 * f32::from(cells[0]) + local[0], 32.0 * f32::from(cells[1]) + local[1], local[2]];
        let shader_origin = [0xC0, 0xC4, 0xC8].map(|o| read_f32(&p, o));
        assert_eq!(shader_origin, expected.map(|v| -v));
        let relative = [16.0, -8.0, 2.0];
        let entity_world: [f32; 3] = std::array::from_fn(|i| expected[i] + relative[i]);
        assert_eq!(std::array::from_fn::<_, 3, _>(|i| entity_world[i] + shader_origin[i]), relative);
        assert_eq!(&p[0xD0..0xE0], &bytes[0x400..0x410], "packed origin must also survive verbatim");
    }
}

#[test]
fn camera_inverse_round_trips() {
    let m = [[2.0, 0.5, 0.0, 1.0], [0.0, 1.0, 3.0, 0.0], [1.0, 0.0, 1.0, 0.0], [0.0, 2.0, 0.0, 1.0]];
    let inv = camera::invert(&m).unwrap();
    for r in 0..4 {
        for c in 0..4 {
            let v: f32 = (0..4).map(|k| m[r][k] * inv[k][c]).sum();
            assert!((v - if r == c { 1.0 } else { 0.0 }).abs() < 1e-5, "[{r}][{c}] = {v}");
        }
    }
}

/// Heap-backed ring pages for the publisher tests (no Vulkan objects).
struct Heap;

impl RingMemory for Heap {
    fn allocate(&mut self, size: u64) -> Result<RingPage> {
        let storage: Arc<Vec<u8>> = Arc::new(vec![0u8; size as usize]);
        let mapped = NonNull::new(storage.as_ptr() as *mut u8).unwrap();
        Ok(RingPage {
            buffer: vk::Buffer::null(),
            memory: vk::DeviceMemory::null(),
            memory_offset: 0,
            mapped,
            size,
            coherent: true,
            lease: storage,
        })
    }
}

fn heap_ring() -> FrameRing {
    let limits = RingLimits {
        min_storage_buffer_offset_alignment: 16,
        min_uniform_buffer_offset_alignment: 256,
        min_texel_buffer_offset_alignment: 16,
        non_coherent_atom_size: 64,
    };
    FrameRing::new(Box::new(Heap), limits, 1 << 16)
}

#[test]
fn camera_clean_k_survives_retirement_without_changing_activation_semantics() {
    let ids = CameraIds { t: 0x0469, p: 0x0045, k: 0x0049 };
    let mut tables = BindTables::new(false);
    let mut ring = heap_ring();
    let mut publisher = CameraPublisher::default();
    publisher.begin_frame(1);
    publisher.publish_k(&mut tables, &mut ring, ids.k, &KBlock::Publish(vec![0x37; 16])).unwrap();
    // MainView can bind a zero K for a cascade and then restore a clean main camera. Stock
    // leaves that zero record in the worker's slot; it does not force the main camera's planes.
    publisher.publish_k(&mut tables, &mut ring, ids.k, &KBlock::Zero).unwrap();
    ring.end_frame(1);
    ring.retire(1);
    publisher.begin_frame(2);
    assert!(!publisher.publish_k(&mut tables, &mut ring, ids.k, &KBlock::Unchanged).unwrap());
    let fill = vec![0xCD; 1 << 16];
    let _next_frame = ring.write(&fill, fill.len() as u64).unwrap();
    let Some(Bound::Transient(bound)) = tables.gfx.get(SlotClass::C3, usize::from(ids.k >> 2)) else { panic!("K missing") };
    assert_eq!(bound.bytes, 0x80);
    // SAFETY: the live slot holds the page lease beyond the original recording.
    assert_eq!(unsafe { bound.slice.ring().expect("ring-backed transient").bytes() }, [0; 0x80]);
}

#[test]
fn camera_publisher_binds_t_p_k_with_change_filter() {
    let ids = CameraIds { t: 0x0469, p: 0x0045, k: 0x0049 };
    let mut tables = BindTables::new(false);
    let mut ring = heap_ring();
    let mut publisher = CameraPublisher::default();
    publisher.begin_frame(1);
    let snapshot = CameraSnapshot::from_bytes(&camera_bytes()).unwrap();
    let (t, p) = camera::transform_and_projection(&snapshot);
    let first = publisher.publish_tp(&mut tables, &mut ring, ids, &t, &p).unwrap();
    assert!(first.t && first.p);
    // T in class 0, P in class 3, both transient copies of the blocks.
    let Some(Bound::Transient(tc)) = tables.gfx.get(SlotClass::C0, usize::from(ids.t >> 2)) else { panic!("T not bound") };
    let sv_prim::bind_tables::table::TransientSlice::Ring(ts) = &tc.slice else { panic!("T not ring-backed") };
    assert_eq!(unsafe { ts.bytes() }[..0x80], t[..]);
    let Some(Bound::Transient(pc)) = tables.gfx.get(SlotClass::C3, usize::from(ids.p >> 2)) else { panic!("P not bound") };
    let sv_prim::bind_tables::table::TransientSlice::Ring(ps) = &pc.slice else { panic!("P not ring-backed") };
    assert_eq!(unsafe { ps.bytes() }[..0x1E0], p[..]);
    assert_eq!(pc.vec4, 0x1E);
    // Identical blocks in the same frame: no new upload.
    let again = publisher.publish_tp(&mut tables, &mut ring, ids, &t, &p).unwrap();
    assert!(!again.t && !again.p);
    // Changed projection: new slice.
    let mut p2 = p;
    p2[0] ^= 1;
    let changed = publisher.publish_tp(&mut tables, &mut ring, ids, &t, &p2).unwrap();
    assert!(!changed.t && changed.p);
    // New frame: the filter resets (ring slices retire per recording).
    publisher.begin_frame(2);
    assert!(publisher.publish_tp(&mut tables, &mut ring, ids, &t, &p2).unwrap().t);
    // K: zero record once, then filtered; a publish replaces it.
    assert!(publisher.publish_k(&mut tables, &mut ring, ids.k, &KBlock::Zero).unwrap());
    assert!(!publisher.publish_k(&mut tables, &mut ring, ids.k, &KBlock::Zero).unwrap());
    assert!(!publisher.publish_k(&mut tables, &mut ring, ids.k, &KBlock::Unchanged).unwrap());
    let Some(Bound::Transient(kc)) = tables.gfx.get(SlotClass::C3, usize::from(ids.k >> 2)) else { panic!("K not bound") };
    assert_eq!(kc.bytes, 0x80);
    assert!(publisher.publish_k(&mut tables, &mut ring, ids.k, &KBlock::Publish(vec![1; 16])).unwrap());
}
