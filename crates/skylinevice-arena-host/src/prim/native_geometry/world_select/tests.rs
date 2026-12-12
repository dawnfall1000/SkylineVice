use super::super::title_mem::FakeMemory;
use super::*;
use crate::startup_effect_db::{MountedMember, decode_mode_one};
use crate::startup_effect_readiness::{PassReadiness, PassStages, TechniqueReadiness};

const PATH: &str = "platform:/shaders/v2/fxdb/sga_ps5_final.fxdb";
const IMAGE: usize = 0x20000;
const ADDRESS: usize = 0x30000;
const KIND: u8 = 8;

fn word(bytes: &mut Vec<u8>, value: u32) {
    bytes.extend(value.to_le_bytes());
}

/// One mode-one effect, no stages. The CPU catalogue retains its pass ranges
/// while readiness marks each pass unlowered (no vertex producer).
fn readiness(techniques: &[(&str, u8)]) -> Arc<EffectReadiness> {
    let mut bytes = b"SGD5".to_vec();
    bytes.extend([0; 16 + 6 * 4]); // header, shared block and stage counts
    word(&mut bytes, 1);
    bytes.extend(b"\x06world\0");
    bytes.extend([0; 4 + 6 * 4 + 0x50 + 4 * 4]); // budget, local stages, fixed data, arrays
    word(&mut bytes, techniques.len() as u32);
    let mut names = Vec::new();
    let mut first = 0;
    for &(name, count) in techniques {
        word(
            &mut bytes,
            names.len() as u32 | (first << 15) | (u32::from(count) << 24),
        );
        names.extend(name.as_bytes());
        names.push(0);
        first += u32::from(count);
    }
    word(&mut bytes, first);
    bytes.resize(bytes.len() + first as usize * 24, 0);
    bytes.extend([0; 5 * 4]); // array, local shared, declarations, parameters, side count
    word(&mut bytes, names.len() as u32);
    bytes.extend(names);
    let catalog = decode_mode_one(
        MountedMember {
            expected_path: PATH,
            opened_path: PATH,
            logical_len: bytes.len(),
            extended_stages: false,
        },
        bytes,
    )
    .unwrap();
    Arc::new(EffectReadiness::build(Arc::new(catalog), false).unwrap())
}

fn owned(ready: Arc<EffectReadiness>) -> OwnedEffect {
    OwnedEffect::from_readiness(IMAGE, ADDRESS, "world", ready).unwrap()
}

fn row(columns: &[(u8, &str)]) -> ProfileRow {
    let mut row = [0; PROFILE_COLUMNS];
    for &(column, name) in columns {
        row[usize::from(column)] = name_hash(name.as_bytes());
    }
    row
}

fn profiles(current: u8, fallback: u8) -> TechniqueProfiles {
    TechniqueProfiles {
        current: ProfileId(current),
        fallback: Some(ProfileId(fallback)),
    }
}

fn admit(effect: &OwnedEffect, rows: &[ProfileRow]) -> AdmittedProfileKeys {
    AdmittedProfileKeys::admit_at_load(effect.clone(), Arc::new(ProfileKeys::new(rows).unwrap()))
        .unwrap()
}

#[test]
fn first_hash_collision_wins_and_selector_zero_is_valid() {
    let first = "tech_54600";
    let second = "tech_58144";
    assert_ne!(first, second);
    assert_eq!(name_hash(first.as_bytes()), name_hash(second.as_bytes()));
    let effect = owned(readiness(&[(first, 1), (second, 2)]));
    let keys = admit(&effect, &[row(&[(KIND, second)])]);
    // The fallback row doesn't exist, but must never be touched after this hit.
    let selected = keys
        .select(&effect, profiles(0, 99), KIND)
        .unwrap()
        .unwrap();
    assert_eq!(selected.selector(), 0);
    assert_eq!(selected.kind(), KIND);
    assert_eq!(selected.pass_count(), 1);
    assert_eq!(selected.absolute_passes(), 0..1);
    assert_eq!(selected.material_args(0).unwrap(), (0, 0));
}

