//! The two fields in the global mesh block are located by semantic, not
//! by descriptor ordinal. The same array and queue move between pass tables.
use crate::startup_effect_readiness::{
    EffectReadiness, EffectReadinessEntry, PassReadiness, SideSource,
};
use anyhow::{Context, Result, ensure};

const SELECTION: u32 = 0x7b09_bd38;
const QUEUE_CONFIG: u32 = 0x0048_742c;

fn global_fields(record: &[u8]) -> Result<(u32, u32)> {
    let header = record.get(..24).context("short proxy global side record")?;
    let size = u16::from_le_bytes([header[8], header[9]]) as u32 * 8;
    let entries = record
        .get(24..24 + 8 * header[10] as usize)
        .context("truncated proxy table A")?;
    let mut fields = [None; 2];
    for entry in entries.chunks_exact(8) {
        let hash = u32::from_le_bytes(entry[..4].try_into()?);
        let index = match hash {
            SELECTION => 0,
            QUEUE_CONFIG => 1,
            _ => continue,
        };
        // Same raw qword field as 085146B0 / cook_side_record. Table A
        // contains 16-byte resources. No console descriptor is read.
        let offset = u32::from(u16::from_le_bytes([entry[6], entry[7]]) & 0x3ff) * 8;
        ensure!(offset + 16 <= size, "proxy field {hash:08x} exceeds block");
        ensure!(
            fields[index].replace(offset).is_none(),
            "ambiguous proxy field {hash:08x}"
        );
    }
    let [Some(selection), Some(queue)] = fields else {
        anyhow::bail!("missing primary list semantics in global block {fields:x?}");
    };
    ensure!(
        selection.abs_diff(queue) >= 16,
        "overlapping primary list fields"
    );
    Ok((selection, queue))
}

pub(in crate::native_geometry) fn offsets(
    ready: &EffectReadiness,
    effect: &EffectReadinessEntry,
    pass: &PassReadiness,
) -> Result<(u32, u32)> {
    let id = pass.side_indices[0].context("missing proxy global block")?;
    let range = match effect
        .side_records
        .get(usize::from(id))
        .context("missing proxy side record")?
    {
        SideSource::Inline(r) | SideSource::Shared { bytes: r, .. } => r.clone(),
    };
    global_fields(
        ready
            .catalog()
            .bytes()
            .get(range)
            .context("proxy side range")?,
    )
}

// 002EBB00 prebuilt records with ID 1 use USER[11] as a byte offset.
// The native mesh push carries the remapped SLOD second dword or the paired
// third dword (local image index zero). USER[10] still selects the list.
#[derive(Clone, Copy)]
enum MaterialKind {
    TwoLayer { field: u32 },
    Slod,
    Lod { pixel: u32, hash: u64 },
    Batch,
}

#[derive(Clone, Copy)]
struct MaterialLoad {
    kind: MaterialKind,
    cleared: bool,
    pc: usize,
    dst: u32,
    src: u32,
    descriptor: u32,
}

impl MaterialLoad {
    fn matches(self, code: &[u8]) -> bool {
        // The paired programs have one extra dword before the selector copy.
        let (shift, offset) = match self.kind {
            MaterialKind::Slod | MaterialKind::TwoLayer { .. } => (0, 4),
            MaterialKind::Lod { .. } | MaterialKind::Batch => (4, 8),
        };
        let field = match self.kind { MaterialKind::TwoLayer { field } => field, _ => 0x560 };
        let at = |pc: usize, word: u32| code.get(pc..pc + 4) == Some(word.to_le_bytes().as_slice());
        let low = self.src - 1;
        // Anisotropy issues the descriptor earlier and uses s14 for the shift.
        let early = self.cleared && matches!(self.kind, MaterialKind::Batch)
            && at(0x4c, 0xf408_0105) && at(0x50, 0xfa00_0560);
        let table = if early { 0x4c } else { shift + if self.cleared { 0x134 } else { 0x12c } };
        let selector = if early {
            at(0x5c, 0x900e_9d00 | low) && at(0x70, 0xbf08_ff00 | low)
                && at(0x74, 0x1fff_ffff) && at(0x8c, 0xbf84_0029)
        } else {
            // Dirt wind 2071 schedules the same check two instructions earlier.
            [shift + 0x50, 0x4c].into_iter().any(|pc|
                at(pc, 0x900c_9d00 | low) && at(pc + 4, 0xbf08_ff00 | low)
                    && at(pc + 8, 0x1fff_ffff)
            ) && at(shift + 0x80, 0xbf84_0029)
        };
        // s_mov_b64 s[low:high], s[18:19], USER[2]+560h descriptor,
        // s_buffer_load_dword dst, descriptor, high + offset.
        at(shift + 0x10, 0xbe80_0412 | low << 16)
            && at(table, 0xf408_0005 | self.descriptor << 6)
            && at(table + 4, 0xfa00_0000 | field)
            && at(self.pc, 0xf420_0000 | self.dst << 6 | self.descriptor >> 1)
            && at(self.pc + 4, self.src << 25 | offset)
            && (!self.cleared || (
                selector
                && at(shift + 0x164, 0xbf08_ff00 | low)
                && at(shift + 0x168, 0x1fff_ffff)
                && at(shift + 0x1e0, 0xbf84_001e) // skip to 25Ch + shift
                && at(shift + 0x1f0, 0x8f6a_8200 | low)
                && at(shift + 0x1fc, 0xf420_1a80 | self.descriptor >> 1)
                && at(shift + 0x200, 0xd400_0000)
            ))
    }

    fn specialize(self, code: &[u8]) -> Vec<u8> {
        // One s_mov_b32 plus s_nop leaves all branch targets in place.
        let mut local = code.to_vec();
        let copy = 0xbe80_0300 | self.dst << 16 | self.src;
        local[self.pc..self.pc + 4].copy_from_slice(&copy.to_le_bytes());
        local[self.pc + 4..self.pc + 8].copy_from_slice(&0xbf80_0000u32.to_le_bytes());
        local
    }
}

