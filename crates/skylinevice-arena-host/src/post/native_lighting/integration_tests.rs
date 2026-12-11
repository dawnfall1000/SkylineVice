use super::*;

fn selection(expected: Vec<(Site, Kind)>) -> Selection {
    Selection {
        frame: FrameIdentity {
            view: 3,
            selected_scene_row: 19,
            publication: 41,
        },
        camera: super::super::light_numeric::Camera {
            axis: [0., 0., 1., 0.],
            origin: [0.; 4],
        },
        globals: Default::default(),
        title: super::super::title::LightingSnapshot {
            legacy_intensity: Some(0.),
            cascade_view: 1,
            classifier_owner: 1,
            classifier_async: 1,
            scene_flags: 5,
            aux_record_ready: true,
            ..Default::default()
        },
        legacy: false,
        tiled: true,
        shadow: ShadowPath::AsyncReveal,
        ray_path: RayPath::OffByTitle,
        gi_selected: false,
        expected,
        unsupported: vec![],
        processing: vec![],
        directional_source: None,
    }
}
fn site(range: sv_frame::frame_graph::RangeId, sequence: u32) -> Site {
    Site {
        range,
        sequence,
        substep: 0,
    }
}
fn selected_sites() -> Vec<(Site, Kind)> {
    vec![
        (site(70, 86), Kind::Tiled),
        (
            Site {
                range: 70,
                sequence: 86,
                substep: 1,
            },
            Kind::Initialize,
        ),
        (site(70, 87), Kind::Classify),
        (site(82, 275), Kind::Reveal),
    ]
}
#[test]
fn integrated_source_order_preserves_independent_legacy_and_tiled() {
    let mut actual = selected_sites();
    actual.insert(0, (site(68, 20), Kind::Legacy));
    let mut s = selection(actual.clone());
    s.legacy = true;
    s.title.legacy_intensity = Some(1.);
    s.title.legacy_body_enable = 1;
    assert!(validate_plan(&s, &actual).is_ok());
    assert!(validate_plan(&s, &actual[1..]).is_err());
    s.legacy = false;
    assert!(validate_plan(&s, &actual).is_err());
}
#[test]
fn integrated_shadow_requires_initialization_classification_and_real_consumer() {
    let actual = selected_sites();
    let mut s = selection(actual.clone());
    s.shadow = ShadowPath::AsyncReveal;
    assert!(validate_plan(&s, &actual).is_ok());
    let omitted = vec![actual[0], actual[1], actual[3]];
    s.expected = omitted.clone();
    assert!(validate_plan(&s, &omitted).is_err());
    let reversed = vec![
        actual[0],
        (actual[1].0, Kind::Classify),
        (actual[2].0, Kind::Initialize),
        actual[3],
    ];
    s.expected = reversed.clone();
    assert!(validate_plan(&s, &reversed).is_err());
}
#[test]
fn integrated_source_site_wrong_range_duplicate_and_order_refuse() {
    let mut s = selection(vec![(site(82, 20), Kind::Legacy)]);
    s.legacy = true;
    assert!(validate_plan(&s, &s.expected).is_err());
    let actual = vec![
        (site(69, 34), Kind::Processing),
        (site(69, 34), Kind::Processing),
    ];
    let s = selection(actual.clone());
    assert!(validate_plan(&s, &actual).is_err());
}
#[test]
fn integrated_selected_unsupported_is_not_documentation_only_completion() {
    for feature in [
        Unsupported::RtLaser,
        Unsupported::LegacyTail,
        Unsupported::RasterComposite,
        Unsupported::CascadeRasterSetup,
        Unsupported::ContextImFullscreen,
        Unsupported::ZeroLightClassifierWithoutNumericOwner,
        Unsupported::ForeignQueueTransfer,
    ] {
        let mut s = selection(vec![]);
        s.unsupported.push(feature);
        assert!(validate_plan(&s, &[]).is_err());
    }
    let mut s = selection(vec![]);
    s.shadow = ShadowPath::RasterComposite;
    assert!(validate_plan(&s, &[]).is_err());
}
#[test]
fn integrated_directional_not_replaced_by_reveal_or_forced_off() {
    let mut actual = selected_sites();
    actual[3] = (site(82, 275), Kind::Directional);
    let mut s = selection(actual.clone());
    s.shadow = ShadowPath::AsyncOther;
    s.title.scene_flags = 1;
    assert!(validate_plan(&s, &actual).is_ok());
    s.shadow = ShadowPath::OffByTitle;
    assert!(validate_plan(&s, &actual).is_err());
}
#[test]
fn integrated_accepted_prefix_is_not_complete_history_submission() {
    assert!(require_accepted(GenerationStatus::Recording).is_err());
    assert!(require_accepted(GenerationStatus::Aborted).is_err());
    assert!(require_accepted(GenerationStatus::Pending).is_ok());
    assert!(require_accepted(GenerationStatus::Retired).is_ok());
}
#[test]
fn integrated_manifest_cannot_hide_actual_reader_or_change_mount() {
    use super::super::interface::{SelectedPass, StageIdentity};
    let a = SelectedPass {
        effect: "cascadeshadows_classify".into(),
        mounted_publication: 7,
        selector: 2,
        variation: 1,
        stages: vec![StageIdentity {
            family: 5,
            ordinal: 124,
            header_sha256: [1; 32],
            code_sha256: [2; 32],
        }],
    };
    let b = SelectedPass {
        effect: a.effect.clone(),
        mounted_publication: 8,
        selector: 2,
        variation: 1,
        stages: a.stages.clone(),
    };
    assert!(require_readers(std::slice::from_ref(&a), &[&a]).is_ok());
    assert!(require_readers(&[], &[&a]).is_err());
    assert!(require_readers(std::slice::from_ref(&a), &[&b]).is_err());
    assert!(require_readers(std::slice::from_ref(&a), &[&a, &a]).is_ok());
}
#[test]
fn integrated_history_preflight_foreign_stale_and_abort_preserve_banks() {
    use super::super::worklists::SortedWorklistInput;
    let input = SortedWorklistInput {
        max_z_plus_r: 1.,
        lights: &[],
    };
    let mut history = LightHistory::new();
    let other = LightHistory::new();
    let a = history.prepare(&input).unwrap();
    let b = history.prepare(&input).unwrap();
    assert!(other.validate_pending(&a).is_err());
    assert!(history.validate_pending(&a).is_ok());
    history.abort(a);
    assert_eq!(history.version(), 0);
    assert_eq!(history.parity(), 0);
    history.commit(b).unwrap();
    assert_eq!(history.version(), 1);
    let stale = history.prepare(&input).unwrap();
    let current = history.prepare(&input).unwrap();
    history.commit(current).unwrap();
    assert!(history.validate_pending(&stale).is_err());
}
#[test]
fn integrated_abort_does_not_commit_or_claim_recorded_work() {
    let mut transaction = PreparedFrame {
        selection: selection(vec![]),
        accepted_state: Arc::new(()),
        accepted_version: 0,
        cpu: None,
        dependencies: vec![],
        scene13: None,
        history: None,
        operations: VecDeque::new(),
        initialized: None,
        arguments: None,
        receipts: vec![],
        shadow_outputs: vec![],
        processing_outputs: vec![],
        legacy_outputs: vec![],
        infinite_count: None,
        poisoned: false,
        next_hook: 0,
    };
    transaction.abort();
    assert!(
        transaction.poisoned && transaction.receipts.is_empty() && transaction.history.is_none()
    );
}
#[test]
fn integrated_enabled_gi_and_trinity_require_real_service_receipts() {
    use super::super::record::DependencyRole::*;
    assert!(require_service_roles(RayPath::OffByTitle, true, &[]).is_err());
    assert!(
        require_service_roles(RayPath::TrinityBvh8, false, &[RayScene(RayPath::BaseBvh4)]).is_err()
    );
    assert!(
        require_service_roles(
            RayPath::TrinityBvh8,
            true,
            &[RayScene(RayPath::TrinityBvh8), GiOutput(7)]
        )
        .is_ok()
    );
    assert!(
        require_service_roles(
            RayPath::BaseBvh4,
            true,
            &[RayScene(RayPath::BaseBvh4), GiOutput(9)]
        )
        .is_ok()
    );
}
#[test]
fn integrated_hook_factory_reuses_s5_registry_order_and_no_fabricated_receipt() {
    struct Bridge;
    impl SelectedFrameHooks for Bridge {
        fn record_lighting(
            &self,
            _: Hook,
            _: &mut sv_frame::frame_graph::JobCtx<'_>,
        ) -> Result<HookReceipt> {
            anyhow::bail!("fixture has no real selected frame")
        }
    }
    let passes = native_passes_for(Arc::new(Bridge));
    let ids: Vec<_> = passes.iter().map(|p| p.id().0).collect();
    assert_eq!(
        ids,
        [
            "MV-06", "MV-07", "MV-08", "MV-08", "MV-09", "MV-15", "MV-16"
        ]
    );
    assert_eq!(
        passes.iter().map(|p| p.range()).collect::<Vec<_>>(),
        [68, 69, 70, 70, 71, 81, 82]
    );
    assert!(
        passes
            .iter()
            .all(|p| p.gate(&Default::default()) == sv_frame::frame_graph::Gate::Run)
    );
    assert!(Hook::Tiled.contains(Site {
        range: 70,
        sequence: 86,
        substep: 0
    }));
    assert!(!Hook::Classification.contains(Site {
        range: 70,
        sequence: 86,
        substep: 0
    }));
    assert!(Hook::Classification.contains(Site {
        range: 70,
        sequence: 87,
        substep: 0
    }));
}
#[test]
fn integrated_snapshot_cannot_omit_cascade_context_or_select_fake_shadow_off() {
    let sites = selected_sites();
    let mut s = selection(sites.clone());
    s.title.cascade_enable = 1;
    assert!(validate_plan(&s, &sites).is_err());
    let mut s = selection(sites.clone());
    let slot =
        sv_frame::frame_graph::EngineGlobals::slot(super::super::select::CONTEXT_RECORD_COUNT)
            .unwrap();
    s.globals.cells[slot] = 1;
    assert!(validate_plan(&s, &sites).is_err());
    let mut s = selection(sites.clone());
    s.shadow = ShadowPath::OffByTitle;
    assert!(validate_plan(&s, &sites).is_err());
    let mut s = selection(sites.clone());
    s.title.classifier_owner = 0;
    s.title.classifier_async = 0;
    assert!(validate_plan(&s, &sites).is_err());
    let mut s = selection(sites.clone());
    s.tiled = false;
    assert!(validate_plan(&s, &sites).is_err());
}