#[test]
fn fallback_is_same_column_and_does_not_depend_on_lowering() {
    let effect = owned(readiness(&[("primary", 1), ("fallback", 2)]));
    let keys = admit(
        &effect,
        &[
            row(&[(9, "primary")]),
            row(&[(KIND, "fallback"), (9, "fallback")]),
        ],
    );
    let selected = keys.select(&effect, profiles(0, 1), KIND).unwrap().unwrap();
    assert_eq!(selected.selector(), 1);
    assert_eq!(selected.absolute_passes(), 1..3);
    assert_eq!(selected.material_args(1).unwrap(), (1, 1));
    let raster = selected.raster_technique(1).unwrap();
    assert_eq!((raster.index, raster.pass), (1, 1));
    assert!(matches!(
        effect.entry().passes[0].stages,
        PassStages::Unlowered(_)
    ));
    let primary = keys.select(&effect, profiles(0, 1), 9).unwrap().unwrap();
    assert_eq!(primary.selector(), 0); // native link/compile refusal belongs to the consumer
    assert!(keys.select(&effect, profiles(0, 1), 10).unwrap().is_none());
}

#[test]
fn load_time_tail_rows_are_misses_but_invalid_profile_and_kind_are_errors() {
    let effect = owned(readiness(&[("hit", 1)]));
    let keys = admit(&effect, &[row(&[(KIND, "hit")]), row(&[])]);
    assert_eq!(
        keys.select(&effect, profiles(2, 0), KIND)
            .unwrap()
            .unwrap()
            .selector(),
        0
    );
    assert!(
        keys.select(&effect, profiles(1, 2), KIND)
            .unwrap()
            .is_none()
    );
    assert!(!keys.probe_setup(&effect, ProfileId(154), false).unwrap());
    assert!(matches!(
        keys.select(&effect, profiles(155, 0), KIND),
        Err(SelectorError::MissingProfile(ProfileId(155)))
    ));
    assert!(matches!(
        keys.select(&effect, profiles(0, 1), 20),
        Err(SelectorError::InvalidKind(20))
    ));
    assert!(matches!(
        keys.select(&effect, profiles(0, 1), 255),
        Err(SelectorError::InvalidKind(255))
    ));
    assert!(
        keys.select(&effect, TechniqueProfiles::current_only(ProfileId(1)), KIND)
            .unwrap()
            .is_none()
    );
}

#[test]
fn empty_technique_names_hash_as_stock_but_absent_profile_rows_stay_ff() {
    // Readiness rejects empty names. Exercise the zero hash directly at lookup.
    let hash = name_hash(b"");
    assert_eq!(hash, 0);
    let map = HashMap::from([(hash, 0usize)]);
    let keys = ProfileKeys::new(&[row(&[])]).unwrap();
    assert_eq!(lookup(&keys, &map, ProfileId(0), KIND).unwrap(), 0);
    let no_rows = ProfileKeys::new(&[]).unwrap();
    assert_eq!(lookup(&no_rows, &map, ProfileId(0), KIND).unwrap(), MISS);
}

#[test]
fn zero_pass_and_corrupt_ranges_never_try_fallback() {
    // The real parser rejects zero counts/bad ranges before publication. Exercise
    // the same selector policy below that boundary with synthetic typed rows.
    let mut entry = EffectReadinessEntry {
        ordinal: 0,
        name: 0..0,
        local_stages: std::array::from_fn(|_| Vec::new()),
        side_records: vec![],
        techniques: vec![
            TechniqueReadiness {
                ordinal: 0,
                word: 0,
                name: 0..0,
                passes: 0..0,
            },
            TechniqueReadiness {
                ordinal: 1,
                word: 1 << 24,
                name: 0..0,
                passes: 0..1,
            },
        ],
        passes: vec![PassReadiness {
            ordinal: 0,
            stages: PassStages::Unlowered("fixture"),
            record: 0..24,
            side_indices: [None; 4],
        }],
    };
    let zero = name_hash(b"zero");
    let hit = name_hash(b"hit");
    let map = HashMap::from([(zero, 0), (hit, 1)]);
    let keys = ProfileKeys::new(&[row(&[(KIND, "zero")]), row(&[(KIND, "hit")])]).unwrap();
    assert_eq!(lookup(&keys, &map, ProfileId(0), KIND).unwrap(), 0);
    assert_eq!(checked_technique(&entry, 0).unwrap().count, 0);
    assert!(
        select_range(&entry, &keys, &map, profiles(0, 1), KIND)
            .unwrap()
            .is_none()
    );
    assert_eq!(
        select_range(&entry, &keys, &map, profiles(1, 0), KIND)
            .unwrap()
            .unwrap()
            .selector,
        1
    );
    entry.techniques[0].word = 2 << 24;
    // The word disagrees with the linked range.
    assert_eq!(
        select_range(&entry, &keys, &map, profiles(0, 1), KIND),
        Err(SelectorError::InvalidPassRange(0))
    );
    entry.techniques[0].passes = 0..2;
    // The word now agrees, but its range overruns the effect's pass extent.
    assert_eq!(
        select_range(&entry, &keys, &map, profiles(0, 1), KIND),
        Err(SelectorError::InvalidPassRange(0))
    );
}

