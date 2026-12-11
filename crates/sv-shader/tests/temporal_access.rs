//! Parent-run regressions only. Worker cargo-checks these but never executes them.
use sv_shader::reflect::{ReflectOptions, StorageImageFormat as F};
use sv_shader::temporal::*;
use sv_shader::{Comp, ComputeIn, Options, Stage, StageInput, StageKey};

fn masked_store(mask: u32, format: Option<F>) -> sv_shader::Lowered {
    let code: Vec<_> = [
        0xf40c_0201u32,
        0xfa00_0020,
        0x7e00_0280,
        0x7e02_0280,
        0x7e08_028a,
        0x7e0a_0294,
        0x7e0c_029e,
        0x7e0e_02a8,
        0xf020_0008 | mask << 8,
        0x0002_0400,
        0xbf81_0000,
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect();
    let mut i = StageInput::new(
        StageKey {
            family: 5,
            ordinal: 0,
        },
        Stage::Compute,
        &code,
    );
    i.user_sgprs = 4;
    i.compute = Some(ComputeIn {
        workgroup: [64, 1, 1],
        workitem_id_components: 1,
        ..Default::default()
    });
    let mut r = ReflectOptions::default();
    if let Some(f) = format {
        r.storage_formats.insert("USER[2]+0x20".into(), f);
        r.comp_hints.insert("USER[2]+0x20".into(), f.comp());
    }
    sv_shader::lower_with_reflection(&i, &Options::default(), &r).unwrap()
}
fn count(l: &sv_shader::Lowered, op: u16) -> usize {
    let mut at = 5;
    let mut n = 0;
    while at < l.spirv.len() {
        if l.spirv[at] as u16 == op {
            n += 1;
        }
        at += (l.spirv[at] >> 16) as usize;
    }
    n
}
#[test]
fn temporal_full_physical_r_and_rg_stores_have_no_old_texel_dependency() {
    for (f, mask) in [
        (F::R8Unorm, 1),
        (F::R16Uint, 1),
        (F::R8Uint, 1),
        (F::R32Uint, 1),
        (F::Rg8Unorm, 3),
    ] {
        let l = masked_store(mask, Some(f));
        assert_eq!(count(&l, 98), 0);
        assert_eq!(count(&l, 99), 1);
    }
}
#[test]
fn temporal_format_override_is_not_a_blanket_partial_store_read_waiver() {
    let rgba = masked_store(1, None);
    assert_eq!(count(&rgba, 98), 1);
    assert_eq!(count(&rgba, 99), 1);
    let rg_partial = masked_store(1, Some(F::Rg8Unorm));
    assert_eq!(count(&rg_partial, 98), 1);
}
#[test]
fn temporal_variant_is_raw_u32_nonzero_not_one_and_a60_remains_numeric() {
    let mut a = [0u8; 208];
    for at in [0x48, 0x64, 0x68, 0xa4] {
        a[at..at + 4].copy_from_slice(&0x80000000u32.to_le_bytes());
    }
    a[0x60..0x64].copy_from_slice(&17u32.to_le_bytes());
    let v = TemporalVariant::from_a(&a).unwrap();
    assert_eq!(
        v,
        TemporalVariant {
            entity_enabled: true,
            packed_history_black: true,
            integer_output: true,
            optional_history: true,
            current_entity_inputs: false
        }
    );
    assert_eq!(u32::from_le_bytes(a[0x60..0x64].try_into().unwrap()), 17);
    a[0x48..0x4c].fill(0);
    let v = TemporalVariant::from_a(&a).unwrap();
    assert!(!v.current_entity_inputs && !v.packed_history_black);
}

/// Actual local payload, no distributed shader. Parent runs explicitly after integration.
#[cfg(all(feature = "fxdb", windows, target_arch = "x86_64"))]
#[test]
#[ignore = "requires SV_TEMPORAL_STAGE_DIR; source-pinned local shader payloads"]
fn temporal_actual_source_matrix_variants_bindings_metadata_and_device_identity() {
    use std::{fs, path::PathBuf, sync::Arc};
    use sv_shader::{DescKind, ResourcePath};
    let dir =
        PathBuf::from(std::env::var_os("SV_TEMPORAL_STAGE_DIR").expect("SV_TEMPORAL_STAGE_DIR"));
    let mut total = 0;
    for (ordinal, key, effect) in [
        (2640, "75ecb14bdf0d8f10", "TAA2"),
        (2646, "059d7e7f08b83d32", "TAA2U"),
    ] {
        let blob = fs::read(dir.join(format!("40000-5-{ordinal}-{key}.sga"))).unwrap();
        let sga = sv_shader::harness::sga::Sga::parse(&blob).unwrap();
        let input = sv_shader::fxdb::extracted_stage_input(
            StageKey { family: 5, ordinal },
            sga.header,
            sga.code,
            None,
        )
        .unwrap();
        let identity = MountedTemporalReadiness {
            archive: "local reference, not live1.002".into(),
            member: "40000".into(),
            effect: effect.into(),
            technique: 0x688111f6,
            relative_recipe: 0,
            mount_generation: 1,
            readiness_publication: 1,
            stage_metadata_sha256: metadata_sha256(&input),
        };
        let lease = Arc::new(MountedTemporalLease::new(
            identity.clone(),
            Arc::new(blob.clone()),
        ));
        let device = DeviceIdentity {
            epoch: 2,
            enabled_features_sha256: "a".repeat(64),
        };
        let mut canonical = std::collections::BTreeSet::new();
        for bits in 0u8..32 {
            let mut a = [0u8; 208];
            for (mask, at, value) in [
                (1, 0x68, 3u32),
                (2, 0xa4, 7),
                (4, 0x48, 9),
                (8, 0x60, 11),
                (16, 0x64, 13),
            ] {
                if bits & mask != 0 {
                    a[at..at + 4].copy_from_slice(&value.to_le_bytes());
                }
            }
            let variant = TemporalVariant::from_a(&a).unwrap();
            if !canonical.insert(format!("{variant:?}")) {
                continue;
            }
            let p = adapt(
                &input,
                lease.clone(),
                Some(&a),
                &Options::default(),
                &device,
            )
            .unwrap();
            let route = if !variant.entity_enabled {
                PackedHistoryBinding::Unused
            } else if variant.packed_history_black {
                PackedHistoryBinding::ExistingFloatBlack
            } else {
                PackedHistoryBinding::RealUintPair
            };
            let publication = TemporalBindingPublication::new(1, &a, route).unwrap();
            p.verify_bound_a(&a, &publication).unwrap();
            let mut altered = a;
            altered[0x68] ^= 1; // 0->1 or3->2: only first changes variant
            let other = TemporalBindingPublication::new(2, &altered, route).unwrap();
            assert_eq!(
                p.verify_variant(&altered, &other).is_ok(),
                variant.integer_output
            );
            altered = a;
            altered[0x60..0x64].copy_from_slice(&123u32.to_le_bytes());
            let other = TemporalBindingPublication::new(3, &altered, route).unwrap();
            assert_eq!(
                p.verify_variant(&altered, &other).is_ok(),
                !variant.entity_enabled || !variant.current_entity_inputs
            );
            assert!(p.verify_bound_a(&altered, &other).is_err());
            let wrong = TemporalBindingPublication {
                constant_a_sha256: "0".repeat(64),
                ..publication.clone()
            };
            assert!(p.verify_variant(&a, &wrong).is_err());
            let wrong = TemporalBindingPublication {
                packed_history: if route == PackedHistoryBinding::RealUintPair {
                    PackedHistoryBinding::ExistingFloatBlack
                } else {
                    PackedHistoryBinding::RealUintPair
                },
                ..publication.clone()
            };
            assert!(p.verify_variant(&a, &wrong).is_err());
            let descriptors = p.required_bindings();
            assert_eq!(
                descriptors
                    .iter()
                    .filter(|r| matches!(r.descriptor.kind, DescKind::StorageImage { .. }))
                    .count(),
                4 + usize::from(variant.optional_history)
            );
            for b in descriptors {
                if matches!(b.descriptor.kind, DescKind::StorageImage { .. }) {
                    assert_eq!(b.access.texel_reads, 0);
                }
                if b.descriptor.source == ResourcePath::user(2, 0x1b0) {
                    assert!(matches!(
                        b.descriptor.kind,
                        DescKind::SampledImage {
                            comp: Comp::Float,
                            ..
                        }
                    ));
                }
            }
            let pcs = p.pc_relocations();
            assert!(pcs.windows(2).all(|w| w[0].original_pc < w[1].original_pc
                && w[0].specialized_pc < w[1].specialized_pc));
            for r in pcs {
                if let Some(target) = r.specialized_branch_target {
                    assert!(pcs.iter().any(|r| r.specialized_pc == target));
                }
            }
            assert_eq!(
                pcs.iter().filter(|r| r.black_x_substitution).count(),
                if variant.packed_history_black { 2 } else { 0 }
            );
            let mut changed = input.clone();
            changed.user_sgprs ^= 1;
            let mut changed_mount = identity.clone();
            changed_mount.stage_metadata_sha256 = metadata_sha256(&changed);
            assert!(
                adapt(
                    &changed,
                    Arc::new(MountedTemporalLease::new(changed_mount, Arc::new(()))),
                    Some(&a),
                    &Options::default(),
                    &device
                )
                .is_err()
            );
            let mut source = input.code.to_vec();
            source[0] ^= 1;
            assert!(
                adapt(
                    &StageInput {
                        code: &source,
                        ..input.clone()
                    },
                    lease.clone(),
                    Some(&a),
                    &Options::default(),
                    &device
                )
                .is_err()
            );
            let other_device = DeviceIdentity {
                epoch: 3,
                ..device.clone()
            };
            let other = adapt(
                &input,
                lease.clone(),
                Some(&a),
                &Options::default(),
                &other_device,
            )
            .unwrap();
            assert_ne!(other.identity().cache_sha256, p.identity().cache_sha256);
            let mut fresh = identity.clone();
            fresh.readiness_publication += 1;
            let other = adapt(
                &input,
                Arc::new(MountedTemporalLease::new(fresh, Arc::new(()))),
                Some(&a),
                &Options::default(),
                &device,
            )
            .unwrap();
            assert_ne!(other.identity().cache_sha256, p.identity().cache_sha256);
            total += 1;
        }
        assert_eq!(canonical.len(), 20);
    }
    assert_eq!(total, 40);
}
