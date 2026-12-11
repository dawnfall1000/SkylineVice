//! Tests of the terrain descriptor-table bank (PS 6100 index sites, dense remap, binder join).
use super::*;
use crate::startup_reader_draws::Table;
use crate::startup_sv_pixel_binding::binder::{PlannedBinding, StagePlan};
use sv_shader::ResourcePath;

const STRIDE: usize = 0x80;

fn constants(indices: [u32; 4]) -> Vec<u8> {
    let mut cb = vec![0xEEu8; CONSTANT_MIN_BYTES];
    for (byte, index) in CONSTANT_INDEX_BYTES.iter().zip(indices) {
        cb[*byte as usize..*byte as usize + 4].copy_from_slice(&index.to_le_bytes());
    }
    cb
}

fn rows(per_row: &[[u32; 3]]) -> Vec<u8> {
    let mut out = vec![0xCDu8; per_row.len() * STRIDE];
    for (r, indices) in per_row.iter().enumerate() {
        for (byte, index) in ROW_INDEX_BYTES.iter().zip(indices) {
            let at = r * STRIDE + *byte as usize;
            out[at..at + 4].copy_from_slice(&index.to_le_bytes());
        }
    }
    out
}

fn read(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

#[test]
fn every_ps6100_index_site_is_collected_in_read_order() {
    let cb = constants([0x10, 0x11, 0x12, 0x13]);
    let tiles = rows(&[[0x20, 0x21, 0x22], [0x30, 0x31, 0x32]]);
    let sites = heap_indices(&cb, &tiles, STRIDE).unwrap();
    assert_eq!(sites.len(), 4 + 2 * 3);
    assert_eq!(sites[0], (Site::Constant { byte: 0x144 }, 0x10));
    assert_eq!(sites[3], (Site::Constant { byte: 0x150 }, 0x13));
    assert_eq!(sites[4], (Site::Row { row: 0, byte: 0x78 }, 0x20));
    assert_eq!(sites[9], (Site::Row { row: 1, byte: 0x74 }, 0x32));
}

#[test]
fn dense_bank_rewrites_only_index_dwords_and_dedupes() {
    let cb = constants([0x9000, 0x9001, 0x9000, 0x9002]);
    let tiles = rows(&[[0x9001, 0x9003, 0x9003]]);
    let bank = plan(&cb, &tiles, STRIDE, |i| Some(format!("view{i:x}"))).unwrap();
    assert_eq!(bank.stock, vec![0x9000, 0x9001, 0x9002, 0x9003]);
    assert_eq!(bank.views, vec!["view9000", "view9001", "view9002", "view9003"]);
    assert_eq!(bank.count_bytes(), 4u32.to_le_bytes());
    assert_eq!(read(&bank.constants, 0x144), 0);
    assert_eq!(read(&bank.constants, 0x14C), 1);
    assert_eq!(read(&bank.constants, 0x140), 0);
    assert_eq!(read(&bank.constants, 0x150), 2);
    assert_eq!(read(&bank.rows, 0x78), 1);
    assert_eq!(read(&bank.rows, 0x70), 3);
    assert_eq!(read(&bank.rows, 0x74), 3);
    // Every other byte is the engine's own.
    for (k, (a, b)) in cb.iter().zip(&bank.constants).enumerate() {
        if !CONSTANT_INDEX_BYTES.iter().any(|&o| (o as usize..o as usize + 4).contains(&k)) {
            assert_eq!(a, b, "constants byte {k:#x} changed");
        }
    }
    for (k, (a, b)) in tiles.iter().zip(&bank.rows).enumerate() {
        if !ROW_INDEX_BYTES.iter().any(|&o| (o as usize..o as usize + 4).contains(&(k % STRIDE))) {
            assert_eq!(a, b, "row byte {k:#x} changed");
        }
    }
}

#[test]
fn unknown_index_refuses_and_names_the_site() {
    let cb = constants([1, 2, 3, 4]);
    let tiles = rows(&[[1, 2, 3], [1, 0xDEAD, 3]]);
    let err = plan(&cb, &tiles, STRIDE, |i| (i < 5).then_some(i)).unwrap_err().to_string();
    assert!(err.contains("tile row 1 +0x70 = 0xdead"), "{err}");
    let err = resolve_constants(&constants([1, 2, 0xBAD, 4]), |i| (i < 5).then_some(i)).unwrap_err().to_string();
    assert!(err.contains("constants+0x140"), "{err}");
}

#[test]
fn out_of_range_rows_name_stock_slot_zero_at_position_zero() {
    // A row past num_records reads 0 on the console (heap slot 0); natively it reads 0 too, so
    // position 0 must be slot 0's view, ahead of the first-read order.
    let cb = constants([0x9000, 0x9001, 0x9000, 0x9002]);
    let tiles = rows(&[[0x9001, 0, 0x9003]]);
    let bank = plan_out_of_range(&cb, &tiles, STRIDE, |i| Some(format!("view{i:x}"))).unwrap();
    assert_eq!(bank.stock, vec![OUT_OF_RANGE_INDEX, 0x9000, 0x9001, 0x9002, 0x9003]);
    assert_eq!(bank.views[0], "view0");
    assert_eq!(bank.count_bytes(), 5u32.to_le_bytes());
    assert_eq!(read(&bank.constants, 0x144), 1);
    assert_eq!(read(&bank.rows, 0x70), 0, "a live index 0 keeps position 0");
    assert_eq!(read(&bank.rows, 0x74), 4);
    // An out-of-range row of the native buffer is all zero: every index dword names position 0.
    let zero_row = [0u8; STRIDE];
    for byte in ROW_INDEX_BYTES {
        assert_eq!(bank.stock[read(&zero_row, byte as usize) as usize], OUT_OF_RANGE_INDEX);
    }
    // The first-read plan is unchanged.
    assert_eq!(plan(&cb, &tiles, STRIDE, |i| Some(i)).unwrap().stock, vec![0x9000, 0x9001, 0x9002, 0, 0x9003]);
}

#[test]
fn out_of_range_rows_refuse_without_a_slot_zero_view() {
    let cb = constants([1, 2, 3, 4]);
    let tiles = rows(&[[1, 2, 3]]);
    let err = plan_out_of_range(&cb, &tiles, STRIDE, |i| (i != 0).then_some(i)).unwrap_err().to_string();
    assert!(err.contains("tile row >= 1 (structured range check reads 0) = 0x0"), "{err}");
}

#[test]
fn malformed_ranges_refuse() {
    let cb = constants([1, 2, 3, 4]);
    assert!(heap_indices(&cb[..0x150], &rows(&[[1, 1, 1]]), STRIDE).is_err());
    assert!(heap_indices(&cb, &[0u8; STRIDE + 4], STRIDE).is_err());
    assert!(heap_indices(&cb, &[], STRIDE).is_err());
    assert!(heap_indices(&cb, &[0u8; 0x78], 0x78).is_err(), "stride must cover +0x78");
    assert!(heap_indices(&cb, &[0u8; 0x7E * 2], 0x7E).is_err(), "stride must be dword aligned");
}

// ---- binder join

fn desc(binding: u32, kind: DescKind, user: u16, chain: Vec<(u32, bool)>, byte: u32, detail: BindingDetail) -> Descriptor {
    Descriptor { set: 0, binding, kind, source: ResourcePath { user_sgpr: user, chain, byte, dynamic: false }, writable: false, detail }
}

fn sampled() -> DescKind {
    DescKind::SampledImage { dim: sv_shader::ImageDim::D2, arrayed: false, ms: false, comp: sv_shader::Comp::Float }
}

/// PS 6100 as the r54-p5 census reflects it (bindings 0..6) and the terrain pass 0 link layout
/// `02 04 ff ff 00 ..` (r55-n1 census): table stage 0 at user dword 2, stage 1 at 4, bank at 0.
fn ps6100() -> (Vec<Descriptor>, PassUserData) {
    let mut table = desc(1, sampled(), 0, vec![(0x10, true)], 0, BindingDetail::RuntimeSampledImageArray { entry_bytes: 32, dim: sv_shader::ImageDim::D2 });
    table.source.dynamic = true;
    let mut count = desc(6, DescKind::StorageBuffer, 0, vec![(0x10, true)], 0, BindingDetail::RuntimeSampledImageCount { array_binding: 1 });
    count.source.dynamic = true;
    let s = |b| desc(b, DescKind::Sampler { static_words: Some([146, 16773120, 83886080, 0]) }, 0xFFFF, vec![], 0, BindingDetail::Single);
    let pixel = vec![
        desc(0, DescKind::StorageBuffer, 4, vec![], 0x0, BindingDetail::Single),
        table,
        desc(2, DescKind::StorageBuffer, 4, vec![], 0x20, BindingDetail::Single),
        s(3),
        s(4),
        s(5),
        count,
    ];
    let user = PassUserData { tables: [Some(2), Some(4), None, None], global: Some(0), ..Default::default() };
    (pixel, user)
}

fn key(field: u16) -> SlotKey {
    SlotKey { stage: 1, table: Table::A, slot: 0x40 + field, dword: field }
}

fn planned(binding: u32, ty: vk::DescriptorType, slot: Option<SlotKey>, source: Source, d: &Descriptor) -> PlannedBinding {
    PlannedBinding { binding, ty, stages: vk::ShaderStageFlags::FRAGMENT, slot, immutable: None, source, detail: d.detail, kind: d.kind.clone() }
}

/// The plan the binder builds for PS 6100 alone (planned binding = sv binding + 10, to prove the
/// claim follows the remap and not the reflected number).
fn bind_plan(pixel: &[Descriptor]) -> BindPlan {
    let fs = vk::ShaderStageFlags::FRAGMENT;
    let sb = vk::DescriptorType::STORAGE_BUFFER;
    let mut bindings = vec![
        planned(10, sb, Some(key(0)), Source::Block { dword: 4, field: 0, class: Class::Buffer16 }, &pixel[0]),
        planned(11, vk::DescriptorType::SAMPLED_IMAGE, None, Source::Owner("bank".into()), &pixel[1]),
        planned(12, sb, Some(key(4)), Source::Block { dword: 4, field: 4, class: Class::Buffer16 }, &pixel[2]),
    ];
    for b in 3..6 {
        bindings.push(planned(10 + b, vk::DescriptorType::SAMPLER, None, Source::StaticSampler([0; 4]), &pixel[b as usize]));
    }
    bindings.push(planned(16, sb, None, Source::Owner("count".into()), &pixel[6]));
    BindPlan::fixture(
        bindings,
        vec![],
        vec![StagePlan { flags: fs, remap: (0..7).map(|b| (b, b + 10)).collect(), push_offset: 0, push_dwords: 7, user: vec![], user_at: 0, strides: vec![], meshlet_base: None }],
        vec![
            (fs, "binding 1: USER[0]{0x10}+0x0[]: RuntimeSampledImageArray".into()),
            (fs, "binding 6: USER[0]{0x10}+0x0[]: RuntimeSampledImageCount".into()),
            (fs, "push field buffer_stride (1 dwords at 6): no engine slot carries it".into()),
        ],
        vec![],
    )
}

#[test]
fn claim_serves_array_and_count_and_keeps_other_claims() {
    let (pixel, user) = ps6100();
    let plan = bind_plan(&pixel);
    let c = claim(&plan, &user, &pixel).unwrap();
    assert_eq!((c.array_binding, c.count_binding), (11, 16));
    assert_eq!((c.constants, c.rows), (key(0), key(4)));
    assert_eq!(c.unclaimed.len(), 1);
    assert!(c.unclaimed[0].1.starts_with("push field"));
}

#[test]
fn claim_refuses_a_bank_the_pass_does_not_link() {
    let (pixel, mut user) = ps6100();
    let plan = bind_plan(&pixel);
    user.global = None;
    assert!(claim(&plan, &user, &pixel).is_err());
    user.global = Some(2);
    assert!(claim(&plan, &user, &pixel).is_err(), "array root must be the linked bank dword");
}

#[test]
fn claim_refuses_a_slot_served_array_or_misplaced_rows() {
    let (pixel, user) = ps6100();
    let mut plan = bind_plan(&pixel);
    plan.bindings[1].source = Source::Block { dword: 0, field: 2, class: Class::Image32 };
    assert!(claim(&plan, &user, &pixel).is_err());
    let mut plan = bind_plan(&pixel);
    plan.bindings[2].source = Source::Block { dword: 4, field: 5, class: Class::Buffer16 };
    assert!(claim(&plan, &user, &pixel).is_err());
}
