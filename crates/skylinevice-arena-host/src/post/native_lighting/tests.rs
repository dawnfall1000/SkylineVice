//! GPU-free tests: pass ids and order, gate evaluation, selection from the
//! title snapshot, per-pass resource declarations, shadow-draw contract.

use std::any::Any;
use std::sync::{Arc, Mutex};

use anyhow::Result;
use ash::vk;
use sv_frame::frame_graph::gate_tables::{PASS_GATE_ROWS, PassList};
use sv_frame::frame_graph::{
    EngineGlobals, Gate, JobCtx, JobKey, JobRef, JobServices, RangeRecorder, ResourceDeclare,
};

use super::decl::{self, Key};
use super::passes::*;
use super::select::*;
use super::shadow_draws::*;
use super::title::fake::FakeTitle;
use super::title::*;
use crate::startup_deferred_tiled_masks::NativeMaskReset;

const SETTINGS: u64 = 0x1_0000;
const VIEW: u64 = 0x2_0000;
const AUX: u64 = 0x3_0000;
const OWNER: u64 = 0x4_0000;
const MGR: u64 = 0x5_0000;
const MGR_SCENE: u64 = 0x5_1000;
const MGR_SECONDARY: u64 = 0x5_2000;

fn globals(cells: &[(u32, u32)]) -> EngineGlobals {
    let mut g = EngineGlobals::default();
    for &(va, value) in cells {
        g.cells[EngineGlobals::slot(va).expect("gate cell")] = value;
    }
    g
}

/// The r350a probe read 0 for every range-68/81 cell in all 8 samples
/// (S6b gates_runtime_r350a.json).
fn r350a() -> EngineGlobals {
    globals(&[
        (0x0BDA_F814, 0),
        (0x0BF0_BFC0, 0),
        (0x0B42_3424, 0),
        (0x0BF5_F4DC, 0),
        (0x0BF5_F4DE, 0),
    ])
}

/// A lit world frame: legacy lighting on, 4 cascades requested, classifier
/// owner synchronous, laser manager without RT.
fn world_title() -> FakeTitle {
    let mut t = FakeTitle::default();
    t.put_u64(Addr::Global(LEGACY_SETTINGS_CELL), SETTINGS);
    t.put_f32(Addr::Ptr(SETTINGS + LEGACY_INTENSITY), 1.5);
    t.put_u8(Addr::Ptr(SETTINGS + LEGACY_BODY_ENABLE), 1);
    t.put_u64(Addr::Global(CASCADE_VIEW_CELL), VIEW);
    t.put_u8(Addr::Ptr(VIEW + CASCADE_ENABLE), 1);
    t.put_u8(Addr::Ptr(VIEW + CASCADE_ENABLE_ALT), 0);
    t.put_u32(Addr::Ptr(VIEW + CASCADE_COUNT_A), 4);
    t.put_u32(Addr::Ptr(VIEW + CASCADE_COUNT_B), 5);
    t.put_u32(Addr::Global(SCENE_PARITY_CELL), 0);
    t.put_u32(Addr::Global(scene_flags_va(0)), 0b101);
    t.put_u64(Addr::Global(AUX_ROOT_CELL), AUX);
    t.put_u64(Addr::Ptr(AUX + AUX_ROOT_RECORD), 0xABC0);
    t.put_u32(Addr::Ptr(AUX + AUX_ROOT_COUNT), 2);
    t.put_u64(Addr::Global(CLASSIFIER_OWNER_CELL), OWNER);
    t.put_u8(Addr::Ptr(OWNER + CLASSIFIER_ASYNC), 0);
    t.put_u64(Addr::Global(LASER_MANAGER_CELL), MGR);
    t.put_u64(Addr::Ptr(MGR + 0x8), MGR_SCENE);
    t.put_u64(Addr::Ptr(MGR_SCENE), 0x77);
    t.put_u32(Addr::Ptr(MGR + 0xAC), 0);
    t.put_u32(Addr::Ptr(MGR + 0x9C), 0);
    t.put_u64(Addr::Ptr(MGR + 0xD8), MGR_SECONDARY);
    t.put_u32(Addr::Ptr(MGR_SECONDARY + 0x114), 0);
    t
}