fn material_load(input: &sv_shader::StageInput<'_>) -> Option<MaterialLoad> {
    if input.key.family != 0 || input.user_sgprs != 12
        || !sv_shader::ngg::is_fast_launch(input) || sv_shader::ngg::user_sgpr_base(input) != 8
    {
        return None;
    }
    use MaterialKind::{Batch, Lod, Slod};
    let (hash, cleared, pc, dst, src, descriptor, kind) = match input.key.ordinal {
        1833 => (0x299e_b0da_9b97_e632, false, 0x9d4, 106, 37, 4, MaterialKind::TwoLayer { field: 0x560 }),
        1834 => (0xa0bd_5a53_e510_50b9, false, 0x9d8, 106, 39, 4, MaterialKind::TwoLayer { field: 0x560 }),
        1846 => (0xe11c_52cd_f6ae_83b5, false, 0x9d4, 106, 37, 4, MaterialKind::TwoLayer { field: 0x540 }),
        1873 => (0x061a_95a5_5b84_99c3, false, 0x9b8, 4, 39, 4, Batch),
        1874 => (0xe767_4051_011a_1b67, false, 0x99c, 24, 39, 4, Batch),
        1877 => (0x795a_2ca4_c1f8_f4d0, true, 0x978, 17, 43, 4, Batch),
        1878 => (0xd6ab_85d7_6be6_3c60, true, 0x978, 17, 43, 4, Batch),
        1917 => (0x7441_3e6a_e7f7_4397, false, 0xa34, 107, 39, 4, Batch),
        1918 => (0x1758_c30d_066a_2738, false, 0xa38, 14, 39, 4, Batch),
        1921 => (0xc889_1d79_8172_e842, true, 0x8f4, 21, 43, 4, Batch),
        1922 => (0xbff8_144d_4230_885a, true, 0x8f4, 21, 43, 4, Batch),
        1945 => (0xd704_3dd6_109a_53ed, false, 0x998, 10, 39, 4, Batch),
        1946 => (0xab4d_9236_b01d_4a9c, false, 0x9bc, 24, 39, 4, Batch),
        1949 => (0xb5ac_40f5_93cb_1e7f, true, 0x974, 17, 43, 4, Batch),
        1950 => (0x5053_2513_8e22_ff34, true, 0x974, 17, 43, 4, Batch),
        2042 => (0x6c16_6322_d0e4_0fee, false, 0xa38, 12, 39, 4, Batch),
        2043 => (0x4d7c_578d_3539_341b, false, 0xa4c, 21, 39, 4, Batch),
        2046 => (0x9546_724c_7fbd_b3d5, true, 0x9c8, 17, 43, 4, Batch),
        2047 => (0x0323_defe_25e2_9796, true, 0x9c8, 17, 43, 4, Batch),
        2066 => (0x9d59_a52b_1cc8_8a0e, false, 0xa4c, 12, 37, 4, Batch),
        2067 => (0x6f05_e9c6_b001_38e0, false, 0xa50, 16, 37, 4, Batch),
        2070 => (0x89f8_0037_ba97_eb62, true, 0xa08, 4, 37, 4, Batch),
        2071 => (0xcf01_f26e_b40a_eed6, true, 0xa08, 4, 37, 4, Batch),
        2146 => (0x247a_22f5_98e9_b356, false, 0xa30, 106, 71, 40, Batch),
        2147 => (0x54b3_6e3f_f2fe_4b8c, false, 0xa30, 106, 37, 4, Batch),
        2150 => (0x01c4_7745_f5c2_2497, true, 0x924, 16, 43, 32, Batch),
        2151 => (0xd18c_19ef_ea4f_9fb1, true, 0x924, 16, 43, 32, Batch),
        2252 => (0xdc5d_12c0_96ad_b778, false, 0x9b8, 106, 71, 40, Batch),
        2253 => (0xe368_4c85_0bd8_843f, false, 0x9b8, 106, 59, 32, Batch),
        2256 => (0x728b_5d69_5111_f84c, true, 0x8d0, 16, 43, 32, Batch),
        2257 => (0x65d5_4f5c_7055_a107, true, 0x8d0, 16, 43, 32, Batch),
        2391 => (0x2b55_17a4_fc1b_9cd8, false, 0x9b8, 106, 71, 40, Batch),
        2392 => (0xe0de_6350_0dfe_d430, false, 0x9b8, 106, 59, 32, Batch),
        2395 => (0x6426_389b_3d3d_2227, true, 0x8d0, 16, 43, 32, Batch),
        2396 => (0xeef7_1607_f321_87e4, true, 0x8d0, 16, 43, 32, Batch),
        2409 => (0xec99_6a9e_ec8d_6d79, false, 0xa30, 106, 71, 40, Batch),
        2410 => (0x2594_d869_48d2_064e, false, 0xa30, 106, 37, 4, Batch),
        2413 => (0x6e13_2fd2_ce4e_bee7, true, 0x924, 16, 43, 32, Batch),
        2414 => (0xa74e_e66d_3a85_102a, true, 0x924, 16, 43, 32, Batch),
        2429 => (0xba27_bf4e_80d2_721c, false, 0x9fc, 12, 37, 4, Batch),
        2430 => (0x8044_9ae6_82fd_ef69, false, 0x9f8, 16, 37, 4, Batch),
        2433 => (0x6d02_9849_2e89_95be, true, 0x9b8, 4, 37, 4, Batch),
        2434 => (0xbbe5_dc03_d08b_abe8, true, 0x9b8, 4, 37, 4, Batch),
        2218 => (0x060c_1c1b_c1c8_02e0, false, 0x9b8, 106, 71, 40, Lod { pixel: 2383, hash: 0x1ba4_c89c_ec26_7564 }),
        2219 => (0x615a_9091_375a_c846, false, 0x9b8, 106, 59, 32, Lod { pixel: 2384, hash: 0x8917_5126_50fe_6c50 }),
        2221 => (0x0ec6_fec9_6754_b40c, true, 0x8d0, 16, 43, 32, Lod { pixel: 2388, hash: 0x1a5a_478d_7641_b18a }),
        2222 => (0x298e_0e4f_a545_dfe0, true, 0x8d0, 16, 43, 32, Lod { pixel: 2389, hash: 0x5f0e_3dee_c363_780a }),
        2274 => (0x4182_4934_e382_abb0, false, 0x77c, 106, 71, 40, Slod),
        2275 => (0xe0ae_049a_e0c4_535c, false, 0x770, 106, 37, 32, Slod),
        2277 => (0xb00e_2694_5d89_cae9, true, 0x73c, 34, 39, 32, Slod),
        2278 => (0xe4a8_cfcb_97e1_e29c, true, 0x73c, 16, 41, 32, Slod),
        _ => return None,
    };
    let load = MaterialLoad { kind, cleared, pc, dst, src, descriptor };
    (sv_shader::fnv1a64(input.code) == hash && load.matches(input.code)).then_some(load)
}

