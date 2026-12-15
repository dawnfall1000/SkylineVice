//! Unit tests of the shared `06492830` owner (`lut_bake.rs`): the AO1 section 94 selector, the
//! 2704 B record (offsets from the ELF stores `06492DF8..06493224`), the bound-image set and the
//! refusal list.

use super::*;
use std::collections::BTreeMap;
use std::sync::Arc;

const O: usize = 0x2_0000_0000;
const L: usize = 0x3_0000_0000;
const TEX: usize = 0x4_0000_0000;
const T: u64 = 0x5_0000_0000;

#[derive(Default)]
struct Mem(BTreeMap<usize, u8>);

impl Mem {
    fn put(&mut self, at: usize, bytes: &[u8]) {
        for (i, b) in bytes.iter().enumerate() {
            self.0.insert(at + i, *b);
        }
    }
    fn u8(&mut self, at: usize, v: u8) {
        self.put(at, &[v]);
    }
    fn u16(&mut self, at: usize, v: u16) {
        self.put(at, &v.to_le_bytes());
    }
    fn u32(&mut self, at: usize, v: u32) {
        self.put(at, &v.to_le_bytes());
    }
    fn f32(&mut self, at: usize, v: f32) {
        self.put(at, &v.to_le_bytes());
    }
    fn u64(&mut self, at: usize, v: u64) {
        self.put(at, &v.to_le_bytes());
    }
    fn read(&self, at: usize, out: &mut [u8]) -> Result<()> {
        for (i, b) in out.iter_mut().enumerate() {
            *b = self.0.get(&(at + i)).copied().unwrap_or(0);
        }
        Ok(())
    }
    /// A texture object at `at`: view `[+28]`, backing `[view+8]`, width `u16[+3A]`.
    fn texture(&mut self, at: usize, width: u16) {
        let view = at + 0x1000;
        self.u64(at + 0x28, view as u64);
        self.u64(view + 8, (at + 0x2000) as u64);
        self.u16(at + 0x3A, width);
    }
}

