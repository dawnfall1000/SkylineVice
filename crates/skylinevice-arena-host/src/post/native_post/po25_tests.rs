//! Unit tests of the PO-25 rows (`po25.rs`): stock gates, footage admission, the LUT selector,
//! the G25 fade replay and the exact `P` parity of AO2 section "Output identities".

use super::*;
use std::collections::BTreeMap;

const IMAGE: usize = 0x1000_0000;
const HEAP: usize = 0x7000_0000_0000;

#[derive(Default)]
struct FakeTitle {
    bytes: BTreeMap<usize, u8>,
}

impl FakeTitle {
    fn cell(va: u32) -> usize {
        IMAGE + rec_postfx::PE_SHIFT + va as usize
    }
    fn put(&mut self, addr: usize, data: &[u8]) {
        for (i, b) in data.iter().enumerate() {
            self.bytes.insert(addr + i, *b);
        }
    }
    fn put_u8(&mut self, addr: usize, v: u8) {
        self.put(addr, &[v]);
    }
    fn put_u16(&mut self, addr: usize, v: u16) {
        self.put(addr, &v.to_le_bytes());
    }
    fn put_u32(&mut self, addr: usize, v: u32) {
        self.put(addr, &v.to_le_bytes());
    }
    fn put_i32(&mut self, addr: usize, v: i32) {
        self.put(addr, &v.to_le_bytes());
    }
    fn put_f32(&mut self, addr: usize, v: f32) {
        self.put(addr, &v.to_le_bytes());
    }
    fn put_u64(&mut self, addr: usize, v: u64) {
        self.put(addr, &v.to_le_bytes());
    }
    fn get_u32(&self, addr: usize) -> u32 {
        u32_at(self, addr).unwrap()
    }
    fn get_u64(&self, addr: usize) -> u64 {
        u64_at(self, addr).unwrap()
    }
    /// View index 0: `V = cell(0CD4E270)`.
    fn v(&self) -> usize {
        Self::cell(cell::VIEW_ROWS)
    }
}

impl Title for FakeTitle {
    fn image(&self) -> usize {
        IMAGE
    }
    fn read(&self, addr: usize, out: &mut [u8]) -> Result<()> {
        for (i, b) in out.iter_mut().enumerate() {
            *b = self.bytes.get(&(addr + i)).copied().unwrap_or(0);
        }
        Ok(())
    }
    fn write(&mut self, addr: usize, bytes: &[u8]) -> Result<()> {
        self.put(addr, bytes);
        Ok(())
    }
}

/// Fake GPU over a tuple model: every recording succeeds; `P` rotates the model.
#[derive(Default)]
struct FakeGpu {
    tuple: [Option<u32>; 7],
    calls: Vec<String>,
    range: Option<u16>,
    /// `(destination D, source cur(S))` of the Mosaic draw.
    mosaic: Option<(Option<u32>, Option<u32>)>,
    blur: Option<BlurParams>,
    mode_two: Option<([BlurParams; 5], BankShape)>,
    mode_two_result: Option<Result<BlurOutcome>>,
}

impl Po25Gpu for FakeGpu {
    fn select_range(&mut self, range: u16) -> Result<()> {
        self.range = Some(range);
        Ok(())
    }
    fn noise_composite(&mut self, site: u32, _: &[u8; TURBULENT_RECORD], destination: NoiseDestination) -> Result<()> {
        self.calls.push(format!("noise {site:08X} {destination:?}"));
        Ok(())
    }
    fn blur_mode_two(&mut self, layers: &[BlurParams; 5], bank: BankShape) -> Result<BlurOutcome> {
        self.mode_two = Some((*layers, bank));
        self.mode_two_result.take().unwrap_or(Ok(BlurOutcome::NoWork))
    }
    fn blur_local_raw(&mut self, params: &BlurParams, _: BankShape) -> Result<BlurOutcome> {
        self.blur = Some(*params);
        self.calls.push("blur".into());
        Ok(BlurOutcome::NoWork)
    }
    fn late_composite(&mut self, _: [u64; 2]) -> Result<()> {
        self.calls.push("late".into());
        Ok(())
    }
    fn turbulent_pass(&mut self, _: &[u8; TURBULENT_RECORD], _: bool) -> Result<()> {
        self.calls.push("turbulent".into());
        Ok(())
    }
    fn mosaic(&mut self, _: &[u8; 16]) -> Result<()> {
        self.mosaic = Some((self.tuple[3], current(&self.tuple).copied()));
        self.calls.push("mosaic".into());
        Ok(())
    }
    fn publish_p(&mut self) {
        publish_p(&mut self.tuple);
    }
}

