use std::sync::Arc;

use ash::vk::Handle;

use super::super::title_mem::FakeMemory;
use super::*;

const IMAGE: usize = 0x10000;
const GROUP: usize = 0x20000;
const ARRAY: usize = 0x30000;
const ORDINAL: u32 = 3;
const ITEM: usize = 0x40000;
const VB: usize = 0x50000;
const IB: usize = 0x60000;
const DECL: usize = 0x70000;
const LAYOUT: usize = 0x80000;
const SET: usize = 0x90000;
const WRAPPER: usize = 0xa0000;

fn fixture(index_stride: u16, count: u32) -> FakeMemory {
    let mut mem = FakeMemory::default();
    for (address, value) in [
        (GROUP + 8, ARRAY),
        (ARRAY + 8 * ORDINAL as usize, ITEM),
        (ITEM + 8, VB),
        (ITEM + 0x10, IB),
        (ITEM + 0x20, DECL),
        (ITEM + 0x40, WRAPPER),
        (VB + 0x40, LAYOUT),
    ] {
        mem.put_u64(address, value as u64).unwrap();
    }
    mem.put_u32(VB + 8, 8).unwrap();
    mem.write(VB + 0xc, &0xa018u16.to_le_bytes()).unwrap();
    mem.put_u32(IB + 8, count).unwrap();
    mem.write(IB + 0xc, &(0xd000 | index_stride).to_le_bytes())
        .unwrap();
    mem
}

fn backing(handle: u64, base: u64, size: u64, generation: u64) -> RootBacking {
    RootBacking {
        buffer: vk::Buffer::from_raw(handle),
        base,
        size,
        generation,
        lease: Arc::new(()),
    }
}

fn acquire_classic(mem: &dyn TitleMemory, index_backing: RootBacking) -> Result<GeometryPacket> {
    acquire_with(
        mem,
        IMAGE,
        GROUP,
        ORDINAL,
        Pass::Classic,
        Selection::RequireAbsent,
        |image, root| {
            assert_eq!(image, IMAGE);
            Ok(Some(match root {
                VB => backing(3, 0x100, 256, 10),
                IB => index_backing.clone(),
                _ => panic!("unexpected root {root:#x}"),
            }))
        },
    )
}

#[test]
fn decodes_classic_metadata_and_index_sizes() {
    for (width, index_type) in [(2, vk::IndexType::UINT16), (4, vk::IndexType::UINT32)] {
        let packet = acquire_classic(&fixture(width, 6), backing(4, 0x200, 64, 11)).unwrap();
        assert_eq!(
            (packet.group, packet.item_index, packet.item),
            (GROUP, ORDINAL, ITEM)
        );
        assert_eq!(packet.meshlet_selection, None);
        assert_eq!(packet.meshlet_wrapper, Some(WRAPPER));
        assert_eq!(
            packet.vertex_source,
            VertexSource {
                root: VB,
                generation: 10,
                declaration: DECL,
                layout: LAYOUT,
                count: 8,
                stride: 24,
            }
        );
        assert_eq!(
            (
                packet.vertex().root,
                packet.vertex().generation,
                packet.vertex().slice.offset
            ),
            (VB, 10, 0x100)
        );
        assert_eq!(
            (
                packet.index().root,
                packet.index().generation,
                packet.index().slice.offset
            ),
            (IB, 11, 0x200)
        );
        assert_eq!(
            (
                packet.index_type,
                packet.index_count,
                packet.index().slice.range
            ),
            (index_type, 6, 6 * u64::from(width))
        );
    }
}

