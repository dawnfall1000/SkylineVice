//! Ordinary and tessellated terrain programs. Only these paired, mounted bodies
//! establish the two unsigned mip reads and the R32 feedback write.
use sv_shader::{Stage, StageInput, fnv1a64};

#[derive(Debug, Eq, PartialEq)]
pub(super) struct Pair {
    pub(super) effect: &'static str,
    pub(super) passes: &'static [usize],
    pub(super) mesh: (u32, u64),
    pub(super) pixel: (u32, u64),
    pub(super) sites: [u32; 3],
}

pub(super) const PAIRS: [Pair; 6] = [
    Pair {
        effect: "standard_uber_4lyr_dfm_dm_hbb",
        passes: &[10, 12],
        mesh: (5122, 0x07be_3b3e_a738_d412),
        pixel: (5101, 0x1abb_31c2_750d_4b56),
        sites: [0x1e1c, 0x1f48, 0x360c],
    },
    Pair {
        effect: "standard_uber_4lyr_dfm_dm_hbb",
        passes: &[14],
        mesh: (5123, 0x738d_157e_bb04_24c4),
        pixel: (5102, 0x6201_2e04_1577_8b8c),
        sites: [0x1528, 0x164c, 0x2ac4],
    },
    Pair {
        effect: "standard_uber_4lyr_dpm_dfm_dm_hbb",
        passes: &[9, 11],
        mesh: (5142, 0xbd18_2169_8785_952d),
        pixel: (5116, 0x2ecd_c597_e75d_b897),
        sites: [0x202c, 0x215c, 0x3880],
    },
    Pair {
        effect: "standard_uber_4lyr_dpm_dfm_dm_hbb",
        passes: &[13],
        mesh: (5143, 0xcbdd_30a1_6777_2fd8),
        pixel: (5117, 0x3e4f_2702_c8ab_a29c),
        sites: [0x1860, 0x1984, 0x2e24],
    },
    Pair {
        effect: "standard_uber_4lyr_dpm_dm_hbb",
        passes: &[9, 11],
        mesh: (5160, 0x0507_21bf_170d_9cd4),
        pixel: (5138, 0xdecc_e8aa_89c1_c91a),
        sites: [0x1ec8, 0x1ff8, 0x36c4],
    },
    Pair {
        effect: "standard_uber_4lyr_dpm_dm_hbb",
        passes: &[13],
        mesh: (5161, 0x06f4_546c_b5b0_d2ba),
        pixel: (5139, 0x5002_1b4d_f592_fe81),
        sites: [0x15a8, 0x16d0, 0x2b2c],
    },
];

// Ordinary model list passes. MS5137/5138 copy s18:19 to s60:61 at
// +14. The +848 descriptor uses USER[2]+560h and +868 reads USER[11]+8.
// Each pixel body loads through +40h of the same record.
pub(super) const MODELS: [Pair; 6] = [
    Pair {
        effect: "standard_uber_4lyr_dpm_dfm_dm_hbb",
        passes: &[1],
        mesh: (5137, 0xc746ae06476a6de0),
        pixel: (5110, 0xa4dcbf19ba7d9c3c),
        sites: [0x202c, 0x215c, 0x3880],
    },
    Pair {
        effect: "standard_uber_4lyr_dpm_dfm_dm_hbb",
        passes: &[2, 4],
        mesh: (5138, 0x5a31a11a9ffd60ba),
        pixel: (5111, 0xe7db25516fc86f7f),
        sites: [0x21a0, 0x22d0, 0x3994],
    },
    Pair {
        effect: "standard_uber_4lyr_dpm_dfm_dm_hbb",
        passes: &[3],
        mesh: (5137, 0xc746ae06476a6de0),
        pixel: (5112, 0xe7db25516fc86f7f),
        sites: [0x21a0, 0x22d0, 0x3994],
    },
    Pair {
        effect: "standard_uber_4lyr_dpm_dm_hbb",
        passes: &[1],
        mesh: (5137, 0xc746ae06476a6de0),
        pixel: (5133, 0x85ba2cb7a2352830),
        sites: [0x1ec8, 0x1ff8, 0x36c4],
    },
    Pair {
        effect: "standard_uber_4lyr_dpm_dm_hbb",
        passes: &[2, 4],
        mesh: (5138, 0x5a31a11a9ffd60ba),
        pixel: (5134, 0x0160d2ad05e2b3da),
        sites: [0x1e90, 0x1fc4, 0x3630],
    },
    Pair {
        effect: "standard_uber_4lyr_dpm_dm_hbb",
        passes: &[3],
        mesh: (5137, 0xc746ae06476a6de0),
        pixel: (5135, 0x0160d2ad05e2b3da),
        sites: [0x1e90, 0x1fc4, 0x3630],
    },
];

pub(super) fn model_pass(effect: &str, ordinal: usize) -> Option<&'static Pair> {
    MODELS.iter().find(|p| p.effect == effect && p.passes.contains(&ordinal))
}

pub(super) fn by_pass(effect: &str, ordinal: usize) -> Option<&'static Pair> {
    PAIRS
        .iter()
        .find(|p| p.effect == effect && p.passes.contains(&ordinal))
}

/// Both stages consume the same USER[11] material record.
pub(super) fn shared_record(mesh: u32, pixel: u32) -> bool {
    matches!((mesh, pixel), (5142, 5116) | (5160, 5138))
        || MODELS.iter().any(|p| (p.mesh.0, p.pixel.0) == (mesh, pixel))
}

pub(super) fn by_stages(mesh: &StageInput<'_>, pixel: &StageInput<'_>) -> Option<&'static Pair> {
    if (mesh.stage, mesh.key.family) != (Stage::Vertex, 0)
        || (pixel.stage, pixel.key.family) != (Stage::Pixel, 1)
    {
        return None;
    }
    PAIRS.iter().chain(&MODELS).find(|p| {
        (p.mesh.0, p.pixel.0) == (mesh.key.ordinal, pixel.key.ordinal)
            && p.mesh.1 == fnv1a64(mesh.code)
            && p.pixel.1 == fnv1a64(pixel.code)
    })
}