#[test]
fn passes_carry_s5_ids_ranges_and_pass_list_order() {
    let passes = super::native_passes();
    let ids: Vec<_> = passes.iter().map(|p| p.id().0).collect();
    assert_eq!(
        ids,
        [
            "MV-06", "MV-07", "MV-08", "MV-08", "MV-09", "MV-09", "MV-15"
        ]
    );
    let ranges: Vec<_> = passes.iter().map(|p| p.range()).collect();
    assert_eq!(ranges, [68, 69, 70, 70, 71, 71, 81]);
    assert!(
        ranges.windows(2).all(|w| w[0] <= w[1]),
        "range order must be non-decreasing"
    );
    // Cross-check with the S5 pass table rows that carry gate cells.
    let row = |callee: &str| {
        PASS_GATE_ROWS
            .iter()
            .find(|r| r.list == PassList::MainView && r.callee == callee)
            .unwrap_or_else(|| panic!("{callee}"))
    };
    assert_eq!(
        (
            row("RunDeferredLightingFramePass").seq,
            row("RunDeferredLightingFramePass").range
        ),
        (20, 68)
    );
    assert_eq!(row("PrepareDeferredLightingContextWork").range, 81);
}

#[test]
fn context_block_gate_from_engine_globals() {
    let pass = DeferredLightingContextBlock;
    // r350a: BDAF814 == 0 and B423424 == 0 in every sample -> range 81 records nothing.
    assert_eq!(pass.gate(&r350a()), Gate::Skip);
    let lit = globals(&[(CONTEXT_RECORD_COUNT, 3)]);
    assert_eq!(pass.gate(&lit), Gate::Run);
    assert_eq!(context_block(&lit), ContextBlock::On { records: 3 });
    assert!(!horizon_prelude(&lit));
    // The prelude needs all three of BF0BFC0 != 1, B423420 != 0, B423424 != 0 (036B7B3C..66),
    // and never replaces the im block: both arms are selected together.
    let both = globals(&[(CONTEXT_RECORD_COUNT, 3), (HORIZON_LIGHT_COUNT, 7), (HORIZON_INDEX_CAPACITY, 16)]);
    assert!(horizon_prelude(&both));
    assert_eq!(context_block(&both), ContextBlock::On { records: 3 });
    // Prelude alone (live1i: no im records) still runs the pass.
    let prelude_only = globals(&[(HORIZON_LIGHT_COUNT, 7), (HORIZON_INDEX_CAPACITY, 16)]);
    assert_eq!(pass.gate(&prelude_only), Gate::Run);
    assert_eq!(context_block(&prelude_only), ContextBlock::Off);
    for cells in [
        [(HORIZON_DISABLE, 1), (HORIZON_LIGHT_COUNT, 7), (HORIZON_INDEX_CAPACITY, 16)],
        [(HORIZON_DISABLE, 0), (HORIZON_LIGHT_COUNT, 0), (HORIZON_INDEX_CAPACITY, 16)],
        [(HORIZON_DISABLE, 0), (HORIZON_LIGHT_COUNT, 7), (HORIZON_INDEX_CAPACITY, 0)],
    ] {
        let g = globals(&cells);
        assert!(!horizon_prelude(&g), "{cells:x?}");
        assert_eq!(pass.gate(&g), Gate::Skip, "{cells:x?}");
    }
    // The other passes are ungated at the pass-table level (internal arms).
    for pass in super::native_passes() {
        if pass.id().0 != "MV-15" {
            assert_eq!(pass.gate(&r350a()), Gate::Run, "{}", pass.id().0);
        }
    }
}