#[test]
fn index_count_must_fit_the_leased_range_and_base_must_align() {
    let cases = [
        (2, 6, 0x200, 11, "index count exceeds leased range"),
        (4, 6, 0x200, 23, "index count exceeds leased range"),
        (
            4,
            u32::MAX,
            0x200,
            u64::from(u32::MAX),
            "index count exceeds leased range",
        ),
        (4, 6, 0x202, 24, "index root base is not aligned"),
        (3, 6, 0x200, 24, "unsupported index element width 3"),
        (2, 0, 0x200, 24, "empty indexed draw"),
        (2, 6, u64::MAX - 1, 24, "invalid native backing"),
    ];
    for (width, count, base, size, message) in cases {
        let err = acquire_classic(&fixture(width, count), backing(4, base, size, 11))
            .err()
            .unwrap();
        assert!(err.to_string().contains(message), "{err:#}");
    }
}

#[test]
fn unsupported_routes_do_not_acquire_or_fall_back() {
    let mut mem = fixture(2, 6);
    for (pass, expected) in [
        (Pass::Ngg, UnsupportedRoute::Ngg),
        (Pass::RawVertexPulling, UnsupportedRoute::RawVertexPulling),
    ] {
        let err = acquire_with(
            &mem,
            IMAGE,
            GROUP,
            ORDINAL,
            pass,
            Selection::RequireAbsent,
            |_, _| panic!("must not resolve any backing on an unsupported pass"),
        )
        .err()
        .unwrap();
        assert_eq!(err.downcast_ref::<UnsupportedRoute>(), Some(&expected));
    }
    mem.put_u64(ITEM + 0x38, SET as u64).unwrap();
    let err = acquire_with(
        &mem,
        IMAGE,
        GROUP,
        ORDINAL,
        Pass::Classic,
        Selection::RequireAbsent,
        |_, _| panic!("must not resolve Path B roots when Path A may select"),
    )
    .err()
    .unwrap();
    assert_eq!(
        err.downcast_ref::<UnsupportedRoute>(),
        Some(&UnsupportedRoute::PathAMeshletSelection)
    );
    let packet = acquire_with(
        &mem,
        IMAGE,
        GROUP,
        ORDINAL,
        Pass::Classic,
        Selection::ProvenPathAUnreachable,
        |_, root| Ok(Some(backing(root as u64, 0x200, 256, 1))),
    )
    .unwrap();
    assert_eq!(packet.meshlet_selection, Some(SET));
    assert_eq!(packet.index().root, IB);
}

#[test]
fn missing_items_and_roots_refuse_without_fabricating_resources() {
    for (address, name) in [
        (GROUP + 8, "item array"),
        (ARRAY + 8 * ORDINAL as usize, "item"),
        (ITEM + 8, "vertex root"),
        (ITEM + 0x10, "index root"),
        (ITEM + 0x20, "vertex declaration"),
        (VB + 0x40, "vertex layout"),
    ] {
        let mut mem = fixture(2, 6);
        mem.put_u64(address, 0).unwrap();
        let err = acquire_with(
            &mem,
            IMAGE,
            GROUP,
            ORDINAL,
            Pass::Classic,
            Selection::RequireAbsent,
            |_, _| panic!("missing title inputs must refuse before lookup"),
        )
        .err()
        .unwrap();
        assert_eq!(err.to_string(), format!("world item: missing {name}"));
    }
    for (missing, role) in [(VB, "vertex"), (IB, "index")] {
        let err = acquire_with(
            &fixture(2, 6),
            IMAGE,
            GROUP,
            ORDINAL,
            Pass::Classic,
            Selection::RequireAbsent,
            |_, root| Ok((root != missing).then(|| backing(3, 0, 256, 1))),
        )
        .err()
        .unwrap();
        assert!(
            err.to_string()
                .contains(&format!("no native backing for {role} root"))
        );
    }
    let err = acquire_with(
        &fixture(2, 6),
        IMAGE,
        usize::MAX - 8,
        ORDINAL,
        Pass::Classic,
        Selection::RequireAbsent,
        |_, _| panic!("invalid pointer span must refuse before lookup"),
    )
    .err()
    .unwrap();
    assert!(err.to_string().contains("title field span overflows"));
}

