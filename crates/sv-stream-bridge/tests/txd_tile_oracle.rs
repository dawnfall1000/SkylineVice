//! GPU-free: startup TXD plan and CPU detile against golden vectors from the
//! vendored KytyPS5 tiler (tools/kyty-tile-oracle -> tests/data/txd_tile_oracle.tsv),
//! for engine tile modes 0 (SW_LINEAR, incl. 1D), 5 (SW_4KB_S) and 9 (SW_64KB_S).
use sv_stream_bridge::startup_txd_layout::{TxdSourceDesc, plan_txd_layout};

const ORACLE: &str = include_str!("data/txd_tile_oracle.tsv");

struct Mip {
    offset: usize,
    size: usize,
    pitch: usize,
    tail: [usize; 2],
    fnv: u64,
}

struct Case {
    name: String,
    desc: TxdSourceDesc,
    bpe: usize,
    total: usize,
    slice: usize,
    first_tail: usize,
    mips: Vec<Mip>,
}

fn number(field: &str) -> usize {
    match field.strip_prefix("0x") {
        Some(hex) => usize::from_str_radix(hex, 16).unwrap(),
        None => field.parse().unwrap(),
    }
}

fn cases() -> Vec<Case> {
    let mut cases: Vec<Case> = Vec::new();
    for line in ORACLE.lines().filter(|line| !line.starts_with('#')) {
        let f: Vec<_> = line.split('\t').collect();
        match f[0] {
            "case" => {
                let n = |i: usize| number(f[i]);
                cases.push(Case {
                    name: f[1].to_owned(),
                    desc: TxdSourceDesc {
                        kind: n(2) as u8,
                        hw_format: n(3) as u8,
                        tile_mode: n(4) as u8,
                        width: n(5) as u32,
                        height: n(6) as u32,
                        depth_or_layers: n(7) as u32,
                        mip_levels: n(8) as u32,
                        footprint: n(10),
                    },
                    bpe: n(9),
                    total: n(10),
                    slice: n(11),
                    first_tail: n(12),
                    mips: Vec::new(),
                });
            }
            "mip" => cases.last_mut().unwrap().mips.push(Mip {
                offset: number(f[2]),
                size: number(f[3]),
                pitch: number(f[4]),
                tail: [number(f[6]), number(f[7])],
                fnv: u64::from_str_radix(f[8], 16).unwrap(),
            }),
            other => panic!("oracle line {other}: reference refused a case"),
        }
    }
    cases
}

fn fnv(indices: impl Iterator<Item = u32>) -> u64 {
    indices.fold(0xcbf2_9ce4_8422_2325, |hash, index| {
        index.to_le_bytes().into_iter().fold(hash, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)
        })
    })
}

#[test]
fn plans_match_kyty_tiler() {
    let cases = cases();
    assert!(cases.len() >= 90, "{} oracle cases", cases.len());
    assert!(
        cases
            .iter()
            .any(|case| case.desc.tile_mode == 0 && case.desc.kind == 0)
    );
    for modes in [0, 5, 9] {
        assert!(
            cases
                .iter()
                .any(|case| case.desc.tile_mode == modes && case.desc.kind == 3)
        );
    }
    for case in &cases {
        let name = &case.name;
        let layout = plan_txd_layout(case.desc).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(layout.source_bytes, case.total, "{name} total");
        assert_eq!(
            layout.source_layer_or_slab_stride, case.slice,
            "{name} slice"
        );
        assert_eq!(layout.mips.len(), case.mips.len(), "{name} levels");
        for (level, (ours, kyty)) in layout.mips.iter().zip(&case.mips).enumerate() {
            let tail = level >= case.first_tail;
            assert_eq!(ours.source_offset, kyty.offset, "{name} mip {level} offset");
            assert_eq!(ours.source_bytes, kyty.size, "{name} mip {level} size");
            assert_eq!(
                ours.source_pitch_bytes,
                kyty.pitch * case.bpe,
                "{name} mip {level} pitch"
            );
            assert_eq!(
                ours.tail_origin,
                tail.then_some(kyty.tail),
                "{name} mip {level} tail"
            );
        }
        // The footprint guard still refuses any other size.
        let mut short = case.desc;
        short.footprint -= case.bpe;
        assert!(
            plan_txd_layout(short).is_err(),
            "{name} accepted a wrong footprint"
        );
    }
}