#[test]
fn reserved_and_larger_matched_ordinals_are_errors_not_misses_or_wraparound() {
    let names: Vec<_> = (0..=256).map(|i| format!("ordinal_{i}")).collect();
    let techniques: Vec<_> = names.iter().map(|name| (name.as_str(), 1)).collect();
    let effect = owned(readiness(&techniques));
    let keys = admit(
        &effect,
        &[
            row(&[(8, &names[254]), (9, &names[255]), (10, &names[256])]),
            row(&[(9, &names[0])]),
        ],
    );
    assert_eq!(
        keys.select(&effect, profiles(0, 1), 8)
            .unwrap()
            .unwrap()
            .selector(),
        254
    );
    assert!(matches!(
        keys.select(&effect, profiles(0, 1), 9),
        Err(SelectorError::UnrepresentableOrdinal(255))
    ));
    assert!(matches!(
        keys.select(&effect, profiles(0, 1), 10),
        Err(SelectorError::UnrepresentableOrdinal(256))
    ));
    let pass = effect.select_explicit_pass(254, 0).unwrap();
    assert_eq!(pass.material_args(), (254, 0));
    assert_eq!(pass.absolute_pass(), 254);
}

#[test]
fn signed_and_biased_kind_adapters_narrow_last() {
    assert_eq!(kind_0009b250(0), 8);
    assert_eq!(kind_0009b250(7), 15);
    assert_eq!(kind_0009b250(-1), 7);
    assert_eq!(kind_0009b250(-8), 0);
    assert_eq!(kind_0009b250(-9), 255);
    assert_eq!(kind_0009b250(0x101), 1);
    assert_eq!(kind_00301320(7, None), 15);
    assert_eq!(kind_00301320(7, Some(1 << 38)), 15);
    assert_eq!(kind_00301320(7, Some(1 << 39)), 8);
    assert_eq!(kind_00301320(-1, Some(1 << 39)), 8);
    assert_eq!(kind_00301320(i32::MAX, Some(1 << 39)), 8);
    assert_eq!(kind_00316600(7), 7);
    assert_eq!(kind_00316600(0x107), 7);
    assert_eq!(kind_00316600(-1), 255);
}

#[test]
fn setup_probe_is_current_only_at_columns_16_and_17() {
    let effect = owned(readiness(&[("setup", 1)]));
    let keys = admit(&effect, &[row(&[(17, "setup")]), row(&[(16, "setup")])]);
    assert!(!keys.probe_setup(&effect, ProfileId(0), false).unwrap());
    assert!(keys.select(&effect, profiles(0, 1), 16).unwrap().is_some());
    assert!(keys.probe_setup(&effect, ProfileId(0), true).unwrap());
    assert!(!keys.probe_setup(&effect, ProfileId(1), true).unwrap());
    assert!(!keys.probe_setup(&effect, ProfileId(2), true).unwrap());
    assert!(!keys.probe_setup(&effect, ProfileId(154), false).unwrap());
    assert!(matches!(
        keys.probe_setup(&effect, ProfileId(155), true),
        Err(SelectorError::MissingProfile(ProfileId(155)))
    ));
}

#[test]
fn explicit_selector_and_variation_are_independent_from_profile_selection() {
    let effect = owned(readiness(&[("first", 2), ("second", 3)]));
    let pass = effect.select_explicit_pass(1, 2).unwrap();
    assert!(pass.effect().same_publication(&effect));
    assert_eq!(pass.absolute_pass(), 4);
    assert_eq!(pass.material_args(), (1, 2));
    let raster = pass.raster_technique();
    assert_eq!((raster.index, raster.pass), (1, 2));
    assert!(matches!(
        effect.select_explicit_pass(1, 3),
        Err(SelectorError::InvalidVariation {
            selector: 1,
            variation: 3
        })
    ));
    assert!(matches!(
        effect.select_explicit_pass(1, 256),
        Err(SelectorError::InvalidVariation {
            selector: 1,
            variation: 256
        })
    ));
    for selector in [255, 256, 257, u32::MAX] {
        assert!(matches!(
            effect.select_explicit_pass(selector, 0),
            Err(SelectorError::InvalidSelector(invalid)) if invalid == selector
        ));
    }
    assert!(matches!(
        effect.select_explicit_pass(2, 0),
        Err(SelectorError::InvalidSelector(2))
    ));
}