pub(crate) fn slod_material(mesh: &sv_shader::StageInput<'_>) -> bool {
    material_load(mesh).is_some_and(|load| matches!(load.kind, MaterialKind::Slod))
}

fn paired_pixel(input: &sv_shader::StageInput<'_>, pixel: u32, hash: u64, reads: &[(usize, u32, u32)]) -> bool {
    input.key.family == 1 && input.key.ordinal == pixel && input.stage == sv_shader::Stage::Pixel
        && input.user_sgprs == 12 && sv_shader::fnv1a64(input.code) == hash
        && reads.iter().all(|&(pc, op, arg)| {
            input.code.get(pc..pc + 4) == Some(op.to_le_bytes().as_slice())
                && input.code.get(pc + 4..pc + 8) == Some(arg.to_le_bytes().as_slice())
        })
}

fn lod_pixel(kind: MaterialKind, input: &sv_shader::StageInput<'_>) -> bool {
    let MaterialKind::Lod { pixel, hash } = kind else { return false };
    paired_pixel(input, pixel, hash, &[
        (0x1e4, 0xf408_0a01, 0xfa00_0560),
        (0x224, 0xf420_1ad4, 0x1600_0010),
        (0x2ac, 0xf420_0014, 0x1600_0004),
        (0x678, 0xf420_1a94, 0x1600_000c),
        (0x884, 0xf420_1a94, 0x1600_0000),
    ])
}

// 002EBB00 prebuilt id 1. Both effects share these programs. Each pixel
// reads eleven words. The +0Ch descriptor feeds two D2Array sample groups.
// Mesh word 1 is the only D1 index. PS2057 and PS6528 share mesh 1833
// but have different layouts, so validate the complete pair.
const TWO_LAYER_1967: &[(usize, u32, u32)] = &[
    (0xe4, 0xf408_1001, 0xfa00_0560),
    (0x100, 0xf420_1ae0, 0x1600_002c),
    (0x1d8, 0xf420_07a0, 0x1600_0010),
    (0x2b4, 0xf420_1aa0, 0x1600_0000),
    (0x33c, 0xf420_1aa0, 0x1600_000c),
    (0x41c, 0xf420_1aa0, 0x1600_001c),
    (0x5ec, 0xf088_072c, 0x0269_110b),
    (0x5fc, 0xf088_072c, 0x0269_0e0b),
    (0x64c, 0xf080_0729, 0x0249_0e0e),
    (0x6ec, 0xf420_1aa0, 0x1600_0018),
    (0x710, 0xf420_1aa0, 0x1600_0024),
    (0x97c, 0xf420_1aa0, 0x1600_0014),
    (0xb50, 0xf088_072c, 0x0269_0f18),
    (0xb60, 0xf088_072c, 0x0269_0c18),
    (0xbb0, 0xf080_0729, 0x0249_0c0c),
    (0xc94, 0xf420_1aa0, 0x1600_0028),
    (0xcb8, 0xf420_1aa0, 0x1600_0008),
    (0xf88, 0xf420_1aa0, 0x1600_0020),
];

const TWO_LAYER_1970: &[(usize, u32, u32)] = &[
    (0xe4, 0xf408_1001, 0xfa00_0560),
    (0x100, 0xf420_1ae0, 0x1600_002c),
    (0x1d8, 0xf420_07a0, 0x1600_0010),
    (0x28c, 0xf420_1aa0, 0x1600_0000),
    (0x340, 0xf420_1aa0, 0x1600_000c),
    (0x424, 0xf420_1aa0, 0x1600_001c),
    (0x5f4, 0xf088_072c, 0x0267_1013),
    (0x604, 0xf088_072c, 0x0267_0d13),
    (0x654, 0xf080_0729, 0x0247_0d0d),
    (0x6f4, 0xf420_1aa0, 0x1600_0018),
    (0x718, 0xf420_1aa0, 0x1600_0024),
    (0x97c, 0xf420_1aa0, 0x1600_0014),
    (0xb50, 0xf088_072c, 0x0267_0f19),
    (0xb60, 0xf088_072c, 0x0267_0c19),
    (0xbb0, 0xf080_0729, 0x0247_0c0c),
    (0xc94, 0xf420_1aa0, 0x1600_0028),
    (0xcb8, 0xf420_1aa0, 0x1600_0008),
    (0xfa4, 0xf420_1aa0, 0x1600_0020),
];

const TWO_LAYER_1982: &[(usize, u32, u32)] = &[
    (0xe0, 0xf408_0f01, 0xfa00_0540),
    (0xf0, 0xf420_1a9e, 0x1600_002c),
    (0x1b4, 0xf420_05de, 0x1600_0010),
    (0x274, 0xf420_1a9e, 0x1600_0000),
    (0x318, 0xf420_1a9e, 0x1600_000c),
    (0x3f4, 0xf420_1a9e, 0x1600_001c),
    (0x5c4, 0xf088_072c, 0x0225_0c0f),
    (0x5d4, 0xf088_072c, 0x0225_090f),
    (0x624, 0xf080_0729, 0x0225_0909),
    (0x6bc, 0xf420_1a9e, 0x1600_0018),
    (0x6e0, 0xf420_1a9e, 0x1600_0024),
    (0x8ec, 0xf420_1a9e, 0x1600_0014),
    (0xac0, 0xf088_072c, 0x0225_0c15),
    (0xad0, 0xf088_072c, 0x0225_0915),
    (0xb20, 0xf080_0729, 0x0225_0909),
    (0xbfc, 0xf420_1a9e, 0x1600_0028),
    (0xc20, 0xf420_1a9e, 0x1600_0008),
    (0xe90, 0xf420_1a9e, 0x1600_0020),
];