/// The synthetic tiled input holds each storage element's own index. Elements
/// narrower than the index are detiled once per index byte plane.
#[test]
fn cpu_detile_matches_kyty_tiler() {
    for case in cases() {
        let name = &case.name;
        let layout = plan_txd_layout(case.desc).unwrap();
        let elements = case.total / case.bpe;
        let planes = 4usize.div_ceil(case.bpe);
        let sources: Vec<Vec<u8>> = (0..planes)
            .map(|plane| {
                let mut source = vec![0u8; case.total];
                for (index, element) in source.chunks_exact_mut(case.bpe).enumerate() {
                    let bytes = (index as u32).to_le_bytes();
                    for (j, byte) in element.iter_mut().enumerate().take(4) {
                        *byte = bytes.get(plane * case.bpe + j).copied().unwrap_or(0);
                    }
                }
                source
            })
            .collect();
        assert!(elements <= u32::MAX as usize);
        let layers = layout.array_layers;
        for (level, mip) in layout.mips.iter().enumerate() {
            let len = mip.tight_layer_bytes * layers as usize;
            let mut indices = vec![0u32; len / case.bpe];
            for (plane, source) in sources.iter().enumerate() {
                let mut tight = vec![0u8; len];
                layout
                    .detile_mip(source, level as u32, 0, layers, &mut tight)
                    .unwrap_or_else(|e| panic!("{name} mip {level}: {e}"));
                for (index, element) in indices.iter_mut().zip(tight.chunks_exact(case.bpe)) {
                    for (j, &byte) in element.iter().enumerate().take(4) {
                        let shift = 8 * (plane * case.bpe + j);
                        if shift < 32 {
                            *index |= u32::from(byte) << shift;
                        }
                    }
                }
            }
            assert_eq!(
                fnv(indices.into_iter()),
                case.mips[level].fnv,
                "{name} mip {level} detiled element order"
            );
        }
    }
}

/// Descriptions and stock totals the title produced (target/r167.out `mkbk`
/// cfg +0x18 and `view` backing +0x54), engine format mapped to the base
/// format by sv-prim startup_txd_view.
#[test]
fn live_descriptions_plan_to_live_totals() {
    // (engine fmt, hw fmt, tile mode, width, height, layers, mips, total)
    const LIVE: &[(u8, u8, u8, u32, u32, u32, u32, usize)] = &[
        (0x62, 0xb5, 9, 512, 512, 32, 10, 0xc0_0000),
        (0x53, 0xb1, 9, 256, 256, 32, 9, 0x40_0000),
        (0x62, 0xb5, 9, 256, 256, 48, 9, 0x60_0000),
        (0x53, 0xb1, 9, 256, 256, 8, 9, 0x10_0000),
        (0x62, 0xb5, 9, 256, 256, 16, 9, 0x20_0000),
        (0x53, 0xb1, 9, 256, 256, 64, 9, 0x80_0000),
        (0x53, 0xb1, 9, 256, 256, 48, 9, 0x60_0000),
        (0x47, 0xa9, 9, 256, 256, 64, 9, 0x40_0000),
        (0x62, 0xb5, 9, 1024, 1024, 1, 9, 0x16_0000),
        (0x63, 0xb6, 9, 1024, 1024, 1, 9, 0x16_0000),
        (0x63, 0xb6, 5, 512, 512, 1, 8, 0x5_6000),
        (0x62, 0xb5, 5, 256, 256, 1, 7, 0x1_6000),
        (0x47, 0xa9, 5, 512, 512, 1, 8, 0x2_b000),
        (0x47, 0xa9, 5, 4, 4, 1, 1, 0x1000),
        (0x47, 0xa9, 5, 1024, 1024, 1, 9, 0xa_b000),
        (0x4e, 0xae, 5, 1024, 512, 1, 8, 0xa_c000),
        (0x47, 0xa9, 5, 1024, 512, 1, 8, 0x5_6000),
        (0x48, 0xaa, 5, 512, 512, 1, 8, 0x2_b000),
        (0x47, 0xa9, 5, 256, 256, 1, 7, 0xb000),
        (0x1c, 0x38, 5, 32, 16, 1, 1, 0x1000),
    ];
    for &(engine, hw_format, tile_mode, width, height, layers, mip_levels, total) in LIVE {
        let desc = TxdSourceDesc {
            kind: 1,
            hw_format,
            tile_mode,
            width,
            height,
            depth_or_layers: layers,
            mip_levels,
            footprint: total,
        };
        let layout =
            plan_txd_layout(desc).unwrap_or_else(|e| panic!("engine {engine:#x} {desc}: {e}"));
        assert_eq!(layout.source_bytes, total, "engine {engine:#x} {desc}");
        assert_eq!(
            layout.tile_bytes,
            if tile_mode == 9 { 0x1_0000 } else { 0x1000 }
        );
    }
}