fn draw_spec() -> DrawSpec {
    DrawSpec {
        vertex: Vec::new(),
        index: None,
        descriptors: Vec::new(),
        push: Vec::new(),
        call: DrawCall::Auto {
            vertex_count: 7,
            first_vertex: 1,
            instances: 2,
        },
        viewport: vk::Viewport::default().width(10.0),
        scissor: vk::Rect2D::default(),
        leases: Vec::new(),
    }
}

#[test]
fn address_reuse_does_not_change_the_packet_or_draw_lease() {
    let mem = fixture(2, 6);
    let vb_owner = Arc::new(1u8);
    let ib_owner = Arc::new(2u8);
    let vb_old = Arc::downgrade(&vb_owner);
    let ib_old = Arc::downgrade(&ib_owner);
    let mut vb = RootBacking {
        lease: vb_owner,
        ..backing(5, 0x100, 256, 11)
    };
    let mut ib = RootBacking {
        lease: ib_owner,
        ..backing(6, 0x200, 12, 21)
    };
    let acquire = |vb: &RootBacking, ib: &RootBacking| {
        let mut resolved = Vec::new();
        let packet = acquire_with(
            &mem,
            IMAGE,
            GROUP,
            ORDINAL,
            Pass::Classic,
            Selection::RequireAbsent,
            |_, root| {
                resolved.push(root);
                Ok(Some(match root {
                    VB => vb.clone(),
                    IB => ib.clone(),
                    _ => unreachable!(),
                }))
            },
        )
        .unwrap();
        assert_eq!(resolved, [VB, IB]);
        packet
    };
    let old = acquire(&vb, &ib);
    vb = backing(7, 0x300, 240, 12);
    ib = backing(8, 0x400, 16, 22);
    let new = acquire(&vb, &ib);
    assert_eq!((old.vertex().generation, new.vertex().generation), (11, 12));
    assert_eq!((old.index().generation, new.index().generation), (21, 22));

    let bindings = [VertexBinding {
        description: vk::VertexInputBindingDescription {
            binding: 2,
            stride: 24,
            input_rate: vk::VertexInputRate::VERTEX,
        },
        root_offset: 16,
        range: 192,
    }];
    let attributes = [vk::VertexInputAttributeDescription {
        location: 3,
        binding: 2,
        format: vk::Format::R32_SFLOAT,
        offset: 0,
    }];
    let input = ClassicVertexInput {
        source: old.vertex_source,
        bindings: &bindings,
        attributes: &attributes,
    };
    let mut old_draw = draw_spec();
    let mut new_draw = draw_spec();
    old.fill_draw_spec(&input, &mut old_draw).unwrap();
    assert!(new.fill_draw_spec(&input, &mut new_draw).is_err());
    let new_input = ClassicVertexInput {
        source: new.vertex_source,
        ..input
    };
    new.fill_draw_spec(&new_input, &mut new_draw).unwrap();
    drop(old);
    assert_eq!(old_draw.vertex[0].0, 2);
    assert_eq!(old_draw.vertex[0].1.buffer.as_raw(), 5);
    assert_eq!(old_draw.vertex[0].1.offset, 0x110);
    assert_eq!(old_draw.vertex[0].1.range, 192);
    assert_eq!(new_draw.vertex[0].1.buffer.as_raw(), 7);
    assert_eq!(new_draw.vertex[0].1.offset, 0x310);
    let (slice, ty) = old_draw.index.as_ref().unwrap();
    assert_eq!(
        (slice.buffer.as_raw(), slice.offset, slice.range, *ty),
        (6, 0x200, 12, vk::IndexType::UINT16)
    );
    let (slice, _) = new_draw.index.as_ref().unwrap();
    assert_eq!(
        (slice.buffer.as_raw(), slice.offset, slice.range),
        (8, 0x400, 12)
    );
    assert_eq!(
        old_draw.call,
        DrawCall::Indexed {
            index_count: 6,
            first_index: 0,
            vertex_offset: 0,
            instances: 1
        }
    );
    assert_eq!(old_draw.viewport.width, 10.0);
    assert!(vb_old.upgrade().is_some() && ib_old.upgrade().is_some());
    drop(old_draw);
    assert!(vb_old.upgrade().is_none() && ib_old.upgrade().is_none());
}

