use super::*;
use super::super::title::fake::FakeTitle;

const CAMERA: u64 = 0x1000_0000;
const TLS: u64 = 0x2000_0000;
const AUX: u64 = 0x3000_0000;
const BED: u64 = 0x4000_0000;
const OWNER: u64 = 0x5000_0000;

fn g(va: u32) -> Addr {
    Addr::Global(va)
}
fn p(at: u64) -> Addr {
    Addr::Ptr(at)
}
fn bits(d: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(d[at..at + 4].try_into().unwrap())
}
fn fl(d: &[u8], at: usize) -> f32 {
    f32::from_bits(bits(d, at))
}
/// Scene bank `p^1` with parity 0 -> bank 1, `+0x2F50`.
fn s(off: u32) -> Addr {
    g(title::SCENE_STATE + title::SCENE_STATE_STRIDE as u32 + 0x2F50 + off)
}

fn put_x(t: &mut FakeTitle, at: Addr, v: [f32; 4]) {
    let b: Vec<u8> = v.iter().flat_map(|x| x.to_bits().to_le_bytes()).collect();
    t.put(at, &b);
}

/// The bytes the fixture holds at S+0x3024 for `n` rows (count overlay in row 3).
fn cascade_rows(n: usize) -> Vec<u8> {
    (0..64 * n as u32).map(|i| (i as u8) ^ 0x5A).collect()
}

/// A complete fake frame: every pointer byte 064398F0 / 0298FF80 read.
fn frame(cascades: i32) -> FakeTitle {
    let mut t = FakeTitle::default();
    // TLS: active camera, thread flags.
    t.put_u64(p(TLS - 0x20), CAMERA);
    t.put_u8(p(TLS - 0xF0), 0);
    // Camera (+0x714 = 0: rebuild path).
    t.put(p(CAMERA), &[0u8; 0x100]);
    t.put_u8(p(CAMERA + 0x714), 0);
    put_x(&mut t, p(CAMERA + 0xC0), [1.0, 0.0, 0.0, 0.0]);
    put_x(&mut t, p(CAMERA + 0xD0), [0.0, 1.0, 0.0, 0.0]);
    put_x(&mut t, p(CAMERA + 0xE0), [0.0, 0.0, 1.0, 0.0]);
    put_x(&mut t, p(CAMERA + 0x550), [-1.0, 1.0, 1.0, -1.0]);
    t.put_f32(p(CAMERA + 0x6D0), 0.0);
    t.put_f32(p(CAMERA + 0x6D4), 2.0);
    t.put_f32(p(CAMERA + 0x6F8), 0.25);
    t.put_f32(p(CAMERA + 0x6FC), 0.75);
    t.put_f32(p(CAMERA + 0x6F0), 3.0);
    t.put_f32(p(CAMERA + 0x6DC), 2.0);
    // ActivateViewportCore inputs (+0x6D8 fov, +0x710 bias, +0x708/+0x70C offsets).
    t.put_f32(p(CAMERA + 0x6D8), 90.0);
    t.put_f32(p(CAMERA + 0x710), 0.0);
    t.put_f32(p(CAMERA + 0x708), 0.5);
    t.put_f32(p(CAMERA + 0x70C), 0.25);
    t.put(p(CAMERA + 0x400), &[0u8; 16]);
    // Aux: slot0 null, mode 0, +0x17 = 3.
    t.put_u64(g(title::AUX_ROOT_CELL), AUX);
    t.put_u64(p(AUX + 0x248), 0);
    t.put_u32(p(AUX + 8), 0);
    t.put_u8(p(AUX + 0x17), 3);
    t.put_u8(p(AUX + 0x1C), 0);
    t.put_u64(g(0x0BED_0A60), BED);
    t.put_f32(p(BED + 0x128), 21.0);
    t.put_u8(p(BED + 0x109), 7);
    // Scene bank fields.
    let head: Vec<u8> = (0..0x40u8).collect();
    t.put(s(0), &head);
    let row: Vec<u8> = (0xA0..0xB0u8).collect();
    t.put(s(0x80), &row);
    put_x(&mut t, s(0x2EE0), [0.0, 0.0, 1.0, 0.0]);
    t.put_f32(s(0x3228), 2.0);
    t.put_f32(s(0x322C), 0.6);
    t.put_f32(s(0x3230), 4.0);
    t.put_u32(s(0x3260), 0x0120);
    // Rows first, then the count: S+0x30E4 is the first dword of row 3
    // (S+0x3024 + 3*64), so a 4-row copy carries the count itself.
    t.put(s(0x3024), &cascade_rows(cascades.clamp(0, 4) as usize));
    t.put_u32(s(0x30E4), cascades as u32);
    // Globals.
    for (va, v) in [
        (0x0D79_AF38, 0.25),
        (0x0D79_AF30, 2.0),
        (0x0D79_AF34, 3.0),
        (0x0D79_AF2C, 4.0),
        (0x0BE8_7684, 0.5),
        (0x0BE8_769C, 0.25),
        (0x0BE8_7690, 0.125),
        (0x0BE8_76F4, 0.5),
        (0x0BE8_76DC, 2.0),
        (0x0BE8_76E8, 1.125),
        (0x0BE8_76D0, 7.0),
        (0x0BE8_76F8, 0.25),
        (0x0BE8_76A0, 0.5),
        (0x0BE8_7678, 9.0),
        (0x0BE8_775C, 0.5),
        (0x0BE8_7758, 2.0),
        (0x0BE8_772C, 4.0),
        (0x0BE8_7730, 1.0),
        (0x0BE8_7760, 3.0),
        (0x0BE8_7714, 0.5),
        (0x0BE8_7728, 0.5),
        (0x0BE8_76FC, 11.0),
        (0x0BE8_7708, 2.0),
        (0x0BE8_7720, 0.25),
        (0x0BE8_7724, 0.5),
        (0x0BE8_7734, 3.0),
        (0x0BE8_7768, 13.0),
    ] {
        t.put_f32(g(va), v);
    }
    t.put_u8(g(0x0BE8_773C), 1);
    t.put_u32(g(0x0BE8_7740), 0x80);
    for (va, v) in [(0x0E77_3DFC, 4), (0x0E77_3E00, 2), (0x0E77_3E04, 1)] {
        t.put_u32(g(va), v);
    }
    // Owner flag bytes for the 0298FF80 classifier block.
    t.put(p(OWNER + 0xB8), &[0u8; 0x6A]);
    t
}