fn run(seq: u16, t: &mut FakeTitle, gpu: &mut FakeGpu, st: &mut Po25State) -> Result<bool> {
    record_row(seq, t, gpu, st)
}

#[test]
fn registration_owns_every_po25_row() {
    let mut table = chain::SiteTable::default();
    let seqs: Vec<u16> = (FIRST_SEQ..=LAST_SEQ).collect();
    table.register(PO, &seqs, Arc::new(Po25Sites::default()), false).unwrap();
    let def = &super::super::table::PASSES[super::super::table::pass_index(PO).unwrap()];
    assert!(table.owns_all(def), "PO-25 preflight needs every row sited");
    assert_eq!(def.spans, &[(FIRST_SEQ, LAST_SEQ)]);
    assert_eq!(def.ranges, &[173, LATE_RANGE]);
}

#[test]
fn late_gate_follows_each_stock_input() {
    let mut t = FakeTitle::default();
    let v = t.v();
    assert!(!late_gate(&t, v).unwrap());
    t.put_f32(v + v::LATE_F32, f32::NAN);
    assert!(!late_gate(&t, v).unwrap(), "NaN fails the ordered compare (vucomiss; ja)");
    t.put_f32(v + v::LATE_F32, 0.5);
    assert!(late_gate(&t, v).unwrap());
    t.put_f32(v + v::LATE_F32, 0.0);
    t.put_u8(v + v::LATE_BYTE, 1);
    assert!(late_gate(&t, v).unwrap());
    t.put_u8(v + v::LATE_BYTE, 0);
    t.put_i32(v + v::LATE_PAIR_A + 4, -3);
    assert!(!late_gate(&t, v).unwrap(), "signed count (jg)");
    t.put_i32(v + v::LATE_PAIR_B + 4, 2);
    assert!(late_gate(&t, v).unwrap());
    t.put_i32(v + v::LATE_PAIR_B + 4, 0);
    t.put_u8(v + v::LATE_PAIR_A, 1);
    assert!(late_gate(&t, v).unwrap());
}

fn lut_record(t: u8, n: i32) -> [u8; lut_bake::LAYER_BYTES] {
    let mut r = [0u8; lut_bake::LAYER_BYTES];
    r[0x880] = t;
    r[0x884..0x888].copy_from_slice(&n.to_le_bytes());
    r
}

