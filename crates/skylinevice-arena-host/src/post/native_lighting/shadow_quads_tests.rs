use super::*;
fn row() -> SceneQuad {
    SceneQuad {
        corners: [
            [-2.0, -1.0, 4.0, 2.0],
            [3.0, -1.0, 4.0, 2.0],
            [3.0, 2.0, 4.0, 2.0],
            [-2.0, 2.0, 4.0, 2.0],
        ],
    }
}
fn policy() -> QuadPolicy {
    QuadPolicy {
        camera_origin: [11.0, -5.0, 2.0, 0.0],
        scene_direction: [0.0, 0.0, 1.0, 0.0],
        cosine: 1.0,
        sine: 0.0,
    }
}
#[test]
fn shadow_ray_radius_uses_unscaled_squared_length_and_preserves_multiply_order() {
    let mixed = [0.35f32, -0.7, 1.3, 0.2];
    let inverse = refined_rsqrt(dot3(mixed, mixed));
    let expected = mixed.map(|v| (v * 3.0) * inverse);
    assert_eq!(
        expanded_ray(mixed, 3.0).map(f32::to_bits),
        expected.map(f32::to_bits)
    );
    let wrong = normalize(mul(mixed, 3.0));
    assert_ne!(
        expanded_ray(mixed, 3.0).map(f32::to_bits),
        wrong.map(f32::to_bits)
    );
}
#[test]
fn shadow_quad_four_numeric_planes_and_64_byte_upload() {
    let quad = build_quad(row(), policy());
    let encoded = bytes(&[quad]);
    assert_eq!(encoded.len(), 64);
    for p in quad.planes {
        let n = p.map(f32::from_bits);
        assert!(((n[0] * n[0] + n[1] * n[1]) + n[2] * n[2] - 1.0).abs() < 0.00001);
    }
    for i in 0..4 {
        let p = quad.planes[i].map(f32::from_bits);
        let v = row().corners[i];
        let origin = policy().camera_origin;
        let residual = (p[0] * (v[0] - origin[0]) + p[1] * (v[1] - origin[1]))
            + p[2] * (v[2] - origin[2])
            + p[3];
        assert!(residual.abs() < 0.00001);
    }
    assert_eq!(&encoded[..4], &quad.planes[0][0].to_le_bytes());
}
#[test]
fn shadow_quad_append_clamp_and_empty() {
    assert!(build_quads(&[], policy()).is_empty());
    let mut rows = vec![row(); 351];
    rows[0].corners[0][0] = -3.0;
    let quads = build_quads(&rows, policy());
    assert_eq!(quads.len(), 350);
    assert_eq!(quads[0], build_quad(rows[0], policy()));
    assert_eq!(quads[349], build_quad(rows[349], policy()));
    assert_eq!(bytes(&quads).len(), 22400);
}
#[test]
fn shadow_plane_nan_predicate_and_zero_radius_not_faked() {
    assert!(unordered_or_not_less(f32::NAN, 0.0));
    assert!(unordered_or_not_less(0.0, f32::NAN));
    assert!(!unordered_or_not_less(-1.0, 0.0));
    assert!(unordered_or_not_less(0.0, 0.0));
    let mut r = row();
    r.corners[1][3] = 0.0;
    assert!(
        build_quad(r, policy())
            .planes
            .into_iter()
            .flatten()
            .any(|w| f32::from_bits(w).is_nan())
    );
}
#[test]
fn shadow_source_selected_sincos_policy_and_origin() {
    fn identity(x: f32) -> (f32, f32) {
        (x, 1.0)
    }
    let p = select_policy([0.0; 4], [0.0; 4], true, 5, 0.25, 90.0, identity);
    let q = select_policy([0.0; 4], [0.0; 4], false, 5, 0.25, 90.0, identity);
    assert_eq!(q.sine, p.sine * 0.25);
    let mut packed = [0u8; 16];
    packed[0..4].copy_from_slice(&0.5f32.to_le_bytes());
    packed[4..8].copy_from_slice(&2.0f32.to_le_bytes());
    packed[12..14].copy_from_slice(&(-2i16).to_le_bytes());
    packed[14..16].copy_from_slice(&3i16.to_le_bytes());
    let origin = camera_origin(packed);
    assert_eq!(&origin[..2], &[-63.5, 98.0]);
}

