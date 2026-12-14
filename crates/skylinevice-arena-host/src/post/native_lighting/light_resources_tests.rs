use super::super::interface::{FrameIdentity, NumericLightN1};
use super::super::light_numeric::test_inputs;
use super::*;
use std::sync::Arc;
fn light() -> LightBytes {
    LightBytes(Box::new([0; 976]))
}
fn u64_at(l: &mut LightBytes, n: usize, v: u64) {
    l.0[n..n + 8].copy_from_slice(&v.to_le_bytes());
}
fn u32_at(l: &mut LightBytes, n: usize, v: u32) {
    l.0[n..n + 4].copy_from_slice(&v.to_le_bytes());
}
#[derive(Default)]
struct Owner {
    resolved: Vec<u64>,
    lookups: usize,
    unavailable: bool,
}
impl SourceResources<Arc<()>> for Owner {
    fn lookup_resident(&mut self, _: u32, _: u64) -> Result<bool, ResourceError> {
        self.lookups += 1;
        Ok(true)
    }
    fn resolve_view(&mut self, object: u64) -> Result<ObjectView<Arc<()>>, ResourceError> {
        self.resolved.push(object);
        if self.unavailable {
            return Err(ResourceError::SelectedResourceUnavailable { object });
        }
        Ok(ObjectView {
            resource: ResourceLease {
                engine_object: object,
                publication: 999,
                domain: ResourceDomain::SampledView,
                resource2: None,
                native: Arc::new(()),
            },
            source_dimensions: [65535, 32768],
            source_mode_byte: 9,
        })
    }
    fn resource2_snapshot(&mut self) -> Result<Resource2Snapshot<Arc<()>>, ResourceError> {
        Ok(scene())
    }
}
fn scene() -> Resource2Snapshot<Arc<()>> {
    Resource2Snapshot {
        frame: frame(),
        scene_identity: 22,
        scene_publication: 4,
        enabled_bits: 1,
        scene_present: true,
        base_published: true,
        scheduler_buffer_indices: [0, 1],
        override_rows: vec![],
        slots: vec![Some(ResourceLease {
            engine_object: 23,
            publication: 77,
            domain: ResourceDomain::AccelerationPointer16,
            resource2: Some(Resource2Provenance {
                scene_identity: 22,
                scene_publication: 4,
                slot: Resource2Slot::Base,
            }),
            native: Arc::new(()),
        })],
    }
}
#[test]
fn exact_source_gates_and_dimensions() {
    let mut l = light();
    let mut owner = Owner::default();
    u64_at(&mut l, 0x2a8, 11);
    u64_at(&mut l, 0x2b0, 12);
    u64_at(&mut l, 0x2a0, 13);
    u64_at(&mut l, 0x298, 14);
    let s = select_resources(
        &l,
        &mut owner,
        &scene(),
        frame(),
        &test_inputs::environment(),
    )
    .unwrap();
    assert!(s.resources.texture0.is_none() && s.resources.texture1.is_none());
    assert!(s.resources.resource2.is_some());
    assert_eq!(s.dimensions, [1, 1]);
    assert_eq!(s.resource_mode_byte, 1);
    assert!(owner.resolved.is_empty());
    u32_at(&mut l, 0x7c, 0x20);
    let s = select_resources(
        &l,
        &mut owner,
        &scene(),
        frame(),
        &test_inputs::environment(),
    )
    .unwrap();
    assert_eq!(owner.resolved, [11, 12]);
    assert_eq!(owner.lookups, 1);
    assert_eq!(s.dimensions, [65535, 32768]);
    assert_eq!(s.resource_mode_byte, 9);
    assert_eq!(s.resources.texture0.as_ref().unwrap().engine_object, 11);
    let weak = Arc::downgrade(&s.resources.texture1.as_ref().unwrap().native);
    assert!(weak.upgrade().is_some());
    drop(s);
    assert!(weak.upgrade().is_none());
}
#[test]
fn selected_missing_view_is_error_not_absence() {
    let mut l = light();
    u32_at(&mut l, 0x7c, 0x20);
    u64_at(&mut l, 0x2a8, 17);
    u32_at(&mut l, 0x2b8, 1);
    let mut o = Owner {
        unavailable: true,
        ..Owner::default()
    };
    assert!(matches!(
        select_resources(&l, &mut o, &scene(), frame(), &test_inputs::environment()),
        Err(ResourceError::SelectedResourceUnavailable { object: 17 })
    ));
}
#[test]
fn null_object_still_performs_nonzero_tree_cpu_lookup() {
    let mut l = light();
    u32_at(&mut l, 0x7c, 0x20);
    u64_at(&mut l, 0x2a0, 19);
    let mut o = Owner::default();
    let s = select_resources(&l, &mut o, &scene(), frame(), &test_inputs::environment()).unwrap();
    assert_eq!(o.lookups, 1);
    assert!(s.resources.texture1.is_none());
    assert_eq!(s.dimensions, [1, 1]);
}
fn frame() -> FrameIdentity {
    FrameIdentity {
        view: 3,
        selected_scene_row: 42,
        publication: 7,
    }
}
fn batch(n: usize) -> PreparedLightBatch<(), ()> {
    let record = NumericLightN1 {
        words_00_2f: [1; 12],
        scalar_30_u8: 128,
        words_34_4b: [2; 6],
        scalar_4c_u8: 129,
        words_50_5f: [3; 4],
        scalar_60_u8: 130,
        words_64_1ff: [4; 103],
    };
    PreparedLightBatch {
        frame: frame(),
        title_light_ids: vec![0; n],
        numeric: vec![record; n],
        resources: (0..n)
            .map(|_| LightResources {
                texture0: None,
                texture1: None,
                resource2: None,
            })
            .collect(),
        depth_bins_and_footer: Box::new([0x55; 0x1002]),
        flags_a: [3; 12],
        flags_b: [7; 12],
        proxies: std::array::from_fn(|_| vec![]),
        max_depth_bits: 1f32.to_bits(),
        consumer_manifest: vec![],
        history: (),
    }
}
fn targets() -> [UploadTarget<Arc<()>>; 4] {
    let roles = [
        UploadRole::LightRecordsD6ff2f0,
        UploadRole::BinsD6ff2e8,
        UploadRole::FlagsB9aab20,
        UploadRole::FlagsB9aab28,
    ];
    std::array::from_fn(|i| UploadTarget {
        scope: BindingScope::RecorderPrivate,
        role: roles[i],
        bytes: LeasedBytes {
            engine_root: i as u64 + 1,
            publication: 91,
            range: 0..[384 * 512, 4100, 48, 48][i],
            native: Arc::new(()),
        },
        frame: frame(),
        allocation_identity: i as u64 + 1,
        child_alias_allocation_identity: i as u64 + 1,
        child_alias_publication: 91,
    })
}
#[test]
fn transfer_ranges_never_include_uncopied_halfword() {
    let t = targets();
    let proof = unsafe { SharedN1Admission::from_private_preflight(frame(), &[]) };
    for n in [0, 1, 32, 33, 41, 42, 384] {
        let b = batch(n);
        let p = prepare_uploads(&b, &t, UploadAdmission::PrivateChecked(&proof)).unwrap();
        assert_eq!(p.writes[0].range, 0..n as u64 * 512);
        assert_eq!(p.writes[1].range, 0..0x1002);
        assert_eq!(p.writes[1].contents.len(), 0x1002);
        assert_eq!(p.writes[2].range, 0..0x30);
        assert_eq!(p.writes[3].range, 0..0x30);
        assert_eq!(p.writes[0].contents.len(), n * 512);
        if n > 0 {
            assert_eq!(&p.writes[0].contents[0x30..0x34], &128u32.to_le_bytes());
        }
    }
}
#[test]
fn private_proof_cannot_publish_shared_root() {
    let mut t = targets();
    for t in &mut t {
        t.scope = BindingScope::SharedRoot;
    }
    let b = batch(1);
    let proof = unsafe { SharedN1Admission::from_private_preflight(frame(), &[]) };
    assert!(matches!(
        prepare_uploads(&b, &t, UploadAdmission::SharedRoot(&proof)),
        Err(ResourceError::IncompleteConsumerPreflight)
    ));
}
#[test]
fn alias_frame_capacity_and_root_checks_are_transactional() {
    let b = batch(1);
    let proof = unsafe { SharedN1Admission::from_private_preflight(frame(), &[]) };
    for case in 0..5 {
        let mut t = targets();
        match case {
            0 => t[0].bytes.range.end = 512,
            1 => t[1].bytes.range.end = 4097,
            2 => t[2].child_alias_allocation_identity = 777,
            3 => t[3].child_alias_publication = 2,
            _ => t[1].frame.view = 100,
        }
        assert!(prepare_uploads(&b, &t, UploadAdmission::PrivateChecked(&proof)).is_err());
    }
}

