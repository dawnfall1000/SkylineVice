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

// 002EBB00 prebuilt records with ID 1 carry the second material dword in
// the native USER[11] after remapping its T32 ID into a local image bank.
// The original program used USER[11] as a byte offset
// to load this value. USER[10] still selects the list in both variants.
#[derive(Clone, Copy)]
struct MaterialLoad {
    cleared: bool,
    pc: usize,
    dst: u32,
    src: u32,
    descriptor: u32,
}

impl MaterialLoad {
    fn matches(self, code: &[u8]) -> bool {
        let at = |pc: usize, word: u32| code.get(pc..pc + 4) == Some(word.to_le_bytes().as_slice());
        let low = self.src - 1;
        let table = if self.cleared { 0x134 } else { 0x12c };
        // s_mov_b64 s[low:high], s[18:19], USER[2]+560h descriptor,
        // s_buffer_load_dword dst, descriptor, high + 4.
        at(0x10, 0xbe80_0412 | low << 16)
            && at(table, 0xf408_0005 | self.descriptor << 6)
            && at(table + 4, 0xfa00_0560)
            && at(self.pc, 0xf420_0000 | self.dst << 6 | self.descriptor >> 1)
            && at(self.pc + 4, self.src << 25 | 4)
            && (!self.cleared || (
                at(0x50, 0x900c_9d00 | low)
                && at(0x54, 0xbf08_ff00 | low)
                && at(0x58, 0x1fff_ffff)
                && at(0x80, 0xbf84_0029)
                && at(0x164, 0xbf08_ff00 | low)
                && at(0x168, 0x1fff_ffff)
                && at(0x1e0, 0xbf84_001e) // skip to 25Ch
                && at(0x1f0, 0x8f6a_8200 | low)
                && at(0x1fc, 0xf420_1a90)
                && at(0x200, 0xd400_0000)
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
    let (hash, cleared, pc, dst, src, descriptor) = match input.key.ordinal {
        2274 => (0x4182_4934_e382_abb0, false, 0x77c, 106, 71, 40),
        2275 => (0xe0ae_049a_e0c4_535c, false, 0x770, 106, 37, 32),
        2277 => (0xb00e_2694_5d89_cae9, true, 0x73c, 34, 39, 32),
        2278 => (0xe4a8_cfcb_97e1_e29c, true, 0x73c, 16, 41, 32),
        _ => return None,
    };
    let load = MaterialLoad { cleared, pc, dst, src, descriptor };
    (sv_shader::fnv1a64(input.code) == hash && load.matches(input.code)).then_some(load)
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
            let load = MaterialLoad { cleared, pc, dst, src, descriptor };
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