/// The r171a stop: a 1D RGBA8 sRGB texture (engine fmt 0x1d, base 0x82) of
/// 133 texels, linear, one mip, title footprint 0x300 (192-texel row).
#[test]
fn live_linear_1d_plans_to_the_title_footprint() {
    let desc = TxdSourceDesc {
        kind: 0,
        hw_format: 0x82,
        tile_mode: 0,
        width: 133,
        height: 1,
        depth_or_layers: 1,
        mip_levels: 1,
        footprint: 0x300,
    };
    let layout = plan_txd_layout(desc).unwrap();
    assert_eq!(layout.source_bytes, 0x300);
    assert_eq!(layout.mips[0].source_pitch_bytes, 0x300);
    assert_eq!(layout.mips[0].tight_layer_bytes, 133 * 4);
    assert_eq!(layout.mips[0].extent, [133, 1, 1]);
    // A 1D texture has one row.
    assert!(
        plan_txd_layout(TxdSourceDesc {
            height: 2,
            footprint: 0x600,
            ..desc
        })
        .is_err()
    );
}

#[test]
fn other_modes_and_kinds_keep_the_named_refusal() {
    let desc = |kind, tile_mode| TxdSourceDesc {
        kind,
        hw_format: 0xb5,
        tile_mode,
        width: 1024,
        height: 1024,
        depth_or_layers: 1,
        mip_levels: 9,
        footprint: 0x16_0000,
    };
    assert!(plan_txd_layout(desc(1, 9)).is_ok());
    // Gfx10 1D resources take no S swizzle (addrlib Gfx10Rsrc1dSwModeMask).
    for (kind, mode) in [
        (1, 1),
        (1, 6),
        (1, 10),
        (1, 17),
        (1, 24),
        (1, 27),
        (0, 5),
        (0, 9),
        (0, 1),
        (4, 0),
        (4, 9),
    ] {
        let Err(error) = plan_txd_layout(desc(kind, mode)) else {
            panic!("kind {kind} mode {mode} planned");
        };
        assert_eq!(error, "unsupported startup TXD tile mode or kind");
    }
    assert_eq!(
        desc(4, 9).to_string(),
        "kind 4 hw fmt 0xb5 tile mode 9 1024x1024 depth/layers 1 mips 9 footprint 0x160000"
    );
}

/// The streamed reader must copy every occupied 3D slab, not just array layer zero.
/// Compare span-only reads with the complete source for ALL independent tiler oracle cases.
#[test]
fn per_mip_source_spans_cover_every_detiler_read() {
    let mut volumes = 0;
    for case in cases() {
        let layout = plan_txd_layout(case.desc).unwrap();
        let source: Vec<u8> = (0..layout.source_bytes).map(|i| (i ^ (i >> 7) ^ (i >> 13)) as u8).collect();
        if case.desc.kind == 3 { volumes += 1; }
        for (level, mip) in layout.mips.iter().enumerate() {
            let spans = layout.source_mip_spans(level as u32).unwrap();
            assert!(!spans.is_empty());
            let mut selected = vec![0xA7; source.len()];
            for (at, len) in spans {
                assert!(at + len <= layout.source_bytes, "{} level {level}", case.name);
                selected[at..at + len].copy_from_slice(&source[at..at + len]);
            }
            let mut full = vec![0; mip.tight_layer_bytes * layout.array_layers as usize];
            let mut sparse = full.clone();
            layout.detile_mip(&source, level as u32, 0, layout.array_layers, &mut full).unwrap();
            layout.detile_mip(&selected, level as u32, 0, layout.array_layers, &mut sparse).unwrap();
            assert_eq!(sparse, full, "{} level {level}: missing slab or layer", case.name);
        }
        assert!(layout.source_mip_spans(case.desc.mip_levels).is_err());
    }
    assert!(volumes > 0);
}