// Deliberately opt-in regressions for independently reviewed defects in3521dd4e.
// These assert the REQUIRED behavior, not the current erroneous behavior. They
// were compiled, never executed by the review worker. See cross-family-review.md.
#[test]
#[ignore = "R1: existing group anchors do not preserve source hook placement"]
fn review_hooks_must_run_at_actual_mainview_source_sites() {
    use crate::native_mainview::plan::anchor_seq;
    use sv_frame::frame_graph::PassId;
    for (hook, source_sequence) in [
        (Hook::Tiled, 86),
        (Hook::Classification, 87),
        (Hook::Composite, 147),
        (Hook::Reveal, 275),
    ] {
        let actual = anchor_seq(PassId(hook.pass().0));
        assert_eq!(actual, Some(source_sequence), "misplaced {hook:?}");
    }
}

#[test]
#[ignore = "R1: registering MV-08 currently swallows unrelated GI/probe rows"]
fn review_lighting_registration_must_not_own_unrelated_gi_rows() {
    use crate::native_mainview::plan::{Step, plan};
    use sv_frame::frame_graph::PassId;
    let steps = plan(&Default::default(), &|id| id == PassId("MV-08")).unwrap();
    // Source row54 is RecordIndirectLightProbeComputeSequence. The lighting
    // hook claims only the tiled/classification call sites, not that producer.
    assert!(
        steps.iter().any(|s| matches!(s, Step::Unowned { seq: 54 })),
        "unrelated probe producer was silently swallowed by lighting registration"
    );
}