fn f(bytes: &[u8], at: usize) -> f32 {
    f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

fn layer(t: u8, n: i32) -> [u8; LAYER_BYTES] {
    let mut r = [0u8; LAYER_BYTES];
    r[0x880] = t;
    r[0x884..0x888].copy_from_slice(&n.to_le_bytes());
    r
}

fn call(target: u64, s1: bool) -> LutCall {
    LutCall { site: 0x0384_8176, layer: L, target, target_cell: 0x97F0, s1, edge: 33, pass: 0x9C }
}

/// A receiver with a 33-edge fallback texture, 16 slots `1+j`, base slot = slot 15, T slot 9,
/// record slot 11, and selector bytes `100 + i`.
fn receiver() -> Mem {
    let mut m = Mem::default();
    m.u64(O + o::FALLBACK_33, TEX as u64);
    m.texture(TEX, 33);
    for j in 0..LAYERS {
        m.u16(O + o::LAYER_SLOTS + 2 * j, (1 + j as u16) << 2);
    }
    m.u16(O + o::TARGET_SLOT, 9);
    m.u16(O + o::RECORD_SLOT, 11);
    for i in 0..32 {
        m.u8(O + o::SELECTORS + i, 100 + i as u8);
    }
    m.u64(T as usize + 8, 0x6_0000_0000);
    m
}

fn evaluate_on(m: &Mem, c: LutCall) -> LutBake {
    let read = |at: usize, out: &mut [u8]| m.read(at, out);
    evaluate(&Reader(&read), O, c).unwrap()
}

// ---------------------------------------------------------------- selector

#[test]
fn selector_rule_is_unchanged() {
    let idx = config_index;
    assert_eq!(idx(0, 0, true, false, false), 7, "special");
    assert_eq!(idx(0, 0, false, false, false), 6, "identity");
    assert_eq!(idx(0, -3, false, true, false), 6, "identity ignores S1");
    assert_eq!([idx(0, 4, false, false, false), idx(0, 5, false, false, false), idx(0, 9, false, false, false)], [0, 1, 2]);
    assert_eq!([idx(0, 4, false, true, false), idx(0, 8, false, true, false), idx(0, 16, false, true, false)], [3, 4, 5]);
    assert_eq!(idx(1, 0, false, false, false), 0, "t != 0, n <= 0: Blend4");
    assert_eq!(idx(0, 16, false, false, true), 12, "Blend16 compute");
    assert_eq!(idx(0, 0, false, false, true), 16, "identity compute");
    assert_eq!(idx(1, 4, false, false, true), 19, "t 1: WithBaseLayer bank");
    assert_eq!(idx(1, 5, false, true, true), 23, "S1, t=1: no constructor recipe");
    assert_eq!(idx(1, 0, true, false, true), 26, "special with t 1 and T");
    assert_eq!(config_stage(16).unwrap().0, 0xA153_3E32);
    assert_eq!(config_stage(19).unwrap().1, "LUT3DBlend4LayersWithBaseLayerCompute CS952");
    assert!(config_stage(8).is_none() && config_stage(9).is_none() && config_stage(22).is_none());
    assert_eq!(groups(33), [5, 5, 33]);
}

#[test]
fn selection_reads_t_n_and_the_first_ordered_special_entry() {
    let s = selection(&layer(0, 0), true, false);
    assert_eq!((s.index, s.j, s.special, s.compute), (16, 6, None, true));
    let mut r = layer(0, 0);
    r[0x180..0x184].copy_from_slice(&SPECIAL_LAYER.to_le_bytes());
    r[0x190..0x194].copy_from_slice(&f32::NAN.to_le_bytes());
    assert_eq!(selection(&r, true, false).special, None, "NaN strength fails (vucomiss; jbe)");
    r[0x190..0x194].copy_from_slice(&0.5f32.to_le_bytes());
    let s = selection(&r, true, true);
    assert_eq!((s.special, s.j, s.index), (Some(3), 7, 17));
    // Entry 0 is not a candidate; entry 16 is.
    let mut r = layer(0, 2);
    r[0..4].copy_from_slice(&SPECIAL_LAYER.to_le_bytes());
    r[0x10..0x14].copy_from_slice(&1.0f32.to_le_bytes());
    assert_eq!(selection(&r, false, false).j, 0);
    r[0x800..0x804].copy_from_slice(&SPECIAL_LAYER.to_le_bytes());
    r[0x810..0x814].copy_from_slice(&1.0f32.to_le_bytes());
    assert_eq!(selection(&r, false, false).special, Some(16));
    // t unmasked.
    assert_eq!(selection(&layer(2, 4), true, false).index, 28);
}

// ---------------------------------------------------------------- record

fn graded_layer(t: u8) -> [u8; LAYER_BYTES] {
    let mut r = layer(t, 3);
    r[0x888..0x88C].copy_from_slice(&0.5f32.to_le_bytes());
    for j in 0..LAYERS {
        let e = 0x80 * j;
        let v = |k: usize| (j * 100 + k) as f32;
        for (k, at) in [0x90usize, 0xB4, 0xB8, 0xBC, 0xC0, 0xC4, 0xC8, 0xD0, 0xD4, 0xD8, 0xDC, 0xE0, 0xE4, 0xE8, 0xEC, 0xF0].iter().enumerate() {
            r[e + at..e + at + 4].copy_from_slice(&v(k).to_le_bytes());
        }
        // Exponent input: -2 (< -1 -> 0.25), 0.5 (exp2 1 = 2), 3 (min 1 -> exp2 2 = 4), else 0 (1).
        let x: f32 = match j {
            0 => -2.0,
            1 => 0.5,
            2 => 3.0,
            _ => 0.0,
        };
        r[e + 0xCC..e + 0xD0].copy_from_slice(&x.to_le_bytes());
    }
    r
}

#[test]
fn record_fill_follows_the_06492830_stores() {
    let l = graded_layer(0);
    let rec = fill_record(&RecordInputs { layer: &l, edge: 33, layer_widths: None, base_width: None });
    let b = &rec.bytes;
    assert_eq!(b.len(), RECORD_BYTES);
    let mut sum = 0.0f32;
    for j in 0..LAYERS {
        let (r, base) = (16 * j, (j * 100) as f32);
        let w = 0.5 * base;
        sum = w + sum;
        assert_eq!([f(b, r), f(b, r + 4), f(b, r + 8), f(b, r + 12)], [w, 0.0, 0.0, 0.0], "weight {j}");
        assert_eq!([f(b, 0x110 + r), f(b, 0x114 + r), f(b, 0x118 + r), f(b, 0x11C + r)], [base + 1.0, base + 2.0, base + 3.0, base + 1.0]);
        assert_eq!([f(b, 0x210 + r), f(b, 0x214 + r), f(b, 0x218 + r), f(b, 0x21C + r)], [base + 4.0, base + 5.0, base + 6.0, base + 4.0]);
        assert_eq!([f(b, 0x310 + r), f(b, 0x31C + r), f(b, 0x410 + r), f(b, 0x41C + r)], [base + 7.0, base + 10.0, base + 11.0, base + 14.0]);
        let exponent = match j {
            0 => 0.25,
            1 => 2.0,
            2 => 4.0,
            _ => 1.0,
        };
        for k in 0..4 {
            assert_eq!(f(b, 0x510 + r + 4 * k), exponent, "exponent {j}");
            assert_eq!(f(b, 0x610 + r + 4 * k), base + 15.0, "broadcast {j}");
        }
    }
    assert_eq!(f(b, 0x100), if sum < 0.0 { 1.0 } else { 1.0 - sum.min(1.0) });
    assert_eq!(f(b, 0x100), 0.0, "sum > 1 clamps the base weight to 0");
    assert_eq!(&b[0x104..0x110], &[0; 12]);
    assert_eq!(&b[0x710..0x720], &[0; 16], "no special entry");
    assert_eq!(f(b, 0x720), (1.0f64 / 32.0) as f32);
    assert_eq!(i32::from_le_bytes(b[0x724..0x728].try_into().unwrap()), 33);
    // T null, t 0: the extent lanes are not stored; the gaps are stack bytes stock never writes.
    assert_eq!(
        rec.defined,
        vec![0..0x728, 0x730..0x780, 0x790..0x7E0, 0x7F0..0x840, 0x860..0x8B0, 0x8C0..0x910, 0x920..0x970]
    );
    assert!(b[0x728..].iter().all(|&x| x == 0));
}

#[test]
fn record_fill_negative_sum_special_entry_and_extent_lanes() {
    let mut l = graded_layer(1);
    l[0x888..0x88C].copy_from_slice(&(-0.001f32).to_le_bytes());
    let e = 0x80 * 5;
    l[e..e + 4].copy_from_slice(&SPECIAL_LAYER.to_le_bytes());
    l[e + 0x10..e + 0x14].copy_from_slice(&0.75f32.to_le_bytes());
    for (k, v) in [1.5f32, 2.5, 3.5, 4.5].iter().enumerate() {
        l[e + 0x20 + 4 * k..e + 0x24 + 4 * k].copy_from_slice(&v.to_le_bytes());
    }
    let widths: [u16; LAYERS] = std::array::from_fn(|j| 17 + j as u16);
    let rec = fill_record(&RecordInputs { layer: &l, edge: 33, layer_widths: Some(widths), base_width: Some(65) });
    let b = &rec.bytes;
    assert_eq!(f(b, 0x100), 1.0, "negative sum (vcmpltss sum, 0) selects 1.0");
    assert_eq!([f(b, 0x710), f(b, 0x714), f(b, 0x718), f(b, 0x71C)], [1.5, 2.5, 3.5, 0.75], "(e[20], e[24], e[28], e[10])");
    // With the base (t != 0) its extent lanes at 0xA80 replace layer 15's (same offset).
    for j in 0..LAYERS - 1 {
        let w = f32::from(widths[j]);
        let at = 0x990 + 16 * j;
        assert_eq!([f(b, at), f(b, at + 4), f(b, at + 8), f(b, at + 12)], [(w - 1.0) / w, 0.5 / w, 0.0, 0.0]);
    }
    assert_eq!([f(b, 0xA80), f(b, 0xA84), f(b, 0xA88), f(b, 0xA8C)], [64.0 / 65.0, 0.5 / 65.0, 0.0, 0.0]);
    assert_eq!(rec.defined[rec.defined.len() - 2..], [0x920..0x970, 0x990..0xA90], "0x970..0x990 stays undefined");
}

// ---------------------------------------------------------------- one call over title memory

#[test]
fn evaluate_reads_the_fixture_layer_bindings_and_widths() {
    let mut m = receiver();
    m.put(L, &graded_layer(0));
    m.u32(L + 0x884, 0);
    // Layer 2 has its own texture; the others fall back to [O+20] (edge 33).
    let own = TEX + 0x10_0000;
    m.texture(own, 9);
    m.u64(L + 0x88 + 0x80 * 2, own as u64);
    m.u16(O + o::LAYER_SLOTS + 2 * 7, 0);
    // Effect technique table: selector 116 (config 16) -> first pass 0x1A3.
    let effect = 0x7_0000_0000usize;
    m.u64(O + o::EFFECT, effect as u64);
    m.u64(effect + 0xC68, (effect + 0x100) as u64);
    m.u32(effect + 0x100 + 4 * 116, 0x1A3 << 15 | 0x7FFF);
    let bake = evaluate_on(&m, call(T, false));
    assert_eq!((bake.selection.index, bake.selector, bake.first_pass), (16, 116, Some(0x1A3)));
    assert_eq!(bake.target_backing, 0x6_0000_0000);
    assert_eq!((bake.target_slot, bake.record_slot), (9, 11));
    assert_eq!(bake.textures.len(), LAYERS, "t 0: no base");
    assert!(!bake.textures[2].fallback && bake.textures[2].texture == own && bake.textures[3].fallback);
    let rec = &bake.record.bytes;
    assert_eq!(f(rec, 0x990 + 16 * 2), 8.0 / 9.0);
    assert_eq!(f(rec, 0x990), 32.0 / 33.0);
    // Slot 0 binds nothing.
    assert_eq!(bake.bound().len(), LAYERS - 1);
    assert!(bake.bound().iter().all(|t| t.j != 7));
    // Raster arm: no extent lanes, no target reads.
    let raster = evaluate_on(&m, call(0, false));
    assert_eq!((raster.selection.index, raster.target_backing, raster.first_pass), (6, 0, None));
    assert!(!raster.record.defined.iter().any(|r| r.contains(&0x990)));
}

#[test]
fn last_binding_wins_across_dirty_bits() {
    let mut m = receiver();
    m.put(L, &graded_layer(1));
    m.u16(O + o::LAYER_SLOTS, 64 | 3);
    let bake = evaluate_on(&m, call(T, false));
    let bound = bake.bound();
    assert_eq!(bound.len(), LAYERS - 1);
    assert!(bound.iter().all(|t| t.j != 0 && t.j != 15));
    assert_eq!(bound.last().unwrap().j, LAYERS);
}

#[test]
fn base_layer_rebinds_slot_15_for_t_1() {
    let mut m = receiver();
    let mut l = graded_layer(1);
    let base = TEX + 0x20_0000;
    l[8..16].copy_from_slice(&(base as u64).to_le_bytes());
    m.put(L, &l);
    m.texture(base, 65);
    m.u16(O + o::BASE_SLOT, 16 << 2);
    let bake = evaluate_on(&m, call(T, false));
    assert_eq!(bake.selection.index, 19, "t 1, n 3: Blend4 WithBaseLayer");
    assert_eq!(bake.textures.len(), LAYERS + 1);
    let bound = bake.bound();
    assert_eq!(bound.len(), LAYERS, "the base supersedes layer 15 on its slot");
    assert_eq!((bound[LAYERS - 1].j, bound[LAYERS - 1].texture), (LAYERS, base));
    assert_eq!(f(&bake.record.bytes, 0xA80), 64.0 / 65.0);
}

#[test]
fn null_texture_is_an_error_not_a_guess() {
    let mut m = receiver();
    m.u64(O + o::FALLBACK_33, 0);
    m.put(L, &layer(0, 0));
    let read = |at: usize, out: &mut [u8]| m.read(at, out);
    let error = evaluate(&Reader(&read), O, call(T, false)).unwrap_err();
    assert!(format!("{error:#}").contains("receiver fallback are null"), "{error:#}");
}

#[test]
fn mounted_lut_uses_selector_not_config_index_and_preserves_guest_pass() {
    use crate::startup_effect_readiness::{PassReadiness, PassStages, StageId, TechniqueReadiness};

    // Keep the synthetic absolute pass distinct from the config index (19) and selector (16).
    let bytes = b"LUT3DBlend4LayersWithBaseLayerCompute";
    let effect = EffectReadinessEntry {
        ordinal: 224,
        name: 0..0,
        local_stages: Default::default(),
        side_records: vec![],
        techniques: (0..=16).map(|ordinal| TechniqueReadiness {
            ordinal, word: 0, name: 0..bytes.len(), passes: 21..22,
        }).collect(),
        passes: (0..=21).map(|ordinal| PassReadiness {
            ordinal, record: 0..0, side_indices: [None; 4],
            stages: PassStages::Compute(StageId { family: 5, ordinal: 952 }),
        }).collect(),
    };
    let mut m = receiver();
    m.put(L, &layer(1, 4));
    m.u8(O + o::SELECTORS + 19, 16);
    let mut bake = evaluate_on(&m, call(T, false));
    assert_eq!((bake.selection.index, bake.selector, bake.first_pass), (19, 16, None));
    let (request, selected) = select_lut_pass(&bake, &effect, bytes).unwrap();
    assert_eq!((request.effect, request.technique_ordinal, request.relative_pass), ("postfx_lut", 16, 0));
    assert_eq!((selected.technique_hash, selected.absolute_pass, selected.stage.ordinal), (0xFA48_CC28, 21, 952));
    let identity = ProgramIdentity {
        effect: EFFECT,
        technique_ordinal: 16,
        technique_hash: 0xFA48_CC28,
        relative_pass: 0,
        absolute_pass: 21,
        stage: StageId { family: 5, ordinal: 952 },
        workgroup: [8, 8, 1],
    };
    check_program(request, selected, identity).unwrap();
    for wrong in [
        ProgramIdentity { absolute_pass: 24, ..identity },
        ProgramIdentity { stage: StageId { family: 5, ordinal: 955 }, ..identity },
        ProgramIdentity { technique_ordinal: 19, ..identity },
    ] {
        assert!(check_program(request, selected, wrong).is_err());
    }
    bake.first_pass = Some(21);
    assert_eq!(select_lut_pass(&bake, &effect, bytes).unwrap().1, selected);
    bake.first_pass = Some(0);
    let error = select_lut_pass(&bake, &effect, bytes).unwrap_err();
    assert!(error.to_string().contains("guest first pass 0 disagrees with mounted first pass 21"));
    assert_eq!(bake.first_pass, Some(0));
    bake.first_pass = None;
    bake.selection.index = 20;
    assert!(select_lut_pass(&bake, &effect, bytes).is_err(), "wrong technique hash");
    bake.selector = 0xff;
    assert!(select_lut_pass(&bake, &effect, bytes).unwrap_err().to_string().contains("FF miss"));
}

#[test]
fn dictionary_fallback_captures_the_published_record_token() {
    let mut m = receiver();
    let record = TEX + 0x60;
    m.u64(TEX + 0x28, record as u64);
    m.u64(record + 8, TEX as u64);
    m.u64(record + 0x18, 0x1234_5678_aaaa_bbbb);
    let bake = evaluate_on(&m, call(T, false));
    let first = bake.bound()[0];
    assert!(first.fallback);
    assert_eq!((first.texture, first.view, first.backing), (TEX, record, TEX));
    assert_eq!(first.token, 0x1234_5678_aaaa_bbbb);
}

#[test]
fn dictionary_lut_requires_a_float_colour_volume() {
    let range = vk::ImageSubresourceRange {
        aspect_mask: vk::ImageAspectFlags::COLOR,
        base_mip_level: 0, level_count: 1, base_array_layer: 0, layer_count: 1,
    };
    let desc = TxdViewDescription {
        format: vk::Format::R16G16B16A16_SFLOAT,
        components: Default::default(),
        extent: vk::Extent3D { width: 33, height: 33, depth: 33 },
        mip_levels: 1, array_layers: 1,
        view_type: vk::ImageViewType::TYPE_3D,
        range,
    };
    check_dictionary_volume(desc).unwrap();
    for bad in [
        TxdViewDescription { view_type: vk::ImageViewType::TYPE_2D, ..desc },
        TxdViewDescription { format: vk::Format::R32_UINT, ..desc },
        TxdViewDescription { array_layers: 2, ..desc },
        TxdViewDescription { extent: vk::Extent3D { depth: 0, ..desc.extent }, ..desc },
        TxdViewDescription { range: vk::ImageSubresourceRange { level_count: 2, ..range }, ..desc },
        TxdViewDescription { range: vk::ImageSubresourceRange { aspect_mask: vk::ImageAspectFlags::DEPTH, ..range }, ..desc },
    ] {
        assert!(check_dictionary_volume(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn primary_storage_facts_distinguish_view_usage_and_volume_depth() {
    use ash::vk::Handle;
    let image = vk::Image::from_raw(1);
    let view = vk::ImageView::from_raw(2);
    let extent = vk::Extent3D { width: 33, height: 33, depth: 33 };
    let usage = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE | vk::ImageUsageFlags::COLOR_ATTACHMENT;
    let facts = storage_facts(image, view, extent, usage, 91).unwrap();
    assert_eq!(facts.allocation_generation, 91);
    assert_eq!(facts.view_format, vk::Format::R16G16B16A16_SFLOAT);
    assert_eq!((facts.image_type, facts.view_type), (vk::ImageType::TYPE_3D, vk::ImageViewType::TYPE_3D));
    assert_eq!(facts.usage, usage);
    assert_eq!(facts.view_usage, vk::ImageUsageFlags::STORAGE);
    assert_eq!(facts.components.r, vk::ComponentSwizzle::IDENTITY);
    assert_eq!((facts.extent.depth, facts.layers, facts.view_range.layer_count), (33, 1, 1));
    assert_eq!((facts.mips, facts.view_range.level_count), (1, 1));
    assert!(storage_facts(image, view, vk::Extent3D { depth: 1, ..extent }, usage, 91).is_err());
    assert!(storage_facts(image, view, extent, vk::ImageUsageFlags::SAMPLED, 91).is_err());
    assert!(storage_facts(image, view, extent, usage, 0).is_err());
    assert!(storage_facts(image, vk::ImageView::null(), extent, usage, 91).is_err());
}

#[test]
fn dictionary_facts_preserve_default_view_and_publication_generation() {
    use ash::vk::Handle;
    let image = vk::Image::from_raw(1);
    let view = vk::ImageView::from_raw(2);
    let desc = TxdViewDescription {
        format: vk::Format::R16G16B16A16_SFLOAT,
        components: vk::ComponentMapping { r: vk::ComponentSwizzle::B, ..Default::default() },
        extent: vk::Extent3D { width: 33, height: 33, depth: 33 },
        mip_levels: 3, array_layers: 1,
        view_type: vk::ImageViewType::TYPE_3D,
        range: vk::ImageSubresourceRange {
            aspect_mask: vk::ImageAspectFlags::COLOR,
            base_mip_level: 0, level_count: 3, base_array_layer: 0, layer_count: 1,
        },
    };
    let usage = vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_SRC;
    let token = 0x1234_5678_aaaa_bbbb;
    let facts = dictionary_facts(desc, image, view, usage, token).unwrap();
    assert_eq!((facts.image, facts.view), (image, view));
    assert_eq!((facts.usage, facts.view_usage), (usage, usage));
    assert_eq!((facts.image_type, facts.view_type), (vk::ImageType::TYPE_3D, desc.view_type));
    assert_eq!((facts.extent, facts.mips, facts.layers), (desc.extent, 3, 1));
    assert_eq!((facts.view_format, facts.components.r), (desc.format, vk::ComponentSwizzle::B));
    assert_eq!((facts.view_range.level_count, facts.view_range.layer_count), (3, 1));
    assert_eq!((facts.samples, facts.tiling), (vk::SampleCountFlags::TYPE_1, vk::ImageTiling::OPTIMAL));
    assert_eq!(facts.allocation_generation, token as u64);
    assert!(dictionary_facts(desc, image, view, usage, 0).is_err());
    assert!(dictionary_facts(desc, image, view, vk::ImageUsageFlags::TRANSFER_DST, token).is_err());
    assert!(dictionary_facts(desc, image, vk::ImageView::null(), usage, token).is_err());
}

#[test]
fn uploaded_layer_requires_a_published_colour_volume() {
    let extent = vk::Extent3D { width: 33, height: 33, depth: 33 };
    let range = vk::ImageSubresourceRange {
        aspect_mask: vk::ImageAspectFlags::COLOR,
        base_mip_level: 1,
        level_count: 2,
        base_array_layer: 0,
        layer_count: 1,
    };
    let d3 = vk::ImageViewType::TYPE_3D;
    let ready = Some(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL);
    check_sampled_volume(d3, range, extent, 1, 3, ready).unwrap();
    for bad in [
        vk::ImageSubresourceRange { aspect_mask: vk::ImageAspectFlags::DEPTH, ..range },
        vk::ImageSubresourceRange { base_array_layer: 1, ..range },
        vk::ImageSubresourceRange { layer_count: 2, ..range },
        vk::ImageSubresourceRange { level_count: 0, ..range },
        vk::ImageSubresourceRange { level_count: 3, ..range },
        vk::ImageSubresourceRange { base_mip_level: u32::MAX, ..range },
    ] {
        assert!(check_sampled_volume(d3, bad, extent, 1, 3, ready).is_err(), "{bad:?}");
    }
    assert!(check_sampled_volume(vk::ImageViewType::TYPE_2D_ARRAY, range, extent, 1, 3, ready).is_err());
    assert!(check_sampled_volume(d3, range, extent, 2, 3, ready).is_err());
    assert!(check_sampled_volume(d3, range, vk::Extent3D { depth: 0, ..extent }, 1, 3, ready).is_err());
    for layout in [None, Some(vk::ImageLayout::TRANSFER_DST_OPTIMAL), Some(vk::ImageLayout::UNDEFINED)] {
        let error = check_sampled_volume(d3, range, extent, 1, 3, layout).unwrap_err();
        assert!(error.to_string().contains("tracked read-only upload layout"), "{error:#}");
    }
}

#[test]
fn stock_descriptor_reports_both_registry_misses() {
    // An embedded +60 record with a stock descriptor at +18. A null title image keeps
    // the transient planner inactive without requiring a mapped executable.
    let mut shell = [0usize; 32];
    let backing = shell.as_ptr() as usize;
    shell[(0x60 + 8) / size_of::<usize>()] = backing;
    shell[(0x60 + 0x18) / size_of::<usize>()] = 1;
    let layer = LutTexture {
        j: 0, texture: backing, fallback: true, view: shell.as_ptr() as usize + 0x60, backing, token: 1, width: 33, slot: 1,
    };
    let error = LiveOwners { image: 0 }.sampled(&layer, 156).err().expect("stock descriptor has no upload receipt");
    let reason = format!("{error:#}");
    for expected in ["stock descriptor", "texfamily sampled read", "native record unavailable", "mounted TXD token 0x1", "transient mode is inactive"] {
        assert!(reason.contains(expected), "{reason}");
    }
}

// ---------------------------------------------------------------- refusals

/// Owners that know some views and the target.
struct Owners {
    sampled: Vec<usize>,
    target: bool,
}

fn resolved(owner: &str) -> ResolvedImage {
    ResolvedImage { owner: owner.into(), image: vk::Image::null(), view: vk::ImageView::null(), facts: None, txd_upload: None, lease: Arc::new(()) }
}

impl LutOwners for Owners {
    fn sampled(&self, texture: &LutTexture, _: u16) -> Result<ResolvedImage> {
        if self.sampled.contains(&texture.view) { Ok(resolved("texfamily")) } else { bail!("no owner of view {:#x}", texture.view) }
    }
    fn storage(&self, target: u64, _: u64, pass: u16) -> Result<ResolvedImage> {
        ensure!(self.target && pass == 0x9C, "no bank owner of {target:#x}");
        Ok(resolved("postfx bank ID 0x17"))
    }
}

fn row(m: &Mem, calls: &[LutCall], owners: &dyn LutOwners) -> RowReport {
    let read = |at: usize, out: &mut [u8]| m.read(at, out);
    run_row(&Reader(&read), O, calls, owners).unwrap()
}

fn reflected_row() -> (RowReport, Vec<lut_slots::Binding>) {
    use crate::startup_reader_draws::{SlotKey, Table};
    use lut_slots::Source;
    let mut m = receiver();
    m.put(L, &layer(0, 0));
    let calls = [call(T, false), LutCall { site: 0x0384_8194, ..call(T, false) }];
    let mut report = row(&m, &calls, &Owners { sampled: vec![TEX + 0x1000], target: true });
    let key = |slot, dword| SlotKey { stage: 1, table: Table::B, slot, dword };
    let bindings = vec![
        (key(846, 0), Source::Layer(1)),
        (key(854, 4), Source::Layer(15)),
        (key(847, 12), Source::Layer(0)),
        (key(848, 28), Source::Layer(2)),
    ];
    for (i, call) in report.resolved.iter_mut().enumerate() {
        let images = call.as_mut().unwrap();
        images.bindings = Some(bindings.clone());
        images.layers[1].2.owner = "shared".into();
        images.layers[15].2.owner = format!("base{i}");
        images.layers[0].2.owner = "shared".into();
        images.layers[3].2.owner = "unused".into();
    }
    (report, bindings)
}

#[test]
fn reflected_uploads_keep_descriptor_aliases_and_skip_unused_layers() -> Result<()> {
    let (mut report, bindings) = reflected_row();
    // UploadPoint is minted only by a real queue. Use synthetic point
    // identities to exercise the same projection without inventing a fence.
    let points = report.layer_dependencies(|image| (image.owner != "texfamily").then(|| image.owner.clone()))?;
    assert_eq!(points, ["shared", "base0", "base1"]);
    assert!(report.txd_upload_points()?.is_empty());
    for call in &report.resolved {
        assert_eq!(call.as_ref().unwrap().bindings.as_ref(), Some(&bindings));
    }
    report.resolved[0].as_mut().unwrap().bindings = Some(vec![(bindings[0].0, lut_slots::Source::Layer(99))]);
    assert!(report.txd_upload_points().unwrap_err().to_string().contains("missing layer 99"));
    Ok(())
}

#[test]
fn binding_summary_keeps_alias_slots_and_skips_unreferenced_owners() {
    let (report, _) = reflected_row();
    let summary = report.binding_summary();
    let calls = summary.split(" | ").collect::<Vec<_>>();
    assert_eq!(calls.len(), 2, "{summary}");
    for (i, site) in ["03848176", "03848194"].into_iter().enumerate() {
        let line = calls[i];
        assert!(line.starts_with(site), "{line}");
        assert!(line.contains("B846=Layer(1)") && line.contains("B847=Layer(0)"), "{line}");
        assert_eq!(line.matches("owner=[shared] txd_receipt=false facts=missing").count(), 2, "{line}");
        assert!(line.contains(&format!("owner=[base{i}]")), "{line}");
        assert!(!line.contains("unused"), "{line}");
    }
}

#[test]
fn binding_summary_distinguishes_missing_images_slots_and_layers() {
    let (mut report, bindings) = reflected_row();
    report.resolved[0] = None;
    report.resolved[1].as_mut().unwrap().bindings = None;
    let summary = report.binding_summary();
    assert!(summary.contains("03848176 missing image join"), "{summary}");
    assert!(summary.contains("03848194 missing slot join"), "{summary}");

    report.resolved[1].as_mut().unwrap().bindings = Some(vec![
        (bindings[0].0, lut_slots::Source::Layer(99)),
        bindings[1],
    ]);
    let summary = report.binding_summary();
    assert!(summary.contains("B846=Layer(99) missing layer join"), "{summary}");
    assert!(summary.contains("owner=[base1]"), "{summary}");
}

#[test]
fn mixed_row_retains_resolved_leases_in_call_order() {
    let mut m = receiver();
    m.put(L, &layer(0, 0));
    let missing = LutCall { pass: 0x9D, ..call(T, false) };
    let calls = [call(0, false), call(T, false), missing];
    let report = row(&m, &calls, &Owners { sampled: vec![TEX + 0x1000], target: true });
    assert_eq!(report.resolved.len(), calls.len());
    assert_eq!(report.programs.len(), calls.len());
    assert!(report.programs.iter().all(Option::is_none), "CPU-only owners never create a device");
    assert_eq!(report.bakes.iter().map(|b| b.call).collect::<Vec<_>>(), calls);
    assert!(report.lines[0].contains("raster arm") && report.resolved[0].is_none());
    assert!(report.lines[1].contains(DISPATCH_FRONTIER));
    assert!(report.lines[2].contains("MissingPublication") && report.resolved[2].is_none());
    let images = report.resolved[1].as_ref().unwrap();
    assert_eq!(images.layers.len(), LAYERS);
    let target = Arc::downgrade(&images.target.lease);
    let layer = Arc::downgrade(&images.layers[0].2.lease);
    assert!(target.upgrade().is_some() && layer.upgrade().is_some());
    drop(report);
    assert!(target.upgrade().is_none() && layer.upgrade().is_none());
}

#[test]
fn pass_disagreement_keeps_all_image_diagnostics() {
    struct Mismatch;
    impl LutOwners for Mismatch {
        fn mounted_pass(&self, receiver: usize, _: &LutBake) -> Result<Option<MountedLutPass>> {
            assert_eq!(receiver, O);
            bail!("guest first pass 0 disagrees with mounted first pass 21")
        }
        fn sampled(&self, texture: &LutTexture, pass: u16) -> Result<ResolvedImage> {
            Unowned.sampled(texture, pass)
        }
        fn storage(&self, target: u64, backing: u64, pass: u16) -> Result<ResolvedImage> {
            Unowned.storage(target, backing, pass)
        }
    }
    let mut m = receiver();
    m.put(L, &layer(1, 4));
    let report = row(&m, &[call(T, false)], &Mismatch);
    let line = &report.lines[0];
    for expected in ["disagrees with mounted", "MissingPublication", "T [O+97F0]", "layer 0 texture", "base 16 texture"] {
        assert!(line.contains(expected), "{line}");
    }
    assert!(!line.contains(DISPATCH_FRONTIER));
}

#[test]
fn refusal_lists_every_missing_owner_with_its_record() {
    let mut m = receiver();
    m.put(L, &layer(0, 0));
    let own = TEX + 0x10_0000;
    m.texture(own, 33);
    m.u64(L + 0x88 + 0x80 * 4, own as u64);
    let calls = [call(T, false), call(0, false)];
    // Nothing resolves: T and both distinct views are named, the raster call refuses by arm.
    let report = row(&m, &calls, &Owners { sampled: vec![], target: false });
    let compute = &report.lines[0];
    assert!(compute.contains("MissingPublication") && compute.contains("T [O+97F0]") && compute.contains("0398B1D0"), "{compute}");
    assert!(compute.contains(&format!("view {:#x}", own + 0x1000)) && compute.contains(&format!("view {:#x}", TEX + 0x1000)), "{compute}");
    assert!(compute.contains("layer 4") && compute.contains("layer 15") && compute.contains("(receiver fallback)"), "{compute}");
    assert!(report.lines[1].contains("raster arm"), "{}", report.lines[1]);
    // Only the own texture missing: T is not listed, the remaining miss is.
    let report = row(&m, &calls[..1], &Owners { sampled: vec![TEX + 0x1000], target: true });
    let line = &report.lines[0];
    assert!(!line.contains("T [O+97F0]") && line.contains("layer 4 texture") && !line.contains("layer 5 texture"), "{line}");
    // Everything resolved: the dispatch frontier is named (no silent success).
    let report = row(&m, &calls[..1], &Owners { sampled: vec![TEX + 0x1000, own + 0x1000], target: true });
    assert!(report.lines[0].contains(DISPATCH_FRONTIER) && report.lines[0].contains("16 bound layer images"), "{}", report.lines[0]);
    // The unowned context names every input too.
    let report = row(&m, &calls[..1], &Unowned);
    assert!(report.lines[0].contains("no native image registry"), "{}", report.lines[0]);
}

#[test]
fn configuration_past_the_constructor_rows_refuses_by_index() {
    let mut m = receiver();
    m.put(L, &layer(1, 5));
    m.u64(L + 8, TEX as u64);
    let report = row(&m, &[call(T, true)], &Owners { sampled: vec![TEX + 0x1000], target: true });
    assert!(report.lines[0].contains("config 23") && report.lines[0].contains("past the constructor rows"), "{}", report.lines[0]);
}