#[test]
fn lut_selector_is_the_ao1_rule() {
    let s = lut_bake::selection(&lut_record(0, 0), true, false);
    assert_eq!((s.j, s.index, s.special), (6, 16, None), "t 0, n <= 0: identity, compute index 16");
    assert_eq!(lut_bake::config_stage(s.index).unwrap().0, 0xA153_3E32);
    assert_eq!(lut_bake::selection(&lut_record(0, 4), true, false).index, 10);
    assert_eq!(lut_bake::selection(&lut_record(0, 5), true, false).index, 11);
    assert_eq!(lut_bake::selection(&lut_record(0, 9), true, false).index, 12);
    assert_eq!(lut_bake::selection(&lut_record(0, 9), true, true).index, 15, "flag adds 3");
    assert_eq!(lut_bake::selection(&lut_record(0, 4), false, true).index, 3, "raster index without the 10 + 9t base");
    assert_eq!(lut_bake::selection(&lut_record(1, 4), true, false).index, 19, "t 1: WithBaseLayer bank");
    assert_eq!(lut_bake::selection(&lut_record(1, 4), true, true).index, 22, "past the constructor rows");
    assert!(lut_bake::config_stage(22).is_none());
    // A special entry at k = 3 with ordered positive strength.
    let mut r = lut_record(0, 0);
    r[0x180..0x184].copy_from_slice(&lut_bake::SPECIAL_LAYER.to_le_bytes());
    r[0x190..0x194].copy_from_slice(&f32::NAN.to_le_bytes());
    assert_eq!(lut_bake::selection(&r, true, false).special, None, "NaN strength fails (vucomiss; jbe)");
    r[0x190..0x194].copy_from_slice(&0.25f32.to_le_bytes());
    let s = lut_bake::selection(&r, true, true);
    assert_eq!((s.special, s.j, s.index), (Some(3), 7, 17));
    // Entry k = 0 is not searched.
    let mut r = lut_record(0, 2);
    r[0..4].copy_from_slice(&lut_bake::SPECIAL_LAYER.to_le_bytes());
    r[0x10..0x14].copy_from_slice(&1.0f32.to_le_bytes());
    assert_eq!(lut_bake::selection(&r, false, false).j, 0);
}

fn admitted_layer(t: &mut FakeTitle, layer: usize, image: u64) {
    t.put_f32(layer + 0x64, 1.0);
    t.put_f32(layer + 0x70, 0.5);
    t.put_u64(layer + 0x90, image);
}

#[test]
fn footage_admission_follows_the_stock_skips() {
    let mut t = FakeTitle::default();
    let set = HEAP;
    t.put_i32(set + 0x700, 3);
    assert_eq!(footage(&t, set, 1, 0, true).unwrap(), Footage::Null, "a5 null");
    assert_eq!(footage(&t, set, 0, 1, true).unwrap(), Footage::Null, "a4 null");
    // Layer 0: admitted; layer 1: opacity 0 skipped; layer 2: NaN opacity passes, tint all <= 0.
    admitted_layer(&mut t, set, 0x1234);
    admitted_layer(&mut t, set + 0xE0, 0x1234);
    t.put_f32(set + 0xE0 + 0x64, 0.0);
    admitted_layer(&mut t, set + 0x1C0, 0x1234);
    t.put_f32(set + 0x1C0 + 0x64, f32::NAN);
    t.put_f32(set + 0x1C0 + 0x70, 0.0);
    let out = footage(&t, set, 1, 1, false).unwrap();
    assert_eq!(out, Footage::Work { upfront_prepare: false, admitted: vec![0] });
    assert!(out.records());
    t.put_f32(set + 0x1C0 + 0x7C, f32::NAN);
    assert_eq!(footage(&t, set, 1, 1, false).unwrap(), Footage::Work { upfront_prepare: false, admitted: vec![0, 2] }, "NaN lanes pass vcmpnleps");
    // Nothing admitted and no up-front prepare: stock records nothing.
    t.put_i32(set + 0x700, 1);
    t.put_u64(set + 0x90, 0);
    let out = footage(&t, set, 1, 1, false).unwrap();
    assert!(!out.records(), "{out:?}");
    assert!(footage(&t, set, 1, 1, true).unwrap().records(), "a6 non-null prepares the destination");
}

#[test]
fn footage_video_bank_and_fallback() {
    let mut t = FakeTitle::default();
    let set = HEAP;
    t.put_i32(set + 0x700, 1);
    admitted_layer(&mut t, set, 0);
    t.put_u32(set + 0x9C, 77);
    assert!(!footage(&t, set, 1, 1, false).unwrap().records(), "id not found in either bank");
    t.put_u32(FakeTitle::cell(cell::VIDEO_B_COUNT), 2);
    let r = FakeTitle::cell(cell::VIDEO_B) + 0x90;
    t.put_u32(r, 77);
    t.put_u8(r + 0x75, 0x4);
    t.put_u64(r + 0x48, 0x999);
    assert!(!footage(&t, set, 1, 1, false).unwrap().records(), "byte +75 & C clears the frame");
    t.put_u8(r + 0x77, 0x80);
    t.put_u8(r + 0x78, 1);
    t.put_u64(FakeTitle::cell(cell::VIDEO_FALLBACK_1), 0x555);
    assert!(footage(&t, set, 1, 1, false).unwrap().records(), "fallback BF189D8");
}

