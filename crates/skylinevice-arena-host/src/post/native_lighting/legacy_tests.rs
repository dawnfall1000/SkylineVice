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
fn arm(selector: u16) -> LegacyArmSelection {
    LegacyArmSelection { selector, variation: 0 }
}
fn empty_selection() -> LegacySelection {
    LegacySelection {
        frame: FrameIdentity {
            view: 1,
            selected_scene_row: 2,
            publication: 3,
        },
        enabled_by_title: true,
        first_draw: false,
        optional_third: false,
        item_counts: [0; 3],
        tail_fullscreen: false,
        prepass_selection: None,
        rectangle_selection: arm(4),
        item_selections: [None; 3],
    }
}
#[test]
fn required_tail_cannot_be_ignored() {
    let mut selection = empty_selection();
    selection.tail_fullscreen = true;
    let error = PreparedLegacy::prepare(selection, vec![], vec![], vec![]).err().unwrap();
    assert!(error.to_string().contains("tail fullscreen"));
}
#[test]
fn empty_streams_still_clear_before_second_mips() {
    use ExpectedStep::{Draw, Mips};
    use LegacyTargetId::{First7fe8, Second8028};
    let mut selection = empty_selection();
    assert_eq!(
        selection.expected_steps().unwrap(),
        [Draw(Second8028, None, arm(4)), Mips(Second8028)]
    );
    selection.first_draw = true;
    selection.optional_third = true;
    selection.prepass_selection = Some(arm(0));
    assert_eq!(
        selection.expected_steps().unwrap(),
        [
            Draw(First7fe8, None, arm(0)),
            Mips(First7fe8),
            Draw(Second8028, None, arm(4)),
            Mips(Second8028)
        ]
    );
}
#[test]
fn rectangle_follows_all_second_chunks_before_optional_third() {
    use ExpectedStep::{Draw, Mips};
    use LegacyTargetId::{Optional8030, Second8028};
    let mut selection = empty_selection();
    selection.optional_third = true;
    selection.item_counts = [0, 1025, 5];
    selection.item_selections = [None, Some(arm(2)), Some(arm(3))];
    assert_eq!(
        selection.expected_steps().unwrap(),
        [
            Draw(Second8028, Some((0, 1024)), arm(2)),
            Draw(Second8028, Some((1024, 1)), arm(2)),
            Draw(Second8028, None, arm(4)),
            Draw(Optional8030, Some((0, 5)), arm(3)),
            Mips(Second8028),
        ]
    );
}
#[test]
fn rectangle_requires_expanded_triangle_list() {
    assert_eq!(rectangle_vertices(&[(0, slice(24 * 24))]).unwrap(), 24);
    assert!(rectangle_vertices(&[(0, slice(12 * 24))]).is_err());
    assert!(rectangle_vertices(&[]).is_err());
}