fn two_layer_pair(mesh: u32, pixel: &sv_shader::StageInput<'_>) -> bool {
    let (hash, reads) = match (mesh, pixel.key.ordinal) {
        (1833, 1967) => (0xe0d3_9d7e_df82_410f, TWO_LAYER_1967),
        (1834, 1968) => (0x1517_e12d_1c06_1f8d, TWO_LAYER_1967),
        (1833, 1970) => (0xbe62_c0ff_071d_ba9b, TWO_LAYER_1970),
        (1834, 1971) => (0x8828_c2e1_36d1_6934, TWO_LAYER_1970),
        (1846, 1982) => (0x4324_c2a8_091a_15d1, TWO_LAYER_1982),
        _ => return false,
    };
    paired_pixel(pixel, pixel.key.ordinal, hash, reads)
}

// Mesh programs can be shared by effects with different fragment payloads.
// Each profile pins both programs and the USER11 reads before exposing a size.
// Ordered pairs correspond to passes 20, 21, 26 and 27.
struct BatchProfile {
    #[cfg(test)]
    effects: &'static [&'static str],
    requires_wind_bank: bool,
    words: usize,
    layered: usize,
    pairs: [(u32, u32, u64); 4],
    reads: &'static [(usize, u32, u32)],
}

const PROP_BATCH_READS: &[(usize, u32, u32)] = &[
    (0x1e4, 0xf408_0b01, 0xfa00_0560),
    (0x21c, 0xf420_1ad6, 0x1600_0004),
    (0x388, 0xf420_1a96, 0x1600_000c),
    (0x460, 0xf088_072c, 0x01a5_0b14),
    (0x470, 0xf088_072c, 0x01a5_0814),
    (0x4d4, 0xf080_0729, 0x00e5_0808),
    (0x534, 0xf420_1a96, 0x1600_0014),
    (0x94c, 0xf420_1a96, 0x1600_0010),
    (0xb40, 0xf420_1a96, 0x1600_0000),
];

const PROP_BATCH_ANISOTROPY_READS: &[(usize, u32, u32)] = &[
    (0x1e0, 0xf408_0b01, 0xfa00_0560),
    (0x214, 0xf420_1ad6, 0x1600_0004),
    (0x288, 0xf420_0196, 0x1600_0018),
    (0x4ec, 0xf420_1ad6, 0x1600_000c),
    (0x5d0, 0xf088_072c, 0x01c5_0f20),
    (0x5e0, 0xf088_072c, 0x01c5_0c20),
    (0x634, 0xf080_0729, 0x01a5_0c0c),
    (0x68c, 0xf420_1a96, 0x1600_0014),
    (0x9a8, 0xf420_1a96, 0x1600_0010),
    (0x1158, 0xf420_1a96, 0x1600_0000),
];

const PROP_BATCH_DIRT_READS: &[(usize, u32, u32)] = &[
    (0x1e4, 0xf408_0c01, 0xfa00_0560),
    (0x21c, 0xf420_1ad8, 0x1600_0004),
    (0x378, 0xf420_1a98, 0x1600_0010),
    (0x450, 0xf088_072c, 0x01e5_0c13),
    (0x460, 0xf088_072c, 0x01e5_0913),
    (0x4b4, 0xf080_0729, 0x01c5_0909),
    (0x514, 0xf420_1a98, 0x1600_0018),
    (0x81c, 0xf420_1a98, 0x1600_000c),
    (0xb70, 0xf420_1a98, 0x1600_0000),
    (0xde8, 0xf420_1a98, 0x1600_0014),
];

const PROP_BATCH_DIRT_UM_WIND_READS: &[(usize, u32, u32)] = &[
    (0x1e4, 0xf408_0c01, 0xfa00_0560),
    (0x21c, 0xf420_1ad8, 0x1600_0004),
    (0x378, 0xf420_1a98, 0x1600_0010),
    (0x450, 0xf088_072c, 0x01e5_0c13),
    (0x460, 0xf088_072c, 0x01e5_0913),
    (0x4b4, 0xf080_0729, 0x01a5_0909),
    (0x6c4, 0xf420_1a98, 0x1600_0018),
    (0x8c4, 0xf420_1a98, 0x1600_000c),
    (0xb8c, 0xf420_1a98, 0x1600_0000),
    (0xe98, 0xf420_1a98, 0x1600_0014),
];

const PROP_BATCH_DIRT_CUTOUT_READS: &[(usize, u32, u32)] = &[
    (0x1e4, 0xf408_0c01, 0xfa00_0560),
    (0x21c, 0xf420_1ad8, 0x1600_0004),
    (0x378, 0xf420_1a98, 0x1600_0010),
    (0x450, 0xf088_072c, 0x01e5_0c13),
    (0x460, 0xf088_072c, 0x01e5_0913),
    (0x4b4, 0xf080_0729, 0x01c5_0909),
    (0x518, 0xf420_1a98, 0x1600_0018),
    (0x80c, 0xf420_1a98, 0x1600_000c),
    (0xb64, 0xf420_1a98, 0x1600_0000),
    (0xdc4, 0xf420_1a98, 0x1600_0014),
];

const PROP_BATCH_RETROREFLECTION_READS: &[(usize, u32, u32)] = &[
    (0x1e4, 0xf408_0c01, 0xfa00_0560),
    (0x21c, 0xf420_1ad8, 0x1600_0004),
    (0x244, 0xf420_0018, 0x1600_0018),
    (0x3b8, 0xf420_1a98, 0x1600_000c),
    (0x490, 0xf088_072c, 0x01c5_0b15),
    (0x4a0, 0xf088_072c, 0x01c5_0815),
    (0x504, 0xf080_0729, 0x00e5_0808),
    (0x564, 0xf420_1a98, 0x1600_0014),
    (0x980, 0xf420_1a98, 0x1600_0010),
    (0xb78, 0xf420_1a98, 0x1600_0000),
];