fn identity_set(t: &mut FakeTitle, set: usize, image: usize) {
    t.put_i32(set + 0x700, 1);
    t.put_u16(set + 0x704, 0x100);
    for o in [0x10, 0x14, 0x30, 0x34, 0x64, 0x70, 0x74, 0x78, 0x7C, 0xB0] {
        t.put_f32(set + o, 1.0);
    }
    t.put_i32(set + 0xA8, -1);
    t.put_f32(set + 0xAC, 0.5);
    t.put_u64(set + 0x90, image as u64);
    t.put_u8(image + 0x3E, 3);
}

#[test]
fn footage_identity_shortcut() {
    let mut t = FakeTitle::default();
    let (set, image) = (HEAP, HEAP + 0x10000);
    identity_set(&mut t, set, image);
    assert_eq!(footage(&t, set, 1, 1, true).unwrap(), Footage::Identity(image as u64));
    t.put_u16(set + 0x704, 3);
    assert!(matches!(footage(&t, set, 1, 1, true).unwrap(), Footage::Work { .. }), "kind 3 has no shortcut");
    t.put_u16(set + 0x704, 0x40);
    t.put_u8(image + 0x3E, 2);
    t.put_u16(image + 0x3C, 1);
    assert_eq!(footage(&t, set, 1, 1, true).unwrap(), Footage::Identity(image as u64), "u16 +3C == 1");
    t.put_f32(set + 0xAC, f32::NAN);
    assert!(matches!(footage(&t, set, 1, 1, true).unwrap(), Footage::Work { .. }), "NaN fails the ucomiss/jp");
}

#[test]
fn row_167_gate_and_identity_return() {
    let mut t = FakeTitle::default();
    let v = t.v();
    let (mut gpu, mut st) = (FakeGpu::default(), Po25State { footage_167: 9, ..Po25State::default() });
    assert!(!run(167, &mut t, &mut gpu, &mut st).unwrap());
    assert_eq!(st.footage_167, 0, "gate false: r14 = 0 (03852B1A)");
    // Kind-2 blur layer 1 with positive strength, footage set count 1 in identity shape.
    t.put_u32(v + v::BLUR_LAYERS + 0x110 + 0xA4, 2);
    t.put_f32(v + v::BLUR_LAYERS + 0x110 + 4, 0.5);
    let image = HEAP + 0x20000;
    identity_set(&mut t, v + v::FOOTAGE_167, image);
    t.put_u64(FakeTitle::cell(cell::WORKING), HEAP as u64);
    t.put_u64(FakeTitle::cell(cell::FOOTAGE_F), HEAP as u64 + 0x100);
    assert!(!run(167, &mut t, &mut gpu, &mut st).unwrap());
    assert_eq!(st.footage_167, image as u64);
    // Not an identity: the up-front prepare of W refuses by name.
    t.put_u16(v + v::FOOTAGE_167 + 0x704, 3);
    let error = run(167, &mut t, &mut gpu, &mut st).unwrap_err();
    assert!(format!("{error:#}").contains("06493D50 at 03852B7E"), "{error:#}");
}

