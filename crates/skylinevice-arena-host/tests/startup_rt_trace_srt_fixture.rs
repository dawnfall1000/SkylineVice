#[path = "../src/rt/startup_rt_trace_srt.rs"]
mod srt;
use srt::*;

#[test]
fn indirect_dimensions_distinguish_threads_and_groups() {
    let t = DispatchDimensions::decode([65, 17, 1], [8, 4, 1], 0x8061).unwrap();
    assert_eq!(t.groups, [9, 5, 1]);
    assert_eq!(t.thread_limit, Some([65, 17, 1]));
    let g = DispatchDimensions::decode([65, 17, 1], [32, 1, 1], 0x8041).unwrap();
    assert_eq!(g.groups, [65, 17, 1]);
    assert_eq!(g.thread_limit, None);
    assert!(DispatchDimensions::decode([1; 3], [0, 1, 1], 0).is_none());
    assert_eq!(
        DispatchDimensions::decode([0, u32::MAX, 1], [8, 2, 1], 0x20)
            .unwrap()
            .groups,
        [0, 0x80000000, 1]
    );
}

#[test]
fn binned_and_unbinned_pass_selection_preserves_variants() {
    assert_eq!(reflection_trace_pass(false, true, true, true), 19);
    assert_eq!(reflection_trace_pass(false, true, false, true), 18);
    for (profile, mixed, far, expected) in [
        (false, false, false, 20),
        (false, false, true, 21),
        (false, true, false, 22),
        (false, true, true, 23),
        (true, false, false, 24),
        (true, false, true, 25),
        (true, true, false, 26),
        (true, true, true, 27),
    ] {
        assert_eq!(reflection_trace_pass(true, mixed, far, profile), expected);
    }
}

#[test]
fn mixed_global_pair_is_not_part_of_the_srt() {
    let raw = [0, 0, 0x100, 8, 0x200, 9, 0, 0, 1, 1, 0x300, 10];
    let mixed = TracerUserData::decode(26, &raw).unwrap();
    assert_eq!(mixed.srt.len(), 10);
    assert_eq!(mixed.scene_parent, 0x0000_0008_0000_0100);
    assert_eq!(mixed.pass_load_base, 0x0000_0009_0000_0200);
    assert_eq!(mixed.internal_global_table, Some(0x0000_000a_0000_0300));
    assert!(TracerUserData::decode(22, &raw).is_none());
    assert_eq!(
        TracerUserData::decode(22, &raw[..10])
            .unwrap()
            .internal_global_table,
        None
    );
    assert!(TracerUserData::decode(17, &raw[..5]).is_none());
    assert!(stage_user_data(44).is_none());
}

#[test]
fn argument_record_offset_bit_is_not_an_initiator_flag() {
    let source = RECORDER_SITES
        .iter()
        .find(|r| r.dispatch_call == 0x06332bc4)
        .unwrap();
    let DispatchSource::Indirect { offset, .. } = source.source else {
        panic!("expected indirect")
    };
    assert_eq!(offset.bytes(false, 0), Some(0x20));
    assert_eq!(offset.bytes(true, 0), Some(0x60));
    let stage = stage_user_data(18).unwrap();
    let dispatch =
        DispatchDimensions::decode([65, 17, 1], stage.workgroup, u32::from(stage.modifier))
            .unwrap();
    assert_eq!(dispatch.groups, [65, 17, 1]);
    assert_eq!(dispatch.thread_limit, None);
    assert_eq!(ArgumentOffset::ShaderBin.bytes(false, 7), Some(224));
    assert_eq!(ArgumentOffset::ShaderBin.bytes(false, u32::MAX), None);
}

#[test]
fn bin_records_match_the_trace_loader() {
    let origin = PixelCoord {
        x: 0x1234,
        y: 0xabcd,
    };
    assert_eq!(origin.words(), 0xabcd1234);
    assert_eq!(PixelCoord::from_word(0xabcd1234), origin);
    let first = RayBinChunk::decode(0x00000123);
    assert_eq!(
        first,
        RayBinChunk {
            base: 0x123,
            lanes: 32
        }
    );
    let tail = RayBinChunk::decode(0xa8000143);
    assert_eq!(
        tail,
        RayBinChunk {
            base: 0x143,
            lanes: 21
        }
    );
    assert_eq!(tail.ray_index(20), Some(0x157));
    assert_eq!(tail.ray_index(21), None);
}

#[test]
fn tracer_pass_local_tables_do_not_alias_sgpr_tokens() {
    let grid = tracer_table(18).unwrap();
    let binned = tracer_table(27).unwrap();
    let shadow = tracer_table(31).unwrap();
    assert_eq!(
        (grid.primary_bvh, grid.three_word_vbuffer),
        (0x30, Some(0x120))
    );
    assert_eq!(binned.bin_headers_and_coords, Some([0x20, 0x30]));
    assert_eq!(
        (binned.far_bvh, binned.three_word_vbuffer),
        (Some(0x10), Some(0x130))
    );
    assert_eq!(shadow.auxiliary_buffer_writes, &[0xa0]);
    assert_eq!(shadow.three_word_vbuffer, None);
    assert!(tracer_table(17).is_none());
}

#[test]
fn vbuffer_unpack_keeps_unidentified_fields_raw() {
    let hit = VBufferWords([0xdbaa_bc01, 0x0247_fe25, 0xd812_07fa]);
    assert_eq!(
        hit.fields(),
        VBufferFields {
            f16_or_status: 0x3c01,
            flag0: true,
            quantized0: 0x3aa,
            field0_hi: 27,
            key_low10: 0x225,
            field1_mid7: 0x7f,
            field1_hi15: 0x123,
            quantized1: 0x7fa,
            field2_mid17: 0x10240,
            flags2: 13,
        }
    );
    assert_eq!(
        TraceScalars {
            mode: 2,
            scalar2: 100,
            branch_bit: false
        }
        .recorder_words(),
        [2, 0, 100, 0]
    );
}