fn block(t: &FakeTitle) -> [u8; REVEAL_CONSTANT_BYTES] {
    let i = read_reveal_inputs(t, CAMERA, AUX).unwrap();
    reveal_constants(&i, rebuilt_projection(&i.camera)).unwrap()
}

#[test]
fn shadow_payload_rodata_constants_match_elf() {
    let path = std::path::Path::new("D:/SkylineVice/_decomp/ps5-retail/eboot.elf");
    let Ok(elf) = std::fs::read(path) else {
        eprintln!("skipped: {} not present", path.display());
        return;
    };
    let word = |va: u32| {
        let at = va as usize + 0x4000;
        u32::from_le_bytes(elf[at..at + 4].try_into().unwrap())
    };
    for (va, expected) in k::SCALARS {
        assert_eq!(word(va), expected, "{va:#x}");
    }
    assert_eq!(word(0x09C9_4DC0), k::FLAG_TABLE[0]);
    assert_eq!(word(0x09C9_4DC4), k::FLAG_TABLE[1]);
    for lane in 0..4 {
        assert_eq!(word(0x09AB_3510 + 4 * lane), k::LANE1_SCALE[lane as usize]);
    }
}

#[test]
fn shadow_payload_ramp_pieces() {
    // 48q - 12 on [0.25, 0.2708]: 0 at 0.25.
    assert_eq!(ramp(0.25).to_bits(), 0);
    // 1 - (12q - 3.25) on [0.2708, 0.3541]: q = 0.3125 -> 1 - 0.5.
    assert_eq!(ramp(0.3125), 0.5);
    // 12q - 8 on [0.6667, 0.75]: q = 0.6875 -> 0.25.
    assert_eq!(ramp(0.6875), 0.25);
    // 1 - (48q - 36) on [0.75, 0.7708]: q = 0.765625 -> 1 - 0.75; the 0.75
    // boundary takes the rising piece (12*0.75 - 8 = 1).
    assert_eq!(ramp(0.765625), 0.25);
    assert_eq!(ramp(0.75), 1.0);
    for q in [0.0, 0.1, 0.5, 0.9, f32::NAN] {
        assert_eq!(ramp(q).to_bits(), 0, "{q}");
    }
}

