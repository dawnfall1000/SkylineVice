//! GPU-free tests of the PO-16 row sites (AP1) over `FakeMemory`: the stock gates, the CPU
//! records of `064B0080` / `062BB670`, the `06492830` selector, the footage gate and the named
//! refusals. No Vulkan object is created.

use std::sync::Arc;

use super::chain::{OutputRefusal, SiteTable};
use super::job30_tests::mock_frame;
use super::po16::{self, FootageSet, PaperWhite, cell, site};
use super::table::{PASSES, pass_index};
use crate::native_geometry::title_mem::{FakeMemory, TitleMemory};

/// The postfx receiver `O` (heap), the easing owner and its image.
const O: usize = 0x2_0000_0000;
const EASING: usize = 0x2_1000_0000;
const EASING_IMAGE: u64 = 0x2_2000_0000;
const TLS: usize = 0x3_0000_1000;

fn memory() -> FakeMemory {
    let mut m = FakeMemory::default();
    let g = |m: &FakeMemory, va| m.global(va);
    let at = g(&m, cell::RECEIVER);
    m.put_u64(at, O as u64).unwrap();
    let at = g(&m, cell::EASING_OWNER);
    m.put_u64(at, EASING as u64).unwrap();
    m.put_u64(EASING + 0x208, EASING_IMAGE).unwrap();
    m.put_u64(EASING_IMAGE as usize + 0x28, 0x77).unwrap();
    m
}

fn bank(m: &FakeMemory) -> usize {
    m.global(cell::BANK_BASE)
}

fn refusal(error: &anyhow::Error) -> &OutputRefusal {
    error.downcast_ref::<OutputRefusal>().unwrap_or_else(|| panic!("named refusal expected: {error:#}"))
}