#[test]
fn row_170_requires_ordered_positive_strength_and_propagates_missing_owner() {
    let (mut t, mut gpu, mut st) = (FakeTitle::default(), FakeGpu::default(), Po25State::default());
    let mut layers = [BlurParams::zeroed(); 5];
    layers[0].set_strength(f32::NAN);
    layers[1].set_strength(-1.0);
    st.layers = Some(layers);
    assert!(!run(170, &mut t, &mut gpu, &mut st).unwrap());
    assert!(gpu.mode_two.is_none());

    layers[4].set_strength(1.0);
    st.layers = Some(layers);
    gpu.tuple = [Some(1), Some(2), Some(3), Some(4), Some(5), Some(6), Some(7)];
    let before = gpu.tuple;
    gpu.mode_two_result = Some(Err(anyhow::anyhow!("MissingPublication: private blur pair")));
    let error = run(170, &mut t, &mut gpu, &mut st).unwrap_err();
    assert!(format!("{error:#}").contains("MissingPublication: private blur pair"));
    assert_eq!(gpu.mode_two.take(), Some((layers, bank_shape(&t).unwrap())));
    assert_eq!(st.layers, Some(layers));
    assert_eq!(gpu.tuple, before);
    assert!(!run(170, &mut t, &mut gpu, &mut st).unwrap());
    assert!(gpu.mode_two.is_some());
    assert_eq!(gpu.tuple, before);
}

#[test]
fn rows_168_to_170_carry_their_results() {
    let mut t = FakeTitle::default();
    let v = t.v();
    let (mut gpu, mut st) = (FakeGpu::default(), Po25State::default());
    // 168: byte +62 == 1, kind-5 layer 0 live, inner gate (+62 set, strengths > 0).
    let noise = v + v::TURBULENT_NOISE;
    t.put_u8(noise + 0x62, 1);
    for o in [8, 0xC, 0x68] {
        t.put_f32(noise + o, 1.0);
    }
    t.put_u32(v + v::BLUR_LAYERS + 0xA4, 5);
    t.put_f32(v + v::BLUR_LAYERS + 4, 1.0);
    t.put_u64(FakeTitle::cell(cell::WORKING), HEAP as u64);
    t.put_u64(HEAP + 8, 0xABC0);
    assert!(run(168, &mut t, &mut gpu, &mut st).unwrap());
    assert_eq!(gpu.calls, ["noise 03852E35 Working"]);
    assert_eq!(st.noise_168, 0xABC0, "view(W) = [W+8]");
    // 169: kind 5 gets a7; the layer keeps its strength.
    t.put_u8(v + v::BLUR_LAYERS + 2, 1);
    assert!(!run(169, &mut t, &mut gpu, &mut st).unwrap());
    let layers = st.layers.unwrap();
    assert_eq!(layers[0].mask(), 0xABC0);
    assert_eq!(layers[0].strength(), 1.0);
    // 170: forward the private-copy selector and leave publication to the GPU owner.
    assert_eq!(layers[0].first(), 1);
    for i in 0..5 {
        t.put_u64(FakeTitle::cell(cell::BANK_T + 8 * i), 1);
        t.put_u64(FakeTitle::cell(cell::BANK_U + 8 * i), 2);
    }
    gpu.tuple = [Some(1), Some(2), Some(3), Some(4), Some(5), Some(6), Some(7)];
    let before = gpu.tuple;
    gpu.mode_two_result = Some(Ok(BlurOutcome::Drew { draws: 2, published: 1 }));
    assert!(run(170, &mut t, &mut gpu, &mut st).unwrap());
    assert_eq!(gpu.mode_two.take(), Some((layers, BankShape { colour_complete: true, mask_complete: false })));
    assert_eq!(gpu.tuple, before);
    // Without a7 the kind-5 layer is zeroed by 062B3070 and 170 records nothing.
    st.noise_168 = 0;
    assert!(!run(169, &mut t, &mut gpu, &mut st).unwrap());
    assert!(!run(170, &mut t, &mut gpu, &mut st).unwrap());
    assert!(gpu.mode_two.is_none());
    // A live kind-3 layer needs [rsp+60].
    t.put_u32(v + v::BLUR_LAYERS + 0x220 + 0xA4, 3);
    t.put_f32(v + v::BLUR_LAYERS + 0x220 + 4, 1.0);
    let error = run(169, &mut t, &mut gpu, &mut st).unwrap_err();
    assert!(format!("{error:#}").contains("[rsp+60]"), "{error:#}");
    st.stack_60 = Some(false);
    assert!(!run(169, &mut t, &mut gpu, &mut st).unwrap());
    assert_eq!(st.layers.unwrap()[2].strength(), 0.0);
}