#[test]
fn shadow_payload_rebuilt_projection_and_view_rows() {
    let t = frame(0);
    let c = read_camera(&t, CAMERA).unwrap();
    let r = rebuilt_projection(&c);
    assert_eq!(r[0].map(f32::to_bits), [1.0f32, 0.0, 0.0, 0.0].map(f32::to_bits));
    assert_eq!(r[1].map(f32::to_bits), [0.0f32, 1.0, 0.0, 0.0].map(f32::to_bits));
    assert_eq!(r[2].map(f32::to_bits), [0.25f32, 0.75, 0.5, 0.0].map(f32::to_bits));
    // (1 + -1) / (-1 - 1) = -0.0 in both lanes.
    assert_eq!(r[3].map(f32::to_bits), [0x8000_0000, 0x8000_0000, 1.0f32.to_bits(), 1.0f32.to_bits()]);
    let v = view_rows(c.basis);
    assert_eq!(v[3].map(f32::to_bits), [0x8000_0000, 0x8000_0000, 0x8000_0000, 1.0f32.to_bits()]);
    assert_eq!(v[1], [0.0, 1.0, 0.0, 0.0]);
}

#[test]
fn shadow_payload_block_exact_fields() {
    let t = frame(2);
    let d = block(&t);
    assert_eq!(&d[0..0x40], &(0..0x40u8).collect::<Vec<_>>()[..]);
    assert_eq!(&d[0x40..0x50], &(0xA0..0xB0u8).collect::<Vec<_>>()[..]);
    let exact: [(usize, f32); 33] = [
        (0x50, 0.0),
        (0x54, 1.0),
        (0x58, 0.75),
        (0x5C, 9.0),
        (0x60, 3.375),
        (0x64, 0.5),
        (0x68, 0.25),
        (0x70, 5.625),
        (0x74, -0.5),
        (0x78, 2.0),
        (0x7C, 7.0),
        (0x80, 0.5),
        (0x84, 1.0),
        (0x88, 2.0),
        (0x8C, 4.0),
        (0x90, 0.0),
        (0x94, 1.5),
        (0x98, 1.0),
        (0x9C, 2.0),
        (0xA8, 0.6),
        (0xB0, 11.0),
        (0xB4, 4.5),
        (0xB8, 0.75),
        (0xBC, 1.0),
        (0xCC, 0.25),
        (0xDC, 0.25),
        (0xEC, 13.0),
        (0xF0, 0.0),
        (0xF4, 0.5),
        (0xF8, 0.5),
        (0x100, 7.0),
        (0x104, 4.0),
        (0x108, 0.75),
    ];
    for (at, v) in exact {
        assert_eq!(bits(&d, at), v.to_bits(), "D+{at:#x}");
    }
    assert_eq!(bits(&d, 0x6C), 0x3DCC_CCCD); // 4 * 0.025f
    assert_eq!(fl(&d, 0x10C), 3.0);
    assert_eq!(fl(&d, 0x110), 1.125);
    assert_eq!(fl(&d, 0x114), 6.0);
    assert_eq!(bits(&d, 0xFC), 0x80);
    assert_eq!(bits(&d, 0x118), 12);
    assert_eq!(fl(&d, 0x11C), 21.0);
    assert_eq!(bits(&d, 0x120), 2);
    assert_eq!(bits(&d, 0x124), 1);
    assert_eq!(bits(&d, 0x128), 7);
    assert_eq!(&d[UNWRITTEN], &[0; 4]);
    assert_eq!(&d[0xA0..0xA8], &[0; 8]);
    assert_eq!(&d[0x130..0x1B0], &cascade_rows(2)[..]);
    assert!(d[0x1B0..0x1F0].iter().all(|b| *b == 0));
    // View x projection (identity view, rebuilt projection).
    let m: Vec<u32> = (0..16).map(|i| bits(&d, 0x1F0 + 4 * i)).collect();
    let one = 1.0f32.to_bits();
    assert_eq!(&m[0..4], &[one, 0, 0, 0]);
    assert_eq!(&m[4..8], &[0, one, 0, 0]);
    assert_eq!(&m[8..12], &[0.25f32.to_bits(), 0.75f32.to_bits(), 0.5f32.to_bits(), 0]);
    assert_eq!(&m[12..16], &[0x8000_0000, 0x8000_0000, one, one]);
    // Estimate-refined lanes: direction (0,0,1) -> n = (0,-1,0), cross = (0,0,-1).
    assert_eq!(bits(&d, 0xD0), 0);
    assert!((fl(&d, 0xD4) + 1.0).abs() < 1e-6);
    assert_eq!(bits(&d, 0xD8), 0);
    assert!((fl(&d, 0xE0) + 1.0).abs() < 1e-6);
    assert_eq!(bits(&d, 0xE4), 0);
    assert_eq!(bits(&d, 0xE8), 0);
    assert!((fl(&d, 0xAC) - 0.8).abs() < 1e-6);
}

