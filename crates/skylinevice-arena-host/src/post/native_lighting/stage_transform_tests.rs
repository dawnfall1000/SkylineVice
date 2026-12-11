use super::*;
fn stage(f: u8, o: u32) -> StageIdentity {
    let p = PINS.iter().find(|p| (p.0, p.1) == (f, o)).unwrap();
    StageIdentity {
        family: f,
        ordinal: o,
        header_sha256: p.2,
        code_sha256: p.3,
    }
}
fn reader(effect: &str, selector: u16, variation: u16, stages: Vec<StageIdentity>) -> SelectedPass {
    SelectedPass {
        effect: effect.into(),
        mounted_publication: 1,
        selector,
        variation,
        stages,
    }
}
#[test]
fn n1_selected_complete_reader_manifest_refuses_unknown_and_admits_native_cs124() {
    let good = reader("deferred_tiled", 0, 1, vec![stage(0, 154), stage(1, 344)]);
    assert!(preflight_numeric_readers(NumericVisibility::SharedRoot, &[good]).is_ok());
    let good = reader("deferred_lighting", 11, 1, vec![stage(5, 273)]);
    let unknown = reader("material_new", 0, 0, vec![stage(1, 344)]);
    assert!(preflight_numeric_readers(NumericVisibility::SharedRoot, &[good, unknown]).is_err());
    let rt = reader("cascadeshadows_classify", 2, 1, vec![stage(5, 124)]);
    assert!(preflight_numeric_readers(NumericVisibility::RecorderPrivate, &[rt]).is_ok());
}
#[test]
fn shared_footer_only_admits_checked_uint_x_readers() {
    assert!(
        preflight_footer_readers(&[reader(
            "deferred_tiled",
            0,
            0,
            vec![stage(0, 153), stage(1, 343)]
        )])
        .is_ok()
    );
    assert!(preflight_footer_readers(&[]).is_err());
    assert!(
        preflight_footer_readers(&[reader(
            "material_new",
            0,
            0,
            vec![stage(0, 153), stage(1, 343)]
        )])
        .is_err()
    );
}

#[test]
fn n1_pipeline_identity_is_not_stride_identity() {
    let a = NumericPipelineKey {
        source: stage(1, 344),
        numeric_abi: NUMERIC_ABI,
        remap_transform: 0,
        sampled_array_capacity: 0,
        transformed_fingerprint: 0,
    };
    let mut b = a.clone();
    b.numeric_abi = 0;
    assert_ne!(a, b);
    let mut b = a.clone();
    b.source.code_sha256[3] ^= 1;
    assert_ne!(a, b);
    let mut changed = stage(1, 344);
    changed.header_sha256[0] ^= 1;
    assert!(
        preflight_numeric_readers(
            NumericVisibility::SharedRoot,
            &[reader("deferred_tiled", 0, 1, vec![stage(0, 154), changed])]
        )
        .is_err()
    );
}
#[test]
fn native_remap_uses_full_range_and_publication_not_heap_index() {
    // Same view identity but different mip/publication must not deduplicate.
    let sources = [
        Some((91u64, 4u64, 0u32)),
        None,
        Some((91, 4, 0)),
        Some((91, 4, 1)),
        Some((91, 5, 0)),
    ];
    let (table, remap) = dense_texture_remap(&sources).unwrap();
    assert_eq!(table, vec![(91, 4, 0), (91, 4, 1), (91, 5, 0)]);
    assert_eq!(remap, vec![1, 0, 1, 2, 3]);
}
#[test]
fn selected_stage_digest_sha256_known_answers() {
    assert_eq!(
        digest::sha256(b""),
        [
            0xe3, 0xb0, 0xc4, 0x42, 0x98, 0xfc, 0x1c, 0x14, 0x9a, 0xfb, 0xf4, 0xc8, 0x99, 0x6f,
            0xb9, 0x24, 0x27, 0xae, 0x41, 0xe4, 0x64, 0x9b, 0x93, 0x4c, 0xa4, 0x95, 0x99, 0x1b,
            0x78, 0x52, 0xb8, 0x55
        ]
    );
    assert_eq!(
        digest::sha256(b"abc"),
        [
            0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea, 0x41, 0x41, 0x40, 0xde, 0x5d, 0xae,
            0x22, 0x23, 0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c, 0xb4, 0x10, 0xff, 0x61,
            0xf2, 0x00, 0x15, 0xad
        ]
    );
}