fn f(bytes: &[u8], at: usize) -> f32 {
    f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

fn put_f32s(input: &mut [u8], at: usize, values: &[f32]) {
    for (k, v) in values.iter().enumerate() {
        input[at + 4 * k..at + 4 * k + 4].copy_from_slice(&v.to_le_bytes());
    }
}

// ---------------------------------------------------------------- 064B0080

#[test]
fn frame_constants_follow_the_064b0080_lanes() {
    let mut input = [0u8; po16::CONSTANTS_INPUT];
    put_f32s(&mut input, 0x44, &[2.0]);
    // pow(1, s) = 1: the exp2 polynomial at f = 0 is its constant term 1.00000262.
    put_f32s(&mut input, 0x310, &[1.0, 1.0, 1.0, 0.25]);
    put_f32s(&mut input, 0x320, &[3.0, 4.0, 5.0, 0.25]);
    put_f32s(&mut input, 0x340, &[3.0, 2.0, 1.0]);
    // pow(0, s): -inf clamped to -126.99999, the integer exponent trick yields +0.
    put_f32s(&mut input, 0x330, &[0.0, 0.0, 0.0, 0.75]);
    put_f32s(&mut input, 0x348, &[1.0, 9.0, 5.0, 6.0, 7.0]);
    put_f32s(&mut input, 0x3A0, &[11.0, 12.0, 13.0]);
    put_f32s(&mut input, 0x3B0, &[14.0]);
    let out = po16::prepare_frame_constants(&input);
    let q4 = f32::from_bits(0x3F80_0016);
    for k in 0..3 {
        assert_eq!(f(&out, 4 * k), 3.0 * q4, "lane {k}");
        assert_eq!(f(&out, 0x20 + 4 * k), 0.0, "pow(0) lane {k}");
    }
    assert_eq!(f(&out, 0x0C), 0.5, "1 - 2 * in[31C]");
    assert_eq!(f(&out, 0x2C), -0.5, "1 - 2 * in[33C]");
    assert_eq!([f(&out, 0x10), f(&out, 0x14), f(&out, 0x18)], [6.0, 8.0, 10.0], "in[344] * in[320..]");
    assert_eq!(f(&out, 0x1C), 0.25);
    assert_eq!([f(&out, 0x30), f(&out, 0x34)], [1.0 / 0.75, 4.0]);
    assert_eq!([f(&out, 0x38), f(&out, 0x3C), f(&out, 0x40)], [5.0, 6.0, 7.0]);
    assert_eq!(f(&out, 0x88), 9.0, "in[34C]");
    assert_eq!([f(&out, 0x7C), f(&out, 0x80), f(&out, 0x84), f(&out, 0x90)], [11.0, 12.0, 13.0, 14.0]);
    // Second half over zero inputs: pow(0) = 0, 1 - 2*0 = 1, 1/(1-0) = 1, 1/0 = inf.
    assert_eq!([f(&out, 0x44), f(&out, 0x50), f(&out, 0x70), f(&out, 0x74)], [0.0, 1.0, 1.0, 1.0]);
    assert_eq!(f(&out, 0x78), f32::INFINITY);
}

#[test]
fn sse_min_max_semantics_return_the_second_operand_on_nan() {
    // A NaN exponent clamps to 129 (minps(NaN, 129) = 129): pow lanes stay finite.
    let mut input = [0u8; po16::CONSTANTS_INPUT];
    put_f32s(&mut input, 0x44, &[f32::NAN]);
    put_f32s(&mut input, 0x310, &[2.0, 2.0, 2.0]);
    put_f32s(&mut input, 0x340, &[1.0]);
    let out = po16::prepare_frame_constants(&input);
    // a = 129 -> n = cvtps2dq(128.5) = 128 (ties to even), 2^128 by the exponent trick = +inf.
    assert_eq!(f(&out, 0), f32::INFINITY);
}

// ---------------------------------------------------------------- 062BB670

fn tonemap_input() -> [u8; po16::TONEMAP_INPUT] {
    let mut input = [0u8; po16::TONEMAP_INPUT];
    put_f32s(&mut input, 0x00, &[1.5, 2.5]);
    put_f32s(&mut input, 0x10, &[2.0, 3.0]);
    put_f32s(&mut input, 0x1C, &[90.0, 4.0, 0.5, 1.0, 1.0, 7.0]);
    input[0x34..0x37].copy_from_slice(&[255, 0, 51]);
    input
}

#[test]
fn tonemap_record_follows_the_062bb670_stores() {
    let (out, unresolved) = po16::tonemap_overlay(&tonemap_input(), PaperWhite::Off);
    assert!(!unresolved);
    assert_eq!([f(&out, 0), f(&out, 4)], [1.5, 2.5]);
    assert!((f(&out, 0x08) - 0.5).abs() < 1e-6 && (f(&out, 0x0C) - 4.0).abs() < 1e-5, "2 / max(in[20..], 1e-5)");
    assert_eq!(f(&out, 0x10), 255.0 * f32::from_bits(0x3B80_8081));
    assert_eq!(f(&out, 0x14), 0.0);
    assert_eq!(f(&out, 0x1C), 7.0);
    let (cos, msin, sin, cos2) = (f(&out, 0x20), f(&out, 0x24), f(&out, 0x28), f(&out, 0x2C));
    assert!((sin - 1.0).abs() < 1e-6 && cos.abs() < 1e-6);
    assert_eq!((msin, cos2), (-sin, cos));
    assert_eq!([f(&out, 0x30), f(&out, 0x34), f(&out, 0x38), f(&out, 0x3C)], [4.0, 5.0, 0.0, 0.2]);
    let (out, unresolved) = po16::tonemap_overlay(&tonemap_input(), PaperWhite::Ready { paper_white: 200.0, divisor: 100.0 });
    assert!(!unresolved);
    assert_eq!(f(&out, 0x38), 200.0 * f32::from_bits(0x3DCC_CCCD) / 100.0);
    assert!(po16::tonemap_overlay(&tonemap_input(), PaperWhite::Uninitialized).1);
}

// ---------------------------------------------------------------- 06492830 selector

#[test]
fn lut_config_index_follows_ao1_section_94() {
    use po16::lut_config_index as idx;
    assert_eq!(idx(0, 0, true, false, false), 7, "special");
    assert_eq!(idx(0, 0, false, false, false), 6, "identity");
    assert_eq!(idx(0, -3, false, true, false), 6, "identity ignores S1");
    assert_eq!([idx(0, 4, false, false, false), idx(0, 5, false, false, false), idx(0, 9, false, false, false)], [0, 1, 2]);
    assert_eq!([idx(0, 4, false, true, false), idx(0, 8, false, true, false), idx(0, 16, false, true, false)], [3, 4, 5]);
    assert_eq!(idx(1, 0, false, false, false), 0, "t != 0, n <= 0: Blend4");
    assert_eq!(idx(0, 16, false, false, true), 12, "Blend16 compute");
    assert_eq!(idx(0, 0, false, false, true), 16, "identity compute");
    assert_eq!(idx(1, 5, false, false, true), 20, "with base layer");
    assert_eq!(idx(1, 5, false, true, true), 23, "S1, t=1: no constructor recipe");
    assert_eq!(po16::lut_config_stage(16).unwrap().0, 0xA153_3E32);
    assert_eq!(po16::lut_config_stage(21).unwrap().1, "Blend16WithBaseLayerCompute CS954");
    assert!(po16::lut_config_stage(8).is_none() && po16::lut_config_stage(23).is_none());
}

#[test]
fn lut_selection_reads_the_layer_record_and_the_selector_byte() {
    let mut m = memory();
    let l = 0x4_0000_0000usize;
    m.put_u8(l + 0x880, 0).unwrap();
    m.put_u32(l + 0x884, 6).unwrap();
    m.put_u8(O + 0x98B8 + 11, 0x2A).unwrap();
    let s = po16::lut_selection(&m, O, l, 0x55, false, 0x0384_8176).unwrap();
    assert_eq!((s.special, s.config, s.selector), (false, 11, 0x2A));
    // A marker entry with an unordered strength does not select the special recipe.
    m.put_u32(l + 0x80 * 3, po16::LUT_SPECIAL_LAYER).unwrap();
    m.put_f32(l + 0x80 * 3 + 0x10, f32::NAN).unwrap();
    assert!(!po16::lut_selection(&m, O, l, 0, false, 0).unwrap().special);
    m.put_f32(l + 0x80 * 3 + 0x10, 0.5).unwrap();
    let s = po16::lut_selection(&m, O, l, 0, false, 0).unwrap();
    assert_eq!((s.special, s.config), (true, 7));
    // j = 0 is not a candidate.
    let mut m = memory();
    m.put_u32(l, po16::LUT_SPECIAL_LAYER).unwrap();
    m.put_f32(l + 0x10, 1.0).unwrap();
    assert!(!po16::lut_selection(&m, O, l, 0, false, 0).unwrap().special);
}

// ---------------------------------------------------------------- 06493D50 gate

const SET: usize = 0x5_0000_0000;
const DEST: u64 = 0x5_1000_0000;
const BACKDROP: u64 = 0x5_2000_0000;

fn passing_layer(m: &mut FakeMemory, l: usize) {
    m.put_f32(l + 0x64, 0.5).unwrap();
    m.put_f32(l + 0x7C, 0.25).unwrap();
}

#[test]
fn footage_set_returns_follow_the_06493d50_entry_paths() {
    let mut m = memory();
    m.put_u64(DEST as usize + 8, 0xBACC).unwrap();
    assert_eq!(po16::footage_set(&m, SET, DEST, BACKDROP).unwrap(), FootageSet::NotCalled);
    m.put_u32(SET + 0x700, 2).unwrap();
    assert_eq!(po16::footage_set(&m, SET, 0, BACKDROP).unwrap(), FootageSet::Early);
    assert_eq!(po16::footage_set(&m, SET, DEST, 0).unwrap(), FootageSet::Early);
    // Zero strength / zero tint: no layer draws, [dest+8] is returned.
    assert_eq!(po16::footage_set(&m, SET, DEST, BACKDROP).unwrap(), FootageSet::NoLayerDrawn(0xBACC));
    // Layer 1 passes but has neither a video id nor an image: skipped.
    passing_layer(&mut m, SET + 0xE0);
    assert_eq!(po16::footage_set(&m, SET, DEST, BACKDROP).unwrap(), FootageSet::NoLayerDrawn(0xBACC));
    m.put_u64(SET + 0xE0 + 0x90, 0x1234).unwrap();
    assert_eq!(po16::footage_set(&m, SET, DEST, BACKDROP).unwrap(), FootageSet::Draws { index: 1 });
    // An unordered strength does not skip (vucomiss 0, x; jae).
    let mut m = memory();
    m.put_u32(SET + 0x700, 1).unwrap();
    m.put_f32(SET + 0x64, f32::NAN).unwrap();
    m.put_f32(SET + 0x70, f32::NAN).unwrap();
    m.put_u64(SET + 0x90, 0x1234).unwrap();
    assert_eq!(po16::footage_set(&m, SET, DEST, BACKDROP).unwrap(), FootageSet::Draws { index: 0 });
}

#[test]
fn footage_identity_shortcut_returns_the_layer_image() {
    let mut m = memory();
    m.put_u32(SET + 0x700, 1).unwrap();
    m.write(SET + 0x704, &4u16.to_le_bytes()).unwrap();
    for at in [0x10, 0x14, 0x30, 0x34, 0x64, 0x70, 0x74, 0x78, 0x7C, 0xB0] {
        m.put_f32(SET + at, 1.0).unwrap();
    }
    m.put_f32(SET + 0xAC, 0.5).unwrap();
    m.put_u32(SET + 0xA8, u32::MAX).unwrap();
    let image = 0x6_0000_0000u64;
    m.put_u64(SET + 0x90, image).unwrap();
    m.put_u8(image as usize + 0x3E, 3).unwrap();
    assert_eq!(po16::footage_set(&m, SET, DEST, BACKDROP).unwrap(), FootageSet::Identity(image));
    // Kind 3 is not an identity kind: the layer loop runs and the layer draws.
    m.write(SET + 0x704, &3u16.to_le_bytes()).unwrap();
    assert_eq!(po16::footage_set(&m, SET, DEST, BACKDROP).unwrap(), FootageSet::Draws { index: 0 });
}

#[test]
fn footage_video_layers_search_both_banks_and_the_fallback_frames() {
    let mut m = memory();
    m.put_u32(SET + 0x700, 1).unwrap();
    passing_layer(&mut m, SET);
    m.put_u32(SET + 0x9C, 0x99).unwrap();
    m.put_u64(SET + 0x90, 0x1234).unwrap();
    // Not found in either bank: skipped even with a layer image.
    assert_eq!(po16::footage_set(&m, SET, DEST, BACKDROP).unwrap(), FootageSet::NoLayerDrawn(0));
    // Found in bank B at index 1 with a frame.
    let at = m.global(cell::VIDEO_B_COUNT);
    m.put_u32(at, 2).unwrap();
    let rec = m.global(cell::VIDEO_B) + 0x90;
    m.put_u32(rec, 0x99).unwrap();
    m.put_u64(rec + 0x48, 0xF00D).unwrap();
    assert_eq!(po16::footage_set(&m, SET, DEST, BACKDROP).unwrap(), FootageSet::Draws { index: 0 });
    // Frame hidden (flags & 0xC): the fallback cell of byte +0x78 when +0x77 is negative.
    m.put_u8(rec + 0x75, 4).unwrap();
    assert_eq!(po16::footage_set(&m, SET, DEST, BACKDROP).unwrap(), FootageSet::NoLayerDrawn(0));
    m.put_u8(rec + 0x77, 0x80).unwrap();
    m.put_u8(rec + 0x78, 1).unwrap();
    let fallback = m.global(cell::VIDEO_FALLBACK_1);
    m.put_u64(fallback, 0xFA11).unwrap();
    assert_eq!(po16::footage_set(&m, SET, DEST, BACKDROP).unwrap(), FootageSet::Draws { index: 0 });
    m.put_u8(rec + 0x78, 2).unwrap();
    assert_eq!(po16::footage_set(&m, SET, DEST, BACKDROP).unwrap(), FootageSet::NoLayerDrawn(0));
}

// ---------------------------------------------------------------- the rows

#[test]
fn cpu_rows_keep_their_records_in_the_post_frame() {
    let mut m = memory();
    let mut frame = mock_frame(-1);
    assert!(!po16::record_row(&mut m, None, &mut frame, 90).unwrap());
    assert!(!po16::record_row(&mut m, None, &mut frame, 91).unwrap());
    let constants = &frame.cpu_records[&site::CONSTANTS_152];
    assert_eq!((constants.bytes.len(), constants.defined.clone()), (0x94, vec![0..0x94]));
    let tonemap = &frame.cpu_records[&site::TONEMAP_152];
    assert_eq!(tonemap.bytes.len(), 0x40);
    assert!(tonemap.unresolved.is_empty() && tonemap.defined.contains(&(0x38..0x3C)));
    // Range 157 off: stock skips 97 and 98.
    assert!(!po16::record_row(&mut m, None, &mut frame, 97).unwrap());
    assert!(!po16::record_row(&mut m, None, &mut frame, 98).unwrap());
    assert!(!frame.cpu_records.contains_key(&site::CONSTANTS_157) && !frame.cpu_records.contains_key(&site::TONEMAP_157));
    // Range 157 on (u8[B3CF8F9] & 1).
    for (va, v) in [(cell::RANGE157_A, 1), (cell::RANGE157_B, 1), (cell::RANGE157_C, 3)] {
        let at = m.global(va);
        m.put_u8(at, v).unwrap();
    }
    let b = bank(&m);
    m.put_u64(b + 0x14C, 0x1122_3344_5566_7788).unwrap();
    let view = 0x7_0000_0000usize;
    m.put_u64(view + 8, 0xBEEF).unwrap();
    let at = m.global(cell::VIEW_3750);
    m.put_u64(at, view as u64).unwrap();
    assert!(!po16::record_row(&mut m, None, &mut frame, 97).unwrap());
    assert!(!po16::record_row(&mut m, None, &mut frame, 98).unwrap());
    let caller = &frame.cpu_records[&site::CONSTANTS_157];
    assert_eq!(caller.bytes.len(), 0x110);
    assert_eq!(&caller.bytes[0xE4..0xEC], &0x1122_3344_5566_7788u64.to_le_bytes());
    assert_eq!(&caller.bytes[0x100..0x108], &0xBEEFu64.to_le_bytes());
    assert!(caller.defined.contains(&(0x100..0x108)));
    // W and the two null view cells are named, not invented.
    assert_eq!(caller.unresolved.len(), 3, "{:?}", caller.unresolved);
    assert!(frame.cpu_records.contains_key(&site::TONEMAP_157));
}

#[test]
fn tonemap_row_names_an_uninitialized_paper_white() {
    let mut m = memory();
    let at = m.global(cell::TONEMAP_BINDINGS);
    m.put_u8(at + 2, 1).unwrap();
    let at = m.global(cell::HDR_OUTPUT_ENABLE);
    m.put_u8(at, 1).unwrap();
    let mut frame = mock_frame(-1);
    assert!(!po16::record_row(&mut m, None, &mut frame, 91).unwrap());
    let record = &frame.cpu_records[&site::TONEMAP_152];
    assert!(record.unresolved[0].contains("062BB920") && !record.defined.contains(&(0x38..0x3C)));
}

fn camera(m: &mut FakeMemory, flags: u32, byte: u8) {
    m.put_u32(TLS - 0xF0, flags).unwrap();
    let k = if flags & 0x26 != 0 { 0x5C } else { 0x58 };
    let at = m.global(cell::CAMERA_INDEX) + k;
    m.put_u32(at, 0x40).unwrap();
    let at = m.global(cell::CAMERA_ROWS) + 0x40 + 0x25C1;
    m.put_u8(at, byte).unwrap();
}

#[test]
fn phase_lists_refuse_only_when_the_camera_gate_holds() {
    let mut m = memory();
    let mut frame = mock_frame(-1);
    camera(&mut m, 0, 0);
    assert!(!po16::record_row(&mut m, Some(TLS), &mut frame, 92).unwrap());
    camera(&mut m, 0x20, 1);
    let error = po16::record_row(&mut m, Some(TLS), &mut frame, 92).unwrap_err();
    let r = refusal(&error);
    assert_eq!(r.pass, "PO-16");
    assert!(r.why.contains("row 92") && r.why.contains("06479FE0") && r.why.contains("03847FC9"), "{}", r.why);
    let at = m.global(cell::WEAK);
    m.put_u64(at, 1).unwrap();
    assert!(refusal(&po16::record_row(&mut m, Some(TLS), &mut frame, 92).unwrap_err()).why.contains("03847F8C"));
    let error = po16::record_row(&mut m, None, &mut frame, 92).unwrap_err();
    assert!(format!("{error:#}").contains("guest TLS"), "{error:#}");
}

#[test]
fn lut_bakes_replay_the_cpu_stores_or_refuse_by_gate() {
    let mut m = memory();
    let mut frame = mock_frame(-1);
    let backing = m.global(cell::LUT_BACKING);
    m.put_u64(backing, 0x5E7).unwrap();
    // No bake gate: CD260F8 = 0 (u8[O+39792] is the BakeColorLUT gate byte E+0x188 itself, so the
    // no-bake path never publishes an embedded backing), O+39392 and O+39393 set.
    m.put_u64(O + 39688, 0x8_0000_0000).unwrap();
    assert!(!po16::record_row(&mut m, None, &mut frame, 93).unwrap());
    assert_eq!(m.u64_at(backing).unwrap(), 0);
    assert_eq!((m.u8_at(O + 39392).unwrap(), m.u8_at(O + 39393).unwrap()), (1, 1));
    // Published once: a later frame keeps the cell.
    m.put_u64(backing, 0x5E7).unwrap();
    assert!(!po16::record_row(&mut m, None, &mut frame, 93).unwrap());
    assert_eq!(m.u64_at(backing).unwrap(), 0x5E7);
    // An embedded gate and the main gate refuse together, before any store.
    m.put_u8(O + 40232 + 0x188, 1).unwrap();
    m.write(O + 39196, &3u16.to_le_bytes()).unwrap();
    m.put_u64(O + 40656, 0x1111).unwrap();
    m.put_u8(O + 39393, 0).unwrap();
    let error = po16::record_row(&mut m, None, &mut frame, 93).unwrap_err();
    let why = &refusal(&error).why;
    assert!(why.contains("CS948") && why.contains("CS960") && !why.contains("CS946"), "{why}");
    assert_eq!(m.u8_at(O + 39393).unwrap(), 0);
    m.put_u8(O + 39792, 1).unwrap();
    assert!(refusal(&po16::record_row(&mut m, None, &mut frame, 93).unwrap_err()).why.contains("CS946"));
}

#[test]
fn lut_blends_refuse_naming_all_nine_calls() {
    let mut m = memory();
    let mut frame = mock_frame(-1);
    m.put_u64(O + 0x97F0, 0x9999).unwrap();
    let error = po16::record_row(&mut m, None, &mut frame, 94).unwrap_err();
    let why = &refusal(&error).why;
    for (call, ..) in po16::LUT_CALLS {
        assert!(why.contains(&format!("{call:08X}")), "{call:08X}: {why}");
    }
    assert!(why.contains("compute arm") && why.contains("raster arm") && why.contains("IdentityCompute CS955"), "{why}");
}

#[test]
fn footage_row_stores_results_or_refuses_a_drawn_layer() {
    let mut m = memory();
    let mut frame = mock_frame(-1);
    let sets = bank(&m) + 0x27B0;
    m.put_u64(O + 0x9878, 0x5E7).unwrap();
    assert!(!po16::record_row(&mut m, None, &mut frame, 95).unwrap());
    assert_eq!(m.u64_at(O + 0x9878).unwrap(), 0x5E7, "count 0: 064939E0 does not call");
    let backdrop = m.global(cell::FOOTAGE_BACKDROP);
    m.put_u64(backdrop, BACKDROP).unwrap();
    m.put_u64(O + 0x9858, DEST).unwrap();
    m.put_u64(DEST as usize + 8, 0xD0).unwrap();
    m.put_u32(sets + 0x7B00 + 0x700, 1).unwrap();
    assert!(!po16::record_row(&mut m, None, &mut frame, 95).unwrap());
    assert_eq!(m.u64_at(O + 0x9878).unwrap(), 0xD0);
    // Set 1 has a null destination: its call returns 0.
    m.put_u64(O + 0x9880, 0x5E7).unwrap();
    m.put_u32(sets + 0x8210 + 0x700, 1).unwrap();
    assert!(!po16::record_row(&mut m, None, &mut frame, 95).unwrap());
    assert_eq!(m.u64_at(O + 0x9880).unwrap(), 0);
    passing_layer(&mut m, sets + 0x7B00);
    m.put_u64(sets + 0x7B00 + 0x90, 0x1234).unwrap();
    let error = po16::record_row(&mut m, None, &mut frame, 95).unwrap_err();
    let why = &refusal(&error).why;
    assert!(why.contains("set 0") && why.contains("06493D50") && why.contains("06495670"), "{why}");
}

#[test]
fn turbulent_row_follows_the_062badf0_gate() {
    let mut m = memory();
    let mut frame = mock_frame(-1);
    assert!(!po16::record_row(&mut m, None, &mut frame, 96).unwrap());
    let r = bank(&m) + 0x1E10;
    m.put_u8(r + 0x62, 1).unwrap();
    for at in [8, 0xC, 0x68] {
        m.put_f32(r + at, 1.0).unwrap();
    }
    let error = po16::record_row(&mut m, None, &mut frame, 96).unwrap_err();
    assert!(refusal(&error).why.contains("0CD28270"));
    m.put_f32(r + 0x68, f32::NAN).unwrap();
    assert!(!po16::record_row(&mut m, None, &mut frame, 96).unwrap(), "NaN strength fails");
}

#[test]
fn a_null_receiver_is_named() {
    let mut m = memory();
    let at = m.global(cell::RECEIVER);
    m.put_u64(at, 0).unwrap();
    let mut frame = mock_frame(-1);
    for seq in [93, 94, 95] {
        assert!(format!("{:#}", po16::record_row(&mut m, None, &mut frame, seq).unwrap_err()).contains("0D6FF3F0"), "{seq}");
    }
    assert!(po16::record_row(&mut m, None, &mut frame, 99).is_err());
}

#[test]
fn the_sites_own_every_row_of_po16() {
    let mut sites = SiteTable::default();
    sites.register(po16::PO, &po16::ROWS, Arc::new(po16::Po16Sites), false).unwrap();
    let def = &PASSES[pass_index(po16::PO).unwrap()];
    assert!(sites.owns_all(def));
    assert_eq!(def.spans, &[(90u16, 98u16)][..]);
}

// ---------------------------------------------------------------- ELF literals

fn elf() -> Option<Vec<u8>> {
    std::fs::read("D:/SkylineVice/_decomp/ps5-retail/eboot.elf").ok()
}

/// Bytes at an original-ELF VA through the program headers.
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

#[test]
fn literals_match_the_original_elf() {
    let Some(elf) = elf() else { return };
    let word = |va: u64| u32::from_le_bytes(at(&elf, va, 4).try_into().unwrap());
    for (va, bits) in [
        (0x09C7_A0C0, 0x0000_00FF),
        (0x09C7_C99C, 0xFFFF_FF81),
        (0x09C7_9E48, 0x007F_FFFF),
        (0x09C7_A2DC, 0x3F80_0000),
        (0x09C7_AE88, 0x3D74_552F),
        (0x09C7_E01C, 0xBEEE_7397),
        (0x09C7_B0C4, 0x3FBD_96DD),
        (0x09C7_A984, 0xC021_53F6),
        (0x09C7_A988, 0x4038_D96C),
        (0x09C7_B0AC, 0xBF80_0000),
        (0x09C7_A98C, 0xFF80_0000),
        (0x09C7_E4B0, 0x4301_0000),
        (0x09C7_A734, 0xC2FD_FFFF),
        (0x09C7_BC04, 0xBF00_0000),
        (0x09C7_A738, 0x3C5D_BE69),
        (0x09C7_BC38, 0x3D55_09F9),
        (0x09C7_D2E4, 0x3E77_3CC5),
        (0x09C7_AC3C, 0x3F31_68B3),
        (0x09C7_D9B4, 0x3F80_0016),
        (0x09C7_B9A8, 0x4000_0000),
        (0x09C7_DFFC, 0x3727_C5AC),
        (0x09C7_E294, 0x3C8E_FA35),
        (0x09C7_BE20, 0x8000_0000),
        (0x09C7_CBC8, 0x3B80_8081),
        (0x09C7_D2C8, 0x3DCC_CCCD),
        (0x09C7_B784, 0x3F00_0000),
    ] {
        assert_eq!(word(va), bits, "{va:08X}");
    }
    // The call sites the refusals and records name.
    for (va, callee) in [
        (site::CONSTANTS_152, 0x064B_0080u32),
        (site::TONEMAP_152, 0x062B_B670),
        (site::PHASE_WEAK, 0x0647_9FE0),
        (site::PHASE, 0x0647_9FE0),
        (site::LUT_BAKES, 0x01FE_D3A0),
        (site::FOOTAGE, 0x0649_39E0),
        (site::TURBULENT, 0x062B_ADF0),
        (site::CONSTANTS_157, 0x064B_0080),
        (site::TONEMAP_157, 0x062B_B670),
    ]
    .into_iter()
    .chain(po16::LUT_CALLS.iter().map(|&(va, ..)| (va, 0x0649_2830)))
    {
        let bytes = at(&elf, u64::from(va), 5);
        assert_eq!(bytes[0], 0xE8, "{va:08X} is a direct call");
        let rel = i32::from_le_bytes(bytes[1..5].try_into().unwrap());
        assert_eq!((va as i64 + 5 + i64::from(rel)) as u32, callee, "{va:08X}");
    }
}