const PROP_BATCH_RETROREFLECTION_DIRT_READS: &[(usize, u32, u32)] = &[
    (0x1e4, 0xf408_0c01, 0xfa00_0560),
    (0x21c, 0xf420_1ad8, 0x1600_0004),
    (0x378, 0xf420_1a98, 0x1600_0010),
    (0x450, 0xf088_072c, 0x01e5_0c13),
    (0x460, 0xf088_072c, 0x01e5_0913),
    (0x4b4, 0xf080_0729, 0x01c5_0909),
    (0x518, 0xf420_1a98, 0x1600_0018),
    (0x810, 0xf420_1a98, 0x1600_000c),
    (0xb7c, 0xf420_1a98, 0x1600_0000),
    (0xd4c, 0xf420_1a98, 0x1600_001c),
    (0xe0c, 0xf420_1a98, 0x1600_0014),
];

const PROP_BATCH_STANDARD_FABRIC_READS: &[(usize, u32, u32)] = &[
    (0x1e4, 0xf408_0b01, 0xfa00_0560),
    (0x21c, 0xf420_1ad6, 0x1600_0004),
    (0x388, 0xf420_1a96, 0x1600_000c),
    (0x460, 0xf088_072c, 0x01a5_0b13),
    (0x470, 0xf088_072c, 0x01a5_0813),
    (0x4d4, 0xf080_0729, 0x00e5_0808),
    (0x534, 0xf420_1a96, 0x1600_0014),
    (0x8ac, 0xf420_1a96, 0x1600_0010),
    (0x8e4, 0xf420_0196, 0x1600_0000),
];

const PROP_BATCH_STANDARD_FABRIC_DIRT_READS: &[(usize, u32, u32)] = &[
    (0x1e0, 0xf408_0d01, 0xfa00_0560),
    (0x20c, 0xf420_001a, 0x1600_0004),
    (0x374, 0xf420_1a9a, 0x1600_0010),
    (0x44c, 0xf088_072c, 0x01e5_0c13),
    (0x45c, 0xf088_072c, 0x01e5_0913),
    (0x4b0, 0xf080_0729, 0x01c5_0909),
    (0x514, 0xf420_1a9a, 0x1600_0018),
    (0x810, 0xf420_1a9a, 0x1600_000c),
    (0xb4c, 0xf420_1a9a, 0x1600_0000),
    (0xd00, 0xf420_1a9a, 0x1600_0014),
];

const PROP_BATCH_UM_WIND_READS: &[(usize, u32, u32)] = &[
    (0x1e4, 0xf408_0b01, 0xfa00_0560),
    (0x21c, 0xf420_1ad6, 0x1600_0004),
    (0x388, 0xf420_1a96, 0x1600_000c),
    (0x460, 0xf088_072c, 0x01a5_0b13),
    (0x470, 0xf088_072c, 0x01a5_0813),
    (0x4d4, 0xf080_0729, 0x00e5_0808),
    (0x6f0, 0xf420_1a96, 0x1600_0014),
    (0x974, 0xf420_1a96, 0x1600_0010),
    (0xb5c, 0xf420_1a96, 0x1600_0000),
];

