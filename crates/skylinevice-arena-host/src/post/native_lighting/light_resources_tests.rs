use super::super::interface::{FrameIdentity, NumericLightN1};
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
                native: Arc::new(()),
            },
            source_dimensions: [65535, 32768],
            source_mode_byte: 9,
        })
    }
    fn resource2(
        &mut self,
        _: &LightBytes,
    ) -> Result<Option<ResourceLease<Arc<()>>>, ResourceError> {
        Ok(Some(ResourceLease {
            engine_object: 23,
            publication: 4,
            domain: ResourceDomain::TypedResource2,
            native: Arc::new(()),
        }))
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
    let s = select_resources(&l, &mut owner).unwrap();
    assert!(s.resources.texture0.is_none() && s.resources.texture1.is_none());
    assert!(s.resources.resource2.is_some());
    assert_eq!(s.dimensions, [1, 1]);
    assert_eq!(s.resource_mode_byte, 1);
    assert!(owner.resolved.is_empty());
    u32_at(&mut l, 0x7c, 0x20);
    let s = select_resources(&l, &mut owner).unwrap();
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
        select_resources(&l, &mut o),
        Err(ResourceError::SelectedResourceUnavailable { object: 17 })
    ));
}
#[test]
fn null_object_still_performs_nonzero_tree_cpu_lookup() {
    let mut l = light();
    u32_at(&mut l, 0x7c, 0x20);
    u64_at(&mut l, 0x2a0, 19);
    let mut o = Owner::default();
    let s = select_resources(&l, &mut o).unwrap();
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
            let selected = select_resources(&light, &mut Owner::default()).unwrap();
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
