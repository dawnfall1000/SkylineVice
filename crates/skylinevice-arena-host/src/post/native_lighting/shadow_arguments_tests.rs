use super::*;

fn span(id: u64, bytes: u64) -> BufferSpan {
    BufferSpan {
        allocation: id,
        publication: 7,
        offset: 0,
        bytes,
        capacity: bytes,
        storage: true,
        indirect: true,
    }
}
fn storage(layout: StorageLayout) -> ClassifierStorage {
    let a = span(1, 800);
    let l = span(2, layout.list_bytes);
    let c = span(3, 200);
    let i = span(4, layout.intermediate_bytes);
    ClassifierStorage {
        arguments: a,
        arguments_writable: a,
        list: l,
        list_writable: l,
        list_sampled: l,
        counters: c,
        counters_writable: c,
        counters_sampled: c,
        intermediate: i,
        intermediate_writable: i,
        intermediate_sampled: i,
    }
}
#[test]
fn shadow_argument_layout_25_slots_18_reads_not_padding() {
    assert_eq!(size_of::<ArgumentSlot>(), 32);
    assert_eq!(std::mem::offset_of!(ArgumentSlot, untouched), 12);
    assert_eq!(ARGUMENT_BYTES, 25 * 32);
    assert_eq!(RevealSlot::new(17).unwrap().read_range(), 0x220..0x22c);
    assert_eq!(RevealSlot::new(18), Err(ShadowError::SlotOutOfBounds));
    assert_eq!(
        RevealSlot::new(0).unwrap().variation_constant(350).unwrap(),
        11200
    );
    assert!(RevealSlot::new(0).unwrap().variation_constant(351).is_err());
}
#[test]
fn shadow_allocation_sizes_and_alias_generations() {
    let layout = StorageLayout::for_extent([1920, 1080]).unwrap();
    assert_eq!(layout.tiles, [120, 68]);
    assert_eq!(layout.list_bytes, 128 * 1024);
    assert_eq!(layout.intermediate_bytes, 8 * 100);
    let mut s = storage(layout);
    s.validate(layout, 256).unwrap();
    s.arguments_writable.publication = 8;
    assert_eq!(s.validate(layout, 256), Err(ShadowError::AliasMismatch));
    s = storage(layout);
    s.list_writable = s.arguments;
    assert_eq!(s.validate(layout, 256), Err(ShadowError::AliasMismatch));
    assert!(StorageLayout::for_extent([0, 2]).is_err());
}
#[test]
fn shadow_invalid_ranges_alignment_usage_overflow_and_overlap() {
    for mut a in [span(1, 799), span(1, 800)] {
        a.indirect = false;
        let expected = if a.bytes < 800 {
            ShadowError::InvalidRange
        } else {
            ShadowError::MissingUsage
        };
        assert_eq!(a.validate(4, 800, true), Err(expected));
    }
    let mut a = span(1, 800);
    a.offset = 2;
    a.capacity = 802;
    assert_eq!(a.validate(4, 800, true), Err(ShadowError::InvalidAlignment));
    a.offset = u64::MAX - 4;
    a.capacity = u64::MAX;
    assert_eq!(a.validate(4, 800, true), Err(ShadowError::InvalidRange));
    assert_eq!(
        span(1, 800).validate(3, 800, true),
        Err(ShadowError::InvalidAlignment)
    );
    let layout = StorageLayout::for_extent([16, 16]).unwrap();
    let mut s = storage(layout);
    s.counters = s.arguments;
    s.counters_writable = s.arguments;
    s.counters_sampled = s.arguments;
    assert_eq!(s.validate(layout, 4), Err(ShadowError::AllocationOverlap));
}
#[test]
fn shadow_label_ready_cannot_replace_real_producers() {
    let mut w = ArgumentWrites::default();
    assert_eq!(w.reveal(), Err(ShadowError::MissingInitialization));
    assert!(w.emitted(ClassifierKernel::CopyCounts).is_err());
    w.emitted(ClassifierKernel::UnifiedClearRaster).unwrap();
    assert!(w.reveal().is_err());
    w.emitted(ClassifierKernel::ClassifyTiles).unwrap();
    assert!(w.emitted(ClassifierKernel::ReduceRaster).is_err());
    assert!(w.reveal().is_err()); // mandatory CS124 may not be omitted
    w.emitted(ClassifierKernel::BalanceCost).unwrap();
    w.emitted(ClassifierKernel::ReduceRaster).unwrap();
    w.emitted(ClassifierKernel::CopyCounts).unwrap();
    assert_eq!(w.reveal(), Err(ShadowError::MissingList));
    w.emitted(ClassifierKernel::WriteRasterList).unwrap();
    w.reveal().unwrap();
    w.emitted(ClassifierKernel::UnifiedClearRay).unwrap();
    assert!(w.reveal().is_err());
}
#[test]
fn shadow_reclassification_invalidates_previous_arguments_and_lists() {
    let mut w = ArgumentWrites::default();
    for k in [
        ClassifierKernel::UnifiedClearRay,
        ClassifierKernel::ClassifyTiles,
        ClassifierKernel::BalanceCost,
        ClassifierKernel::ReduceRay,
        ClassifierKernel::CopyCounts,
        ClassifierKernel::WriteRayList,
    ] {
        w.emitted(k).unwrap();
    }
    w.reveal().unwrap();
    assert!(w.emitted(ClassifierKernel::BalanceCost).is_err());
    assert!(w.emitted(ClassifierKernel::ClassifyTiles).is_err());
    w.emitted(ClassifierKernel::UnifiedClearRay).unwrap();
    assert!(w.reveal().is_err());
    assert_eq!(ClassifierKernel::CopyCounts.local(), [25, 1, 1]);
}