#[test]
fn snapshot_reads_the_title_cells() {
    let s = LightingSnapshot::capture(&world_title()).unwrap();
    assert_eq!(s.legacy_intensity, Some(1.5));
    assert_eq!(
        (s.cascade_view, s.cascade_enable, s.cascade_counts),
        (VIEW, 1, [4, 5])
    );
    assert_eq!(s.scene_flags, 0b101);
    assert!(s.aux_record_ready);
    assert_eq!((s.classifier_owner, s.classifier_async), (OWNER, 0));
    assert_eq!(
        s.laser,
        LaserManager {
            present: true,
            scene: true,
            rt_bits: 0,
            secondary: false
        }
    );
    // Null roots are values that select stock arms.
    let empty = LightingSnapshot::capture(&FakeTitle::default()).unwrap();
    assert_eq!(empty.legacy_intensity, None);
    assert_eq!(empty.cascade_view, 0);
    assert!(!empty.aux_record_ready && !empty.laser.present);
    // A non-null root whose target is unreadable is an error, not zero.
    let mut broken = FakeTitle::default();
    broken.put_u64(Addr::Global(CASCADE_VIEW_CELL), 0xDEAD_0000);
    assert!(LightingSnapshot::capture(&broken).is_err());
}

#[test]
fn scene_state_slot_follows_stock_parity_xor() {
    assert_eq!(scene_flags_va(0), 0x0BE8_5980 + 0x3360 + 0x61B0);
    assert_eq!(scene_flags_va(1), 0x0BE8_5980 + 0x61B0);
}

#[test]
fn legacy_lighting_follows_the_jbe_arm() {
    let with = |v: Option<f32>| {
        legacy_lighting(&LightingSnapshot {
            legacy_intensity: v,
            legacy_body_enable: 1,
            ..Default::default()
        })
    };
    assert_eq!(with(Some(0.25)), LegacyLighting::Run { intensity: 0.25 });
    assert!(matches!(with(Some(0.0)), LegacyLighting::Off { .. }));
    assert!(matches!(with(Some(-1.0)), LegacyLighting::Off { .. }));
    assert!(
        matches!(with(Some(f32::NAN)), LegacyLighting::Off { .. }),
        "unordered takes jbe"
    );
    assert_eq!(with(None), LegacyLighting::NoSettings);
}

#[test]
fn cascade_selection() {
    let view = |enable, alt, counts| LightingSnapshot {
        cascade_view: VIEW,
        cascade_enable: enable,
        cascade_enable_alt: alt,
        cascade_counts: counts,
        ..Default::default()
    };
    assert_eq!(
        cascade_prepass(&LightingSnapshot::default()),
        CascadePrepass::NoView
    );
    assert_eq!(
        cascade_prepass(&view(0, 0, [4, 4])),
        CascadePrepass::Disabled
    );
    assert_eq!(
        cascade_prepass(&view(0, 2, [4, 4])),
        CascadePrepass::Disabled
    );
    assert_eq!(
        cascade_prepass(&view(0, 1, [4, 4])),
        CascadePrepass::Enabled { cascades: 0 }
    );
    assert_eq!(
        cascade_prepass(&view(1, 0, [4, 5])),
        CascadePrepass::Enabled { cascades: 3 }
    );
    assert_eq!(
        cascade_prepass(&view(1, 0, [2, 5])),
        CascadePrepass::Enabled { cascades: 2 }
    );
    assert_eq!(
        cascade_prepass(&view(2, 0, [2, 5])),
        CascadePrepass::Enabled { cascades: 0 }
    );
    // Tile classification needs the MV-local aux flag and state bit 0.
    let s = |aux, flags| LightingSnapshot {
        aux_record_ready: aux,
        scene_flags: flags,
        ..Default::default()
    };
    assert!(tile_classification(&s(true, 1)));
    assert!(!tile_classification(&s(false, 1)));
    assert!(!tile_classification(&s(true, 6)));
    // Resolve: composite unless the classifier owner runs async.
    let r = |owner, asy, flags| {
        shadow_resolve(&LightingSnapshot {
            classifier_owner: owner,
            classifier_async: asy,
            scene_flags: flags,
            ..Default::default()
        })
    };
    // 036ABBAD: bank flag bit 0 clear skips the whole arm, whatever the owner.
    assert_eq!(r(OWNER, 1, 4), ShadowResolve::Off);
    assert_eq!(r(0, 0, 0), ShadowResolve::Off);
    assert_eq!(r(0, 1, 5), ShadowResolve::Composite);
    assert_eq!(r(OWNER, 0, 5), ShadowResolve::Composite);
    assert_eq!(r(OWNER, 1, 5), ShadowResolve::AsyncReveal);
    assert_eq!(r(OWNER, 1, 1), ShadowResolve::AsyncOther);
}

