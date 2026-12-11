use super::*;
use ash::vk::Handle;
fn slice(bytes: u64) -> BufferSlice {
    BufferSlice {
        buffer: vk::Buffer::from_raw(1),
        offset: 0,
        range: bytes,
        lease: Arc::new(()),
    }
}
#[test]
fn legacy_chunks_six_vertices_never_one_triangle_per_item() {
    assert!(item_chunks(0).is_empty());
    assert_eq!(item_chunks(1), vec![(0, 1)]);
    assert_eq!(item_chunks(1025), vec![(0, 1024), (1024, 1)]);
    let mut chunk = LegacyItemChunk {
        first_item: 0,
        items: 1024,
        vertices: slice(1024 * 288),
        stride: 48,
        settings_constants: slice(48),
        item_constants: slice(32),
    };
    assert!(chunk.validate().is_ok());
    chunk.vertices.range = 1024 * 3 * 48;
    assert!(chunk.validate().is_err());
    chunk.vertices.range = 1024 * 288;
    chunk.items = 1025;
    assert!(chunk.validate().is_err());
}
#[test]
fn three_actual_targets_have_two_distinct_mip_producers() {
    assert_eq!(
        LegacyTargetId::First7fe8.facts(),
        (vk::Format::R8G8B8A8_UNORM, 512, 6)
    );
    assert_eq!(
        LegacyTargetId::Second8028.facts(),
        (vk::Format::R8G8_UNORM, 1024, 6)
    );
    assert_eq!(
        LegacyTargetId::Optional8030.facts(),
        (vk::Format::R8_UNORM, 1024, 1)
    );
    assert_eq!(DICTIONARY_TEXTURE_HASH, 0x3472ef9e);
}
#[test]
fn required_tail_cannot_be_ignored() {
    let selection = LegacySelection {
        frame: FrameIdentity {
            view: 1,
            selected_scene_row: 2,
            publication: 3,
        },
        enabled_by_title: true,
        first_draw: false,
        optional_third: false,
        item_counts: [0; 3],
        tail_fullscreen: true,
        prepass_selection: None,
        item_selections: [None; 3],
    };
    assert!(PreparedLegacy::prepare(selection, vec![], vec![], vec![]).is_err());
}