#[test]
fn shadow_payload_four_cascades_overwrite_matrix_and_five_refuse() {
    let d = block(&frame(4));
    let mut rows = cascade_rows(4);
    rows[0xC0..0xC4].copy_from_slice(&4u32.to_le_bytes());
    assert_eq!(&d[0x130..0x230], &rows[..]);
    assert_eq!(bits(&d, 0x120), 4);
    let t = frame(5);
    assert!(read_reveal_inputs(&t, CAMERA, AUX).is_err());
}

#[test]
fn shadow_payload_bit9_blend_and_ray_scale() {
    let mut t = frame(0);
    t.put_u32(s(0x3260), 0x0200);
    t.put_f32(g(0x0D51_BBD0), 0.3125); // ramp 0.5
    t.put_f32(g(0x0BE8_7738), 6.0);
    // x4 = 0.5 * (max(2, 6) - 2) + 2 = 4; D+0x10C = 4 * 1.5.
    let d = block(&t);
    assert_eq!(fl(&d, 0x10C), 6.0);
    assert_eq!(bits(&d, 0x124), 0);
    // Bit 5 clear: a10 = 4.5 * 0.5, table 1.0 -> b2 = 1.5 * 2.
    assert_eq!(fl(&d, 0x60), 2.25);
    assert_eq!(fl(&d, 0xB4), 3.0);
    // slot0 + mode 5: scale 0.005 and rcx = BE859AC; laser set needs a manager.
    t.put_u64(p(AUX + 0x248), 1);
    t.put_u32(p(AUX + 8), 5);
    let i = read_reveal_inputs(&t, CAMERA, AUX).unwrap();
    assert_eq!(i.aux.scale.to_bits(), k::RAY_SCALE);
    assert_eq!(i.aux.laser, 0);
}