#[test]
fn row_171_replays_the_g25_fade_stores() {
    let mut t = FakeTitle::default();
    let v = t.v();
    let (mut gpu, mut st) = (FakeGpu::default(), Po25State::default());
    // Mode 0 -> 0 with no start: the fade stays 0 and no blur runs.
    assert!(!run(171, &mut t, &mut gpu, &mut st).unwrap());
    assert!(gpu.blur.is_none());
    // Mode becomes 1 at counter 100: start = 100, previous = 1, fade = 0.15.
    t.put_u32(FakeTitle::cell(cell::FADE_MODE), 1);
    t.put_u32(FakeTitle::cell(cell::FRAME_COUNTER), 100);
    t.put_f32(v + v::RAW_171 + 4, 2.0);
    assert!(!run(171, &mut t, &mut gpu, &mut st).unwrap());
    assert_eq!(t.get_u32(FakeTitle::cell(cell::FADE_START)), 100);
    assert_eq!(t.get_u32(FakeTitle::cell(cell::FADE_PREVIOUS)), 1);
    let fade = f32_at(&t, FakeTitle::cell(cell::FADE)).unwrap();
    assert_eq!(fade, f32::from_bits(0x3E19_999A));
    assert_eq!(gpu.blur.unwrap().strength(), fade * 2.0, "+4 *= G25 (038530DA)");
}

#[test]
fn late_rows_switch_range_and_follow_k() {
    let mut t = FakeTitle::default();
    let v = t.v();
    let (mut gpu, mut st) = (FakeGpu::default(), Po25State::default());
    for seq in 172..=177 {
        assert!(!run(seq, &mut t, &mut gpu, &mut st).unwrap(), "row {seq} without K");
    }
    assert_eq!(gpu.range, Some(LATE_RANGE), "03853131 switches before the K test");
    assert!(gpu.calls.is_empty());
    t.put_u8(v + v::LATE_BYTE, 1);
    let lut = HEAP + 0x40000;
    t.put_u64(FakeTitle::cell(cell::LUT_OWNER), lut as u64);
    t.put_u64(lut + l::TARGET_A, 0x77);
    // The edge-33 fallback texture [L+20] the bind loops read for null layer candidates.
    let tex = HEAP + 0x60000;
    t.put_u64(lut + lut_bake::o::FALLBACK_33, tex as u64);
    t.put_u64(tex + 0x28, (tex + 0x100) as u64);
    t.put_u16(tex + 0x3A, 33);
    t.put_u16(lut + lut_bake::o::LAYER_SLOTS, 4);
    let error = run(172, &mut t, &mut gpu, &mut st).unwrap_err();
    let text = format!("{error:#}");
    assert!(text.contains("config 16") && text.contains("compute 5x5x33") && text.contains("raster arm"), "{text}");
    assert!(text.contains("T [O+9830] 0x77") && text.contains("no native image registry"), "{text}");
    // 173 under K with the identity shortcut stores the layer image at L+9888.
    let set = v + v::LAYER_ROOT + LAYER_SET_2;
    let image = HEAP + 0x50000;
    identity_set(&mut t, set, image);
    t.put_u64(lut + l::LAYER_TARGET, 0x1111);
    t.put_u64(FakeTitle::cell(cell::FOOTAGE_F), 0x2222);
    assert!(!run(173, &mut t, &mut gpu, &mut st).unwrap());
    assert_eq!(t.get_u64(lut + l::LAYER_RESULT), image as u64);
    // F null: 06493D50 returns 0, stored too.
    t.put_u64(FakeTitle::cell(cell::FOOTAGE_F), 0);
    assert!(!run(173, &mut t, &mut gpu, &mut st).unwrap());
    assert_eq!(t.get_u64(lut + l::LAYER_RESULT), 0);
    assert!(!run(175, &mut t, &mut gpu, &mut st).unwrap());
    assert!(!run(176, &mut t, &mut gpu, &mut st).unwrap());
    assert!(run(177, &mut t, &mut gpu, &mut st).unwrap());
    assert_eq!(gpu.calls, ["late"]);
}