#[test]
fn actual_presence_branch_does_not_change_quantization() {
    use super::super::light_numeric::quantize_scalar;
    for (value, expected) in [(2.0, 255), (-1.0, 0), (f32::NAN, 0), (-0.0, 0), (0.5, 128)] {
        let mut light = light();
        light.0[0x324..0x328].copy_from_slice(&value.to_le_bytes());
        u64_at(&mut light, 0x2a8, 17);
        u32_at(&mut light, 0x2b8, 1);
        for present in [false, true] {
            u32_at(&mut light, 0x7c, if present { 0x20 } else { 0 });
            let selected = select_resources(
                &light,
                &mut Owner::default(),
                &scene(),
                frame(),
                &test_inputs::environment(),
            )
            .unwrap();
            assert_eq!(selected.resources.texture0.is_some(), present);
            assert_eq!(quantize_scalar(light.f32(0x324)), expected);
        }
    }
}
#[test]
fn preflight_manifest_cannot_be_substituted_after_validation() {
    let t = targets();
    let mut b = batch(1);
    let proof = unsafe { SharedN1Admission::from_private_preflight(frame(), &[]) };
    b.consumer_manifest.push(SelectedPass {
        effect: "new-reader".into(),
        mounted_publication: 7,
        selector: 0,
        variation: 0,
        stages: vec![],
    });
    assert!(matches!(
        prepare_uploads(&b, &t, UploadAdmission::PrivateChecked(&proof)),
        Err(ResourceError::IncompleteConsumerPreflight)
    ));
}

