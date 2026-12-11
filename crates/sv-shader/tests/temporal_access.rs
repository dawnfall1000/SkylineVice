//! Parent-run regressions only. Worker cargo-checks these but never executes them.
#[cfg(all(feature = "fxdb", windows, target_arch = "x86_64"))]
use sv_shader::Comp;
use sv_shader::reflect::{ReflectOptions, StorageImageFormat as F};
use sv_shader::temporal::*;
use sv_shader::{ComputeIn, Options, Stage, StageInput, StageKey};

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

/// All six actual recipes join exact depth paths without reclassifying stencil or color.
#[cfg(all(feature = "fxdb", windows, target_arch = "x86_64"))]
#[test]
#[ignore = "requires SV_TEMPORAL_STAGE_DIR; source-pinned local shader payloads"]
fn temporal_all_six_recipes_join_exact_depth_and_stencil_proofs() {
    use std::{collections::BTreeSet, fs, path::PathBuf, sync::Arc};
    use sv_shader::{DescKind, ResourcePath};
    let dir =
        PathBuf::from(std::env::var_os("SV_TEMPORAL_STAGE_DIR").expect("SV_TEMPORAL_STAGE_DIR"));
    let mut total = 0;
    for (ordinal, key, relative, effect) in [
        (2640, "75ecb14bdf0d8f10", 0, "TAA2"),
        (2646, "059d7e7f08b83d32", 0, "TAA2U"),
        (2641, "45ddedddccb53749", 1, "TAA2"),
        (2642, "89ea2e65da829983", 2, "TAA2"),
        (2644, "7266706cd550f665", 6, "TAA2"),
        (2645, "da4a429c9e924503", 8, "TAA2"),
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
        let lease = Arc::new(MountedTemporalLease::new(
            MountedTemporalReadiness {
                archive: "local reference, not live1.002".into(),
                member: "40000".into(),
                effect: effect.into(),
                technique: 0x688111f6,
                relative_recipe: relative,
                mount_generation: 1,
                readiness_publication: 1,
                stage_metadata_sha256: metadata_sha256(&input),
            },
            Arc::new(blob.clone()),
        ));
        let device = DeviceIdentity {
            epoch: 2,
            enabled_features_sha256: "a".repeat(64),
        };
        let mut canonical = BTreeSet::new();
        for bits in 0u8..if relative == 0 { 32 } else { 1 } {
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
            let selected = adapt(
                &input,
                lease.clone(),
                (relative == 0).then_some(&a),
                &Options::default(),
                &device,
            )
            .unwrap();
            assert_eq!(selected.identity().transform, "taa2-original-cfg-typed-v3");
            let expected_depth = match ordinal {
                2640 | 2646 => Some(ResourcePath::user(2, 0x70)),
                2644 => Some(ResourcePath::user(2, 0x20)),
                _ => None,
            };
            let mut depths = 0;
            let mut stencils = 0;
            for binding in selected.required_bindings() {
                let Some(proof) = &binding.format_proof else {
                    continue;
                };
                let path = &binding.descriptor.source;
                assert_eq!(&proof.source, path);
                let depth = expected_depth.as_ref() == Some(path);
                assert_eq!(
                    proof.effective_view == ViewFormatRequirement::DepthAspectFloat,
                    depth
                );
                let stencil = relative == 0
                    && (*path == ResourcePath::user(0, 0xc0)
                        || *path == ResourcePath::user(2, 0x10));
                assert_eq!(
                    proof.effective_view == ViewFormatRequirement::StencilAspectUint,
                    stencil
                );
                if depth || stencil {
                    let comp = if depth { Comp::Float } else { Comp::Uint };
                    assert_eq!(proof.comp, comp);
                    assert_eq!(proof.storage_format, None);
                    assert_eq!(proof.emitted_image_format, 0);
                    assert!(
                        matches!(binding.descriptor.kind, DescKind::SampledImage { comp: c, .. } if c == comp)
                    );
                    assert!(binding.access.descriptor_loads > 0);
                    assert!(binding.access.texel_reads > 0);
                    assert_eq!(binding.access.writes, 0);
                    assert!(
                        selected
                            .original_to_native()
                            .iter()
                            .any(|remap| remap.source == *path
                                && remap.native_set == binding.descriptor.set
                                && remap.native_binding == binding.descriptor.binding)
                    );
                    assert!(
                        selected
                            .accesses()
                            .iter()
                            .any(|access| access.set == binding.descriptor.set
                                && access.binding == binding.descriptor.binding)
                    );
                }
                depths += usize::from(depth);
                stencils += usize::from(stencil);
                if relative == 0 && *path == ResourcePath::user(2, 0x50) {
                    assert_eq!(
                        proof.effective_view,
                        ViewFormatRequirement::SourceSelectedFloat
                    );
                    assert_eq!(proof.comp, Comp::Float);
                    assert_eq!(proof.storage_format, None);
                }
                if relative == 0 && *path == ResourcePath::user(2, 0x230) {
                    assert_eq!(
                        proof.effective_view,
                        ViewFormatRequirement::Exact(F::R8Unorm)
                    );
                    assert_eq!(proof.storage_format, Some(F::R8Unorm));
                }
            }
            assert_eq!(depths, usize::from(expected_depth.is_some()));
            assert_eq!(
                stencils,
                if relative == 0 {
                    1 + usize::from(variant.entity_enabled)
                } else {
                    0
                }
            );
            total += 1;
        }
        assert_eq!(canonical.len(), if relative == 0 { 20 } else { 1 });
    }
    assert_eq!(total, 44);
}