/// AO2 "Output identities": with `S0 = (A0,B0,C0,D0,E0,F0,G0)` before 177, the tuple that 179's
/// main draw writes (`cur(S)`) and the Mosaic destination `D` for each `(K, T)`.
#[test]
fn tuple_parity_is_the_ao2_table() {
    for (k, turbulent, expect_179, expect_180, g_cleared) in [
        (false, false, 7, 4, false),
        (false, true, 4, 1, true),
        (true, false, 4, 1, true),
        (true, true, 1, 4, true),
    ] {
        let mut t = FakeTitle::default();
        let v = t.v();
        if k {
            t.put_u8(v + v::LATE_BYTE, 1);
        }
        if turbulent {
            let r = v + v::TURBULENT_PASS;
            t.put_u8(r, 1);
            for o in [8, 0xC, 0x68] {
                t.put_f32(r + o, 1.0);
            }
        }
        t.put_u8(v + v::MOSAIC, 1);
        let mut gpu = FakeGpu { tuple: [Some(1), Some(2), Some(3), Some(4), Some(5), Some(6), Some(7)], ..FakeGpu::default() };
        let mut st = Po25State::default();
        run(177, &mut t, &mut gpu, &mut st).unwrap();
        run(178, &mut t, &mut gpu, &mut st).unwrap();
        assert_eq!(current(&gpu.tuple).copied(), Some(expect_179), "179 main destination, K {k} T {turbulent}");
        assert!(!run(179, &mut t, &mut gpu, &mut st).unwrap(), "count 0 records nothing");
        assert!(run(180, &mut t, &mut gpu, &mut st).unwrap());
        assert_eq!(gpu.mosaic.unwrap().0, Some(expect_180), "180 destination, K {k} T {turbulent}");
        assert!(gpu.tuple[6].is_none(), "the Mosaic P clears G");
        if !g_cleared {
            assert_eq!(gpu.mosaic.unwrap().1, Some(7), "identity keeps G0 for the Mosaic source");
        }
    }
}

#[test]
fn row_178_and_180_gates() {
    let mut t = FakeTitle::default();
    let v = t.v();
    let (mut gpu, mut st) = (FakeGpu::default(), Po25State::default());
    let r = v + v::TURBULENT_PASS;
    t.put_u8(r, 1);
    for o in [8, 0xC, 0x68] {
        t.put_f32(r + o, 1.0);
    }
    t.put_u8(v + v::SAVED_3F, 1);
    assert!(!run(178, &mut t, &mut gpu, &mut st).unwrap(), "[rsp+3F] != 0 skips the call");
    t.put_u8(v + v::SAVED_3F, 0);
    t.put_f32(r + 0x68, f32::NAN);
    assert!(!run(178, &mut t, &mut gpu, &mut st).unwrap(), "inner gate NaN");
    t.put_u8(v + v::MOSAIC, 2);
    assert!(!run(180, &mut t, &mut gpu, &mut st).unwrap());
    assert!(gpu.calls.is_empty());
}

#[test]
fn row_179_refuses_only_admitted_layers() {
    let mut t = FakeTitle::default();
    let v = t.v();
    let (mut gpu, mut st) = (FakeGpu::default(), Po25State::default());
    let set = v + v::FOOTAGE_179;
    t.put_i32(set + 0x700, 1);
    t.put_u64(FakeTitle::cell(cell::FOOTAGE_F), 0x10);
    assert!(!run(179, &mut t, &mut gpu, &mut st).unwrap(), "no admitted layer, no up-front prepare");
    admitted_layer(&mut t, set, 0x33);
    let error = run(179, &mut t, &mut gpu, &mut st).unwrap_err();
    assert!(format!("{error:#}").contains("03853532"), "{error:#}");
}