fn constants_inputs(set: &[(u64, u8)]) -> ClassifierConstantInputs {
    let mut owner = [0u8; 25];
    for &(offset, value) in set {
        owner[(offset - 0x109) as usize] = value;
    }
    ClassifierConstantInputs {
        previous: [0xAA; CLASSIFIER_CONSTANT_BYTES],
        owner,
        extent: [1920, 1080],
        handle_live: true,
        cascade_mode: 3,
        thread_flags: 4,
        scene_flags: 0x22,
        scene_processing: 9,
        ray: false,
        aux_state_word: None,
        processing_scale: 1.0,
        be86bf4: 0,
        tail_texture: true,
        laser: 1,
        quad_count: 7,
        e4: [0x11, 0x22],
        f8_source: Some((1080, 2 << 1)),
    }
}

#[test]
fn classifier_flags_match_hand_computed_0298ff80_stores() {
    // r13 = 4 (0x10D, scale, mode 9, flag 2, BE86BF4 0, thread bit 2, raster),
    // r8 = 8 (0x10E, A4C0), lea +2 (handle & 0x10C & 0x10B), | 1 (handle & 0x10B).
    let i = constants_inputs(&[
        (0x109, 1),
        (0x10B, 1),
        (0x10C, 1),
        (0x10D, 1),
        (0x10E, 1),
        (0x10F, 1),
        (0x110, 1),
        (0x111, 1),
        (0x113, 1),
        (0x11B, 1),
        (0x11D, 1),
    ]);
    assert_eq!(
        i.flags(),
        0xF | 0x10 | 0x80 | 0x100 | 0x200 | 0x1000 | 0x4000 | 0x1_0000 | (3 << 19)
    );
    assert_eq!(i.flags(), 0x0019_539F);
    // The mode-range test is unsigned: 7..=12 only.
    for (mode, bit) in [(6, 0), (7, 4), (12, 4), (13, 0)] {
        let mut j = i;
        j.scene_processing = mode;
        assert_eq!(j.flags() & 4, bit, "mode {mode}");
    }
    let mut j = i;
    j.processing_scale = f32::NAN;
    assert_eq!(j.flags() & 4, 0);
    // Ray state: sub_6438510 word << 22 overlaps the owner bit 24 by OR.
    let mut k = constants_inputs(&[
        (0x112, 1),
        (0x114, 1),
        (0x115, 1),
        (0x116, 1),
        (0x117, 1),
        (0x118, 1),
        (0x119, 1),
        (0x11A, 1),
        (0x11E, 1),
        (0x11F, 1),
        (0x120, 1),
        (0x121, 1),
    ]);
    k.ray = true;
    k.aux_state_word = Some(5);
    k.thread_flags = 0;
    k.cascade_mode = 0;
    k.handle_live = false;
    k.tail_texture = false;
    k.laser = 0;
    assert_eq!(k.flags(), 0x3F46_AC60);
}

#[test]
fn classifier_block_matches_hand_computed_owner_stores() {
    let i = constants_inputs(&[(0x10F, 1)]);
    let block = classifier_constants(&i);
    let mut expected = [0xAAu8; CLASSIFIER_CONSTANT_BYTES];
    let mut put = |at: usize, v: u32| expected[at..at + 4].copy_from_slice(&v.to_le_bytes());
    put(0x00, i.flags()); // +0xB8
    put(0x04, 120 * 68); // +0xBC
    put(0x08, 120); // +0xC0
    put(0x0C, 68); // +0xC4
    put(0x2C, 0x22); // +0xE4: scene bit 5 picks BE86BA8
    put(0x40, 270.0f32.to_bits()); // +0xF8: 1080 >> 2
    put(0x48, 0); // +0x100
    put(0x4C, 7); // +0x104
    assert_eq!(block, expected);
    let mut j = i;
    j.scene_flags = 0x02;
    j.f8_source = None;
    let block = classifier_constants(&j);
    assert_eq!(block[0x2C..0x30], 0x11u32.to_le_bytes());
    assert_eq!(block[0x40..0x44], [0; 4]);
}

#[test]
fn constant_helpers_follow_the_elf() {
    assert_eq!(quad_count(0), 0);
    assert_eq!(quad_count(-3), 0);
    assert_eq!(quad_count(1), 1);
    assert_eq!(quad_count(350), 350);
    assert_eq!(quad_count(351), 350);
    assert_eq!(f8_scale(None), 0.0);
    assert_eq!(f8_scale(Some((5, 8 << 1))), 1.0);
    assert_eq!(f8_scale(Some((64, 0x21))), 64.0);
    assert_eq!(handle_live(0, 0, 0, 0), Some(false));
    assert_eq!(handle_live(0x1050, 0x1000, 0x10, 0), Some(true));
    assert_eq!(handle_live(0x1050, 0x1000, 0x10, 0x1F), Some(false));
    assert_eq!(handle_live(0x1000 + 0x10 * 0x8000, 0x1000, 0x10, 0), Some(false));
    assert_eq!(handle_live(0x1050, 0x1000, 0, 0), None);
}