#[test]
fn invalid_vertex_input_leaves_draw_spec_unchanged() {
    let packet = acquire_classic(&fixture(2, 6), backing(4, 0x200, 12, 11)).unwrap();
    let mut spec = draw_spec();
    let original_call = spec.call;
    let bindings = [VertexBinding {
        description: vk::VertexInputBindingDescription::default(),
        root_offset: u64::MAX,
        range: 2,
    }];
    let input = ClassicVertexInput {
        source: packet.vertex_source,
        bindings: &bindings,
        attributes: &[],
    };
    assert!(
        packet
            .fill_draw_spec(&input, &mut spec)
            .unwrap_err()
            .to_string()
            .contains("vertex binding")
    );
    let attributes = [vk::VertexInputAttributeDescription {
        binding: 2,
        ..Default::default()
    }];
    let input = ClassicVertexInput {
        source: packet.vertex_source,
        bindings: &[],
        attributes: &attributes,
    };
    assert!(
        packet
            .fill_draw_spec(&input, &mut spec)
            .unwrap_err()
            .to_string()
            .contains("no supplied binding")
    );
    let input = ClassicVertexInput {
        source: VertexSource {
            layout: packet.vertex_source.layout + 8,
            ..packet.vertex_source
        },
        bindings: &[],
        attributes: &[],
    };
    assert!(
        packet
            .fill_draw_spec(&input, &mut spec)
            .unwrap_err()
            .to_string()
            .contains("does not match")
    );
    assert_eq!(spec.call, original_call);
    assert!(spec.index.is_none() && spec.vertex.is_empty());
}

#[test]
fn vertex_logical_size_must_fit_the_same_publication() {
    let error = acquire_with(
        &fixture(2, 6),
        IMAGE,
        GROUP,
        ORDINAL,
        Pass::Classic,
        Selection::RequireAbsent,
        |_, root| {
            Ok(Some(match root {
                VB => backing(3, 0x100, 191, 10), // title: 8 * 24 = 192 bytes
                IB => backing(4, 0x200, 12, 11),
                _ => unreachable!(),
            }))
        },
    )
    .err()
    .unwrap();
    assert!(
        error
            .to_string()
            .contains("vertex count exceeds leased range")
    );
}

#[test]
fn same_root_is_acquired_once_and_duplicate_bindings_are_rejected() {
    let mut mem = fixture(2, 6);
    mem.put_u64(ITEM + 0x10, VB as u64).unwrap();
    mem.write(VB + 0xC, &2u16.to_le_bytes()).unwrap();
    let mut calls = 0;
    let packet = acquire_with(
        &mem,
        IMAGE,
        GROUP,
        ORDINAL,
        Pass::Classic,
        Selection::RequireAbsent,
        |_, root| {
            calls += 1;
            assert_eq!(root, VB);
            Ok(Some(backing(3, 0x100, 256, 10)))
        },
    )
    .unwrap();
    assert_eq!(calls, 1);
    assert_eq!(packet.vertex().generation, packet.index().generation);
    let binding = VertexBinding {
        description: vk::VertexInputBindingDescription::default(),
        root_offset: 0,
        range: 16,
    };
    let bindings = [binding, binding];
    let input = ClassicVertexInput {
        source: packet.vertex_source,
        bindings: &bindings,
        attributes: &[],
    };
    let mut spec = draw_spec();
    assert!(
        packet
            .fill_draw_spec(&input, &mut spec)
            .unwrap_err()
            .to_string()
            .contains("duplicate vertex binding")
    );
    assert!(spec.vertex.is_empty() && spec.index.is_none());
}