#[test]
fn tiled_technique_and_laser_variant_selection() {
    assert_eq!(TiledVariation::ResetTilesMask.pass_offset(), 0x30);
    assert_eq!(TiledVariation::ResetScreenBounds.pass_offset(), 0x48);
    assert_eq!(TiledVariation::LaserFallback.pass_offset(), 0xA8);
    let l = |present, scene, rt_bits, secondary| LightingSnapshot {
        laser: LaserManager {
            present,
            scene,
            rt_bits,
            secondary,
        },
        ..Default::default()
    };
    assert_eq!(laser_arm(0, &l(true, true, 1, true)), LaserArm::NoLights);
    assert_eq!(laser_arm(5, &l(false, false, 0, false)), LaserArm::Fallback);
    assert_eq!(laser_arm(5, &l(true, false, 1, true)), LaserArm::Fallback);
    assert_eq!(laser_arm(5, &l(true, true, 0, false)), LaserArm::Fallback);
    assert_eq!(
        laser_arm(5, &l(true, true, 0x100, false)),
        LaserArm::RtLaser
    );
    assert_eq!(laser_arm(5, &l(true, true, 0, true)), LaserArm::RtLaser);
}

fn actions(plan: &[StepPlan]) -> Vec<(&'static str, char)> {
    plan.iter()
        .map(|s| {
            let kind = match s.action {
                Action::Native(_) => 'N',
                Action::Skip(_) => 'S',
                Action::Off(_) => 'O',
            };
            (s.step, kind)
        })
        .collect()
}