const BATCHES: &[BatchProfile] = &[
    BatchProfile {
        #[cfg(test)]
        effects: &["prop_batch"],
        requires_wind_bank: false, words: 6, layered: 3, reads: PROP_BATCH_READS,
        pairs: [
            (1873, 2007, 0x8d96_7ec0_836d_fca2),
            (1874, 2008, 0xe074_8ee0_21af_6c5d),
            (1877, 2013, 0x4679_db52_1046_816a),
            (1878, 2014, 0x4c6d_c9e6_201c_02ed),
        ],
    },
    BatchProfile {
        #[cfg(test)]
        effects: &["prop_batch_anisotropy"],
        requires_wind_bank: false, words: 7, layered: 3, reads: PROP_BATCH_ANISOTROPY_READS,
        pairs: [
            (1917, 2076, 0x6fde_10dc_c797_d3ef),
            (1918, 2077, 0x32c8_158c_2e63_d30b),
            (1921, 2082, 0x4d87_8697_e987_acb9),
            (1922, 2083, 0xd113_9a93_eedb_3b12),
        ],
    },
    BatchProfile {
        #[cfg(test)]
        effects: &["prop_batch_cutout_hbb"],
        requires_wind_bank: false, words: 6, layered: 3, reads: PROP_BATCH_READS,
        pairs: [
            (1945, 2114, 0x2503_4485_a1df_d4ea),
            (1946, 2115, 0x3763_e933_919b_ec7d),
            (1949, 2120, 0x2542_0565_cf30_a173),
            (1950, 2121, 0x6fa3_2b01_8c4e_0a89),
        ],
    },
    BatchProfile {
        #[cfg(test)]
        effects: &["prop_batch_dirt"],
        requires_wind_bank: false, words: 7, layered: 4, reads: PROP_BATCH_DIRT_READS,
        pairs: [
            (2042, 2208, 0x7bdc_ff57_3f11_d6fb),
            (2043, 2209, 0x7493_a4da_6d8e_5753),
            (2046, 2214, 0x0580_6bd6_82cb_ce70),
            (2047, 2215, 0x981e_4f22_b856_7036),
        ],
    },
    BatchProfile {
        #[cfg(test)]
        effects: &["prop_batch_dirt_um_wind"],
        requires_wind_bank: true, words: 7, layered: 4, reads: PROP_BATCH_DIRT_UM_WIND_READS,
        pairs: [
            (2066, 2227, 0x2e4b_5ddf_c601_0093),
            (2067, 2228, 0x68df_3aa1_0138_1305),
            (2070, 2233, 0xea7b_c7c7_2a51_7b57),
            (2071, 2234, 0x7bec_4528_1d2b_b1b6),
        ],
    },
    BatchProfile {
        #[cfg(test)]
        effects: &["prop_batch_dirt_cutout"],
        requires_wind_bank: false, words: 7, layered: 4, reads: PROP_BATCH_DIRT_CUTOUT_READS,
        pairs: [
            (2146, 2300, 0x0a24_2c25_e7b6_8a31),
            (2147, 2301, 0xa8b7_e0ec_5b14_ac75),
            (2150, 2306, 0x7050_387e_d709_22fb),
            (2151, 2307, 0x850e_6eb1_c48d_699d),
        ],
    },
    BatchProfile {
        #[cfg(test)]
        effects: &["prop_batch_retroreflection", "standard_retroreflection_batch"],
        requires_wind_bank: false, words: 7, layered: 3, reads: PROP_BATCH_RETROREFLECTION_READS,
        pairs: [
            (2252, 2421, 0x0bfe_6306_fc55_5d62),
            (2253, 2422, 0xe725_cea3_16a3_3922),
            (2256, 2427, 0x88a7_d4c6_49a7_a36f),
            (2257, 2428, 0x4595_1a96_e623_ac01),
        ],
    },
    BatchProfile {
        #[cfg(test)]
        effects: &["prop_batch_retroreflection_dirt"],
        requires_wind_bank: false, words: 8, layered: 4, reads: PROP_BATCH_RETROREFLECTION_DIRT_READS,
        pairs: [
            (2146, 2438, 0xbb06_7fb8_a146_7ed7),
            (2147, 2439, 0xd7a3_f6c9_c8c0_5e31),
            (2150, 2444, 0xc2de_cfc7_f490_a983),
            (2151, 2445, 0xeb8a_81d0_e476_196e),
        ],
    },
    BatchProfile {
        #[cfg(test)]
        effects: &["prop_batch_standard_fabric"],
        requires_wind_bank: false, words: 6, layered: 3, reads: PROP_BATCH_STANDARD_FABRIC_READS,
        pairs: [
            (2391, 2585, 0xd14a_9078_a70f_8663),
            (2392, 2586, 0x0c91_b577_8e1b_ba3d),
            (2395, 2591, 0x95f0_a1e5_51d0_4581),
            (2396, 2592, 0x79fe_603f_f1c9_053e),
        ],
    },
    BatchProfile {
        #[cfg(test)]
        effects: &["prop_batch_standard_fabric_dirt"],
        requires_wind_bank: false, words: 7, layered: 4, reads: PROP_BATCH_STANDARD_FABRIC_DIRT_READS,
        pairs: [
            (2409, 2604, 0xa807_39bc_25f5_f462),
            (2410, 2605, 0x0c28_615c_3dd5_0065),
            (2413, 2610, 0x0dde_fa45_e0b1_29ba),
            (2414, 2611, 0x372c_a3af_dedf_2915),
        ],
    },
    BatchProfile {
        #[cfg(test)]
        effects: &["prop_batch_um_wind"],
        requires_wind_bank: true, words: 6, layered: 3, reads: PROP_BATCH_UM_WIND_READS,
        pairs: [
            (2429, 2645, 0xed05_968c_af8a_7f8e),
            (2430, 2646, 0x3323_8e68_efab_6ca5),
            (2433, 2651, 0xc419_8e78_46be_ecbf),
            (2434, 2652, 0x8fa5_972d_7271_f084),
        ],
    },
];

// An effect label is not a layout. In the mounted catalog two distinct
// effects use 2252/2421. Conversely mesh 2146 can pair with either 2300
// or 2438, with different record sizes. Require one exact shader pair.
fn batch_profile(mesh: &sv_shader::StageInput<'_>, pixel: &sv_shader::StageInput<'_>) -> Option<&'static BatchProfile> {
    let load = material_load(mesh)?;
    if !matches!(load.kind, MaterialKind::Batch) {
        return None;
    }
    let mut profiles = BATCHES.iter().filter(|p| p.pairs.iter().any(|&(m, f, hash)| {
        mesh.key.ordinal == m && paired_pixel(pixel, f, hash, p.reads)
    }));
    let chosen = profiles.next()?;
    profiles.next().is_none().then_some(chosen)
}

pub(crate) fn batch_layout(mesh: &sv_shader::StageInput<'_>, pixel: &sv_shader::StageInput<'_>) -> Option<(usize, usize)> {
    if matches!(mesh.key.ordinal, 1833 | 1834 | 1846) {
        return (matches!(material_load(mesh)?.kind, MaterialKind::TwoLayer { .. })
            && two_layer_pair(mesh.key.ordinal, pixel)).then_some((12, 3));
    }
    // PC123C in mesh 2429 also reads a texture from a separate 90h
    // wind record. Until that bank has an owner, keep it census-only.
    let p = batch_profile(mesh, pixel)?;
    (!p.requires_wind_bank).then_some((p.words, p.layered))
}

#[cfg(test)]
pub(super) fn batch_effects() -> impl Iterator<Item = &'static str> {
    BATCHES.iter().flat_map(|p| p.effects.iter().copied())
}

#[cfg(test)]
pub(super) fn expected_batch(name: &str) -> Option<(usize, usize, bool)> {
    BATCHES.iter().find(|p| p.effects.contains(&name))
        .map(|p| (p.words, p.layered, p.requires_wind_bank))
}

#[cfg(test)]
pub(super) fn wind_pair(mesh: &sv_shader::StageInput<'_>, pixel: &sv_shader::StageInput<'_>) -> bool {
    batch_profile(mesh, pixel).is_some_and(|p| p.requires_wind_bank)
}

pub(crate) fn lod_pair(mesh: &sv_shader::StageInput<'_>, pixel: &sv_shader::StageInput<'_>) -> bool {
    material_load(mesh).is_some_and(|load| lod_pixel(load.kind, pixel))
}

/// True for the cleared selector, false for primary, absent for ordinary passes.
pub(crate) fn material_word(input: &sv_shader::StageInput<'_>) -> Option<bool> {
    material_load(input).map(|load| load.cleared)
}

pub(crate) fn material_code(input: &sv_shader::StageInput<'_>, cleared: bool) -> Option<Vec<u8>> {
    let load = material_load(input)?;
    (load.cleared == cleared).then(|| load.specialize(input.code))
}