#[test]
fn shadow_payload_laser_mode_branches() {
    let mut t = frame(0);
    t.put_u64(p(AUX + 0x248), 1);
    t.put_u32(p(AUX + 8), 5);
    let manager = 0x6000_0000u64;
    let table = 0x6100_0000u64;
    t.put_u64(g(title::LASER_MANAGER_CELL), manager);
    t.put_u64(p(manager + 8), table);
    t.put_u8(g(0x0BED_1C32), 1);
    t.put_u64(p(table), 1);
    t.put_u64(p(table + 8), 1);
    t.put_u32(p(manager + 0xAC), 0);
    t.put_u32(p(manager + 0x9C), 4);
    assert_eq!(laser_mode(&t, AUX).unwrap(), 3);
    t.put_u32(p(AUX + 8), 2);
    assert_eq!(laser_mode(&t, AUX).unwrap(), 1);
    // Non-1C path needs table[0] too.
    t.put_u64(p(table), 0);
    assert_eq!(laser_mode(&t, AUX).unwrap(), 0);
    // 1C path does not.
    t.put_u8(p(AUX + 0x1C), 1);
    assert_eq!(laser_mode(&t, AUX).unwrap(), 1);
    // Bits clear and no secondary -> 0.
    t.put_u32(p(manager + 0x9C), 0);
    t.put_u64(p(manager + 0xD8), 0);
    assert_eq!(laser_mode(&t, AUX).unwrap(), 0);
}

#[test]
fn shadow_payload_end_to_end_and_camera_stores() {
    use crate::native_geometry::title_mem::{FakeMemory, TitleMemory};
    let mut t = frame(1);
    // One scene quad (rows at bank 1 of the 0x20D60 table).
    let base = title::SCENE_STATE + 0x20D60 + 0x9610;
    t.put_u32(g(base + 0x5780), 1);
    for (c, v) in [[0.0, 0.0, 0.0, 0.0], [1.0, 0.0, 0.0, 2.0], [1.0, 1.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0]]
        .iter()
        .enumerate()
    {
        put_x(&mut t, g(base + 16 * c as u32), *v);
    }
    t.put(g(REVEAL_CONSTANT_SLOT_CELL), &0x0123u16.to_le_bytes());
    let sincos = |_: f32| (0.0f32, 1.0f32);
    let tan = |_: f32| 1.0f32;
    let out = payloads_at(&t, OWNER, AUX, TLS, &sincos, &tan).unwrap();
    assert_eq!(out.quad_count, 1);
    assert_eq!(out.quads.len(), 1);
    assert_eq!(out.plane_bytes.len(), 64);
    assert_eq!(out.plane_bytes, shadow_quads::bytes(&out.quads));
    assert_eq!(out.reveal_slot, 0x0123);
    assert_eq!(bits(&out.classifier_constants, 0x104 - 0xB8), 1);
    assert_eq!(out.reveal_constants, block(&t));
    assert_eq!(out.camera.source, ProjectionSource::Rebuilt);
    let mut m = FakeMemory::default();
    let tls = 0x7000_0000usize;
    out.camera.apply(&mut m, tls).unwrap();
    assert_eq!(m.u8_at(CAMERA as usize + 0x6CC).unwrap(), 1);
    assert_eq!(m.u8_at(tls - 0xA40).unwrap(), 1);
    assert_eq!(m.f32_at(CAMERA as usize + 0xA8).unwrap(), 0.5);
    assert_eq!(m.f32_at(CAMERA as usize + 0x2E8).unwrap(), 0.5);
    assert_eq!(m.u32_at(CAMERA as usize + 0x2FC).unwrap(), 1.0f32.to_bits());
    // ActivateViewportCore path: tan = 1 -> y = 1, x = 1/2, near 0 -> z = w = 0.
    t.put_u8(p(CAMERA + 0x714), 1);
    let out = payloads_at(&t, OWNER, AUX, TLS, &sincos, &tan).unwrap();
    assert_eq!(out.camera.source, ProjectionSource::ActivateViewportCore);
    let rows = out.camera.rebuilt.unwrap();
    let r: Vec<f32> = (0..16).map(|i| fl(&rows, 4 * i)).collect();
    assert_eq!(r, [0.5, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.75, 1.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0]);
    let i = read_reveal_inputs(&t, CAMERA, AUX).unwrap();
    let expected = reveal_constants(&i, viewport_core_projection(&i.camera, &tan)).unwrap();
    assert_eq!(out.reveal_constants, expected);
}