#[test]
fn pass_plans_follow_stock_order() {
    let g = r350a();
    let s = LightingSnapshot::capture(&world_title()).unwrap();
    assert_eq!(
        actions(&LegacyDeferredLighting.plan(&g, &s)),
        [("composition", 'N')]
    );
    assert_eq!(
        actions(&CascadeShadowPrepass.plan(&g, &s)),
        [("cascade frame", 'N')]
    );
    let tiled = DeferredTiledFrameLighting.plan(&g, &s);
    {
        // Row 99 (CS124) follows owner+0x108 == 1 on an enabled scene, not bank bit 2.
        let mut c = s;
        c.scene_flags = 1;
        c.classifier_owner = 0x1000;
        c.classifier_async = 1;
        assert!(super::passes::classifier_arm(&c));
        c.scene_flags = 5;
        assert!(super::passes::classifier_arm(&c));
        c.classifier_async = 0;
        assert!(!super::passes::classifier_arm(&c));
        c.classifier_async = 1;
        c.classifier_owner = 0;
        assert!(!super::passes::classifier_arm(&c));
        c.classifier_owner = 0x1000;
        c.scene_flags = 4;
        assert!(!super::passes::classifier_arm(&c));
    }
    assert_eq!(tiled.len(), 1);
    assert_eq!(tiled[0].action, Action::Native(NativeStep::TiledFrame {
        parity: s.scene_parity, laser: s.laser,
        classifier: s.scene_flags & 1 != 0 && s.classifier_owner != 0 && s.classifier_async == 1,
    }));
    assert_eq!(
        actions(&CascadeShadowTileClassification.plan(&g, &s)),
        [("classify/minmax/dilate", 'N')]
    );
    assert_eq!(
        actions(&CascadeShadowComposite.plan(&g, &s)),
        [("composite", 'S')]
    );
    assert_eq!(actions(&ShadowRevealTiles.plan(&g, &s)), [("reveal", 'O')]);
    assert_eq!(
        actions(&DeferredLightingContextBlock.plan(&g, &s)),
        [("horizon lights", 'O'), ("block", 'O')]
    );
    let lit = globals(&[(CONTEXT_RECORD_COUNT, 2), (HORIZON_DISABLE, 1)]);
    assert_eq!(
        actions(&DeferredLightingContextBlock.plan(&lit, &s)),
        [("horizon lights", 'O'), ("timer begin", 'N'), ("im records", 'N')]
    );
    // The prelude runs in front of the im block; it is never a refusal of the block.
    let both = globals(&[(CONTEXT_RECORD_COUNT, 2), (HORIZON_LIGHT_COUNT, 5), (HORIZON_INDEX_CAPACITY, 8)]);
    let plan = DeferredLightingContextBlock.plan(&both, &s);
    assert_eq!(plan[0].action, Action::Native(NativeStep::HorizonPrelude));
    assert_eq!(actions(&plan), [("horizon lights", 'N'), ("timer begin", 'N'), ("im records", 'N')]);
    let prelude_only = globals(&[(HORIZON_LIGHT_COUNT, 5), (HORIZON_INDEX_CAPACITY, 8)]);
    let plan = DeferredLightingContextBlock.plan(&prelude_only, &s);
    assert_eq!(actions(&plan), [("horizon lights", 'N'), ("block", 'O')]);
    assert!(preflight(&plan).is_ok(), "the prelude alone is not refused before recording");
    // Async classifier: composite and reveal are alternate arms in 71.
    let mut async_title = world_title();
    async_title.put_u8(Addr::Ptr(OWNER + CLASSIFIER_ASYNC), 1);
    let s = LightingSnapshot::capture(&async_title).unwrap();
    assert_eq!(
        actions(&CascadeShadowComposite.plan(&g, &s)),
        [("composite", 'O')]
    );
    let reveal = ShadowRevealTiles.plan(&g, &s);
    assert_eq!(actions(&reveal), [("reveal", 'N')]);
    assert_eq!(
        reveal[0].action,
        Action::Native(NativeStep::ShadowReveal { parity: s.scene_parity, owner: OWNER })
    );
    // Bit 2 clear: the directional finalizer arm is refused by name, composite stays off.
    async_title.put_u32(Addr::Global(scene_flags_va(0)), 0b001);
    let s = LightingSnapshot::capture(&async_title).unwrap();
    assert_eq!(actions(&ShadowRevealTiles.plan(&g, &s)), [("directional finalizer", 'S')]);
    assert_eq!(actions(&CascadeShadowComposite.plan(&g, &s)), [("composite", 'O')]);
    // Bit 0 clear (036ABBAD): neither the composite nor the reveal arm runs.
    async_title.put_u32(Addr::Global(scene_flags_va(0)), 0b100);
    let s = LightingSnapshot::capture(&async_title).unwrap();
    assert_eq!(actions(&ShadowRevealTiles.plan(&g, &s)), [("reveal", 'O')]);
    assert_eq!(actions(&CascadeShadowComposite.plan(&g, &s)), [("composite", 'O')]);
    // Legacy lighting off.
    let mut dark = world_title();
    dark.put_f32(Addr::Ptr(SETTINGS + LEGACY_INTENSITY), 0.0);
    let s = LightingSnapshot::capture(&dark).unwrap();
    assert_eq!(
        actions(&LegacyDeferredLighting.plan(&g, &s)),
        [("composition", 'O')]
    );
}

struct FakeBackend {
    resets: u32,
    answer: NativeMaskReset,
}

impl LightingBackend for FakeBackend {
    fn tile_mask_reset(&mut self, _image: usize) -> Result<NativeMaskReset> {
        self.resets += 1;
        Ok(self.answer)
    }
}