#[test]
fn resource2_gates_profile_and_last_matching_override_use_real_banks() {
    let mut l = light();
    u64_at(&mut l, 0x340, 123);
    u32_at(&mut l, 0x7c, 0x100);
    let mut env = test_inputs::environment();
    env.profile_c167119 = 1;
    fn add(s: &mut Resource2Snapshot<Arc<()>>, slot: Resource2Slot) {
        let i = match slot {
            Resource2Slot::Base => 0,
            Resource2Slot::Profile100 => 1,
            Resource2Slot::Profile80 => 2,
            Resource2Slot::LightOverride(n) => 3 + n as usize,
        };
        s.slots.resize_with(s.slots.len().max(i + 1), || None);
        s.slots[i] = Some(ResourceLease {
            engine_object: 23 + i as u64,
            publication: 77,
            domain: ResourceDomain::AccelerationPointer16,
            resource2: Some(Resource2Provenance {
                scene_identity: s.scene_identity,
                scene_publication: s.scene_publication,
                slot,
            }),
            native: Arc::new(()),
        });
    }
    let mut s = scene();
    add(&mut s, Resource2Slot::Profile100);
    let selected = select_resource2(&l, &s, frame(), &env).unwrap().unwrap();
    assert_eq!(selected.resource2.unwrap().slot, Resource2Slot::Profile100);
    for gate in 0..3 {
        let mut s = scene();
        add(&mut s, Resource2Slot::Profile100);
        match gate {
            0 => s.enabled_bits = 2,
            1 => s.scene_present = false,
            _ => s.base_published = false,
        };
        assert!(select_resource2(&l, &s, frame(), &env).unwrap().is_none());
    }
    for flags in [0, 2, 4, 6, 0x20] {
        let mut s = scene();
        s.override_rows = vec![
            Resource2Override {
                active: [1, 0],
                light_key: 123,
            },
            Resource2Override {
                active: [1, 1],
                light_key: 999,
            },
            Resource2Override {
                active: [0, 1],
                light_key: 123,
            },
            Resource2Override {
                active: [1, 0],
                light_key: 123,
            },
        ];
        for n in 0..4 {
            add(&mut s, Resource2Slot::LightOverride(n));
        }
        add(&mut s, Resource2Slot::Profile100);
        env.cpu_thread_flags = flags;
        let selected = select_resource2(&l, &s, frame(), &env).unwrap().unwrap();
        assert_eq!(
            selected.resource2.unwrap().slot,
            Resource2Slot::LightOverride(if flags & 0x26 == 0 { 3 } else { 2 })
        );
    }
}
#[test]
fn resource2_missing_selected_is_not_absent_and_owner_identity_is_checked() {
    let mut l = light();
    u32_at(&mut l, 0x7c, 0x80);
    let mut env = test_inputs::environment();
    env.profile_c16711a = 1;
    assert!(matches!(
        select_resource2(&l, &scene(), frame(), &env),
        Err(ResourceError::Resource2SlotUnavailable(
            Resource2Slot::Profile80
        ))
    ));
    env.profile_c16711a = 2; // other bits alone do not enable profile selection
    let selected = select_resource2(&l, &scene(), frame(), &env)
        .unwrap()
        .unwrap();
    assert_eq!(selected.resource2.unwrap().slot, Resource2Slot::Base);
    let weak = Arc::downgrade(&selected.native);
    drop(selected);
    assert!(weak.upgrade().is_none());
    for corrupt in 0..4 {
        let mut s = scene();
        let r = s.slots[0].as_mut().unwrap();
        match corrupt {
            0 => r.resource2.as_mut().unwrap().scene_publication += 1,
            1 => r.resource2.as_mut().unwrap().slot = Resource2Slot::Profile100,
            2 => r.domain = ResourceDomain::SampledView,
            _ => s.frame.publication += 1,
        };
        assert!(select_resource2(&l, &s, frame(), &env).is_err());
    }
    let mut s = scene();
    s.slots[0].as_mut().unwrap().domain = ResourceDomain::SampledT32;
    assert_eq!(
        select_resource2(&l, &s, frame(), &env)
            .unwrap()
            .unwrap()
            .domain,
        ResourceDomain::SampledT32
    );
}
#[test]
fn resource2_invalid_selected_scheduler_bank_is_an_error_not_an_index() {
    let mut s = scene();
    s.override_rows = vec![Resource2Override {
        active: [1, 1],
        light_key: 0,
    }];
    s.scheduler_buffer_indices = [-1, 2];
    let mut env = test_inputs::environment();
    assert!(matches!(
        select_resource2(&light(), &s, frame(), &env),
        Err(ResourceError::InvalidResource2Buffer(-1))
    ));
    let mut s = scene();
    s.override_rows = vec![Resource2Override {
        active: [1, 1],
        light_key: 0,
    }];
    s.scheduler_buffer_indices = [0, 2];
    env.cpu_thread_flags = 0x20;
    assert!(matches!(
        select_resource2(&light(), &s, frame(), &env),
        Err(ResourceError::InvalidResource2Buffer(2))
    ));
}