#[test]
fn captured_keys_are_value_owned_and_missing_rows_are_distinct() {
    let mut mem = FakeMemory::default();
    let count = mem.g(0x120);
    let rows = mem.g(0x8a0);
    mem.put_u32(count, 1).unwrap();
    mem.put_u32(rows + 4 * 19, 0x1122_3344).unwrap();
    mem.put_u32(rows + 20 * 4, 0x5566_7788).unwrap();
    let keys = ProfileKeys::capture(&mem, count, rows).unwrap();
    mem.put_u32(count, 2).unwrap();
    mem.put_u32(rows + 4 * 19, 0).unwrap();
    assert_eq!(keys.row(ProfileId(0)).unwrap()[19], 0x1122_3344);
    assert_eq!(
        keys.row(ProfileId(1)),
        Err(SelectorError::ProfileNotAdmitted {
            id: ProfileId(1),
            admitted: 1,
        })
    );
    assert_eq!(
        keys.row(ProfileId(154)),
        Err(SelectorError::ProfileNotAdmitted {
            id: ProfileId(154),
            admitted: 1,
        })
    );
    assert_eq!(
        keys.row(ProfileId(155)),
        Err(SelectorError::MissingProfile(ProfileId(155)))
    );
    let later = ProfileKeys::capture(&mem, count, rows).unwrap();
    assert_eq!(later.row(ProfileId(1)).unwrap()[0], 0x5566_7788);
    assert!(
        ProfileKeys::new(&[[0; PROFILE_COLUMNS]; MAX_PROFILES])
            .unwrap()
            .row(ProfileId(154))
            .is_ok()
    );
    assert!(matches!(
        ProfileKeys::new(&[[0; PROFILE_COLUMNS]; MAX_PROFILES + 1]),
        Err(SelectorError::TooManyProfiles(156))
    ));
    mem.put_u32(count, 156).unwrap();
    let error = ProfileKeys::capture(&mem, count, usize::MAX).err().unwrap();
    assert_eq!(
        error.downcast_ref::<SelectorError>(),
        Some(&SelectorError::TooManyProfiles(156))
    );
}

#[test]
fn selection_retains_admitted_keys_and_qualifies_reused_effect_addresses() {
    let ready = readiness(&[("selected", 1)]);
    let weak_ready = Arc::downgrade(&ready);
    let effect = owned(ready);
    let keys = Arc::new(ProfileKeys::new(&[row(&[(KIND, "selected")])]).unwrap());
    let weak_keys = Arc::downgrade(&keys);
    let admitted = AdmittedProfileKeys::admit_at_load(effect.clone(), Arc::clone(&keys)).unwrap();
    let late = ProfileKeys::new(&[row(&[]), row(&[(KIND, "selected")])]).unwrap();
    assert!(late.row(ProfileId(1)).is_ok());
    // The later row is not joined, but its load-time FF permits fallback.
    assert_eq!(
        admitted
            .select(&effect, profiles(1, 0), KIND)
            .unwrap()
            .unwrap()
            .selector(),
        0
    );
    assert!(
        admitted
            .select(&effect, TechniqueProfiles::current_only(ProfileId(1)), KIND)
            .unwrap()
            .is_none()
    );
    let selected = admitted
        .select(&effect, profiles(0, 1), KIND)
        .unwrap()
        .unwrap();
    assert!(Arc::ptr_eq(selected.admitted_keys(), &keys));
    let reused = owned(readiness(&[("selected", 1)]));
    assert!(!selected.effect().same_publication(&reused));
    assert!(matches!(
        admitted.select(&reused, profiles(0, 1), KIND),
        Err(SelectorError::PublicationMismatch)
    ));
    assert!(matches!(
        admitted.probe_setup(&reused, ProfileId(0), false),
        Err(SelectorError::PublicationMismatch)
    ));
    assert!(matches!(
        OwnedEffect::from_readiness(IMAGE, ADDRESS, "absent", Arc::clone(&reused.readiness)),
        Err(SelectorError::MissingReadiness)
    ));
    drop((admitted, keys, effect));
    assert!(weak_ready.upgrade().is_some());
    assert!(weak_keys.upgrade().is_some());
    drop(selected);
    assert!(weak_ready.upgrade().is_none());
    assert!(weak_keys.upgrade().is_none());
}