#[test]
// Corrected required-behavior regression (parent executes).
fn review_legacy_body_gate_must_not_be_replaced_by_intensity() {
    use super::super::title::{Addr, LightingSnapshot, fake::FakeTitle};
    let mut title = FakeTitle::default();
    let settings = 0x10000;
    title.put_u64(Addr::Global(0x0D7000F0), settings);
    title.put_f32(Addr::Ptr(settings + 0x60), 1.0);
    title.put_u8(Addr::Ptr(settings + 120), 0);
    let captured = LightingSnapshot::capture(&title).unwrap();
    assert!(
        matches!(
            super::super::select::legacy_lighting(&captured),
            super::super::select::LegacyLighting::Off { .. }
        ),
        "019850A0:325 skips the child draw path when byte+120 !=1"
    );
}

#[test]
// Corrected required-behavior regression (parent executes).
fn review_source_off_ranges_must_reject_manufactured_processing() {
    for extra in [site(69, 34), site(71, 147)] {
        let mut actual = selected_sites();
        actual.push((extra, Kind::Processing));
        actual.sort_by_key(|(site, _)| *site);
        let selected = selection(actual.clone());
        assert!(
            validate_plan(&selected, &actual).is_err(),
            "source-off range{} admitted real processing work",
            extra.range
        );
    }
}

#[test]
// Corrected required-behavior regression (parent executes).
fn review_classifier_wrong_hook_must_fail_whole_plan_admission() {
    let mut actual = selected_sites();
    actual[2].0 = site(71, 147);
    let selected = selection(actual.clone());
    assert!(
        validate_plan(&selected, &actual).is_err(),
        "classification belongs to source row87/range70, not source-off composite"
    );
}

#[test]
// Corrected required-behavior regression (parent executes).
fn review_directional_plan_must_admit_argument_production_order() {
    let mut actual = selected_sites();
    actual[1].1 = Kind::Classify;
    actual[2].1 = Kind::Initialize;
    actual[3].1 = Kind::Directional;
    let mut selected = selection(actual.clone());
    selected.shadow = ShadowPath::AsyncOther;
    selected.title.scene_flags = 1;
    assert!(
        validate_plan(&selected, &actual).is_err(),
        "directional branch admitted classifier before its real initialization"
    );
}