fn elf() -> Option<Vec<u8>> {
    std::fs::read("D:/SkylineVice/_decomp/ps5-retail/eboot.elf").ok()
}

fn at(elf: &[u8], va: u64, len: usize) -> Vec<u8> {
    let rd = |o: usize, n: usize| u64::from_le_bytes(elf[o..o + 8].try_into().unwrap()) & if n == 8 { u64::MAX } else { (1 << (8 * n)) - 1 };
    let (phoff, phentsize, phnum) = (rd(0x20, 8) as usize, rd(0x36, 2) as usize, rd(0x38, 2) as usize);
    for i in 0..phnum {
        let h = phoff + i * phentsize;
        let (offset, vaddr, filesz) = (rd(h + 8, 8), rd(h + 16, 8), rd(h + 32, 8));
        if filesz != 0 && vaddr <= va && va + len as u64 <= vaddr + filesz {
            let start = (offset + va - vaddr) as usize;
            return elf[start..start + len].to_vec();
        }
    }
    panic!("VA {va:#x} not file-backed");
}

/// The cells are the rip-relative operands of the original instructions.
#[test]
fn cells_match_the_original_rip_operands() {
    let Some(elf) = elf() else { return };
    // (instruction VA, length, displacement offset, expected cell)
    for (va, len, disp, cell) in [
        (0x0385_2ACCu64, 7usize, 3usize, cell::WORKING),
        (0x0385_2B55, 7, 3, cell::FOOTAGE_F),
        (0x0385_315C, 7, 3, cell::LUT_OWNER),
        (0x0385_3413, 7, 3, cell::LATE_CFG_A),
        (0x0385_3423, 7, 3, cell::LATE_CFG_B),
        (0x0385_302A, 7, 3, cell::SCENE_SECOND),
        (0x0384_AE3A, 7, 3, cell::SAVED_COLOUR),
        (0x0385_2FA2, 6, 2, cell::FRAME_COUNTER),
        (0x0385_2F8A, 6, 2, cell::FADE_MODE),
        (0x0385_2F84, 6, 2, cell::FADE_PREVIOUS),
        (0x0385_2FAE, 6, 2, cell::FADE_START),
        (0x0385_300A, 8, 4, cell::FADE),
        (0x0383_7ED4, 7, 3, cell::VIEW_INDEX),
        (0x0383_7EE7, 7, 3, cell::VIEW_ROWS),
    ] {
        let bytes = at(&elf, va, len);
        let d = i32::from_le_bytes(bytes[disp..disp + 4].try_into().unwrap());
        assert_eq!((va as i64 + len as i64 + i64::from(d)) as u32, cell, "{va:08X} {bytes:02x?}");
    }
    // Late gate field offsets (`0385313F vmovss xmm0,[r13+1A10]`, `0385314E cmp byte [r13+1BAC],0`).
    assert_eq!(at(&elf, 0x0385_313F, 9), [0xc4, 0xc1, 0x7a, 0x10, 0x85, 0x10, 0x1a, 0x00, 0x00]);
    assert_eq!(at(&elf, 0x0385_314E, 8), [0x41, 0x80, 0xbd, 0xac, 0x1b, 0x00, 0x00, 0x00]);
    // Mosaic gate `cmp byte [r13+1F80], 1`; turbulent pass record `lea rsi,[r13+1CC0]`.
    assert_eq!(at(&elf, 0x0385_353B, 8), [0x41, 0x80, 0xbd, 0x80, 0x1f, 0x00, 0x00, 0x01]);
    assert_eq!(at(&elf, 0x0385_34D1, 7), [0x49, 0x8d, 0xb5, 0xc0, 0x1c, 0x00, 0x00]);
    // Footage tint threshold 09ABD7C0 is the zero vector.
    assert_eq!(at(&elf, 0x09AB_D7C0, 16), [0u8; 16]);
}
