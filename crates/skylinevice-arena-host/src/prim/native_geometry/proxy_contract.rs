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

pub(super) fn offsets(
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
// The native mesh push carries the remapped SLOD second dword or the LOD
// third dword (local image index zero). USER[10] still selects the list.
#[derive(Clone, Copy)]
enum MaterialKind {
    Slod,
    Lod { pixel: u32, hash: u64 },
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
        // The LOD programs have one extra dword before the selector copy.
        let (shift, offset) = match self.kind {
            MaterialKind::Slod => (0, 4),
            MaterialKind::Lod { .. } => (4, 8),
        };
        let at = |pc: usize, word: u32| code.get(pc..pc + 4) == Some(word.to_le_bytes().as_slice());
        let low = self.src - 1;
        let table = shift + if self.cleared { 0x134 } else { 0x12c };
        // s_mov_b64 s[low:high], s[18:19], USER[2]+560h descriptor,
        // s_buffer_load_dword dst, descriptor, high + offset.
        at(shift + 0x10, 0xbe80_0412 | low << 16)
            && at(table, 0xf408_0005 | self.descriptor << 6)
            && at(table + 4, 0xfa00_0560)
            && at(self.pc, 0xf420_0000 | self.dst << 6 | self.descriptor >> 1)
            && at(self.pc + 4, self.src << 25 | offset)
            && (!self.cleared || (
                at(shift + 0x50, 0x900c_9d00 | low)
                && at(shift + 0x54, 0xbf08_ff00 | low)
                && at(shift + 0x58, 0x1fff_ffff)
                && at(shift + 0x80, 0xbf84_0029)
                && at(shift + 0x164, 0xbf08_ff00 | low)
                && at(shift + 0x168, 0x1fff_ffff)
                && at(shift + 0x1e0, 0xbf84_001e) // skip to 25Ch + shift
                && at(shift + 0x1f0, 0x8f6a_8200 | low)
                && at(shift + 0x1fc, 0xf420_1a90)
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
    use MaterialKind::{Lod, Slod};
    let (hash, cleared, pc, dst, src, descriptor, kind) = match input.key.ordinal {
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

// LOD pixels use the same material record for four scalar reads. Require the
// exact paired stage before serving these fields from a native record.
fn lod_pixel(kind: MaterialKind, input: &sv_shader::StageInput<'_>) -> bool {
    let MaterialKind::Lod { pixel, hash } = kind else { return false };
    input.key.family == 1 && input.key.ordinal == pixel && input.stage == sv_shader::Stage::Pixel
        && input.user_sgprs == 12 && sv_shader::fnv1a64(input.code) == hash
        && [
            (0x1e4, 0xf408_0a01u32, 0xfa00_0560u32),
            (0x224, 0xf420_1ad4, 0x1600_0010),
            (0x2ac, 0xf420_0014, 0x1600_0004),
            (0x678, 0xf420_1a94, 0x1600_000c),
            (0x884, 0xf420_1a94, 0x1600_0000),
        ].into_iter().all(|(pc, op, arg)| {
            input.code.get(pc..pc + 4) == Some(op.to_le_bytes().as_slice())
                && input.code.get(pc + 4..pc + 8) == Some(arg.to_le_bytes().as_slice())
        })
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
