//! r225: the console surface the CPU lock stages for the mode-2 `im` lanes.
//!
//! Stock values come from the 0133E600 texture arm and its layout builder 0133EEE0 for the
//! description at ELF 02D60259 (128x72, kind 1, engine fmt 0x29 -> base 0x16, tile 0, 7 mips):
//! the tile-0 branch pads every row to `1 << [09EC6800 + 12*2]` = 64 elements (256 bytes),
//! sizes each level `rows * pitch << 2` and assigns offsets smallest level first
//! (`[a1+0x98+48*m]` = sum of the sizes of the levels above m). Literals were computed from the
//! ELF tables (target/wk-r225-jobim/stock_layout.py), not from the planner.
use sv_stream_bridge::startup_txd_layout::{TxdSourceDesc, plan_txd_layout, plan_txd_surface};

const IM_LANE: TxdSourceDesc = TxdSourceDesc {
    kind: 1,
    hw_format: 0x16,
    tile_mode: 0,
    width: 128,
    height: 72,
    depth_or_layers: 1,
    mip_levels: 7,
    footprint: 0,
};

/// (level, pitch bytes, rows, size, offset) from 0133EEE0 tile 0.
const STOCK: [(u32, usize, usize, usize, usize); 7] = [
    (0, 512, 72, 36864, 18688),
    (1, 256, 36, 9216, 9472),
    (2, 256, 18, 4608, 4864),
    (3, 256, 9, 2304, 2560),
    (4, 256, 5, 1280, 1280),
    (5, 256, 3, 768, 512),
    (6, 256, 2, 512, 0),
];
const STOCK_SLICE: usize = 55552; // [a1+0x70] = per-layer chain

#[test]
fn im_lane_surface_matches_0133eee0_tile0() {
    let layout = plan_txd_surface(IM_LANE).unwrap();
    assert_eq!(layout.source_bytes, STOCK_SLICE);
    assert_eq!(layout.source_layer_or_slab_stride, STOCK_SLICE);
    assert_eq!(layout.element_bytes(), 4);
    for (level, pitch, rows, size, offset) in STOCK {
        let mip = &layout.mips[level as usize];
        assert_eq!(mip.source_pitch_bytes, pitch, "level {level} pitch");
        assert_eq!(mip.source_bytes, size, "level {level} size");
        assert_eq!(mip.source_bytes / mip.source_pitch_bytes, rows, "level {level} rows");
        assert_eq!(mip.source_offset, offset, "level {level} offset");
    }
    // The footprint-checked entry still enforces its footprint.
    assert!(plan_txd_layout(IM_LANE).is_err());
    assert!(plan_txd_layout(TxdSourceDesc { footprint: STOCK_SLICE, ..IM_LANE }).is_ok());
}

#[test]
fn retile_is_the_inverse_of_detile() {
    let layout = plan_txd_surface(TxdSourceDesc { depth_or_layers: 2, ..IM_LANE }).unwrap();
    assert_eq!(layout.source_bytes, 2 * STOCK_SLICE);
    let mut span = vec![0u8; layout.source_bytes];
    let mut tights = Vec::new();
    for level in 0..7u32 {
        let mip = &layout.mips[level as usize];
        let tight: Vec<u8> = (0..mip.tight_layer_bytes * 2).map(|i| (i * 7 + level as usize) as u8).collect();
        layout.retile_mip(&tight, level, 0, 2, &mut span).unwrap();
        tights.push(tight);
    }
    for level in 0..7u32 {
        let mut back = vec![0u8; tights[level as usize].len()];
        layout.detile_mip(&span, level, 0, 2, &mut back).unwrap();
        assert_eq!(back, tights[level as usize], "level {level}");
    }
    // Level 0 row 1 of layer 1 lives at layer stride + level offset + one 512-byte pitch.
    let at = STOCK_SLICE + 18688 + 512;
    let tight0 = &tights[0][128 * 72 * 4 + 128 * 4..][..4];
    assert_eq!(&span[at..at + 4], tight0);
}