// 001AE178 clears USER[10] before selecting the shared or private command.
// In this family s18 holds USER[10]. The two shift tests at 58h and 160h
// skip to 12Ch and 264h for zero. There is no nested meshlet queue.
// The original shader is lowered unchanged, including the guarded selection
// load at 1ECh. The descriptor at that load must match the engine semantic.
pub(super) fn cleared(input: &sv_shader::StageInput<'_>) -> Option<u32> {
    if material_word(input) == Some(true) {
        return Some(0x560);
    }
    if input.key.family != 0
        || input.user_sgprs != 11
        || !sv_shader::ngg::is_fast_launch(input)
        || sv_shader::ngg::user_sgpr_base(input) != 8
    {
        return None;
    }
    cleared_offset(input.code)
}

fn cleared_offset(code: &[u8]) -> Option<u32> {
    let word = |pc| Some(u32::from_le_bytes(code.get(pc..pc + 4)?.try_into().ok()?));
    for (pc, expected) in [
        (0x54, 0x9010_9d12),
        (0x58, 0xbf08_ff12),
        (0x5c, 0x1fff_ffff),
        (0x84, 0xbf84_0029),
        (0x140, 0x8700_ff12),
        (0x144, 0x0800_0000),
        (0x160, 0xbf08_ff12),
        (0x164, 0x1fff_ffff),
        (0x1dc, 0xbf84_0021),
        (0x1e8, 0xbf84_000e),
        (0x1ec, 0xf408_0305),
        (0x1f4, 0x8f6a_8212),
        (0x1f8, 0x876a_ff6a),
        (0x1fc, 0x1fff_fffc),
    ] {
        if word(pc)? != expected {
            return None;
        }
    }
    let encoded = word(0x1f0)?;
    (encoded & 0xffe0_0007 == 0xfa00_0000).then_some(encoded & 0x1f_ffff)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn material_word_replaces_only_the_dependent_scalar_load() {
        for (cleared, pc, dst, src, descriptor, pair, old, soff, new) in [
            (false, 0x77c, 106, 71, 40, 0xbec6_0412u32, 0xf420_1a94u32, 0x8e00_0004u32, 0xbeea_0347u32),
            (false, 0x770, 106, 37, 32, 0xbea4_0412, 0xf420_1a90, 0x4a00_0004, 0xbeea_0325),
            (true, 0x73c, 34, 39, 32, 0xbea6_0412, 0xf420_0890, 0x4e00_0004, 0xbea2_0327),
            (true, 0x73c, 16, 41, 32, 0xbea8_0412, 0xf420_0410, 0x5200_0004, 0xbe90_0329),
        ] {
            let load = MaterialLoad { kind: MaterialKind::Slod, cleared, pc, dst, src, descriptor };
            let mut original = vec![0xcc; pc + 16];
            let mut put = |at: usize, value: u32| original[at..at + 4].copy_from_slice(&value.to_le_bytes());
            put(0x10, pair);
            let table = if cleared { 0x134 } else { 0x12c };
            put(table, if descriptor == 40 { 0xf408_0a05 } else { 0xf408_0805 });
            put(table + 4, 0xfa00_0560);
            if cleared {
                put(0x50, 0x900c_9d00 | (src - 1));
                put(0x54, 0xbf08_ff00 | (src - 1));
                put(0x58, 0x1fff_ffff);
                put(0x80, 0xbf84_0029);
                put(0x164, 0xbf08_ff00 | (src - 1));
                put(0x168, 0x1fff_ffff);
                put(0x1e0, 0xbf84_001e);
                put(0x1f0, 0x8f6a_8200 | (src - 1));
                put(0x1fc, 0xf420_1a90);
                put(0x200, 0xd400_0000);
            }
            put(pc, old);
            put(pc + 4, soff);
            assert!(load.matches(&original));
            let local = load.specialize(&original);
            assert_eq!(local[..pc], original[..pc]);
            assert_eq!(local[pc..pc + 4], new.to_le_bytes());
            assert_eq!(local[pc + 4..pc + 8], 0xbf80_0000u32.to_le_bytes());
            assert_eq!(local[pc + 8..], original[pc + 8..]);
            assert!(!load.matches(&local));
            assert!(!load.matches(&original[..pc + 7]));
            for at in [0x10, table + 4, pc, pc + 4] {
                original[at] ^= 1;
                assert!(!load.matches(&original));
                original[at] ^= 1;
            }
            if cleared {
                original[0x1e0] ^= 1;
                assert!(!load.matches(&original));
            }
        }
    }

    #[test]
    fn lod_material_uses_the_shifted_selector_and_third_dword() {
        let kind = MaterialKind::Lod { pixel: 2388, hash: 0 };
        let load = MaterialLoad { kind, cleared: true, pc: 0x8d0, dst: 16, src: 43, descriptor: 32 };
        let mut code = vec![0; 0x8d8];
        for (pc, word) in [
            (0x14, 0xbeaa_0412u32), (0x138, 0xf408_0805), (0x13c, 0xfa00_0560),
            (0x54, 0x900c_9d2a), (0x58, 0xbf08_ff2a), (0x5c, 0x1fff_ffff),
            (0x84, 0xbf84_0029), (0x168, 0xbf08_ff2a), (0x16c, 0x1fff_ffff),
            (0x1e4, 0xbf84_001e), (0x1f4, 0x8f6a_822a), (0x200, 0xf420_1a90),
            (0x204, 0xd400_0000), (0x8d0, 0xf420_0410), (0x8d4, 0x5600_0008),
        ] {
            code[pc..pc + 4].copy_from_slice(&word.to_le_bytes());
        }
        assert!(load.matches(&code));
        let slod = MaterialLoad { kind: MaterialKind::Slod, ..load };
        assert!(!slod.matches(&code));
        let local = load.specialize(&code);
        assert_eq!(local[..0x8d0], code[..0x8d0]);
        assert_eq!(local[0x8d0..0x8d4], 0xbe90_032bu32.to_le_bytes());
        assert_eq!(local[0x8d4..], 0xbf80_0000u32.to_le_bytes());
        code[0x8d4] = 4;
        assert!(!load.matches(&code));
    }

    #[test]
    fn batch_material_uses_descriptor_four_and_third_dword() {
        let kind = MaterialKind::Batch;
        let load = MaterialLoad { kind, cleared: true, pc: 0x978, dst: 17, src: 43, descriptor: 4 };
        let mut code = vec![0; 0x980];
        for (pc, word) in [
            (0x14, 0xbeaa_0412u32), (0x138, 0xf408_0105), (0x13c, 0xfa00_0560),
            (0x54, 0x900c_9d2a), (0x58, 0xbf08_ff2a), (0x5c, 0x1fff_ffff),
            (0x84, 0xbf84_0029), (0x168, 0xbf08_ff2a), (0x16c, 0x1fff_ffff),
            (0x1e4, 0xbf84_001e), (0x1f4, 0x8f6a_822a), (0x200, 0xf420_1a82),
            (0x204, 0xd400_0000), (0x978, 0xf420_0442), (0x97c, 0x5600_0008),
        ] {
            code[pc..pc + 4].copy_from_slice(&word.to_le_bytes());
        }
        assert!(load.matches(&code));
        let local = load.specialize(&code);
        assert_eq!(local[..0x978], code[..0x978]);
        assert_eq!(local[0x978..0x97c], 0xbe91_032bu32.to_le_bytes());
        assert_eq!(local[0x97c..], 0xbf80_0000u32.to_le_bytes());
        code[0x200] = 0x90;
        assert!(!load.matches(&code));
    }

    #[test]
    fn batch_material_requires_five_pixel_reads_and_three_array_samples() {
        let key = sv_shader::StageKey { family: 1, ordinal: 2007 };
        let mut code = vec![0; 0xb48];
        let sites = [
            (0x1e4, 0xf408_0b01u32, 0xfa00_0560u32), (0x21c, 0xf420_1ad6, 0x1600_0004),
            (0x388, 0xf420_1a96, 0x1600_000c), (0x460, 0xf088_072c, 0x01a5_0b14),
            (0x470, 0xf088_072c, 0x01a5_0814), (0x4d4, 0xf080_0729, 0x00e5_0808),
            (0x534, 0xf420_1a96, 0x1600_0014), (0x94c, 0xf420_1a96, 0x1600_0010),
            (0xb40, 0xf420_1a96, 0x1600_0000),
        ];
        for (pc, op, arg) in sites {
            code[pc..pc + 4].copy_from_slice(&op.to_le_bytes());
            code[pc + 4..pc + 8].copy_from_slice(&arg.to_le_bytes());
        }
        let accepts = |bytes: &[u8], pixel, count| {
            let mut input = sv_shader::StageInput::new(key, sv_shader::Stage::Pixel, bytes);
            input.user_sgprs = count;
            let hash = sv_shader::fnv1a64(bytes);
            paired_pixel(&input, pixel, hash, PROP_BATCH_READS)
        };
        assert!(accepts(&code, 2007, 12));
        assert!(!accepts(&code, 2008, 12));
        assert!(!accepts(&code, 2007, 11));
        assert!(!accepts(&code[..0xb47], 2007, 12));
        for (pc, _, _) in sites {
            code[pc + 4] ^= 1;
            assert!(!accepts(&code, 2007, 12));
            code[pc + 4] ^= 1;
        }
    }

    #[test]
    fn lod_material_checks_pixel_pair_and_each_scalar_read() {
        let key = sv_shader::StageKey { family: 1, ordinal: 2383 };
        let mut code = vec![0; 0x88c];
        for (pc, op, arg) in [
            (0x1e4, 0xf408_0a01u32, 0xfa00_0560u32), (0x224, 0xf420_1ad4, 0x1600_0010),
            (0x2ac, 0xf420_0014, 0x1600_0004), (0x678, 0xf420_1a94, 0x1600_000c),
            (0x884, 0xf420_1a94, 0x1600_0000),
        ] {
            code[pc..pc + 4].copy_from_slice(&op.to_le_bytes());
            code[pc + 4..pc + 8].copy_from_slice(&arg.to_le_bytes());
        }
        let accepts = |bytes: &[u8], pixel, count| {
            let mut input = sv_shader::StageInput::new(key, sv_shader::Stage::Pixel, bytes);
            input.user_sgprs = count;
            let hash = sv_shader::fnv1a64(bytes);
            lod_pixel(MaterialKind::Lod { pixel, hash }, &input)
        };
        assert!(accepts(&code, 2383, 12));
        assert!(!accepts(&code, 2384, 12));
        assert!(!accepts(&code, 2383, 11));
        assert!(!accepts(&code[..0x88b], 2383, 12));
        for pc in [0x1e4, 0x224, 0x2ac, 0x678, 0x884] {
            code[pc + 4] ^= 1;
            assert!(!accepts(&code, 2383, 12));
            code[pc + 4] ^= 1;
        }
    }

    #[test]
    fn global_table_uses_the_two_named_fields_only() {
        let mut bytes = [0u8; 48];
        bytes[8..10].copy_from_slice(&0x100u16.to_le_bytes());
        bytes[10] = 3;
        for (row, hash, off) in [
            (0, QUEUE_CONFIG, 0x140u16),
            (1, 0x456, 0x560),
            (2, SELECTION, 0x2b0),
        ] {
            let at = 24 + row * 8;
            bytes[at..at + 4].copy_from_slice(&hash.to_le_bytes());
            bytes[at + 6..at + 8].copy_from_slice(&(0x8000 | off / 8).to_le_bytes());
        }
        assert_eq!(global_fields(&bytes).unwrap(), (0x2b0, 0x140));
        assert!(global_fields(&bytes[..47]).is_err());
        bytes[8..10].copy_from_slice(&0x55u16.to_le_bytes());
        assert!(global_fields(&bytes).is_err());
        bytes[8..10].copy_from_slice(&0x100u16.to_le_bytes());
        bytes[32..36].copy_from_slice(&SELECTION.to_le_bytes());
        assert!(global_fields(&bytes).is_err());
        bytes[32..36].fill(0);
        bytes[46..48].copy_from_slice(&0x29u16.to_le_bytes());
        assert!(global_fields(&bytes).is_err());
    }
}