#[test]
fn required_owner_preflight_prevents_partial_native_prefix() {
    let g = r350a();
    let title = world_title();
    let plan = vec![
        StepPlan {
            step: "reset",
            action: Action::Native(NativeStep::TileMaskReset),
        },
        StepPlan {
            step: "required",
            action: Action::Skip("missing selected owner".into()),
        },
    ];
    let mut ranges = RangeRecorder::<vk::CommandBuffer>::new();
    let mut ctx = JobCtx::new(
        job(),
        JobKey {
            seq: 0,
            job_type: 1,
        },
        &g,
        &mut ranges,
    );
    let mut backend = FakeBackend {
        resets: 0,
        answer: NativeMaskReset::Recorded { groups: 1 },
    };
    assert!(
        execute(
            &DeferredTiledFrameLighting,
            &plan,
            &mut ctx,
            &title,
            1,
            &mut backend
        )
        .is_err()
    );
    assert_eq!(backend.resets, 0);
}

#[derive(Default)]
struct FakeDeclare(Vec<(u32, u64, u64, u32)>);

impl ResourceDeclare for FakeDeclare {
    fn declare_title(
        &mut self,
        lane: u32,
        key: u64,
        range_word: u64,
        kind_word: u32,
    ) -> Result<()> {
        self.0.push((lane, key, range_word, kind_word));
        Ok(())
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

fn job() -> JobRef {
    JobRef {
        fn_va: 0x0369_E590,
        job_type: 1,
        argument: 0x9000,
        flags: 1,
        serial: 0,
    }
}

#[test]
fn execute_records_native_steps_and_declares_title_objects() {
    let g = r350a();
    let mut title = world_title();
    // Test only the real reset operation, not a full lighting plan whose
    // selected missing producers must refuse before recording.
    let plan = [StepPlan {
        step: "mask reset",
        action: Action::Native(NativeStep::TileMaskReset),
    }];

    // Native owners: alias cells null -> nothing to declare, no S1 needed.
    let mut ranges = RangeRecorder::<vk::CommandBuffer>::new();
    let mut ctx = JobCtx::new(
        job(),
        JobKey {
            seq: 0,
            job_type: 1,
        },
        &g,
        &mut ranges,
    );
    let mut backend = FakeBackend {
        resets: 0,
        answer: NativeMaskReset::Recorded { groups: 4 },
    };
    let recorded = execute(
        &DeferredTiledFrameLighting,
        &plan,
        &mut ctx,
        &title,
        0x1_4000_0000,
        &mut backend,
    )
    .unwrap();
    assert_eq!((recorded, backend.resets), (1, 1));
    ctx.end_job();

    // Title-owned aliases: three whole-range 0x85 graphics declarations.
    for (i, cell) in [0x0B9A_AB00u32, 0x0B9A_AB08, 0x0B9A_AB10]
        .into_iter()
        .enumerate()
    {
        title.put_u64(Addr::Global(cell), 0x7000 + i as u64);
    }
    let mut declare = FakeDeclare::default();
    let mut ranges = RangeRecorder::<vk::CommandBuffer>::new();
    {
        let services = JobServices {
            declare: Some(&mut declare),
            binds: None,
            constants: None,
        };
        let mut ctx = JobCtx::new(
            job(),
            JobKey {
                seq: 0,
                job_type: 1,
            },
            &g,
            &mut ranges,
        )
        .with_services(services);
        execute(
            &DeferredTiledFrameLighting,
            &plan,
            &mut ctx,
            &title,
            0x1_4000_0000,
            &mut backend,
        )
        .unwrap();
        ctx.end_job();
    }
    assert_eq!(
        declare.0,
        [
            (0, 0x7000, decl::WHOLE, 0x85),
            (0, 0x7001, decl::WHOLE, 0x85),
            (0, 0x7002, decl::WHOLE, 0x85)
        ]
    );

    // An absent recorder cannot satisfy the required reset.
    let mut ranges = RangeRecorder::<vk::CommandBuffer>::new();
    let mut ctx = JobCtx::new(
        job(),
        JobKey {
            seq: 1,
            job_type: 1,
        },
        &g,
        &mut ranges,
    );
    let mut backend = FakeBackend {
        resets: 0,
        answer: NativeMaskReset::NoRecording,
    };
    assert!(
        execute(
            &DeferredTiledFrameLighting,
            &plan,
            &mut ctx,
            &title,
            1,
            &mut backend
        )
        .is_err()
    );
    ctx.end_job();
}

#[test]
fn missing_selected_output_preflights_before_any_native_step() {
    let g = r350a();
    let title = world_title();
    let plan = [
        StepPlan {
            step: "mask reset",
            action: Action::Native(NativeStep::TileMaskReset),
        },
        StepPlan {
            step: "selected output",
            action: Action::Skip("unimplemented selected shader".into()),
        },
    ];
    let mut ranges = RangeRecorder::<vk::CommandBuffer>::new();
    let mut ctx = JobCtx::new(
        job(),
        JobKey {
            seq: 0,
            job_type: 1,
        },
        &g,
        &mut ranges,
    );
    let mut backend = FakeBackend {
        resets: 0,
        answer: NativeMaskReset::Recorded { groups: 4 },
    };
    let error = execute(
        &DeferredTiledFrameLighting,
        &plan,
        &mut ctx,
        &title,
        1,
        &mut backend,
    )
    .unwrap_err();
    assert!(format!("{error:#}").contains("selected output"));
    assert_eq!(backend.resets, 0);
    ctx.end_job();
}

#[test]
fn declaration_tables_decode_and_resolve() {
    for rows in [
        &decl::TILED[..],
        &decl::PREPASS[..],
        &decl::COMPOSITE[..],
        &decl::REVEAL[..],
    ] {
        decl::check(rows).unwrap();
    }
    let title = FakeTitle::default();
    let record = decl::TILED
        .iter()
        .find(|d| matches!(d.key, Key::Record(_)))
        .unwrap();
    assert_eq!(
        decl::resolve(&title, 0x1_4000_0000, record).unwrap(),
        Some(0x1_4000_0000 + PE_BIAS as u64 + 0x0B9A_AE60)
    );
    // Null cells resolve to no object.
    assert_eq!(decl::resolve(&title, 1, &decl::PREPASS[0]).unwrap(), None);
    // The reveal dispatch is the only compute-lane row.
    assert!(decl::REVEAL.iter().all(|d| d.lane == 1));
    assert!(
        decl::TILED
            .iter()
            .chain(&decl::PREPASS)
            .chain(&decl::COMPOSITE)
            .all(|d| d.lane == 0)
    );
}

struct FakeDraws(Mutex<Vec<ShadowPhase>>);

impl ShadowDepthDraws for FakeDraws {
    fn record_shadow_depth(
        &self,
        _ctx: &mut JobCtx<'_>,
        phase: &ShadowPhase,
    ) -> Result<DepthDrawOutcome> {
        self.0.lock().unwrap().push(*phase);
        Ok(DepthDrawOutcome::Recorded { draws: 12 })
    }
}

#[test]
fn shadow_map_job_hands_depth_draws_to_b2() {
    let jobs = super::native_jobs();
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].0, SHADOW_MAP_JOB_FN);
    let draws = Arc::new(FakeDraws(Mutex::new(Vec::new())));
    register_shadow_depth_draws(draws.clone());
    let g = EngineGlobals::default();
    let mut ranges = RangeRecorder::<vk::CommandBuffer>::new();
    {
        let shadow = JobRef {
            fn_va: SHADOW_MAP_JOB_FN,
            job_type: 21,
            argument: 0x5150,
            flags: 0,
            serial: 3,
        };
        let mut ctx = JobCtx::new(
            shadow,
            JobKey {
                seq: 0,
                job_type: 21,
            },
            &g,
            &mut ranges,
        );
        jobs[0].1.run(&mut ctx).unwrap();
    }
    assert_eq!(ranges.touched().collect::<Vec<_>>(), [SHADOW_MAP_RANGE]);
    let seen = draws.0.lock().unwrap();
    assert_eq!(
        *seen,
        [ShadowPhase {
            job_type: 21,
            job_fn: SHADOW_MAP_JOB_FN,
            phase_object: 0x5150,
            range: SHADOW_MAP_RANGE
        }]
    );
}