/// Reset and optional-history source selection are independent of packed-entity canonicalization.
/// Parent-run only: actual source-pinned modules, no replacement or distributed shader payload.
#[cfg(all(feature = "fxdb", windows, target_arch = "x86_64"))]
#[test]
#[ignore = "requires SV_TEMPORAL_STAGE_DIR; source-pinned local shader payloads"]
fn temporal_optional_reset_preserves_raw_a_and_entity_dependent_cache_identity() {
    use std::{fs, path::PathBuf, sync::Arc};
    use sv_shader::ResourcePath;
    let dir =
        PathBuf::from(std::env::var_os("SV_TEMPORAL_STAGE_DIR").expect("SV_TEMPORAL_STAGE_DIR"));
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
        let lease = Arc::new(MountedTemporalLease::new(
            MountedTemporalReadiness {
                archive: "local reference, not live1.002".into(),
                member: "40000".into(),
                effect: effect.into(),
                technique: 0x688111f6,
                relative_recipe: 0,
                mount_generation: 1,
                readiness_publication: 1,
                stage_metadata_sha256: metadata_sha256(&input),
            },
            Arc::new(blob.clone()),
        ));
        let device = DeviceIdentity {
            epoch: 2,
            enabled_features_sha256: "a".repeat(64),
        };
        for entity in [false, true] {
            let mut live_a = [0u8; 208];
            live_a[0x48..0x4c].copy_from_slice(&u32::from(entity).to_le_bytes());
            live_a[0x60..0x64].copy_from_slice(&17u32.to_le_bytes());
            live_a[0xa4..0xa8].copy_from_slice(&7u32.to_le_bytes());
            let mut reset_a = live_a;
            reset_a[0x64..0x68].copy_from_slice(&0x80000000u32.to_le_bytes());
            let live = adapt(
                &input,
                lease.clone(),
                Some(&live_a),
                &Options::default(),
                &device,
            )
            .unwrap();
            let reset = adapt(
                &input,
                lease.clone(),
                Some(&reset_a),
                &Options::default(),
                &device,
            )
            .unwrap();
            assert_eq!(live.constant_a(), Some(&live_a));
            assert_eq!(reset.constant_a(), Some(&reset_a));
            assert_eq!(
                u32::from_le_bytes(reset.constant_a().unwrap()[0x64..0x68].try_into().unwrap()),
                0x80000000
            );
            assert_eq!(
                u32::from_le_bytes(reset.constant_a().unwrap()[0x60..0x64].try_into().unwrap()),
                17
            );
            for selected in [&live, &reset] {
                assert!(selected.variant().optional_history);
                let sampled = selected
                    .required_bindings()
                    .iter()
                    .find(|r| r.descriptor.source == ResourcePath::user(2, 0x50))
                    .unwrap();
                let sampled_proof = sampled.format_proof.as_ref().unwrap();
                assert_eq!(sampled_proof.comp, Comp::Float);
                assert_eq!(sampled_proof.storage_format, None);
                assert_eq!(
                    sampled_proof.effective_view,
                    ViewFormatRequirement::SourceSelectedFloat
                );
                let storage = selected
                    .required_bindings()
                    .iter()
                    .find(|r| r.descriptor.source == ResourcePath::user(2, 0x230))
                    .unwrap();
                let storage_proof = storage.format_proof.as_ref().unwrap();
                assert_eq!(storage_proof.storage_format, Some(F::R8Unorm));
                assert_eq!(
                    storage_proof.effective_view,
                    ViewFormatRequirement::Exact(F::R8Unorm)
                );
                assert_eq!(storage.access.texel_reads, 0);
            }
            let live_route = if entity {
                PackedHistoryBinding::RealUintPair
            } else {
                PackedHistoryBinding::Unused
            };
            let reset_route = if entity {
                PackedHistoryBinding::ExistingFloatBlack
            } else {
                PackedHistoryBinding::Unused
            };
            let live_publication = TemporalBindingPublication::new(1, &live_a, live_route).unwrap();
            let reset_publication =
                TemporalBindingPublication::new(2, &reset_a, reset_route).unwrap();
            live.verify_bound_a(&live_a, &live_publication).unwrap();
            reset.verify_bound_a(&reset_a, &reset_publication).unwrap();
            assert!(reset.verify_bound_a(&live_a, &live_publication).is_err());
            assert!(live.verify_bound_a(&reset_a, &reset_publication).is_err());
            assert_eq!(
                live.verify_variant(&reset_a, &reset_publication).is_ok(),
                !entity
            );
            assert_eq!(
                reset.verify_variant(&live_a, &live_publication).is_ok(),
                !entity
            );
            assert_eq!(
                live.identity().cache_sha256 == reset.identity().cache_sha256,
                !entity
            );
            assert_eq!(
                live.identity().module_sha256 == reset.identity().module_sha256,
                !entity
            );
            // Same shader manifest for entity-disabled reset/live is deliberate. Neither a
            // cache hit nor packed Unused attests optional sampled history's actual owner:
            // the recorder must re-prove real R8 vs existing-black selection from fresh A64.
            if !entity {
                assert_eq!(live.required_bindings(), reset.required_bindings());
                assert!(!reset.variant().packed_history_black);
            }
            let mut other_reset_a = reset_a;
            other_reset_a[0x64..0x68].copy_from_slice(&13u32.to_le_bytes());
            let other = adapt(
                &input,
                lease.clone(),
                Some(&other_reset_a),
                &Options::default(),
                &device,
            )
            .unwrap();
            assert_eq!(other.constant_a(), Some(&other_reset_a));
            assert_eq!(other.identity().cache_sha256, reset.identity().cache_sha256);
            let other_publication =
                TemporalBindingPublication::new(3, &other_reset_a, reset_route).unwrap();
            reset
                .verify_variant(&other_reset_a, &other_publication)
                .unwrap();
            assert!(
                reset
                    .verify_bound_a(&other_reset_a, &other_publication)
                    .is_err()
            );
            assert!(
                reset
                    .verify_variant(&other_reset_a, &reset_publication)
                    .is_err()
            );
        }
    }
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