#[test]
fn material_plan_requires_the_same_effect_publication() {
    let ready = readiness(&[("selected", 1)]);
    let effect = owned(Arc::clone(&ready));
    assert_eq!((effect.image(), effect.address()), (IMAGE, ADDRESS));
    assert!(Arc::ptr_eq(effect.readiness(), &ready));
    assert_eq!(effect.effect_ordinal(), 0);
    let mut plan = MaterialPlan {
        image: IMAGE,
        effect: ADDRESS,
        name: "world",
        readiness: ready,
        effect_ordinal: 0,
        pass_ordinal: 0,
        pass: 0x40000,
        fixed: Default::default(),
        epoch: 0,
        ops: vec![],
    };
    assert_eq!(effect.validate_material_plan(&plan), Ok(()));

    plan.effect = ADDRESS + 16;
    assert_eq!(
        effect.validate_material_plan(&plan),
        Err(SelectorError::PublicationMismatch)
    );
    plan.effect = ADDRESS;
    plan.image = IMAGE + 16;
    assert_eq!(
        effect.validate_material_plan(&plan),
        Err(SelectorError::PublicationMismatch)
    );
    plan.image = IMAGE;

    let republished = owned(readiness(&[("selected", 1)]));
    assert_eq!(republished.address(), effect.address());
    assert_eq!(republished.effect_ordinal(), effect.effect_ordinal());
    assert_eq!(
        republished.validate_material_plan(&plan),
        Err(SelectorError::PublicationMismatch)
    );

    plan.effect_ordinal = 1;
    assert_eq!(
        effect.validate_material_plan(&plan),
        Err(SelectorError::PublicationMismatch)
    );
    plan.effect_ordinal = 0;
    plan.name = "absent";
    assert_eq!(
        effect.validate_material_plan(&plan),
        Err(SelectorError::PublicationMismatch)
    );
}

#[test]
fn phase_and_overrides_restore_only_the_proved_profile_state() {
    let mut state = ProfileState::new(profiles(5, 6));
    let result = state.with_phase(Some(ProfileId(7)), |state| {
        assert_eq!(
            state.profiles(),
            TechniqueProfiles::current_only(ProfileId(7))
        );
        let early = state.with_override(ProfileId(8), |state| {
            assert_eq!(state.profiles(), profiles(8, 7));
            state.with_override(ProfileId(9), |state| {
                assert_eq!(state.profiles(), profiles(9, 8))
            });
            assert_eq!(
                state.profiles(),
                TechniqueProfiles::current_only(ProfileId(8))
            );
            Err::<(), _>("owner refusal")
        });
        assert_eq!(
            state.profiles(),
            TechniqueProfiles::current_only(ProfileId(7))
        );
        early
    });
    assert_eq!(result, Err("owner refusal"));
    assert_eq!(
        state.profiles(),
        TechniqueProfiles::current_only(ProfileId(5))
    );
    state.with_phase(None, |state| {
        assert_eq!(state.profiles().current, ProfileId(5))
    });
    assert_eq!(state.profiles(), TechniqueProfiles::startup());

    let mut state = ProfileState::new(profiles(13, 14));
    state
        .with_world_override(
            |prelude| {
                assert_eq!(prelude, TechniqueProfiles::startup());
                Ok::<_, ()>(ProfileId(15))
            },
            |state| {
                assert_eq!(state.profiles(), profiles(15, 13));
                Ok(())
            },
        )
        .unwrap();
    assert_eq!(
        state.profiles(),
        TechniqueProfiles::current_only(ProfileId(13))
    );
    state.with_registered_reset(ProfileId(18), ProfileId(19), |state| {
        assert_eq!(
            state.profiles(),
            TechniqueProfiles::current_only(ProfileId(18))
        );
    });
    assert_eq!(
        state.profiles(),
        TechniqueProfiles::current_only(ProfileId(19))
    );
}