#[test]
fn constant_inputs_are_read_from_the_stock_cells() -> anyhow::Result<()> {
    use super::super::title::fake::FakeTitle;
    let mut t = FakeTitle::default();
    let (owner, aux, tls) = (0x10000u64, 0x20000u64, 0x70000u64);
    t.put(Addr::Ptr(owner + 0xB8), &[0x55; 0x6A]);
    t.put_u8(Addr::Ptr(owner + 0x10D), 1);
    t.put_u8(Addr::Ptr(tls - 0xF0), 0);
    t.put_u64(Addr::Global(title::AUX_ROOT_CELL), aux);
    t.put_u32(Addr::Ptr(aux + 8), 3);
    t.put_u64(Addr::Ptr(aux + 0x248), 0x9000);
    let row = |slot: u32, off: u32| title::SCENE_STATE + slot * 0x3360 + off;
    t.put_u32(Addr::Global(row(1, 0x6140)), 4);
    t.put(Addr::Global(row(0, 0x61B0)), &4u16.to_le_bytes());
    t.put(Addr::Global(row(1, 0x61B0)), &0x22u16.to_le_bytes());
    t.put_u32(Addr::Global(row(1, 0x62A0)), 9);
    t.put_u32(Addr::Global(title::SCENE_STATE + 0x20D60 + 0xED90), 400);
    t.put_u32(Addr::Global(0x0D6F_ABB0), 1920);
    t.put_u32(Addr::Global(0x0D6F_ABB4), 1080);
    t.put_f32(Addr::Global(0x0D79_AF38), 2.0);
    t.put_u32(Addr::Global(0x0BE8_6BA8), 0x77);
    let i = read_classifier_constants(&t, owner, tls)?;
    assert_eq!(i.previous, [0x55; CLASSIFIER_CONSTANT_BYTES]);
    assert_eq!(i.owner[0x10D - 0x109], 1);
    assert_eq!(i.cascade_mode, 4);
    assert_eq!(i.thread_flags, 4);
    assert_eq!(i.scene_flags, 0x22);
    assert_eq!(i.scene_processing, 9);
    assert!(!i.ray && i.aux_state_word.is_none() && !i.handle_live);
    assert_eq!(i.quad_count, 350);
    assert_eq!(i.extent, [1920, 1080]);
    assert_eq!(i.e4, [0, 0x77]);
    assert_eq!((i.laser, i.f8_source), (0, None));
    // TLS bits 1..2 select the other scene slot for the thread flags.
    t.put_u8(Addr::Ptr(tls - 0xF0), 2);
    assert_eq!(read_classifier_constants(&t, owner, tls)?.thread_flags, 0x22);
    Ok(())
}

#[test]
fn aux_state_word_follows_6438510() -> anyhow::Result<()> {
    use super::super::title::fake::FakeTitle;
    let s = 0x80000u64;
    let mut t = FakeTitle::default();
    t.put_u8(Addr::Ptr(s + 0x18F), 0);
    t.put_u32(Addr::Ptr(s + 0x184), 2);
    t.put_u32(Addr::Ptr(s + 2 * 48 + 0x54), 0x31);
    assert_eq!(aux_state_word(&t, s)?, 0x31);
    t.put_u8(Addr::Ptr(s + 0x18F), 1);
    t.put_u8(Addr::Ptr(s + 0x190), 1);
    assert_eq!(aux_state_word(&t, s)?, 1);
    t.put_u32(Addr::Ptr(s + 0x184), 1);
    t.put_u8(Addr::Ptr(s + 0x191), 1);
    t.put_u32(Addr::Ptr(s + 0x30 + 0x54), 0x42);
    assert_eq!(aux_state_word(&t, s)?, 0x42);
    t.put_u8(Addr::Ptr(s + 0x191), 0);
    t.put_u32(Addr::Ptr(s + 0x60 + 0x54), 0x43);
    assert_eq!(aux_state_word(&t, s)?, 0x43);
    t.put_u32(Addr::Ptr(s + 0x184), 4);
    t.put_u8(Addr::Ptr(s + 0x1A6), 0);
    t.put_u32(Addr::Ptr(s + 0x220), 0x44);
    assert_eq!(aux_state_word(&t, s)?, 0x44);
    t.put_u8(Addr::Ptr(s + 0x1A6), 1);
    assert_eq!(aux_state_word(&t, s)?, 1);
    Ok(())
}