#[test]
fn phase_begins_overwrite_the_shared_slot_and_finishers_consume_it() {
    let mut state = ProfileState::new(profiles(5, 6));
    state.begin_phase(ProfileId(7));
    assert_eq!(
        state.profiles(),
        TechniqueProfiles::current_only(ProfileId(7))
    );
    state.begin_phase(ProfileId(8));
    assert_eq!(
        state.profiles(),
        TechniqueProfiles::current_only(ProfileId(8))
    );
    state.finish_phase(); // intermediate finisher restores the second begin's incoming row
    assert_eq!(
        state.profiles(),
        TechniqueProfiles::current_only(ProfileId(7))
    );
    state.finish_phase(); // job finisher sees the consumed slot
    assert_eq!(state.profiles(), TechniqueProfiles::startup());
}

#[test]
fn no_begin_scope_consumes_an_existing_save_before_the_outer_finisher() {
    let mut state = ProfileState::new(profiles(5, 6));
    state.with_phase(Some(ProfileId(7)), |state| {
        state.with_phase(None, |state| {
            assert_eq!(
                state.profiles(),
                TechniqueProfiles::current_only(ProfileId(7))
            );
        });
        assert_eq!(
            state.profiles(),
            TechniqueProfiles::current_only(ProfileId(5))
        );
    });
    assert_eq!(state.profiles(), TechniqueProfiles::startup());

    let mut state = ProfileState::new(profiles(5, 6));
    state.finish_phase();
    assert_eq!(state.profiles(), TechniqueProfiles::startup());
}

#[test]
fn remap_only_restores_outermost_current_and_clears_fallback_on_unwind() {
    let mut state = ProfileState::new(profiles(3, 4));
    state.with_remap(Some(ProfileId(3)), |state| {
        assert_eq!(state.profiles(), profiles(3, 4))
    });
    let result = state.with_remap(Some(ProfileId(5)), |state| {
        assert_eq!(
            state.profiles(),
            TechniqueProfiles::current_only(ProfileId(5))
        );
        let inner = state.with_remap(Some(ProfileId(6)), |state| {
            assert_eq!(
                state.profiles(),
                TechniqueProfiles::current_only(ProfileId(6))
            );
            Err::<(), _>("early exit")
        });
        assert_eq!(
            state.profiles(),
            TechniqueProfiles::current_only(ProfileId(6))
        );
        inner
    });
    assert_eq!(result, Err("early exit"));
    assert_eq!(
        state.profiles(),
        TechniqueProfiles::current_only(ProfileId(3))
    );
    let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        state.with_remap(Some(ProfileId(7)), |state| {
            state.with_remap(Some(ProfileId(8)), |_| panic!("scope unwind"));
        });
    }));
    assert!(panic.is_err());
    assert_eq!(
        state.profiles(),
        TechniqueProfiles::current_only(ProfileId(3))
    );
    assert_eq!(state.subpass_depth, 0);
    assert_eq!(state.subpass_saved, None);
}

#[test]
fn subpass_and_remap_share_the_outermost_restore_in_both_nesting_orders() {
    let mut state = ProfileState::new(profiles(3, 4));
    state.with_subpass(|state| {
        assert_eq!(state.profiles(), profiles(3, 4));
        for next in [None, Some(ProfileId(3))] {
            state.with_remap(next, |state| {
                assert_eq!(state.profiles(), profiles(3, 4));
                assert_eq!(state.subpass_depth, 1);
            });
        }
        state.with_remap(Some(ProfileId(5)), |state| {
            assert_eq!(
                state.profiles(),
                TechniqueProfiles::current_only(ProfileId(5))
            );
        });
        assert_eq!(
            state.profiles(),
            TechniqueProfiles::current_only(ProfileId(5))
        );
    });
    assert_eq!(
        state.profiles(),
        TechniqueProfiles::current_only(ProfileId(3))
    );

    state.with_remap(Some(ProfileId(5)), |state| {
        state.with_subpass(|state| {
            assert_eq!(
                state.profiles(),
                TechniqueProfiles::current_only(ProfileId(5))
            );
            state.set_current_only(ProfileId(6));
        });
        assert_eq!(
            state.profiles(),
            TechniqueProfiles::current_only(ProfileId(6))
        );
    });
    assert_eq!(
        state.profiles(),
        TechniqueProfiles::current_only(ProfileId(3))
    );
}
